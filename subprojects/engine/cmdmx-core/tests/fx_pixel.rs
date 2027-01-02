//! Pixel effects (P2-10, ADR-014): `specs/modules/effects.md` FX-82..85, 87..89 and `plan.md`
//! PLN-27. The `Text` and `Image` sources, images in the show, schema 25 and the IPC keys (FX-84
//! text/image, FX-86, FX-90, SHW-41) are PIX-02's; the allocation check of FX-89 is
//! `tests/fx_pixel_alloc.rs`; FX-89's old bytes are `fx_89_…` in `tests/fx_67_golden.rs`.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `Shape::Map(MapSource)` (serde `{"Map": "Linear"}`), `MapSource::{Linear, Radial, Sweep,
//!   Noise}` (PIX-02 adds `Text`, `Image`). Two `Map` shapes are "the same shape" (FX-26, 65) only
//!   with the same source, and `EffectSet::Shape(Shape::Map(other))` swaps the source (FX-53).
//! - `MapOutput::{Colour, Dimmer, Both}`.
//! - `Map { output: MapOutput, angle: f32 (degrees 0..=360), zoom: f32 (0.1..=10, 1 = 100 %),
//!   centre: [f32; 2] (each 0..=1), repeat: u8 (1..=16) }`, `Default` = `Colour`, 0, 1.0,
//!   [0.5, 0.5], 1; serde `#[serde(default)]` on every key. PIX-02 adds `text` and `image`.
//! - `Entry::map: Option<Map>` (serde default `None`, left out while `None`); a `Map` entry's
//!   colours are `Entry::colours` (2..=8) and its crossfade `params.crossfade`. Its `attributes` are
//!   `["Colour"]`, `["Dimmer"]` or `["Colour", "Dimmer"]` by its output.
//! - `Entry::unplaced(&self) -> usize`: the members without a place (no canvas point).
//! - `canvas_points(&[Option<(f32, f32)>]) -> Vec<Option<(f32, f32)>>` (FX-82, pure).
//! - `EffectSet::{Angle(f32), Zoom(f32), Centre([f32; 2]), Repeat(u8), Output(MapOutput)}`;
//!   `EffectSet::Colours` also takes 2..=8 colours on a `Map` entry. Out of range or on an entry
//!   that is no map: refused (`CoreError::InvalidOption`), nothing changes.
//! - `cmdmx_core::patch::Place::cell_pitch: f32` (serde default 0.1, left out at 0.1;
//!   `Place::default()` holds 0.1), `Place::cell_xy(&self, index: usize, cells: usize) -> (f32, f32)`
//!   (0-based index), `PlaceEdit::cell_pitch: Option<f32>` (0.01..=2, else
//!   `CoreError::InvalidPlace` naming `cell_pitch`).
//!
//! The picture (the build's reading of FX-83/84 where the spec leaves the formula open; DECISIONS):
//! - Canvas point (u, v) of a member; `a` = angle in radians, `(cu, cv)` = centre, `z` = zoom.
//! - Band coordinate across the canvas: `s = ((u − cu)·cos a − (v − cv)·sin a) / z + ½`. The
//!   canvas is half-open for bands: `s' = ½ + (s − ½) · 0.9999`, so a point on the far edge lies in
//!   the last band and a two-colour split over a row shows each half its colour.
//! - Member θ: `t = member_theta(direction, θ_total, 0, 0)` (phase and spread do not apply).
//! - `Linear`: `colour_mix(colours, s'·repeat − t, crossfade)`.
//! - `Radial`: `r = 2·hypot(u − cu, v − cv) / z`, `r' = 0.9999·r`,
//!   `colour_mix(colours, r'·repeat − t, crossfade)` (Forward moves outwards).
//! - `Sweep`: `φ = atan2(−(v − cv), u − cu) / 2π` (clockwise from +u, seen from above),
//!   `colour_mix(colours, repeat·(φ − angle/360 − t), crossfade)`; zoom does not apply.
//! - `Noise`: smooth value noise over (u, v) at 4 / zoom lattice cells across the canvas and over
//!   t (one lattice step per cycle), from the entry's seed; its value n in 0..=1 picks a colour on
//!   the gradient through `colours` (the first at 0, the last at 1).
//! - Output (FX-85): `Colour` = lerp(base, e, size); `Dimmer` = top − size·(1 − max(e.r, e.g, e.b)).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{
    canvas_points, hue_shift, EffectApply, EffectSet, Entry, Map, MapOutput, MapSource, Shape,
    Stack, LOOKS,
};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Cell, Palette, Record, Window};
use cmdmx_core::patch::{Fixture, FixtureId, Place, PlaceEdit};
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackRecord};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::CoreError;
use common::{church, dmx, select};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

/// Three RGB cells (1–3, 4–6, 7–9), nothing on the fixture itself.
const BAR: &str = r#"{ "manufacturer": "T", "model": "Bar", "source": "channel-list", "modes": [ {
  "name": "9ch", "footprint": 9, "attributes": [],
  "cells": [
    { "colour": { "system": "RGB", "components": [ { "channel": 1 }, { "channel": 2 }, { "channel": 3 } ] }, "attributes": [] },
    { "colour": { "system": "RGB", "components": [ { "channel": 4 }, { "channel": 5 }, { "channel": 6 } ] }, "attributes": [] },
    { "colour": { "system": "RGB", "components": [ { "channel": 7 }, { "channel": 8 }, { "channel": 9 } ] }, "attributes": [] } ] } ] }"#;

const R: (u8, u8, u8) = (255, 0, 0);
const G: (u8, u8, u8) = (0, 255, 0);
const B: (u8, u8, u8) = (0, 0, 255);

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

/// The church rig (one-channel pars 201–208 at 21–28) plus RGB pars 251–255 at 41, 45, 49, 53,
/// 57 (Dimmer, then R, G, B) and a bar 901 of three RGB cells at 61 (cell n at 61 + 3(n − 1)).
/// Nothing is placed.
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    e.add_profile("bar", Profile::from_json(BAR).unwrap())
        .unwrap();
    for (n, id) in (251..=255).enumerate() {
        patch(&mut e, id, "rgb", 41 + 4 * u16::try_from(n).unwrap());
    }
    patch(&mut e, 901, "bar", 61);
    e
}

