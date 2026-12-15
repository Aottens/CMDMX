//! `cmdmx-viz` as a client of a real daemon: `specs/modules/visualiser.md` VIS-03 and VIS-07, and the
//! scene's decoder against the daemon's own output (VIS-15, VIS-16).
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

/// macOS sets close-on-exec after the socket exists: a child started while `free_port` holds its
/// listener would inherit it. So no child starts while a listener is open (FIX-94).
static SPAWN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn free_port() -> u16 {
    let _guard = SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
    // `listener` drops before `_guard` (reverse declaration order).
}

/// Starts a child process.
fn spawn(cmd: &mut Command) -> Child {
    let _guard = SPAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cmd.spawn().unwrap()
}

fn temp_home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-viz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn daemon(home: &Path, port: u16) -> Kill {
    Kill(spawn(
        Command::new(daemon_binary())
            .env("HOME", home)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(home.join("Shows"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    ))
}

/// `cmdmx-viz` with `args`, and its stdout as a channel of lines.
fn viz(args: &[&str]) -> (Kill, Receiver<String>) {
    let mut child = spawn(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
            .arg("--headless")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    );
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
        let out = spawn(
            Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
                .args(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        )
        .wait_with_output()
        .unwrap();
        assert!(!out.status.success(), "{args:?} was accepted");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(args[0]), "{args:?}: {err}");
    }
}

// VIS-21: cmdmx-viz watches every line (IPC-75) and decodes each body from it.

/// The body `id` of a printed scene, once it has a decoded head for which `pred` holds.
fn head_until(lines: &Receiver<String>, what: &str, id: u64, pred: impl Fn(&Value) -> bool) {
    until(lines, what, |l| {
        let Some(json) = l.strip_prefix("scene ") else {
            return false;
        };
        let s: Value = serde_json::from_str(json).unwrap();
        (s["bodies"].as_array().unwrap().iter())
            .find(|b| b["id"] == id)
            .is_some_and(|b| !b["head"].is_null() && pred(&b["head"]))
    });
}

#[test]
fn vis_21_a_fader_up_reaches_the_head_state() {
    let home = temp_home("lines");
    let port = free_port();
    let _daemon = daemon(&home, port);
    let (_viz, lines) = viz(&["--ipc-port", &port.to_string()]);
    // 101 is a Demo/Wash mover in group 1.
    head_until(&lines, "101 decoded", 101, |_| true);

    let mut c = Client::connect(port);
    c.send(serde_json::json!({"v": 1, "cmd": "programmer.select_group", "group": 1}));
    c.send(
        serde_json::json!({"v": 1, "cmd": "programmer.set", "attribute": "Dimmer", "value": 0.6}),
    );
    c.send(serde_json::json!({"v": 1, "cmd": "programmer.set", "attribute": "Pan", "value": 1.0}));
    head_until(&lines, "101 at 60 % and panned", 101, |h| {
        (h["i"].as_f64().unwrap() - 0.6).abs() < 0.01 && h["pan"].as_f64().unwrap() > 100.0
    });
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn vis_21_a_second_universe_patched_is_watched_without_a_restart() {
    let home = temp_home("universe");
    let port = free_port();
    let _daemon = daemon(&home, port);
    let (_viz, lines) = viz(&["--ipc-port", &port.to_string()]);
    head_until(&lines, "the Demo rig decoded", 101, |_| true);

    // The Demo show patches only universe 1.
    let mut c = Client::connect(port);
    c.send(
        serde_json::json!({"v": 1, "cmd": "patch.add", "profile": "Demo/Dimmer",
        "mode": "default", "count": 1, "universe": 3, "address": 1, "number": 900}),
    );
    c.settle("the new fixture", |c| {
        c.scene.bodies.iter().any(|b| b.universe == 3)
    });
    let id = (c.scene.bodies.iter())
        .find(|b| b.universe == 3)
        .unwrap()
        .id;
    head_until(
        &lines,
        "the fixture on line 3 decoded",
        u64::from(id),
        |_| true,
    );
    let _ = std::fs::remove_dir_all(home);
}

// VIS-15, VIS-16: the scene asks the daemon for its profiles and decodes the line the daemon sends.

/// A test client of the daemon: the scene, IPC-58's entries and line 1's DMX (IPC-59), kept current.
struct Client {
    ws: tungstenite::WebSocket<TcpStream>,
    scene: cmdmx_scene::Scene,
    output: std::collections::HashMap<String, (f32, Option<[f32; 3]>)>,
    dmx: Vec<u8>,
    fixtures: Vec<Value>,
}

impl Client {
    fn connect(port: u16) -> Client {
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
        // FIX-94: long for the handshake (a daemon can answer late), short after it for `settle`.
        let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
        ws.get_mut()
            .set_read_timeout(Some(Duration::from_millis(400)))
            .unwrap();
        Client {
            ws,
            scene: cmdmx_scene::Scene::new(cmdmx_scene::Deck::default()),
            output: Default::default(),
            dmx: Vec::new(),
            fixtures: Vec::new(),
        }
    }

    fn send(&mut self, cmd: Value) {
        self.ws
            .send(tungstenite::Message::text(cmd.to_string()))
            .unwrap();
    }

    fn keep(&mut self, text: &str) {
        let v: Value = serde_json::from_str(text).unwrap();
        let entries = match v["type"].as_str() {
            Some("snapshot") => {
                self.fixtures = v["fixtures"].as_array().unwrap().clone();
                &v["output"]
            }
            Some("output") => &v["fixtures"],
            Some("output_dmx") if v["line"] == 1 => {
                self.dmx = (v["channels"].as_array().unwrap().iter())
                    .map(|c| c.as_u64().unwrap() as u8)
                    .collect();
                &Value::Null
            }
            _ => &Value::Null,
        };
        for e in entries.as_array().into_iter().flatten() {
            let rgb = e["rgb"].as_array().map(|c| {
                let c: Vec<f32> = c.iter().map(|x| x.as_f64().unwrap() as f32).collect();
                [c[0], c[1], c[2]]
            });
            let id = match &e["id"] {
                Value::String(s) => s.clone(),
                n => n.to_string(),
            };
            self.output
                .insert(id, (e["i"].as_f64().unwrap() as f32, rgb));
        }
        let applied = self.scene.apply(text);
        assert_eq!(applied.faults, vec![], "faults in {text:.200}");
        for q in self.scene.queries() {
            self.ws.send(tungstenite::Message::text(q)).unwrap();
        }
    }

    /// Reads until nothing arrives for 400 ms (both feeds are at most 25 per second), after `want` holds.
    fn settle(&mut self, what: &str, want: impl Fn(&Client) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            assert!(Instant::now() < deadline, "never settled: {what}");
            match self.ws.read() {
                Ok(tungstenite::Message::Text(t)) => self.keep(t.as_str()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if want(self) {
                        return;
                    }
                }
                Err(e) => panic!("{what}: {e}"),
            }
        }
    }

    fn profiles_in(&self) -> bool {
        let line = vec![0u8; 512];
        !self.scene.bodies.is_empty()
            && (self.scene.bodies.iter()).all(|b| self.scene.decode(b.id, &line).is_some())
    }

    /// VIS-16: every fixture without output behaviour (PAT-45) shows IPC-58's `i` × `rgb`.
    fn assert_light_matches_ipc_58(&self, round: &str) -> usize {
        let mut compared = 0;
        for b in &self.scene.bodies {
            let f = (self.fixtures.iter()).find(|f| f["id"] == b.id).unwrap();
            if f.get("behaviour")
                .is_some_and(|x| x.as_object().is_some_and(|o| !o.is_empty()))
            {
                continue;
            }
            let (i, rgb) = self.output[&b.id.to_string()];
            let want = rgb.unwrap_or(cmdmx_scene::WARM_WHITE).map(|c| c * i);
            let got = self.scene.decode(b.id, &self.dmx).unwrap().head.light(0.0);
            assert!(
                got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.01),
                "{round}: fixture {} decodes {got:?}, IPC-58 gives {want:?} (i {i}, rgb {rgb:?})",
                b.id
            );
            compared += 1;
        }
        compared
    }
}

