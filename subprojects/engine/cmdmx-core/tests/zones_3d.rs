//! Zones in 3D, planes (P2-16, IDEA-65, ZDB-01): `specs/modules/zones.md` ZON-21, 22, 24 for
//! planes, 25 and `showfile.md` SHW-45. Volumes (ZON-23) are ZDB-02.
//!
//! API under test (`cmdmx_core::zone`):
//! - `Rect { x, y, z, w, h, rot }`: the centre in metres (z 0 by default, absent from JSON at 0),
//!   the size in the plane, `rot` degrees turning it within the plane; every value finite.
//! - `Plane::{Top (default), Front, Side, Tilted { pan, tilt }}` (serde: `"Top"`, `"Front"`,
//!   `"Side"`, `{"Tilted": {"pan": 10.0, "tilt": 30.0}}`); pan and tilt finite, each -360..=360.
//! - `Depth { near: Option<f32>, far: Option<f32> }` (`Default`: neither; each absent from JSON
//!   when `None`); finite, and near ≤ far when both are given.
//! - `Zone { plane, depth, .. }`: `plane` absent from JSON when `Top`, `depth` when it has neither.
//! - `ZoneSet::Plane(Plane)`, `ZoneSet::Depth(Depth)` (`{"plane": "Front"}`, `{"depth": {"near": 3.0}}`).
//!
//! The build's reading where the spec leaves the formula open (DECISIONS 2026-12-10):
//! - Each plane has a frame (e_u, e_v, n) through the rect's centre c. With d = place − c:
//!   a = d·e_u, b = d·e_v, distance = d·n; then (a, b) is turned by −`rot` as ZON-03 turns
//!   (dx, dy), and u = ½ + a'/w, v = ½ + b'/h.
//! - Top: e_u = x, e_v = y, n = +z (upwards). Front: e_u = x, e_v = z, n = +y (towards the
//!   back). Side, seen from stage left (high x): e_u = y (front to back), e_v = z, n = −x.
//! - Tilted {pan, tilt}: Top's frame turned by `tilt` about x (a positive tilt lifts the back edge,
//!   e_v = (0, cos t, sin t), n = (0, −sin t, cos t)), then by `pan` about z clockwise seen from
//!   above (the plan's sense, as `rot`). So `Tilted {0, 0}` is `Top`, `Tilted {pan, 0}` is `Top`
//!   with `rot` = pan, and `Tilted {0, 90}` gives Front's (u, v) with the distance measured
//!   towards the audience.
//! - A member lies in the zone when 0 ≤ u, v ≤ 1 and near ≤ distance ≤ far (a missing bound
//!   does not limit). A cell takes its fixture's z.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{FixtureId, PlaceEdit};
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::zone::{Depth, Plane, Rect, ZoneSet};
use cmdmx_core::CoreError;
use common::church;
use serde_json::json;

/// Pars 201–208 of the church rig placed at `places` (x, y, z), in order.
fn rig(places: &[(f32, f32, f32)]) -> Engine {
    let mut e = church();
    for (n, &(x, y, z)) in places.iter().enumerate() {
        let id = 201 + FixtureId::try_from(n).unwrap();
        place(&mut e, id, x, y, z);
    }
    e
}

fn place(e: &mut Engine, id: FixtureId, x: f32, y: f32, z: f32) {
    let edit = PlaceEdit {
        x: Some(x),
        y: Some(y),
        z: Some(z),
        ..Default::default()
    };
    e.patch_place(&[id], &edit).unwrap();
}

fn rect(x: f32, y: f32, z: f32, w: f32, h: f32) -> Rect {
    Rect {
        x,
        y,
        z,
        w,
        h,
        rot: 0.0,
    }
}

