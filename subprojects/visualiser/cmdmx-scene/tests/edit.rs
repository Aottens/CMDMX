//! Pre-vis by hand: picking, the edit selection, moving on the grid, hanging on a bar, and the
//! unplaced row inside the room. `specs/modules/visualiser.md` VIS-30, VIS-37..39 (V3b).
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    drag_point, hang, pick, place_each, Deck, Drag, Item, Part, Scene, Selection, Stage,
    HANG_REACH, OWN_GRID,
};
use serde_json::{json, Value};

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];
/// From the audience towards the back.
const BACK: [f32; 3] = [0.0, 1.0, 0.0];

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

fn part(n: u32, fields: &str) -> Part {
    serde_json::from_str(&format!(r#"{{"id":"{}","name":"P{n}",{fields}}}"#, uuid(n))).unwrap()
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

fn assert_at(got: [f32; 3], want: [f32; 3]) {
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "at {got:?}, want {want:?}"
    );
}

fn fixture(id: u32, kind: &str, cells: u32, place: Option<Value>) -> Value {
    let mut f = json!({"id": id, "number": id, "name": "", "kind": kind, "cells": cells,
                       "parked": false, "universe": 1, "address": id});
    if let Some(p) = place {
        f["place"] = p;
    }
    f
}

fn scene_of(fixtures: Vec<Value>) -> Scene {
    let mut scene = Scene::new(Deck::default());
    let text = json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string();
    assert!(scene.apply(&text).changed);
    scene
}

fn deck() -> Part {
    part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":8,"depth":6,"height":0.6"#,
    )
}

fn truss(n: u32, x: f32, y: f32, z: f32, rot: f32, length: f32) -> Part {
    part(
        n,
        &format!(
            r#""kind":"Truss","at":{{"x":{x},"y":{y},"z":{z}}},"rot":{rot},"length":{length}"#
        ),
    )
}

// VIS-30: the unplaced row inside the room.

#[test]
fn vis_30_the_unplaced_row_stands_inside_the_room() {
    let fixtures = vec![
        fixture(1, "dimmer", 0, Some(json!({"x": 0, "y": 3, "z": 4.5}))),
        fixture(7, "dimmer", 0, None),
        fixture(8, "bar", 4, None),
    ];
    // Without a room the row stands 1 m behind the deepest deck (VIS-06, VIS-30).
    let mut scene = scene_of(fixtures.clone());
    scene.set_stage(&stage_of(&[deck()]));
    assert_at(scene.body(7).unwrap().at, [-0.25, 7.0, -0.6]);
    // Kerk's room: 16 × 20 m from 2 m in front of the stage, so its back wall is at y = 18.
    let room = part(
        2,
        r#""kind":"Room","at":{"x":0,"y":-2,"z":-0.6},"width":16,"depth":20,"height":4.5"#,
    );
    let mut scene = scene_of(fixtures);
    scene.set_stage(&stage_of(&[deck(), room]));
    assert_at(scene.body(7).unwrap().at, [-0.25, 17.0, -0.6]);
    let bar = scene.body(8).unwrap();
    assert!(close(bar.at[1], 17.0), "the bar too: {:?}", bar.at);
    assert!(
        bar.cells
            .iter()
            .all(|c| close(c.at[1], 17.0) && close(c.at[2], -0.6)),
        "its cells move with it"
    );
    assert_at(scene.body(1).unwrap().at, [0.0, 3.0, 4.5]);
}

// VIS-37: selecting.

#[test]
fn vis_37_the_nearest_of_two_wins() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, Some(json!({"x": 0, "y": 2, "z": 4}))),
        fixture(2, "dimmer", 0, Some(json!({"x": 0, "y": 4, "z": 4}))),
        // PLN-33: tilt 180 stands it on the deck (FIX-61: a body hangs from its place).
        fixture(
            3,
            "dimmer",
            0,
            Some(json!({"x": 1, "y": 1, "z": 0, "tilt": 180})),
        ),
    ]);
    let stage = stage_of(&[deck()]);
    assert_eq!(
        pick(&scene, &stage, [0.0, -10.0, 3.9], BACK),
        Some(Item::Fixture(1))
    );
    assert_eq!(
        pick(&scene, &stage, [0.0, 20.0, 3.9], [0.0, -1.0, 0.0]),
        Some(Item::Fixture(2)),
        "from behind, the other one is nearer"
    );
    // A fixture standing on the deck is nearer than the deck under it.
    assert_eq!(
        pick(&scene, &stage, [1.0, 1.0, 10.0], DOWN),
        Some(Item::Fixture(3))
    );
    assert_eq!(
        pick(&scene, &stage, [3.0, 3.0, 10.0], DOWN),
        Some(Item::Part(uuid(1))),
        "a part by its surface"
    );
}

