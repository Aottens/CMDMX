//! The network listener on the real binary (LNK-01..05, 07, 11, 12): `specs/modules/link.md`. Runs
//! the daemon on a temp `HOME` and `--show-dir` (the Demo show), drives it from an app client on the
//! IPC port and from "Mac 2" clients on the network port over loopback (the listener is on every
//! interface, and loopback is local). Never binds 7322.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use common::library_loaded;
use serde_json::{json, Value};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};

const PASSWORD: &str = "kerst2026";
const MAC2: &str = "MacBook van Aernout";

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// As in `remote.rs`: under 32 500, below Linux's ephemeral range; cargo runs test binaries one
/// after another, so sharing `remote.rs`'s range is safe.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = 30_000 + (std::process::id() % 2_400) as u16;
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        assert!(port < 32_500 && port != 7322);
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

type Ws = WebSocket<TcpStream>;

fn connect(port: u16) -> Ws {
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

fn recv(ws: &mut Ws) -> Value {
    loop {
        if let Message::Text(t) = ws.read().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

fn send(ws: &mut Ws, cmd: Value) {
    let mut cmd = cmd;
    cmd["v"] = json!(1);
    ws.send(Message::Text(cmd.to_string().into())).unwrap();
}

fn until(ws: &mut Ws, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < deadline, "never saw {what}");
        let m = recv(ws);
        if pred(&m) {
            return m;
        }
    }
}

/// A fresh app snapshot.
fn snapshot(ipc: u16) -> Value {
    let mut ws = connect(ipc);
    let s = recv(&mut ws);
    assert_eq!(s["type"], "snapshot");
    s
}

/// `link.set` from the app, then wait until the app sees the listener on.
fn turn_on(app: &mut Ws, port: u16) {
    send(
        app,
        json!({"cmd": "link.set", "password": PASSWORD, "port": port}),
    );
    until(app, "the link on", |m| {
        m["type"] == "link" && m["link"]["on"] == true && m["link"]["port"] == port
    });
}

fn listening(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

/// A WebSocket on the network listener, with an `Origin` header or none.
fn mac_with(port: u16, origin: Option<&str>) -> Result<Ws, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut req = format!("ws://127.0.0.1:{port}/")
        .into_client_request()
        .unwrap();
    if let Some(o) = origin {
        req.headers_mut().insert("Origin", o.parse().unwrap());
    }
    tungstenite::client(req, stream)
        .map(|(ws, _)| ws)
        .map_err(|e| e.to_string())
}

fn mac(port: u16) -> Ws {
    mac_with(port, None).unwrap()
}

fn login(ws: &mut Ws, password: &str) -> Value {
    send(
        ws,
        json!({"cmd": "login", "password": password, "name": MAC2}),
    );
    recv(ws)
}

/// Mac 2 logged in: its socket and the snapshot that follows the login.
fn logged_in(port: u16) -> (Ws, Value) {
    let mut ws = mac(port);
    let reply = login(&mut ws, PASSWORD);
    assert_eq!(
        reply,
        json!({"v": 1, "type": "login", "ok": true}),
        "{reply}"
    );
    let snap = recv(&mut ws);
    assert_eq!(snap["type"], "snapshot", "{snap}");
    (ws, snap)
}

/// Whether the server closed the connection; every message before the close goes to `seen`.
fn closed_seeing(ws: &mut Ws, seen: &mut Vec<Value>) -> bool {
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Close(_)) | Err(_) => return true,
            Ok(Message::Text(t)) => seen.push(serde_json::from_str(&t).unwrap()),
            Ok(_) => {}
        }
    }
    false
}

fn closed(ws: &mut Ws) -> bool {
    closed_seeing(ws, &mut Vec::new())
}

