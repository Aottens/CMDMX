//! The remote listener on the real binary (RMT-01..08, RMT-17..21, 25, 26): `specs/modules/remote.md`. Runs the daemon on
//! a temp `HOME` and `--show-dir` (the Demo show), drives it from an app client on the IPC port and
//! from phone and tablet clients on the remote port over loopback (the listener is on every interface).

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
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

/// As in `lock.rs`: below the ephemeral ranges, never bound here, and not taken by anyone else.
/// A range of its own (30 000+) so it does not meet the other test binaries' ports. It must end
/// below Linux's ephemeral range (32 768+): a port in it can be a client's source port when the
/// daemon binds, and the daemon then exits (CI, "daemon never listened on 36262"). The base stays
/// under 32 500, which leaves room for this file's few dozen ports.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = 30_000 + (std::process::id() % 2_500) as u16;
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

/// The app's view of the remote: from a fresh snapshot.
fn remote_info(ipc: u16) -> Value {
    let mut ws = connect(ipc);
    let s = recv(&mut ws);
    assert_eq!(s["type"], "snapshot");
    s["remote"].clone()
}

/// `remote.set_login` from the app, then wait until the app sees the listener on.
fn turn_on(app: &mut Ws, port: u16) {
    send(
        app,
        json!({"cmd": "remote.set_login", "username": "aernout", "password": "kerst2026", "port": port}),
    );
    until(app, "the remote on", |m| {
        m["type"] == "remote" && m["remote"]["on"] == true && m["remote"]["port"] == port
    });
}

/// Whether anything listens on the remote port.
fn listening(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

/// One plain HTTP request; the whole answer as text.
fn http(port: u16, request: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

fn get(port: u16, path: &str) -> String {
    http(
        port,
        &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    )
}

/// A phone: a WebSocket on `/ws` with the given `Origin` (`None` = no header).
fn phone_with(port: u16, path: &str, origin: Option<&str>) -> Result<Ws, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut req = format!("ws://127.0.0.1:{port}{path}")
        .into_client_request()
        .unwrap();
    if let Some(o) = origin {
        req.headers_mut().insert("Origin", o.parse().unwrap());
    }
    tungstenite::client(req, stream)
        .map(|(ws, _)| ws)
        .map_err(|e| e.to_string())
}

fn phone(port: u16) -> Ws {
    phone_with(port, "/ws", Some(&format!("http://127.0.0.1:{port}"))).unwrap()
}

fn login(ws: &mut Ws, username: &str, password: &str) -> Value {
    send(
        ws,
        json!({"cmd": "login", "username": username, "password": password}),
    );
    recv(ws)
}

/// A phone that logged in: its token, and the remote snapshot that follows the login.
fn logged_in(port: u16) -> (Ws, String, Value) {
    let mut ws = phone(port);
    let reply = login(&mut ws, "aernout", "kerst2026");
    assert_eq!(reply["type"], "login", "{reply}");
    let token = reply["token"].as_str().unwrap().to_string();
    assert!(!token.is_empty());
    let snap = recv(&mut ws);
    assert_eq!(snap["type"], "snapshot", "{snap}");
    (ws, token, snap)
}

/// Whether the server closed the connection (a close frame, a reset or end of stream).
/// Within 5 s: a tablet that answers no beat is closed after 10 s anyway (RMT-20).
fn closed(ws: &mut Ws) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Close(_)) | Err(_) => return true,
            Ok(_) => {}
        }
    }
    false
}

fn state_json(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn rmt_01_off_until_a_login_then_on_off_and_back_after_a_restart() {
    let dir = folder("rmt01");
    let (ipc, port) = (free_port(), free_port());
    let first = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    assert_eq!(snap["remote"]["on"], false);
    assert_eq!(snap["remote"]["port"], 7320, "the default port");
    assert!(!listening(port));

    // Both fields 1–64 characters, the port 1024–65535: anything else is an error to the app.
    for bad in [
        json!({"cmd": "remote.set_login", "username": "", "password": "x"}),
        json!({"cmd": "remote.set_login", "username": "a", "password": ""}),
        json!({"cmd": "remote.set_login", "username": "a".repeat(65), "password": "x"}),
        json!({"cmd": "remote.set_login", "username": "a", "password": "x", "port": 80}),
    ] {
        send(&mut app, bad);
        until(&mut app, "an error", |m| m["type"] == "error");
    }
    assert!(!listening(port));

    turn_on(&mut app, port);
    assert!(listening(port));
    let mut ws = phone(port);
    assert_eq!(login(&mut ws, "aernout", "kerst2026")["type"], "login");

    // Off: the port closes and so does every remote client.
    send(&mut app, json!({"cmd": "remote.off"}));
    until(&mut app, "the remote off", |m| {
        m["type"] == "remote" && m["remote"]["on"] == false
    });
    assert!(closed(&mut ws));
    assert!(!listening(port));
    assert_eq!(state_json(&dir)["remote"]["on"], false);

    // On again, then a restart: the login, the port and on come back from `state.json`.
    turn_on(&mut app, port);
    let saved = state_json(&dir)["remote"].clone();
    assert_eq!(saved["on"], true);
    assert_eq!(saved["username"], "aernout");
    assert_eq!(saved["port"], port);
    drop(app);
    drop(first);
    let ipc2 = free_port();
    let _second = daemon(&dir, ipc2);
    let info = remote_info(ipc2);
    assert_eq!(info["on"], true);
    assert_eq!(info["port"], port);
    let (_ws, _, _) = logged_in(port);

    // Opening another show keeps them: they are not show data.
    let mut app = connect(ipc2);
    recv(&mut app);
    send(&mut app, json!({"cmd": "show.new", "name": "Other"}));
    until(&mut app, "the new show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Other"
    });
    assert_eq!(remote_info(ipc2)["on"], true);
    assert!(listening(port));
}

#[test]
fn rmt_01_a_port_in_use_is_a_warning_and_the_listener_stays_off() {
    let dir = folder("rmt01-busy");
    let (ipc, port) = (free_port(), free_port());
    let taken = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).unwrap();
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    send(
        &mut app,
        json!({"cmd": "remote.set_login", "username": "aernout", "password": "kerst2026", "port": port}),
    );
    let w = until(&mut app, "the port warning", |m| m["type"] == "warning");
    assert!(
        w["message"].as_str().unwrap().contains(&port.to_string()),
        "{w}"
    );
    assert_eq!(remote_info(ipc)["on"], false);
    drop(taken);
}

#[test]
fn rmt_02_the_password_is_a_salted_hash_and_never_leaves_the_daemon() {
    let dir = folder("rmt02");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);

    let state = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    assert!(!state.contains("kerst2026"), "the password itself: {state}");
    let saved = state_json(&dir)["remote"].clone();
    let (salt, hash) = (
        saved["salt"].as_str().unwrap(),
        saved["hash"].as_str().unwrap(),
    );
    assert!(salt.len() >= 32 && hash.len() >= 64, "{saved}");

    // The same password set again gets another salt, so another hash.
    turn_on(&mut app, port);
    let again = state_json(&dir)["remote"].clone();
    assert_ne!(again["salt"], saved["salt"]);
    assert_ne!(again["hash"], saved["hash"]);

    let mut fresh = connect(ipc);
    let text = match fresh.read().unwrap() {
        Message::Text(t) => t.to_string(),
        m => panic!("{m:?}"),
    };
    assert!(!text.contains("kerst2026"));
    let snap: Value = serde_json::from_str(&text).unwrap();
    let remote = &snap["remote"];
    assert_eq!(remote["on"], true);
    assert_eq!(remote["username"], "aernout");
    assert_eq!(remote["port"], port);
    assert_eq!(remote["clients"], 0);
    let keys: Vec<_> = remote.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys.len(),
        6,
        "only on, username, port, addresses, clients, easy: {remote}"
    );
    for a in remote["addresses"].as_array().unwrap() {
        let ip: Ipv4Addr = a.as_str().unwrap().parse().unwrap();
        assert!(!ip.is_loopback(), "{ip}");
    }

    // A phone that logs in and goes away is counted in a `remote` delta.
    let (ws, _, _) = logged_in(port);
    until(&mut app, "one phone", |m| {
        m["type"] == "remote" && m["remote"]["clients"] == 1
    });
    drop(ws);
    until(&mut app, "no phone", |m| {
        m["type"] == "remote" && m["remote"]["clients"] == 0
    });
}

#[test]
fn rmt_03_the_page_on_get_slash_404_elsewhere_and_the_websocket_only_from_its_own_origin() {
    let dir = folder("rmt03");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);

    let page = get(port, "/");
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(
        page.to_lowercase().contains("content-type: text/html"),
        "{page}"
    );
    assert!(
        page.contains("<html")
            || page.contains("<!doctype html")
            || page.contains("<!DOCTYPE html")
    );
    for path in ["/index.html", "/ws", "/../state.json", "/favicon.ico"] {
        let r = get(port, path);
        assert!(r.starts_with("HTTP/1.1 404"), "{path}: {r}");
    }

    // No Origin, another site's Origin, another port's Origin, or a path other than /ws: refused.
    assert!(phone_with(port, "/ws", None).is_err());
    assert!(phone_with(port, "/ws", Some("http://evil.example")).is_err());
    assert!(phone_with(port, "/ws", Some(&format!("http://evil.example:{port}"))).is_err());
    assert!(phone_with(port, "/ws", Some("http://127.0.0.1:1")).is_err());
    assert!(phone_with(port, "/", Some(&format!("http://127.0.0.1:{port}"))).is_err());
    assert!(phone_with(port, "/ws", Some(&format!("http://127.0.0.1:{port}"))).is_ok());

    // The app's own port still refuses a browser Origin (IPC-02).
    let stream = TcpStream::connect(("127.0.0.1", ipc)).unwrap();
    let mut req = format!("ws://127.0.0.1:{ipc}/")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "Origin",
        format!("http://127.0.0.1:{port}").parse().unwrap(),
    );
    assert!(tungstenite::client(req, stream).is_err());
}

