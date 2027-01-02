//! ZON-11 (P2-14): a zone allocates nothing per tick (ENG-13). A counting allocator (per thread,
//! so parallel tests do not mix) compares the steady-state ticks of two engines on RGB pars
//! 251–254 placed in a row: one without a zone, one with a zone over all of them at Intensity
//! 100 % with a solid, a generator, an image generator and a masked layer. Cells stay out: `cells_in_play` builds its set each tick, for maps as for zones (a
//! known ceiling, not this build's).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{Map, MapSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{Fixture, PlaceEdit};
use cmdmx_core::profile::Profile;
use cmdmx_core::zone::{Blend, Content, LayerSet, Mask, MaskShape, Rect, ZoneSet};
use common::church;

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

fn fixture(id: u32, profile: &str, address: u16) -> Fixture {
    Fixture {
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
    }
}

fn engine(zone: bool) -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (n, id) in (251..=254).enumerate() {
        e.patch(fixture(id, "rgb", 41 + 4 * u16::try_from(n).unwrap()))
            .unwrap();
        let edit = PlaceEdit {
            x: Some(n as f32),
            ..Default::default()
        };
        e.patch_place(&[id], &edit).unwrap();
    }
    // The image is in both shows, so only the zone differs.
    let img = e.image_import("RB", 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
    if zone {
        let rect = Rect {
            x: 1.5,
            y: 0.0,
            z: 0.0,
            w: 5.0,
            h: 2.0,
            rot: 10.0,
        };
        let z = e.zone_create("All", rect).unwrap();
        e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
        let red = TargetColour {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        };
        e.zone_layer_add(
            z,
            Content::Solid {
                colour: red,
                palette: None,
            },
            None,
        )
        .unwrap();
        e.zone_layer_add(
            z,
            Content::Generator {
                source: MapSource::Noise,
                map: Map::default(),
                colours: vec![red, TargetColour::WHITE],
                crossfade: 0.5,
            },
            None,
        )
        .unwrap();
        e.zone_layer_set(z, 1, LayerSet::Blend(Blend::Screen))
            .unwrap();
        e.zone_layer_set(z, 1, LayerSet::Mask(Mask::Below { invert: false }))
            .unwrap();
        e.zone_layer_add(
            z,
            Content::Generator {
                source: MapSource::Image,
                map: Map {
                    image: Some(img),
                    ..Map::default()
                },
                colours: vec![red, TargetColour::WHITE],
                crossfade: 0.0,
            },
            None,
        )
        .unwrap();
        e.zone_layer_set(
            z,
            2,
            LayerSet::Mask(Mask::Shape {
                shape: MaskShape::Ellipse,
                softness: 0.3,
                invert: false,
            }),
        )
        .unwrap();
        e.zone_layer_set(z, 2, LayerSet::Rotation(30.0)).unwrap();
        e.zone_layer_set(z, 2, LayerSet::Opacity(0.6)).unwrap();
    }
    e
}

/// Allocations of ticks 41..=80 after 40 to settle.
fn steady(e: &mut Engine) -> u64 {
    for i in 0..40 {
        e.tick(f64::from(i) * 0.025);
    }
    let before = ALLOCS.with(Cell::get);
    for i in 40..80 {
        e.tick(f64::from(i) * 0.025);
    }
    ALLOCS.with(Cell::get) - before
}

#[test]
fn zon_11_a_zone_allocates_nothing_per_tick() {
    let (mut plain, mut zoned) = (engine(false), engine(true));
    let (p, z) = (steady(&mut plain), steady(&mut zoned));
    assert_eq!(z, p, "a zone: {z} allocations in 40 ticks, none: {p}");
}

