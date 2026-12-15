//! MVR import on the real binary (VZE-09): `specs/modules/patch.md` PAT-53. The plan to the asking
//! client, the import as one undo step, the profiles and kept `.gdtf` files written after it, the
//! stage copy, and a refused import that changes no file. What the plan holds is
//! `cmdmx-core/tests/mvr.rs`.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use common::library_loaded;
use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

const PAR_SPEC: &str = "Colourmotion Test@Test RGBW Par.gdtf";
const SPOT_SPEC: &str = "Colourmotion Test@Test Spot 300.gdtf";
const PAR: &str = "Colourmotion Test/Test RGBW Par";
const SPOT: &str = "Colourmotion Test/Test Spot 300";
const FRONT_1: &str = "a1b2c3d4-0001-4000-8000-000000000001";

/// Kills the daemon when the test ends, passed or not.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Below the ephemeral ranges and never bound here, as in `merge.rs`; a block of its own.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = 30_000 + (std::process::id() % 40) as u16 * 50;
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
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

fn send(ws: &mut WebSocket<TcpStream>, mut cmd: Value) {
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

/// The messages that arrive within `wait`, for checking what did not come.
fn drain(ws: &mut WebSocket<TcpStream>, wait: Duration) -> Vec<Value> {
    ws.get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let deadline = Instant::now() + wait;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(t)) => seen.push(serde_json::from_str(&t).unwrap()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => panic!("{e}"),
        }
    }
    ws.get_mut()
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    seen
}

fn len(v: &Value) -> usize {
    v.as_array().unwrap().len()
}

