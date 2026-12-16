//! What the Plan's Front and Side views and the Composer ask of the core (P2-16, ZDB-03):
//! `specs/modules/zones.md` ZON-26 and ZON-27, *How (ZDB-03)*.
//!
//! API under test:
//! - `Arrangement::Height { first: f32, last: Option<f32> }`: the placed fixtures among the ids, in
//!   the order given, get z `first`, or evenly from `first` to `last`; x, y and rot stay. Unplaced
//!   ones are skipped; none placed is refused with `InvalidPlace`.
//! - `Engine::zone_create_on(name, Option<Rect>, Option<Template>, Plane)`: one call, one undo step;
//!   without a rect the box around every placed, unparked fixture as that plane sees it.
//! - `Engine::zone_from_selection_on(name, Option<Template>, Plane)`: on `Front` the rect is around
//!   the selection's (x, z) with y in their middle, on `Side` around (y, z) with x in their middle,
//!   a quarter metre to each side; on any other plane as `zone_from_selection`.
//! - `zone_set` with `Plane::Volume` on a zone without a box makes one: the rect's own extents on
//!   the plane the zone had, and for the rest the placed, unparked fixtures' extent plus 0.25 m to
//!   each side (2 m around the rect's centre when none is placed). `rot` is kept from `Top`.
//! - `Zone::corners() -> Option<[[f32; 3]; 4]>`: the corners (x, y, z) of a `Tilted` zone's canvas
//!   at (u, v) = (0,0), (1,0), (1,1), (0,1); `None` on every other plane.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{Arrangement, FixtureId, PlaceEdit};
use cmdmx_core::zone::{Plane, Rect, ZoneSet};
use cmdmx_core::CoreError;
use common::{church, select};

/// Pars 201.. of the church rig placed at `places` (x, y, z), in order; the rest is unplaced.
fn rig(places: &[(f32, f32, f32)]) -> Engine {
    let mut e = church();
    for (n, &(x, y, z)) in places.iter().enumerate() {
        let edit = PlaceEdit {
            x: Some(x),
            y: Some(y),
            z: Some(z),
            rot: Some(90.0),
            ..Default::default()
        };
        e.patch_place(&[201 + FixtureId::try_from(n).unwrap()], &edit)
            .unwrap();
    }
    e
}

fn place(e: &Engine, id: FixtureId) -> Option<(f32, f32, f32, f32)> {
    let p = e.fixtures().find(|f| f.id == id).unwrap().place?;
    Some((p.x, p.y, p.z, p.rot))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn assert_rect(r: Rect, (x, y, z, w, h): (f32, f32, f32, f32, f32)) {
    assert!(
        near(r.x, x) && near(r.y, y) && near(r.z, z) && near(r.w, w) && near(r.h, h),
        "{r:?}"
    );
    assert_eq!(r.rot, 0.0);
}

// ---- Arrange › Height -------------------------------------------------------------------------

#[test]
fn zon_26_one_height_for_the_placed_fixtures_only() {
    let mut e = rig(&[(0.0, 1.0, 0.0), (2.0, 3.0, 1.0)]);
    let h = Arrangement::Height {
        first: 4.5,
        last: None,
    };
    e.patch_arrange(&[202, 203, 201], &h).unwrap();
    assert_eq!(place(&e, 201), Some((0.0, 1.0, 4.5, 90.0)));
    assert_eq!(place(&e, 202), Some((2.0, 3.0, 4.5, 90.0)));
    assert_eq!(place(&e, 203), None, "an unplaced fixture stays unplaced");
}

#[test]
fn zon_26_a_line_of_heights_in_the_order_given() {
    let mut e = rig(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (2.0, 0.0, 0.0)]);
    let h = Arrangement::Height {
        first: 4.0,
        last: Some(2.0),
    };
    // 204 is unplaced and takes no step of the line.
    e.patch_arrange(&[203, 204, 202, 201], &h).unwrap();
    let z = |id| place(&e, id).unwrap().2;
    assert_eq!((z(203), z(202), z(201)), (4.0, 3.0, 2.0));
    // One fixture takes the first height.
    e.patch_arrange(&[202], &h).unwrap();
    assert_eq!(place(&e, 202).unwrap().2, 4.0);
}

