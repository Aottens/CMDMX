//! FX masters (P2-06, FXM-01 and FXM-02): `specs/modules/effects.md` FX-54..57 and
//! `specs/modules/showfile.md` SHW-36.
//!
//! API under test (FXM-01):
//! - `MasterKind::Size` (numbers 1–4), `Kind::SizeMaster`, `ButtonKind::SizeMaster` (BestPractice
//!   `[None, Flash]`; Flash allowed) and `Master::Size(SizeMaster { number, size_scale, level })`:
//!   `size_scale` 100 or 200 (default 100), `level` 0..=1, the saved fader (as GRM-05).
//!   `SizeMaster::neutral_level(size_scale)` is the level that changes nothing (1 at 100 %, ½ at
//!   200 %). Shown as "SIZE n".
//! - `Engine::record_master(page, slot, MasterKind::Size, n)` as CUE-35/36; the new master's fader
//!   starts at its `level`; `set_fader` saves the level; Flash is accepted and lifts the factor to
//!   full while held (it is not saved).
//! - A size master's factor is the effective level · `size_scale` / 100.
//! - `effect::SizeSource { Own, Size(u8) }` (serde `"Own"` / `{"Size":1}`), `Params.size_source`
//!   (default `Own`, left out of the JSON while `Own`), `EffectSet::SizeSource(SizeSource)`;
//!   `Params::validate` refuses `Size` outside 1–4. An entry on `Size n` has its size multiplied by
//!   master n's factor every tick, before FX-25/46's *m*; a missing master counts as 1.
//! - `SCHEMA_VERSION` 20; "19 -> 20" only raises the number.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{EffectApply, EffectSet, Params, Path, Shape, SizeSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Record, Window};
use cmdmx_core::patch::Fixture;
use cmdmx_core::playback::{
    ButtonKind, Kind, Master, MasterKind, PlaybackChange, PlaybackRecord, ShapeSize, SizeMaster,
};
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

fn rig() -> Engine {
    let mut e = church();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    e.patch(Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        frozen_cells: Default::default(),
        place: None,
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
        name: "FX masters".into(),
        created: "2026-12-07T09:00:00Z".into(),
        modified: "2026-12-07T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

/// A relative `LinePan` on 311 at Pan 0.5, size 0.2, 60 BPM: Pan = 0.5 + 0.1 · s · sin 2πθ,
/// where s is the factor on its size. At θ = 1.25 (t = 1.25 s) the sine is 1.
fn line(e: &mut Engine, source: SizeSource) {
    select(e, &[311]);
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Path(Path::LinePan),
        attribute: None,
    })
    .unwrap();
    e.effect_set(EffectSet::Size(0.2)).unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    e.effect_set(EffectSet::SizeSource(source)).unwrap();
}

fn clear(e: &mut Engine) {
    e.clear();
    e.clear();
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

/// Pan of 311 at θ = 1.25 after a fresh run from 0.
fn pan_at_peak(e: &mut Engine) -> u8 {
    e.tick(0.0);
    tick_to(e, 0.0, 1.25);
    dmx(e, PAN)
}

fn assert_near(got: u8, expected: u8) {
    assert!(
        got.abs_diff(expected) <= 1,
        "expected {expected}, got {got}"
    );
}

fn size_master(e: &Engine, id: u32) -> SizeMaster {
    match &e.playback(id).unwrap().master {
        Some(Master::Size(m)) => m.clone(),
        other => panic!("not a size master: {other:?}"),
    }
}

fn level(e: &Engine, id: u32) -> f32 {
    e.playback_state(id).map_or(-1.0, |s| s.level)
}

// ---------- FX-54: size masters 1–4 ----------

#[test]
fn fx_54_record_a_size_master_on_an_empty_handle() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    let p = e.playback(id).unwrap();
    assert_eq!(p.kind, Kind::SizeMaster);
    assert!(Kind::SizeMaster.is_master());
    assert_eq!(
        p.master,
        Some(Master::Size(SizeMaster {
            number: 1,
            size_scale: 100,
            level: 1.0,
        }))
    );
    assert_eq!(
        level(&e, id),
        1.0,
        "a new master starts where it changes nothing"
    );
    assert!(
        e.record_master(1, 6, MasterKind::Size, 1).is_err(),
        "number in use"
    );
    assert!(e.record_master(1, 6, MasterKind::Size, 0).is_err());
    assert!(e.record_master(1, 6, MasterKind::Size, 5).is_err());
    assert!(
        e.record_master(1, 5, MasterKind::Size, 2).is_err(),
        "handle in use"
    );
    assert_eq!(MasterKind::Size.max(), 4);
}

