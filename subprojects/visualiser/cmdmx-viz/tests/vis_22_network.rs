//! `cmdmx-viz --show <file> --artnet / --sacn`: `specs/modules/visualiser.md` VIS-22.
//!
//! The show is a copy of the church demo with fixture 101 (a `wash`: Dimmer on its channel 1) moved to line 9, so
//! a CMDMX on this Mac sending lines 1 and 2 cannot disturb the test. Packets go to 127.0.0.1 only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use cmdmx_protocols::{artnet, sacn};
use serde_json::{json, Value};

const SHOW: &str = include_str!("../../../../tests/fixtures/shows/church-demo.cmdmx.json");

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-viz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The church demo with 101 on line 9, address 1, and `place` when given.
fn write_show(path: &Path, place: Option<Value>) {
    let mut show: Value = serde_json::from_str(SHOW).unwrap();
    let f = (show["patch"]["fixtures"].as_array_mut().unwrap().iter_mut())
        .find(|f| f["id"] == 101)
        .unwrap();
    f["universe"] = json!(9);
    f["address"] = json!(1);
    if let Some(p) = place {
        f["place"] = p;
    }
    std::fs::write(path, show.to_string()).unwrap();
}

fn viz(args: &[&str]) -> (Kill, Receiver<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
        .arg("--headless")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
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

/// Body 101 of the printed scenes, until `pred` holds; `send` runs every 100 ms meanwhile (the
/// listener may not be bound yet). Fails after 15 s.
fn body_until(
    lines: &Receiver<String>,
    what: &str,
    send: impl Fn(),
    pred: impl Fn(&Value) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        assert!(Instant::now() < deadline, "never saw {what}");
        send();
        while let Ok(line) = lines.recv_timeout(Duration::from_millis(100)) {
            let Some(json) = line.strip_prefix("scene ") else {
                continue;
            };
            let s: Value = serde_json::from_str(json).unwrap();
            let b = (s["bodies"].as_array().unwrap().iter()).find(|b| b["id"] == 101);
            if b.is_some_and(&pred) {
                return;
            }
        }
    }
}

fn dimmer(b: &Value) -> Option<f64> {
    b["head"]["i"].as_f64()
}

#[test]
fn vis_22_network_flags_without_a_show_are_refused_at_start() {
    for args in [
        &["--artnet"][..],
        &["--sacn"],
        &["--artnet", "--sacn"],
        &["--show"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?} was accepted");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(args[0]), "{args:?}: {err}");
    }
}

#[test]
fn vis_22_art_net_and_sacn_reach_the_head_state_and_the_show_is_read_again() {
    let dir = temp_dir("network");
    let show = dir.join("Test.cmdmx.json");
    write_show(&show, None);
    let (_viz, lines) = viz(&["--show", show.to_str().unwrap(), "--artnet", "--sacn"]);
    let out = UdpSocket::bind("127.0.0.1:0").unwrap();

    // Line 9 is Art-Net port-address 8.
    let art = artnet::art_dmx(8, 1, 0, &[128; 512]).unwrap();
    body_until(
        &lines,
        "Art-Net at 50 %",
        || {
            let _ = out.send_to(&art, ("127.0.0.1", artnet::PORT));
        },
        |b| dimmer(b).is_some_and(|i| (i - 128.0 / 255.0).abs() < 1e-3),
    );

    // sACN universe 9 is line 9; unicast, as a console may send it.
    let e131 = sacn::data_packet(&[3; 16], "test", 100, 1, 9, &[255; 512]).unwrap();
    body_until(
        &lines,
        "sACN at full",
        || {
            let _ = out.send_to(&e131, ("127.0.0.1", sacn::PORT));
        },
        |b| dimmer(b) == Some(1.0),
    );

    write_show(
        &show,
        Some(json!({"x": 1.0, "y": 2.0, "z": 4.0, "rot": 0.0})),
    );
    body_until(
        &lines,
        "the show read again",
        || {},
        |b| b["placed"] == true && dimmer(b) == Some(1.0),
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The CPU seconds `ps` reports for `pid` (`[[dd-]hh:]mm:ss[.ff]` on Linux and macOS).
fn cpu_seconds(pid: u32) -> f64 {
    let out = Command::new("ps")
        .args(["-o", "time=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let text = text.trim();
    let (days, clock) = text.split_once('-').unwrap_or(("0", text));
    clock
        .split(':')
        .fold(days.parse::<f64>().unwrap() * 24.0, |acc, part| {
            acc * 60.0 + part.parse::<f64>().unwrap()
        })
}

#[test]
fn vis_22_a_source_with_nothing_to_listen_on_waits_without_spinning() {
    // `--show` alone is accepted (VIS-22 does not refuse it); with no listener the thread must still wait between
    // its once-a-second show checks, not spin a core (FIX-46).
    let dir = temp_dir("idle");
    let show = dir.join("show.cmdmx.json");
    write_show(&show, None);
    let (child, lines) = viz(&["--show", show.to_str().unwrap()]);
    lines
        .recv_timeout(Duration::from_secs(10))
        .expect("the scene from the show file");
    let before = cpu_seconds(child.0.id());
    std::thread::sleep(Duration::from_secs(3));
    let used = cpu_seconds(child.0.id()) - before;
    assert!(
        used < 1.0,
        "{used} CPU seconds in 3 s with nothing to listen on"
    );
}
