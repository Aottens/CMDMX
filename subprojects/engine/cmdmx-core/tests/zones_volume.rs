//! Zones in 3D, volumes (P2-16, IDEA-65, ZDB-02): `specs/modules/zones.md` ZON-23, 24 and the
//! volume keys of ZON-25 / SHW-45.
//!
//! API under test (`cmdmx_core::zone`):
//! - `Plane::Volume` (serde `"Volume"`).
//! - `Box3 { x, y, z, w, d, h, rot }`: the centre in metres, the size along x (`w`), y (`d`) and
//!   z (`h`), each at least 0.1, `rot` 0..=360 degrees about z clockwise seen from above (as a
//!   rect's `rot`); every value finite. `rot` defaults to 0.
//! - `Zone { volume: Option<Box3>, slice: Slice, .. }`: serde keys `box` (absent when `None`) and
//!   `slice` (absent when `Front`).
//! - `Slice::{Top, Front (default), Side}`.
//! - `ZoneSet::Box(Box3)` (`{"box": {...}}`) and `ZoneSet::Slice(Slice)` (`{"slice": "Top"}`).
//!   A zone on `Volume` without a box is refused (by `zone_set`, at load), and nothing changes.
//! - `Member { item, u, v, w: Option<f32> }`: `w` is `Some` for a volume's members, `None` on a
//!   plane.
//! - `Content::Generator3 { source: Source3, map: Map3, colours, crossfade }` (serde kind
//!   `"Generator3"`), `Source3::{Plane3, Sphere, Noise3}`, `Map3 { pan, tilt, centre: [f32; 3],
//!   zoom, repeat }` (serde default: 0, 0, [0.5; 3], 1, 1). pan and tilt -360..=360, centre each
//!   0..=1, zoom 0.1..=10, repeat 1..=16, 2..=8 colours, crossfade 0..=1.
//!
//! The build's reading where the spec leaves the formula open (DECISIONS 2026-12-10, ZDB-02):
//! - A volume point: d = place − box centre; (dx, dy) turned by −`rot` as ZON-03 turns them;
//!   u = ½ + dx'/w (left to right), v = ½ + dy'/d (front to back), w = ½ + dz/h (bottom to top).
//!   A member lies in the volume when u, v and w are each in 0..=1; the depth range plays no part.
//! - A slice reads the point as a 2D canvas point and a third axis: `Top` (u, v) through w,
//!   `Front` (u, w) through v, `Side` (v, w) through u, as the planes of ZON-21 stand.
//! - A layer's offset, scale and rotation, and its mask, act in the slice; the third axis is
//!   left as it is.
//! - On a flat zone (any plane but `Volume`) a 3D content reads the canvas (u, v) as its slice
//!   at the middle of the third axis.
//! - `Plane3`: dir = (cos tilt · cos pan, −cos tilt · sin pan, sin tilt) in (u, v, w), so tilt 0,
//!   pan a is `Linear` at angle a, and tilt 90 rises from the bottom to the top; with
//!   d = point − centre the band is ½ + 0.9999 · d·dir / zoom, and the colour is
//!   `colour_mix(colours, band · repeat − clock, crossfade)` as `Linear`'s.
//! - `Sphere`: the ring is 0.9999 · 2|d| / zoom, as `Radial`'s, from `centre` (u, v, w).
//! - `Noise3`: value noise at (u, v, w) · 4 / zoom, evolving with the clock (one new field per
//!   cycle, eased between), seeded as `Noise` by zone and layer.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{Map, MapSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::zone::{
    Blend, Box3, Content, Depth, LayerSet, Map3, Mask, MaskShape, Plane, Rect, Slice, Source3,
    ZoneSet,
};
use cmdmx_core::CoreError;
use common::{church, dmx};
use serde_json::json;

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
const BLUE: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 1.0,
};
const BLACK: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 0.0,
};

/// The church rig plus RGB pars 251–260 at 41, 45, … (Dimmer, then R, G, B), nothing placed.
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (n, id) in (251..=260).enumerate() {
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
    }
    e
}