fn read_soon(path: &Path, ok: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(v) = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(&ok)
        {
            return v;
        }
        assert!(Instant::now() < deadline, "{} never came", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn bytes_soon(path: &Path) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(b) = std::fs::read(path) {
            return b;
        }
        assert!(Instant::now() < deadline, "{} never came", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Every file below `dir` (relative path → bytes); a missing folder is empty.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let rel = p.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures")
        .canonicalize()
        .unwrap()
}

fn zip_of(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in files {
        w.start_file(*name, opts).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn gdtf_archive(folder: &str) -> Vec<u8> {
    let xml = std::fs::read(
        fixtures_dir()
            .join("gdtf")
            .join(folder)
            .join("description.xml"),
    )
    .unwrap();
    zip_of(&[("description.xml", xml)])
}

fn plot_xml() -> String {
    std::fs::read_to_string(fixtures_dir().join("mvr/GeneralSceneDescription.xml")).unwrap()
}

/// The test plot with both GDTF files, written to `path`; its bytes.
fn write_mvr(path: &Path, xml: &str) -> Vec<u8> {
    let bytes = zip_of(&[
        ("GeneralSceneDescription.xml", xml.as_bytes().to_vec()),
        (PAR_SPEC, gdtf_archive("rgbw-par")),
        (SPOT_SPEC, gdtf_archive("spot")),
    ]);
    std::fs::write(path, &bytes).unwrap();
    bytes
}

struct Rig {
    _daemon: Daemon,
    port: u16,
    dir: PathBuf,
    shows: PathBuf,
    profiles: PathBuf,
    app: WebSocket<TcpStream>,
}

/// A daemon in a fresh temp folder with its own user profiles folder, on a new empty show "Plot"
/// that is already on disk.
fn start(test: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("cmdmx-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let shows = dir.join("Shows");
    let profiles = dir.join("Profiles");
    let port = free_port();
    let daemon = Daemon(
        Command::new(env!("CARGO_BIN_EXE_cmdmx-daemon"))
            .env("HOME", &dir)
            .args(["--no-artnet", "--no-sacn", "--no-serial"])
            .args(["--ipc-port", &port.to_string()])
            .arg("--show-dir")
            .arg(&shows)
            .arg("--profiles-dir")
            .arg(&profiles)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut app = connect(port);
    recv(&mut app); // the Demo's snapshot
    library_loaded(&mut app);
    send(&mut app, json!({"cmd": "show.new", "name": "Plot"}));
    until(&mut app, "the empty show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Plot"
    });
    read_soon(&shows.join("Plot.cmdmx.json"), |v| {
        v["meta"]["name"] == "Plot" || v["schema_version"].is_number()
    });
    Rig {
        _daemon: daemon,
        port,
        dir,
        shows,
        profiles,
        app,
    }
}

fn refusal_says(m: &Value, what: &str) -> bool {
    (m["type"] == "warning" || m["type"] == "error")
        && m["message"].as_str().unwrap_or("").contains(what)
}

fn show_fixtures(shows: &Path, ok: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let v = read_soon(&shows.join("Plot.cmdmx.json"), |v| {
        v["patch"]["fixtures"].as_array().is_some_and(|f| ok(f))
    });
    v["patch"]["fixtures"].as_array().unwrap().clone()
}

#[test]
fn pat_53_read_answers_the_asker_with_the_plan_and_writes_nothing() {
    let mut rig = start("pat53-read");
    let mut other = connect(rig.port);
    recv(&mut other);
    let path = rig.dir.join("plot.mvr");
    write_mvr(&path, &plot_xml());
    let before_shows = files(&rig.shows);

    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr.read", "path": path}),
    );
    let plan = until(&mut rig.app, "the plan", |m| {
        m["type"] == "patch.import_mvr.plan"
    });
    assert_eq!(len(&plan["fixtures"]), 4);
    let numbers: Vec<_> = plan["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["number"].as_u64().unwrap())
        .collect();
    assert_eq!(numbers, [101, 102, 103, 104]);
    assert_eq!(plan["fixtures"][0]["uuid"], FRONT_1);
    assert_eq!(plan["fixtures"][1]["universe"], 2);
    assert_eq!(plan["fixtures"][1]["address"], 5);
    assert_eq!(plan["profiles"], json!([PAR, SPOT]));
    assert_eq!(plan["stage"], true, "the show has no stage file yet");

    // To the asking client only; nothing written.
    let seen = drain(&mut other, Duration::from_millis(500));
    assert!(
        seen.iter().all(|m| m["type"] != "patch.import_mvr.plan"),
        "{seen:?}"
    );
    assert!(files(&rig.profiles).is_empty());
    assert_eq!(files(&rig.shows), before_shows);

    // A file that is missing or not an MVR is refused, naming it.
    let junk = rig.dir.join("junk.mvr");
    std::fs::write(&junk, "not a zip").unwrap();
    for (p, says) in [(rig.dir.join("nope.mvr"), "nope.mvr"), (junk, "junk.mvr")] {
        send(
            &mut rig.app,
            json!({"cmd": "patch.import_mvr.read", "path": p}),
        );
        let m = until(&mut rig.app, says, |m| {
            m["type"] == "warning" || m["type"] == "error" || m["type"] == "patch.import_mvr.plan"
        });
        assert!(refusal_says(&m, says), "{m}");
    }
}

#[test]
fn pat_53_import_patches_saves_the_profiles_and_the_stage_and_undo_keeps_them() {
    let mut rig = start("pat53-import");
    let path = rig.dir.join("plot.mvr");
    let mvr = write_mvr(&path, &plot_xml());

    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": path, "offset": {"x": 1.0, "y": 0.0, "z": 0.0}}),
    );
    // One undo step.
    until(&mut rig.app, "the undo label", |m| {
        m["type"] == "undo" && !m["undo"].is_null()
    });
    let fixtures = show_fixtures(&rig.shows, |f| f.len() == 4);
    let front = fixtures.iter().find(|f| f["name"] == "Front 1").unwrap();
    assert_eq!(front["number"], 101);
    assert_eq!(front["profile"], PAR);
    assert_eq!(front["uuid"], FRONT_1, "the MVR's uuid is kept");
    assert!((front["place"]["x"].as_f64().unwrap() + 1.0).abs() < 1e-3);
    let spot2 = fixtures.iter().find(|f| f["name"] == "Spot 2").unwrap();
    assert!(spot2.get("place").is_none_or(Value::is_null), "{spot2}");
    // Every fixture has a uuid (PAT-52).
    assert!(fixtures.iter().all(|f| f["uuid"].is_string()));

    // The new profiles are user profiles now, each with its kept file, byte for byte.
    for (model, folder) in [("Test RGBW Par", "rgbw-par"), ("Test Spot 300", "spot")] {
        let stem = format!("Colourmotion Test - {model}");
        let json = read_soon(&rig.profiles.join(format!("{stem}.json")), |v| {
            v["gdtf_file"].is_string()
        });
        assert_eq!(json["gdtf_file"], format!("{stem}.gdtf"));
        assert_eq!(
            bytes_soon(&rig.profiles.join(format!("{stem}.gdtf"))),
            gdtf_archive(folder)
        );
    }
    // The MVR is the show's stage file now.
    let stage = rig.shows.join("Plot.mvr");
    assert_eq!(bytes_soon(&stage), mvr);

    // Undo takes back the patch and the places; the profiles and the stage file stay.
    let profiles = files(&rig.profiles);
    send(&mut rig.app, json!({"cmd": "undo"}));
    show_fixtures(&rig.shows, <[Value]>::is_empty);
    assert_eq!(files(&rig.profiles), profiles);
    assert_eq!(std::fs::read(&stage).unwrap(), mvr);

    // With a stage file there, the plan says so and a second import leaves it as it is.
    let second = rig.dir.join("second.mvr");
    write_mvr(&second, &plot_xml().replace("Front 1", "Front A"));
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr.read", "path": second}),
    );
    let plan = until(&mut rig.app, "the second plan", |m| {
        m["type"] == "patch.import_mvr.plan"
    });
    assert_eq!(plan["stage"], false);
    // The par and the spot are user profiles now: nothing new to save.
    assert_eq!(plan["profiles"], json!([]));
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": second}),
    );
    show_fixtures(&rig.shows, |f| f.iter().any(|f| f["name"] == "Front A"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(std::fs::read(&stage).unwrap(), mvr);
}

/// PAT-53 (amended for VZE-11, UI-104): the dry run takes the import's `offset` and `skip`, so the
/// plan is what the import will do.
#[test]
fn pat_53_read_takes_offset_and_skip() {
    let mut rig = start("pat53-read-skip");
    let path = rig.dir.join("plot.mvr");
    write_mvr(&path, &plot_xml());
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr.read", "path": path}),
    );
    let first = until(&mut rig.app, "the plan", |m| {
        m["type"] == "patch.import_mvr.plan"
    });
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr.read", "path": path,
               "offset": {"x": 1.0, "y": -2.0, "z": 0.5},
               "skip": ["A1B2C3D4-0002-4000-8000-000000000002"]}),
    );
    let plan = until(&mut rig.app, "the plan with skip", |m| {
        m["type"] == "patch.import_mvr.plan"
    });
    assert_eq!(len(&plan["fixtures"]), 3, "{plan}");
    assert!(plan["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["uuid"] != "a1b2c3d4-0002-4000-8000-000000000002"));
    let (a, b) = (&first["fixtures"][0], &plan["fixtures"][0]);
    assert_eq!(a["uuid"], b["uuid"]);
    if a["place"].is_object() {
        for (k, d) in [("x", 1.0), ("y", -2.0), ("z", 0.5)] {
            let moved = b["place"][k].as_f64().unwrap() - a["place"][k].as_f64().unwrap();
            assert!((moved - d).abs() < 1e-4, "{k}: {moved}");
        }
    } else {
        panic!("the first fixture of the plot is placed: {a}");
    }
}

#[test]
fn pat_53_skip_leaves_a_fixture_out_of_the_patch() {
    let mut rig = start("pat53-skip");
    let path = rig.dir.join("plot.mvr");
    write_mvr(&path, &plot_xml());
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": path,
               "skip": ["a1b2c3d4-0002-4000-8000-000000000002"]}),
    );
    let fixtures = show_fixtures(&rig.shows, |f| f.len() == 3);
    assert!(fixtures.iter().all(|f| f["name"] != "Front 2"));
}

