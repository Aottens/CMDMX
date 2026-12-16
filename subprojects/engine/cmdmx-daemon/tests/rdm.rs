//! RDM over Art-Net on the real tick (OUT-44, OUT-45, PAT-51, IPC-69): `rdm.discover` is an ask
//! answered to the asker and passes the lock; `rdm.identify`, `rdm.address` and `rdm.personality`
//! are live and refused while locked; `patch.rdm` is an edit. The node is the simulated one of
//! `src/rdm/sim.rs` on 127.0.0.1 (no RDM node on the desk, P1-45 question 7).
//!
//! OUT-43: the first start has every output off and points the Demo's Art-Net node at 127.0.0.1
//! (the others disabled); the second start has only Art-Net on, so nothing leaves loopback.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;
#[path = "../src/rdm/sim.rs"]
mod sim;

use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use cmdmx_protocols::rdm::Uid;
use common::library_loaded;
use serde_json::{json, Value};
use sim::{SimDevice, SimNode};
use tungstenite::{Message, WebSocket};

const DIMMER: Uid = Uid::new(0x4150, 0x0000_0101);
const SPOT: Uid = Uid::new(0x4150, 0x0000_0102);

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// As `lock.rs`: below the ephemeral ranges, never bound here.
/// The first port for a test process. It stays under Linux's ephemeral range (32 768+): a port in
/// it can be a client's source port when the daemon binds, and the daemon then exits (FIX-38).
fn port_base(pid: u32) -> u16 {
    30_000 + (pid % 2_500) as u16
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

/// The second start: only Art-Net on, RDM to the simulated node's port on 127.0.0.1.
fn daemon_artnet_only(dir: &Path, port: u16, node_port: u16) -> Daemon {
    Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            // OUT-43: loopback
            .env("HOME", dir)
            .args(["--no-sacn", "--no-serial", "--ipc-port", &port.to_string()])
            .args(["--rdm-node-port", &node_port.to_string()])
            .arg("--show-dir")
            .arg(dir.join("Shows"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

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
        assert!(Instant::now() < deadline, "no exit within 5 s of SIGTERM");
        std::thread::sleep(Duration::from_millis(50));
    }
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

fn device(rdm: &Value, uid: Uid) -> &Value {
    rdm["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["uid"] == uid.to_string())
        .unwrap_or_else(|| panic!("{uid} not in {rdm}"))
}

/// First start: every enabled Art-Net node of the Demo to 127.0.0.1; returns the first one's
/// id, line and port-address.
fn point_artnet_at_loopback(dir: &Path) -> (Value, Value, u16) {
    let port = free_port();
    let mut first = daemon(dir, port);
    let mut ws = connect(port);
    let snapshot = recv(&mut ws);
    let nodes: Vec<Value> = snapshot["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "artnet" && n["enabled"] == true)
        .cloned()
        .collect();
    assert!(!nodes.is_empty(), "the Demo has an Art-Net node");
    for n in &nodes {
        send(
            &mut ws,
            json!({"cmd": "output.edit", "id": n["id"], "target": "127.0.0.1"}),
        );
    }
    until(&mut ws, "every Art-Net node on 127.0.0.1", |m| {
        m["outputs"].as_array().is_some_and(|o| {
            o.iter()
                .filter(|n| n["kind"] == "artnet" && n["enabled"] == true)
                .all(|n| n["target"] == "127.0.0.1")
        })
    });
    sigterm_and_wait(&mut first.0);
    let n = &nodes[0];
    let pa = u16::try_from(n["port_address"].as_u64().unwrap()).unwrap();
    (n["id"].clone(), n["line"].clone(), pa)
}

#[test]
fn out_44_45_pat_51_ipc_69_rdm_over_ipc_against_the_simulated_node() {
    let dir = folder("rdm");
    let (node, line, port_address) = point_artnet_at_loopback(&dir);
    let mut dimmer = SimDevice::new(DIMMER, "Generic", "Dimmer", 401, &[1, 2]);
    dimmer.personality = 2;
    let spot = SimDevice::new(SPOT, "Acme", "Spot 300", 450, &[12]);
    let sim = SimNode::spawn(0, port_address, vec![dimmer, spot]);

    let port = free_port();
    let _daemon = daemon_artnet_only(&dir, port, sim.addr.port());
    let mut app = connect(port);
    let mut other = connect(port);
    assert_eq!(recv(&mut app)["type"], "snapshot");
    assert_eq!(recv(&mut other)["type"], "snapshot");
    library_loaded(&mut app);

    // OUT-44: the answer goes to the asker.
    send(&mut app, json!({"cmd": "rdm.discover"}));
    let found = until(&mut app, "the rdm answer", |m| m["type"] == "rdm");
    let d = device(&found, DIMMER);
    assert_eq!(d["node"], node);
    assert_eq!(d["universe"], line);
    assert_eq!(d["manufacturer"], "Generic");
    assert_eq!(d["model"], "Dimmer");
    assert_eq!(d["address"], 401);
    assert_eq!(d["footprint"], 2);
    assert_eq!(d["personality"], 2);
    assert_eq!(d["personalities"], 2);
    assert_eq!(d["patched"], Value::Null);
    assert_eq!(device(&found, SPOT)["footprint"], 12);

    // IPC-69: while locked the sets are refused, discover is still answered.
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": true, "code": "1234"}),
    );
    until(&mut app, "locked", |m| {
        m["type"] == "locked" && m["locked"] == true
    });
    send(
        &mut app,
        json!({"cmd": "rdm.identify", "uid": DIMMER.to_string(), "on": true}),
    );
    until(&mut app, "the lock's warning", |m| {
        m["type"] == "warning" && m["message"] == "Console is locked"
    });
    send(&mut app, json!({"cmd": "rdm.discover", "node": node}));
    until(&mut app, "the rdm answer while locked", |m| {
        m["type"] == "rdm"
    });
    assert!(!sim.devices()[0].identify, "nothing reached the device");
    send(
        &mut app,
        json!({"cmd": "lock.set", "on": false, "code": "1234"}),
    );
    until(&mut app, "unlocked", |m| {
        m["type"] == "locked" && m["locked"] == false
    });

    // OUT-45: an ACK updates the list, for every client.
    send(
        &mut app,
        json!({"cmd": "rdm.address", "uid": DIMMER.to_string(), "address": 420}),
    );
    let moved = until(&mut other, "the moved device", |m| {
        m["type"] == "rdm" && device(m, DIMMER)["address"] == 420
    });
    assert_eq!(device(&moved, DIMMER)["address"], 420);
    assert_eq!(sim.devices()[0].address, 420);

    // PAT-51: patched at the device's own universe and address, one undo step.
    send(
        &mut app,
        json!({"cmd": "patch.rdm", "uids": [DIMMER.to_string()]}),
    );
    // IPC-31: the undo delta comes before the fixtures delta.
    until(&mut app, "the undo label", |m| {
        m["type"] == "undo" && m["undo"] == "Patch RDM 1 device"
    });
    let patched = until(&mut app, "the patched dimmer", |m| {
        m["fixtures"].as_array().is_some_and(|f| {
            f.iter()
                .any(|f| f["universe"] == line && f["address"] == 420)
        })
    });
    let fixture = patched["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["universe"] == line && f["address"] == 420)
        .unwrap()
        .clone();
    assert_eq!(fixture["profile"], "Generic/Dimmer");
    assert_eq!(fixture["mode"], "2 channel 16-bit");
    // The list shows it patched now.
    send(&mut app, json!({"cmd": "rdm.discover"}));
    let after = until(&mut app, "the rdm answer", |m| m["type"] == "rdm");
    assert_eq!(device(&after, DIMMER)["patched"], fixture["number"]);

    // PAT-51 / PAT-03: the spot at 450 would clash with nothing; a second dimmer patch clashes.
    send(
        &mut app,
        json!({"cmd": "patch.rdm", "uids": [DIMMER.to_string()]}),
    );
    until(&mut app, "the clash refused", |m| {
        m["type"] == "warning" || m["type"] == "error"
    });
}

#[test]
fn rdm_test_ports_stay_below_the_ephemeral_range() {
    // FIX-38: a few dozen ports above the highest base must stay below 32 768.
    let highest = (0..10_000).map(port_base).max().unwrap_or(0);
    assert!(
        highest + 100 < 32_768,
        "port base {highest} reaches the ephemeral range"
    );
}
