//! Step effects (P2-08, ADR-013): `specs/modules/effects.md` FX-69..71, 73, 74 and `showfile.md`
//! SHW-39. Recording steps (FX-72) is `tests/step_recording.rs`; FX-74's allocation check is
//! `tests/step_effects_alloc.rs`; the IPC keys (FX-75) are daemon tests.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `Shape::Steps` (serde `"Steps"`): an entry of this kind holds `steps: Vec<Step>` (serde
//!   default empty, left out while empty) and `recording: bool` (serde default false, left out
//!   while false).
//! - `Step { time: u8 (1..=16, serde default 1), fade: f32 (0..=1, serde default 1.0),
//!   ease: Ease (serde default Linear), values: BTreeMap<String, Stored> }`: per attribute a value
//!   or a palette reference (`{"palette": id, "value": fallback}`, PAL-11).
//! - `Ease::{Linear, Smooth, In, Out}` and `ease(Ease, t: f32) -> f32` (FX-70's formulas).
//! - `MAX_STEPS: usize = 32`.
//! - The engine plays a `Steps` entry wherever it plays an entry (programmer, cues, palettes).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{ease, Ease, EffectApply, EffectSet, Entry, Shape, MAX_STEPS};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Palette, Record, RecordMode, Window};
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackRecord};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use common::{church, dmx, select};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

const SPOT: &str = r#"{ "manufacturer": "T", "model": "Spot", "source": "channel-list", "modes": [ {
  "name": "2ch", "footprint": 2,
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

/// The church rig (pars 201–208 one-channel dimmers at 21–28) plus RGB pars 251 @41 (Dimmer 41,
/// R 42, G 43, B 44) and 252 @45, and spots 311 @49 (Pan 49, Tilt 50) and 312 @51 (Pan 51).
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    patch(&mut e, 251, "rgb", 41);
    patch(&mut e, 252, "rgb", 45);
    patch(&mut e, 311, "spot", 49);
    patch(&mut e, 312, "spot", 51);
    e
}

fn red() -> Json {
    json!({"r": 1.0, "g": 0.0, "b": 0.0})
}
fn green() -> Json {
    json!({"r": 0.0, "g": 1.0, "b": 0.0})
}
fn blue() -> Json {
    json!({"r": 0.0, "g": 0.0, "b": 1.0})
}

/// A `Steps` entry on `attributes` from the steps' JSON, at 60 BPM (one cycle a second), spread 0,
/// size 1, `mode`.
fn steps_entry(attributes: &[&str], steps: Json, mode: &str) -> Entry {
    serde_json::from_value(json!({
        "shape": "Steps",
        "attributes": attributes,
        "params": {"size": 1.0, "bpm": 60.0, "spread": 0.0, "mode": mode},
        "steps": steps,
    }))
    .unwrap()
}

fn palette(id: u32, number: u32, window: Window) -> Palette {
    Palette {
        id,
        number,
        window,
        handle: u16::try_from(number).unwrap(),
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: Vec::new(),
    }
}

/// Effect palette `number` (id 100 + number) holding `entry` alone.
fn effect_palette(e: &mut Engine, number: u32, entry: Entry) {
    let mut p = palette(100 + number, number, Window::Beams);
    p.effects.push(entry);
    e.add_palette(p).unwrap();
}

/// Position palette `number` (id 100 + number): Pan per spot.
fn pan_palette(e: &mut Engine, number: u32, pans: &[(FixtureId, f32)]) {
    let mut p = palette(100 + number, number, Window::Positions);
    for &(f, pan) in pans {
        p.fixtures
            .entry(Item::fixture(f))
            .or_default()
            .insert("Pan".into(), pan.into());
    }
    e.add_palette(p).unwrap();
}

/// Select `ids`, apply effect palette `number` to them, tick 0.
fn run_on(e: &mut Engine, ids: &[FixtureId], number: u32) {
    select(e, ids);
    e.effect_apply(&EffectApply::Palette(number)).unwrap();
    e.tick(0.0);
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

/// DMX at `address` within ±1 of `expected`.
fn assert_dmx(e: &Engine, address: u16, expected: u8, what: &str) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "{what}: address {address} is {got}, expected {expected}"
    );
}

/// The RGB par at `address` (its Dimmer) shows (r, g, b).
fn assert_rgb(e: &Engine, address: u16, (r, g, b): (u8, u8, u8), what: &str) {
    assert_dmx(e, address + 1, r, what);
    assert_dmx(e, address + 2, g, what);
    assert_dmx(e, address + 3, b, what);
}

