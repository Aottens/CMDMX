//! VIS-38, VIS-42: a fixture's move goes to the daemon as one `patch.place_each`; CMDMX keeps the
//! fixtures' places. On its own, CMDMXVIZ never places a fixture.

use serde_json::Value;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use tungstenite::{Error, Message};

/// VIS-42: what the status line says when CMDMXVIZ runs without CMDMX.
pub const STANDALONE: &str = "Fixtures are placed in CMDMX";
const NO_ANSWER: &str = "CMDMX did not answer the move";

fn no_answer<E>(_: E) -> String {
    NO_ANSWER.to_string()
}

/// VIS-38, VIS-42: sends `cmd` (a `patch.place_each`) to CMDMX on `port` and waits for its answer.
/// The daemon sends no `ok`: a `fixtures` delta means the place was taken, a `warning` or `error`
/// is its refusal (IPC-06, IPC-50, PLN-03), with its own text. `None` is CMDMXVIZ on its own.
// A short-lived client: it connects, takes the snapshot, sends, and listens for a few seconds.
pub fn place_each(port: Option<u16>, cmd: &str) -> Result<(), String> {
    let port = port.ok_or_else(|| STANDALONE.to_string())?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).map_err(no_answer)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(no_answer)?;
    let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream)
        .map_err(|_| NO_ANSWER.to_string())?;
    ws.get_mut()
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(no_answer)?;
    let (mut sent, mut deadline) = (false, Instant::now() + Duration::from_secs(3));
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(t)) => {
                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else {
                    continue;
                };
                match (v.get("type").and_then(Value::as_str), sent) {
                    (Some("snapshot"), false) => {
                        ws.send(Message::text(cmd)).map_err(no_answer)?;
                        (sent, deadline) = (true, Instant::now() + Duration::from_secs(3));
                    }
                    (Some("fixtures"), true) => return Ok(()),
                    (Some("warning" | "error"), true) => {
                        let why = v.get("message").and_then(Value::as_str);
                        return Err(why.unwrap_or(NO_ANSWER).to_string());
                    }
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
    Err(NO_ANSWER.to_string())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};
    use tungstenite::{Message, WebSocket};

    /// Kills the test daemon when the test ends, passed or not.
    struct Daemon(Child, PathBuf);

    impl Drop for Daemon {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    /// The real daemon (as `tests/vis_03_client.rs` runs it): no Art-Net, sACN or serial, a temp
    /// HOME and show folder; the Demo show.
    fn daemon(name: &str) -> (Daemon, u16) {
        let binary = std::env::var_os("CMDMX_DAEMON").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/target/debug/cmdmx-daemon"),
            PathBuf::from,
        );
        assert!(
            binary.exists(),
            "no test daemon at {}: run `cargo build -p cmdmx-daemon` in subprojects/engine, \
             or set CMDMX_DAEMON",
            binary.display()
        );
        let home = std::env::temp_dir().join(format!("cmdmx-viz-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        // macOS sets close-on-exec after the socket exists: no other test's child may start while
        // the listener is open, nor this one before it is closed.
        static SPAWN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = SPAWN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let child = Command::new(binary)
            .env("HOME", &home)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(home.join("Shows"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        (Daemon(child, home), port)
    }

    /// A client of the daemon and its snapshot.
    fn client(port: u16) -> (WebSocket<TcpStream>, Value) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let stream = loop {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                break s;
            }
            assert!(Instant::now() < deadline, "daemon never listened on {port}");
            std::thread::sleep(Duration::from_millis(50));
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
        loop {
            if let Message::Text(t) = ws.read().unwrap() {
                let v: Value = serde_json::from_str(&t).unwrap();
                if v["type"] == "snapshot" {
                    return (ws, v);
                }
            }
        }
    }

    fn place_of(snapshot: &Value, id: u64) -> Value {
        let f = (snapshot["fixtures"].as_array().unwrap().iter())
            .find(|f| f["id"] == id)
            .unwrap();
        f["place"].clone()
    }

    /// The first fixture of the Demo show.
    fn first(snapshot: &Value) -> u64 {
        snapshot["fixtures"][0]["id"].as_u64().unwrap()
    }

    fn close(a: &Value, b: f64) -> bool {
        (a.as_f64().unwrap() - b).abs() < 1e-3
    }

    #[test]
    fn vis_42_a_drag_sends_one_place_each_and_cmdmx_takes_it() {
        let (_d, port) = daemon("place");
        let (_ws, snapshot) = client(port);
        let (a, b) = (
            first(&snapshot),
            snapshot["fixtures"][1]["id"].as_u64().unwrap(),
        );
        let cmd = cmdmx_scene::place_each(&[
            (a as u32, [1.5, 2.0, 4.355]),
            (b as u32, [2.5, 2.0, 4.355]),
        ])
        .unwrap();
        assert_eq!(place_each(Some(port), &cmd), Ok(()));
        let (_ws, now) = client(port);
        let (pa, pb) = (place_of(&now, a), place_of(&now, b));
        assert!(
            close(&pa["x"], 1.5) && close(&pa["y"], 2.0) && close(&pa["z"], 4.355),
            "{pa}"
        );
        assert!(close(&pb["x"], 2.5), "{pb}");
    }

    #[test]
    fn vis_42_a_locked_cmdmx_refuses_the_move_with_its_own_text() {
        let (_d, port) = daemon("locked");
        let (mut ws, snapshot) = client(port);
        let id = first(&snapshot);
        let before = place_of(&snapshot, id);
        for cmd in [
            json!({"v": 1, "cmd": "lock.save_code", "code": "1234"}),
            json!({"v": 1, "cmd": "lock.set", "on": true}),
        ] {
            ws.send(Message::text(cmd.to_string())).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(Instant::now() < deadline, "the daemon never locked");
            if let Ok(Message::Text(t)) = ws.read() {
                let v: Value = serde_json::from_str(&t).unwrap();
                if v["type"] == "locked" && v["locked"] == true {
                    break;
                }
                if v["type"] == "warning" {
                    panic!("lock refused: {v}");
                }
            }
        }
        let cmd = cmdmx_scene::place_each(&[(id as u32, [1.0, 1.0, 1.0])]).unwrap();
        assert_eq!(
            place_each(Some(port), &cmd),
            Err("Console is locked".to_string()),
            "the daemon's text, for the status line (IPC-50)"
        );
        let (_ws, now) = client(port);
        assert_eq!(place_of(&now, id), before, "nothing moved");
    }

    #[test]
    fn vis_38_a_place_beyond_the_range_is_refused_and_nothing_moves() {
        let (_d, port) = daemon("range");
        let (_ws, snapshot) = client(port);
        let id = first(&snapshot);
        let before = place_of(&snapshot, id);
        let cmd = cmdmx_scene::place_each(&[(id as u32, [600.0, 1.0, 1.0])]).unwrap();
        let refused = place_each(Some(port), &cmd);
        assert!(
            refused.as_ref().is_err_and(|e| e.contains('x')),
            "PLN-01: the field is named: {refused:?}"
        );
        let (_ws, now) = client(port);
        assert_eq!(place_of(&now, id), before, "so the fixture goes back");
    }

    #[test]
    fn vis_42_on_its_own_a_fixture_is_never_placed() {
        let cmd = cmdmx_scene::place_each(&[(1, [1.0, 1.0, 1.0])]).unwrap();
        assert_eq!(place_each(None, &cmd), Err(STANDALONE.to_string()));
        assert_eq!(STANDALONE, "Fixtures are placed in CMDMX");
    }
}
