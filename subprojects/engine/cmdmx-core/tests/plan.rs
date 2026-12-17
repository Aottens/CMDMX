//! The rig plan (PLB-01): `specs/modules/plan.md` PLN-01..05, `showfile.md` SHW-33.
//!
//! API under test:
//! - `cmdmx_core::patch::Place { x, y, z, rot }` (f32, metres and degrees) and
//!   `Fixture::place: Option<Place>` (left out of the file when `None`).
//! - `cmdmx_core::patch::PlaceEdit { x, y, z, rot }`, each `Option<f32>` (`Default`).
//! - `cmdmx_core::patch::Arrangement::{Line { spacing: Option<f32> },
//!   Grid { columns: u16, spacing_x: f32, spacing_y: f32 }, Circle { radius: f32 }}`,
//!   `Edge::{Left, Right, Front, Back, MiddleX, MiddleY}`, `Axis::{X, Y}`.
//! - `Engine::patch_place(ids, &PlaceEdit)`, `patch_place_each(&[(FixtureId, PlaceEdit)])`,
//!   `patch_unplace(ids)`, `patch_arrange(ids, &Arrangement)` (in the order given),
//!   `patch_align(ids, Edge)`, `patch_distribute(ids, Axis)`, `set_plan_grid(f32)`;
//!   `Settings::plan_grid` (default 0.5). Refusals are `CoreError::InvalidPlace(String)`.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::patch::{Arrangement, Axis, Edge, FixtureId, PatchAdd, Place, PlaceEdit};
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::CoreError;
use serde_json::{json, Value as Json};

