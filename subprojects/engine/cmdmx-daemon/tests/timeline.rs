//! Timelines on the wire (`specs/modules/timeline.md` TML-35, `ipc.md` IPC-78, the count of IPC-54).
//! Runs the real binary on a temp `HOME` and `--show-dir`, every output off, on the demo show. What
//! a timeline does is in `cmdmx-core/tests/timeline_*.rs`.
//!
//! Wire these tests fix; every time in these messages is in whole milliseconds, as in the show file:
//! - The playback entry of a timeline has `timeline {length, tracks: [{playback, clips?: [{id, start,
//!   points: [[ms, level], …]}], cues?: [{id, time, cue?}]}], markers?: [{time, name}], grid?: {bpm,
//!   first_beat}, at_end}`; other playbacks have no such key.
//! - Edits: `timeline.create {page?, slot?, name?}`, `timeline.set {id, length?, grid?: {…}|null,
//!   at_end?}`, `timeline.track {id, playback, on}`, `timeline.put {id, items}` with items `{playback,
//!   id?, start, points}` (a clip) or `{playback, id?, time, cue?}` (a cue event, without `cue`
//!   *off*), `timeline.remove {id, items: [item ids]}`, `timeline.move {id, items: [item ids], by}`,
//!   `timeline.markers {id, markers}`.
//! - Live: `timeline.play|pause|stop {id}`, `timeline.seek {id, to}`, `timeline.mute {id, playback,
//!   on}`; Release is `playback.release`, the Go block `cuelist.*`.
//! - The snapshot key `timeline_positions: [{id, position, running, muted: [playback ids]}]`, one per
//!   timeline, and the delta `timeline_position` with the same keys: at once when `running` or
//!   `muted` changes or the position moves while it does not run, else at most 10 a second.
//!   `recording` (TLB-04) and `clock` (TLB-07) are not there yet.
//! - `usage {playback}` answers also `places` and `timelines` (TML-03); `usage {playback, cues: [n,
//!   …]}` the same for events on these cues, with `cues` as asked.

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
    let dir = std::env::temp_dir().join(format!("cmdmx-timeline-{test}-{}", std::process::id()));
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

const LOCKED: &str = "Console is locked";

/// Sends and waits for the list delta and the undo step that goes with it; "" for `label` when the
/// step before it has the same one, as then no `undo` delta comes (IPC-31).
fn edit(ws: &mut WebSocket<TcpStream>, cmd: Value, label: &str) -> Value {
    send(ws, cmd);
    let (mut list, mut step) = (None, label.is_empty());
    while list.is_none() || !step {
        let m = until(ws, label, |m| {
            assert_ne!(m["type"], "warning", "{m}");
            m["type"] == "playbacks" || m["type"] == "undo"
        });
        if m["type"] == "undo" {
            step |= m["undo"] == label;
        } else {
            list = Some(m["playbacks"].clone());
        }
    }
    list.unwrap()
}

fn entry(playbacks: &Value, id: &Value) -> Value {
    let all = playbacks.as_array().unwrap();
    all.iter().find(|p| p["id"] == *id).unwrap().clone()
}

/// A new timeline on 9.1 with the first two looks of the demo show on it.
fn with_timeline(app: &mut WebSocket<TcpStream>, snap: &Value) -> (Value, Value, Value) {
    let looks: Vec<Value> = (snap["playbacks"].as_array().unwrap().iter())
        .filter(|p| p["cues"].as_array().is_some_and(|c| c.len() == 1) && p["master"].is_null())
        .map(|p| p["id"].clone())
        .collect();
    let list = edit(
        app,
        json!({"cmd": "timeline.create", "page": 9, "slot": 1, "name": "Opening"}),
        "New timeline",
    );
    let id = (list.as_array().unwrap().iter())
        .find(|p| p["kind"] == "Timeline")
        .unwrap()["id"]
        .clone();
    let items = json!([
        {"playback": looks[0], "start": 0, "points": [[0, 1.0], [20_000, 1.0]]},
        {"playback": looks[1], "start": 30_000, "points": [[0, 0.0], [1_500, 0.8], [9_000, 0.0]]}
    ]);
    edit(
        app,
        json!({"cmd": "timeline.put", "id": id, "items": items}),
        "Edit timeline",
    );
    (id, looks[0].clone(), looks[1].clone())
}