fn address(id: FixtureId) -> u16 {
    41 + 4 * u16::try_from(id - 251).unwrap()
}

fn at(e: &mut Engine, id: FixtureId, x: f32, y: f32) {
    let edit = PlaceEdit {
        x: Some(x),
        y: Some(y),
        ..Default::default()
    };
    e.patch_place(&[id], &edit).unwrap();
}

/// `ids` placed in a row along x at 0, 1, 2, … (y 0).
fn row(e: &mut Engine, ids: &[FixtureId]) {
    for (n, &id) in ids.iter().enumerate() {
        at(e, id, n as f32, 0.0);
    }
}

fn colour(r: f32, g: f32, b: f32) -> TargetColour {
    TargetColour { r, g, b }
}

fn rgb_json(c: (u8, u8, u8)) -> Json {
    json!({"r": f32::from(c.0) / 255.0, "g": f32::from(c.1) / 255.0, "b": f32::from(c.2) / 255.0})
}

/// A `Map` entry of `source` over `colours` (crossfade 0, size 1, 60 BPM unless `params` says
/// otherwise), its `map` keys from `map` (defaults for the rest), output Colour.
fn map_entry(source: &str, colours: &[(u8, u8, u8)], map: Json, params: Json) -> Entry {
    let output = map
        .get("output")
        .and_then(Json::as_str)
        .unwrap_or("Colour")
        .to_string();
    let attributes = match output.as_str() {
        "Colour" => json!(["Colour"]),
        "Dimmer" => json!(["Dimmer"]),
        _ => json!(["Colour", "Dimmer"]),
    };
    let mut p = json!({"size": 1.0, "bpm": 60.0, "crossfade": 0.0, "mode": "Absolute"});
    for (k, v) in params.as_object().unwrap() {
        p[k] = v.clone();
    }
    serde_json::from_value(json!({
        "shape": {"Map": source},
        "attributes": attributes,
        "params": p,
        "colours": colours.iter().map(|&c| rgb_json(c)).collect::<Vec<_>>(),
        "map": map,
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

/// Put `entry` in effect palette `number` (id 100 + number), select `ids`, apply it, tick 0.
fn run(e: &mut Engine, ids: &[FixtureId], number: u32, entry: Entry) {
    let mut p = palette(100 + number, number, Window::Colours);
    p.effects.push(entry);
    e.add_palette(p).unwrap();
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

#[track_caller]
fn assert_dmx(e: &Engine, address: u16, expected: u8, what: &str) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "{what}: address {address} is {got}, expected {expected}"
    );
}

/// The RGB at `first` (R), `first + 1` (G), `first + 2` (B).
fn rgb_at(e: &Engine, first: u16) -> (u8, u8, u8) {
    (dmx(e, first), dmx(e, first + 1), dmx(e, first + 2))
}

/// The colours of the RGB pars `ids`, in order.
fn pars(e: &Engine, ids: &[FixtureId]) -> Vec<(u8, u8, u8)> {
    ids.iter().map(|&id| rgb_at(e, address(id) + 1)).collect()
}

/// The colours of the bar's three cells.
fn cells(e: &Engine) -> Vec<(u8, u8, u8)> {
    (0..3).map(|n| rgb_at(e, 61 + 3 * n)).collect()
}

#[track_caller]
fn assert_colours(got: Vec<(u8, u8, u8)>, expected: &[(u8, u8, u8)], what: &str) {
    let near = |a: (u8, u8, u8), b: (u8, u8, u8)| {
        a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1 && a.2.abs_diff(b.2) <= 1
    };
    assert!(
        got.len() == expected.len() && got.iter().zip(expected).all(|(&a, &b)| near(a, b)),
        "{what}: got {got:?}, expected {expected:?}"
    );
}

#[track_caller]
fn assert_colour_eq(a: TargetColour, b: TargetColour, what: &str) {
    assert!(
        (a.r - b.r).abs() < 1e-3 && (a.g - b.g).abs() < 1e-3 && (a.b - b.b).abs() < 1e-3,
        "{what}: {a:?} vs {b:?}"
    );
}

fn clear(e: &mut Engine) {
    e.clear();
    e.clear();
    assert!(e.effects().is_empty(), "the programmer still holds effects");
}

fn meta() -> Meta {
    Meta {
        name: "Pixel".into(),
        created: "2026-12-09T09:00:00Z".into(),
        modified: "2026-12-09T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

fn the_map(e: &Engine) -> Map {
    e.effects()[0]
        .map
        .clone()
        .expect("a Map entry holds its map")
}

const ROW4: [FixtureId; 4] = [251, 252, 253, 254];

/// Pars 251–254 in a row, a still Linear red | blue split on them through palette 1, with `map`.
fn split(map: Json, params: Json) -> Engine {
    let mut e = rig();
    row(&mut e, &ROW4);
    run(&mut e, &ROW4, 1, map_entry("Linear", &[R, B], map, params));
    e
}

// ---------- FX-82: the map shape ----------

#[test]
fn fx_82_canvas_points_fill_the_longer_side_and_centre_the_shorter() {
    // A row: x is the longer side, v sits in the middle.
    let row = canvas_points(&[
        Some((-3.0, 2.0)),
        Some((-1.0, 2.0)),
        Some((1.0, 2.0)),
        Some((3.0, 2.0)),
    ]);
    let expected = [(0.0, 0.5), (1.0 / 3.0, 0.5), (2.0 / 3.0, 0.5), (1.0, 0.5)];
    for (got, want) in row.iter().zip(expected) {
        let (u, v) = got.unwrap();
        assert!(
            (u - want.0).abs() < 1e-5 && (v - want.1).abs() < 1e-5,
            "{got:?} vs {want:?}"
        );
    }
    // 2 m wide, 1 m deep: u = x / 2, v centred and kept in aspect (0.25 to 0.75). A member
    // without a place has no point and does not count to the box.
    let grid = canvas_points(&[Some((0.0, 0.0)), None, Some((2.0, 1.0)), Some((1.0, 0.0))]);
    assert_eq!(grid[1], None);
    let (u0, v0) = grid[0].unwrap();
    let (u2, v2) = grid[2].unwrap();
    let (u3, v3) = grid[3].unwrap();
    assert!(u0.abs() < 1e-5 && (v0 - 0.25).abs() < 1e-5, "{:?}", grid[0]);
    assert!(
        (u2 - 1.0).abs() < 1e-5 && (v2 - 0.75).abs() < 1e-5,
        "{:?}",
        grid[2]
    );
    assert!(
        (u3 - 0.5).abs() < 1e-5 && (v3 - 0.25).abs() < 1e-5,
        "{:?}",
        grid[3]
    );
    // A column: v runs 0 to 1 from the front, u in the middle.
    let column = canvas_points(&[Some((5.0, 4.0)), Some((5.0, 0.0))]);
    assert_eq!(column, vec![Some((0.5, 1.0)), Some((0.5, 0.0))]);
}

#[test]
fn fx_82_a_single_member_or_members_on_one_spot_sit_in_the_middle() {
    assert_eq!(canvas_points(&[Some((7.0, -3.0))]), vec![Some((0.5, 0.5))]);
    assert_eq!(
        canvas_points(&[Some((1.0, 1.0)), Some((1.0, 1.0)), None]),
        vec![Some((0.5, 0.5)), Some((0.5, 0.5)), None]
    );
    assert!(canvas_points(&[]).is_empty());
}

#[test]
fn fx_82_a_map_entry_serialises_with_its_map() {
    let e: Entry = serde_json::from_value(json!({
        "shape": {"Map": "Radial"},
        "attributes": ["Colour"],
        "map": {"angle": 90.0, "repeat": 3},
    }))
    .unwrap();
    assert_eq!(e.shape, Shape::Map(MapSource::Radial));
    let m = e.map.clone().unwrap();
    assert_eq!(
        (m.output, m.angle, m.zoom, m.centre, m.repeat),
        (MapOutput::Colour, 90.0, 1.0, [0.5, 0.5], 3)
    );
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["shape"], json!({"Map": "Radial"}));
    assert_eq!(v["map"]["repeat"], json!(3));
    // Any other entry saves no map.
    let circle: Entry =
        serde_json::from_value(json!({"shape": {"Path": "Circle"}, "attributes": ["Pan", "Tilt"]}))
            .unwrap();
    assert!(circle.map.is_none());
    assert!(serde_json::to_value(&circle).unwrap().get("map").is_none());
    let d = Map::default();
    assert_eq!(
        (d.output, d.angle, d.zoom, d.centre, d.repeat),
        (MapOutput::Colour, 0.0, 1.0, [0.5, 0.5], 1)
    );
}

#[test]
fn fx_82_a_split_over_a_row_shows_each_half_its_colour() {
    let e = split(json!({}), json!({"bpm": 0.0}));
    assert_colours(pars(&e, &ROW4), &[R, R, B, B], "angle 0");
}

#[test]
fn fx_82_a_fixture_with_cells_takes_part_as_its_cells() {
    let mut e = rig();
    at(&mut e, 901, 0.0, 0.0);
    run(
        &mut e,
        &[901],
        1,
        map_entry("Linear", &[R, G, B], json!({}), json!({"bpm": 0.0})),
    );
    assert_eq!(
        e.effects()[0].members,
        vec![Item::cell(901, 1), Item::cell(901, 2), Item::cell(901, 3)]
    );
    assert_colours(cells(&e), &[R, G, B], "cell 1 left as the audience sees it");
    // Turned round, cell 1 is at the right.
    let edit = PlaceEdit {
        rot: Some(180.0),
        ..Default::default()
    };
    e.patch_place(&[901], &edit).unwrap();
    e.tick(0.025);
    assert_colours(cells(&e), &[B, G, R], "rot 180");
}

#[test]
fn fx_82_a_member_without_a_place_stays_at_its_base_and_is_counted() {
    let mut e = rig();
    for id in [251, 252, 253] {
        e.set_programmer_value(id, "Colour", colour(0.0, 1.0, 0.0))
            .unwrap();
    }
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    run(
        &mut e,
        &[251, 252, 253],
        1,
        map_entry("Linear", &[R, B], json!({}), json!({"bpm": 0.0})),
    );
    assert_eq!(
        e.effects()[0].members.len(),
        3,
        "an unplaced member stays a member"
    );
    assert_eq!(e.effects()[0].unplaced(), 1);
    assert_colours(pars(&e, &[251, 252, 253]), &[R, B, G], "253 keeps its base");
}

#[test]
fn fx_82_fx_89_a_member_whose_place_changes_is_resampled_from_the_next_tick() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    run(
        &mut e,
        &[251, 252, 253],
        1,
        map_entry("Linear", &[R, B], json!({}), json!({"bpm": 0.0})),
    );
    assert_colours(pars(&e, &[251, 252]), &[R, B], "before");
    // 253 placed at 3: the box is 0..3, so 252 sits at a third.
    at(&mut e, 253, 3.0, 0.0);
    e.tick(0.025);
    assert_eq!(e.effects()[0].unplaced(), 0);
    assert_colours(pars(&e, &[251, 252, 253]), &[R, R, B], "after placing 253");
}

#[test]
fn fx_82_the_order_keys_do_not_apply_to_a_map() {
    let mut e = split(json!({}), json!({"bpm": 0.0}));
    for set in [
        EffectSet::Spread(360.0),
        EffectSet::Phase(90.0),
        EffectSet::Wings(2),
        EffectSet::Flip(true),
    ] {
        let _ = e.effect_set(set);
    }
    e.tick(0.025);
    assert_colours(
        pars(&e, &ROW4),
        &[R, R, B, B],
        "unchanged by spread, phase, wings, flip",
    );
}

// ---------- FX-83: moving the picture ----------

#[test]
fn fx_83_angle_turns_the_bands() {
    let e = split(json!({"angle": 180.0}), json!({"bpm": 0.0}));
    assert_colours(pars(&e, &ROW4), &[B, B, R, R], "angle 180");
    // At 90° the bands run along the row; with the centre at the front quarter all are red.
    let e = split(
        json!({"angle": 90.0, "centre": [0.5, 0.25]}),
        json!({"bpm": 0.0}),
    );
    assert_colours(pars(&e, &ROW4), &[R, R, R, R], "angle 90");
}

#[test]
fn fx_83_zoom_and_centre_scale_and_move_the_picture() {
    let e = split(json!({"zoom": 0.5}), json!({"bpm": 0.0}));
    assert_colours(
        pars(&e, &ROW4),
        &[B, R, B, R],
        "zoom 50 %: twice over the canvas",
    );
    let e = split(json!({"centre": [0.25, 0.5]}), json!({"bpm": 0.0}));
    assert_colours(pars(&e, &ROW4), &[R, B, B, R], "centre a quarter in");
    let e = split(json!({"repeat": 2}), json!({"bpm": 0.0}));
    assert_colours(pars(&e, &ROW4), &[R, B, R, B], "repeat 2");
}

#[test]
fn fx_83_the_clock_slides_one_repeat_per_cycle_either_way() {
    let mut e = split(json!({}), json!({}));
    tick_to(&mut e, 0.0, 0.25);
    assert_colours(
        pars(&e, &ROW4),
        &[B, R, R, B],
        "Forward, a quarter cycle on",
    );
    let mut e = split(json!({}), json!({"direction": "Backward"}));
    tick_to(&mut e, 0.0, 0.25);
    assert_colours(pars(&e, &ROW4), &[R, B, B, R], "Backward");
    let mut e = split(json!({}), json!({"direction": "Bounce"}));
    tick_to(&mut e, 0.0, 1.25);
    assert_colours(
        pars(&e, &ROW4),
        &[R, B, B, R],
        "Bounce at 1.25: on its way back at 0.75",
    );
}

#[test]
fn fx_83_cycles_count_the_clock() {
    let mut e = rig();
    for id in ROW4 {
        e.set_programmer_value(id, "Colour", colour(0.0, 1.0, 0.0))
            .unwrap();
    }
    row(&mut e, &ROW4);
    run(
        &mut e,
        &ROW4,
        1,
        map_entry("Linear", &[R, B], json!({}), json!({"cycles": 1.0})),
    );
    tick_to(&mut e, 0.0, 0.5);
    assert_colours(pars(&e, &ROW4), &[B, B, R, R], "half a cycle");
    tick_to(&mut e, 0.5, 1.5);
    assert_colours(pars(&e, &ROW4), &[G, G, G, G], "after one cycle: the base");
}

#[test]
fn fx_83_effect_set_takes_the_map_keys_and_refuses_bad_ones() {
    let mut e = split(json!({}), json!({"bpm": 0.0}));
    e.effect_set(EffectSet::Angle(180.0)).unwrap();
    e.tick(0.025);
    assert_colours(pars(&e, &ROW4), &[B, B, R, R], "angle set to 180");
    e.effect_set(EffectSet::Zoom(2.0)).unwrap();
    e.effect_set(EffectSet::Centre([0.25, 0.75])).unwrap();
    e.effect_set(EffectSet::Repeat(4)).unwrap();
    e.effect_set(EffectSet::Output(MapOutput::Both)).unwrap();
    let m = the_map(&e);
    assert_eq!(
        (m.angle, m.zoom, m.centre, m.repeat, m.output),
        (180.0, 2.0, [0.25, 0.75], 4, MapOutput::Both)
    );
    assert_eq!(e.effects()[0].attributes, vec!["Colour", "Dimmer"]);
    for bad in [
        EffectSet::Angle(361.0),
        EffectSet::Angle(f32::NAN),
        EffectSet::Zoom(0.05),
        EffectSet::Zoom(10.5),
        EffectSet::Centre([1.2, 0.5]),
        EffectSet::Centre([0.5, -0.1]),
        EffectSet::Repeat(0),
        EffectSet::Repeat(17),
        EffectSet::Colours(vec![colour(1.0, 0.0, 0.0)]),
    ] {
        let what = format!("{bad:?}");
        assert!(
            matches!(e.effect_set(bad), Err(CoreError::InvalidOption(_))),
            "{what} is refused"
        );
    }
    assert_eq!(the_map(&e), m, "a refusal changes nothing");
    // The map keys belong to a map.
    clear(&mut e);
    select(&mut e, &[251]);
    e.effect_apply(&EffectApply::Look("Rainbow".into()))
        .unwrap();
    assert!(matches!(
        e.effect_set(EffectSet::Angle(90.0)),
        Err(CoreError::InvalidOption(_))
    ));
}

#[test]
fn fx_83_fx_53_a_shape_swap_changes_the_source_only_within_maps() {
    let mut e = split(json!({}), json!({"bpm": 0.0}));
    e.effect_set(EffectSet::Shape(Shape::Map(MapSource::Radial)))
        .unwrap();
    assert_eq!(e.effects()[0].shape, Shape::Map(MapSource::Radial));
    assert!(e.effects()[0].map.is_some());
    assert!(e
        .effect_set(EffectSet::Shape(Shape::Colour(
            cmdmx_core::effect::ColourShape::Rainbow
        )))
        .is_err());
}

// ---------- FX-84: sources ----------

#[test]
fn fx_84_radial_rings_move_outwards_or_inwards() {
    let five = [251, 252, 253, 254, 255];
    let radial = |direction: &str| {
        let mut e = rig();
        row(&mut e, &five);
        run(
            &mut e,
            &five,
            1,
            map_entry(
                "Radial",
                &[R, G, B],
                json!({}),
                json!({"direction": direction}),
            ),
        );
        e
    };
    let mut e = radial("Forward");
    assert_colours(pars(&e, &five), &[B, G, R, G, B], "rings from the middle");
    tick_to(&mut e, 0.0, 0.25);
    assert_colours(
        pars(&e, &five),
        &[B, R, B, R, B],
        "a quarter cycle outwards",
    );
    let mut e = radial("Backward");
    tick_to(&mut e, 0.0, 0.25);
    assert_colours(pars(&e, &five), &[R, B, R, B, R], "a quarter cycle inwards");
}

#[test]
fn fx_84_sweep_turns_around_the_centre() {
    // 251 left, 252 right, 253 front, 254 back of a 2 m square.
    let mut e = rig();
    at(&mut e, 251, -1.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    at(&mut e, 253, 0.0, -1.0);
    at(&mut e, 254, 0.0, 1.0);
    run(
        &mut e,
        &ROW4,
        1,
        map_entry("Sweep", &[R, B], json!({"angle": 45.0}), json!({})),
    );
    assert_colours(pars(&e, &ROW4), &[R, B, R, B], "red over the left front");
    tick_to(&mut e, 0.0, 0.25);
    assert_colours(
        pars(&e, &ROW4),
        &[R, B, B, R],
        "a quarter turn clockwise: left back",
    );
}

#[test]
fn fx_84_noise_is_deterministic_smooth_and_on_the_gradient() {
    let five = [251, 252, 253, 254, 255];
    let plasma = || {
        let mut e = rig();
        for (n, &id) in five.iter().enumerate() {
            at(&mut e, id, (n % 3) as f32, (n / 3) as f32 * 1.5);
        }
        run(
            &mut e,
            &five,
            1,
            map_entry("Noise", &[R, B], json!({}), json!({})),
        );
        e
    };
    let (mut a, mut b) = (plasma(), plasma());
    let mut seen = Vec::new();
    let mut previous = pars(&a, &five);
    for i in 1..=80 {
        let t = f64::from(i) * TICK;
        a.tick(t);
        b.tick(t);
        let now = pars(&a, &five);
        assert_eq!(
            now,
            pars(&b, &five),
            "the same inputs give the same colour at {t}"
        );
        for (&(r, g, bl), &(pr, _, pb)) in now.iter().zip(&previous) {
            assert_eq!(g, 0, "on the red to blue gradient");
            assert!(
                (i32::from(r) + i32::from(bl) - 255).abs() <= 2,
                "{r} + {bl}"
            );
            assert!(
                r.abs_diff(pr) <= 40 && bl.abs_diff(pb) <= 40,
                "smooth at {t}"
            );
        }
        seen.extend(now.iter().map(|c| c.0));
        previous = now;
    }
    let (lo, hi) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    assert!(hi - lo > 60, "the noise moves over two cycles ({lo}..{hi})");
    let first = pars(&a, &five);
    assert!(
        first.windows(2).any(|w| w[0] != w[1]),
        "members differ by place: {first:?}"
    );
}

// ---------- FX-85: output ----------

#[test]
fn fx_85_dimmer_output_is_the_brightness() {
    let dimmers = [201, 202, 203, 204];
    let level = |size: f64| {
        let mut e = rig();
        row(&mut e, &dimmers);
        let entry = map_entry(
            "Linear",
            &[(0, 0, 0), (255, 255, 255)],
            json!({"output": "Dimmer"}),
            json!({"bpm": 0.0, "size": size}),
        );
        run(&mut e, &dimmers, 1, entry);
        (21..=24).map(|a| dmx(&e, a)).collect::<Vec<u8>>()
    };
    let full = level(1.0);
    assert!(
        full[0] <= 1 && full[1] <= 1 && full[2] >= 254 && full[3] >= 254,
        "{full:?}"
    );
    let half = level(0.5);
    assert!(
        half[0].abs_diff(128) <= 1 && half[3] >= 254,
        "top − size · (1 − l): {half:?}"
    );
}

#[test]
fn fx_85_a_dimmer_map_drives_a_cells_virtual_dimmer() {
    // FIX-23: the bar has no Dimmer of its own, so each cell's virtual Dimmer (PRG-46) carries
    // the map's brightness.
    let mut e = rig();
    at(&mut e, 901, 0.0, 0.0);
    for c in 1..=3 {
        e.set_item_value(Item::cell(901, c), "Colour", colour(1.0, 1.0, 1.0))
            .unwrap();
    }
    let entry = map_entry(
        "Linear",
        &[(0, 0, 0), (255, 255, 255)],
        json!({"output": "Dimmer"}),
        json!({"bpm": 0.0}),
    );
    run(&mut e, &[901], 1, entry);
    let got = cells(&e);
    assert!(
        got.iter().any(|&c| c != (255, 255, 255)),
        "the map dims the cells: {got:?}"
    );
    assert!(
        got[0].0 < got[2].0,
        "black on the left, white on the right: {got:?}"
    );
}

#[test]
fn fx_85_both_drives_colour_and_dimmer() {
    let mut e = rig();
    row(&mut e, &ROW4);
    let entry = map_entry(
        "Linear",
        &[R, (0, 0, 0)],
        json!({"output": "Both"}),
        json!({"bpm": 0.0}),
    );
    run(&mut e, &ROW4, 1, entry);
    let black = (0, 0, 0);
    assert_colours(pars(&e, &ROW4), &[R, R, black, black], "colour");
    let dims: Vec<u8> = ROW4.iter().map(|&id| dmx(&e, address(id))).collect();
    assert!(
        dims[0] >= 254 && dims[1] >= 254 && dims[2] <= 1 && dims[3] <= 1,
        "{dims:?}"
    );
}

#[test]
fn fx_85_the_output_defaults_to_colour_when_every_member_has_one() {
    let mut e = rig();
    row(&mut e, &[251, 252, 201]);
    let apply = EffectApply::Shape {
        shape: Shape::Map(MapSource::Linear),
        attribute: None,
    };
    select(&mut e, &[251, 252]);
    e.effect_apply(&apply).unwrap();
    assert_eq!(the_map(&e).output, MapOutput::Colour);
    assert_eq!(e.effects()[0].attributes, vec!["Colour"]);
    assert_eq!(
        e.effects()[0].colours.len(),
        2,
        "a colour list to start from"
    );
    clear(&mut e);
    select(&mut e, &[251, 252, 201]);
    e.effect_apply(&apply).unwrap();
    assert_eq!(the_map(&e).output, MapOutput::Dimmer);
    assert_eq!(e.effects()[0].attributes, vec!["Dimmer"]);
    assert_eq!(e.effects()[0].members.len(), 3);
}

#[test]
fn fx_85_fx_25_a_playbacks_dimmer_output_scales_with_its_fader() {
    let dimmers = [201, 202, 203, 204];
    let mut e = rig();
    row(&mut e, &dimmers);
    let entry = map_entry(
        "Linear",
        &[(0, 0, 0), (255, 255, 255)],
        json!({"output": "Dimmer"}),
        json!({"bpm": 0.0}),
    );
    run(&mut e, &dimmers, 1, entry);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    e.set_fader(pb, 0.5, 0.0).unwrap();
    tick_to(&mut e, 0.0, 0.1);
    assert_dmx(&e, 21, 0, "black at half");
    assert_dmx(&e, 24, 128, "white at half the fader");
}

// ---------- FX-87: where maps live ----------

#[test]
fn fx_87_recording_keeps_the_map_entry() {
    let mut e = split(json!({"angle": 30.0, "repeat": 2}), json!({"bpm": 0.0}));
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let stored = &e.playback(pb).unwrap().cues[0].effects[0];
    assert_eq!(stored.shape, Shape::Map(MapSource::Linear));
    assert_eq!(stored.members, ROW4.map(Item::fixture).to_vec());
    let m = stored.map.clone().unwrap();
    assert_eq!((m.angle, m.repeat), (30.0, 2));
    assert_eq!(stored.colours.len(), 2);
    clear(&mut e);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    tick_to(&mut e, 0.0, 0.1);
    assert_eq!(e.playback(pb).unwrap().cues[0].effects.len(), 1);
}

#[test]
fn fx_87_an_effect_palette_keeps_the_map_and_runs_on_any_placed_selection() {
    let mut e = split(json!({}), json!({"bpm": 0.0}));
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 3)))
        .unwrap();
    let p = e.palettes().find(|p| p.id == pid).unwrap();
    assert_eq!(p.effects.len(), 1);
    assert!(p.effects[0].members.is_empty(), "kept without members");
    assert_eq!(p.effects[0].shape, Shape::Map(MapSource::Linear));
    let number = p.number;
    clear(&mut e);
    // Two pars hung somewhere else entirely: the canvas is theirs.
    at(&mut e, 251, 10.0, 5.0);
    at(&mut e, 252, 30.0, 5.0);
    select(&mut e, &[252, 251]);
    e.effect_apply(&EffectApply::Palette(number)).unwrap();
    e.tick(0.5);
    assert_colours(pars(&e, &[251, 252]), &[R, B], "split over the new pair");
}

/// A cue list on 1.1: cue 1 from `q1`, cue 2 from `q2` (each run on the programmer), cue 2 with
/// a 1 s fade, no tracking. Go on cue 1 at 0, run to 2, Go on cue 2 at 2.
fn go_from_to(e: &mut Engine, q1: impl FnOnce(&mut Engine), q2: impl FnOnce(&mut Engine)) {
    q1(e);
    let record = |n: f64| PlaybackRecord {
        cue: Some(q(n)),
        ..PlaybackRecord::at(1, 1)
    };
    let pb = e.record_playback(&record(1.0)).unwrap();
    q2(e);
    e.record_playback(&record(2.0)).unwrap();
    clear(e);
    let mut p = e.playback(pb).unwrap().clone();
    p.cues[1].fade_in = 1.0;
    p.cues[1].fade_out = Some(1.0);
    p.list.tracking = false;
    e.add_playback(p);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.cuelist(Some(pb), ListAction::Go, 0.0).unwrap();
    e.tick(0.0);
    tick_to(e, 0.0, 2.0);
    e.cuelist(Some(pb), ListAction::Go, 2.0).unwrap();
    e.tick(2.0);
}

/// 251 at the left and 252 at the right; a still red | blue Sweep on them at `angle`.
fn sweep_pair(e: &mut Engine, angle: f32) {
    at(e, 251, 0.0, 0.0);
    at(e, 252, 1.0, 0.0);
    select(e, &[251, 252]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Map(MapSource::Sweep),
        attribute: None,
    })
    .unwrap();
    for set in [
        EffectSet::Colours(vec![colour(1.0, 0.0, 0.0), colour(0.0, 0.0, 1.0)]),
        EffectSet::Crossfade(0.0),
        EffectSet::Size(1.0),
        EffectSet::Bpm(0.0),
        EffectSet::Angle(angle),
    ] {
        e.effect_set(set).unwrap();
    }
}