fn clear(e: &mut Engine) {
    e.clear();
    e.clear();
    assert!(e.effects().is_empty(), "the programmer still holds effects");
}

fn meta() -> Meta {
    Meta {
        name: "Steps".into(),
        created: "2026-12-08T09:00:00Z".into(),
        modified: "2026-12-08T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// Red, green, blue with `time` 1, 1, 2 and no fade: the colour chase of FX-70's example.
fn three_colours() -> Entry {
    steps_entry(
        &["Colour"],
        json!([
            {"time": 1, "fade": 0.0, "values": {"Colour": red()}},
            {"time": 1, "fade": 0.0, "values": {"Colour": green()}},
            {"time": 2, "fade": 0.0, "values": {"Colour": blue()}},
        ]),
        "Absolute",
    )
}

// ---------- FX-69: the step shape ----------

#[test]
fn fx_69_steps_serialise_with_their_defaults() {
    assert_eq!(MAX_STEPS, 32);
    let e: Entry = serde_json::from_value(json!({
        "shape": "Steps",
        "attributes": ["Dimmer"],
        "steps": [{"values": {"Dimmer": 0.0}}, {"values": {"Dimmer": 1.0}}],
    }))
    .unwrap();
    assert_eq!(e.shape, Shape::Steps);
    assert_eq!(e.steps.len(), 2);
    assert_eq!(
        (e.steps[0].time, e.steps[0].fade, e.steps[0].ease),
        (1, 1.0, Ease::Linear)
    );
    assert!(!e.recording);
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["shape"], json!("Steps"));
    assert_eq!(v["steps"][1]["values"]["Dimmer"], json!(1.0));
    assert!(v.get("recording").is_none(), "left out while false");
    // Any other entry saves no steps.
    let circle: Entry =
        serde_json::from_value(json!({"shape": {"Path": "Circle"}, "attributes": ["Pan", "Tilt"]}))
            .unwrap();
    let v = serde_json::to_value(&circle).unwrap();
    assert!(v.get("steps").is_none());
}

#[test]
fn fx_69_an_attribute_a_step_does_not_hold_keeps_the_step_before() {
    let mut e = rig();
    // Step 1 sets the colour and the Dimmer at 40 %; step 2 changes only the colour; step 3 only
    // the Dimmer. Wrapping, step 1's colour is held from step 2 nowhere: it sets its own.
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Colour", "Dimmer"],
            json!([
                {"fade": 0.0, "values": {"Colour": red(), "Dimmer": 0.4}},
                {"fade": 0.0, "values": {"Colour": blue()}},
                {"fade": 0.0, "values": {"Dimmer": 1.0}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[251], 1);
    let entry = &e.effects()[0];
    assert_eq!(entry.shape, Shape::Steps);
    assert_eq!(entry.members, vec![Item::fixture(251)]);
    tick_to(&mut e, 0.0, 0.1);
    assert_dmx(&e, 41, 102, "step 1: Dimmer 40 %");
    assert_rgb(&e, 41, (255, 0, 0), "step 1: red");
    tick_to(&mut e, 0.1, 0.5);
    assert_dmx(&e, 41, 102, "step 2 holds step 1's Dimmer");
    assert_rgb(&e, 41, (0, 0, 255), "step 2: blue");
    tick_to(&mut e, 0.5, 0.8);
    assert_dmx(&e, 41, 255, "step 3: Dimmer full");
    assert_rgb(&e, 41, (0, 0, 255), "step 3 holds step 2's blue");
    tick_to(&mut e, 0.8, 1.1);
    assert_rgb(&e, 41, (255, 0, 0), "around again: red");
}

#[test]
fn fx_69_a_step_from_a_position_palette_points_each_member_at_its_own_place() {
    let mut e = rig();
    pan_palette(&mut e, 5, &[(311, 0.2), (312, 0.8)]);
    // Step 1 is palette 5 (its fallback 0.2), step 2 the value 0.5.
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Pan"],
            json!([
                {"fade": 0.0, "values": {"Pan": {"palette": 105, "value": 0.2}}},
                {"fade": 0.0, "values": {"Pan": 0.5}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[311, 312], 1);
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 49, 51, "311 at its own place in palette 5");
    assert_dmx(&e, 51, 204, "312 at its own place in palette 5");
    tick_to(&mut e, 0.2, 0.7);
    assert_dmx(&e, 49, 128, "311 at step 2's value");
    assert_dmx(&e, 51, 128, "312 at step 2's value");
    // Editing the palette changes the effect from the next tick (PAL-11).
    clear(&mut e);
    e.set_programmer_value(311, "Pan", 0.3).unwrap();
    e.set_programmer_value(312, "Pan", 0.9).unwrap();
    let merge = Record {
        mode: Some(RecordMode::Merge),
        ..Record::at(Cell::new(Window::Positions, 5))
    };
    e.record_palette(&merge).unwrap();
    clear(&mut e);
    run_on(&mut e, &[311, 312], 1);
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 49, 77, "311 follows the palette's new place");
    assert_dmx(&e, 51, 230, "312 follows the palette's new place");
}

// ---------- FX-70: step timing ----------

#[test]
fn fx_70_the_four_curves() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
    for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!(close(ease(Ease::Linear, t), t), "Linear {t}");
    }
    assert!(close(ease(Ease::Smooth, 0.5), 0.5));
    assert!(close(
        ease(Ease::Smooth, 0.25),
        0.5 - 0.5 * (std::f32::consts::PI * 0.25).cos()
    ));
    assert!(close(ease(Ease::In, 0.5), 0.25));
    assert!(close(ease(Ease::Out, 0.5), 0.75));
    for curve in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out] {
        assert!(close(ease(curve, 0.0), 0.0), "{curve:?} starts at 0");
        assert!(close(ease(curve, 1.0), 1.0), "{curve:?} ends at 1");
        assert!(ease(curve, f32::NAN).is_finite(), "{curve:?} is total");
    }
}