#[test]
fn vis_37_a_click_on_a_cell_picks_its_fixture() {
    let scene = scene_of(vec![fixture(
        5,
        "bar",
        8,
        Some(json!({"x": 0, "y": 2, "z": 4, "cell_pitch": 0.1})),
    )]);
    // The cells run from x −0.35 to 0.35: the outer one is the bar's.
    assert_eq!(
        pick(&scene, &Stage::new(), [0.3, 2.0, 10.0], DOWN),
        Some(Item::Fixture(5))
    );
    assert_eq!(pick(&scene, &Stage::new(), [0.6, 2.0, 10.0], DOWN), None);
}

#[test]
fn vis_37_a_turned_fixture_is_picked_by_its_turned_box() {
    // A 1 m bar without cells, turned a quarter: it runs along y.
    let scene = scene_of(vec![fixture(
        6,
        "bar",
        0,
        Some(json!({"x": 0, "y": 0, "z": 4, "rot": 90})),
    )]);
    assert_eq!(
        pick(&scene, &Stage::new(), [0.0, 0.4, 10.0], DOWN),
        Some(Item::Fixture(6))
    );
    assert_eq!(pick(&scene, &Stage::new(), [0.4, 0.0, 10.0], DOWN), None);
}

/// A `.glb` whose one mesh spans glTF x −1 … 1, y (up) 0 … 2 and z −0.5 … 0.5.
fn glb() -> Vec<u8> {
    let mut text = json!({
        "asset": {"version": "2.0"},
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"componentType": 5126, "count": 3, "type": "VEC3",
                       "min": [-1.0, 0.0, -0.5], "max": [1.0, 2.0, 0.5]}]
    })
    .to_string()
    .into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() as u32;
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(total.to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out
}

#[test]
fn vis_37_a_mesh_is_picked_by_its_bounds() {
    let mesh = part(
        3,
        r#""kind":"Mesh","at":{"x":5,"y":0,"z":0},"file":"chair.glb","scale":2"#,
    );
    let mut stage = Stage::new();
    stage.add(mesh, Some(glb())).unwrap();
    let scene = Scene::new(Deck::default());
    // Scaled by 2 and stood up: x 3 … 7, y −1 … 1, z 0 … 4.
    assert_eq!(
        pick(&scene, &stage, [5.0, -10.0, 3.5], BACK),
        Some(Item::Part(uuid(3)))
    );
    assert_eq!(pick(&scene, &stage, [7.5, -10.0, 1.0], BACK), None);
    assert_eq!(pick(&scene, &stage, [5.0, -10.0, 4.5], BACK), None);
    // A Mesh still does not stop a beam (VIS-29).
    assert_eq!(stage.hit([5.0, -10.0, 1.0], BACK), None);
}

#[test]
fn vis_37_nothing_is_picked_where_nothing_is() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        Some(json!({"x": 0, "y": 2, "z": 4})),
    )]);
    assert_eq!(
        pick(&scene, &stage_of(&[deck()]), [50.0, 50.0, 10.0], DOWN),
        None
    );
}

#[test]
fn vis_37_a_click_selects_command_click_adds_or_removes_and_nothing_clears() {
    let (f, p) = (Item::Fixture(1), Item::Part(uuid(1)));
    let mut s = Selection::default();
    s.click(Some(f.clone()), false);
    assert_eq!(s.items(), std::slice::from_ref(&f));
    s.click(Some(p.clone()), false);
    assert_eq!(
        s.items(),
        std::slice::from_ref(&p),
        "a click selects only what it hits"
    );
    s.click(Some(f.clone()), true);
    assert_eq!(s.items(), [p.clone(), f.clone()], "⌘-click adds");
    assert!(s.contains(&f) && s.contains(&p));
    s.click(Some(p.clone()), true);
    assert_eq!(s.items(), std::slice::from_ref(&f), "⌘-click removes");
    s.click(None, true);
    assert_eq!(
        s.items(),
        std::slice::from_ref(&f),
        "⌘-click on nothing keeps"
    );
    s.click(None, false);
    assert!(s.items().is_empty(), "a click on nothing clears");
    s.click(Some(f), false);
    s.clear();
    assert!(s.items().is_empty(), "Esc clears");
}

