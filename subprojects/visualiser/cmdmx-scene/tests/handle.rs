//! Handles to move and turn: the handle on the edit selection, moving along one axis, turning with
//! a ring and the turn step, and the height step. `specs/modules/visualiser.md` VIS-48..51 (V3c).
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    axis_point, grab, handle, move_label, pick, place_each, ring_angle, target, turn_each,
    turn_label, Deck, Drag, Grip, Item, Part, Ring, Scene, Stage, Target, Turning, HEIGHT_STEP,
    OWN_GRID, REACH, RING, TURN_STEP, TURN_STEPS,
};
use serde_json::{json, Value};

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

fn part(n: u32, fields: &str) -> Part {
    serde_json::from_str(&format!(r#"{{"id":"{}","name":"P{n}",{fields}}}"#, uuid(n))).unwrap()
}

fn boxed(n: u32, x: f32, y: f32, z: f32, size: f32) -> Part {
    part(
        n,
        &format!(
            r#""kind":"Box","at":{{"x":{x},"y":{y},"z":{z}}},"width":{size},"depth":{size},"height":{size}"#
        ),
    )
}

fn stage_of(parts: &[Part]) -> Stage {
    let mut s = Stage::new();
    for p in parts {
        s.add(p.clone(), None).unwrap();
    }
    s
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn assert_v(got: [f32; 3], want: [f32; 3]) {
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "got {got:?}, want {want:?}"
    );
}

fn fixture(id: u32, kind: &str, cells: u32, place: Value) -> Value {
    json!({"id": id, "number": id, "name": "", "kind": kind, "cells": cells,
           "parked": false, "universe": 1, "address": id, "place": place})
}

fn scene_of(fixtures: Vec<Value>) -> Scene {
    let mut scene = Scene::new(Deck::default());
    let text = json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string();
    assert!(scene.apply(&text).changed);
    scene
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

/// A ray from `from` through `to`.
fn ray(from: [f32; 3], to: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    (
        from,
        norm([to[0] - from[0], to[1] - from[1], to[2] - from[2]]),
    )
}

// VIS-48: the handle.

#[test]
fn vis_48_the_handle_stands_at_the_centre_of_the_selections_bounds() {
    let stage = stage_of(&[boxed(1, 0.0, 1.0, 0.0, 1.0), boxed(2, 4.0, 1.0, 0.0, 1.0)]);
    let items = [Item::Part(uuid(1)), Item::Part(uuid(2))];
    let h = handle(None, &stage, &items, false).unwrap();
    // A Box stands on the middle of its front bottom edge: x -0.5 … 4.5, y 1 … 2, z 0 … 1.
    assert_v(h.centre, [2.0, 1.5, 0.5]);
    assert_eq!(h.items, items.to_vec());
    // Nothing selected, nothing to hold.
    assert!(handle(None, &stage, &[], false).is_none());
}

#[test]
fn vis_48_the_rings_lie_about_the_fields_own_axes_after_a_rot_and_a_tilt() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, json!({"x": 0, "y": 0, "z": 4, "rot": 90})),
        fixture(2, "dimmer", 0, json!({"x": 2, "y": 0, "z": 4, "tilt": 90})),
    ]);
    let stage = Stage::new();
    // Each ring's axis is the one a growing value turns about, right-handed.
    // The first selected (rot 90) leads: rot about the vertical, turning clockwise from above;
    // tilt about its left-to-right axis, which rot 90 turns towards the audience;
    // roll about its front-to-back axis, its front now towards the audience's right.
    let h = handle(
        Some(&scene),
        &stage,
        &[Item::Fixture(1), Item::Fixture(2)],
        true,
    )
    .unwrap();
    assert_eq!(h.angles, [90.0, 0.0, 0.0]);
    assert_v(h.rings[0], [0.0, 0.0, -1.0]);
    assert_v(h.rings[1], [0.0, -1.0, 0.0]);
    assert_v(h.rings[2], [-1.0, 0.0, 0.0]);
    // Tilt 90 leads: its front points up, so roll turns about the vertical.
    let h = handle(
        Some(&scene),
        &stage,
        &[Item::Fixture(2), Item::Fixture(1)],
        true,
    )
    .unwrap();
    assert_eq!(h.angles, [0.0, 90.0, 0.0]);
    assert_v(h.rings[0], [0.0, 0.0, -1.0]);
    assert_v(h.rings[1], [1.0, 0.0, 0.0]);
    assert_v(h.rings[2], [0.0, 0.0, -1.0]);
}