#[test]
fn pat_53_refused_import_leaves_library_unchanged() {
    let mut rig = start("pat53-refused");
    // A user profile already there, which must stay as it is.
    std::fs::create_dir_all(&rig.profiles).unwrap();
    std::fs::write(rig.profiles.join("Mine - Lamp.json"), "{}").unwrap();
    // The first GDTF file is new; the last fixture, Spot 2, lands on Spot 1's channels.
    let path = rig.dir.join("clash.mvr");
    write_mvr(&path, &plot_xml().replace(">1.30<", ">1.25<"));
    std::thread::sleep(Duration::from_millis(500)); // the new show settled on disk
    let (before_profiles, before_shows) = (files(&rig.profiles), files(&rig.shows));

    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": path}),
    );
    let m = until(&mut rig.app, "the refusal", |m| {
        m["type"] == "warning" || m["type"] == "error"
    });
    assert!(refusal_says(&m, "103"), "names the fixture it hits: {m}");
    // Give a writer that should not run the time to run, and a save the time to happen.
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        files(&rig.profiles),
        before_profiles,
        "the user profiles folder"
    );
    assert_eq!(
        files(&rig.shows),
        before_shows,
        "the show and the show folder"
    );
}

// --- SHW-49: `show.export_mvr {path}` on the real binary (VZE-10). What the file holds is
// `cmdmx-core/tests/mvr.rs`; here the kept files from the library, the stage file, the write and
// its warning.

