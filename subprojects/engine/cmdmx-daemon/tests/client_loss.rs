//! Losing a client changes nothing but that connection (IPC-44, ADR-002): `specs/modules/ipc.md`.
//! The same for tablets on the Easy page (RMT-24, RMT-30): `specs/modules/remote.md`.
//!
//! Runs the real binary on a temp `HOME` and `--show-dir`, without sACN and serial, with the demo
//! show's Art-Net node pointed at `127.0.0.1` (OUT-04: the daemon sends from an ephemeral port, so
//! this test owns the protocol port on loopback). It starts twice (OUT-43): the first run has every
//! output off and only saves the node's target `127.0.0.1`; the second, with only Art-Net on,
//! reopens that show, so no frame can leave the loopback address. A client sets a live look, vanishes without a
//! close handshake, and the frames must run on unchanged; a new client must see the look.

#![cfg(unix)] // `libc` is a unix-only dependency
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// SIGTERM, then wait for the exit: REL-14 writes the show file on the way out.
fn sigterm_and_wait(daemon: &mut Child) {
    // SAFETY: kill(2) on our own child's pid.
    let pid = i32::try_from(daemon.id()).unwrap();
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(s) = daemon.try_wait().unwrap() {
            assert!(s.success(), "daemon exit: {s}");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "daemon did not exit within 5 s of SIGTERM"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Every node of the shows folder after the first run, checked before the second start: a show
/// that did not save, or a second node of the kind, can never send off the Mac (OUT-43).
fn saved_nodes(shows: &std::path::Path) -> Vec<Value> {
    std::fs::read_dir(shows)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".cmdmx.json"))
        .map(|p| serde_json::from_str::<Value>(&std::fs::read_to_string(p).unwrap()).unwrap())
        .filter_map(|show| show.pointer("/output/nodes")?.as_array().cloned())
        .flatten()
        .collect()
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn connect(port: u16) -> WebSocket<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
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

/// Reads messages until `pred` holds for one (an `error` or `warning` fails the test at once).
fn until(ws: &mut WebSocket<TcpStream>, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < deadline, "never saw {what}");
        let m = recv(ws);
        assert!(
            m["type"] != "error" && m["type"] != "warning",
            "while waiting for {what}: {m}"
        );
        if pred(&m) {
            return m;
        }
    }
}

/// Points the demo's first node of `kind` at `127.0.0.1` through `field`, waits until the edit
/// comes back, and returns the node's id. Called while every output is off (OUT-43).
fn loopback_node(ws: &mut WebSocket<TcpStream>, kind: &str, field: &str) -> Value {
    let snapshot = recv(ws);
    assert_eq!(snapshot["type"], "snapshot");
    let node = snapshot["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} node in {}", snapshot["outputs"]))["id"]
        .clone();
    send(
        ws,
        json!({"cmd": "output.edit", "id": node, field: "127.0.0.1"}),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < deadline, "the edit never came back");
        let m = recv(ws);
        let outputs = m["outputs"].as_array();
        if outputs.is_some_and(|o| o.iter().any(|n| n["id"] == node && n[field] == "127.0.0.1")) {
            break;
        }
    }
    node
}

/// One ArtDmx packet: (sequence, the 512 channels of universe 0:0:0).
fn art_dmx(socket: &UdpSocket) -> (u8, Vec<u8>) {
    let mut buf = [0u8; 600];
    loop {
        let n = socket.recv(&mut buf).expect("Art-Net frames stopped");
        // "Art-Net\0", OpDmx 0x5000 little-endian, port-address 0 at 14..16.
        if n >= 18
            && &buf[..8] == b"Art-Net\0"
            && buf[8..10] == [0x00, 0x50]
            && buf[14..16] == [0, 0]
        {
            let len = usize::from(u16::from_be_bytes([buf[16], buf[17]]));
            return (buf[12], buf[18..18 + len.min(n - 18)].to_vec());
        }
    }
}