#[test]
fn vis_48_each_grip_is_hit_where_it_is_drawn() {
    let stage = stage_of(&[boxed(1, 0.0, -1.0, 0.0, 2.0)]);
    let h = handle(None, &stage, &[Item::Part(uuid(1))], false).unwrap();
    assert_v(h.centre, [0.0, 0.0, 1.0]);
    let size = 2.0;
    // The arrows reach `size` along x, y and z; seen from above, x and y; from the front, z.
    let (o, d) = ray([1.8, 0.0, 10.0], [1.8, 0.0, 1.0]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Arrow(0)));
    let (o, d) = ray([0.0, 1.8, 10.0], [0.0, 1.8, 1.0]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Arrow(1)));
    let (o, d) = ray([0.5, -10.0, 2.8], [0.0, 0.0, 2.8]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Arrow(2)));
    // The rot ring lies level, `RING * size` from the centre, away from the arrows.
    let r = RING * size / 2f32.sqrt();
    let (o, d) = ray([r, r, 10.0], [r, r, 1.0]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Ring(Ring::Rot)));
    // The tilt ring stands across x, the roll ring across y.
    let (o, d) = ray([10.0, r, 1.0 + r], [0.0, r, 1.0 + r]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Ring(Ring::Tilt)));
    let (o, d) = ray([r, -10.0, 1.0 - r], [r, 0.0, 1.0 - r]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Ring(Ring::Roll)));
    // Just beside a grip is nothing.
    let off = RING * size + 3.0 * REACH * size;
    let (o, d) = ray([off, off, 10.0], [off, off, 1.0]);
    assert_eq!(grab(&h, o, d, size), None);
}

#[test]
fn vis_48_a_ring_seen_on_its_edge_is_not_grabbed() {
    // Run of VZB-20: from the front the tilt ring stands on its edge and crosses the z arrow; a
    // press there took the ring and turned it wildly. Nearly edge on, a ring is not a grip.
    let stage = stage_of(&[boxed(1, 0.0, -1.0, 0.0, 2.0)]);
    let h = handle(None, &stage, &[Item::Part(uuid(1))], false).unwrap();
    let size = 1.0;
    let top = 1.0 + RING * size;
    // Nearly along the tilt ring's plane (x = 0), meeting it just before the z arrow.
    let (o, d) = ray([0.5, -10.0, top], [0.0, -0.05, top]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Arrow(2)));
    // Seen at a slant, the same ring is a grip.
    let r = RING * size / 2f32.sqrt();
    let (o, d) = ray([4.0, r, 1.0 + r], [0.0, r, 1.0 + r]);
    assert_eq!(grab(&h, o, d, size), Some(Grip::Ring(Ring::Tilt)));
}

#[test]
fn vis_48_a_handle_wins_over_the_part_behind_it() {
    // A 2 m box from y -1 to 1, z 0 to 2; its handle at (0, 0, 1).
    let stage = stage_of(&[boxed(1, 0.0, -1.0, 0.0, 2.0)]);
    let scene = Scene::new(Deck::default());
    let h = handle(Some(&scene), &stage, &[Item::Part(uuid(1))], true).unwrap();
    let size = 1.0;
    // From the front, through the z arrow half way up, and into the box.
    let (o, d) = ray([-3.0, -10.0, 1.5], [0.0, 0.0, 1.5]);
    assert_eq!(pick(&scene, &stage, o, d), Some(Item::Part(uuid(1))));
    assert_eq!(
        target(&scene, &stage, Some(&h), o, d, size),
        Some(Target::Grip(Grip::Arrow(2)))
    );
    // Lower, past the handle: the box.
    let (o, d) = ray([-3.0, -10.0, 0.2], [0.0, 0.0, 0.2]);
    assert_eq!(
        target(&scene, &stage, Some(&h), o, d, size),
        Some(Target::Item(Item::Part(uuid(1))))
    );
    // No handle: the box.
    let (o, d) = ray([-3.0, -10.0, 1.5], [0.0, 0.0, 1.5]);
    assert_eq!(
        target(&scene, &stage, None, o, d, size),
        Some(Target::Item(Item::Part(uuid(1))))
    );
}

