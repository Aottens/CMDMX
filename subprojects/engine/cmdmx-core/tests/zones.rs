//! Zones (P2-14, IDEA-63, ADR-015): `specs/modules/zones.md` ZON-01..07, 10, 11, 16 (ZNB-01) and
//! `showfile.md` SHW-43. The zone as a fixture (ZON-08, 09, ZNB-02) is `tests/zone_fixture.rs`:
//! `zone_set` Intensity and `zone_layer_set` of the attribute values now go through the programmer
//! on the zone's fixture (DECISIONS 2026-12-10). The allocation check of ZON-11 is `tests/zones_alloc.rs`; its old bytes
//! are the golden scenario tests (`fx_67_golden.rs`).
//!
//! API under test (`cmdmx_core::zone` unless noted):
//! - `ZoneId = u32`, `MAX_ZONES = 32`, `MAX_LAYERS = 8`.
//! - `Rect { x, y, z: 0.0, w, h, rot }` (metres, x/y the centre, rot degrees 0..=360 clockwise from above;
//!   w and h at least 0.1; every value finite).
//! - `Zone { id, name, handle: patch::Handle, rect, exclude: Vec<Item>, bpm (default 30, 1..=300),
//!   output: Option<effect::MapOutput> (None = automatic), top (0..=1, 1), gamma (0.5..=3, 1),
//!   fixture: FixtureId (ZON-08), layers: Vec<Layer> }` (`white` left ZON-10: owner, 2026-12-10).
//! - `Layer { content, opacity (0..=1, 1), blend (Over), offset [u, v] (each -1..=1, 0),
//!   scale (0.1..=10, 1), rotation (0..=360, 0), tint (white), brightness (-1..=1, 0),
//!   contrast (0..=2, 1), speed (-4..=4, 1), mask (None) }`.
//! - `Blend::{Over, Add, Max, Multiply, Screen}`; `blend((v, A), c, a, Blend) -> (TargetColour,
//!   f32)`: one layer over the composite below (ZON-05), each component clamped to 0..=1.
//! - `Content` (serde tag `kind`): `Solid { colour: TargetColour, palette: Option<PaletteId> }`
//!   (a palette reference resolves to the palette's global Colour, else `colour`);
//!   `Generator { source: effect::MapSource, map: effect::Map, colours: Vec<TargetColour> (2..=8),
//!   crossfade: f32 }` (FX-84's sampling; `map.output` is unused); `Video { media: MediaId, mode:
//!   VideoMode::{Loop, Once, Bounce, Hold} }` (the media must be in the show); `Ndi { source:
//!   String }` (1..=256 characters). Video and Ndi compose as transparent until ZNB-04/05.
//! - `Mask` (serde tag `kind`): `None`, `Below { invert }`, `Shape { shape: MaskShape::{Rect,
//!   Ellipse}, softness (0..=1), invert }`, `Image { image: ImageId, invert }`.
//! - `ZoneSet::{Rect(Rect), Bpm(f32), Output(Option<MapOutput>), Top(f32), Gamma(f32),
//!   Intensity(f32)}`; `LayerSet::{Content(Content), Opacity(f32),
//!   Blend(Blend), Offset([f32; 2]), Scale(f32), Rotation(f32), Tint(TargetColour),
//!   Brightness(f32), Contrast(f32), Speed(f32), Mask(Mask)}` (serde snake_case, externally tagged:
//!   `{"bpm": 60}`). Out of range: `CoreError::InvalidOption`, nothing changes.
//! - `Member { item: Item, u: f32, v: f32 }`; `Media { id, name, file, sha256, width, height,
//!   duration, fps }`.
//! - `Engine::zone_create(&str, Rect) -> Result<ZoneId>`, `zone_from_selection(&str)`,
//!   `zone_set(ZoneId, &[ZoneSet])` (all or nothing), `zone_rename`, `zone_order(ZoneId,
//!   before: Option<ZoneId>)` (`None`: last), `zone_delete`, `zone_exclude(ZoneId, &[Item])`,
//!   `zone_include`, `zone_layer_add(ZoneId, Content, at: Option<usize>) -> Result<usize>`
//!   (0-based, bottom first; `None` on top), `zone_layer_remove(ZoneId, usize)`,
//!   `zone_layer_move(ZoneId, from, to)`, `zone_layer_set(ZoneId, usize, LayerSet)`,
//!   `zones() -> &[Zone]` (in zone order), `zone(ZoneId)`, `zone_members(ZoneId) ->
//!   Option<&[Member]>` (current right after a zone command; places and order changed elsewhere
//!   are followed from the next tick), `zone_composite(ZoneId, u, v) -> Option<(TargetColour,
//!   f32)>` at the layers' clocks of the last tick, `media() -> &[Media]`.
//!
//! The build's reading where the spec leaves the formula open (DECISIONS 2026-12-10):
//! - Layer clock: cycles, advanced each tick by Δt · bpm / 60 · speed (the first tick: Δt 0);
//!   a generator samples at θ = the clock, as an entry's map does with its clock.
//! - Transform: the content is sampled at p' = R(−rotation)·((u, v) − ½ − offset) / scale + ½,
//!   rotation clockwise seen from above (the plan's sense).
//! - Colour after the content: c' = clamp((c · tint − ½) · contrast + ½ + brightness).
//! - Shape mask over p': d = 2·max(|u'−½|, |v'−½|) (Rect) or 2·hypot(u'−½, v'−½) (Ellipse);
//!   alpha 1 for d ≤ 1 − softness, 0 for d ≥ 1, (1 − d) / softness between.
//! - Image mask: the brightest component of the image's pixel at p' (column ⌊u'·w⌋, row
//!   ⌊(1 − v')·h⌋, row 0 at the back), 0 outside the image. Below: the brightest component of the
//!   composite colour below.
//! - Members of a zone are unparked; a whole fixture with cells takes part as its cells.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{Map, MapOutput, MapSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{GlobalValue, Palette, Window};
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};

use cmdmx_core::value::{Stored, Value};
use cmdmx_core::zone::{
    blend, Blend, Content, LayerSet, Mask, MaskShape, Media, Rect, VideoMode, ZoneSet, MAX_LAYERS,
    MAX_ZONES,
};
use cmdmx_core::CoreError;
use common::{church, dmx, select};
use serde_json::json;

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

fn grey(l: f32) -> TargetColour {
    TargetColour { r: l, g: l, b: l }
}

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
/// 57 (Dimmer, then R, G, B) and a bar 901 of three RGB cells at 61. Nothing is placed.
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

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        x,
        y,
        z: 0.0,
        w,
        h,
        rot: 0.0,
    }
}

/// Dimmer, R, G, B of an RGB par after the last tick.
fn par(e: &Engine, id: FixtureId) -> (u8, u8, u8, u8) {
    let a = address(id);
    (dmx(e, a), dmx(e, a + 1), dmx(e, a + 2), dmx(e, a + 3))
}

