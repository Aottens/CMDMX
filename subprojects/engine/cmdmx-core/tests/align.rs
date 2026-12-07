//! Align (ALN-01): `specs/modules/programmer.md` PRG-111..115.
//!
//! API these tests fix:
//! - `programmer::{Align, AlignSource, AlignAttributes, AlignCount, AlignPalettes}`:
//!   `Align { source, groups, attributes, count, palettes }`, all fields public, serde
//!   (`source` is `{"fixture": n}` | `{"group": n}`, the rest by variant name, `groups` as
//!   `["I", "P", …]`); `Align::new(source)` gives the defaults: all seven groups I P C G B E S,
//!   `Programmer`, `Repeat`, `Keep`.
//! - `AlignSource::Fixture(n)` is a fixture's **user number** (PAT-12), `AlignSource::Group(id)`
//!   a group id (its items in the group's stored order).
//! - `Engine::align(&Align) -> Result<(), CoreError>` on the current target items. Refusals change
//!   nothing: no targets is `CoreError::EmptySelection`; the rest carry the sentence as their
//!   `Display` ("Align: fixture 999 is not patched", "Align: group 7 is empty",
//!   "Align: 101 holds nothing in P", the mask in I P C G B E S order without spaces).
//!   Targets that take nothing are counted in one warning (`drain_warnings`):
//!   "Align: nothing to copy onto N fixture(s)".

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::attribute::AttributeGroup::*;
use cmdmx_core::colour::TargetColour;
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::palette::{Cell, Record, Timing, Window};
use cmdmx_core::patch::Fixture;
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::{
    Align, AlignAttributes, AlignCount, AlignPalettes, AlignSource, FanCurve, Item,
};
use cmdmx_core::undo::History;
use cmdmx_core::value::{Stored, Value};
use cmdmx_core::CoreError;

/// Dimmer, Pan, Tilt, Zoom and an RGB colour (channels 5–7).
const WASH: &str = r#"{ "manufacturer": "T", "model": "Wash", "source": "channel-list", "modes": [ {
  "name": "7ch", "footprint": 7,
  "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 2 },
    { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 3 },
    { "name": "Zoom", "group": "B", "kind": "Ltp", "channel": 4 } ],
  "colour": { "system": "RGB", "components": [ { "channel": 5 }, { "channel": 6 }, { "channel": 7 } ] } } ] }"#;

/// Three RGB cells (2–4, 5–7, 8–10) and a master Dimmer on 1.
const BAR: &str = r#"{ "manufacturer": "T", "model": "Bar", "source": "channel-list", "modes": [ {
  "name": "10ch", "footprint": 10,
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ],
  "cells": [
    { "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] } },
    { "colour": { "system": "RGB", "components": [ { "channel": 5 }, { "channel": 6 }, { "channel": 7 } ] } },
    { "colour": { "system": "RGB", "components": [ { "channel": 8 }, { "channel": 9 }, { "channel": 10 } ] } } ] } ] }"#;

const DIMMER: &str =
    r#"{ "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] }"#;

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

/// Universe 1: washes 101–108 @1, 8, …, 50; fixture id 109 with user number 150 (a wash) @57;
/// dimmer 201 @64; bars 901 @70 and 902 @80.
fn rig() -> Engine {
    let mut e = Engine::new(Settings::default());
    for (key, json) in [("wash", WASH), ("bar", BAR), ("dimmer", DIMMER)] {
        e.add_profile(key, Profile::from_json(json).unwrap())
            .unwrap();
    }
    let mut patch = |id: u32, number: u32, profile: &str, address: u16| {
        let f: Fixture = serde_json::from_str(&format!(
            r#"{{ "id": {id}, "number": {number}, "profile": "{profile}", "universe": 1, "address": {address} }}"#
        ))
        .unwrap();
        e.patch(f).unwrap();
    };
    for (i, id) in (101..=108).enumerate() {
        patch(id, id, "wash", 1 + 7 * i as u16);
    }
    patch(109, 150, "wash", 57);
    patch(201, 201, "dimmer", 64);
    patch(901, 901, "bar", 70);
    patch(902, 902, "bar", 80);
    e
}