fn position(ws: &mut WebSocket<TcpStream>, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    until(ws, what, |m| m["type"] == "timeline_position" && pred(m))
}

#[test]
fn ipc_78_a_timeline_is_built_on_the_wire_one_undo_step_each() {
    let (_d, port, mut app, snap) = start("edits");
    assert_eq!(snap["timeline_positions"], json!([]));
    let all = snap["playbacks"].as_array().unwrap();
    assert!(all.iter().all(|p| p.get("timeline").is_none()));
    let (id, a, b) = with_timeline(&mut app, &snap);

    let fresh = fresh_snapshot(port);
    let pb = entry(&fresh["playbacks"], &id);
    assert_eq!(
        (&pb["page"], &pb["slot"], &pb["legend"]),
        (&json!(9), &json!(1), &json!("Opening"))
    );
    assert_eq!(pb["cues"], json!([]));
    let t = &pb["timeline"];
    assert_eq!(
        (&t["length"], &t["at_end"]),
        (&json!(180_000), &json!("Hold"))
    );
    assert_eq!(t["tracks"][0]["playback"], a);
    assert_eq!(t["tracks"][1]["playback"], b);
    let clip = &t["tracks"][1]["clips"][0];
    assert_eq!(clip["start"], 30_000);
    assert_eq!(clip["points"][0], json!([0, 0.0]));
    assert_eq!(clip["points"][2], json!([9_000, 0.0]));
    assert!(t.get("next_id").is_none(), "not the client's business");
    assert_eq!(
        fresh["timeline_positions"],
        json!([{"id": id, "position": 0, "running": false, "muted": []}])
    );

    let item = clip["id"].clone();
    let get = |list: &Value| entry(list, &id)["timeline"].clone();
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.move", "id": id, "items": [item], "by": -500}),
        "Move on timeline",
    );
    assert_eq!(get(&l)["tracks"][1]["clips"][0]["start"], 29_500);
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "length": 225_000, "at_end": "Loop", "grid": {"bpm": 120.0, "first_beat": 250}}),
        "Timeline options",
    );
    assert_eq!(get(&l)["length"], 225_000);
    assert_eq!(get(&l)["at_end"], "Loop");
    assert_eq!(get(&l)["grid"], json!({"bpm": 120.0, "first_beat": 250}));
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "grid": null}),
        "",
    );
    assert!(get(&l).get("grid").is_none());
    assert_eq!(get(&l)["length"], 225_000);
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.markers", "id": id, "markers": [{"time": 1_000, "name": "Intro"}]}),
        "Timeline markers",
    );
    assert_eq!(
        get(&l)["markers"],
        json!([{"time": 1_000, "name": "Intro"}])
    );
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.remove", "id": id, "items": [item]}),
        "Remove from timeline",
    );
    assert!(get(&l)["tracks"][1].get("clips").is_none());
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.track", "id": id, "playback": b, "on": false}),
        "Remove track",
    );
    assert_eq!(get(&l)["tracks"].as_array().unwrap().len(), 1);
    edit(
        &mut app,
        json!({"cmd": "timeline.track", "id": id, "playback": b, "on": true}),
        "Add track",
    );

    send(&mut app, json!({"cmd": "undo"}));
    let l = until(&mut app, "the track gone again", |m| {
        m["type"] == "playbacks"
    });
    assert_eq!(get(&l["playbacks"])["tracks"].as_array().unwrap().len(), 1);
}

#[test]
fn ipc_78_a_drag_is_one_undo_step() {
    let (_d, port, mut app, snap) = start("drag");
    let (id, _, _) = with_timeline(&mut app, &snap);
    let item = entry(&fresh_snapshot(port)["playbacks"], &id)["timeline"]["tracks"][1]["clips"][0]
        ["id"]
        .clone();
    for _ in 0..10 {
        send(
            &mut app,
            json!({"cmd": "timeline.move", "id": id, "items": [item], "by": 100}),
        );
    }
    let start = |m: &Value| {
        entry(&m["playbacks"], &id)["timeline"]["tracks"][1]["clips"][0]["start"].clone()
    };
    until(&mut app, "the last place", |m| {
        m["type"] == "playbacks" && start(m) == 31_000
    });
    send(&mut app, json!({"cmd": "undo"}));
    let m = until(&mut app, "back", |m| m["type"] == "playbacks");
    assert_eq!(start(&m), 30_000);
}