fn place(e: &mut Engine, id: FixtureId, (x, y, z): (f32, f32, f32)) {
    let edit = PlaceEdit {
        x: Some(x),
        y: Some(y),
        z: Some(z),
        ..Default::default()
    };
    e.patch_place(&[id], &edit).unwrap();
}

/// R, G, B of RGB par `id` after the last tick.
fn rgb(e: &Engine, id: FixtureId) -> (u8, u8, u8) {
    let a = 41 + 4 * u16::try_from(id - 251).unwrap();
    (dmx(e, a + 1), dmx(e, a + 2), dmx(e, a + 3))
}

fn is_red(c: (u8, u8, u8)) -> bool {
    c.0 > 250 && c.2 < 5
}

fn is_blue(c: (u8, u8, u8)) -> bool {
    c.2 > 250 && c.0 < 5
}

/// The box of the tests: centre (2, 2, 3), 4 m wide, 4 m deep, 6 m high, so it spans x 0..4,
/// y 0..4, z 0..6.
fn bx() -> Box3 {
    Box3 {
        x: 2.0,
        y: 2.0,
        z: 3.0,
        w: 4.0,
        d: 4.0,
        h: 6.0,
        rot: 0.0,
    }
}

/// A volume zone over `b` at Intensity 100 % on `slice`.
fn volume(e: &mut Engine, b: Box3, slice: Slice) -> u32 {
    let rect = Rect {
        x: b.x,
        y: b.y,
        z: 0.0,
        w: b.w,
        h: b.d,
        rot: 0.0,
    };
    let z = e.zone_create("Volume", rect).unwrap();
    e.zone_set(
        z,
        &[
            ZoneSet::Box(b),
            ZoneSet::Plane(Plane::Volume),
            ZoneSet::Slice(slice),
            ZoneSet::Intensity(1.0),
        ],
    )
    .unwrap();
    z
}

/// Red on the low half of the slice's u, blue on the high half (FX-84 `Linear`, angle 0).
fn split() -> Content {
    Content::Generator {
        source: MapSource::Linear,
        map: Map::default(),
        colours: vec![RED, BLUE],
        crossfade: 0.0,
    }
}

fn gen3(source: Source3, map: Map3, colours: Vec<TargetColour>) -> Content {
    Content::Generator3 {
        source,
        map,
        colours,
        crossfade: 0.0,
    }
}

/// Red below the middle, blue above (`Plane3`, tilt 90).
fn rising() -> Content {
    gen3(
        Source3::Plane3,
        Map3 {
            tilt: 90.0,
            ..Map3::default()
        },
        vec![RED, BLUE],
    )
}

fn tick_to(e: &mut Engine, to: f64) {
    let mut t = 0.0;
    while t <= to + 1e-9 {
        e.tick(t);
        t += TICK;
    }
}

/// (fixture, u, v, w) of each member, in member order.
fn members(e: &Engine, z: u32) -> Vec<(FixtureId, f32, f32, Option<f32>)> {
    (e.zone_members(z).unwrap().iter())
        .map(|m| (m.item.fixture, m.u, m.v, m.w))
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn meta() -> Meta {
    Meta {
        name: "Volumes".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

// ---- ZON-23 the volume and its points -----------------------------------------------------------

#[test]
fn zon_23_a_volume_gives_each_member_a_point_u_v_w() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 3.0)); // the centre
    place(&mut e, 252, (0.0, 0.0, 0.0)); // left, front, floor
    place(&mut e, 253, (4.0, 4.0, 6.0)); // right, back, top
    place(&mut e, 254, (1.0, 3.0, 4.5));
    place(&mut e, 255, (2.0, 2.0, 6.5)); // above the box
    place(&mut e, 256, (4.5, 2.0, 3.0)); // right of the box
    let z = volume(&mut e, bx(), Slice::Front);
    let m = members(&e, z);
    let ids: Vec<FixtureId> = m.iter().map(|m| m.0).collect();
    assert_eq!(ids, vec![251, 252, 253, 254]);
    let want = [
        (0.5, 0.5, 0.5),
        (0.0, 0.0, 0.0),
        (1.0, 1.0, 1.0),
        (0.25, 0.75, 0.75),
    ];
    for (got, want) in m.iter().zip(want) {
        assert!(
            near(got.1, want.0) && near(got.2, want.1) && near(got.3.unwrap(), want.2),
            "{got:?} != {want:?}"
        );
    }
}

