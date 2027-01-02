//! FX cycles (P2-06, CYC-01): `specs/modules/effects.md` FX-58, 59, 61 and
//! `specs/modules/showfile.md` SHW-37. The cue side of FX-59 is also in the scenarios
//! `tests/scenarios/FX-59-*.json`.
//!
//! API under test (CYC-01):
//! - `Params.cycles: f32`, 0 (default, endless) or 0.1..=1000; left out of the JSON while 0.
//!   `EffectSet::Cycles(f32)` (IPC param `cycles`) keeps it to two decimals (rounded) and refuses
//!   anything else (negative, NaN, infinite, between 0 and 0.1, above 1000), changing nothing.
//! - With cycles *n* > 0, member *i* starts after *d*ᵢ = (spread / 360°) · *k*′ / *N* cycles
//!   (*k*′ = *N* − 1 − *k* for `Backward`), shows the effect while 0 ≤ θ_total − *d*ᵢ < *n* with its
//!   phase from FX-08 on θ_total − *d*ᵢ and no spread offset, and leaves the attribute at its base
//!   before and after.
//! - `EffectView.finished: bool`: every member is past *n* (always false while endless).
//! - The count is the entry's clock: `effect_restart` runs a finished one-shot again, a change of
//!   `cycles` counts against the clock as it stands, a tap never restarts it.
//! - `SCHEMA_VERSION` 21; "20 -> 21" only raises the number.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{Direction, EffectApply, EffectSet, Params, Path, Shape, Wave};
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::Fixture;
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use common::{church, dmx, select};
use serde_json::json;

const TICK: f64 = 0.025;

const SPOT: &str = r#"{ "manufacturer": "T", "model": "Spot", "source": "channel-list", "modes": [ {
  "name": "2ch", "footprint": 2, "pan_degrees": 540, "tilt_degrees": 270,
  "attributes": [
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
    { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 2 } ] } ] }"#;

/// Pan of spot 311.
const PAN: u16 = 49;

/// Pars 201–204 (one channel each, 21–24).
const PARS: [u16; 4] = [21, 22, 23, 24];

fn rig() -> Engine {
    let mut e = church();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    e.patch(Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        ignore_masters: false,
        frozen_cells: Default::default(),
        place: None,
        uuid: None,
        id: 311,
        number: 0,
        name: String::new(),
        handle: None,
        profile: "spot".into(),
        mode: None,
        universe: 1,
        address: PAN,
    })
    .unwrap();
    e
}

fn meta() -> Meta {
    Meta {
        name: "FX cycles".into(),
        created: "2026-12-07T09:00:00Z".into(),
        modified: "2026-12-07T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn as_json(e: &Engine) -> serde_json::Value {
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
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

/// An absolute dimmer wave on `ids` at 60 BPM (θ_total = t), size 1.
fn wave(e: &mut Engine, ids: &[u32], w: Wave, spread: f32, cycles: f32) {
    select(e, ids);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(w),
        attribute: None,
    })
    .unwrap();
    e.effect_set(EffectSet::Size(1.0)).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    e.effect_set(EffectSet::Spread(spread)).unwrap();
    e.effect_set(EffectSet::Cycles(cycles)).unwrap();
}

/// FX-58's dimmer chase: a Square of width 25 % over 201–204, spread 360°.
fn chase(e: &mut Engine, cycles: f32) {
    wave(e, &[201, 202, 203, 204], Wave::Square, 360.0, cycles);
    e.effect_set(EffectSet::Width(0.25)).unwrap();
}

fn pars(e: &Engine) -> [u8; 4] {
    PARS.map(|a| dmx(e, a))
}

fn finished(e: &Engine) -> bool {
    e.programmer_view().effects[0].finished
}

fn cycles(e: &Engine) -> f32 {
    e.programmer_view().effects[0].params.cycles
}

fn assert_near(got: u8, expected: u8) {
    assert!(
        got.abs_diff(expected) <= 1,
        "expected {expected}, got {got}"
    );
}

// ---------- FX-58: cycles ----------

