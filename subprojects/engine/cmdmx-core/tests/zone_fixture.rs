//! The zone as a fixture (ZNB-02): `specs/modules/zones.md` ZON-08, 09, and ZON-01's deleted zone
//! taking its values out of the programmer, cues and palettes. The maths of the picture is
//! `tests/zones.rs` (ZNB-01); this file is about where a zone's values come from.
//!
//! API under test (DECISIONS 2026-12-10, *the zone as a fixture*):
//! - Each zone owns a patched fixture: `Zone::fixture: FixtureId` (a fresh id when the zone is
//!   made). It carries the zone's handle, the profile `zone::ZONE_PROFILE` (model "Zone", the one
//!   the engine makes) in a mode for the zone's number of layers, no number (0: `Fixture n` never
//!   reaches it, `Zone n` does, n the zone id), no DMX output. It is not saved in the patch: the
//!   zone saves its fixture id and loading makes the fixture again, before groups, palettes and
//!   playbacks load.
//! - Its logical attributes, in order: `Intensity` (I, HTP, default 0), then per existing layer
//!   n (1-based) `Ln Opacity` (I, HTP; nobody proposing it is 100 %), `Ln Content` (G),
//!   `Ln Offset U`, `Ln Offset V`, `Ln Scale`, `Ln Rotation` (P), `Ln Tint` (C, a colour, default
//!   white), `Ln Speed` (Fx), `Ln Brightness` (B), all LTP but Opacity.
//! - Levels: Opacity a fraction; Content `zone::content_level(i)` = i / 255 picks entry i;
//!   Offset = 2·l − 1; Scale = 0.1 · 100^l; Rotation = 360·l degrees; Speed = 8·l − 4;
//!   Brightness = 2·l − 1. So a layer's ZNB-01 default sits at Offset 0.5, Scale 0.5, Rotation 0,
//!   Speed 0.625, Brightness 0.5.
//! - `zone_set(z, &[ZoneSet::Intensity(v)])` and `zone_layer_set` of Opacity, Offset, Scale,
//!   Rotation, Tint, Speed, Brightness put the value in the programmer on the zone's fixture (the
//!   Composer's way in). `LayerSet::Content(c)` puts `c` in the layer's content list (an equal
//!   entry is reused) and `Ln Content` on it. Blend, Contrast and Mask stay the layer's own.
//! - `Layer::contents: Vec<Content>` (1 to 64; `zone_layer_add` makes `[content]`);
//!   `Engine::zone_content_add(zone, layer, content) -> Result<usize>` (the new index).
//!   An index past the list draws nothing.
//! - ZON-09: while a cue list fades `Ln Content` from entry a to entry b, the layer draws
//!   c = lerp(c_a, c_b, k), alpha lerp(α_a, α_b, k) with k the fade's progress (a picture that
//!   draws nothing has α 0 and takes the other's colour); intermediate entries are never drawn.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::attribute::{AttributeGroup, AttributeKind};
use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::MapOutput;
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Record, Timing, Window};
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::playback::{Cue, CueNumber, ListAction, Playback, PlaybackRecord, Values};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::value::{Stored, Value};
use cmdmx_core::zone::{content_level, Blend, Content, LayerSet, Rect, ZoneSet, ZONE_PROFILE};
use common::{church, dmx, select};

const TICK: f64 = 0.025;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

const RED: TargetColour = TargetColour {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};
const GREEN: TargetColour = TargetColour {
    r: 0.0,
    g: 1.0,
    b: 0.0,
};
const BLUE: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 1.0,
};

fn solid(c: TargetColour) -> Content {
    Content::Solid {
        colour: c,
        palette: None,
    }
}

