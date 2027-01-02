//! ENG-27: the one byte of a split channel (LIB-49, LIB-50), made from both attributes after the
//! merge. The three steps are `tests/scenarios/ENG-27-*.json`; here what lies around them.
//! A counting allocator (per thread) proves ENG-13 for it.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::engine::{Engine, Modifier, Settings};
use cmdmx_core::patch::{BehaviourEdit, Fixture};
use cmdmx_core::profile::{Macro, Profile};
use cmdmx_core::programmer::Item;
use cmdmx_core::value::Value;

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Chauvet MiN Wash's channel, with a reset range, on channel `n`.
fn pair(n: u16) -> String {
    format!(
        r#"{{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": {n},
             "range": {{ "dark": 0, "from": 134, "to": 8 }} }},
           {{ "name": "Strobe", "group": "I", "kind": "Ltp", "channel": {n}, "slots": [
             {{ "name": "Closed", "from": 0, "to": 7 }},
             {{ "name": "100-0%", "from": 8, "to": 134 }},
             {{ "name": "Strobe (slow to fast)", "from": 135, "to": 239 }},
             {{ "name": "Reset", "from": 240, "to": 249, "macro": "reset", "hold": 1.0 }},
             {{ "name": "Open", "from": 250, "to": 255 }} ] }}"#
    )
}

/// A lamp with the pair on channel 1; two cells with one each on 2 and 3 when `cells`.
fn lamp(cells: bool) -> Profile {
    let cells = if cells {
        format!(
            r#", "cells": [ {{ "attributes": [ {} ] }}, {{ "attributes": [ {} ] }} ]"#,
            pair(2),
            pair(3)
        )
    } else {
        String::new()
    };
    Profile::from_json(&format!(
        r#"{{ "manufacturer": "T", "model": "T", "source": "user", "modes": [
             {{ "name": "M", "footprint": 3, "attributes": [ {} ] {cells} }} ] }}"#,
        pair(1)
    ))
    .unwrap()
}

fn fixture(id: u32, address: u16) -> Fixture {
    Fixture {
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
        profile: "K".into(),
        mode: None,
        universe: 1,
        address,
    }
}

fn rig(cells: bool) -> Engine {
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", lamp(cells)).unwrap();
    e.patch(fixture(1, 1)).unwrap();
    e
}

fn out(e: &Engine) -> [u8; 3] {
    [1, 2, 3].map(|c| e.frame(1).and_then(|f| f.channel(c)).unwrap())
}

const STROBE: f32 = 200.0 / 255.0;

#[test]
fn eng_27_a_patched_lamp_is_dark_before_the_first_tick() {
    let mut open = lamp(false);
    open.modes[0].attributes[1].default = 1.0;
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", open).unwrap();
    e.patch(fixture(1, 1)).unwrap();
    assert_eq!(
        out(&e)[0],
        0,
        "open by the file's default, but the dimmer is down"
    );
}

#[test]
fn eng_27_the_byte_is_made_after_the_fixtures_behaviour() {
    let mut e = rig(false);
    e.set_programmer_value(1, "Dimmer", 1.0).unwrap();
    let edit = BehaviourEdit {
        high: Some(0.5),
        ..Default::default()
    };
    e.patch_behaviour(&[1], "Dimmer", &edit).unwrap();
    e.tick(0.0);
    assert_eq!(out(&e)[0], 71, "the limit is the Dimmer's, not the byte's");
    e.set_dbo(true);
    e.tick(0.1);
    assert_eq!(out(&e)[0], 0);
}

#[test]
fn eng_27_a_frozen_strobe_still_strobes_but_not_through_blackout() {
    let mut e = rig(false);
    e.set_programmer_value(1, "Dimmer", 0.5).unwrap();
    e.set_programmer_value(1, "Strobe", STROBE).unwrap();
    e.tick(0.0);
    e.patch_freeze(&[1], Some(&["Strobe".to_string()]), true)
        .unwrap();
    e.set_programmer_value(1, "Strobe", 0.0).unwrap();
    e.tick(0.1);
    assert_eq!(out(&e)[0], 200);
    e.set_dbo(true);
    e.tick(0.2);
    assert_eq!(out(&e)[0], 0, "blackout is black");
}