#[test]
fn rmt_04_login_with_a_password_or_a_token_and_nothing_before_it() {
    let dir = folder("rmt04");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);

    let (_first, token, _) = logged_in(port);

    // A token logs in again without the password.
    let mut ws = phone(port);
    send(&mut ws, json!({"cmd": "login", "token": token}));
    assert_eq!(recv(&mut ws)["type"], "login");
    assert_eq!(recv(&mut ws)["type"], "snapshot");

    // A wrong password or username: the error, then the connection closes.
    for (user, pass) in [("aernout", "wrong"), ("someone", "kerst2026")] {
        let mut ws = phone(port);
        let reply = login(&mut ws, user, pass);
        assert_eq!(
            reply,
            json!({"v": 1, "type": "login", "error": "Wrong username or password"})
        );
        assert!(closed(&mut ws));
    }

    // Anything else first closes it.
    let mut ws = phone(port);
    send(
        &mut ws,
        json!({"cmd": "patch.name", "id": 1, "name": "Sneaky"}),
    );
    assert!(closed(&mut ws));

    // A new login makes the old token useless.
    turn_on(&mut app, port);
    let mut ws = phone(port);
    send(&mut ws, json!({"cmd": "login", "token": token}));
    assert_eq!(recv(&mut ws)["error"], "Wrong username or password");
}

/// RMB-04: the RMB-02 run once refused the password it was set with after a restart. Its steps: a
/// login, other writes to `state.json` (another show), the same login set again, and restarts with
/// a phone whose token died. The password must keep working through all of it.
#[test]
fn rmt_04_the_password_survives_other_state_writes_and_restarts() {
    let dir = folder("rmt04-restart");
    let port = free_port();
    let ipc = free_port();
    let mut daemon_now = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    logged_in(port);

    // Other keys of `state.json` are written after the login and keep it.
    send(&mut app, json!({"cmd": "show.new", "name": "Kerst"}));
    until(&mut app, "the new show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Kerst"
    });
    assert_eq!(state_json(&dir)["last_show"], "Kerst");
    let salt = state_json(&dir)["remote"]["salt"].clone();

    // The same login again: a new salt, the same password.
    turn_on(&mut app, port);
    let deadline = Instant::now() + Duration::from_secs(10);
    while state_json(&dir)["remote"]["salt"] == salt {
        assert!(
            Instant::now() < deadline,
            "the new login never reached state.json"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let (_ws, mut token, _) = logged_in(port);
    drop(app);

    for _restart in 0..2 {
        drop(daemon_now);
        let ipc = free_port();
        daemon_now = daemon(&dir, ipc);
        assert_eq!(remote_info(ipc)["on"], true);
        // The phone's token died with the daemon: refused once, the page then asks to log in.
        let mut ws = phone(port);
        send(&mut ws, json!({"cmd": "login", "token": token}));
        assert_eq!(recv(&mut ws)["error"], "Wrong username or password");
        assert!(closed(&mut ws));
        // The password from the start, from the same address.
        let (_ws, fresh, _) = logged_in(port);
        token = fresh;
    }
}

#[test]
fn rmt_05_five_wrong_logins_lock_the_address_out_and_a_silent_phone_never_slows_the_tick() {
    let dir = folder("rmt05");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);

    // A phone that logs in and then never reads again.
    let (_silent, _, _) = logged_in(port);

    for _ in 0..5 {
        let mut ws = phone(port);
        assert_eq!(
            login(&mut ws, "aernout", "wrong")["error"],
            "Wrong username or password"
        );
    }
    // The sixth, even with the right password, is refused for 30 s.
    let mut ws = phone(port);
    assert_eq!(
        login(&mut ws, "aernout", "kerst2026")["error"],
        "Too many tries, wait 30 s"
    );

    // Many patch changes, each a remote snapshot the silent phone never takes: the app is still
    // answered at once.
    for n in 0..200 {
        send(
            &mut app,
            json!({"cmd": "patch.name", "id": 1, "name": format!("Busy {n}")}),
        );
    }
    let started = Instant::now();
    send(&mut app, json!({"cmd": "show.list"}));
    until(&mut app, "the show list", |m| m["type"] == "show.list");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn rmt_06_the_remote_snapshot_and_its_resend() {
    let dir = folder("rmt06");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let app_snap = recv(&mut app);
    turn_on(&mut app, port);

    let (mut ws, _, snap) = logged_in(port);
    assert_eq!(snap["v"], 1);
    assert_eq!(snap["show"], app_snap["show"]["name"]);
    assert_eq!(snap["locked"], false);
    assert_eq!(snap["highlight"], Value::Null);
    let fixtures = snap["fixtures"].as_array().unwrap();
    assert_eq!(
        fixtures.len(),
        app_snap["fixtures"].as_array().unwrap().len()
    );
    assert!(!fixtures.is_empty());
    let numbers: Vec<u64> = fixtures
        .iter()
        .map(|f| f["number"].as_u64().unwrap())
        .collect();
    let mut sorted = numbers.clone();
    sorted.sort_unstable();
    assert_eq!(numbers, sorted, "number order");
    for f in fixtures {
        let mut keys: Vec<_> = f.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "address",
                "footprint",
                "id",
                "mode",
                "name",
                "number",
                "parked",
                "profile",
                "universe"
            ]
        );
        assert_eq!(f["parked"], false);
    }
    let first = fixtures[0]["id"].as_u64().unwrap();

    // A patch change from the app: the snapshot again.
    send(
        &mut app,
        json!({"cmd": "patch.name", "id": first, "name": "Front L"}),
    );
    until(&mut ws, "the renamed fixture", |m| {
        m["type"] == "snapshot"
            && m["fixtures"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["name"] == "Front L")
    });

    // The lock.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
    );
    until(&mut ws, "locked", |m| {
        m["type"] == "snapshot" && m["locked"] == true
    });
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": false, "code": "1"}),
    );
    until(&mut ws, "unlocked", |m| {
        m["type"] == "snapshot" && m["locked"] == false
    });

    // Another show.
    send(&mut app, json!({"cmd": "show.new", "name": "Other"}));
    until(&mut ws, "the other show", |m| {
        m["type"] == "snapshot" && m["show"] == "Other" && m["fixtures"] == json!([])
    });
}

#[test]
fn rmt_07_only_the_allowed_commands_and_the_console_rules_for_them() {
    let dir = folder("rmt07");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    let (mut ws, _, snap) = logged_in(port);
    let fixtures = snap["fixtures"].as_array().unwrap();
    let (a, b) = (&fixtures[0], &fixtures[1]);
    let id = a["id"].as_u64().unwrap();

    // A name: one undo step at the console, the new snapshot on the phone.
    send(
        &mut ws,
        json!({"cmd": "patch.name", "id": id, "name": "Front L"}),
    );
    let step = until(&mut app, "the undo label", |m| {
        m["type"] == "undo" && m["undo"].as_str().is_some()
    });
    assert_eq!(step["by"], "remote", "IPC-31");
    until(&mut ws, "the name", |m| {
        m["type"] == "snapshot" && m["fixtures"][0]["name"] == "Front L"
    });

    // A move to a free address.
    send(
        &mut ws,
        json!({"cmd": "patch.move", "id": id, "universe": 4, "address": 101}),
    );
    until(&mut ws, "the move", |m| {
        m["type"] == "snapshot"
            && m["fixtures"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["id"] == id && f["universe"] == 4 && f["address"] == 101)
    });

    // A move onto another fixture: refused, a warning to the phone (and the app).
    send(
        &mut ws,
        json!({"cmd": "patch.move", "id": id, "universe": b["universe"], "address": b["address"]}),
    );
    until(&mut ws, "the clash warning", |m| m["type"] == "warning");
    until(&mut app, "the clash warning", |m| m["type"] == "warning");

    // Anything else is an error to that phone, and changes nothing.
    for cmd in [
        json!({"cmd": "programmer.clear"}),
        json!({"cmd": "patch.remove", "ids": [id]}),
        json!({"cmd": "patch.add", "profile": "Demo/Wash", "mode": "default", "count": 1, "universe": 9}),
        json!({"cmd": "patch.renumber", "id": id, "number": 999}),
        json!({"cmd": "remote.set_login", "username": "x", "password": "y"}),
        json!({"cmd": "remote.off"}),
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
        json!({"cmd": "show.new", "name": "Gone"}),
        json!({"cmd": "undo"}),
        json!({"cmd": "no.such"}),
    ] {
        send(&mut ws, cmd.clone());
        until(&mut ws, &format!("the error for {cmd}"), |m| {
            m["type"] == "error"
        });
    }
    assert_eq!(remote_info(ipc)["on"], true);

    // Locked: an edit from the phone is refused with the lock's warning.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
    );
    until(&mut ws, "locked", |m| {
        m["type"] == "snapshot" && m["locked"] == true
    });
    send(
        &mut ws,
        json!({"cmd": "patch.name", "id": id, "name": "Locked out"}),
    );
    until(&mut ws, "the lock warning", |m| {
        m["type"] == "warning" && m["message"] == "Console is locked"
    });
}