#[test]
fn fx_70_uneven_times_and_no_fade_hold_the_third_colour_half_the_cycle() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    effect_palette(&mut e, 1, three_colours());
    run_on(&mut e, &[251], 1);
    let mut from = 0.0;
    for (to, rgb, what) in [
        (0.1, (255, 0, 0), "red for the first quarter"),
        (0.24, (255, 0, 0), "still red, no fade"),
        (0.3, (0, 255, 0), "green for the second quarter"),
        (0.55, (0, 0, 255), "blue from the half"),
        (0.95, (0, 0, 255), "blue to the end of the cycle"),
        (1.1, (255, 0, 0), "red again"),
    ] {
        tick_to(&mut e, from, to);
        from = to;
        assert_rgb(&e, 41, rgb, what);
    }
}

/// Dimmer 0 → 1 on par 201: step 1 fades over its last `fade` by `curve`, step 2 snaps back.
fn fade_case(curve: &str) -> Engine {
    let mut e = rig();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Dimmer"],
            json!([
                {"fade": 0.5, "ease": curve, "values": {"Dimmer": 0.0}},
                {"fade": 0.0, "values": {"Dimmer": 1.0}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[201], 1);
    e
}

#[test]
fn fx_70_a_fade_moves_over_the_last_part_of_a_step_by_its_curve() {
    // Step 1 covers θ 0..0.5; its fade starts half-way, at θ 0.25.
    let mut e = fade_case("Linear");
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 21, 0, "before the fade");
    tick_to(&mut e, 0.2, 0.375);
    assert_dmx(&e, 21, 128, "half-way through a linear fade");
    tick_to(&mut e, 0.375, 0.7);
    assert_dmx(&e, 21, 255, "step 2, no fade");
    tick_to(&mut e, 0.7, 1.05);
    assert_dmx(&e, 21, 0, "step 2 snaps back to step 1");
    let mut e = fade_case("In");
    tick_to(&mut e, 0.0, 0.375);
    assert_dmx(&e, 21, 64, "In: t² at half-way");
    let mut e = fade_case("Out");
    tick_to(&mut e, 0.0, 0.375);
    assert_dmx(&e, 21, 191, "Out: 1 − (1 − t)² at half-way");
}

#[test]
fn fx_70_a_full_fade_is_always_moving_and_colour_moves_in_target_rgb() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Colour"],
            json!([
                {"values": {"Colour": red()}},
                {"values": {"Colour": blue()}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[251], 1);
    tick_to(&mut e, 0.0, 0.25);
    assert_rgb(&e, 41, (128, 0, 128), "a quarter: half-way red to blue");
    tick_to(&mut e, 0.25, 0.75);
    assert_rgb(
        &e,
        41,
        (128, 0, 128),
        "three quarters: half-way blue to red",
    );
}

#[test]
fn fx_70_spread_gives_each_member_its_own_step() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    e.set_programmer_value(252, "Dimmer", 1.0).unwrap();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Colour"],
            json!([
                {"fade": 0.0, "values": {"Colour": red()}},
                {"fade": 0.0, "values": {"Colour": blue()}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[251, 252], 1);
    e.effect_set(EffectSet::Spread(360.0)).unwrap();
    tick_to(&mut e, 0.0, 0.1);
    assert_rgb(&e, 41, (255, 0, 0), "251 leads: red");
    assert_rgb(&e, 45, (0, 0, 255), "252 half a cycle behind: blue");
}

// ---------- FX-71: size on steps ----------

#[test]
fn fx_71_absolute_size_mixes_the_base_in() {
    let mut e = rig();
    e.set_programmer_value(201, "Dimmer", 0.4).unwrap();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Dimmer"],
            json!([
                {"fade": 0.0, "values": {"Dimmer": 0.0}},
                {"fade": 0.0, "values": {"Dimmer": 1.0}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[201], 1);
    e.effect_set(EffectSet::Size(0.5)).unwrap();
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 21, 51, "lerp(0.4, 0, 0.5)");
    tick_to(&mut e, 0.2, 0.7);
    assert_dmx(&e, 21, 179, "lerp(0.4, 1, 0.5)");
}

#[test]
fn fx_71_relative_plays_the_steps_around_the_base_from_each_members_centre() {
    let mut e = rig();
    pan_palette(&mut e, 5, &[(311, 0.2), (312, 0.8)]);
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.set_programmer_value(312, "Pan", 0.5).unwrap();
    // 311's steps are 0.2 and 0.4 (centre 0.3), 312's 0.8 and 0.4 (centre 0.6).
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Pan"],
            json!([
                {"fade": 0.0, "values": {"Pan": {"palette": 105, "value": 0.2}}},
                {"fade": 0.0, "values": {"Pan": 0.4}},
            ]),
            "Relative",
        ),
    );
    run_on(&mut e, &[311, 312], 1);
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 49, 102, "311: 0.5 + (0.2 − 0.3)");
    assert_dmx(&e, 51, 179, "312: 0.5 + (0.8 − 0.6)");
    tick_to(&mut e, 0.2, 0.7);
    assert_dmx(&e, 49, 153, "311: 0.5 + (0.4 − 0.3)");
    assert_dmx(&e, 51, 77, "312: 0.5 + (0.4 − 0.6)");
    e.effect_set(EffectSet::Size(0.5)).unwrap();
    tick_to(&mut e, 0.7, 1.2);
    assert_dmx(&e, 49, 115, "311: 0.5 + 0.5 · (0.2 − 0.3)");
}

#[test]
fn fx_71_colour_is_always_absolute() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Colour"],
            json!([
                {"fade": 0.0, "values": {"Colour": red()}},
                {"fade": 0.0, "values": {"Colour": blue()}},
            ]),
            "Relative",
        ),
    );
    run_on(&mut e, &[251], 1);
    tick_to(&mut e, 0.0, 0.2);
    assert_rgb(&e, 41, (255, 0, 0), "relative colour plays as absolute");
}