fn state_json(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The app and the listener on: the daemon, the app's socket, its snapshot and the network port.
fn console(test: &str) -> (PathBuf, Daemon, Ws, Value, u16) {
    let dir = folder(test);
    let (ipc, port) = (free_port(), free_port());
    let d = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    turn_on(&mut app, port);
    (dir, d, app, snap, port)
}

fn error_text(m: &Value) -> String {
    assert_eq!(m["type"], "error", "{m}");
    m["message"].as_str().unwrap().to_string()
}

#[test]
fn lnk_01_off_until_a_password_then_on_off_and_back_after_a_restart() {
    let dir = folder("lnk01");
    let (ipc, port) = (free_port(), free_port());
    let first = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    assert_eq!(snap["link"]["on"], false);
    assert_eq!(snap["link"]["port"], 7322, "the default port");
    assert!(!listening(port));

    // A password of 8–64 characters, the port 1024–65535: anything else is an error to the app.
    for bad in [
        json!({"cmd": "link.set", "password": "1234567", "port": port}),
        json!({"cmd": "link.set", "password": "a".repeat(65), "port": port}),
        json!({"cmd": "link.set", "port": port}),
        json!({"cmd": "link.set", "password": PASSWORD, "port": 80}),
    ] {
        send(&mut app, bad);
        until(&mut app, "an error", |m| m["type"] == "error");
    }
    assert!(!listening(port));

    turn_on(&mut app, port);
    assert!(listening(port));
    let (mut ws, _) = logged_in(port);

    // Off: the port closes and so does every network client.
    send(&mut app, json!({"cmd": "link.off"}));
    until(&mut app, "the link off", |m| {
        m["type"] == "link" && m["link"]["on"] == false
    });
    assert!(closed(&mut ws));
    assert!(!listening(port));
    assert_eq!(state_json(&dir)["link"]["on"], false);

    // On again: `state.json` keeps a salted hash and never the password; a restart listens again.
    turn_on(&mut app, port);
    let text = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    assert!(!text.contains(PASSWORD), "the password itself: {text}");
    let saved = state_json(&dir)["link"].clone();
    assert_eq!(saved["on"], true);
    assert_eq!(saved["port"], port);
    assert_eq!(saved["salt"].as_str().unwrap().len(), 32, "{saved}");
    assert_eq!(saved["hash"].as_str().unwrap().len(), 64, "{saved}");
    let mut keys: Vec<_> = saved.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["hash", "on", "port", "salt"], "{saved}");

    // The same password set again gets another salt.
    turn_on(&mut app, port);
    assert_ne!(state_json(&dir)["link"]["salt"], saved["salt"]);

    drop(app);
    drop(first);
    let ipc2 = free_port();
    let _second = daemon(&dir, ipc2);
    let link = snapshot(ipc2)["link"].clone();
    assert_eq!(link["on"], true);
    assert_eq!(link["port"], port);
    let _mac = logged_in(port);

    // Opening another show keeps it: it is not show data.
    let mut app = connect(ipc2);
    recv(&mut app);
    send(&mut app, json!({"cmd": "show.new", "name": "Other"}));
    until(&mut app, "the new show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Other"
    });
    assert_eq!(snapshot(ipc2)["link"]["on"], true);
    assert!(listening(port));
}

#[test]
fn lnk_01_a_port_in_use_is_a_warning_and_the_listener_stays_off() {
    let dir = folder("lnk01-busy");
    let (ipc, port) = (free_port(), free_port());
    let taken = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).unwrap();
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    send(
        &mut app,
        json!({"cmd": "link.set", "password": PASSWORD, "port": port}),
    );
    let w = until(&mut app, "the port warning", |m| m["type"] == "warning");
    assert!(
        w["message"].as_str().unwrap().contains(&port.to_string()),
        "{w}"
    );
    assert_eq!(snapshot(ipc)["link"]["on"], false);
    drop(taken);
}

