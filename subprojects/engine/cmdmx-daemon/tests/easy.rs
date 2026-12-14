//! Easy mode on the wire (`specs/modules/easy.md` EZY-02, 04, 05; `ipc.md` IPC-77). Runs the real
//! binary on a temp `HOME` and `--show-dir`, every output off, on the demo show. The view's rules
//! are in `cmdmx-core/tests/easy.rs`.
//!
//! Wire these tests fix: the snapshot key and the `easy` delta are
//! `{"sections":[…as stored…],"has_code":bool}`, never the code itself.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

const CODE_RULE: &str = "The Easy code is 1 to 8 digits";
const CANNOT: &str = "The assistant cannot do that: do it in CMDMX";

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// As `lock.rs`: a block of 50 ports per process, below the ephemeral ranges.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = 20_000 + (std::process::id() % 200) as u16 * 50;
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-easy-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn daemon(dir: &Path, port: u16) -> Daemon {
    Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            .env("HOME", dir)
            .args([
                "--no-artnet",
                "--no-sacn",
                "--no-serial",
                "--ipc-port",
                &port.to_string(),
            ])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

fn connect(port: u16) -> WebSocket<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
            stream
                .set_read_timeout(Some(Duration::from_secs(15)))
                .unwrap();
            return tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream)
                .unwrap()
                .0;
        }
        assert!(Instant::now() < deadline, "daemon never listened on {port}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn recv(ws: &mut WebSocket<TcpStream>) -> Value {
    loop {
        if let Message::Text(t) = ws.read().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

fn send(ws: &mut WebSocket<TcpStream>, cmd: Value) {
    let mut cmd = cmd;
    cmd["v"] = json!(1);
    ws.send(Message::Text(cmd.to_string().into())).unwrap();
}

fn until(ws: &mut WebSocket<TcpStream>, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < deadline, "never saw {what}");
        let m = recv(ws);
        if pred(&m) {
            return m;
        }
    }
}

fn saw_warning(ws: &mut WebSocket<TcpStream>, text: &str) {
    until(ws, text, |m| m["type"] == "warning" && m["message"] == text);
}

fn fresh_snapshot(port: u16) -> Value {
    let mut ws = connect(port);
    let s = recv(&mut ws);
    assert_eq!(s["type"], "snapshot");
    s
}

/// A running daemon with an app client whose snapshot is read.
fn start(test: &str) -> (Daemon, u16, WebSocket<TcpStream>, Value) {
    let dir = folder(test);
    let port = free_port();
    let daemon = daemon(&dir, port);
    let mut app = connect(port);
    let snap = recv(&mut app);
    assert_eq!(snap["type"], "snapshot");
    (daemon, port, app, snap)
}

fn easy_delta(ws: &mut WebSocket<TcpStream>, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    until(ws, what, |m| m["type"] == "easy" && pred(&m["easy"]))
}

/// An edit's `easy` delta and its undo step, in either order (IPC-31 sends `undo` first).
fn easy_and_undo(
    ws: &mut WebSocket<TcpStream>,
    label: &str,
    pred: impl Fn(&Value) -> bool,
) -> Value {
    let (mut easy, mut step) = (None, false);
    while easy.is_none() || !step {
        let m = until(ws, label, |m| m["type"] == "easy" || m["type"] == "undo");
        if m["type"] == "undo" {
            step |= m["undo"] == label;
        } else if pred(&m["easy"]) {
            easy = Some(m);
        }
    }
    easy.unwrap()
}

/// No `code` key anywhere in a message: the code never leaves the engine.
fn no_code(m: &Value) {
    let text = m.to_string();
    assert!(!text.contains("\"code\""), "{text}");
    assert!(!text.contains("4711"), "{text}");
}