fn near(a: u8, b: u8) -> bool {
    a.abs_diff(b) <= 1
}

fn near_f(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn near_c(a: TargetColour, b: TargetColour) -> bool {
    near_f(a.r, b.r) && near_f(a.g, b.g) && near_f(a.b, b.b)
}

fn solid(c: TargetColour) -> Content {
    Content::Solid {
        colour: c,
        palette: None,
    }
}

/// Red on the left half, blue on the right (FX-84 `Linear`, angle 0).
fn split() -> Content {
    Content::Generator {
        source: MapSource::Linear,
        map: Map::default(),
        colours: vec![RED, BLUE],
        crossfade: 0.0,
    }
}

/// Pars 251, 252, 253 at x 0, 1, 2 (y 0) and a zone over the three (centre (1, 0), 4 × 2) at
/// Intensity 100 %, with `output`.
fn three(output: Option<MapOutput>) -> (Engine, u32) {
    let mut e = rig();
    for (n, id) in (251..=253).enumerate() {
        at(&mut e, id, n as f32, 0.0);
    }
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0), ZoneSet::Output(output)])
        .unwrap();
    (e, z)
}

fn meta() -> Meta {
    Meta {
        name: "Zones".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn tick_to(e: &mut Engine, to: f64) {
    let mut t = 0.0;
    while t <= to + 1e-9 {
        e.tick(t);
        t += TICK;
    }
}

fn items(e: &Engine, z: u32) -> Vec<Item> {
    e.zone_members(z).unwrap().iter().map(|m| m.item).collect()
}

// ---- ZON-01 a zone ---------------------------------------------------------------------------

#[test]
fn zon_01_a_zone_is_made_named_and_patched_with_the_next_free_handle() {
    let mut e = rig();
    let z = e.zone_create("Stage", rect(1.0, 0.5, 4.0, 2.0)).unwrap();
    let zone = e.zone(z).unwrap();
    assert_eq!(zone.name, "Stage");
    assert_eq!(zone.rect, rect(1.0, 0.5, 4.0, 2.0));
    assert!(zone.layers.is_empty() && zone.exclude.is_empty());
    assert_eq!(
        (zone.bpm, zone.output, zone.top, zone.gamma),
        (30.0, None, 1.0, 1.0)
    );
    let fixture = Item::fixture(zone.fixture);
    assert!(
        e.programmer().stored_item(fixture, "Intensity").is_none(),
        "nothing lights until it is raised"
    );
    let taken: Vec<_> = e.fixtures().filter_map(|f| f.handle).collect();
    assert!(!taken.contains(&zone.handle), "a free handle");
    let z2 = e.zone_create("Back", rect(0.0, 3.0, 2.0, 1.0)).unwrap();
    assert_ne!(e.zone(z2).unwrap().handle, e.zone(z).unwrap().handle);
    assert_ne!(z, z2);
    assert_eq!(
        e.zones().iter().map(|z| z.id).collect::<Vec<_>>(),
        vec![z, z2]
    );
}

#[test]
fn zon_01_a_rect_must_be_sound() {
    let mut e = rig();
    for bad in [
        rect(0.0, 0.0, 0.05, 1.0),
        rect(0.0, 0.0, 1.0, 0.09),
        rect(f32::NAN, 0.0, 1.0, 1.0),
        rect(0.0, f32::INFINITY, 1.0, 1.0),
        Rect {
            rot: 400.0,
            ..rect(0.0, 0.0, 1.0, 1.0)
        },
    ] {
        assert!(
            matches!(e.zone_create("Z", bad), Err(CoreError::InvalidOption(_))),
            "{bad:?}"
        );
    }
    assert!(e.zones().is_empty());
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.1, 0.1)).unwrap();
    assert!(e
        .zone_set(
            z,
            &[ZoneSet::Bpm(60.0), ZoneSet::Rect(rect(0.0, 0.0, 0.0, 1.0))]
        )
        .is_err());
    assert_eq!(e.zone(z).unwrap().bpm, 30.0, "all or nothing");
}

#[test]
fn zon_01_at_most_32_zones() {
    let mut e = rig();
    assert_eq!(MAX_ZONES, 32);
    for n in 0..32 {
        e.zone_create(&format!("Z{n}"), rect(0.0, 0.0, 1.0, 1.0))
            .unwrap();
    }
    assert!(matches!(
        e.zone_create("Z33", rect(0.0, 0.0, 1.0, 1.0)),
        Err(CoreError::InvalidOption(_))
    ));
    assert_eq!(e.zones().len(), 32);
}

#[test]
fn zon_01_a_zone_from_the_selection_boxes_the_placed_ones_with_a_quarter_metre() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 2.0, 1.0);
    select(&mut e, &[251, 252, 253]); // 253 has no place
    let z = e.zone_from_selection("Front").unwrap();
    let r = e.zone(z).unwrap().rect;
    assert!(near_f(r.x, 1.0) && near_f(r.y, 0.5), "{r:?}");
    assert!(near_f(r.w, 2.5) && near_f(r.h, 1.5), "{r:?}");
    assert_eq!(r.rot, 0.0);
    e.clear_selection();
    select(&mut e, &[254]);
    assert!(e.zone_from_selection("None placed").is_err());
}