// ---------- FX-73: where steps live ----------

#[test]
fn fx_73_a_cue_and_an_effect_palette_keep_the_steps() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    effect_palette(&mut e, 1, three_colours());
    run_on(&mut e, &[251], 1);
    let steps = e.effects()[0].steps.clone();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let cue = &e.playback(pb).unwrap().cues[0];
    assert_eq!(cue.effects.len(), 1);
    assert_eq!(cue.effects[0].shape, Shape::Steps);
    assert_eq!(cue.effects[0].steps, steps);
    // An effect palette keeps it without members.
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 7)))
        .unwrap();
    let stored = &e.palettes().find(|p| p.id == pid).unwrap().effects;
    assert_eq!(stored.len(), 1);
    assert!(stored[0].members.is_empty());
    assert_eq!(stored[0].steps, steps);
    let number = e.palettes().find(|p| p.id == pid).unwrap().number;
    // The cue plays it.
    clear(&mut e);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.6);
    assert_rgb(&e, 41, (0, 0, 255), "the cue's step chase at θ 0.6");
    // The palette makes it on other fixtures.
    e.set_fader(pb, 0.0, 0.6).unwrap();
    e.set_programmer_value(252, "Dimmer", 1.0).unwrap();
    select(&mut e, &[252]);
    e.effect_apply(&EffectApply::Palette(number)).unwrap();
    let made = e
        .effects()
        .iter()
        .find(|x| x.shape == Shape::Steps)
        .unwrap();
    assert_eq!(made.members, vec![Item::fixture(252)]);
    assert_eq!(made.steps, steps);
}