#[test]
fn ipc_78_transport_is_live_and_the_position_comes_ten_times_a_second() {
    let (_d, port, mut app, snap) = start("transport");
    let (id, a, b) = with_timeline(&mut app, &snap);
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    let on =
        |m: &Value, p: &Value| m["type"] == "playback" && m["id"] == *p && m["state"] == "active";
    until(&mut app, "the look at 0", |m| {
        assert_ne!(m["type"], "undo", "Play is no undo step: {m}");
        on(m, &a)
    });
    position(&mut app, "running", |m| {
        m["running"] == true && m["position"].as_u64().unwrap() > 200
    });
    let started = Instant::now();
    let mut seen = 0;
    while started.elapsed() < Duration::from_secs(2) {
        position(&mut app, "on it goes", |m| m["running"] == true);
        seen += 1;
    }
    assert!((15..=22).contains(&seen), "{seen} positions in 2 s");

    send(
        &mut app,
        json!({"cmd": "timeline.mute", "id": id, "playback": b, "on": true}),
    );
    position(&mut app, "muted", |m| m["muted"] == json!([b]));
    send(
        &mut app,
        json!({"cmd": "timeline.mute", "id": id, "playback": b, "on": false}),
    );
    send(
        &mut app,
        json!({"cmd": "timeline.seek", "id": id, "to": 33_000}),
    );
    until(&mut app, "the look at 33 s", |m| {
        on(m, &b) && m["level"].as_f64().unwrap() > 0.6
    });
    send(&mut app, json!({"cmd": "timeline.pause", "id": id}));
    let at = position(&mut app, "paused", |m| m["running"] == false);
    assert!(
        (33_000..34_500).contains(&at["position"].as_u64().unwrap()),
        "{at}"
    );
    send(&mut app, json!({"cmd": "timeline.stop", "id": id}));
    position(&mut app, "at the start", |m| m["position"] == 0);

    send(&mut app, json!({"cmd": "cuelist.connect", "id": id}));
    send(&mut app, json!({"cmd": "cuelist.go"}));
    position(&mut app, "Go plays", |m| m["running"] == true);
    let now = fresh_snapshot(port);
    assert_eq!(now["connected"], id);
    assert_eq!(now["timeline_positions"][0]["running"], true);
    send(&mut app, json!({"cmd": "playback.release", "id": id}));
    position(&mut app, "released", |m| {
        m["running"] == false && m["position"] == 0
    });
}