#[test]
fn zon_01_set_rename_order_and_delete() {
    let mut e = rig();
    let a = e.zone_create("A", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    let b = e.zone_create("B", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    let c = e.zone_create("C", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_set(a, &[ZoneSet::Rect(rect(2.0, 2.0, 3.0, 1.0))])
        .unwrap();
    assert_eq!(e.zone(a).unwrap().rect, rect(2.0, 2.0, 3.0, 1.0));
    e.zone_rename(a, "Front").unwrap();
    assert_eq!(e.zone(a).unwrap().name, "Front");
    assert!(e.zone_rename(a, "  ").is_err());
    let order = |e: &Engine| e.zones().iter().map(|z| z.id).collect::<Vec<_>>();
    e.zone_order(c, Some(a)).unwrap();
    assert_eq!(order(&e), vec![c, a, b]);
    e.zone_order(c, None).unwrap();
    assert_eq!(order(&e), vec![a, b, c]);
    assert!(e.zone_order(c, Some(99)).is_err());
    e.zone_delete(b).unwrap();
    assert_eq!(order(&e), vec![a, c]);
    assert!(e.zone_delete(b).is_err());
    assert!(e.zone_rename(b, "Gone").is_err());
    let d = e.zone_create("D", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    assert!(d > c, "ids are never reused");
}

#[test]
fn zon_01_every_change_is_in_the_edit_state() {
    let mut e = rig();
    let before = e.edit_state();
    let z = e.zone_create("A", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    let made = e.edit_state();
    assert_ne!(made, before);
    e.zone_layer_add(z, solid(RED), None).unwrap();
    assert_ne!(e.edit_state(), made);
    e.restore_edit_state(made.clone());
    assert!(e.zone(z).unwrap().layers.is_empty());
    e.restore_edit_state(before);
    assert!(e.zones().is_empty());
}

// ---- ZON-02 members ----------------------------------------------------------------------------

#[test]
fn zon_02_members_are_the_placed_ones_inside_the_rect() {
    let (mut e, z) = three(None);
    at(&mut e, 254, 5.0, 0.0); // outside
    e.tick(0.0);
    assert_eq!(
        items(&e, z),
        vec![Item::fixture(251), Item::fixture(252), Item::fixture(253)]
    );
    e.zone_exclude(z, &[Item::fixture(252)]).unwrap();
    assert_eq!(items(&e, z), vec![Item::fixture(251), Item::fixture(253)]);
    assert_eq!(e.zone(z).unwrap().exclude, vec![Item::fixture(252)]);
    e.zone_include(z, &[Item::fixture(252)]).unwrap();
    assert_eq!(items(&e, z).len(), 3);
    at(&mut e, 254, 2.5, 0.5); // moved in
    at(&mut e, 251, 9.0, 0.0); // moved out
    e.tick(TICK);
    assert_eq!(
        items(&e, z),
        vec![Item::fixture(252), Item::fixture(253), Item::fixture(254)]
    );
    e.patch_park(&[253]).unwrap();
    e.tick(2.0 * TICK);
    assert_eq!(items(&e, z), vec![Item::fixture(252), Item::fixture(254)]);
}

#[test]
fn zon_02_a_fixture_with_cells_takes_part_as_its_cells() {
    let mut e = rig();
    at(&mut e, 901, 0.0, 0.0);
    let z = e.zone_create("Bar", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    assert_eq!(
        items(&e, z),
        vec![Item::cell(901, 1), Item::cell(901, 2), Item::cell(901, 3)]
    );
    e.zone_exclude(z, &[Item::cell(901, 2)]).unwrap();
    assert_eq!(items(&e, z), vec![Item::cell(901, 1), Item::cell(901, 3)]);
    e.zone_exclude(z, &[Item::fixture(901)]).unwrap();
    assert!(items(&e, z).is_empty(), "the whole fixture is out");
}

#[test]
fn zon_02_a_fixture_in_two_zones_belongs_to_the_first_in_order() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    let a = e.zone_create("A", rect(0.0, 0.0, 1.0, 1.0)).unwrap(); // 251
    let b = e.zone_create("B", rect(0.5, 0.0, 2.0, 1.0)).unwrap(); // 251, 252
    assert_eq!(items(&e, a), vec![Item::fixture(251)]);
    assert_eq!(items(&e, b), vec![Item::fixture(252)]);
    e.zone_order(b, Some(a)).unwrap();
    assert!(items(&e, a).is_empty());
    assert_eq!(items(&e, b), vec![Item::fixture(251), Item::fixture(252)]);
}

#[test]
fn zon_02_a_zone_without_members_composes_and_outputs_nothing() {
    let mut e = rig();
    let z = e.zone_create("Empty", rect(50.0, 50.0, 1.0, 1.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.tick(0.0);
    assert!(items(&e, z).is_empty());
    assert_eq!(e.zone_composite(z, 0.5, 0.5), Some((RED, 1.0)));
    assert_eq!(par(&e, 251), (0, 255, 255, 255), "the rig as it was");
}

// ---- ZON-03 canvas points ----------------------------------------------------------------------

#[test]
fn zon_03_the_left_front_corner_is_0_0_and_the_right_back_corner_1_1() {
    let mut e = rig();
    at(&mut e, 251, 0.0, -1.0);
    at(&mut e, 252, 2.0, 1.0);
    at(&mut e, 253, 1.5, 0.0);
    let z = e.zone_create("Z", rect(1.0, 0.0, 2.0, 2.0)).unwrap();
    let m = e.zone_members(z).unwrap();
    let uv: Vec<(f32, f32)> = m.iter().map(|m| (m.u, m.v)).collect();
    assert_eq!(m.len(), 3);
    assert!(near_f(uv[0].0, 0.0) && near_f(uv[0].1, 0.0), "{uv:?}");
    assert!(near_f(uv[1].0, 1.0) && near_f(uv[1].1, 1.0), "{uv:?}");
    assert!(near_f(uv[2].0, 0.75) && near_f(uv[2].1, 0.5), "{uv:?}");
}

#[test]
fn zon_03_a_turned_zone_turns_the_place_back_around_its_centre() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.5); // half a metre behind the centre
    let z = e
        .zone_create(
            "Z",
            Rect {
                rot: 90.0,
                ..rect(0.0, 0.0, 2.0, 1.0)
            },
        )
        .unwrap();
    let m = e.zone_members(z).unwrap();
    assert_eq!(m.len(), 1);
    // Turned by −90° the offset (0, 0.5) becomes (−0.5, 0): the zone's left.
    assert!(near_f(m[0].u, 0.25) && near_f(m[0].v, 0.5), "{m:?}");
}

#[test]
fn zon_03_the_canvas_does_not_follow_the_members() {
    let (mut e, z) = three(None);
    let before: Vec<(f32, f32)> = e
        .zone_members(z)
        .unwrap()
        .iter()
        .map(|m| (m.u, m.v))
        .collect();
    e.patch_park(&[251]).unwrap();
    e.tick(0.0);
    let after: Vec<(f32, f32)> = e
        .zone_members(z)
        .unwrap()
        .iter()
        .map(|m| (m.u, m.v))
        .collect();
    assert_eq!(after, before[1..].to_vec());
}

// ---- ZON-04 the stack --------------------------------------------------------------------------

#[test]
fn zon_04_up_to_eight_layers_with_their_defaults() {
    let mut e = rig();
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    assert_eq!(MAX_LAYERS, 8);
    for _ in 0..8 {
        e.zone_layer_add(z, solid(RED), None).unwrap();
    }
    assert!(matches!(
        e.zone_layer_add(z, solid(RED), None),
        Err(CoreError::InvalidOption(_))
    ));
    let l = &e.zone(z).unwrap().layers[0];
    // ZON-08: opacity, offset, scale, rotation, tint, speed and brightness are the zone fixture's
    // attributes now (their defaults are tests/zone_fixture.rs's).
    assert_eq!(l.blend, Blend::Over);
    assert_eq!(l.contrast, 1.0);
    assert_eq!(l.mask, Mask::None);
}

#[test]
fn zon_04_add_at_move_and_remove_keep_the_stack_bottom_first() {
    let mut e = rig();
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    assert_eq!(e.zone_layer_add(z, solid(RED), None).unwrap(), 0);
    assert_eq!(e.zone_layer_add(z, solid(GREEN), None).unwrap(), 1);
    assert_eq!(e.zone_layer_add(z, solid(BLUE), Some(0)).unwrap(), 0);
    let colours = |e: &Engine| {
        e.zone(z)
            .unwrap()
            .layers
            .iter()
            .map(|l| match &l.contents[0] {
                Content::Solid { colour, .. } => *colour,
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(colours(&e), vec![BLUE, RED, GREEN]);
    e.zone_layer_move(z, 0, 2).unwrap();
    assert_eq!(colours(&e), vec![RED, GREEN, BLUE]);
    e.zone_layer_remove(z, 1).unwrap();
    assert_eq!(colours(&e), vec![RED, BLUE]);
    assert!(e.zone_layer_remove(z, 2).is_err());
    assert!(e.zone_layer_move(z, 0, 5).is_err());
    assert!(e.zone_layer_add(z, solid(RED), Some(3)).is_err());
}

#[test]
fn zon_04_layer_set_takes_each_value_in_its_range() {
    let mut e = rig();
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    let good = [
        LayerSet::Opacity(0.5),
        LayerSet::Blend(Blend::Screen),
        LayerSet::Offset([-1.0, 1.0]),
        LayerSet::Scale(10.0),
        LayerSet::Rotation(360.0),
        LayerSet::Tint(GREEN),
        LayerSet::Brightness(-1.0),
        LayerSet::Contrast(2.0),
        LayerSet::Speed(-4.0),
        LayerSet::Mask(Mask::Below { invert: true }),
        LayerSet::Content(solid(BLUE)),
    ];
    for set in good {
        e.zone_layer_set(z, 0, set.clone())
            .unwrap_or_else(|err| panic!("{set:?}: {err}"));
    }
    let l = e.zone(z).unwrap().layers[0].clone();
    // ZON-08: the values the programmer holds on the zone's fixture (levels, tests/zone_fixture.rs).
    let f = Item::fixture(e.zone(z).unwrap().fixture);
    let held = |name: &str| e.programmer().stored_item(f, name);
    let lv = |v: f32| Some(Stored::Value(Value::Level(v)));
    assert_eq!(held("L1 Opacity"), lv(0.5));
    assert_eq!(
        (held("L1 Offset U"), held("L1 Offset V")),
        (lv(0.0), lv(1.0))
    );
    assert_eq!((held("L1 Scale"), held("L1 Rotation")), (lv(1.0), lv(1.0)));
    assert_eq!(
        (held("L1 Tint"), held("L1 Brightness"), held("L1 Speed")),
        (Some(Stored::Value(Value::Colour(GREEN))), lv(0.0), lv(0.0))
    );
    assert_eq!((l.blend, l.contrast), (Blend::Screen, 2.0));
    assert_eq!(l.mask, Mask::Below { invert: true });
    assert_eq!(l.contents, vec![solid(RED), solid(BLUE)]);
    let bad = [
        LayerSet::Opacity(1.5),
        LayerSet::Opacity(f32::NAN),
        LayerSet::Offset([0.0, 1.5]),
        LayerSet::Scale(0.05),
        LayerSet::Rotation(-1.0),
        LayerSet::Brightness(1.5),
        LayerSet::Contrast(2.5),
        LayerSet::Speed(5.0),
        LayerSet::Mask(Mask::Shape {
            shape: MaskShape::Rect,
            softness: 2.0,
            invert: false,
        }),
        LayerSet::Mask(Mask::Image {
            image: 99,
            invert: false,
        }),
    ];
    for set in bad {
        assert!(
            matches!(
                e.zone_layer_set(z, 0, set.clone()),
                Err(CoreError::InvalidOption(_))
            ),
            "{set:?}"
        );
    }
    assert_eq!(e.zone(z).unwrap().layers[0], l, "nothing changed");
    assert!(e.zone_layer_set(z, 1, LayerSet::Opacity(0.5)).is_err());
}

#[test]
fn zon_04_zone_set_takes_its_values_in_range() {
    let mut e = rig();
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_set(
        z,
        &[
            ZoneSet::Bpm(120.0),
            ZoneSet::Output(Some(MapOutput::Both)),
            ZoneSet::Top(0.5),
            ZoneSet::Gamma(2.2),
            ZoneSet::Intensity(0.75),
        ],
    )
    .unwrap();
    let zone = e.zone(z).unwrap();
    assert_eq!(
        (
            zone.bpm,
            zone.output,
            zone.top,
            zone.gamma,
            e.programmer()
                .stored_item(Item::fixture(zone.fixture), "Intensity")
        ),
        (
            120.0,
            Some(MapOutput::Both),
            0.5,
            2.2,
            Some(Stored::Value(Value::Level(0.75)))
        )
    );
    for bad in [
        ZoneSet::Bpm(0.0),
        ZoneSet::Bpm(301.0),
        ZoneSet::Top(1.1),
        ZoneSet::Gamma(0.4),
        ZoneSet::Gamma(3.1),
        ZoneSet::Intensity(-0.1),
    ] {
        assert!(
            e.zone_set(z, std::slice::from_ref(&bad)).is_err(),
            "{bad:?}"
        );
    }
}

// ---- ZON-05 compositing ------------------------------------------------------------------------

#[test]
fn zon_05_the_five_blends_act_on_the_colour_below() {
    let v = TargetColour {
        r: 0.2,
        g: 0.4,
        b: 0.6,
    };
    let cases = [
        (Blend::Over, (0.6, 0.2, 0.3)),
        (Blend::Add, (0.7, 0.4, 0.6)),
        (Blend::Max, (0.6, 0.4, 0.6)),
        (Blend::Multiply, (0.2, 0.2, 0.3)),
        (Blend::Screen, (0.6, 0.4, 0.6)),
    ];
    for (b, (r, g, bl)) in cases {
        let (c, alpha) = blend((v, 0.5), RED, 0.5, b);
        assert!(near_c(c, TargetColour { r, g, b: bl }), "{b:?}: {c:?}");
        assert!(near_f(alpha, 0.75), "{b:?}: alpha {alpha}");
    }
    let (c, _) = blend((grey(0.8), 1.0), TargetColour::WHITE, 1.0, Blend::Add);
    assert_eq!(c, TargetColour::WHITE, "clamped to 1");
}

#[test]
fn zon_05_the_bottom_is_transparent_black_and_layers_stack_bottom_to_top() {
    let (mut e, z) = three(Some(MapOutput::Colour));
    e.tick(0.0);
    assert_eq!(e.zone_composite(z, 0.5, 0.5), Some((grey(0.0), 0.0)));
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_add(z, solid(GREEN), None).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Opacity(0.5)).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Blend(Blend::Add)).unwrap();
    e.tick(TICK);
    let (c, a) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(
        near_c(
            c,
            TargetColour {
                r: 1.0,
                g: 0.5,
                b: 0.0
            }
        ),
        "{c:?}"
    );
    assert!(near_f(a, 1.0));
    let (d, r, g, b) = par(&e, 252);
    assert_eq!(d, 0, "Colour output leaves the dimmer");
    assert!(
        near(r, 255) && near(g, 128) && near(b, 0),
        "{:?}",
        (r, g, b)
    );
}

#[test]
fn zon_05_tint_contrast_and_brightness_shape_a_layer() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, solid(TargetColour::WHITE), None)
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Tint(RED)).unwrap();
    e.tick(0.0);
    assert!(near_c(e.zone_composite(z, 0.5, 0.5).unwrap().0, RED));
    e.zone_layer_set(z, 0, LayerSet::Content(solid(grey(0.75))))
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Tint(TargetColour::WHITE))
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Contrast(2.0)).unwrap();
    e.tick(TICK);
    assert!(near_c(e.zone_composite(z, 0.5, 0.5).unwrap().0, grey(1.0)));
    e.zone_layer_set(z, 0, LayerSet::Content(solid(grey(0.5))))
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Brightness(0.25)).unwrap();
    e.tick(2.0 * TICK);
    assert!(near_c(e.zone_composite(z, 0.5, 0.5).unwrap().0, grey(0.75)));
}