#[test]
fn fx_87_a_go_pairs_maps_of_the_same_source_and_turns_the_angle() {
    let mut e = rig();
    go_from_to(
        &mut e,
        |e| sweep_pair(e, 10.0),
        |e| e.effect_set(EffectSet::Angle(190.0)).unwrap(),
    );
    assert_colours(pars(&e, &[251, 252]), &[R, B], "cue 1");
    tick_to(&mut e, 2.0, 2.5);
    // Halfway the sweep has turned to 100°: still red | blue, never a mix of the two outputs.
    assert_colours(
        pars(&e, &[251, 252]),
        &[R, B],
        "the angle fades, the colours do not mix",
    );
    tick_to(&mut e, 2.5, 3.5);
    assert_colours(pars(&e, &[251, 252]), &[B, R], "cue 2");
}

#[test]
fn fx_87_another_source_crossfades_the_output() {
    let mut e = rig();
    go_from_to(
        &mut e,
        |e| sweep_pair(e, 10.0),
        |e| {
            e.effect_set(EffectSet::Shape(Shape::Map(MapSource::Linear)))
                .unwrap();
            e.effect_set(EffectSet::Angle(180.0)).unwrap();
        },
    );
    tick_to(&mut e, 2.0, 2.5);
    let purple = (128, 0, 128);
    assert_colours(pars(&e, &[251, 252]), &[purple, purple], "halfway");
    tick_to(&mut e, 2.5, 3.5);
    assert_colours(pars(&e, &[251, 252]), &[B, R], "the Linear at 180°");
}