#[test]
fn eng_27_every_cell_makes_its_own_byte() {
    let mut e = rig(true);
    e.set_programmer_value(1, "Dimmer", 0.5).unwrap();
    e.tick(0.0);
    assert_eq!(out(&e), [71, 71, 71], "the fixture speaks for its cells");
    e.set_item_value(Item::cell(1, 1), "Dimmer", 1.0).unwrap();
    e.set_item_value(Item::cell(1, 2), "Dimmer", 0.25).unwrap();
    e.set_item_value(Item::cell(1, 2), "Strobe", STROBE)
        .unwrap();
    e.tick(0.1);
    assert_eq!(out(&e), [71, 8, 200]);
    e.set_dbo(true);
    e.tick(0.2);
    assert_eq!(out(&e), [0, 0, 0]);
}

#[test]
fn eng_27_a_lamp_macro_writes_its_own_byte_last() {
    let mut e = rig(false);
    e.tick(0.0);
    e.patch_macro(&[1], Macro::Reset, 0.0).unwrap();
    e.tick(0.1);
    assert!((240..=249).contains(&out(&e)[0]), "{}", out(&e)[0]);
    e.tick(5.0);
    assert_eq!(out(&e)[0], 0, "and then the dimmer's again");
}

#[test]
fn eng_27_a_16_bit_split_channel_dims_in_between_the_steps() {
    let json = r#"{ "attributes": [
        { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1, "fine_channel": 2,
          "range": { "dark": 0, "from": 8, "to": 139 } },
        { "name": "Strobe", "group": "I", "kind": "Ltp", "channel": 1, "slots": [
          { "name": "Dimmer", "from": 0, "to": 139 }, { "name": "Strobe", "from": 140, "to": 255 } ] } ] }"#;
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", Profile::from_json(json).unwrap())
        .unwrap();
    e.patch(fixture(1, 1)).unwrap();
    let mut at = |level: f32, strobe: f32| {
        e.set_programmer_value(1, "Dimmer", level).unwrap();
        e.set_programmer_value(1, "Strobe", strobe).unwrap();
        e.tick(0.0);
        let o = out(&e);
        [o[0], o[1]]
    };
    assert_eq!(at(0.0, 0.0), [0, 0]);
    assert_eq!(at(0.5, 0.0), [73, 128], "8 + 131 / 2 = 73.5");
    assert_eq!(at(1.0, 0.0), [139, 0], "never past the range");
    assert_eq!(at(0.5, STROBE), [200, 0]);
}

#[test]
fn eng_27_explain_gives_each_attribute_its_own_answer() {
    let mut e = rig(false);
    e.set_programmer_value(1, "Dimmer", 0.5).unwrap();
    e.set_programmer_value(1, "Strobe", STROBE).unwrap();
    e.set_grand_master(0.5).unwrap();
    e.tick(0.0);
    let x = e.explain(1).unwrap();
    let of = |n: &str| x.iter().find(|x| x.name == n).unwrap();
    assert_eq!(of("Dimmer").value, Value::Level(0.25));
    assert!(of("Dimmer").modifiers.contains(&Modifier::GrandMaster(0.5)));
    assert_eq!(of("Strobe").value, Value::Level(STROBE));
    assert!(of("Strobe").modifiers.is_empty());
}

/// 40 steady ticks of `n` lamps, the Dimmer and the Strobe in the programmer.
fn steady(profile: Profile) -> u64 {
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", profile).unwrap();
    for n in 0..20u16 {
        e.patch(fixture(1 + u32::from(n), 1 + 3 * n)).unwrap();
        e.set_programmer_value(1 + u32::from(n), "Dimmer", 0.5)
            .unwrap();
        let strobe = if n % 2 == 0 { STROBE } else { 0.0 };
        e.set_programmer_value(1 + u32::from(n), "Strobe", strobe)
            .unwrap();
    }
    for i in 0..40 {
        e.tick(f64::from(i) * 0.025);
    }
    let before = ALLOCS.with(Cell::get);
    for i in 40..80 {
        e.tick(f64::from(i) * 0.025);
    }
    ALLOCS.with(Cell::get) - before
}

#[test]
fn eng_27_a_split_channel_allocates_nothing_per_tick() {
    // The same lamp with its two attributes on two channels.
    let mut two = lamp(false);
    two.modes[0].attributes[0].range = None;
    two.modes[0].attributes[1].channel = 2;
    assert_eq!(steady(lamp(false)), steady(two));
}