#[test]
fn rmt_08_remote_highlight_uses_the_console_selection_and_highlight() {
    let dir = folder("rmt08");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    let (mut ws, _, snap) = logged_in(port);
    let fixtures = snap["fixtures"].as_array().unwrap();
    let (a, b) = (
        fixtures[0]["id"].as_u64().unwrap(),
        fixtures[1]["id"].as_u64().unwrap(),
    );

    // Something selected at the console first: the highlight replaces the whole selection.
    // The app and the phone are two connections: wait until the tick has the selection, or the
    // highlight could land first and the select would add to it.
    send(&mut app, json!({"cmd": "programmer.select", "fixture": a}));
    until(&mut app, "the console selection", |m| {
        m["type"] == "programmer" && m["selection"] == json!([a])
    });
    send(&mut ws, json!({"cmd": "remote.highlight", "id": b}));
    until(&mut ws, "the highlight", |m| {
        m["type"] == "snapshot" && m["highlight"] == b
    });
    let now = connect(ipc);
    let mut now = now;
    let p = recv(&mut now)["programmer"].clone();
    assert_eq!(p["highlight"], true, "{p}");
    assert_eq!(p["selection"], json!([b]), "{p}");

    // `null` switches Highlight off and keeps the selection.
    send(&mut ws, json!({"cmd": "remote.highlight", "id": null}));
    until(&mut ws, "no highlight", |m| {
        m["type"] == "snapshot" && m["highlight"] == Value::Null
    });
    let mut now = connect(ipc);
    let p = recv(&mut now)["programmer"].clone();
    assert_eq!(p["highlight"], false);
    assert_eq!(p["selection"], json!([b]));

    // An unknown fixture is a warning; a phone that goes away leaves things as they are.
    send(&mut ws, json!({"cmd": "remote.highlight", "id": 99_999}));
    until(&mut ws, "the warning", |m| m["type"] == "warning");
    send(&mut ws, json!({"cmd": "remote.highlight", "id": a}));
    until(&mut ws, "the highlight", |m| {
        m["type"] == "snapshot" && m["highlight"] == a
    });
    drop(ws);
    std::thread::sleep(Duration::from_millis(300));
    let mut now = connect(ipc);
    let p = recv(&mut now)["programmer"].clone();
    assert_eq!(p["highlight"], true);
    assert_eq!(p["selection"], json!([a]));
}

#[test]
fn rmt_09_the_page_is_served_whole_inline_and_without_outside_resources() {
    let dir = folder("rmt09");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);

    let answer = get(port, "/");
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let head = head.to_lowercase();
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert!(
        head.contains("content-type: text/html; charset=utf-8"),
        "{head}"
    );
    // Served whole: the length the head announces is the body that arrives, and it ends the page.
    assert!(
        head.contains(&format!("content-length: {}", body.len())),
        "{head} vs {} bytes",
        body.len()
    );
    assert!(body.trim_end().ends_with("</html>"), "{body}");

    // One page, script and style inline, laid out for a phone.
    let page = body.to_lowercase();
    assert!(page.starts_with("<!doctype html>"));
    assert!(page.contains("<meta name=\"viewport\""));
    assert!(page.contains("<style>") && page.contains("<script>"));

    // Nothing from outside: no URL, no external script, sheet, import or font.
    for outside in [
        "http:", "https:", "src=", "href=", "<link", "@import", "url(", "//cdn",
    ] {
        assert!(!page.contains(outside), "the page holds {outside:?}");
    }
}

/// The phone's view of one fixture in a remote snapshot.
fn fixture(snap: &Value, id: u64) -> Value {
    snap["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn rmt_13_park_unpark_and_park_and_move_from_the_phone() {
    let dir = folder("rmt13");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    let (mut ws, _, snap) = logged_in(port);
    let fixtures = snap["fixtures"].as_array().unwrap();
    let (a, b) = (&fixtures[0], &fixtures[1]);
    let (ida, idb) = (a["id"].as_u64().unwrap(), b["id"].as_u64().unwrap());

    // Park: the fixture stays in the list, parked, with its remembered address.
    send(&mut ws, json!({"cmd": "patch.park", "ids": [ida]}));
    let s = until(&mut ws, "parked", |m| {
        m["type"] == "snapshot" && fixture(m, ida)["parked"] == true
    });
    assert_eq!(fixture(&s, ida)["address"], a["address"]);

    // Unpark: back where it was.
    send(&mut ws, json!({"cmd": "patch.unpark", "ids": [ida]}));
    until(&mut ws, "unparked", |m| {
        m["type"] == "snapshot" && fixture(m, ida)["parked"] == false
    });

    // Park and move (RMT-11): a move onto b with park_conflicting parks b.
    send(
        &mut ws,
        json!({"cmd": "patch.move", "id": ida, "universe": b["universe"],
               "address": b["address"], "park_conflicting": true}),
    );
    until(&mut ws, "moved, b parked", |m| {
        m["type"] == "snapshot"
            && fixture(m, idb)["parked"] == true
            && fixture(m, ida)["address"] == b["address"]
    });

    // Unpark b while a holds its channels: refused, the warning reaches the phone.
    send(&mut ws, json!({"cmd": "patch.unpark", "ids": [idb]}));
    until(&mut ws, "the clash warning", |m| {
        m["type"] == "warning" && m["message"].as_str().unwrap_or("").contains("overlap")
    });

    // The page carries the buttons that send these commands.
    let page = get(port, "/");
    for cmd in ["patch.park", "patch.unpark", "park_conflicting"] {
        assert!(page.contains(cmd), "the page lacks {cmd}");
    }
}

// ---- The Easy page: access (RMT-17..19, 26, WRB-01). RMT-29's public address is a unit test in
// `src/remote.rs`: every peer over loopback is a local one.

const EASY: &str = "zondag2026";
const WRONG: &str = "Wrong username or password";

/// `remote.set_easy`, then wait until the new password is in `state.json` (written after the page
/// is on) and the app sees the page on.
fn easy_on(app: &mut Ws, dir: &Path, password: &str, port: Option<u16>) {
    let salt = |dir: &Path| {
        let text = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap_or_default();
        serde_json::from_str::<Value>(&text).unwrap_or_default()["remote"]["easy"]["salt"].clone()
    };
    let before = salt(dir);
    let mut cmd = json!({"cmd": "remote.set_easy", "password": password});
    if let Some(p) = port {
        cmd["port"] = json!(p);
    }
    send(app, cmd);
    until(app, "the Easy page on", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["on"] == true
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while salt(dir) == before {
        assert!(Instant::now() < deadline, "the password was never saved");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A tablet's login on the Easy page with `password` or `token`; the socket and the answer.
fn easy_login(port: u16, key: &str, value: &str) -> (Ws, Value) {
    let mut ws = phone(port);
    send(&mut ws, json!({"cmd": "login", "page": "easy", key: value}));
    let reply = recv(&mut ws);
    assert_eq!(reply["type"], "login", "{reply}");
    (ws, reply)
}

fn tablet(port: u16) -> (Ws, String) {
    let (ws, reply) = easy_login(port, "password", EASY);
    let token = reply["token"]
        .as_str()
        .unwrap_or_else(|| panic!("{reply}"))
        .to_string();
    (ws, token)
}

/// The connection is served: a command no page knows is answered with an `error`.
fn alive(ws: &mut Ws) -> bool {
    let cmd = json!({"v": 1, "cmd": "no.such"}).to_string();
    if ws.send(Message::Text(cmd.into())).is_err() {
        return false;
    }
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => {
                let m: Value = serde_json::from_str(&t).unwrap();
                if m["type"] == "error" {
                    return true;
                }
            }
            Ok(Message::Close(_)) | Err(_) => return false,
            Ok(_) => {}
        }
    }
}

fn served(port: u16, path: &str) -> bool {
    let r = get(port, path);
    assert!(
        r.starts_with("HTTP/1.1 200") || r.starts_with("HTTP/1.1 404"),
        "{r}"
    );
    r.starts_with("HTTP/1.1 200")
}

#[test]
fn rmt_17_the_easy_page_has_its_own_switch_and_password() {
    let dir = folder("rmt17");
    let (ipc, port) = (free_port(), free_port());
    let first = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    assert_eq!(
        snap["remote"]["easy"],
        json!({"on": false, "clients": 0}),
        "off until it is set"
    );

    for bad in [
        json!({"cmd": "remote.set_easy", "port": port}),
        json!({"cmd": "remote.set_easy", "password": "7chars!", "port": port}),
        json!({"cmd": "remote.set_easy", "password": "a".repeat(65), "port": port}),
        json!({"cmd": "remote.set_easy", "password": EASY, "port": 80}),
    ] {
        send(&mut app, bad);
        until(&mut app, "an error", |m| m["type"] == "error");
    }
    assert!(!listening(port));

    easy_on(&mut app, &dir, EASY, Some(port));
    assert!(served(port, "/easy"));
    assert!(get(port, "/easy")
        .to_lowercase()
        .contains("content-type: text/html; charset=utf-8"));
    assert!(!served(port, "/"), "the patch page is off");
    assert!(!served(port, "/easy/"));
    assert!(!served(port, "/easy/state.json"));

    // Kept as RMT-02 keeps the phone's: a salt and a hash, nothing else, nowhere the password.
    let text = std::fs::read_to_string(dir.join("Shows/state.json")).unwrap();
    assert!(!text.contains(EASY), "{text}");
    let saved = state_json(&dir)["remote"].clone();
    assert_eq!(saved["on"], false);
    assert_eq!(saved["port"], port);
    let keys: Vec<_> = saved["easy"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["hash", "on", "salt"]);
    assert_eq!(saved["easy"]["on"], true);
    assert_eq!(saved["easy"]["salt"].as_str().unwrap().len(), 32);
    assert_eq!(saved["easy"]["hash"].as_str().unwrap().len(), 64);

    // Counted apart from the phones, and never a secret in what the app gets.
    let (mut ws, token) = tablet(port);
    until(&mut app, "one tablet", |m| {
        m["type"] == "remote"
            && m["remote"]["easy"] == json!({"on": true, "clients": 1})
            && m["remote"]["on"] == false
            && m["remote"]["clients"] == 0
    });
    let mut fresh = connect(ipc);
    let wire = recv(&mut fresh).to_string();
    for secret in [
        EASY,
        token.as_str(),
        saved["easy"]["salt"].as_str().unwrap(),
        saved["easy"]["hash"].as_str().unwrap(),
    ] {
        assert!(!wire.contains(secret), "the snapshot holds {secret}");
    }

    // Off passes the lock, closes the tablet and, with the patch page off too, the port.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
    );
    send(&mut app, json!({"cmd": "remote.easy_off"}));
    until(&mut app, "the Easy page off", |m| {
        m["type"] == "remote" && m["remote"]["easy"] == json!({"on": false, "clients": 0})
    });
    assert!(closed(&mut ws));
    assert!(!listening(port));

    // On again, also while locked; a restart brings it back.
    easy_on(&mut app, &dir, EASY, Some(port));
    drop(app);
    drop(first);
    let ipc2 = free_port();
    let _second = daemon(&dir, ipc2);
    let info = remote_info(ipc2);
    assert_eq!(info["on"], false);
    assert_eq!(info["port"], port);
    assert_eq!(info["easy"]["on"], true);
    tablet(port);
}

#[test]
fn rmt_17_the_two_pages_are_switched_apart_on_one_port() {
    let dir = folder("rmt17-apart");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    let (mut patch, _, _) = logged_in(port);

    // No `port`: the running listener's, and the phone stays on.
    easy_on(&mut app, &dir, EASY, None);
    assert_eq!(state_json(&dir)["remote"]["port"], port);
    assert!(served(port, "/") && served(port, "/easy"));
    let (mut easy, _) = tablet(port);
    assert!(alive(&mut patch), "set_easy closed the phone");

    // A new password closes the tablets, not the phone.
    easy_on(&mut app, &dir, EASY, None);
    assert!(closed(&mut easy));
    assert!(alive(&mut patch));
    let (mut easy, _) = tablet(port);

    // The patch page off: its phone closes, its path is gone, the tablet stays.
    send(&mut app, json!({"cmd": "remote.off"}));
    until(&mut app, "the patch page off", |m| {
        m["type"] == "remote" && m["remote"]["on"] == false && m["remote"]["easy"]["on"] == true
    });
    assert!(closed(&mut patch));
    assert!(!served(port, "/") && served(port, "/easy"));
    assert!(alive(&mut easy), "remote.off closed the tablet");

    // Back on without a `port`: the same one, the tablet stays.
    send(
        &mut app,
        json!({"cmd": "remote.set_login", "username": "aernout", "password": "kerst2026"}),
    );
    until(&mut app, "the patch page on", |m| {
        m["type"] == "remote" && m["remote"]["on"] == true && m["remote"]["port"] == port
    });
    assert!(alive(&mut easy), "set_login closed the tablet");
    let (mut patch, _, _) = logged_in(port);

    // The Easy page off: the phone stays.
    send(&mut app, json!({"cmd": "remote.easy_off"}));
    until(&mut app, "the Easy page off", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["on"] == false
    });
    assert!(closed(&mut easy));
    assert!(served(port, "/") && !served(port, "/easy"));
    assert!(alive(&mut patch), "easy_off closed the phone");
}

