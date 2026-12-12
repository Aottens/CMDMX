//! The scene from the daemon's JSON: `specs/modules/visualiser.md` VIS-04..09.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{Deck, Fault, Kind, Light, Scene, WARM_WHITE};
use serde_json::{json, Value};

/// The Demo show's snapshot from a real daemon, with 101..104 and 201 placed and 306 parked.
const DEMO: &str = include_str!("data/demo-snapshot-placed.json");

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn at(scene: &Scene, id: u32) -> [f32; 3] {
    scene.body(id).unwrap_or_else(|| panic!("no body {id}")).at
}

fn assert_at(got: [f32; 3], want: [f32; 3]) {
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "at {got:?}, want {want:?}"
    );
}

fn fixture(id: u32, number: u32, kind: &str, cells: u32, place: Option<Value>) -> Value {
    let mut f = json!({"id": id, "number": number, "name": "", "kind": kind, "cells": cells,
                       "parked": false, "universe": 1, "address": id});
    if let Some(p) = place {
        f["place"] = p;
    }
    f
}

fn snapshot(fixtures: Vec<Value>, output: Vec<Value>) -> String {
    json!({"v": 1, "type": "snapshot", "faders_per_page": 8, "fixtures": fixtures, "output": output})
        .to_string()
}

fn fixtures_delta(fixtures: Vec<Value>) -> String {
    json!({"v": 1, "type": "fixtures", "fixtures": fixtures}).to_string()
}

fn output(entries: Vec<Value>) -> String {
    json!({"v": 1, "type": "output", "fixtures": entries}).to_string()
}

fn loaded(text: &str) -> Scene {
    let mut scene = Scene::new(Deck::default());
    let applied = scene.apply(text);
    assert!(applied.changed, "the snapshot changed nothing");
    assert_eq!(applied.faults, vec![], "faults in a good snapshot");
    scene
}

// VIS-05: a body per patched fixture.

#[test]
fn vis_05_the_demo_rig_has_one_body_per_unparked_fixture_at_its_place() {
    let scene = loaded(DEMO);
    let demo: Value = serde_json::from_str(DEMO).unwrap();
    let unparked: Vec<u64> = (demo["fixtures"].as_array().unwrap().iter())
        .filter(|f| f["parked"] == false)
        .map(|f| f["id"].as_u64().unwrap())
        .collect();
    assert_eq!(scene.bodies.len(), unparked.len());
    assert_eq!(scene.bodies.len(), 37, "38 in the Demo, 306 parked");
    assert!(scene.body(306).is_none(), "a parked fixture has no body");
    let numbers: Vec<u32> = scene.bodies.iter().map(|b| b.number).collect();
    let mut sorted = numbers.clone();
    sorted.sort();
    assert_eq!(numbers, sorted, "bodies in number order");

    let mover = scene.body(101).unwrap();
    assert_eq!(mover.kind, Kind::Mover);
    assert!(mover.placed);
    assert_at(mover.at, [-3.0, 3.0, 4.5]);
    assert_at(at(&scene, 104), [3.0, 3.0, 4.5]);
    let wash = scene.body(201).unwrap();
    assert_eq!(wash.kind, Kind::Wash);
    assert_at(wash.at, [0.0, 7.5, 5.0]);
    assert!(close(wash.rot, 90.0));
    let dimmer = scene.body(1).unwrap();
    assert_eq!(dimmer.kind, Kind::Dimmer);
    assert!(!dimmer.placed);
    assert!(dimmer.cells.is_empty());
}

#[test]
fn vis_05_each_kind_on_the_wire_is_its_kind() {
    let kinds = ["mover", "wash", "bar", "dimmer", "other"];
    let fixtures = (kinds.iter().enumerate())
        .map(|(n, k)| fixture(n as u32 + 1, n as u32 + 1, k, 0, None))
        .collect();
    let scene = loaded(&snapshot(fixtures, vec![]));
    let got: Vec<Kind> = scene.bodies.iter().map(|b| b.kind).collect();
    assert_eq!(
        got,
        vec![
            Kind::Mover,
            Kind::Wash,
            Kind::Bar,
            Kind::Dimmer,
            Kind::Other
        ]
    );
}

