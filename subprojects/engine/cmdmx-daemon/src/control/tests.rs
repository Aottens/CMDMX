//! VS7-02: the daemon side of the generic MIDI control layer (CTL-06, 08, 14..16, 21, 23..25, 28,
//! 29, 39, 40). Ports are simulated with `MidiEvent`s; the macOS tests at the end use a virtual
//! CoreMIDI port through the real MIDI thread.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cmdmx_core::engine::Engine;
use cmdmx_core::undo::History;
use serde_json::{json, Value};

use super::{runs, Control, MidiEvent, MidiOut, PortInfo};
use crate::ipc::{self, Command};

const NANO: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"cc","channel":1,"number":7},"action":"fader 1","pickup":false},
  {"input":{"kind":"note","channel":1,"number":60},"action":"upper 1"},
  {"input":{"kind":"note","channel":1,"number":61},"action":"page 2"},
  {"input":{"kind":"note","channel":1,"number":62},"action":"key redo"},
  {"input":{"kind":"note","channel":1,"number":70},"action":"keypad Group"},
  {"input":{"kind":"note","channel":1,"number":71},"action":"keypad 1"},
  {"input":{"kind":"note","channel":1,"number":72},"action":"keypad Enter"}
]}"#;

fn tmp(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cmdmx-control-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("control")).unwrap();
    dir
}

/// A control layer in a fresh folder with the `nano` mapping file.
fn setup(test: &str) -> (Control, PathBuf) {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), NANO).unwrap();
    let (c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    (c, dir)
}

fn port(name: &str, output: bool) -> PortInfo {
    PortInfo {
        name: name.into(),
        input: true,
        output,
    }
}

fn ports(c: &mut Control, list: &[PortInfo]) {
    c.event(MidiEvent::Ports(list.to_vec()), 0.0);
}

fn packet(c: &mut Control, device: &str, bytes: &[u8]) {
    c.event(
        MidiEvent::Packet {
            device: device.into(),
            bytes: bytes.to_vec(),
        },
        0.0,
    );
}

fn req(c: &mut Control, json: &str) -> Result<(), String> {
    match ipc::parse_command(json)? {
        Command::Control(r) => c.request(r),
        other => panic!("not a control command: {other:?}"),
    }
}

/// `nano` connected with an output and enabled; it gets the `nano` mapping (CTL-24).
fn enabled(test: &str) -> (Control, PathBuf) {
    let (mut c, dir) = setup(test);
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    (c, dir)
}

fn device<'a>(snapshot: &'a Value, name: &str) -> &'a Value {
    snapshot["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == name)
        .unwrap_or_else(|| panic!("no device {name} in {snapshot}"))
}

fn engine() -> Engine {
    crate::demo_engine().unwrap()
}

fn slot(engine: &Engine, page: u16, slot: u16) -> u32 {
    engine
        .playbacks()
        .find(|p| (p.page, p.slot) == (page, slot))
        .unwrap()
        .id
}

fn level(engine: &Engine, id: u32) -> f32 {
    engine.playback_state(id).map_or(0.0, |s| s.level)
}

/// Run the commands as the tick does: through the history, refusals named by device (CTL-06).
fn run_all(
    engine: &mut Engine,
    history: &mut History,
    cmds: Vec<(String, Command)>,
) -> Vec<String> {
    cmds.into_iter()
        .filter_map(|(dev, cmd)| crate::run_control(engine, history, &dev, cmd, 0.0).err())
        .collect()
}

fn cc7(v: u8) -> [u8; 3] {
    [0xB0, 7, v]
}

// --- CTL-08 devices ------------------------------------------------------

#[test]
fn ctl_08_same_names_are_numbered() {
    let names: Vec<String> = ["BCF2000", "nano", "BCF2000", "BCF2000"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        crate::midi_io::number_names(&names),
        ["BCF2000", "nano", "BCF2000 #2", "BCF2000 #3"]
    );
}

#[test]
fn ctl_08_states_ok_missing_disabled() {
    let (mut c, _) = setup("states");
    ports(&mut c, &[port("nano", true)]);
    let s = c.snapshot();
    let d = device(&s, "nano");
    assert_eq!(d["state"], "Disabled");
    assert_eq!(d["enabled"], false);
    assert_eq!(d["input"], true);
    assert_eq!(d["output"], true);
    assert_eq!(d["errors"], 0);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Ok");
    ports(&mut c, &[]);
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Missing");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":false}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Disabled");
}

#[test]
fn ctl_08_two_devices_run_at_once_each_with_its_own_mapping() {
    let (mut c, dir) = setup("two");
    fs::write(
        dir.join("control/other.json"),
        r#"{"name":"other","device":"other","bindings":[{"input":{"kind":"cc","channel":1,"number":7},"action":"gm","pickup":false}]}"#,
    )
    .unwrap();
    let (mut c2, _) = Control::load(dir.join("control"), dir.join("state.json"));
    std::mem::swap(&mut c, &mut c2);
    ports(&mut c, &[port("nano", false), port("other", false)]);
    for d in ["nano", "other"] {
        let j = format!(r#"{{"v":1,"cmd":"control.enable","device":"{d}","on":true}}"#);
        req(&mut c, &j).unwrap();
    }
    assert_eq!(device(&c.snapshot(), "other")["mapping"], "other");
    packet(&mut c, "nano", &cc7(127));
    packet(&mut c, "other", &cc7(0));
    let e = engine();
    let cmds: Vec<Command> = c.commands(&e, 0.0).into_iter().map(|(_, c)| c).collect();
    assert!(cmds.contains(&Command::FaderSet {
        playback: slot(&e, 1, 1),
        level: 1.0,
        cue: None
    }));
    assert!(cmds.contains(&Command::GrandMasterSet { level: 0.0 }));
}

// --- CTL-24 first sight --------------------------------------------------

#[test]
fn ctl_24_a_new_device_is_disabled_and_does_nothing() {
    let (mut c, _) = setup("new-disabled");
    ports(&mut c, &[port("nano", true)]);
    packet(&mut c, "nano", &cc7(127));
    assert!(c.commands(&engine(), 0.0).is_empty());
    assert!(c.feedback(&engine()).is_empty());
}

#[test]
fn ctl_24_enabled_it_gets_the_matching_mapping_and_it_is_remembered() {
    let (mut c, dir) = enabled("remembered");
    assert_eq!(device(&c.snapshot(), "nano")["mapping"], "nano");
    packet(&mut c, "nano", &cc7(127));
    assert_eq!(c.commands(&engine(), 0.0).len(), 1);
    // A new run: the device is known, enabled, with its mapping, and Missing until it is seen.
    let (mut again, _) = Control::load(dir.join("control"), dir.join("state.json"));
    let s = again.snapshot();
    let d = device(&s, "nano");
    assert_eq!(d["enabled"], true);
    assert_eq!(d["mapping"], "nano");
    assert_eq!(d["state"], "Missing");
    ports(&mut again, &[port("nano", true)]);
    assert_eq!(device(&again.snapshot(), "nano")["state"], "Ok");
}

#[test]
fn ctl_24_without_a_matching_mapping_it_gets_an_empty_one() {
    let (mut c, dir) = setup("empty-mapping");
    ports(&mut c, &[port("APC mini", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"APC mini","on":true}"#,
    )
    .unwrap();
    let s = c.snapshot();
    let name = device(&s, "APC mini")["mapping"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(name, "nano");
    let file = fs::read_to_string(dir.join(format!("control/{name}.json"))).unwrap();
    let (m, _) = cmdmx_control::mapping::Mapping::from_json(&file).unwrap();
    assert!(m.bindings.is_empty());
    assert!(cmdmx_control::mapping::device_matches(
        &m.device, "APC mini"
    ));
}

#[test]
fn ctl_24_a_star_mapping_matches_any_device() {
    let dir = tmp("star");
    fs::write(
        dir.join("control/any.json"),
        r#"{"name":"any","device":"*","bindings":[]}"#,
    )
    .unwrap();
    let (mut c, _) = Control::load(dir.join("control"), dir.join("state.json"));
    ports(&mut c, &[port("whatever", false)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"whatever","on":true}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "whatever")["mapping"], "any");
}

// --- CTL-23 files ----------------------------------------------------------

#[test]
fn ctl_23_control_folder_follows_show_dir() {
    let args = |s: &str| {
        s.split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>()
            .into_iter()
    };
    let cli = crate::parse_args(args("")).unwrap();
    assert!(cli
        .control_dir
        .ends_with("Library/Application Support/CMDMX/control"));
    let cli = crate::parse_args(args("--show-dir /tmp/shows")).unwrap();
    assert_eq!(cli.control_dir, PathBuf::from("/tmp/shows/control"));
}

#[test]
fn ctl_23_state_json_keeps_the_last_show_and_the_devices() {
    let (mut c, dir) = setup("state-json");
    let state = dir.join("state.json");
    let shows = crate::shows::Shows::new(dir.join("Shows"), state.clone());
    shows.remember("Church").unwrap();
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(&state).unwrap()).unwrap();
    assert_eq!(v["last_show"], "Church");
    assert_eq!(v["control"]["devices"]["nano"]["enabled"], true);
    assert_eq!(v["control"]["devices"]["nano"]["mapping"], "nano");
    // Remembering another show keeps the devices.
    shows.remember("Other").unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(&state).unwrap()).unwrap();
    assert_eq!(v["last_show"], "Other");
    assert_eq!(v["control"]["devices"]["nano"]["enabled"], true);
    assert_eq!(shows.last().as_deref(), Some("Other"));
}