#[test]
fn lnk_02_its_own_login_not_the_phones_and_either_on_alone() {
    let (_dir, _d, mut app, _, port) = console("lnk02");
    let phone_port = free_port();
    send(
        &mut app,
        json!({"cmd": "remote.set_login", "username": "aernout", "password": "telefoon", "port": phone_port}),
    );
    until(&mut app, "the remote on", |m| {
        m["type"] == "remote" && m["remote"]["on"] == true
    });

    // The phone's password does not open the console.
    let mut ws = mac(port);
    assert_eq!(login(&mut ws, "telefoon")["error"], "Wrong password");

    // The phone's listener is not this one: a Mac 2 login on the phone's port is not a login there.
    let stream = TcpStream::connect(("127.0.0.1", phone_port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut req = format!("ws://127.0.0.1:{phone_port}/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "Origin",
        format!("http://127.0.0.1:{phone_port}").parse().unwrap(),
    );
    let (mut phone, _) = tungstenite::client(req, stream).unwrap();
    send(
        &mut phone,
        json!({"cmd": "login", "username": "aernout", "password": PASSWORD}),
    );
    assert!(recv(&mut phone)["error"].is_string());

    // The phone off: the console's listener stays on and lets Mac 2 in.
    send(&mut app, json!({"cmd": "remote.off"}));
    until(&mut app, "the remote off", |m| {
        m["type"] == "remote" && m["remote"]["on"] == false
    });
    let (mut mac2, _) = logged_in(port);

    // A new phone login leaves Mac 2 connected: it still hears the console.
    send(
        &mut app,
        json!({"cmd": "remote.set_login", "username": "aernout", "password": "telefoon", "port": phone_port}),
    );
    until(&mut mac2, "the remote delta on Mac 2", |m| {
        m["type"] == "remote" && m["remote"]["on"] == true
    });

    // The console's listener off leaves the phone's on.
    send(&mut app, json!({"cmd": "link.off"}));
    until(&mut app, "the link off", |m| {
        m["type"] == "link" && m["link"]["on"] == false
    });
    assert!(listening(phone_port));
}

#[test]
fn lnk_03_a_browser_origin_is_refused() {
    let (_dir, _d, _app, _, port) = console("lnk03-origin");
    assert!(mac_with(port, Some(&format!("http://127.0.0.1:{port}"))).is_err());
    assert!(mac_with(port, Some("http://evil.example")).is_err());
    assert!(mac_with(port, None).is_ok());
}

#[test]
fn lnk_03_nothing_of_the_show_before_the_login() {
    let (_dir, _d, _app, _, port) = console("lnk03-first");
    let firsts = [
        json!({"cmd": "show.list"}),
        json!({"cmd": "hello"}),
        json!({"cmd": "login", "password": PASSWORD}),
        json!({"cmd": "login", "password": PASSWORD, "name": ""}),
        json!({"cmd": "login", "password": PASSWORD, "name": "a".repeat(65)}),
        json!({"cmd": "login", "username": "aernout", "password": PASSWORD, "name": 3}),
    ];
    for first in firsts {
        let mut ws = mac(port);
        send(&mut ws, first.clone());
        let mut seen = Vec::new();
        assert!(closed_seeing(&mut ws, &mut seen), "{first}");
        assert!(
            seen.iter().all(|m| m["type"] != "snapshot"),
            "{first}: {seen:?}"
        );
    }
    // A protocol other than 1 is not a login either.
    let mut ws = mac(port);
    ws.send(Message::Text(
        json!({"v": 2, "cmd": "login", "password": PASSWORD, "name": MAC2})
            .to_string()
            .into(),
    ))
    .unwrap();
    let mut seen = Vec::new();
    assert!(closed_seeing(&mut ws, &mut seen));
    assert!(seen.iter().all(|m| m["type"] != "snapshot"), "{seen:?}");
}

#[test]
fn lnk_03_nothing_within_10_s_closes_without_a_snapshot() {
    // The real 10 s of the criterion; it runs beside the other tests.
    let (_dir, _d, _app, _, port) = console("lnk03-silent");
    let mut ws = mac(port);
    ws.get_mut()
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let opened = Instant::now();
    let mut seen = Vec::new();
    let shut = loop {
        match ws.read() {
            Ok(Message::Close(_)) | Err(_) => break opened.elapsed(),
            Ok(Message::Text(t)) => seen.push(serde_json::from_str::<Value>(&t).unwrap()),
            Ok(_) => {}
        }
        assert!(opened.elapsed() < Duration::from_secs(20), "never closed");
    };
    assert!(seen.is_empty(), "nothing before a login: {seen:?}");
    assert!(
        shut >= Duration::from_secs(9) && shut < Duration::from_secs(15),
        "closed after {shut:?}"
    );
}

#[test]
fn lnk_03_a_wrong_password_closes_and_a_right_one_gets_the_snapshot() {
    let (_dir, _d, _app, _, port) = console("lnk03-login");
    let mut ws = mac(port);
    let reply = login(&mut ws, "kerst2027");
    assert_eq!(
        reply,
        json!({"v": 1, "type": "login", "error": "Wrong password"})
    );
    assert!(closed(&mut ws));

    let (_ws, snap) = logged_in(port);
    assert!(snap["fixtures"].is_array(), "the app's snapshot: {snap}");
    assert!(snap["link"].is_object());
}

#[test]
fn lnk_03_five_wrong_logins_from_one_address_wait_30_s() {
    let (_dir, _d, _app, _, port) = console("lnk03-tries");
    for _ in 0..5 {
        let mut ws = mac(port);
        assert_eq!(login(&mut ws, "wrong-one")["error"], "Wrong password");
    }
    let mut ws = mac(port);
    assert_eq!(
        login(&mut ws, PASSWORD)["error"],
        "Too many tries, wait 30 s"
    );
    assert!(closed(&mut ws));
}

#[test]
fn lnk_04_link_in_the_snapshot_its_delta_and_the_notices() {
    let (_dir, _d, mut app, before, port) = console("lnk04");
    // Off: the same keys, no clients.
    let link = &before["link"];
    let mut keys: Vec<_> = link.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["addresses", "clients", "name", "on", "port"],
        "{link}"
    );
    assert_eq!(link["clients"], json!([]));
    assert!(!link["name"].as_str().unwrap().is_empty(), "{link}");

    let (mut ws, _) = logged_in(port);
    let delta = until(&mut app, "the client in the delta", |m| {
        m["type"] == "link"
            && m["link"]["clients"]
                .as_array()
                .is_some_and(|c| !c.is_empty())
    });
    assert_eq!(
        delta["link"]["clients"],
        json!([{"name": MAC2, "address": "127.0.0.1"}])
    );
    for a in delta["link"]["addresses"].as_array().unwrap() {
        let ip: Ipv4Addr = a.as_str().unwrap().parse().unwrap();
        assert!(!ip.is_loopback(), "{ip}");
    }
    assert!(!delta.to_string().contains(PASSWORD));
    until(&mut app, "the connected notice", |m| {
        m["type"] == "notice" && m["message"] == format!("{MAC2} connected")
    });
    // Mac 2 hears it too, as every client does.
    until(&mut ws, "the delta on Mac 2", |m| m["type"] == "link");
    drop(ws);
    until(&mut app, "the left notice", |m| {
        m["type"] == "notice" && m["message"] == format!("{MAC2} left")
    });
    until(&mut app, "no clients", |m| {
        m["type"] == "link" && m["link"]["clients"] == json!([])
    });
    // The notices are in the message history (IPC-51).
    let text = snapshot_of(&mut app).to_string();
    assert!(text.contains(&format!("{MAC2} connected")), "{text}");
    assert!(text.contains(&format!("{MAC2} left")), "{text}");
    assert!(!text.contains(PASSWORD));
}

/// Another app client on the same IPC port as `app`.
fn connect_ipc_of(app: &mut Ws) -> Ws {
    let port = app.get_ref().peer_addr().unwrap().port();
    connect(port)
}

#[test]
fn lnk_05_the_logins_are_set_on_mac_1_only() {
    let (_dir, _d, mut app, snap, port) = console("lnk05");
    let name = snap["link"]["name"].as_str().unwrap().to_string();
    let (mut ws, _) = logged_in(port);
    for cmd in [
        json!({"cmd": "link.set", "password": "andere-wachtwoord", "port": port}),
        json!({"cmd": "link.off"}),
        json!({"cmd": "remote.set_login", "username": "a", "password": "telefoon"}),
        json!({"cmd": "remote.off"}),
        json!({"cmd": "remote.set_easy", "password": "zondag2026"}),
        json!({"cmd": "remote.easy_off"}),
    ] {
        send(&mut ws, cmd.clone());
        let e = until(&mut ws, "the refusal", |m| m["type"] == "error");
        assert_eq!(error_text(&e), format!("Set this on {name}"), "{cmd}");
    }
    // Nothing changed: still on, same password.
    assert_eq!(snapshot_of(&mut app)["link"]["on"], true);
    drop(ws);
    let _again = logged_in(port);

    // From Mac 1 they pass the lock.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    send(&mut app, json!({"cmd": "link.off"}));
    until(&mut app, "the link off while locked", |m| {
        m["type"] == "link" && m["link"]["on"] == false
    });
    turn_on(&mut app, port);

    // The assistant may not touch them (AST-06).
    let mut assistant = connect_ipc_of(&mut app);
    recv(&mut assistant);
    send(
        &mut assistant,
        json!({"cmd": "hello", "client": "assistant"}),
    );
    send(&mut assistant, json!({"cmd": "link.off"}));
    until(&mut app, "the assistant's refusal", |m| {
        m["type"] == "warning"
            && m["message"]
                .as_str()
                .is_some_and(|t| t.starts_with("The assistant cannot"))
    });
    assert_eq!(snapshot_of(&mut app)["link"]["on"], true);
}

fn snapshot_of(app: &mut Ws) -> Value {
    let mut ws = connect_ipc_of(app);
    recv(&mut ws)
}

#[test]
fn lnk_07_a_command_from_either_listener_reaches_both() {
    let (_dir, _d, mut app, _, port) = console("lnk07");
    let (mut ws, _) = logged_in(port);
    send(&mut ws, json!({"cmd": "programmer.blind", "on": true}));
    until(&mut app, "Blind on, from Mac 2", |m| {
        m["type"] == "blind" && m["blind"] == true
    });
    until(&mut ws, "Blind on, on Mac 2", |m| {
        m["type"] == "blind" && m["blind"] == true
    });
    send(&mut app, json!({"cmd": "programmer.blind", "on": false}));
    until(&mut ws, "Blind off, from Mac 1", |m| {
        m["type"] == "blind" && m["blind"] == false
    });
    until(&mut app, "Blind off, on Mac 1", |m| {
        m["type"] == "blind" && m["blind"] == false
    });

    // The lock is the console's: locked from Mac 1, a change from Mac 2 is refused.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut ws, "locked on Mac 2", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    send(&mut ws, json!({"cmd": "programmer.blind", "on": true}));
    until(&mut ws, "the lock's refusal", |m| {
        m["type"] == "warning" && m["message"] == "Console is locked"
    });
}

fn gdtf_bytes() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/gdtf/Generic@RGBW8@test.gdtf");
    std::fs::read(path).unwrap()
}

