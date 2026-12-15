//! The console lock on the real tick (IPC-50): `specs/modules/ipc.md`. Runs the real binary on a
//! temp `HOME` and `--show-dir`; the surfaces' side is in `src/control/*tests.rs`. Every start has
//! all outputs off (OUT-43) but the fade test, which starts twice: first with every output off, to
//! save the Art-Net node's target `127.0.0.1`, then with only Art-Net on, so no frame leaves loopback.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::net::{TcpStream, UdpSocket};
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use cmdmx_control::osc::{encode, OscArg, OscMessage};
use common::library_loaded;
use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Below the ephemeral ranges and never bound here. A port the kernel hands out can become another
/// test's client source port before the daemon binds it, and a socket bound to probe one can be
/// inherited by a daemon another thread forks. Either way this daemon exits and the handshake is
/// reset. A connect finds a port another program on this machine listens on.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    // A block of 50 per process: test binaries running at once on one Mac (two sessions) keep apart.
    let base = 20_000 + (std::process::id() % 200) as u16 * 50;
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-{test}-{}", std::process::id()));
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

/// The second start of the fade test: only Art-Net on, on the show the first start saved (OUT-43).
fn daemon_artnet_only(dir: &Path, port: u16) -> Daemon {
    Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            // OUT-43: loopback
            .env("HOME", dir)
            .args(["--no-sacn", "--no-serial", "--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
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

fn connect(port: u16) -> WebSocket<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
            // Longer than `until`'s deadline: an autosave can take the whole 5 s of SHW-11 and more.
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

/// A new client's snapshot: what the daemon holds now.
fn fresh_snapshot(port: u16) -> Value {
    let mut ws = connect(port);
    let s = recv(&mut ws);
    assert_eq!(s["type"], "snapshot");
    s
}

fn lock_set(ws: &mut WebSocket<TcpStream>, on: bool, code: &str) {
    send(ws, json!({"cmd": "lock.set", "on": on, "code": code}));
}

fn saw_locked(ws: &mut WebSocket<TcpStream>, on: bool) {
    until(ws, "the locked delta", |m| {
        m["type"] == "locked" && m["locked"] == on
    });
}

fn saw_warning(ws: &mut WebSocket<TcpStream>, text: &str) {
    until(ws, text, |m| m["type"] == "warning" && m["message"] == text);
}

#[test]
fn ipc_50_the_lock_is_in_the_snapshot_and_a_delta_to_every_client() {
    let dir = folder("ipc50-delta");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut first = connect(port);
    let mut second = connect(port);
    assert_eq!(recv(&mut first)["locked"], false);
    assert_eq!(recv(&mut second)["locked"], false);

    lock_set(&mut first, true, "1234");
    saw_locked(&mut first, true);
    saw_locked(&mut second, true);
    assert_eq!(fresh_snapshot(port)["locked"], true);

    lock_set(&mut second, false, "1234");
    saw_locked(&mut first, false);
    saw_locked(&mut second, false);
    assert_eq!(fresh_snapshot(port)["locked"], false);
}

#[test]
fn ipc_50_a_changing_command_is_refused_and_information_still_answers() {
    let dir = folder("ipc50-refused");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let before = recv(&mut app);
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);

    for cmd in [
        json!({"cmd": "grand_master.set", "level": 0.25}),
        json!({"cmd": "fader.set", "playback": 2, "level": 0.6}),
        json!({"cmd": "programmer.select", "fixture": 4}),
        json!({"cmd": "cuelist.go", "playback": 2}),
        json!({"cmd": "output.add", "line": 3, "kind": "artnet"}),
        json!({"cmd": "undo"}),
        json!({"cmd": "control.osc", "enabled": true}),
        // A second lock does not change the code either.
        json!({"cmd": "lock.set", "on": true, "code": "9999"}),
        // The app thread's own requests: nothing is read or written first.
        json!({"cmd": "show.new", "name": "Other"}),
        json!({"cmd": "show.save_as", "name": "Other"}),
        json!({"cmd": "show.save_copy", "name": "Other"}),
        json!({"cmd": "show.rename", "name": "Demo", "to": "Other"}),
        json!({"cmd": "show.delete", "name": "Other"}),
        json!({"cmd": "show.open", "name": "No such show"}),
        json!({"cmd": "library.import_gdtf", "path": "/no/such/file.gdtf"}),
    ] {
        send(&mut app, cmd);
        saw_warning(&mut app, "Console is locked");
    }

    for (cmd, answer) in [
        (json!({"cmd": "output.ports"}), "ports"),
        (json!({"cmd": "show.list"}), "show.list"),
        (
            json!({"cmd": "library.gels", "range": "Lee"}),
            "library.gels",
        ),
        (
            json!({"cmd": "control.mapping", "name": "Mackie Control"}),
            "control.mapping",
        ),
    ] {
        send(&mut app, cmd);
        until(&mut app, answer, |m| m["type"] == answer);
    }

    let now = fresh_snapshot(port);
    assert_eq!(now["grand_master"], before["grand_master"]);
    assert_eq!(now["outputs"], before["outputs"]);
    assert_eq!(now["show"]["name"], before["show"]["name"]);
    assert_eq!(now["programmer"], before["programmer"]);
    assert!(!dir.join("Shows/Other.cmdmx.json").exists());

    // The code of the first lock still holds, and after it commands run again.
    lock_set(&mut app, false, "9999");
    saw_warning(&mut app, "Wrong code");
    lock_set(&mut app, false, "1234");
    saw_locked(&mut app, false);
    send(&mut app, json!({"cmd": "grand_master.set", "level": 0.25}));
    until(&mut app, "the GM delta", |m| {
        m["type"] == "grand_master" && m["level"].as_f64() == Some(0.25)
    });
}

#[test]
fn ipc_50_a_wrong_code_stays_locked_the_same_code_and_the_master_code_unlock() {
    let dir = folder("ipc50-codes");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    lock_set(&mut app, false, "0000");
    saw_warning(&mut app, "Wrong code");
    lock_set(&mut app, false, "");
    saw_warning(&mut app, "Wrong code");
    assert_eq!(fresh_snapshot(port)["locked"], true);
    lock_set(&mut app, false, "68340");
    saw_locked(&mut app, false);

    // An empty code is a code.
    lock_set(&mut app, true, "");
    saw_locked(&mut app, true);
    lock_set(&mut app, false, "1");
    saw_warning(&mut app, "Wrong code");
    lock_set(&mut app, false, "");
    saw_locked(&mut app, false);

    // Unlocked, an unlock changes nothing and says nothing.
    lock_set(&mut app, false, "0000");
    send(&mut app, json!({"cmd": "grand_master.set", "level": 0.5}));
    let m = until(&mut app, "the GM delta, or a warning before it", |m| {
        (m["type"] == "grand_master" && m["level"].as_f64() == Some(0.5)) || m["type"] == "warning"
    });
    assert_ne!(m["type"], "warning", "{m}");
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

/// Channel 4 of the next ArtDmx frame of universe 0:0:0.
fn channel_4(socket: &UdpSocket) -> u8 {
    let mut buf = [0u8; 600];
    loop {
        let n = socket.recv(&mut buf).expect("Art-Net frames stopped");
        if n >= 22
            && &buf[..8] == b"Art-Net\0"
            && buf[8..10] == [0x00, 0x50]
            && buf[14..16] == [0, 0]
        {
            return buf[21];
        }
    }
}

#[test]
fn ipc_50_a_fade_finishes_on_the_wire_while_locked() {
    let dir = folder("ipc50-fade");
    let artnet = artnet_on_loopback();
    artnet
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let port = free_port();
    // First start, every output off: save the node's target as 127.0.0.1 (OUT-43).
    let mut first = daemon(&dir, port);
    let mut setup = connect(port);
    let snapshot = recv(&mut setup);
    let node = snapshot["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "artnet")
        .unwrap()["id"]
        .clone();
    send(
        &mut setup,
        json!({"cmd": "output.edit", "id": node, "target": "127.0.0.1"}),
    );
    until(&mut setup, "the node on 127.0.0.1", |m| {
        m["outputs"].as_array().is_some_and(|o| {
            o.iter()
                .any(|n| n["id"] == node && n["target"] == "127.0.0.1")
        })
    });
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

    // Second start, only Art-Net on: the show reopens with the node on 127.0.0.1.
    let port = free_port();
    let _daemon = daemon_artnet_only(&dir, port);
    let mut app = connect(port);
    let snapshot = recv(&mut app);
    let reopened = snapshot["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == node)
        .unwrap_or_else(|| panic!("node {node} gone from {}", snapshot["outputs"]));
    assert_eq!(reopened["target"], "127.0.0.1", "{reopened}");

    // A one-cue list on page 9 slot 1 (free in the demo show): dimmer 4 to full in 3 s.
    send(&mut app, json!({"cmd": "programmer.select", "fixture": 4}));
    send(
        &mut app,
        json!({"cmd": "programmer.set", "attribute": "Dimmer", "value": 1.0}),
    );
    send(
        &mut app,
        json!({"cmd": "playback.record", "page": 9, "slot": 1}),
    );
    send(&mut app, json!({"cmd": "programmer.clear"}));
    send(&mut app, json!({"cmd": "programmer.clear"}));
    let on_9_1 = |p: &Value| p["page"] == 9 && p["slot"] == 1;
    let stored = until(&mut app, "the recorded playback", |m| {
        m["playbacks"]
            .as_array()
            .is_some_and(|p| p.iter().any(on_9_1))
    });
    let list = stored["playbacks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| on_9_1(p))
        .unwrap()["id"]
        .clone();
    send(
        &mut app,
        json!({"cmd": "cue.times", "id": list, "cue": 1, "fade_in": 3.0}),
    );
    until(&mut app, "the cue's time", |m| {
        m["playbacks"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["cues"][0]["fade_in"] == 3.0))
    });

    // Fired, then locked straight away: the fade runs on under the lock.
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": list, "level": 1.0}),
    );
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);

    let deadline = Instant::now() + Duration::from_secs(6);
    let (mut between, mut full) = (false, false);
    while Instant::now() < deadline && !full {
        let level = channel_4(&artnet);
        between |= level > 0 && level < 255;
        full = level == 255;
    }
    assert!(between, "no frame between 0 and full");
    assert!(full, "the fade never finished");
    assert_eq!(fresh_snapshot(port)["locked"], true, "still locked");
}

#[test]
fn ipc_50_autosave_goes_on_the_lock_is_not_saved_and_a_restart_is_unlocked() {
    let dir = folder("ipc50-restart");
    let port = free_port();
    let first = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    // Show data changed just before the lock: the autosave has to write it under the lock.
    send(
        &mut app,
        json!({"cmd": "output.add", "line": 3, "kind": "artnet"}),
    );
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    // SHW-11: within 5 s, and the `show` delta names the write.
    until(&mut app, "an autosave under the lock", |m| {
        m["type"] == "show" && !m["saved_at"].is_null()
    });
    drop(app);
    drop(first);

    for entry in std::fs::read_dir(dir.join("Shows")).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap_or_default();
        assert!(!text.contains("\"locked\""), "the lock is live state");
    }
    let _again = daemon(&dir, port);
    assert_eq!(fresh_snapshot(port)["locked"], false);
}

#[test]
fn ipc_50_osc_is_dropped_on_the_real_tick_without_a_warning() {
    let dir = folder("ipc50-osc");
    let port = free_port();
    let osc_port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    send(
        &mut app,
        json!({"cmd": "control.osc", "enabled": true, "port": osc_port}),
    );
    // Give the OSC thread time to bind before the first packet.
    std::thread::sleep(Duration::from_millis(500));

    let gm = |level: f32| {
        encode(&OscMessage {
            address: "/cmdmx/gm".into(),
            args: vec![OscArg::Float(level)],
        })
    };
    let surface = UdpSocket::bind("127.0.0.1:0").unwrap();
    let daemon_at = ("127.0.0.1", osc_port);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    surface.send_to(&gm(0.5), daemon_at).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let now = fresh_snapshot(port);
    assert_eq!(now["grand_master"], 1.0, "dropped");
    let said = now["messages"].to_string();
    assert!(!said.contains("Console is locked"), "no warning: {said}");

    lock_set(&mut app, false, "1234");
    saw_locked(&mut app, false);
    surface.send_to(&gm(0.5), daemon_at).unwrap();
    until(&mut app, "the GM delta from OSC", |m| {
        m["type"] == "grand_master" && m["level"].as_f64() == Some(0.5)
    });
}

// --- IPC-53 what is held when the lock comes ----------------------------------

const LOCKED: &str = "Console is locked";

/// The daemon answered a later request and no warning came before it.
fn no_warning(ws: &mut WebSocket<TcpStream>) {
    send(ws, json!({"cmd": "output.ports"}));
    until(ws, "the ports, or a warning before them", |m| {
        assert_ne!(m["type"], "warning", "{m}");
        m["type"] == "ports"
    });
}

/// A playback of the snapshot whose buttons are these.
fn with_buttons(snapshot: &Value, upper: &str, lower: &str) -> u64 {
    let p = snapshot["playbacks"].as_array().unwrap().iter();
    p.into_iter()
        .find(|p| p["buttons"] == json!([upper, lower]))
        .unwrap()["id"]
        .as_u64()
        .unwrap()
}

fn flash_is(snapshot: &Value, id: u64) -> bool {
    let mut p = snapshot["playbacks"].as_array().unwrap().iter();
    p.find(|p| p["id"] == id).unwrap()["flash"] == true
}

fn saw_flash(ws: &mut WebSocket<TcpStream>, id: u64, on: bool) {
    until(ws, "the flash delta, or a warning before it", |m| {
        assert_ne!(m["type"], "warning", "{m}");
        m["type"] == "playback" && m["id"] == id && m["flash"] == on
    });
}

#[test]
fn ipc_53_a_client_lets_go_of_a_flash_held_when_the_lock_came_once() {
    let dir = folder("ipc53-flash");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let id = with_buttons(&recv(&mut app), "Swop", "Flash");
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": true}),
    );
    saw_flash(&mut app, id, true);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    assert!(flash_is(&fresh_snapshot(port), id), "the lock ends nothing");
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": false}),
    );
    saw_flash(&mut app, id, false);
    no_warning(&mut app);

    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": false}),
    );
    saw_warning(&mut app, LOCKED);
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": true}),
    );
    saw_warning(&mut app, LOCKED);
    assert!(!flash_is(&fresh_snapshot(port), id));
}