fn select(e: &mut Engine, ids: &[u32]) {
    for &id in ids {
        e.select_fixture(id).unwrap();
    }
}

/// Record `ids` as group `group`, leaving the selection empty again.
fn group(e: &mut Engine, group: u32, ids: &[u32]) {
    select(e, ids);
    e.record_group(group).unwrap();
    e.clear_selection();
}

fn level(e: &Engine, id: u32, attribute: &str) -> f32 {
    match e.programmer().stored(id, attribute) {
        Some(Stored::Value(Value::Level(v))) => v,
        other => panic!("{id} {attribute}: expected a level, got {other:?}"),
    }
}

fn colour(e: &Engine, item: Item) -> TargetColour {
    match e.programmer().stored_item(item, "Colour") {
        Some(Stored::Value(Value::Colour(c))) => c,
        other => panic!("{item} Colour: expected a colour, got {other:?}"),
    }
}

fn pans(e: &Engine, ids: &[u32]) -> Vec<f32> {
    ids.iter().map(|&id| level(e, id, "Pan")).collect()
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, b) in actual.iter().zip(expected) {
        assert!(
            (a - b).abs() < 1e-4,
            "expected {expected:?}, got {actual:?}"
        );
    }
}

fn warnings(e: &mut Engine) -> Vec<String> {
    e.drain_warnings().into_iter().map(|w| w.message).collect()
}

fn from_fixture(number: u32) -> Align {
    Align::new(AlignSource::Fixture(number))
}

fn from_group(id: u32) -> Align {
    Align::new(AlignSource::Group(id))
}

/// 101 at Pan 0.3, Tilt 0.6, red; 102–104 selected.
fn spec_example() -> Engine {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.3).unwrap();
    e.set_programmer_value(101, "Tilt", 0.6).unwrap();
    e.set_programmer_value(101, "Colour", RED).unwrap();
    e.clear_selection();
    select(&mut e, &[102, 103, 104]);
    e.drain_warnings();
    e
}

// ---- PRG-111 ---------------------------------------------------------------------------

#[test]
fn prg_111_align_copies_the_sources_programmer_values_onto_every_target() {
    let mut e = spec_example();
    e.align(&from_fixture(101)).unwrap();
    for id in [101, 102, 103, 104] {
        assert_close(&[level(&e, id, "Pan"), level(&e, id, "Tilt")], &[0.3, 0.6]);
        assert_eq!(colour(&e, Item::fixture(id)), RED, "{id}");
    }
    assert!(warnings(&mut e).is_empty());
}

#[test]
fn prg_111_defaults_are_all_seven_groups_programmer_repeat_keep() {
    let a = from_fixture(101);
    assert_eq!(a.groups, vec![I, P, C, G, B, E, S]);
    assert_eq!(a.attributes, AlignAttributes::Programmer);
    assert_eq!(a.count, AlignCount::Repeat);
    assert_eq!(a.palettes, AlignPalettes::Keep);
}

#[test]
fn prg_111_with_programmer_only_what_the_source_holds_is_copied() {
    let mut e = spec_example();
    e.set_programmer_value(102, "Dimmer", 0.4).unwrap();
    e.set_programmer_value(102, "Zoom", 0.7).unwrap();
    e.align(&from_fixture(101)).unwrap();
    // 101 holds no Dimmer and no Zoom: 102 keeps its own, 103 gets none.
    assert_close(
        &[level(&e, 102, "Dimmer"), level(&e, 102, "Zoom")],
        &[0.4, 0.7],
    );
    assert_eq!(e.programmer().stored(103, "Dimmer"), None);
    assert_eq!(e.programmer().stored(103, "Zoom"), None);
}

