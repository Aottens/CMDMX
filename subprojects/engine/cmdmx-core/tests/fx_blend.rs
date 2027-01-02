//! Blending layers (P2-11): `specs/modules/effects.md` FX-91, 92 and `showfile.md` SHW-42.
//! The wheels per kind (FX-93) are in `tests/fx_wheels.rs`; the IPC key is in the daemon's
//! `ipc.rs` (`fx_92_…`); every older scenario's bytes are `tests/fx_67_golden.rs`.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `Blend::{Over, Add, Max, Multiply}` (serde `"Over"`, …; `Default` is `Over`) and
//!   `Entry.blend: Blend` (serde default `Over`, so an older show plays as before).
//! - `EffectSet::Blend(Blend)` (`{"blend": "Add"}`, name "blend") sets it on the current entry; on
//!   a relative entry or a path anything but `Over` is refused (`CoreError::InvalidOption`, with
//!   "A relative effect already adds" or "Blend works on single values and colours"), nothing
//!   changes.
//! - The merge (FX-91): with *v* the value below and *x* the entry's own output scaled by its size
//!   (a scalar wave size · *w*; a colour shape or a map size · *e* per component): `Over` as FX-05,
//!   `Add` *v* + *x*, `Max` the higher per component, `Multiply` *v* · (1 − size + *x*); then the
//!   clamp. A playback's absolute entry on an `Htp` attribute ignores `Add` and `Max` (FX-63);
//!   with `Multiply` it is a dip (FX-105, `tests/fx_dip.rs`).
//!
//! Sine: *w*(θ) = (1 − cos 2πθ) / 2, so *w* is 0 at θ 0, ½ at θ ¼ and 1 at θ ½.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{
    Blend, ColourShape, EffectApply, EffectSet, Entry, EntryId, Mode, Shape, Stack, Wave,
};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Palette, Record, Timing, Window};
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackRecord};
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::undo::History;
use cmdmx_core::CoreError;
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

/// The church rig (one-channel pars 201–208 at 21–28) plus an RGB par 251 @41 (Dimmer 41, R 42,
/// G 43, B 44) and a spot 311 @49 (Pan 49, Tilt 50).
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    patch(&mut e, 251, "rgb", 41);
    patch(&mut e, 311, "spot", 49);
    e
}

fn entry(e: &Engine, id: EntryId) -> &Entry {
    e.effects().iter().find(|x| x.id == id).unwrap()
}

fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

#[track_caller]
fn assert_dmx(e: &Engine, address: u16, expected: u8) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "address {address}: expected {expected}, got {got}"
    );
}

fn rgb(e: &Engine) -> [u8; 3] {
    [dmx(e, 42), dmx(e, 43), dmx(e, 44)]
}

#[track_caller]
fn assert_rgb(e: &Engine, expected: [u8; 3], what: &str) {
    let got = rgb(e);
    let near = got.iter().zip(expected).all(|(g, x)| g.abs_diff(x) <= 1);
    assert!(near, "{what}: expected {expected:?}, got {got:?}");
}

fn c(r: f32, g: f32, b: f32) -> TargetColour {
    TargetColour { r, g, b }
}

fn set(e: &mut Engine, sets: impl IntoIterator<Item = EffectSet>) {
    for s in sets {
        e.effect_set(s).unwrap();
    }
}

const COLOUR_MIX: EffectApply = EffectApply::Shape {
    shape: Shape::Colour(ColourShape::ColourMix),
    attribute: None,
};