#[test]
fn ipc_53_a_client_lets_go_of_a_swop_and_of_a_button_doing_flash_or_swop() {
    let dir = folder("ipc53-swop");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let id = with_buttons(&recv(&mut app), "Swop", "Flash");
    let button = |which: &str, on: bool| json!({"cmd": "playback.button", "id": id, "button": which, "on": on});
    send(&mut app, button("upper", true));
    send(&mut app, button("lower", true));
    saw_flash(&mut app, id, true);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    send(&mut app, button("lower", false));
    saw_flash(&mut app, id, false);
    send(&mut app, button("upper", false));
    no_warning(&mut app);
    send(&mut app, button("upper", false));
    saw_warning(&mut app, LOCKED);
    send(&mut app, button("lower", false));
    saw_warning(&mut app, LOCKED);

    // The same through `playback.swop`.
    lock_set(&mut app, false, "1234");
    saw_locked(&mut app, false);
    send(
        &mut app,
        json!({"cmd": "playback.swop", "id": id, "on": true}),
    );
    no_warning(&mut app);
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    send(
        &mut app,
        json!({"cmd": "playback.swop", "id": id, "on": false}),
    );
    no_warning(&mut app);
    send(
        &mut app,
        json!({"cmd": "playback.swop", "id": id, "on": false}),
    );
    saw_warning(&mut app, LOCKED);
}