#[test]
fn rmt_17_a_new_port_closes_all_and_a_port_in_use_leaves_the_other_page_on() {
    let dir = folder("rmt17-port");
    let (ipc, port, other, busy) = (free_port(), free_port(), free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    let (mut patch, token, _) = logged_in(port);

    easy_on(&mut app, &dir, EASY, Some(other));
    assert!(closed(&mut patch), "a new port closes all");
    assert!(!listening(port));
    assert!(served(other, "/") && served(other, "/easy"));
    // RMT-04: the phone's login did not change, so its token still counts.
    let mut patch = phone(other);
    send(&mut patch, json!({"cmd": "login", "token": token}));
    assert_eq!(recv(&mut patch)["token"], token);

    // A port in use: a warning, the Easy page is off, the patch page runs on where it was.
    let _taken = TcpListener::bind((Ipv4Addr::UNSPECIFIED, busy)).unwrap();
    let (mut easy, _) = tablet(other);
    send(
        &mut app,
        json!({"cmd": "remote.set_easy", "password": EASY, "port": busy}),
    );
    let w = until(&mut app, "the port warning", |m| m["type"] == "warning");
    assert!(
        w["message"].as_str().unwrap().contains(&busy.to_string()),
        "{w}"
    );
    assert!(closed(&mut easy), "the old password is gone");
    let info = remote_info(ipc);
    assert_eq!(info["on"], true, "{info}");
    assert_eq!(info["port"], other, "{info}");
    assert_eq!(info["easy"]["on"], false, "{info}");
    assert!(alive(&mut patch));
    let saved = state_json(&dir)["remote"].clone();
    assert_eq!(saved["port"], other, "{saved}");
    assert_eq!(saved["easy"]["on"], false, "{saved}");
}

#[test]
fn rmt_18_one_login_never_opens_the_other_page() {
    let dir = folder("rmt18");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    // The same password on both pages: a token still belongs to its own.
    easy_on(&mut app, &dir, "kerst2026", None);
    let (_a, patch_token, _) = logged_in(port);
    let (_b, reply) = easy_login(port, "password", "kerst2026");
    let easy_token = reply["token"].as_str().unwrap().to_string();

    let wrong = |cmd: Value| {
        let mut ws = phone(port);
        send(&mut ws, cmd.clone());
        assert_eq!(
            recv(&mut ws),
            json!({"v": 1, "type": "login", "error": WRONG}),
            "{cmd}"
        );
        assert!(closed(&mut ws));
    };
    wrong(json!({"cmd": "login", "page": "easy", "token": patch_token}));
    wrong(json!({"cmd": "login", "token": easy_token}));

    // Different passwords: neither opens the other.
    easy_on(&mut app, &dir, EASY, None);
    wrong(json!({"cmd": "login", "page": "easy", "password": "kerst2026"}));
    wrong(json!({"cmd": "login", "username": "aernout", "password": EASY}));
    wrong(json!({"cmd": "login", "username": "", "password": EASY}));
    tablet(port);
    logged_in(port);

    // Anything else first, a page that does not exist included, closes without an answer.
    for first in [
        json!({"cmd": "easy.tap", "section": 0, "tile": 0}),
        json!({"cmd": "login", "page": "easy"}),
        json!({"cmd": "login", "page": "patch", "username": "aernout", "password": "kerst2026"}),
        json!({"cmd": "login", "page": 1, "password": EASY}),
    ] {
        let mut ws = phone(port);
        send(&mut ws, first.clone());
        assert!(
            matches!(ws.read(), Ok(Message::Close(_)) | Err(_)),
            "{first} was answered"
        );
    }
}

#[test]
fn rmt_18_a_page_that_is_off_takes_no_login_and_its_tokens_are_dead() {
    let dir = folder("rmt18-off");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    easy_on(&mut app, &dir, EASY, None);
    let (_a, patch_token, _) = logged_in(port);
    let (_b, easy_token) = tablet(port);

    // Only the Easy page on.
    send(&mut app, json!({"cmd": "remote.off"}));
    until(&mut app, "the patch page off", |m| {
        m["type"] == "remote" && m["remote"]["on"] == false
    });
    for cmd in [
        json!({"cmd": "login", "token": patch_token}),
        json!({"cmd": "login", "username": "aernout", "password": "kerst2026"}),
    ] {
        let mut ws = phone(port);
        send(&mut ws, cmd);
        assert_eq!(recv(&mut ws)["error"], WRONG);
        assert!(closed(&mut ws));
    }

    // Only the patch page on; its token from before the switch is dead.
    turn_on(&mut app, port);
    send(&mut app, json!({"cmd": "remote.easy_off"}));
    until(&mut app, "the Easy page off", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["on"] == false
    });
    let mut ws = phone(port);
    send(&mut ws, json!({"cmd": "login", "token": patch_token}));
    assert_eq!(recv(&mut ws)["error"], WRONG);
    for (key, value) in [("token", easy_token.as_str()), ("password", EASY)] {
        let (mut ws, reply) = easy_login(port, key, value);
        assert_eq!(reply["error"], WRONG);
        assert!(closed(&mut ws));
    }

    // On again with the same password: the old token stays dead.
    easy_on(&mut app, &dir, EASY, None);
    assert_eq!(easy_login(port, "token", &easy_token).1["error"], WRONG);
    tablet(port);
}

