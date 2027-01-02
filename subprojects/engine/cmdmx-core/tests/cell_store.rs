//! Cell values stored by item: `specs/modules/programmer.md` PRG-52, 53 (VS2-32), and the show
//! schema 6 → 7 migration (groups store items).
//!
//! Shehds-like washes 901–904 as in `tests/cell_merge.rs`: Pan, a master Dimmer and three RGBW
//! cells (no cell Dimmer channels). Mode `2cell` is the same fixture with only two cells.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::attribute::AttributeGroup::{C, I};
use cmdmx_core::engine::{Engine, Settings, ALL_GROUPS};
use cmdmx_core::palette::{Cell, Record, RecordAs, Window};
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::playback::{CueChange, CueNumber, ListAction, PlaybackRecord};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show};

/// Pan on 1, master Dimmer on 6, RGBW cells on 8–11, 12–15, 16–19 (mode `2cell`: the first two).
const SHEHDS: &str = r#"{ "manufacturer": "T", "model": "Cells", "source": "channel-list", "modes": [ {
  "name": "24ch", "footprint": 24,
  "attributes": [
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 6 } ],
  "cells": [
    { "colour": { "system": "RGB", "components": [ { "channel": 8 }, { "channel": 9 }, { "channel": 10 } ] },
      "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 11, "emitter": true } ] },
    { "colour": { "system": "RGB", "components": [ { "channel": 12 }, { "channel": 13 }, { "channel": 14 } ] },
      "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 15, "emitter": true } ] },
    { "colour": { "system": "RGB", "components": [ { "channel": 16 }, { "channel": 17 }, { "channel": 18 } ] },
      "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 19, "emitter": true } ] } ] }, {
  "name": "2cell", "footprint": 24,
  "attributes": [
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 6 } ],
  "cells": [
    { "colour": { "system": "RGB", "components": [ { "channel": 8 }, { "channel": 9 }, { "channel": 10 } ] },
      "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 11, "emitter": true } ] },
    { "colour": { "system": "RGB", "components": [ { "channel": 12 }, { "channel": 13 }, { "channel": 14 } ] },
      "attributes": [ { "name": "White", "group": "C", "kind": "Ltp", "channel": 15, "emitter": true } ] } ] } ] }"#;

const RED: f32 = 0.0;
const BLUE: f32 = 2.0 / 3.0;

/// Universe 1: 901 @1, 902 @25, 903 @49, 904 @73.
fn rig() -> Engine {
    let mut e = Engine::new(Settings::default());
    e.add_profile("shehds", Profile::from_json(SHEHDS).unwrap())
        .unwrap();
    for (id, address) in [(901, 1), (902, 25), (903, 49), (904, 73)] {
        e.patch(Fixture {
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
            profile: "shehds".into(),
            mode: None,
            universe: 1,
            address,
        })
        .unwrap();
    }
    e
}

fn c(id: FixtureId, cell: u16) -> Item {
    Item::cell(id, cell)
}

fn f(id: FixtureId) -> Item {
    Item::fixture(id)
}

fn meta() -> Meta {
    Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    }
}

fn run(e: &mut Engine, line: &str) {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    e.execute_command(&tokens).unwrap();
}

/// R, G, B of cell `n` (1-based) of the fixture at `address`.
fn rgb_at(e: &mut Engine, address: u16, n: u16) -> [u8; 3] {
    e.tick(0.0);
    let base = address + 7 + (n - 1) * 4;
    let frame = e.frame(1).unwrap();
    [0, 1, 2].map(|i| frame.channel(base + i).unwrap())
}

fn rgb(e: &mut Engine, n: u16) -> [u8; 3] {
    rgb_at(e, 1, n)
}