#[test]
fn zon_23_a_flat_zone_s_members_have_no_w() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 3.0));
    let z = e
        .zone_create(
            "Flat",
            Rect {
                x: 2.0,
                y: 2.0,
                z: 0.0,
                w: 4.0,
                h: 4.0,
                rot: 0.0,
            },
        )
        .unwrap();
    assert_eq!(members(&e, z), vec![(251, 0.5, 0.5, None)]);
}

#[test]
fn zon_23_rot_turns_the_box_about_z_as_a_rect_s_rot() {
    let mut e = rig();
    let places = [(2.5, 1.0, 1.0), (1.0, 2.5, 2.0), (3.0, 3.0, 5.0)];
    for (n, p) in places.iter().enumerate() {
        place(&mut e, 251 + FixtureId::try_from(n).unwrap(), *p);
    }
    let b = Box3 { rot: 30.0, ..bx() };
    let flat = e
        .zone_create(
            "Flat",
            Rect {
                x: 2.0,
                y: 2.0,
                z: 0.0,
                w: 4.0,
                h: 4.0,
                rot: 30.0,
            },
        )
        .unwrap();
    let flat_m = members(&e, flat);
    e.zone_delete(flat).unwrap();
    let z = volume(&mut e, b, Slice::Front);
    let m = members(&e, z);
    assert_eq!(m.len(), 3);
    for ((got, want), p) in m.iter().zip(&flat_m).zip(places) {
        assert!(
            near(got.1, want.1) && near(got.2, want.2),
            "{got:?} != {want:?}"
        );
        assert!(near(got.3.unwrap(), p.2 / 6.0), "{got:?}");
    }
}

#[test]
fn zon_23_a_volume_needs_a_sound_box_and_a_bad_one_changes_nothing() {
    let mut e = rig();
    let z = e
        .zone_create(
            "Z",
            Rect {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 2.0,
                h: 2.0,
                rot: 0.0,
            },
        )
        .unwrap();
    let before = e.zones().to_vec();
    // Volume without a box.
    assert!(matches!(
        e.zone_set(z, &[ZoneSet::Plane(Plane::Volume)]),
        Err(CoreError::InvalidOption(_))
    ));
    assert_eq!(e.zones(), &before[..]);
    for b in [
        Box3 { w: 0.05, ..bx() },
        Box3 { d: 0.0, ..bx() },
        Box3 { h: -1.0, ..bx() },
        Box3 {
            x: f32::NAN,
            ..bx()
        },
        Box3 {
            z: f32::INFINITY,
            ..bx()
        },
        Box3 { rot: 361.0, ..bx() },
    ] {
        assert!(
            matches!(
                e.zone_set(z, &[ZoneSet::Box(b), ZoneSet::Plane(Plane::Volume)]),
                Err(CoreError::InvalidOption(_))
            ),
            "{b:?}"
        );
        assert_eq!(e.zones(), &before[..], "{b:?}");
    }
    // A box alone on a flat zone is kept for later and changes nothing of its members.
    e.zone_set(z, &[ZoneSet::Box(bx())]).unwrap();
    assert_eq!(e.zones()[0].volume, Some(bx()));
    assert_eq!(e.zones()[0].plane, Plane::Top);
}

#[test]
fn zon_23_the_depth_range_plays_no_part_in_a_volume() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 0.5));
    place(&mut e, 252, (2.0, 2.0, 5.5));
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_set(
        z,
        &[ZoneSet::Depth(Depth {
            near: Some(100.0),
            far: None,
        })],
    )
    .unwrap();
    assert_eq!(e.zone_members(z).unwrap().len(), 2);
}

// ---- ZON-23 2D contents on a slice --------------------------------------------------------------