#[test]
fn zon_05_the_transform_moves_turns_and_scales_the_content() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, split(), None).unwrap();
    e.tick(0.0);
    let colour = |e: &Engine, u| e.zone_composite(z, u, 0.5).unwrap().0;
    assert!(near_c(colour(&e, 0.25), RED));
    assert!(near_c(colour(&e, 0.75), BLUE));
    e.zone_layer_set(z, 0, LayerSet::Offset([0.5, 0.0]))
        .unwrap();
    e.tick(TICK);
    assert!(near_c(colour(&e, 0.75), RED), "moved right by half");
    e.zone_layer_set(z, 0, LayerSet::Offset([0.0, 0.0]))
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Rotation(180.0)).unwrap();
    e.tick(2.0 * TICK);
    assert!(near_c(colour(&e, 0.25), BLUE), "turned half way round");
    e.zone_layer_set(z, 0, LayerSet::Rotation(0.0)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Scale(0.25)).unwrap();
    e.tick(3.0 * TICK);
    // At a quarter size the left half of the canvas samples the content far to the left of its
    // centre: (0.45 − 0.5) / 0.25 + 0.5 = 0.3, still red; 0.6 samples 0.9, blue.
    assert!(near_c(colour(&e, 0.45), RED));
    assert!(near_c(colour(&e, 0.6), BLUE));
}

