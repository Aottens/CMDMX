//! `cmdmx-viz` as a client of a real daemon: `specs/modules/visualiser.md` VIS-03 and VIS-07.
//!
//! Runs `cmdmx-daemon` (built in `subprojects/engine`, or the path in `CMDMX_DAEMON`) on a temp
//! `HOME` and `--show-dir`, without Art-Net, sACN and serial, so no frame leaves the Mac.
//! With `--headless` (without it `cmdmx-viz` opens its window) `cmdmx-viz` prints the scene, one line per event:
//! `CMDMX is not running` when it cannot connect (once per outage, it retries once a second),
//! `scene <json>` whenever the scene changed, and `disconnected` when the connection drops.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use serde_json::Value;

/// Kills the child when the test ends, passed or not.
struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn daemon_binary() -> PathBuf {
    let path = std::env::var_os("CMDMX_DAEMON").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/target/debug/cmdmx-daemon"),
        PathBuf::from,
    );
    assert!(
        path.exists(),
        "no test daemon at {}: run `cargo build -p cmdmx-daemon` in subprojects/engine, \
         or set CMDMX_DAEMON",
        path.display()
    );
    path
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn temp_home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-viz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn daemon(home: &Path, port: u16) -> Kill {
    Kill(
        Command::new(daemon_binary())
            .env("HOME", home)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(home.join("Shows"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

/// `cmdmx-viz` with `args`, and its stdout as a channel of lines.
fn viz(args: &[&str]) -> (Kill, Receiver<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
        .arg("--headless")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { return };
            if tx.send(line).is_err() {
                return;
            }
        }
    });
    (Kill(child), rx)
}

/// Lines until one for which `pred` holds; the test fails after 15 s.
fn until(lines: &Receiver<String>, what: &str, pred: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left) {
            Ok(line) if pred(&line) => return line,
            Ok(_) => {}
            Err(e) => panic!("never saw {what}: {e}"),
        }
    }
}

fn scene(lines: &Receiver<String>) -> Value {
    let line = until(lines, "a scene", |l| l.starts_with("scene "));
    serde_json::from_str(&line["scene ".len()..]).unwrap()
}

/// The daemon's own snapshot, read the way the app reads it.
fn daemon_snapshot(port: u16) -> Value {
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
        if let tungstenite::Message::Text(t) = ws.read().unwrap() {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "snapshot" {
                return v;
            }
        }
    }
}

fn ids(v: &Value, list: &str, keep: impl Fn(&Value) -> bool) -> Vec<u64> {
    let mut ids: Vec<u64> = (v[list].as_array().unwrap().iter())
        .filter(|f| keep(f))
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    ids.sort();
    ids
}

#[test]
fn vis_03_connects_and_builds_the_scene_from_the_snapshot() {
    let home = temp_home("connect");
    let port = free_port();
    let _daemon = daemon(&home, port);
    let want = daemon_snapshot(port);
    let (_viz, lines) = viz(&[
        "--ipc-port",
        &port.to_string(),
        "--deck",
        "10x5",
        "--deck-height",
        "1",
    ]);
    let got = scene(&lines);
    let unparked = ids(&want, "fixtures", |f| f["parked"] == false);
    assert!(!unparked.is_empty(), "the Demo show has fixtures");
    assert_eq!(ids(&got, "bodies", |_| true), unparked, "one body each");
    assert_eq!(got["deck"]["width"], 10.0);
    assert_eq!(got["deck"]["depth"], 5.0);
    assert_eq!(got["deck"]["height"], 1.0);
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn vis_03_without_a_daemon_it_says_so_retries_and_reconnects_after_a_drop() {
    let home = temp_home("drop");
    let port = free_port();
    let (_viz, lines) = viz(&["--ipc-port", &port.to_string()]);
    until(&lines, "not running", |l| l == "CMDMX is not running");

    let daemon_1 = daemon(&home, port);
    let first = scene(&lines);
    assert!(!first["bodies"].as_array().unwrap().is_empty());

    drop(daemon_1);
    until(&lines, "the drop", |l| l == "disconnected");
    until(&lines, "not running again", |l| l == "CMDMX is not running");

    let _daemon_2 = daemon(&home, port);
    let again = scene(&lines);
    assert_eq!(
        ids(&again, "bodies", |_| true),
        ids(&first, "bodies", |_| true),
        "the same show, the same bodies"
    );
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn vis_07_a_bad_deck_is_refused_at_start() {
    for args in [
        &["--deck", "0x5"][..],
        &["--deck-height", "9"],
        &["--ipc-port", "x"],
        &["--deck"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?} was accepted");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(args[0]), "{args:?}: {err}");
    }
}