#[test]
fn zon_23_a_2d_content_on_the_front_slice_runs_front_to_back() {
    let mut e = rig();
    place(&mut e, 251, (1.0, 0.5, 2.0)); // left, front
    place(&mut e, 252, (1.0, 3.5, 2.0)); // left, back
    place(&mut e, 253, (3.0, 0.5, 2.0)); // right, front
    place(&mut e, 254, (3.0, 3.5, 2.0)); // right, back
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_layer_add(z, split(), None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(
        is_red(rgb(&e, 251)) && is_red(rgb(&e, 252)),
        "{:?}",
        rgb(&e, 252)
    );
    assert!(
        is_blue(rgb(&e, 253)) && is_blue(rgb(&e, 254)),
        "{:?}",
        rgb(&e, 254)
    );
}

#[test]
fn zon_23_the_front_slice_stands_upright() {
    // `Linear` at angle 270 runs along the slice's v: on Front that is the height.
    let mut e = rig();
    place(&mut e, 251, (2.0, 1.0, 1.0)); // low
    place(&mut e, 252, (2.0, 3.0, 5.0)); // high
    let z = volume(&mut e, bx(), Slice::Front);
    let up = Content::Generator {
        source: MapSource::Linear,
        map: Map {
            angle: 270.0,
            ..Map::default()
        },
        colours: vec![RED, BLUE],
        crossfade: 0.0,
    };
    e.zone_layer_add(z, up, None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)), "{:?}", rgb(&e, 251));
    assert!(is_blue(rgb(&e, 252)), "{:?}", rgb(&e, 252));
}

#[test]
fn zon_23_the_top_slice_runs_bottom_to_top_and_the_side_slice_left_to_right() {
    let mut e = rig();
    place(&mut e, 251, (1.0, 1.0, 0.5)); // left, floor
    place(&mut e, 252, (1.0, 1.0, 5.5)); // left, truss
    place(&mut e, 253, (3.0, 1.0, 3.0)); // right
    let z = volume(&mut e, bx(), Slice::Top);
    e.zone_layer_add(z, split(), None).unwrap();
    tick_to(&mut e, 0.0);
    // On Top, Linear 0 runs along x and is the same at every height.
    assert!(is_red(rgb(&e, 251)) && is_red(rgb(&e, 252)));
    assert!(is_blue(rgb(&e, 253)));

    let mut e = rig();
    place(&mut e, 251, (0.5, 1.0, 3.0)); // front, left
    place(&mut e, 252, (3.5, 1.0, 3.0)); // front, right
    place(&mut e, 253, (2.0, 3.0, 3.0)); // back
    let z = volume(&mut e, bx(), Slice::Side);
    e.zone_layer_add(z, split(), None).unwrap();
    tick_to(&mut e, 0.0);
    // On Side, Linear 0 runs along y (front to back) and is the same across x.
    assert!(is_red(rgb(&e, 251)) && is_red(rgb(&e, 252)));
    assert!(is_blue(rgb(&e, 253)));
}

#[test]
fn zon_23_a_mask_acts_in_the_slice() {
    // A hard ellipse on the Front slice: the centre column (u, w) = (½, ½) is lit at any depth,
    // a corner of the slice is not.
    let mut e = rig();
    place(&mut e, 251, (2.0, 0.2, 3.0));
    place(&mut e, 252, (2.0, 3.8, 3.0));
    place(&mut e, 253, (0.1, 2.0, 0.1));
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_layer_add(
        z,
        Content::Solid {
            colour: RED,
            palette: None,
        },
        None,
    )
    .unwrap();
    e.zone_layer_set(
        z,
        0,
        LayerSet::Mask(Mask::Shape {
            shape: MaskShape::Ellipse,
            softness: 0.0,
            invert: false,
        }),
    )
    .unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)) && is_red(rgb(&e, 252)));
    // Masked out, the zone gives nothing and the par keeps its own (white) colour (ZON-10).
    assert_eq!(rgb(&e, 253), (255, 255, 255));
}