// ---- ZON-06 masks ------------------------------------------------------------------------------

#[test]
fn zon_06_below_shows_a_layer_where_the_layer_below_is_bright() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, solid(TargetColour::WHITE), None)
        .unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Mask(Mask::Below { invert: false }))
        .unwrap();
    e.tick(0.0);
    let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(
        near_c(
            c,
            TargetColour {
                r: 0.75,
                g: 0.25,
                b: 0.25
            }
        ),
        "{c:?}"
    );
    e.zone_layer_set(z, 1, LayerSet::Mask(Mask::Below { invert: true }))
        .unwrap();
    e.tick(TICK);
    let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(
        near_c(
            c,
            TargetColour {
                r: 0.75,
                g: 0.25,
                b: 0.25
            }
        ),
        "1 − 0.5 is 0.5 too: {c:?}"
    );
}

#[test]
fn zon_06_a_shape_mask_with_softness_and_invert() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, solid(RED), None).unwrap();
    let mask = |shape, softness, invert| {
        LayerSet::Mask(Mask::Shape {
            shape,
            softness,
            invert,
        })
    };
    e.zone_layer_set(z, 0, mask(MaskShape::Ellipse, 0.0, false))
        .unwrap();
    e.tick(0.0);
    let alpha = |e: &Engine, u, v| e.zone_composite(z, u, v).unwrap().1;
    assert!(near_f(alpha(&e, 0.5, 0.5), 1.0));
    assert!(near_f(alpha(&e, 0.05, 0.05), 0.0), "outside the ellipse");
    e.zone_layer_set(z, 0, mask(MaskShape::Rect, 0.5, false))
        .unwrap();
    e.tick(TICK);
    assert!(near_f(alpha(&e, 0.05, 0.5), 0.2), "d 0.9 in the soft band");
    assert!(near_f(alpha(&e, 0.875, 0.5), 0.5), "d 0.75");
    assert!(near_f(alpha(&e, 0.5, 0.5), 1.0));
    e.zone_layer_set(z, 0, mask(MaskShape::Rect, 0.5, true))
        .unwrap();
    e.tick(2.0 * TICK);
    assert!(near_f(alpha(&e, 0.05, 0.5), 0.8), "inverted");
}

#[test]
fn zon_06_an_image_mask_takes_the_image_brightness_as_alpha() {
    let (mut e, z) = three(None);
    let img = e
        .image_import("Half", 2, 1, &[255, 255, 255, 0, 0, 0])
        .unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_set(
        z,
        0,
        LayerSet::Mask(Mask::Image {
            image: img,
            invert: false,
        }),
    )
    .unwrap();
    e.tick(0.0);
    assert!(near_f(e.zone_composite(z, 0.25, 0.5).unwrap().1, 1.0));
    assert!(near_f(e.zone_composite(z, 0.75, 0.5).unwrap().1, 0.0));
    assert!(
        e.image_remove(img).is_err(),
        "an image a zone uses is not removed"
    );
}

// ---- ZON-07 content ----------------------------------------------------------------------------

#[test]
fn zon_07_a_solid_palette_reference_stays_a_reference() {
    let (mut e, z) = three(None);
    let mut global = BTreeMap::new();
    global.insert(
        "Colour".to_string(),
        GlobalValue::Value(Value::Colour(GREEN)),
    );
    e.add_palette(Palette {
        id: 7,
        number: 7,
        window: Window::Colours,
        handle: 7,
        legend: "Green".into(),
        icon: None,
        global,
        shared: BTreeMap::new(),
        shared_cells: BTreeMap::new(),
        fixtures: BTreeMap::new(),
        effects: Vec::new(),
    })
    .unwrap();
    e.zone_layer_add(
        z,
        Content::Solid {
            colour: RED,
            palette: Some(7),
        },
        None,
    )
    .unwrap();
    e.tick(0.0);
    assert!(near_c(e.zone_composite(z, 0.5, 0.5).unwrap().0, GREEN));
    e.delete_palette(7).unwrap();
    e.tick(TICK);
    assert!(
        near_c(e.zone_composite(z, 0.5, 0.5).unwrap().0, RED),
        "the fallback"
    );
}

