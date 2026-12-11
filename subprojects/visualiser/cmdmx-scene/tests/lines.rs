//! The DMX of every line decoded into the bodies, and where a turned beam lands:
//! `specs/modules/visualiser.md` VIS-21 and VIS-23 (V2), the scene's part.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{Deck, Light, Scene, Shutter, MAX_THROW};
use serde_json::{json, Value};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// A fixture of `profile` on `universe` at `address`, unplaced.
fn fixture(id: u32, profile: &str, universe: u16, address: u16, cells: u32) -> Value {
    json!({"id": id, "number": id, "name": "", "kind": "wash", "cells": cells, "parked": false,
           "profile": profile, "mode": "m", "universe": universe, "address": address})
}

fn snapshot(fixtures: Vec<Value>) -> String {
    json!({"v": 1, "type": "snapshot", "faders_per_page": 8, "fixtures": fixtures, "output": []})
        .to_string()
}

fn profile_reply(key: &str, profile: &str) -> String {
    let profile: Value = serde_json::from_str(profile).unwrap();
    json!({"v": 1, "type": "patch.profile", "profile_key": key, "profile": profile}).to_string()
}

/// IPC-59's shape, as IPC-75 sends it per line.
fn output_dmx(line: u16, set: &[(usize, u8)]) -> String {
    let mut ch = vec![0u8; 512];
    for &(c, b) in set {
        ch[c - 1] = b;
    }
    json!({"v": 1, "type": "output_dmx", "line": line, "channels": ch}).to_string()
}

/// Virtual-dimmer RGB par: red, green, blue on channels 1..3.
const PAR: &str = r#"{"manufacturer":"T","model":"Par","modes":[{"name":"m","footprint":3,"virtual_dimmer":true,
    "colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]}}]}"#;

/// Dimmer, Pan, Tilt, Zoom 10..40°, Strobe without slots.
const SPOT: &str = r#"{"manufacturer":"T","model":"Spot","modes":[{"name":"m","footprint":5,
    "pan_degrees":540,"tilt_degrees":270,"zoom_degrees":[10,40],"attributes":[
    {"name":"Dimmer","group":"I","kind":"Htp","channel":1},
    {"name":"Pan","group":"P","kind":"Ltp","channel":2},
    {"name":"Tilt","group":"P","kind":"Ltp","channel":3},
    {"name":"Zoom","group":"B","kind":"Ltp","channel":4},
    {"name":"Strobe","group":"I","kind":"Ltp","channel":5}]}]}"#;

/// Two cells, each a Dimmer.
const BAR: &str = r#"{"manufacturer":"T","model":"Bar","modes":[{"name":"m","footprint":2,
    "cells":[{"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]},
             {"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":2}]}]}]}"#;

fn rig() -> Scene {
    let mut scene = Scene::new(Deck::default());
    scene.apply(&snapshot(vec![
        fixture(1, "T/Par", 1, 1, 0),
        fixture(2, "T/Spot", 1, 10, 0),
        fixture(3, "T/Par", 2, 1, 0),
    ]));
    for (k, p) in [("T/Par", PAR), ("T/Spot", SPOT)] {
        assert_eq!(scene.apply(&profile_reply(k, p)).faults, vec![]);
    }
    scene
}

// VIS-21: every line from the daemon.

#[test]
fn vis_21_an_output_dmx_message_decodes_every_body_on_its_line() {
    let mut scene = rig();
    let applied = scene.apply(&output_dmx(1, &[(1, 255), (10, 128), (11, 255), (12, 0)]));
    assert!(applied.changed);
    assert_eq!(applied.faults, vec![]);

    let par = scene.body(1).unwrap();
    let head = par.head.unwrap();
    assert_eq!(head.rgb, [1.0, 0.0, 0.0]);
    assert_eq!(
        par.light,
        Light {
            i: 1.0,
            rgb: [1.0, 0.0, 0.0]
        },
        "the decoded light is the body's light"
    );

    let spot = scene.body(2).unwrap().head.unwrap();
    assert!(close(spot.i, 128.0 / 255.0), "{}", spot.i);
    assert!(close(spot.pan, 270.0), "pan full is +270°: {}", spot.pan);
    assert!(close(spot.zoom, 10.0), "zoom 0 is the first angle");

    assert!(
        scene.body(3).unwrap().head.is_none(),
        "line 2 has not come yet"
    );
    scene.apply(&output_dmx(2, &[(2, 255)]));
    assert_eq!(scene.body(3).unwrap().head.unwrap().rgb, [0.0, 1.0, 0.0]);
}

#[test]
fn vis_21_a_line_before_its_profile_is_decoded_when_the_profile_comes() {
    let mut scene = Scene::new(Deck::default());
    scene.apply(&snapshot(vec![fixture(1, "T/Par", 1, 1, 0)]));
    scene.apply(&output_dmx(1, &[(3, 255)]));
    assert!(scene.body(1).unwrap().head.is_none(), "no profile yet");
    scene.apply(&profile_reply("T/Par", PAR));
    assert_eq!(scene.body(1).unwrap().head.unwrap().rgb, [0.0, 0.0, 1.0]);
}

#[test]
fn vis_21_a_fixture_patched_later_on_a_line_already_seen_is_decoded_at_once() {
    let mut scene = rig();
    scene.apply(&output_dmx(2, &[(5, 255)]));
    let delta = json!({"v": 1, "type": "fixtures", "fixtures": [
        fixture(1, "T/Par", 1, 1, 0), fixture(2, "T/Spot", 1, 10, 0),
        fixture(3, "T/Par", 2, 1, 0), fixture(4, "T/Par", 2, 4, 0)]});
    scene.apply(&delta.to_string());
    assert_eq!(scene.body(4).unwrap().head.unwrap().rgb, [0.0, 1.0, 0.0]);
}