#[test]
fn fx_58_endless_is_the_default() {
    assert_eq!(Params::DEFAULT.cycles, 0.0);
    assert_eq!(Params::default().cycles, 0.0);
    let mut e = rig();
    select(&mut e, &[201]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
    assert_eq!(cycles(&e), 0.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 50.0);
    assert!(!finished(&e), "an endless entry never finishes");
}

#[test]
fn fx_58_cycles_are_kept_to_two_decimals_and_refused_outside_the_range() {
    let mut e = rig();
    wave(&mut e, &[201], Wave::Sine, 0.0, 1.0);
    e.effect_set(EffectSet::Cycles(2.346)).unwrap();
    assert!((cycles(&e) - 2.35).abs() < 1e-6, "{}", cycles(&e));
    for good in [0.0, 0.1, 1000.0] {
        e.effect_set(EffectSet::Cycles(good)).unwrap();
        assert_eq!(cycles(&e), good);
    }
    e.effect_set(EffectSet::Cycles(3.0)).unwrap();
    for bad in [-1.0, 0.05, 1000.5, f32::NAN, f32::INFINITY] {
        assert!(e.effect_set(EffectSet::Cycles(bad)).is_err(), "{bad}");
        assert_eq!(cycles(&e), 3.0, "a refusal changes nothing ({bad})");
    }
    let p = Params {
        cycles: 0.05,
        ..Params::DEFAULT
    };
    assert!(p.validate().is_err());
}

#[test]
fn fx_58_a_dimmer_chase_flashes_each_par_once_in_turn() {
    let mut e = rig();
    chase(&mut e, 1.0);
    e.tick(0.0);
    let mut t = 0.0;
    for (at, lit) in [(0.1, 0), (0.35, 1), (0.6, 2), (0.85, 3)] {
        tick_to(&mut e, t, at);
        t = at;
        let mut want = [0; 4];
        want[lit] = 255;
        assert_eq!(pars(&e), want, "θ {at}");
        assert!(!finished(&e));
    }
    // Endless, 201 would flash again from θ 1; the one-shot leaves every par at its base.
    tick_to(&mut e, t, 1.1);
    assert_eq!(pars(&e), [0; 4], "θ 1.1");
    tick_to(&mut e, 1.1, 1.7);
    assert!(!finished(&e), "204 starts at ¾ and runs to 1¾");
    tick_to(&mut e, 1.7, 1.8);
    assert!(finished(&e), "finished at θ 1¾");
    assert_eq!(pars(&e), [0; 4]);
    assert_eq!(
        e.programmer_view().effects.len(),
        1,
        "the programmer keeps it"
    );
}

#[test]
fn fx_58_a_member_waits_at_its_base_before_its_start() {
    // Triangle, spread 360°: endless, 202..204 would start mid-wave (77, 204, 179 at θ 0.1).
    let mut e = rig();
    wave(&mut e, &[201, 202, 203, 204], Wave::Triangle, 360.0, 1.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.1);
    let got = pars(&e);
    assert_near(got[0], 51);
    assert_eq!(&got[1..], &[0, 0, 0], "{got:?}");
}

#[test]
fn fx_58_backward_starts_with_the_last_member() {
    let mut e = rig();
    wave(&mut e, &[201, 202, 203, 204], Wave::Triangle, 360.0, 1.0);
    e.effect_set(EffectSet::Direction(Direction::Backward))
        .unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.1);
    let got = pars(&e);
    assert_eq!(&got[..3], &[0, 0, 0], "{got:?}");
    assert_near(got[3], 51);
}

#[test]
fn fx_58_a_part_cycle_stops_mid_shape() {
    // A LinePan of 0.5 cycles sweeps out and back to the base once: Pan = 0.5 + 0.1 sin 2πθ.
    let mut e = rig();
    select(&mut e, &[311]);
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Path(Path::LinePan),
        attribute: None,
    })
    .unwrap();
    e.effect_set(EffectSet::Size(0.2)).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    e.effect_set(EffectSet::Cycles(0.5)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.25);
    assert_near(dmx(&e, PAN), 153);
    tick_to(&mut e, 0.25, 0.6);
    assert!(finished(&e));
    tick_to(&mut e, 0.6, 0.75);
    assert_near(dmx(&e, PAN), 128); // endless: 102
}