#[test]
fn vis_48_no_handle_for_a_fixture_when_cmdmxviz_runs_on_its_own() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 5, "y": 5, "z": 4}),
    )]);
    let stage = stage_of(&[boxed(2, 0.0, 1.0, 0.0, 1.0)]);
    assert!(handle(Some(&scene), &stage, &[Item::Fixture(1)], false).is_none());
    assert!(handle(Some(&scene), &stage, &[Item::Fixture(1)], true).is_some());
    // With a part, the handle holds the part only.
    let h = handle(
        Some(&scene),
        &stage,
        &[Item::Fixture(1), Item::Part(uuid(2))],
        false,
    )
    .unwrap();
    assert_eq!(h.items, vec![Item::Part(uuid(2))]);
    assert_v(h.centre, [0.0, 1.5, 0.5]);
}

// VIS-49: moving along an axis.

#[test]
fn vis_49_the_pointer_is_followed_along_the_axis() {
    // Seen from above, the pointer at x 1.5 is 1.5 along the x axis.
    assert!(close(
        axis_point([1.5, 0.3, 10.0], DOWN, [0.0, 0.0, 0.0], 0).unwrap(),
        1.5
    ));
    // From the front, z 2 on the vertical through (1, 1).
    let (o, d) = ray([3.0, -10.0, 2.0], [1.0, 1.0, 2.0]);
    assert!(close(axis_point(o, d, [1.0, 1.0, 0.5], 2).unwrap(), 1.5));
    // Along the axis itself there is no point to follow.
    assert_eq!(
        axis_point([-10.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0; 3], 0),
        None
    );
}

#[test]
fn vis_49_an_arrow_moves_along_its_own_axis_only() {
    let raw = [1.37, 0.4, 0.33];
    let along = |k| Drag::along(vec![Item::Fixture(1)], [0.0; 3], k);
    assert_v(along(0).to(raw, Some(0.5)), [1.5, 0.0, 0.0]);
    assert_v(along(1).to(raw, Some(0.5)), [0.0, 0.5, 0.0]);
    assert_v(along(2).to(raw, Some(0.5)), [0.0, 0.0, 0.35]);
}

#[test]
fn vis_49_x_and_y_snap_to_the_grid_and_command_moves_freely() {
    // The grabbed item lands on the grid, as VIS-38.
    let mut d = Drag::along(vec![Item::Fixture(1)], [0.2, 0.0, 0.0], 0);
    assert_v(d.to([1.0, 0.0, 0.0], Some(0.5)), [0.8, 0.0, 0.0]);
    // On its own: 0.1 m.
    let mut d = Drag::along(vec![Item::Fixture(1)], [0.0; 3], 1);
    assert_v(d.to([0.0, 1.37, 0.0], Some(OWN_GRID)), [0.0, 1.4, 0.0]);
    // ⌘: free.
    assert_v(d.to([0.0, 1.37, 0.0], None), [0.0, 1.37, 0.0]);
    assert_v(d.moved(), [0.0, 1.37, 0.0]);
}