// VIS-38: moving.

#[test]
fn vis_38_the_grid_is_the_shows_or_0_1_m_on_its_own() {
    let mut scene = Scene::new(Deck::default());
    assert!(close(scene.grid(), OWN_GRID) && close(OWN_GRID, 0.1));
    let snap = json!({"v": 1, "type": "snapshot", "fixtures": [],
                      "plan_settings": {"plan_grid": 0.25}});
    scene.apply(&snap.to_string());
    assert!(close(scene.grid(), 0.25), "{}", scene.grid());
    scene.apply(&json!({"v": 1, "type": "plan_settings", "plan_grid": 1.0}).to_string());
    assert!(close(scene.grid(), 1.0), "{}", scene.grid());
}

#[test]
fn vis_38_a_move_snaps_the_grabbed_item_to_the_grid() {
    let anchor = [0.3, 1.2, 4.5];
    let mut d = Drag::new(vec![Item::Fixture(1)], anchor, false);
    // Across the plane at its height: x and y snap, z stays.
    assert_at(d.to([0.62, 0.1, 0.7], Some(0.5)), [0.7, 0.3, 0.0]);
    assert_at(d.moved(), [0.7, 0.3, 0.0]);
    // ⌘ moves freely.
    assert_at(d.to([0.62, 0.1, 0.7], None), [0.62, 0.1, 0.0]);
    // ⌥: up and down only, on the height step (VIS-51).
    let mut d = Drag::new(vec![Item::Fixture(1)], anchor, true);
    assert_at(d.to([0.4, 0.4, 0.33], Some(0.5)), [0.0, 0.0, 0.35]);
}

#[test]
fn vis_38_one_drag_is_one_place_each_and_one_edit_each() {
    let scene = scene_of(vec![
        fixture(1, "dimmer", 0, Some(json!({"x": 1, "y": 1, "z": 0}))),
        fixture(2, "dimmer", 0, Some(json!({"x": 2, "y": 1, "z": 0}))),
        fixture(3, "dimmer", 0, Some(json!({"x": 3, "y": 1, "z": 0}))),
    ]);
    let boxed = part(
        4,
        r#""kind":"Box","at":{"x":-2,"y":1,"z":0},"width":1,"depth":1,"height":1"#,
    );
    let other = part(
        5,
        r#""kind":"Box","at":{"x":-4,"y":1,"z":0},"width":1,"depth":1,"height":1"#,
    );
    let mut stage = stage_of(&[deck(), boxed, other]);
    let items = vec![Item::Fixture(1), Item::Fixture(2), Item::Part(uuid(4))];
    let mut d = Drag::new(items, [1.0, 1.0, 0.0], false);
    for k in 1..=20 {
        d.to([0.1 * k as f32, 0.05 * k as f32, 0.0], Some(0.5));
    }
    let moves = d.release(&scene, &stage, true);
    assert_eq!(
        moves.places,
        vec![(1, [3.0, 2.0, 0.0]), (2, [4.0, 2.0, 0.0])]
    );
    assert_eq!(moves.parts.len(), 1, "only the selected part");
    assert_eq!(moves.parts[0].id, uuid(4));
    assert_at(
        [
            moves.parts[0].at.x,
            moves.parts[0].at.y,
            moves.parts[0].at.z,
        ],
        [0.0, 2.0, 0.0],
    );
    // The fixtures: one patch.place_each.
    let cmd: Value = serde_json::from_str(&place_each(&moves.places).unwrap()).unwrap();
    assert_eq!(
        cmd,
        json!({"v": 1, "cmd": "patch.place_each", "places": [
            {"id": 1, "x": 3.0, "y": 2.0, "z": 0.0}, {"id": 2, "x": 4.0, "y": 2.0, "z": 0.0}]})
    );
    // The parts: one undo step.
    let before = stage.parts().to_vec();
    stage
        .edit_each(moves.parts.into_iter().map(|p| (p, None)).collect())
        .unwrap();
    assert_ne!(stage.parts(), before.as_slice());
    assert!(stage.undo());
    assert_eq!(stage.parts(), before.as_slice(), "one step back");
}

#[test]
fn vis_38_a_drag_that_ends_where_it_began_sends_nothing() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        Some(json!({"x": 1, "y": 1, "z": 0})),
    )]);
    let stage = stage_of(&[deck()]);
    let mut d = Drag::new(
        vec![Item::Fixture(1), Item::Part(uuid(1))],
        [1.0, 1.0, 0.0],
        false,
    );
    d.to([0.1, -0.1, 0.0], Some(0.5));
    let moves = d.release(&scene, &stage, false);
    assert!(moves.places.is_empty() && moves.parts.is_empty());
    assert_eq!(place_each(&moves.places), None);
}