fn unzip(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            (f.name().to_string(), data)
        })
        .collect()
}

/// The GDTF file the export wrote for the fixtures of `spec`'s make and model.
fn spec_file<'a>(files: &'a BTreeMap<String, Vec<u8>>, model: &str) -> &'a Vec<u8> {
    files
        .iter()
        .find(|(name, _)| name.ends_with(".gdtf") && name.contains(model))
        .map(|(_, b)| b)
        .unwrap_or_else(|| panic!("no GDTF for {model} in {:?}", files.keys()))
}

/// Import the test plot into "Plot" and wait for its kept files.
fn imported(rig: &mut Rig) {
    let path = rig.dir.join("plot.mvr");
    write_mvr(&path, &plot_xml());
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": path}),
    );
    show_fixtures(&rig.shows, |f| f.len() == 4);
    for model in ["Test RGBW Par", "Test Spot 300"] {
        bytes_soon(
            &rig.profiles
                .join(format!("Colourmotion Test - {model}.gdtf")),
        );
    }
    bytes_soon(&rig.shows.join("Plot.mvr"));
}

fn export(rig: &mut Rig, path: &Path) -> Value {
    send(
        &mut rig.app,
        json!({"cmd": "show.export_mvr", "path": path}),
    );
    until(&mut rig.app, "the export's answer", |m| {
        // The import's own warnings (a universe's new output) may still be on the socket.
        m["type"] == "show.export_mvr" || refusal_says(m, "Cannot write the MVR")
    })
}