// ---- ZON-23 the 3D contents ---------------------------------------------------------------------

#[test]
fn zon_23_plane3_tilted_up_is_a_wash_rising_from_the_floor_to_the_truss() {
    let mut e = rig();
    place(&mut e, 251, (0.5, 0.5, 1.0)); // floor, left front
    place(&mut e, 252, (3.5, 3.5, 1.0)); // floor, right back
    place(&mut e, 253, (0.5, 3.5, 5.0)); // truss
    place(&mut e, 254, (3.5, 0.5, 5.0)); // truss
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_layer_add(z, rising(), None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)) && is_red(rgb(&e, 252)));
    assert!(is_blue(rgb(&e, 253)) && is_blue(rgb(&e, 254)));
}

#[test]
fn zon_23_plane3_flat_is_linear_at_pan() {
    // tilt 0, pan a draws as Linear at angle a on the Top slice, at any height.
    let mut e = rig();
    let places = [
        (0.5, 0.5, 0.5),
        (3.5, 0.5, 5.5),
        (0.5, 3.5, 3.0),
        (3.5, 3.5, 1.0),
        (1.5, 2.2, 4.0),
    ];
    for (n, p) in places.iter().enumerate() {
        place(&mut e, 251 + FixtureId::try_from(n).unwrap(), *p);
    }
    let z = volume(&mut e, bx(), Slice::Top);
    for pan in [0.0_f32, 90.0, 120.0, 300.0] {
        let three = gen3(
            Source3::Plane3,
            Map3 {
                pan,
                ..Map3::default()
            },
            vec![RED, BLUE],
        );
        let two = Content::Generator {
            source: MapSource::Linear,
            map: Map {
                angle: pan,
                ..Map::default()
            },
            colours: vec![RED, BLUE],
            crossfade: 0.0,
        };
        e.zone_layer_add(z, three, None).unwrap();
        tick_to(&mut e, 0.0);
        let a: Vec<_> = (251..=255).map(|id| rgb(&e, id)).collect();
        e.zone_layer_remove(z, 0).unwrap();
        e.zone_layer_add(z, two, None).unwrap();
        tick_to(&mut e, 0.0);
        let b: Vec<_> = (251..=255).map(|id| rgb(&e, id)).collect();
        e.zone_layer_remove(z, 0).unwrap();
        assert_eq!(a, b, "pan {pan}");
    }
}

#[test]
fn zon_23_plane3_slides_one_repeat_per_cycle() {
    // At 60 bpm a cycle is a second: after half of one the two halves have swapped.
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.0));
    place(&mut e, 252, (2.0, 2.0, 5.0));
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_set(z, &[ZoneSet::Bpm(60.0)]).unwrap();
    e.zone_layer_add(z, rising(), None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)) && is_blue(rgb(&e, 252)));
    tick_to(&mut e, 0.5);
    assert!(is_blue(rgb(&e, 251)), "{:?}", rgb(&e, 251));
    assert!(is_red(rgb(&e, 252)), "{:?}", rgb(&e, 252));
}

#[test]
fn zon_23_sphere_draws_shells_out_from_its_centre() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 3.0)); // the centre
    place(&mut e, 252, (2.0, 2.0, 2.4)); // 0.1 of the height below it
    place(&mut e, 253, (2.4, 2.0, 3.0)); // 0.1 of the width beside it
    place(&mut e, 254, (2.0, 2.0, 0.3)); // 0.45 below it
    place(&mut e, 255, (2.0, 0.2, 3.0)); // 0.45 in front of it
    let z = volume(&mut e, bx(), Slice::Front);
    let sphere = gen3(Source3::Sphere, Map3::default(), vec![RED, BLUE]);
    e.zone_layer_add(z, sphere, None).unwrap();
    tick_to(&mut e, 0.0);
    for id in [251, 252, 253] {
        assert!(is_red(rgb(&e, id)), "{id}: {:?}", rgb(&e, id));
    }
    for id in [254, 255] {
        assert!(is_blue(rgb(&e, id)), "{id}: {:?}", rgb(&e, id));
    }
}