#[test]
fn ctl_23_every_change_is_written_atomically_to_the_mapping_file() {
    let (mut c, dir) = enabled("written");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.binding","mapping":"nano","input":{"kind":"cc","channel":1,"number":9},"action":"gm","invert":true}"#,
    )
    .unwrap();
    let file = fs::read_to_string(dir.join("control/nano.json")).unwrap();
    let (m, w) = cmdmx_control::mapping::Mapping::from_json(&file).unwrap();
    assert!(w.is_empty());
    let b = m
        .bindings
        .iter()
        .find(|b| b.action.to_string() == "gm")
        .unwrap();
    assert!(b.invert);
    let leftovers: Vec<_> = fs::read_dir(dir.join("control"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| !n.ends_with(".json"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn ctl_23_import_refuses_an_existing_name_unless_replace() {
    let (mut c, dir) = setup("import");
    let json = json!({
        "v": 1, "cmd": "control.mapping_import",
        "json": r#"{"name":"nano","device":"x","bindings":[]}"#
    });
    let err = req(&mut c, &json.to_string()).unwrap_err();
    assert!(err.contains("nano"), "{err}");
    let mut json = json;
    json["replace"] = true.into();
    req(&mut c, &json.to_string()).unwrap();
    let file = fs::read_to_string(dir.join("control/nano.json")).unwrap();
    assert!(file.contains("\"x\""));
}

#[test]
fn ctl_23_a_bad_binding_in_a_file_is_one_warning_the_rest_loads() {
    let dir = tmp("bad-binding");
    fs::write(
        dir.join("control/m.json"),
        r#"{"name":"m","device":"*","bindings":[{"input":{"kind":"cc","channel":1,"number":1},"action":"fader x"},{"input":{"kind":"cc","channel":1,"number":2},"action":"gm"}]}"#,
    )
    .unwrap();
    fs::write(dir.join("control/broken.json"), "{not json").unwrap();
    let (c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(c.mapping_reply(&engine(), "m").contains("gm"));
}

// --- CTL-14 never blocking, coalesced ------------------------------------

#[test]
fn ctl_14_values_coalesce_per_tick_buttons_never() {
    let (mut c, _) = enabled("coalesce");
    for v in 0..=127u8 {
        packet(&mut c, "nano", &cc7(v));
    }
    for b in [
        [0x90, 60, 127],
        [0x80, 60, 0],
        [0x90, 60, 127],
        [0x80, 60, 0],
    ] {
        packet(&mut c, "nano", &b);
    }
    let e = engine();
    let cmds: Vec<Command> = c.commands(&e, 0.0).into_iter().map(|(_, c)| c).collect();
    let faders: Vec<_> = cmds
        .iter()
        .filter(|c| matches!(c, Command::FaderSet { .. }))
        .collect();
    assert_eq!(
        faders,
        [&Command::FaderSet {
            playback: slot(&e, 1, 1),
            level: 1.0,
            cue: None
        }]
    );
    let buttons: Vec<bool> = cmds
        .iter()
        .filter_map(|c| match c {
            Command::PlaybackButton { on, .. } => Some(*on),
            _ => None,
        })
        .collect();
    assert_eq!(buttons, [true, false, true, false]);
    assert!(c.commands(&e, 0.0).is_empty(), "drained");
}

#[test]
fn ctl_14_a_flood_fits_in_a_tick() {
    let (mut c, _) = enabled("flood");
    let mut e = engine();
    let mut h = History::default();
    let start = Instant::now();
    // 2000 messages per second is 50 per 25 ms tick; take ten seconds' worth in one tick.
    for i in 0..20_000u32 {
        packet(&mut c, "nano", &cc7((i % 128) as u8));
    }
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    let _ = c.feedback(&e);
    assert!(
        start.elapsed() < Duration::from_millis(250),
        "{:?}",
        start.elapsed()
    );
}

// --- CTL-15 malformed input ----------------------------------------------

#[test]
fn ctl_15_malformed_messages_are_counted_per_device_and_ignored() {
    let (mut c, _) = enabled("malformed");
    packet(&mut c, "nano", &[0x40, 0x41]); // data without a status
    packet(&mut c, "nano", &[0xB0, 7]); // truncated
    packet(&mut c, "nano", &cc7(127));
    let e = engine();
    assert_eq!(c.commands(&e, 0.0).len(), 1);
    assert_eq!(device(&c.snapshot(), "nano")["errors"], 2);
    // A packet from a device nobody listed changes nothing and does not panic.
    packet(&mut c, "ghost", &[0xFF, 0x00, 0x90]);
    assert!(c.commands(&e, 0.0).is_empty());
}

// --- CTL-16 hotplug (simulated) --------------------------------------------

#[test]
fn ctl_16_disconnect_is_one_warning_and_keeps_the_bindings() {
    let (mut c, _) = enabled("disconnect");
    let _ = c.take_messages();
    ports(&mut c, &[]);
    ports(&mut c, &[]);
    assert_eq!(c.take_messages(), ["nano disconnected"]);
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Missing");
    ports(&mut c, &[port("nano", true)]);
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Ok");
    packet(&mut c, "nano", &cc7(127));
    assert_eq!(c.commands(&engine(), 0.0).len(), 1);
}

// --- CTL-21 feedback -------------------------------------------------------

fn cc_out(v: u8) -> MidiOut {
    MidiOut {
        device: "nano".into(),
        bytes: vec![0xB0, 7, v],
    }
}

fn note_out(n: u8, v: u8) -> MidiOut {
    MidiOut {
        device: "nano".into(),
        bytes: vec![0x90, n, v],
    }
}

#[test]
fn ctl_21_full_state_on_attach_then_only_changes() {
    let (mut c, _) = enabled("attach");
    let mut e = engine();
    e.set_fader(slot(&e, 1, 1), 0.5, 0.0).unwrap();
    e.tick(0.0);
    let out = c.feedback(&e);
    assert!(out.contains(&cc_out(64)), "{out:?}");
    assert!(out.contains(&note_out(61, 0)), "page 2 LED off: {out:?}");
    assert!(c.feedback(&e).is_empty(), "nothing changed");
    // Reattach: the full state again.
    ports(&mut c, &[]);
    ports(&mut c, &[port("nano", true)]);
    assert!(c.feedback(&e).contains(&cc_out(64)));
}

#[test]
fn ctl_21_a_page_change_sends_the_new_targets() {
    let (mut c, _) = enabled("page");
    let mut e = engine();
    e.set_fader(slot(&e, 1, 1), 1.0, 0.0).unwrap();
    e.tick(0.0);
    let _ = c.feedback(&e);
    // Page 2's slot 1 is at 0: the fader goes down, the page 2 LED goes on.
    e.set_page(2).unwrap();
    e.tick(0.025);
    let out = c.feedback(&e);
    assert!(out.contains(&cc_out(0)), "{out:?}");
    assert!(out.contains(&note_out(61, 127)), "{out:?}");
    // An empty slot sends 0 too.
    e.set_page(1).unwrap();
    e.tick(0.05);
    assert!(c.feedback(&e).contains(&cc_out(127)));
    e.set_page(9).unwrap();
    e.tick(0.075);
    assert!(c.feedback(&e).contains(&cc_out(0)));
}

#[test]
fn ctl_21_no_echo_of_the_input_that_moved() {
    let (mut c, _) = enabled("echo");
    let mut e = engine();
    let mut h = History::default();
    let _ = c.feedback(&e);
    packet(&mut c, "nano", &cc7(100));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    assert!((level(&e, slot(&e, 1, 1)) - 100.0 / 127.0).abs() < 0.001);
    assert!(!c.feedback(&e).iter().any(|o| o.bytes.get(1) == Some(&7)));
}

#[test]
fn ctl_21_a_device_without_output_gets_no_feedback() {
    let (mut c, _) = setup("no-output");
    ports(&mut c, &[port("nano", false)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    assert!(c.feedback(&engine()).is_empty());
}

// --- CTL-06 commands keep their class --------------------------------------

#[test]
fn ctl_06_a_fader_is_live_a_recording_line_is_an_edit_and_refusals_name_the_device() {
    let (mut c, _) = enabled("classes");
    let mut e = engine();
    let mut h = History::default();
    packet(&mut c, "nano", &cc7(127));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert_eq!(h.undo_label(), None, "a fader move is live");
    // Group 1 Enter through the keypad selects: an undoable edit.
    for n in [70, 71, 72] {
        packet(&mut c, "nano", &[0x90, n, 127]);
        packet(&mut c, "nano", &[0x80, n, 0]);
    }
    let cmds = c.commands(&e, 0.0);
    assert!(cmds.iter().any(|(_, c)| matches!(c, Command::Line { .. })));
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(h.undo_label().is_some());
    // A refusal carries the device name.
    packet(&mut c, "nano", &[0x90, 62, 127]);
    let cmds = c.commands(&e, 0.0);
    let errors = run_all(&mut e, &mut h, cmds);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("nano: "), "{errors:?}");
}

#[test]
fn ctl_06_page_next_at_the_last_page_does_nothing() {
    let dir = tmp("last-page");
    fs::write(
        dir.join("control/p.json"),
        r#"{"name":"p","device":"*","bindings":[{"input":{"kind":"note","channel":1,"number":1},"action":"page next"},{"input":{"kind":"note","channel":1,"number":2},"action":"page prev"}]}"#,
    )
    .unwrap();
    let (mut c, _) = Control::load(dir.join("control"), dir.join("state.json"));
    ports(&mut c, &[port("pad", false)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"pad","on":true}"#,
    )
    .unwrap();
    let mut e = engine();
    packet(&mut c, "pad", &[0x90, 2, 127]);
    assert!(c.commands(&e, 0.0).is_empty(), "page prev on page 1");
    e.set_page(cmdmx_core::playback::PAGES).unwrap();
    packet(&mut c, "pad", &[0x90, 1, 127]);
    assert!(c.commands(&e, 0.0).is_empty(), "page next on the last page");
    packet(&mut c, "pad", &[0x90, 2, 127]);
    assert_eq!(
        c.commands(&e, 0.0)
            .into_iter()
            .map(|(_, c)| c)
            .collect::<Vec<_>>(),
        [Command::PageSet {
            page: cmdmx_core::playback::PAGES - 1
        }]
    );
}

// --- CTL-25 Learn ----------------------------------------------------------

#[test]
fn ctl_25_learn_needs_three_steps_then_binds_and_ends() {
    let (mut c, dir) = enabled("learn");
    let _ = c.take_messages();
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.learn","action":"fader 3"}"#,
    )
    .unwrap();
    assert_eq!(c.snapshot()["learn"], "fader 3");
    packet(&mut c, "nano", &[0xB0, 20, 30]);
    packet(&mut c, "nano", &[0xB0, 20, 32]); // jitter: 2 steps
    let _ = c.commands(&engine(), 0.0);
    assert_eq!(c.snapshot()["learn"], "fader 3", "jitter does not learn");
    packet(&mut c, "nano", &[0xB0, 20, 33]);
    let _ = c.commands(&engine(), 0.0);
    assert_eq!(c.snapshot()["learn"], Value::Null);
    assert_eq!(c.take_messages(), ["Learned: nano CC 20 ch 1 → fader 3"]);
    let file = fs::read_to_string(dir.join("control/nano.json")).unwrap();
    let (m, _) = cmdmx_control::mapping::Mapping::from_json(&file).unwrap();
    assert!(m.bindings.iter().any(|b| b.action.to_string() == "fader 3"));
}

#[test]
fn ctl_25_a_note_press_learns_at_once_and_replaces_with_a_message() {
    let (mut c, _) = enabled("learn-replace");
    let _ = c.take_messages();
    req(&mut c, r#"{"v":1,"cmd":"control.learn","action":"go"}"#).unwrap();
    // Re-arming replaces the armed action.
    req(&mut c, r#"{"v":1,"cmd":"control.learn","action":"back"}"#).unwrap();
    packet(&mut c, "nano", &[0x90, 61, 127]); // was page 2
    let cmds = c.commands(&engine(), 0.0);
    assert!(
        cmds.is_empty(),
        "a learning input does not also act: {cmds:?}"
    );
    let msgs = c.take_messages();
    assert!(
        msgs.contains(&"Learned: nano Note 61 ch 1 → back".to_string()),
        "{msgs:?}"
    );
    assert!(
        msgs.contains(&"Note 61 ch 1 was page 2".to_string()),
        "{msgs:?}"
    );
    assert!(c.mapping_reply(&engine(), "nano").contains("back"));
}

#[test]
fn ctl_25_cancel_and_disabled_devices_never_learn() {
    let (mut c, _) = enabled("learn-cancel");
    ports(&mut c, &[port("nano", true), port("other", true)]);
    req(&mut c, r#"{"v":1,"cmd":"control.learn","action":"go"}"#).unwrap();
    packet(&mut c, "other", &[0x90, 1, 127]);
    let _ = c.commands(&engine(), 0.0);
    assert_eq!(
        c.snapshot()["learn"],
        "go",
        "a disabled device does not learn"
    );
    req(&mut c, r#"{"v":1,"cmd":"control.learn_cancel"}"#).unwrap();
    assert_eq!(c.snapshot()["learn"], Value::Null);
}

// --- CTL-28 last input -----------------------------------------------------

#[test]
fn ctl_28_last_input_is_shown_at_most_ten_times_a_second() {
    let (mut c, _) = enabled("last-input");
    let _ = c.delta(0.0);
    c.event(
        MidiEvent::Packet {
            device: "nano".into(),
            bytes: cc7(64).to_vec(),
        },
        1.0,
    );
    let _ = c.commands(&engine(), 1.0);
    let d: Value = serde_json::from_str(&c.delta(1.0).unwrap()).unwrap();
    assert_eq!(d["type"], "control");
    assert_eq!(
        d["last_input"],
        json!({"device":"nano","input":"CC 7 ch 1","value":64})
    );
    c.event(
        MidiEvent::Packet {
            device: "nano".into(),
            bytes: cc7(65).to_vec(),
        },
        1.05,
    );
    let _ = c.commands(&engine(), 1.05);
    assert!(c.delta(1.05).is_none(), "within 100 ms");
    let d: Value = serde_json::from_str(&c.delta(1.11).unwrap()).unwrap();
    assert_eq!(d["last_input"]["value"], 65);
    assert_eq!(c.snapshot()["last_input"]["value"], 65);
}

// --- CTL-29, 39, 40 IPC -------------------------------------------------------

#[test]
fn ctl_29_control_commands_are_class_neutral() {
    for json in [
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
        r#"{"v":1,"cmd":"control.learn","action":"go"}"#,
        r#"{"v":1,"cmd":"control.mapping_delete","name":"nano"}"#,
    ] {
        let cmd = ipc::parse_command(json).unwrap();
        assert_eq!(crate::class(&cmd), crate::Class::Neutral, "{json}");
    }
}

#[test]
fn ctl_39_snapshot_has_the_control_section() {
    let (c, _) = enabled("snapshot");
    let s: Value = serde_json::from_str(&ipc::snapshot(
        &engine(),
        &[],
        &crate::shows::ShowState {
            name: "Demo".into(),
            saved_at: None,
            autosave_ok: true,
        },
        &ipc::UndoInfo::default(),
        &c.snapshot(),
        &[],
        false,
        &serde_json::Value::Null,
        false,
    ))
    .unwrap();
    let control = &s["control"];
    assert_eq!(
        device(control, "nano"),
        &json!({"name":"nano","input":true,"output":true,"state":"Ok","enabled":true,"mapping":"nano","errors":0,"kind":"midi"})
    );
    assert!(control["mappings"]
        .as_array()
        .unwrap()
        .contains(&json!({"name":"nano","profile":false})));
    assert_eq!(control["learn"], Value::Null);
    assert_eq!(control["last_input"], Value::Null);
}

#[test]
fn ctl_39_a_change_sends_a_control_delta() {
    let (mut c, _) = setup("delta");
    let _ = c.delta(0.0);
    assert!(c.delta(0.0).is_none());
    ports(&mut c, &[port("nano", true)]);
    let d: Value = serde_json::from_str(&c.delta(0.0).unwrap()).unwrap();
    assert_eq!(d["type"], "control");
    assert_eq!(device(&d, "nano")["state"], "Disabled");
}

#[test]
fn ctl_40_every_command_parses_and_unknown_actions_are_refused() {
    for json in [
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
        r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"nano"}"#,
        r#"{"v":1,"cmd":"control.learn","action":"fader 2.3","mapping":"nano"}"#,
        r#"{"v":1,"cmd":"control.learn_cancel"}"#,
        r#"{"v":1,"cmd":"control.binding","mapping":"nano","input":{"kind":"cc","channel":1,"number":7},"pickup":true}"#,
        r#"{"v":1,"cmd":"control.unbind","mapping":"nano","input":{"kind":"cc","channel":1,"number":7}}"#,
        r#"{"v":1,"cmd":"control.mapping_new","name":"x","device":"x*"}"#,
        r#"{"v":1,"cmd":"control.mapping_rename","name":"x","to":"y"}"#,
        r#"{"v":1,"cmd":"control.mapping_delete","name":"y"}"#,
        r#"{"v":1,"cmd":"control.mapping_import","json":"{}","replace":true}"#,
    ] {
        assert!(
            matches!(ipc::parse_command(json), Ok(Command::Control(_))),
            "{json}"
        );
    }
    assert_eq!(
        ipc::parse_command(r#"{"v":1,"cmd":"control.learn","action":"fader x"}"#),
        Err("unknown action \"fader x\"".to_string())
    );
}

#[test]
fn ctl_40_mapping_edits_and_their_refusals() {
    let (mut c, dir) = enabled("edits");
    // An edit without an action keeps the binding's action.
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.binding","mapping":"nano","input":{"kind":"cc","channel":1,"number":7},"invert":true}"#,
    )
    .unwrap();
    let reply: Value = serde_json::from_str(&c.mapping_reply(&engine(), "nano")).unwrap();
    assert_eq!(reply["type"], "control.mapping");
    let b = reply["mapping"]["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["input"]["number"] == 7)
        .unwrap()
        .clone();
    assert_eq!(b["action"], "fader 1");
    assert_eq!(b["invert"], true);
    // A new input needs an action.
    assert!(req(
        &mut c,
        r#"{"v":1,"cmd":"control.binding","mapping":"nano","input":{"kind":"cc","channel":1,"number":99}}"#
    )
    .is_err());
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.unbind","mapping":"nano","input":{"kind":"cc","channel":1,"number":7}}"#,
    )
    .unwrap();
    assert!(!c.mapping_reply(&engine(), "nano").contains("fader 1"));
    // New, rename (the device follows), delete.
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_new","name":"spare","device":"x"}"#,
    )
    .unwrap();
    assert!(req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_new","name":"spare","device":"x"}"#
    )
    .is_err());
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_rename","name":"nano","to":"mine"}"#,
    )
    .unwrap();
    assert!(dir.join("control/mine.json").exists());
    assert!(!dir.join("control/nano.json").exists());
    assert_eq!(device(&c.snapshot(), "nano")["mapping"], "mine");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"spare"}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "nano")["mapping"], "spare");
    assert!(req(
        &mut c,
        r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"nope"}"#
    )
    .is_err());
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_delete","name":"mine"}"#,
    )
    .unwrap();
    assert!(!dir.join("control/mine.json").exists());
    assert!(req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"ghost","on":true}"#
    )
    .is_err());
}

// --- macOS: a virtual CoreMIDI port through the real MIDI thread -------------

#[cfg(target_os = "macos")]
mod virtual_port {
    use std::sync::mpsc::{channel, Receiver};

    use midir::os::unix::VirtualOutput;
    use midir::MidiOutput;

    use super::*;