/// FIX-94: a daemon that is slow to answer the handshake, as when several start at once.
#[test]
fn vis_03_the_test_client_waits_for_a_daemon_that_answers_late() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let late = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_millis(900));
        tungstenite::accept(stream).is_ok()
    });
    let mut c = Client::connect(port);
    assert!(late.join().unwrap(), "the handshake was made");
    // `settle` still sees a pause of 400 ms.
    let limit = c.ws.get_mut().read_timeout().unwrap();
    assert_eq!(limit, Some(Duration::from_millis(400)));
    // Nor is it done waiting while the snapshot is still to come.
    assert!(!c.profiles_in(), "no fixtures yet, so no profiles either");
}

/// FIX-94: a free port is free: no child started at that moment keeps its listener open.
#[test]
fn vis_03_a_free_port_does_not_leak_into_a_child_that_starts_at_that_moment() {
    let spawner = std::thread::spawn(|| {
        // The last 20 stay alive: long enough to hold what they were given.
        let mut alive = std::collections::VecDeque::new();
        for _ in 0..1500 {
            alive.push_back(Kill(spawn(Command::new("sleep").arg("20"))));
            if alive.len() > 20 {
                alive.pop_front();
            }
        }
    });
    let mut leaked = 0;
    while !spawner.is_finished() {
        let port = free_port();
        // A connection to itself (the system may pick the same port) is no listener.
        leaked += usize::from(
            TcpStream::connect(("127.0.0.1", port))
                .is_ok_and(|s| s.local_addr().ok() != s.peer_addr().ok()),
        );
    }
    spawner.join().unwrap();
    assert_eq!(leaked, 0, "ports still open in a child");
}