#[test]
fn prg_111_with_all_the_source_gives_what_it_shows_at_the_last_tick() {
    let mut e = spec_example();
    e.set_programmer_value(102, "Zoom", 0.7).unwrap();
    e.tick(0.1);
    let a = Align {
        attributes: AlignAttributes::All,
        ..from_fixture(101)
    };
    e.align(&a).unwrap();
    // Programmer values where it has them, the profile default (0) for the rest.
    assert_close(
        &[level(&e, 102, "Pan"), level(&e, 102, "Tilt")],
        &[0.3, 0.6],
    );
    assert_close(
        &[level(&e, 102, "Zoom"), level(&e, 104, "Dimmer")],
        &[0.0, 0.0],
    );
}

#[test]
fn prg_111_the_source_is_a_fixtures_user_number() {
    let mut e = rig();
    e.set_programmer_value(109, "Pan", 0.9).unwrap();
    e.clear_selection();
    select(&mut e, &[104]);
    e.align(&from_fixture(150)).unwrap();
    assert_close(&pans(&e, &[104]), &[0.9]);
}

#[test]
fn prg_111_the_selection_is_kept() {
    let mut e = spec_example();
    e.align(&from_fixture(101)).unwrap();
    assert_eq!(e.programmer().selection(), vec![102, 103, 104]);
}

// ---- PRG-112 ---------------------------------------------------------------------------

#[test]
fn prg_112_a_mask_of_position_copies_position_only() {
    let mut e = spec_example();
    let a = Align {
        groups: vec![P],
        ..from_fixture(101)
    };
    e.align(&a).unwrap();
    assert_close(&pans(&e, &[102, 103, 104]), &[0.3, 0.3, 0.3]);
    assert_close(&[level(&e, 103, "Tilt")], &[0.6]);
    assert_eq!(e.programmer().stored(103, "Colour"), None);
}

#[test]
fn prg_112_outside_the_mask_the_target_keeps_its_value() {
    let mut e = spec_example();
    e.set_programmer_value(102, "Colour", BLUE).unwrap();
    let a = Align {
        groups: vec![I, P, G, B, E, S],
        ..from_fixture(101)
    };
    e.align(&a).unwrap();
    assert_eq!(colour(&e, Item::fixture(102)), BLUE);
    assert_close(&pans(&e, &[102]), &[0.3]);
}

// ---- PRG-113 ---------------------------------------------------------------------------

/// Group 1 = 101, 102 at Pan 0.2, 0.8; targets 103–108.
fn two_onto_six(count: AlignCount) -> Vec<f32> {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.2).unwrap();
    e.set_programmer_value(102, "Pan", 0.8).unwrap();
    e.clear_selection();
    group(&mut e, 1, &[101, 102]);
    select(&mut e, &[103, 104, 105, 106, 107, 108]);
    e.align(&Align {
        count,
        ..from_group(1)
    })
    .unwrap();
    pans(&e, &[103, 104, 105, 106, 107, 108])
}

#[test]
fn prg_113_repeat_takes_source_i_mod_m() {
    assert_close(
        &two_onto_six(AlignCount::Repeat),
        &[0.2, 0.8, 0.2, 0.8, 0.2, 0.8],
    );
}

#[test]
fn prg_113_spread_gives_each_source_a_run_of_neighbours() {
    assert_close(
        &two_onto_six(AlignCount::Spread),
        &[0.2, 0.2, 0.2, 0.8, 0.8, 0.8],
    );
}

#[test]
fn prg_113_the_group_order_is_the_source_order() {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.2).unwrap();
    e.set_programmer_value(102, "Pan", 0.8).unwrap();
    e.clear_selection();
    group(&mut e, 1, &[102, 101]);
    select(&mut e, &[103, 104]);
    e.align(&from_group(1)).unwrap();
    assert_close(&pans(&e, &[103, 104]), &[0.8, 0.2]);
}