/// A tracking list on 1.1 with 251's Dimmer full in Q1; cue *i* applies effect palette
/// `palettes[i]` to 251 (then `edit`), Q2 on fade in and out in 1 s.
fn steps_list(e: &mut Engine, palettes: &[u32], edit: &dyn Fn(&mut Engine, usize)) -> u32 {
    let mut pb = 0;
    for (i, &number) in palettes.iter().enumerate() {
        if i == 0 {
            e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
        }
        select(e, &[251]);
        e.effect_apply(&EffectApply::Palette(number)).unwrap();
        edit(e, i);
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
    pb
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
fn fx_73_on_a_go_the_same_steps_keep_their_clock() {
    let mut e = rig();
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Colour"],
            json!([
                {"fade": 0.0, "values": {"Colour": red()}},
                {"fade": 0.0, "values": {"Colour": green()}},
            ]),
            "Absolute",
        ),
    );
    // Q2: the same steps at half the speed.
    let pb = steps_list(&mut e, &[1, 1], &|e, i| {
        if i == 1 {
            e.effect_set(EffectSet::Bpm(30.0)).unwrap();
        }
    });
    up_and_go(&mut e, pb, 0.75);
    tick_to(&mut e, 0.75, 0.8);
    assert_rgb(&e, 41, (0, 255, 0), "the clock went on: still green");
}

#[test]
fn fx_73_on_a_go_different_steps_crossfade() {
    let mut e = rig();
    let solid = |c: Json| {
        steps_entry(
            &["Colour"],
            json!([
                {"fade": 0.0, "values": {"Colour": c}},
                {"fade": 0.0, "values": {"Colour": c}},
            ]),
            "Absolute",
        )
    };
    effect_palette(&mut e, 1, solid(red()));
    effect_palette(&mut e, 2, solid(blue()));
    let pb = steps_list(&mut e, &[1, 2], &|_, _| {});
    up_and_go(&mut e, pb, 0.5);
    assert_rgb(&e, 41, (255, 0, 0), "red at the Go");
    tick_to(&mut e, 0.5, 1.0);
    assert_rgb(&e, 41, (128, 0, 128), "half-way red to blue");
    tick_to(&mut e, 1.0, 1.6);
    assert_rgb(&e, 41, (0, 0, 255), "blue after the fade");
}

// ---------- FX-74: safety ----------

#[test]
fn fx_74_a_step_whose_palette_is_gone_keeps_its_last_values() {
    let mut e = rig();
    pan_palette(&mut e, 5, &[(311, 0.2), (312, 0.8)]);
    effect_palette(
        &mut e,
        1,
        steps_entry(
            &["Pan"],
            json!([
                {"fade": 0.0, "values": {"Pan": {"palette": 105, "value": 0.2}}},
                {"fade": 0.0, "values": {"Pan": 0.5}},
            ]),
            "Absolute",
        ),
    );
    run_on(&mut e, &[311], 1);
    e.delete_palette(5).unwrap();
    tick_to(&mut e, 0.0, 0.2);
    assert_dmx(&e, 49, 51, "the reference's last value");
}