/// The church rig plus RGB pars 251–253 at 41, 45, 49 (Dimmer, R, G, B), placed at x 0, 1, 2,
/// and zone "Stage" over the three with `Colour` output and one Solid red layer. Nothing is in
/// the programmer: the zone is at Intensity 0.
fn stage() -> (Engine, u32, FixtureId) {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (n, id) in (251..=253).enumerate() {
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "rgb".into(),
            mode: None,
            universe: 1,
            address: 41 + 4 * u16::try_from(n).unwrap(),
        })
        .unwrap();
        let edit = PlaceEdit {
            x: Some(n as f32),
            y: Some(0.0),
            ..Default::default()
        };
        e.patch_place(&[id], &edit).unwrap();
    }
    let z = e
        .zone_create(
            "Stage",
            Rect {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 4.0,
                h: 2.0,
                rot: 0.0,
            },
        )
        .unwrap();
    e.zone_set(z, &[ZoneSet::Output(Some(MapOutput::Colour))])
        .unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    let f = e.zone(z).unwrap().fixture;
    (e, z, f)
}

/// R, G, B of par 251 after the last tick.
fn rgb(e: &Engine) -> (u8, u8, u8) {
    (dmx(e, 42), dmx(e, 43), dmx(e, 44))
}

fn near(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1 && a.2.abs_diff(b.2) <= 1
}