#[test]
fn prg_113_the_target_order_is_the_selection_order() {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.2).unwrap();
    e.set_programmer_value(102, "Pan", 0.8).unwrap();
    e.clear_selection();
    group(&mut e, 1, &[101, 102]);
    select(&mut e, &[104, 103]);
    e.align(&from_group(1)).unwrap();
    assert_close(&pans(&e, &[104, 103]), &[0.2, 0.8]);
}

#[test]
fn prg_113_sources_are_read_before_any_target_is_written() {
    let mut e = rig();
    for (id, pan) in [(101, 0.1), (102, 0.2), (103, 0.3)] {
        e.set_programmer_value(id, "Pan", pan).unwrap();
    }
    e.clear_selection();
    group(&mut e, 1, &[101, 102, 103]);
    select(&mut e, &[102, 103, 104]);
    e.align(&from_group(1)).unwrap();
    // Never chained: 103 takes 102's value from before the Align.
    assert_close(&pans(&e, &[101, 102, 103, 104]), &[0.1, 0.1, 0.2, 0.3]);
}

#[test]
fn prg_113_a_target_that_is_its_own_source_is_left_as_it_is() {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.2).unwrap();
    e.set_programmer_value(102, "Pan", 0.8).unwrap();
    e.clear_selection();
    group(&mut e, 1, &[101, 102]);
    select(&mut e, &[101, 102, 103, 104]);
    e.drain_warnings();
    e.align(&from_group(1)).unwrap();
    assert_close(&pans(&e, &[101, 102, 103, 104]), &[0.2, 0.8, 0.2, 0.8]);
    assert!(
        warnings(&mut e).is_empty(),
        "a target that is its source is no warning"
    );
}

#[test]
fn prg_113_cells_are_items_on_both_sides() {
    let mut e = rig();
    for (cell, c) in [(1, RED), (2, BLUE), (3, RED)] {
        e.set_item_value(Item::cell(901, cell), "Colour", c)
            .unwrap();
    }
    e.clear_selection();
    for cell in 1..=3 {
        e.select_item(Item::cell(901, cell)).unwrap();
    }
    e.record_group(1).unwrap();
    e.clear_selection();
    for cell in 1..=3 {
        e.select_item(Item::cell(902, cell)).unwrap();
    }
    e.align(&from_group(1)).unwrap();
    let got: Vec<TargetColour> = (1..=3).map(|c| colour(&e, Item::cell(902, c))).collect();
    assert_eq!(got, vec![RED, BLUE, RED]);
}

// ---- PRG-114 ---------------------------------------------------------------------------

/// 101 holds a reference to position palette 1 (Pan 0.25, Tilt 0.3); 102 selected.
fn palette_source() -> Engine {
    let mut e = rig();
    select(&mut e, &[101]);
    e.set_programmer_value(101, "Pan", 0.25).unwrap();
    e.set_programmer_value(101, "Tilt", 0.3).unwrap();
    e.record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    e.clear();
    select(&mut e, &[101]);
    e.apply_palette(1, Timing::default()).unwrap();
    e.clear_selection();
    select(&mut e, &[102]);
    e
}

#[test]
fn prg_114_keep_copies_a_palette_reference_as_a_reference() {
    let mut e = palette_source();
    let Some(Stored::Reference(source)) = e.programmer().stored(101, "Pan") else {
        panic!("101 Pan should be a reference");
    };
    e.align(&from_fixture(101)).unwrap();
    match e.programmer().stored(102, "Pan") {
        Some(Stored::Reference(r)) => assert_eq!(r.palette, source.palette),
        other => panic!("102 Pan: expected a reference, got {other:?}"),
    }
}

