//! Zones with NDI (ZNB-05): `specs/modules/zones.md` ZON-07 `Ndi` and ZON-14, core side. The
//! daemon's side (the helper's NDI streams and the source finder) is `cmdmx-daemon/src/media.rs`.
//!
//! API under test (`cmdmx_core::zone` unless noted):
//! - `NdiWant<'a> { zone: ZoneId, layer: usize, source: &'a str, max_side: u32 }`.
//! - `Engine::zone_ndi() -> impl Iterator<Item = NdiWant<'_>>`: every layer whose drawn entry (or
//!   the one it fades into) is `Ndi`, in zone order and bottom first. Allocation-free.
//! - `Engine::zone_video_frame(..)` takes an `Ndi` layer's frames as a `Video` layer's.
//! - `Engine::ndi_set_silent(source: &str, silent: bool)`: the first time a source goes silent, one
//!   warning naming it; `zone_status` of a zone with a layer on it says `NDI source silent: <name>`.
//!   A silent source's layers draw nothing (transparent) until it sends again.
//! - `Engine::ndi_set(available: bool, sources: Vec<String>)`, `Engine::ndi() -> (bool, &[String])`:
//!   what the daemon's finder last found; live state, not saved.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::engine::Engine;
use cmdmx_core::zone::{Content, Frame, Rect, ZoneSet};
use common::church;

const TICK: f64 = 0.025;

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
        h: 1.0,
        rot: 0.0,
    }
}

fn ndi(name: &str) -> Content {
    Content::Ndi {
        source: name.into(),
    }
}

fn solid(r: f32, g: f32, b: f32) -> Content {
    Content::Solid {
        colour: TargetColour { r, g, b },
        palette: None,
    }
}

/// A zone over nothing with a blue Solid at the bottom and an NDI layer on top.
fn zone_with_ndi() -> (Engine, u32) {
    let mut e = church();
    let z = e.zone_create("Z", rect()).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_add(z, solid(0.0, 0.0, 1.0), None).unwrap();
    e.zone_layer_add(z, ndi("STUDIO (Screen)"), None).unwrap();
    (e, z)
}

fn red() -> Vec<u8> {
    [255u8, 0, 0, 255].repeat(4)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

#[test]
fn zon_14_an_ndi_layer_is_wanted_with_its_source_and_size() {
    let (mut e, z) = zone_with_ndi();
    e.tick(0.0);
    let wants: Vec<_> = e
        .zone_ndi()
        .map(|w| (w.zone, w.layer, w.source.to_string(), w.max_side))
        .collect();
    assert_eq!(wants, vec![(z, 1, "STUDIO (Screen)".to_string(), 256)]);
    assert_eq!(e.zone_videos().count(), 0, "an NDI layer is no video");
    e.zone_layer_remove(z, 1).unwrap();
    e.tick(TICK);
    assert_eq!(e.zone_ndi().count(), 0);
}

#[test]
fn zon_14_an_ndi_frame_is_drawn_and_without_one_the_layer_is_transparent() {
    let (mut e, z) = zone_with_ndi();
    e.tick(0.0);
    let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(near(c.b, 1.0) && near(c.r, 0.0), "no frame yet: {c:?}");
    let px = red();
    e.zone_video_frame(
        z,
        1,
        Frame {
            width: 2,
            height: 2,
            rgba: &px,
        },
    )
    .unwrap();
    e.tick(TICK);
    let (c, a) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(near(c.r, 1.0) && near(c.b, 0.0), "{c:?}");
    assert!(near(a, 1.0));
}

#[test]
fn zon_14_a_silent_source_is_transparent_and_warns_once() {
    let (mut e, z) = zone_with_ndi();
    e.tick(0.0);
    let px = red();
    let f = Frame {
        width: 2,
        height: 2,
        rgba: &px,
    };
    e.zone_video_frame(z, 1, f).unwrap();
    e.tick(TICK);
    drop(e.drain_warnings());
    e.ndi_set_silent("STUDIO (Screen)", true);
    e.ndi_set_silent("STUDIO (Screen)", true);
    e.tick(2.0 * TICK);
    let warned: Vec<_> = e.drain_warnings().into_iter().map(|w| w.message).collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].contains("STUDIO (Screen)"), "{warned:?}");
    assert_eq!(
        e.zone_status(z),
        vec!["NDI source silent: STUDIO (Screen)".to_string()]
    );
    let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(
        near(c.b, 1.0) && near(c.r, 0.0),
        "silent shows below: {c:?}"
    );
    e.ndi_set_silent("STUDIO (Screen)", false);
    e.zone_video_frame(z, 1, f).unwrap();
    e.tick(3.0 * TICK);
    assert!(e.zone_status(z).is_empty());
    let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(near(c.r, 1.0), "it sends again: {c:?}");
}

#[test]
fn zon_14_the_sources_found_are_live_state() {
    let mut e = church();
    assert_eq!(e.ndi(), (false, &[][..]));
    e.ndi_set(true, vec!["A (1)".into(), "B (2)".into()]);
    let (available, sources) = e.ndi();
    assert!(available);
    assert_eq!(sources, &["A (1)".to_string(), "B (2)".to_string()][..]);
    let (back, _) = Engine::from_show(&e.to_show(cmdmx_core::show::Meta {
        name: "N".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }));
    assert_eq!(back.ndi(), (false, &[][..]), "not saved");
}