fn level(e: &Engine, f: FixtureId, name: &str) -> f32 {
    match e.programmer().stored_item(Item::fixture(f), name) {
        Some(Stored::Value(Value::Level(l))) => l,
        other => panic!("{name}: {other:?}"),
    }
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

fn values(f: FixtureId, entries: &[(&str, Value)]) -> Values {
    let mut v: Values = BTreeMap::new();
    for (name, value) in entries {
        v.entry(Item::fixture(f))
            .or_default()
            .insert((*name).to_string(), Stored::Value(*value));
    }
    v
}

fn cue(n: f64, fade: f32, v: Values) -> Cue {
    Cue {
        number: q(n),
        fade_in: fade,
        ..Cue::new(v)
    }
}

/// Cue list `id` on handle 1.`id` (an empty last cue keeps a one-cue list a list).
fn list(e: &mut Engine, id: u32, mut cues: Vec<Cue>) {
    if cues.len() == 1 {
        cues.push(cue(99.0, 0.0, Values::new()));
    }
    e.add_playback(Playback {
        cues,
        ..Playback::new(id, 1, u16::try_from(id).unwrap(), Values::new())
    });
}

/// Go on list `id` with its fader at full.
fn go(e: &mut Engine, id: u32, now: f64) {
    e.set_fader(id, 1.0, now).unwrap();
    e.cuelist(Some(id), ListAction::Go, now).unwrap();
}

/// Tick on the 25 ms grid from `from` to `to`, both included.
fn run(e: &mut Engine, from: f64, to: f64) {
    let mut i = (from / TICK).round() as u64;
    loop {
        let t = i as f64 * TICK;
        if t > to + 1e-9 {
            break;
        }
        e.tick(t);
        i += 1;
    }
}

fn meta() -> Meta {
    Meta {
        name: "Zones".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn names(e: &Engine, f: FixtureId) -> Vec<(String, AttributeGroup, AttributeKind, Value)> {
    let fx = e.fixture(f).unwrap();
    let mode = (e.profile(&fx.profile).unwrap())
        .mode(fx.mode.as_deref())
        .unwrap();
    mode.logical_attributes()
        .map(|l| (l.name.to_string(), l.group, l.kind, l.default))
        .collect()
}

// ---- ZON-08 a zone is a fixture -----------------------------------------------------------------

#[test]
fn zon_08_a_zone_is_patched_as_a_fixture_with_its_handle_and_no_output() {
    let (mut e, z, f) = stage();
    let zone = e.zone(z).unwrap().clone();
    let fx = e.fixture(f).unwrap();
    assert_eq!(fx.profile, ZONE_PROFILE);
    assert_eq!(fx.handle, Some(zone.handle));
    assert_eq!(fx.number, 0, "Fixture n never reaches a zone");
    assert_eq!(e.profile(ZONE_PROFILE).unwrap().model, "Zone");
    assert!(
        !(e.fixtures()).any(|o| o.id != f && o.handle == Some(zone.handle)),
        "the handle is the zone's alone"
    );
    // A second zone takes another handle and another fixture.
    let z2 = e
        .zone_create(
            "Back",
            Rect {
                x: 0.0,
                y: 9.0,
                z: 0.0,
                w: 1.0,
                h: 1.0,
                rot: 0.0,
            },
        )
        .unwrap();
    let f2 = e.zone(z2).unwrap().fixture;
    assert_ne!(f2, f);
    assert_ne!(e.zone(z2).unwrap().handle, zone.handle);
    // The zone fixture writes no DMX of its own: a zone without members at full changes nothing.
    e.tick(0.0);
    let before = e.frame(1).unwrap().clone();
    e.set_programmer_value(f2, "Intensity", 1.0).unwrap();
    e.tick(TICK);
    assert_eq!(e.frame(1).unwrap(), &before);
}

#[test]
fn zon_08_zone_n_on_the_keypad_selects_the_zone() {
    let (mut e, z, f) = stage();
    let n = z.to_string();
    e.execute_command(&["Zone", n.as_str(), "Enter"]).unwrap();
    let selected: Vec<Item> = e.programmer().items().to_vec();
    assert_eq!(selected, vec![Item::fixture(f)]);
    e.clear_selection();
    e.execute_command(&["Fixture", "1", "Thro", "1000", "Enter"])
        .unwrap();
    assert!(
        !e.programmer().items().contains(&Item::fixture(f)),
        "Fixture n never selects a zone"
    );
}

#[test]
fn zon_08_the_profile_has_intensity_and_the_attributes_of_each_layer() {
    use AttributeGroup::*;
    use AttributeKind::*;
    let (mut e, z, f) = stage();
    e.zone_layer_add(z, solid(BLUE), None).unwrap();
    let lv = |l: f32| Value::Level(l);
    let mut want = vec![("Intensity".to_string(), I, Htp, lv(0.0))];
    for n in 1..=2 {
        let a = |s: &str| format!("L{n} {s}");
        want.extend([
            (a("Opacity"), I, Htp, lv(1.0)),
            (a("Content"), G, Ltp, lv(0.0)),
            (a("Offset U"), P, Ltp, lv(0.5)),
            (a("Offset V"), P, Ltp, lv(0.5)),
            (a("Scale"), P, Ltp, lv(0.5)),
            (a("Rotation"), P, Ltp, lv(0.0)),
            (a("Tint"), C, Ltp, Value::Colour(TargetColour::WHITE)),
            (a("Speed"), Fx, Ltp, lv(0.625)),
            (a("Brightness"), B, Ltp, lv(0.5)),
        ]);
    }
    assert_eq!(names(&e, f), want);
    e.zone_layer_remove(z, 1).unwrap();
    assert_eq!(names(&e, f).len(), 10, "existing layers only");
    e.zone_layer_remove(z, 0).unwrap();
    assert_eq!(names(&e, f).len(), 1);
}

#[test]
fn zon_08_values_set_in_the_programmer_drive_the_zone() {
    let (mut e, _, f) = stage();
    e.tick(0.0);
    assert_eq!(
        rgb(&e),
        (255, 255, 255),
        "Intensity 0: the members as below"
    );
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    e.tick(TICK);
    assert_eq!(rgb(&e), (255, 0, 0));
    e.set_programmer_value(f, "L1 Opacity", 0.5).unwrap();
    e.tick(2.0 * TICK);
    // e = 0.5 red over transparent black, A = 0.5: lerp(white, (0.5, 0, 0), 0.5).
    assert!(near(rgb(&e), (191, 128, 128)), "{:?}", rgb(&e));
    e.set_programmer_value(f, "L1 Opacity", 1.0).unwrap();
    e.set_programmer_value(f, "L1 Tint", GREEN).unwrap();
    e.tick(3.0 * TICK);
    assert_eq!(rgb(&e), (0, 0, 0), "red tinted green is black");
    e.set_programmer_value(f, "L1 Tint", TargetColour::WHITE)
        .unwrap();
    e.set_programmer_value(f, "L1 Brightness", 0.0).unwrap();
    e.tick(4.0 * TICK);
    assert_eq!(rgb(&e), (0, 0, 0), "brightness −100 %");
    e.clear();
    e.clear();
    e.tick(5.0 * TICK);
    assert_eq!(rgb(&e), (255, 255, 255), "cleared: back to Intensity 0");
}

#[test]
fn zon_08_zone_set_and_layer_set_go_through_the_programmer() {
    let (mut e, z, f) = stage();
    e.zone_set(z, &[ZoneSet::Intensity(0.5)]).unwrap();
    assert_eq!(level(&e, f, "Intensity"), 0.5);
    let set = |e: &mut Engine, s: LayerSet| e.zone_layer_set(z, 0, s).unwrap();
    set(&mut e, LayerSet::Opacity(0.25));
    set(&mut e, LayerSet::Offset([-1.0, 1.0]));
    set(&mut e, LayerSet::Scale(1.0));
    set(&mut e, LayerSet::Rotation(90.0));
    set(&mut e, LayerSet::Speed(1.0));
    set(&mut e, LayerSet::Brightness(0.0));
    set(&mut e, LayerSet::Tint(GREEN));
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(close(level(&e, f, "L1 Opacity"), 0.25));
    assert!(close(level(&e, f, "L1 Offset U"), 0.0));
    assert!(close(level(&e, f, "L1 Offset V"), 1.0));
    assert!(close(level(&e, f, "L1 Scale"), 0.5));
    assert!(close(level(&e, f, "L1 Rotation"), 0.25));
    assert!(close(level(&e, f, "L1 Speed"), 0.625));
    assert!(close(level(&e, f, "L1 Brightness"), 0.5));
    assert_eq!(
        e.programmer().stored_item(Item::fixture(f), "L1 Tint"),
        Some(Stored::Value(Value::Colour(GREEN)))
    );
    assert!(
        e.zone_layer_set(z, 0, LayerSet::Opacity(2.0)).is_err(),
        "still checked against ZON-04's range"
    );
    // Blend stays the layer's own.
    set(&mut e, LayerSet::Blend(Blend::Add));
    assert_eq!(e.zone(z).unwrap().layers[0].blend, Blend::Add);
    assert_eq!(
        e.programmer().stored_item(Item::fixture(f), "L1 Blend"),
        None
    );
}

#[test]
fn zon_08_a_cue_records_the_zone_and_fades_it_on_a_go() {
    let (mut e, _, f) = stage();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    let cue = &e.playback(pb).unwrap().cues[0];
    assert_eq!(
        cue.values
            .get(&Item::fixture(f))
            .and_then(|a| a.get("Intensity")),
        Some(&Stored::Value(Value::Level(1.0))),
        "recorded like any fixture"
    );
    e.clear();
    e.clear();
    list(
        &mut e,
        1,
        vec![cue_of(f, 1.0, 2.0, &[("Intensity", Value::Level(1.0))])],
    );
    go(&mut e, 1, 0.0);
    run(&mut e, 0.0, 1.0);
    assert!(near(rgb(&e), (255, 128, 128)), "half way: {:?}", rgb(&e));
    run(&mut e, 1.0 + TICK, 2.0);
    assert_eq!(rgb(&e), (255, 0, 0));
    e.cuelist(Some(1), ListAction::Release, 2.0).unwrap();
    run(&mut e, 2.0 + TICK, 5.0);
    assert_eq!(rgb(&e), (255, 255, 255), "released");
}

fn cue_of(f: FixtureId, n: f64, fade: f32, entries: &[(&str, Value)]) -> Cue {
    cue(n, fade, values(f, entries))
}

#[test]
fn zon_08_htp_on_intensity_and_opacity_ltp_on_the_rest() {
    let (mut e, z, f) = stage();
    e.zone_layer_set(z, 0, LayerSet::Content(solid(TargetColour::WHITE)))
        .unwrap();
    e.clear();
    e.clear();
    list(
        &mut e,
        1,
        vec![cue_of(
            f,
            1.0,
            0.0,
            &[
                ("Intensity", Value::Level(0.5)),
                ("L1 Content", Value::Level(content_level(1))),
                ("L1 Tint", Value::Colour(GREEN)),
            ],
        )],
    );
    list(
        &mut e,
        2,
        vec![cue_of(
            f,
            1.0,
            0.0,
            &[
                ("Intensity", Value::Level(1.0)),
                ("L1 Tint", Value::Colour(BLUE)),
            ],
        )],
    );
    go(&mut e, 1, 0.0);
    run(&mut e, 0.0, 0.1);
    assert!(near(rgb(&e), (128, 255, 128)), "{:?}", rgb(&e));
    go(&mut e, 2, 0.2);
    run(&mut e, 0.2, 0.3);
    assert_eq!(rgb(&e), (0, 0, 255), "HTP Intensity 100 %, the latest Tint");
    // List 2 released (the 2 s release time): 50 % again and list 1's Tint.
    e.cuelist(Some(2), ListAction::Release, 0.5).unwrap();
    run(&mut e, 0.5, 3.0);
    assert!(
        near(rgb(&e), (128, 255, 128)),
        "list 2 gone: 50 % and list 1's Tint: {:?}",
        rgb(&e)
    );
}

#[test]
fn zon_08_a_masters_fader_scales_the_zone() {
    let (mut e, _, f) = stage();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    e.clear();
    e.clear();
    e.set_fader(pb, 0.5, 0.0).unwrap();
    run(&mut e, 0.0, 0.1);
    assert!(near(rgb(&e), (255, 128, 128)), "{:?}", rgb(&e));
    e.set_grand_master(0.0).unwrap();
    run(&mut e, 0.125, 0.2);
    assert_eq!(
        rgb(&e),
        (255, 255, 255),
        "the grand master holds the zone too"
    );
}

#[test]
fn zon_08_a_palette_records_and_applies_zone_values() {
    let (mut e, z, f) = stage();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "L1 Tint", BLUE).unwrap();
    let id = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    let number = e.palette(id).unwrap().number;
    e.clear();
    e.clear();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Content(solid(TargetColour::WHITE)))
        .unwrap();
    e.apply_palette(number, Timing::default()).unwrap();
    e.tick(0.0);
    assert_eq!(rgb(&e), (0, 0, 255));
}

#[test]
fn zon_01_deleting_a_zone_takes_its_values_out_of_the_programmer_cues_and_palettes() {
    let (mut e, z, f) = stage();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "L1 Tint", BLUE).unwrap();
    let pal = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    let before = e.edit_state();
    e.zone_delete(z).unwrap();
    assert!(e.fixture(f).is_none());
    assert!(e
        .programmer()
        .stored_item(Item::fixture(f), "Intensity")
        .is_none());
    assert!(!e.programmer().items().contains(&Item::fixture(f)));
    assert!(
        (e.playback(pb).unwrap().cues.iter()).all(|c| !c.values.contains_key(&Item::fixture(f)))
    );
    assert!(e
        .palette(pal)
        .is_none_or(|p| !p.fixtures.contains_key(&Item::fixture(f))));
    e.restore_edit_state(before);
    assert_eq!(e.zone(z).unwrap().fixture, f);
    assert!(
        e.fixture(f).is_some(),
        "undo brings the zone's fixture back"
    );
    assert!(e.playback(pb).unwrap().cues[0]
        .values
        .contains_key(&Item::fixture(f)));
}

