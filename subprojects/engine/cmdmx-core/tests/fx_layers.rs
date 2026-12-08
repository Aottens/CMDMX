//! FX layers (P2-07, ADR-012): `specs/modules/effects.md` FX-62..68 and `showfile.md` SHW-38.
//! The frame-level run is `tests/scenarios/FX-65-*.json`; FX-67's byte check of every older
//! scenario is `tests/fx_67_golden.rs`, its allocation check `tests/fx_layers_alloc.rs`.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `Stack::{Replace, Add}` (serde `"Replace"`, `"Add"`; `Default` is `Replace`) and
//!   `Entry.stack: Stack` (serde default `Replace`, so an older show loads replacing).
//! - `Engine::effect_apply_stacked(&EffectApply, Stack) -> Result<EntryId>`: as `effect_apply`
//!   (which is `effect_apply_stacked(.., Stack::Replace)`); with `Add` the targets stay in the
//!   programmer's other entries (FX-64).
//! - `EffectSet::Stack(Stack)` (`{"stack": "Add"}`, name "stack") switches the current entry.
//! - `Engine::effect_remove(EntryId) -> Result<()>` removes one programmer entry; an unknown id
//!   is refused and changes nothing.
//! - The merge (FX-62): per member and attribute, from the top source down, `Add` entries are taken
//!   to the first `Replace` entry (taken too); the value is built bottom up and clamped once.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{
    ColourShape, EffectApply, EffectSet, Entry, EntryId, Mode, Shape, Stack, Wave,
};
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::undo::History;
use common::{church, dmx, select};
use serde_json::json;

const TICK: f64 = 0.025;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

const SPOT: &str = r#"{ "manufacturer": "T", "model": "Spot", "source": "channel-list", "modes": [ {
  "name": "2ch", "footprint": 2, "pan_degrees": 540, "tilt_degrees": 270,
  "attributes": [
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
    { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 2 } ] } ] }"#;

fn patch(e: &mut Engine, id: FixtureId, profile: &str, address: u16) {
    e.patch(Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        frozen_cells: Default::default(),
        place: None,
        id,
        number: 0,
        name: String::new(),
        handle: None,
        profile: profile.into(),
        mode: None,
        universe: 1,
        address,
    })
    .unwrap();
}

/// The church rig (washes 101–104 at 1, 6, 11, 16; one-channel pars 201–208 at 21–28) plus RGB
/// pars 251 @41, 252 @45 and a spot 311 @49 (Pan 49, Tilt 50; 540°/270°, so a path's y counts
/// twice on Tilt, FX-02).
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    patch(&mut e, 251, "rgb", 41);
    patch(&mut e, 252, "rgb", 45);
    patch(&mut e, 311, "spot", 49);
    e
}

fn look(name: &str) -> EffectApply {
    EffectApply::Look(name.into())
}

fn entry(e: &Engine, id: EntryId) -> &Entry {
    e.effects().iter().find(|x| x.id == id).unwrap()
}

fn items(ids: &[FixtureId]) -> Vec<Item> {
    ids.iter().map(|&id| Item::fixture(id)).collect()
}

/// Empty the programmer: values, selection and effects.
fn clear(e: &mut Engine) {
    e.clear();
    e.clear();
    assert!(e.effects().is_empty(), "the programmer still holds effects");
}

/// Tick from `from` (exclusive) to `to` (inclusive) in TICK steps, ending exactly on `to`.
fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

/// DMX at `address` within ±1 of `expected` (float rounding at x.5).
fn assert_dmx(e: &Engine, address: u16, expected: u8) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "address {address}: expected {expected}, got {got}"
    );
}