#[test]
fn vis_38_edit_each_changes_all_or_nothing() {
    let a = part(
        4,
        r#""kind":"Box","at":{"x":-2,"y":1,"z":0},"width":1,"depth":1,"height":1"#,
    );
    let mut stage = stage_of(&[deck(), a.clone()]);
    let before = stage.parts().to_vec();
    let mut moved = a.clone();
    moved.at.x = 0.0;
    let mut bad = deck();
    if let cmdmx_scene::Shape::Deck { width, .. } = &mut bad.shape {
        *width = 0.0;
    }
    assert!(stage
        .edit_each(vec![(moved.clone(), None), (bad, None)])
        .is_err());
    assert_eq!(
        stage.parts(),
        before.as_slice(),
        "a refused part keeps them all"
    );
    let stranger = part(
        9,
        r#""kind":"Box","at":{"x":0,"y":0,"z":0},"width":1,"depth":1,"height":1"#,
    );
    assert!(stage
        .edit_each(vec![(moved, None), (stranger, None)])
        .is_err());
    assert_eq!(stage.parts(), before.as_slice(), "an unknown id too");
}

// VIS-39: hanging on a bar.

#[test]
fn vis_39_a_fixture_released_near_a_truss_hangs_under_it() {
    let stage = stage_of(&[deck(), truss(2, 0.0, 2.0, 4.5, 0.0, 10.0)]);
    // The truss's bottom face: 4.5 − 0.29 / 2.
    let under = 4.5 - 0.29 / 2.0;
    assert_at(hang(&stage, [1.3, 2.2, 0.0]).unwrap(), [1.3, 2.0, under]);
    assert!(close(HANG_REACH, 0.3));
    assert_eq!(
        hang(&stage, [1.3, 2.31, 0.0]),
        None,
        "beyond 0.3 m from above"
    );
    // Past its end it hangs at the end.
    assert_at(hang(&stage, [5.2, 2.0, 0.0]).unwrap(), [5.0, 2.0, under]);
}