#[test]
fn zon_26_a_height_is_refused_whole() {
    let mut e = rig(&[(0.0, 0.0, 1.0), (1.0, 0.0, 1.0)]);
    for (first, last) in [(501.0, None), (0.0, Some(501.0)), (f32::NAN, None)] {
        let h = Arrangement::Height { first, last };
        assert!(
            matches!(
                e.patch_arrange(&[201, 202], &h),
                Err(CoreError::InvalidPlace(_))
            ),
            "{first} {last:?}"
        );
        assert_eq!(place(&e, 201).unwrap().2, 1.0);
        assert_eq!(place(&e, 202).unwrap().2, 1.0);
    }
    let h = Arrangement::Height {
        first: 1.0,
        last: None,
    };
    assert!(matches!(
        e.patch_arrange(&[203], &h),
        Err(CoreError::InvalidPlace(_))
    ));
}

// ---- A zone drawn in a view -------------------------------------------------------------------

#[test]
fn zon_26_a_zone_is_made_on_the_plane_of_the_view() {
    let mut e = rig(&[(-1.0, 1.0, 0.5), (1.0, 3.0, 4.5)]);
    let r = Rect {
        x: 0.0,
        y: 0.0,
        z: 2.5,
        w: 4.0,
        h: 5.0,
        rot: 0.0,
    };
    let z = e
        .zone_create_on("Front", Some(r), None, Plane::Front)
        .unwrap();
    assert_eq!(e.zone(z).unwrap().plane, Plane::Front);
    assert_eq!(e.zone(z).unwrap().rect, r);
    assert_eq!(e.zone_members(z).unwrap().len(), 2);
    // Without a rect: around every placed fixture, as the plane sees them.
    let all = e.zone_create_on("All", None, None, Plane::Side).unwrap();
    assert_rect(e.zone(all).unwrap().rect, (0.0, 2.0, 2.5, 2.5, 4.5));
    // A refused plane makes no zone.
    let n = e.zones().len();
    let bad = Plane::Tilted {
        pan: 0.0,
        tilt: 400.0,
    };
    assert!(e.zone_create_on("Bad", Some(r), None, bad).is_err());
    assert_eq!(e.zones().len(), n);
}

#[test]
fn zon_26_a_zone_from_the_selection_stands_in_the_view() {
    let mut e = rig(&[(-1.0, 1.0, 0.5), (1.0, 3.0, 4.5), (9.0, 9.0, 9.0)]);
    select(&mut e, &[201, 202]);
    for (plane, want) in [
        (Plane::Top, (0.0, 2.0, 0.0, 2.5, 2.5)),
        (Plane::Front, (0.0, 2.0, 2.5, 2.5, 4.5)),
        (Plane::Side, (0.0, 2.0, 2.5, 2.5, 4.5)),
    ] {
        let z = e.zone_from_selection_on("Z", None, plane).unwrap();
        assert_rect(e.zone(z).unwrap().rect, want);
        assert_eq!(e.zone(z).unwrap().plane, plane);
        e.zone_delete(z).unwrap();
    }
}

// ---- The Composer's Volume --------------------------------------------------------------------