#[test]
fn prg_114_values_copies_what_the_palette_gives_the_source() {
    let mut e = palette_source();
    e.align(&Align {
        palettes: AlignPalettes::Values,
        ..from_fixture(101)
    })
    .unwrap();
    assert_close(
        &[level(&e, 102, "Pan"), level(&e, 102, "Tilt")],
        &[0.25, 0.3],
    );
}

// ---- PRG-115 ---------------------------------------------------------------------------

#[test]
fn prg_115_align_is_one_undo_step() {
    let mut e = spec_example();
    e.set_programmer_value(102, "Pan", 0.9).unwrap();
    let mut h = History::default();
    h.edit(&mut e, "Align", None, |e| e.align(&from_fixture(101)))
        .unwrap();
    assert_close(&pans(&e, &[102, 103]), &[0.3, 0.3]);
    h.undo(&mut e).unwrap();
    assert_close(&pans(&e, &[102]), &[0.9]);
    assert_eq!(e.programmer().stored(103, "Pan"), None);
    assert_eq!(e.programmer().stored(103, "Colour"), None);
}

#[test]
fn prg_115_with_no_targets_align_is_refused() {
    let mut e = rig();
    e.set_programmer_value(101, "Pan", 0.3).unwrap();
    e.clear_selection();
    assert!(matches!(
        e.align(&from_fixture(101)),
        Err(CoreError::EmptySelection)
    ));
}

fn refusal(e: &mut Engine, a: &Align) -> String {
    let before = e.programmer().values().clone();
    let err = e.align(a).unwrap_err();
    assert_eq!(
        e.programmer().values(),
        &before,
        "a refusal changes nothing"
    );
    err.to_string()
}

#[test]
fn prg_115_an_unpatched_source_or_an_empty_group_is_refused() {
    let mut e = spec_example();
    assert_eq!(
        refusal(&mut e, &from_fixture(999)),
        "Align: fixture 999 is not patched"
    );
    assert_eq!(refusal(&mut e, &from_group(7)), "Align: group 7 is empty");
}

#[test]
fn prg_115_a_source_that_holds_nothing_in_the_mask_is_refused() {
    let mut e = spec_example();
    e.set_programmer_value(101, "Pan", 0.3).unwrap();
    let a = Align {
        groups: vec![B],
        ..from_fixture(101)
    };
    assert_eq!(refusal(&mut e, &a), "Align: 101 holds nothing in B");
    assert_eq!(
        refusal(&mut e, &from_fixture(105)),
        "Align: 105 holds nothing in IPCGBES"
    );
}

#[test]
fn prg_115_targets_without_the_copied_attributes_are_named_in_one_warning() {
    let mut e = spec_example();
    select(&mut e, &[201, 901]);
    let a = Align {
        groups: vec![P],
        ..from_fixture(101)
    };
    e.align(&a).unwrap();
    assert_close(&pans(&e, &[102, 103, 104]), &[0.3, 0.3, 0.3]);
    assert_eq!(e.programmer().stored(201, "Pan"), None);
    assert_eq!(
        warnings(&mut e),
        vec!["Align: nothing to copy onto 2 fixtures".to_string()]
    );
}

#[test]
fn prg_115_align_leaves_fan_as_it_is() {
    let mut e = spec_example();
    e.set_fan(Some(FanCurve::Mirror));
    e.align(&from_fixture(101)).unwrap();
    assert_eq!(e.fan(), Some(FanCurve::Mirror));
}

#[test]
fn prg_115_align_round_trips_through_json() {
    let a = Align {
        groups: vec![P, C],
        attributes: AlignAttributes::All,
        count: AlignCount::Spread,
        palettes: AlignPalettes::Values,
        ..from_group(3)
    };
    let json = serde_json::to_value(&a).unwrap();
    assert_eq!(json["source"], serde_json::json!({ "group": 3 }));
    assert_eq!(json["groups"], serde_json::json!(["P", "C"]));
    let back: Align = serde_json::from_value(json).unwrap();
    assert_eq!(back, a);
}
