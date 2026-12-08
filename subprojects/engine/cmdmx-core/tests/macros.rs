//! Lamp macros (XTR-04): `specs/modules/patch.md` PAT-50, `fixture-library.md` LIB-43,
//! `showfile.md` SHW-32 (slot part).
//!
//! API these tests fix:
//! - `cmdmx_core::profile::Macro { LampOn, LampOff, Reset }`, on the wire and in the file `lamp_on`,
//!   `lamp_off`, `reset`; `Macro::label()` gives "Lamp on", "Lamp off", "Reset".
//! - `Slot` gains `r#macro: Option<Macro>` (key `macro`) and `hold: Option<f32>` (seconds), after
//!   `colour`, each left out when `None`.
//! - `cmdmx_core::profile::hold_of(name) -> f32`: the largest number of seconds the name gives,
//!   plus one, else 5.
//! - `Engine::patch_macro(ids, Macro, now) -> Result<(), CoreError>`: unknown ids refuse; fixtures
//!   without the macro are named in one warning (`drain_warnings`), the rest run. The hold counts
//!   from `now`; the tick at `until = now + hold` gives the channel back to the merge.
//! - `Modifier::Macro { kind: Macro, until: Timestamp }` in `explain` while it holds.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::engine::{Engine, Modifier, Settings};
use cmdmx_core::patch::{BehaviourEdit, FixtureId, PatchAdd};
use cmdmx_core::profile::{hold_of, Macro, Profile};
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::CoreError;
use serde_json::{json, Value as Json};

/// Dimmer 1, Control 2: Idle 0–9, Reset 10–19 (7 s), Lamp on 20–29 (4 s), Lamp off 30–39 (6 s).
const DISCHARGE: &str = r#"{ "manufacturer": "T", "model": "Discharge", "source": "channel-list", "modes": [
  { "name": "2ch", "footprint": 2, "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
    { "name": "Control", "group": "S", "kind": "Ltp", "channel": 2, "slots": [
      { "name": "Idle", "from": 0, "to": 9 },
      { "name": "Reset (6 sec)", "from": 10, "to": 19, "macro": "reset", "hold": 7.0 },
      { "name": "Lamp on (3 sec)", "from": 20, "to": 29, "macro": "lamp_on", "hold": 4.0 },
      { "name": "Lamp off (5 sec)", "from": 30, "to": 39, "macro": "lamp_off", "hold": 6.0 } ] } ] } ] }"#;

/// Dimmer 1, Shutter 2, Lamp 3: Lamp off 100–149 (5 s), Lamp on 200–255 (2 s). No reset.
const OTHER: &str = r#"{ "manufacturer": "T", "model": "Other", "source": "channel-list", "modes": [
  { "name": "3ch", "footprint": 3, "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
    { "name": "Shutter", "group": "B", "kind": "Ltp", "channel": 2 },
    { "name": "Lamp", "group": "S", "kind": "Ltp", "channel": 3, "slots": [
      { "name": "Idle", "from": 0, "to": 99 },
      { "name": "Lamp off", "from": 100, "to": 149, "macro": "lamp_off", "hold": 5.0 },
      { "name": "Lamp on", "from": 200, "to": 255, "macro": "lamp_on", "hold": 2.0 } ] } ] } ] }"#;