#[test]
fn zon_07_a_generator_runs_at_the_zone_bpm_times_the_layer_speed() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, split(), None).unwrap();
    e.tick(0.0);
    assert!(near_c(e.zone_composite(z, 0.25, 0.5).unwrap().0, RED));
    tick_to(&mut e, 1.0); // 30 BPM: half a cycle
    assert!(near_c(e.zone_composite(z, 0.25, 0.5).unwrap().0, BLUE));
    let (mut f, y) = three(None);
    f.zone_layer_add(y, split(), None).unwrap();
    f.zone_layer_set(y, 0, LayerSet::Speed(2.0)).unwrap();
    tick_to(&mut f, 0.5);
    assert!(near_c(f.zone_composite(y, 0.25, 0.5).unwrap().0, BLUE));
    let (mut g, x) = three(None);
    g.zone_layer_add(x, split(), None).unwrap();
    g.zone_set(x, &[ZoneSet::Bpm(60.0)]).unwrap();
    tick_to(&mut g, 1.0); // a whole cycle
    assert!(near_c(g.zone_composite(x, 0.25, 0.5).unwrap().0, RED));
}

#[test]
fn zon_07_an_image_generator_shows_the_image() {
    let (mut e, z) = three(None);
    let img = e.image_import("RB", 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
    e.zone_layer_add(
        z,
        Content::Generator {
            source: MapSource::Image,
            map: Map {
                image: Some(img),
                ..Map::default()
            },
            colours: vec![TargetColour::WHITE, grey(0.0)],
            crossfade: 0.0,
        },
        None,
    )
    .unwrap();
    e.tick(0.0);
    assert!(near_c(e.zone_composite(z, 0.25, 0.5).unwrap().0, RED));
    assert!(near_c(e.zone_composite(z, 0.75, 0.5).unwrap().0, BLUE));
}

#[test]
fn zon_07_a_generator_is_validated_as_an_entry_map_is() {
    let (mut e, z) = three(None);
    let bad = [
        Content::Generator {
            source: MapSource::Linear,
            map: Map::default(),
            colours: vec![RED],
            crossfade: 0.0,
        },
        Content::Generator {
            source: MapSource::Linear,
            map: Map {
                zoom: 50.0,
                ..Map::default()
            },
            colours: vec![RED, BLUE],
            crossfade: 0.0,
        },
        Content::Generator {
            source: MapSource::Text,
            map: Map {
                text: "ü".into(),
                ..Map::default()
            },
            colours: vec![RED, BLUE],
            crossfade: 0.0,
        },
        Content::Generator {
            source: MapSource::Image,
            map: Map {
                image: Some(42),
                ..Map::default()
            },
            colours: vec![RED, BLUE],
            crossfade: 0.0,
        },
    ];
    for content in bad {
        assert!(
            e.zone_layer_add(z, content.clone(), None).is_err(),
            "{content:?}"
        );
    }
    assert!(e.zone(z).unwrap().layers.is_empty());
}

#[test]
fn zon_07_video_and_ndi_are_kept_and_compose_as_transparent() {
    let mut show = rig().to_show(meta());
    show.media = vec![Media {
        id: 1,
        name: "Clouds".into(),
        file: "clouds.mov".into(),
        sha256: "00".repeat(32),
        width: 1920,
        height: 1080,
        duration: 12.5,
        fps: 25.0,
        thumbnail: String::new(),
        ..Media::default()
    }];
    let (mut e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(e.media().len(), 1);
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_add(
        z,
        Content::Video {
            media: 1,
            mode: VideoMode::Bounce,
        },
        None,
    )
    .unwrap();
    e.zone_layer_add(
        z,
        Content::Ndi {
            source: "CHURCH-PC (Presentation)".into(),
        },
        None,
    )
    .unwrap();
    e.tick(0.0);
    assert_eq!(e.zone_composite(z, 0.5, 0.5), Some((RED, 1.0)));
    for bad in [
        Content::Video {
            media: 2,
            mode: VideoMode::Loop,
        },
        Content::Ndi { source: "".into() },
        Content::Ndi {
            source: "x".repeat(257),
        },
    ] {
        assert!(e.zone_layer_add(z, bad.clone(), None).is_err(), "{bad:?}");
    }
}

#[test]
fn zon_07_the_same_inputs_give_the_same_composite() {
    let run = || {
        let (mut e, z) = three(Some(MapOutput::Colour));
        e.zone_layer_add(
            z,
            Content::Generator {
                source: MapSource::Noise,
                map: Map::default(),
                colours: vec![RED, GREEN, BLUE],
                crossfade: 0.5,
            },
            None,
        )
        .unwrap();
        tick_to(&mut e, 3.0);
        (251..=253).map(|id| par(&e, id)).collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

// ---- ZON-10 mapping ----------------------------------------------------------------------------

#[test]
fn zon_10_colour_lerps_from_below_by_intensity_times_alpha() {
    let (mut e, z) = three(Some(MapOutput::Colour));
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.tick(0.0);
    assert_eq!(par(&e, 251), (0, 255, 0, 0));
    e.zone_set(z, &[ZoneSet::Intensity(0.5)]).unwrap();
    e.tick(TICK);
    let (d, r, g, b) = par(&e, 251);
    assert_eq!(d, 0);
    assert!(
        near(r, 255) && near(g, 128) && near(b, 128),
        "{:?}",
        (r, g, b)
    );
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
    e.tick(2.0 * TICK);
    // e = 0.5 red (over transparent black), A = 0.5: lerp(white, (0.5, 0, 0), 0.5).
    let (_, r, g, b) = par(&e, 251);
    assert!(
        near(r, 191) && near(g, 128) && near(b, 128),
        "{:?}",
        (r, g, b)
    );
}

#[test]
fn zon_10_dimmer_takes_the_brightness_times_top() {
    let (mut e, z) = three(Some(MapOutput::Dimmer));
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_set(z, &[ZoneSet::Top(0.5)]).unwrap();
    e.tick(0.0);
    let (d, r, g, b) = par(&e, 251);
    assert!(near(d, 128), "{d}");
    assert_eq!((r, g, b), (255, 255, 255), "the colour is left");
    e.zone_set(z, &[ZoneSet::Output(Some(MapOutput::Both))])
        .unwrap();
    e.tick(TICK);
    let (d, r, g, b) = par(&e, 251);
    assert!(near(d, 128), "{d}");
    assert_eq!((r, g, b), (255, 0, 0));
}

#[test]
fn zon_10_gamma_shapes_the_brightness_and_the_colour() {
    let (mut e, z) = three(Some(MapOutput::Both));
    e.zone_layer_add(z, solid(grey(0.5)), None).unwrap();
    e.zone_set(z, &[ZoneSet::Gamma(2.0)]).unwrap();
    e.tick(0.0);
    let (d, r, _, _) = par(&e, 251);
    assert!(near(d, 64) && near(r, 64), "{d} {r}");
}

#[test]
fn zon_10_the_automatic_output_and_a_member_without_colour() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 201, 1.0, 0.0); // a one-channel dimmer at 21
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.5, 0.5)).unwrap(); // 251 only
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.tick(0.0);
    assert_eq!(
        par(&e, 251),
        (0, 255, 0, 0),
        "every member has colour: Colour"
    );
    e.zone_set(z, &[ZoneSet::Rect(rect(0.5, 0.0, 2.0, 1.0))])
        .unwrap();
    e.tick(TICK);
    assert_eq!(par(&e, 251), (255, 255, 0, 0), "a dimmer joined: Both");
    assert_eq!(dmx(&e, 21), 255, "the dimmer takes the brightness");
    e.zone_set(z, &[ZoneSet::Output(Some(MapOutput::Colour))])
        .unwrap();
    e.tick(2.0 * TICK);
    assert_eq!(dmx(&e, 21), 255, "without colour: Dimmer alone");
    assert_eq!(par(&e, 251).0, 0);
}