const DIM: &str = r#"{ "manufacturer": "T", "model": "Dim", "source": "channel-list", "modes": [
  { "name": "1ch", "footprint": 1, "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

/// Two cells, each with a White level.
const BAR: &str = r#"{ "manufacturer": "T", "model": "Bar", "source": "channel-list", "modes": [ {
  "name": "2ch", "footprint": 2, "attributes": [],
  "cells": [
    { "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 1 } ] },
    { "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 2 } ] } ] } ] }"#;

fn engine() -> Engine {
    let mut e = Engine::new(Settings::default());
    e.add_profile("dim", Profile::from_json(DIM).unwrap())
        .unwrap();
    e.add_profile("bar", Profile::from_json(BAR).unwrap())
        .unwrap();
    e
}

fn add(e: &mut Engine, profile: &str, count: u32, number: u32, address: u16) -> Vec<FixtureId> {
    e.patch_add(&PatchAdd {
        profile: profile.into(),
        mode: None,
        count,
        universe: 1,
        address: Some(address),
        number: Some(number),
    })
    .unwrap()
}

/// Dimmers numbered 201.. at addresses 1..; returns the ids in number order.
fn rig(count: u32) -> (Engine, Vec<FixtureId>) {
    let mut e = engine();
    let ids = add(&mut e, "dim", count, 201, 1);
    (e, ids)
}

fn place(e: &Engine, id: FixtureId) -> Option<Place> {
    e.fixture(id).unwrap().place
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[track_caller]
fn assert_at(e: &Engine, id: FixtureId, x: f32, y: f32, z: f32, rot: f32) {
    let p = place(e, id).unwrap_or_else(|| panic!("fixture {id} is unplaced"));
    assert!(
        close(p.x, x) && close(p.y, y) && close(p.z, z) && close(p.rot, rot),
        "fixture {id} at {p:?}, expected ({x}, {y}, {z}) rot {rot}"
    );
}

fn xy(x: f32, y: f32) -> PlaceEdit {
    PlaceEdit {
        x: Some(x),
        y: Some(y),
        ..Default::default()
    }
}

fn full(x: f32, y: f32, z: f32, rot: f32) -> PlaceEdit {
    PlaceEdit {
        x: Some(x),
        y: Some(y),
        z: Some(z),
        rot: Some(rot),
        ..Default::default()
    }
}

#[track_caller]
fn assert_refused(r: Result<(), CoreError>, field: &str) {
    match r {
        Err(CoreError::InvalidPlace(msg)) => assert!(msg.contains(field), "{msg} names {field}"),
        other => panic!("expected InvalidPlace naming {field}, got {other:?}"),
    }
}

fn meta() -> Meta {
    Meta {
        name: "Plan".into(),
        created: "2026-12-06T09:00:00Z".into(),
        modified: "2026-12-06T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

// ---- PLN-01 A place per fixture -------------------------------------------------------

#[test]
fn pln_01_a_fixture_patched_new_is_unplaced() {
    let (e, ids) = rig(2);
    assert!(ids.iter().all(|&id| place(&e, id).is_none()));
}

#[test]
fn pln_01_rot_is_taken_modulo_360_and_never_reaches_360() {
    let (mut e, ids) = rig(4);
    for (&id, rot) in ids.iter().zip([360.0, 450.0, -90.0, -0.00001]) {
        e.patch_place(&[id], &full(0.0, 0.0, 0.0, rot)).unwrap();
    }
    assert_at(&e, ids[0], 0.0, 0.0, 0.0, 0.0);
    assert_at(&e, ids[1], 0.0, 0.0, 0.0, 90.0);
    assert_at(&e, ids[2], 0.0, 0.0, 0.0, 270.0);
    let rot = place(&e, ids[3]).unwrap().rot;
    assert!((0.0..360.0).contains(&rot), "rot {rot} lies in 0 … <360");
}

#[test]
fn pln_01_x_y_and_z_lie_in_minus_500_to_500() {
    let (mut e, ids) = rig(1);
    e.patch_place(&ids, &full(-500.0, 500.0, 500.0, 0.0))
        .unwrap();
    assert_at(&e, ids[0], -500.0, 500.0, 500.0, 0.0);
    assert_refused(e.patch_place(&ids, &full(500.5, 0.0, 0.0, 0.0)), "x");
    assert_refused(e.patch_place(&ids, &full(0.0, -501.0, 0.0, 0.0)), "y");
    assert_refused(e.patch_place(&ids, &full(0.0, 0.0, 600.0, 0.0)), "z");
    assert_refused(e.patch_place(&ids, &full(0.0, 0.0, 0.0, f32::NAN)), "rot");
    assert_at(&e, ids[0], -500.0, 500.0, 500.0, 0.0);
}

#[test]
fn pln_01_cells_share_their_fixture_s_place() {
    let mut e = engine();
    let bar = add(&mut e, "bar", 1, 301, 1)[0];
    e.patch_place(&[bar], &full(1.0, 2.0, 3.0, 90.0)).unwrap();
    assert_at(&e, bar, 1.0, 2.0, 3.0, 90.0);
}

#[test]
fn pln_01_a_parked_fixture_keeps_its_place() {
    let (mut e, ids) = rig(1);
    e.patch_place(&ids, &full(1.0, 2.0, 3.0, 45.0)).unwrap();
    e.patch_park(&ids).unwrap();
    assert_at(&e, ids[0], 1.0, 2.0, 3.0, 45.0);
    e.patch_unpark(&ids).unwrap();
    assert_at(&e, ids[0], 1.0, 2.0, 3.0, 45.0);
}

#[test]
fn pln_01_a_copy_gets_no_place() {
    let (mut e, ids) = rig(2);
    e.patch_place(&ids, &xy(1.0, 1.0)).unwrap();
    let copies = e.patch_copy(&ids, Some(901)).unwrap();
    assert_eq!(copies.len(), 2);
    assert!(copies.iter().all(|&id| place(&e, id).is_none()));
    assert_at(&e, ids[0], 1.0, 1.0, 0.0, 0.0);
}

// ---- PLN-02 / SHW-33 Schema 17 --------------------------------------------------------

#[test]
fn shw_33_place_and_plan_grid_are_saved_only_when_set_and_survive_a_reopen() {
    assert_eq!(SCHEMA_VERSION, 34);
    let (mut e, ids) = rig(2);
    let text: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let text = text.to_string();
    assert!(!text.contains("\"place\""), "unplaced is left out: {text}");
    assert!(
        !text.contains("plan_grid"),
        "the default is left out: {text}"
    );

    e.patch_place(&ids[..1], &full(1.5, 2.0, 4.0, 90.0))
        .unwrap();
    e.set_plan_grid(0.25).unwrap();
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert_eq!(v["schema_version"], json!(34));
    assert_eq!(v["settings"]["plan_grid"], json!(0.25));
    let fixtures = v["patch"]["fixtures"].as_array().unwrap();
    assert_eq!(
        fixtures[0]["place"],
        json!({"x": 1.5, "y": 2.0, "z": 4.0, "rot": 90.0})
    );
    assert!(fixtures[1].get("place").is_none());

    let (show, migrations) = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_at(&loaded, ids[0], 1.5, 2.0, 4.0, 90.0);
    assert!(place(&loaded, ids[1]).is_none());
    assert_eq!(loaded.settings().plan_grid, 0.25);
}

#[test]
fn shw_33_a_schema_16_show_loads_with_every_fixture_unplaced() {
    let (e, ids) = rig(2);
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(16);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 18, "{migrations:?}");
    assert!(migrations[0].starts_with("16 -> 17"), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(ids.iter().all(|&id| place(&loaded, id).is_none()));
    assert_eq!(loaded.settings().plan_grid, 0.5);
}

#[test]
fn shw_33_a_place_out_of_range_in_the_file_loads_unplaced_with_a_warning() {
    let (e, ids) = rig(2);
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["patch"]["fixtures"][0]["place"] = json!({"x": 900.0, "y": 0.0, "z": 0.0, "rot": 0.0});
    v["patch"]["fixtures"][1]["place"] = json!({"x": 1.0, "y": 2.0, "z": 0.0, "rot": 400.0});
    let (show, _) = Show::from_json(&v.to_string()).unwrap();
    let (loaded, warnings) = Engine::from_show(&show);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("place left out"), "{warnings:?}");
    assert!(place(&loaded, ids[0]).is_none());
    assert_at(&loaded, ids[1], 1.0, 2.0, 0.0, 40.0);
}

#[test]
fn shw_33_a_newer_schema_is_refused() {
    let (e, _) = rig(1);
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(35);
    assert!(Show::from_json(&v.to_string()).is_err());
}

#[test]
fn pln_02_the_plan_grid_is_0_05_to_5_and_defaults_to_0_5() {
    let (mut e, _) = rig(1);
    assert_eq!(e.settings().plan_grid, 0.5);
    e.set_plan_grid(0.05).unwrap();
    e.set_plan_grid(5.0).unwrap();
    assert_refused(e.set_plan_grid(0.04), "plan_grid");
    assert_refused(e.set_plan_grid(5.5), "plan_grid");
    assert_eq!(e.settings().plan_grid, 5.0);
}

// ---- PLN-03 Placing -------------------------------------------------------------------

#[test]
fn pln_03_place_sets_the_fields_given_and_keeps_the_others() {
    let (mut e, ids) = rig(2);
    e.patch_place(&ids[..1], &full(1.0, 2.0, 3.0, 90.0))
        .unwrap();
    e.patch_place(
        &ids,
        &PlaceEdit {
            z: Some(5.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert_at(&e, ids[0], 1.0, 2.0, 5.0, 90.0);
    // An unplaced fixture takes 0 for a field not given.
    assert_at(&e, ids[1], 0.0, 0.0, 5.0, 0.0);
}

#[test]
fn pln_03_a_value_out_of_range_refuses_the_whole_range() {
    let (mut e, ids) = rig(2);
    e.patch_place(&ids[..1], &xy(1.0, 1.0)).unwrap();
    assert_refused(
        e.patch_place(
            &ids,
            &PlaceEdit {
                x: Some(501.0),
                ..Default::default()
            },
        ),
        "x",
    );
    assert_at(&e, ids[0], 1.0, 1.0, 0.0, 0.0);
    assert!(place(&e, ids[1]).is_none(), "nothing changes");
}

#[test]
fn pln_03_place_each_sets_a_place_per_fixture() {
    let (mut e, ids) = rig(3);
    e.patch_place(&ids[2..], &full(9.0, 9.0, 2.0, 30.0))
        .unwrap();
    e.patch_place_each(&[(ids[0], xy(1.0, 2.0)), (ids[2], xy(3.0, 4.0))])
        .unwrap();
    assert_at(&e, ids[0], 1.0, 2.0, 0.0, 0.0);
    assert!(place(&e, ids[1]).is_none());
    assert_at(&e, ids[2], 3.0, 4.0, 2.0, 30.0);
}

#[test]
fn pln_03_place_each_refuses_whole_on_one_bad_value() {
    let (mut e, ids) = rig(2);
    assert_refused(
        e.patch_place_each(&[(ids[0], xy(1.0, 2.0)), (ids[1], xy(1.0, -600.0))]),
        "y",
    );
    assert!(ids.iter().all(|&id| place(&e, id).is_none()));
}

#[test]
fn pln_03_unplace_clears_the_place() {
    let (mut e, ids) = rig(2);
    e.patch_place(&ids, &xy(1.0, 1.0)).unwrap();
    e.patch_unplace(&ids[..1]).unwrap();
    assert!(place(&e, ids[0]).is_none());
    assert!(place(&e, ids[1]).is_some());
}

#[test]
fn pln_03_an_unknown_or_repeated_fixture_refuses_per_pat_19() {
    let (mut e, ids) = rig(1);
    assert!(e.patch_place(&[999], &xy(0.0, 0.0)).is_err());
    assert!(e.patch_place(&[ids[0], ids[0]], &xy(0.0, 0.0)).is_err());
    assert!(e.patch_place(&[], &xy(0.0, 0.0)).is_err());
    assert!(e.patch_unplace(&[999]).is_err());
}

// ---- PLN-04 Arranging -----------------------------------------------------------------

#[test]
fn pln_04_line_of_unplaced_fixtures_from_the_origin() {
    // 201–204 unplaced, `line {spacing: 1}` → 201 at (0, 0), 202 at (1, 0), 204 at (3, 0).
    let (mut e, ids) = rig(4);
    e.patch_arrange(&ids, &Arrangement::Line { spacing: Some(1.0) })
        .unwrap();
    assert_at(&e, ids[0], 0.0, 0.0, 0.0, 0.0);
    assert_at(&e, ids[1], 1.0, 0.0, 0.0, 0.0);
    assert_at(&e, ids[3], 3.0, 0.0, 0.0, 0.0);
}

#[test]
fn pln_04_line_starts_at_the_first_fixture_and_follows_the_order_given() {
    let (mut e, ids) = rig(3);
    e.patch_place(&ids[2..], &full(2.0, 3.0, 4.0, 90.0))
        .unwrap();
    let order = [ids[2], ids[0], ids[1]];
    e.patch_arrange(&order, &Arrangement::Line { spacing: Some(1.5) })
        .unwrap();
    assert_at(&e, ids[2], 2.0, 3.0, 4.0, 90.0);
    assert_at(&e, ids[0], 3.5, 3.0, 4.0, 90.0);
    assert_at(&e, ids[1], 5.0, 3.0, 4.0, 90.0);
}

#[test]
fn pln_04_line_spacing_defaults_to_the_plan_grid() {
    let (mut e, ids) = rig(3);
    e.set_plan_grid(0.25).unwrap();
    e.patch_arrange(&ids, &Arrangement::Line { spacing: None })
        .unwrap();
    assert_at(&e, ids[2], 0.5, 0.0, 0.0, 0.0);
}

#[test]
fn pln_04_grid_fills_rows_left_to_right_then_towards_the_back() {
    // 201–208 unplaced, `grid {columns: 4, spacing_x: 1, spacing_y: 2}` → 204 at (3, 0),
    // 205 at (0, 2), 208 at (3, 2).
    let (mut e, ids) = rig(8);
    let grid = Arrangement::Grid {
        columns: 4,
        spacing_x: 1.0,
        spacing_y: 2.0,
    };
    e.patch_arrange(&ids, &grid).unwrap();
    assert_at(&e, ids[0], 0.0, 0.0, 0.0, 0.0);
    assert_at(&e, ids[3], 3.0, 0.0, 0.0, 0.0);
    assert_at(&e, ids[4], 0.0, 2.0, 0.0, 0.0);
    assert_at(&e, ids[7], 3.0, 2.0, 0.0, 0.0);
}

#[test]
fn pln_04_circle_around_the_origin_when_none_is_placed() {
    // 201–204 unplaced, `circle {radius: 2}` → 201 at (0, −2) rot 180, 202 at (−2, 0) rot 270,
    // 203 at (0, 2) rot 0, 204 at (2, 0) rot 90, all at z 0.
    let (mut e, ids) = rig(4);
    e.patch_arrange(&ids, &Arrangement::Circle { radius: 2.0 })
        .unwrap();
    assert_at(&e, ids[0], 0.0, -2.0, 0.0, 180.0);
    assert_at(&e, ids[1], -2.0, 0.0, 0.0, 270.0);
    assert_at(&e, ids[2], 0.0, 2.0, 0.0, 0.0);
    assert_at(&e, ids[3], 2.0, 0.0, 0.0, 90.0);
}

#[test]
fn pln_04_circle_turns_around_the_mean_of_the_placed_and_takes_z_from_the_first() {
    let (mut e, ids) = rig(4);
    e.patch_place(&ids[..1], &full(2.0, 4.0, 6.0, 0.0)).unwrap();
    e.patch_place(&ids[1..2], &full(4.0, 6.0, 1.0, 0.0))
        .unwrap();
    // Mean of the two placed: (3, 5). 203 and 204 are unplaced and do not count.
    e.patch_arrange(&ids, &Arrangement::Circle { radius: 1.0 })
        .unwrap();
    assert_at(&e, ids[0], 3.0, 4.0, 6.0, 180.0);
    assert_at(&e, ids[1], 2.0, 5.0, 6.0, 270.0);
    assert_at(&e, ids[2], 3.0, 6.0, 6.0, 0.0);
    assert_at(&e, ids[3], 4.0, 5.0, 6.0, 90.0);
}

#[test]
fn pln_04_a_result_outside_the_range_is_refused_whole() {
    // A `line {spacing: 100}` over ten fixtures reaches 900 m.
    let (mut e, ids) = rig(10);
    assert_refused(
        e.patch_arrange(
            &ids,
            &Arrangement::Line {
                spacing: Some(100.0),
            },
        ),
        "x",
    );
    assert!(ids.iter().all(|&id| place(&e, id).is_none()));
}

#[test]
fn pln_04_parameters_out_of_range_are_refused() {
    let (mut e, ids) = rig(2);
    let grid = |columns, spacing_x| Arrangement::Grid {
        columns,
        spacing_x,
        spacing_y: 1.0,
    };
    assert_refused(e.patch_arrange(&ids, &grid(0, 1.0)), "columns");
    assert_refused(e.patch_arrange(&ids, &grid(65, 1.0)), "columns");
    assert_refused(e.patch_arrange(&ids, &grid(4, 0.01)), "spacing_x");
    assert_refused(
        e.patch_arrange(
            &ids,
            &Arrangement::Line {
                spacing: Some(101.0),
            },
        ),
        "spacing",
    );
    assert_refused(
        e.patch_arrange(&ids, &Arrangement::Circle { radius: 0.0 }),
        "radius",
    );
    assert!(ids.iter().all(|&id| place(&e, id).is_none()));
    e.patch_arrange(&ids, &grid(64, 100.0)).unwrap();
}

// ---- PLN-05 Align and distribute ------------------------------------------------------

/// 201 (1, 4), 202 (3, 0), 203 (8, 2), 204 unplaced.
fn scattered() -> (Engine, Vec<FixtureId>) {
    let (mut e, ids) = rig(4);
    e.patch_place_each(&[
        (ids[0], full(1.0, 4.0, 2.0, 10.0)),
        (ids[1], xy(3.0, 0.0)),
        (ids[2], xy(8.0, 2.0)),
    ])
    .unwrap();
    (e, ids)
}

#[test]
fn pln_05_align_each_edge() {
    for (edge, axis_x, value) in [
        (Edge::Left, true, 1.0),
        (Edge::Right, true, 8.0),
        (Edge::Front, false, 0.0),
        (Edge::Back, false, 4.0),
        (Edge::MiddleX, true, 4.0),
        (Edge::MiddleY, false, 2.0),
    ] {
        let (mut e, ids) = scattered();
        e.patch_align(&ids, edge).unwrap();
        for &id in &ids[..3] {
            let p = place(&e, id).unwrap();
            let got = if axis_x { p.x } else { p.y };
            assert!(close(got, value), "{edge:?}: {id} at {p:?}");
        }
        assert!(place(&e, ids[3]).is_none(), "{edge:?}: unplaced is skipped");
        // The other fields stay.
        let p = place(&e, ids[0]).unwrap();
        assert_eq!((p.z, p.rot), (2.0, 10.0), "{edge:?}");
        assert!(close(
            if axis_x { p.y } else { p.x },
            if axis_x { 4.0 } else { 1.0 }
        ));
    }
}

#[test]
fn pln_05_distribute_keeps_the_outermost_and_spaces_the_rest_in_place_order() {
    let (mut e, ids) = rig(4);
    e.patch_place_each(&[
        (ids[0], xy(0.0, 1.0)),
        (ids[1], xy(10.0, 2.0)),
        (ids[2], xy(1.0, 3.0)),
        (ids[3], xy(2.0, 4.0)),
    ])
    .unwrap();
    e.patch_distribute(&ids, Axis::X).unwrap();
    // Order on x: 201 (0), 203 (1), 204 (2), 202 (10).
    assert_at(&e, ids[0], 0.0, 1.0, 0.0, 0.0);
    assert!(close(place(&e, ids[2]).unwrap().x, 10.0 / 3.0));
    assert!(close(place(&e, ids[3]).unwrap().x, 20.0 / 3.0));
    assert_at(&e, ids[1], 10.0, 2.0, 0.0, 0.0);
}

#[test]
fn pln_05_distribute_breaks_ties_by_user_number() {
    let (mut e, ids) = rig(4);
    e.patch_place_each(&[
        (ids[0], xy(0.0, 0.0)),
        (ids[1], xy(0.0, 6.0)),
        (ids[2], xy(1.0, 6.0)),
        (ids[3], xy(2.0, 0.0)),
    ])
    .unwrap();
    e.patch_distribute(&ids, Axis::Y).unwrap();
    // On y: 201 (0), 204 (0), 202 (6), 203 (6); ties by number. 201 and 203 stay.
    let y = |i: usize| place(&e, ids[i]).unwrap().y;
    assert!(close(y(0), 0.0) && close(y(3), 2.0) && close(y(1), 4.0) && close(y(2), 6.0));
}

#[test]
fn pln_05_too_few_placed_changes_nothing_and_says_so() {
    let (mut e, ids) = rig(3);
    e.patch_place(&ids[..1], &xy(1.0, 1.0)).unwrap();
    assert!(matches!(
        e.patch_align(&ids, Edge::Left),
        Err(CoreError::InvalidPlace(_))
    ));
    e.patch_place(&ids[1..2], &xy(5.0, 2.0)).unwrap();
    assert!(matches!(
        e.patch_distribute(&ids, Axis::X),
        Err(CoreError::InvalidPlace(_))
    ));
    assert_at(&e, ids[0], 1.0, 1.0, 0.0, 0.0);
    assert_at(&e, ids[1], 5.0, 2.0, 0.0, 0.0);
    assert!(place(&e, ids[2]).is_none());
}

// PLN-19: a fixture's kind, derived from its mode in this order: mover, bar, wash, dimmer, other.
// `cmdmx_core::profile::FixtureKind::{Mover, Bar, Wash, Dimmer, Other}`, `Mode::kind()`.
// `mover`, `wash` and `dimmer` on the Demo rig's profiles are tested in the daemon (`ipc.rs`).

fn kind_of(json: &str) -> cmdmx_core::profile::FixtureKind {
    let p = Profile::from_json(json).unwrap();
    p.modes.first().unwrap().kind()
}

#[test]
fn pln_19_two_or_more_cells_is_a_bar() {
    use cmdmx_core::profile::FixtureKind;
    assert_eq!(kind_of(BAR), FixtureKind::Bar);
}

#[test]
fn pln_19_a_bar_whose_cells_mix_colour_is_still_a_bar() {
    use cmdmx_core::profile::FixtureKind;
    let rgb_bar = r#"{ "manufacturer": "T", "model": "RGB bar", "source": "channel-list", "modes": [ {
      "name": "6ch", "footprint": 6, "attributes": [],
      "cells": [
        { "colour": { "system": "RGB", "components": [ { "channel": 1 }, { "channel": 2 }, { "channel": 3 } ] } },
        { "colour": { "system": "RGB", "components": [ { "channel": 4 }, { "channel": 5 }, { "channel": 6 } ] } } ] } ] }"#;
    assert_eq!(kind_of(rgb_bar), FixtureKind::Bar);
}

#[test]
fn pln_19_one_cell_is_not_a_bar() {
    use cmdmx_core::profile::FixtureKind;
    let one = r#"{ "manufacturer": "T", "model": "One", "source": "channel-list", "modes": [ {
      "name": "1ch", "footprint": 1, "attributes": [],
      "cells": [ { "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } ] }"#;
    assert_eq!(kind_of(one), FixtureKind::Dimmer);
}

#[test]
fn pln_19_pan_and_tilt_beat_cells() {
    use cmdmx_core::profile::FixtureKind;
    let moving_bar = r#"{ "manufacturer": "T", "model": "Moving bar", "source": "channel-list", "modes": [ {
      "name": "4ch", "footprint": 4, "attributes": [
        { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
        { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 2 } ],
      "cells": [
        { "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 3 } ] },
        { "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 4 } ] } ] } ] }"#;
    assert_eq!(kind_of(moving_bar), FixtureKind::Mover);
}

#[test]
fn pln_19_a_colour_wheel_or_an_emitter_is_a_wash() {
    use cmdmx_core::profile::FixtureKind;
    let wheel = r#"{ "attributes": [
      { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
      { "name": "Colour Wheel", "group": "C", "kind": "Ltp", "channel": 2 } ] }"#;
    assert_eq!(kind_of(wheel), FixtureKind::Wash);
    let white = r#"{ "attributes": [
      { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
      { "name": "White", "group": "C", "kind": "Ltp", "channel": 2, "emitter": true } ] }"#;
    assert_eq!(kind_of(white), FixtureKind::Wash);
}

#[test]
fn pln_19_every_spelling_of_a_colour_wheel_is_a_wash() {
    use cmdmx_core::profile::FixtureKind;
    // FIX-102: the spellings QLC+ writes; a lamp with a dimmer and one more channel.
    let lamp = |name: &str, group: &str| {
        kind_of(&format!(
            r#"{{ "attributes": [
              {{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 }},
              {{ "name": "{name}", "group": "{group}", "kind": "Ltp", "channel": 2 }} ] }}"#
        ))
    };
    for name in [
        "Colour Wheel 2",
        "Color Wheel",
        "Color wheel 1",
        "color",
        "Colour",
        "Colors",
        "Virtual Color Wheel",
    ] {
        assert_eq!(lamp(name, "C"), FixtureKind::Wash, "{name}");
    }
    for (name, group) in [
        ("Color Macro", "C"),
        ("Colours Macros-CMY and Colour Wheel", "C"),
        ("Color Temperature", "C"),
        ("Color Wheel Speed", "S"),
        ("Color / Gobo Wheel", "G"),
    ] {
        assert_eq!(lamp(name, group), FixtureKind::Other, "{name}");
    }
}

#[test]
fn pln_19_hue_and_saturation_mix_colour_so_it_is_a_wash() {
    use cmdmx_core::profile::FixtureKind;
    // FIX-111: the names as the QLC+ set has them; a lamp of these channels after its level.
    let lamp = |names: &[(&str, &str)]| {
        let rest: Vec<String> = (names.iter().zip(2..))
            .map(|((n, g), ch)| {
                format!(r#"{{ "name": "{n}", "group": "{g}", "kind": "Ltp", "channel": {ch} }}"#)
            })
            .collect();
        kind_of(&format!(
            r#"{{ "attributes": [
              {{ "name": "Value", "group": "I", "kind": "Ltp", "channel": 1 }}, {} ] }}"#,
            rest.join(",")
        ))
    };
    let hs = [("Hue", "I"), ("Saturation", "I")];
    assert_eq!(lamp(&hs), FixtureKind::Wash);
    assert_eq!(
        lamp(&[("HSB_Hue", "C"), ("HSB_Saturation", "C")]),
        FixtureKind::Wash
    );
    assert_eq!(
        lamp(&[hs[0], hs[1], ("Program Speed", "S")]),
        FixtureKind::Wash,
        "whatever else it has"
    );
    // Pan and Tilt still go first.
    assert_eq!(
        lamp(&[hs[0], hs[1], ("Pan", "P"), ("Tilt", "P")]),
        FixtureKind::Mover
    );
    // One of the two alone mixes no colour: a Hue is a white's tint.
    assert_eq!(lamp(&hs[..1]), FixtureKind::Dimmer);
    assert_eq!(lamp(&hs[1..]), FixtureKind::Dimmer);
    // One cell that has them, and two cells.
    let cells = |n: usize| {
        let cells: Vec<String> = (0..n)
            .map(|k| {
                format!(
                    r#"{{ "attributes": [
                      {{ "name": "Hue", "group": "I", "kind": "Ltp", "channel": {} }},
                      {{ "name": "Saturation", "group": "I", "kind": "Ltp", "channel": {} }} ] }}"#,
                    2 * k + 1,
                    2 * k + 2
                )
            })
            .collect();
        kind_of(&format!(
            r#"{{ "manufacturer": "T", "model": "T", "modes": [ {{ "name": "m", "footprint": 4,
              "attributes": [], "cells": [ {} ] }} ] }}"#,
            cells.join(",")
        ))
    };
    assert_eq!(cells(1), FixtureKind::Wash);
    assert_eq!(cells(2), FixtureKind::Bar);
}