#[test]
fn ipc_53_a_button_doing_something_else_stays_refused() {
    let dir = folder("ipc53-go");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    // A list of two cues on page 9 slot 1 (free in the demo show): its upper button is Go.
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
        json!({"cmd": "playback.record", "page": 9, "slot": 1, "mode": "Append"}),
    );
    let stored = until(&mut app, "the recorded list", |m| {
        m["playbacks"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["buttons"] == json!(["Go", "Flash"])))
    });
    let id = with_buttons(&stored, "Go", "Flash");
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    send(
        &mut app,
        json!({"cmd": "playback.button", "id": id, "button": "upper", "on": false}),
    );
    saw_warning(&mut app, LOCKED);
}

#[test]
fn ipc_53_a_latched_flash_stays() {
    let dir = folder("ipc53-latch");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let id = with_buttons(&recv(&mut app), "Swop", "Flash");
    send(&mut app, json!({"cmd": "playback.latch", "id": id}));
    saw_flash(&mut app, id, true);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": false}),
    );
    saw_warning(&mut app, LOCKED);
    assert!(flash_is(&fresh_snapshot(port), id));
}

#[test]
fn ipc_53_held_through_the_unlock_it_is_released_as_usual() {
    let dir = folder("ipc53-unlock");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let id = with_buttons(&recv(&mut app), "Swop", "Flash");
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": true}),
    );
    saw_flash(&mut app, id, true);

    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    lock_set(&mut app, false, "1234");
    saw_locked(&mut app, false);
    assert!(flash_is(&fresh_snapshot(port), id));
    send(
        &mut app,
        json!({"cmd": "playback.flash", "id": id, "on": false}),
    );
    saw_flash(&mut app, id, false);
}

