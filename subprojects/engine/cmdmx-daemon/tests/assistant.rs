//! The assistant guard on the real tick (AST-04..07): `specs/modules/assistant.md`. Runs the real
//! binary on a temp `HOME` and `--show-dir` with every output off (OUT-43), as `lock.rs` does.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

const NOT_ALLOWED: &str = "The assistant may not change the show: allow it in CMDMX";
const CANNOT: &str = "The assistant cannot do that: do it in CMDMX";
const OPERATOR_ONLY: &str = "Only the operator can allow the assistant";

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// As `lock.rs`: a block of 50 ports per process, below the ephemeral ranges.
/// The first port for a test process. It stays under Linux's ephemeral range (32 768+): a port in
/// it can be a client's source port when the daemon binds, and the daemon then exits (FIX-38).
fn port_base(pid: u32) -> u16 {
    30_000 + (pid % 50) as u16 * 50
}

fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = port_base(std::process::id());
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-ast-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn command(dir: &Path, port: u16) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"));
    c.env("HOME", dir)
        .args([
            "--no-artnet",
            "--no-sacn",
            "--no-serial",
            "--ipc-port",
            &port.to_string(),
        ])
        .arg("--show-dir")
        .arg(dir.join("Shows"))
        .stdout(Stdio::null());
    c
}

fn daemon(dir: &Path, port: u16) -> Daemon {
    Daemon(command(dir, port).stderr(Stdio::null()).spawn().unwrap())
}

/// A daemon whose stderr lines are kept, for the log line of AST-07.
fn daemon_logged(dir: &Path, port: u16) -> (Daemon, Arc<Mutex<Vec<String>>>) {
    let mut child = command(dir, port).stderr(Stdio::piped()).spawn().unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let keep = Arc::clone(&lines);
    let err = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            keep.lock().unwrap().push(line);
        }
    });
    (Daemon(child), lines)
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

/// An assistant client: connected, snapshot read, hello sent.
fn assistant(port: u16) -> (WebSocket<TcpStream>, Value) {
    let mut ws = connect(port);
    let snap = recv(&mut ws);
    send(&mut ws, json!({"cmd": "hello", "client": "assistant"}));
    (ws, snap)
}

fn saw_assistant(ws: &mut WebSocket<TcpStream>, allowed: bool, connected: u64) {
    until(ws, "the assistant delta", |m| {
        m["type"] == "assistant" && m["allowed"] == allowed && m["connected"] == connected
    });
}

fn allow(app: &mut WebSocket<TcpStream>, on: bool) {
    send(app, json!({"cmd": "assistant.allow", "on": on}));
}

#[test]
fn ast_04_hello_marks_an_assistant_client_counted_in_state_with_a_delta() {
    let dir = folder("04");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let snap = recv(&mut app);
    // New keys only: the contract's version stays (IPC-41).
    assert_eq!(snap["v"], 1);
    assert_eq!(snap["assistant"], json!({"allowed": false, "connected": 0}));
    // A client without hello is an app client.
    assert_eq!(fresh_snapshot(port)["assistant"]["connected"], 0);

    let (bot, _) = assistant(port);
    saw_assistant(&mut app, false, 1);
    assert_eq!(fresh_snapshot(port)["assistant"]["connected"], 1);
    let (bot2, _) = assistant(port);
    saw_assistant(&mut app, false, 2);

    drop(bot);
    saw_assistant(&mut app, false, 1);
    drop(bot2);
    saw_assistant(&mut app, false, 0);
}

#[test]
fn ast_05_the_operator_allows_it_the_assistant_cannot_and_it_is_off_at_every_start() {
    let dir = folder("05-allow");
    let port = free_port();
    {
        let _daemon = daemon(&dir, port);
        let mut app = connect(port);
        recv(&mut app);
        let (mut bot, _) = assistant(port);
        saw_assistant(&mut app, false, 1);

        send(&mut bot, json!({"cmd": "assistant.allow", "on": true}));
        saw_warning(&mut app, OPERATOR_ONLY);
        assert_eq!(fresh_snapshot(port)["assistant"]["allowed"], false);

        allow(&mut app, true);
        saw_assistant(&mut bot, true, 1);
        assert_eq!(fresh_snapshot(port)["assistant"]["allowed"], true);
        // Saving the show does not carry it.
        send(&mut app, json!({"cmd": "show.save_copy", "name": "Copy"}));
        until(&mut app, "the copy saved or a warning", |m| {
            m["type"] == "show.list" || m["type"] == "warning" || m["type"] == "show"
        });
    }
    let port = free_port();
    let _daemon = daemon(&dir, port);
    assert_eq!(fresh_snapshot(port)["assistant"]["allowed"], false);
}