/// 901 at full and red as a whole fixture, cell 2 blue.
fn red_901_blue_cell_2(e: &mut Engine) {
    run(e, "901 @ 100 Enter");
    e.set_colour(RED, 1.0).unwrap();
    run(e, "901 . 2 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
}

/// Deselect and empty the programmer (PRG-29 default precedence: two presses).
fn clear_all(e: &mut Engine) {
    e.clear();
    e.clear();
    assert!(e.contents(&ALL_GROUPS).is_empty());
}

fn record_colour(e: &mut Engine, record_as: RecordAs) {
    e.record_palette(&Record {
        record_as,
        ..Record::at(Cell::new(Window::Colours, 1))
    })
    .unwrap();
}

/// Save to JSON and load again.
fn reload(e: &Engine) -> Engine {
    let (show, migrations) = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
    assert!(migrations.is_empty());
    Engine::from_show(&show).0
}

// ---- PRG-52 -----------------------------------------------------------------

#[test]
fn prg_52_contents_key_cell_values_by_item() {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    let got = e.contents(&[C, I]);
    assert_eq!(got.keys().copied().collect::<Vec<_>>(), [f(901), c(901, 2)]);
    assert!(got[&f(901)].contains_key("Dimmer"));
    assert!(got[&f(901)].contains_key("Colour"));
    assert_eq!(
        got[&c(901, 2)]
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["Colour"]
    );
    assert!(
        !e.contents(&[I]).contains_key(&c(901, 2)),
        "the mask still filters"
    );
}

#[test]
fn prg_52_items_are_written_as_fixture_dot_cell() {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let json = e.to_show(meta()).to_json();
    assert!(json.contains("\"901.2\""), "cell key in the cue: {json}");
    assert!(json.contains("\"901\""), "whole fixture key unchanged");
}

#[test]
fn prg_52_a_cue_stores_and_plays_cell_values() {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    let id = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let values = &e.playback(id).unwrap().cues[0].values;
    assert_eq!(
        values.keys().copied().collect::<Vec<_>>(),
        [f(901), c(901, 2)]
    );
    clear_all(&mut e);
    for mut e in [reload(&e), e] {
        e.set_fader(id, 1.0, 0.0).unwrap();
        assert_eq!(rgb(&mut e, 1), [255, 0, 0]);
        assert_eq!(rgb(&mut e, 2), [0, 0, 255], "the cue's cell value");
        assert_eq!(rgb(&mut e, 3), [255, 0, 0]);
    }
}

#[test]
fn prg_52_a_group_with_cells_survives_save_and_load() {
    let mut e = rig();
    run(&mut e, "901 . 1 And 902 . 1 And 903 Enter");
    e.record_group(1).unwrap();
    let json = e.to_show(meta()).to_json();
    assert!(json.contains("\"901.1\""), "{json}");
    let mut l = reload(&e);
    assert_eq!(l.group_items(1), Some(vec![c(901, 1), c(902, 1), f(903)]));
    l.select_group(1).unwrap();
    assert_eq!(l.programmer().items(), [c(901, 1), c(902, 1), f(903)]);
}

#[test]
fn prg_52_a_palette_stores_cell_values_by_item_and_include_loads_them() {
    let mut e = rig();
    run(&mut e, "901 . 2 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    record_colour(&mut e, RecordAs::Normal);
    let p = e.palette(1).unwrap();
    assert_eq!(p.fixtures.keys().copied().collect::<Vec<_>>(), [c(901, 2)]);
    assert!(p.shared.is_empty() && p.global.is_empty());
    clear_all(&mut e);
    for mut e in [reload(&e), e] {
        e.include_palette(1).unwrap();
        assert_eq!(
            e.contents(&[C]).keys().copied().collect::<Vec<_>>(),
            [c(901, 2)]
        );
    }
}

#[test]
fn prg_52_a_cell_resolves_its_own_value_before_its_fixtures() {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    record_colour(&mut e, RecordAs::Normal);
    clear_all(&mut e);
    run(&mut e, "901 @ 100 Enter");
    run(&mut e, "901 . 1 And 901 . 2 Enter");
    e.apply_palette(1, Default::default()).unwrap();
    assert_eq!(rgb(&mut e, 1), [255, 0, 0], "no 901.1 value: 901's");
    assert_eq!(rgb(&mut e, 2), [0, 0, 255], "901.2's own value");
}

#[test]
fn prg_52_a_shared_cell_value_colours_that_cell_of_another_fixture() {
    let mut e = rig();
    run(&mut e, "901 . 2 And 902 . 2 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    record_colour(&mut e, RecordAs::Shared);
    assert!(
        e.palette(1).unwrap().fixtures.is_empty(),
        "shared, not per item"
    );
    clear_all(&mut e);
    let mut l = reload(&e);
    for e in [&mut l, &mut e] {
        run(e, "903 @ 100 Enter");
        run(e, "903 . 1 And 903 . 2 Enter");
        e.apply_palette(1, Default::default()).unwrap();
        assert_eq!(rgb_at(e, 49, 2), [0, 0, 255], "the type's cell 2");
        let cells: Vec<Item> = e.contents(&[C]).keys().copied().collect();
        assert_eq!(cells, [c(903, 2)], "nothing for cell 1");
    }
}

// ---- PRG-53 -----------------------------------------------------------------

#[test]
fn prg_53_a_missing_cell_is_kept_in_a_group_and_skipped_on_select() {
    let mut e = rig();
    run(&mut e, "901 . 3 And 902 . 3 Enter");
    e.record_group(1).unwrap();
    e.patch_change_mode(901, "2cell").unwrap();
    assert_eq!(e.group_items(1), Some(vec![c(901, 3), c(902, 3)]));
    e.clear_selection();
    e.select_group(1).unwrap();
    assert_eq!(e.programmer().items(), [c(902, 3)]);
    assert_eq!(
        reload(&e).group_items(1),
        Some(vec![c(901, 3), c(902, 3)]),
        "kept in the show"
    );
}

#[test]
fn prg_53_a_missing_cell_in_a_cue_is_kept_and_outputs_nothing() {
    let mut e = rig();
    run(&mut e, "901 @ 100 Enter");
    e.set_colour(RED, 1.0).unwrap();
    run(&mut e, "901 . 3 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    let id = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear_all(&mut e);
    e.patch_change_mode(901, "2cell").unwrap();
    let values = &e.playback(id).unwrap().cues[0].values;
    assert!(values[&c(901, 3)].contains_key("Colour"), "kept");
    e.set_fader(id, 1.0, 0.0).unwrap();
    assert_eq!(rgb(&mut e, 1), [255, 0, 0]);
    assert_eq!(rgb(&mut e, 2), [255, 0, 0]);
    assert_eq!(rgb(&mut e, 3), [0, 0, 0], "no cell 3: nothing there");
    e.patch_change_mode(901, "24ch").unwrap();
    assert_eq!(rgb(&mut e, 3), [0, 0, 255], "back in a mode with cell 3");
}

#[test]
fn prg_53_a_missing_cell_in_a_palette_is_kept_and_resolves_nothing() {
    let mut e = rig();
    run(&mut e, "901 . 3 And 902 . 3 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    record_colour(&mut e, RecordAs::Normal);
    clear_all(&mut e);
    e.patch_change_mode(901, "2cell").unwrap();
    assert!(e.palette(1).unwrap().fixtures.contains_key(&c(901, 3)));
    run(&mut e, "901 And 902 @ 100 Enter");
    run(&mut e, "901 . 2 And 902 . 3 Enter");
    e.apply_palette(1, Default::default()).unwrap();
    assert_eq!(rgb_at(&mut e, 25, 3), [0, 0, 255], "902.3 still resolves");
    assert!(
        !e.contents(&[C]).keys().any(|i| i.fixture == 901),
        "901.3 is gone from the mode and nothing else resolves for 901.2"
    );
}

#[test]
fn prg_53_removing_a_fixture_removes_its_cell_items() {
    let mut e = rig();
    run(&mut e, "901 . 2 And 902 . 2 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    e.record_group(1).unwrap();
    let id = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    record_colour(&mut e, RecordAs::Normal);
    e.patch_remove(&[901]).unwrap();
    assert_eq!(e.group_items(1), Some(vec![c(902, 2)]));
    let cue = &e.playback(id).unwrap().cues[0].values;
    assert_eq!(cue.keys().copied().collect::<Vec<_>>(), [c(902, 2)]);
    let p = e.palette(1).unwrap();
    assert_eq!(p.fixtures.keys().copied().collect::<Vec<_>>(), [c(902, 2)]);
}

// ---- show schema 6 → 7 ------------------------------------------------------

#[test]
fn shw_04_schema_6_groups_migrate_to_items() {
    let mut e = rig();
    run(&mut e, "902 And 901 Enter");
    e.record_group(1).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert_eq!(value["schema_version"], 36);
    assert_eq!(
        value["groups"][0]["items"],
        serde_json::json!(["902", "901"])
    );
    // The same show as schema 6 wrote it: groups hold fixture ids.
    value["schema_version"] = 6.into();
    value["groups"] = serde_json::json!([{ "id": 1, "fixtures": [902, 901] }]);
    let (show, migrations) = Show::from_json(&value.to_string()).unwrap();
    assert_eq!(migrations.len(), 30);
    assert!(migrations[0].starts_with("6 -> 7"), "{migrations:?}");
    let (l, _) = Engine::from_show(&show);
    assert_eq!(l.group_items(1), Some(vec![f(902), f(901)]));
}

#[test]
fn shw_04_the_schema_6_church_demo_migrates_to_the_schema_7_file() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/shows/"
    );
    let v6 = std::fs::read_to_string(format!("{dir}church-demo-v6.cmdmx.json")).unwrap();
    let v7 = std::fs::read_to_string(format!("{dir}church-demo.cmdmx.json")).unwrap();
    let (show, migrations) = Show::from_json(&v6).unwrap();
    assert_eq!(migrations.len(), 30, "{migrations:?}");
    assert_eq!(show.to_json(), v7);
}

// ---- CUE-54 amendment (VS2-37): cue.remove takes an item ---------------------

/// 901 red as a fixture and cell 2 blue, recorded as Q1 of playback 1.
fn cue_with_cell() -> (Engine, u32) {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    let id = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear_all(&mut e);
    (e, id)
}

fn cue_keys(e: &Engine, id: u32) -> Vec<Item> {
    e.playback(id).unwrap().cues[0]
        .values
        .keys()
        .copied()
        .collect()
}

#[test]
fn cue_54_remove_a_cell_item_takes_only_that_cell() {
    let (mut e, id) = cue_with_cell();
    let q1 = e.playback(id).unwrap().cues[0].number;
    e.remove_cue_value(id, q1, c(901, 2), None).unwrap();
    assert_eq!(cue_keys(&e, id), [f(901)], "the fixture's own values stay");
    e.set_fader(id, 1.0, 0.0).unwrap();
    assert_eq!(
        rgb(&mut e, 2),
        [255, 0, 0],
        "cell 2 follows the fixture again"
    );
}

#[test]
fn cue_54_remove_a_fixture_item_leaves_its_cells() {
    let (mut e, id) = cue_with_cell();
    let q1 = e.playback(id).unwrap().cues[0].number;
    e.remove_cue_value(id, q1, f(901), None).unwrap();
    assert_eq!(cue_keys(&e, id), [c(901, 2)]);
}

#[test]
fn cue_54_remove_refuses_a_cell_the_cue_does_not_hold_and_names_it() {
    let (mut e, id) = cue_with_cell();
    let q1 = e.playback(id).unwrap().cues[0].number;
    let before = e.playback(id).unwrap().clone();
    let err = e.remove_cue_value(id, q1, c(901, 3), None).unwrap_err();
    assert!(err.to_string().contains("901.3"), "{err}");
    let err = e
        .remove_cue_value(id, q1, c(901, 2), Some("Pan"))
        .unwrap_err();
    assert!(err.to_string().contains("Pan"), "{err}");
    assert_eq!(e.playback(id).unwrap(), &before);
}

// ---- CUE-13 amendment (VS2-38): a released cell value follows its fixture ------------------

/// Record what the programmer holds as cue `n` of playback 1, then empty the programmer.
fn record_cue(e: &mut Engine, n: f64) -> u32 {
    let id = e
        .record_playback(&PlaybackRecord {
            cue: Some(CueNumber::new(n).unwrap()),
            ..PlaybackRecord::at(1, 1)
        })
        .unwrap();
    clear_all(e);
    id
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// R, G, B of 901's cell `n` at list time `t`.
fn rgb_t(e: &mut Engine, n: u16, t: f64) -> [u8; 3] {
    e.tick(t);
    let base = 8 + (n - 1) * 4;
    let frame = e.frame(1).unwrap();
    [0, 1, 2].map(|i| frame.channel(base + i).unwrap())
}

fn go(e: &mut Engine, id: u32, action: ListAction, t: f64) {
    e.cuelist(Some(id), action, t).unwrap();
    e.tick(t);
}

#[test]
fn cue_13_a_cell_value_removed_from_the_live_cue_follows_its_fixture() {
    // The VS2-37 run: a two-cue list, both cues 901 and 901.2 at 30 %.
    let mut e = rig();
    for n in [1.0, 2.0] {
        run(&mut e, "901 @ 30 Enter");
        run(&mut e, "901 . 2 @ 30 Enter");
        record_cue(&mut e, n);
    }
    let id = 1;
    e.set_fader(id, 1.0, 0.0).unwrap();
    go(&mut e, id, ListAction::Go, 0.0);
    let lit = rgb_t(&mut e, 1, 0.0);
    assert_ne!(lit, [0, 0, 0], "cell 1 follows the fixture");
    assert_ne!(rgb_t(&mut e, 2, 0.0), lit, "cell 2 at its own 30 %");
    e.remove_cue_value(id, q(1.0), c(901, 2), None).unwrap();
    assert_eq!(
        rgb_t(&mut e, 2, 0.0),
        lit,
        "cell 2 follows its fixture, not dark"
    );
}

#[test]
fn cue_13_back_to_a_cue_without_the_cell_fades_it_to_its_fixture() {
    // Q1 901 red; Q2 901 red and 901.2 blue at 30 %. Q1 fades in at once and out over 2 s:
    // the colour (LTP) takes `fade_in`, the virtual cell Dimmer (HTP) `fade_out`.
    let mut e = rig();
    run(&mut e, "901 @ 100 Enter");
    e.set_colour(RED, 1.0).unwrap();
    let id = record_cue(&mut e, 1.0);
    run(&mut e, "901 @ 100 Enter");
    e.set_colour(RED, 1.0).unwrap();
    run(&mut e, "901 . 2 @ 30 Enter");
    e.set_colour(BLUE, 1.0).unwrap();
    record_cue(&mut e, 2.0);
    e.change_cue(
        id,
        q(1.0),
        &CueChange {
            fade_in: Some(0.0),
            fade_out: Some(Some(2.0)),
            ..CueChange::default()
        },
    )
    .unwrap();
    e.set_fader(id, 1.0, 0.0).unwrap();
    go(&mut e, id, ListAction::Go, 0.0);
    go(&mut e, id, ListAction::Go, 3.0);
    let blue = rgb_t(&mut e, 2, 3.0);
    assert!(blue[2] > 0 && blue[0] == 0, "cell 2 blue: {blue:?}");
    go(&mut e, id, ListAction::Back, 4.0);
    let mid = rgb_t(&mut e, 2, 5.0);
    assert!(
        mid[2] == 0 && mid[0] > 77 && mid[0] < 255,
        "red at once, half-way up to full over fade_out, never dark: {mid:?}"
    );
    let red = rgb_t(&mut e, 1, 6.5);
    assert_eq!(red, [255, 0, 0]);
    assert_eq!(rgb_t(&mut e, 2, 6.5), red, "cell 2 follows its fixture");
}

#[test]
fn cue_13_a_released_cell_value_at_0_follows_its_fixture() {
    // Q1 901 full and 901.2 at 30 %; Q2 901 full and 901.2 at 0.
    let mut e = rig();
    run(&mut e, "901 @ 100 Enter");
    run(&mut e, "901 . 2 @ 30 Enter");
    let id = record_cue(&mut e, 1.0);
    run(&mut e, "901 @ 100 Enter");
    run(&mut e, "901 . 2 @ 0 Enter");
    record_cue(&mut e, 2.0);
    e.set_fader(id, 1.0, 0.0).unwrap();
    go(&mut e, id, ListAction::Go, 0.0);
    go(&mut e, id, ListAction::Go, 1.0);
    assert_eq!(rgb_t(&mut e, 2, 1.0), [0, 0, 0], "cell 2 at its own 0");
    e.remove_cue_value(id, q(1.0), c(901, 2), None).unwrap();
    e.remove_cue_value(id, q(2.0), c(901, 2), None).unwrap();
    let lit = rgb_t(&mut e, 1, 1.0);
    assert_ne!(lit, [0, 0, 0]);
    assert_eq!(rgb_t(&mut e, 2, 1.0), lit, "cell 2 follows its fixture");
}

// ---- CUE-13 amendment (VS2-40): a cell value coming in starts where the cell is ------------

/// Q1 901 full; Q2 901 full and 901.2 at `level` %, both fades 2 s. Go Q1 at 0, Go Q2 at 1.
fn cell_coming_in(level: u8) -> Engine {
    let mut e = rig();
    run(&mut e, "901 @ 100 Enter");
    let id = record_cue(&mut e, 1.0);
    run(&mut e, "901 @ 100 Enter");
    run(&mut e, &format!("901 . 2 @ {level} Enter"));
    record_cue(&mut e, 2.0);
    e.change_cue(
        id,
        q(2.0),
        &CueChange {
            fade_in: Some(2.0),
            fade_out: Some(Some(2.0)),
            ..CueChange::default()
        },
    )
    .unwrap();
    e.set_fader(id, 1.0, 0.0).unwrap();
    go(&mut e, id, ListAction::Go, 0.0);
    assert_eq!(rgb_t(&mut e, 2, 0.5), [255, 255, 255], "cell 2 follows 901");
    go(&mut e, id, ListAction::Go, 1.0);
    e
}

#[test]
fn cue_13_a_cell_value_coming_in_fades_from_full() {
    let mut e = cell_coming_in(30);
    assert_eq!(rgb_t(&mut e, 2, 1.0), [255, 255, 255], "not dark at the Go");
    let mid = rgb_t(&mut e, 2, 2.0)[0];
    assert!(
        mid > 150 && mid < 180,
        "half-way down from full to 30 %: {mid}"
    );
    assert_eq!(rgb_t(&mut e, 2, 3.5), [77, 77, 77]);
    assert_eq!(rgb_t(&mut e, 1, 3.5), [255, 255, 255], "cell 1 follows 901");
}

#[test]
fn cue_13_a_cell_value_at_0_coming_in_darkens_the_cell() {
    let mut e = cell_coming_in(0);
    let mid = rgb_t(&mut e, 2, 2.0)[0];
    assert!(mid > 115 && mid < 140, "half-way down from full: {mid}");
    assert_eq!(rgb_t(&mut e, 2, 3.5), [0, 0, 0], "cell 2 dark");
    assert_eq!(rgb_t(&mut e, 1, 3.5), [255, 255, 255], "cell 1 follows 901");
}

// ---- PBK-47: a virtual cell Dimmer lets go towards full, its unproposed level ---------------

#[test]
fn pbk_47_a_virtual_cell_dimmer_falls_towards_full() {
    let mut e = rig();
    run(&mut e, "901 . 2 @ 50 Enter");
    let id = record_cue(&mut e, 1.0);
    run(&mut e, "901 @ 100 Enter");
    e.set_fader(id, 1.0, 0.0).unwrap();
    e.tick(0.0);
    let full = rgb_t(&mut e, 1, 1.0);
    assert_ne!(full, [0, 0, 0]);
    let half = rgb_t(&mut e, 2, 1.0);
    assert_ne!(half, full, "cell 2 at its own 50 %");
    e.release_playback(id, 1.0).unwrap();
    e.tick(1.0);
    let at_two = rgb_t(&mut e, 2, 2.0);
    assert!(at_two[0] > half[0] && at_two[0] < full[0], "{at_two:?}");
    assert_eq!(rgb_t(&mut e, 2, 3.0), full, "no jump at the end");
}

#[test]
fn pbk_48_include_keeps_cells_as_cells() {
    let mut e = rig();
    red_901_blue_cell_2(&mut e);
    let id = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let stored = e.playback(id).unwrap().cues[0].values.clone();
    e.clear_selection();
    e.clear();
    e.include_playback(id, None, None).unwrap();
    let got = e.contents(&[C, I]);
    assert_eq!(got.keys().copied().collect::<Vec<_>>(), [f(901), c(901, 2)]);
    assert_eq!(got[&c(901, 2)], stored[&c(901, 2)]);
    // The cell was selected when it was recorded, the whole fixture comes after it.
    assert_eq!(e.programmer().items(), [c(901, 2), f(901)]);
}

// ---- PBK-17: a cell merged into a running Mode 2 look (FIX-163) ---------------------------------

#[test]
fn pbk_17_a_cell_merged_into_a_running_mode2_look_follows_its_fader() {
    let mut e = rig();
    let mut now = 0.0;
    let mut tick = |e: &mut Engine| {
        now += 0.025;
        e.tick(now);
    };
    let ch = |e: &Engine, a| e.frame(1).unwrap().channel(a).unwrap();
    e.add_playback(cmdmx_core::playback::Playback {
        fader_mode: cmdmx_core::playback::FaderMode::Mode2,
        ..cmdmx_core::playback::Playback::new(
            1,
            1,
            1,
            [(f(901), [("Pan".to_string(), 1.0.into())].into())].into(),
        )
    });
    tick(&mut e);
    // The first cell (Colour, White), the second and Pan.
    let out = |e: &Engine| [8, 9, 10, 11, 12, 13, 14, 15, 1].map(|a| ch(e, a));
    let before = out(&e);
    e.set_fader(1, 0.5, 0.025).unwrap();
    tick(&mut e);
    let red = cmdmx_core::colour::TargetColour {
        r: 1.0,
        g: 0.0,
        b: 0.0,
    };
    e.set_item_value(c(901, 1), "Colour", red).unwrap();
    tick(&mut e);
    e.record_playback(&PlaybackRecord {
        mode: Some(cmdmx_core::palette::RecordMode::Merge),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear();
    tick(&mut e);
    let half = out(&e);
    e.set_fader(1, 1.0, 0.1).unwrap();
    tick(&mut e);
    let full = out(&e);
    assert_eq!((full[..4].to_vec(), full[8]), (vec![255, 0, 0, 0], 255));
    assert_eq!(half[8], 128);
    assert!(half[..4] != full[..4] && half[..4] != before[..4]);
    assert_eq!(half[4..8], before[4..8], "the second cell is not in it");
    e.set_fader(1, 0.0, 0.125).unwrap();
    tick(&mut e);
    tick(&mut e);
    assert_eq!(out(&e), before);
}