    /// Drain the MIDI thread's events into `c` until `done` holds, at most `secs` seconds.
    fn wait(
        c: &mut Control,
        rx: &Receiver<MidiEvent>,
        secs: f64,
        done: impl Fn(&Control) -> bool,
    ) -> bool {
        let start = Instant::now();
        while start.elapsed().as_secs_f64() < secs {
            while let Ok(ev) = rx.try_recv() {
                c.event(ev, 0.0);
            }
            if done(c) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    fn state(c: &Control, name: &str) -> Option<String> {
        let s = c.snapshot();
        s["devices"]
            .as_array()?
            .iter()
            .find(|d| d["name"] == name)
            .and_then(|d| d["state"].as_str().map(str::to_string))
    }

    #[test]
    fn ctl_16_a_virtual_port_goes_missing_and_is_attached_again_within_2s() {
        let name = format!("cmdmx-test-hotplug-{}", std::process::id());
        let (mut c, _) = setup("virtual-hotplug");
        let (tx, rx) = channel();
        let _out = crate::midi_io::spawn(tx).unwrap();
        let src = MidiOutput::new("cmdmx-test")
            .unwrap()
            .create_virtual(&name)
            .unwrap();
        assert!(
            wait(&mut c, &rx, 3.0, |c| state(c, &name).is_some()),
            "seen"
        );
        let j = json!({"v":1,"cmd":"control.enable","device":name,"on":true});
        req(&mut c, &j.to_string()).unwrap();
        assert_eq!(state(&c, &name).as_deref(), Some("Ok"));
        let _ = c.take_messages();
        drop(src);
        assert!(wait(&mut c, &rx, 3.0, |c| state(c, &name).as_deref()
            == Some("Missing")));
        assert_eq!(c.take_messages(), [format!("{name} disconnected")]);
        let _src = MidiOutput::new("cmdmx-test")
            .unwrap()
            .create_virtual(&name)
            .unwrap();
        assert!(
            wait(&mut c, &rx, 2.0, |c| state(c, &name).as_deref()
                == Some("Ok")),
            "attached again within 2 s"
        );
    }

    #[test]
    fn ctl_14_a_virtual_port_flood_keeps_40_hz() {
        let name = format!("cmdmx-test-flood-{}", std::process::id());
        let (mut c, dir) = setup("virtual-flood");
        let mapping = json!({"name":"flood","device":name,"bindings":[
            {"input":{"kind":"cc","channel":1,"number":7},"action":"fader 1","pickup":false}]});
        fs::write(dir.join("control/flood.json"), mapping.to_string()).unwrap();
        let (mut c2, _) = Control::load(dir.join("control"), dir.join("state.json"));
        std::mem::swap(&mut c, &mut c2);
        let (tx, rx) = channel();
        let _out = crate::midi_io::spawn(tx).unwrap();
        let mut src = MidiOutput::new("cmdmx-test")
            .unwrap()
            .create_virtual(&name)
            .unwrap();
        assert!(wait(&mut c, &rx, 3.0, |c| state(c, &name).is_some()));
        let j = json!({"v":1,"cmd":"control.enable","device":name,"on":true});
        req(&mut c, &j.to_string()).unwrap();
        // The sender: 2000 messages a second for one second, ending at 127.
        let sender = std::thread::spawn(move || {
            for i in 0..2000u32 {
                let v = if i == 1999 { 127 } else { (i % 100) as u8 };
                src.send(&[0xB0, 7, v]).unwrap();
                if i % 50 == 49 {
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            src
        });
        // The tick: 40 Hz for 1.5 s, measuring the work per tick.
        let mut e = engine();
        let mut h = History::default();
        let started = Instant::now();
        let mut worst = Duration::ZERO;
        for n in 0..60u32 {
            let t0 = Instant::now();
            let now = started.elapsed().as_secs_f64();
            while let Ok(ev) = rx.try_recv() {
                c.event(ev, now);
            }
            let cmds = c.commands(&e, now);
            assert!(run_all(&mut e, &mut h, cmds).is_empty());
            e.tick(now);
            let _ = c.feedback(&e);
            worst = worst.max(t0.elapsed());
            let next = Duration::from_millis(25) * (n + 1);
            std::thread::sleep(next.saturating_sub(started.elapsed()));
        }
        let _src = sender.join().unwrap();
        assert!(worst < Duration::from_millis(25), "worst tick {worst:?}");
        assert_eq!(level(&e, slot(&e, 1, 1)), 1.0, "the last value arrived");
    }
}

// --- VS1-07 the Mackie Control profile (CTL-20, 21, 30..33) ------------------

const MC: &str = "Mackie Control";

/// A control layer in an empty folder: only the shipped profile.
fn bare(test: &str) -> (Control, PathBuf) {
    let dir = tmp(test);
    let (c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    (c, dir)
}

/// `names` connected with outputs and enabled; each gets the profile (CTL-24).
fn surface(test: &str, names: &[&str]) -> (Control, PathBuf) {
    let (mut c, dir) = bare(test);
    let list: Vec<PortInfo> = names.iter().map(|n| port(n, true)).collect();
    ports(&mut c, &list);
    for n in names {
        req(
            &mut c,
            &format!(r#"{{"v":1,"cmd":"control.enable","device":"{n}","on":true}}"#),
        )
        .unwrap();
    }
    (c, dir)
}

/// The demo engine with `fpp` faders per page, a playback 900 + s on page 1 slot s for every
/// slot above 8, and playback 950 on page 2 slot 1.
fn engine_fpp(fpp: u16) -> Engine {
    use cmdmx_core::playback::Playback;
    use std::collections::BTreeMap;
    let demo = engine();
    let mut show = demo.to_show(cmdmx_core::show::Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    });
    show.settings.faders_per_page = fpp;
    let (mut e, _) = Engine::from_show(&show);
    let values = || {
        BTreeMap::from([(
            cmdmx_core::programmer::Item::fixture(1),
            BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
        )])
    };
    for s in 9..=fpp {
        e.add_playback(Playback::new(900 + u32::from(s), 1, s, values()));
    }
    if e.playbacks().all(|p| (p.page, p.slot) != (2, 1)) {
        e.add_playback(Playback::new(950, 2, 1, values()));
    }
    assert_eq!(e.settings().faders_per_page, fpp);
    e
}

/// Fader `ch` (1..=9) moved to the 14-bit `v`.
fn pb(ch: u8, v: u16) -> [u8; 3] {
    [0xE0 | (ch - 1), (v & 0x7F) as u8, (v >> 7) as u8]
}

fn note(n: u8, v: u8) -> [u8; 3] {
    [0x90, n, v]
}

/// The motor of fader `ch` driven to `level` (CTL-02).
fn motor(device: &str, ch: u8, level: f32) -> MidiOut {
    MidiOut {
        device: device.into(),
        bytes: pb(ch, cmdmx_control::mcu::position(level)).to_vec(),
    }
}

fn out(device: &str, bytes: [u8; 3]) -> MidiOut {
    MidiOut {
        device: device.into(),
        bytes: bytes.to_vec(),
    }
}

fn press(c: &mut Control, device: &str, n: u8) {
    packet(c, device, &note(n, 127));
    packet(c, device, &note(n, 0));
}

/// Move fader `ch` of `device` to full, return the playback it set.
fn fader_target(c: &mut Control, e: &Engine, device: &str, ch: u8) -> Option<u32> {
    packet(c, device, &pb(ch, 0x3FFF));
    let cmds = c.commands(e, 0.0);
    assert!(cmds.len() <= 1, "{cmds:?}");
    cmds.into_iter().find_map(|(_, cmd)| match cmd {
        Command::FaderSet { playback, .. } => Some(playback),
        _ => None,
    })
}

#[test]
fn ctl_30_the_profile_ships_read_only_and_is_listed() {
    let (mut c, dir) = bare("mc-listed");
    let mappings = c.snapshot()["mappings"].clone();
    assert!(
        mappings
            .as_array()
            .unwrap()
            .contains(&json!({"name": MC, "profile": true})),
        "{mappings}"
    );
    assert!(c.mapping_reply(&engine(), MC).contains("fader 1"));
    ports(&mut c, &[port("BCF2000", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"BCF2000","on":true}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "BCF2000")["mapping"], MC);
    assert!(
        !dir.join("control/Mackie Control.json").exists(),
        "a profile is copied only when it is edited"
    );
    // The shipped file loads clean and carries the driver.
    let (m, warnings) = cmdmx_control::mapping::Mapping::from_json(include_str!(
        "../../../profiles/mackie-control.json"
    ))
    .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(m.name, MC);
    assert_eq!(m.extra.get("driver"), Some(&json!("mackie_control")));
    assert_eq!(m.bindings.len(), 49);
}

#[test]
fn ctl_30_editing_the_profile_saves_a_user_copy_that_hides_it() {
    let (mut c, dir) = bare("mc-copy");
    let listed = |c: &Control| -> Vec<Value> {
        c.snapshot()["mappings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["name"] == MC)
            .cloned()
            .collect()
    };
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.binding","mapping":"Mackie Control","input":{"kind":"note","channel":1,"number":33},"action":"key step_prev"}"#,
    )
    .unwrap();
    assert!(dir.join("control/Mackie Control.json").exists());
    assert_eq!(listed(&c), [json!({"name": MC, "profile": false})]);
    // After a restart the copy still hides the profile.
    let (mut again, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(listed(&again), [json!({"name": MC, "profile": false})]);
    assert!(again.mapping_reply(&engine(), MC).contains("step_prev"));
    // Deleting the copy brings the shipped profile back.
    req(
        &mut again,
        r#"{"v":1,"cmd":"control.mapping_delete","name":"Mackie Control"}"#,
    )
    .unwrap();
    assert_eq!(listed(&again), [json!({"name": MC, "profile": true})]);
    assert!(!again.mapping_reply(&engine(), MC).contains("step_prev"));
    // The profile itself cannot be deleted or renamed.
    assert!(req(
        &mut again,
        r#"{"v":1,"cmd":"control.mapping_delete","name":"Mackie Control"}"#,
    )
    .is_err());
    assert!(req(
        &mut again,
        r#"{"v":1,"cmd":"control.mapping_rename","name":"Mackie Control","to":"mine"}"#,
    )
    .is_err());
    assert_eq!(listed(&again), [json!({"name": MC, "profile": true})]);
}

#[test]
fn ctl_31_fader_1_moves_playback_1_and_motor_faders_never_pick_up() {
    let (mut c, _) = surface("mc-fader", &["BCF2000"]);
    let mut e = engine();
    let mut h = History::default();
    let p1 = slot(&e, 1, 1);
    packet(&mut c, "BCF2000", &pb(1, 0x3FFF));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    assert_eq!(level(&e, p1), 1.0, "full travel is exactly full (CTL-01)");
    // Far from the engine level a motor fader still sets it: no pickup (CTL-13).
    e.set_fader(p1, 0.0, 0.05).unwrap();
    e.tick(0.05);
    packet(&mut c, "BCF2000", &pb(1, 512 << 4));
    let cmds = c.commands(&e, 0.075);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.075);
    assert!((level(&e, p1) - 512.0 / 1023.0).abs() < 1e-6);
}

#[test]
fn ctl_31_six_per_page_leaves_faders_7_and_8_unbound() {
    let (mut c, _) = surface("mc-six", &["BCF2000"]);
    let mut e = engine_fpp(6);
    e.set_fader(slot(&e, 1, 6), 1.0, 0.0).unwrap();
    e.tick(0.0);
    let fb = c.feedback(&e);
    assert!(fb.contains(&motor("BCF2000", 6, 1.0)), "{fb:?}");
    assert!(fb.contains(&motor("BCF2000", 7, 0.0)), "{fb:?}");
    assert!(fb.contains(&motor("BCF2000", 8, 0.0)), "{fb:?}");
    assert!(
        fb.contains(&out("BCF2000", note(6, 0))),
        "REC 7 LED off: {fb:?}"
    );
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 6), Some(slot(&e, 1, 6)));
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 7), None);
    press(&mut c, "BCF2000", 6); // REC 7: unbound, does nothing
    assert!(c.commands(&e, 0.0).is_empty());
    // Fader 6's own move is not echoed; unbound fader 7 stays at 0 (CTL-20, 31).
    assert!(c.feedback(&e).is_empty());
}

#[test]
fn ctl_31_ten_per_page_channel_shows_slots_9_and_10_on_faders_1_and_2() {
    let (mut c, _) = surface("mc-ten", &["BCF2000"]);
    let mut e = engine_fpp(10);
    e.set_fader(slot(&e, 1, 9), 1.0, 0.0).unwrap();
    e.set_fader(slot(&e, 1, 3), 0.5, 0.0).unwrap();
    e.tick(0.0);
    let _ = c.feedback(&e);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 8), Some(slot(&e, 1, 8)));
    press(&mut c, "BCF2000", 49); // Channel ▶
    assert!(
        c.commands(&e, 0.0).is_empty(),
        "the window is not an engine command"
    );
    let fb = c.feedback(&e);
    assert!(fb.contains(&motor("BCF2000", 1, 1.0)), "{fb:?}");
    assert!(fb.contains(&motor("BCF2000", 3, 0.0)), "{fb:?}");
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 9)));
    assert_eq!(
        fader_target(&mut c, &e, "BCF2000", 2),
        Some(slot(&e, 1, 10))
    );
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 3), None);
    // At the last window Channel ▶ stops; Channel ◀ goes back.
    press(&mut c, "BCF2000", 49);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 9)));
    press(&mut c, "BCF2000", 48);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 1)));
}

#[test]
fn ctl_31_an_extender_adds_eight_faders() {
    let (mut c, _) = surface("mc-ext", &["BCF2000", "X-Touch-Ext"]);
    let e = engine_fpp(16);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 1)));
    assert_eq!(
        fader_target(&mut c, &e, "X-Touch-Ext", 1),
        Some(slot(&e, 1, 9))
    );
    assert_eq!(
        fader_target(&mut c, &e, "X-Touch-Ext", 8),
        Some(slot(&e, 1, 16))
    );
    // 16 faders show the whole page: Channel ▶ moves nothing.
    press(&mut c, "BCF2000", 49);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 1)));
}

#[test]
fn ctl_31_the_user_sets_the_unit_order() {
    let (mut c, dir) = surface("mc-order", &["BCF2000", "X-Touch-Ext"]);
    let e = engine_fpp(16);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.order","devices":["X-Touch-Ext","BCF2000"]}"#,
    )
    .unwrap();
    assert_eq!(
        fader_target(&mut c, &e, "X-Touch-Ext", 1),
        Some(slot(&e, 1, 1))
    );
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 9)));
    assert_eq!(c.snapshot()["order"], json!(["X-Touch-Ext", "BCF2000"]));
    // Kept in state.json; a unit not in the list follows the listed ones, by name.
    let (mut again, _) = Control::load(dir.join("control"), dir.join("state.json"));
    assert_eq!(again.snapshot()["order"], json!(["X-Touch-Ext", "BCF2000"]));
    ports(
        &mut again,
        &[
            port("BCF2000", true),
            port("X-Touch-Ext", true),
            port("A-X-Touch", true),
        ],
    );
    req(
        &mut again,
        r#"{"v":1,"cmd":"control.enable","device":"A-X-Touch","on":true}"#,
    )
    .unwrap();
    let e = engine_fpp(24);
    assert_eq!(
        fader_target(&mut again, &e, "X-Touch-Ext", 1),
        Some(slot(&e, 1, 1))
    );
    assert_eq!(
        fader_target(&mut again, &e, "BCF2000", 1),
        Some(slot(&e, 1, 9))
    );
    assert_eq!(
        fader_target(&mut again, &e, "A-X-Touch", 1),
        Some(slot(&e, 1, 17))
    );
}

#[test]
fn ctl_32_bank_pages_and_any_page_change_resets_the_window() {
    let (mut c, _) = surface("mc-bank", &["BCF2000"]);
    let mut e = engine_fpp(10);
    let mut h = History::default();
    press(&mut c, "BCF2000", 49); // Channel ▶: faders 1–2 show slots 9–10
    let _ = c.commands(&e, 0.0);
    press(&mut c, "BCF2000", 47); // Bank ▶
    let cmds = c.commands(&e, 0.0);
    assert!(
        cmds.iter()
            .any(|(_, cmd)| matches!(cmd, Command::PageSet { page: 2 })),
        "{cmds:?}"
    );
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    assert_eq!(e.page(), 2);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 2, 1)));
    // A page change from the screen resets it too.
    press(&mut c, "BCF2000", 49);
    let _ = c.commands(&e, 0.05);
    e.set_page(1).unwrap();
    e.tick(0.05);
    assert_eq!(fader_target(&mut c, &e, "BCF2000", 1), Some(slot(&e, 1, 1)));
    // Bank ◀ on page 1 does nothing.
    press(&mut c, "BCF2000", 46);
    assert!(c.commands(&e, 0.075).is_empty());
}

#[test]
fn ctl_33_default_bindings() {
    use cmdmx_core::playback::{HandleButton, ListAction};
    let (mut c, _) = surface("mc-defaults", &["BCF2000"]);
    let e = engine();
    let p1 = slot(&e, 1, 1);
    for bytes in [
        pb(9, 0x3FFF),    // master fader
        note(0, 127),     // REC 1
        note(24, 127),    // SELECT 1
        note(94, 127),    // Play
        note(93, 127),    // Stop
        note(91, 127),    // Rewind
        note(32, 127),    // V-Pot push 1
        note(33, 127),    // V-Pot push 2: unbound
        [0xB0, 17, 0x41], // V-Pot 2 down 1: no wheel 2 without a selection
    ] {
        packet(&mut c, "BCF2000", &bytes);
    }
    let cmds: Vec<Command> = c.commands(&e, 0.0).into_iter().map(|(_, c)| c).collect();
    assert_eq!(cmds.len(), 7, "{cmds:?}");
    assert!(matches!(cmds[0], Command::GrandMasterSet { level } if level == 1.0));
    assert!(matches!(
        cmds[1],
        Command::PlaybackButton { id, button: HandleButton::Upper, on: true, .. } if id == p1
    ));
    assert!(matches!(
        cmds[2],
        Command::PlaybackButton { id, button: HandleButton::Lower, on: true, .. } if id == p1
    ));
    assert!(matches!(
        cmds[3],
        Command::CuelistAction {
            id: None,
            action: ListAction::Go,
            ..
        }
    ));
    assert!(matches!(
        cmds[4],
        Command::CuelistAction {
            id: None,
            action: ListAction::Stop,
            ..
        }
    ));
    assert!(matches!(
        cmds[5],
        Command::CuelistAction {
            id: None,
            action: ListAction::Back,
            ..
        }
    ));
    assert!(matches!(cmds[6], Command::Step { forward: true }));
    // Rings show the wheel's value; with no wheel they are off.
    let fb = c.feedback(&e);
    assert!(fb.contains(&out("BCF2000", [0xB0, 48, 0])), "{fb:?}");
    assert!(
        !fb.iter().any(|o| o.bytes[0] == 0xE8),
        "no echo of the master's own move (CTL-20): {fb:?}"
    );
}

#[test]
fn ctl_33_the_mute_row_is_the_upper_button_too() {
    use cmdmx_core::playback::HandleButton;
    let (mut c, _) = surface("mc-mute-row", &["BCF2000"]);
    let e = engine();
    for n in 1..=8u8 {
        packet(&mut c, "BCF2000", &note(15 + n, 127));
        let cmds: Vec<Command> = c.commands(&e, 0.0).into_iter().map(|(_, c)| c).collect();
        let p = slot(&e, 1, n.into());
        assert_eq!(cmds.len(), 1, "note {}: {cmds:?}", 15 + n);
        assert!(matches!(
            cmds[0],
            Command::PlaybackButton { id, button: HandleButton::Upper, on: true, .. } if id == p
        ));
    }
}