/// FIX-135: the jump changes 64 playbacks in one tick, a delta each; a client that reads keeps up.
#[test]
fn ipc_07_a_jump_in_a_timeline_of_64_tracks_keeps_a_reading_client() {
    let (_d, port, mut app, snap) = start("wide-jump");
    let (id, a, _) = with_timeline(&mut app, &snap);
    let all = fresh_snapshot(port)["playbacks"].clone();
    // Room for 64: only the timeline and one look stay.
    let others: Vec<Value> = (all.as_array().unwrap().iter())
        .map(|p| p["id"].clone())
        .filter(|p| *p != id && *p != a)
        .collect();
    let list = edit(
        &mut app,
        json!({"cmd": "playback.delete", "ids": others}),
        "",
    );
    let at = |p: &Value| (p["page"].as_u64().unwrap(), p["slot"].as_u64().unwrap());
    let taken: Vec<(u64, u64)> = list.as_array().unwrap().iter().map(at).collect();
    let free = (1..=10).flat_map(|page| (1..=8).map(move |slot| (page, slot)));
    let mut tracks: Vec<Value> = Vec::new();
    for h in free.filter(|h| !taken.contains(h)).take(64) {
        let list = edit(
            &mut app,
            json!({"cmd": "playback.copy", "id": a, "to": {"page": h.0, "slot": h.1}}),
            "",
        );
        let copy = list.as_array().unwrap().iter().find(|p| at(p) == h);
        tracks.push(copy.unwrap()["id"].clone());
    }
    assert_eq!(tracks.len(), 64);
    edit(
        &mut app,
        json!({"cmd": "timeline.track", "id": id, "playback": a, "on": false}),
        "",
    );
    let items: Vec<Value> = (tracks.iter())
        .map(|p| json!({"playback": p, "start": 60_000, "points": [[0, 1.0], [30_000, 1.0]]}))
        .collect();
    edit(
        &mut app,
        json!({"cmd": "timeline.put", "id": id, "items": items}),
        "Edit timeline",
    );
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    position(&mut app, "running", |m| m["running"] == true);
    // To and fro, as a dragged playhead: each jump turns all 64 on or off.
    for _ in 0..5 {
        for (to, state) in [(70_000, "active"), (1_000, "off")] {
            send(
                &mut app,
                json!({"cmd": "timeline.seek", "id": id, "to": to}),
            );
            let mut left = tracks.clone();
            while !left.is_empty() {
                let m = until(&mut app, state, |m| {
                    m["type"] == "playback" && m["state"] == state
                });
                left.retain(|p| *p != m["id"]);
            }
        }
    }
}

#[test]
fn ipc_78_a_refusal_is_one_warning_and_a_broken_command_an_error() {
    let (_d, port, mut app, snap) = start("refused");
    let (id, a, _) = with_timeline(&mut app, &snap);
    let before = entry(&fresh_snapshot(port)["playbacks"], &id);
    for cmd in [
        json!({"cmd": "timeline.set", "id": id, "length": 100}),
        json!({"cmd": "timeline.track", "id": id, "playback": id, "on": true}),
        json!({"cmd": "timeline.put", "id": id, "items": [{"playback": a, "time": 5, "cue": 1}]}),
        json!({"cmd": "timeline.remove", "id": id, "items": [999]}),
        json!({"cmd": "timeline.play", "id": a}),
        json!({"cmd": "timeline.seek", "id": id, "to": 999_999}),
    ] {
        send(&mut app, cmd.clone());
        until(&mut app, &cmd.to_string(), |m| m["type"] == "warning");
    }
    for cmd in [
        json!({"cmd": "timeline.put", "id": id, "items": [{"playback": a}]}),
        json!({"cmd": "timeline.put", "id": id, "items": "x"}),
        json!({"cmd": "timeline.set", "id": id, "at_end": "Explode"}),
        json!({"cmd": "timeline.move", "id": id, "items": [1]}),
        json!({"cmd": "timeline.nonsense", "id": id}),
    ] {
        send(&mut app, cmd.clone());
        until(&mut app, &cmd.to_string(), |m| m["type"] == "error");
    }
    assert_eq!(entry(&fresh_snapshot(port)["playbacks"], &id), before);
}

#[test]
fn ipc_78_the_lock_refuses_them_all_and_a_running_one_goes_on() {
    let (_d, _port, mut app, snap) = start("lock");
    let (id, a, _) = with_timeline(&mut app, &snap);
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    position(&mut app, "running", |m| m["running"] == true);
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    for cmd in [
        json!({"cmd": "timeline.create"}),
        json!({"cmd": "timeline.set", "id": id, "length": 5_000}),
        json!({"cmd": "timeline.track", "id": id, "playback": a, "on": false}),
        json!({"cmd": "timeline.put", "id": id, "items": []}),
        json!({"cmd": "timeline.remove", "id": id, "items": [1]}),
        json!({"cmd": "timeline.move", "id": id, "items": [1], "by": 5}),
        json!({"cmd": "timeline.markers", "id": id, "markers": []}),
        json!({"cmd": "timeline.play", "id": id}),
        json!({"cmd": "timeline.pause", "id": id}),
        json!({"cmd": "timeline.stop", "id": id}),
        json!({"cmd": "timeline.seek", "id": id, "to": 0}),
        json!({"cmd": "timeline.mute", "id": id, "playback": a, "on": true}),
    ] {
        send(&mut app, cmd);
        saw_warning(&mut app, LOCKED);
    }
    let now = position(&mut app, "it goes on", |m| m["running"] == true)["position"].as_u64();
    position(&mut app, "and on", |m| {
        m["running"] == true && m["position"].as_u64() > now
    });
}