/// FX-91's example on par 251: a ColourMix cyan and black (crossfade 100 %) and on top, stacked
/// `Add`, a ColourMix magenta and black at phase 180° with `blend`. 60 BPM, size 1: at θ 0 the
/// first gives cyan and the second black, at θ ¼ each gives its colour at half, at θ ½ the first
/// gives black and the second magenta.
fn cyan_and_magenta(blend: Blend) -> Engine {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    select(&mut e, &[251]);
    e.effect_apply(&COLOUR_MIX).unwrap();
    let common = [
        EffectSet::Crossfade(1.0),
        EffectSet::Size(1.0),
        EffectSet::Bpm(60.0),
    ];
    set(&mut e, common.clone());
    set(
        &mut e,
        [EffectSet::Colours(vec![c(0.0, 1.0, 1.0), c(0.0, 0.0, 0.0)])],
    );
    e.effect_apply_stacked(&COLOUR_MIX, Stack::Add).unwrap();
    set(&mut e, common);
    set(
        &mut e,
        [
            EffectSet::Colours(vec![c(1.0, 0.0, 1.0), c(0.0, 0.0, 0.0)]),
            EffectSet::Phase(180.0),
            EffectSet::Blend(blend),
        ],
    );
    e.tick(0.0);
    e
}

// ---------- FX-91: blend ----------

#[test]
fn fx_91_blend_is_over_by_default_and_has_four_values() {
    assert_eq!(Blend::default(), Blend::Over);
    for (b, name) in [
        (Blend::Over, "Over"),
        (Blend::Add, "Add"),
        (Blend::Max, "Max"),
        (Blend::Multiply, "Multiply"),
    ] {
        assert_eq!(serde_json::to_value(b).unwrap(), json!(name));
    }
    let e: Entry = serde_json::from_value(json!({
        "shape": {"Wave": "Sine"}, "attributes": ["Dimmer"],
    }))
    .unwrap();
    assert_eq!(e.blend, Blend::Over, "an entry without the key is Over");
    assert_eq!(EffectSet::Blend(Blend::Add).name(), "blend");
    let set: EffectSet = serde_json::from_value(json!({"blend": "Max"})).unwrap();
    assert_eq!(set, EffectSet::Blend(Blend::Max));
}

#[test]
fn fx_91_over_is_the_top_layer_as_before() {
    let mut e = cyan_and_magenta(Blend::Over);
    assert_rgb(&e, [0, 0, 0], "θ 0: the top layer's black");
    tick_to(&mut e, 0.0, 0.25);
    assert_rgb(&e, [128, 0, 128], "θ ¼: the top layer's half magenta");
}

#[test]
fn fx_91_cyan_and_magenta_added_run_through_both() {
    let mut e = cyan_and_magenta(Blend::Add);
    assert_rgb(&e, [0, 255, 255], "θ 0: cyan + black");
    tick_to(&mut e, 0.0, 0.25);
    assert_rgb(&e, [128, 128, 255], "θ ¼: half cyan + half magenta");
    tick_to(&mut e, 0.25, 0.5);
    assert_rgb(&e, [255, 0, 255], "θ ½: black + magenta");
}

#[test]
fn fx_91_max_takes_the_higher_per_component() {
    let mut e = cyan_and_magenta(Blend::Max);
    assert_rgb(&e, [0, 255, 255], "θ 0");
    tick_to(&mut e, 0.0, 0.25);
    assert_rgb(&e, [128, 128, 128], "θ ¼: max((0, ½, ½), (½, 0, ½))");
}

/// Par 201 at 0.6 in the programmer with an absolute Dimmer Sine (60 BPM) of `size`, `blend`.
fn dimmer_sine(size: f32, blend: Blend) -> Engine {
    let mut e = rig();
    e.set_programmer_value(201, "Dimmer", 0.6).unwrap();
    select(&mut e, &[201]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
    set(
        &mut e,
        [
            EffectSet::Mode(Mode::Absolute),
            EffectSet::Size(size),
            EffectSet::Bpm(60.0),
            EffectSet::Blend(blend),
        ],
    );
    e.tick(0.0);
    e
}

#[test]
fn fx_91_add_on_a_level_adds_size_times_w_and_clamps() {
    let mut e = dimmer_sine(0.5, Blend::Add);
    assert_dmx(&e, 21, 153); // 0.6 + 0.5 · 0
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 21, 217); // 0.6 + 0.5 · ½
    tick_to(&mut e, 0.25, 0.5);
    assert_dmx(&e, 21, 255); // 0.6 + 0.5 · 1 = 1.1, clamped
}