fn meta() -> Meta {
    Meta {
        name: "Layers".into(),
        created: "2026-12-08T09:00:00Z".into(),
        modified: "2026-12-08T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

/// Spot 311 at Pan 0.5, Tilt `tilt` in the programmer, a Circle at 60 BPM (size 0.2: Pan ± 0.1,
/// Tilt ± 0.2), and on top a Tilt wave at 60 BPM, size 0.1 (Tilt ± 0.1) stacked `stack`.
/// θ = t for both. Returns (circle, wave).
fn circle_and_wave(e: &mut Engine, tilt: f32, stack: Stack) -> (EntryId, EntryId) {
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.set_programmer_value(311, "Tilt", tilt).unwrap();
    select(e, &[311]);
    let circle = e.effect_apply(&look("Circle")).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    let wave = e.effect_apply_stacked(&look("Tilt wave"), stack).unwrap();
    e.effect_set(EffectSet::Size(0.1)).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    (circle, wave)
}

// ---------- FX-62: the stack ----------

#[test]
fn fx_62_a_tilt_wave_added_on_a_circle_adds_on_tilt_only() {
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    e.tick(0.0); // circle (0, ½), wave 0
    assert_dmx(&e, 49, 128);
    assert_dmx(&e, 50, 128); // 0.3 + 0.2 + 0
    tick_to(&mut e, 0.0, 0.25); // circle (½, 0), wave ½
    assert_dmx(&e, 49, 153); // Pan follows the circle only: 0.5 + 0.1
    assert_dmx(&e, 50, 102); // 0.3 + 0 + 0.1
}

#[test]
fn fx_62_with_every_entry_on_replace_only_the_top_acts() {
    let mut e = rig();
    let (circle, wave) = circle_and_wave(&mut e, 0.3, Stack::Replace);
    // A plain apply swaps (FX-14): the wave took 311 out of the circle.
    assert!(e.effects().iter().all(|x| x.id != circle));
    assert_eq!(entry(&e, wave).stack, Stack::Replace);
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 49, 128);
    assert_dmx(&e, 50, 102);
}

#[test]
fn fx_62_the_value_is_clamped_once() {
    let mut e = rig();
    e.set_programmer_value(201, "Dimmer", 0.9).unwrap();
    select(&mut e, &[201]);
    let wave = |shape| EffectApply::Shape {
        shape: Shape::Wave(shape),
        attribute: Some("Dimmer".into()),
    };
    // A relative Square, high for the first half of a cycle: +0.5.
    e.effect_apply(&wave(Wave::Square)).unwrap();
    for set in [
        EffectSet::Mode(Mode::Relative),
        EffectSet::Size(1.0),
        EffectSet::Width(0.5),
        EffectSet::Bpm(60.0),
    ] {
        e.effect_set(set).unwrap();
    }
    // A relative RampUp added on it: θ − 0.5.
    e.effect_apply_stacked(&wave(Wave::RampUp), Stack::Add)
        .unwrap();
    for set in [
        EffectSet::Mode(Mode::Relative),
        EffectSet::Size(1.0),
        EffectSet::Bpm(60.0),
    ] {
        e.effect_set(set).unwrap();
    }
    e.tick(0.0);
    assert_dmx(&e, 21, 230); // 0.9 + 0.5 − 0.5
    tick_to(&mut e, 0.0, 0.2);
    // 0.9 + 0.5 − 0.3 = 1.1 → 1.0; clamping the Square first would give 1.0 − 0.3 = 0.7.
    assert_dmx(&e, 21, 255);
}

#[test]
fn fx_62_an_absolute_layer_on_top_gives_its_own_value() {
    let mut e = rig();
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.set_programmer_value(311, "Tilt", 0.1).unwrap();
    select(&mut e, &[311]);
    e.effect_apply(&look("Circle")).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    let sine = EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: Some("Tilt".into()),
    };
    e.effect_apply_stacked(&sine, Stack::Add).unwrap();
    for set in [
        EffectSet::Mode(Mode::Absolute),
        EffectSet::Size(0.5),
        EffectSet::Bpm(60.0),
    ] {
        e.effect_set(set).unwrap();
    }
    e.tick(0.0); // the circle would give Tilt 0.3; the sine gives 1 − 0.5 · (1 − 0)
    assert_dmx(&e, 49, 128);
    assert_dmx(&e, 50, 128);
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 49, 153); // Pan: the circle
    assert_dmx(&e, 50, 191); // 1 − 0.5 · (1 − ½)
}