#[test]
fn zon_08_a_saved_show_keeps_the_zone_fixture_out_of_the_patch_and_its_values_in_cues() {
    let (mut e, z, f) = stage();
    e.zone_content_add(z, 0, solid(BLUE)).unwrap();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    e.set_programmer_value(f, "L1 Content", content_level(1))
        .unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    let show = e.to_show(meta());
    assert!(
        show.patch.fixtures.iter().all(|x| x.id != f),
        "the zone fixture is not in the patch"
    );
    assert!(!show.profiles.contains_key(ZONE_PROFILE));
    let (show, _) = Show::from_json(&show.to_json()).unwrap();
    let (mut back, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back.zone(z).unwrap().fixture, f);
    assert_eq!(back.zone(z).unwrap().layers[0].contents.len(), 2);
    assert_eq!(
        back.fixture(f).unwrap().handle,
        Some(back.zone(z).unwrap().handle)
    );
    assert!(back.playback(pb).unwrap().cues[0]
        .values
        .contains_key(&Item::fixture(f)));
    back.set_fader(pb, 1.0, 0.0).unwrap();
    run(&mut back, 0.0, 0.1);
    assert_eq!(rgb(&back), (0, 0, 255));
}

// ---- ZON-09 content in cues --------------------------------------------------------------------