/// An RGBW par (Dimmer 1, RGB 2–4, White 5 at D65) with auto-mix on.
const RGBW: &str = r#"{ "manufacturer": "T", "model": "RGBW", "source": "channel-list", "modes": [ {
  "name": "5ch", "footprint": 5, "automix": true,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
    { "name": "White", "group": "C", "kind": "Ltp", "channel": 5, "emitter": true,
      "cie": [0.3127, 0.3290] } ] } ] }"#;

#[test]
fn zon_10_a_lamp_with_a_white_emitter_takes_the_picture_through_its_own_colour_mixing() {
    // Owner, 2026-12-10: the white emitter's colour temperature is the lamp's, from its profile;
    // the zone sets the member's colour and the fixture's own conversion (ENG-21) finds the white.
    let mut e = rig();
    e.add_profile("rgbw", Profile::from_json(RGBW).unwrap())
        .unwrap();
    patch(&mut e, 400, "rgbw", 101);
    at(&mut e, 400, 0.0, 0.0);
    let z = e.zone_create("W", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_set(
        z,
        &[
            ZoneSet::Intensity(1.0),
            ZoneSet::Output(Some(MapOutput::Colour)),
        ],
    )
    .unwrap();
    e.zone_layer_add(
        z,
        solid(TargetColour {
            r: 1.0,
            g: 0.5,
            b: 0.5,
        }),
        None,
    )
    .unwrap();
    e.set_programmer_value(400, "Dimmer", 1.0).unwrap();
    e.tick(0.0);
    let out: Vec<u8> = (101..=105).map(|a| dmx(&e, a)).collect();
    assert_eq!(
        out,
        [255, 128, 0, 0, 128],
        "the white comes out of the white emitter"
    );
}

#[test]
fn zon_10_the_programmer_wins_over_the_zone() {
    let (mut e, z) = three(Some(MapOutput::Both));
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.set_programmer_value(251, "Colour", GREEN).unwrap();
    e.set_programmer_value(252, "Dimmer", 0.25).unwrap();
    e.tick(0.0);
    let (d, r, g, b) = par(&e, 251);
    assert_eq!((d, r, g, b), (255, 0, 255, 0), "Colour from the programmer");
    let (d, r, g, b) = par(&e, 252);
    assert!(near(d, 64), "Dimmer from the programmer: {d}");
    assert_eq!((r, g, b), (255, 0, 0));
}

#[test]
fn zon_10_below_is_what_the_playbacks_give() {
    let (mut e, z) = three(Some(MapOutput::Colour));
    select(&mut e, &[251]);
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    e.set_programmer_value(251, "Colour", BLUE).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    e.clear();
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(0.5)]).unwrap();
    tick_to(&mut e, 5.0);
    let (d, r, g, b) = par(&e, 251);
    assert_eq!(d, 255, "the playback's dimmer");
    assert!(near(r, 128) && g == 0 && near(b, 128), "{:?}", (r, g, b));
    e.zone_set(z, &[ZoneSet::Intensity(0.0)]).unwrap();
    e.tick(5.1);
    assert_eq!(
        par(&e, 251),
        (255, 0, 0, 255),
        "at 0 % as the playback has it"
    );
}

#[test]
fn zon_10_cells_take_their_own_point() {
    let mut e = rig();
    at(&mut e, 901, 0.0, 0.0); // cells at x −0.1, 0, 0.1
    let z = e.zone_create("Bar", rect(0.0, 0.0, 0.3, 0.3)).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_add(z, split(), None).unwrap();
    e.tick(0.0);
    assert_eq!((dmx(&e, 61), dmx(&e, 62), dmx(&e, 63)), (255, 0, 0));
    assert_eq!((dmx(&e, 67), dmx(&e, 68), dmx(&e, 69)), (0, 0, 255));
}

/// A mover as the Shehds Beam+Wash (FIX-35): Dimmer on the fixture (1), three RGB cells (2–4,
/// 5–7, 8–10) with no Dimmer of their own.
const MOVER: &str = r#"{ "manufacturer": "T", "model": "Mover", "source": "channel-list", "modes": [ {
  "name": "10ch", "footprint": 10,
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ],
  "cells": [
    { "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] }, "attributes": [] },
    { "colour": { "system": "RGB", "components": [ { "channel": 5 }, { "channel": 6 }, { "channel": 7 } ] }, "attributes": [] },
    { "colour": { "system": "RGB", "components": [ { "channel": 8 }, { "channel": 9 }, { "channel": 10 } ] }, "attributes": [] } ] } ] }"#;

#[test]
fn zon_10_a_zone_dimmer_opens_the_dimmer_its_cells_hang_on() {
    // FIX-35: the zone's Dimmer reaches the cells' virtual Dimmers, but the light also passes the
    // fixture's own Dimmer; left at 0 the mover stayed dark while the pars lit.
    let mut e = rig();
    e.add_profile("mover", Profile::from_json(MOVER).unwrap())
        .unwrap();
    patch(&mut e, 950, "mover", 201);
    at(&mut e, 950, 0.0, 0.0);
    let z = e.zone_create("Z", rect(0.0, 0.0, 1.0, 1.0)).unwrap();
    e.zone_set(
        z,
        &[
            ZoneSet::Intensity(1.0),
            ZoneSet::Output(Some(MapOutput::Both)),
            ZoneSet::Top(0.5),
        ],
    )
    .unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 201), 255, "the fixture's Dimmer opens");
    let cell: Vec<u8> = (202..=204).map(|a| dmx(&e, a)).collect();
    assert!(
        near(cell[0], 128) && cell[1] == 0 && cell[2] == 0,
        "{cell:?}"
    );
    e.zone_set(z, &[ZoneSet::Intensity(0.5)]).unwrap();
    e.tick(TICK);
    assert!(near(dmx(&e, 201), 128), "{}", dmx(&e, 201));
    e.zone_set(
        z,
        &[
            ZoneSet::Intensity(1.0),
            ZoneSet::Output(Some(MapOutput::Colour)),
        ],
    )
    .unwrap();
    e.tick(2.0 * TICK);
    assert_eq!(dmx(&e, 201), 0, "Colour leaves every dimmer as below");
    e.zone_set(z, &[ZoneSet::Output(Some(MapOutput::Both))])
        .unwrap();
    e.set_programmer_value(950, "Dimmer", 0.25).unwrap();
    e.tick(3.0 * TICK);
    assert!(near(dmx(&e, 201), 64), "the programmer wins");
}