/// A zone with `plane` and `depth`, made through `zone_set` as the app does.
fn zone(e: &mut Engine, r: Rect, plane: Plane, depth: Depth) -> u32 {
    let z = e.zone_create("Z", r).unwrap();
    e.zone_set(z, &[ZoneSet::Plane(plane), ZoneSet::Depth(depth)])
        .unwrap();
    z
}

/// (fixture, u, v) of each member, in member order.
fn members(e: &Engine, z: u32) -> Vec<(FixtureId, f32, f32)> {
    (e.zone_members(z).unwrap().iter())
        .map(|m| (m.item.fixture, m.u, m.v))
        .collect()
}

fn ids(e: &Engine, z: u32) -> Vec<FixtureId> {
    members(e, z).into_iter().map(|m| m.0).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn same(a: &[(FixtureId, f32, f32)], b: &[(FixtureId, f32, f32)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| p.0 == q.0 && near(p.1, q.1) && near(p.2, q.2))
}

fn meta() -> Meta {
    Meta {
        name: "Zones 3D".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

const NONE: Depth = Depth {
    near: None,
    far: None,
};

// ---- ZON-21 planes and projection -------------------------------------------------------------

#[test]
fn zon_21_a_top_zone_keeps_zon_03_whatever_the_height() {
    let mut e = rig(&[(-1.0, 0.5, 0.0), (1.0, -0.5, 6.0)]);
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.0, 4.0, 2.0)).unwrap();
    assert_eq!(e.zone(z).unwrap().plane, Plane::Top);
    assert_eq!(e.zone(z).unwrap().depth, NONE);
    let m = members(&e, z);
    assert!(same(&m, &[(201, 0.25, 0.75), (202, 0.75, 0.25)]), "{m:?}");
}

#[test]
fn zon_21_a_front_zone_stands_upright_across_the_stage() {
    // Centre (0, 0, 2), 4 m wide and high: x across, z up, y plays no part without a depth range.
    let mut e = rig(&[(-1.0, 3.0, 3.0), (1.0, -2.0, 1.0), (0.0, 0.0, 5.0)]);
    let z = zone(&mut e, rect(0.0, 0.0, 2.0, 4.0, 4.0), Plane::Front, NONE);
    let m = members(&e, z);
    // 203 at z 5 lies above the rect (v 1.25).
    assert!(same(&m, &[(201, 0.25, 0.75), (202, 0.75, 0.25)]), "{m:?}");
}

#[test]
fn zon_21_a_side_zone_runs_front_to_back_seen_from_stage_left() {
    // Centre (0, 2, 2): y across (front at u 0), z up, x plays no part without a depth range.
    let mut e = rig(&[(7.0, 1.0, 1.0), (-3.0, 3.5, 3.0)]);
    let z = zone(&mut e, rect(0.0, 2.0, 2.0, 4.0, 4.0), Plane::Side, NONE);
    let m = members(&e, z);
    assert!(same(&m, &[(201, 0.25, 0.25), (202, 0.875, 0.75)]), "{m:?}");
}

#[test]
fn zon_21_rot_turns_the_rect_within_its_plane() {
    // Front, rot 90 clockwise as seen from the audience: a place 1 m above the centre lies 1 m
    // left of it on the turned canvas (as ZON-03 turns (dx, dy) by −rot).
    let mut e = rig(&[(0.0, 0.0, 3.0)]);
    let r = Rect {
        rot: 90.0,
        ..rect(0.0, 0.0, 2.0, 4.0, 2.0)
    };
    let z = zone(&mut e, r, Plane::Front, NONE);
    let m = members(&e, z);
    assert!(same(&m, &[(201, 0.25, 0.5)]), "{m:?}");
}

#[test]
fn zon_21_tilted_flat_is_top_and_pan_turns_as_rot() {
    let places = [
        (-1.0, 0.5, 0.0),
        (1.0, -0.5, 2.0),
        (0.3, 1.2, 4.0),
        (0.6, -0.2, 1.0),
    ];
    let mut e = rig(&places);
    let r = rect(0.0, 0.0, 0.0, 4.0, 3.0);
    let top = e.zone_create("Top", r).unwrap();
    let want = members(&e, top);
    e.zone_delete(top).unwrap();
    let flat = zone(
        &mut e,
        r,
        Plane::Tilted {
            pan: 0.0,
            tilt: 0.0,
        },
        NONE,
    );
    let got = members(&e, flat);
    assert!(same(&got, &want), "{got:?} vs {want:?}");
    e.zone_delete(flat).unwrap();

    let turned = Rect { rot: 90.0, ..r };
    let top = e.zone_create("Top", turned).unwrap();
    let want = members(&e, top);
    e.zone_delete(top).unwrap();
    let panned = zone(
        &mut e,
        r,
        Plane::Tilted {
            pan: 90.0,
            tilt: 0.0,
        },
        NONE,
    );
    let got = members(&e, panned);
    assert!(!want.is_empty() && same(&got, &want), "{got:?} vs {want:?}");
}

#[test]
fn zon_21_tilted_upright_projects_as_front() {
    let places = [(-1.0, 3.0, 3.0), (1.0, -2.0, 1.0), (0.5, 0.0, 2.5)];
    let mut e = rig(&places);
    let r = rect(0.0, 0.0, 2.0, 4.0, 4.0);
    let front = zone(&mut e, r, Plane::Front, NONE);
    let want = members(&e, front);
    e.zone_delete(front).unwrap();
    let tilted = zone(
        &mut e,
        r,
        Plane::Tilted {
            pan: 0.0,
            tilt: 90.0,
        },
        NONE,
    );
    let got = members(&e, tilted);
    assert!(want.len() == 3 && same(&got, &want), "{got:?} vs {want:?}");
}

#[test]
fn zon_21_a_tilted_picture_stands_upright() {
    // Tilt 45 lifts the back: a place behind and above the centre is up the picture.
    let mut e = rig(&[(0.0, 1.0, 1.0), (0.0, -1.0, -1.0)]);
    let z = zone(
        &mut e,
        rect(0.0, 0.0, 0.0, 4.0, 4.0),
        Plane::Tilted {
            pan: 0.0,
            tilt: 45.0,
        },
        NONE,
    );
    let b = 2.0_f32.sqrt() / 4.0;
    let m = members(&e, z);
    assert!(
        same(&m, &[(201, 0.5, 0.5 + b), (202, 0.5, 0.5 - b)]),
        "{m:?}"
    );
}

#[test]
fn zon_21_planes_out_of_range_are_refused_and_change_nothing() {
    let mut e = rig(&[(0.0, 0.0, 0.0)]);
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.0, 2.0, 2.0)).unwrap();
    for bad in [
        Plane::Tilted {
            pan: f32::NAN,
            tilt: 0.0,
        },
        Plane::Tilted {
            pan: 0.0,
            tilt: 400.0,
        },
    ] {
        let err = e.zone_set(z, &[ZoneSet::Plane(bad)]).unwrap_err();
        assert!(matches!(err, CoreError::InvalidOption { .. }), "{err:?}");
        assert_eq!(e.zone(z).unwrap().plane, Plane::Top);
    }
    let r = Rect {
        z: f32::INFINITY,
        ..rect(0.0, 0.0, 0.0, 2.0, 2.0)
    };
    assert!(e.zone_set(z, &[ZoneSet::Rect(r)]).is_err());
    assert_eq!(e.zone(z).unwrap().rect.z, 0.0);
}