#[test]
fn ipc_78_an_assistant_may_build_one_but_not_touch_the_timecode() {
    let (_d, port, mut app, _) = start("assistant");
    let mut bot = connect(port);
    recv(&mut bot);
    send(&mut bot, json!({"cmd": "hello", "client": "assistant"}));
    send(&mut app, json!({"cmd": "assistant.allow", "on": true}));
    until(&mut bot, "allowed", |m| {
        m["type"] == "assistant" && m["allowed"] == true
    });
    send(&mut bot, json!({"cmd": "timecode.set", "follow": true}));
    saw_warning(&mut bot, CANNOT);
    send(&mut bot, json!({"cmd": "timeline.create", "name": "Bot"}));
    until(&mut app, "the assistant's timeline", |m| {
        m["type"] == "playbacks"
            && m["playbacks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["legend"] == "Bot")
    });
}

#[test]
fn tml_03_usage_counts_the_places_on_timelines() {
    let (_d, _port, mut app, snap) = start("usage");
    let (id, a, _) = with_timeline(&mut app, &snap);
    edit(
        &mut app,
        json!({"cmd": "timeline.put", "id": id, "items": [{"playback": a, "start": 50_000, "points": [[0, 1.0], [10, 1.0]]}]}),
        "",
    );
    send(&mut app, json!({"cmd": "usage", "playback": a}));
    let m = until(&mut app, "usage", |m| m["type"] == "usage");
    assert_eq!((&m["places"], &m["timelines"]), (&json!(2), &json!(1)));
    // The form with `cues` is in `ipc.rs`: the demo show has no list.
}

#[test]
fn tml_04_a_timeline_is_in_the_file_after_a_restart() {
    let dir = folder("restart");
    let port = free_port();
    let first = daemon(&dir, port);
    let mut app = connect(port);
    let snap = recv(&mut app);
    let (id, _, _) = with_timeline(&mut app, &snap);
    let before = entry(&fresh_snapshot(port)["playbacks"], &id)["timeline"].clone();
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    position(&mut app, "running", |m| m["running"] == true);
    let saved = || {
        let files = std::fs::read_dir(dir.join("Shows")).unwrap();
        let mut shows =
            files.filter_map(|f| f.ok().and_then(|f| std::fs::read_to_string(f.path()).ok()));
        shows.any(|t| t.contains("30000") && t.contains("\"Timeline\""))
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while !saved() {
        assert!(Instant::now() < deadline, "never saved");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(first);
    let port = free_port();
    let _second = daemon(&dir, port);
    let snap = fresh_snapshot(port);
    assert_eq!(entry(&snap["playbacks"], &id)["timeline"], before);
    assert_eq!(
        snap["timeline_positions"][0]["running"], false,
        "nothing starts by itself"
    );
}

// ---- TML-15: the song ------------------------------------------------------------------------

/// The daemon of `daemon` with the fake helper in `mode` beside it.
fn daemon_with_helper(dir: &Path, port: u16, mode: &str) -> Daemon {
    use std::os::unix::fs::PermissionsExt;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-media.py");
    let helper = dir.join("helper.sh");
    let text = format!("#!/bin/sh\nexec {script:?} --fake {mode:?} \"$@\"\n");
    std::fs::write(&helper, text).unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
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
            .arg("--media-helper")
            .arg(&helper)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

#[test]
fn tml_15_a_file_dropped_on_a_timeline_is_imported_and_is_its_song_in_one_step() {
    let dir = folder("song");
    let port = free_port();
    let _daemon = daemon_with_helper(&dir, port, "ok");
    let mut app = connect(port);
    let snap = recv(&mut app);
    let (id, _, _) = with_timeline(&mut app, &snap);
    assert!(entry(&fresh_snapshot(port)["playbacks"], &id)["timeline"]
        .get("song")
        .is_none());
    let file = dir.join("Opening.wav");
    std::fs::write(&file, b"sound").unwrap();
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, b"x").unwrap();
    send(
        &mut app,
        json!({"cmd": "media.import", "paths": [notes, file], "timeline": id}),
    );
    let m = until(&mut app, "the song", |m| {
        m["type"] == "playbacks" && entry(&m["playbacks"], &id)["timeline"]["song"].is_number()
    });
    let t = entry(&m["playbacks"], &id)["timeline"].clone();
    assert_eq!(t["length"], 12_500, "the song's own length");
    assert!(t.get("length_typed").is_none(), "not the client's business");
    let fresh = fresh_snapshot(port);
    let media = &fresh["media"][0];
    assert_eq!(
        (&media["kind"], &media["id"]),
        (&json!("Audio"), &t["song"])
    );
    assert_eq!(media["users"][0]["kind"], "Timeline");
    assert_eq!(media["users"][0]["playback"], id);

    send(&mut app, json!({"cmd": "undo"}));
    until(&mut app, "back", |m| {
        m["type"] == "playbacks"
            && entry(&m["playbacks"], &id)["timeline"]
                .get("song")
                .is_none()
    });
    assert_eq!(fresh_snapshot(port)["media"], json!([]), "one step");
    send(&mut app, json!({"cmd": "redo"}));
    until(&mut app, "the song again", |m| {
        m["type"] == "playbacks" && entry(&m["playbacks"], &id)["timeline"]["song"].is_number()
    });

    let l = edit(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "song": null}),
        "Timeline options",
    );
    assert!(entry(&l, &id)["timeline"].get("song").is_none());
    let l = edit(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "song": t["song"]}),
        "",
    );
    assert_eq!(entry(&l, &id)["timeline"]["song"], t["song"]);
    send(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "song": 99}),
    );
    until(&mut app, "refused", |m| m["type"] == "warning");
    send(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "song": "x"}),
    );
    until(&mut app, "not a number", |m| m["type"] == "error");
}