#[test]
fn ipc_54_usage_answers_the_sender_only_and_while_locked() {
    let dir = folder("ipc54-usage");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let mut other = connect(port);
    recv(&mut app);
    recv(&mut other);
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    saw_locked(&mut other, true);

    send(
        &mut app,
        json!({"cmd": "usage", "fixtures": [99991, 99992]}),
    );
    let answer = until(&mut app, "the usage answer", |m| m["type"] == "usage");
    assert_eq!(answer["fixtures"], json!([99991, 99992]));
    assert_eq!(answer["cues"], 0);

    // The other client sees no answer before its own.
    send(&mut other, json!({"cmd": "output.ports"}));
    until(&mut other, "the ports, with no usage before them", |m| {
        assert_ne!(m["type"], "usage", "{m}");
        m["type"] == "ports"
    });

    // An unknown palette is the warning `palette.delete` gives, and locked it still answers.
    send(&mut app, json!({"cmd": "usage", "palette": 77}));
    saw_warning(&mut app, "unknown palette 77");

    // Ill-typed: an error to the sender.
    send(&mut app, json!({"cmd": "usage", "palette": "x"}));
    until(&mut app, "the error", |m| m["type"] == "error");
}

/// IPC-76: `library.gdtf` answers the sender only, also while locked: the kept file's path for a
/// profile the show holds as imported, `null` for a key the show does not hold.
#[test]
fn ipc_76_library_gdtf_answers_the_sender_only_and_while_locked() {
    let dir = folder("ipc76-gdtf");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let mut other = connect(port);
    recv(&mut app);
    recv(&mut other);
    library_loaded(&mut app);
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/gdtf/Generic@RGBW8@test.gdtf");
    send(
        &mut app,
        json!({"cmd": "library.import_gdtf", "path": file}),
    );
    until(&mut app, "the import", |m| m["type"] == "library.imported");
    send(
        &mut app,
        json!({"cmd": "patch.add", "profile": "Generic/Generic RGBW 8-bit", "mode": "Default",
               "count": 1, "universe": 20}),
    );
    until(&mut app, "the patched fixture", |m| {
        m["type"] != "library.imported" && m.to_string().contains("Generic/Generic RGBW 8-bit")
    });
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    saw_locked(&mut other, true);

    send(
        &mut app,
        json!({"cmd": "library.gdtf", "profile": "Generic/Generic RGBW 8-bit"}),
    );
    let answer = until(&mut app, "the gdtf answer", |m| m["type"] == "library.gdtf");
    let kept =
        dir.join("Library/Application Support/CMDMX/profiles/Generic - Generic RGBW 8-bit.gdtf");
    assert_eq!(answer["profile"], "Generic/Generic RGBW 8-bit");
    assert_eq!(
        std::fs::canonicalize(answer["path"].as_str().unwrap()).unwrap(),
        std::fs::canonicalize(&kept).unwrap()
    );

    send(
        &mut app,
        json!({"cmd": "library.gdtf", "profile": "No/Such"}),
    );
    let none = until(&mut app, "the null answer", |m| m["type"] == "library.gdtf");
    assert_eq!(none["path"], Value::Null);

    // The other client sees no answer before its own.
    send(&mut other, json!({"cmd": "output.ports"}));
    until(
        &mut other,
        "the ports, with no gdtf answer before them",
        |m| {
            assert_ne!(m["type"], "library.gdtf", "{m}");
            m["type"] == "ports"
        },
    );
}