#[test]
fn vis_49_one_drag_is_one_place_each_and_one_edit_each() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, json!({"x": 1, "y": 1, "z": 4})),
        fixture(2, "dimmer", 0, json!({"x": 2, "y": 1, "z": 4})),
    ]);
    let stage = stage_of(&[boxed(3, -2.0, 1.0, 0.0, 1.0)]);
    let items = vec![Item::Fixture(1), Item::Fixture(2), Item::Part(uuid(3))];
    let mut d = Drag::along(items, [1.0, 1.0, 4.0], 0);
    for k in 1..=15 {
        d.to([0.1 * k as f32, 0.3, 0.2], Some(0.5));
    }
    let moves = d.release(&scene, &stage, false);
    assert_eq!(
        moves.places,
        vec![(1, [2.5, 1.0, 4.0]), (2, [3.5, 1.0, 4.0])]
    );
    assert_eq!(moves.parts.len(), 1);
    assert!(close(moves.parts[0].at.x, -0.5) && close(moves.parts[0].at.y, 1.0));
    let cmd: Value = serde_json::from_str(&place_each(&moves.places).unwrap()).unwrap();
    assert_eq!(cmd["cmd"], "patch.place_each");
    assert_eq!(cmd["places"].as_array().unwrap().len(), 2);
    assert_eq!(move_label(0, 1.5), "x +1.50 m");
    assert_eq!(move_label(2, -0.35), "z -0.35 m");
}

#[test]
fn vis_49_an_arrow_never_hangs_a_lamp_on_a_bar() {
    let truss = part(2, r#""kind":"Truss","at":{"x":0,"y":2,"z":4.5},"length":6"#);
    let stage = stage_of(&[truss]);
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 0, "y": 2.2, "z": 3}),
    )]);
    // A free drag released there hangs it (VIS-39) …
    let mut d = Drag::new(vec![Item::Fixture(1)], [0.0, 2.2, 3.0], false);
    d.to([1.0, 0.0, 0.0], Some(0.5));
    assert_ne!(d.release(&scene, &stage, false).places[0].1[2], 3.0);
    // … an arrow does not.
    let mut d = Drag::along(vec![Item::Fixture(1)], [0.0, 2.2, 3.0], 0);
    d.to([1.0, 0.0, 0.0], Some(0.5));
    assert_eq!(
        d.release(&scene, &stage, false).places,
        vec![(1, [1.0, 2.2, 3.0])]
    );
}

// VIS-50: turning with a ring.

#[test]
fn vis_50_the_turn_steps_and_45_degrees_first() {
    assert_eq!(TURN_STEPS, [15.0, 22.5, 45.0, 90.0]);
    assert_eq!(TURN_STEP, 45.0);
}

#[test]
fn vis_50_the_pointers_angle_on_a_ring() {
    let up = [0.0, 0.0, 1.0];
    let a = ring_angle([1.0, 0.0, 10.0], DOWN, [0.0; 3], up).unwrap();
    let b = ring_angle([0.0, 2.0, 10.0], DOWN, [0.0; 3], up).unwrap();
    // x towards y is a right-handed quarter turn about +z.
    let turned = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    assert!(close(turned, 90.0), "{turned}");
    let a = ring_angle([1.0, 0.0, 10.0], DOWN, [0.0; 3], [0.0, 0.0, -1.0]).unwrap();
    let b = ring_angle([0.0, 2.0, 10.0], DOWN, [0.0; 3], [0.0, 0.0, -1.0]).unwrap();
    let turned = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    assert!(close(turned, -90.0), "{turned}");
    // Edge on, a ring gives no angle.
    assert_eq!(
        ring_angle([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0; 3], up),
        None
    );
}

#[test]
fn vis_50_each_ring_turns_its_own_field_only() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 1, "y": 2, "z": 4}),
    )]);
    let stage = Stage::new();
    for (ring, want) in [
        (Ring::Rot, [45.0, 0.0, 0.0]),
        (Ring::Tilt, [0.0, 45.0, 0.0]),
        (Ring::Roll, [0.0, 0.0, 45.0]),
    ] {
        let mut t = Turning::new(vec![Item::Fixture(1)], ring, 0.0, 0.0);
        assert!(close(t.follow(47.0, Some(45.0)), 45.0));
        let moves = t.release(&scene, &stage);
        assert_eq!(moves.turns, vec![(1, want)], "{ring:?}");
        assert!(moves.places.is_empty() && moves.parts.is_empty());
    }
    // The place stays: one patch.place_each with it and the turns.
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Tilt, 0.0, 0.0);
    t.follow(47.0, Some(45.0));
    let moves = t.release(&scene, &stage);
    let cmd: Value = serde_json::from_str(&turn_each(&scene, &moves.turns).unwrap()).unwrap();
    assert_eq!(
        cmd,
        json!({"v": 1, "cmd": "patch.place_each", "places": [
            {"id": 1, "x": 1.0, "y": 2.0, "z": 4.0, "rot": 0.0, "tilt": 45.0, "roll": 0.0}]})
    );
    assert_eq!(turn_each(&scene, &[]), None);
}