#[test]
fn ctl_17_a_handle_button_led_shows_its_own_function() {
    let (mut c, _) = surface("mc-led", &["BCF2000"]);
    let mut e = engine();
    let mut h = History::default();
    let led = |n: u8, v: u8| out("BCF2000", [0x90, n, v]);
    let _ = c.feedback(&e);
    // Upper is Swop on a memory: its LEDs light, the lower (Flash) LED does not.
    packet(&mut c, "BCF2000", &note(16, 127));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    let fb = c.feedback(&e);
    assert!(fb.contains(&led(16, 127)), "{fb:?}");
    assert!(fb.contains(&led(0, 127)), "{fb:?}");
    assert!(!fb.contains(&led(24, 127)), "{fb:?}");
    packet(&mut c, "BCF2000", &note(16, 0));
    let cmds = c.commands(&e, 0.05);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.075);
    let _ = c.feedback(&e);
    // Lower is Flash: only its own LED lights.
    packet(&mut c, "BCF2000", &note(24, 127));
    let cmds = c.commands(&e, 0.1);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.125);
    let fb = c.feedback(&e);
    assert!(fb.contains(&led(24, 127)), "{fb:?}");
    assert!(!fb.contains(&led(16, 127)), "{fb:?}");
    assert!(!fb.contains(&led(0, 127)), "{fb:?}");
}

#[test]
fn ctl_20_a_touched_motor_gets_no_position_until_release_and_touch_never_learns() {
    let (mut c, _) = surface("mc-touch", &["BCF2000"]);
    let mut e = engine();
    let p1 = slot(&e, 1, 1);
    let _ = c.feedback(&e);
    packet(&mut c, "BCF2000", &note(104, 127));
    assert!(c.commands(&e, 0.0).is_empty(), "touch is not an input");
    e.set_fader(p1, 0.7, 0.0).unwrap();
    e.tick(0.025);
    let fb = c.feedback(&e);
    assert!(!fb.iter().any(|o| o.bytes[0] == 0xE0), "{fb:?}");
    packet(&mut c, "BCF2000", &note(104, 0));
    assert!(c.commands(&e, 0.05).is_empty());
    assert!(c.feedback(&e).contains(&motor("BCF2000", 1, 0.7)));
    assert!(!c.feedback(&e).iter().any(|o| o.bytes[0] == 0xE0), "once");
    // Learn ignores touch (CTL-25).
    req(&mut c, r#"{"v":1,"cmd":"control.learn","action":"go"}"#).unwrap();
    packet(&mut c, "BCF2000", &note(105, 127));
    assert_eq!(c.snapshot()["learn"], "go");
}

#[test]
fn ctl_21_motors_follow_a_page_change() {
    let (mut c, _) = surface("mc-page", &["BCF2000"]);
    let mut e = engine();
    e.set_fader(slot(&e, 1, 1), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert!(c.feedback(&e).contains(&motor("BCF2000", 1, 1.0)));
    e.set_page(2).unwrap();
    e.tick(0.025);
    let fb = c.feedback(&e);
    assert!(fb.contains(&motor("BCF2000", 1, 0.0)), "{fb:?}");
}

// --- CTL-59 Fan ---------------------------------------------------------------

const FAN: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":80},"action":"fan"},
  {"input":{"kind":"note","channel":1,"number":81},"action":"fan wings"},
  {"input":{"kind":"note","channel":1,"number":82},"action":"fan off"}
]}"#;

#[test]
fn ctl_59_fan_buttons_toggle_set_and_turn_off_with_led_feedback() {
    use cmdmx_core::programmer::FanCurve;
    let dir = tmp("fan");
    fs::write(dir.join("control/nano.json"), FAN).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = engine();
    let mut h = History::default();
    e.select_fixture(101).unwrap();
    let n = h.len();
    let _ = c.feedback(&e);

    let mut push = |c: &mut Control, e: &mut Engine, key: u8| {
        press(c, "nano", key);
        let cmds = c.commands(e, 0.0);
        assert!(run_all(e, &mut h, cmds).is_empty());
        e.tick(0.025);
        c.feedback(e)
    };

    let out = push(&mut c, &mut e, 80);
    assert_eq!(e.fan(), Some(FanCurve::Line));
    assert!(out.contains(&note_out(80, 127)), "fan LED on: {out:?}");

    let out = push(&mut c, &mut e, 81);
    assert_eq!(e.fan(), Some(FanCurve::Wings));
    assert!(
        out.contains(&note_out(81, 127)),
        "fan wings LED on: {out:?}"
    );

    let out = push(&mut c, &mut e, 82);
    assert_eq!(e.fan(), None);
    assert!(out.contains(&note_out(80, 0)), "fan LED off: {out:?}");
    assert!(out.contains(&note_out(81, 0)), "fan wings LED off: {out:?}");

    push(&mut c, &mut e, 80);
    assert_eq!(
        e.fan(),
        Some(FanCurve::Wings),
        "the toggle keeps the last curve"
    );
    assert_eq!(h.len(), n, "Fan is live, never in the history");
}

// --- FX-35 effect actions -----------------------------------------------------

const EFFECT: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":90},"action":"effect tap"},
  {"input":{"kind":"note","channel":1,"number":91},"action":"effect restart"},
  {"input":{"kind":"note","channel":1,"number":92},"action":"effect stop"},
  {"input":{"kind":"cc","channel":1,"number":16},"action":"wheel 1","encoding":"sign_magnitude"}
]}"#;

#[test]
fn fx_35_effect_tap_restart_stop_and_the_effect_wheels_from_a_device() {
    use cmdmx_control::action::Action;
    for name in ["effect tap", "effect restart", "effect stop"] {
        let a: Action = name.parse().unwrap();
        assert_eq!(a.to_string(), name, "the catalogue line round-trips");
    }
    let dir = tmp("effect");
    fs::write(dir.join("control/nano.json"), EFFECT).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = engine();
    let mut h = History::default();
    for f in 101..=104 {
        e.select_fixture(f).unwrap();
    }
    e.effect_apply(&cmdmx_core::effect::EffectApply::Look("Circle".into()))
        .unwrap();
    e.set_effect_wheels(true);
    let _ = c.feedback(&e);

    // Taps 0.5 s apart set the entry's tempo to 120 BPM.
    for t in [1.0, 1.5, 2.0] {
        press(&mut c, "nano", 90);
        let cmds = c.commands(&e, t);
        assert!(run_all(&mut e, &mut h, cmds).is_empty());
    }
    assert!((e.effects()[0].params.bpm - 120.0).abs() < 0.05);

    e.tick(0.0);
    e.tick(3.0);
    press(&mut c, "nano", 91);
    let cmds = c.commands(&e, 3.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert_eq!(e.effect_theta(e.effects()[0].id), Some(0.0));

    // Wheel 1 of the effect layout is Size: through FX-17, nothing new on the device side.
    let before = e.effects()[0].params.size;
    packet(&mut c, "nano", &[0xB0, 16, 5]);
    let cmds = c.commands(&e, 3.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.effects()[0].params.size > before);

    press(&mut c, "nano", 92);
    let cmds = c.commands(&e, 3.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.effects().is_empty());
}

// --- IPC-48 order and grid actions ---------------------------------------------

#[test]
fn ipc_48_order_and_grid_actions_are_in_the_catalogue() {
    use cmdmx_control::action::Action;
    for name in [
        "order reverse",
        "order shuffle",
        "order sort",
        "order revert",
        "grid odd_even",
        "grid one_in 3",
        "grid n_in 2 6",
        "grid blocks 2",
        "grid divide 3",
        "grid outside_in",
        "grid inside_out",
        "grid off",
    ] {
        let a: Action = name.parse().unwrap_or_else(|_| panic!("{name}"));
        assert_eq!(a.to_string(), name, "the catalogue line round-trips");
    }
    for bad in [
        "order",
        "order spin",
        "grid",
        "grid one_in",
        "grid one_in x",
        "grid n_in 2",
        "grid outside_in 2",
        "grid twirl",
    ] {
        assert!(bad.parse::<Action>().is_err(), "{bad}");
    }
}

const GRID: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":70},"action":"order reverse"},
  {"input":{"kind":"note","channel":1,"number":71},"action":"grid outside_in"},
  {"input":{"kind":"note","channel":1,"number":72},"action":"grid one_in 3"},
  {"input":{"kind":"note","channel":1,"number":73},"action":"grid off"}
]}"#;

#[test]
fn ipc_48_order_and_grid_buttons_with_led_feedback() {
    use cmdmx_core::programmer::{Grid, Item};
    let dir = tmp("grid");
    fs::write(dir.join("control/nano.json"), GRID).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = engine();
    let mut h = History::default();
    for n in 1..=4 {
        e.select_item(Item::fixture(n)).unwrap();
    }
    let _ = c.feedback(&e);

    let mut push = |c: &mut Control, e: &mut Engine, key: u8| {
        press(c, "nano", key);
        let cmds = c.commands(e, 0.0);
        assert!(run_all(e, &mut h, cmds).is_empty());
        e.tick(0.025);
        c.feedback(e)
    };
    let fixtures =
        |e: &Engine| -> Vec<u32> { e.programmer().items().iter().map(|i| i.fixture).collect() };

    push(&mut c, &mut e, 70);
    assert_eq!(fixtures(&e), [4, 3, 2, 1]);

    let out = push(&mut c, &mut e, 71);
    assert_eq!(
        e.programmer().grid(),
        Some(Grid {
            wings: 2,
            ..Grid::default()
        })
    );
    assert!(out.contains(&note_out(71, 127)), "outside in lit: {out:?}");
    assert!(
        out.contains(&note_out(73, 127)),
        "grid off lit while a grid is on: {out:?}"
    );

    let out = push(&mut c, &mut e, 72);
    assert_eq!(e.programmer().position_count(), 3);
    assert!(out.contains(&note_out(72, 127)), "1 in 3 lit: {out:?}");
    assert!(out.contains(&note_out(71, 0)), "outside in dark: {out:?}");

    let out = push(&mut c, &mut e, 73);
    assert_eq!(e.programmer().grid(), None);
    assert!(out.contains(&note_out(72, 0)), "1 in 3 dark: {out:?}");
    assert!(out.contains(&note_out(73, 0)), "grid off dark: {out:?}");
}

// --- IPC-50 the lock ---------------------------------------------------------

#[test]
fn ipc_50_midi_is_dropped_feedback_runs_and_a_fader_picks_up_after_the_unlock() {
    let (mut c, _) = enabled("lock");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.binding","mapping":"nano","input":{"kind":"cc","channel":1,"number":7},"pickup":true}"#,
    )
    .unwrap();
    let mut e = engine();
    let mut h = History::default();
    let p1 = slot(&e, 1, 1);
    let held = 64.0 / 127.0;
    e.set_fader(p1, held, 0.0).unwrap();
    e.tick(0.0);
    // The fader has hold of the level.
    packet(&mut c, "nano", &cc7(64));
    let cmds = c.commands(&e, 0.0);
    assert_eq!(cmds.len(), 1);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    let _ = c.feedback(&e);

    c.set_locked(true);
    packet(&mut c, "nano", &cc7(127));
    packet(&mut c, "nano", &[0x90, 60, 127]);
    packet(&mut c, "nano", &[0x90, 61, 127]);
    assert!(c.commands(&e, 0.1).is_empty(), "dropped");
    assert!(c.take_messages().is_empty(), "without a warning");
    // Feedback keeps running.
    e.set_fader(p1, 0.25, 0.1).unwrap();
    e.tick(0.1);
    assert!(c.feedback(&e).contains(&cc_out(32)));
    e.set_fader(p1, held, 0.2).unwrap();
    e.tick(0.2);
    let _ = c.feedback(&e);

    c.set_locked(false);
    assert!(
        c.feedback(&e).contains(&cc_out(64)),
        "the whole state goes out at the unlock"
    );
    // The fader moved under the lock: the first move after it does not jump (CTL-13).
    packet(&mut c, "nano", &cc7(120));
    assert!(c.commands(&e, 0.3).is_empty(), "no jump");
    packet(&mut c, "nano", &cc7(30));
    assert_eq!(c.commands(&e, 0.3).len(), 1, "picked up on the way past");
}

#[test]
fn ipc_50_a_motor_goes_back_on_touch_release_and_follows_after_the_unlock() {
    let (mut c, _) = surface("lock-motor", &["BCF2000"]);
    let mut e = engine();
    let p1 = slot(&e, 1, 1);
    e.set_fader(p1, 0.7, 0.0).unwrap();
    e.tick(0.0);
    let _ = c.feedback(&e);

    c.set_locked(true);
    packet(&mut c, "BCF2000", &note(104, 127));
    packet(&mut c, "BCF2000", &pb(1, cmdmx_control::mcu::position(0.1)));
    assert!(c.commands(&e, 0.1).is_empty(), "dropped");
    let held = c.feedback(&e);
    assert!(!held.iter().any(|o| o.bytes[0] == 0xE0), "{held:?}");
    // The level never changed, and still the motor is sent back to it.
    packet(&mut c, "BCF2000", &note(104, 0));
    assert!(c.commands(&e, 0.2).is_empty());
    assert!(c.feedback(&e).contains(&motor("BCF2000", 1, 0.7)));

    c.set_locked(false);
    let _ = c.feedback(&e);
    packet(&mut c, "BCF2000", &pb(1, cmdmx_control::mcu::position(0.1)));
    assert_eq!(c.commands(&e, 0.3).len(), 1, "a motor never picks up");
}

#[test]
fn ipc_50_devices_still_come_and_go_while_locked() {
    let (mut c, _) = enabled("lock-ports");
    c.set_locked(true);
    ports(&mut c, &[]);
    assert_eq!(c.take_messages(), ["nano disconnected"]);
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Missing");
    ports(&mut c, &[port("nano", true)]);
    assert_eq!(device(&c.snapshot(), "nano")["state"], "Ok");
}

// --- IPC-53 what is held when the lock comes ----------------------------------

const HELD: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":60},"action":"upper 1"},
  {"input":{"kind":"note","channel":1,"number":61},"action":"dbo"},
  {"input":{"kind":"note","channel":1,"number":62},"action":"upper 2","button_mode":"toggle"},
  {"input":{"kind":"pitchbend","channel":1},"action":"lower 1"},
  {"input":{"kind":"cc","channel":1,"number":7},"action":"fader 1","pickup":false}
]}"#;

fn held(test: &str) -> Control {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), HELD).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    c
}

/// Pitch bend ch 1 at a share of its travel: a continuous input (a 7-bit CC on a button is a button, CTL-12).
fn bend(share: f32) -> [u8; 3] {
    let v = (share * 16383.0) as u16;
    [0xE0, (v & 0x7F) as u8, (v >> 7) as u8]
}

#[test]
fn ipc_53_a_held_button_lets_go_once_under_the_lock() {
    let mut c = held("ipc53-button");
    let (mut e, mut h) = (engine(), History::default());
    let id = slot(&e, 1, 1);
    packet(&mut c, "nano", &[0x90, 60, 127]);
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.playback_state(id).unwrap().swop);

    c.set_locked(true);
    assert!(e.playback_state(id).unwrap().swop, "the lock ends nothing");
    packet(&mut c, "nano", &[0x90, 60, 0]);
    let cmds = c.commands(&e, 0.1);
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!e.playback_state(id).unwrap().swop, "letting go lets go");
    assert!(c.take_messages().is_empty(), "without a warning");

    packet(&mut c, "nano", &[0x90, 60, 0]);
    assert!(c.commands(&e, 0.2).is_empty(), "once");
}

#[test]
fn ipc_53_a_held_dbo_lets_go_under_the_lock() {
    let mut c = held("ipc53-dbo");
    let (mut e, mut h) = (engine(), History::default());
    packet(&mut c, "nano", &[0x90, 61, 127]);
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.dbo());

    c.set_locked(true);
    assert!(e.dbo());
    packet(&mut c, "nano", &[0x90, 61, 0]);
    let cmds = c.commands(&e, 0.1);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!e.dbo());
}

#[test]
fn ipc_53_a_fader_as_a_button_lets_go_below_one_half() {
    let mut c = held("ipc53-fader");
    let (mut e, mut h) = (engine(), History::default());
    let id = slot(&e, 1, 1);
    packet(&mut c, "nano", &bend(1.0));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.playback_state(id).unwrap().flash);

    c.set_locked(true);
    packet(&mut c, "nano", &bend(0.8));
    assert!(c.commands(&e, 0.1).is_empty(), "still above");
    packet(&mut c, "nano", &bend(0.1));
    let cmds = c.commands(&e, 0.2);
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!e.playback_state(id).unwrap().flash);

    // Up and down again under the lock: a press that was dropped, and its release.
    packet(&mut c, "nano", &bend(1.0));
    packet(&mut c, "nano", &bend(0.1));
    assert!(c.commands(&e, 0.3).is_empty());
    assert!(!e.playback_state(id).unwrap().flash);
}