#[test]
fn fx_87_an_add_map_on_colour_gives_its_own_colour() {
    let mut e = rig();
    row(&mut e, &ROW4);
    select(&mut e, &ROW4);
    e.effect_apply(&EffectApply::Look("Rainbow".into()))
        .unwrap();
    e.effect_apply_stacked(
        &EffectApply::Shape {
            shape: Shape::Map(MapSource::Linear),
            attribute: None,
        },
        Stack::Add,
    )
    .unwrap();
    for set in [
        EffectSet::Colours(vec![colour(1.0, 0.0, 0.0), colour(0.0, 0.0, 1.0)]),
        EffectSet::Crossfade(0.0),
        EffectSet::Size(1.0),
        EffectSet::Bpm(0.0),
    ] {
        e.effect_set(set).unwrap();
    }
    assert_eq!(e.effects().len(), 2, "the Rainbow stays under it");
    tick_to(&mut e, 0.0, 0.3);
    assert_colours(pars(&e, &ROW4), &[R, R, B, B], "the map on top");
}

// ---------- FX-88: the looks ----------

#[test]
fn fx_88_the_pixel_looks_close_the_gallery() {
    let names: Vec<&str> = LOOKS.iter().rev().take(5).rev().map(|l| l.name).collect();
    assert_eq!(
        names,
        ["Rainbow wipe", "Ripple", "Radar", "Plasma", "Split"]
    );
    let shapes: Vec<Shape> = LOOKS.iter().rev().take(5).rev().map(|l| l.shape).collect();
    use MapSource::*;
    assert_eq!(
        shapes,
        [Linear, Radial, Sweep, Noise, Linear].map(Shape::Map)
    );
}