#[test]
fn vis_05_a_fixtures_delta_adds_moves_renumbers_and_removes_bodies() {
    let place = |x: f32, y: f32| Some(json!({"x": x, "y": y, "z": 4.0, "rot": 0.0}));
    let mut scene = loaded(&snapshot(
        vec![
            fixture(1, 1, "wash", 0, place(-1.0, 2.0)),
            fixture(2, 2, "wash", 0, place(1.0, 2.0)),
        ],
        vec![json!({"id": 1, "i": 0.5, "rgb": [1.0, 0.0, 0.0]})],
    ));
    let applied = scene.apply(&fixtures_delta(vec![
        fixture(1, 11, "wash", 0, place(-2.0, 3.0)),
        fixture(3, 3, "mover", 0, place(0.0, 1.0)),
    ]));
    assert!(applied.changed);
    assert_eq!(applied.faults, vec![]);
    assert!(scene.body(2).is_none(), "removed");
    assert_eq!(scene.body(3).unwrap().kind, Kind::Mover, "added");
    let moved = scene.body(1).unwrap();
    assert_at(moved.at, [-2.0, 3.0, 4.0]);
    assert_eq!(moved.number, 11, "renumbered");
    assert!(close(moved.light.i, 0.5), "a patch change keeps the light");
    let ids: Vec<u32> = scene.bodies.iter().map(|b| b.id).collect();
    assert_eq!(ids, vec![3, 1], "number order: 3, then 11");
}

#[test]
fn vis_05_parking_a_fixture_takes_its_body_away() {
    let mut scene = loaded(&snapshot(vec![fixture(1, 1, "dimmer", 0, None)], vec![]));
    let mut parked = fixture(1, 1, "dimmer", 0, None);
    parked["parked"] = json!(true);
    assert!(scene.apply(&fixtures_delta(vec![parked])).changed);
    assert!(scene.bodies.is_empty());
}

#[test]
fn vis_05_a_new_snapshot_replaces_the_scene_whole() {
    let mut scene = loaded(&snapshot(
        vec![fixture(1, 1, "dimmer", 0, None)],
        vec![json!({"id": 1, "i": 1.0, "rgb": null})],
    ));
    scene.apply(&snapshot(vec![fixture(2, 2, "wash", 0, None)], vec![]));
    assert!(scene.body(1).is_none());
    assert!(
        !scene.body(2).unwrap().light.is_lit(),
        "no output entry: dark"
    );
}

// VIS-06: unplaced fixtures in a row.

#[test]
fn vis_06_unplaced_fixtures_stand_in_number_order_behind_the_deck() {
    // Ids differ from numbers on purpose: the row follows the numbers.
    let scene = loaded(&snapshot(
        vec![
            fixture(1, 9, "dimmer", 0, None),
            fixture(2, 3, "dimmer", 0, None),
            fixture(3, 5, "dimmer", 0, None),
            fixture(
                4,
                1,
                "wash",
                0,
                Some(json!({"x": 0.0, "y": 2.0, "z": 5.0, "rot": 0.0})),
            ),
        ],
        vec![],
    ));
    // Deepest placed y is 2, the deck is 6 deep: the row stands at 6 + 1, on the room floor.
    assert_at(at(&scene, 2), [-0.5, 7.0, -0.6]);
    assert_at(at(&scene, 3), [0.0, 7.0, -0.6]);
    assert_at(at(&scene, 1), [0.5, 7.0, -0.6]);
    assert!(!scene.body(2).unwrap().placed);
    assert!(close(scene.body(2).unwrap().rot, 0.0));
}

#[test]
fn vis_06_a_fixture_placed_beyond_the_deck_pushes_the_row_back() {
    let scene = loaded(DEMO);
    // 201 hangs at y 7.5, deeper than the 6 m deck: the row stands at 8.5.
    let row: Vec<_> = scene.bodies.iter().filter(|b| !b.placed).collect();
    assert_eq!(row.len(), 32);
    for b in &row {
        assert!(close(b.at[1], 8.5) && close(b.at[2], -0.6), "{b:?}");
    }
    assert!(close(row[0].at[0], -7.75), "32 bodies, 0.5 apart, centred");
    assert!(close(row[31].at[0], 7.75));
}

#[test]
fn vis_06_placing_one_moves_it_and_closes_the_row() {
    let mut scene = loaded(&snapshot(
        vec![
            fixture(1, 1, "dimmer", 0, None),
            fixture(2, 2, "dimmer", 0, None),
            fixture(3, 3, "dimmer", 0, None),
        ],
        vec![],
    ));
    scene.apply(&fixtures_delta(vec![
        fixture(1, 1, "dimmer", 0, None),
        fixture(
            2,
            2,
            "dimmer",
            0,
            Some(json!({"x": 1.0, "y": 1.0, "z": 4.0, "rot": 0.0})),
        ),
        fixture(3, 3, "dimmer", 0, None),
    ]));
    assert_at(at(&scene, 2), [1.0, 1.0, 4.0]);
    assert_at(at(&scene, 1), [-0.25, 7.0, -0.6]);
    assert_at(at(&scene, 3), [0.25, 7.0, -0.6]);
}