#[test]
fn ipc_53_a_real_fader_low_under_the_lock_stays_dropped() {
    let mut c = held("ipc53-level");
    let (mut e, mut h) = (engine(), History::default());
    let id = slot(&e, 1, 1);
    packet(&mut c, "nano", &cc7(127));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.0);
    let before = level(&e, id);

    c.set_locked(true);
    packet(&mut c, "nano", &cc7(10));
    assert!(c.commands(&e, 0.1).is_empty(), "a level is no release");
    assert_eq!(level(&e, id), before);
}

#[test]
fn ipc_53_a_press_under_the_lock_and_its_release_do_nothing() {
    let mut c = held("ipc53-press");
    let e = engine();
    c.set_locked(true);
    packet(&mut c, "nano", &[0x90, 60, 127]);
    packet(&mut c, "nano", &[0x90, 60, 0]);
    packet(&mut c, "nano", &[0x90, 61, 127]);
    packet(&mut c, "nano", &[0x90, 61, 0]);
    assert!(c.commands(&e, 0.0).is_empty());
    assert!(c.take_messages().is_empty());
}

#[test]
fn ipc_53_a_toggle_binding_stays_on_and_its_release_stays_dropped() {
    let mut c = held("ipc53-toggle");
    let (mut e, mut h) = (engine(), History::default());
    let id = slot(&e, 1, 2);
    packet(&mut c, "nano", &[0x90, 62, 127]);
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.playback_state(id).unwrap().swop);

    c.set_locked(true);
    packet(&mut c, "nano", &[0x90, 62, 0]);
    packet(&mut c, "nano", &[0x90, 62, 127]);
    packet(&mut c, "nano", &[0x90, 62, 0]);
    assert!(c.commands(&e, 0.1).is_empty());
    assert!(e.playback_state(id).unwrap().swop);
}

#[test]
fn ipc_53_an_input_still_down_at_the_unlock_is_released_as_usual() {
    let mut c = held("ipc53-unlock");
    let (mut e, mut h) = (engine(), History::default());
    let id = slot(&e, 1, 1);
    packet(&mut c, "nano", &[0x90, 60, 127]);
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());

    c.set_locked(true);
    c.set_locked(false);
    assert!(e.playback_state(id).unwrap().swop);
    packet(&mut c, "nano", &[0x90, 60, 0]);
    let cmds = c.commands(&e, 0.1);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!e.playback_state(id).unwrap().swop);
}

// --- CTL-68 ---------------------------------------------------------------------

const RELEASES: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":93},"action":"release all"},
  {"input":{"kind":"note","channel":1,"number":94},"action":"release page"}
]}"#;

#[test]
fn ctl_68_release_all_and_release_page_from_a_device() {
    use cmdmx_core::playback::Playback;
    let dir = tmp("releases");
    fs::write(dir.join("control/nano.json"), RELEASES).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = engine();
    let mut h = History::default();
    let values = e
        .playback(slot(&e, 1, 1))
        .unwrap()
        .values()
        .unwrap()
        .clone();
    e.add_playback(Playback::new(900, 3, 1, values));
    let first = slot(&e, 1, 1);
    let up = |e: &mut Engine| {
        e.set_fader(first, 0.0, 0.0).unwrap();
        e.set_fader(900, 0.0, 0.0).unwrap();
        e.tick(0.0);
        e.set_fader(first, 1.0, 0.0).unwrap();
        e.set_fader(900, 1.0, 0.0).unwrap();
        e.tick(0.0);
    };
    let active = |e: &Engine, id| e.playback_state(id).is_some_and(|s| s.is_active());

    // Release page takes the page shown at that moment.
    up(&mut e);
    e.set_page(3).unwrap();
    let _ = c.feedback(&e);
    press(&mut c, "nano", 94);
    let cmds = c.commands(&e, 1.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(active(&e, first), "page 1 stays");
    assert!(!active(&e, 900), "page 3 goes");

    // Release all takes both.
    e.set_page(1).unwrap();
    up(&mut e);
    let _ = c.feedback(&e);
    press(&mut c, "nano", 93);
    let cmds = c.commands(&e, 2.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!active(&e, first) && !active(&e, 900));
}

// --- CTL-70 duplicate a mapping, change its device pattern (IDEA-35 F4, P1-40) ---------------

fn file(dir: &std::path::Path, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join(format!("control/{name}.json"))).unwrap())
        .unwrap()
}

fn profile_flag(c: &Control, name: &str) -> Option<Value> {
    (c.snapshot()["mappings"].as_array().unwrap().iter())
        .find(|m| m["name"] == name)
        .map(|m| m["profile"].clone())
}

#[test]
fn ctl_70_both_commands_parse_and_are_neutral() {
    for json in [
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"nano","to":"copy"}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":"*nano*"}"#,
    ] {
        let cmd = ipc::parse_command(json).unwrap();
        assert!(matches!(cmd, Command::Control(_)), "{json}");
        assert_eq!(crate::class(&cmd), crate::Class::Neutral, "{json}");
    }
    for json in [
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"nano"}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano"}"#,
    ] {
        assert!(ipc::parse_command(json).is_err(), "{json}");
    }
}

#[test]
fn ctl_70_duplicate_copies_bindings_and_device_and_refuses_a_name_in_use() {
    let (mut c, dir) = enabled("dup");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"nano","to":"copy"}"#,
    )
    .unwrap();
    let copy = file(&dir, "copy");
    let nano = file(&dir, "nano");
    assert_eq!(copy["name"], "copy");
    assert_eq!(copy["device"], "nano*");
    assert_eq!(copy["bindings"], nano["bindings"]);
    assert_eq!(profile_flag(&c, "copy"), Some(json!(false)));
    // The source and the device that uses it stay as they were.
    assert_eq!(nano["name"], "nano");
    assert_eq!(device(&c.snapshot(), "nano")["mapping"], "nano");
    // A name in use, an unknown source or a bad name refuses and writes nothing.
    for json in [
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"nano","to":"copy"}"#,
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"copy","to":"nano"}"#,
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"ghost","to":"other"}"#,
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"nano","to":"a/b"}"#,
    ] {
        assert!(req(&mut c, json).is_err(), "{json}");
    }
    assert!(!dir.join("control/other.json").exists());
    // The copy survives a restart.
    let (again, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(again.mapping_reply(&engine(), "copy").contains("fader 1"));
}

#[test]
fn ctl_70_a_profile_duplicates_but_its_device_pattern_does_not_change() {
    let (mut c, dir) = bare("dup-profile");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_duplicate","name":"Mackie Control","to":"MC mine"}"#,
    )
    .unwrap();
    // The copy is a user mapping; the profile stays the shipped one, with no file.
    assert_eq!(profile_flag(&c, "MC mine"), Some(json!(false)));
    assert_eq!(profile_flag(&c, MC), Some(json!(true)));
    assert!(!dir.join("control/Mackie Control.json").exists());
    let copy = file(&dir, "MC mine");
    let shipped: Value = serde_json::from_str(&c.mapping_reply(&engine(), MC)).unwrap();
    assert_eq!(copy["device"], shipped["mapping"]["device"]);
    assert_eq!(copy["bindings"], shipped["mapping"]["bindings"]);
    // A profile's device pattern refuses; the copy's changes.
    assert!(req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_device","name":"Mackie Control","device":"*X*"}"#,
    )
    .is_err());
    assert!(!dir.join("control/Mackie Control.json").exists());
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_device","name":"MC mine","device":"*X-Touch*"}"#,
    )
    .unwrap();
    assert_eq!(file(&dir, "MC mine")["device"], "*X-Touch*");
}

#[test]
fn ctl_70_mapping_device_changes_the_pattern_and_writes_the_file() {
    let (mut c, dir) = setup("device");
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":"*nano*|*Launchpad*"}"#,
    )
    .unwrap();
    let nano = file(&dir, "nano");
    assert_eq!(nano["device"], "*nano*|*Launchpad*");
    assert_eq!(nano["bindings"].as_array().unwrap().len(), 7);
    let reply: Value = serde_json::from_str(&c.mapping_reply(&engine(), "nano")).unwrap();
    assert_eq!(reply["mapping"]["device"], "*nano*|*Launchpad*");
    // The new pattern is the one CTL-24 matches: a Launchpad seen for the first time gets `nano`.
    ports(&mut c, &[port("Launchpad X", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"Launchpad X","on":true}"#,
    )
    .unwrap();
    assert_eq!(device(&c.snapshot(), "Launchpad X")["mapping"], "nano");
    // An empty pattern, an empty alternative or an unknown mapping refuses; the file stays.
    for json in [
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":""}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":"  "}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":"a||b"}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"nano","device":"a|"}"#,
        r#"{"v":1,"cmd":"control.mapping_device","name":"ghost","device":"x"}"#,
    ] {
        assert!(req(&mut c, json).is_err(), "{json}");
    }
    assert_eq!(file(&dir, "nano")["device"], "*nano*|*Launchpad*");
    assert!(!dir.join("control/ghost.json").exists());
}

#[test]
fn cue_68_a_surface_go_carries_its_time() {
    use cmdmx_core::playback::ListAction;
    let (mut c, _) = surface("mc-go-time", &["BCF2000"]);
    let e = engine();
    packet(&mut c, "BCF2000", &note(94, 127)); // Play = Go on the connected list
    let cmds: Vec<Command> = c.commands(&e, 2.5).into_iter().map(|(_, c)| c).collect();
    assert!(
        matches!(
            cmds[..],
            [Command::CuelistAction {
                id: None,
                action: ListAction::Go,
                at: Some(t)
            }] if t == 2.5
        ),
        "{cmds:?}"
    );
}

// --- CUE-65, CUE-66: the connected chase from a device ------------------------------------------

const CHASE: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"cc","channel":1,"number":16},"action":"speed","encoding":"sign_magnitude"},
  {"input":{"kind":"cc","channel":1,"number":17},"action":"xfade","encoding":"sign_magnitude"}
]}"#;

/// The demo engine with chases 990 on 9.1 and 991 on 9.2 (120 BPM, Forward), 991 connected.
fn chase_engine() -> Engine {
    use cmdmx_core::playback::{Kind, Playback};
    let mut e = engine();
    for (id, slot) in [(990, 1), (991, 2)] {
        e.add_playback(Playback {
            kind: Kind::Chase,
            ..Playback::new(id, 9, slot, std::collections::BTreeMap::new())
        });
    }
    e.connect_list(991).unwrap();
    e
}

/// A control layer whose `nano` device has `mapping`, connected and enabled.
fn with_mapping(test: &str, mapping: &str) -> Control {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), mapping).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    c
}

#[test]
fn cue_65_speed_and_xfade_encoders_turn_the_connected_chase() {
    let mut c = with_mapping("chase-speed", CHASE);
    let mut e = chase_engine();
    let mut h = History::default();
    packet(&mut c, "nano", &[0xB0, 16, 3]); // three detents up
    packet(&mut c, "nano", &[0xB0, 17, 5]);
    let cmds = c.commands(&e, 1.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    let chase = |e: &Engine| e.playback(991).unwrap().chase.clone();
    assert_eq!((chase(&e).bpm, chase(&e).crossfade), (123.0, 5.0));
    packet(&mut c, "nano", &[0xB0, 16, 0x42]); // two detents down
    let cmds = c.commands(&e, 1.1);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert_eq!(chase(&e).bpm, 121.0);
    assert_eq!(
        e.playback(990).unwrap().chase.bpm,
        120.0,
        "not the other chase"
    );
}

const DIRECTION: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":80},"action":"direction backward"},
  {"input":{"kind":"note","channel":1,"number":81},"action":"direction random 9.1"}
]}"#;

#[test]
fn cue_66_direction_keys_set_a_chases_direction() {
    use cmdmx_core::playback::Direction;
    let mut c = with_mapping("chase-direction", DIRECTION);
    let mut e = chase_engine();
    let mut h = History::default();
    press(&mut c, "nano", 80);
    press(&mut c, "nano", 81);
    let cmds = c.commands(&e, 1.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    let direction = |id| e.playback(id).unwrap().chase.direction;
    assert_eq!(direction(991), Direction::Backward, "the connected chase");
    assert_eq!(direction(990), Direction::Random, "the chase on 9.1");
}

// --- IPC-64, CTL-72 surface keys reach the app -------------------------------

const PROG: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"cc","channel":1,"number":7},"action":"fader 1","pickup":false},
  {"input":{"kind":"note","channel":1,"number":60},"action":"upper 1"},
  {"input":{"kind":"note","channel":1,"number":62},"action":"group 5"},
  {"input":{"kind":"note","channel":1,"number":63},"action":"palette 12"},
  {"input":{"kind":"note","channel":1,"number":64},"action":"go"},
  {"input":{"kind":"note","channel":1,"number":70},"action":"keypad Group"},
  {"input":{"kind":"note","channel":1,"number":71},"action":"keypad 1"},
  {"input":{"kind":"note","channel":1,"number":72},"action":"keypad Enter"},
  {"input":{"kind":"note","channel":1,"number":73},"action":"keypad Exit"},
  {"input":{"kind":"note","channel":1,"number":74},"action":"keypad 4"},
  {"input":{"kind":"note","channel":1,"number":80},"action":"key record"},
  {"input":{"kind":"note","channel":1,"number":81},"action":"key copy"},
  {"input":{"kind":"note","channel":1,"number":82},"action":"key lock"}
]}"#;

/// `nano` with the programming mapping, connected with an output and enabled.
fn prog(test: &str) -> Control {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), PROG).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let _ = c.take_messages();
    c
}

/// What a following client was sent since the last look, parsed.
fn sent(rx: &std::sync::mpsc::Receiver<String>) -> Vec<Value> {
    rx.try_iter()
        .map(|s| serde_json::from_str(&s).unwrap())
        .collect()
}