// ---- ZON-22 depth range -----------------------------------------------------------------------

#[test]
fn zon_22_a_top_zone_with_near_takes_only_the_truss() {
    // 201 on the floor, 202 in the truss at 4 m, both under the rect.
    let mut e = rig(&[(0.0, 0.0, 0.0), (0.5, 0.0, 4.0)]);
    let truss = Depth {
        near: Some(3.0),
        far: None,
    };
    let z = zone(&mut e, rect(0.0, 0.0, 0.0, 4.0, 2.0), Plane::Top, truss);
    assert_eq!(ids(&e, z), vec![202]);
    let floor = Depth {
        near: None,
        far: Some(1.0),
    };
    e.zone_set(z, &[ZoneSet::Depth(floor)]).unwrap();
    assert_eq!(ids(&e, z), vec![201]);
}

#[test]
fn zon_22_a_top_zone_measures_from_its_own_height() {
    let mut e = rig(&[(0.0, 0.0, 1.0), (0.5, 0.0, 4.0)]);
    let d = Depth {
        near: Some(-0.5),
        far: Some(0.5),
    };
    let z = zone(&mut e, rect(0.0, 0.0, 4.0, 4.0, 2.0), Plane::Top, d);
    assert_eq!(ids(&e, z), vec![202]);
}

