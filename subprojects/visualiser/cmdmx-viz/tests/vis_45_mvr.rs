//! `cmdmx-viz --mvr <file> --artnet`: `specs/modules/visualiser.md` VIS-45 (amends VIS-22).
//!
//! The MVR holds one RGBW par (`tests/fixtures/gdtf/rgbw-par`, 6ch: Dimmer on its channel 1) on line 9, so a
//! CMDMX on this Mac sending lines 1 and 2 cannot disturb the test. Packets go to 127.0.0.1 only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use cmdmx_protocols::artnet;
use serde_json::Value;

const PAR: &str = include_str!("../../../../tests/fixtures/gdtf/rgbw-par/description.xml");
const SPEC: &str = "Colourmotion Test@Test RGBW Par.gdtf";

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

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in files {
        zip.start_file(*name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A Vectorworks-style MVR with the par "Front 1" at 9.1, at `z` millimetres.
fn write_mvr(path: &Path, z: u32) {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Vectorworks" providerVersion="2025">
  <Scene><Layers><Layer name="Lighting" uuid="C0000000-0000-4000-8000-000000000003"><ChildList>
    <Fixture name="Front 1" uuid="A0000000-0000-4000-8000-000000000001">
      <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{-2000,-1000,{z}}}</Matrix>
      <GDTFSpec>{SPEC}</GDTFSpec><GDTFMode>6ch</GDTFMode>
      <Addresses><Address break="0">9.1</Address></Addresses>
      <FixtureID>11</FixtureID>
    </Fixture>
  </ChildList></Layer></Layers></Scene>
</GeneralSceneDescription>"#
    );
    let gdtf = zip_of(&[("description.xml", PAR.as_bytes())]);
    let bytes = zip_of(&[
        ("GeneralSceneDescription.xml", xml.as_bytes()),
        (SPEC, &gdtf),
    ]);
    // Written beside, then renamed over, so the watcher never reads half a file.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).unwrap();
    std::fs::rename(tmp, path).unwrap();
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

/// "Front 1" of the printed scenes, until `pred` holds; `send` runs every 100 ms meanwhile. Fails after 15 s.
fn front_until(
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
            let b = (s["bodies"].as_array().unwrap().iter()).find(|b| b["name"] == "Front 1");
            if b.is_some_and(&pred) {
                return;
            }
        }
    }
}

#[test]
fn vis_45_mvr_and_show_exclude_each_other_and_the_network_flags_need_one() {
    let refused = |args: &[&str], want: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_cmdmx-viz"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?} was accepted");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(want), "{args:?}: {err}");
    };
    refused(&["--mvr", "a.mvr", "--show", "a.cmdmx.json"], "--mvr");
    refused(&["--artnet"], "--mvr");
    refused(&["--mvr"], "--mvr");
}

#[test]
fn vis_45_an_mvrs_fixture_reaches_the_head_state_and_the_file_is_read_again() {
    let dir = temp_dir("mvr");
    let mvr = dir.join("Plot.mvr");
    write_mvr(&mvr, 4500);
    let (_viz, lines) = viz(&["--mvr", mvr.to_str().unwrap(), "--artnet"]);
    let out = UdpSocket::bind("127.0.0.1:0").unwrap();

    // Line 9 is Art-Net port-address 8.
    let art = artnet::art_dmx(8, 1, 0, &[255; 512]).unwrap();
    front_until(
        &lines,
        "Art-Net at full",
        || {
            let _ = out.send_to(&art, ("127.0.0.1", artnet::PORT));
        },
        |b| b["head"]["i"].as_f64() == Some(1.0) && b["number"] == 11,
    );

    std::thread::sleep(Duration::from_millis(1100)); // a new modification time
    write_mvr(&mvr, 5000);
    front_until(
        &lines,
        "the MVR read again",
        || {},
        |b| b["at"][2].as_f64().is_some_and(|z| (z - 5.0).abs() < 1e-3),
    );
    let _ = std::fs::remove_dir_all(dir);
}