// VIS-07: the stage from two numbers.

#[test]
fn vis_07_the_deck_defaults_to_8_by_6_and_0_6_high() {
    assert_eq!(Deck::from_flags(None, None), Ok(Deck::default()));
    assert_eq!(
        Deck::default(),
        Deck {
            width: 8.0,
            depth: 6.0,
            height: 0.6
        }
    );
}

#[test]
fn vis_07_the_deck_from_its_flags() {
    assert_eq!(
        Deck::from_flags(Some("10x5"), Some("1.2")),
        Ok(Deck {
            width: 10.0,
            depth: 5.0,
            height: 1.2
        })
    );
    assert_eq!(
        Deck::from_flags(Some("12.5x4"), None),
        Ok(Deck {
            width: 12.5,
            depth: 4.0,
            height: 0.6
        })
    );
    // The edges of the ranges are in.
    assert!(Deck::from_flags(Some("1x100"), Some("0")).is_ok());
    assert!(Deck::from_flags(Some("100x1"), Some("5")).is_ok());
}

#[test]
fn vis_07_out_of_range_or_unreadable_values_are_refused_with_a_message() {
    for deck in [
        "0.5x6", "8x101", "8", "axb", "8x", "x6", "8x6x2", "-8x6", "NaNx6",
    ] {
        let err = Deck::from_flags(Some(deck), None).unwrap_err();
        assert!(err.contains("--deck"), "{deck}: {err}");
    }
    for height in ["-1", "5.1", "x", "inf"] {
        let err = Deck::from_flags(None, Some(height)).unwrap_err();
        assert!(err.contains("--deck-height"), "{height}: {err}");
    }
}

#[test]
fn vis_07_the_scene_carries_its_deck_and_moves_the_row_with_it() {
    let deck = Deck::from_flags(Some("10x9"), Some("1")).unwrap();
    let mut scene = Scene::new(deck);
    scene.apply(&snapshot(vec![fixture(1, 1, "dimmer", 0, None)], vec![]));
    assert_eq!(scene.deck, deck);
    assert_at(at(&scene, 1), [0.0, 10.0, -1.0]);
}

// VIS-08: cells per cell.

fn bar(rot: f32, pitch: Option<f32>) -> Scene {
    let mut place = json!({"x": 1.0, "y": 2.0, "z": 3.0, "rot": rot});
    if let Some(p) = pitch {
        place["cell_pitch"] = json!(p);
    }
    loaded(&snapshot(
        vec![fixture(5, 5, "bar", 4, Some(place))],
        vec![],
    ))
}

fn cells(scene: &Scene) -> Vec<[f32; 3]> {
    scene.body(5).unwrap().cells.iter().map(|c| c.at).collect()
}

#[test]
fn vis_08_a_four_cell_bar_at_rot_0_has_cell_1_at_the_left() {
    let got = cells(&bar(0.0, None));
    assert_eq!(got.len(), 4);
    for (cell, x) in got.into_iter().zip([0.85, 0.95, 1.05, 1.15]) {
        assert_at(cell, [x, 2.0, 3.0]);
    }
}

#[test]
fn vis_08_at_rot_90_the_cells_turn_clockwise_seen_from_above() {
    // PLN-27 (cmdmx-core `Place::cell_xy`): x + offset·cos(rot), y − offset·sin(rot).
    let got = cells(&bar(90.0, Some(0.5)));
    for (cell, y) in got.into_iter().zip([2.75, 2.25, 1.75, 1.25]) {
        assert_at(cell, [1.0, y, 3.0]);
    }
}

#[test]
fn vis_08_an_unplaced_bar_has_its_cells_around_its_spot_in_the_row() {
    let scene = loaded(&snapshot(vec![fixture(5, 5, "bar", 2, None)], vec![]));
    let got = cells(&scene);
    assert_at(got[0], [-0.05, 7.0, -0.6]);
    assert_at(got[1], [0.05, 7.0, -0.6]);
}

// VIS-09: live light.