#[test]
fn zon_22_a_front_zone_measures_towards_the_back() {
    // Rect at y 0; 201 1 m behind it, 202 5 m behind, 203 1 m in front.
    let mut e = rig(&[(0.0, 1.0, 2.0), (0.5, 5.0, 2.0), (-0.5, -1.0, 2.0)]);
    let d = Depth {
        near: Some(0.0),
        far: Some(2.0),
    };
    let z = zone(&mut e, rect(0.0, 0.0, 2.0, 4.0, 4.0), Plane::Front, d);
    assert_eq!(ids(&e, z), vec![201]);
}

#[test]
fn zon_22_the_zone_order_still_decides() {
    // Two Top zones over the same rect: the first takes the truss only, so the floor par is left
    // for the second.
    let mut e = rig(&[(0.0, 0.0, 0.0), (0.5, 0.0, 4.0)]);
    let r = rect(0.0, 0.0, 0.0, 4.0, 2.0);
    let truss = Depth {
        near: Some(3.0),
        far: None,
    };
    let first = zone(&mut e, r, Plane::Top, truss);
    let second = e.zone_create("All", r).unwrap();
    assert_eq!(ids(&e, first), vec![202]);
    assert_eq!(ids(&e, second), vec![201]);
}

#[test]
fn zon_22_a_bad_depth_is_refused_and_changes_nothing() {
    let mut e = rig(&[(0.0, 0.0, 0.0)]);
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.0, 2.0, 2.0)).unwrap();
    for bad in [
        Depth {
            near: Some(3.0),
            far: Some(1.0),
        },
        Depth {
            near: Some(f32::NAN),
            far: None,
        },
    ] {
        let err = e.zone_set(z, &[ZoneSet::Depth(bad)]).unwrap_err();
        assert!(matches!(err, CoreError::InvalidOption { .. }), "{err:?}");
        assert_eq!(e.zone(z).unwrap().depth, NONE);
    }
}

// ---- ZON-24 the tick ----------------------------------------------------------------------------

#[test]
fn zon_24_a_change_of_height_moves_a_member_from_the_next_tick() {
    let mut e = rig(&[(0.0, 0.0, 0.0)]);
    let truss = Depth {
        near: Some(3.0),
        far: None,
    };
    let z = zone(&mut e, rect(0.0, 0.0, 0.0, 4.0, 2.0), Plane::Top, truss);
    e.tick(0.0);
    assert!(ids(&e, z).is_empty());
    place(&mut e, 201, 0.0, 0.0, 4.0);
    e.tick(0.025);
    assert_eq!(ids(&e, z), vec![201]);
}

#[test]
fn zon_24_a_change_of_plane_recomputes_at_once() {
    let mut e = rig(&[(0.0, 5.0, 1.0)]);
    let r = rect(0.0, 0.0, 1.0, 4.0, 4.0);
    let z = e.zone_create("Z", r).unwrap();
    assert!(ids(&e, z).is_empty(), "y 5 lies behind a Top rect 4 m deep");
    e.zone_set(z, &[ZoneSet::Plane(Plane::Front)]).unwrap();
    assert_eq!(ids(&e, z), vec![201]);
}