#[test]
fn fx_91_max_on_a_level() {
    let mut e = dimmer_sine(0.8, Blend::Max);
    assert_dmx(&e, 21, 153); // max(0.6, 0)
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 21, 153); // max(0.6, 0.4)
    tick_to(&mut e, 0.25, 0.5);
    assert_dmx(&e, 21, 204); // max(0.6, 0.8)
}

#[test]
fn fx_91_multiply_scales_the_value_below_by_the_shape() {
    let mut e = dimmer_sine(0.5, Blend::Multiply);
    assert_dmx(&e, 21, 77); // 0.6 · (1 − 0.5 + 0)
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 21, 115); // 0.6 · (1 − 0.5 + 0.25)
    tick_to(&mut e, 0.25, 0.5);
    assert_dmx(&e, 21, 153); // 0.6 · (1 − 0.5 + 0.5)
    let mut e = dimmer_sine(0.0, Blend::Multiply);
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 21, 153); // size 0 leaves v
}

#[test]
fn fx_91_a_multiply_dimmer_wave_over_a_cue_dims_its_intensities() {
    let mut e = rig();
    for id in [201, 202] {
        e.set_programmer_value(id, "Dimmer", 0.8).unwrap();
    }
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    e.clear();
    e.set_fader(pb, 1.0, 0.0).unwrap();
    select(&mut e, &[201]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
    set(
        &mut e,
        [
            EffectSet::Size(1.0),
            EffectSet::Bpm(60.0),
            EffectSet::Blend(Blend::Multiply),
        ],
    );
    e.tick(0.0);
    assert_dmx(&e, 21, 0); // 0.8 · 0
    assert_dmx(&e, 22, 204); // 202 is no member
    tick_to(&mut e, 0.0, 0.25);
    assert_dmx(&e, 21, 102); // 0.8 · ½
    tick_to(&mut e, 0.25, 0.5);
    assert_dmx(&e, 21, 204); // 0.8 · 1
}

#[test]
fn fx_91_blend_is_refused_on_a_relative_entry_and_on_a_path() {
    let mut e = rig();
    e.set_programmer_value(311, "Pan", 0.5).unwrap();
    select(&mut e, &[311]);
    let tilt = e
        .effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: Some("Tilt".into()),
        })
        .unwrap();
    assert_eq!(entry(&e, tilt).params.mode, Mode::Relative);
    let err = e.effect_set(EffectSet::Blend(Blend::Add)).unwrap_err();
    assert!(
        matches!(&err, CoreError::InvalidOption(m) if m.contains("A relative effect already adds")),
        "{err:?}"
    );
    assert_eq!(entry(&e, tilt).blend, Blend::Over);
    e.effect_set(EffectSet::Blend(Blend::Over)).unwrap();

    let circle = e.effect_apply(&EffectApply::Look("Circle".into())).unwrap();
    e.effect_set(EffectSet::Mode(Mode::Absolute)).unwrap();
    let err = e.effect_set(EffectSet::Blend(Blend::Max)).unwrap_err();
    assert!(
        matches!(&err, CoreError::InvalidOption(m) if m.contains("Blend works on single values and colours")),
        "{err:?}"
    );
    assert_eq!(entry(&e, circle).blend, Blend::Over);
}