#[test]
fn fx_88_each_pixel_look_makes_its_entry() {
    let red = colour(1.0, 0.0, 0.0);
    let white = TargetColour::WHITE;
    let black = colour(0.0, 0.0, 0.0);
    let hues: Vec<TargetColour> = (0..6)
        .map(|k| TargetColour::from_hsv(k as f32 / 6.0, 1.0, 1.0))
        .collect();
    let cases: [(&str, Vec<TargetColour>, f32, f32, u8); 5] = [
        ("Rainbow wipe", hues, 1.0, 15.0, 1),
        ("Ripple", vec![red, white], 0.0, 20.0, 2),
        ("Radar", vec![white, black], 0.3, 20.0, 1),
        (
            "Plasma",
            vec![
                colour(0.0, 0.0, 1.0),
                colour(0.0, 1.0, 1.0),
                colour(1.0, 0.0, 1.0),
            ],
            0.0,
            6.0,
            1,
        ),
        ("Split", vec![red, hue_shift(red, 0.5)], 0.0, 0.0, 1),
    ];
    for (name, colours, crossfade, bpm, repeat) in cases {
        let mut e = rig();
        row(&mut e, &ROW4);
        for id in ROW4 {
            e.set_programmer_value(id, "Colour", red).unwrap();
        }
        select(&mut e, &ROW4);
        e.effect_apply(&EffectApply::Look(name.into())).unwrap();
        let entry = &e.effects()[0];
        assert_eq!(entry.look.as_deref(), Some(name));
        assert_eq!(entry.colours.len(), colours.len(), "{name}");
        for (a, b) in entry.colours.iter().zip(&colours) {
            assert_colour_eq(*a, *b, name);
        }
        let p = entry.params;
        assert_eq!(
            (p.crossfade, p.bpm, p.size),
            (crossfade, bpm, 1.0),
            "{name}"
        );
        let m = entry.map.clone().unwrap();
        assert_eq!((m.repeat, m.output), (repeat, MapOutput::Colour), "{name}");
    }
}

