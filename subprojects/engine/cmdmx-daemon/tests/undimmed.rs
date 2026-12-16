//! PAT-54 (DIM-02) in the running daemon: the message on patching, on opening a show and gone
//! after Update profile. Every output is off.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

const PLAIN: &str = "blackout and the masters do not darken it: its profile has no dimmer.";

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(dir: &Path) -> (Daemon, WebSocket<TcpStream>, Value) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let daemon = Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            .env("HOME", dir)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .arg("--profiles-dir")
            .arg(dir.join("profiles"))
            .arg("--qlcplus-dir")
            .arg(dir.join("none"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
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
    let mut ws = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream)
        .unwrap()
        .0;
    let snapshot = recv(&mut ws);
    assert_eq!(snapshot["type"], "snapshot");
    (daemon, ws, snapshot)
}

fn recv(ws: &mut WebSocket<TcpStream>) -> Value {
    loop {
        if let Message::Text(t) = ws.read().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

fn send(ws: &mut WebSocket<TcpStream>, cmd: Value) {
    ws.send(Message::Text(cmd.to_string().into())).unwrap();
}

/// The first message about a lamp without a dimmer, and what was already in the history.
fn undimmed(ws: &mut WebSocket<TcpStream>, snapshot: &Value) -> String {
    let about = |m: &Value| {
        let text = m["message"].as_str()?;
        text.contains("do not darken it").then(|| text.to_string())
    };
    if let Some(text) = (snapshot["messages"].as_array().into_iter().flatten()).find_map(about) {
        return text;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < deadline, "no message about the lamp");
        let m = recv(ws);
        if let Some(text) = about(&m) {
            assert_eq!(m["type"], "notice", "{m}");
            return text;
        }
    }
}

/// Every message about a lamp without a dimmer until the daemon answers a ping-like request twice,
/// half a second apart.
fn quiet(ws: &mut WebSocket<TcpStream>) {
    std::thread::sleep(Duration::from_millis(500));
    send(ws, json!({"v": 1, "cmd": "library.manufacturers"}));
    loop {
        let m = recv(ws);
        if m["type"] == "library.manufacturers" {
            return;
        }
        let text = m["message"].as_str().unwrap_or_default();
        assert!(!text.contains("do not darken it"), "{m}");
    }
}

/// SIGTERM, so the show file is on disk (REL-14).
fn stop(mut daemon: Daemon) {
    let pid = i32::try_from(daemon.0.id()).unwrap();
    // SAFETY: kill(2) on our own child's pid.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let deadline = Instant::now() + Duration::from_secs(5);
    while daemon.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "no exit within 5 s of SIGTERM");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn par(name: &str, kind: &str) -> String {
    json!({"manufacturer": "T", "model": "Par", "source": "user", "modes": [
        {"name": "1 channel", "footprint": 1, "attributes": [
            {"name": name, "group": "I", "kind": kind, "channel": 1}]}]})
    .to_string()
}

#[test]
fn pat_54_patch_open_and_update_profile_in_the_running_daemon() {
    let dir = std::env::temp_dir().join(format!("cmdmx-pat54-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    let profile = dir.join("profiles/par.json");
    std::fs::write(&profile, par("Master Dimmer", "Ltp")).unwrap();

    // Patch ten, one message; the library's copy is no better.
    let (daemon, mut ws, snapshot) = start(&dir);
    common::library_loaded(&mut ws);
    let free = (snapshot["fixtures"].as_array().unwrap().iter())
        .filter_map(|f| f["universe"].as_u64())
        .max()
        .unwrap_or(0)
        + 1;
    let add = json!({"v": 1, "cmd": "patch.add", "profile": "T/Par", "mode": "1 channel",
        "count": 10, "universe": free, "address": 1, "number": 901});
    send(&mut ws, add);
    assert_eq!(
        undimmed(&mut ws, &Value::Null),
        format!("Par, 1 channel (901–910): {PLAIN}")
    );
    quiet(&mut ws);
    send(&mut ws, json!({"v": 1, "cmd": "show.save"}));
    std::thread::sleep(Duration::from_secs(1));
    stop(daemon);

    // The library's copy has a Dimmer now: opening the show says that Update from library mends it.
    std::fs::write(&profile, par("Dimmer", "Htp")).unwrap();
    let (_daemon, mut ws, snapshot) = start(&dir);
    assert_eq!(
        undimmed(&mut ws, &snapshot),
        format!("Par, 1 channel (901–910): {PLAIN} Update from library mends it.")
    );
    let update = json!({"v": 1, "cmd": "patch.update_profile", "profile": "T/Par"});
    send(&mut ws, update);
    quiet(&mut ws);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Save As while the library still loads keeps the message.
#[test]
fn pat_54_a_save_as_before_the_library_is_read_keeps_the_message() {
    let dir = std::env::temp_dir().join(format!("cmdmx-pat54-as-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/par.json"), par("Master Dimmer", "Ltp")).unwrap();
    let (daemon, mut ws, _) = start(&dir);
    common::library_loaded(&mut ws);
    let add = json!({"v": 1, "cmd": "patch.add", "profile": "T/Par", "mode": "1 channel",
        "count": 1, "universe": 60, "address": 1, "number": 901});
    send(&mut ws, add);
    undimmed(&mut ws, &Value::Null);
    stop(daemon);

    // The loader blocks on a pipe until something is written to it.
    let pipe = dir.join("profiles/slow.json");
    assert!(Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap()
        .success());
    let (_daemon, mut ws, _) = start(&dir);
    send(
        &mut ws,
        json!({"v": 1, "cmd": "show.save_as", "name": "Copy"}),
    );
    loop {
        let m = recv(&mut ws);
        if m["type"] == "snapshot" {
            assert_eq!(m["show"]["name"], "Copy");
            break;
        }
    }
    std::fs::write(&pipe, "{}").unwrap();
    assert_eq!(
        undimmed(&mut ws, &Value::Null),
        format!("Par, 1 channel (901): {PLAIN}")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