/// Frames for `secs`: every frame equal to `look`, the sequence without a gap (1..=255, 0 never).
fn frames_hold(socket: &UdpSocket, look: &[u8], mut last: u8, secs: f64) -> (u8, usize) {
    let start = Instant::now();
    let mut count = 0;
    while start.elapsed().as_secs_f64() < secs {
        let (seq, data) = art_dmx(socket);
        let want = if last == 255 { 1 } else { last + 1 };
        assert_eq!(seq, want, "frame skipped after sequence {last}");
        assert_eq!(&data[..], look, "frame {seq} changed");
        last = seq;
        count += 1;
    }
    (last, count)
}

/// `127.0.0.1:6454`, shared with a wildcard socket on the same port if there is one (`olad`).
fn artnet_on_loopback() -> UdpSocket {
    // SAFETY: plain socket calls on a fresh fd; the fd is owned by the `UdpSocket` afterwards.
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
        assert!(fd >= 0, "socket");
        let socket = UdpSocket::from_raw_fd(fd);
        let on: libc::c_int = 1;
        let rc = libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_REUSEADDR,
            std::ptr::addr_of!(on).cast(),
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
        assert_eq!(rc, 0, "SO_REUSEADDR");
        let mut addr: libc::sockaddr_in = std::mem::zeroed();
        addr.sin_family = libc::AF_INET as libc::sa_family_t;
        addr.sin_port = 6454u16.to_be();
        addr.sin_addr.s_addr = u32::from(std::net::Ipv4Addr::LOCALHOST).to_be();
        let rc = libc::bind(
            fd,
            std::ptr::addr_of!(addr).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        );
        assert_eq!(rc, 0, "bind 127.0.0.1:6454 (a monitor running?)");
        socket
    }
}

/// UDP 6454 on loopback is one socket: the tests that read the frames run one after the other.
static FRAMES: Mutex<()> = Mutex::new(());