#[test]
fn shw_49_export_writes_kept_files_the_stage_and_imports_back() {
    let mut rig = start("shw49-export");
    imported(&mut rig);
    let mut other = connect(rig.port);
    recv(&mut other);
    let out = rig.dir.join("out/Plot export.mvr");
    let answer = export(&mut rig, &out);
    assert_eq!(answer["type"], "show.export_mvr", "{answer}");
    assert_eq!(answer["path"], out.to_string_lossy().as_ref());
    // To the asking client only.
    let seen = drain(&mut other, Duration::from_millis(500));
    assert!(
        seen.iter().all(|m| m["type"] != "show.export_mvr"),
        "{seen:?}"
    );
    // Written via a temp file: none is left beside it.
    let names: Vec<_> = std::fs::read_dir(out.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Plot export.mvr"]);

    let files = unzip(&std::fs::read(&out).unwrap());
    // The kept files match the show's copies: written as they are.
    assert_eq!(
        spec_file(&files, "Test RGBW Par"),
        &gdtf_archive("rgbw-par")
    );
    assert_eq!(spec_file(&files, "Test Spot 300"), &gdtf_archive("spot"));
    // The stage file (the plot itself, PAT-53) gave its layer, without its fixtures twice.
    let xml = String::from_utf8(files["GeneralSceneDescription.xml"].clone()).unwrap();
    assert!(xml.contains("name=\"Lighting\""), "{xml}");
    assert_eq!(
        xml.matches(FRONT_1).count() + xml.matches(&FRONT_1.to_uppercase()).count(),
        1
    );

    // PAT-53 of the export into a new show gives the same patch.
    send(&mut rig.app, json!({"cmd": "show.new", "name": "Back"}));
    until(&mut rig.app, "the new show", |m| {
        m["type"] == "snapshot" && m["show"]["name"] == "Back"
    });
    send(
        &mut rig.app,
        json!({"cmd": "patch.import_mvr", "path": out}),
    );
    let back = read_soon(&rig.shows.join("Back.cmdmx.json"), |v| {
        v["patch"]["fixtures"]
            .as_array()
            .is_some_and(|f| f.len() == 4)
    });
    let key = |f: &Value| {
        (
            f["number"].as_u64(),
            f["name"].as_str().map(String::from),
            f["profile"].as_str().map(String::from),
            f["universe"].as_u64(),
            f["address"].as_u64(),
            f["uuid"].as_str().map(String::from),
            f["place"].is_null(),
        )
    };
    let plot = show_fixtures(&rig.shows, |f| f.len() == 4);
    let mut a: Vec<_> = plot.iter().map(key).collect();
    let mut b: Vec<_> = back["patch"]["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(key)
        .collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
}

#[test]
fn shw_49_a_profile_reimported_with_other_modes_exports_a_made_gdtf() {
    let mut rig = start("shw49-reimport");
    imported(&mut rig);
    // The library's par now has an 8ch mode in place of 6ch; the show keeps 4ch and 6ch.
    let xml = std::fs::read_to_string(fixtures_dir().join("gdtf/rgbw-par/description.xml"))
        .unwrap()
        .replace("Name=\"6ch\"", "Name=\"8ch\"");
    let other = rig.dir.join("Colourmotion Test@Test RGBW Par.gdtf");
    std::fs::write(&other, zip_of(&[("description.xml", xml.into_bytes())])).unwrap();
    send(
        &mut rig.app,
        json!({"cmd": "library.import_gdtf", "path": other}),
    );
    until(&mut rig.app, "the re-import", |m| {
        m["type"] == "library.imported"
    });

    let out = rig.dir.join("reimport.mvr");
    assert_eq!(export(&mut rig, &out)["type"], "show.export_mvr");
    let files = unzip(&std::fs::read(&out).unwrap());
    let par = spec_file(&files, "Test RGBW Par");
    assert_ne!(
        par,
        &std::fs::read(&other).unwrap(),
        "not the library's new file"
    );
    let made = cmdmx_core::library::gdtf::import(par, "gdtf:made")
        .unwrap()
        .profile;
    let modes: Vec<_> = made.modes.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(modes, ["4ch", "6ch"], "the show's modes");
}

#[test]
fn shw_49_a_failed_write_is_a_warning() {
    let mut rig = start("shw49-fail");
    imported(&mut rig);
    // A file where the folder should be.
    let blocker = rig.dir.join("blocker");
    std::fs::write(&blocker, "a file").unwrap();
    let answer = export(&mut rig, &blocker.join("out.mvr"));
    assert!(refusal_says(&answer, "Cannot write the MVR"), "{answer}");
}