/// A show with cue 1 on 1.1 holding the three-colour chase, its JSON.
fn show_json(e: &mut Engine) -> Json {
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    effect_palette(e, 1, three_colours());
    run_on(e, &[251], 1);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

#[test]
fn fx_74_a_malformed_step_list_is_refused_at_load_for_that_entry_only() {
    let mut e = rig();
    let good = show_json(&mut e);
    type Spoil = Box<dyn Fn(&mut Json)>;
    let cases: Vec<(&str, Spoil)> = vec![
        (
            "one step",
            Box::new(|s: &mut Json| {
                s.as_array_mut().unwrap().truncate(1);
            }),
        ),
        (
            "33 steps",
            Box::new(|s: &mut Json| {
                let one = s[0].clone();
                *s = Json::Array(vec![one; MAX_STEPS + 1]);
            }),
        ),
        ("time 0", Box::new(|s: &mut Json| s[0]["time"] = json!(0))),
        ("time 17", Box::new(|s: &mut Json| s[0]["time"] = json!(17))),
        (
            "fade 1.5",
            Box::new(|s: &mut Json| s[0]["fade"] = json!(1.5)),
        ),
        ("no steps", Box::new(|s: &mut Json| *s = json!([]))),
    ];
    for (what, spoil) in cases {
        let mut v = good.clone();
        let effects = &mut v["playbacks"]["playbacks"][0]["cues"][0]["effects"];
        // A Circle beside it stays.
        let circle = json!({"shape": {"Path": "Circle"}, "attributes": ["Pan", "Tilt"],
                            "members": ["311"]});
        effects.as_array_mut().unwrap().push(circle);
        spoil(&mut effects[0]["steps"]);
        let (show, lines) = Show::from_json(&v.to_string()).unwrap();
        assert!(
            lines
                .iter()
                .any(|l| l.contains("effect 1 of cue") && l.contains("left out")),
            "{what}: {lines:?}"
        );
        let (loaded, _) = Engine::from_show(&show);
        let cue = &loaded.playback(1).unwrap().cues[0];
        assert_eq!(cue.effects.len(), 1, "{what}: the other entry stays");
        assert_ne!(cue.effects[0].shape, Shape::Steps, "{what}");
    }
}

#[test]
#[ignore = "benchmark (FX-74): run with --ignored --release"]
fn fx_74_five_hundred_members_on_thirty_two_steps_fit_a_tick() {
    let mut e = Engine::new(Default::default());
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    let ids: Vec<FixtureId> = (1000..1500).collect();
    for (n, &id) in ids.iter().enumerate() {
        let universe = 1 + u16::try_from(n / 128).unwrap();
        let address = 1 + 4 * u16::try_from(n % 128).unwrap();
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
            profile: "rgb".into(),
            mode: None,
            universe,
            address,
        })
        .unwrap();
    }
    let steps: Vec<Json> = (0..MAX_STEPS)
        .map(|k| {
            let h = k as f32 / MAX_STEPS as f32;
            json!({"time": 1 + k % 3, "fade": 0.5, "ease": "Smooth",
                   "values": {"Colour": {"r": h, "g": 1.0 - h, "b": 0.5}, "Dimmer": h}})
        })
        .collect();
    effect_palette(
        &mut e,
        1,
        steps_entry(&["Colour", "Dimmer"], Json::Array(steps), "Absolute"),
    );
    select(&mut e, &ids);
    e.effect_apply(&EffectApply::Palette(1)).unwrap();
    e.effect_set(EffectSet::Spread(360.0)).unwrap();
    let ticks = 200;
    let start = std::time::Instant::now();
    for i in 0..ticks {
        e.tick(f64::from(i) * 0.025);
    }
    let per_tick = start.elapsed() / ticks;
    assert!(
        per_tick < std::time::Duration::from_millis(25),
        "{per_tick:?} per tick"
    );
}

// ---------- SHW-39: schema 23 ----------

#[test]
fn shw_39_steps_save_as_schema_23_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 36);
    let mut e = rig();
    let v = show_json(&mut e);
    assert_eq!(v["schema_version"], json!(36));
    let saved = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0];
    assert_eq!(saved["shape"], json!("Steps"));
    assert_eq!(saved["steps"][2]["time"], json!(2));
    assert_eq!(saved["steps"][2]["values"]["Colour"], blue());
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

#[test]
fn shw_39_a_schema_22_show_loads_with_one_migration() {
    let mut e = church();
    select(&mut e, &[201, 202]);
    e.effect_apply(&EffectApply::Look("Dimmer chase".into()))
        .unwrap();
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(22);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 14, "{migrations:?}");
    assert!(migrations[0].starts_with("22 -> 23"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    assert_eq!(loaded.playback(1).unwrap().cues[0].effects.len(), 1);
}

#[test]
fn fx_73_a_palette_entry_still_recording_with_one_step_is_not_applied() {
    // FIX-22: a palette saved with an unfinished step entry never makes a running one.
    let mut e = rig();
    let mut unfinished = steps_entry(
        &["Colour"],
        json!([{"values": {"Colour": red()}}]),
        "Absolute",
    );
    unfinished.recording = true;
    effect_palette(&mut e, 1, unfinished);
    select(&mut e, &[251]);
    assert!(e.effect_apply(&EffectApply::Palette(1)).is_err());
    assert!(e.effects().is_empty(), "{:?}", e.effects());
    // One with two steps still recording is applied as a running entry.
    let mut two = three_colours();
    two.steps.truncate(2);
    two.recording = true;
    effect_palette(&mut e, 2, two);
    e.effect_apply(&EffectApply::Palette(2)).unwrap();
    assert!(!e.effects()[0].recording);
}
