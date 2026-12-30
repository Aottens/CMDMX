//! Effects that dip (DIP-01..03, P1-49): `specs/modules/effects.md` FX-105..112 and `showfile.md` SHW-54.
//! What reaches the frame over time is also in the scenarios `tests/scenarios/FX-105-*.json` and
//! `FX-108-*.json`; that a dip allocates nothing per tick is in `tests/fx_dip_alloc.rs`; every older
//! scenario's bytes are `tests/fx_67_golden.rs`.
//!
//! A dip is a playback's `Absolute` entry with blend `Multiply` that drives `Htp` attributes only.
//! Sine: *w* is 0 at θ 0, ½ at θ ¼ and 1 at θ ½; at 0 BPM it stands still at θ 0, so a dip of size
//! *s* on a fader at *m* gives the factor 1 − *m* · *s*.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::effect::{Blend, EffectApply, EffectSet, Light, Mode, Shape, Wave, LOOKS};
use cmdmx_core::engine::{Engine, Modifier, Source};
use cmdmx_core::playback::{
    ListAction, Playback, PlaybackRecord, ReleaseScope, ShapeBehaviour, ShapeSize,
};
use cmdmx_core::programmer::Item;
use cmdmx_core::scenario::{build_engine, Scenario};
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use common::{dmx, select};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;
/// Pars 201 and 202, spot 301 (Dimmer, Pan), RGB par 251 (Dimmer, R, G, B), bar 901 (a master Dimmer
/// and two RGB cells), strip 902 (two cells with a Dimmer channel each, no master), duo 903 (a master Dimmer and two
/// cells with a Dimmer channel each).
const P1: u16 = 1;
const P2: u16 = 2;
const SPOT: u16 = 11;
const PAN: u16 = 12;
const RGB: u16 = 21;
const BAR: u16 = 31;
const STRIP: u16 = 41;
const DUO: u16 = 51;

fn rig(playbacks: Json) -> Engine {
    let rgb = |a: u16| {
        json!({ "system": "RGB", "components": [
        { "channel": a }, { "channel": a + 1 }, { "channel": a + 2 } ] })
    };
    let dimmer = |c: u16| json!({ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c });
    let mode = |footprint: u16, attributes: Json, colour: Option<Json>, cells: Json| {
        let mut m = json!({ "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells });
        if let Some(c) = colour {
            m["colour"] = c;
        }
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [m] })
    };
    let place = |x: f32| json!({ "x": x, "y": 0.0, "z": 0.0, "rot": 0.0 });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "FX-105",
        "profiles": {
            "par": mode(1, json!([dimmer(1)]), None, json!([])),
            "spot": mode(2, json!([dimmer(1),
                { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 2 }]), None, json!([])),
            "rgb": mode(4, json!([dimmer(1)]), Some(rgb(2)), json!([])),
            "bar": mode(7, json!([dimmer(1)]), None, json!([
                { "colour": rgb(2), "attributes": [] }, { "colour": rgb(5), "attributes": [] }])),
            "strip": mode(2, json!([]), None, json!([
                { "attributes": [dimmer(1)] }, { "attributes": [dimmer(2)] }])),
            "duo": mode(3, json!([dimmer(1)]), None, json!([
                { "attributes": [dimmer(2)] }, { "attributes": [dimmer(3)] }])),
        },
        "patch": [
            { "id": 201, "profile": "par", "universe": 1, "address": P1, "place": place(0.0) },
            { "id": 202, "profile": "par", "universe": 1, "address": P2, "place": place(1.0) },
            { "id": 301, "profile": "spot", "universe": 1, "address": SPOT },
            { "id": 251, "profile": "rgb", "universe": 1, "address": RGB },
            { "id": 901, "profile": "bar", "universe": 1, "address": BAR },
            { "id": 902, "profile": "strip", "universe": 1, "address": STRIP },
            { "id": 903, "profile": "duo", "universe": 1, "address": DUO },
        ],
        "groups": [ { "id": 1, "fixtures": [201] }, { "id": 2, "fixtures": [901] } ],
        "playbacks": playbacks,
        "expect": [],
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

/// An absolute sine on the Dimmer of `members` with `Multiply`.
fn dip(members: &[&str], size: f32, bpm: f32) -> Json {
    wave("Sine", members, size, bpm, "Multiply")
}

fn wave(shape: &str, members: &[&str], size: f32, bpm: f32, blend: &str) -> Json {
    json!({ "shape": { "Wave": shape }, "attributes": ["Dimmer"], "members": members, "blend": blend,
        "params": { "size": size, "bpm": bpm, "mode": "Absolute" } })
}

/// Playback `id` with one cue: `values` (`{"201": {"Dimmer": 1.0}}`) and `effects`.
fn pb(id: u32, values: Json, effects: Json) -> Json {
    json!({ "id": id, "cues": [ { "values": values, "effects": effects } ] })
}

/// `pb` with more keys.
fn with(mut playback: Json, keys: Json) -> Json {
    for (k, v) in keys.as_object().unwrap() {
        playback[k] = v.clone();
    }
    playback
}

/// Playback 1: par 201 at `level`.
fn look(level: f32) -> Json {
    pb(1, json!({ "201": { "Dimmer": level } }), json!([]))
}

fn up(e: &mut Engine, id: u32, level: f32, now: f64) {
    e.set_fader(id, level, now).unwrap();
}

fn edit(e: &mut Engine, id: u32, f: impl FnOnce(&mut Playback)) {
    let mut p = e.playback(id).unwrap().clone();
    f(&mut p);
    e.add_playback(p);
}

/// Tick from `from` (exclusive) to `to` (inclusive) in TICK steps.
fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

#[track_caller]
fn at(e: &Engine, address: u16, expected: u8) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "address {address}: expected {expected}, got {got}"
    );
}

/// Ticks on to `to` and says that the light at `address` never gets lighter on the way.
#[track_caller]
fn only_down(e: &mut Engine, address: u16, from: f64, to: f64, what: &str) {
    let mut last = dmx(e, address);
    let mut t = from;
    while t < to - 1e-9 {
        t += TICK;
        e.tick(t);
        let now = dmx(e, address);
        assert!(now <= last, "{what}: {last} -> {now} at {t:.3}");
        last = now;
    }
}

// ---------- FX-105: what a dip is ----------