#[test]
fn rmt_18_the_easy_token_survives_a_restart_and_dies_with_its_password() {
    let dir = folder("rmt18-restart");
    let (ipc, port) = (free_port(), free_port());
    let mut now = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    easy_on(&mut app, &dir, EASY, None);
    let (_a, patch_token, _) = logged_in(port);
    let (_b, token) = tablet(port);
    assert!(
        !std::fs::read_to_string(dir.join("Shows/state.json"))
            .unwrap()
            .contains(&token),
        "the token is in state.json"
    );

    for _restart in 0..2 {
        drop(now);
        let ipc = free_port();
        now = daemon(&dir, ipc);
        app = connect(ipc);
        recv(&mut app);
        let (mut ws, reply) = easy_login(port, "token", &token);
        assert_eq!(reply["token"], token, "{reply}");
        assert!(alive(&mut ws));
        // RMT-04: the phone's token dies with the engine, as before.
        let mut ws = phone(port);
        send(&mut ws, json!({"cmd": "login", "token": patch_token}));
        assert_eq!(recv(&mut ws)["error"], WRONG);
    }

    // A new password shuts every tablet out; so does the same one set again.
    let (mut on, _) = easy_login(port, "token", &token);
    easy_on(&mut app, &dir, "zondag2027", None);
    assert!(closed(&mut on));
    assert_eq!(easy_login(port, "token", &token).1["error"], WRONG);
    assert_eq!(easy_login(port, "password", EASY).1["error"], WRONG);
    assert!(easy_login(port, "password", "zondag2027").1["token"].is_string());
}

#[test]
fn rmt_18_the_tries_are_counted_per_page() {
    let dir = folder("rmt18-tries");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    easy_on(&mut app, &dir, EASY, None);
    let (_a, easy_token) = tablet(port);

    for _ in 0..5 {
        assert_eq!(easy_login(port, "password", "verkeerd").1["error"], WRONG);
    }
    for (key, value) in [("password", EASY), ("token", easy_token.as_str())] {
        assert_eq!(
            easy_login(port, key, value).1["error"],
            "Too many tries, wait 30 s"
        );
    }
    logged_in(port);
}

#[test]
fn rmt_19_only_the_tiles_may_be_touched() {
    let dir = folder("rmt19");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let before = recv(&mut app);
    easy_on(&mut app, &dir, EASY, Some(port));
    let (mut ws, _) = tablet(port);

    for cmd in [
        json!({"cmd": "easy.leave", "code": "68340"}),
        json!({"cmd": "easy.set", "sections": []}),
        json!({"cmd": "easy.code", "code": "1"}),
        json!({"cmd": "fader.set", "playback": 1, "level": 1.0}),
        json!({"cmd": "grand_master.set", "level": 0.0}),
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
        json!({"cmd": "programmer.clear"}),
        json!({"cmd": "patch.name", "id": 1, "name": "Sneaky"}),
        json!({"cmd": "patch.move", "id": 1, "universe": 4, "address": 1}),
        json!({"cmd": "remote.highlight", "id": 1}),
        json!({"cmd": "remote.easy_off"}),
        json!({"cmd": "remote.set_easy", "password": "andere-code"}),
        json!({"cmd": "show.new", "name": "Gone"}),
        json!({"cmd": "show.list"}),
        json!({"cmd": "hello", "client": "assistant"}),
        json!({"cmd": "login", "page": "easy", "password": EASY}),
        json!({"cmd": "undo"}),
        json!({"cmd": "no.such"}),
        json!({"cmd": "beat"}),
        json!({"cmd": "beat", "n": "1"}),
        json!({"n": 1}),
    ] {
        send(&mut ws, cmd.clone());
        let m = until(&mut ws, &format!("the error for {cmd}"), |m| {
            assert_ne!(
                m["type"], "snapshot",
                "an Easy client sees no patch (RMT-06)"
            );
            m["type"] == "error"
        });
        assert!(m["message"].is_string(), "{m}");
    }
    let after = recv(&mut connect(ipc));
    for key in [
        "easy",
        "locked",
        "fixtures",
        "show",
        "dbo",
        "grand_master",
        "playbacks",
        "programmer",
    ] {
        // The autosave's age moves by itself.
        if key == "show" {
            assert_eq!(after[key]["name"], before[key]["name"]);
        } else {
            assert_eq!(after[key], before[key], "{key}");
        }
    }

    // The tiles: the demo show's first look and its Grand Master.
    let look = before["easy"]["sections"][0]["tiles"][0]["playback"].clone();
    drop(ws);
    let mut t = Tablet::new(port);
    t.tap(0, 0);
    until(&mut app, "the look at full", |m| {
        m["type"] == "playback" && m["id"] == look && m["level"] == 1.0
    });
    t.send(json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.5}));
    until(&mut app, "the Grand Master", |m| {
        m["type"] == "grand_master" && m["level"] == 0.5
    });

    // What the engine refuses reaches the tablet and the app.
    t.tap(7, 0);
    for client in [&mut t.ws, &mut app] {
        let w = until(client, "the refusal", |m| m["type"] == "warning");
        assert!(w["message"].as_str().unwrap().contains("No such Easy tile"));
    }
}

#[test]
fn rmt_26_eight_tablets_and_a_ninth_is_told() {
    let dir = folder("rmt26");
    let (ipc, port) = (free_port(), free_port());
    let _daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    recv(&mut app);
    turn_on(&mut app, port);
    easy_on(&mut app, &dir, EASY, None);
    // A phone on the patch page does not take a tablet's place.
    let _phone = logged_in(port);
    let mut tablets: Vec<Ws> = (0..8).map(|_| tablet(port).0).collect();

    let (mut ninth, reply) = easy_login(port, "password", EASY);
    assert_eq!(
        reply,
        json!({"v": 1, "type": "login", "error": "Too many devices"})
    );
    assert!(closed(&mut ninth));
    assert_eq!(remote_info(ipc)["easy"]["clients"], 8);
    assert!(tablets.iter_mut().all(alive));
    logged_in(port);

    // It is no wrong try, and a tablet that leaves makes room.
    tablets.pop();
    until(&mut app, "seven tablets", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["clients"] == 7
    });
    tablet(port);
}

// ---- The Easy page: what crosses the wire (RMT-20, 21, 25, WRB-02). The frames (RMT-24, 30) are
// in `client_loss.rs`. Wire these tests fix, beside RMT-20 and 21: a tile's `level` and `max` are
// 0–1 (`max` is 1 without a cap), `cue` and `next` are the text to show ("Q1 Welcome") or null,
// `halo` is `{r,g,b}` or null, and `outputs` is one dot per kind of node that is on:
// `{kind, nodes, state: ok|disabled|degraded|stopped}`, the worst state of its nodes.

const LATE: &str = "Too late, tap again";
const CHANGED: &str = "The view changed, tap again";

/// A tablet as the page will be: it answers every beat and puts the last one and `rev` on a tap.
struct Tablet {
    ws: Ws,
    n: u64,
    rev: u64,
    page: Value,
}

impl Tablet {
    /// Logged in, the first beat and `easy_page` read.
    fn new(port: u16) -> Tablet {
        let (ws, _) = tablet(port);
        let mut t = Tablet {
            ws,
            n: 0,
            rev: 0,
            page: Value::Null,
        };
        while t.n == 0 || t.page.is_null() {
            t.next();
        }
        t
    }

    fn next(&mut self) -> Value {
        let m = recv(&mut self.ws);
        match m["type"].as_str().unwrap() {
            "beat" => {
                self.n = m["n"].as_u64().unwrap();
                send(&mut self.ws, json!({"cmd": "beat", "n": self.n}));
            }
            "easy_page" => {
                self.rev = m["rev"].as_u64().unwrap();
                self.page = m.clone();
            }
            _ => {}
        }
        m
    }

    fn until(&mut self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < deadline, "the tablet never saw {what}");
            let m = self.next();
            if pred(&m) {
                return m;
            }
        }
    }

    /// Every message for `secs`, the beats left out.
    fn all_for(&mut self, secs: f64) -> Vec<Value> {
        let (start, mut seen) = (Instant::now(), Vec::new());
        // The beat ends each read within a second.
        while start.elapsed().as_secs_f64() < secs {
            seen.push(self.next());
        }
        seen.retain(|m| m["type"] != "beat");
        seen
    }

    fn warned(&mut self, text: &str) {
        let m = self.until(text, |m| {
            m["type"] == "warning" || m["type"] == "easy_tiles"
        });
        assert_eq!(m["message"], text, "{m}");
    }

    fn send(&mut self, cmd: Value) {
        let mut cmd = cmd;
        cmd["beat"] = json!(self.n);
        cmd["rev"] = json!(self.rev);
        send(&mut self.ws, cmd);
    }

    fn tap(&mut self, section: u64, tile: u64) {
        self.send(json!({"cmd": "easy.tap", "section": section, "tile": tile}));
    }

    /// One changed tile with `key`, from the next `easy_tiles` that has it.
    fn tile(&mut self, section: u64, tile: u64, key: &str) -> Value {
        let hit = |t: &Value| t["section"] == section && t["tile"] == tile && !t[key].is_null();
        let m = self.until(&format!("{key} of {section}.{tile}"), |m| {
            m["type"] == "easy_tiles" && m["tiles"].as_array().unwrap().iter().any(hit)
        });
        let t = m["tiles"].as_array().unwrap().iter().find(|t| hit(t));
        t.unwrap()[key].clone()
    }
}