#[test]
fn pln_19_intensity_only_is_a_dimmer() {
    use cmdmx_core::profile::FixtureKind;
    assert_eq!(kind_of(DIM), FixtureKind::Dimmer);
    let strobe = r#"{ "attributes": [
      { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
      { "name": "Strobe", "group": "I", "kind": "Ltp", "channel": 2 } ] }"#;
    assert_eq!(kind_of(strobe), FixtureKind::Dimmer);
}

#[test]
fn pln_19_anything_else_is_other() {
    use cmdmx_core::profile::FixtureKind;
    let gobo = r#"{ "attributes": [
      { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
      { "name": "Gobo", "group": "G", "kind": "Ltp", "channel": 2 } ] }"#;
    assert_eq!(kind_of(gobo), FixtureKind::Other);
    let pan_only =
        r#"{ "attributes": [ { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 } ] }"#;
    assert_eq!(kind_of(pan_only), FixtureKind::Other);
}

// ---------- PLN-33: tilt and roll in the place; SHW-46 ----------

fn turn(tilt: f32, roll: f32) -> PlaceEdit {
    PlaceEdit {
        tilt: Some(tilt),
        roll: Some(roll),
        ..Default::default()
    }
}

#[test]
fn pln_33_place_sets_tilt_and_roll_and_keeps_the_other_fields() {
    let (mut e, ids) = rig(1);
    e.patch_place(&ids, &full(1.0, 2.0, 3.0, 90.0)).unwrap();
    e.patch_place(&ids, &turn(45.0, -30.0)).unwrap();
    assert_at(&e, ids[0], 1.0, 2.0, 3.0, 90.0);
    let p = place(&e, ids[0]).unwrap();
    assert!(close(p.tilt, 45.0) && close(p.roll, -30.0), "{p:?}");
    // A later edit without them keeps them.
    e.patch_place(&ids, &xy(4.0, 4.0)).unwrap();
    let p = place(&e, ids[0]).unwrap();
    assert!(close(p.tilt, 45.0) && close(p.roll, -30.0), "{p:?}");
}

