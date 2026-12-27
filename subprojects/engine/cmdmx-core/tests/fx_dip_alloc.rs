//! ENG-13: a dip allocates nothing per tick (FX-105..109, DIP-01). A counting allocator (per thread, so
//! parallel tests do not mix) compares the steady-state ticks of one rig with the wave as a chase
//! (`Over`) and as a dip (`Multiply`): on, on its way out after a release, and with Swop held.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::engine::Engine;
use cmdmx_core::scenario::{build_engine, Scenario};
use serde_json::json;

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

/// Eight pars at full on playback 1, a sine on them with `blend` on playback 2.
fn engine(blend: &str) -> Engine {
    let pars: Vec<String> = (201..209).map(|i| i.to_string()).collect();
    let full: serde_json::Map<_, _> = (pars.iter())
        .map(|p| (p.clone(), json!({ "Dimmer": 1.0 })))
        .collect();
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "FX-105",
        "profiles": { "dimmer": { "attributes": [
            { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } },
        "patch": (201..209).map(|i| json!(
            { "id": i, "profile": "dimmer", "universe": 1, "address": i - 200 })).collect::<Vec<_>>(),
        "playbacks": [
            { "id": 1, "cues": [ { "values": full } ] },
            { "id": 2, "release_time": 60.0, "cues": [ { "values": {}, "effects": [
                { "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": pars, "blend": blend,
                  "params": { "size": 1.0, "bpm": 60.0, "mode": "Absolute" } } ] } ] },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    e
}

/// Allocations of 40 ticks after 40 to settle, from tick `from` on.
fn steady(e: &mut Engine, from: u32) -> u64 {
    for i in from..from + 40 {
        e.tick(f64::from(i) * 0.025);
    }
    let before = ALLOCS.with(Cell::get);
    for i in from + 40..from + 80 {
        e.tick(f64::from(i) * 0.025);
    }
    ALLOCS.with(Cell::get) - before
}

#[test]
fn fx_105_a_dip_allocates_nothing_per_tick() {
    let mut chase = engine("Over");
    let mut dip = engine("Multiply");
    let base = steady(&mut chase, 0);
    let on = steady(&mut dip, 0);
    assert!(
        on <= base,
        "on: {on} allocations in 40 ticks, a chase: {base}"
    );
    dip.set_swop(2, true, 2.0).unwrap();
    let swop = steady(&mut dip, 80);
    assert!(swop <= base, "Swop held: {swop}, a chase: {base}");
    dip.set_swop(2, false, 4.0).unwrap();
    dip.release_playback(2, 4.0).unwrap();
    let falling = steady(&mut dip, 160);
    assert!(falling <= base, "falling: {falling}, a chase: {base}");
}

/// FIX-214: the fall of a look over dipped cells, with their own channels and with virtual Dimmers, against the same
/// rig with the look standing.
#[test]
fn fx_108_a_fall_over_dipped_cells_allocates_nothing_per_tick() {
    let rgb = |a: u16| {
        json!({ "attributes": [], "colour": { "system": "RGB", "components": [
        { "channel": a }, { "channel": a + 1 }, { "channel": a + 2 } ] } })
    };
    let dimmer = |c: u16| json!({ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c });
    let mode = |footprint: u16, attributes, cells| {
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [
            { "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells } ] })
    };
    let own = |c: u16| json!({ "attributes": [dimmer(c)] });
    let cells = ["901.1", "901.2", "902.1", "902.2"];
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "FX-108",
        "profiles": { "bar": mode(7, json!([dimmer(1)]), json!([rgb(2), rgb(5)])),
            "strip": mode(2, json!([]), json!([own(1), own(2)])) },
        "patch": [ { "id": 901, "profile": "bar", "universe": 1, "address": 1 },
            { "id": 902, "profile": "strip", "universe": 1, "address": 11 } ],
        "playbacks": [
            { "id": 1, "release_time": 60.0, "cues": [ { "values":
                { "901": { "Dimmer": 1.0 }, "902": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "cues": [ { "values": {}, "effects": [
                { "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": cells, "blend": "Multiply",
                  "params": { "size": 0.8, "bpm": 60.0, "mode": "Absolute" } } ] } ] },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    let base = steady(&mut e, 0);
    e.release_playback(1, 2.0).unwrap();
    let falling = steady(&mut e, 80);
    assert!(falling <= base, "falling: {falling}, standing: {base}");
}