#[test]
fn ast_05_while_not_allowed_a_change_is_refused_and_information_still_answers() {
    let dir = folder("05-refused");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let before = recv(&mut app);
    let (mut bot, _) = assistant(port);
    saw_assistant(&mut app, false, 1);
    let fixture = before["fixtures"][0]["id"].clone();

    for cmd in [
        json!({"cmd": "grand_master.set", "level": 0.25}),
        json!({"cmd": "programmer.select", "fixture": fixture}),
        json!({"cmd": "group.record", "group": 12}),
        json!({"cmd": "undo"}),
        json!({"cmd": "show.save_copy", "name": "Copy"}),
        json!({"cmd": "library.import_gdtf", "path": "/no/such/file.gdtf"}),
    ] {
        send(&mut bot, cmd);
        saw_warning(&mut bot, NOT_ALLOWED);
    }
    for (cmd, answer) in [
        (json!({"cmd": "show.list"}), "show.list"),
        (json!({"cmd": "show.report"}), "show.report"),
        (
            json!({"cmd": "library.gels", "range": "Lee"}),
            "library.gels",
        ),
        (json!({"cmd": "why", "fixture": fixture}), "why"),
    ] {
        send(&mut bot, cmd);
        until(&mut bot, answer, |m| m["type"] == answer);
    }
    let now = fresh_snapshot(port);
    assert_eq!(now["grand_master"], before["grand_master"]);
    assert_eq!(now["programmer"], before["programmer"]);
    assert_eq!(now["groups"], before["groups"]);
    assert!(!dir.join("Shows/Copy.cmdmx.json").exists());

    // The app's own changes still run.
    send(&mut app, json!({"cmd": "grand_master.set", "level": 0.25}));
    until(&mut app, "the GM delta", |m| {
        m["type"] == "grand_master" && m["level"].as_f64() == Some(0.25)
    });
    // Allowed, the same command runs.
    allow(&mut app, true);
    saw_assistant(&mut bot, true, 1);
    send(&mut bot, json!({"cmd": "grand_master.set", "level": 0.5}));
    until(&mut bot, "the GM delta", |m| {
        m["type"] == "grand_master" && m["level"].as_f64() == Some(0.5)
    });
    // Switched off mid-way: the next change is refused.
    allow(&mut app, false);
    saw_assistant(&mut bot, false, 1);
    send(&mut bot, json!({"cmd": "grand_master.set", "level": 0.75}));
    saw_warning(&mut bot, NOT_ALLOWED);
    assert_eq!(fresh_snapshot(port)["grand_master"].as_f64(), Some(0.5));
}

#[test]
fn ast_05_while_locked_the_lock_refuses_first() {
    let dir = folder("05-locked");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    let (mut bot, _) = assistant(port);
    saw_assistant(&mut app, false, 1);
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| m["type"] == "locked");
    for cmd in [
        json!({"cmd": "grand_master.set", "level": 0.25}),
        json!({"cmd": "show.save_copy", "name": "Copy"}),
    ] {
        send(&mut bot, cmd);
        let m = until(&mut bot, "a warning", |m| m["type"] == "warning");
        assert_eq!(m["message"], "Console is locked");
    }
}