fn lit_rig() -> Scene {
    loaded(&snapshot(
        vec![
            fixture(1, 1, "dimmer", 0, None),
            fixture(2, 2, "bar", 4, None),
        ],
        vec![
            json!({"id": 1, "i": 0.0, "rgb": null, "source": null, "tracked": false, "effect": false}),
        ],
    ))
}

#[test]
fn vis_09_an_output_delta_lights_a_body() {
    let mut scene = lit_rig();
    assert!(!scene.body(1).unwrap().light.is_lit());
    let applied = scene.apply(&output(vec![
        json!({"id": 1, "i": 0.5, "rgb": [1.0, 0.0, 0.0], "source": "Programmer", "tracked": false, "effect": false}),
    ]));
    assert!(applied.changed);
    let light = scene.body(1).unwrap().light;
    assert!(light.is_lit());
    assert_eq!(
        light,
        Light {
            i: 0.5,
            rgb: [1.0, 0.0, 0.0]
        }
    );
    assert_eq!(light.beam(), [0.5, 0.0, 0.0]);
}

#[test]
fn vis_09_a_cell_entry_lights_that_cell_only() {
    let mut scene = lit_rig();
    scene.apply(&output(vec![
        json!({"id": "2.3", "i": 1.0, "rgb": [0.0, 0.0, 1.0]}),
    ]));
    let body = scene.body(2).unwrap();
    assert!(!body.light.is_lit(), "the fixture's own light stays");
    let lit: Vec<bool> = body.cells.iter().map(|c| c.light.is_lit()).collect();
    assert_eq!(lit, vec![false, false, true, false], "cell 3 is the third");
    assert_eq!(body.cells[2].light.beam(), [0.0, 0.0, 1.0]);
}

#[test]
fn vis_09_null_colour_is_warm_white() {
    let mut scene = lit_rig();
    scene.apply(&output(vec![json!({"id": 1, "i": 0.5, "rgb": null})]));
    let light = scene.body(1).unwrap().light;
    assert_eq!(light.rgb, WARM_WHITE);
    assert_eq!(
        light.beam(),
        [
            WARM_WHITE[0] * 0.5,
            WARM_WHITE[1] * 0.5,
            WARM_WHITE[2] * 0.5
        ]
    );
}

#[test]
fn vis_09_at_zero_there_is_no_beam() {
    let mut scene = lit_rig();
    scene.apply(&output(vec![
        json!({"id": 1, "i": 1.0, "rgb": [1.0, 1.0, 1.0]}),
    ]));
    scene.apply(&output(vec![
        json!({"id": 1, "i": 0.0, "rgb": [1.0, 1.0, 1.0]}),
    ]));
    let light = scene.body(1).unwrap().light;
    assert!(!light.is_lit());
    assert_eq!(light.beam(), [0.0, 0.0, 0.0]);
}

#[test]
fn vis_09_the_snapshot_lights_bodies_and_the_latest_value_wins() {
    let mut scene = loaded(&snapshot(
        vec![fixture(1, 1, "dimmer", 0, None)],
        vec![json!({"id": 1, "i": 0.25, "rgb": null})],
    ));
    assert!(close(scene.body(1).unwrap().light.i, 0.25));
    for i in [0.3, 0.9, 0.6] {
        scene.apply(&output(vec![json!({"id": 1, "i": i, "rgb": null})]));
    }
    assert!(close(scene.body(1).unwrap().light.i, 0.6));
}

// VIS-04: bad input never stops it.

#[test]
fn vis_04_garbage_is_unreadable_and_changes_nothing() {
    let mut scene = lit_rig();
    let before = scene.clone();
    for text in ["not json", "[1, 2]", "{\"v\": 1}", "", "{\"type\": 5}"] {
        let applied = scene.apply(text);
        assert_eq!(applied.faults, vec![Fault::Unreadable], "{text:?}");
        assert!(!applied.changed, "{text:?}");
        assert_eq!(scene, before, "{text:?}");
    }
}

#[test]
fn vis_04_a_wrong_type_in_an_output_entry_skips_that_entry_only() {
    let mut scene = lit_rig();
    let applied = scene.apply(&output(vec![
        json!({"id": 1, "i": "full", "rgb": null}),
        json!({"id": "2.1", "i": 1.0, "rgb": [1.0, 0.0]}),
        json!({"id": "2.2", "i": 1.0, "rgb": null}),
    ]));
    assert_eq!(applied.faults, vec![Fault::WrongType, Fault::WrongType]);
    assert!(applied.changed, "the good entry is applied");
    let body = scene.body(2).unwrap();
    assert!(!scene.body(1).unwrap().light.is_lit());
    assert!(!body.cells[0].light.is_lit());
    assert!(body.cells[1].light.is_lit());
}