#[test]
fn fx_54_recording_onto_a_size_master_is_refused() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    select(&mut e, &[311]);
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    let err = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap_err();
    assert_eq!(err.to_string(), "Handle 1.5 holds SIZE 1");
    assert!(e.playback(id).unwrap().cues.is_empty());
}

#[test]
fn fx_54_size_scale_is_100_or_200_and_the_level_0_to_1() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    let change = |size_scale, level| PlaybackChange {
        master: Some(Master::Size(SizeMaster {
            number: 1,
            size_scale,
            level,
        })),
        ..PlaybackChange::default()
    };
    assert!(e.change_playback(id, &change(150, 1.0)).is_err());
    assert!(e.change_playback(id, &change(100, 1.5)).is_err());
    e.change_playback(id, &change(200, 1.0)).unwrap();
    assert_eq!(size_master(&e, id).size_scale, 200);
    assert_eq!(SizeMaster::neutral_level(100), 1.0);
    assert_eq!(SizeMaster::neutral_level(200), 0.5);
}

#[test]
fn fx_54_the_factor_is_the_level_times_the_scale() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    line(&mut e, SizeSource::Size(1));
    assert_near(pan_at_peak(&mut e), 153); // full at 100 %: 0.5 + 0.1
    e.set_fader(id, 0.5, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 140); // 0.5 + 0.05
    e.set_fader(id, 0.0, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 128); // size 0: the base
    let mut m = size_master(&e, id);
    m.size_scale = 200;
    e.change_playback(
        id,
        &PlaybackChange {
            master: Some(Master::Size(m)),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.set_fader(id, 1.0, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 179); // twice the size: 0.5 + 0.2
}

#[test]
fn fx_54_the_fader_is_the_saved_level_and_flash_lifts_it_to_full() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    line(&mut e, SizeSource::Size(1));
    e.set_fader(id, 0.0, 0.0).unwrap();
    assert_eq!(size_master(&e, id).level, 0.0);
    assert_near(pan_at_peak(&mut e), 128);
    e.set_flash(id, true, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 153);
    assert_eq!(size_master(&e, id).level, 0.0, "a held Flash is not saved");
    e.set_flash(id, false, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 128);
    let best = ButtonKind::SizeMaster.best_practice();
    assert_eq!(best[1], cmdmx_core::playback::Button::Flash);
    assert!(ButtonKind::SizeMaster.allows(cmdmx_core::playback::Button::Flash));
    assert!(!ButtonKind::SizeMaster.allows(cmdmx_core::playback::Button::Go));
}

#[test]
fn fx_54_add_playback_starts_the_fader_at_the_saved_level() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 2).unwrap();
    let mut p = e.playback(id).unwrap().clone();
    p.master = Some(Master::Size(SizeMaster {
        number: 2,
        size_scale: 100,
        level: 0.25,
    }));
    e.add_playback(p);
    assert_eq!(level(&e, id), 0.25);
}

#[test]
fn fx_54_a_copied_size_master_takes_the_next_free_number() {
    let mut e = rig();
    let one = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    let copy = e.copy_playback(one, 1, 6).unwrap();
    assert_eq!(size_master(&e, copy).number, 2);
    e.delete_playback(copy).unwrap();
}

// ---------- FX-55: size source ----------

#[test]
fn fx_55_size_source_defaults_to_own_and_is_checked() {
    assert_eq!(Params::DEFAULT.size_source, SizeSource::Own);
    for bad in [0, 5] {
        let p = Params {
            size_source: SizeSource::Size(bad),
            ..Params::DEFAULT
        };
        assert!(p.validate().is_err(), "Size {bad}");
    }
    let mut e = rig();
    line(&mut e, SizeSource::Own);
    assert!(e
        .effect_set(EffectSet::SizeSource(SizeSource::Size(5)))
        .is_err());
    e.effect_set(EffectSet::SizeSource(SizeSource::Size(4)))
        .unwrap();
    assert_eq!(e.effects()[0].params.size_source, SizeSource::Size(4));
}