/// The daemon on the demo show with only Art-Net on, its node on `127.0.0.1`: started twice (OUT-43).
/// The folder, the IPC port and the node's id come with it.
fn on_loopback(test: &str, more: &[&str]) -> (Daemon, PathBuf, u16, Value) {
    let dir = std::env::temp_dir().join(format!("cmdmx-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // First run, every output off: save the node's target as 127.0.0.1 (OUT-43).
    let port = free_port();
    let mut first = Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            .env("HOME", &dir)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut setup = connect(port);
    let node = loopback_node(&mut setup, "artnet", "target");
    sigterm_and_wait(&mut first.0);
    let saved = saved_nodes(&dir.join("Shows"));
    assert!(
        saved
            .iter()
            .any(|n| n["id"] == node && n["target"] == "127.0.0.1"),
        "{saved:?}"
    );
    for n in saved
        .iter()
        .filter(|n| n["kind"] == "artnet" && n["enabled"] == true)
    {
        assert_eq!(n["target"], "127.0.0.1", "{n}");
    }

    // Second run, only Art-Net on: the show reopens with the node on 127.0.0.1.
    let port = free_port();
    let daemon = Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            // OUT-43: loopback
            .env("HOME", &dir)
            .args(["--no-sacn", "--no-serial", "--ipc-port", &port.to_string()])
            .args(more)
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(dir.join("stderr.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    (daemon, dir, port, node)
}

#[test]
fn ipc_44_killed_client_changes_nothing_and_a_new_client_sees_the_live_state() {
    let _one = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    let artnet = artnet_on_loopback();
    artnet
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let (_daemon, dir, port, node) = on_loopback("ipc44", &[]);

    // The first client: sets a live look.
    let mut app = connect(port);
    let snapshot = recv(&mut app);
    assert_eq!(snapshot["type"], "snapshot");
    let reopened = snapshot["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == node)
        .unwrap_or_else(|| panic!("node {node} gone from {}", snapshot["outputs"]));
    assert_eq!(reopened["target"], "127.0.0.1", "{reopened}");
    // A fader: playback 2 → dimmer 2 at channel 2 (IPC-09).
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": 2, "level": 0.6}),
    );
    // A cue list on page 9 slot 1 (free in the demo show): dimmer 4 at full in Q1, half in Q2.
    send(&mut app, json!({"cmd": "programmer.select", "fixture": 4}));
    send(
        &mut app,
        json!({"cmd": "programmer.set", "attribute": "Dimmer", "value": 1.0}),
    );
    send(
        &mut app,
        json!({"cmd": "playback.record", "page": 9, "slot": 1}),
    );
    send(
        &mut app,
        json!({"cmd": "programmer.set", "attribute": "Dimmer", "value": 0.5}),
    );
    send(
        &mut app,
        json!({"cmd": "playback.record", "page": 9, "slot": 1, "mode": "Append"}),
    );
    // Clear twice: the first deselects, the second empties the programmer (PRG clear precedence).
    send(&mut app, json!({"cmd": "programmer.clear"}));
    send(&mut app, json!({"cmd": "programmer.clear"}));
    let list = until(&mut app, "the recorded list with two cues", |m| {
        m["playbacks"].as_array().is_some_and(|p| {
            p.iter()
                .any(|p| p["cues"].as_array().is_some_and(|c| c.len() == 2))
        })
    })["playbacks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["cues"].as_array().is_some_and(|c| c.len() == 2))
        .unwrap()["id"]
        .clone();
    // The fader up fires the list at Q1 (CUE-16) and is its intensity master (CUE-15).
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": list, "level": 1.0}),
    );
    // The programmer: dimmer 3 at 40 %.
    send(&mut app, json!({"cmd": "programmer.select", "fixture": 3}));
    send(
        &mut app,
        json!({"cmd": "programmer.set", "attribute": "Dimmer", "value": 0.4}),
    );

    // Wait for the look on the wire (cue fades done), then take it as the reference.
    let deadline = Instant::now() + Duration::from_secs(10);
    let (mut last, look) = loop {
        assert!(Instant::now() < deadline, "the look never reached Art-Net");
        let (seq, data) = art_dmx(&artnet);
        if data.len() == 512 && data[1] == 153 && data[2] == 102 && data[3] == 255 {
            break (seq, data);
        }
    };
    (last, _) = frames_hold(&artnet, &look, last, 0.5);

    // Gone without a close frame: unread data in the socket makes the kernel reset it, as when
    // the app is killed with `kill -9`. The library thread's start-up lines and the once-a-second
    // channel-1 report can land at any moment (a full `vendor/qlcplus` takes seconds), so they
    // are not counted.
    let log_lines = || {
        std::fs::read_to_string(dir.join("stderr.log"))
            .unwrap()
            .lines()
            .filter(|l| !l.starts_with("library: ") && !l.starts_with("universe "))
            .count()
    };
    let before = log_lines();
    app.get_mut().shutdown(std::net::Shutdown::Both).unwrap();
    drop(app);

    let (last, count) = frames_hold(&artnet, &look, last, 2.0);
    assert!(
        count >= 72,
        "{count} frames in 2 s, expected 40 Hz (OUT-03)"
    );
    assert!(
        log_lines() <= before + 1,
        "more than one log line for the lost client"
    );

    // A new client sees the live state.
    let mut again = connect(port);
    let snap = recv(&mut again);
    assert_eq!(snap["type"], "snapshot");
    let playback = |id: &Value| {
        snap["playbacks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| &p["id"] == id)
            .unwrap_or_else(|| panic!("playback {id} missing from {}", snap["playbacks"]))
            .clone()
    };
    let fader = playback(&json!(2));
    assert!(
        (fader["level"].as_f64().unwrap() - 0.6).abs() < 1e-6,
        "{fader}"
    );
    assert_eq!(fader["state"], "active", "{fader}");
    let cues = playback(&list);
    assert_eq!(cues["cue"]["current"], 1.0, "{cues}");
    assert_eq!(
        snap["programmer"]["in_programmer"],
        json!([3]),
        "{}",
        snap["programmer"]
    );
    assert_eq!(
        snap["programmer"]["selection"],
        json!([3]),
        "{}",
        snap["programmer"]
    );

    // And the new client changed nothing either.
    frames_hold(&artnet, &look, last, 0.5);
    let _ = std::fs::remove_dir_all(&dir);
}

const EASY: &str = "zondag2026";

/// The Easy page switched on; its port.
fn easy_on(ws: &mut WebSocket<TcpStream>) -> u16 {
    let port = free_port();
    send(
        ws,
        json!({"cmd": "remote.set_easy", "password": EASY, "port": port}),
    );
    until(ws, "the Easy page on", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["on"] == true
    });
    port
}

/// A tablet on the Easy page, logged in: the socket, the last beat and `rev` (RMT-20, 21).
fn tablet(port: u16) -> (WebSocket<TcpStream>, u64, u64) {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut req = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    let origin = format!("http://127.0.0.1:{port}");
    req.headers_mut().insert("Origin", origin.parse().unwrap());
    let mut ws = tungstenite::client(req, stream).unwrap().0;
    send(
        &mut ws,
        json!({"cmd": "login", "page": "easy", "password": EASY}),
    );
    let (mut beat, mut rev) = (0, 0);
    while beat == 0 || rev == 0 {
        let m = recv(&mut ws);
        beat = m["n"].as_u64().unwrap_or(beat);
        rev = m["rev"].as_u64().unwrap_or(rev);
    }
    (ws, beat, rev)
}

/// RMT-24: a tablet killed in the middle of a drag: its last level holds and the frames go on.
#[test]
fn rmt_24_a_tablet_killed_in_a_drag_leaves_its_last_level() {
    let _one = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    let artnet = artnet_on_loopback();
    artnet
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let (_daemon, dir, port, _) = on_loopback("rmt24", &[]);
    let mut app = connect(port);
    recv(&mut app);
    // Playback 2 is dimmer 2 at full (IPC-09); the drag is on the Grand Master tile.
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": 2, "level": 1.0}),
    );
    let (mut ws, beat, rev) = tablet(easy_on(&mut app));
    for n in 1..=10 {
        let level = 1.0 - f64::from(n) * 0.06;
        send(
            &mut ws,
            json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": level, "beat": beat, "rev": rev}),
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    until(&mut app, "the last level", |m| {
        m["type"] == "grand_master" && m["level"] == 0.4
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let (last, look) = loop {
        assert!(Instant::now() < deadline, "the level never reached Art-Net");
        let (seq, data) = art_dmx(&artnet);
        if data[1] == 102 {
            break (seq, data);
        }
    };
    ws.get_mut().shutdown(std::net::Shutdown::Both).unwrap();
    drop(ws);
    let (_, count) = frames_hold(&artnet, &look, last, 2.0);
    assert!(count >= 72, "{count} frames in 2 s, expected 40 Hz");
    until(&mut app, "the tablet gone", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["clients"] == 0
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// RMT-30: eight tablets on a moving show, one of them never reading: no frame is skipped.
#[test]
fn rmt_30_eight_tablets_and_no_skipped_frame() {
    let _one = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    let artnet = artnet_on_loopback();
    artnet
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let (_daemon, dir, port, _) = on_loopback("rmt30", &["--demo"]);
    let mut app = connect(port);
    recv(&mut app);
    let easy = easy_on(&mut app);
    let stop = Arc::new(AtomicBool::new(false));
    let readers: Vec<_> = (0..7)
        .map(|n| {
            let (mut ws, _, rev) = tablet(easy);
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut tiles = 0;
                while !stop.load(Ordering::Relaxed) {
                    let m = recv(&mut ws);
                    if m["type"] == "easy_tiles" {
                        tiles += 1;
                    }
                    // Each tablet also drags the Grand Master, once per beat.
                    if let Some(beat) = m["n"].as_u64() {
                        send(&mut ws, json!({"cmd": "beat", "n": beat}));
                        send(
                            &mut ws,
                            json!({"cmd": "easy.level", "section": 1, "tile": 0,
                                   "level": 0.5 + f64::from(n) * 0.05, "beat": beat, "rev": rev}),
                        );
                    }
                }
                tiles
            })
        })
        .collect();
    let (_silent, _, _) = tablet(easy);

    let (mut last, _) = art_dmx(&artnet);
    let (start, mut count) = (Instant::now(), 0);
    while start.elapsed() < Duration::from_secs(5) {
        let (seq, _) = art_dmx(&artnet);
        let want = if last == 255 { 1 } else { last + 1 };
        assert_eq!(seq, want, "frame skipped after sequence {last}");
        last = seq;
        count += 1;
    }
    assert!(count >= 180, "{count} frames in 5 s, expected 40 Hz");
    stop.store(true, Ordering::Relaxed);
    for r in readers {
        let tiles = r.join().unwrap();
        assert!(tiles >= 10, "{tiles} tile messages in 5 s");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
