//! LNK-06: the network listener is found by Bonjour (`specs/modules/link.md`). Runs the daemon on a
//! temp `HOME` and `--show-dir`, turns the listener on from an app client and looks with macOS's own
//! `dns-sd`. A test binary of its own, so no other daemon advertises while it looks. macOS only:
//! `dns_sd` is the system's.

#![cfg(target_os = "macos")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Under 32 500 and never 7322; this binary runs alone.
fn free_port(offset: u16) -> u16 {
    let base = 30_000 + (std::process::id() % 2_400) as u16 + offset;
    (base..32_500)
        .find(|p| *p != 7322 && TcpStream::connect(("127.0.0.1", *p)).is_err())
        .unwrap()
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

fn send(ws: &mut Ws, mut cmd: Value) {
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

/// What `dns-sd` prints in `secs` seconds (it runs until it is killed; it flushes every line).
fn dns_sd(args: &[&str], secs: u64) -> String {
    let out = std::env::temp_dir().join(format!(
        "cmdmx-lnk06-{}-{}.txt",
        std::process::id(),
        args.join("-").replace(['/', ' '], "_")
    ));
    let file = std::fs::File::create(&out).unwrap();
    let child = Command::new("dns-sd")
        .args(args)
        .stdout(file)
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_secs(secs));
    drop(Killed(child));
    let text = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    text
}

/// Whether a browse lists an instance of exactly this name.
fn advertised(name: &str) -> bool {
    dns_sd(&["-B", "_cmdmx._tcp"], 2)
        .lines()
        .filter(|l| l.contains(" Add "))
        .filter_map(|l| l.split_once("_cmdmx._tcp."))
        .any(|(_, instance)| instance.trim() == name)
}

#[test]
fn lnk_06_the_listener_is_advertised_by_bonjour_while_it_is_on() {
    let dir = std::env::temp_dir().join(format!("cmdmx-lnk06-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (ipc, port) = (free_port(0), free_port(50));
    let _daemon = Killed(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            .env("HOME", &dir)
            .args([
                "--no-artnet",
                "--no-sacn",
                "--no-serial",
                "--ipc-port",
                &ipc.to_string(),
            ])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut app = connect(ipc);
    let snap = recv(&mut app);
    let name = snap["link"]["name"].as_str().unwrap().to_string();
    assert!(!advertised(&name), "nothing while off");

    send(
        &mut app,
        json!({"cmd": "link.set", "password": "kerst2026", "port": port}),
    );
    until(&mut app, "the link on", |m| {
        m["type"] == "link" && m["link"]["on"] == true
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    while !advertised(&name) {
        assert!(Instant::now() < deadline, "never advertised as {name}");
    }
    // Its port and the protocol in the TXT record.
    let lookup = dns_sd(&["-L", &name, "_cmdmx._tcp"], 2);
    assert!(lookup.contains(&format!(":{port} ")), "{lookup}");
    assert!(lookup.lines().any(|l| l.trim() == "v=1"), "{lookup}");

    send(&mut app, json!({"cmd": "link.off"}));
    until(&mut app, "the link off", |m| {
        m["type"] == "link" && m["link"]["on"] == false
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    while advertised(&name) {
        assert!(Instant::now() < deadline, "still advertised after link.off");
    }
}