/// The answer to `cmd`, asked once the library has loaded.
fn library_answer(ws: &mut Ws, cmd: &Value) -> Value {
    library_loaded(ws);
    send(ws, cmd.clone());
    until(ws, "a library answer", |m| {
        m["type"] == "library.imported" || m["type"] == "error"
    })
}

#[test]
fn lnk_11_gdtf_sent_as_data_imports_from_mac_2() {
    let (_dir, _d, _app, _, port) = console("lnk11");
    let (mut ws, _) = logged_in(port);
    let data = data_encoding::BASE64.encode(&gdtf_bytes());
    let v = library_answer(
        &mut ws,
        &json!({"cmd": "library.import_gdtf", "name": "Generic@RGBW8@test.gdtf", "data": data}),
    );
    assert_eq!(v["type"], "library.imported", "{v}");
    assert_eq!(v["manufacturer"], "Generic");
    assert_eq!(v["model"], "Generic RGBW 8-bit");
    assert_eq!(v["modes"], json!([{"name":"Default","channels":4}]));

    // Not base64, or both forms: an error.
    for bad in [
        json!({"cmd": "library.import_gdtf", "name": "a.gdtf", "data": "not base64!"}),
        json!({"cmd": "library.import_gdtf", "name": "a.gdtf", "data": "", "path": "/tmp/a.gdtf"}),
    ] {
        send(&mut ws, bad.clone());
        until(&mut ws, "an error", |m| m["type"] == "error");
    }
}

