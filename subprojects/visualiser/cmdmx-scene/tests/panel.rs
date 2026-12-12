//! Numbers by hand and parts from buttons: the panel's rows, the command a typed field makes,
//! the buttons' defaults and removing parts. `specs/modules/visualiser.md` VIS-40, VIS-41 (V3b).
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    landing, new_part, panel, typed, Deck, Item, Part, Scene, Shape, Stage, ADDABLE,
};
use serde_json::{json, Value};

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

fn fixture(id: u32, name: &str, place: Option<Value>) -> Value {
    let mut f = json!({"id": id, "number": id + 100, "name": name, "kind": "wash", "cells": 0,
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

/// Two pars on the front truss, same height, side by side, the second turned.
fn two_pars() -> Scene {
    scene_of(vec![
        fixture(1, "Par L", Some(json!({"x": -2, "y": 0, "z": 4.355}))),
        fixture(
            2,
            "Par R",
            Some(json!({"x": 2, "y": 0, "z": 4.355, "rot": 90})),
        ),
    ])
}

fn deck(n: u32, x: f32, height: f32) -> Part {
    part(
        n,
        &format!(
            r#""kind":"Deck","at":{{"x":{x},"y":0,"z":-0.6}},"width":2,"depth":2,"height":{height}"#
        ),
    )
}

fn truss(n: u32) -> Part {
    part(
        n,
        r##""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10,"colour":"#202020""##,
    )
}

fn value<'a>(rows: &'a [cmdmx_scene::Row], field: &str) -> &'a Option<String> {
    &(rows.iter().find(|r| r.field == field))
        .unwrap_or_else(|| panic!("no row {field} in {rows:?}"))
        .value
}

fn fields(rows: &[cmdmx_scene::Row]) -> Vec<&str> {
    rows.iter().map(|r| r.field).collect()
}

fn command(s: &Option<String>) -> Value {
    serde_json::from_str(s.as_deref().expect("a patch.place")).unwrap()
}

// VIS-40: the panel's rows.

#[test]
fn vis_40_a_fixture_shows_its_number_name_and_place() {
    let scene = two_pars();
    let p = panel(Some(&scene), &Stage::new(), &[Item::Fixture(1)]).unwrap();
    assert_eq!(p.title, "101 Par L");
    assert_eq!(fields(&p.rows), ["x", "y", "z", "rot", "tilt", "roll"]);
    assert_eq!(value(&p.rows, "x").as_deref(), Some("-2"));
    assert_eq!(value(&p.rows, "z").as_deref(), Some("4.355"));
    assert_eq!(value(&p.rows, "rot").as_deref(), Some("0"));
}

#[test]
fn vis_40_a_part_shows_its_name_numbers_at_turns_and_colour() {
    let stage = stage_of(&[truss(1)]);
    let p = panel(None, &stage, &[Item::Part(uuid(1))]).unwrap();
    assert_eq!(p.title, "P1");
    assert_eq!(
        fields(&p.rows),
        ["name", "length", "size", "x", "y", "z", "rot", "tilt", "roll", "colour"]
    );
    assert_eq!(value(&p.rows, "length").as_deref(), Some("10"));
    assert_eq!(
        value(&p.rows, "size").as_deref(),
        Some("0.29"),
        "the default shows"
    );
    assert_eq!(value(&p.rows, "z").as_deref(), Some("4.5"));
    assert_eq!(value(&p.rows, "colour").as_deref(), Some("#202020"));
}

#[test]
fn vis_40_a_field_the_selection_does_not_share_shows_a_dash() {
    let scene = two_pars();
    let both = [Item::Fixture(1), Item::Fixture(2)];
    let p = panel(Some(&scene), &Stage::new(), &both).unwrap();
    assert_eq!(p.title, "2 fixtures");
    assert_eq!(value(&p.rows, "z").as_deref(), Some("4.355"), "shared");
    assert_eq!(value(&p.rows, "x"), &None, "not shared: —");
    assert_eq!(value(&p.rows, "rot"), &None);
    // Two decks of different heights: the kind's numbers too.
    let stage = stage_of(&[deck(1, -3.0, 0.6), deck(2, 3.0, 1.0)]);
    let decks = [Item::Part(uuid(1)), Item::Part(uuid(2))];
    let p = panel(None, &stage, &decks).unwrap();
    assert_eq!(value(&p.rows, "width").as_deref(), Some("2"));
    assert_eq!(value(&p.rows, "height"), &None);
    assert_eq!(value(&p.rows, "name"), &None);
    assert_eq!(cmdmx_scene::NOT_SHARED, "—");
}

#[test]
fn vis_40_parts_of_two_kinds_show_only_what_both_have() {
    let stage = stage_of(&[deck(1, 0.0, 0.6), truss(2)]);
    let both = [Item::Part(uuid(1)), Item::Part(uuid(2))];
    let p = panel(None, &stage, &both).unwrap();
    assert_eq!(
        fields(&p.rows),
        ["name", "x", "y", "z", "rot", "tilt", "roll", "colour"]
    );
}

#[test]
fn vis_40_fixtures_and_parts_together_show_the_place_only() {
    let scene = two_pars();
    let stage = stage_of(&[truss(1)]);
    let mixed = [Item::Fixture(1), Item::Part(uuid(1))];
    let p = panel(Some(&scene), &stage, &mixed).unwrap();
    assert_eq!(p.title, "1 fixture, 1 part");
    assert_eq!(fields(&p.rows), ["x", "y", "z", "rot", "tilt", "roll"]);
    assert_eq!(
        value(&p.rows, "y").as_deref(),
        Some("0"),
        "fixture y and part at.y"
    );
}

#[test]
fn vis_40_nothing_selected_shows_no_panel() {
    assert!(panel(None, &Stage::new(), &[]).is_none());
}

// VIS-40: the command a field makes.

#[test]
fn vis_40_a_fixture_field_is_one_patch_place_on_every_selected_fixture() {
    let scene = two_pars();
    let both = [Item::Fixture(1), Item::Fixture(2)];
    let t = typed(Some(&scene), &Stage::new(), &both, "z", "5.2").unwrap();
    assert_eq!(
        command(&t.place),
        json!({"v": 1, "cmd": "patch.place", "ids": [1, 2], "z": 5.2}),
        "PLN-03: one command, only that field"
    );
    assert!(t.parts.is_empty());
    let t = typed(Some(&scene), &Stage::new(), &both, "tilt", " -30 ").unwrap();
    assert_eq!(command(&t.place)["tilt"], json!(-30.0));
}

#[test]
fn vis_40_a_part_field_is_one_edit_each_of_the_selected_parts() {
    let stage = stage_of(&[deck(1, -3.0, 0.6), deck(2, 3.0, 1.0)]);
    let decks = [Item::Part(uuid(1)), Item::Part(uuid(2))];
    let t = typed(None, &stage, &decks, "height", "0.4").unwrap();
    assert_eq!(t.place, None);
    assert_eq!(t.parts.len(), 2);
    for (got, was) in t.parts.iter().zip(stage.parts()) {
        assert_eq!(got.id, was.id);
        assert_eq!(got.at, was.at, "the rest stays");
        assert!(matches!(got.shape, Shape::Deck { height, .. } if height == 0.4));
    }
    let t = typed(None, &stage, &decks, "x", "1.5").unwrap();
    assert_eq!((t.parts[0].at.x, t.parts[1].at.x), (1.5, 1.5), "x is at.x");
    let t = typed(None, &stage, &decks[..1], "name", "Drum riser").unwrap();
    assert_eq!(t.parts[0].name, "Drum riser");
    let t = typed(None, &stage, &decks[..1], "colour", "#80a0ff").unwrap();
    assert_eq!(t.parts[0].colour.as_deref(), Some("#80a0ff"));
    let t = typed(None, &stage, &decks[..1], "colour", "").unwrap();
    assert_eq!(t.parts[0].colour, None, "empty clears the colour");
}

#[test]
fn vis_40_a_mixed_selection_sends_both() {
    let scene = two_pars();
    let stage = stage_of(&[truss(1)]);
    let mixed = [Item::Fixture(2), Item::Part(uuid(1))];
    let t = typed(Some(&scene), &stage, &mixed, "y", "3").unwrap();
    assert_eq!(
        command(&t.place),
        json!({"v": 1, "cmd": "patch.place", "ids": [2], "y": 3.0})
    );
    assert_eq!(t.parts.len(), 1);
    assert_eq!(t.parts[0].at.y, 3.0);
}

#[test]
fn vis_40_a_refused_value_gives_the_reason() {
    let scene = two_pars();
    let one = [Item::Fixture(1)];
    let e = typed(Some(&scene), &Stage::new(), &one, "x", "abc").unwrap_err();
    assert!(e.contains("not a number"), "{e}");
    let stage = stage_of(&[deck(1, 0.0, 0.6)]);
    let d = [Item::Part(uuid(1))];
    let e = typed(None, &stage, &d, "colour", "red").unwrap_err();
    assert!(e.contains("#rrggbb"), "{e}");
    let e = typed(None, &stage, &d, "length", "3").unwrap_err();
    assert!(e.contains("length"), "a deck has no length: {e}");
    // A number VIS-26 refuses comes back from the stage, which then changes nothing.
    let t = typed(None, &stage, &d, "width", "0").unwrap();
    let mut s = stage.clone();
    let e = s
        .edit_each(t.parts.into_iter().map(|p| (p, None)).collect())
        .unwrap_err();
    assert!(e.contains("width"), "{e}");
    assert_eq!(s.parts(), stage.parts(), "so the field goes back");
}

// VIS-41: the buttons.

#[test]
fn vis_41_each_button_adds_its_default_which_passes_vis_26() {
    assert_eq!(
        ADDABLE,
        ["Room", "Deck", "Box", "Stairs", "Screen", "LED wall", "Truss", "Pipe"]
    );
    let want = [
        r#""kind":"Room","width":20.0,"depth":15.0,"height":6.0"#,
        r#""kind":"Deck","width":2.0,"depth":2.0,"height":0.6"#,
        r#""kind":"Box","width":1.0,"depth":1.0,"height":1.0"#,
        r#""kind":"Stairs","width":1.0,"depth":1.0,"height":0.6,"steps":4"#,
        r#""kind":"Screen","width":4.0,"height":2.25"#,
        r#""kind":"LedWall","width":3.0,"height":2.0"#,
        r#""kind":"Truss","length":3.0"#,
        r#""kind":"Pipe","length":3.0"#,
    ];
    for (label, shape) in ADDABLE.iter().zip(want) {
        let p = new_part(label, uuid(9), [0.0, 0.0, 0.0]).unwrap();
        p.check(None).unwrap_or_else(|e| panic!("{label}: {e}"));
        let json = serde_json::to_string(&p.shape).unwrap();
        assert_eq!(json, format!("{{{shape}}}"), "{label}");
        assert_eq!(p.id, uuid(9));
        assert_eq!(p.name, *label);
    }
    assert!(new_part("Blimp", uuid(9), [0.0; 3]).is_none());
}

#[test]
fn vis_41_a_new_part_stands_centred_where_it_lands_and_a_bar_hangs_at_4_m() {
    let deck = new_part("Deck", uuid(1), [1.0, 3.0, 0.0]).unwrap();
    assert_eq!(
        (deck.at.x, deck.at.y, deck.at.z),
        (1.0, 2.0, 0.0),
        "its middle on the point"
    );
    let screen = new_part("Screen", uuid(2), [1.0, 3.0, 0.0]).unwrap();
    assert_eq!(
        (screen.at.x, screen.at.y),
        (1.0, 3.0),
        "upright, at the point"
    );
    let truss = new_part("Truss", uuid(3), [1.0, 3.0, -0.6]).unwrap();
    assert_eq!((truss.at.x, truss.at.y, truss.at.z), (1.0, 3.0, 4.0));
    let pipe = new_part("Pipe", uuid(4), [1.0, 3.0, 0.0]).unwrap();
    assert_eq!(pipe.at.z, 4.0);
}

#[test]
fn vis_41_the_middle_of_the_view_lands_on_the_deck_or_the_floor() {
    let stage = stage_of(&[part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":10,"depth":5,"height":0.6"#,
    )]);
    let down = [0.0, 0.6, -0.8];
    // From above the deck: its top.
    let at = landing(&stage, [0.0, -4.0, 8.0], down);
    assert!(
        (at[2] - 0.0).abs() < 1e-4 && (at[1] - 2.0).abs() < 1e-3,
        "{at:?}"
    );
    // In front of the deck: the floor under it.
    let at = landing(&stage, [0.0, -14.0, 7.4], down);
    assert!((at[2] + 0.6).abs() < 1e-4 && at[1] < 0.0, "{at:?}");
    // Looking up: the deck's front middle.
    assert_eq!(
        landing(&stage, [0.0, -5.0, 1.0], [0.0, 0.0, 1.0]),
        [0.0, 0.0, 0.0]
    );
}

// VIS-41: ⌫.

#[test]
fn vis_41_remove_each_is_one_undo_step() {
    let mut stage = stage_of(&[deck(1, -3.0, 0.6), deck(2, 3.0, 0.6), truss(3)]);
    let before = stage.parts().to_vec();
    stage.remove_each(&[uuid(1), uuid(3)]).unwrap();
    let left: Vec<_> = stage.parts().iter().map(|p| p.id.clone()).collect();
    assert_eq!(left, [uuid(2)]);
    assert!(stage.undo());
    assert_eq!(stage.parts(), before, "one step brings both back");
}

#[test]
fn vis_41_remove_each_refuses_the_whole_list() {
    let mut stage = stage_of(&[deck(1, -3.0, 0.6)]);
    let before = stage.parts().to_vec();
    let e = stage.remove_each(&[uuid(1), uuid(7)]).unwrap_err();
    assert!(e.contains(&uuid(7)), "{e}");
    assert!(
        stage.remove_each(&[]).is_err(),
        "nothing to remove is no step"
    );
    assert_eq!(stage.parts(), before);
    stage.undo();
    assert!(stage.parts().is_empty(), "the only step was the add");
}