/// A dimmer: no macros at all.
const PLAIN: &str = r#"{ "manufacturer": "T", "model": "Plain", "source": "channel-list", "modes": [
  { "name": "1ch", "footprint": 1, "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

fn engine() -> Engine {
    let mut e = Engine::new(Settings::default());
    for (key, json) in [("discharge", DISCHARGE), ("other", OTHER), ("plain", PLAIN)] {
        e.add_profile(key, Profile::from_json(json).unwrap())
            .unwrap();
    }
    e
}

fn add(e: &mut Engine, profile: &str, count: u32, number: u32, address: u16) -> Vec<FixtureId> {
    e.patch_add(&PatchAdd {
        profile: profile.into(),
        mode: None,
        count,
        universe: 1,
        address: Some(address),
        number: Some(number),
    })
    .unwrap()
}

/// Discharge 101 at 1, Other 201 at 11.
fn rig() -> (Engine, FixtureId, FixtureId) {
    let mut e = engine();
    let a = add(&mut e, "discharge", 1, 101, 1)[0];
    let b = add(&mut e, "other", 1, 201, 11)[0];
    (e, a, b)
}

fn dmx(e: &Engine, address: u16) -> u8 {
    e.frame(1).and_then(|f| f.channel(address)).unwrap()
}

fn macro_warnings(e: &mut Engine) -> Vec<String> {
    (e.drain_warnings().into_iter())
        .map(|w| w.message)
        .filter(|m| m.starts_with("No "))
        .collect()
}

fn macro_of(e: &Engine, id: FixtureId, attribute: &str) -> Option<(Macro, f64)> {
    let x = e.explain(id).unwrap();
    let row = x.iter().find(|x| x.name == attribute && x.cell.is_none())?;
    row.modifiers.iter().find_map(|m| match m {
        Modifier::Macro { kind, until } => Some((*kind, *until)),
        _ => None,
    })
}

fn meta() -> Meta {
    Meta {
        name: "Macros".into(),
        created: "2026-12-02T09:00:00Z".into(),
        modified: "2026-12-02T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

// ---- LIB-43 ---------------------------------------------------------------------------

#[test]
fn lib_43_hold_is_the_seconds_in_the_name_plus_one_else_5() {
    for (name, hold) in [
        ("Lamp On (3 sec)", 4.0),
        ("RESET (After 6 sec.)", 7.0),
        ("RESET (5sec)", 6.0),
        ("Lamp OFF in 3sec", 4.0),
        ("Reset after 3-5 seconds", 6.0),
        ("Lamp off (stop in DMX value for 10s)", 11.0),
        ("Reset All (Hold 3 Seconds)", 4.0),
        ("Lamp ON (active after 2.5 seconds)", 3.5),
        ("Lamp on", 5.0),
        ("Reset over 200", 5.0),
        ("PWM 582 Hz", 5.0),
    ] {
        assert_eq!(hold_of(name), hold, "{name}");
    }
}

#[test]
fn lib_43_macro_and_hold_round_trip_and_are_left_out_when_absent() {
    let p = Profile::from_json(DISCHARGE).unwrap();
    let slots = &p.modes[0].attributes[1].slots;
    assert_eq!(slots[0].r#macro, None);
    assert_eq!(slots[0].hold, None);
    assert_eq!(slots[2].r#macro, Some(Macro::LampOn));
    assert_eq!(slots[2].hold, Some(4.0));
    let v = serde_json::to_value(&p).unwrap();
    let wire = &v["modes"][0]["attributes"][1]["slots"];
    assert_eq!(wire[0], json!({"name": "Idle", "from": 0, "to": 9}));
    assert_eq!(
        wire[2],
        json!({"name": "Lamp on (3 sec)", "from": 20, "to": 29, "macro": "lamp_on", "hold": 4.0})
    );
    assert_eq!(Profile::from_json(&v.to_string()).unwrap(), p);
    assert_eq!(
        [Macro::LampOn, Macro::LampOff, Macro::Reset].map(Macro::label),
        ["Lamp on", "Lamp off", "Reset"]
    );
    assert!(Profile::from_json(&DISCHARGE.replace("\"reset\"", "\"strike\"")).is_err());
}

// ---- PAT-50 ---------------------------------------------------------------------------

#[test]
fn pat_50_two_profiles_each_output_their_own_slot_for_their_own_hold() {
    let (mut e, a, b) = rig();
    e.set_programmer_value(a, "Control", 0.5).unwrap();
    e.tick(0.0);
    assert_eq!((dmx(&e, 2), dmx(&e, 13)), (128, 0));
    e.patch_macro(&[a, b], Macro::LampOn, 10.0).unwrap();
    e.tick(10.0);
    assert_eq!(dmx(&e, 2), 24, "the middle of 20–29");
    assert_eq!(dmx(&e, 13), 227, "the middle of 200–255");
    assert_eq!(dmx(&e, 1), 0, "the dimmer is not touched");
    e.tick(11.975);
    assert_eq!(dmx(&e, 13), 227, "Other holds 2 s");
    e.tick(12.0);
    assert_eq!(
        dmx(&e, 13),
        0,
        "back to the merge on the tick its hold ends"
    );
    assert_eq!(dmx(&e, 2), 24, "Discharge holds 4 s");
    e.tick(13.975);
    assert_eq!(dmx(&e, 2), 24);
    e.tick(14.0);
    assert_eq!(dmx(&e, 2), 128, "the programmer's value, without a fade");
    assert!(macro_warnings(&mut e).is_empty());
}

#[test]
fn pat_50_fixtures_without_the_macro_are_named_in_one_warning_and_the_rest_run() {
    let (mut e, a, b) = rig();
    let plain = add(&mut e, "plain", 2, 301, 21);
    let mut ids = vec![a, b];
    ids.extend(&plain);
    e.patch_macro(&ids, Macro::Reset, 0.0).unwrap();
    assert_eq!(macro_warnings(&mut e), ["No Reset: 3 fixtures"]);
    e.tick(0.0);
    assert_eq!(dmx(&e, 2), 14, "Discharge runs its reset");
    e.patch_macro(&[a, plain[0]], Macro::LampOff, 1.0).unwrap();
    assert_eq!(macro_warnings(&mut e), ["No Lamp off: fixture 301"]);
    e.patch_macro(&[plain[1]], Macro::LampOn, 1.0).unwrap();
    assert_eq!(macro_warnings(&mut e), ["No Lamp on: fixture 302"]);
    assert!(matches!(
        e.patch_macro(&[a, 9999], Macro::LampOn, 1.0),
        Err(CoreError::UnknownFixture(9999))
    ));
}

#[test]
fn pat_50_a_second_macro_on_a_fixture_replaces_the_first() {
    let (mut e, a, _) = rig();
    e.patch_macro(&[a], Macro::LampOn, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 2), 24);
    e.patch_macro(&[a], Macro::Reset, 1.0).unwrap();
    e.tick(1.0);
    assert_eq!(dmx(&e, 2), 14, "the reset's slot");
    e.tick(4.5);
    assert_eq!(dmx(&e, 2), 14, "the lamp on's end (4 s) does not end it");
    e.tick(7.975);
    assert_eq!(dmx(&e, 2), 14);
    e.tick(8.0);
    assert_eq!(dmx(&e, 2), 0, "1 s + 7 s");
}

#[test]
fn pat_50_the_slot_value_goes_out_raw_past_behaviour_and_freeze() {
    let (mut e, a, _) = rig();
    let invert = BehaviourEdit {
        invert: Some(true),
        ..Default::default()
    };
    e.patch_behaviour(&[a], "Control", &invert).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 2), 255);
    e.patch_freeze(&[a], None, true).unwrap();
    e.patch_macro(&[a], Macro::LampOff, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(
        dmx(&e, 2),
        34,
        "the middle of 30–39, not inverted, not frozen"
    );
    e.tick(6.0);
    assert_eq!(dmx(&e, 2), 255, "back to the frozen, inverted output");
}

#[test]
fn pat_50_explain_lists_the_macro_while_it_holds() {
    let (mut e, a, _) = rig();
    assert_eq!(macro_of(&e, a, "Control"), None);
    e.patch_macro(&[a], Macro::LampOn, 10.0).unwrap();
    e.tick(10.0);
    assert_eq!(macro_of(&e, a, "Control"), Some((Macro::LampOn, 14.0)));
    assert_eq!(macro_of(&e, a, "Dimmer"), None, "only the slot's attribute");
    e.tick(14.0);
    assert_eq!(macro_of(&e, a, "Control"), None);
}

#[test]
fn pat_50_is_not_a_programmer_value_and_not_in_the_show() {
    let (mut e, a, b) = rig();
    e.patch_macro(&[a, b], Macro::LampOn, 0.0).unwrap();
    e.tick(0.0);
    assert!(e.programmer().is_empty(), "nothing to record");
    let (show, _) = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
    let (mut loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    loaded.tick(0.025);
    assert_eq!(dmx(&loaded, 2), 0, "the reopened show runs no macro");
    assert_eq!(macro_of(&loaded, a, "Control"), None);
}

#[test]
fn pat_50_a_parked_fixture_outputs_nothing_and_a_deleted_one_is_dropped() {
    let (mut e, a, b) = rig();
    e.patch_macro(&[a, b], Macro::LampOn, 0.0).unwrap();
    e.patch_park(&[a]).unwrap();
    e.patch_remove(&[b]).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 2), 0, "PAT-29: parked is off the output map");
    assert_eq!(dmx(&e, 13), 0, "a deleted fixture's macro does not write");
}

// ---- SHW-32 (slot part) ---------------------------------------------------------------

#[test]
fn shw_32_an_embedded_profile_keeps_its_macro_slots_in_schema_16() {
    assert_eq!(
        SCHEMA_VERSION, 23,
        "no release shipped 16 yet: the slot keys join it"
    );
    let (e, _, _) = rig();
    let text = e.to_show(meta()).to_json();
    let v: Json = serde_json::from_str(&text).unwrap();
    let slots = &v["profiles"]["discharge"]["modes"][0]["attributes"][1]["slots"];
    assert_eq!(slots[1]["macro"], "reset");
    assert_eq!(slots[1]["hold"], 7.0);
    assert!(slots[0].get("macro").is_none() && slots[0].get("hold").is_none());
    let (show, migrations) = Show::from_json(&text).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    assert_eq!(
        show.profiles["discharge"],
        Profile::from_json(DISCHARGE).unwrap()
    );
}