#[test]
fn lnk_11_a_file_over_tungstenites_default_frame_arrives() {
    // 20 MB is under the 30 MB limit and over the 16 MiB a WebSocket frame may carry by default.
    let (_dir, _d, _app, _, port) = console("lnk11-big");
    let (mut ws, _) = logged_in(port);
    let data = data_encoding::BASE64.encode(&vec![0u8; 20 * 1024 * 1024]);
    let v = library_answer(
        &mut ws,
        &json!({"cmd": "library.import_gdtf", "name": "zeros.gdtf", "data": data}),
    );
    // Not a GDTF file, but read: the importer's error, naming the file.
    let text = error_text(&v);
    assert!(text.contains("zeros.gdtf"), "{text}");
    assert!(!text.contains("30 MB"), "{text}");
}

#[test]
fn lnk_11_a_file_over_tungstenites_default_frame_arrives_on_loopback() {
    // FIX-69: the loopback socket takes the same 20 MB message as the network one.
    let (_dir, _d, mut app, _, _) = console("lnk11-big-loopback");
    let data = data_encoding::BASE64.encode(&vec![0u8; 20 * 1024 * 1024]);
    let v = library_answer(
        &mut app,
        &json!({"cmd": "library.import_gdtf", "name": "zeros.gdtf", "data": data}),
    );
    let text = error_text(&v);
    assert!(text.contains("zeros.gdtf"), "{text}");
    assert!(!text.contains("30 MB"), "{text}");
}

