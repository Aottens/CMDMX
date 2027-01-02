//! FX layers (P2-07, ADR-012): `specs/modules/effects.md` FX-62..68 and `showfile.md` SHW-38.
//! The frame-level run is `tests/scenarios/FX-65-*.json`; FX-65 (LAY-02) reads a cue's state with
//! `Engine::cue_effects`; FX-67's byte check of every older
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
    ColourShape, EffectApply, EffectSet, Entry, EntryId, Mode, Path, Shape, Stack, Wave,
};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Record, RecordMode, Timing, Window};
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackRecord, Priority, ShapeBehaviour};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::scenario::{build_engine, Scenario};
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
        ignore_masters: false,
        frozen_cells: Default::default(),
        place: None,
        uuid: None,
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
    assert_eq!(SCHEMA_VERSION, 36);
    let mut e = rig();
    layered_cue(&mut e);
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(36));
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
    assert_eq!(migrations.len(), 15, "{migrations:?}");
    assert!(migrations[0].starts_with("21 -> 22"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    let cue = &loaded.playback(1).unwrap().cues[0];
    assert!(cue.effects.iter().all(|x| x.stack == Stack::Replace));
    assert_eq!(cue.effects.len(), 2);
}

// ---------- FX-65: layers in cues, palettes and on a Go ----------

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

fn cue_stacks(e: &Engine, pb: u32, at: usize) -> Vec<(Shape, Stack)> {
    let cue = &e.playback(pb).unwrap().cues[at];
    cue.effects.iter().map(|x| (x.shape, x.stack)).collect()
}

const CIRCLE: Shape = Shape::Path(Path::Circle);
const LINE_TILT: Shape = Shape::Path(Path::LineTilt);
const EIGHT: Shape = Shape::Path(Path::Eight);

#[test]
fn fx_65_recording_and_a_palette_keep_every_entry_with_its_stack() {
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    assert_eq!(
        cue_stacks(&e, pb, 0),
        [(CIRCLE, Stack::Replace), (LINE_TILT, Stack::Add)]
    );
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    let palette = e.palettes().find(|p| p.id == pid).unwrap();
    let stored: Vec<(Shape, Stack)> = palette.effects.iter().map(|x| (x.shape, x.stack)).collect();
    assert_eq!(stored, [(CIRCLE, Stack::Replace), (LINE_TILT, Stack::Add)]);
    let number = palette.number;
    clear(&mut e);
    // Applying the palette makes its entries with their stacks, in order: both act on 311.
    select(&mut e, &[311]);
    e.apply_palette(number, Timing::default()).unwrap();
    let made: Vec<(Shape, Stack, Vec<Item>)> = (e.effects().iter())
        .map(|x| (x.shape, x.stack, x.members.clone()))
        .collect();
    assert_eq!(
        made,
        [
            (CIRCLE, Stack::Replace, items(&[311])),
            (LINE_TILT, Stack::Add, items(&[311])),
        ]
    );
}

#[test]
fn fx_65_merge_replaces_a_cues_entries_on_a_member_as_one_set() {
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    let merge = PlaybackRecord {
        mode: Some(RecordMode::Merge),
        ..PlaybackRecord::at(1, 1)
    };
    // An Eight merged in takes the place of both layers on 311.
    select(&mut e, &[311]);
    e.effect_apply(&look("Eight")).unwrap();
    e.record_playback(&merge).unwrap();
    assert_eq!(cue_stacks(&e, pb, 0), [(EIGHT, Stack::Replace)]);
    clear(&mut e);
    // And two layers merged in take the place of the Eight, as one set.
    circle_and_wave(&mut e, 0.3, Stack::Add);
    e.record_playback(&merge).unwrap();
    assert_eq!(
        cue_stacks(&e, pb, 0),
        [(CIRCLE, Stack::Replace), (LINE_TILT, Stack::Add)]
    );
}

#[test]
fn fx_65_including_a_cue_keeps_its_layers() {
    let mut e = rig();
    circle_and_wave(&mut e, 0.3, Stack::Add);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    e.include_playback(pb, Some(q(1.0)), None).unwrap();
    let made: Vec<(Shape, Stack, Vec<Item>)> = (e.effects().iter())
        .map(|x| (x.shape, x.stack, x.members.clone()))
        .collect();
    assert_eq!(
        made,
        [
            (CIRCLE, Stack::Replace, items(&[311])),
            (LINE_TILT, Stack::Add, items(&[311])),
        ]
    );
}

/// A tracking list on 1.1 with spot 311 at Pan 0.5, Tilt 0.3 in Q1. Each cue's entries come from
/// `cues` (one closure per cue, run on an empty programmer with 311 selected); Q2 on fades in 1 s.
fn layered_list(e: &mut Engine, cues: &[&dyn Fn(&mut Engine)]) -> u32 {
    let mut pb = 0;
    for (i, make) in cues.iter().enumerate() {
        if i == 0 {
            e.set_programmer_value(311, "Pan", 0.5).unwrap();
            e.set_programmer_value(311, "Tilt", 0.3).unwrap();
        }
        select(e, &[311]);
        make(e);
        let record = PlaybackRecord {
            cue: Some(q(i as f64 + 1.0)),
            ..PlaybackRecord::at(1, 1)
        };
        pb = e.record_playback(&record).unwrap();
        clear(e);
    }
    let mut p = e.playback(pb).unwrap().clone();
    for c in p.cues.iter_mut().skip(1) {
        c.fade_in = 1.0;
        c.fade_out = Some(1.0);
    }
    e.add_playback(p);
    assert!(e.playback(pb).unwrap().is_cue_list());
    pb
}

/// `name` at 60 BPM with `size`, stacked `stack`.
fn layer(e: &mut Engine, name: &str, size: f32, bpm: f32, stack: Stack) {
    e.effect_apply_stacked(&look(name), stack).unwrap();
    e.effect_set(EffectSet::Size(size)).unwrap();
    e.effect_set(EffectSet::Bpm(bpm)).unwrap();
}

/// Fader up (Q1 at 0), run to `go` and Go.
fn up_and_go(e: &mut Engine, pb: u32, go: f64) {
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.cuelist(Some(pb), ListAction::Go, 0.0).unwrap();
    e.tick(0.0);
    tick_to(e, 0.0, go);
    e.cuelist(Some(pb), ListAction::Go, go).unwrap();
    e.tick(go);
}

#[test]
fn fx_65_a_later_cues_add_layer_runs_on_a_tracked_effect() {
    let mut e = rig();
    let pb = layered_list(
        &mut e,
        &[
            &|e: &mut Engine| layer(e, "Circle", 0.2, 60.0, Stack::Replace),
            &|e: &mut Engine| layer(e, "Tilt wave", 0.1, 60.0, Stack::Add),
        ],
    );
    let state: Vec<(Shape, Stack, CueNumber)> = (e.cue_effects(pb, q(2.0)).unwrap().iter())
        .map(|x| (x.entry.shape, x.entry.stack, x.from))
        .collect();
    assert_eq!(
        state,
        [
            (CIRCLE, Stack::Replace, q(1.0)),
            (LINE_TILT, Stack::Add, q(2.0))
        ],
        "the tracked circle below Q2's own wave"
    );
    up_and_go(&mut e, pb, 2.0);
    tick_to(&mut e, 2.0, 3.25); // the wave faded in; circle θ 3.25, wave θ 1.25
    assert_dmx(&e, 49, 153); // the tracked circle's Pan: 0.5 + 0.1
    assert_dmx(&e, 50, 102); // 0.3 + 0 + 0.1
}

#[test]
fn fx_65_a_later_cues_replace_entry_hides_the_tracked_ones() {
    let mut e = rig();
    let pb = layered_list(
        &mut e,
        &[
            &|e: &mut Engine| layer(e, "Circle", 0.2, 60.0, Stack::Replace),
            &|e: &mut Engine| layer(e, "Tilt wave", 0.1, 60.0, Stack::Add),
            &|e: &mut Engine| layer(e, "Eight", 0.2, 60.0, Stack::Replace),
        ],
    );
    let state: Vec<(Shape, Stack)> = (e.cue_effects(pb, q(3.0)).unwrap().iter())
        .map(|x| (x.entry.shape, x.entry.stack))
        .collect();
    assert_eq!(state, [(EIGHT, Stack::Replace)]);
}

#[test]
fn fx_65_on_a_go_layers_pair_by_shape_in_list_order() {
    // Both cues hold the same two circles: A (size 0.2, 60 BPM) with B added on it (size 0.1,
    // 30 BPM). Paired in list order, both clocks run on as if there were no Go.
    let two_circles = |e: &mut Engine| {
        layer(e, "Circle", 0.2, 60.0, Stack::Replace);
        layer(e, "Circle", 0.1, 30.0, Stack::Add);
    };
    let mut e = rig();
    let pb = layered_list(&mut e, &[&two_circles, &two_circles]);
    up_and_go(&mut e, pb, 2.25);
    tick_to(&mut e, 2.25, 3.5);
    // θA 3.5: (0, −½) · 0.2 · 2; θB 1.75: (−½, 0) · 0.1.
    assert_dmx(&e, 49, 115); // 0.5 + 0 − 0.05
    assert_dmx(&e, 50, 26); // 0.3 − 0.2 + 0
}

#[test]
fn fx_65_cue_81_chase_steps_pair_layers_the_same_way() {
    // Two steps of 1 s, no crossfade, each a Circle with a Tilt wave added at 45 BPM: paired, the
    // clocks run on over the step change (θ = 0.75 t); started again they would show θ 0.375.
    let entries = r#"[
        { "shape": { "Path": "Circle" }, "attributes": ["Pan", "Tilt"], "members": ["301"],
          "params": { "size": 0.2, "bpm": 45.0, "mode": "Relative" } },
        { "shape": { "Path": "LineTilt" }, "attributes": ["Pan", "Tilt"], "members": ["301"],
          "params": { "size": 0.1, "bpm": 45.0, "mode": "Relative" }, "stack": "Add" } ]"#;
    let step = format!(
        r#"{{ "values": {{ "301": {{ "Pan": 0.5, "Tilt": 0.3 }} }}, "effects": {entries} }}"#
    );
    let json = format!(
        r#"{{ "spec": "CUE-81",
  "profiles": {{ "spot": {{ "attributes": [
    {{ "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 }},
    {{ "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 2 }} ] }} }},
  "patch": [ {{ "id": 301, "profile": "spot", "universe": 1, "address": 1 }} ],
  "playbacks": [ {{ "id": 1, "kind": "Chase", "cues": [ {step}, {step} ],
    "chase": {{ "bpm": 60, "crossfade": 0.0, "direction": "Forward", "loop": "Loop", "speed_source": "Free" }} }} ],
  "actions": [], "expect": [] }}"#
    );
    let scenario: Scenario = serde_json::from_str(&json).unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick_to(&mut e, -TICK, 1.5);
    // θ 1.125: circle (0.354, 0.354) · 0.2, wave 0.354 · 0.1 → Pan 0.571, Tilt 0.3 + 0.071 + 0.035.
    assert_dmx(&e, 1, 146);
    assert_dmx(&e, 2, 103);
}

// ---------- FX-63: dimmer shapes of several playbacks ----------

/// A wave on the dimmer of par 201 (DMX 21): absolute (FX-05 on Htp), size 1, 60 BPM.
fn dimmer_wave(e: &mut Engine, w: Wave) {
    select(e, &[201]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(w),
        attribute: None,
    })
    .unwrap();
    e.effect_set(EffectSet::Size(1.0)).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
}

/// 1.1 ramps par 201 up (θ), 1.2 ramps it down (1 − θ), 1.2 with `priority`; both up at 0.
fn two_dimmer_shapes(priority: Priority) -> Engine {
    let mut e = rig();
    dimmer_wave(&mut e, Wave::RampUp);
    let up = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    dimmer_wave(&mut e, Wave::RampDown);
    let down = e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
    clear(&mut e);
    let mut p = e.playback(down).unwrap().clone();
    p.priority = priority;
    e.add_playback(p);
    e.set_fader(up, 1.0, 0.0).unwrap();
    e.set_fader(down, 1.0, 0.0).unwrap();
    e
}

#[test]
fn fx_63_dimmer_shapes_of_two_playbacks_merge_as_intensities() {
    let mut e = two_dimmer_shapes(Priority::Normal);
    tick_to(&mut e, -TICK, 0.25);
    assert_dmx(&e, 21, 191); // max(0.25, 0.75)
    tick_to(&mut e, 0.25, 0.75);
    assert_dmx(&e, 21, 191); // max(0.75, 0.25): the earlier playback's shape acts too
}

#[test]
fn fx_63_a_higher_priority_shape_owns_the_intensity() {
    let mut e = two_dimmer_shapes(Priority::High);
    tick_to(&mut e, -TICK, 0.75);
    assert_dmx(&e, 21, 64); // 1.2's 0.25, though 1.1's shape is higher
}

#[test]
fn fx_63_a_programmer_layer_adds_on_the_merged_intensity() {
    let mut e = two_dimmer_shapes(Priority::Normal);
    // A relative Square added in the programmer: +0.1 for the first half of a cycle, −0.1 after.
    select(&mut e, &[201]);
    let square = EffectApply::Shape {
        shape: Shape::Wave(Wave::Square),
        attribute: None,
    };
    e.effect_apply_stacked(&square, Stack::Add).unwrap();
    for set in [
        EffectSet::Mode(Mode::Relative),
        EffectSet::Size(0.2),
        EffectSet::Bpm(60.0),
    ] {
        e.effect_set(set).unwrap();
    }
    tick_to(&mut e, -TICK, 0.75);
    assert_dmx(&e, 21, 166); // max(0.75, 0.25) − 0.1
}

#[test]
fn fx_63_an_absolute_add_shape_takes_the_place_of_the_level() {
    // FIX-20: a playback's only dimmer shape, an absolute RampUp recorded as Add, still takes the
    // place of the playback's level (FX-63 does not stack absolute Htp entries).
    for stack in [Stack::Replace, Stack::Add] {
        let mut e = rig();
        select(&mut e, &[201]);
        let ramp = EffectApply::Shape {
            shape: Shape::Wave(Wave::RampUp),
            attribute: None,
        };
        e.effect_apply_stacked(&ramp, stack).unwrap();
        e.effect_set(EffectSet::Size(1.0)).unwrap();
        e.effect_set(EffectSet::Bpm(60.0)).unwrap();
        let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        clear(&mut e);
        e.set_fader(pb, 1.0, 0.0).unwrap();
        tick_to(&mut e, -TICK, 0.5);
        assert_dmx(&e, 21, 128);
        tick_to(&mut e, 0.5, 0.75);
        assert_dmx(&e, 21, 191);
    }
}

// ---------- FX-66: shape behaviour Overlay or LTP ----------

/// A tracking list on 1.1: Q1 holds spot 311 at Pan 0.5, Tilt 0.3 with a Circle (60 BPM, size
/// 0.2), Q2 its own Circle (it pairs, the clock runs on). Up and Go at 0, `behaviour` set; the
/// programmer sets Pan 0.2 at 1.0.
fn list_and_a_programmer_pan(behaviour: ShapeBehaviour) -> (Engine, u32) {
    let mut e = rig();
    let circle = |e: &mut Engine| layer(e, "Circle", 0.2, 60.0, Stack::Replace);
    let pb = layered_list(&mut e, &[&circle, &circle]);
    let mut p = e.playback(pb).unwrap().clone();
    p.shape_behaviour = behaviour;
    e.add_playback(p);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.cuelist(Some(pb), ListAction::Go, 0.0).unwrap();
    tick_to(&mut e, -TICK, 1.0);
    e.set_programmer_value(311, "Pan", 0.2).unwrap();
    tick_to(&mut e, 1.0, 1.25);
    (e, pb)
}

#[test]
fn fx_66_overlay_keeps_the_shape_on_a_later_base() {
    let (e, _) = list_and_a_programmer_pan(ShapeBehaviour::Overlay);
    assert_eq!(ShapeBehaviour::default(), ShapeBehaviour::Overlay);
    assert_dmx(&e, 49, 77); // 0.2 + 0.1
}

#[test]
fn fx_66_ltp_stops_the_shape_until_the_next_cue() {
    let (mut e, pb) = list_and_a_programmer_pan(ShapeBehaviour::Ltp);
    assert_dmx(&e, 49, 51); // the programmer's Pan, no circle on it
    tick_to(&mut e, 1.25, 1.5);
    assert_dmx(&e, 50, 26); // Tilt still circles: 0.3 − 0.2
    e.cuelist(Some(pb), ListAction::Go, 2.0).unwrap();
    tick_to(&mut e, 1.5, 2.25);
    assert_dmx(&e, 49, 77); // Q2's circle runs around the programmer's Pan: 0.2 + 0.1
}

#[test]
fn shw_38_shape_behaviour_saves_and_an_older_show_plays_overlay() {
    let (e, pb) = list_and_a_programmer_pan(ShapeBehaviour::Ltp);
    let v = as_json(&e);
    let saved = &v["playbacks"]["playbacks"][0];
    assert_eq!(saved["id"], json!(pb));
    assert_eq!(saved["shape_behaviour"], json!("Ltp"));
    let mut old = v.clone();
    old["schema_version"] = json!(21);
    old["playbacks"]["playbacks"][0]
        .as_object_mut()
        .unwrap()
        .remove("shape_behaviour");
    let (show, _) = Show::from_json(&old.to_string()).unwrap();
    let (loaded, _) = Engine::from_show(&show);
    assert_eq!(
        loaded.playback(pb).unwrap().shape_behaviour,
        ShapeBehaviour::Overlay
    );
}

#[test]
fn fx_66_ltp_leaves_htp_attributes_alone() {
    // A relative dimmer wave (±0.2) on a playback on Ltp: a later programmer Dimmer is a new
    // base for it, it does not stop it (Htp follows FX-63 either way).
    let mut e = rig();
    select(&mut e, &[201]);
    e.set_programmer_value(201, "Dimmer", 0.5).unwrap();
    dimmer_wave(&mut e, Wave::Sine);
    e.effect_set(EffectSet::Mode(Mode::Relative)).unwrap();
    e.effect_set(EffectSet::Size(0.4)).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    let mut p = e.playback(pb).unwrap().clone();
    p.shape_behaviour = ShapeBehaviour::Ltp;
    e.add_playback(p);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    tick_to(&mut e, -TICK, 0.5);
    e.set_programmer_value(201, "Dimmer", 0.5).unwrap();
    tick_to(&mut e, 0.5, 1.0);
    assert_dmx(&e, 21, 77); // 0.5 + 0.4 · (sine 0 − ½)
}

// ---------- FX-65: a leaving Replace on a non-tracking Go ----------

#[test]
fn fx_65_a_leaving_replace_crossfades_into_the_layer_below() {
    // FIX-21: 1.1 runs a Tilt wave (Replace, size 0.2, 60 BPM) on spot 311. Above it a
    // non-tracking list on 1.2: Q1 a Circle (Replace), Q2 only a Fan sweep added on Pan. On the
    // timed Go (1 s) the circle crossfades out into the wave below; the wave never snaps in.
    let mut e = rig();
    let base = |e: &mut Engine| {
        e.set_programmer_value(311, "Pan", 0.5).unwrap();
        e.set_programmer_value(311, "Tilt", 0.3).unwrap();
        select(e, &[311]);
    };
    base(&mut e);
    layer(&mut e, "Tilt wave", 0.2, 60.0, Stack::Replace);
    let wave = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    for (n, make) in [
        &(|e: &mut Engine| layer(e, "Circle", 0.2, 60.0, Stack::Replace)) as &dyn Fn(&mut Engine),
        &|e: &mut Engine| layer(e, "Fan sweep", 0.1, 60.0, Stack::Add),
    ]
    .iter()
    .enumerate()
    {
        base(&mut e);
        make(&mut e);
        let record = PlaybackRecord {
            cue: Some(q(n as f64 + 1.0)),
            ..PlaybackRecord::at(1, 2)
        };
        e.record_playback(&record).unwrap();
        clear(&mut e);
    }
    let mut p = e.playback(2).unwrap().clone();
    for c in p.cues.iter_mut().skip(1) {
        c.fade_in = 1.0;
        c.fade_out = Some(1.0);
    }
    p.list.tracking = false;
    e.add_playback(p);
    assert!(e.playback(2).unwrap().is_cue_list());
    e.set_fader(wave, 1.0, 0.0).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.cuelist(Some(2), ListAction::Go, 0.0).unwrap();
    tick_to(&mut e, -TICK, 2.25);
    e.cuelist(Some(2), ListAction::Go, 2.25).unwrap();
    // Paths move Tilt at most 2π · 0.2 a second: 8 DMX steps a tick; the snap was 51.
    let (mut t, mut last) = (2.25, dmx(&e, 50));
    while t < 4.0 {
        t += TICK;
        e.tick(t);
        let now = dmx(&e, 50);
        assert!(
            now.abs_diff(last) <= 12,
            "Tilt jumps {last} → {now} at t {t:.3}"
        );
        last = now;
    }
    tick_to(&mut e, 4.0, 4.25);
    assert_dmx(&e, 50, 128); // the wave alone after the fade: 0.3 + 0.2
}
