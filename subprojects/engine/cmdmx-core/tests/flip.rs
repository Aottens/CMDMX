//! Flip (XTR-03): `specs/modules/programmer.md` PRG-110.
//!
//! API these tests fix (`Engine`):
//! - `flip() -> Result<(), CoreError>` on the current targets; an empty selection is
//!   `CoreError::EmptySelection`. Fixtures that cannot flip are named in one warning
//!   (`drain_warnings`), the rest flip.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::palette::{Cell, Record, Timing, Window};
use cmdmx_core::patch::Fixture;
use cmdmx_core::profile::Profile;
use cmdmx_core::undo::History;
use cmdmx_core::value::{Stored, Value};
use cmdmx_core::CoreError;

fn head(pan: u32, tilt: u32) -> String {
    format!(
        r#"{{ "manufacturer": "T", "model": "Head {pan}", "source": "channel-list", "modes": [ {{
  "name": "3ch", "footprint": 3, "pan_degrees": {pan}, "tilt_degrees": {tilt},
  "attributes": [
    {{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 }},
    {{ "name": "Pan", "group": "P", "kind": "Ltp", "channel": 2 }},
    {{ "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 3 }} ] }} ] }}"#
    )
}

/// Pan and Tilt, no ranges.
const BARE: &str = r#"{ "manufacturer": "T", "model": "Bare", "source": "channel-list", "modes": [ {
  "name": "3ch", "footprint": 3,
  "attributes": [
    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 },
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 2 },
    { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 3 } ] } ] }"#;

const DIMMER: &str =
    r#"{ "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] }"#;

/// Universe 1: 540° heads 101 @1, 102 @4; 360° head 201 @7; 270° head 301 @10; bare head
/// 401 @13; dimmer 501 @16.
fn rig() -> Engine {
    let mut e = Engine::new(Settings::default());
    for (key, json) in [
        ("h540", head(540, 270)),
        ("h360", head(360, 180)),
        ("h270", head(270, 180)),
        ("bare", BARE.to_string()),
        ("dimmer", DIMMER.to_string()),
    ] {
        e.add_profile(key, Profile::from_json(&json).unwrap())
            .unwrap();
    }
    for (id, profile, address) in [
        (101, "h540", 1),
        (102, "h540", 4),
        (201, "h360", 7),
        (301, "h270", 10),
        (401, "bare", 13),
        (501, "dimmer", 16),
    ] {
        let f: Fixture = serde_json::from_str(&format!(
            r#"{{ "id": {id}, "profile": "{profile}", "universe": 1, "address": {address} }}"#
        ))
        .unwrap();
        e.patch(f).unwrap();
    }
    e
}

fn select(e: &mut Engine, ids: &[u32]) {
    for &id in ids {
        e.select_fixture(id).unwrap();
    }
}

fn set(e: &mut Engine, id: u32, pan: f32, tilt: f32) {
    e.set_programmer_value(id, "Pan", pan).unwrap();
    e.set_programmer_value(id, "Tilt", tilt).unwrap();
}

fn level(e: &Engine, id: u32, attribute: &str) -> f32 {
    match e.programmer().stored(id, attribute) {
        Some(Stored::Value(Value::Level(v))) => v,
        other => panic!("{id} {attribute}: expected a level, got {other:?}"),
    }
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "expected {expected}, got {actual}"
    );
}

fn warnings(e: &mut Engine) -> Vec<String> {
    e.drain_warnings().into_iter().map(|w| w.message).collect()
}

#[test]
fn prg_110_flip_on_540_takes_pan_up_a_third_and_mirrors_tilt() {
    let mut e = rig();
    select(&mut e, &[101]);
    set(&mut e, 101, 0.25, 0.3);
    e.flip().unwrap();
    assert_close(level(&e, 101, "Pan"), 0.583);
    assert_close(level(&e, 101, "Tilt"), 0.7);
}

#[test]
fn prg_110_pan_above_the_middle_goes_down() {
    let mut e = rig();
    select(&mut e, &[101]);
    set(&mut e, 101, 0.9, 0.2);
    e.flip().unwrap();
    assert_close(level(&e, 101, "Pan"), 0.9 - 1.0 / 3.0);
    assert_close(level(&e, 101, "Tilt"), 0.8);
}