#[test]
fn fx_88_a_pixel_look_is_offered_when_two_targets_have_a_place() {
    let wipe = 1 + LOOKS.iter().position(|l| l.name == "Rainbow wipe").unwrap();
    let rainbow = 1 + LOOKS.iter().position(|l| l.name == "Rainbow").unwrap();
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    select(&mut e, &[251, 252]);
    let offered = e.programmer_view().runnable_looks;
    assert!(offered.contains(&rainbow));
    assert!(!offered.contains(&wipe), "one placed target");
    assert!(e
        .effect_apply(&EffectApply::Look("Rainbow wipe".into()))
        .is_err());
    at(&mut e, 252, 2.0, 0.0);
    assert!(e.programmer_view().runnable_looks.contains(&wipe));
    e.effect_apply(&EffectApply::Look("Rainbow wipe".into()))
        .unwrap();
}

// ---------- FX-89: safety ----------

#[test]
fn fx_89_a_malformed_map_is_refused_at_load_for_that_entry_only() {
    let mut e = split(json!({}), json!({"bpm": 0.0}));
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let good: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    type Spoil = Box<dyn Fn(&mut Json)>;
    let cases: Vec<(&str, Spoil)> = vec![
        (
            "zoom 50",
            Box::new(|x: &mut Json| x["map"]["zoom"] = json!(50.0)),
        ),
        (
            "angle 400",
            Box::new(|x: &mut Json| x["map"]["angle"] = json!(400.0)),
        ),
        (
            "repeat 0",
            Box::new(|x: &mut Json| x["map"]["repeat"] = json!(0)),
        ),
        (
            "centre outside",
            Box::new(|x: &mut Json| x["map"]["centre"] = json!([2.0, 0.5])),
        ),
        (
            "one colour",
            Box::new(|x: &mut Json| {
                x["colours"].as_array_mut().unwrap().truncate(1);
            }),
        ),
        (
            "a map on a circle",
            Box::new(|x: &mut Json| x["shape"] = json!({"Path": "Circle"})),
        ),
    ];
    for (what, spoil) in cases {
        let mut v = good.clone();
        let effects = &mut v["playbacks"]["playbacks"][0]["cues"][0]["effects"];
        let circle = json!({"shape": {"Path": "Circle"}, "attributes": ["Pan", "Tilt"],
                            "members": ["101"]});
        effects.as_array_mut().unwrap().push(circle);
        spoil(&mut effects[0]);
        let (show, lines) = Show::from_json(&v.to_string()).unwrap();
        assert!(
            lines.iter().any(|l| l.contains("left out")),
            "{what}: {lines:?}"
        );
        let (loaded, _) = Engine::from_show(&show);
        let cue = &loaded.playback(1).unwrap().cues[0];
        assert_eq!(cue.effects.len(), 1, "{what}: the other entry stays");
        assert_eq!(
            cue.effects[0].shape,
            Shape::Path(cmdmx_core::effect::Path::Circle),
            "{what}"
        );
    }
    // The good one loads whole.
    let (show, _) = Show::from_json(&good.to_string()).unwrap();
    let (loaded, _) = Engine::from_show(&show);
    let cue = &loaded.playback(1).unwrap().cues[0];
    assert_eq!(cue.effects[0].shape, Shape::Map(MapSource::Linear));
}