/// The tokens of the one `Line` command among `cmds`.
fn line_of(cmds: &[(String, Command)]) -> Vec<String> {
    let lines: Vec<_> = cmds
        .iter()
        .filter_map(|(_, c)| match c {
            Command::Line { tokens } => Some(tokens.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1, "{cmds:?}");
    lines[0].clone()
}

#[test]
fn ctl_72_with_no_app_a_programming_key_is_refused_and_exit_empties_the_line() {
    let mut c = prog("ctl72-no-app");
    let e = engine();
    press(&mut c, "nano", 80);
    assert!(c.commands(&e, 0.0).is_empty(), "Record runs nowhere");
    assert_eq!(
        c.take_messages(),
        ["Record on nano needs the CMDMX app"],
        "a warning (IPC-64)"
    );
    press(&mut c, "nano", 81);
    assert!(c.commands(&e, 0.0).is_empty());
    assert_eq!(c.take_messages(), ["Copy on nano needs the CMDMX app"]);
    // A half line, Exit, then a line of its own: only the new line is sent.
    for n in [70, 73, 71, 72] {
        press(&mut c, "nano", n);
    }
    let cmds = c.commands(&e, 0.0);
    assert_eq!(line_of(&cmds), ["1", "Enter"]);
}

#[test]
fn ipc_64_a_following_client_gets_the_keypad_and_the_keys_and_the_line_starts_empty() {
    let mut c = prog("ipc64-follow");
    let e = engine();
    // A token typed before the app follows is gone once it does.
    press(&mut c, "nano", 70);
    assert!(c.commands(&e, 0.0).is_empty());
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    for n in [74, 72, 80] {
        press(&mut c, "nano", n);
    }
    assert!(c.commands(&e, 0.0).is_empty(), "nothing runs in the daemon");
    assert!(c.take_messages().is_empty(), "no refusal while followed");
    let got = sent(&rx);
    assert_eq!(got.len(), 3, "{got:?}");
    for m in &got {
        assert_eq!(m["type"], "surface");
        assert_eq!(m["device"], "nano");
    }
    assert_eq!(got[0]["keypad"], "4");
    assert_eq!(got[1]["keypad"], "Enter");
    assert_eq!(got[2]["key"], "record");
    // Faders, Go and handle presses stay live while nothing is armed.
    packet(&mut c, "nano", &cc7(127));
    press(&mut c, "nano", 64);
    press(&mut c, "nano", 60);
    let cmds = c.commands(&e, 0.0);
    assert!(cmds
        .iter()
        .any(|(_, c)| matches!(c, Command::FaderSet { .. })));
    assert!(cmds
        .iter()
        .any(|(_, c)| matches!(c, Command::CuelistAction { .. })));
    assert!(cmds
        .iter()
        .any(|(_, c)| matches!(c, Command::PlaybackButton { .. })));
    assert!(sent(&rx).is_empty());
    // The client stops following: the daemon's line is back, and it was emptied.
    c.surface_follow(7, None);
    for n in [71, 72] {
        press(&mut c, "nano", n);
    }
    let cmds = c.commands(&e, 0.0);
    assert_eq!(
        line_of(&cmds),
        ["1", "Enter"],
        "Group went when the app followed"
    );
    press(&mut c, "nano", 80);
    assert!(c.commands(&e, 0.0).is_empty());
    assert_eq!(c.take_messages(), ["Record on nano needs the CMDMX app"]);
}

#[test]
fn ipc_64_while_armed_a_handle_group_or_palette_press_is_a_tap_for_the_app() {
    let mut c = prog("ipc64-armed");
    let mut e = engine();
    e.set_page(2).unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    c.surface_armed(7, Some("record".into()));
    for n in [60, 62, 63] {
        press(&mut c, "nano", n);
    }
    assert!(
        c.commands(&e, 0.0).is_empty(),
        "the presses and releases do nothing"
    );
    let got = sent(&rx);
    assert_eq!(got.len(), 3, "the releases are dropped: {got:?}");
    assert_eq!(
        got[0]["tap"],
        json!({"page": 2, "slot": 1}),
        "the page shown"
    );
    assert_eq!(got[1]["group"], 5);
    assert_eq!(got[2]["palette"], 12);
    assert!(got
        .iter()
        .all(|m| m["type"] == "surface" && m["device"] == "nano"));
    // Faders and Go stay live while armed.
    packet(&mut c, "nano", &cc7(127));
    press(&mut c, "nano", 64);
    let cmds = c.commands(&e, 0.0);
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    // Disarmed: the handle is a handle again.
    c.surface_armed(7, None);
    press(&mut c, "nano", 60);
    let cmds = c.commands(&e, 0.0);
    assert!(cmds
        .iter()
        .any(|(_, c)| matches!(c, Command::PlaybackButton { on: true, .. })));
    assert!(sent(&rx).is_empty());
}

#[test]
fn ipc_64_a_handle_held_when_a_function_arms_still_lets_go() {
    let mut c = prog("ipc64-held");
    let e = engine();
    let (tx, _rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    packet(&mut c, "nano", &note(60, 127));
    assert_eq!(c.commands(&e, 0.0).len(), 1, "the press runs");
    c.surface_armed(7, Some("copy".into()));
    packet(&mut c, "nano", &note(60, 0));
    let cmds = c.commands(&e, 0.0);
    assert!(
        cmds.iter()
            .any(|(_, c)| matches!(c, Command::PlaybackButton { on: false, .. })),
        "the release of a press that ran is not dropped: {cmds:?}"
    );
}

#[test]
fn ctl_72_a_programming_key_is_lit_while_the_app_has_its_function_armed() {
    let mut c = prog("ctl72-feedback");
    let e = engine();
    let (tx, _rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    let out = c.feedback(&e);
    assert!(out.contains(&note_out(80, 0)), "{out:?}");
    c.surface_armed(7, Some("record".into()));
    let out = c.feedback(&e);
    assert!(out.contains(&note_out(80, 127)), "{out:?}");
    assert!(
        !out.iter().any(|o| o.bytes.get(1) == Some(&81)),
        "Copy stays off"
    );
    c.surface_armed(7, Some("copy".into()));
    let out = c.feedback(&e);
    assert!(out.contains(&note_out(80, 0)), "{out:?}");
    assert!(out.contains(&note_out(81, 127)), "{out:?}");
    // A client that stops following stops being armed.
    c.surface_follow(7, None);
    assert!(c.feedback(&e).contains(&note_out(81, 0)));
}

#[test]
fn ipc_64_two_clients_one_armed_is_enough_and_both_get_the_tap() {
    let mut c = prog("ipc64-two");
    let mut e = engine();
    // Group 5 exists: a press on a group that does not does nothing (CTL-74).
    e.select_fixture(101).unwrap();
    e.record_group(5).unwrap();
    e.clear_selection();
    let (tx1, rx1) = std::sync::mpsc::sync_channel(64);
    let (tx2, rx2) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(1, Some(tx1));
    c.surface_follow(2, Some(tx2));
    c.surface_armed(2, Some("delete".into()));
    press(&mut c, "nano", 62);
    assert!(c.commands(&e, 0.0).is_empty());
    assert_eq!(sent(&rx1).len(), 1);
    assert_eq!(sent(&rx2).len(), 1);
    // The armed one goes: nothing is armed any more.
    c.surface_follow(2, None);
    press(&mut c, "nano", 62);
    let cmds = c.commands(&e, 0.0);
    assert!(cmds
        .iter()
        .any(|(_, c)| matches!(c, Command::SelectGroup { group: 5 })));
}

#[test]
fn ipc_64_while_locked_a_surface_sends_nothing() {
    let mut c = prog("ipc64-locked");
    let e = engine();
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    c.set_locked(true);
    for n in [74, 80] {
        press(&mut c, "nano", n);
    }
    assert!(c.commands(&e, 0.0).is_empty());
    assert!(
        sent(&rx).is_empty(),
        "dropped as any surface event (IPC-50)"
    );
}

// --- CTL-73 lock from a surface -------------------------------------------------

#[test]
fn ctl_73_key_lock_asks_the_tick_to_lock_with_the_saved_code_and_is_lit_while_locked() {
    let mut c = prog("ctl73-lock");
    let e = engine();
    // The daemon's own key: it goes to the tick even while an app follows.
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    assert!(
        c.feedback(&e).contains(&note_out(82, 0)),
        "off while unlocked"
    );
    press(&mut c, "nano", 82);
    let cmds = c.commands(&e, 0.0);
    assert!(
        matches!(
            cmds.as_slice(),
            [(
                _,
                Command::LockSet {
                    on: true,
                    code: None
                }
            )]
        ),
        "no code: the saved one (IPC-65): {cmds:?}"
    );
    assert!(sent(&rx).is_empty(), "not sent to the app");
    c.set_locked(true);
    assert!(
        c.feedback(&e).contains(&note_out(82, 127)),
        "lit while locked"
    );
    // A surface never unlocks: while locked the press is dropped (IPC-50).
    press(&mut c, "nano", 82);
    assert!(c.commands(&e, 0.0).is_empty());
    assert!(c.take_messages().is_empty());
    c.set_locked(false);
    assert!(c.feedback(&e).contains(&note_out(82, 0)));
}

// --- IPC-66, CTL-74 controls on a group, palette or playback ----------------------

const NAMES: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"cc","channel":1,"number":7},"action":"fader 1","pickup":false},
  {"input":{"kind":"cc","channel":1,"number":8},"action":"fader 2.1","pickup":false},
  {"input":{"kind":"cc","channel":1,"number":9},"action":"playback 9 level","pickup":false},
  {"input":{"kind":"note","channel":1,"number":60},"action":"upper 2.1"},
  {"input":{"kind":"note","channel":1,"number":61},"action":"go playback 9"},
  {"input":{"kind":"note","channel":1,"number":62},"action":"group 2"},
  {"input":{"kind":"note","channel":1,"number":63},"action":"palette 12"},
  {"input":{"kind":"note","channel":1,"number":64},"action":"group 77"},
  {"input":{"kind":"note","channel":1,"number":65},"action":"go playback 999"},
  {"input":{"kind":"note","channel":1,"number":66},"action":"lower 3.4"},
  {"input":{"kind":"note","channel":1,"number":67},"action":"palette 13"}
]}"#;

const DECK_NAMES: &str = r#"{"name":"Deck","device":"Stream Deck*","bindings":[
  {"input":{"kind":"key","number":3},"deck_page":2,"action":"group 2"}
]}"#;

/// `nano` with bindings on objects that exist and on objects that do not, and a deck mapping.
fn names(test: &str) -> Control {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), NAMES).unwrap();
    fs::write(dir.join("control/deck.json"), DECK_NAMES).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let _ = c.take_messages();
    c
}

/// The demo show (groups 1 to 4, playback 9 on 2.1) with palette 12.
fn engine_with_palette() -> Engine {
    use cmdmx_core::attribute::AttributeGroup;
    use cmdmx_core::palette::{Cell, Record, Window};
    let mut e = engine();
    e.select_fixture(101).unwrap();
    e.set_programmer_value(101, "Dimmer", 0.5).unwrap();
    e.record_palette(&Record {
        number: Some(12),
        mask: Some(vec![AttributeGroup::I]),
        ..Record::at(Cell::new(Window::Colours, 1))
    })
    .unwrap();
    e.clear_selection();
    e.clear();
    e
}

#[test]
fn ipc_66_controls_name_every_binding_on_a_group_palette_or_playback() {
    let c = names("ipc66-controls");
    let e = engine_with_palette();
    assert_eq!(slot(&e, 2, 1), 9, "the demo's washes");
    assert_eq!(
        c.controls(&e, &ipc::Usage::Group(2)),
        [
            json!({"mapping":"Deck","control":"key 3","deck_page":2,"key":3,"action":"group 2"}),
            json!({"mapping":"nano","control":"Note 62 ch 1","action":"group 2"}),
        ]
    );
    assert_eq!(
        c.controls(&e, &ipc::Usage::Palette(12)),
        [json!({"mapping":"nano","control":"Note 63 ch 1","action":"palette 12"})]
    );
    // By id, or by a page.slot that holds it; `fader 1` follows the page shown and never counts.
    let on_9: Vec<Value> = (c.controls(&e, &ipc::Usage::Playback(9)).iter())
        .map(|v| v["action"].clone())
        .collect();
    assert_eq!(
        on_9,
        [
            json!("fader 2.1"),
            json!("playback 9 level"),
            json!("upper 2.1"),
            json!("go playback 9")
        ]
    );
    assert!(c.controls(&e, &ipc::Usage::Group(3)).is_empty());
}

#[test]
fn ctl_74_a_binding_to_nothing_is_marked_in_the_mapping_and_a_press_does_nothing() {
    let mut c = names("ctl74-nothing");
    let e = engine_with_palette();
    let reply = |c: &Control, e: &Engine, name: &str| -> Value {
        serde_json::from_str(&c.mapping_reply(e, name)).unwrap()
    };
    let nano = reply(&c, &e, "nano");
    assert_eq!(nano["type"], "control.mapping");
    assert_eq!(
        nano["nothing"],
        json!([7, 8, 9, 10]),
        "group 77, playback 999, 3.4 and palette 13, by binding index"
    );
    assert_eq!(
        reply(&c, &engine(), "nano")["nothing"],
        json!([6, 7, 8, 9, 10]),
        "without palette 12"
    );
    assert_eq!(reply(&c, &e, "Deck")["nothing"], json!([]));
    // Never rewritten: the binding still says what it said.
    assert_eq!(nano["mapping"]["bindings"][7]["action"], "group 77");
    // A press on it does nothing, with no warning, as on an empty slot (CTL-05).
    for n in [64, 65, 66, 67] {
        press(&mut c, "nano", n);
    }
    assert!(c.commands(&e, 0.0).is_empty());
    assert!(c.take_messages().is_empty());
    // One that exists still runs.
    press(&mut c, "nano", 62);
    let cmds = c.commands(&e, 0.0);
    assert!(
        cmds.iter()
            .any(|(_, c)| matches!(c, Command::SelectGroup { group: 2 })),
        "{cmds:?}"
    );
}

// --- CTL-75 Blind from a surface (BLD-02) ------------------------------------

const BLIND_MAP: &str = r#"{"name":"nano","device":"nano*","bindings":[
  {"input":{"kind":"note","channel":1,"number":90},"action":"key blind"}
]}"#;

/// `nano` with `key blind` on note 90, connected with an output and enabled.
fn blind_prog(test: &str) -> Control {
    let dir = tmp(test);
    fs::write(dir.join("control/nano.json"), BLIND_MAP).unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let _ = c.take_messages();
    c
}

#[test]
fn ctl_75_with_no_app_key_blind_enters_and_leaves_an_empty_blind_in_the_daemon() {
    let mut c = blind_prog("ctl75-no-app");
    let mut e = engine();
    let mut h = History::default();
    press(&mut c, "nano", 90);
    let cmds = c.commands(&e, 0.0);
    assert!(
        matches!(cmds.as_slice(), [(_, Command::Blind { on: true, .. })]),
        "{cmds:?}"
    );
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(e.blind());
    assert!(h.is_empty(), "not an undo step");
    // An empty programmer leaves with fade 0.
    press(&mut c, "nano", 90);
    let cmds = c.commands(&e, 0.0);
    assert!(
        matches!(cmds.as_slice(), [(_, Command::Blind { on: false, .. })]),
        "{cmds:?}"
    );
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    assert!(!e.blind());
}

#[test]
fn ctl_75_with_no_app_key_blind_does_not_leave_with_values_in_the_programmer() {
    let mut c = blind_prog("ctl75-refused");
    let mut e = engine();
    e.enter_blind();
    let ids: Vec<u32> = e.fixtures().take(2).map(|f| f.id).collect();
    for &id in &ids {
        e.set_programmer_value(id, "Dimmer", 1.0).unwrap();
    }
    press(&mut c, "nano", 90);
    assert!(c.commands(&e, 0.0).is_empty(), "nothing runs");
    assert_eq!(
        c.take_messages(),
        ["Leave Blind on the Mac: 2 fixtures would go on stage"]
    );
    assert!(e.blind());
}

#[test]
fn ctl_75_a_following_app_gets_key_blind_as_its_blind_button() {
    let mut c = blind_prog("ctl75-follow");
    let e = engine();
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    press(&mut c, "nano", 90);
    assert!(c.commands(&e, 0.0).is_empty(), "nothing runs in the daemon");
    let got = sent(&rx);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["type"], "surface");
    assert_eq!(got[0]["device"], "nano");
    assert_eq!(got[0]["key"], "blind");
}