#[test]
fn zon_27_a_zone_made_a_volume_gets_a_box() {
    let rect = Rect {
        x: 0.0,
        y: 2.0,
        z: 0.0,
        w: 6.0,
        h: 5.0,
        rot: 30.0,
    };
    let boxed = |e: &mut Engine, r: Rect, from: Plane| {
        let z = e.zone_create_on("V", Some(r), None, from).unwrap();
        e.zone_set(z, &[ZoneSet::Plane(Plane::Volume)]).unwrap();
        let b = e.zone(z).unwrap().volume.unwrap();
        (b.x, b.y, b.z, b.w, b.d, b.h, b.rot)
    };
    let mut e = rig(&[(-1.0, 1.0, 0.5), (1.0, 3.0, 4.5)]);
    // From Top: the rect's x, y, size and rot; z from the fixtures' heights.
    assert_eq!(
        boxed(&mut e, rect, Plane::Top),
        (0.0, 2.0, 2.5, 6.0, 5.0, 4.5, 30.0)
    );
    // From Front: the rect's x, z and size; y from the fixtures.
    let front = Rect {
        z: 2.0,
        h: 4.0,
        ..rect
    };
    assert_eq!(
        boxed(&mut e, front, Plane::Front),
        (0.0, 2.0, 2.0, 6.0, 2.5, 4.0, 0.0)
    );
    assert_eq!(
        boxed(&mut e, front, Plane::Side),
        (0.0, 2.0, 2.0, 2.5, 6.0, 4.0, 0.0)
    );
    // With nothing placed: 2 m around the rect's centre.
    let mut e = rig(&[]);
    assert_eq!(
        boxed(&mut e, rect, Plane::Top),
        (0.0, 2.0, 0.0, 6.0, 5.0, 2.0, 30.0)
    );
}

#[test]
fn zon_27_a_box_that_is_there_is_kept() {
    let mut e = rig(&[(0.0, 0.0, 1.0)]);
    let z = e.zone_create_on("V", None, None, Plane::Volume).unwrap();
    let first = e.zone(z).unwrap().volume.unwrap();
    let moved = cmdmx_core::zone::Box3 { x: 7.0, ..first };
    e.zone_set(z, &[ZoneSet::Box(moved)]).unwrap();
    e.zone_set(z, &[ZoneSet::Plane(Plane::Top)]).unwrap();
    e.zone_set(z, &[ZoneSet::Plane(Plane::Volume)]).unwrap();
    assert_eq!(e.zone(z).unwrap().volume, Some(moved));
}

// ---- A tilted canvas on the Plan --------------------------------------------------------------

#[test]
fn zon_26_a_tilted_canvas_has_its_corners_in_space() {
    let mut e = rig(&[]);
    let r = Rect {
        x: 1.0,
        y: 2.0,
        z: 3.0,
        w: 4.0,
        h: 2.0,
        rot: 0.0,
    };
    let z = e.zone_create("T", r).unwrap();
    assert_eq!(e.zone(z).unwrap().corners(), None);
    let mut corners = |pan: f32, tilt: f32, rot: f32| {
        e.zone_set(
            z,
            &[
                ZoneSet::Rect(Rect { rot, ..r }),
                ZoneSet::Plane(Plane::Tilted { pan, tilt }),
            ],
        )
        .unwrap();
        e.zone(z).unwrap().corners().unwrap()
    };
    let same = |a: [[f32; 3]; 4], b: [[f32; 3]; 4]| {
        assert!(
            a.iter()
                .flatten()
                .zip(b.iter().flatten())
                .all(|(a, b)| near(*a, *b)),
            "{a:?} {b:?}"
        );
    };
    // Upright: as Front, the bottom edge first.
    same(
        corners(0.0, 90.0, 0.0),
        [
            [-1.0, 2.0, 2.0],
            [3.0, 2.0, 2.0],
            [3.0, 2.0, 4.0],
            [-1.0, 2.0, 4.0],
        ],
    );
    // Flat, turned a quarter clockwise seen from above: by pan and by rot alike.
    let quarter = [
        [0.0, 4.0, 3.0],
        [0.0, 0.0, 3.0],
        [2.0, 0.0, 3.0],
        [2.0, 4.0, 3.0],
    ];
    same(corners(90.0, 0.0, 0.0), quarter);
    same(corners(0.0, 0.0, 90.0), quarter);
}