#[test]
fn fx_62_a_hue_shift_added_on_a_rainbow_turns_its_hue() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    select(&mut e, &[251]);
    e.effect_apply(&look("Rainbow")).unwrap(); // absolute, size 1: hue 0 (red) at θ 0
    let shift = EffectApply::Shape {
        shape: Shape::Colour(ColourShape::HueShift),
        attribute: None,
    };
    e.effect_apply_stacked(&shift, Stack::Add).unwrap();
    e.effect_set(EffectSet::Size(1.0)).unwrap();
    e.tick(0.0); // turn = 1 · (sine 0 − ½) = −½: red → cyan
    assert_eq!([dmx(&e, 42), dmx(&e, 43), dmx(&e, 44)], [0, 255, 255]);
}

/// Spot 311 at Pan 0.5, Tilt 0.3 with a Circle (60 BPM) recorded on 1.1; the programmer empty.
fn circle_on_a_playback(e: &mut Engine) -> u32 {
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.set_programmer_value(311, "Tilt", 0.3).unwrap();
    select(e, &[311]);
    e.effect_apply(&look("Circle")).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(e);
    pb
}

#[test]
fn fx_62_a_programmer_layer_on_a_playback_circle() {
    // The spec's example: a cue runs a Circle, the programmer adds a Tilt wave.
    for (stack, pan, tilt_0) in [(Stack::Add, 153, 128), (Stack::Replace, 128, 77)] {
        let mut e = rig();
        let pb = circle_on_a_playback(&mut e);
        e.set_fader(pb, 1.0, 0.0).unwrap();
        select(&mut e, &[311]);
        e.effect_apply_stacked(&look("Tilt wave"), stack).unwrap();
        e.effect_set(EffectSet::Size(0.1)).unwrap();
        e.effect_set(EffectSet::Bpm(60.0)).unwrap();
        e.tick(0.0);
        assert_dmx(&e, 50, tilt_0); // Add: 0.3 + 0.2 + 0; Replace: the wave alone, 0.3 + 0
        tick_to(&mut e, 0.0, 0.25);
        assert_dmx(&e, 49, pan); // Add: the circle's Pan; Replace: the wave's (none)
        assert_dmx(&e, 50, 102); // 0.3 + (0) + 0.1
    }
}

#[test]
fn fx_62_between_playbacks_the_later_activated_is_on_top() {
    // 1.1 runs a Circle (Replace), 1.2 a Tilt wave recorded as Add.
    let setup = || {
        let mut e = rig();
        let circle = circle_on_a_playback(&mut e);
        select(&mut e, &[311]);
        e.effect_apply_stacked(&look("Tilt wave"), Stack::Add)
            .unwrap();
        e.effect_set(EffectSet::Size(0.1)).unwrap();
        e.effect_set(EffectSet::Bpm(60.0)).unwrap();
        let wave = e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
        clear(&mut e);
        (e, circle, wave)
    };
    // The wave last: it adds on the circle.
    let (mut e, circle, wave) = setup();
    e.set_fader(circle, 1.0, 0.0).unwrap();
    e.set_fader(wave, 1.0, 0.0).unwrap();
    tick_to(&mut e, -TICK, 0.25);
    assert_dmx(&e, 49, 153);
    assert_dmx(&e, 50, 102); // 0.3 + 0 + 0.1
                             // The circle last: its Replace entry ends the stack, the wave below takes no part.
    let (mut e, circle, wave) = setup();
    e.set_fader(wave, 1.0, 0.0).unwrap();
    e.set_fader(circle, 1.0, 0.0).unwrap();
    tick_to(&mut e, -TICK, 0.25);
    assert_dmx(&e, 49, 153);
    assert_dmx(&e, 50, 77); // 0.3 + 0
}

// ---------- FX-64: layers in the programmer ----------

#[test]
fn fx_64_an_added_layer_leaves_the_other_entries() {
    let mut e = rig();
    let (circle, wave) = circle_and_wave(&mut e, 0.3, Stack::Add);
    assert_eq!(e.effects().len(), 2);
    assert_eq!(entry(&e, circle).members, items(&[311]));
    assert_eq!(entry(&e, circle).stack, Stack::Replace);
    assert_eq!(entry(&e, wave).members, items(&[311]));
    assert_eq!(entry(&e, wave).stack, Stack::Add);
    assert_eq!(e.current_effect(), Some(wave));
    // A plain apply still swaps them out (FX-14).
    let eight = e.effect_apply(&look("Eight")).unwrap();
    let ids: Vec<EntryId> = e.effects().iter().map(|x| x.id).collect();
    assert_eq!(ids, [eight]);
}