#[test]
fn lnk_12_image_import_and_media_relink_are_refused_from_the_network() {
    // FIX-72: both name a file on the client's own disk.
    let (_dir, _d, _app, snap, port) = console("lnk12-image");
    let name = snap["link"]["name"].as_str().unwrap().to_string();
    let (mut ws, _) = logged_in(port);
    for cmd in [
        json!({"cmd": "image.import", "path": "/tmp/a.png"}),
        json!({"cmd": "media.relink", "media": 1, "path": "/tmp/b.mov"}),
    ] {
        send(&mut ws, cmd.clone());
        let e = until(&mut ws, "the refusal", |m| m["type"] == "error");
        assert_eq!(error_text(&e), format!("Do this on {name}"), "{cmd}");
    }
}

#[test]
fn lnk_12_what_names_a_file_on_mac_2_is_refused_from_the_network_only() {
    let (_dir, _d, mut app, snap, port) = console("lnk12");
    let name = snap["link"]["name"].as_str().unwrap().to_string();
    let (mut ws, _) = logged_in(port);
    let refused = [
        json!({"cmd": "media.import", "paths": ["/tmp/a.mp4"]}),
        json!({"cmd": "media.import", "path": "/tmp/a.mp4"}),
        json!({"cmd": "media.replace", "media": 1, "path": "/tmp/a.mp4"}),
        json!({"cmd": "show.collect", "path": "/tmp/Kerk"}),
        json!({"cmd": "library.import_gdtf", "path": "/tmp/a.gdtf"}),
        // SHW-49: the path is on the client's own disk.
        json!({"cmd": "show.export_mvr", "path": "/tmp/a.mvr"}),
    ];
    for cmd in &refused {
        send(&mut ws, cmd.clone());
        let e = until(&mut ws, "the refusal", |m| m["type"] == "error");
        assert_eq!(error_text(&e), format!("Do this on {name}"), "{cmd}");
    }
    // From Mac 1 the same commands are not refused that way.
    let gdtf = json!({"cmd": "library.import_gdtf", "path": "/tmp/cmdmx-no-such-file.gdtf"});
    let v = library_answer(&mut app, &gdtf);
    assert!(!error_text(&v).starts_with("Do this on"), "{v}");
}

/// The `undo` delta after `cmd`, sent by `from` and seen by `app`.
fn step_of(from: &mut Ws, app: &mut Ws, cmd: Value, by: &str) -> Value {
    send(from, cmd);
    until(app, by, |m| m["type"] == "undo" && m["by"] == by)
}

#[test]
fn ipc_31_a_step_says_which_mac_made_it() {
    let (dir, d, mut app, snap, port) = console("ipc31-mac");
    assert_eq!(snap["undo"]["last"], 0);
    let run = snap["undo"]["run"].clone();
    assert!(run.as_str().is_some_and(|r| !r.is_empty()), "{run}");
    let (mut mac2, _) = logged_in(port);
    // `step_of` borrows both, so this Mac's own edits come from a second app client (CMDMXVIZ, say).
    let mut viz = connect_ipc_of(&mut app);
    recv(&mut viz);

    let one = step_of(
        &mut viz,
        &mut app,
        json!({"cmd": "group.delete", "group": 4}),
        "app",
    );
    assert_eq!(
        (&one["step"], &one["last"], &one["run"]),
        (&json!(1), &json!(1), &run)
    );
    let two = step_of(
        &mut mac2,
        &mut app,
        json!({"cmd": "group.delete", "group": 3}),
        "mac",
    );
    assert_eq!(two["step"], 2);
    // Undo by the other Mac: the step before it is this Mac's again.
    let back = step_of(&mut mac2, &mut app, json!({"cmd": "undo"}), "app");
    assert_eq!((&back["step"], &back["last"]), (&json!(1), &json!(2)));
    let (_, seen) = logged_in(port);
    assert_eq!(seen["undo"]["step"], 1, "a snapshot has it too");
    assert_eq!(seen["undo"]["by"], "app");

    // Another show: no step, and the numbers go on.
    send(&mut viz, json!({"cmd": "show.new", "name": "Other"}));
    let new = until(&mut app, "the new show", |m| m["type"] == "snapshot");
    assert_eq!(
        (&new["undo"]["step"], &new["undo"]["last"]),
        (&Value::Null, &json!(2))
    );
    assert_eq!(new["undo"]["run"], run);

    // Another start is another run.
    drop(d);
    let ipc = free_port();
    let _d = daemon(&dir, ipc);
    assert_ne!(snapshot(ipc)["undo"]["run"], run);
}