#[test]
fn fx_55_an_own_entry_ignores_the_masters() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    e.set_fader(id, 0.0, 0.0).unwrap();
    line(&mut e, SizeSource::Own);
    assert_near(pan_at_peak(&mut e), 153);
}

#[test]
fn fx_55_a_missing_master_counts_as_one_and_the_source_is_kept() {
    let mut e = rig();
    line(&mut e, SizeSource::Size(2));
    assert_near(pan_at_peak(&mut e), 153);
    let id = e.record_master(1, 5, MasterKind::Size, 2).unwrap();
    e.set_fader(id, 0.5, 1.25).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 140);
    e.delete_playback(id).unwrap();
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 153);
    assert_eq!(e.effects()[0].params.size_source, SizeSource::Size(2));
}

#[test]
fn fx_55_a_cue_entry_takes_the_master_before_the_fader() {
    let mut e = rig();
    line(&mut e, SizeSource::Size(1));
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    assert_eq!(
        e.playback(pb).unwrap().cues[0].effects[0]
            .params
            .size_source,
        SizeSource::Size(1),
        "recorded into the cue"
    );
    assert_eq!(e.playback(pb).unwrap().shape_size, ShapeSize::Fader);
    let master = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    e.set_fader(master, 0.5, 0.0).unwrap();
    e.set_fader(pb, 0.5, 0.0).unwrap();
    // 0.2 · 0.5 (master) · 0.5 (fader) = 0.05: Pan 0.5 + 0.025.
    assert_near(pan_at_peak(&mut e), 134);
}

#[test]
fn fx_55_size_source_is_recorded_into_palettes() {
    let mut e = rig();
    line(&mut e, SizeSource::Size(3));
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    let palette = e.palettes().find(|p| p.id == pid).unwrap();
    assert_eq!(palette.effects[0].params.size_source, SizeSource::Size(3));
}

// ---------- SHW-36: schema 20 ----------

fn as_json(e: &Engine) -> serde_json::Value {
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

/// A show with a size master at 0.4 and 200 % and a cue whose line follows `Size 1`.
fn masters_show() -> Engine {
    let mut e = rig();
    line(&mut e, SizeSource::Size(1));
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    e.change_playback(
        id,
        &PlaybackChange {
            master: Some(Master::Size(SizeMaster {
                number: 1,
                size_scale: 200,
                level: 1.0,
            })),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.set_fader(id, 0.4, 0.0).unwrap();
    e
}

#[test]
fn shw_36_size_masters_save_as_schema_20_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 20);
    let e = masters_show();
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(20));
    let playbacks = v["playbacks"]["playbacks"].as_array().unwrap();
    let master = playbacks
        .iter()
        .find(|p| p["kind"] == json!("SizeMaster"))
        .unwrap();
    assert_eq!(
        master["master"],
        json!({"number": 1, "size_scale": 200, "level": 0.4})
    );
    let cue = playbacks
        .iter()
        .find(|p| p["kind"] == json!("Cues"))
        .unwrap();
    assert_eq!(
        cue["cues"][0]["effects"][0]["params"]["size_source"],
        json!({"Size": 1})
    );
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let id = loaded
        .playbacks()
        .find(|p| p.kind == Kind::SizeMaster)
        .unwrap()
        .id;
    assert_eq!(
        level(&loaded, id),
        0.4,
        "the fader opens at the saved level"
    );
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

#[test]
fn shw_36_own_is_left_out() {
    let mut e = rig();
    line(&mut e, SizeSource::Own);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let v = as_json(&e);
    let params = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert!(params.get("size_source").is_none(), "{params}");
}

#[test]
fn shw_36_a_schema_19_show_loads_with_the_defaults() {
    let mut e = rig();
    line(&mut e, SizeSource::Own);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let mut v = as_json(&e);
    v["schema_version"] = json!(19);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 1, "{migrations:?}");
    assert!(migrations[0].starts_with("19 -> 20"), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = loaded.playbacks().next().unwrap();
    assert_eq!(p.cues[0].effects[0].params.size_source, SizeSource::Own);
}

#[test]
fn shw_36_a_newer_schema_is_refused() {
    let json = masters_show().to_show(meta()).to_json();
    let newer = json.replace("\"schema_version\": 20", "\"schema_version\": 21");
    assert_ne!(newer, json);
    assert!(Show::from_json(&newer).is_err());
}