#[test]
fn prg_110_flip_on_360_from_the_middle_goes_down_and_on_270_below_it_goes_up() {
    let mut e = rig();
    select(&mut e, &[201]);
    set(&mut e, 201, 0.5, 0.4);
    e.flip().unwrap();
    assert_close(level(&e, 201, "Pan"), 0.0);
    // 270°: the step is 0.667; 0.3 is below the middle and goes up to 0.967.
    let mut e = rig();
    select(&mut e, &[301]);
    set(&mut e, 301, 0.3, 0.4);
    e.flip().unwrap();
    assert_close(level(&e, 301, "Pan"), 0.3 + 2.0 / 3.0);
    assert_close(level(&e, 301, "Tilt"), 0.6);
}

#[test]
fn prg_110_a_head_where_neither_way_fits_is_left_and_named() {
    let mut e = rig();
    select(&mut e, &[301, 101]);
    set(&mut e, 301, 0.5, 0.4);
    set(&mut e, 101, 0.25, 0.3);
    e.drain_warnings();
    e.flip().unwrap();
    assert_close(level(&e, 301, "Pan"), 0.5);
    assert_close(level(&e, 301, "Tilt"), 0.4);
    assert_close(level(&e, 101, "Pan"), 0.583);
    let w = warnings(&mut e);
    assert_eq!(w, vec!["No pan and tilt range: 1 fixture".to_string()]);
}

#[test]
fn prg_110_fixtures_without_pan_tilt_or_range_are_named_in_one_warning() {
    let mut e = rig();
    select(&mut e, &[401, 501, 102]);
    e.set_programmer_value(401, "Pan", 0.2).unwrap();
    set(&mut e, 102, 0.25, 0.3);
    e.drain_warnings();
    e.flip().unwrap();
    assert_close(level(&e, 401, "Pan"), 0.2);
    assert_eq!(e.programmer().stored(401, "Tilt"), None);
    assert_close(level(&e, 102, "Tilt"), 0.7);
    let w = warnings(&mut e);
    assert_eq!(w, vec!["No pan and tilt range: 2 fixtures".to_string()]);
}

#[test]
fn prg_110_flip_twice_is_where_it_began() {
    for (id, pan, tilt) in [(101, 0.25, 0.3), (201, 0.2, 0.1)] {
        let mut e = rig();
        select(&mut e, &[id]);
        set(&mut e, id, pan, tilt);
        e.flip().unwrap();
        e.flip().unwrap();
        assert_close(level(&e, id, "Pan"), pan);
        assert_close(level(&e, id, "Tilt"), tilt);
    }
}

#[test]
fn prg_110_without_programmer_values_flip_takes_the_position_of_the_last_tick() {
    let mut e = rig();
    select(&mut e, &[101]);
    // Nothing in the programmer: the profile default is 0 for Pan and Tilt.
    e.tick(0.1);
    e.flip().unwrap();
    assert_close(level(&e, 101, "Pan"), 1.0 / 3.0);
    assert_close(level(&e, 101, "Tilt"), 1.0);
}

#[test]
fn prg_110_flip_writes_values_over_a_palette_reference() {
    let mut e = rig();
    select(&mut e, &[101]);
    set(&mut e, 101, 0.25, 0.3);
    e.record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    e.clear();
    select(&mut e, &[101]);
    e.apply_palette(1, Timing::default()).unwrap();
    assert!(matches!(
        e.programmer().stored(101, "Pan"),
        Some(Stored::Reference(_))
    ));
    e.flip().unwrap();
    assert_close(level(&e, 101, "Pan"), 0.583);
    assert_close(level(&e, 101, "Tilt"), 0.7);
}

#[test]
fn prg_110_flip_is_one_undo_step() {
    let mut e = rig();
    let mut h = History::default();
    select(&mut e, &[101, 102]);
    set(&mut e, 101, 0.25, 0.3);
    set(&mut e, 102, 0.6, 0.5);
    h.edit(&mut e, "Flip", None, |e| e.flip()).unwrap();
    assert_close(level(&e, 102, "Pan"), 0.6 - 1.0 / 3.0);
    h.undo(&mut e).unwrap();
    assert_close(level(&e, 101, "Pan"), 0.25);
    assert_close(level(&e, 101, "Tilt"), 0.3);
    assert_close(level(&e, 102, "Pan"), 0.6);
    assert_close(level(&e, 102, "Tilt"), 0.5);
}

#[test]
fn prg_110_flip_with_nothing_selected_is_refused() {
    let mut e = rig();
    assert!(matches!(e.flip(), Err(CoreError::EmptySelection)));
}