#[test]
fn zon_09_each_layer_keeps_a_content_list_of_up_to_64() {
    let (mut e, z, _) = stage();
    assert_eq!(e.zone(z).unwrap().layers[0].contents, vec![solid(RED)]);
    assert_eq!(e.zone_content_add(z, 0, solid(BLUE)), Ok(1));
    assert_eq!(
        e.zone(z).unwrap().layers[0].contents,
        vec![solid(RED), solid(BLUE)]
    );
    for _ in 2..64 {
        e.zone_content_add(z, 0, solid(GREEN)).unwrap();
    }
    assert!(e.zone_content_add(z, 0, solid(GREEN)).is_err(), "65th");
    assert!(
        e.zone_content_add(z, 1, solid(GREEN)).is_err(),
        "no layer 1"
    );
    let bad = Content::Solid {
        colour: TargetColour {
            r: 2.0,
            g: 0.0,
            b: 0.0,
        },
        palette: None,
    };
    let mut e2 = stage().0;
    assert!(e2.zone_content_add(z, 0, bad).is_err(), "validated");
    assert_eq!(e2.zone(z).unwrap().layers[0].contents.len(), 1);
}

#[test]
fn zon_09_ln_content_picks_an_entry() {
    let (mut e, z, f) = stage();
    e.zone_content_add(z, 0, solid(BLUE)).unwrap();
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    e.tick(0.0);
    assert_eq!(rgb(&e), (255, 0, 0), "nobody proposes it: entry 0");
    e.set_programmer_value(f, "L1 Content", content_level(1))
        .unwrap();
    e.tick(TICK);
    assert_eq!(rgb(&e), (0, 0, 255));
    e.set_programmer_value(f, "L1 Content", content_level(5))
        .unwrap();
    e.tick(2.0 * TICK);
    assert_eq!(rgb(&e), (255, 255, 255), "past the list: draws nothing");
}