#[test]
#[ignore = "benchmark (FX-89): run with --ignored --release"]
fn fx_89_two_thousand_cells_on_a_noise_map_fit_a_tick() {
    // 100 bars of 20 RGB cells (60 channels), 8 bars per universe, in a 10 × 10 grid.
    let cells: Vec<String> = (0..20)
        .map(|c| {
            format!(
                r#"{{ "colour": {{ "system": "RGB", "components": [ {{ "channel": {} }}, {{ "channel": {} }}, {{ "channel": {} }} ] }}, "attributes": [] }}"#,
                3 * c + 1,
                3 * c + 2,
                3 * c + 3
            )
        })
        .collect();
    let profile = format!(
        r#"{{ "manufacturer": "T", "model": "Bar20", "source": "channel-list", "modes": [ {{
  "name": "60ch", "footprint": 60, "attributes": [], "cells": [ {} ] }} ] }}"#,
        cells.join(", ")
    );
    let mut e = Engine::new(Default::default());
    e.add_profile("bar20", Profile::from_json(&profile).unwrap())
        .unwrap();
    let ids: Vec<FixtureId> = (1000..1100).collect();
    for (n, &id) in ids.iter().enumerate() {
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: Some(Place {
                x: (n % 10) as f32,
                y: (n / 10) as f32,
                ..Default::default()
            }),
            uuid: None,
            id,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "bar20".into(),
            mode: None,
            universe: 1 + u16::try_from(n / 8).unwrap(),
            address: 1 + 60 * u16::try_from(n % 8).unwrap(),
        })
        .unwrap();
    }
    run(
        &mut e,
        &ids,
        1,
        map_entry("Noise", &[R, G, B], json!({}), json!({})),
    );
    assert_eq!(e.effects()[0].members.len(), 2000);
    let start = std::time::Instant::now();
    for i in 1..=200 {
        e.tick(f64::from(i) * TICK);
    }
    let per_tick = start.elapsed() / 200;
    assert!(
        per_tick < std::time::Duration::from_millis(25),
        "a tick took {per_tick:?}"
    );
}