#[test]
fn ctl_75_key_blind_is_lit_while_blind_with_or_without_an_app() {
    let mut c = blind_prog("ctl75-feedback");
    let mut e = engine();
    assert!(c.feedback(&e).contains(&note_out(90, 0)));
    e.enter_blind();
    assert!(c.feedback(&e).contains(&note_out(90, 127)));
    // With an app following, the lamp still follows Blind (feedback goes on change, CTL-21).
    let (tx, _rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    e.leave_blind(0.0, false).unwrap();
    assert!(c.feedback(&e).contains(&note_out(90, 0)));
    e.enter_blind();
    assert!(c.feedback(&e).contains(&note_out(90, 127)));
}

// --- CTL-76 Unfold on a surface -------------------------------------------------------------

fn q(n: f64) -> cmdmx_core::playback::CueNumber {
    cmdmx_core::playback::CueNumber::new(n).unwrap()
}

/// The demo engine with list 50 on 5.1: Q1..Qn, dimmer k at full in Qk. Not unfolded yet.
fn with_list(n: u32) -> Engine {
    use cmdmx_core::playback::{Cue, Playback};
    use cmdmx_core::programmer::Item;
    let mut e = engine();
    let cues = (1..=n)
        .map(|k| Cue {
            number: q(f64::from(k)),
            ..Cue::new(std::collections::BTreeMap::from([(
                Item::fixture(k),
                std::collections::BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
            )]))
        })
        .collect();
    e.add_playback(Playback {
        cues,
        ..Playback::new(50, 5, 1, Default::default())
    });
    e
}

fn unfolded(n: u32) -> Engine {
    let mut e = with_list(n);
    e.set_unfold(Some(50), 0.0).unwrap();
    e
}

fn cue_level(e: &Engine, n: f64) -> f32 {
    e.cue_state(50, q(n)).map_or(0.0, |s| s.level)
}

#[test]
fn ctl_76_a_motor_fader_moves_the_cue_of_its_slot() {
    let (mut c, _) = surface("unf-fader", &["BCF2000"]);
    let mut e = unfolded(3);
    let mut h = History::default();
    packet(&mut c, "BCF2000", &pb(2, 0x3FFF));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    assert_eq!(cue_level(&e, 2.0), 1.0);
    assert_eq!(
        level(&e, slot(&e, 1, 2)),
        0.0,
        "page 1's playback is not moved"
    );
    assert_eq!(level(&e, 50), 0.0, "the list itself is not moved");
}

#[test]
fn ctl_76_the_append_slot_and_an_empty_slot_do_nothing() {
    let (mut c, _) = surface("unf-empty", &["BCF2000"]);
    let e = unfolded(2);
    packet(&mut c, "BCF2000", &pb(3, 0x3FFF));
    packet(&mut c, "BCF2000", &pb(4, 0x3FFF));
    assert!(c.commands(&e, 0.0).is_empty());
}

#[test]
fn ctl_76_motors_follow_entering_a_cue_level_and_leaving() {
    let (mut c, _) = surface("unf-motors", &["BCF2000"]);
    let mut e = with_list(3);
    e.set_fader(slot(&e, 1, 1), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert!(c.feedback(&e).contains(&motor("BCF2000", 1, 1.0)));
    e.set_unfold(Some(50), 0.025).unwrap();
    e.tick(0.025);
    let fb = c.feedback(&e);
    assert!(fb.contains(&motor("BCF2000", 1, 0.0)), "Q1 is at 0: {fb:?}");
    e.set_cue_fader(50, q(2.0), 0.5, 0.05).unwrap();
    e.tick(0.05);
    assert!(c.feedback(&e).contains(&motor("BCF2000", 2, 0.5)));
    e.set_unfold(None, 0.075).unwrap();
    e.tick(0.075);
    let fb = c.feedback(&e);
    assert!(
        fb.contains(&motor("BCF2000", 1, 1.0)),
        "page 1 is back: {fb:?}"
    );
    assert!(fb.contains(&motor("BCF2000", 2, 0.0)), "{fb:?}");
}

#[test]
fn ctl_76_upper_flashes_the_cue_and_the_led_shows_the_cue_active() {
    let (mut c, _) = enabled("unf-upper");
    let mut e = unfolded(2);
    let mut h = History::default();
    let _ = c.feedback(&e);
    packet(&mut c, "nano", &note(60, 127));
    let cmds = c.commands(&e, 0.0);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.0);
    assert!(e
        .cue_state(50, q(1.0))
        .is_some_and(|s| s.flash && s.is_active()));
    assert!(
        e.list_live(50).is_some_and(|l| l.current.is_none()),
        "no Go"
    );
    assert!(c.feedback(&e).contains(&note_out(60, 127)));
    packet(&mut c, "nano", &note(60, 0));
    let cmds = c.commands(&e, 0.025);
    assert!(run_all(&mut e, &mut h, cmds).is_empty());
    e.tick(0.025);
    assert!(c.feedback(&e).contains(&note_out(60, 0)));
    // A raised cue lights its LED too.
    e.set_cue_fader(50, q(1.0), 1.0, 0.05).unwrap();
    e.tick(0.05);
    assert!(c.feedback(&e).contains(&note_out(60, 127)));
}

#[test]
fn ctl_76_page_buttons_move_through_cue_pages() {
    let dir = tmp("unf-pages");
    fs::write(
        dir.join("control/nano.json"),
        r#"{"name":"nano","device":"nano*","bindings":[
          {"input":{"kind":"note","channel":1,"number":63},"action":"page next"},
          {"input":{"kind":"note","channel":1,"number":64},"action":"page prev"},
          {"input":{"kind":"note","channel":1,"number":65},"action":"page 3"}
        ]}"#,
    )
    .unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = unfolded(9);
    let mut h = History::default();
    let mut press = |c: &mut Control, e: &mut Engine, n: u8| {
        packet(c, "nano", &note(n, 127));
        packet(c, "nano", &note(n, 0));
        let cmds = c.commands(e, 0.0);
        run_all(e, &mut h, cmds)
    };
    assert!(press(&mut c, &mut e, 63).is_empty());
    assert_eq!(e.unfold().unwrap().cue_page, 2);
    let _ = press(&mut c, &mut e, 63);
    assert_eq!(e.unfold().unwrap().cue_page, 2, "only two cue pages");
    let _ = press(&mut c, &mut e, 65);
    assert_eq!(e.unfold().unwrap().cue_page, 2, "page 3 is no cue page");
    assert!(press(&mut c, &mut e, 64).is_empty());
    assert_eq!(e.unfold().unwrap().cue_page, 1);
    assert_eq!(e.page(), 1, "the playback page is not moved");
}

#[test]
fn ctl_76_release_page_releases_the_playback_page_not_the_cue_page() {
    let dir = tmp("unf-release-page");
    fs::write(
        dir.join("control/nano.json"),
        r#"{"name":"nano","device":"nano*","bindings":[
          {"input":{"kind":"note","channel":1,"number":66},"action":"release page"}
        ]}"#,
    )
    .unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true)]);
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#,
    )
    .unwrap();
    let mut e = with_list(3);
    e.set_page(3).unwrap();
    e.set_unfold(Some(50), 0.0).unwrap();
    packet(&mut c, "nano", &note(66, 127));
    let cmds = c.commands(&e, 0.0);
    assert!(
        cmds.iter().any(|(_, cmd)| matches!(
            cmd,
            Command::PlaybackReleaseScope {
                scope: cmdmx_core::playback::ReleaseScope::Page { page: 3 }
            }
        )),
        "the playback page under the cues, not cue page 1: {cmds:?}"
    );
}

// --- CTL-77, 78 a Mackie surface that powers on ---------------------------

const H4: &str = "H4MIDI-WC Port 1";

/// The host connection query a Mackie surface sends at power-on (CTL-77).
fn mackie_query() -> Vec<u8> {
    let mut q = vec![0xF0, 0x00, 0x00, 0x66, 0x14, 0x01];
    q.extend([
        0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x01, 0x02, 0x03, 0x04, 0xF7,
    ]);
    q
}

#[test]
fn ctl_77_a_query_sends_the_full_feedback_once() {
    let (mut c, _) = surface("mc-query", &["BCF2000"]);
    let mut e = engine();
    e.set_fader(slot(&e, 1, 1), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert!(c.feedback(&e).contains(&motor("BCF2000", 1, 1.0)));
    assert!(c.feedback(&e).is_empty(), "nothing changed");
    // Powered off and on behind a MIDI interface: the port stayed, the query comes.
    packet(&mut c, "BCF2000", &mackie_query());
    let fb = c.feedback(&e);
    assert!(fb.contains(&motor("BCF2000", 1, 1.0)), "{fb:?}");
    assert!(
        fb.contains(&motor("BCF2000", 2, 0.0)),
        "every motor: {fb:?}"
    );
    assert!(c.feedback(&e).is_empty(), "one full feedback per query");
    assert!(c.commands(&e, 0.0).is_empty(), "the query is not an input");
}

#[test]
fn ctl_77_a_device_without_the_mackie_driver_gets_nothing_from_a_query() {
    let (mut c, _) = enabled("query-nano");
    let e = engine();
    let _ = c.feedback(&e);
    packet(&mut c, "nano", &mackie_query());
    assert!(c.feedback(&e).is_empty());
    assert_eq!(device(&c.snapshot(), "nano")["mapping"], "nano");
}

#[test]
fn ctl_78_an_empty_mapping_becomes_the_mackie_profile_on_the_query() {
    let (mut c, dir) = bare("mc-found");
    ports(&mut c, &[port(H4, true)]);
    req(
        &mut c,
        &format!(r#"{{"v":1,"cmd":"control.enable","device":"{H4}","on":true}}"#),
    )
    .unwrap();
    assert_eq!(
        device(&c.snapshot(), H4)["mapping"],
        H4,
        "the empty one (CTL-24)"
    );
    // Still so after a restart.
    let (mut c, _) = Control::load(dir.join("control"), dir.join("state.json"));
    ports(&mut c, &[port(H4, true)]);
    let mut e = engine();
    e.set_fader(slot(&e, 1, 1), 1.0, 0.0).unwrap();
    e.tick(0.0);
    let _ = c.feedback(&e);
    let _ = c.take_messages();
    packet(&mut c, H4, &mackie_query());
    assert_eq!(device(&c.snapshot(), H4)["mapping"], MC);
    assert_eq!(
        c.take_notices(),
        [format!(
            "{H4}: a Mackie Control surface, profile Mackie Control"
        )]
    );
    assert!(c.take_messages().is_empty(), "a notice, not a warning");
    assert!(
        c.feedback(&e).contains(&motor(H4, 1, 1.0)),
        "its full feedback"
    );
    // Remembered as a choice in Control is.
    let (again, _) = Control::load(dir.join("control"), dir.join("state.json"));
    assert_eq!(device(&again.snapshot(), H4)["mapping"], MC);
}

#[test]
fn ctl_78_a_mapping_with_bindings_or_chosen_in_control_is_kept() {
    let (mut c, _) = bare("mc-kept");
    ports(&mut c, &[port(H4, true), port("other", true)]);
    for d in [H4, "other"] {
        req(
            &mut c,
            &format!(r#"{{"v":1,"cmd":"control.enable","device":"{d}","on":true}}"#),
        )
        .unwrap();
    }
    // H4: a binding learned into its empty mapping.
    req(
        &mut c,
        &format!(
            r#"{{"v":1,"cmd":"control.binding","mapping":"{H4}","input":{{"kind":"cc","channel":1,"number":7}},"action":"gm"}}"#
        ),
    )
    .unwrap();
    // other: an empty mapping chosen in Control.
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.mapping_new","name":"mine","device":"nothing"}"#,
    )
    .unwrap();
    req(
        &mut c,
        r#"{"v":1,"cmd":"control.assign","device":"other","mapping":"mine"}"#,
    )
    .unwrap();
    packet(&mut c, H4, &mackie_query());
    packet(&mut c, "other", &mackie_query());
    let s = c.snapshot();
    assert_eq!(device(&s, H4)["mapping"], H4);
    assert_eq!(device(&s, "other")["mapping"], "mine");
    assert!(c.take_notices().is_empty());
}

#[test]
fn ctl_78_a_disabled_device_is_not_given_a_profile() {
    let (mut c, _) = bare("mc-disabled");
    ports(&mut c, &[port(H4, true)]);
    packet(&mut c, H4, &mackie_query());
    let s = c.snapshot();
    assert_eq!(device(&s, H4)["mapping"], Value::Null);
    assert!(c.take_notices().is_empty());
}

#[test]
fn tml_13_go_is_lit_while_a_timeline_plays() {
    let mut e = engine();
    let id = e.timeline_create(None, None).unwrap();
    assert!(!runs(&e, id));
    e.timeline_play(id, 0.0).unwrap();
    e.tick(0.0);
    assert!(runs(&e, id));
    e.timeline_pause(id, 0.1).unwrap();
    assert!(!runs(&e, id));
}

// --- CTL-83 a held button lets go of what it pressed (FIX-171) ------------------------------

fn swop(e: &Engine, id: u32) -> bool {
    e.playback_state(id).is_some_and(|s| s.swop)
}

fn flash(e: &Engine, id: u32) -> bool {
    e.playback_state(id).is_some_and(|s| s.flash)
}

/// Send `bytes` from `device` and run what it asks for; a refusal fails the test.
fn act(c: &mut Control, e: &mut Engine, device: &str, bytes: &[u8]) {
    packet(c, device, bytes);
    let cmds = c.commands(e, 0.0);
    let refused = run_all(e, &mut History::default(), cmds);
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn ctl_83_a_swop_held_over_a_page_change_lets_go_of_what_it_pressed() {
    use cmdmx_core::playback::HandleButton;
    let mut c = held("ctl83-page");
    let mut e = engine_fpp(8);
    let (pressed, there) = (slot(&e, 1, 1), slot(&e, 2, 1));
    act(&mut c, &mut e, "nano", &note(60, 127));
    assert!(swop(&e, pressed));
    e.set_page(2).unwrap();
    // Somebody holds the playback in that slot of page 2 on the screen.
    e.press_button(there, HandleButton::Upper, true, 0.0)
        .unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!swop(&e, pressed), "the release lets go of 1.1");
    assert!(swop(&e, there), "and not of 2.1");
    // The next press is page 2's.
    e.press_button(there, HandleButton::Upper, false, 0.0)
        .unwrap();
    act(&mut c, &mut e, "nano", &note(60, 127));
    assert!(swop(&e, there) && !swop(&e, pressed));
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!swop(&e, there));
}

#[test]
fn ctl_83_a_press_on_an_empty_slot_lets_go_of_nothing() {
    use cmdmx_core::playback::HandleButton;
    let mut c = held("ctl83-empty");
    let mut e = engine_fpp(8);
    let first = slot(&e, 1, 1);
    e.set_page(9).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 127));
    e.set_page(1).unwrap();
    e.press_button(first, HandleButton::Upper, true, 0.0)
        .unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(swop(&e, first), "held on the screen, not by this button");
}

#[test]
fn ctl_83_a_fader_as_a_button_and_a_toggle_let_go_after_a_page_change() {
    let mut c = held("ctl83-kinds");
    let mut e = engine_fpp(8);
    let (one, two) = (slot(&e, 1, 1), slot(&e, 1, 2));
    act(&mut c, &mut e, "nano", &bend(1.0));
    act(&mut c, &mut e, "nano", &note(62, 127));
    act(&mut c, &mut e, "nano", &note(62, 0));
    assert!(flash(&e, one) && swop(&e, two));
    e.set_page(9).unwrap();
    act(&mut c, &mut e, "nano", &bend(0.1));
    assert!(!flash(&e, one));
    assert!(swop(&e, two), "a toggle stays on until its next press");
    act(&mut c, &mut e, "nano", &note(62, 127));
    assert!(!swop(&e, two));
}

#[test]
fn ctl_83_a_button_held_over_a_page_change_lets_go_under_the_lock() {
    let mut c = held("ctl83-lock");
    let mut e = engine_fpp(8);
    let one = slot(&e, 1, 1);
    act(&mut c, &mut e, "nano", &note(60, 127));
    e.set_page(2).unwrap();
    c.set_locked(true);
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!swop(&e, one));
}

#[test]
fn ctl_83_a_moved_playback_is_let_go_and_a_deleted_one_gives_no_warning() {
    let mut c = held("ctl83-moved");
    let mut e = engine_fpp(8);
    let one = slot(&e, 1, 1);
    act(&mut c, &mut e, "nano", &note(60, 127));
    e.move_playback(one, 7, 3).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!swop(&e, one));

    e.move_playback(one, 1, 1).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 127));
    e.delete_playback(one).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(c.take_messages().is_empty());
}

#[test]
fn ctl_83_a_button_held_over_unfold_and_its_cue_pages_lets_go() {
    let mut c = held("ctl83-unfold");
    let mut e = with_list(12);
    let one = slot(&e, 1, 1);
    // Into Unfold with a playback held.
    act(&mut c, &mut e, "nano", &note(60, 127));
    e.set_unfold(Some(50), 0.0).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!swop(&e, one));
    // To another cue page with a cue held.
    let up = |e: &Engine| e.cue_state(50, q(1.0)).is_some_and(|s| s.flash);
    act(&mut c, &mut e, "nano", &note(60, 127));
    assert!(up(&e));
    let turn = |e: &mut Engine, page| {
        let cmd = ("t".to_string(), Command::PageSet { page });
        assert!(run_all(e, &mut History::default(), vec![cmd]).is_empty());
    };
    turn(&mut e, 2);
    act(&mut c, &mut e, "nano", &note(60, 0));
    assert!(!up(&e));
    // Out of Unfold with a cue held: leaving let go of it, so there is nothing to refuse.
    turn(&mut e, 1);
    act(&mut c, &mut e, "nano", &note(60, 127));
    assert!(up(&e));
    e.set_unfold(None, 0.0).unwrap();
    act(&mut c, &mut e, "nano", &note(60, 0));
}

#[test]
fn ctl_83_a_mackie_button_held_over_a_channel_window_lets_go() {
    let (mut c, _) = surface("ctl83-window", &["BCF2000"]);
    let mut e = engine_fpp(10);
    // Button 1 then shows slot 9; button 3 nothing at all.
    for (n, s) in [(24, 1), (26, 3)] {
        let id = slot(&e, 1, s);
        act(&mut c, &mut e, "BCF2000", &note(n, 127));
        assert!(swop(&e, id) || flash(&e, id), "slot {s}");
        act(&mut c, &mut e, "BCF2000", &note(49, 127));
        act(&mut c, &mut e, "BCF2000", &note(49, 0));
        act(&mut c, &mut e, "BCF2000", &note(n, 0));
        assert!(!swop(&e, id) && !flash(&e, id), "slot {s}");
        act(&mut c, &mut e, "BCF2000", &note(48, 127));
        act(&mut c, &mut e, "BCF2000", &note(48, 0));
    }
}

