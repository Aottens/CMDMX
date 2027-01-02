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
fn fx_60_a_size_master_reports_the_factor_flash_gives() {
    let mut e = rig();
    let id = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    e.set_fader(id, 0.0, 0.0).unwrap();
    assert_eq!(e.effective_size(id), Some(0.0));
    e.set_flash(id, true, 0.0).unwrap();
    assert_eq!(e.effective_size(id), Some(1.0), "Flash lifts it to full");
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
    assert_eq!(e.effective_size(id), Some(2.0), "full at 200 %");
    e.set_flash(id, false, 0.0).unwrap();
    e.set_fader(id, 0.25, 0.0).unwrap();
    assert_eq!(e.effective_size(id), Some(0.5), "the fader again");
    let other = e.record_master(1, 6, MasterKind::Rate, 1).unwrap();
    assert_eq!(e.effective_size(other), None, "only size masters");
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
    assert_eq!(SCHEMA_VERSION, 36);
    let e = masters_show();
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(36));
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
    assert_eq!(migrations.len(), 17, "{migrations:?}");
    assert!(migrations[0].starts_with("19 -> 20"), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = loaded.playbacks().next().unwrap();
    assert_eq!(p.cues[0].effects[0].params.size_source, SizeSource::Own);
}

#[test]
fn shw_36_a_newer_schema_is_refused() {
    let json = masters_show().to_show(meta()).to_json();
    let newer = json.replace("\"schema_version\": 36", "\"schema_version\": 37");
    assert_ne!(newer, json);
    assert!(Show::from_json(&newer).is_err());
}

// ---------- FX-56, FX-57: the playback chooses (FXM-02) ----------
//
// API under test (FXM-02):
// - `Playback.shape_speed_source: ShapeSpeedSource` (`Entry` default, `Free`, `Bpm(u8)`,
//   `Rate(u8)`; serde `"Entry"`, `{"Rate":1}`), `Playback.shape_size_source: ShapeSizeSource`
//   (`Entry` default, `Size(u8)`) and `Playback.shape_speed: ShapeSpeed` (`Fixed` default,
//   `Fader`, `Fader200`), each in `PlaybackChange` and left out of the show at its default.
//   `change_playback` refuses them on a master and refuses a number out of range.
// - Anything but `Entry` takes the place of each run's own source while the playback runs;
//   `shape_speed` multiplies the rate of its runs by *f* (or 2*f*), the handle's effective level,
//   after the sources; a clock never jumps (FX-09).

use cmdmx_core::effect::SpeedSource;
use cmdmx_core::playback::{ShapeSizeSource, ShapeSpeed, ShapeSpeedSource};

/// A memory on 1.1 holding `line(source)` with the entry's speed source `speed`.
fn line_cue(e: &mut Engine, size: SizeSource, speed: SpeedSource) -> u32 {
    line(e, size);
    e.effect_set(EffectSet::SpeedSource(speed)).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(e);
    pb
}

fn change(e: &mut Engine, id: u32, c: PlaybackChange) {
    e.change_playback(id, &c).unwrap();
}

#[test]
fn fx_56_57_the_defaults_change_nothing() {
    let p = cmdmx_core::playback::Playback::new(9, 1, 9, Default::default());
    assert_eq!(p.shape_speed_source, ShapeSpeedSource::Entry);
    assert_eq!(p.shape_size_source, ShapeSizeSource::Entry);
    assert_eq!(p.shape_speed, ShapeSpeed::Fixed);
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    assert_near(pan_at_peak(&mut e), 153);
}

/// `line_cue` (Free, 60 BPM) with rate master 1 at ×0.5 and the playback on `source`: Pan at 2.5 s.
fn rate_run(source: Option<ShapeSpeedSource>) -> u8 {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    let rate = e.record_master(1, 6, MasterKind::Rate, 1).unwrap();
    e.set_fader(rate, 0.25, 0.0).unwrap(); // 0.25 · 200 % = ×0.5
    if let Some(s) = source {
        change(
            &mut e,
            pb,
            PlaybackChange {
                shape_speed_source: Some(s),
                ..PlaybackChange::default()
            },
        );
        assert_eq!(
            e.playback(pb).unwrap().cues[0].effects[0]
                .params
                .speed_source,
            SpeedSource::Free,
            "the entries keep their own"
        );
    }
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 2.5);
    dmx(&e, PAN)
}

#[test]
fn fx_56_a_rate_master_slows_every_shape_of_the_playback() {
    assert_near(rate_run(None), 128); // Entry: 60 BPM, θ = 2.5
    assert_near(rate_run(Some(ShapeSpeedSource::Rate(1))), 153); // ×0.5: θ = 1.25
    assert_near(rate_run(Some(ShapeSpeedSource::Entry)), 128);
}

#[test]
fn fx_56_free_ignores_the_entries_master() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Bpm(1));
    e.record_master(1, 6, MasterKind::Bpm, 1).unwrap(); // 120 BPM
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_speed_source: Some(ShapeSpeedSource::Free),
            ..PlaybackChange::default()
        },
    );
    e.set_fader(pb, 1.0, 0.0).unwrap();
    assert_near(pan_at_peak(&mut e), 153); // its own 60 BPM: θ = 1.25
}