#[test]
fn fx_105_a_sine_runs_the_look_down_to_dark_and_back() {
    for (size, low) in [(1.0, 0), (0.5, 102)] {
        let mut e = rig(json!([
            look(0.8),
            pb(2, json!({}), json!([dip(&["201"], size, 60.0)]))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, low);
        tick_to(&mut e, 0.0, 0.25);
        at(&e, P1, low / 2 + 102);
        tick_to(&mut e, 0.25, 0.5);
        at(&e, P1, 204);
        tick_to(&mut e, 0.5, 1.0);
        at(&e, P1, low);
    }
}

#[test]
fn fx_105_a_lamp_nobody_lights_stays_dark_and_nothing_is_lifted() {
    let mut e = rig(json!([
        look(0.5),
        pb(2, json!({}), json!([dip(&["201", "202"], 1.0, 60.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    for i in 0..80 {
        e.tick(f64::from(i) * TICK);
        assert_eq!(dmx(&e, P2), 0);
        assert!(dmx(&e, P1) <= 128, "{}", dmx(&e, P1));
    }
}

#[test]
fn fx_105_top_has_no_part_in_it() {
    for top in [0.0, 0.3, 1.0] {
        let mut d = dip(&["201"], 0.5, 0.0);
        d["params"]["top"] = json!(top);
        let mut e = rig(json!([look(0.8), pb(2, json!({}), json!([d]))]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 102);
    }
}

#[test]
fn fx_105_the_playbacks_own_level_merges_as_any_and_is_dipped() {
    let mut e = rig(json!([pb(
        1,
        json!({ "201": { "Dimmer": 0.8 } }),
        json!([dip(&["201"], 0.5, 0.0)])
    )]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    at(&e, P1, 102);
}

#[test]
fn fx_105_a_member_out_of_its_cycles_is_not_dipped() {
    let mut d = dip(&["201"], 1.0, 60.0);
    d["params"]["cycles"] = json!(1.0);
    let mut e = rig(json!([look(1.0), pb(2, json!({}), json!([d]))]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    at(&e, P1, 0);
    tick_to(&mut e, 0.0, 1.1);
    at(&e, P1, 255);
    tick_to(&mut e, 1.1, 2.0);
    at(&e, P1, 255);
}

/// Over a look at full a dip of size 100 % gives the shape itself: what the same entry gives alone
/// with `Over`.
#[test]
fn fx_105_a_map_and_steps_dip_by_their_brightness_and_value() {
    let c = |v: f32| json!({ "r": v, "g": v, "b": v });
    let map = |blend: &str| {
        json!({ "shape": { "Map": "Radial" }, "attributes": ["Dimmer"], "members": ["201", "202"],
            "blend": blend, "map": { "output": "Dimmer" }, "colours": [c(1.0), c(0.2)],
            "params": { "size": 1.0, "bpm": 60.0, "mode": "Absolute", "top": 1.0 } })
    };
    let steps = |blend: &str| {
        json!({ "shape": "Steps", "attributes": ["Dimmer"], "members": ["201", "202"], "blend": blend,
            "steps": [ { "values": { "Dimmer": 0.2 } }, { "values": { "Dimmer": 0.9 } } ],
            "params": { "size": 1.0, "bpm": 60.0, "mode": "Absolute", "top": 1.0 } })
    };
    for (dip, over) in [
        (map("Multiply"), map("Over")),
        (steps("Multiply"), steps("Over")),
    ] {
        let full = json!({ "201": { "Dimmer": 1.0 }, "202": { "Dimmer": 1.0 } });
        let mut a = rig(json!([
            pb(1, full, json!([])),
            pb(2, json!({}), json!([dip.clone()]))
        ]));
        let mut b = rig(json!([pb(2, json!({}), json!([over]))]));
        up(&mut a, 1, 1.0, 0.0);
        up(&mut a, 2, 1.0, 0.0);
        up(&mut b, 2, 1.0, 0.0);
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..40 {
            a.tick(f64::from(i) * TICK);
            b.tick(f64::from(i) * TICK);
            for address in [P1, P2] {
                at(&a, address, dmx(&b, address));
                seen.insert(dmx(&a, address));
            }
        }
        assert!(seen.len() > 1, "it moves: {dip}");
    }
}

#[test]
fn fx_105_an_entry_that_drives_a_colour_too_is_never_a_dip() {
    let c = |r: f32| json!({ "r": r, "g": 0.0, "b": 0.0 });
    let steps = |blend: &str| {
        json!({ "shape": "Steps", "attributes": ["Colour", "Dimmer"], "members": ["251"], "blend": blend,
            "steps": [ { "values": { "Colour": c(1.0), "Dimmer": 0.2 } },
                { "values": { "Colour": c(0.5), "Dimmer": 0.6 } } ],
            "params": { "size": 1.0, "bpm": 60.0, "mode": "Absolute" } })
    };
    let mut dimmers = Vec::new();
    for blend in ["Multiply", "Over"] {
        let mut e = rig(json!([
            pb(1, json!({ "251": { "Dimmer": 0.1 } }), json!([])),
            pb(2, json!({}), json!([steps(blend)]))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        let run: Vec<u8> = (0..40)
            .map(|i| {
                e.tick(f64::from(i) * TICK);
                dmx(&e, RGB)
            })
            .collect();
        dimmers.push(run);
    }
    assert_eq!(dimmers[0], dimmers[1]);
    assert!(dimmers[0].contains(&153), "{:?}", dimmers[0]);
}

/// The programmer's `Multiply` dims as it did (FX-91) and works on top of the faders' dips; recorded
/// it stays in the programmer, so the dip shows alone after a Clear.
#[test]
fn fx_105_the_programmers_multiply_works_on_top_and_a_recorded_one_dips() {
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    select(&mut e, &[201]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
    for s in [
        EffectSet::Size(0.5),
        EffectSet::Bpm(0.0),
        EffectSet::Blend(Blend::Multiply),
    ] {
        e.effect_set(s).unwrap();
    }
    e.tick(0.0);
    at(&e, P1, 128);
    up(&mut e, 2, 1.0, 0.025);
    e.tick(0.025);
    at(&e, P1, 64);
    up(&mut e, 2, 0.0, 0.05);
    e.tick(0.05);
    at(&e, P1, 128);
    let recorded = e.record_playback(&PlaybackRecord::at(1, 5)).unwrap();
    up(&mut e, recorded, 1.0, 0.075);
    e.tick(0.075);
    at(&e, P1, 64);
    e.clear();
    e.clear();
    e.tick(0.1);
    at(&e, P1, 128);
}

// ---------- FX-106: what it reaches ----------

#[test]
fn fx_106_it_dips_its_own_priority_and_lower_ones() {
    let levels = ["Low", "Normal", "High", "Programmer", "VeryHigh"];
    for (l, look_at) in levels.iter().enumerate() {
        for (d, dip_at) in levels.iter().enumerate() {
            let mut e = rig(json!([
                with(look(0.8), json!({ "priority": look_at })),
                with(
                    pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
                    json!({ "priority": dip_at })
                )
            ]));
            up(&mut e, 1, 1.0, 0.0);
            up(&mut e, 2, 1.0, 0.0);
            e.tick(0.0);
            at(&e, P1, if d >= l { 102 } else { 204 });
        }
    }
}

#[test]
fn fx_106_what_the_hand_holds_stays_lit_but_for_a_very_high_dip() {
    for (priority, held) in [("Normal", 255), ("High", 255), ("VeryHigh", 128)] {
        let mut e = rig(json!([
            look(0.8),
            with(
                pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
                json!({ "priority": priority })
            )
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 102);
        select(&mut e, &[201]);
        e.set_programmer_level("Dimmer", 1.0).unwrap();
        e.tick(0.025);
        at(&e, P1, held);
        e.clear();
        e.clear();
        e.tick(0.05);
        at(&e, P1, 102);
        select(&mut e, &[201]);
        e.locate(&[AttributeGroup::I]).unwrap();
        e.tick(0.075);
        at(&e, P1, held);
    }
}

#[test]
fn fx_106_highlight_is_not_dipped() {
    let mut e = rig(json!([
        look(0.8),
        pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    select(&mut e, &[201]);
    e.set_highlight(true).unwrap();
    e.tick(0.0);
    at(&e, P1, 255);
}

#[test]
fn fx_106_a_timed_clear_fades_to_the_dipped_look_without_a_jump() {
    for (priority, first) in [("Normal", 230), ("VeryHigh", 115)] {
        let mut e = rig(json!([
            look(0.8),
            with(
                pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
                json!({ "priority": priority })
            )
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        select(&mut e, &[201]);
        e.set_programmer_level("Dimmer", 0.9).unwrap();
        e.tick(0.0);
        at(&e, P1, first);
        e.clear_timed(2.0, None).unwrap();
        e.tick(0.025);
        at(&e, P1, first);
        only_down(&mut e, P1, 0.025, 1.0, priority);
        // ENG-30: at k = 0.4875 the hand's level and cover are down to 1 - k, over the dipped look's 0.4:
        // (1 - k) · first + k · 0.4; a VeryHigh dip scales the look, not the fall.
        at(&e, P1, if priority == "Normal" { 167 } else { 109 });
        only_down(&mut e, P1, 1.0, 3.0, priority);
        at(&e, P1, 102);
    }
}

#[test]
fn fx_106_the_lowest_of_several_dips_counts_not_their_product() {
    for (second, expected) in [(0.5, 128), (0.75, 64), (0.25, 128)] {
        let mut e = rig(json!([
            look(1.0),
            pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
            pb(3, json!({}), json!([dip(&["201"], second, 0.0)]))
        ]));
        for id in 1..=3 {
            up(&mut e, id, 1.0, 0.0);
        }
        e.tick(0.0);
        at(&e, P1, expected);
        // The same for two in one cue.
        let mut top = dip(&["201"], second, 0.0);
        top["stack"] = json!("Add");
        let mut e = rig(json!([
            look(1.0),
            pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0), top]))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, expected);
    }
}

#[test]
fn fx_106_it_dips_a_chase_of_another_playback_and_its_own() {
    let chase = wave("Sine", &["201"], 1.0, 60.0, "Over");
    let mut added = chase.clone();
    added["stack"] = json!("Add");
    for playbacks in [
        json!([
            pb(1, json!({}), json!([chase.clone()])),
            pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)]))
        ]),
        json!([
            pb(1, json!({}), json!([])),
            pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0), added]))
        ]),
    ] {
        let mut e = rig(playbacks);
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 0);
        tick_to(&mut e, 0.0, 0.5);
        at(&e, P1, 128);
    }
}

#[test]
fn fx_106_mask_shapes_stops_it_and_shape_behaviour_does_not() {
    let mut e = rig(json!([
        pb(1, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
        with(look(0.8), json!({ "id": 2 }))
    ]));
    edit(&mut e, 1, |p| p.shape_behaviour = ShapeBehaviour::Ltp);
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    up(&mut e, 2, 1.0, 0.025);
    e.tick(0.025);
    at(&e, P1, 102);
    edit(&mut e, 2, |p| p.mask_shapes = vec![AttributeGroup::I]);
    e.tick(0.05);
    at(&e, P1, 204);
    // Released it stays masked: it never comes back to dip on its way out.
    e.release_playback(1, 0.05).unwrap();
    for i in 0..100 {
        e.tick(0.075 + f64::from(i) * TICK);
        at(&e, P1, 204);
    }
}

/// A fixture's dip reaches its cells also when a cell speaks for itself, once: through the master
/// Dimmer where there is one, else on the cell's own.
#[test]
fn fx_106_it_reaches_a_cell_that_speaks_for_itself() {
    let red = json!({ "r": 1.0, "g": 0.0, "b": 0.0 });
    let mut e = rig(json!([
        pb(
            1,
            json!({ "901": { "Dimmer": 1.0 }, "901.1": { "Colour": red },
                "902": { "Dimmer": 1.0 }, "902.1": { "Dimmer": 0.8 } }),
            json!([])
        ),
        pb(2, json!({}), json!([dip(&["901", "902"], 0.5, 0.0)])),
        pb(3, json!({}), json!([dip(&["901.1", "902.2"], 0.5, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    let (bar, own, other) = (dmx(&e, BAR), dmx(&e, STRIP), dmx(&e, STRIP + 1));
    assert_eq!((bar, own, other), (255, 204, 255));
    assert_eq!(dmx(&e, BAR + 1), 255);
    up(&mut e, 2, 1.0, 0.025);
    e.tick(0.025);
    at(&e, BAR, 128);
    assert_eq!(
        dmx(&e, BAR + 1),
        255,
        "the master dips it, not the cell too"
    );
    at(&e, STRIP, 102);
    at(&e, STRIP + 1, 128);
    up(&mut e, 2, 0.0, 0.05);
    up(&mut e, 3, 1.0, 0.05);
    e.tick(0.05);
    // A dip on one cell: the bar's virtual cell Dimmer, the strip's own channel.
    assert_eq!(dmx(&e, BAR), 255);
    at(&e, BAR + 1, 128);
    at(&e, STRIP, 204);
    at(&e, STRIP + 1, 128);
    // Released it fades out there too.
    e.release_playback(3, 0.05).unwrap();
    e.tick(0.075);
    at(&e, BAR + 1, 128);
    at(&e, STRIP + 1, 128);
    tick_to(&mut e, 0.075, 10.0);
    at(&e, BAR + 1, 255);
    at(&e, STRIP + 1, 255);
}

// ---------- FX-107: the fader is the depth ----------

#[test]
fn fx_107_the_fader_opens_and_closes_it_without_a_jump() {
    for size in [ShapeSize::Fader, ShapeSize::Fixed, ShapeSize::HtpFader] {
        let mut e = rig(json!([
            look(1.0),
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)]))
        ]));
        edit(&mut e, 2, |p| p.shape_size = size);
        up(&mut e, 1, 1.0, 0.0);
        for (i, (level, expected)) in [(0.0, 255), (0.01, 252), (0.5, 128), (1.0, 0), (0.5, 128)]
            .into_iter()
            .enumerate()
        {
            let t = i as f64 * TICK;
            up(&mut e, 2, level, t);
            e.tick(t);
            at(&e, P1, expected);
        }
    }
}

#[test]
fn fx_107_fade_in_and_delay_count_on_a_memory_and_on_a_list_that_starts() {
    let cue =
        json!({ "values": {}, "effects": [dip(&["201"], 1.0, 0.0)], "delay": 0.5, "fade_in": 2.0 });
    let list = json!({ "tracking": true, "fader": "KillWithOff", "fire_first_cue": true,
        "loop": "StopOnFinal" });
    for playback in [
        json!({ "id": 2, "cues": [cue.clone()] }),
        json!({ "id": 2, "list": list, "cues": [cue.clone(), { "values": {} }] }),
    ] {
        let mut e = rig(json!([look(1.0), playback]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 255);
        tick_to(&mut e, 0.0, 0.5);
        at(&e, P1, 255);
        tick_to(&mut e, 0.5, 1.5);
        at(&e, P1, 128);
        tick_to(&mut e, 1.5, 2.6);
        at(&e, P1, 0);
    }
}

#[test]
fn fx_107_a_timelines_fader_counts() {
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
        { "id": 9, "kind": "Timeline", "timeline": { "length": 10000, "tracks": [
            { "playback": 2, "clips": [ { "id": 1, "start": 0, "points": [[0, 1.0], [5000, 1.0]] } ] } ] } }
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 9, 0.5, 0.0);
    e.cuelist(Some(9), ListAction::Go, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.5);
    at(&e, P1, 128);
}

#[test]
fn fx_107_flash_dips_in_full_and_let_go_ends_it() {
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    e.set_flash(2, true, 0.0).unwrap();
    e.tick(0.0);
    at(&e, P1, 128);
    e.set_flash(2, false, 0.025).unwrap();
    e.tick(0.025);
    at(&e, P1, 255);
}

#[test]
fn fx_107_swop_on_a_playback_that_only_dips_is_flash() {
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
        pb(3, json!({ "202": { "Dimmer": 1.0 } }), json!([]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    e.set_swop(2, true, 0.0).unwrap();
    for i in 0..4 {
        e.tick(f64::from(i) * TICK);
        at(&e, P1, 128);
    }
    // Another Swop still silences the rest, whichever was pressed last.
    e.set_swop(3, true, 0.1).unwrap();
    e.tick(0.1);
    assert_eq!((dmx(&e, P1), dmx(&e, P2)), (0, 255));
    e.set_swop(2, false, 0.125).unwrap();
    e.set_swop(2, true, 0.125).unwrap();
    e.tick(0.125);
    assert_eq!((dmx(&e, P1), dmx(&e, P2)), (0, 255));
    e.set_swop(3, false, 0.15).unwrap();
    e.tick(0.15);
    at(&e, P1, 128);
    e.set_swop(2, false, 0.175).unwrap();
    e.tick(0.175);
    at(&e, P1, 255);
}

#[test]
fn fx_107_swop_on_a_dip_with_an_intensity_or_a_chase_of_its_own_stays_swop() {
    let d = || dip(&["201"], 0.5, 0.0);
    let list = json!({ "tracking": true, "fader": "KillWithOff", "fire_first_cue": true,
        "loop": "StopOnFinal" });
    let mut chase = wave("Sine", &["202"], 1.0, 60.0, "Over");
    chase["stack"] = json!("Add");
    for playback in [
        pb(2, json!({ "202": { "Dimmer": 1.0 } }), json!([d()])),
        pb(2, json!({}), json!([d(), chase])),
        // The second cue only dips, but the first one's level is tracked into it.
        json!({ "id": 2, "list": list, "cues": [
            { "values": { "202": { "Dimmer": 1.0 } } }, { "values": {}, "effects": [d()] } ] }),
    ] {
        let mut e = rig(json!([look(1.0), playback.clone()]));
        up(&mut e, 1, 1.0, 0.0);
        e.tick(0.0);
        e.set_swop(2, true, 0.025).unwrap();
        e.tick(0.025);
        if e.playback(2).unwrap().cues.len() > 1 {
            e.cuelist(Some(2), ListAction::Go, 0.05).unwrap();
        }
        e.tick(0.05);
        assert_eq!(dmx(&e, P1), 0, "{playback}");
    }
}

// ---------- FX-108: letting go ----------

#[test]
fn fx_108_a_released_dip_lets_the_light_back_evenly() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
            json!({ "release_time": 2.0 })
        )
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    e.release_playback(2, 0.0).unwrap();
    e.tick(1.0);
    at(&e, P1, 0);
    for i in 1..=80 {
        e.tick(1.0 + f64::from(i) * TICK);
        let expected = 255.0 * f64::from(i) * TICK / 2.0;
        at(&e, P1, expected.round() as u8);
        let releasing = e.playback_state(2).unwrap().is_releasing();
        assert_eq!(releasing, i < 80, "shown as releasing at {i}");
    }
}

#[test]
fn fx_108_the_wave_runs_on_while_it_fades_and_a_new_fire_keeps_its_clock() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 60.0)])),
            json!({ "release_time": 4.0 })
        )
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.0);
    e.release_playback(2, 1.0).unwrap();
    // The release counts from the next tick, at 1.025.
    tick_to(&mut e, 1.0, 2.5);
    at(&e, P1, 255);
    tick_to(&mut e, 2.5, 3.025);
    // 2 s of 4: half the depth; the wave is at its foot (θ 3.025).
    at(&e, P1, 128);
    // Fired again at 25 %: the fall is still deeper, and the wave stands where it was.
    up(&mut e, 2, 0.0, 3.025);
    up(&mut e, 2, 0.25, 3.025);
    e.tick(3.05);
    at(&e, P1, 132);
    tick_to(&mut e, 3.05, 4.0);
    // 2.975 s of 4: 25.6 %, the fall and the fader are about even.
    at(&e, P1, 190);
    tick_to(&mut e, 4.0, 4.5);
    at(&e, P1, 255);
    tick_to(&mut e, 4.5, 6.0);
    at(&e, P1, 191);
}

/// Whatever the release times and the order, a Release of the look and the dip only goes down.
#[test]
fn fx_108_a_release_of_look_and_dip_only_goes_down() {
    for start in [1.0, 1.25, 1.3, 1.6] {
        for (look_time, dip_time) in [(2.0, 2.0), (5.0, 0.0), (0.0, 5.0), (2.0, 5.0), (5.0, 2.0)] {
            for order in [vec![1, 2], vec![2, 1], vec![]] {
                let what = format!("from {start}, look {look_time} s, dip {dip_time} s, {order:?}");
                let mut e = rig(json!([
                    with(look(1.0), json!({ "release_time": look_time })),
                    with(
                        pb(2, json!({}), json!([dip(&["201"], 1.0, 60.0)])),
                        json!({ "release_time": dip_time })
                    )
                ]));
                up(&mut e, 1, 1.0, 0.0);
                up(&mut e, 2, 1.0, 0.0);
                e.tick(0.0);
                tick_to(&mut e, 0.0, start);
                let from = dmx(&e, P1);
                if order.is_empty() {
                    e.release_scope(ReleaseScope::All, start).unwrap();
                }
                for id in order {
                    e.release_playback(id, start).unwrap();
                }
                only_down(&mut e, P1, start, start + TICK, &what);
                if look_time > 0.0 {
                    at(&e, P1, from);
                }
                only_down(&mut e, P1, start + TICK, start + 1.025, &what);
                if look_time > 0.0 {
                    // Even: 1 s of the look's release time is gone.
                    let left = f64::from(from) * (1.0 - 1.0 / look_time);
                    at(&e, P1, left.round() as u8);
                }
                only_down(&mut e, P1, start + 1.025, start + 6.0, &what);
                assert_eq!(dmx(&e, P1), 0, "{what}");
            }
        }
    }
}

#[test]
fn fx_108_a_cue_that_holds_both_goes_down_from_where_it_is() {
    let mut e = rig(json!([with(
        pb(
            1,
            json!({ "201": { "Dimmer": 1.0 } }),
            json!([dip(&["201"], 1.0, 60.0)])
        ),
        json!({ "release_time": 2.0 })
    )]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.25);
    at(&e, P1, 128);
    e.release_playback(1, 0.25).unwrap();
    e.tick(0.275);
    at(&e, P1, 128);
    only_down(&mut e, P1, 0.275, 1.275, "both");
    at(&e, P1, 64);
    only_down(&mut e, P1, 1.275, 2.4, "both");
    assert_eq!(dmx(&e, P1), 0);
}

/// "It starts from the level it has on stage": a chase of its own counts as well as a dip.
#[test]
fn fx_108_a_level_a_chase_drives_falls_from_where_it_is() {
    let mut e = rig(json!([with(
        pb(
            1,
            json!({ "201": { "Dimmer": 1.0 } }),
            json!([wave("Sine", &["201"], 1.0, 60.0, "Over")])
        ),
        json!({ "release_time": 2.0 })
    )]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.25);
    at(&e, P1, 128);
    e.release_playback(1, 0.25).unwrap();
    e.tick(0.275);
    at(&e, P1, 128);
    only_down(&mut e, P1, 0.275, 2.4, "chase");
    assert_eq!(dmx(&e, P1), 0);
}

#[test]
fn fx_108_a_release_does_not_start_from_a_dip_that_cannot_reach_the_look() {
    let mut e = rig(json!([
        with(
            look(1.0),
            json!({ "priority": "High", "release_time": 2.0 })
        ),
        pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    at(&e, P1, 255);
    e.release_playback(1, 0.0).unwrap();
    e.tick(0.025);
    at(&e, P1, 255);
    tick_to(&mut e, 0.025, 1.025);
    at(&e, P1, 128);
}

#[test]
fn fx_108_released_twice_the_deeper_one_counts() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
            json!({ "release_time": 4.0 })
        )
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    e.release_playback(2, 0.0).unwrap();
    e.tick(0.025);
    tick_to(&mut e, 0.025, 1.025);
    at(&e, P1, 64); // 75 % deep
    up(&mut e, 2, 0.0, 1.025);
    up(&mut e, 2, 0.1, 1.025);
    e.tick(1.05);
    e.release_playback(2, 1.05).unwrap();
    e.tick(1.075);
    at(&e, P1, 65);
}

#[test]
fn fx_108_a_group_ends_it_as_it_ends_an_intensity() {
    let cue = |effects: Json| json!({ "values": {}, "effects": effects, "fade_out": 2.0 });
    for (mode, later) in [(0, 255), (1, 128)] {
        let mut e = rig(json!([
            look(1.0),
            { "id": 2, "group": 1, "fader_mode": mode, "cues": [cue(json!([dip(&["201"], 1.0, 0.0)]))] },
            with(pb(3, json!({ "202": { "Dimmer": 1.0 } }), json!([])), json!({ "group": 1 }))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 0);
        up(&mut e, 3, 1.0, 0.025);
        e.tick(0.025);
        at(&e, P1, if mode == 0 { 255 } else { 0 });
        tick_to(&mut e, 0.025, 1.025);
        at(&e, P1, later);
        tick_to(&mut e, 1.025, 2.1);
        at(&e, P1, 255);
    }
}

#[test]
fn fx_108_a_look_a_group_ends_falls_from_its_dipped_level() {
    let mut e = rig(json!([
        { "id": 1, "group": 1, "fader_mode": 1,
          "cues": [ { "values": { "201": { "Dimmer": 1.0 } }, "fade_out": 2.0 } ] },
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
        with(pb(3, json!({ "202": { "Dimmer": 1.0 } }), json!([])), json!({ "group": 1 }))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    at(&e, P1, 128);
    up(&mut e, 3, 1.0, 0.025);
    e.tick(0.025);
    at(&e, P1, 128);
    tick_to(&mut e, 0.025, 1.025);
    at(&e, P1, 64);
}

/// A list of two cues, each with a fade of 2 s, on playback 2 over a look at full.
fn go(first: Json, second: Json) -> Engine {
    let cue = |effects: Json| json!({ "values": {}, "effects": effects, "fade_in": 2.0, "track": "Block" });
    let mut e = rig(json!([
        look(1.0),
        { "id": 2, "cues": [cue(first), cue(second)],
          "list": { "tracking": false, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal" } }
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 3.0);
    e.cuelist(Some(2), ListAction::Go, 3.0).unwrap();
    e.tick(3.0);
    e
}

#[test]
fn fx_108_on_a_go_a_dip_fades_in_and_out() {
    let d = || json!([dip(&["201"], 1.0, 0.0)]);
    let mut e = go(d(), json!([]));
    at(&e, P1, 0);
    tick_to(&mut e, 3.0, 4.0);
    at(&e, P1, 128);
    tick_to(&mut e, 4.0, 5.1);
    at(&e, P1, 255);
    let mut e = go(json!([]), d());
    at(&e, P1, 255);
    tick_to(&mut e, 3.0, 4.0);
    at(&e, P1, 128);
    tick_to(&mut e, 4.0, 5.1);
    at(&e, P1, 0);
}

/// The same sine as a dip and as a chase does not pair (a changed blend would change at once, FX-92):
/// they crossfade.
#[test]
fn fx_108_a_dip_and_a_chase_of_the_same_shape_crossfade() {
    let d = || json!([dip(&["201"], 1.0, 0.0)]);
    let over = || json!([wave("Sine", &["201"], 1.0, 0.0, "Over")]);
    for (first, second) in [(d(), over()), (over(), d())] {
        let mut e = go(first, second);
        let mut last = dmx(&e, P1);
        for i in 1..=100 {
            e.tick(3.0 + f64::from(i) * TICK);
            let now = dmx(&e, P1);
            assert!(
                now.abs_diff(last) <= 8,
                "a jump: {last} -> {now} at tick {i}"
            );
            last = now;
        }
    }
    // Two dips of one shape do pair: the size fades, 100 % to 50 %.
    let mut e = go(d(), json!([dip(&["201"], 0.5, 0.0)]));
    at(&e, P1, 0);
    tick_to(&mut e, 3.0, 4.0);
    at(&e, P1, 64);
    tick_to(&mut e, 4.0, 5.1);
    at(&e, P1, 128);
}

/// Finding of #649: the look is on the strip, the dips are on its two cells, which have real channels.
#[test]
fn fx_108_a_dip_on_the_cells_of_a_whole_look_starts_the_fall_per_cell() {
    let full = json!({ "902": { "Dimmer": 1.0 } });
    for (look_time, dip_time) in [(2.0, 2.0), (5.0, 0.0)] {
        let mut e = rig(json!([
            with(
                pb(1, full.clone(), json!([])),
                json!({ "release_time": look_time })
            ),
            with(
                pb(
                    2,
                    json!({}),
                    json!([dip(&["902.1"], 1.0, 0.0), dip(&["902.2"], 0.5, 0.0)])
                ),
                json!({ "release_time": dip_time })
            )
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        assert_eq!((dmx(&e, STRIP), dmx(&e, STRIP + 1)), (0, 128));
        e.release_scope(ReleaseScope::All, 0.0).unwrap();
        e.tick(0.025);
        assert_eq!((dmx(&e, STRIP), dmx(&e, STRIP + 1)), (0, 128));
        only_down(&mut e, STRIP, 0.025, 1.025, "the cell at the bottom");
        at(&e, STRIP + 1, (128.0 * (1.0 - 1.0 / look_time)) as u8);
    }
}

/// Finding of #649, older than dips: 50 % with its own relative sine of 50 % at its low point stands at 25 %.
#[test]
fn fx_108_a_release_counts_the_relative_effects_that_go_with_it() {
    let mut low = wave("Sine", &["201"], 0.5, 0.0, "Over");
    low["params"]["mode"] = json!("Relative");
    let two = json!({ "release_time": 2.0 });
    let half = json!({ "201": { "Dimmer": 0.5 } });
    for own in [true, false] {
        let (a, b) = if own {
            (json!([low.clone()]), json!([]))
        } else {
            (json!([]), json!([low.clone()]))
        };
        let mut e = rig(json!([
            with(pb(1, half.clone(), a), two.clone()),
            with(pb(2, json!({}), b), two.clone())
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        let from = dmx(&e, P1);
        assert!(from < 70, "{from}");
        e.release_scope(ReleaseScope::All, 0.0).unwrap();
        e.tick(0.025);
        at(&e, P1, from);
        tick_to(&mut e, 0.025, 1.025);
        at(&e, P1, from / 2);
    }
    // One that stays on goes on acting on the light that falls: nothing jumps, and nothing counts twice.
    let mut e = rig(json!([
        with(pb(1, half, json!([])), two),
        pb(2, json!({}), json!([low]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    let from = dmx(&e, P1);
    e.release_playback(1, 0.0).unwrap();
    e.tick(0.025);
    at(&e, P1, from);
}

/// FIX-217: release commands that arrive between two ticks go as one command does, whatever their order: what went
/// first still counts for what was on stage.
#[test]
fn fx_108_releases_within_one_tick_go_as_one() {
    let lamps = ["201", "901", "901.1", "902", "902.1"];
    let level = |l: f32| {
        let all = lamps.map(|id| (id.to_string(), json!({ "Dimmer": l })));
        Json::Object(all.into_iter().collect())
    };
    let low = |mode: &str, blend: &str| {
        let mut w = wave("Sine", &lamps, 0.5, 0.0, blend);
        w["params"]["mode"] = json!(mode);
        json!([w])
    };
    let none = || json!([]);
    // What lowers or covers the look, beside a look at 50 %.
    for (what, over, priority) in [
        (
            "relative",
            pb(1, json!({}), low("Relative", "Over")),
            "Normal",
        ),
        (
            "dip",
            pb(1, json!({}), low("Absolute", "Multiply")),
            "Normal",
        ),
        (
            "shape on top",
            pb(1, json!({}), low("Absolute", "Over")),
            "High",
        ),
        ("look on top", pb(1, level(0.1), none()), "High"),
        ("look below", pb(1, level(0.8), none()), "Low"),
    ] {
        for (first, second) in [(2.0, 2.0), (0.0, 4.0), (4.0, 1.0)] {
            // `None`: one command for all.
            let run = |order: Option<[u32; 3]>| {
                let mut e = rig(json!([
                    with(
                        over.clone(),
                        json!({ "priority": priority, "release_time": first })
                    ),
                    with(pb(2, level(0.5), none()), json!({ "release_time": second })),
                    with(
                        pb(3, json!({ "202": { "Dimmer": 1.0 } }), none()),
                        json!({ "release_time": 1.0 })
                    ),
                ]));
                for id in [1, 2, 3] {
                    up(&mut e, id, 1.0, 0.0);
                }
                tick_to(&mut e, 0.0, 0.5);
                match order {
                    None => e.release_scope(ReleaseScope::All, 0.5).unwrap(),
                    Some(ids) => {
                        for (i, id) in (0_u8..).zip(ids) {
                            e.release_playback(id, 0.5 + 0.005 * f64::from(i)).unwrap();
                        }
                    }
                }
                (21..=200)
                    .map(|i| {
                        e.tick(f64::from(i) * TICK);
                        [P1, P2, BAR, BAR + 1, BAR + 4, STRIP, STRIP + 1].map(|a| dmx(&e, a))
                    })
                    .collect::<Vec<_>>()
            };
            let one = run(None);
            for order in [[1, 2, 3], [2, 1, 3], [3, 1, 2], [2, 3, 1]] {
                for (i, (a, b)) in run(Some(order)).iter().zip(&one).enumerate() {
                    assert!(
                        a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1),
                        "{what}, {first} s and {second} s, {order:?}, tick {i}: {a:?}, in one command {b:?}"
                    );
                }
            }
        }
    }
}

/// FIX-217: a playback that is fired again within the tick stands; the one released after it falls beside it.
#[test]
fn fx_108_one_fired_again_within_the_tick_is_not_taken_along() {
    let mut e = rig(json!([
        with(look(0.8), json!({ "release_time": 2.0 })),
        with(
            pb(2, json!({ "202": { "Dimmer": 0.5 } }), json!([])),
            json!({ "release_time": 2.0 })
        ),
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    e.release_playback(1, 0.0).unwrap();
    up(&mut e, 1, 0.0, 0.0);
    up(&mut e, 1, 1.0, 0.0);
    e.release_playback(2, 0.0).unwrap();
    tick_to(&mut e, 0.0, 3.0);
    at(&e, P1, 204);
    at(&e, P2, 0);
}

/// A look under one of a higher priority is not on stage: released together, it does not flash up when the
/// one on top is gone.
#[test]
fn fx_108_a_look_that_is_not_on_stage_does_not_flash_up_on_the_way_out() {
    for level in [0.0, 0.3] {
        let mut e = rig(json!([
            with(look(1.0), json!({ "release_time": 5.0 })),
            with(
                pb(2, json!({ "201": { "Dimmer": level } }), json!([])),
                json!({ "release_time": 1.0, "priority": "High" })
            )
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, (level * 255.0) as u8);
        e.release_scope(ReleaseScope::All, 0.0).unwrap();
        only_down(&mut e, P1, 0.0, 5.2, &format!("on top at {level}"));
        assert_eq!(dmx(&e, P1), 0);
    }
}

/// Finding of #649: a chase that releases itself while Swop is held on a playback that only dips, which is a Flash.
#[test]
fn fx_107_a_chase_that_ends_under_a_swop_on_a_dip_falls_from_its_dipped_level() {
    for swop in [0.0, 1.0] {
        let mut e = rig(json!([
            { "id": 1, "kind": "Chase", "release_time": 2.0, "chase": { "bpm": 60.0, "crossfade": 0.0,
                "direction": "Forward", "loop": "Release", "speed_source": "Free" },
              "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] },
            pb(2, json!({}), json!([dip(&["201"], 0.8, 0.0)])),
            pb(3, json!({}), json!([dip(&["202"], 0.5, 0.0)]))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        let (mut last, mut i) = (51, 0);
        while i < 120 {
            let t = f64::from(i) * TICK;
            // Held from the start, or pressed for the very tick in which the chase ends.
            if (t - swop).abs() < 1e-9 {
                e.set_swop(3, true, t).unwrap();
            }
            e.tick(t);
            let now = dmx(&e, P1);
            let falling = e.playback_state(1).unwrap().activated.is_none();
            assert_eq!(falling, t > 0.99, "{t}");
            assert!(
                now <= last && last - now <= 1,
                "Swop from {swop}: {last} -> {now} at {t}"
            );
            last = now;
            i += 1;
        }
        assert!(last < 10, "{last}");
    }
}

/// Review of #650: a look at Low that falls beside one at High says nothing under a Normal look or shape that stays (ENG-03).
#[test]
fn fx_108_a_fall_never_rises_above_a_look_of_higher_priority_that_stays() {
    let full = |level: f32| json!({ "201": { "Dimmer": level }, "901": { "Dimmer": level } });
    let low = json!({ "priority": "Low", "release_time": 10.0 });
    let high = json!({ "priority": "High", "release_time": 1.0 });
    for shape in [false, true] {
        let stays = if shape {
            let wave = |m| wave("Sine", &[m], 0.3, 0.0, "Over");
            pb(2, json!({}), json!([wave("201"), wave("901")]))
        } else {
            pb(2, full(0.3), json!([]))
        };
        let run = |with_low: bool| {
            let mut e = rig(json!([
                with(pb(1, full(1.0), json!([])), low.clone()),
                stays.clone(),
                with(pb(3, full(0.8), json!([])), high.clone()),
                pb(4, json!({}), json!([dip(&["901.1"], 0.5, 0.0)])),
            ]));
            up(&mut e, 1, if with_low { 1.0 } else { 0.0 }, 0.0);
            for id in 2..=4 {
                up(&mut e, id, 1.0, 0.0);
            }
            e.tick(0.0);
            for id in [1, 3] {
                e.release_playback(id, 0.0).unwrap();
            }
            (1..=60)
                .map(|i| {
                    e.tick(f64::from(i) * TICK);
                    [P1, BAR, BAR + 1].map(|a| dmx(&e, a))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(true), run(false), "shape {shape}");
    }
}

/// Review of #650: what covers a fall for a moment and stays does not end it when something else is released (PBK-27, 47).
#[test]
fn fx_108_a_covered_fall_comes_back_as_it_was_after_an_unrelated_release() {
    for cover in ["swop", "high", "shape"] {
        let run = |unrelated: bool| {
            let two = json!({ "201": { "Dimmer": 1.0 }, "901": { "Dimmer": 1.0 }, "902": { "Dimmer": 1.0 } });
            let dark = json!({ "201": { "Dimmer": 0.1 }, "901": { "Dimmer": 0.1 }, "902": { "Dimmer": 0.1 } });
            let high = match cover {
                "high" => dark,
                "shape" => json!({}),
                _ => json!({ "301": { "Dimmer": 1.0 } }),
            };
            let shape = if cover == "shape" {
                json!([wave("Sine", &["201", "901", "902"], 0.3, 60.0, "Over")])
            } else {
                json!([])
            };
            let mut e = rig(json!([
                with(pb(1, two, json!([])), json!({ "release_time": 10.0 })),
                pb(2, json!({ "202": { "Dimmer": 1.0 } }), json!([])),
                with(pb(3, high, shape), json!({ "priority": "High" })),
                pb(4, json!({}), json!([dip(&["901.1", "902.1"], 0.5, 0.0)])),
            ]));
            for id in [1, 2, 4] {
                up(&mut e, id, 1.0, 0.0);
            }
            e.tick(0.0);
            e.release_playback(1, 0.0).unwrap();
            (1..=80)
                .map(|i| {
                    let t = f64::from(i) * TICK;
                    match (i, cover) {
                        (20, "swop") => e.set_swop(3, true, t).unwrap(),
                        (30, "swop") => e.set_swop(3, false, t).unwrap(),
                        (20, _) => up(&mut e, 3, 1.0, t),
                        (30, _) => up(&mut e, 3, 0.0, t),
                        _ => {}
                    }
                    if i == 25 && unrelated {
                        e.release_playback(2, t).unwrap();
                    }
                    e.tick(t);
                    [P1, BAR, BAR + 1, STRIP, STRIP + 1].map(|a| dmx(&e, a))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(true), run(false), "{cover}");
    }
}

/// A chase of one cell of bar 901 at a time that stays on.
fn cell_chase(id: u32) -> Json {
    let step =
        |a: f32| json!({ "values": { "901.1": { "Dimmer": a }, "901.2": { "Dimmer": 1.0 - a } } });
    json!({ "id": id, "kind": "Chase", "chase": { "bpm": 240.0, "crossfade": 0.0, "direction": "Forward",
        "loop": "Loop", "speed_source": "Free" }, "cues": [step(1.0), step(0.0)] })
}

/// Second review of #650: who holds a virtual cell Dimmer and stays keeps it while the master falls (ENG-03).
#[test]
fn fx_108_a_falling_master_leaves_the_cells_to_who_holds_them() {
    let bar = |time: f32| {
        with(
            pb(1, json!({ "901": { "Dimmer": 1.0 } }), json!([])),
            json!({ "release_time": time }),
        )
    };
    for priority in ["Low", "Normal", "High"] {
        let dark = pb(2, json!({ "901.1": { "Dimmer": 0.0 } }), json!([]));
        let mut e = rig(json!([
            bar(10.0),
            with(dark, json!({ "priority": priority }))
        ]));
        up(&mut e, 1, 1.0, 0.0);
        e.tick(0.0);
        e.release_playback(1, 0.0).unwrap();
        tick_to(&mut e, 0.0, 0.5);
        at(&e, BAR + 1, 255);
        up(&mut e, 2, 1.0, 0.5);
        tick_to(&mut e, 0.5, 2.0);
        at(&e, BAR + 1, 0);
        at(&e, BAR + 4, 255);
    }
    // A chase over the cells runs on, under a dip that stays too.
    for dips in [false, true] {
        let run = |release: bool| {
            let mut e = rig(json!([
                bar(4.0),
                cell_chase(2),
                pb(3, json!({}), json!([dip(&["901.1", "901.2"], 0.5, 0.0)]))
            ]));
            up(&mut e, 1, 1.0, 0.0);
            up(&mut e, 2, 1.0, 0.0);
            if dips {
                up(&mut e, 3, 1.0, 0.0);
            }
            e.tick(0.0);
            if release {
                e.release_playback(1, 0.0).unwrap();
            }
            (1..=140)
                .map(|i| {
                    e.tick(f64::from(i) * TICK);
                    [BAR + 1, BAR + 4].map(|a| dmx(&e, a))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(true), run(false), "dips {dips}");
    }
}

/// FX-108, ENG-32: a cell without a Dimmer channel of its own goes evenly from its light on stage to 0 with its master,
/// also beside something that stays on it; an effect that stays on it runs on.
#[test]
fn fx_108_a_cell_goes_evenly_with_its_master_beside_what_stays_on_it() {
    let look = |cell: Option<f32>| {
        let mut values = json!({ "901": { "Dimmer": 1.0 } });
        if let Some(cell) = cell {
            values["901.1"] = json!({ "Dimmer": cell });
        }
        with(pb(1, values, json!([])), json!({ "release_time": 2.0 }))
    };
    let cell = |id: u32, level: f32, priority: &str| {
        with(
            pb(id, json!({ "901.1": { "Dimmer": level } }), json!([])),
            json!({ "priority": priority, "release_time": 2.0 }),
        )
    };
    let light = |e: &Engine| f64::from(dmx(e, BAR)) * f64::from(dmx(e, BAR + 1)) / 255.0;
    // The light of cell 1 with the look released, `also` with it and the rest standing; `on_cell` is what the cell
    // gives at the moment of the Release.
    let falls = |all: Json, also: &[u32], what: &str, on_cell: f64| {
        let ids: Vec<u32> = (all.as_array().unwrap().iter())
            .map(|p| p["id"].as_u64().unwrap() as u32)
            .collect();
        let mut e = rig(all);
        for id in ids {
            up(&mut e, id, 1.0, 0.0);
        }
        e.tick(0.0);
        for id in [1].iter().chain(also) {
            e.release_playback(*id, 0.0).unwrap();
        }
        for i in 0..80 {
            e.tick(f64::from(i + 1) * TICK);
            let k = f64::from(i) * TICK / 2.0;
            let expected = 255.0 * (1.0 - k) * on_cell;
            let got = light(&e);
            assert!(
                (got - expected).abs() < 2.5,
                "{what}, tick {}: {got:.1}, expected {expected:.1}",
                i + 1
            );
        }
    };
    falls(
        json!([look(Some(0.2)), cell(2, 1.0, "Low")]),
        &[],
        "a look of lower priority stays",
        0.2,
    );
    falls(
        json!([look(Some(0.2)), cell(2, 0.6, "Normal")]),
        &[],
        "a look of the same priority stays",
        0.6,
    );
    falls(
        json!([look(Some(0.2)), cell(2, 0.8, "Normal")]),
        &[2],
        "another one goes too",
        0.8,
    );
    // A chase that stays runs on, whether the look that goes held the cells or not.
    let mut e = rig(json!([look(Some(0.2)), cell_chase(2)]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    e.release_playback(1, 0.0).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for i in 1..=20 {
        e.tick(f64::from(i) * TICK);
        seen.insert(dmx(&e, BAR + 1) == 255);
    }
    assert_eq!(seen.len(), 2, "the chase stands still");
}

/// FIX-220: the light of cell 1 of bar 901, 0 to 255: its master Dimmer times its own.
fn cell_1(e: &Engine) -> f64 {
    f64::from(dmx(e, BAR)) * f64::from(dmx(e, BAR + 1)) / 255.0
}

/// A look on the bar and on its first cell, released over `time`.
fn bar_look(id: u32, bar: Option<f32>, cell: Option<f32>, time: f32) -> Json {
    let mut values = json!({});
    for (item, level) in [("901", bar), ("901.1", cell)] {
        if let Some(level) = level {
            values[item] = json!({ "Dimmer": level });
        }
    }
    with(pb(id, values, json!([])), json!({ "release_time": time }))
}

/// FIX-220: the light of cell 1 per tick from the first, with what `act` does before each tick.
fn cell_light(playbacks: Json, ticks: u32, mut act: impl FnMut(&mut Engine, u32, f64)) -> Vec<f64> {
    let mut e = rig(playbacks);
    let mut out = Vec::new();
    for i in 0..ticks {
        let t = f64::from(i) * TICK;
        act(&mut e, i, t);
        e.tick(t);
        out.push(cell_1(&e));
    }
    out
}

/// FX-108: a cell with a level of its own goes evenly from there to 0 with its master.
#[test]
fn fx_108_a_cell_with_a_low_level_of_its_own_goes_evenly() {
    for level in [0.0, 0.2, 0.4, 0.6, 1.0] {
        let look = bar_look(1, Some(1.0), Some(level), 2.0);
        let got = cell_light(json!([look]), 100, |e, i, t| match i {
            0 => up(e, 1, 1.0, t),
            1 => e.release_playback(1, t).unwrap(),
            _ => (),
        });
        for (i, light) in got.iter().enumerate().skip(1) {
            let k = ((i - 1) as f64 * TICK / 2.0).min(1.0);
            let own = f64::from(level);
            let expected = 255.0 * (1.0 - k) * own;
            assert!(
                (light - expected).abs() < 2.5,
                "{level}, tick {i}: {light:.1}, expected {expected:.1}"
            );
        }
    }
}

/// FIX-220: one look holds the bar and another the cell: the light goes down only, whichever goes first.
#[test]
fn fx_108_a_cell_of_another_look_does_not_get_lighter_when_the_last_one_goes() {
    for time in [0.0, 1.0, 4.0] {
        for (bar_at, cell_at) in [(1, 1), (1, 40), (40, 1)] {
            let looks = json!([
                bar_look(1, Some(1.0), None, 4.0),
                bar_look(2, None, Some(0.3), time)
            ]);
            let got = cell_light(looks, 240, |e, i, t| {
                if i == 0 {
                    up(e, 1, 1.0, t);
                    up(e, 2, 1.0, t);
                }
                for (id, at) in [(1, bar_at), (2, cell_at)] {
                    if i == at {
                        e.release_playback(id, t).unwrap();
                    }
                }
            });
            // With the bar still held by a look that stands, the cell comes back to it.
            let from = bar_at.max(1) as usize;
            for (i, w) in got.windows(2).enumerate().skip(from) {
                assert!(
                    w[1] <= w[0] + 1.5,
                    "{time} s, bar at {bar_at}, cell at {cell_at}, tick {i}: {w:?}"
                );
            }
            assert!(got.last().unwrap() < &1.0);
        }
    }
}

/// FIX-220: what comes up on the bar or on the cell while they fall is merged live, by priority and level, and nothing
/// jumps when its fader moves slowly.
#[test]
fn fx_108_a_look_that_comes_up_beside_a_held_cell_does_not_make_it_jump() {
    let falling = || bar_look(1, Some(1.0), Some(0.2), 4.0);
    let run = |other: Option<(Json, &str)>, slow: bool| {
        let mut all = vec![falling()];
        let on = other.is_some();
        if let Some((look, priority)) = other {
            all.push(with(look, json!({ "priority": priority })));
        }
        cell_light(json!(all), 200, |e, i, t| match i {
            0 => up(e, 1, 1.0, t),
            1 => e.release_playback(1, t).unwrap(),
            20..=119 if on && slow => up(e, 2, (i - 19) as f32 / 100.0, t),
            20 if on => up(e, 2, 1.0, t),
            _ => (),
        })
    };
    let alone = run(None, false);
    // On the bar, slowly: the cell goes over to it without a step.
    for (level, priority) in [
        (0.05, "Normal"),
        (0.5, "Normal"),
        (1.0, "Normal"),
        (1.0, "Low"),
    ] {
        let got = run(Some((bar_look(2, Some(level), None, 1.0), priority)), true);
        for (i, w) in got.windows(2).enumerate().take(150) {
            assert!(
                (w[1] - w[0]).abs() < 8.0,
                "bar at {level}, {priority}, tick {i}: {w:?}"
            );
        }
    }
    // On the cell: a lower priority changes nothing, the same one shows when it is higher, a higher one always.
    let bar = |i: usize| 255.0 * (1.0 - (i as f64 - 1.0) * TICK / 4.0);
    for (level, priority) in [
        (1.0, "Low"),
        (0.1, "Normal"),
        (0.5, "Normal"),
        (0.0, "High"),
        (0.7, "High"),
    ] {
        let got = run(Some((bar_look(2, None, Some(level), 1.0), priority)), false);
        for i in 25..150 {
            let own = bar(i) * f64::from(level);
            let expected = match priority {
                "Low" => alone[i],
                "Normal" => alone[i].max(own),
                _ => own,
            };
            assert!(
                (got[i] - expected).abs() < 3.0,
                "cell at {level}, {priority}, tick {i}: {:.1}, expected {expected:.1}",
                got[i]
            );
        }
    }
}

/// FIX-220: an effect of a playback that stays runs on over the cell while the bar falls.
#[test]
fn fx_108_an_effect_that_stays_on_a_cell_is_not_held() {
    for mode in ["Absolute", "Relative"] {
        let run = |release: bool| {
            let mut w = wave("Sine", &["901.1"], 0.8, 120.0, "Over");
            w["params"]["mode"] = json!(mode);
            let mut e = rig(json!([
                bar_look(1, Some(1.0), None, 4.0),
                pb(2, json!({}), json!([w]))
            ]));
            up(&mut e, 1, 1.0, 0.0);
            up(&mut e, 2, 1.0, 0.0);
            tick_to(&mut e, 0.0, 0.2);
            if release {
                e.release_playback(1, 0.2).unwrap();
            }
            (9..=160)
                .map(|i| {
                    e.tick(f64::from(i) * TICK);
                    dmx(&e, BAR + 1)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(true), run(false), "{mode}");
    }
}

/// FIX-220: a cover (a Swop, a look on top, a group master pulled down) wears nothing off: after it the cell is where
/// it would have been, also when something else was released meanwhile.
#[test]
fn fx_108_a_held_cell_comes_back_as_it_was_after_a_cover() {
    let run = |cover: &str, unrelated: bool| {
        let master = json!({ "id": 7, "kind": "GroupMaster",
            "master": { "group": 2, "mode": "Scale", "scale": 100, "enabled": true, "level": 1.0 } });
        let looks = json!([
            bar_look(1, Some(1.0), Some(0.2), 5.0),
            with(
                bar_look(2, Some(0.1), None, 0.0),
                json!({ "priority": "High" })
            ),
            pb(3, json!({ "202": { "Dimmer": 1.0 } }), json!([])),
            pb(4, json!({ "202": { "Dimmer": 0.5 } }), json!([])),
            master
        ]);
        cell_light(looks, 210, |e, i, t| {
            if i == 0 {
                for id in [1, 3, 4, 7] {
                    up(e, id, 1.0, t);
                }
            }
            if i == 1 {
                e.release_playback(1, t).unwrap();
            }
            if i == 40 || i == 80 {
                let on = i == 40;
                match cover {
                    "swop" => e.set_swop(3, on, t).unwrap(),
                    "look" => up(e, 2, if on { 1.0 } else { 0.0 }, t),
                    "master" => up(e, 7, if on { 0.1 } else { 1.0 }, t),
                    _ => (),
                }
            }
            if i == 60 && unrelated {
                e.release_playback(4, t).unwrap();
            }
        })
    };
    let alone = run("none", false);
    for cover in ["none", "swop", "look", "master"] {
        for unrelated in [false, true] {
            let got = run(cover, unrelated);
            for i in (0..40).chain(82..210) {
                assert!(
                    (got[i] - alone[i]).abs() < 2.0,
                    "{cover}, something else released {unrelated}, tick {i}: {:.1}, alone {:.1}",
                    got[i],
                    alone[i]
                );
            }
        }
    }
}

/// FIX-220: under a group master the cell falls from the light it has on stage; a frozen master Dimmer does not fall, so
/// there its cell comes back evenly, as before.
#[test]
fn fx_108_a_held_cell_goes_through_the_masters() {
    for (mode, at_rest) in [("Scale", 0.5), ("Limit", 0.3)] {
        let master = json!({ "id": 7, "kind": "GroupMaster",
            "master": { "group": 2, "mode": mode, "scale": 100, "enabled": true, "level": 1.0 } });
        let got = cell_light(
            json!([bar_look(1, Some(1.0), Some(0.2), 4.0), master]),
            180,
            |e, i, t| match i {
                0 => {
                    up(e, 1, 1.0, t);
                    up(e, 7, at_rest, t);
                }
                1 => e.release_playback(1, t).unwrap(),
                _ => (),
            },
        );
        for (i, w) in got.windows(2).enumerate() {
            assert!(w[1] <= w[0] + 1.5, "{mode}, tick {i}: {w:?}");
        }
        assert!(got.last().unwrap() < &1.0, "{mode}");
    }
    let got = cell_light(
        json!([bar_look(1, Some(1.0), Some(0.2), 4.0)]),
        180,
        |e, i, t| match i {
            0 => up(e, 1, 1.0, t),
            1 => {
                e.patch_freeze(&[901], Some(&["Dimmer".to_string()]), true)
                    .unwrap();
                e.release_playback(1, t).unwrap();
            }
            _ => (),
        },
    );
    for (i, w) in got.windows(2).enumerate() {
        assert!((w[1] - w[0]).abs() < 4.0, "frozen, tick {i}: {w:?}");
    }
}

/// FIX-220: a Limit master that clips the bar passes a flat master Dimmer, so there the factor of the cell may not rise.
#[test]
fn fx_108_a_cell_under_a_limit_does_not_come_back() {
    let master = json!({ "id": 7, "kind": "GroupMaster",
        "master": { "group": 2, "mode": "Limit", "scale": 100, "enabled": true, "level": 1.0 } });
    let got = cell_light(
        json!([
            bar_look(1, Some(1.0), Some(0.4), 1.0),
            bar_look(2, None, Some(1.0), 0.0),
            master
        ]),
        60,
        |e, i, t| match i {
            0 => {
                up(e, 1, 1.0, t);
                up(e, 2, 1.0, t);
                up(e, 7, 0.2, t);
            }
            1 => {
                e.release_scope(ReleaseScope::All, t).unwrap();
            }
            _ => (),
        },
    );
    let mut low = 255.0_f64;
    for (i, l) in got.iter().enumerate().skip(1) {
        assert!(*l <= low + 2.0, "tick {i}: {l} after {low}");
        low = low.min(*l);
    }
}

/// FIX-220: with an effect that is no dip a cell falls evenly from the light it has on stage, like a lamp with a Dimmer of
/// its own.
#[test]
fn fx_108_a_cell_with_a_released_effect_falls_from_its_level_on_stage() {
    for (own, wave_at, from) in [(0.4, "RampUp", 0.0), (0.4, "RampDown", 255.0)] {
        let look = with(
            pb(
                1,
                json!({ "901": { "Dimmer": 1.0 }, "901.1": { "Dimmer": own } }),
                json!([wave(wave_at, &["901.1"], 1.0, 0.0, "Over")]),
            ),
            json!({ "release_time": 2.0 }),
        );
        let got = cell_light(json!([look]), 90, |e, i, t| match i {
            0 => up(e, 1, 1.0, t),
            1 => e.release_playback(1, t).unwrap(),
            _ => (),
        });
        for (i, l) in got.iter().enumerate().skip(1) {
            let want = from * (1.0 - (i as f64 - 1.0) * TICK / 2.0).max(0.0);
            assert!(
                (l - want).abs() < 2.5,
                "{wave_at}, tick {i}: {l}, not {want}"
            );
        }
    }
}

/// FX-108, ENG-32: each look that goes keeps the level the cell had at that moment: beside one that goes at once, the other
/// goes on with the cell at 40 %.
#[test]
fn fx_108_a_look_that_goes_slower_keeps_the_level_of_the_cell() {
    let got = cell_light(
        json!([
            bar_look(1, Some(1.0), Some(0.4), 0.0),
            bar_look(2, Some(0.4), None, 2.0)
        ]),
        90,
        |e, i, t| match i {
            0 => {
                up(e, 1, 1.0, t);
                up(e, 2, 1.0, t);
            }
            1 => {
                e.release_playback(2, t).unwrap();
                e.release_playback(1, t).unwrap();
            }
            _ => (),
        },
    );
    for (i, l) in got.iter().enumerate().skip(1) {
        let want = 40.8 * (1.0 - (i as f64 - 1.0) * 0.025 / 2.0).max(0.0);
        assert!((l - want).abs() < 2.0, "tick {i}: {l}, not {want}");
    }
}

/// FIX-220: an HTP group master is a floor that stands, also under a fall that outranks the look below it: a full cell
/// stays at that floor while the look goes.
#[test]
fn fx_108_an_htp_master_holds_a_cell_under_a_fall_of_higher_priority() {
    let master = json!({ "id": 7, "kind": "GroupMaster",
        "master": { "group": 2, "mode": "Htp", "scale": 100, "enabled": true, "level": 0.0 } });
    let high = with(
        bar_look(1, Some(0.2), Some(1.0), 1.0),
        json!({ "priority": "VeryHigh" }),
    );
    let got = cell_light(
        json!([high, bar_look(2, Some(0.4), None, 1.0), master]),
        80,
        |e, i, t| match i {
            0 => {
                up(e, 1, 1.0, t);
                up(e, 2, 1.0, t);
                up(e, 7, 0.6, t);
            }
            1 => e.release_playback(1, t).unwrap(),
            _ => (),
        },
    );
    for (i, l) in got.iter().enumerate() {
        assert!((l - 153.0).abs() < 1.5, "tick {i}: {l}");
    }
}

/// FIX-220 (review of #652): a value on the bar that a timed Clear fades out counts by its level, not by its rank: the
/// limit of the cell neither goes nor comes at once.
#[test]
fn fx_108_eng_10_a_timed_clear_on_the_bar_does_not_switch_the_limit_of_its_cell() {
    for (own, below) in [(0.0, None), (0.4, None), (0.0, Some(0.5))] {
        let run = |hand: bool| {
            let mut looks = vec![bar_look(1, Some(1.0), Some(own), 4.0)];
            if let Some(level) = below {
                let low = bar_look(2, Some(level), None, 4.0);
                looks.push(with(low, json!({ "priority": "Low" })));
            }
            cell_light(json!(looks), 170, |e, i, t| match i {
                0 => {
                    up(e, 1, 1.0, t);
                    if below.is_some() {
                        up(e, 2, 1.0, t);
                    }
                    if hand {
                        select(e, &[901]);
                        e.set_programmer_level("Dimmer", 1.0).unwrap();
                    }
                }
                1 => {
                    if hand {
                        e.clear_timed(1.0, None).unwrap();
                    }
                    e.release_playback(1, t).unwrap();
                }
                _ => (),
            })
        };
        let (with_hand, without) = (run(true), run(false));
        for (i, two) in with_hand.windows(2).enumerate().take(60).skip(1) {
            let step = (two[1] - two[0]).abs();
            assert!(step < 8.0, "{own} {below:?}, tick {i}: {two:?}");
        }
        for (i, (a, b)) in with_hand.iter().zip(&without).enumerate() {
            // The Clear's own light: the bar at 1 - t, the cell on its way to full in 4 s.
            let t = (i as f64 - 1.0).max(0.0) * TICK;
            let own = f64::from(own);
            let cell = (own + (1.0 - own) * t / 4.0).min(1.0);
            let clear = 255.0 * (1.0 - t).max(0.0) * cell;
            // ENG-30: the hand covered look 1 when it was let go, so that counts for nothing any more: the look below
            // comes in as the Clear opens, on a cell on its way to full (ENG-32).
            if let Some(low) = below {
                let want = clear + 255.0 * f64::from(low) * t.min(1.0) * cell;
                assert!(
                    (a - want).abs() < 2.5,
                    "{own} {below:?}, tick {i}: {a:.1}, {want:.1}"
                );
                continue;
            }
            assert!(
                *a < b.max(clear) + 2.5,
                "{own} {below:?}, tick {i}: {a:.1}, {b:.1}, {clear:.1}"
            );
            // Nor does it come back once the Clear is over.
            assert!(
                t <= 1.0 || *a < 1.5,
                "{own}, tick {i}: {a:.1} after the Clear"
            );
        }
    }
}

/// FIX-217 (review of #652): a release that got no fall, its level still at 0, does not take an older fall along when
/// another playback goes in the same tick.
#[test]
fn pbk_47_a_release_without_a_fall_keeps_the_older_one() {
    let run = |other: &[u32]| {
        let mut one = with(look(0.8), json!({ "release_time": 2.0 }));
        one["cues"][0]["times"] = json!({ "fade_in": 1.0 });
        let two = with(
            pb(2, json!({ "202": { "Dimmer": 0.8 } }), json!([])),
            json!({ "release_time": 2.0 }),
        );
        let three = with(
            pb(3, json!({ "202": { "Dimmer": 0.5 } }), json!([])),
            json!({ "release_time": 2.0 }),
        );
        let mut e = rig(json!([one, two, three]));
        for id in 1..=3 {
            up(&mut e, id, 1.0, 0.0);
        }
        e.tick(0.0);
        e.release_playback(1, TICK).unwrap();
        up(&mut e, 1, 0.0, TICK);
        up(&mut e, 1, 1.0, TICK);
        e.release_playback(1, TICK).unwrap();
        for id in other {
            e.release_playback(*id, TICK).unwrap();
        }
        (1..90)
            .map(|i| {
                e.tick(f64::from(i) * TICK);
                dmx(&e, P1)
            })
            .collect::<Vec<_>>()
    };
    let alone = run(&[]);
    assert!(alone[1] > 190 && alone[88] == 0, "{alone:?}");
    assert_eq!(run(&[2]), alone);
    assert_eq!(run(&[2, 3]), alone);
}

/// FIX-224: a look that came up on a held cell and goes in its turn starts from the light on stage, also where its level
/// or priority makes the cell darker than the limit it had; an effect that comes and goes gives the held cell no light.
#[test]
fn fx_108_a_second_look_on_a_held_cell_goes_from_its_light_on_stage() {
    for own in [0.0, 0.2] {
        for time in [0.0, 1.0, 4.0, 30.0] {
            for (priority, level) in [("Normal", 0.8), ("High", 0.8), ("High", 0.1), ("Low", 0.8)] {
                let second = with(
                    bar_look(2, None, Some(level), time),
                    json!({ "priority": priority }),
                );
                let looks = json!([bar_look(1, Some(1.0), Some(own), 8.0), second]);
                let got = cell_light(looks, 340, |e, i, t| match i {
                    0 => up(e, 1, 1.0, t),
                    1 => e.release_playback(1, t).unwrap(),
                    20 => up(e, 2, 1.0, t),
                    60 => e.release_playback(2, t).unwrap(),
                    _ => (),
                });
                let case = format!("{own} {time} {priority} {level}");
                for (i, two) in got.windows(2).enumerate().skip(59) {
                    assert!(two[1] < two[0] + 1.5, "{case}, tick {i}: rises {two:?}");
                    assert!(two[1] > two[0] - 5.0, "{case}, tick {i}: drops {two:?}");
                }
                assert!(got[339] < 1.0, "{case}: {}", got[339]);
            }
        }
    }
    // Nothing but a dip comes and goes on it: the cell keeps its own limit.
    let looks = json!([
        bar_look(1, Some(1.0), Some(0.2), 8.0),
        with(
            pb(2, json!({}), json!([dip(&["901.1"], 0.5, 0.0)])),
            json!({ "release_time": 1.0 })
        ),
    ]);
    let got = cell_light(looks, 340, |e, i, t| match i {
        0 => up(e, 1, 1.0, t),
        1 => e.release_playback(1, t).unwrap(),
        20 => up(e, 2, 1.0, t),
        60 => e.release_playback(2, t).unwrap(),
        _ => (),
    });
    let most = got.iter().skip(1).fold(0.0_f64, |m, l| m.max(*l));
    assert!(most < 52.5, "{most}");
}

/// FIX-224: beside a look that stays on the cell, and under a group master at 60 %, a look that goes leaves no hole.
#[test]
fn fx_108_a_second_look_goes_evenly_beside_a_third_and_under_a_master() {
    for (master, third) in [(1.0, false), (0.6, false), (1.0, true), (0.6, true)] {
        let mut looks = vec![
            bar_look(1, Some(1.0), Some(0.0), 8.0),
            bar_look(2, None, Some(0.8), 4.0),
            json!({ "id": 7, "kind": "GroupMaster",
                "master": { "group": 2, "mode": "Scale", "scale": 100, "enabled": true, "level": 0.0 } }),
        ];
        if third {
            looks.push(bar_look(3, None, Some(0.0), 4.0));
        }
        let got = cell_light(json!(looks), 340, |e, i, t| match i {
            0 => {
                up(e, 1, 1.0, t);
                up(e, 7, master, t);
            }
            1 => e.release_playback(1, t).unwrap(),
            20 if third => up(e, 3, 1.0, t),
            21 => up(e, 2, 1.0, t),
            60 => e.release_playback(2, t).unwrap(),
            _ => (),
        });
        assert!(got[59] > 90.0, "{master} {third}: {}", got[59]);
        // Beside look 3 the cell goes to its 0 where the release of look 2 ends, as it did before cells were held.
        let end = if third { 219 } else { 339 };
        for (i, two) in got[..=end].windows(2).enumerate().skip(59) {
            assert!(
                two[1] < two[0] + 1.5,
                "{master} {third}, tick {i}: rises {two:?}"
            );
            assert!(
                two[1] > two[0] - 5.0,
                "{master} {third}, tick {i}: drops {two:?}"
            );
        }
    }
}

/// FIX-224: a look on the bar alone that goes while an older fall holds a cell of it takes over the light on stage: its own
/// fall gives the cell no more.
#[test]
fn fx_108_a_second_look_on_the_bar_goes_from_the_light_of_its_held_cell() {
    let priorities = ["Low", "Normal", "High"];
    for own in [0.0, 0.2] {
        for (first, second) in priorities.iter().flat_map(|a| priorities.map(|b| (*a, b))) {
            for bar in [0.4, 1.0] {
                let one = with(
                    bar_look(1, Some(1.0), Some(own), 4.0),
                    json!({ "priority": first }),
                );
                let two = with(
                    bar_look(2, Some(bar), None, 8.0),
                    json!({ "priority": second }),
                );
                let got = cell_light(json!([one, two]), 400, |e, i, t| match i {
                    0 => up(e, 1, 1.0, t),
                    1 => e.release_playback(1, t).unwrap(),
                    20 => up(e, 2, 1.0, t),
                    60 => e.release_playback(2, t).unwrap(),
                    _ => (),
                });
                // The cell may still rise on stage up to the moment of the Release itself.
                assert!(
                    got[60] < got[59] + 3.0,
                    "{own} {first} {second} {bar}: {:?}",
                    &got[59..61]
                );
                for (i, l) in got.iter().enumerate().skip(61) {
                    assert!(
                        *l < got[60] + 1.5,
                        "{own} {first} {second} {bar}, tick {i}: {:.0} to {l:.0}",
                        got[60]
                    );
                }
            }
        }
    }
}

/// FIX-225: a timed Clear of the hand on a held cell fades to the light the falls still give it, without a jump at its
/// end and without a climb.
#[test]
fn eng_10_a_timed_clear_on_a_held_cell_ends_without_a_jump() {
    for own in [0.0, 0.1, 0.2, 0.6] {
        for below in [None, Some(0.2)] {
            let mut looks = vec![bar_look(1, Some(1.0), Some(own), 8.0)];
            looks.extend(below.map(|l| bar_look(2, None, Some(l), 8.0)));
            let got = cell_light(json!(looks), 340, |e, i, t| match i {
                0 => up(e, 1, 1.0, t),
                1 => e.release_playback(1, t).unwrap(),
                10 if below.is_some() => up(e, 2, 1.0, t),
                20 => {
                    e.select_item(Item::cell(901, 1)).unwrap();
                    e.set_programmer_level("Dimmer", 0.3).unwrap();
                }
                40 => e.clear_timed(1.0, None).unwrap(),
                _ => (),
            });
            // A cell that stood higher than the hand is back at the start of the Clear: the higher counts (ENG-10).
            let start = if own > 0.3 { 40 } else { 39 };
            for (i, two) in got.windows(2).enumerate().skip(start) {
                assert!(
                    two[1] < two[0] + 1.5,
                    "{own} {below:?}, tick {i}: rises {two:?}"
                );
                assert!(
                    two[1] > two[0] - 4.0,
                    "{own} {below:?}, tick {i}: drops {two:?}"
                );
            }
        }
    }
}

/// FIX-226: a playback fired since the last tick was not on stage, so its Mask Shapes does not count for a fall worked out
/// before the next one, whatever the order of the commands and whether it goes again itself.
#[test]
fn fx_108_a_mask_fired_within_the_tick_does_not_count_for_a_fall() {
    let slow = |id, lamp: &str, level: f32, effects| {
        let look = pb(id, json!({ lamp: { "Dimmer": level } }), effects);
        with(look, json!({ "release_time": 4.0 }))
    };
    let shape = json!([wave("Sine", &["201"], 1.0, 0.0, "Over")]);
    // 1 is the shape at its bottom, 2 the mask, 3 another lamp; negative lets go.
    for order in [
        &[-1, 2][..],
        &[-1, 2, -3],
        &[2, -1],
        &[-1, 2, -2],
        &[-1, 2, -2, -3],
    ] {
        let mut e = rig(json!([
            slow(1, "201", 1.0, shape.clone()),
            slow(2, "201", 0.1, json!([])),
            slow(3, "202", 1.0, json!([])),
        ]));
        edit(&mut e, 2, |p| p.mask_shapes = vec![AttributeGroup::I]);
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 3, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 0);
        for &act in order {
            let id = i32::unsigned_abs(act);
            if act > 0 {
                up(&mut e, id, 1.0, TICK);
            } else {
                e.release_playback(id, TICK).unwrap();
            }
        }
        for i in 1..60 {
            e.tick(f64::from(i) * TICK);
            let light = dmx(&e, P1);
            assert!(light <= 26, "{order:?}, tick {i}: {light}");
        }
    }
}

/// FIX-220: random looks, effects and dips on a bar and its cells, all let go by one command or one by one within a tick:
/// no light gets lighter on the way out, whatever their priorities, times and group master.
#[test]
fn fx_108_nothing_gets_lighter_in_random_shows_let_go_as_a_whole() {
    let mut seed = 0_u64;
    let mut dice = move |n: u64| {
        seed = (seed.wrapping_add(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xD129_0F9B_5C2B_3A4D);
        (seed >> 33) % n
    };
    let lamps = ["201", "901", "901.1", "901.2", "902.1"];
    let mut failed = Vec::new();
    for case in 0..600 {
        let mut all = Vec::new();
        for id in 1..=4 {
            let (mut values, mut effects) = (json!({}), Vec::new());
            for lamp in lamps {
                if dice(2) == 0 {
                    values[lamp] = json!({ "Dimmer": dice(6) as f32 / 5.0 });
                }
            }
            if dice(2) == 0 {
                let blend = ["Over", "Multiply"][dice(2) as usize];
                let (size, bpm) = (0.2 * (1 + dice(5)) as f32, [0.0, 60.0][dice(2) as usize]);
                let mut w = wave("Sine", &[lamps[dice(5) as usize]], size, bpm, blend);
                if dice(3) == 0 && blend == "Over" {
                    w["params"]["mode"] = json!("Relative");
                }
                effects.push(w);
            }
            let priority = ["Low", "Normal", "Normal", "High"][dice(4) as usize];
            all.push(with(
                pb(id, values, json!(effects)),
                json!({ "priority": priority, "release_time": dice(4) as f32 * 0.8 }),
            ));
        }
        let mode = ["Scale", "Limit"][dice(2) as usize];
        all.push(json!({ "id": 7, "kind": "GroupMaster",
            "master": { "group": 2, "mode": mode, "scale": 100, "enabled": true, "level": 1.0 } }));
        let one_command = dice(2) == 0;
        let level = [1.0, 1.0, 0.4][dice(3) as usize];
        let mut e = rig(json!(all));
        for id in 1..=4 {
            up(&mut e, id, 1.0, 0.0);
        }
        up(&mut e, 7, level, 0.0);
        tick_to(&mut e, 0.0, 0.4);
        let light = |e: &Engine| {
            let bar = f64::from(dmx(e, BAR));
            let cell = |a| bar * f64::from(dmx(e, a)) / 255.0;
            [
                f64::from(dmx(e, P1)),
                cell(BAR + 1),
                cell(BAR + 4),
                f64::from(dmx(e, STRIP)),
            ]
        };
        let mut last = light(&e);
        if one_command {
            e.release_scope(ReleaseScope::All, 0.4).unwrap();
        } else {
            for id in [3, 1, 4, 2] {
                e.release_playback(id, 0.4).unwrap();
            }
        }
        for i in 17..=120 {
            e.tick(f64::from(i) * TICK);
            let now = light(&e);
            if let Some(n) = (0..4).find(|&n| now[n] > last[n] + 2.0) {
                failed.push(format!(
                    "case {case}, light {n}, tick {i}: {last:?} -> {now:?}\n{}",
                    json!(all)
                ));
                break;
            }
            last = now;
        }
    }
    assert!(
        failed.is_empty(),
        "{} of 600, first {}",
        failed.len(),
        failed[0]
    );
}

/// Third review of #650 (FIX-219): a look at VeryHigh that falls does not take one of a lower priority along over the
/// programmer or a Locate.
#[test]
fn eng_04_a_fall_stays_under_the_programmer_beside_one_at_very_high() {
    let level = |id: u32, time: f32, priority: &str| {
        with(
            pb(id, json!({ "201": { "Dimmer": 0.9 } }), json!([])),
            json!({ "priority": priority, "release_time": time }),
        )
    };
    for (normal, located) in [
        ("Low", false),
        ("Normal", false),
        ("High", false),
        ("Normal", true),
    ] {
        let run = |with_low: bool| {
            let mut e = rig(json!([level(1, 5.0, normal), level(2, 1.0, "VeryHigh")]));
            up(&mut e, 1, if with_low { 1.0 } else { 0.0 }, 0.0);
            up(&mut e, 2, 1.0, 0.0);
            select(&mut e, &[201]);
            if located {
                e.locate(&[AttributeGroup::I]).unwrap();
            } else {
                e.set_programmer_level("Dimmer", 0.02).unwrap();
            }
            e.tick(0.0);
            e.release_scope(ReleaseScope::All, 0.0).unwrap();
            (1..=90)
                .map(|i| {
                    e.tick(f64::from(i) * TICK);
                    dmx(&e, P1)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(true), run(false), "{normal}");
        let hand = if located { 255 } else { 5 };
        assert_eq!(run(true).last(), Some(&hand), "{normal}: the hand holds");
    }
}

/// Second review of #650: the falls go through the group masters like what stands (GRM-06).
#[test]
fn fx_108_a_fall_under_a_group_master_does_not_get_lighter_when_a_look_comes_up() {
    for (mode, at_rest) in [("Scale", 0.5), ("Limit", 0.3)] {
        let master = json!({ "id": 7, "kind": "GroupMaster",
            "master": { "group": 2, "mode": mode, "scale": 100, "enabled": true, "level": 0.0 } });
        let mut e = rig(json!([
            with(
                pb(1, json!({ "901": { "Dimmer": 0.5 } }), json!([])),
                json!({ "release_time": 4.0 })
            ),
            pb(
                2,
                json!({ "901": { "Dimmer": 1.0 }, "901.1": { "Dimmer": 0.0 } }),
                json!([])
            ),
            master
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 7, at_rest, 0.0);
        e.tick(0.0);
        e.release_playback(1, 0.0).unwrap();
        tick_to(&mut e, 0.0, 0.5);
        let light = |e: &Engine| f64::from(dmx(e, BAR)) * f64::from(dmx(e, BAR + 1)) / 255.0;
        let mut last = light(&e);
        assert!(last > 50.0, "{mode}: {last}");
        up(&mut e, 2, 1.0, 0.5);
        for i in 21..=200 {
            e.tick(f64::from(i) * TICK);
            let now = light(&e);
            assert!(now <= last + 1.5, "{mode}: {last} -> {now} at tick {i}");
            last = now;
        }
        assert!(last < 1.0, "{mode}: {last}");
    }
}

/// Two looks fall while two others come up and go, by fader or Swop: a release of something else on another lamp
/// changes nothing for them.
#[test]
fn fx_108_a_release_leaves_the_falls_of_others_alone() {
    let mut seed = 0_u64;
    let mut dice = move |n: u64| {
        seed = (seed.wrapping_add(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xD129_0F9B_5C2B_3A4D);
        (seed >> 33) % n
    };
    let lamps = ["201", "901", "901.1"];
    for case in 0..300 {
        let mut all = vec![pb(8, json!({ "202": { "Dimmer": 1.0 } }), json!([]))];
        for id in 1..=4 {
            let (mut values, mut effects) = (json!({}), Vec::new());
            for lamp in lamps {
                if dice(2) == 0 {
                    values[lamp] = json!({ "Dimmer": dice(6) as f32 / 5.0 });
                }
            }
            if dice(2) == 0 {
                let blend = ["Over", "Multiply"][dice(2) as usize];
                let (size, bpm) = (0.2 * (1 + dice(5)) as f32, [0.0, 60.0][dice(2) as usize]);
                let mut wave = wave("Sine", &[lamps[dice(3) as usize]], size, bpm, blend);
                if dice(3) == 0 && blend == "Over" {
                    wave["params"]["mode"] = json!("Relative");
                }
                effects.push(wave);
            }
            let priority = ["Low", "Normal", "Normal", "High"][dice(4) as usize];
            all.push(with(
                pb(id, values, json!(effects)),
                json!({ "priority": priority, "release_time": 1 + dice(4) }),
            ));
        }
        // When 1 and 2 go; when 3 and 4 come and go, and whether by Swop; when 8 goes.
        let falls = [1 + dice(8), 1 + dice(8)];
        let covers = [3, 4].map(|id| {
            let from = 1 + dice(20);
            (id, from, from + 2 + dice(20), dice(3) == 0)
        });
        let when = 3 + dice(38);
        let run = |unrelated: bool| {
            let mut e = rig(json!(all));
            for id in [1, 2, 8] {
                up(&mut e, id, 1.0, 0.0);
            }
            e.tick(0.0);
            let mut seen = Vec::new();
            for i in 1..=50 {
                let t = i as f64 * TICK;
                for (id, at) in (1..).zip(falls) {
                    if i == at {
                        e.release_playback(id, t).unwrap();
                    }
                }
                for (id, from, to, swop) in covers {
                    if i == from || i == to {
                        match swop {
                            true => e.set_swop(id, i == from, t).unwrap(),
                            false => up(&mut e, id, if i == from { 1.0 } else { 0.0 }, t),
                        }
                    }
                }
                if i == when && unrelated {
                    e.release_playback(8, t).unwrap();
                }
                e.tick(t);
                let bar = f64::from(dmx(&e, BAR));
                let cell = |a| (bar * f64::from(dmx(&e, a)) / 255.0).round() as i32;
                seen.push([i32::from(dmx(&e, P1)), cell(BAR + 1), cell(BAR + 4)]);
            }
            seen
        };
        for (i, (a, b)) in (1..).zip(run(true).into_iter().zip(run(false))) {
            let same = a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= 2);
            assert!(
                same,
                "case {case}, tick {i}: {a:?}, without the release at {when} {b:?}\n{falls:?} {covers:?}\n{}",
                json!(all)
            );
        }
    }
}

// ---------- FX-109: what ends it at once ----------

#[test]
fn fx_109_the_fader_to_0_ends_it_and_mode_1_fades_it() {
    for (mode, later) in [(0, 255), (1, 128), (2, 255)] {
        let mut e = rig(json!([
            look(1.0),
            { "id": 2, "fader_mode": mode, "release_time": 4.0, "cues": [
                { "values": {}, "effects": [dip(&["201"], 1.0, 0.0)], "fade_out": 2.0 } ] }
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, 0);
        up(&mut e, 2, 0.0, 0.025);
        e.tick(0.025);
        at(&e, P1, if mode == 1 { 0 } else { 255 });
        tick_to(&mut e, 0.025, 1.025);
        at(&e, P1, later);
        tick_to(&mut e, 1.025, 2.1);
        at(&e, P1, 255);
    }
}

#[test]
fn fx_109_the_fader_to_0_ends_an_older_fall_too() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
            json!({ "release_time": 4.0 })
        )
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    e.release_playback(2, 0.0).unwrap();
    e.tick(0.025);
    // On an inactive playback the fader only makes it ready to fire: the release goes on.
    up(&mut e, 2, 0.0, 0.05);
    e.tick(0.05);
    at(&e, P1, 2);
    up(&mut e, 2, 0.5, 0.075);
    e.tick(0.075);
    at(&e, P1, 3);
    up(&mut e, 2, 0.0, 0.1);
    e.tick(0.1);
    at(&e, P1, 255);
}

#[test]
fn fx_109_a_swop_elsewhere_stops_it_and_its_fall() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
            json!({ "release_time": 4.0 })
        )
    ]));
    up(&mut e, 2, 1.0, 0.0);
    e.set_swop(1, true, 0.0).unwrap();
    e.tick(0.0);
    at(&e, P1, 255);
    e.release_playback(2, 0.0).unwrap();
    e.tick(0.025);
    at(&e, P1, 255);
}

#[test]
fn fx_109_a_look_of_higher_priority_ends_it() {
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
        with(
            pb(3, json!({ "201": { "Dimmer": 0.5 } }), json!([])),
            json!({ "priority": "High" })
        )
    ]));
    for id in 1..=2 {
        up(&mut e, id, 1.0, 0.0);
    }
    e.tick(0.0);
    at(&e, P1, 0);
    up(&mut e, 3, 1.0, 0.025);
    e.tick(0.025);
    at(&e, P1, 128);
}

#[test]
fn fx_109_the_masters_and_blackout_work_after_it() {
    let master = |mode: &str| {
        json!({ "id": 9, "kind": "GroupMaster", "master":
            { "group": 1, "mode": mode, "scale": 100, "enabled": true, "level": 0.5 } })
    };
    // A look at full dipped to 50 % (size 0.5); the master at 50 %, then at 75 %.
    for (mode, half, higher) in [("Scale", 64, 96), ("Htp", 128, 191), ("Limit", 128, 128)] {
        let mut e = rig(json!([
            look(1.0),
            pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
            master(mode)
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        e.tick(0.0);
        at(&e, P1, half);
        up(&mut e, 9, 0.75, 0.025);
        e.tick(0.025);
        at(&e, P1, higher);
        up(&mut e, 9, 0.25, 0.05);
        e.tick(0.05);
        at(
            &e,
            P1,
            if mode == "Scale" {
                32
            } else if mode == "Htp" {
                128
            } else {
                64
            },
        );
    }
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)]))
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.set_grand_master(0.5).unwrap();
    e.tick(0.0);
    at(&e, P1, 64);
    e.set_dbo(true);
    e.tick(0.025);
    assert_eq!(dmx(&e, P1), 0);
}

#[test]
fn fx_109_a_lamp_dipped_to_0_does_not_count_as_dark_for_move_in_dark() {
    let list = json!({ "id": 1, "cues": [
            { "values": { "301": { "Dimmer": 1.0, "Pan": 0.0 } } },
            { "values": { "301": { "Dimmer": 0.0 } } },
            { "values": { "301": { "Dimmer": 1.0, "Pan": 1.0 } } } ],
        "list": { "tracking": true, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal",
            "move_in_dark": "Early", "mid_delay": 0.0, "mid_fade": 0.5 } });
    for (lit, moves) in [(true, false), (false, true)] {
        let mut e = rig(json!([
            list,
            pb(2, json!({ "301": { "Dimmer": 1.0 } }), json!([])),
            pb(3, json!({}), json!([dip(&["301"], 1.0, 0.0)]))
        ]));
        if lit {
            up(&mut e, 2, 1.0, 0.0);
        }
        up(&mut e, 3, 1.0, 0.0);
        up(&mut e, 1, 1.0, 0.0);
        e.tick(0.0);
        assert_eq!(dmx(&e, SPOT), 0);
        tick_to(&mut e, 0.0, 0.5);
        e.cuelist(Some(1), ListAction::Go, 0.5).unwrap();
        tick_to(&mut e, 0.5, 2.5);
        assert_eq!(dmx(&e, SPOT), 0);
        assert_eq!(dmx(&e, PAN), if moves { 255 } else { 0 }, "lit {lit}");
    }
}

// ---------- FX-110: it shows why the stage is dark ----------

/// The dips `explain` names on par `fixture`'s Dimmer.
fn named(e: &Engine, fixture: u32) -> Vec<(u32, f32)> {
    let all = e.explain(fixture).unwrap();
    let dimmer = all.iter().find(|x| x.name == "Dimmer").unwrap();
    (dimmer.modifiers.iter())
        .filter_map(|m| match m {
            Modifier::Dip { playback, factor } => Some((*playback, *factor)),
            _ => None,
        })
        .collect()
}

#[test]
fn fx_110_explain_names_the_dip_that_acted_and_its_factor() {
    let mut e = rig(json!([
        look(0.8),
        pb(2, json!({}), json!([dip(&["201", "202"], 0.5, 0.0)])),
        pb(3, json!({}), json!([dip(&["201"], 0.75, 0.0)])),
    ]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    assert_eq!(named(&e, 201), []);
    up(&mut e, 2, 1.0, 0.025);
    e.tick(0.025);
    assert_eq!(named(&e, 201), [(2, 0.5)]);
    // The look stays the source; the value is what leaves.
    let all = e.explain(201).unwrap();
    assert_eq!(
        all[0].base.source,
        Source::Playback { id: 1, cue: None },
        "the look still gives the level"
    );
    // The deepest one is named, and nothing on a lamp nobody lights.
    up(&mut e, 3, 1.0, 0.05);
    e.tick(0.05);
    assert_eq!(named(&e, 201), [(3, 0.25)]);
    assert_eq!(named(&e, 202), []);
    // A dip that takes nothing away (its fader low, its wave at the top) is not named.
    select(&mut e, &[201]);
    e.set_programmer_level("Dimmer", 1.0).unwrap();
    e.tick(0.075);
    assert_eq!(named(&e, 201), [], "the hand is not dipped");
}

#[test]
fn fx_110_a_released_dip_is_named_until_it_is_gone() {
    let mut e = rig(json!([
        look(1.0),
        with(
            pb(2, json!({}), json!([dip(&["201"], 1.0, 0.0)])),
            json!({ "release_time": 2.0 })
        )
    ]));
    up(&mut e, 1, 1.0, 0.0);
    up(&mut e, 2, 1.0, 0.0);
    e.tick(0.0);
    assert!(e.dips(2) && !e.dips(1));
    e.release_playback(2, 0.0).unwrap();
    e.tick(0.025);
    tick_to(&mut e, 0.025, 1.025);
    let n = named(&e, 201);
    assert!(
        n.len() == 1 && n[0].0 == 2 && (n[0].1 - 0.5).abs() < 0.01,
        "{n:?}"
    );
    assert!(e.dips(2), "while it fades out");
    tick_to(&mut e, 1.025, 2.1);
    assert_eq!(named(&e, 201), []);
    assert!(!e.dips(2));
}

#[test]
fn fx_110_dips_follows_the_fader_and_the_current_cue_and_holds_dip_the_stored_one() {
    let list = json!({ "tracking": true, "fader": "KillWithOff", "fire_first_cue": true,
        "loop": "StopOnFinal" });
    let mut e = rig(json!([
        look(1.0),
        { "id": 2, "list": list, "cues": [
            { "values": { "202": { "Dimmer": 1.0 } } },
            { "values": {}, "effects": [dip(&["201"], 0.5, 0.0)] },
            { "values": { "202": { "Dimmer": 0.5 } } },
            { "values": {}, "effects": [dip(&["201"], 0.5, 0.0)], "track": "Block" } ] },
        pb(3, json!({}), json!([wave("Sine", &["201"], 1.0, 60.0, "Over")])),
    ]));
    assert!(!e.holds_dip(1) && e.holds_dip(2) && !e.holds_dip(3));
    assert!(!e.dips(2), "it is off");
    up(&mut e, 2, 1.0, 0.0);
    up(&mut e, 3, 1.0, 0.0);
    e.tick(0.0);
    assert!(!e.dips(2) && !e.dips(3));
    // Its own cue, then a cue that tracks it.
    for i in 0..3 {
        let t = 0.6 * (i + 1) as f64;
        e.cuelist(Some(2), ListAction::Go, t).unwrap();
        e.tick(t);
        assert!(e.dips(2), "cue {}", i + 2);
    }
    up(&mut e, 2, 0.0, 2.5);
    e.tick(2.5);
    assert!(!e.dips(2));
}

/// `dark` of a dip in the programmer: nothing under its first member.
#[test]
fn fx_110_a_dip_on_dark_lamps_says_there_is_no_light_to_dip() {
    let mut e = rig(json!([look(0.8)]));
    sine(&mut e, 201);
    let dark = |e: &Engine| e.programmer_view().effects[0].dark;
    e.tick(0.0);
    assert!(!dark(&e), "an effect that adds light is never dark");
    e.effect_set(EffectSet::Light(Light::Dips)).unwrap();
    e.tick(0.025);
    assert!(dark(&e));
    up(&mut e, 1, 1.0, 0.05);
    for i in 0..40 {
        e.tick(0.05 + f64::from(i) * TICK);
        assert!(!dark(&e), "the light under it, not after it: tick {i}");
    }
}

/// A chase of another playback is light to dip as well, though no level is held anywhere.
#[test]
fn fx_110_a_chase_under_a_dip_is_light() {
    let mut e = rig(json!([pb(
        1,
        json!({}),
        json!([wave("Sine", &["201"], 1.0, 60.0, "Over")])
    )]));
    up(&mut e, 1, 1.0, 0.0);
    sine(&mut e, 201);
    e.effect_set(EffectSet::Light(Light::Dips)).unwrap();
    for i in 0..40 {
        e.tick(f64::from(i) * TICK);
        assert!(!e.programmer_view().effects[0].dark, "tick {i}");
    }
}

// ---------- FX-111: choosing it ----------

/// The programmer's sine on the Dimmer of `fixture`.
fn sine(e: &mut Engine, fixture: u32) {
    select(e, &[fixture]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
}

#[test]
fn fx_111_the_switch_sets_mode_and_blend_and_the_entry_says_which() {
    let mut e = rig(json!([]));
    sine(&mut e, 201);
    let view = |e: &Engine| e.programmer_view().effects[0].clone();
    assert_eq!(view(&e).light, Some(Light::Adds));
    e.effect_set(EffectSet::Light(Light::Dips)).unwrap();
    let v = view(&e);
    assert_eq!(
        (v.light, v.blend, v.params.mode),
        (Some(Light::Dips), Blend::Multiply, Mode::Absolute)
    );
    // A dip has no Top, on the wheels either.
    e.set_effect_wheels(true);
    assert!(!e.wheel_layout().contains(&"Top".to_string()));
    e.effect_set(EffectSet::Light(Light::Adds)).unwrap();
    let v = view(&e);
    assert_eq!(
        (v.light, v.blend, v.params.mode),
        (Some(Light::Adds), Blend::Over, Mode::Absolute)
    );
    assert!(e.wheel_layout().contains(&"Top".to_string()));
    // Neither side is lit with another blend or mode, and either side brings it back.
    e.effect_set(EffectSet::Blend(Blend::Max)).unwrap();
    assert_eq!(view(&e).light, Some(Light::Other));
    e.effect_set(EffectSet::Light(Light::Dips)).unwrap();
    assert_eq!(view(&e).light, Some(Light::Dips));
    e.effect_set(EffectSet::Light(Light::Adds)).unwrap();
    e.effect_set(EffectSet::Mode(Mode::Relative)).unwrap();
    assert_eq!(view(&e).light, Some(Light::Other));
    e.effect_set(EffectSet::Light(Light::Dips)).unwrap();
    assert_eq!(view(&e).params.mode, Mode::Absolute);
    assert!(e.effect_set(EffectSet::Light(Light::Other)).is_err());
    assert_eq!(view(&e).light, Some(Light::Dips));
}

#[test]
fn fx_111_an_entry_that_cannot_dip_has_no_switch_and_refuses_it() {
    let mut e = rig(json!([]));
    select(&mut e, &[301]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: Some("Pan".into()),
    })
    .unwrap();
    let before = e.programmer_view().effects[0].clone();
    assert_eq!(before.light, None);
    assert!(e.effect_set(EffectSet::Light(Light::Dips)).is_err());
    assert!(e.effect_set(EffectSet::Light(Light::Adds)).is_err());
    assert_eq!(e.programmer_view().effects[0], before);
    // A pixel effect has it with output Dimmer only.
    let mut e = rig(json!([]));
    select(&mut e, &[201, 202]);
    e.effect_apply(&EffectApply::Look("Ripple".into())).unwrap();
    assert_eq!(e.programmer_view().effects[0].light, Some(Light::Adds));
}

#[test]
fn fx_111_every_look_starts_on_adds() {
    let mut e = rig(json!([look(1.0)]));
    for l in LOOKS.iter() {
        e.clear();
        e.clear();
        select(&mut e, &[201, 202, 301, 251]);
        if e.effect_apply(&EffectApply::Look(l.name.into())).is_err() {
            continue;
        }
        let v = e.programmer_view().effects;
        for x in &v {
            assert!(
                !matches!(x.light, Some(Light::Dips)),
                "{} starts as a dip",
                l.name
            );
        }
    }
}

// ---------- FX-112: Easy ----------

/// In a solo section a playback that only dips leaves the looks up; a look still puts it out.
#[test]
fn fx_112_in_a_solo_section_a_dip_leaves_the_looks_up() {
    let list = json!({ "tracking": true, "fader": "KillWithOff", "fire_first_cue": true,
        "loop": "StopOnFinal" });
    let mut e = rig(json!([
        look(1.0),
        pb(2, json!({}), json!([dip(&["201"], 0.5, 0.0)])),
        pb(3, json!({ "202": { "Dimmer": 1.0 } }), json!([])),
        // It dips and holds a level of its own: a look like any.
        pb(4, json!({ "202": { "Dimmer": 1.0 } }), json!([dip(&["201"], 0.5, 0.0)])),
        { "id": 5, "list": list, "cues": [
            { "values": {}, "effects": [dip(&["201"], 0.5, 0.0)] },
            { "values": { "202": { "Dimmer": 1.0 } } } ] },
    ]));
    let tile = |id: u32| json!({ "kind": "look", "playback": id });
    e.set_easy(
        serde_json::from_value(json!([ { "name": "Looks", "solo": true,
            "tiles": [tile(1), tile(2), tile(3), tile(4), tile(5)] } ]))
        .unwrap(),
    )
    .unwrap();
    let mut now = 0.0;
    let mut tap = |e: &mut Engine, tile: usize| {
        now += 0.025;
        e.easy_tap(0, tile, None, now).unwrap();
        e.tick(now);
        [1, 2, 3, 4, 5].map(|id| e.playback_state(id).map_or(0.0, |s| s.level))
    };
    assert_eq!(tap(&mut e, 0), [1.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(tap(&mut e, 1), [1.0, 1.0, 0.0, 0.0, 0.0]);
    at(&e, P1, 128);
    // The list starts on a cue that only dips.
    assert_eq!(tap(&mut e, 4), [1.0, 1.0, 0.0, 0.0, 1.0]);
    assert_eq!(tap(&mut e, 2), [0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(tap(&mut e, 3), [0.0, 0.0, 0.0, 1.0, 0.0]);
}

// ---------- SHW-54: an older show keeps its light ----------

fn meta() -> Meta {
    Meta {
        name: "Dips".into(),
        created: "2026-12-27T09:00:00Z".into(),
        modified: "2026-12-27T09:00:00Z".into(),
        app_version: "0.14.0".into(),
    }
}

/// A look on 1, and on 2 a wave, a map on Dimmer, a map on both and a cue pointing at a palette, all
/// absolute with `blend`.
fn older(blend: &str) -> Json {
    let c = |v: f32| json!({ "r": v, "g": v, "b": v });
    let map = |attributes: Json, output: &str, members: Json| {
        json!({ "shape": { "Map": "Radial" }, "attributes": attributes, "members": members, "blend": blend,
            "map": { "output": output }, "colours": [c(1.0), c(0.2)],
            "params": { "size": 0.8, "bpm": 60.0, "mode": "Absolute" } })
    };
    let mut pointing = wave("Triangle", &["301"], 0.5, 30.0, blend);
    pointing["palette"] = json!(7);
    let mut e = rig(json!([
        look(0.6),
        pb(
            2,
            json!({}),
            json!([
                wave("Sine", &["201"], 0.7, 60.0, blend),
                map(json!(["Dimmer"]), "Dimmer", json!(["202"])),
                map(json!(["Colour", "Dimmer"]), "Both", json!(["251"])),
                pointing,
            ])
        )
    ]));
    let mut show: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    show["palettes"] = json!({ "next_id": 8, "palettes": [ { "id": 7, "number": 1, "window": "Colours",
        "handle": 1, "legend": "Wave", "icon": null, "global": {}, "shared": {}, "fixtures": {}, "effects": [ { "shape": { "Wave": "Triangle" }, "attributes": ["Dimmer"], "blend": blend,
            "params": { "size": 0.9, "bpm": 60.0, "mode": "Absolute" } } ] } ] });
    e.tick(0.0);
    show
}

fn blends(show: &Show) -> Vec<Blend> {
    (show.playbacks.playbacks.iter())
        .flat_map(|p| &p.cues)
        .flat_map(|c| &c.effects)
        .map(|x| x.blend)
        .collect()
}

#[test]
fn shw_54_an_older_show_keeps_its_light() {
    assert_eq!(SCHEMA_VERSION, 35);
    let run = |show: &Show| {
        let (mut e, warnings) = Engine::from_show(show);
        assert!(warnings.is_empty(), "{warnings:?}");
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        (0..80)
            .map(|i| {
                e.tick(f64::from(i) * TICK);
                e.frame(1).unwrap().slots()[..64].to_vec()
            })
            .collect::<Vec<_>>()
    };
    let mut old = older("Multiply");
    old["schema_version"] = json!(34);
    let (show, migrations) = Show::from_json(&old.to_string()).unwrap();
    assert_eq!(migrations.len(), 1, "{migrations:?}");
    assert!(migrations[0].starts_with("34 -> 35"), "{migrations:?}");
    // The map on both keeps its blend: it counts for the colour (FX-91).
    use Blend::{Multiply, Over};
    assert_eq!(blends(&show), [Over, Over, Multiply, Over]);
    let palettes = serde_json::to_value(&show.palettes).unwrap();
    assert_eq!(palettes["palettes"][0]["effects"][0]["blend"], "Multiply");
    // What 0.14.0 gave: the blend of a dimmer effect on a playback had no effect.
    let (mut over, _) = Show::from_json(&older("Over").to_string()).unwrap();
    for p in &mut over.playbacks.playbacks {
        for x in p.cues.iter_mut().flat_map(|c| &mut c.effects) {
            if x.attributes.len() > 1 {
                x.blend = Multiply;
            }
        }
    }
    assert_eq!(run(&show), run(&over));
}

#[test]
fn shw_54_a_dip_is_saved_and_loaded() {
    let new = older("Multiply");
    assert_eq!(new["schema_version"], json!(35));
    let (show, migrations) = Show::from_json(&new.to_string()).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    assert_eq!(blends(&show), [Blend::Multiply; 4]);
}

/// PBK-52, CUE-80: a Release between two ticks leaves the clocks of the others alone: a chase that ends just then still
/// goes by itself, and a Go that waits for its tick starts there.
#[test]
fn pbk_52_a_release_between_ticks_does_not_move_a_list_or_a_chase() {
    let one = |release: bool| {
        let once = json!({ "id": 1, "kind": "Chase", "release_time": 1.0, "chase": { "bpm": 60.0, "crossfade": 0.0,
            "direction": "Forward", "loop": "Release", "speed_source": "Free" },
            "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] });
        let list = json!({ "id": 2, "list": { "tracking": true, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal" },
            "cues": [ { "number": 1, "values": { "202": { "Dimmer": 0.2 } } },
                { "number": 2, "values": { "202": { "Dimmer": 1.0 } }, "fade_in": 1.0 } ] });
        let mut e = rig(json!([
            once,
            list,
            pb(3, json!({ "301": { "Dimmer": 1.0 } }), json!([]))
        ]));
        for id in 1..=3 {
            up(&mut e, id, 1.0, 0.0);
        }
        (0..100)
            .map(|i| {
                let t = f64::from(i) * TICK;
                if i == 40 {
                    e.cuelist(Some(2), ListAction::Go, t - 0.01).unwrap();
                    if release {
                        // The step of the chase is over, the tick that sees it still has to come.
                        e.release_playback(3, t).unwrap();
                    }
                }
                e.tick(t);
                (dmx(&e, P1), dmx(&e, P2))
            })
            .collect::<Vec<_>>()
    };
    let alone = one(false);
    assert_eq!(
        alone[99],
        (0, 255),
        "the chase is gone, the list in its second cue"
    );
    assert_eq!(one(true), alone);
}

/// FX-108: nothing gets lighter on the way out: a relative effect that goes later than the look it moves leaves that where
/// it had it, on a lamp and on a cell of a bar.
#[test]
fn fx_108_a_relative_effect_let_go_after_its_look_makes_nothing_lighter() {
    for (member, address, values) in [
        ("201", P1, json!({ "201": { "Dimmer": 0.6 } })),
        (
            "901.1",
            BAR + 1,
            json!({ "901": { "Dimmer": 1.0 }, "901.1": { "Dimmer": 0.6 } }),
        ),
    ] {
        let mut lower = 0;
        for at in (20..80).step_by(4) {
            let mut e = rig(json!([
                with(
                    pb(1, values.clone(), json!([])),
                    json!({ "release_time": 4.0 })
                ),
                with(
                    pb(
                        2,
                        json!({}),
                        json!([{ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": [member],
                        "params": { "size": 0.8, "bpm": 40.0, "mode": "Relative" } }])
                    ),
                    json!({ "release_time": 1.0 }),
                )
            ]));
            let light = |e: &Engine| match address {
                P1 => f64::from(dmx(e, P1)),
                _ => f64::from(dmx(e, BAR)) * f64::from(dmx(e, address)) / 255.0,
            };
            up(&mut e, 1, 1.0, 0.0);
            up(&mut e, 2, 1.0, 0.0);
            e.tick(0.0);
            e.release_playback(1, TICK).unwrap();
            let mut last = 0.0;
            for i in 1..180 {
                let t = f64::from(i) * TICK;
                if i == at {
                    let k = (t - TICK) / 4.0;
                    lower += u32::from(last < 153.0 * (1.0 - k) - 10.0);
                    e.release_playback(2, t).unwrap();
                }
                e.tick(t);
                let now = light(&e);
                // In the tick of the Release the wave may still be on its way up, by 11 at most.
                let most = if i == at { 12.0 } else { 1.5 };
                assert!(
                    i < at || now <= last + most,
                    "{member}, let go at {at}, tick {i}: {last:.1} to {now:.1}"
                );
                last = now;
            }
        }
        assert!(
            lower > 3,
            "{member}: the effect holds the light down in some of them"
        );
    }
}

/// FIX-223: a cell that a look keeps at 0 rises over the release time under a hand that stays on the bar, as one at 10 % does.
#[test]
fn prg_47_a_cell_kept_at_0_rises_over_the_release_time() {
    for own in [0.0, 0.1] {
        let got = cell_light(
            json!([bar_look(1, Some(1.0), Some(own), 4.0)]),
            170,
            |e, i, t| match i {
                0 => {
                    up(e, 1, 1.0, t);
                    select(e, &[901]);
                    e.set_programmer_level("Dimmer", 1.0).unwrap();
                }
                1 => e.release_playback(1, t).unwrap(),
                _ => (),
            },
        );
        for (i, light) in got.iter().enumerate().skip(1) {
            let k = ((i - 1) as f64 * TICK / 4.0).min(1.0);
            let own = f64::from(own);
            let want = 255.0 * (own + (1.0 - own) * k);
            assert!(
                (light - want).abs() < 2.5,
                "{own}, tick {i}: {light:.1}, {want:.1}"
            );
        }
    }
}

/// A relative sine on the Dimmer of `member`.
fn relative(member: &str, size: f64, bpm: f64) -> Json {
    json!([{ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": [member],
        "params": { "size": size, "bpm": bpm, "mode": "Relative" } }])
}

/// FX-108 (review of #679): a relative effect gives no light of its own, so let go with the look it moves it does not count
/// again at its own priority.
#[test]
fn fx_108_a_relative_effect_of_higher_priority_goes_with_its_look() {
    let run = |priority: &str| {
        let effect = pb(2, json!({}), relative("201", 0.6, 30.0));
        let mut e = rig(json!([
            with(look(0.5), json!({ "release_time": 2.0 })),
            with(effect, json!({ "release_time": 2.0, "priority": priority })),
        ]));
        up(&mut e, 1, 1.0, 0.0);
        up(&mut e, 2, 1.0, 0.0);
        (0..150)
            .map(|i| {
                let t = f64::from(i) * TICK;
                if i == 54 {
                    e.release_playback(1, t).unwrap();
                    e.release_playback(2, t).unwrap();
                }
                e.tick(t);
                dmx(&e, P1)
            })
            .collect::<Vec<_>>()
    };
    let same = run("Normal");
    assert!(same[53] > 150, "above its centre: {}", same[53]);
    assert!(same.windows(2).skip(54).all(|w| w[1] <= w[0]));
    assert_eq!(run("High"), same);
    assert_eq!(run("Low"), same);
}

/// ENG-10, PRG-20 (review of #679): a touch on the whole fixture ends its timed Clear, also on its cells with a Dimmer of
/// their own that a look let go meanwhile had.
#[test]
fn eng_10_a_touch_on_the_fixture_ends_the_clear_on_its_cells() {
    let both = json!({ "902": { "Dimmer": 1.0 }, "902.1": { "Dimmer": 1.0 } });
    let mut e = rig(json!([with(
        pb(1, both, json!([])),
        json!({ "release_time": 2.0 })
    )]));
    up(&mut e, 1, 1.0, 0.0);
    select(&mut e, &[902]);
    e.set_programmer_level("Dimmer", 1.0).unwrap();
    e.tick(0.0);
    e.release_playback(1, TICK).unwrap();
    e.clear_timed(8.0, None).unwrap();
    for i in 1..200 {
        let t = f64::from(i) * TICK;
        if i == 41 {
            select(&mut e, &[902]);
            e.set_programmer_level("Dimmer", 0.0).unwrap();
        }
        e.tick(t);
        let cells = (dmx(&e, STRIP), dmx(&e, STRIP + 1));
        assert_eq!(cells.0, cells.1, "tick {i}");
        assert!(i < 41 || cells == (0, 0), "tick {i}: {cells:?}");
    }
}

/// A small random generator (xorshift).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn of<X: Copy>(&mut self, all: &[X]) -> X {
        all[self.below(all.len())]
    }
}

/// PBK-52, FX-108 (review of #679): random looks and relative effects of all priorities on a par, a cell of a bar and cells
/// with a Dimmer of their own, let go within one tick while another may be on its way out already: the order makes no
/// difference and nothing gets lighter. `RELATIVE_SHOWS` sets how many.
#[test]
fn pbk_52_random_looks_and_effects_let_go_in_any_order() {
    let shows = std::env::var("RELATIVE_SHOWS").map_or(150, |n| n.parse().unwrap());
    for seed in 1..=shows {
        let mut r = Rng(seed * 7919 + 13);
        let count = 2 + r.below(3) as u32;
        let levels = [0.2, 0.4, 0.5, 0.7, 1.0];
        let mut looks = Vec::new();
        for id in 1..=count {
            let playback = if r.below(5) < 2 {
                let member = r.of(&["201", "901.1", "902.1", "902", "901"]);
                pb(
                    id,
                    json!({}),
                    relative(member, r.of(&[0.3, 0.6]), r.of(&[20.0, 30.0])),
                )
            } else {
                let mut values = json!({});
                for item in ["201", "901", "901.1", "902", "902.1"] {
                    if !item.contains('.') || r.below(2) == 0 {
                        values[item] = json!({ "Dimmer": (r.of(&levels)) });
                    }
                }
                pb(id, values, json!([]))
            };
            let priority = r.of(&["Low", "Normal", "High", "VeryHigh"]);
            let time = r.of(&[1.0, 2.0, 4.0]);
            looks.push(with(
                playback,
                json!({ "priority": priority, "release_time": time }),
            ));
        }
        let (early, at) = (r.below(2) == 0, 20 + r.below(60));
        let run = |ids: &[u32]| {
            let mut e = rig(json!(looks));
            for id in 1..=count {
                up(&mut e, id, 1.0, 0.0);
            }
            let light = |e: &Engine, a: u16| f64::from(dmx(e, a));
            (0..at + 170)
                .map(|i| {
                    let t = i as f64 * TICK;
                    if early && i == at - 12 {
                        e.release_playback(1, t).unwrap();
                    }
                    for id in ids.iter().filter(|_| i == at) {
                        e.release_playback(*id, t).unwrap();
                    }
                    e.tick(t);
                    let cell = light(&e, BAR) * light(&e, BAR + 1) / 255.0;
                    [light(&e, P1), cell, light(&e, STRIP), light(&e, STRIP + 1)]
                })
                .collect::<Vec<_>>()
        };
        let mut ids: Vec<u32> = (1 + u32::from(early)..=count).collect();
        let (one, kept) = (run(&ids), run(&[]));
        ids.reverse();
        let other = run(&ids);
        for (i, (a, b)) in one.iter().zip(&other).enumerate() {
            for l in 0..4 {
                assert!(
                    (a[l] - b[l]).abs() < 2.0,
                    "seed {seed}, light {l}, tick {i}: {} or {}",
                    a[l],
                    b[l]
                );
                // In the tick of the Release it may still go up as far as it would have without: by its wave, and
                // by what a look on its way out opens.
                let before = one[i.max(1) - 1][l];
                let most = if i == at {
                    before.max(kept[i][l])
                } else {
                    before
                };
                assert!(
                    i < at || a[l] <= most + 2.0,
                    "seed {seed}, light {l}, tick {i}: {before} to {}, {} without",
                    a[l],
                    kept[i][l]
                );
            }
        }
    }
}

/// PBK-52 (review of #679): a second Release within one tick does not take a relative effect off a running fall again.
#[test]
fn pbk_52_a_second_release_in_one_tick_counts_an_effect_once() {
    let run = |at: i32, order: &[u32]| {
        let other = pb(3, json!({ "202": { "Dimmer": 0.5 } }), json!([]));
        let mut e = rig(json!([
            bar_look(1, Some(1.0), Some(0.6), 4.0),
            with(
                pb(2, json!({}), relative("901.1", 0.6, 30.0)),
                json!({ "release_time": 2.0 })
            ),
            with(other, json!({ "release_time": 2.0 })),
        ]));
        for id in 1..=3 {
            up(&mut e, id, 1.0, 0.0);
        }
        (0..80)
            .map(|i| {
                let t = f64::from(i) * TICK;
                if i == 4 {
                    e.release_playback(1, t).unwrap();
                }
                for id in order.iter().filter(|_| i == at) {
                    e.release_playback(*id, t).unwrap();
                }
                e.tick(t);
                (dmx(&e, BAR), dmx(&e, BAR + 1))
            })
            .collect::<Vec<_>>()
    };
    for at in [12, 40] {
        let alone = run(at, &[2]);
        assert_eq!(run(at, &[2, 3]), alone, "{at}");
        assert_eq!(run(at, &[3, 2]), alone, "{at}");
    }
}

fn cell(fixture: u32, cell: u16) -> Item {
    Item {
        fixture,
        cell: Some(cell),
    }
}

/// Ticks `from..to` with `act` before each; what `light` reads after each.
fn run(
    e: &mut Engine,
    ticks: i32,
    light: impl Fn(&Engine) -> f64,
    mut act: impl FnMut(&mut Engine, i32, f64),
) -> Vec<f64> {
    (0..ticks)
        .map(|i| {
            let t = f64::from(i) * TICK;
            act(e, i, t);
            e.tick(t);
            light(e)
        })
        .collect()
}

/// FX-106, ENG-10 (second review of #679): a timed Clear of a whole fixture leaves a cell that a dip lowers where it is.
#[test]
fn fx_106_a_timed_clear_of_a_whole_fixture_keeps_the_dip_of_one_cell() {
    let deep = pb(1, json!({}), json!([dip(&["902.1"], 0.8, 0.0)]));
    let mut e = rig(json!([with(deep, json!({ "priority": "VeryHigh" }))]));
    let light = |e: &Engine| f64::from(dmx(e, STRIP));
    let out = run(&mut e, 101, light, |e, i, t| match i {
        0 => {
            up(e, 1, 1.0, t);
            e.set_programmer_value(902, "Dimmer", 1.0).unwrap();
        }
        20 => e.clear_timed(2.0, None).map(|_| ()).unwrap(),
        _ => {}
    });
    assert!((out[19] - 51.0).abs() <= 1.0, "dipped: {}", out[19]);
    assert!(out[20..].windows(2).all(|w| w[1] <= w[0]), "{out:?}");
    assert!(
        out[20] <= out[19] && out[60] > 15.0 && out[100] == 0.0,
        "{out:?}"
    );
}

/// ENG-32, ENG-30 (second review of #679): what the hand had on a virtual cell under a higher look does not come up when all is
/// let go, whether the Clear comes with it or later.
#[test]
fn eng_32_a_hidden_hand_value_on_a_cell_does_not_come_up() {
    for clear in [20, 40, 60] {
        let mut e = rig(json!([
            with(
                pb(1, json!({ "901": { "Dimmer": 1.0 } }), json!([])),
                json!({ "release_time": 4.0 })
            ),
            with(
                pb(2, json!({ "901.1": { "Dimmer": 0.2 } }), json!([])),
                json!({ "release_time": 4.0, "priority": "VeryHigh" })
            ),
        ]));
        let light = |e: &Engine| f64::from(dmx(e, BAR)) * f64::from(dmx(e, BAR + 1)) / 255.0;
        let out = run(&mut e, 200, light, |e, i, t| {
            if i == 0 {
                up(e, 1, 1.0, t);
                up(e, 2, 1.0, t);
                e.set_item_value(cell(901, 1), "Dimmer", 1.0).unwrap();
            }
            if i == 20 {
                e.release_playback(1, t).unwrap();
                e.release_playback(2, t).unwrap();
            }
            if i == clear {
                e.clear_timed(4.0, None).unwrap();
            }
        });
        assert!((out[19] - 51.0).abs() <= 1.0, "{}", out[19]);
        // Until a later Clear the bar's own level still rises in the cell, evenly; the drop at that Clear is FIX-303.
        let up = out[20..]
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(0.0, f64::max);
        assert!(up <= 4.0, "Clear at {clear}: up {up} in one tick");
        let after = out[clear as usize..].windows(2).all(|w| w[1] <= w[0]);
        assert!(after, "Clear at {clear}: lighter after it");
    }
}

/// ENG-10, ENG-30 (second review of #679): a cell the hand takes and lets go again while its fixture's Clear still runs goes by its
/// own Clear; what was noted on that of the fixture says nothing about it.
#[test]
fn eng_10_a_second_clear_on_a_cell_goes_by_its_own_note() {
    let dark = json!({ "903": { "Dimmer": 0.0 }, "903.1": { "Dimmer": 0.0 } });
    let mut e = rig(json!([with(
        pb(1, dark, json!([])),
        json!({ "release_time": 2.0, "priority": "VeryHigh" })
    )]));
    let light = |e: &Engine| f64::from(dmx(e, DUO + 1));
    let out = run(&mut e, 240, light, |e, i, t| match i {
        0 => {
            up(e, 1, 1.0, t);
            e.set_programmer_value(903, "Dimmer", 1.0).unwrap();
        }
        20 => {
            e.release_playback(1, t).unwrap();
            e.clear_timed(6.0, None).unwrap();
        }
        110 => {
            e.set_item_value(cell(903, 1), "Dimmer", 1.0).unwrap();
        }
        120 => e.clear_timed(3.0, None).map(|_| ()).unwrap(),
        _ => {}
    });
    assert_eq!(out[119], 255.0, "the hand has it");
    let steps = out[119..].windows(2).map(|w| w[0] - w[1]);
    assert!(
        steps.fold(0.0, f64::max) <= 4.0,
        "evenly: {:?}",
        &out[118..130]
    );
}

/// FX-108 (second review of #679): a look on a whole strip runs out; a relative effect on one of its cells that comes and goes
/// meanwhile makes that cell no lighter when it goes.
#[test]
fn fx_108_a_relative_effect_on_a_cell_goes_from_a_running_fall_of_the_whole() {
    for off in (64..140).step_by(4) {
        let own = pb(
            2,
            json!({ "902.1": { "Dimmer": 0.1 } }),
            relative("902.1", 0.6, 15.0),
        );
        let whole = pb(1, json!({ "902": { "Dimmer": 1.0 } }), json!([]));
        let mut e = rig(json!([
            with(whole, json!({ "release_time": 4.0 })),
            with(own, json!({ "release_time": 2.0 })),
        ]));
        let light = |e: &Engine| f64::from(dmx(e, STRIP));
        let out = run(&mut e, 220, light, |e, i, t| {
            match i {
                0 => up(e, 1, 1.0, t),
                20 => e.release_playback(1, t).unwrap(),
                60 => up(e, 2, 1.0, t),
                _ => {}
            }
            if i == off {
                e.release_playback(2, t).unwrap();
            }
        });
        // In the tick of the Release the wave may still go up, by 6 at most.
        let o = off as usize;
        assert!(
            out[o] <= out[o - 1] + 6.0,
            "off at {off}: {} to {}",
            out[o - 1],
            out[o]
        );
        assert!(out[o..].windows(2).all(|w| w[1] <= w[0]), "off at {off}");
    }
}

/// ENG-30, *leaves nothing behind* (second review of #679): a look without an intensity that its playback group takes out does not
/// show as releasing.
#[test]
fn eng_30_a_look_without_intensity_does_not_show_as_releasing() {
    let look = |id: u32, values: Json| json!({ "id": id, "group": 1, "fader_mode": 1, "cues": [ { "values": values, "fade_out": 3.0 } ] });
    let mut e = rig(json!([
        look(1, json!({ "301": { "Pan": 0.7 } })),
        look(2, json!({ "201": { "Dimmer": 1.0 } })),
    ]));
    up(&mut e, 1, 1.0, 0.0);
    e.tick(0.0);
    up(&mut e, 2, 1.0, TICK);
    e.tick(TICK);
    let state = e.playback_state(1).unwrap();
    assert!(!state.is_active(), "the group took it out");
    assert!(!state.is_releasing());
}

/// The most the light of a par, two bar cells, two strip cells and two duo cells goes down and up in one tick of a random show of
/// looks and dips, at any tick on which nothing comes on. With `hand` the programmer takes and clears items too.
fn jumps(seed: u64, dips: bool, hand: bool) -> [(f64, f64); 7] {
    const ALL: [(u32, u16); 10] = [
        (201, 0),
        (901, 0),
        (901, 1),
        (901, 2),
        (902, 0),
        (902, 1),
        (902, 2),
        (903, 0),
        (903, 1),
        (903, 2),
    ];
    let name = |(f, c): (u32, u16)| {
        if c == 0 {
            f.to_string()
        } else {
            format!("{f}.{c}")
        }
    };
    let mut r = Rng(seed * 7919 + 13);
    let count = 2 + r.below(3) as u32;
    let mut looks = Vec::new();
    for id in 1..=count {
        let mut values = json!({});
        for item in ALL {
            if r.below(if item.1 == 0 { 2 } else { 4 }) == 0 {
                values[name(item)] = json!({ "Dimmer": (r.of(&[0.0, 0.2, 0.5, 0.8, 1.0])) });
            }
        }
        let mut effects = json!([]);
        if dips && r.below(2) == 0 {
            effects = json!([dip(&[&name(r.of(&ALL))], r.of(&[0.4, 0.8]), 0.0)]);
            if r.below(2) == 0 {
                values = json!({});
            }
        }
        let priority = r.of(&["Low", "Normal", "High", "VeryHigh"]);
        let time = r.of(&[1.5, 3.0, 5.0]);
        let keys = json!({ "priority": priority, "release_time": time });
        looks.push(with(pb(id, values, effects), keys));
    }
    let mut on = Vec::new();
    for _ in 0..count {
        let start = r.below(60) as i32;
        on.push((start, start + 10 + r.below(60) as i32));
    }
    let mut held = Vec::new();
    for _ in 0..if hand { 1 + r.below(2) } else { 0 } {
        let start = r.below(80) as i32;
        let value = (start, r.of(&ALL), r.of(&[0.0, 0.5, 1.0]));
        held.push((value, start + 5 + r.below(50) as i32, r.of(&[1.5, 3.0])));
    }
    let mut e = rig(json!(looks));
    let mut worst = [(0.0_f64, 0.0_f64); 7];
    let mut was = [0.0; 7];
    for i in 0..340 {
        let t = f64::from(i) * TICK;
        let mut comes = false;
        for (id, (start, end)) in (1..).zip(&on) {
            if *start == i {
                up(&mut e, id, 1.0, t);
                comes = true;
            }
            if *end == i {
                e.release_playback(id, t).unwrap();
            }
        }
        for ((start, (fixture, c), level), end, time) in &held {
            if *start == i {
                let item = if *c == 0 {
                    Item::from(*fixture)
                } else {
                    cell(*fixture, *c)
                };
                e.set_item_value(item, "Dimmer", *level).unwrap();
                comes = true;
            }
            if *end == i {
                e.clear_timed(*time, None).unwrap();
            }
        }
        e.tick(t);
        let light = |a: u16| f64::from(dmx(&e, a));
        let of = |master: u16, a: u16| light(master) * light(a) / 255.0;
        let now = [
            light(P1),
            of(BAR, BAR + 1),
            of(BAR, BAR + 4),
            light(STRIP),
            light(STRIP + 1),
            of(DUO, DUO + 1),
            of(DUO, DUO + 2),
        ];
        for ((worst, now), was) in worst.iter_mut().zip(now).zip(was).filter(|_| !comes) {
            *worst = (worst.0.max(was - now), worst.1.max(now - was));
        }
        was = now;
    }
    worst
}

fn shows(name: &str, most: u64) -> u64 {
    std::env::var(name).map_or(most, |n| n.parse().unwrap())
}

/// ENG-30, FX-106 (second review of #679): random looks and dips on whole fixtures and on their cells, let go at any moment: no light
/// jumps. A virtual cell of a bar does not flash up; that it can drop is FIX-303. `CELL_SHOWS` sets how many.
#[test]
fn eng_30_random_looks_on_fixtures_and_cells_go_without_a_jump() {
    for seed in 1..=shows("CELL_SHOWS", 200) {
        for dips in [false, true] {
            for (l, (down, up)) in jumps(seed, dips, false).into_iter().enumerate() {
                assert!(up <= 20.0, "seed {seed}, dips {dips}, light {l}: up {up}");
                let bar = l == 1 || l == 2;
                assert!(
                    bar || down <= 20.0,
                    "seed {seed}, dips {dips}, light {l}: down {down}"
                );
            }
        }
    }
}

/// The same with the hand and timed Clears in it. What is left is FIX-303, which brings this to 0; until then no more than now.
#[test]
fn eng_10_random_clears_on_fixtures_and_cells_seldom_jump() {
    let count = |dips: bool| {
        let jumps = |seed: &u64| jumps(*seed, dips, true);
        let seen = (1..=300).filter(|s| jumps(s).iter().any(|j| j.0.max(j.1) > 20.0));
        seen.count()
    };
    let (looks, dips) = (count(false), count(true));
    assert!(looks <= 16 && dips <= 9, "{looks} and {dips} of 300 shows");
}