#[test]
fn vis_39_a_fixture_hangs_under_a_pipe() {
    let pipe = part(3, r#""kind":"Pipe","at":{"x":0,"y":5,"z":3},"length":4"#);
    let stage = stage_of(&[pipe]);
    assert_at(
        hang(&stage, [-1.0, 5.1, 1.0]).unwrap(),
        [-1.0, 5.0, 3.0 - 0.024],
    );
}

#[test]
fn vis_39_a_turned_truss_and_the_nearest_of_two() {
    // Turned a quarter: its axis runs along y.
    let stage = stage_of(&[truss(2, 3.0, 4.0, 4.5, 90.0, 6.0)]);
    assert_at(hang(&stage, [3.2, 5.0, 0.0]).unwrap(), [3.0, 5.0, 4.355]);
    let stage = stage_of(&[
        truss(2, 0.0, 2.0, 4.5, 0.0, 10.0),
        truss(3, 0.0, 2.4, 6.0, 0.0, 10.0),
    ]);
    assert_at(hang(&stage, [0.0, 2.25, 0.0]).unwrap(), [0.0, 2.4, 5.855]);
}

#[test]
fn vis_39_control_places_it_freely() {
    let scene = scene_of(vec![fixture(
        1,
        "dimmer",
        0,
        Some(json!({"x": 1, "y": 0.5, "z": 0})),
    )]);
    let stage = stage_of(&[deck(), truss(2, 0.0, 2.0, 4.5, 0.0, 10.0)]);
    let mut d = Drag::new(vec![Item::Fixture(1)], [1.0, 0.5, 0.0], false);
    d.to([0.0, 1.5, 0.0], Some(0.5));
    let hung = d.release(&scene, &stage, false).places;
    assert_eq!(hung.len(), 1);
    assert_eq!(hung[0].0, 1);
    assert_at(hung[0].1, [1.0, 2.0, 4.355]);
    let free = d.release(&scene, &stage, true).places;
    assert_eq!(free, vec![(1, [1.0, 2.0, 0.0])], "⌃ places it freely");
}

/// FIX-61: the place is where a lamp hangs from, so one hung on a bar hangs below it, its lens at the bottom.
#[test]
fn vis_39_a_lamp_hung_on_a_truss_hangs_below_it() {
    let stage = stage_of(&[truss(2, 0.0, 2.0, 4.5, 0.0, 10.0)]);
    let at = hang(&stage, [1.3, 2.2, 0.0]).unwrap();
    for kind in ["mover", "wash", "bar", "dimmer", "other"] {
        let place = json!({"x": at[0], "y": at[1], "z": at[2]});
        let scene = scene_of(vec![fixture(1, kind, 0, Some(place))]);
        let b = scene.body(1).unwrap();
        let (lo, hi) = b.extent();
        assert!(close(hi[2], 0.0), "{kind}: its top at the place, {hi:?}");
        assert!(lo[2] < -0.05, "{kind}: its body below the place, {lo:?}");
        assert_at(b.lens_at(b.at), [at[0], at[1], at[2] + lo[2]]);
    }
}

/// FIX-61: a turned lamp hangs from its place too: its lens lies along its rest beam, the body's depth away.
#[test]
fn vis_18_a_hung_lamp_s_lens_lies_along_its_rest_beam_below_its_place() {
    // PLN-33's front-truss par: rot 0, tilt 45 aims down and to the back.
    let place = json!({"x": 0, "y": 0, "z": 4, "tilt": 45});
    let scene = scene_of(vec![fixture(1, "dimmer", 0, Some(place))]);
    let b = scene.body(1).unwrap();
    let s = -b.extent().0[2] / 2f32.sqrt();
    assert_at(b.lens_at(b.at), [0.0, s, 4.0 - s]);
    // A cell's lens lies as far below the cell.
    let place = json!({"x": 0, "y": 0, "z": 4, "cell_pitch": 0.1});
    let scene = scene_of(vec![fixture(2, "bar", 4, Some(place))]);
    let b = scene.body(2).unwrap();
    let c = b.cells[0].at;
    assert_at(b.lens_at(c), [c[0], c[1], c[2] + b.extent().0[2]]);
}

/// FIX-61 leaves VIS-06 as it was: the unplaced row stands on the floor on its lenses.
#[test]
fn vis_06_the_unplaced_row_still_stands_on_the_floor() {
    let scene = scene_of(vec![fixture(1, "dimmer", 0, None)]);
    let b = scene.body(1).unwrap();
    assert!(!b.placed);
    assert!(close(b.extent().0[2], 0.0), "its foot on the floor");
    assert_at(b.lens_at(b.at), b.at);
}

// VIS-38: the pointer on the drag's plane, and the move drawn as it goes.

fn unit(v: [f32; 3]) -> [f32; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / n)
}

#[test]
fn vis_38_the_pointer_moves_on_the_plane_at_the_items_height() {
    let anchor = [0.0, 0.0, 1.0];
    // Across: the ray meets the level plane through the anchor.
    let p = drag_point([0.0, -10.0, 6.0], unit([0.0, 1.0, -0.5]), anchor, false).unwrap();
    assert_at(p, [0.0, 0.0, 1.0]);
    assert_eq!(
        drag_point([0.0, -10.0, 6.0], unit([0.0, 1.0, 0.5]), anchor, false),
        None,
        "a ray that never comes down to it"
    );
    // ⌥: the upright plane through the anchor that faces the camera; z is the height there.
    let p = drag_point([0.0, -10.0, 1.0], unit([0.0, 1.0, 0.1]), anchor, true).unwrap();
    assert_at(p, [0.0, 0.0, 2.0]);
    assert_eq!(
        drag_point([0.0, -10.0, 1.0], DOWN, anchor, true),
        None,
        "straight down has no upright plane facing it"
    );
}

#[test]
fn vis_38_the_move_is_drawn_as_it_goes() {
    let mut scene = scene_of(vec![
        fixture(
            5,
            "bar",
            4,
            Some(json!({"x": 0, "y": 2, "z": 4, "cell_pitch": 0.5})),
        ),
        fixture(6, "dimmer", 0, None),
    ]);
    let cells: Vec<[f32; 3]> = scene.body(5).unwrap().cells.iter().map(|c| c.at).collect();
    scene.preview(&[(5, [1.0, 2.5, 4.0]), (6, [3.0, 3.0, 4.355])]);
    let bar = scene.body(5).unwrap();
    assert_at(bar.at, [1.0, 2.5, 4.0]);
    for (c, was) in bar.cells.iter().zip(cells) {
        assert_at(c.at, [was[0] + 1.0, was[1] + 0.5, was[2]]);
    }
    assert_at(scene.body(6).unwrap().at, [3.0, 3.0, 4.355]);
}