#[test]
fn ezy_05_the_demo_show_has_a_view_of_its_page_1_looks_and_a_master_section() {
    let (_d, _port, _app, snap) = start("05");
    let easy = &snap["easy"];
    assert_eq!(easy["has_code"], false);
    let sections = easy["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0]["name"], "Looks");
    assert_eq!(sections[0]["solo"], true);
    let page_1: Vec<u64> = snap["playbacks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["page"] == 1)
        .map(|p| p["id"].as_u64().unwrap())
        .collect();
    assert!(!page_1.is_empty());
    let looks: Vec<u64> = sections[0]["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            assert_eq!(t["kind"], "look");
            t["playback"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(looks, page_1);
    assert_eq!(sections[1]["name"], "Master");
    let kinds: Vec<&str> = sections[1]["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["grand_master", "blackout"]);
}

#[test]
fn ezy_02_set_is_one_undo_step_and_reaches_every_client_as_a_delta() {
    let (_d, port, mut app, _) = start("02-undo");
    let mut other = connect(port);
    recv(&mut other);
    let view =
        json!([{"name": "Dienst", "tiles": [{"kind": "look", "playback": 3, "legend": "Preek"}]}]);
    send(&mut app, json!({"cmd": "easy.set", "sections": view}));
    let new_view = |e: &Value| {
        e["sections"].as_array().is_some_and(|s| s.len() == 1)
            && e["sections"][0]["tiles"][0]["legend"] == "Preek"
    };
    easy_and_undo(&mut app, "Edit Easy view", new_view);
    easy_delta(&mut other, "the new view", new_view);
    assert_eq!(
        fresh_snapshot(port)["easy"]["sections"][0]["name"],
        "Dienst"
    );

    send(&mut app, json!({"cmd": "undo"}));
    easy_delta(&mut app, "the demo view back", |e| {
        e["sections"].as_array().is_some_and(|s| s.len() == 2)
    });
}

#[test]
fn ezy_02_a_refusal_is_a_warning_and_changes_nothing() {
    let (_d, port, mut app, snap) = start("02-refused");
    for sections in [
        json!([{"name": "A", "tiles": [{"kind": "macro", "playback": 1}]}]),
        json!([{"name": "A", "tiles": [{"kind": "look", "playback": 999}]}]),
        json!([{"name": "", "tiles": []}]),
        json!([{"name": "A", "tiles": [{"kind": "grand_master", "max": 0}]}]),
    ] {
        send(&mut app, json!({"cmd": "easy.set", "sections": sections}));
        until(&mut app, "the refusal", |m| m["type"] == "warning");
    }
    assert_eq!(fresh_snapshot(port)["easy"], snap["easy"]);
}

#[test]
fn ezy_04_the_code_shows_only_as_has_code_and_is_one_undo_step() {
    let (_d, port, mut app, _) = start("04-code");
    send(&mut app, json!({"cmd": "easy.code", "code": "4711"}));
    let m = easy_and_undo(&mut app, "Set Easy code", |e| e["has_code"] == true);
    no_code(&m);
    let snap = fresh_snapshot(port);
    assert_eq!(snap["easy"]["has_code"], true);
    no_code(&snap["easy"]);

    send(&mut app, json!({"cmd": "undo"}));
    easy_delta(&mut app, "has_code false", |e| e["has_code"] == false);

    send(&mut app, json!({"cmd": "easy.code", "code": "4711"}));
    easy_delta(&mut app, "has_code true", |e| e["has_code"] == true);
    send(&mut app, json!({"cmd": "easy.code", "code": null}));
    easy_delta(&mut app, "cleared", |e| e["has_code"] == false);
}

#[test]
fn ezy_04_a_code_that_is_not_1_to_8_digits_is_refused() {
    let (_d, port, mut app, _) = start("04-refused");
    for bad in ["", "a", "123456789"] {
        send(&mut app, json!({"cmd": "easy.code", "code": bad}));
        saw_warning(&mut app, CODE_RULE);
    }
    assert_eq!(fresh_snapshot(port)["easy"]["has_code"], false);
}

#[test]
fn ezy_04_leave_answers_the_asking_client_with_the_code_or_the_master_code() {
    let (_d, port, mut app, _) = start("04-leave");
    let mut other = connect(port);
    recv(&mut other);
    let ok = |ws: &mut WebSocket<TcpStream>| {
        until(ws, "leave ok", |m| {
            m["type"] == "easy.leave" && m["ok"] == true
        });
    };
    // No code: any leave is fine.
    send(&mut app, json!({"cmd": "easy.leave", "code": "1"}));
    ok(&mut app);
    send(&mut app, json!({"cmd": "easy.leave"}));
    ok(&mut app);

    send(&mut app, json!({"cmd": "easy.code", "code": "4711"}));
    easy_delta(&mut app, "has_code true", |e| e["has_code"] == true);
    send(&mut app, json!({"cmd": "easy.leave", "code": "1"}));
    saw_warning(&mut app, "Wrong code");
    send(&mut app, json!({"cmd": "easy.leave", "code": "4711"}));
    ok(&mut app);
    send(&mut app, json!({"cmd": "easy.leave", "code": "68340"}));
    ok(&mut app);

    // Answered while locked, and only to the asker.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    send(&mut app, json!({"cmd": "easy.leave", "code": "4711"}));
    ok(&mut app);
    // `other` saw no answer: the next thing it sees after a marker is not an easy.leave.
    send(&mut other, json!({"cmd": "show.list"}));
    let m = until(&mut other, "show.list or easy.leave", |m| {
        m["type"] == "show.list" || m["type"] == "easy.leave"
    });
    assert_eq!(m["type"], "show.list");
}

#[test]
fn ezy_04_an_assistant_may_build_the_view_but_not_set_the_code() {
    let (_d, _port, mut app, _) = start("04-assistant");
    let mut bot = connect(_port);
    recv(&mut bot);
    send(&mut bot, json!({"cmd": "hello", "client": "assistant"}));
    send(&mut app, json!({"cmd": "assistant.allow", "on": true}));
    until(&mut bot, "allowed", |m| {
        m["type"] == "assistant" && m["allowed"] == true
    });

    send(&mut bot, json!({"cmd": "easy.code", "code": "4711"}));
    saw_warning(&mut bot, CANNOT);

    let view = json!([{"name": "Bot", "tiles": [{"kind": "blackout"}]}]);
    send(&mut bot, json!({"cmd": "easy.set", "sections": view}));
    easy_delta(&mut app, "the assistant's view", |e| {
        e["sections"][0]["name"] == "Bot"
    });
}

#[test]
fn ezy_06_a_tap_and_a_level_on_the_wire_and_both_refused_while_locked() {
    let (_d, _port, mut app, snap) = start("06-wire");
    // The demo view: section 1 is Grand Master, Blackout.
    send(
        &mut app,
        json!({"cmd": "easy.tap", "section": 1, "tile": 1}),
    );
    until(&mut app, "blackout on", |m| {
        m["type"] == "dbo" && m["on"] == true
    });
    send(
        &mut app,
        json!({"cmd": "easy.tap", "section": 1, "tile": 1}),
    );
    until(&mut app, "blackout off", |m| {
        m["type"] == "dbo" && m["on"] == false
    });
    send(
        &mut app,
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.5}),
    );
    until(&mut app, "the Grand Master", |m| {
        m["type"] == "grand_master" && m["level"] == 0.5
    });
    // A look: playback of the first tile goes to full.
    let first = snap["easy"]["sections"][0]["tiles"][0]["playback"].clone();
    send(
        &mut app,
        json!({"cmd": "easy.tap", "section": 0, "tile": 0}),
    );
    until(&mut app, "the look on", |m| {
        m["type"] == "playback" && m["id"] == first && m["level"] == 1.0
    });
    // No tile there: a warning.
    send(
        &mut app,
        json!({"cmd": "easy.tap", "section": 7, "tile": 0}),
    );
    until(&mut app, "the refusal", |m| m["type"] == "warning");

    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    send(
        &mut app,
        json!({"cmd": "easy.tap", "section": 1, "tile": 1}),
    );
    saw_warning(&mut app, "Console is locked");
    send(
        &mut app,
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.2}),
    );
    saw_warning(&mut app, "Console is locked");
}