#[test]
fn zon_09_layer_set_content_lists_it_and_picks_it() {
    let (mut e, z, f) = stage();
    e.zone_layer_set(z, 0, LayerSet::Content(solid(GREEN)))
        .unwrap();
    assert_eq!(
        e.zone(z).unwrap().layers[0].contents,
        vec![solid(RED), solid(GREEN)]
    );
    assert_eq!(level(&e, f, "L1 Content"), content_level(1));
    e.zone_layer_set(z, 0, LayerSet::Content(solid(RED)))
        .unwrap();
    assert_eq!(e.zone(z).unwrap().layers[0].contents.len(), 2, "reused");
    assert_eq!(level(&e, f, "L1 Content"), content_level(0));
}

/// List 1: Q1 Intensity 100 % and entry 0 (red) at once, Q2 entry 2 over `fade`; the layer's
/// list is red, green, `third`.
fn content_list(fade: f32, third: Content) -> (Engine, FixtureId) {
    let (mut e, z, f) = stage();
    e.zone_content_add(z, 0, solid(GREEN)).unwrap();
    e.zone_content_add(z, 0, third).unwrap();
    list(
        &mut e,
        1,
        vec![
            cue_of(
                f,
                1.0,
                0.0,
                &[
                    ("Intensity", Value::Level(1.0)),
                    ("L1 Content", Value::Level(content_level(0))),
                ],
            ),
            cue_of(
                f,
                2.0,
                fade,
                &[("L1 Content", Value::Level(content_level(2)))],
            ),
        ],
    );
    go(&mut e, 1, 0.0);
    run(&mut e, 0.0, 0.5);
    assert_eq!(rgb(&e), (255, 0, 0));
    go(&mut e, 1, 0.5);
    (e, f)
}