#[test]
fn pln_33_a_value_outside_minus_180_to_180_is_wrapped() {
    let (mut e, ids) = rig(1);
    e.patch_place(&ids, &turn(190.0, -270.0)).unwrap();
    let p = place(&e, ids[0]).unwrap();
    assert!(close(p.tilt, -170.0) && close(p.roll, 90.0), "{p:?}");
    e.patch_place(&ids, &turn(360.0, 180.0)).unwrap();
    let p = place(&e, ids[0]).unwrap();
    assert!(close(p.tilt, 0.0) && close(p.roll.abs(), 180.0), "{p:?}");
    assert_refused(e.patch_place(&ids, &turn(f32::NAN, 0.0)), "tilt");
}

#[test]
fn pln_33_tilt_and_roll_are_left_out_of_the_file_at_zero() {
    let (mut e, ids) = rig(2);
    e.patch_place(&ids[..1], &full(1.0, 1.0, 0.0, 0.0)).unwrap();
    e.patch_place(&ids[1..], &full(2.0, 1.0, 0.0, 0.0)).unwrap();
    e.patch_place(&ids[1..], &turn(45.0, 0.0)).unwrap();
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let places: Vec<&Json> = (v["patch"]["fixtures"].as_array().unwrap().iter())
        .map(|f| &f["place"])
        .collect();
    assert!(
        places[0].get("tilt").is_none() && places[0].get("roll").is_none(),
        "{:?}",
        places[0]
    );
    assert_eq!(places[1]["tilt"], json!(45.0), "{:?}", places[1]);
    assert!(places[1].get("roll").is_none(), "{:?}", places[1]);
    let (show, _) = Show::from_json(&v.to_string()).unwrap();
    let (loaded, _) = Engine::from_show(&show);
    let p = place(&loaded, ids[1]).unwrap();
    assert!(close(p.tilt, 45.0) && close(p.roll, 0.0), "{p:?}");
}