#[test]
fn vis_21_set_line_is_the_same_entry_for_every_source() {
    let mut scene = rig();
    let mut line = vec![0u8; 512];
    line[1] = 255;
    assert!(scene.set_line(1, &line), "the par changed");
    assert_eq!(scene.body(1).unwrap().head.unwrap().rgb, [0.0, 1.0, 0.0]);
    assert!(!scene.set_line(1, &line), "the same frame changes nothing");
    assert!(
        !scene.set_line(7, &line),
        "a line without bodies changes nothing"
    );
    assert!(
        scene.set_line(1, &line[..2]),
        "a short frame: the rest is 0"
    );
    assert_eq!(scene.body(1).unwrap().head.unwrap().rgb, [0.0, 1.0, 0.0]);
}

#[test]
fn vis_21_ipc_58_no_longer_sets_the_light_of_a_decoded_body() {
    let mut scene = rig();
    scene.apply(&output_dmx(1, &[(1, 255)]));
    let out = json!({"v": 1, "type": "output", "fixtures": [
        {"id": 1, "i": 0.3, "rgb": [0.0, 0.0, 1.0]}, {"id": 3, "i": 0.5, "rgb": null}]});
    let applied = scene.apply(&out.to_string());
    assert_eq!(applied.faults, vec![]);
    assert_eq!(
        scene.body(1).unwrap().light,
        Light {
            i: 1.0,
            rgb: [1.0, 0.0, 0.0]
        },
        "decoded: the DMX wins (VIS-16)"
    );
    assert!(
        close(scene.body(3).unwrap().light.i, 0.5),
        "not decoded yet: IPC-58 still lights it"
    );
}

#[test]
fn vis_21_cells_are_decoded_one_by_one() {
    let mut scene = Scene::new(Deck::default());
    scene.apply(&snapshot(vec![fixture(1, "T/Bar", 1, 1, 2)]));
    scene.apply(&profile_reply("T/Bar", BAR));
    scene.apply(&output_dmx(1, &[(2, 255)]));
    let b = scene.body(1).unwrap();
    assert_eq!(b.cells.len(), 2);
    assert!(close(b.cells[0].head.unwrap().i, 0.0));
    assert!(close(b.cells[1].head.unwrap().i, 1.0));
    assert!(close(b.cells[1].light.i, 1.0), "the cell's light follows");
    assert!(!b.cells[0].light.is_lit());
}

// VIS-23: flashes and beams.

#[test]
fn vis_23_a_strobing_body_is_lit_then_dark_by_the_clock() {
    let mut scene = rig();
    // Strobe byte 1 + 254 × 4/19: 5 Hz, lit the first third of each 0.2 s period.
    let byte = 1 + (254.0_f32 * 4.0 / 19.0).round() as u8;
    scene.apply(&output_dmx(1, &[(10, 255), (14, byte)]));
    let spot = scene.body(2).unwrap();
    assert!(matches!(spot.head.unwrap().shutter, Shutter::Strobe(_)));
    assert!(spot.light_at(0.01).is_lit(), "lit at the start of a period");
    assert!(!spot.light_at(0.15).is_lit(), "dark late in the period");
    assert!(spot.light_at(0.21).is_lit(), "lit again");
    let par = scene.body(1).unwrap();
    assert_eq!(
        par.light_at(0.15),
        par.light,
        "an open shutter is always its light"
    );
}

#[test]
fn vis_23_a_body_never_decoded_shows_its_ipc_58_light() {
    let mut scene = rig();
    let out = json!({"v": 1, "type": "output", "fixtures": [{"id": 3, "i": 0.5, "rgb": null}]});
    scene.apply(&out.to_string());
    let b = scene.body(3).unwrap();
    assert_eq!(b.light_at(0.15), b.light);
}

#[test]
fn vis_23_a_turned_beam_lands_where_its_aim_meets_the_deck_or_the_floor() {
    let deck = Deck::default(); // 8 × 6, 0.6 high
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let down = [0.0, 0.0, -1.0];
    assert!(close(deck.throw([0.0, 3.0, 5.0], down), 5.0), "as VIS-11");
    assert!(close(deck.throw([0.0, -2.0, 5.0], down), 5.6), "as VIS-11");
    assert!(
        close(
            deck.throw([0.0, -2.0, 5.0], [0.0, s, -s]),
            5.0 * 2.0_f32.sqrt()
        ),
        "a front-truss par at 45° lands on the deck at y 3"
    );
    assert!(
        close(
            deck.throw([0.0, 3.0, 5.0], [s, 0.0, -s]),
            5.6 * 2.0_f32.sqrt()
        ),
        "x 5 at the deck's height is off the deck: on to the floor"
    );
    assert_eq!(
        deck.throw([0.0, 3.0, 5.0], [0.0, 0.0, 1.0]),
        MAX_THROW,
        "up"
    );
    assert_eq!(
        deck.throw([0.0, 3.0, 5.0], [1.0, 0.0, 0.0]),
        MAX_THROW,
        "level"
    );
    assert_eq!(
        deck.throw([0.0, 7.0, -0.6], down),
        0.0,
        "on the floor in the row"
    );
    assert!(
        close(deck.throw([0.0, 7.0, -0.6], [0.0, 0.0, 1.0]), MAX_THROW),
        "a floor mover at tilt 180 shines up"
    );
}