#[test]
fn ast_06_the_show_file_output_rdm_remote_and_lock_families_are_refused_even_while_allowed() {
    let dir = folder("06");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let before = recv(&mut app);
    let (mut bot, _) = assistant(port);
    allow(&mut app, true);
    saw_assistant(&mut bot, true, 1);

    for cmd in [
        json!({"cmd": "show.new", "name": "Other"}),
        json!({"cmd": "show.open", "name": "Demo"}),
        json!({"cmd": "show.save_as", "name": "Other"}),
        json!({"cmd": "show.merge", "name": "Demo"}),
        json!({"cmd": "show.merge.read", "name": "Demo"}),
        json!({"cmd": "show.rename", "name": "Demo", "to": "Other"}),
        json!({"cmd": "show.delete", "name": "Other"}),
        // By family: a command added later is refused too, before it is parsed.
        json!({"cmd": "show.something_later"}),
        json!({"cmd": "output.add", "line": 3, "kind": "artnet"}),
        json!({"cmd": "output.edit", "id": 1, "enabled": true}),
        json!({"cmd": "output.remove", "id": 1}),
        json!({"cmd": "output.watch", "view": "grid"}),
        json!({"cmd": "rdm.discover"}),
        json!({"cmd": "rdm.identify", "uid": "0000:00000001", "on": true}),
        json!({"cmd": "remote.off"}),
        json!({"cmd": "remote.set_login", "username": "a", "password": "b"}),
        json!({"cmd": "remote.set_easy", "password": "zondag2026"}),
        json!({"cmd": "remote.easy_off"}),
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
        json!({"cmd": "lock.save_code", "code": "1234"}),
        json!({"cmd": "assistant.allow", "on": false}),
    ] {
        let expected = if cmd["cmd"] == "assistant.allow" {
            OPERATOR_ONLY
        } else {
            CANNOT
        };
        send(&mut bot, cmd);
        saw_warning(&mut bot, expected);
    }
    for (cmd, answer) in [
        (json!({"cmd": "show.list"}), "show.list"),
        (json!({"cmd": "show.report"}), "show.report"),
        (json!({"cmd": "output.ports"}), "ports"),
    ] {
        send(&mut bot, cmd);
        until(&mut bot, answer, |m| m["type"] == answer);
    }
    let now = fresh_snapshot(port);
    assert_eq!(now["show"]["name"], before["show"]["name"]);
    assert_eq!(now["outputs"], before["outputs"]);
    assert_eq!(now["locked"], false);
    assert_eq!(now["assistant"]["allowed"], true);
    assert!(!dir.join("Shows/Other.cmdmx.json").exists());

    // A copy may be saved.
    send(&mut bot, json!({"cmd": "show.save_copy", "name": "Copy"}));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("Shows/Copy.cmdmx.json").exists() {
        assert!(Instant::now() < deadline, "show.save_copy wrote no file");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn ast_07_an_assistant_change_is_an_undo_step_and_logged_once() {
    let dir = folder("07-undo");
    let port = free_port();
    let (_daemon, log) = daemon_logged(&dir, port);
    let mut app = connect(port);
    let before = recv(&mut app);
    let (mut bot, _) = assistant(port);
    allow(&mut app, true);
    saw_assistant(&mut bot, true, 1);
    let fixture = before["fixtures"][0]["id"].clone();

    // A command the engine refuses changed nothing, so it is not logged (found in the AST-09 run).
    send(
        &mut bot,
        json!({"cmd": "programmer.command", "tokens": ["+", "3"]}),
    );
    until(&mut bot, "the refusal", |m| m["type"] == "warning");
    send(
        &mut bot,
        json!({"cmd": "programmer.select", "fixture": fixture}),
    );
    send(&mut bot, json!({"cmd": "group.record", "group": 12}));
    // The group and its undo step, in either order.
    let (mut group, mut step) = (false, false);
    while !(group && step) {
        let m = until(&mut app, "the group and its undo step", |m| {
            m["type"] == "groups" || m["type"] == "undo"
        });
        if m["type"] == "undo" {
            assert_eq!(m["by"], "assistant", "IPC-31: {m}");
        }
        group |= m["type"] == "groups"
            && m["groups"]
                .as_array()
                .is_some_and(|g| g.iter().any(|g| g["id"] == 12));
        step |= m["type"] == "undo" && !m["undo"].is_null();
    }

    // The operator steps back through it.
    send(&mut app, json!({"cmd": "undo"}));
    until(&mut app, "the group gone", |m| {
        m["type"] == "groups"
            && m["groups"]
                .as_array()
                .is_some_and(|g| g.iter().all(|g| g["id"] != 12))
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let lines = log.lock().unwrap().clone();
        let records: Vec<_> = lines
            .iter()
            .filter(|l| l.starts_with("assistant: group.record"))
            .collect();
        if records.len() == 1 {
            assert!(records[0].contains("12"), "{}", records[0]);
            // The app's undo is not an assistant change.
            assert!(!lines.iter().any(|l| l.starts_with("assistant: undo")));
            assert!(
                !lines
                    .iter()
                    .any(|l| l.starts_with("assistant: programmer.command")),
                "a refused command was logged: {lines:?}"
            );
            break;
        }
        assert!(records.len() < 2, "logged twice: {records:?}");
        assert!(Instant::now() < deadline, "no log line: {lines:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn ast_07_a_flood_of_1000_commands_in_one_second_leaves_every_tick_on_time() {
    let dir = folder("07-flood");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    let (mut bot, _) = assistant(port);
    allow(&mut app, true);
    saw_assistant(&mut bot, true, 1);

    let flood = std::thread::spawn(move || {
        let start = Instant::now();
        for i in 0..1000u32 {
            let level = f64::from(i % 100) / 100.0;
            send(&mut bot, json!({"cmd": "grand_master.set", "level": level}));
            let due = start + Duration::from_millis(u64::from(i));
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
        }
        send(&mut bot, json!({"cmd": "grand_master.set", "level": 0.33}));
        bot
    });

    // The app asks the tick every 50 ms during the flood; every answer comes within a few ticks.
    // FIX-42: `update.targets` is answered by the tick itself; `show.report` wrote a file off the tick,
    // so its answer timed the disk under CI load, not the tick.
    let mut worst = Duration::ZERO;
    let mut last = None;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1100) {
        let asked = Instant::now();
        send(&mut app, json!({"cmd": "update.targets"}));
        loop {
            let m = recv(&mut app);
            if m["type"] == "grand_master" {
                last = m["level"].as_f64();
            }
            if m["type"] == "update.targets" {
                break;
            }
        }
        worst = worst.max(asked.elapsed());
        std::thread::sleep(Duration::from_millis(50));
    }
    let _bot = flood.join().unwrap();
    assert!(
        worst < Duration::from_millis(250),
        "slowest answer {worst:?}"
    );
    if last != Some(0.33) {
        until(&mut app, "the last level", |m| {
            m["type"] == "grand_master" && m["level"].as_f64() == Some(0.33)
        });
    }
}

#[test]
fn ast_05_test_ports_stay_below_the_ephemeral_range() {
    // FIX-38: a few dozen ports above the highest base must stay below 32 768.
    let highest = (0..10_000).map(port_base).max().unwrap_or(0);
    assert!(
        highest + 100 < 32_768,
        "port base {highest} reaches the ephemeral range"
    );
}