/// The demo show with the Easy page on: the app, its snapshot and the port.
fn easy_console(test: &str) -> (Daemon, u16, u16, Ws, Value) {
    let dir = folder(test);
    let (ipc, port) = (free_port(), free_port());
    let daemon = daemon(&dir, ipc);
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    easy_on(&mut app, &dir, EASY, Some(port));
    (daemon, ipc, port, app, snap)
}

/// Grand Master of a fresh snapshot: a round trip through the tick, so everything sent before it
/// on another connection and already read by the daemon is done.
fn grand_master(ipc: u16) -> f64 {
    recv(&mut connect(ipc))["grand_master"].as_f64().unwrap()
}

#[test]
fn rmt_20_a_beat_a_second_and_a_silent_tablet_is_closed() {
    let (_d, ipc, port, _app, _) = easy_console("rmt20-beat");
    let mut answers = Tablet::new(port);
    let (mut silent, _) = tablet(port);
    let started = Instant::now();

    // About one a second, each higher than the last, nothing else in it.
    let mut last = answers.n;
    let t = Instant::now();
    for _ in 0..3 {
        let m = answers.until("a beat", |m| m["type"] == "beat");
        assert_eq!(m, json!({"v": 1, "type": "beat", "n": answers.n}));
        assert!(answers.n > last, "{last} then {}", answers.n);
        last = answers.n;
    }
    let took = t.elapsed().as_secs_f64();
    assert!((1.8..4.0).contains(&took), "three beats in {took} s");

    // The one that never answers is closed after 10 s; the other stays.
    let waiting = std::thread::spawn(move || {
        while !matches!(silent.read(), Ok(Message::Close(_)) | Err(_)) {}
        started.elapsed().as_secs_f64()
    });
    while !waiting.is_finished() {
        answers.until("a beat", |m| m["type"] == "beat");
        assert!(started.elapsed() < Duration::from_secs(14), "never closed");
    }
    let closed_after = waiting.join().unwrap();
    assert!((9.0..14.0).contains(&closed_after), "{closed_after} s");
    answers.until("a beat after it", |m| m["type"] == "beat");
    assert_eq!(remote_info(ipc)["easy"]["clients"], 1);
}

#[test]
fn rmt_20_a_late_tap_is_dropped() {
    let (_d, ipc, port, mut app, _) = easy_console("rmt20-late");
    let mut t = Tablet::new(port);

    // A level the network held back for more than 3 s: dropped, told to this tablet only.
    let held = t.n;
    let wait = Instant::now();
    while wait.elapsed() < Duration::from_millis(4_200) {
        t.until("a beat", |m| m["type"] == "beat");
    }
    let level = |beat: u64, rev: u64, level: f64| json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": level, "beat": beat, "rev": rev});
    send(&mut t.ws, level(held, t.rev, 0.3));
    t.warned(LATE);
    // A beat that was never sent to it is no proof of being in time either.
    send(&mut t.ws, level(t.n + 1_000, t.rev, 0.3));
    t.warned(LATE);
    assert_eq!(grand_master(ipc), 1.0);

    // Without a beat or a rev: an error.
    for cmd in [
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.3}),
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.3, "beat": t.n}),
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.3, "rev": t.rev}),
        json!({"cmd": "easy.tap", "section": 1, "tile": 1, "beat": "x", "rev": t.rev}),
        json!({"cmd": "easy.tap", "section": 1, "tile": 1, "beat": t.n, "rev": -1}),
    ] {
        send(&mut t.ws, cmd.clone());
        t.until(&format!("the error for {cmd}"), |m| m["type"] == "error");
    }
    assert_eq!(grand_master(ipc), 1.0);

    // In time: done. The app's own needs neither, and heard nothing of all this.
    let now = level(t.n, t.rev, 0.5);
    send(&mut t.ws, now);
    until(&mut app, "the Grand Master", |m| {
        assert_ne!(m["type"], "warning", "{m}");
        m["type"] == "grand_master" && m["level"] == 0.5
    });
    send(
        &mut app,
        json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.8}),
    );
    until(&mut app, "the app's own", |m| {
        m["type"] == "grand_master" && m["level"] == 0.8
    });
}

#[test]
fn rmt_20_a_tap_on_an_outdated_view_is_dropped() {
    let (_d, ipc, port, mut app, snap) = easy_console("rmt20-rev");
    let mut t = Tablet::new(port);
    let old = t.rev;

    // The Master section comes first now: the same place holds another tile.
    let sections = snap["easy"]["sections"].as_array().unwrap();
    send(
        &mut app,
        json!({"cmd": "easy.set", "sections": [sections[1], sections[0]]}),
    );
    until(&mut app, "the new view", |m| m["type"] == "easy");
    send(
        &mut t.ws,
        json!({"cmd": "easy.tap", "section": 0, "tile": 1, "beat": t.n, "rev": old}),
    );
    t.until(CHANGED, |m| {
        m["type"] == "warning" && m["message"] == CHANGED
    });
    while t.rev == old {
        t.next();
    }
    assert!(t.rev > old);
    assert_eq!(recv(&mut connect(ipc))["dbo"], false);
    t.tap(0, 1);
    until(&mut app, "the blackout", |m| {
        assert_ne!(m["type"], "warning", "{m}");
        m["type"] == "dbo" && m["on"] == true
    });

    // A tap made just before another show opened does nothing there, also when that show is the
    // same one again: `rev` never repeats.
    let old = t.rev;
    send(&mut app, json!({"cmd": "show.new", "name": "Other"}));
    until(&mut app, "the new show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Other"
    });
    t.tap(0, 0);
    t.until(CHANGED, |m| {
        m["type"] == "warning" && m["message"] == CHANGED
    });
    while t.page["show"] != "Other" {
        t.next();
    }
    assert!(t.rev > old, "{} after {old}", t.rev);
}

/// A view with one tile of each kind over playbacks of the demo show, and a cue list on page 9.
fn every_kind(app: &mut Ws, snap: &Value) -> u64 {
    for level in [1.0, 0.5] {
        send(app, json!({"cmd": "programmer.select", "fixture": 4}));
        send(
            app,
            json!({"cmd": "programmer.set", "attribute": "Dimmer", "value": level}),
        );
        let mut record = json!({"cmd": "playback.record", "page": 9, "slot": 1});
        if level < 1.0 {
            record["mode"] = json!("Append");
        }
        send(app, record);
    }
    send(app, json!({"cmd": "programmer.clear"}));
    send(app, json!({"cmd": "programmer.clear"}));
    let on_9 = |m: &Value| {
        m["playbacks"].as_array().and_then(|p| {
            p.iter()
                .find(|p| p["page"] == 9 && p["cues"].as_array().is_some_and(|c| c.len() == 2))
                .and_then(|p| p["id"].as_u64())
        })
    };
    let list = on_9(&until(app, "the cue list", |m| on_9(m).is_some())).unwrap();
    send(
        app,
        json!({"cmd": "playback.legend", "id": list, "legend": "Liturgy"}),
    );
    send(
        app,
        json!({"cmd": "cue.legend", "id": list, "cue": 1, "legend": "Welcome"}),
    );
    let looks = &snap["easy"]["sections"][0]["tiles"];
    send(
        app,
        json!({"cmd": "playback.legend", "id": looks[0]["playback"], "legend": "Warm",
               "halo": {"r": 1.0, "g": 0.5, "b": 0.0}}),
    );
    send(
        app,
        json!({"cmd": "playback.legend", "id": looks[1]["playback"], "legend": ""}),
    );
    send(
        app,
        json!({"cmd": "easy.set", "sections": [
            {"name": "Evening", "solo": true, "tiles": [
                {"kind": "look", "playback": looks[0]["playback"]},
                {"kind": "list", "playback": list},
                {"kind": "fader", "playback": looks[1]["playback"], "max": 80.0},
            ]},
            {"name": "Master", "tiles": [
                {"kind": "grand_master", "max": 60.0},
                {"kind": "blackout", "legend": "All dark"},
                {"kind": "look", "playback": looks[1]["playback"], "legend": "Own name"},
            ]},
        ]}),
    );
    until(app, "the view", |m| {
        m["type"] == "easy" && m["easy"]["sections"][0]["name"] == "Evening"
    });
    list
}

#[test]
fn rmt_21_the_page_holds_each_kind_of_tile_resolved_and_nothing_else() {
    let (_d, _ipc, port, mut app, snap) = easy_console("rmt21-page");
    every_kind(&mut app, &snap);
    send(&mut app, json!({"cmd": "easy.code", "code": "4711"}));
    until(&mut app, "the code", |m| m["easy"]["has_code"] == true);
    let handle = snap["playbacks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == snap["easy"]["sections"][0]["tiles"][1]["playback"])
        .map(|p| format!("{}.{}", p["page"], p["slot"]))
        .unwrap();

    let t = Tablet::new(port);
    let mut page = t.page.clone();
    assert!(page["rev"].as_u64().unwrap() > 0);
    page["rev"] = json!(0);
    // The test daemon runs with every output off by its flags: the dots say so.
    let dots = page["outputs"].as_array().unwrap().clone();
    for dot in &dots {
        let keys: Vec<_> = dot.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["kind", "nodes", "state"], "{dot}");
        assert_eq!(dot["state"], "disabled", "{dot}");
        assert!(dot["nodes"].as_u64().unwrap() > 0);
    }
    assert!(dots.iter().any(|d| d["kind"] == "artnet"), "{dots:?}");
    page["outputs"] = json!([]);
    assert_eq!(
        page,
        json!({"v": 1, "type": "easy_page", "show": snap["show"]["name"], "locked": false,
            "outputs": [], "rev": 0, "sections": [
            {"name": "Evening", "tiles": [
                {"kind": "look", "legend": "Warm", "state": "off",
                 "halo": {"r": 1.0, "g": 0.5, "b": 0.0}},
                {"kind": "list", "legend": "Liturgy", "state": "off", "cue": null,
                 "next": "Q1 Welcome", "level": 0.0},
                {"kind": "fader", "legend": handle, "level": 0.0, "max": 0.8},
            ]},
            {"name": "Master", "tiles": [
                {"kind": "grand_master", "legend": "Grand Master", "level": 1.0, "max": 0.6},
                {"kind": "blackout", "legend": "All dark", "on": false},
                {"kind": "look", "legend": "Own name", "state": "off", "halo": t.page["sections"][1]["tiles"][2]["halo"]},
            ]},
        ]})
    );
}