#[test]
fn ipc_60_why_and_usage_detail_answer_the_sender_only_and_while_locked() {
    let dir = folder("ipc60-why");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let mut other = connect(port);
    recv(&mut app);
    recv(&mut other);
    lock_set(&mut app, true, "1234");
    saw_locked(&mut app, true);
    saw_locked(&mut other, true);

    // An unknown fixture is a warning, and locked it still answers.
    send(&mut app, json!({"cmd": "why", "fixture": 99991}));
    saw_warning(&mut app, "unknown fixture id 99991");
    send(
        &mut app,
        json!({"cmd": "usage", "fixtures": [99991], "detail": true}),
    );
    saw_warning(&mut app, "unknown fixture id 99991");

    // The other client sees neither answer before its own.
    send(&mut other, json!({"cmd": "output.ports"}));
    until(&mut other, "the ports, with no why before them", |m| {
        assert_ne!(m["type"], "why", "{m}");
        assert_ne!(m["type"], "usage", "{m}");
        m["type"] == "ports"
    });

    // Ill-typed: an error to the sender.
    send(&mut app, json!({"cmd": "why", "fixture": "x"}));
    until(&mut app, "the error", |m| m["type"] == "error");
}

// --- IPC-65, CTL-73 the saved lock code -------------------------------------------