#[test]
fn vis_50_a_part_turns_as_a_fixture_does() {
    let stage = stage_of(&[boxed(1, 1.0, 1.0, 0.0, 1.0)]);
    let scene = Scene::new(Deck::default());
    let mut t = Turning::new(vec![Item::Part(uuid(1))], Ring::Roll, 0.0, 0.0);
    t.follow(-50.0, Some(45.0));
    let moves = t.release(&scene, &stage);
    assert!(moves.turns.is_empty());
    let p = &moves.parts[0];
    assert!(close(p.roll, -45.0) && close(p.rot, 0.0) && close(p.tilt, 0.0));
    assert!(close(p.at.x, 1.0) && close(p.at.y, 1.0), "the place stays");
}

#[test]
fn vis_50_one_item_lands_on_a_multiple_of_the_step() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 0, "y": 0, "z": 4, "rot": 10}),
    )]);
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Rot, 10.0, 0.0);
    assert!(close(t.follow(30.0, Some(45.0)), 45.0));
    assert!(close(t.follow(80.0, Some(45.0)), 90.0));
    assert!(close(t.follow(40.0, Some(22.5)), 45.0));
    assert!(close(t.follow(15.0, Some(22.5)), 22.5));
    assert_eq!(
        t.release(&scene, &Stage::new()).turns,
        vec![(1, [22.5, 0.0, 0.0])]
    );
}

#[test]
fn vis_50_several_items_turn_by_a_multiple_and_keep_their_difference() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, json!({"x": 0, "y": 0, "z": 4, "rot": 10})),
        fixture(2, "dimmer", 0, json!({"x": 1, "y": 0, "z": 4, "rot": 100})),
    ]);
    let mut t = Turning::new(
        vec![Item::Fixture(1), Item::Fixture(2)],
        Ring::Rot,
        10.0,
        0.0,
    );
    // The first selected shows its value: turned 45, not snapped onto 45.
    assert!(close(t.follow(50.0, Some(45.0)), 55.0));
    assert_eq!(
        t.release(&scene, &Stage::new()).turns,
        vec![(1, [55.0, 0.0, 0.0]), (2, [145.0, 0.0, 0.0])]
    );
}

#[test]
fn vis_50_rot_wraps_into_0_to_360_and_tilt_into_minus_180_to_180() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, json!({"x": 0, "y": 0, "z": 4, "rot": 270})),
        fixture(2, "dimmer", 0, json!({"x": 1, "y": 0, "z": 4, "tilt": 170})),
        fixture(3, "dimmer", 0, json!({"x": 2, "y": 0, "z": 4})),
    ]);
    let stage = Stage::new();
    // rot 270 + 180 is 90, the pointer going round in two steps.
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Rot, 270.0, 0.0);
    t.follow(90.0, Some(90.0));
    assert!(close(t.follow(180.0, Some(90.0)), 90.0));
    assert_eq!(t.release(&scene, &stage).turns, vec![(1, [90.0, 0.0, 0.0])]);
    // tilt 170 + 45 is -145.
    let mut t = Turning::new(
        vec![Item::Fixture(2), Item::Fixture(3)],
        Ring::Tilt,
        170.0,
        0.0,
    );
    assert!(close(t.follow(45.0, Some(45.0)), -145.0));
    assert_eq!(
        t.release(&scene, &stage).turns,
        vec![(2, [0.0, -145.0, 0.0]), (3, [0.0, 45.0, 0.0])]
    );
    // A part's rot wraps as a fixture's.
    let stage = stage_of(&[part(
        4,
        r#""kind":"Truss","at":{"x":0,"y":2,"z":4.5},"rot":350,"length":6"#,
    )]);
    let mut t = Turning::new(vec![Item::Part(uuid(4))], Ring::Rot, 350.0, 0.0);
    assert!(close(t.follow(20.0, None), 10.0));
    assert!(close(t.release(&scene, &stage).parts[0].rot, 10.0));
}