#[test]
fn pln_33_arrange_takes_tilt_and_roll_from_the_first_fixture() {
    let (mut e, ids) = rig(3);
    e.patch_place(&ids[..1], &full(0.0, 0.0, 4.0, 0.0)).unwrap();
    e.patch_place(&ids[..1], &turn(45.0, 10.0)).unwrap();
    e.patch_arrange(&ids, &Arrangement::Line { spacing: Some(1.0) })
        .unwrap();
    for &id in &ids {
        let p = place(&e, id).unwrap();
        assert!(close(p.tilt, 45.0) && close(p.roll, 10.0), "{id}: {p:?}");
    }
}

#[test]
fn shw_46_an_older_show_loads_with_tilt_and_roll_at_zero() {
    assert_eq!(SCHEMA_VERSION, 34);
    let (mut e, ids) = rig(1);
    e.patch_place(&ids, &full(1.0, 2.0, 3.0, 90.0)).unwrap();
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(29);
    let (show, lines) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(show.schema_version, SCHEMA_VERSION);
    assert!(lines.iter().any(|l| l.starts_with("29 -> 30")), "{lines:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_at(&loaded, ids[0], 1.0, 2.0, 3.0, 90.0);
    let p = place(&loaded, ids[0]).unwrap();
    assert!(close(p.tilt, 0.0) && close(p.roll, 0.0), "{p:?}");
}