#[test]
fn vis_15_the_scene_asks_each_demo_profile_and_the_daemon_answers() {
    let home = temp_home("profiles");
    let port = free_port();
    let _daemon = daemon(&home, port);
    let mut c = Client::connect(port);
    c.settle("the profiles", Client::profiles_in);
    assert!(c.scene.bodies.len() > 30, "the Demo rig");
    assert_eq!(c.scene.queries(), Vec::<String>::new(), "each asked once");
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn vis_16_the_decoded_light_equals_ipc_58_on_the_demo_rig() {
    let home = temp_home("decode");
    let port = free_port();
    let _daemon = daemon(&home, port);
    let mut c = Client::connect(port);
    c.send(serde_json::json!({"v": 1, "cmd": "output.watch", "view": "dmx", "line": 1}));
    c.settle("the profiles and line 1", |c| {
        c.profiles_in() && c.dmx.len() == 512
    });
    let n = c.assert_light_matches_ipc_58("at start");
    assert!(n > 30, "compared {n}");

    // Group 1 is the Demo's church rig: washes, RGBW, RGB+Lime and virtual-dimmer pars, dimmers.
    c.send(serde_json::json!({"v": 1, "cmd": "programmer.select_group", "group": 1}));
    c.send(serde_json::json!({"v": 1, "cmd": "fader.set", "playback": 1, "level": 0.8}));
    for (dimmer, hue, saturation) in [(0.6, 0.08, 0.7), (0.25, 0.6, 0.4), (1.0, 0.33, 1.0)] {
        c.send(serde_json::json!({"v": 1, "cmd": "programmer.set", "attribute": "Dimmer", "value": dimmer}));
        c.send(serde_json::json!({"v": 1, "cmd": "programmer.colour", "hue": hue, "saturation": saturation}));
        c.settle("the new values", |c| {
            // A virtual-dimmer par (221) and a wash (101) have taken the dimmer.
            [221, 101].iter().all(|id| {
                (c.output.get(&id.to_string())).is_some_and(|(i, _)| (i - dimmer).abs() < 1e-3)
            })
        });
        let round = format!("Dimmer {dimmer}, hue {hue}");
        assert_eq!(c.assert_light_matches_ipc_58(&round), n);
        let lit = c.scene.decode(221, &c.dmx).unwrap().head;
        assert_eq!(
            lit.i, 1.0,
            "{round}: a virtual dimmer decodes to intensity 1"
        );
        assert!(
            lit.light(0.0).iter().any(|&x| x > 0.1),
            "{round}: 221 is lit"
        );
    }
    let _ = std::fs::remove_dir_all(home);
}