#[test]
fn vis_50_command_turns_freely_in_whole_degrees() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 0, "y": 0, "z": 4, "tilt": 10}),
    )]);
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Tilt, 10.0, 0.0);
    assert!(close(t.follow(37.4, None), 47.0));
    assert!(close(t.angle(), 37.0));
    assert_eq!(
        t.release(&scene, &Stage::new()).turns,
        vec![(1, [0.0, 47.0, 0.0])]
    );
}

#[test]
fn vis_50_the_pointer_may_go_round_past_180() {
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Rot, 0.0, 170.0);
    // From 170 to -170 is 20 on, not 340 back.
    assert!(close(t.follow(-170.0, None), 20.0));
    // And all the way round.
    for a in [-90.0, 0.0, 90.0, 180.0, -170.0] {
        t.follow(a, None);
    }
    assert!(close(t.angle(), 380.0), "{}", t.angle());
}

#[test]
fn vis_50_a_turn_that_ends_where_it_began_sends_nothing() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        json!({"x": 0, "y": 0, "z": 4}),
    )]);
    let mut t = Turning::new(vec![Item::Fixture(1)], Ring::Rot, 0.0, 0.0);
    t.follow(10.0, Some(45.0));
    let moves = t.release(&scene, &Stage::new());
    assert!(moves.turns.is_empty() && moves.parts.is_empty() && moves.places.is_empty());
}

#[test]
fn vis_50_the_value_is_shown_next_to_the_ring() {
    assert_eq!(turn_label(Ring::Tilt, 22.5), "tilt 22.5°");
    assert_eq!(turn_label(Ring::Rot, 90.0), "rot 90°");
    assert_eq!(turn_label(Ring::Roll, -145.0), "roll -145°");
}

#[test]
fn vis_50_a_turn_is_drawn_with_the_cells_turned_along() {
    let mut scene = scene_of(vec![fixture(1, "bar", 3, json!({"x": 0, "y": 0, "z": 4}))]);
    scene.preview_turns(&[(1, [90.0, 0.0, 0.0])]);
    let b = scene.body(1).unwrap();
    assert_eq!((b.rot, b.tilt, b.roll), (90.0, 0.0, 0.0));
    assert_v(b.at, [0.0, 0.0, 4.0]);
    // Its left-to-right axis now runs towards the audience: the first cell is at the back.
    assert_v(b.cells[0].at, [0.0, 0.1, 4.0]);
    assert_v(b.cells[2].at, [0.0, -0.1, 4.0]);
}

// VIS-51: the height step.

#[test]
fn vis_51_an_alt_drag_and_the_z_arrow_land_on_5_cm_with_a_half_metre_grid() {
    assert_eq!(HEIGHT_STEP, 0.05);
    let items = vec![Item::Fixture(1)];
    let mut alt = Drag::new(items.clone(), [0.0, 0.0, 3.0], true);
    assert_v(alt.to([0.4, 0.4, 0.37], Some(0.5)), [0.0, 0.0, 0.35]);
    let mut z = Drag::along(items.clone(), [0.0, 0.0, 3.0], 2);
    assert_v(z.to([0.4, 0.4, 0.37], Some(0.5)), [0.0, 0.0, 0.35]);
    // ⌘ still moves freely; across the deck the grid stays.
    assert_v(z.to([0.0, 0.0, 0.37], None), [0.0, 0.0, 0.37]);
    let mut x = Drag::along(items, [0.0, 0.0, 3.0], 0);
    assert_v(x.to([0.37, 0.0, 0.0], Some(0.5)), [0.5, 0.0, 0.0]);
}