#[test]
fn fx_91_a_playbacks_absolute_htp_entry_ignores_its_blend() {
    // As fx_63_an_absolute_add_shape_takes_the_place_of_the_level: the shape takes the place of
    // the playback's level with `Add` and `Max` too; `Multiply` is a dip (FX-105).
    for blend in [Blend::Add, Blend::Max] {
        let mut e = rig();
        e.set_programmer_value(201, "Dimmer", 0.6).unwrap();
        select(&mut e, &[201]);
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::RampUp),
            attribute: None,
        })
        .unwrap();
        set(
            &mut e,
            [
                EffectSet::Size(1.0),
                EffectSet::Bpm(60.0),
                EffectSet::Blend(blend),
            ],
        );
        let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        e.clear();
        e.clear();
        e.set_fader(pb, 1.0, 0.0).unwrap();
        tick_to(&mut e, -TICK, 0.5);
        assert_dmx(&e, 21, 128);
        tick_to(&mut e, 0.5, 0.75);
        assert_dmx(&e, 21, 191);
    }
}

#[test]
fn fx_91_a_map_added_over_a_red_base_gives_magenta() {
    for (blend, expected) in [
        (Blend::Over, [0, 0, 255]),
        (Blend::Add, [255, 0, 255]),
        (Blend::Max, [255, 0, 255]),
        (Blend::Multiply, [0, 0, 0]),
    ] {
        let mut e = rig();
        let place = PlaceEdit {
            x: Some(0.0),
            y: Some(0.0),
            ..Default::default()
        };
        e.patch_place(&[251], &place).unwrap();
        e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
        select(&mut e, &[251]);
        e.set_colour(0.0, 1.0).unwrap(); // red
        let map: Entry = serde_json::from_value(json!({
            "shape": {"Map": "Linear"},
            "attributes": ["Colour"],
            "params": {"size": 1.0, "bpm": 0.0, "crossfade": 0.0, "mode": "Absolute"},
            "colours": [{"r": 0.0, "g": 0.0, "b": 1.0}, {"r": 0.0, "g": 0.0, "b": 1.0}],
            "map": {},
            "blend": blend,
        }))
        .unwrap();
        let mut p = Palette {
            id: 101,
            number: 1,
            window: Window::Colours,
            handle: 1,
            legend: String::new(),
            icon: None,
            global: Default::default(),
            shared: Default::default(),
            shared_cells: Default::default(),
            fixtures: Default::default(),
            effects: Vec::new(),
        };
        p.effects.push(map);
        e.add_palette(p).unwrap();
        let id = e.effect_apply(&EffectApply::Palette(1)).unwrap();
        assert_eq!(entry(&e, id).blend, blend, "the palette's entry keeps it");
        e.tick(0.0);
        assert_rgb(&e, expected, &format!("{blend:?}"));
    }
}

// ---------- FX-92: blend everywhere ----------

#[test]
fn fx_92_setting_the_blend_is_an_undo_step() {
    let mut e = rig();
    let mut h = History::default();
    let id = h
        .edit(&mut e, "Effect", None, |e| {
            select(e, &[201]);
            e.effect_apply(&EffectApply::Look("Dimmer wave".into()))
        })
        .unwrap();
    h.edit(&mut e, "Effect blend", None, |e| {
        e.effect_set(EffectSet::Blend(Blend::Multiply))
    })
    .unwrap();
    assert_eq!(entry(&e, id).blend, Blend::Multiply);
    h.undo(&mut e).unwrap();
    assert_eq!(entry(&e, id).blend, Blend::Over);
}