// ---------- PLN-27: a place per cell ----------

#[test]
fn pln_27_cells_lie_in_a_line_through_the_place() {
    let p = Place {
        x: 1.0,
        y: 2.0,
        ..Default::default()
    };
    assert_eq!(p.cell_pitch, 0.1);
    let close = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5;
    let line: Vec<(f32, f32)> = (0..3).map(|i| p.cell_xy(i, 3)).collect();
    assert!(
        close(line[0], (0.9, 2.0)) && close(line[1], (1.0, 2.0)) && close(line[2], (1.1, 2.0)),
        "{line:?}"
    );
    // Turned 90° clockwise from above: cell 1 towards the back.
    let turned = Place {
        rot: 90.0,
        cell_pitch: 0.5,
        ..p
    };
    assert!(
        close(turned.cell_xy(0, 2), (1.0, 2.25)),
        "{:?}",
        turned.cell_xy(0, 2)
    );
    assert!(
        close(turned.cell_xy(1, 2), (1.0, 1.75)),
        "{:?}",
        turned.cell_xy(1, 2)
    );
    assert!(close(p.cell_xy(0, 1), (1.0, 2.0)), "one cell at the place");
}

#[test]
fn pln_27_cell_pitch_is_saved_only_when_it_is_not_the_default() {
    let p: Place =
        serde_json::from_value(json!({"x": 1.0, "y": 0.0, "z": 0.0, "rot": 0.0})).unwrap();
    assert_eq!(p.cell_pitch, 0.1, "an older place reads 0.1");
    assert!(serde_json::to_value(p).unwrap().get("cell_pitch").is_none());
    let wide = Place {
        cell_pitch: 0.25,
        ..p
    };
    assert_eq!(
        serde_json::to_value(wide).unwrap()["cell_pitch"],
        json!(0.25)
    );
}

#[test]
fn pln_27_patch_place_sets_the_pitch_and_refuses_one_out_of_range() {
    let mut e = rig();
    at(&mut e, 901, 0.0, 0.0);
    let pitch = |v: f32| PlaceEdit {
        cell_pitch: Some(v),
        ..Default::default()
    };
    e.patch_place(&[901], &pitch(0.5)).unwrap();
    assert_eq!(e.fixture(901).unwrap().place.unwrap().cell_pitch, 0.5);
    for bad in [0.005, 2.5, f32::NAN] {
        match e.patch_place(&[901], &pitch(bad)) {
            Err(CoreError::InvalidPlace(m)) => assert!(m.contains("cell_pitch"), "{m}"),
            other => panic!("{bad}: {other:?}"),
        }
    }
    assert_eq!(
        e.fixture(901).unwrap().place.unwrap().cell_pitch,
        0.5,
        "unchanged"
    );
    // The pitch scales nothing on the canvas of one bar (it is scaled into the box), but it does
    // beside another fixture: a pitch of 2 m puts cell 3 past a par at 1.5 m.
    at(&mut e, 251, 1.5, 0.0);
    e.patch_place(&[901], &pitch(2.0)).unwrap();
    run(
        &mut e,
        &[251, 901],
        1,
        map_entry("Linear", &[R, G, B], json!({}), json!({"bpm": 0.0})),
    );
    // Cells at −2, 0, 2 and the par at 1.5: u = 0, ½, 1 and 0.875.
    assert_colours(cells(&e), &[R, G, B], "cells");
    assert_colours(pars(&e, &[251]), &[B], "par");
    let _ = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
}

/// FX-90 (amended 2026-12-09, PIX-03): the entry view's `map.points` gives each member's canvas
/// point `[u, v]` in member order, `null` for a member without a place, so the app draws them.
#[test]
fn fx_90_the_entry_view_carries_the_canvas_points() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 2.0, 0.0);
    run(
        &mut e,
        &[251, 252, 253],
        1,
        map_entry("Linear", &[R, B], json!({}), json!({"bpm": 0.0})),
    );
    let view = serde_json::to_value(e.programmer_view()).unwrap();
    let x = &view["effects"][0];
    assert_eq!(
        x["map"]["points"],
        json!([[0.0, 0.5], [1.0, 0.5], null]),
        "{x}"
    );
    assert_eq!(x["unplaced"], json!(1));
}