#[test]
fn fx_64_set_stack_switches_the_current_entry() {
    assert_eq!(EffectSet::Stack(Stack::Add).name(), "stack");
    let mut e = rig();
    let (circle, wave) = circle_and_wave(&mut e, 0.3, Stack::Add);
    e.effect_set(EffectSet::Stack(Stack::Replace)).unwrap();
    assert_eq!(entry(&e, wave).stack, Stack::Replace);
    assert_eq!(
        entry(&e, circle).members,
        items(&[311]),
        "nothing swapped out"
    );
    tick_to(&mut e, -TICK, 0.25);
    assert_dmx(&e, 49, 128); // the wave on top hides the circle
    e.effect_set(EffectSet::Stack(Stack::Add)).unwrap();
    e.tick(0.25 + TICK);
    assert!(dmx(&e, 49) > 150, "the circle shows again: {}", dmx(&e, 49));
}

#[test]
fn fx_64_remove_takes_one_entry_out_as_an_edit_step() {
    let mut e = rig();
    let (circle, wave) = circle_and_wave(&mut e, 0.3, Stack::Add);
    let mut h = History::default();
    h.edit(&mut e, "Remove effect", None, |e| e.effect_remove(wave))
        .unwrap();
    let ids: Vec<EntryId> = e.effects().iter().map(|x| x.id).collect();
    assert_eq!(ids, [circle]);
    assert_ne!(e.current_effect(), Some(wave));
    assert!(e.effect_remove(wave).is_err(), "no such entry");
    assert_eq!(e.effects().len(), 1);
    h.undo(&mut e).unwrap();
    let ids: Vec<EntryId> = e.effects().iter().map(|x| x.id).collect();
    assert_eq!(ids, [circle, wave], "undo brings it back in its place");
}

#[test]
fn fx_64_stop_and_off_remove_every_entry_on_the_attribute() {
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    e.effect_stop(None).unwrap();
    assert!(e.effects().is_empty());
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    e.off_attribute("Tilt").unwrap();
    assert!(e.effects().is_empty());
}

#[test]
fn fx_64_selecting_the_members_makes_the_top_entry_current() {
    let mut e = rig();
    let (circle, wave) = circle_and_wave(&mut e, 0.3, Stack::Add);
    e.effect_select(circle).unwrap();
    e.clear_selection();
    select(&mut e, &[311]);
    assert_eq!(e.current_effect(), Some(wave));
}

// ---------- SHW-38: schema 22 ----------

fn as_json(e: &Engine) -> serde_json::Value {
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

/// A cue on 1.1 holding the Circle and the added Tilt wave on 311.
fn layered_cue(e: &mut Engine) {
    circle_and_wave(e, 0.3, Stack::Add);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
}

#[test]
fn shw_38_layers_save_as_schema_22_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 22);
    let mut e = rig();
    layered_cue(&mut e);
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(22));
    let effects = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"];
    assert_eq!(effects[0]["stack"], json!("Replace"));
    assert_eq!(effects[1]["stack"], json!("Add"));
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

#[test]
fn shw_38_a_schema_21_show_loads_with_every_entry_replacing() {
    let mut e = rig();
    layered_cue(&mut e);
    let mut v = as_json(&e);
    v["schema_version"] = json!(21);
    for x in v["playbacks"]["playbacks"][0]["cues"][0]["effects"]
        .as_array_mut()
        .unwrap()
    {
        x.as_object_mut().unwrap().remove("stack");
    }
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 1, "{migrations:?}");
    assert!(migrations[0].starts_with("21 -> 22"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    let cue = &loaded.playback(1).unwrap().cues[0];
    assert!(cue.effects.iter().all(|x| x.stack == Stack::Replace));
    assert_eq!(cue.effects.len(), 2);
}