#[test]
fn ctl_83_a_press_the_app_took_swallows_no_later_release() {
    let (mut c, _) = surface("ctl83-tap", &["BCF2000"]);
    let mut e = engine_fpp(10);
    let id = slot(&e, 1, 1);
    let (tx, _rx) = std::sync::mpsc::sync_channel(64);
    c.surface_follow(7, Some(tx));
    c.surface_armed(7, Some("copy".into()));
    act(&mut c, &mut e, "BCF2000", &note(24, 127)); // a tap of 1.1 for the app
    c.surface_armed(7, None);
    act(&mut c, &mut e, "BCF2000", &note(49, 127));
    act(&mut c, &mut e, "BCF2000", &note(24, 0));
    act(&mut c, &mut e, "BCF2000", &note(48, 127));
    act(&mut c, &mut e, "BCF2000", &note(24, 127));
    assert!(swop(&e, id) || flash(&e, id));
    act(&mut c, &mut e, "BCF2000", &note(24, 0));
    assert!(!swop(&e, id) && !flash(&e, id));
}

// --- CTL-16 what a lost surface held lets go (FIX-236) --------------------------------------

/// `nano` with a Swop (60), a DBO (61), a Flash (63) and a `gm` (64) on momentary buttons, and a toggled
/// Swop on slot 2 (62) and a toggled DBO (65).
fn grip(test: &str) -> Control {
    let dir = tmp(test);
    let map = r#"{"name":"nano","device":"nano*","bindings":[
      {"input":{"kind":"note","channel":1,"number":60},"action":"upper 1"},
      {"input":{"kind":"note","channel":1,"number":61},"action":"dbo"},
      {"input":{"kind":"note","channel":1,"number":62},"action":"upper 2","button_mode":"toggle"},
      {"input":{"kind":"note","channel":1,"number":63},"action":"lower 1"},
      {"input":{"kind":"note","channel":1,"number":64},"action":"gm","pickup":false},
      {"input":{"kind":"note","channel":1,"number":65},"action":"dbo","button_mode":"toggle"}
    ]}"#;
    fs::write(dir.join("control/nano.json"), map).unwrap();
    fs::write(
        dir.join("control/other.json"),
        map.replace("\"name\":\"nano\"", "\"name\":\"other\""),
    )
    .unwrap();
    let (mut c, warnings) = Control::load(dir.join("control"), dir.join("state.json"));
    assert!(warnings.is_empty(), "{warnings:?}");
    ports(&mut c, &[port("nano", true), port("nano 2", true)]);
    for d in ["nano", "nano 2"] {
        let on = format!(r#"{{"v":1,"cmd":"control.enable","device":"{d}","on":true}}"#);
        req(&mut c, &on).unwrap();
        let map = format!(r#"{{"v":1,"cmd":"control.assign","device":"{d}","mapping":"nano"}}"#);
        req(&mut c, &map).unwrap();
    }
    c
}

/// Run what the control layer asks for without an input; how many commands it was.
fn settle(c: &mut Control, e: &mut Engine) -> usize {
    let cmds = c.commands(e, 0.0);
    let n = cmds.len();
    let refused = run_all(e, &mut History::default(), cmds);
    assert!(refused.is_empty(), "{refused:?}");
    n
}

/// `nano` goes, `nano 2` stays.
fn pull(c: &mut Control) {
    ports(c, &[port("nano 2", true)]);
}

fn plug(c: &mut Control) {
    ports(c, &[port("nano", true), port("nano 2", true)]);
}

#[test]
fn ctl_16_a_lost_device_lets_go_of_flash_swop_and_dbo_once_also_under_the_lock() {
    for locked in [false, true] {
        let mut c = grip(&format!("gone-{locked}"));
        let mut e = engine();
        let id = slot(&e, 1, 1);
        for n in [60, 61, 63] {
            act(&mut c, &mut e, "nano", &note(n, 127));
        }
        assert!(swop(&e, id) && flash(&e, id) && e.dbo());
        c.set_locked(locked);
        pull(&mut c);
        assert_eq!(settle(&mut c, &mut e), 3, "locked: {locked}");
        assert!(!swop(&e, id) && !flash(&e, id));
        assert!(!e.dbo(), "the light comes back");
        assert_eq!(settle(&mut c, &mut e), 0, "once");
    }
}

#[test]
fn ctl_16_a_press_in_the_same_tick_as_the_loss_does_not_stay_on() {
    let mut c = grip("gone-same-tick");
    let mut e = engine();
    packet(&mut c, "nano", &note(60, 127));
    packet(&mut c, "nano", &note(61, 127));
    pull(&mut c);
    settle(&mut c, &mut e);
    settle(&mut c, &mut e);
    assert!(!swop(&e, slot(&e, 1, 1)) && !e.dbo());
}

#[test]
fn ctl_16_a_toggled_button_stays_on_and_its_next_press_switches_it_off() {
    let mut c = grip("gone-toggle");
    let mut e = engine();
    let two = slot(&e, 1, 2);
    for n in [62, 65] {
        act(&mut c, &mut e, "nano", &note(n, 127));
        act(&mut c, &mut e, "nano", &note(n, 0));
    }
    assert!(swop(&e, two) && e.dbo());
    pull(&mut c);
    assert_eq!(settle(&mut c, &mut e), 0);
    assert!(swop(&e, two) && e.dbo(), "nobody holds them: they stay");
    plug(&mut c);
    assert_eq!(settle(&mut c, &mut e), 0);
    for n in [62, 65] {
        act(&mut c, &mut e, "nano", &note(n, 127));
        act(&mut c, &mut e, "nano", &note(n, 0));
    }
    assert!(!swop(&e, two) && !e.dbo(), "the next press is off");
}

#[test]
fn ctl_16_a_latch_and_a_level_stay() {
    let mut c = grip("gone-latch");
    let mut e = engine();
    let id = slot(&e, 1, 1);
    e.latch_flash(id, 0.0).unwrap();
    act(&mut c, &mut e, "nano", &note(63, 127));
    act(&mut c, &mut e, "nano", &note(64, 64));
    let gm = e.grand_master();
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(e.playback_state(id).unwrap().latched);
    assert_eq!(e.grand_master(), gm);
}

#[test]
fn ctl_16_what_another_surface_or_client_holds_stays() {
    use cmdmx_core::playback::HandleButton;
    let id = |e: &Engine| slot(e, 1, 1);
    // Another surface, whichever came first.
    for (first, then) in [("nano", "nano 2"), ("nano 2", "nano")] {
        let mut c = grip(&format!("gone-other-{}", first.len()));
        let mut e = engine();
        for d in [first, then] {
            act(&mut c, &mut e, d, &note(60, 127));
            act(&mut c, &mut e, d, &note(61, 127));
        }
        pull(&mut c);
        settle(&mut c, &mut e);
        assert!(swop(&e, id(&e)) && e.dbo(), "{first} first");
        act(&mut c, &mut e, "nano 2", &note(60, 0));
        act(&mut c, &mut e, "nano 2", &note(61, 0));
        assert!(!swop(&e, id(&e)) && !e.dbo(), "{first} first");
    }
    // A client that had it before the surface did.
    let mut c = grip("gone-client-before");
    let mut e = engine();
    let one = id(&e);
    e.press_button(one, HandleButton::Upper, true, 0.0).unwrap();
    e.set_dbo(true);
    act(&mut c, &mut e, "nano", &note(60, 127));
    act(&mut c, &mut e, "nano", &note(61, 127));
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(swop(&e, one) && e.dbo(), "client first");
    // A client that pressed after it: the daemon tells the control layer (`client_command`).
    let mut c = grip("gone-client-after");
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(60, 127));
    act(&mut c, &mut e, "nano", &note(61, 127));
    act(&mut c, &mut e, "nano", &note(63, 127));
    c.client_command(&Command::PlaybackSwop { id: one, on: true }, &e);
    c.client_command(&Command::DboSet { on: true }, &e);
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(swop(&e, one) && e.dbo(), "client after");
    assert!(!flash(&e, one), "the client did not press the Flash");
}

#[test]
fn ctl_16_disabling_or_another_mapping_lets_go() {
    let steps = [
        r#"{"v":1,"cmd":"control.enable","device":"nano","on":false}"#,
        r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"other"}"#,
    ];
    for (i, step) in steps.iter().enumerate() {
        let mut c = grip(&format!("gone-step-{i}"));
        let mut e = engine();
        for n in [60, 61, 62] {
            act(&mut c, &mut e, "nano", &note(n, 127));
        }
        req(&mut c, step).unwrap();
        settle(&mut c, &mut e);
        assert!(!swop(&e, slot(&e, 1, 1)) && !e.dbo(), "{step}");
        assert!(swop(&e, slot(&e, 1, 2)), "the toggle stays: {step}");
    }
}

#[test]
fn ctl_16_assigning_the_mapping_it_has_lets_go_of_nothing() {
    let mut c = grip("gone-same-map");
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(60, 127));
    let same = r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"nano"}"#;
    req(&mut c, same).unwrap();
    assert_eq!(settle(&mut c, &mut e), 0);
    assert!(swop(&e, slot(&e, 1, 1)));
}

#[test]
fn ctl_16_a_button_still_held_when_the_device_is_back_waits_for_its_next_press() {
    let mut c = grip("gone-back");
    let mut e = engine();
    let id = slot(&e, 1, 1);
    act(&mut c, &mut e, "nano", &note(60, 127));
    act(&mut c, &mut e, "nano", &note(61, 127));
    pull(&mut c);
    settle(&mut c, &mut e);
    plug(&mut c);
    // Somebody puts DBO on from the screen; the finger that was still down comes up.
    e.set_dbo(true);
    act(&mut c, &mut e, "nano", &note(60, 0));
    act(&mut c, &mut e, "nano", &note(61, 0));
    assert!(e.dbo(), "that release was already done");
    e.set_dbo(false);
    act(&mut c, &mut e, "nano", &note(60, 127));
    act(&mut c, &mut e, "nano", &note(61, 127));
    assert!(swop(&e, id) && e.dbo());
    act(&mut c, &mut e, "nano", &note(60, 0));
    act(&mut c, &mut e, "nano", &note(61, 0));
    assert!(!swop(&e, id) && !e.dbo());
}

#[test]
fn ctl_16_a_mackie_surface_behind_an_interface_lets_go_when_it_powers_on() {
    for locked in [false, true] {
        let (mut c, _) = surface(&format!("gone-mc-{locked}"), &["BCF2000"]);
        let mut e = engine();
        let id = slot(&e, 1, 1);
        let on = |e: &Engine| swop(e, id) || flash(e, id);
        act(&mut c, &mut e, "BCF2000", &note(24, 127));
        assert!(on(&e));
        c.set_locked(locked);
        packet(&mut c, "BCF2000", &mackie_query());
        settle(&mut c, &mut e);
        assert!(!on(&e), "locked: {locked}");
    }
}

#[test]
fn ctl_16_a_toggle_switched_off_on_the_screen_holds_nothing() {
    let mut c = grip("gone-stale-toggle");
    let mut e = engine();
    let off = Command::DboSet { on: false };
    act(&mut c, &mut e, "nano 2", &note(65, 127));
    act(&mut c, &mut e, "nano 2", &note(65, 0));
    e.set_dbo(false);
    c.client_command(&off, &e);
    act(&mut c, &mut e, "nano", &note(61, 127));
    assert!(e.dbo());
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(!e.dbo(), "the toggle was off");
}

#[test]
fn ctl_16_a_deleted_mapping_lets_go() {
    let mut c = grip("gone-deleted");
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(60, 127));
    act(&mut c, &mut e, "nano", &note(61, 127));
    let delete = r#"{"v":1,"cmd":"control.mapping_delete","name":"nano"}"#;
    req(&mut c, delete).unwrap();
    settle(&mut c, &mut e);
    assert!(!swop(&e, slot(&e, 1, 1)) && !e.dbo());
}

#[test]
fn ctl_16_a_cue_button_held_in_unfold_lets_go() {
    let mut c = grip("gone-cue");
    let mut e = with_list(3);
    e.set_unfold(Some(50), 0.0).unwrap();
    let cue = e.playback(50).unwrap().cues[0].number;
    let on = |e: &Engine| e.cue_state(50, cue).is_some_and(|s| s.flash);
    act(&mut c, &mut e, "nano", &note(60, 127));
    assert!(on(&e));
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(!on(&e));
}

#[test]
fn ctl_16_a_toggle_ended_by_another_button_holds_nothing() {
    let mut c = grip("gone-toggle-ended");
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(65, 127));
    act(&mut c, &mut e, "nano", &note(65, 0));
    act(&mut c, &mut e, "nano", &note(61, 127));
    act(&mut c, &mut e, "nano", &note(61, 0));
    assert!(!e.dbo(), "the momentary button's release ended it");
    act(&mut c, &mut e, "nano", &note(61, 127));
    assert!(e.dbo());
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(!e.dbo(), "the light comes back");
}

#[test]
fn ctl_16_a_hold_somebody_already_ended_holds_nothing() {
    // `nano 2` presses DBO and its release never comes; then it is switched off, from the screen
    // or by another button.
    for screen in [true, false] {
        let mut c = grip(&format!("gone-ended-{screen}"));
        let mut e = engine();
        act(&mut c, &mut e, "nano 2", &note(61, 127));
        if screen {
            e.set_dbo(false);
            c.client_command(&Command::DboSet { on: false }, &e);
        } else {
            act(&mut c, &mut e, "nano", &note(61, 127));
            act(&mut c, &mut e, "nano", &note(61, 0));
        }
        assert!(!e.dbo());
        act(&mut c, &mut e, "nano", &note(61, 127));
        assert!(e.dbo());
        pull(&mut c);
        settle(&mut c, &mut e);
        assert!(!e.dbo(), "the light comes back (screen: {screen})");
    }
}

#[test]
fn ctl_16_a_function_the_engine_ended_itself_is_held_by_nobody() {
    let mut c = grip("gone-engine-ended");
    let mut e = engine();
    act(&mut c, &mut e, "nano 2", &note(61, 127));
    e.set_dbo(false); // a show that opens, say: no client command
    act(&mut c, &mut e, "nano", &note(61, 127));
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(!e.dbo());
}

#[test]
fn ctl_16_other_bindings_under_the_same_mapping_name_let_go() {
    let mut c = grip("gone-import");
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(61, 127));
    let empty = json!({"name":"nano","device":"nano*","bindings":[]}).to_string();
    c.request(ipc::ControlRequest::MappingImport {
        json: empty,
        replace: true,
    })
    .unwrap();
    settle(&mut c, &mut e);
    assert!(!e.dbo(), "a replacing import");

    // A user copy of a shipped profile: deleting it brings the profile back.
    let dir = tmp("gone-copy");
    fs::write(
        dir.join("control/Mackie Control.json"),
        r#"{"name":"Mackie Control","device":"nano*","bindings":[
          {"input":{"kind":"note","channel":1,"number":120},"action":"dbo"}]}"#,
    )
    .unwrap();
    let (mut c, _) = Control::load(dir.join("control"), dir.join("state.json"));
    ports(&mut c, &[port("nano", true)]);
    let on = r#"{"v":1,"cmd":"control.enable","device":"nano","on":true}"#;
    req(&mut c, on).unwrap();
    let to = r#"{"v":1,"cmd":"control.assign","device":"nano","mapping":"Mackie Control"}"#;
    req(&mut c, to).unwrap();
    let mut e = engine();
    act(&mut c, &mut e, "nano", &note(120, 127));
    assert!(e.dbo());
    c.request(ipc::ControlRequest::MappingDelete {
        name: "Mackie Control".into(),
    })
    .unwrap();
    settle(&mut c, &mut e);
    assert!(!e.dbo(), "a deleted user copy");
}

#[test]
fn ctl_16_a_blackout_from_the_easy_page_is_held_by_a_client() {
    let mut c = grip("gone-easy");
    let (mut e, mut h) = (engine(), History::default());
    let easy = json!([{"name":"Zaal","tiles":[{"kind":"blackout"}]}]);
    e.set_easy(serde_json::from_value(easy).unwrap()).unwrap();
    act(&mut c, &mut e, "nano", &note(61, 127));
    assert!(e.dbo());
    // Off and on again from the phone.
    for on in [false, true] {
        let tap = r#"{"v":1,"cmd":"easy.tap","section":0,"tile":0}"#;
        let cmd = ipc::parse_command(tap).unwrap();
        crate::run_client(&mut c, &mut e, &mut h, cmd, 0.0).unwrap();
        assert_eq!(e.dbo(), on);
    }
    pull(&mut c);
    settle(&mut c, &mut e);
    assert!(e.dbo(), "the phone's blackout stays");
}