#[test]
fn zon_23_sphere_takes_its_centre_in_u_v_w() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 0.3)); // near the floor centre
    place(&mut e, 252, (2.0, 2.0, 5.7)); // near the top
    let z = volume(&mut e, bx(), Slice::Front);
    let sphere = gen3(
        Source3::Sphere,
        Map3 {
            centre: [0.5, 0.5, 0.0],
            ..Map3::default()
        },
        vec![RED, BLUE],
    );
    e.zone_layer_add(z, sphere, None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)));
    assert!(is_blue(rgb(&e, 252)));
}

/// Pars 251–260 in a column, a cross and a row through the box, a volume with one `Noise3` layer
/// (black to white), ticked to `t`; the red of each.
fn noise_rig(t: f64) -> Vec<u8> {
    let mut e = rig();
    for n in 0..10u8 {
        let f = f32::from(n) / 10.0;
        place(
            &mut e,
            251 + FixtureId::from(n),
            (0.2 + 3.6 * f, 0.2 + 3.6 * (1.0 - f), 0.3 + 5.4 * f),
        );
    }
    let z = volume(&mut e, bx(), Slice::Front);
    let noise = gen3(
        Source3::Noise3,
        Map3::default(),
        vec![BLACK, TargetColour::WHITE],
    );
    e.zone_layer_add(z, noise, None).unwrap();
    tick_to(&mut e, t);
    (251..=260).map(|id| rgb(&e, id).0).collect()
}

#[test]
fn zon_23_noise3_varies_through_the_volume_and_is_deterministic() {
    let a = noise_rig(0.75);
    assert_eq!(
        a,
        noise_rig(0.75),
        "the same inputs give the same composite"
    );
    let distinct: std::collections::BTreeSet<u8> = a.iter().copied().collect();
    assert!(distinct.len() >= 4, "{a:?}");
    assert_ne!(a, noise_rig(2.5), "the field moves with the clock");
}

#[test]
fn zon_23_noise3_varies_along_the_height_alone() {
    // Two points that differ only in height get different values somewhere along the column:
    // the noise lives in 3D, not on the slice.
    let mut e = rig();
    for n in 0..10u8 {
        place(
            &mut e,
            251 + FixtureId::from(n),
            (2.0, 2.0, 0.3 + 0.6 * f32::from(n)),
        );
    }
    let z = volume(&mut e, bx(), Slice::Top);
    let noise = gen3(
        Source3::Noise3,
        Map3::default(),
        vec![BLACK, TargetColour::WHITE],
    );
    e.zone_layer_add(z, noise, None).unwrap();
    tick_to(&mut e, 0.0);
    let reds: std::collections::BTreeSet<u8> = (251..=260).map(|id| rgb(&e, id).0).collect();
    assert!(reds.len() >= 3, "{reds:?}");
}

#[test]
fn zon_23_3d_contents_take_layers_blends_and_opacity() {
    // A solid red below, a rising Plane3 (black below, blue above) over it with Add at half:
    // the floor stays red, the truss is red plus half blue.
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.0));
    place(&mut e, 252, (2.0, 2.0, 5.0));
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_layer_add(
        z,
        Content::Solid {
            colour: RED,
            palette: None,
        },
        None,
    )
    .unwrap();
    let up = gen3(
        Source3::Plane3,
        Map3 {
            tilt: 90.0,
            ..Map3::default()
        },
        vec![BLACK, BLUE],
    );
    e.zone_layer_add(z, up, None).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Blend(Blend::Add)).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Opacity(0.5)).unwrap();
    tick_to(&mut e, 0.0);
    assert_eq!(rgb(&e, 251), (255, 0, 0));
    let top = rgb(&e, 252);
    assert!(top.0 > 250 && top.2.abs_diff(128) <= 2, "{top:?}");
}