#[test]
fn vis_04_an_unknown_id_in_an_output_delta_is_skipped() {
    let mut scene = lit_rig();
    let before = scene.clone();
    for id in [json!(999), json!("2.9"), json!("1.1"), json!("999.1")] {
        let applied = scene.apply(&output(vec![json!({"id": id, "i": 1.0, "rgb": null})]));
        assert_eq!(applied.faults, vec![Fault::UnknownId], "{id}");
        assert_eq!(scene, before, "{id}");
    }
    let applied = scene.apply(&output(vec![json!({"id": "two", "i": 1.0, "rgb": null})]));
    assert_eq!(applied.faults, vec![Fault::WrongType]);
    let applied = scene.apply(&json!({"v": 1, "type": "output", "fixtures": 3}).to_string());
    assert_eq!(applied.faults, vec![Fault::WrongType]);
    assert_eq!(scene, before);
}

#[test]
fn vis_04_a_bad_fixture_skips_the_whole_patch_message() {
    let mut scene = lit_rig();
    let before = scene.clone();
    let mut bad = fixture(3, 3, "wash", 0, None);
    bad["place"] = json!({"x": "left", "y": 1.0, "z": 0.0, "rot": 0.0});
    let applied = scene.apply(&fixtures_delta(vec![fixture(1, 1, "dimmer", 0, None), bad]));
    assert_eq!(applied.faults, vec![Fault::WrongType]);
    assert!(!applied.changed);
    assert_eq!(scene, before, "the last good scene stays");
    let applied = scene.apply(&snapshot(vec![json!({"id": "x", "number": 1})], vec![]));
    assert_eq!(applied.faults, vec![Fault::WrongType]);
    assert_eq!(scene, before);
}