#[test]
fn fx_56_the_size_source_takes_the_place_of_the_entries() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    let size = e.record_master(1, 5, MasterKind::Size, 1).unwrap();
    e.set_fader(size, 0.5, 0.0).unwrap();
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_size_source: Some(ShapeSizeSource::Size(1)),
            ..PlaybackChange::default()
        },
    );
    e.set_fader(pb, 1.0, 0.0).unwrap();
    assert_near(pan_at_peak(&mut e), 140);
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_size_source: Some(ShapeSizeSource::Entry),
            ..PlaybackChange::default()
        },
    );
    e.tick(1.25);
    assert_near(dmx(&e, PAN), 153);
}

#[test]
fn fx_56_57_masters_refuse_the_options_and_numbers_are_checked() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    let rate = e.record_master(1, 6, MasterKind::Rate, 1).unwrap();
    for c in [
        PlaybackChange {
            shape_speed_source: Some(ShapeSpeedSource::Free),
            ..PlaybackChange::default()
        },
        PlaybackChange {
            shape_size_source: Some(ShapeSizeSource::Size(1)),
            ..PlaybackChange::default()
        },
        PlaybackChange {
            shape_speed: Some(ShapeSpeed::Fader),
            ..PlaybackChange::default()
        },
    ] {
        assert!(e.change_playback(rate, &c).is_err(), "{c:?}");
    }
    for bad in [
        ShapeSpeedSource::Bpm(0),
        ShapeSpeedSource::Bpm(9),
        ShapeSpeedSource::Rate(5),
    ] {
        let c = PlaybackChange {
            shape_speed_source: Some(bad),
            ..PlaybackChange::default()
        };
        assert!(e.change_playback(pb, &c).is_err(), "{bad:?}");
    }
    let c = PlaybackChange {
        shape_size_source: Some(ShapeSizeSource::Size(5)),
        ..PlaybackChange::default()
    };
    assert!(e.change_playback(pb, &c).is_err());
}

/// `line_cue` with `speed` and a fixed shape size, the fader at `level`: Pan at `t`.
fn on_fader(speed: ShapeSpeed, level: f32, t: f64) -> u8 {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_speed: Some(speed),
            shape_size: Some(ShapeSize::Fixed),
            ..PlaybackChange::default()
        },
    );
    e.set_fader(pb, level, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, t);
    dmx(&e, PAN)
}

#[test]
fn fx_57_speed_on_the_fader() {
    assert_near(on_fader(ShapeSpeed::Fixed, 0.5, 1.25), 153); // as recorded
    assert_near(on_fader(ShapeSpeed::Fader, 0.5, 2.5), 153); // ×0.5
    assert_near(on_fader(ShapeSpeed::Fader, 1.0, 1.25), 153); // full: as recorded
    assert_near(on_fader(ShapeSpeed::Fader200, 0.5, 1.25), 153); // half: as recorded
    assert_near(on_fader(ShapeSpeed::Fader200, 1.0, 0.625), 153); // full: ×2
}

#[test]
fn fx_57_a_fader_move_never_jumps_the_clock() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_speed: Some(ShapeSpeed::Fader),
            shape_size: Some(ShapeSize::Fixed),
            ..PlaybackChange::default()
        },
    );
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.0); // θ = 1
    e.set_fader(pb, 0.5, 1.0).unwrap();
    tick_to(&mut e, 1.0, 1.5); // θ = 1 + 0.5 · 0.5 = 1.25
    assert_near(dmx(&e, PAN), 153);
}

#[test]
fn fx_57_zero_kills_the_playback_as_before() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_speed: Some(ShapeSpeed::Fader),
            ..PlaybackChange::default()
        },
    );
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.0);
    e.set_fader(pb, 0.0, 1.0).unwrap();
    tick_to(&mut e, 1.0, 1.5);
    assert!(
        !e.playback_state(pb).unwrap().is_active(),
        "killed (PBK-19)"
    );
}

#[test]
fn shw_36_playback_options_save_and_load_with_their_defaults() {
    let mut e = rig();
    let pb = line_cue(&mut e, SizeSource::Own, SpeedSource::Free);
    let v = as_json(&e);
    let saved = &v["playbacks"]["playbacks"][0];
    for key in ["shape_speed_source", "shape_size_source", "shape_speed"] {
        assert!(saved.get(key).is_none(), "{key} at its default is left out");
    }
    change(
        &mut e,
        pb,
        PlaybackChange {
            shape_speed_source: Some(ShapeSpeedSource::Rate(1)),
            shape_size_source: Some(ShapeSizeSource::Size(2)),
            shape_speed: Some(ShapeSpeed::Fader200),
            ..PlaybackChange::default()
        },
    );
    let v = as_json(&e);
    let saved = &v["playbacks"]["playbacks"][0];
    assert_eq!(saved["shape_speed_source"], json!({"Rate": 1}));
    assert_eq!(saved["shape_size_source"], json!({"Size": 2}));
    assert_eq!(saved["shape_speed"], json!("Fader200"));
    let json = e.to_show(meta()).to_json();
    let (show, _) = Show::from_json(&json).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.playback(pb), e.playback(pb));
}