#[test]
fn zon_23_a_3d_content_on_a_flat_zone_reads_its_slice_at_mid_depth() {
    // A Front zone (u across, v up) with a rising Plane3 on the default Front slice: v is the
    // height, so the bottom is red and the top blue.
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.0));
    place(&mut e, 252, (2.0, 2.0, 5.0));
    let z = e
        .zone_create(
            "Wall",
            Rect {
                x: 2.0,
                y: 2.0,
                z: 3.0,
                w: 4.0,
                h: 6.0,
                rot: 0.0,
            },
        )
        .unwrap();
    e.zone_set(z, &[ZoneSet::Plane(Plane::Front), ZoneSet::Intensity(1.0)])
        .unwrap();
    e.zone_layer_add(z, rising(), None).unwrap();
    tick_to(&mut e, 0.0);
    assert!(is_red(rgb(&e, 251)), "{:?}", rgb(&e, 251));
    assert!(is_blue(rgb(&e, 252)), "{:?}", rgb(&e, 252));
}

#[test]
fn zon_23_3d_contents_are_refused_out_of_range() {
    let mut e = rig();
    let z = volume(&mut e, bx(), Slice::Front);
    let ok = |map: Map3, colours: Vec<TargetColour>, crossfade: f32| Content::Generator3 {
        source: Source3::Sphere,
        map,
        colours,
        crossfade,
    };
    let two = || vec![RED, BLUE];
    for bad in [
        ok(
            Map3 {
                pan: 361.0,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                tilt: -361.0,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                tilt: f32::NAN,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                centre: [0.5, 1.2, 0.5],
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                zoom: 0.05,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                repeat: 0,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(
            Map3 {
                repeat: 17,
                ..Map3::default()
            },
            two(),
            0.0,
        ),
        ok(Map3::default(), vec![RED], 0.0),
        ok(Map3::default(), vec![RED; 9], 0.0),
        ok(Map3::default(), two(), 1.5),
    ] {
        assert!(
            matches!(
                e.zone_layer_add(z, bad.clone(), None),
                Err(CoreError::InvalidOption(_))
            ),
            "{bad:?}"
        );
    }
    assert!(e.zones()[0].layers.is_empty());
}

// ---- ZON-24 the tick -----------------------------------------------------------------------------

#[test]
fn zon_24_a_change_of_height_moves_a_volume_member_from_the_next_tick() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.5));
    let z = volume(&mut e, bx(), Slice::Front);
    assert!(near(members(&e, z)[0].3.unwrap(), 0.25));
    place(&mut e, 251, (2.0, 2.0, 4.5));
    e.tick(0.0);
    assert!(near(members(&e, z)[0].3.unwrap(), 0.75));
    place(&mut e, 251, (2.0, 2.0, 7.0));
    e.tick(TICK);
    assert!(members(&e, z).is_empty());
}

#[test]
fn zon_24_a_change_of_box_recomputes_at_once() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.5));
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_set(
        z,
        &[ZoneSet::Box(Box3 {
            z: 1.5,
            h: 3.0,
            ..bx()
        })],
    )
    .unwrap();
    assert!(near(members(&e, z)[0].3.unwrap(), 0.5));
    e.zone_set(z, &[ZoneSet::Plane(Plane::Top)]).unwrap();
    assert_eq!(members(&e, z)[0].3, None);
}

#[test]
#[ignore = "benchmark: cargo test --release -- --ignored zon_24"]
fn zon_24_eight_noise3_layers_over_2000_points_stay_within_a_tick() {
    let mut e = church();
    let mut id = 10_000;
    for universe in 2..=5u16 {
        for address in 1..=500u16 {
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
                profile: "dimmer".into(),
                mode: None,
                universe,
                address,
            })
            .unwrap();
            let a = f32::from(address);
            place(
                &mut e,
                id,
                (a * 0.008, f32::from(universe) * 0.7, (a * 0.37) % 6.0),
            );
            id += 1;
        }
    }
    let b = Box3 {
        x: 2.0,
        y: 2.5,
        z: 3.0,
        w: 4.2,
        d: 4.0,
        h: 6.2,
        rot: 0.0,
    };
    let z = volume(&mut e, b, Slice::Front);
    for n in 0..8 {
        let noise = gen3(
            Source3::Noise3,
            Map3 {
                zoom: 0.5 + n as f32 * 0.25,
                ..Map3::default()
            },
            vec![RED, BLUE, TargetColour::WHITE],
        );
        e.zone_layer_add(z, noise, None).unwrap();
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
    println!("8 Noise3 layers over 2000 points: {per_tick:?} a tick");
    assert!(
        per_tick < std::time::Duration::from_millis(25),
        "{per_tick:?} a tick is over the 40 Hz budget"
    );
}