#[test]
fn vis_04_unknown_types_and_keys_are_ignored() {
    let mut scene = lit_rig();
    let before = scene.clone();
    let applied = scene.apply(r#"{"v":1,"type":"zones","zones":[]}"#);
    assert_eq!(applied, Default::default());
    assert_eq!(scene, before);
    // An unknown kind is drawn as `other` (IPC-41: newer daemons may add kinds).
    let mut f = fixture(1, 1, "laser", 0, None);
    f["new_key"] = json!({"anything": [1, 2]});
    let applied = scene.apply(&fixtures_delta(vec![f]));
    assert_eq!(applied.faults, vec![]);
    assert_eq!(scene.body(1).unwrap().kind, Kind::Other);
}

// VIS-15: profiles from the show, asked once.

fn patched(id: u32, profile: &str, mode: &str, place: Option<Value>) -> Value {
    let mut f = fixture(id, id, "wash", 0, place);
    f["profile"] = json!(profile);
    f["mode"] = json!(mode);
    f
}

/// The profile keys of `scene.queries()`, each checked to be a `patch.profile` query (IPC-37).
fn asked(scene: &mut Scene) -> Vec<String> {
    scene
        .queries()
        .iter()
        .filter(|q| !q.contains("library.gdtf"))
        .map(|q| {
            let v: Value = serde_json::from_str(q).unwrap();
            assert_eq!(v["v"], 1, "{q}");
            assert_eq!(v["cmd"], "patch.profile", "{q}");
            v["profile"].as_str().unwrap().to_string()
        })
        .collect()
}

const PAR: &str = r#"{"manufacturer":"T","model":"Par","modes":[{"name":"m","footprint":3,"virtual_dimmer":true,
    "colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]}}]}"#;

fn profile_reply(key: &str, profile: &str) -> String {
    let profile: Value = serde_json::from_str(profile).unwrap();
    json!({"v": 1, "type": "patch.profile", "profile_key": key, "profile": profile}).to_string()
}

#[test]
fn vis_15_a_profile_is_asked_once_for_several_fixtures() {
    let mut scene = loaded(&snapshot(
        vec![
            patched(1, "T/Par", "m", None),
            patched(2, "T/Par", "m", None),
            patched(3, "T/Par", "m", None),
            patched(4, "T/Spot", "16 bit", None),
        ],
        vec![],
    ));
    assert_eq!(asked(&mut scene), vec!["T/Par", "T/Spot"]);
    assert_eq!(asked(&mut scene), Vec::<String>::new(), "asked once");
    let applied = scene.apply(&profile_reply("T/Par", PAR));
    assert!(applied.changed);
    assert_eq!(applied.faults, vec![]);
    assert_eq!(
        asked(&mut scene),
        Vec::<String>::new(),
        "an answer asks nothing"
    );
}

#[test]
fn vis_15_asked_again_after_a_profile_or_mode_change_and_not_after_a_move() {
    let mut scene = loaded(&snapshot(
        vec![
            patched(1, "T/Par", "m", None),
            patched(2, "T/Spot", "8 bit", None),
        ],
        vec![],
    ));
    asked(&mut scene);
    scene.apply(&fixtures_delta(vec![
        patched(1, "T/Par", "m", Some(json!({"x": 1.0, "y": 2.0, "z": 3.0}))),
        patched(2, "T/Spot", "8 bit", None),
    ]));
    assert_eq!(
        asked(&mut scene),
        Vec::<String>::new(),
        "a move asks nothing"
    );
    scene.apply(&fixtures_delta(vec![
        patched(1, "T/Par", "m", None),
        patched(2, "T/Spot", "16 bit", None),
    ]));
    assert_eq!(asked(&mut scene), vec!["T/Spot"], "a mode change");
    scene.apply(&fixtures_delta(vec![
        patched(1, "T/Spot", "16 bit", None),
        patched(2, "T/Spot", "16 bit", None),
    ]));
    assert_eq!(asked(&mut scene), vec!["T/Spot"], "a profile change");
    scene.apply(&snapshot(vec![patched(1, "T/Par", "m", None)], vec![]));
    assert_eq!(
        asked(&mut scene),
        vec!["T/Par"],
        "a new snapshot asks again"
    );
}

#[test]
fn vis_15_a_body_decodes_once_its_profile_is_in() {
    let mut scene = loaded(&snapshot(
        vec![
            patched(1, "T/Par", "m", None),
            patched(2, "T/Spot", "m", None),
        ],
        vec![],
    ));
    let mut line = vec![0u8; 512];
    line[0] = 255; // fixture 1 sits at address 1: Red full
    assert!(scene.decode(1, &line).is_none(), "no profile yet");
    scene.apply(&profile_reply("T/Par", PAR));
    let d = scene.decode(1, &line).unwrap();
    assert_eq!(d.head.rgb, [1.0, 0.0, 0.0]);
    assert_eq!(d.head.i, 1.0);
    assert!(scene.decode(2, &line).is_none(), "T/Spot never came");
    assert!(scene.decode(9, &line).is_none(), "no such body");
}

#[test]
fn vis_15_a_bad_profile_reply_is_a_wrong_type_fault() {
    let mut scene = loaded(&snapshot(vec![patched(1, "T/Par", "m", None)], vec![]));
    let applied = scene
        .apply(r#"{"v":1,"type":"patch.profile","profile_key":"T/Par","profile":{"modes":7}}"#);
    assert_eq!(applied.faults, vec![Fault::WrongType]);
    let line = vec![255u8; 512];
    assert!(scene.decode(1, &line).is_none());
}

// VIS-18: a body hangs as its place's rot, tilt and roll say.

#[test]
fn vis_18_a_body_carries_tilt_and_roll_and_roll_90_stands_its_cells_upright() {
    let scene = loaded(&snapshot(
        vec![fixture(
            5,
            5,
            "bar",
            2,
            Some(json!({"x": 0.0, "y": 2.0, "z": 4.0, "rot": 0.0, "tilt": 30.0, "roll": 90.0})),
        )],
        vec![],
    ));
    let b = scene.body(5).unwrap();
    assert_eq!((b.rot, b.tilt, b.roll), (0.0, 30.0, 90.0));
    let scene = loaded(&snapshot(
        vec![fixture(
            5,
            5,
            "bar",
            2,
            Some(json!({"x": 0.0, "y": 2.0, "z": 4.0, "roll": 90.0})),
        )],
        vec![],
    ));
    let got = cells(&scene);
    assert_at(got[0], [0.0, 2.0, 3.95]);
    assert_at(got[1], [0.0, 2.0, 4.05]);
}

#[test]
fn vis_18_without_tilt_and_roll_they_are_0() {
    let scene = loaded(&snapshot(
        vec![fixture(
            5,
            5,
            "bar",
            2,
            Some(json!({"x": 0.0, "y": 2.0, "z": 4.0})),
        )],
        vec![],
    ));
    let b = scene.body(5).unwrap();
    assert_eq!((b.tilt, b.roll), (0.0, 0.0));
}