// ---- ZON-25 / SHW-45 schema 28 ----------------------------------------------------------------

#[test]
fn shw_45_schema_28_saves_and_loads_planes_and_depth() {
    assert_eq!(SCHEMA_VERSION, 31);
    let mut e = rig(&[(0.0, 1.0, 2.0)]);
    let d = Depth {
        near: Some(0.5),
        far: None,
    };
    let z = zone(
        &mut e,
        rect(0.0, 0.0, 2.0, 4.0, 4.0),
        Plane::Tilted {
            pan: 10.0,
            tilt: 30.0,
        },
        d,
    );
    let show = e.to_show(meta());
    assert_eq!(show.schema_version, 31);
    let json = show.to_json();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        v["zones"][0]["plane"],
        json!({"Tilted": {"pan": 10.0, "tilt": 30.0}})
    );
    assert_eq!(v["zones"][0]["depth"], json!({"near": 0.5}));
    assert_eq!(v["zones"][0]["rect"]["z"], json!(2.0));
    let (back, lines) = Show::from_json(&json).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    let (loaded, warnings) = Engine::from_show(&back);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.zones(), e.zones());
    assert_eq!(loaded.zone(z).unwrap().depth, d);
    assert_eq!(back.to_json(), json, "a round trip keeps the bytes");
}

#[test]
fn shw_45_a_flat_zone_writes_no_new_keys() {
    let mut e = rig(&[(0.0, 0.0, 0.0)]);
    e.zone_create("Z", rect(0.0, 0.0, 0.0, 2.0, 2.0)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let zone = v["zones"][0].as_object().unwrap();
    assert!(
        !zone.contains_key("plane") && !zone.contains_key("depth"),
        "{zone:?}"
    );
    assert!(v["zones"][0]["rect"].get("z").is_none(), "{v}");
}

#[test]
fn shw_45_an_older_show_loads_on_top_without_depth_and_plays_as_before() {
    let mut e = rig(&[(-1.0, 0.5, 4.0), (1.0, -0.5, 0.0)]);
    let z = e.zone_create("Z", rect(0.0, 0.0, 0.0, 4.0, 2.0)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(27);
    let (show, lines) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(show.schema_version, 31);
    assert!(lines.iter().any(|l| l.starts_with("27 -> 28")), "{lines:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let zone = loaded.zone(z).unwrap();
    assert_eq!((zone.plane, zone.depth), (Plane::Top, NONE));
    assert_eq!(zone.rect.z, 0.0);
    assert_eq!(members(&loaded, z), members(&e, z));
    assert_eq!(ids(&loaded, z), vec![201, 202]);
}

#[test]
fn shw_45_a_newer_schema_is_refused() {
    let mut v: serde_json::Value =
        serde_json::from_str(&rig(&[]).to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(32);
    assert!(Show::from_json(&v.to_string()).is_err());
}

#[test]
fn zon_25_the_wire_names_of_planes_and_depth() {
    let p: Plane = serde_json::from_value(json!("Side")).unwrap();
    assert_eq!(p, Plane::Side);
    let p: Plane = serde_json::from_value(json!({"Tilted": {"pan": 5, "tilt": 20}})).unwrap();
    assert_eq!(
        p,
        Plane::Tilted {
            pan: 5.0,
            tilt: 20.0
        }
    );
    let set: ZoneSet = serde_json::from_value(json!({"depth": {"far": 1}})).unwrap();
    assert_eq!(
        set,
        ZoneSet::Depth(Depth {
            near: None,
            far: Some(1.0)
        })
    );
    let r: Rect = serde_json::from_value(json!({"x": 1, "y": 2, "w": 3, "h": 4})).unwrap();
    assert_eq!(r.z, 0.0);
}