#[test]
fn tml_15_a_song_for_a_timeline_that_is_gone_is_still_imported() {
    let dir = folder("song-gone");
    let port = free_port();
    let _daemon = daemon_with_helper(&dir, port, "ok");
    let mut app = connect(port);
    recv(&mut app);
    let file = dir.join("Opening.wav");
    std::fs::write(&file, b"sound").unwrap();
    send(
        &mut app,
        json!({"cmd": "media.import", "paths": [file], "timeline": 999}),
    );
    until(&mut app, "the warning", |m| m["type"] == "warning");
    let deadline = Instant::now() + Duration::from_secs(5);
    while fresh_snapshot(port)["media"] == json!([]) {
        assert!(Instant::now() < deadline, "never imported");
    }
}

#[test]
fn tml_15_a_song_that_comes_in_after_another_show_was_opened_is_not_put_on_its_timeline() {
    let dir = folder("song-late");
    let port = free_port();
    let _daemon = daemon_with_helper(&dir, port, "ok;slow=2");
    let mut app = connect(port);
    let snap = recv(&mut app);
    let (id, _, _) = with_timeline(&mut app, &snap);
    let file = dir.join("Opening.wav");
    std::fs::write(&file, b"sound").unwrap();
    send(
        &mut app,
        json!({"cmd": "media.import", "paths": [file], "timeline": id}),
    );
    // A copy under another name: the same ids, another show.
    send(&mut app, json!({"cmd": "show.save_as", "name": "Other"}));
    until(&mut app, "the other show", |m| m["type"] == "snapshot");
    until(&mut app, "the warning", |m| {
        m["type"] == "warning" && m["message"].as_str().unwrap().contains("without a song")
    });
    let fresh = fresh_snapshot(port);
    assert!(entry(&fresh["playbacks"], &id)["timeline"]
        .get("song")
        .is_none());
}

// ---- TML-16..19, 27: the sound helper under the real daemon --------------------------------------