#[test]
fn zon_09_a_go_crossfades_the_content_over_the_fade_time() {
    let (mut e, _) = content_list(2.0, solid(BLUE));
    run(&mut e, 0.5, 1.5);
    assert!(
        near(rgb(&e), (128, 0, 128)),
        "half way from red to blue, never green: {:?}",
        rgb(&e)
    );
    run(&mut e, 1.5 + TICK, 2.5);
    assert_eq!(rgb(&e), (0, 0, 255));
}

#[test]
fn zon_09_with_no_fade_time_the_content_changes_at_once() {
    let (mut e, _) = content_list(0.0, solid(BLUE));
    run(&mut e, 0.5, 0.5);
    assert_eq!(rgb(&e), (0, 0, 255));
}

#[test]
fn zon_09_a_crossfade_into_nothing_fades_the_alpha() {
    let ndi = Content::Ndi {
        source: "Beamer".into(),
    };
    let (mut e, _) = content_list(2.0, ndi);
    run(&mut e, 0.5, 1.5);
    // Red at α 0.5 over transparent black: e = (0.5, 0, 0), A = 0.5 → lerp(white, e, 0.5).
    assert!(near(rgb(&e), (191, 128, 128)), "{:?}", rgb(&e));
    run(&mut e, 1.5 + TICK, 2.5);
    assert_eq!(rgb(&e), (255, 255, 255), "the NDI layer draws nothing yet");
}

/// FIX-30: a cue that records `Ln Opacity 0` hides the layer: a recorded 0 is a 0, not "nobody
/// proposing" (100 %). A layer nobody sets keeps its default (100 %).
#[test]
fn zon_08_a_layer_a_cue_records_at_opacity_0_does_not_draw() {
    let (mut e, z, f) = stage();
    e.zone_layer_add(z, solid(TargetColour::WHITE), None)
        .unwrap();
    e.clear();
    e.clear();
    list(
        &mut e,
        1,
        vec![cue_of(
            f,
            1.0,
            0.0,
            &[
                ("Intensity", Value::Level(1.0)),
                ("L2 Opacity", Value::Level(0.0)),
            ],
        )],
    );
    go(&mut e, 1, 0.0);
    run(&mut e, 0.0, 0.1);
    assert_eq!(
        rgb(&e),
        (255, 0, 0),
        "the white layer at 0 draws nothing over the red"
    );

    // Recorded from the programmer, the same.
    let (mut e, z, f) = stage();
    e.zone_layer_add(z, solid(TargetColour::WHITE), None)
        .unwrap();
    select(&mut e, &[f]);
    e.set_programmer_value(f, "Intensity", 1.0).unwrap();
    e.set_programmer_value(f, "L2 Opacity", 0.0).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    e.clear();
    e.clear();
    e.set_fader(pb, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.1);
    assert_eq!(rgb(&e), (255, 0, 0), "recorded from the programmer");

    // Nobody sets L2 Opacity: the white layer draws at 100 %.
    let (mut e, z, f) = stage();
    e.zone_layer_add(z, solid(TargetColour::WHITE), None)
        .unwrap();
    e.clear();
    e.clear();
    list(
        &mut e,
        1,
        vec![cue_of(f, 1.0, 0.0, &[("Intensity", Value::Level(1.0))])],
    );
    go(&mut e, 1, 0.0);
    run(&mut e, 0.0, 0.1);
    assert_eq!(rgb(&e), (255, 255, 255), "default 100 %");
}