const SAVE_FIRST: &str = "Save a lock code first: Lock, then Save as this console's code";

fn save_code(ws: &mut WebSocket<TcpStream>, code: Value) {
    send(ws, json!({"cmd": "lock.save_code", "code": code}));
}

fn saw_code_saved(ws: &mut WebSocket<TcpStream>, saved: bool) {
    until(ws, "the lock_code_saved delta", |m| {
        m["type"] == "lock_code_saved" && m["lock_code_saved"] == saved
    });
}

#[test]
fn ipc_65_a_saved_code_lives_in_state_json_and_locks_without_a_code() {
    let dir = folder("ipc65-saved");
    let port = free_port();
    let first = daemon(&dir, port);
    let mut app = connect(port);
    let mut other = connect(port);
    assert_eq!(recv(&mut app)["lock_code_saved"], false);
    recv(&mut other);

    // No saved code: a lock without a code is refused.
    send(&mut app, json!({"cmd": "lock.set", "on": true}));
    saw_warning(&mut app, SAVE_FIRST);
    assert_eq!(fresh_snapshot(port)["locked"], false);

    // Ill-typed: an error to the sender.
    send(&mut app, json!({"cmd": "lock.save_code", "code": 5}));
    until(&mut app, "the error", |m| m["type"] == "error");

    save_code(&mut app, json!("4321"));
    saw_code_saved(&mut app, true);
    saw_code_saved(&mut other, true);
    let snap = fresh_snapshot(port);
    assert_eq!(snap["lock_code_saved"], true);
    // As a JSON string: the port (20000+) or the temp path may hold the digits 4321 (FIX-80).
    assert!(!snap.to_string().contains("\"4321\""), "never the code");
    let state = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    assert!(state.contains("\"4321\""), "this Mac's state.json: {state}");

    // Locks with the saved code; saving is refused while locked; the code and the master unlock.
    send(&mut other, json!({"cmd": "lock.set", "on": true}));
    saw_locked(&mut app, true);
    save_code(&mut app, json!(null));
    saw_warning(&mut app, LOCKED);
    lock_set(&mut app, false, "0000");
    saw_warning(&mut app, "Wrong code");
    lock_set(&mut app, false, "4321");
    saw_locked(&mut app, false);
    send(&mut app, json!({"cmd": "lock.set", "on": true}));
    saw_locked(&mut app, true);
    lock_set(&mut app, false, "68340");
    saw_locked(&mut app, false);
    drop(app);
    drop(other);
    drop(first);

    // Kept over a restart, never in the show; `null` forgets it.
    let _again = daemon(&dir, port);
    let mut app = connect(port);
    assert_eq!(recv(&mut app)["lock_code_saved"], true);
    for entry in std::fs::read_dir(dir.join("Shows")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with(".cmdmx.json") {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(!text.contains("\"4321\""), "not in the show: {path:?}");
        }
    }
    save_code(&mut app, json!(null));
    saw_code_saved(&mut app, false);
    let state = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    assert!(!state.contains("\"4321\""), "forgotten: {state}");
    send(&mut app, json!({"cmd": "lock.set", "on": true}));
    saw_warning(&mut app, SAVE_FIRST);
}