#[test]
fn zon_10_nothing_opaque_leaves_the_members() {
    let (mut e, z) = three(Some(MapOutput::Both));
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.0)).unwrap();
    e.tick(0.0);
    assert_eq!(par(&e, 251), (0, 255, 255, 255));
}

// ---- ZON-11 safety -----------------------------------------------------------------------------

#[test]
fn zon_11_a_malformed_zone_is_left_out_at_load_with_a_warning() {
    let (mut e, z) = three(None);
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_create("Second", rect(5.0, 0.0, 1.0, 1.0)).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    json["zones"][1]["rect"]["w"] = json!(0.0);
    let (show, lines) = Show::from_json(&json.to_string()).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert_eq!(loaded.zones().len(), 1);
    assert_eq!(loaded.zones()[0].name, "Stage");
    let all: Vec<String> = lines.into_iter().chain(warnings).collect();
    assert!(
        all.iter()
            .any(|l| l.contains("Second") || l.contains("zone")),
        "{all:?}"
    );
}

#[test]
#[ignore = "benchmark: cargo test --release -- --ignored zon_11"]
fn zon_11_eight_layers_over_2000_points_stay_within_a_tick() {
    let mut e = church();
    let mut id = 10_000;
    for universe in 2..=5u16 {
        for address in 1..=500u16 {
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
                profile: "dimmer".into(),
                mode: None,
                universe,
                address,
            })
            .unwrap();
            at(
                &mut e,
                id,
                f32::from(address) * 0.02,
                f32::from(universe) * 0.5,
            );
            id += 1;
        }
    }
    let z = e.zone_create("Wall", rect(5.0, 1.75, 11.0, 3.0)).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    let sources = [
        MapSource::Linear,
        MapSource::Radial,
        MapSource::Sweep,
        MapSource::Noise,
    ];
    for n in 0..8 {
        e.zone_layer_add(
            z,
            Content::Generator {
                source: sources[n % 4],
                map: Map::default(),
                colours: vec![RED, GREEN, BLUE],
                crossfade: 0.5,
            },
            None,
        )
        .unwrap();
        e.zone_layer_set(z, n, LayerSet::Opacity(0.7)).unwrap();
        e.zone_layer_set(z, n, LayerSet::Blend(Blend::Screen))
            .unwrap();
    }
    e.tick(0.0);
    assert_eq!(e.zone_members(z).unwrap().len(), 2000);
    let with = std::time::Instant::now();
    for i in 1..=100 {
        e.tick(f64::from(i) * TICK);
    }
    let per_tick = with.elapsed() / 100;
    println!("8 layers over 2000 points: {per_tick:?} a tick");
    assert!(
        per_tick < std::time::Duration::from_millis(25),
        "{per_tick:?} a tick is over the 40 Hz budget"
    );
}

// ---- ZON-16 / SHW-43 schema 27 -----------------------------------------------------------------

#[test]
fn shw_43_schema_27_saves_and_loads_zones_and_media() {
    assert_eq!(SCHEMA_VERSION, 36);
    let (mut e, z) = three(Some(MapOutput::Both));
    e.zone_layer_add(z, split(), None).unwrap();
    e.zone_layer_set(
        z,
        0,
        LayerSet::Mask(Mask::Shape {
            shape: MaskShape::Ellipse,
            softness: 0.25,
            invert: true,
        }),
    )
    .unwrap();
    e.zone_exclude(z, &[Item::fixture(252)]).unwrap();
    e.zone_set(z, &[ZoneSet::Bpm(90.0), ZoneSet::Gamma(2.2)])
        .unwrap();
    let show = e.to_show(meta());
    assert_eq!(show.schema_version, SCHEMA_VERSION);
    let json = show.to_json();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["zones"][0]["name"], json!("Stage"));
    assert_eq!(
        v["zones"][0]["layers"][0]["contents"][0]["kind"],
        json!("Generator")
    );
    assert_eq!(v["zones"][0]["layers"][0]["mask"]["kind"], json!("Shape"));
    let (back, lines) = Show::from_json(&json).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    let (loaded, warnings) = Engine::from_show(&back);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.zones(), e.zones());
    assert_eq!(back.to_json(), json, "a round trip keeps the bytes");
}

#[test]
fn shw_43_a_zone_saved_before_content_lists_loads_with_its_content() {
    // Schema 27 as #425 wrote it: one `content` per layer and the layer values in the layer.
    let (e, z) = three(Some(MapOutput::Colour));
    let mut v: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["zones"][0]["intensity"] = json!(1.0);
    v["zones"][0]["layers"] = json!([{
        "content": { "kind": "Solid", "colour": { "r": 1.0, "g": 0.0, "b": 0.0 } },
        "opacity": 0.5, "blend": "Add", "offset": [0.0, 0.0], "scale": 1.0, "rotation": 0.0,
        "tint": { "r": 1.0, "g": 1.0, "b": 1.0 }, "brightness": 0.0, "contrast": 1.0, "speed": 1.0,
        "mask": { "kind": "None" }
    }]);
    let (show, _) = Show::from_json(&v.to_string()).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let layer = &loaded.zone(z).unwrap().layers[0];
    assert_eq!(layer.contents, vec![solid(RED)]);
    assert_eq!(layer.blend, Blend::Add);
}

#[test]
fn shw_43_a_show_without_zones_writes_no_zone_keys() {
    let json = rig().to_show(meta()).to_json();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        v.get("zones").is_none() && v.get("media").is_none(),
        "{json}"
    );
}

#[test]
fn shw_43_an_older_show_loads_with_no_zones() {
    let mut v: serde_json::Value = serde_json::from_str(&rig().to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(26);
    let (show, lines) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(show.schema_version, 36);
    assert!(show.zones.is_empty() && show.media.is_empty());
    assert!(lines.iter().any(|l| l.starts_with("26 -> 27")), "{lines:?}");
}

#[test]
fn shw_43_a_newer_schema_is_refused() {
    let mut v: serde_json::Value = serde_json::from_str(&rig().to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(37);
    assert!(Show::from_json(&v.to_string()).is_err());
}