#[test]
fn fx_92_recording_a_cue_and_a_palette_keeps_the_blend() {
    let mut e = cyan_and_magenta(Blend::Add);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let blends: Vec<Blend> = (e.playback(pb).unwrap().cues[0].effects.iter())
        .map(|x| x.blend)
        .collect();
    assert_eq!(blends, [Blend::Over, Blend::Add]);
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    let palette = e.palettes().find(|p| p.id == pid).unwrap();
    let stored: Vec<Blend> = palette.effects.iter().map(|x| x.blend).collect();
    assert_eq!(stored, [Blend::Over, Blend::Add]);
    let number = palette.number;
    e.clear();
    e.clear();
    select(&mut e, &[251]);
    e.apply_palette(number, Timing::default()).unwrap();
    let made: Vec<Blend> = e.effects().iter().map(|x| x.blend).collect();
    assert_eq!(made, [Blend::Over, Blend::Add]);
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// A cue list on 1.1: spot 311 at Pan 0.5, Tilt 0.3 with an absolute Tilt Sine (size 0.5, 60
/// BPM), `Over` in Q1 and `Add` in Q2 (1 s fades). The entries pair (FX-26).
fn over_then_add() -> (Engine, u32) {
    let mut e = rig();
    let mut pb = 0;
    for (n, blend) in [(1.0, Blend::Over), (2.0, Blend::Add)] {
        e.set_programmer_value(311, "Pan", 0.5).unwrap();
        e.set_programmer_value(311, "Tilt", 0.3).unwrap();
        select(&mut e, &[311]);
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: Some("Tilt".into()),
        })
        .unwrap();
        set(
            &mut e,
            [
                EffectSet::Mode(Mode::Absolute),
                EffectSet::Size(0.5),
                EffectSet::Bpm(60.0),
                EffectSet::Blend(blend),
            ],
        );
        let record = PlaybackRecord {
            cue: Some(q(n)),
            ..PlaybackRecord::at(1, 1)
        };
        pb = e.record_playback(&record).unwrap();
        e.clear();
        e.clear();
    }
    let mut p = e.playback(pb).unwrap().clone();
    for c in p.cues.iter_mut().skip(1) {
        c.fade_in = 1.0;
        c.fade_out = Some(1.0);
    }
    e.add_playback(p);
    (e, pb)
}

#[test]
fn fx_92_on_a_go_a_changed_blend_changes_at_once() {
    let (mut e, pb) = over_then_add();
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.cuelist(Some(pb), ListAction::Go, 0.0).unwrap();
    e.tick(0.0);
    assert_dmx(&e, 50, 128); // Over: 1 − 0.5 · (1 − 0)
    tick_to(&mut e, 0.0, 1.0);
    e.cuelist(Some(pb), ListAction::Go, 1.0).unwrap();
    e.tick(1.0);
    assert_dmx(&e, 50, 77); // Add at once: 0.3 + 0.5 · 0, the clock runs on
    tick_to(&mut e, 1.0, 1.25);
    assert_dmx(&e, 50, 140); // 0.3 + 0.5 · ½
}

// ---------- SHW-42: schema 26 ----------

fn meta() -> Meta {
    Meta {
        name: "Blend".into(),
        created: "2026-12-09T09:00:00Z".into(),
        modified: "2026-12-09T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn blended_show() -> serde_json::Value {
    let mut e = cyan_and_magenta(Blend::Add);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

#[test]
fn shw_42_blend_saves_as_schema_26_and_round_trips() {
    assert_eq!(SCHEMA_VERSION, 36);
    let v = blended_show();
    assert_eq!(v["schema_version"], json!(36));
    let effects = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"];
    assert_eq!(effects[1]["blend"], json!("Add"));
    let json = v.to_string();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let again: serde_json::Value = serde_json::from_str(&loaded.to_show(meta()).to_json()).unwrap();
    assert_eq!(again, v);
}

#[test]
fn shw_42_a_schema_25_show_loads_with_every_entry_over() {
    let mut v = blended_show();
    v["schema_version"] = json!(25);
    for x in v["playbacks"]["playbacks"][0]["cues"][0]["effects"]
        .as_array_mut()
        .unwrap()
    {
        x.as_object_mut().unwrap().remove("blend");
    }
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 11, "{migrations:?}");
    assert!(migrations[0].starts_with("25 -> 26"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    let cue = &loaded.playback(1).unwrap().cues[0];
    assert_eq!(cue.effects.len(), 2);
    assert!(cue.effects.iter().all(|x| x.blend == Blend::Over));
}

#[test]
fn shw_42_a_newer_schema_is_refused() {
    let mut v = blended_show();
    v["schema_version"] = json!(37);
    assert!(Show::from_json(&v.to_string()).is_err());
}