#[test]
fn ctl_73_key_lock_from_osc_locks_with_the_saved_code_or_is_refused() {
    let dir = folder("ctl73-osc");
    let port = free_port();
    let osc_port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    recv(&mut app);
    send(
        &mut app,
        json!({"cmd": "control.osc", "enabled": true, "port": osc_port}),
    );
    std::thread::sleep(Duration::from_millis(500));
    let key_lock = encode(&OscMessage {
        address: "/cmdmx/key/lock".into(),
        args: vec![OscArg::Float(1.0)],
    });
    let surface = UdpSocket::bind("127.0.0.1:0").unwrap();
    let daemon_at = ("127.0.0.1", osc_port);

    surface.send_to(&key_lock, daemon_at).unwrap();
    until(&mut app, "the refusal", |m| {
        m["type"] == "warning"
            && m["message"]
                .as_str()
                .is_some_and(|t| t.ends_with(SAVE_FIRST))
    });

    save_code(&mut app, json!("4321"));
    saw_code_saved(&mut app, true);
    surface.send_to(&key_lock, daemon_at).unwrap();
    saw_locked(&mut app, true);
    lock_set(&mut app, false, "4321");
    saw_locked(&mut app, false);
}

// --- IPC-66, CTL-74 controls on a group, palette or playback ----------------------

#[test]
fn ipc_66_usage_names_the_controls_and_ctl_74_the_mapping_marks_nothing() {
    let dir = folder("ipc66-usage");
    let port = free_port();
    let _daemon = daemon(&dir, port);
    let mut app = connect(port);
    let snap = recv(&mut app);
    let groups: Vec<u64> = (snap["groups"].as_array().unwrap().iter())
        .map(|g| g["id"].as_u64().unwrap())
        .collect();
    assert!(
        groups.contains(&2) && !groups.contains(&77),
        "the demo show: {groups:?}"
    );
    let mapping = json!({"name": "nano", "device": "nano*", "bindings": [
        {"input": {"kind": "note", "channel": 1, "number": 62}, "action": "group 2"},
        {"input": {"kind": "note", "channel": 1, "number": 64}, "action": "group 77"},
        {"input": {"kind": "note", "channel": 1, "number": 65}, "action": "go playback 9"}
    ]});
    send(
        &mut app,
        json!({"cmd": "control.mapping_import", "json": mapping.to_string()}),
    );
    until(&mut app, "the imported mapping", |m| {
        m["type"] == "control" && m.to_string().contains("\"nano\"")
    });

    send(&mut app, json!({"cmd": "usage", "group": 2}));
    let answer = until(&mut app, "the group's usage", |m| m["type"] == "usage");
    assert_eq!(answer["group"], 2);
    assert_eq!(
        answer["controls"],
        json!([{"mapping": "nano", "control": "Note 62 ch 1", "action": "group 2"}])
    );
    send(&mut app, json!({"cmd": "usage", "playback": 9}));
    let answer = until(&mut app, "the playback's usage", |m| m["type"] == "usage");
    assert_eq!(answer["playback"], 9);
    assert_eq!(answer["controls"][0]["action"], "go playback 9");
    // An unknown group is the warning a delete gives; ill-typed is an error.
    send(&mut app, json!({"cmd": "usage", "group": 77}));
    saw_warning(&mut app, "unknown group id 77");
    send(&mut app, json!({"cmd": "usage", "playback": "x"}));
    until(&mut app, "the error", |m| m["type"] == "error");

    send(&mut app, json!({"cmd": "control.mapping", "name": "nano"}));
    let reply = until(&mut app, "the mapping", |m| m["type"] == "control.mapping");
    assert_eq!(reply["nothing"], json!([1]), "group 77");
}