/// A daemon with `fake-sound.py` in `options`, and a timeline of a minute with an imported song.
/// Its log of what the helper was told is `dir/log`.
fn with_sound(test: &str, options: &str) -> (Daemon, PathBuf, u16, WebSocket<TcpStream>, Value) {
    let dir = folder(test);
    let port = free_port();
    let mode = format!("sound;log={};{options}", dir.join("log").display());
    let daemon = daemon_with_helper(&dir, port, &mode);
    let mut app = connect(port);
    let snap = recv(&mut app);
    assert_eq!(
        snap["timecode"],
        json!({"output": null, "offset": 0, "outputs": [], "sound": "off", "why": null})
    );
    let (id, _, _) = with_timeline(&mut app, &snap);
    edit(
        &mut app,
        json!({"cmd": "timeline.set", "id": id, "length": 60_000}),
        "Timeline options",
    );
    let file = dir.join("Opening.wav");
    std::fs::write(&file, b"sound").unwrap();
    send(
        &mut app,
        json!({"cmd": "media.import", "paths": [file], "timeline": id}),
    );
    until(&mut app, "the helper", |m| {
        m["type"] == "timecode" && m["sound"] == "ready"
    });
    (daemon, dir, port, app, id)
}

fn told(dir: &Path, op: &str) -> Vec<Value> {
    (std::fs::read_to_string(dir.join("log")).unwrap_or_default())
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|m| m["op"] == op)
        .collect()
}

#[test]
fn tml_16_play_on_the_wire_plays_the_song() {
    let (_d, dir, _port, mut app, id) = with_sound("plays", "");
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    until(&mut app, "playing", |m| {
        m["type"] == "timecode" && m["sound"] == "playing"
    });
    let play = told(&dir, "play");
    assert_eq!(play.len(), 1);
    let path = PathBuf::from(play[0]["path"].as_str().unwrap());
    assert!(path.is_absolute() && path.is_file(), "{path:?}");
    send(&mut app, json!({"cmd": "playback.release", "id": id}));
    until(&mut app, "silent again", |m| {
        m["type"] == "timecode" && m["sound"] == "ready"
    });
    assert_eq!(told(&dir, "stop").len(), 1);
}

#[test]
fn tml_17_positions_keep_coming_while_the_helper_hangs_and_dies() {
    for fault in ["hang=0.5", "die=0.5"] {
        let (_d, _dir, _port, mut app, id) = with_sound(&fault[..4], fault);
        send(&mut app, json!({"cmd": "timeline.play", "id": id}));
        position(&mut app, "running", |m| m["running"] == true);
        let started = Instant::now();
        let first = position(&mut app, "on", |m| m["running"] == true)["position"]
            .as_f64()
            .unwrap();
        let (mut last, mut seen) = (first, 0);
        while started.elapsed() < Duration::from_secs(4) {
            let p = position(&mut app, "on", |m| m["running"] == true)["position"]
                .as_f64()
                .unwrap();
            assert!(
                (20.0..400.0).contains(&(p - last)),
                "{fault}: {last} to {p}"
            );
            (last, seen) = (p, seen + 1);
        }
        assert!(seen > 25, "{fault}: {seen} positions in 4 s");
        assert!(
            (3_700.0..4_500.0).contains(&(last - first)),
            "{fault}: {first} to {last}"
        );
    }
}