#[test]
fn rmt_21_changes_go_as_changed_tiles_only() {
    let (_d, _ipc, port, mut app, snap) = easy_console("rmt21-tiles");
    let list = every_kind(&mut app, &snap);
    let mut t = Tablet::new(port);

    // A look: its state, and the fader tile of another playback is not in the message.
    t.tap(0, 0);
    let m = t.until("the look", |m| m["type"] == "easy_tiles");
    assert_eq!(
        m,
        json!({"v": 1, "type": "easy_tiles", "tiles": [{"section": 0, "tile": 0, "state": m["tiles"][0]["state"]}]})
    );
    if m["tiles"][0]["state"] == "fading" {
        assert_eq!(t.tile(0, 0, "state"), "on");
    } else {
        assert_eq!(m["tiles"][0]["state"], "on");
    }

    // A list: Go at fader 0 runs Q1 and brings the fader up.
    t.send(json!({"cmd": "easy.tap", "section": 0, "tile": 1, "button": "go"}));
    assert_eq!(t.tile(0, 1, "cue"), "Q1 Welcome");
    // Past the Go guard (CUE-68); Q2 has the automatic legend of what it holds (PBK-54).
    std::thread::sleep(Duration::from_millis(700));
    send(&mut app, json!({"cmd": "cuelist.go", "id": list}));
    assert_eq!(t.tile(0, 1, "cue"), "Q2 4");
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": list, "level": 0.4}),
    );
    assert_eq!(t.tile(0, 1, "level"), 0.4);

    // Levels, capped by the engine; blackout; a fade out seen on the tile.
    t.send(json!({"cmd": "easy.level", "section": 0, "tile": 2, "level": 1.0}));
    assert_eq!(t.tile(0, 2, "level"), 0.8);
    t.send(json!({"cmd": "easy.level", "section": 1, "tile": 0, "level": 0.25}));
    assert_eq!(t.tile(1, 0, "level"), 0.25);
    t.tap(1, 1);
    assert_eq!(t.tile(1, 1, "on"), true);
    t.tap(0, 0);
    while t.tile(0, 0, "state") != "off" {}

    // A legend set at the console. No tile shows a fixture's name or another playback: silence.
    let look = snap["easy"]["sections"][0]["tiles"][0]["playback"].clone();
    send(
        &mut app,
        json!({"cmd": "playback.legend", "id": look, "legend": "Cosy"}),
    );
    assert_eq!(t.tile(0, 0, "legend"), "Cosy");
    t.all_for(0.5);
    send(
        &mut app,
        json!({"cmd": "patch.name", "id": 1, "name": "Front L"}),
    );
    send(&mut app, json!({"cmd": "easy.code", "code": "4711"}));
    send(
        &mut app,
        json!({"cmd": "fader.set", "playback": snap["easy"]["sections"][0]["tiles"][3]["playback"], "level": 0.7}),
    );
    let seen = t.all_for(1.0);
    assert!(seen.is_empty(), "{seen:?}");
}

#[test]
fn rmt_21_rev_goes_up_with_the_tiles_not_with_their_looks() {
    let (_d, _ipc, port, mut app, snap) = easy_console("rmt21-rev");
    let mut t = Tablet::new(port);
    let mut view = snap["easy"]["sections"].clone();
    let mut set = |t: &mut Tablet, view: &Value, up: bool, what: &str| {
        let old = t.rev;
        send(&mut app, json!({"cmd": "easy.set", "sections": view}));
        t.until(what, |m| m["type"] == "easy_page");
        assert_eq!(t.rev > old, up, "{what}: {old} then {}", t.rev);
        assert!(t.rev >= old);
    };
    view[0]["name"] = json!("Moods");
    set(&mut t, &view, false, "a section renamed");
    view[1]["tiles"][0]["max"] = json!(50.0);
    set(&mut t, &view, false, "a cap");
    view[0]["tiles"][0]["legend"] = json!("Own");
    set(&mut t, &view, false, "a legend");
    assert_eq!(t.page["sections"][0]["tiles"][0]["legend"], "Own");
    let tiles = view[0]["tiles"].as_array_mut().unwrap();
    tiles.swap(0, 1);
    set(&mut t, &view, true, "two tiles swapped");
    let tiles = view[0]["tiles"].as_array_mut().unwrap();
    let gone = tiles.pop().unwrap();
    set(&mut t, &view, true, "a tile removed");
    view[0]["tiles"].as_array_mut().unwrap().push(gone);
    set(&mut t, &view, true, "a tile added");
    view[1]["tiles"][1] = json!({"kind": "grand_master"});
    set(&mut t, &view, true, "another kind");
    let first = view[0]["tiles"][0]["playback"].clone();
    view[0]["tiles"][1]["playback"] = first;
    set(&mut t, &view, true, "another playback");
    view.as_array_mut()
        .unwrap()
        .push(json!({"name": "Empty", "tiles": []}));
    set(&mut t, &view, true, "a section added");
}