// ---------- FX-59: when a count runs ----------

/// One par on a Square of width ½ at 60 BPM, one cycle: lit for θ in [0, ½).
fn one_shot(e: &mut Engine) {
    wave(e, &[201], Wave::Square, 0.0, 1.0);
    e.effect_set(EffectSet::Width(0.5)).unwrap();
}

#[test]
fn fx_59_restart_runs_a_finished_one_shot_again() {
    let mut e = rig();
    one_shot(&mut e);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.25);
    assert_eq!(dmx(&e, 21), 255);
    tick_to(&mut e, 0.25, 1.25);
    assert_eq!(dmx(&e, 21), 0);
    assert!(finished(&e));
    e.effect_restart();
    assert!(
        !finished(&e),
        "Restart sets the clock, and so the count, to 0"
    );
    tick_to(&mut e, 1.25, 1.5);
    assert_eq!(dmx(&e, 21), 255, "the one-shot runs again");
}

#[test]
fn fx_59_a_change_of_cycles_counts_against_the_clock() {
    let mut e = rig();
    one_shot(&mut e);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.25);
    assert!(finished(&e));
    e.effect_set(EffectSet::Cycles(2.0)).unwrap();
    assert!(!finished(&e), "θ 1.25 is inside two cycles");
    e.tick(1.25);
    assert_eq!(dmx(&e, 21), 255, "θ 1.25 is the second cycle's first half");
    e.effect_set(EffectSet::Cycles(0.0)).unwrap();
    tick_to(&mut e, 1.25, 5.25);
    assert_eq!(dmx(&e, 21), 255, "endless again");
}

#[test]
fn fx_59_a_tap_never_restarts_the_count() {
    let mut e = rig();
    one_shot(&mut e);
    e.effect_set(EffectSet::Cycles(2.0)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.6);
    e.effect_tap(0.6).unwrap();
    tick_to(&mut e, 0.6, 1.1);
    e.effect_tap(1.1).unwrap();
    let id = e.programmer_view().effects[0].id;
    let theta = e.effect_theta(id).unwrap();
    assert!(theta > 0.9, "the beat sync keeps the count: θ {theta}");
    assert!(!finished(&e));
}

// ---------- FX-61: the entries carry cycles and finished ----------

#[test]
fn fx_61_the_entry_carries_cycles_and_finished() {
    let mut e = rig();
    one_shot(&mut e);
    let view = serde_json::to_value(e.programmer_view()).unwrap();
    assert_eq!(view["effects"][0]["params"]["cycles"], json!(1.0));
    assert_eq!(view["effects"][0]["finished"], json!(false));
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.25);
    let view = serde_json::to_value(e.programmer_view()).unwrap();
    assert_eq!(view["effects"][0]["finished"], json!(true));
}

// ---------- SHW-37: schema 21 ----------

#[test]
fn shw_37_cycles_save_as_schema_21_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 36);
    let mut e = rig();
    one_shot(&mut e);
    e.effect_set(EffectSet::Cycles(2.5)).unwrap();
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(36));
    let params = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert_eq!(params["cycles"], json!(2.5));
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

#[test]
fn shw_37_endless_is_left_out() {
    let mut e = rig();
    wave(&mut e, &[201], Wave::Sine, 0.0, 0.0);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let v = as_json(&e);
    let params = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert!(params.get("cycles").is_none(), "{params}");
}

#[test]
fn shw_37_a_schema_20_show_loads_with_every_entry_endless() {
    let mut e = rig();
    wave(&mut e, &[201], Wave::Sine, 0.0, 0.0);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let mut v = as_json(&e);
    v["schema_version"] = json!(20);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 16, "{migrations:?}");
    assert!(migrations[0].starts_with("20 -> 21"), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let saved = as_json(&loaded);
    assert_eq!(saved["schema_version"], json!(36));
    let params = &saved["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert!(params.get("cycles").is_none(), "{params}");
}