// ---- ZON-25 / SHW-45 the volume keys in the show ------------------------------------------------

#[test]
fn zon_23_a_volume_saves_and_loads_with_its_box_slice_and_contents() {
    let mut e = rig();
    place(&mut e, 251, (2.0, 2.0, 1.0));
    let z = volume(&mut e, Box3 { rot: 15.0, ..bx() }, Slice::Side);
    e.zone_layer_add(z, rising(), None).unwrap();
    let text = e.to_show(meta()).to_json();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let zone = &v["zones"][0];
    assert_eq!(zone["plane"], json!("Volume"));
    assert_eq!(
        zone["box"],
        json!({"x": 2.0, "y": 2.0, "z": 3.0, "w": 4.0, "d": 4.0, "h": 6.0, "rot": 15.0})
    );
    assert_eq!(zone["slice"], json!("Side"));
    assert_eq!(
        zone["layers"][0]["contents"][0]["kind"],
        json!("Generator3")
    );
    assert_eq!(zone["layers"][0]["contents"][0]["source"], json!("Plane3"));
    let (show, _) = Show::from_json(&text).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.zones(), e.zones());
    assert_eq!(loaded.zone_members(z).unwrap(), e.zone_members(z).unwrap());
}

#[test]
fn zon_23_a_flat_zone_writes_no_box_and_no_slice() {
    let mut e = rig();
    e.zone_create(
        "Flat",
        Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 2.0,
            rot: 0.0,
        },
    )
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let zone = v["zones"][0].as_object().unwrap();
    assert!(
        !zone.contains_key("box") && !zone.contains_key("slice"),
        "{zone:?}"
    );
}

#[test]
fn zon_23_a_volume_without_a_box_is_left_out_at_load_with_a_warning() {
    let mut e = rig();
    let z = volume(&mut e, bx(), Slice::Front);
    e.zone_create(
        "Second",
        Rect {
            x: 9.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
            h: 1.0,
            rot: 0.0,
        },
    )
    .unwrap();
    let _ = z;
    let mut json: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    json["zones"][0].as_object_mut().unwrap().remove("box");
    let (show, lines) = Show::from_json(&json.to_string()).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert_eq!(loaded.zones().len(), 1);
    assert_eq!(loaded.zones()[0].name, "Second");
    let all: Vec<String> = lines.into_iter().chain(warnings).collect();
    assert!(all.iter().any(|l| l.contains("Volume")), "{all:?}");
}

#[test]
fn zon_23_the_wire_names_of_volumes() {
    assert_eq!(
        serde_json::to_value(Plane::Volume).unwrap(),
        json!("Volume")
    );
    assert_eq!(serde_json::to_value(Slice::Top).unwrap(), json!("Top"));
    assert_eq!(Slice::default(), Slice::Front);
    assert_eq!(
        serde_json::from_value::<ZoneSet>(json!({"slice": "Side"})).unwrap(),
        ZoneSet::Slice(Slice::Side)
    );
    assert_eq!(
        serde_json::from_value::<ZoneSet>(
            json!({"box": {"x": 2, "y": 2, "z": 3, "w": 4, "d": 4, "h": 6}})
        )
        .unwrap(),
        ZoneSet::Box(bx())
    );
    assert_eq!(
        serde_json::from_value::<Content>(json!({
            "kind": "Generator3", "source": "Noise3",
            "colours": [{"r": 1, "g": 0, "b": 0}, {"r": 0, "g": 0, "b": 1}]
        }))
        .unwrap(),
        gen3(Source3::Noise3, Map3::default(), vec![RED, BLUE])
    );
}