// ---- ENG-29 looks of one priority changing over ---------------------------------------------------

#[test]
fn eng_29_two_high_looks_that_hide_a_zone_change_over_without_showing_it() {
    let (mut e, _, f) = stage();
    let at = |level: f32| {
        let mut v = Values::new();
        (v.entry(f.into()).or_default()).insert("Intensity".to_string(), level.into());
        v
    };
    let high = |id: u32, fade_in: f32| Playback {
        priority: cmdmx_core::playback::Priority::High,
        cues: vec![Cue {
            fade_in,
            ..Cue::new(at(0.0))
        }],
        ..Playback::new(id, 1, id as u16, Values::new())
    };
    e.add_playback(Playback::new(11, 1, 11, at(1.0)));
    e.add_playback(high(12, 0.0));
    e.add_playback(high(13, 4.0));
    let mut tick = {
        let mut k = 0_u32;
        move |e: &mut Engine, n: u32| {
            for _ in 0..n {
                e.tick(f64::from(k) * TICK);
                k += 1;
            }
            f64::from(k) * TICK
        }
    };
    let without = {
        tick(&mut e, 2);
        rgb(&e)
    };
    e.set_fader(11, 1.0, 0.05).unwrap();
    let t = tick(&mut e, 4);
    assert_ne!(rgb(&e), without, "the zone shows");
    e.set_fader(12, 1.0, t).unwrap();
    let t = tick(&mut e, 4);
    assert_eq!(rgb(&e), without, "hidden by the first High look");
    e.set_fader(13, 1.0, t).unwrap();
    let t = tick(&mut e, 8);
    e.set_fader(12, 0.0, t).unwrap();
    for k in 0..200 {
        tick(&mut e, 1);
        assert_eq!(rgb(&e), without, "tick {k} after the first one went");
    }
}

#[test]
fn eng_30_a_look_that_hides_a_zone_lets_go_without_a_step() {
    let (mut e, _, f) = stage();
    let at = |level: f32| {
        let mut v = Values::new();
        (v.entry(f.into()).or_default()).insert("Intensity".to_string(), level.into());
        v
    };
    e.add_playback(Playback::new(11, 1, 11, at(1.0)));
    e.add_playback(Playback {
        priority: cmdmx_core::playback::Priority::High,
        release_time: Some(4.0),
        ..Playback::new(12, 1, 12, at(0.0))
    });
    let mut light = Vec::new();
    for k in 0..200_u32 {
        let t = f64::from(k) * TICK;
        match k {
            0 => e.set_fader(11, 1.0, t).unwrap(),
            10 => e.set_fader(12, 1.0, t).unwrap(),
            20 => e.release_playback(12, t).unwrap(),
            _ => {}
        }
        e.tick(t);
        let (r, g, b) = rgb(&e);
        light.push(i32::from(r) + i32::from(g) + i32::from(b));
    }
    let (open, hidden) = (light[8], light[18]);
    // Without the zone the lamp is white, so the look going lets the light sum fall.
    assert!(open < hidden, "the zone shows, then not: {open}, {hidden}");
    for k in 20..199 {
        let step = light[k] - light[k + 1];
        assert!(
            (0..=24).contains(&step),
            "tick {k}: {} to {}",
            light[k],
            light[k + 1]
        );
    }
    assert_eq!(light[199], open);
}