/// ZON-24 (ZDB-01): a zone standing on a plane with a depth range allocates nothing per tick
/// either; its points are made when it changes, not per tick.
#[test]
fn zon_24_a_front_zone_with_depth_allocates_nothing_per_tick() {
    use cmdmx_core::zone::{Depth, Plane};
    let (mut plain, mut zoned) = (engine(false), engine(true));
    let z = zoned.zones()[0].id;
    let depth = Depth {
        near: Some(-1.0),
        far: Some(1.0),
    };
    zoned
        .zone_set(z, &[ZoneSet::Plane(Plane::Front), ZoneSet::Depth(depth)])
        .unwrap();
    assert_eq!(zoned.zone_members(z).unwrap().len(), 4);
    let (p, f) = (steady(&mut plain), steady(&mut zoned));
    assert_eq!(f, p, "a Front zone: {f} allocations in 40 ticks, none: {p}");
}

/// ZON-24 (ZDB-02): a volume with the three 3D contents allocates nothing per tick either.
#[test]
fn zon_24_a_volume_with_3d_contents_allocates_nothing_per_tick() {
    use cmdmx_core::zone::{Box3, Map3, Plane, Slice, Source3};
    let (mut plain, mut zoned) = (engine(false), engine(true));
    let z = zoned.zones()[0].id;
    let b = Box3 {
        x: 1.5,
        y: 0.0,
        z: 0.0,
        w: 5.0,
        d: 2.0,
        h: 2.0,
        rot: 10.0,
    };
    zoned
        .zone_set(
            z,
            &[
                ZoneSet::Box(b),
                ZoneSet::Plane(Plane::Volume),
                ZoneSet::Slice(Slice::Side),
            ],
        )
        .unwrap();
    for source in [Source3::Plane3, Source3::Sphere, Source3::Noise3] {
        zoned
            .zone_layer_add(
                z,
                Content::Generator3 {
                    source,
                    map: Map3 {
                        tilt: 40.0,
                        ..Map3::default()
                    },
                    colours: vec![TargetColour::WHITE, TargetColour::WHITE],
                    crossfade: 0.5,
                },
                None,
            )
            .unwrap();
    }
    assert_eq!(zoned.zone_members(z).unwrap().len(), 4);
    let (p, v) = (steady(&mut plain), steady(&mut zoned));
    assert_eq!(v, p, "a volume: {v} allocations in 40 ticks, none: {p}");
}

/// ZON-13: a video layer that gets a full-size frame every tick allocates nothing either.
#[test]
fn zon_13_video_frames_allocate_nothing_per_tick() {
    use cmdmx_core::zone::{Frame, Media, VideoMode};
    let add = |e: &mut Engine| {
        e.media_add(Media {
            id: 0,
            name: "Clouds".into(),
            file: "clouds.mov".into(),
            sha256: "ab".repeat(32),
            width: 1920,
            height: 1080,
            duration: 10.0,
            fps: 25.0,
            thumbnail: String::new(),
            ..Media::default()
        })
        .unwrap()
    };
    let (mut plain, mut zoned) = (engine(false), engine(true));
    add(&mut plain);
    let m = add(&mut zoned);
    let z = zoned.zones()[0].id;
    zoned
        .zone_layer_add(
            z,
            Content::Video {
                media: m,
                mode: VideoMode::Bounce,
            },
            None,
        )
        .unwrap();
    let px = vec![200u8; 256 * 144 * 4];
    let run = |e: &mut Engine, feed: bool| {
        let mut n = 0;
        for i in 0..80 {
            if i == 40 {
                n = ALLOCS.with(Cell::get);
            }
            if feed {
                let f = Frame {
                    width: 256,
                    height: 144,
                    rgba: &px,
                };
                e.zone_video_frame(z, 3, f).unwrap();
            }
            for w in e.zone_videos() {
                std::hint::black_box(w);
            }
            e.tick(f64::from(i) * 0.025);
        }
        ALLOCS.with(Cell::get) - n
    };
    let (p, v) = (run(&mut plain, false), run(&mut zoned, true));
    assert_eq!(v, p, "a video zone: {v} allocations in 40 ticks, none: {p}");
}