#[test]
fn tml_18_the_output_and_offset_are_set_on_the_wire_and_kept_on_this_mac() {
    let (first, dir, port, mut app, _) = with_sound("settings", "");
    let outputs = fresh_snapshot(port)["timecode"]["outputs"].clone();
    assert_eq!(outputs[1], json!({"uid": "usb", "name": "USB Interface"}));
    send(
        &mut app,
        json!({"cmd": "timecode.set", "output": outputs[1], "offset": -120}),
    );
    until(&mut app, "set", |m| {
        assert_ne!(m["type"], "undo", "no undo step");
        m["type"] == "timecode" && m["offset"] == -120 && m["output"] == outputs[1]
    });
    send(&mut app, json!({"cmd": "timecode.set", "offset": 501}));
    until(&mut app, "too much", |m| m["type"] == "warning");
    for cmd in [
        json!({"cmd": "timecode.set"}),
        json!({"cmd": "timecode.set", "offset": "x"}),
        json!({"cmd": "timecode.set", "offset": 1.5}),
        json!({"cmd": "timecode.set", "output": "usb"}),
        json!({"cmd": "timecode.set", "output": {"uid": ""}}),
        json!({"cmd": "timecode.set", "follow": true}),
        json!({"cmd": "timecode.nonsense"}),
    ] {
        send(&mut app, cmd.clone());
        until(&mut app, &cmd.to_string(), |m| m["type"] == "error");
    }
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| m["type"] == "locked");
    send(&mut app, json!({"cmd": "timecode.set", "offset": 0}));
    saw_warning(&mut app, LOCKED);
    drop(first);
    let port = free_port();
    let _second = daemon_with_helper(&dir, port, "sound");
    let t = fresh_snapshot(port)["timecode"].clone();
    assert_eq!((&t["output"], &t["offset"]), (&outputs[1], &json!(-120)));
}

#[test]
fn tml_18_a_client_can_ask_for_the_outputs_without_a_song() {
    let dir = folder("devices");
    let port = free_port();
    let _daemon = daemon_with_helper(&dir, port, "sound");
    let mut app = connect(port);
    recv(&mut app);
    send(&mut app, json!({"cmd": "timecode.devices"}));
    until(&mut app, "the outputs", |m| {
        m["type"] == "timecode" && m["outputs"].as_array().is_some_and(|o| o.len() == 2)
    });
}

#[test]
fn tml_19_the_waveform_goes_to_the_asker() {
    let (_d, dir, port, mut app, _) = with_sound("waveform", "");
    let media = fresh_snapshot(port)["media"][0]["id"].clone();
    let mut other = connect(port);
    recv(&mut other);
    send(
        &mut other,
        json!({"cmd": "timeline.waveform", "media": media}),
    );
    let m = until(&mut other, "the waveform", |m| m["type"] == "waveform");
    assert_eq!(
        m,
        json!({"v": 1, "type": "waveform", "media": media, "per_second": 100.0, "peaks": "AAECAw=="})
    );
    assert!(dir.join("Shows/Caches/waveforms").is_dir());
    send(&mut other, json!({"cmd": "timeline.waveform", "media": 99}));
    let m = until(&mut other, "no such entry", |m| m["type"] == "waveform");
    assert_eq!(m["media"], 99);
    assert!(m["error"].is_string() && m.get("peaks").is_none(), "{m}");
    // The app never sees either.
    send(&mut app, json!({"cmd": "timecode.set", "offset": 5}));
    until(&mut app, "its own answer", |m| {
        assert_ne!(m["type"], "waveform");
        m["type"] == "timecode" && m["offset"] == 5
    });
}

#[test]
fn tml_27_a_restarted_engine_never_begins_to_play() {
    let (first, dir, _port, mut app, id) = with_sound("restarted", "");
    send(&mut app, json!({"cmd": "timeline.play", "id": id}));
    until(&mut app, "playing", |m| {
        m["type"] == "timecode" && m["sound"] == "playing"
    });
    let saved = || {
        let files = std::fs::read_dir(dir.join("Shows")).unwrap();
        (files.filter_map(|f| std::fs::read_to_string(f.ok()?.path()).ok()))
            .any(|t| t.contains("\"song\""))
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while !saved() {
        assert!(Instant::now() < deadline, "never saved");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(first); // killed: no goodbye
    std::fs::remove_file(dir.join("log")).unwrap();
    let port = free_port();
    let mode = format!("sound;log={}", dir.join("log").display());
    let _second = daemon_with_helper(&dir, port, &mode);
    let mut app = connect(port);
    let mut snap = recv(&mut app);
    if snap["timecode"]["sound"] != "ready" {
        snap = until(&mut app, "the helper", |m| {
            m["type"] == "timecode" && m["sound"] == "ready"
        });
    }
    std::thread::sleep(Duration::from_secs(1));
    assert!(told(&dir, "play").is_empty(), "{snap}");
    assert_eq!(
        fresh_snapshot(port)["timeline_positions"][0]["running"],
        false
    );
}