#[test]
fn rmt_21_at_most_ten_a_second_and_the_last_value_always() {
    let (_d, ipc, port, _app, _) = easy_console("rmt21-rate");
    let mut t = Tablet::new(port);
    let mut mover = connect(ipc);
    recv(&mut mover);
    let moving = std::thread::spawn(move || {
        for n in 0..=100 {
            let level = 1.0 - f64::from(n) * 0.005;
            send(
                &mut mover,
                json!({"cmd": "grand_master.set", "level": level}),
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let start = Instant::now();
    let (mut count, mut last) = (0, 1.0);
    while last != 0.5 {
        last = t.tile(1, 0, "level").as_f64().unwrap();
        count += 1;
    }
    let secs = start.elapsed().as_secs_f64();
    moving.join().unwrap();
    assert!(count >= 10, "{count} in {secs} s: too few to look live");
    assert!(f64::from(count) <= secs * 10.0 + 2.0, "{count} in {secs} s");
}

#[test]
fn rmt_25_the_lock_another_show_and_no_view() {
    let (_d, ipc, port, mut app, snap) = easy_console("rmt25");
    let mut t = Tablet::new(port);

    // Locked: told at once, a tap is refused, and the page cannot lock or unlock.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1"}),
    );
    t.until("locked", |m| {
        m["type"] == "easy_page" && m["locked"] == true
    });
    t.tap(1, 1);
    t.until("the lock's refusal", |m| {
        m["type"] == "warning" && m["message"] == "Console is locked"
    });
    send(
        &mut t.ws,
        json!({"cmd": "lock.set", "on": false, "code": "1"}),
    );
    t.until("the error", |m| m["type"] == "error");
    let now = recv(&mut connect(ipc));
    assert_eq!(now["locked"], true);
    assert_eq!(now["dbo"], false);
    // A tablet that logs in now sees the lock too.
    assert_eq!(Tablet::new(port).page["locked"], true);
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": false, "code": "1"}),
    );
    t.until("unlocked", |m| {
        m["type"] == "easy_page" && m["locked"] == false
    });

    // A show without a view: no sections; then it gets one; then the first show again.
    let demo = snap["show"]["name"].clone();
    send(&mut app, json!({"cmd": "show.new", "name": "Bare"}));
    let m = t.until("the bare show", |m| {
        m["type"] == "easy_page" && m["show"] == "Bare"
    });
    assert_eq!(m["sections"], json!([]));
    send(
        &mut app,
        json!({"cmd": "easy.set", "sections": [{"name": "Master", "tiles": [{"kind": "blackout"}]}]}),
    );
    let m = t.until("its first view", |m| {
        m["type"] == "easy_page" && m["sections"] != json!([])
    });
    assert_eq!(
        m["sections"],
        json!([{"name": "Master", "tiles": [{"kind": "blackout", "legend": "Blackout", "on": false}]}])
    );
    send(&mut app, json!({"cmd": "show.open", "name": demo}));
    let m = t.until("the demo show", |m| {
        m["type"] == "easy_page" && m["show"] == demo
    });
    assert_eq!(m["sections"].as_array().unwrap().len(), 2);
    t.tap(1, 1);
    assert_eq!(t.tile(1, 1, "on"), true);
}

/// What stands between `open` and `close` in the page, each time.
fn between<'a>(page: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    page.split(open)
        .skip(1)
        .map(|rest| {
            rest.split_once(close)
                .unwrap_or_else(|| panic!("{open} without {close}"))
                .0
        })
        .collect()
}

/// Script without its comments, and every string emptied, so only code is scanned.
fn bare_script(script: &str) -> String {
    let (mut out, mut chars) = (String::new(), script.chars().peekable());
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('/', Some('/')) => while chars.next_if(|&c| c != '\n').is_some() {},
            ('/', Some('*')) => {
                let mut last = ' ';
                chars.next();
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
                out.push(' ');
            }
            ('\'' | '"', _) => {
                out.push(c);
                while let Some(s) = chars.next() {
                    match s {
                        '\\' => drop(chars.next()),
                        s if s == c => break,
                        _ => {}
                    }
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// RMT-27: what iOS 9.3's Safari cannot run or draw, found in a page's script and style.
// ponytail: a word list, not a parser: object shorthand and `NodeList.forEach` slip through; the
// run on a real old iPad is the proof.
fn too_new_for_ios_9(page: &str) -> Vec<String> {
    let mut found = Vec::new();
    for script in between(page, "<script>", "</script>") {
        let code = bare_script(script);
        for sign in ["`", "=>", "...", "**", "??", "?."] {
            if code.contains(sign) {
                found.push(sign.to_string());
            }
        }
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
        for w in code.split(|c| !word(c)) {
            if [
                "let",
                "const",
                "class",
                "extends",
                "super",
                "async",
                "await",
                "yield",
                "of",
                "import",
                "export",
                "fetch",
                "Promise",
                "Symbol",
                "Proxy",
                "Reflect",
                "Map",
                "Set",
                "WeakMap",
                "WeakSet",
                "URLSearchParams",
                "AbortController",
                "IntersectionObserver",
                "ResizeObserver",
                "globalThis",
                "queueMicrotask",
                "structuredClone",
            ]
            .contains(&w)
            {
                found.push(w.to_string());
            }
        }
        let tight: String = code.split_whitespace().collect();
        for part in [
            ".assign(",
            ".includes(",
            ".find(",
            ".findIndex(",
            ".startsWith(",
            ".endsWith(",
            ".padStart(",
            ".padEnd(",
            ".repeat(",
            ".from(",
            ".entries(",
            ".values(",
            ".fill(",
            ".flat(",
            ".flatMap(",
            ".at(",
            ".replaceAll(",
            ".matchAll(",
            ".append(",
            ".prepend(",
            ".before(",
            ".after(",
            ".replaceWith(",
            ".replaceChildren(",
            ".closest(",
            ".toggleAttribute(",
            ".isInteger(",
            ".isNaN(",
            ".key)",
            ".key=",
            ".key;",
            ".code=",
            ".finally(",
            ".setPointerCapture(",
            ",)",
            "var{",
            "var[",
        ] {
            // The plain `isNaN(` is ES3; only `Number.isNaN(` is not.
            let hit = match part {
                ".isNaN(" => tight.contains("Number.isNaN("),
                _ => tight.contains(part),
            };
            if hit {
                found.push(part.to_string());
            }
        }
        // Default and destructured parameters.
        for head in tight.split("function").skip(1) {
            let params = head
                .split_once('(')
                .and_then(|(_, r)| r.split_once(')'))
                .map_or("", |(p, _)| p);
            if params.contains(['=', '{', '[']) {
                found.push(format!("function({params})"));
            }
        }
    }
    for style in between(page, "<style>", "</style>") {
        let mut css = String::new();
        for part in style.split("/*") {
            css.push_str(part.split_once("*/").map_or(part, |(_, rest)| rest));
        }
        let css: String = css.to_lowercase().split_whitespace().collect();
        for part in [
            "grid",
            "gap:",
            "var(",
            "--",
            "inset:",
            "inset-",
            "clamp(",
            "min(",
            "max(",
            "env(",
            "dvh",
            "svh",
            "lvh",
            "aspect-ratio",
            ":is(",
            ":where(",
            ":has(",
            ":focus-",
            "sticky",
            "place-",
            "space-evenly",
            "@layer",
            "@container",
            "conic-gradient",
            "backdrop-filter",
            "color-mix",
            "oklch",
            "display:contents",
            "display:flow-root",
            "overflow:clip",
            "&",
        ] {
            if css.contains(part) {
                found.push(part.to_string());
            }
        }
        // `#rrggbbaa` and `#rgba` came with iOS 10; a colour stands after a `:` value.
        for value in css.split(':').skip(1) {
            let value = value.split([';', '}']).next().unwrap_or_default();
            for colour in value.split('#').skip(1) {
                let digits = colour.chars().take_while(char::is_ascii_hexdigit).count();
                if digits != 3 && digits != 6 && !value.contains('{') {
                    found.push(format!("#{colour}"));
                }
            }
        }
    }
    found
}

#[test]
fn rmt_27_the_scan_sees_what_ios_9_lacks() {
    let script = |s: &str| too_new_for_ios_9(&format!("<script>{s}</script>"));
    let style = |s: &str| too_new_for_ios_9(&format!("<style>{s}</style>"));
    for new in [
        "let a = 1;",
        "const a = 1;",
        "f(() => 1)",
        "var a = `x`;",
        "for (var a of b) {}",
        "fetch('/')",
        "new Promise(f)",
        "Object.assign({}, a)",
        "f(a, )",
        "function f(a = 1) {}",
        "var { a } = b;",
        "if (e.key === 'Enter') f();",
    ] {
        assert!(!script(new).is_empty(), "{new}");
    }
    for new in [
        "a { display: grid }",
        "a { gap : 4px }",
        "a { color: var(--x) }",
        "a { background: #11223344 }",
        "a:focus-visible { color: red }",
    ] {
        assert!(!style(new).is_empty(), "{new}");
    }
    let old = "var a = 'let => `x`'; // const\n/* async */ function f(a, b) { return isNaN(a) ? [b] : {a: 1}; }";
    assert_eq!(script(old), Vec::<String>::new());
    assert_eq!(
        style("a#feed:active { color: #fff; /* gap: 1px */ margin: 0 }"),
        Vec::<String>::new()
    );
}

#[test]
fn rmt_27_the_easy_page_holds_nothing_ios_9_lacks() {
    let (_d, _ipc, port, _app, _) = easy_console("rmt27");
    let answer = get(port, "/easy");
    let (_, page) = answer.split_once("\r\n\r\n").unwrap();
    assert!(page.trim_end().ends_with("</html>"), "served whole");
    assert_eq!(too_new_for_ios_9(page), Vec::<String>::new());

    // One page, nothing from outside but its own icon (RMT-22, as RMT-09).
    let own = page.replace("href=\"/easy/icon.png\"", "");
    for outside in [
        "http:", "https:", "src=", "href=", "@import", "url(", "//cdn",
    ] {
        assert!(!own.contains(outside), "the page holds {outside:?}");
    }
    // Every script is inline and plain, so the scan above saw it.
    assert_eq!(
        page.matches("<script").count(),
        page.matches("<script>").count()
    );
    assert_eq!(
        page.matches("<style").count(),
        page.matches("<style>").count()
    );
    // Touch, pen and mouse.
    for event in ["touchstart", "touchcancel", "pointerdown", "mousedown"] {
        assert!(page.contains(event), "{event}");
    }
    // A script error shows on the page: the handler stands in a script of its own before the
    // page's, so it catches one that does not even parse.
    let scripts = between(page, "<script>", "</script>");
    assert_eq!(scripts.len(), 2);
    assert!(scripts[0].contains("window.onerror"));
    assert!(!scripts[1].contains("window.onerror"));
}

#[test]
fn rmt_28_the_home_screen_tags_and_icon() {
    let (_d, _ipc, port, mut app, _) = easy_console("rmt28");
    let answer = get(port, "/easy");
    let (head, page) = answer.split_once("\r\n\r\n").unwrap();
    for tag in [
        "<meta name=\"apple-mobile-web-app-capable\" content=\"yes\">",
        "<meta name=\"mobile-web-app-capable\" content=\"yes\">",
        "<meta name=\"apple-mobile-web-app-title\" content=\"CMDMX Easy\">",
        "<meta name=\"apple-mobile-web-app-status-bar-style\" content=\"black\">",
        "<link rel=\"apple-touch-icon\" href=\"/easy/icon.png\">",
        "<title>CMDMX Easy</title>",
    ] {
        assert!(page.contains(tag), "{tag}");
    }
    // Never older than the engine: not kept by the browser, no service worker.
    assert!(
        head.to_lowercase().contains("cache-control: no-store"),
        "{head}"
    );
    assert!(!page.to_lowercase().contains("serviceworker"));

    // The icon: a PNG of 180 x 180, whole.
    let icon = |port: u16| {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(b"GET /easy/icon.png HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        let end = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let body = out.split_off(end);
        (String::from_utf8(out).unwrap().to_lowercase(), body)
    };
    let (head, png) = icon(port);
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert!(head.contains("content-type: image/png"), "{head}");
    assert!(
        head.contains(&format!("content-length: {}\r", png.len())),
        "{head}"
    );
    assert_eq!(png[..8], *b"\x89PNG\r\n\x1a\n");
    assert_eq!(png[16..24], [0, 0, 0, 180, 0, 0, 0, 180]);

    // The page knows the engine it came from, and the login says which engine answers.
    let version = env!("CARGO_PKG_VERSION");
    assert!(page.contains(&format!("var VERSION = '{version}';")));
    assert_eq!(
        easy_login(port, "password", EASY).1["version"],
        json!(version)
    );

    // Off with its page, also while the patch page keeps the listener on.
    turn_on(&mut app, port);
    send(&mut app, json!({"cmd": "remote.easy_off"}));
    until(&mut app, "the Easy page off", |m| {
        m["type"] == "remote" && m["remote"]["easy"]["on"] == false
    });
    assert!(icon(port).0.starts_with("http/1.1 404"));
}
