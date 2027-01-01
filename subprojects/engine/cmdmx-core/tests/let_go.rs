//! Letting go from one rule (`specs/modules/engine-merge.md` ENG-10, ENG-30..32) on fixtures with cells, with the hand, Blind
//! and dips. One lamp under looks of several priorities is in `one_light.rs`.
//!
//! The expected values of the situations and hard cases are those of the simple design in
//! `docs/research/letting-go-simple.md`, sections B and D.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::ListAction;
use cmdmx_core::programmer::Item;
use cmdmx_core::scenario::{build_engine, Scenario};
use cmdmx_core::value::Stored;
use common::dmx;
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;
/// Par 201; bar 901, one Dimmer and two RGB cells without; strip 902, two cells with a Dimmer channel and no master;
/// duo 903, a Dimmer and two cells with a Dimmer channel each.
const PAR: Item = item(201, 0);
const BAR: Item = item(901, 0);
const BAR_1: Item = item(901, 1);
const BAR_2: Item = item(901, 2);
const STRIP: Item = item(902, 0);
const STRIP_1: Item = item(902, 1);
const DUO: Item = item(903, 0);
const DUO_1: Item = item(903, 1);

const fn item(fixture: u32, cell: u16) -> Item {
    Item {
        fixture,
        cell: if cell == 0 { None } else { Some(cell) },
    }
}

fn rig(playbacks: &[Json]) -> Engine {
    let rgb = |a: u16| json!({ "system": "RGB", "components": [ { "channel": a }, { "channel": a + 1 }, { "channel": a + 2 } ] });
    let dimmer = |c: u16| json!({ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c });
    let mode = |footprint: u16, attributes: Json, cells: Json| {
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [
            { "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells } ] })
    };
    let own = |c: u16| json!({ "attributes": [dimmer(c)] });
    let plain = |c: u16| json!({ "colour": rgb(c), "attributes": [] });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-30",
        "profiles": {
            "par": mode(1, json!([dimmer(1)]), json!([])),
            "bar": mode(7, json!([dimmer(1)]), json!([plain(2), plain(5)])),
            "strip": mode(2, json!([]), json!([own(1), own(2)])),
            "duo": mode(3, json!([dimmer(1)]), json!([own(2), own(3)])),
        },
        "patch": [
            { "id": 201, "profile": "par", "universe": 1, "address": 1 },
            { "id": 901, "profile": "bar", "universe": 1, "address": 11 },
            { "id": 902, "profile": "strip", "universe": 1, "address": 21 },
            { "id": 903, "profile": "duo", "universe": 1, "address": 31 },
        ],
        "playbacks": playbacks,
        "expect": [],
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

/// What an item gives, in % of full: a cell with the Dimmer of its fixture over it.
fn light(e: &Engine, of: Item) -> f64 {
    let at = |a: u16| f64::from(dmx(e, a)) / 255.0;
    100.0
        * match (of.fixture, of.cell) {
            (201, _) => at(1),
            (901, Some(c)) => at(11) * at(3 * c + 9),
            (901, None) => at(11),
            (902, c) => at(20 + c.unwrap_or(1)),
            (_, Some(c)) => at(31) * at(31 + c),
            (_, None) => at(31),
        }
}

fn name(of: Item) -> String {
    match of.cell {
        Some(c) => format!("{}.{c}", of.fixture),
        None => of.fixture.to_string(),
    }
}

/// A look: its priority, levels and release time.
fn look(id: u32, priority: &str, levels: &[(Item, f64)], release: f64) -> Json {
    let mut values = json!({});
    for (of, level) in levels {
        values[name(*of)] = json!({ "Dimmer": level });
    }
    json!({ "id": id, "priority": priority, "release_time": release, "cues": [ { "values": values } ] })
}

/// `look` with an effect on the Dimmer of `of`: a dip, or a relative one.
fn moved(mut look: Json, of: Item, size: f64, bpm: f64, relative: bool) -> Json {
    let (blend, mode) = if relative {
        ("Over", "Relative")
    } else {
        ("Multiply", "Absolute")
    };
    look["cues"][0]["effects"] = json!([ { "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": [name(of)],
        "blend": blend, "params": { "size": size, "bpm": bpm, "mode": mode } } ]);
    look
}

fn up(e: &mut Engine, id: u32, t: f64) {
    e.set_fader(id, 1.0, t).unwrap();
}

fn hand(e: &mut Engine, of: Item, level: f32) {
    e.set_item_value(of, "Dimmer", level).unwrap();
}

/// What is done at a moment, in seconds.
type Act<'a> = (f64, &'a dyn Fn(&mut Engine, f64));

/// Play `acts` and read `of` at every tick up to `end`.
fn play(playbacks: &[Json], of: Item, end: f64, acts: &[Act]) -> Vec<f64> {
    let mut e = rig(playbacks);
    let ticks = (end / TICK).round() as usize;
    (0..=ticks)
        .map(|i| {
            let t = i as f64 * TICK;
            for (_, act) in (acts.iter()).filter(|a| (a.0 / TICK).round() as usize == i) {
                act(&mut e, t);
            }
            e.tick(t);
            light(&e, of)
        })
        .collect()
}

#[track_caller]
fn gives(got: &[f64], want: &[(f64, f64)]) {
    for &(t, level) in want {
        let now = got[(t / TICK).round() as usize];
        assert!(
            (now - level).abs() <= 1.2,
            "at {t} s: {now:.1} %, not {level}"
        );
    }
}

#[track_caller]
fn no_step(got: &[f64], from: f64) {
    for (i, w) in got.windows(2).enumerate().skip((from / TICK) as usize) {
        assert!(
            (w[1] - w[0]).abs() < 8.0,
            "{:.3} s: {} to {}",
            i as f64 * TICK,
            w[0],
            w[1]
        );
    }
}

// ---- the situations of the report ------------------------------------------------------------

#[test]
fn eng_10_situation_5_a_timed_clear_glides_to_the_look_below() {
    let basis = [look(1, "Normal", &[(PAR, 0.4)], 2.0)];
    for (level, want) in [
        (
            1.0,
            [
                (1.0, 100.0),
                (3.5, 85.0),
                (6.0, 70.0),
                (8.5, 55.0),
                (11.0, 40.0),
            ],
        ),
        (
            0.0,
            [
                (1.0, 0.0),
                (3.5, 10.0),
                (6.0, 20.0),
                (8.5, 30.0),
                (11.0, 40.0),
            ],
        ),
    ] {
        let start = |e: &mut Engine, t: f64| {
            up(e, 1, t);
            hand(e, PAR, level);
        };
        let clear = |e: &mut Engine, _| {
            e.clear_timed(10.0, None).unwrap();
        };
        gives(
            &play(&basis, PAR, 12.0, &[(0.0, &start), (1.0, &clear)]),
            &want,
        );
        // Blind meanwhile changes nothing (PRG-105).
        let on = |e: &mut Engine, _| e.enter_blind();
        let off = |e: &mut Engine, _| {
            e.leave_blind(0.0, false).unwrap();
        };
        let acts: [Act; 4] = [(0.0, &start), (1.0, &clear), (4.0, &on), (13.0, &off)];
        gives(&play(&basis, PAR, 14.0, &acts), &want);
        let acts: [Act; 4] = [(0.0, &start), (1.0, &clear), (4.0, &on), (6.0, &off)];
        gives(&play(&basis, PAR, 14.0, &acts), &want);
    }
}

#[test]
fn prg_107_a_timed_clear_in_blind_lets_go_of_nothing_on_stage() {
    let basis = [look(1, "Normal", &[(PAR, 0.4)], 2.0)];
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        e.enter_blind();
        hand(e, PAR, 1.0);
    };
    let clear = |e: &mut Engine, _| {
        e.clear_timed(10.0, None).unwrap();
    };
    for end in [3.0, 13.0] {
        let off = |e: &mut Engine, _| {
            e.leave_blind(0.0, false).unwrap();
        };
        let got = play(
            &basis,
            PAR,
            14.0,
            &[(0.0, &start), (1.0, &clear), (end, &off)],
        );
        assert!(got.iter().all(|l| (l - 40.0).abs() < 1.0), "{end}: {got:?}");
    }
}

/// Two timed ends of Blind while one Clear runs: that clear counts once.
#[test]
fn prg_107_a_second_end_of_blind_counts_a_running_clear_once() {
    let start = |e: &mut Engine, _| hand(e, PAR, 1.0);
    let clear = |e: &mut Engine, _| {
        e.clear_timed(4.0, None).unwrap();
    };
    let to = |level: f32| {
        move |e: &mut Engine, _: f64| {
            e.enter_blind();
            hand(e, PAR, level);
            e.leave_blind(4.0, false).unwrap();
        }
    };
    let (half, more) = (to(0.5), to(0.6));
    let acts: &[Act] = &[(0.0, &start), (0.5, &clear), (1.5, &half), (2.5, &more)];
    let got = play(&[], PAR, 7.0, acts);
    no_step(&got, 0.5);
    gives(&got, &[(6.5, 60.0), (7.0, 60.0)]);
}

/// Blind on and off without a change in it moves nothing: no Clear ends, no fade.
#[test]
fn prg_107_blind_without_a_change_leaves_a_running_clear_alone() {
    let start = |e: &mut Engine, _| hand(e, PAR, 1.0);
    let clear = |e: &mut Engine, _| {
        e.clear_timed(10.0, None).unwrap();
    };
    let half = |e: &mut Engine, _: f64| {
        e.enter_blind();
        hand(e, PAR, 0.5);
        e.leave_blind(5.0, false).unwrap();
    };
    let on = |e: &mut Engine, _| e.enter_blind();
    let without: &[Act] = &[(0.0, &start), (0.5, &clear), (1.0, &half)];
    let want = play(&[], PAR, 7.0, without);
    for fade in [0.0, 3.0] {
        let off = |e: &mut Engine, _: f64| e.leave_blind(fade, false).unwrap();
        let got = play(
            &[],
            PAR,
            7.0,
            &[without, &[(2.5, &on), (3.0, &off)]].concat(),
        );
        assert_eq!(got, want, "{fade} s");
    }
}

/// PRG-107: what the frozen programmer did not hold comes in over the look below, also a level under it.
#[test]
fn prg_107_a_new_value_comes_in_over_the_look_below() {
    let basis = [look(1, "Normal", &[(PAR, 0.4)], 2.0)];
    for (level, half) in [(1.0, 70.0), (0.0, 20.0)] {
        let start = |e: &mut Engine, t: f64| {
            up(e, 1, t);
            e.enter_blind();
            hand(e, PAR, level);
        };
        let off = |e: &mut Engine, _| {
            e.leave_blind(2.0, false).unwrap();
        };
        let got = play(&basis, PAR, 4.0, &[(0.0, &start), (1.0, &off)]);
        let end = f64::from(level) * 100.0;
        gives(
            &got,
            &[
                (0.9, 40.0),
                (1.0, 40.0),
                (2.0, half),
                (3.0, end),
                (4.0, end),
            ],
        );
    }
}

#[test]
fn fx_108_situation_6_a_dip_let_go_alone_and_with_its_look() {
    let wave =
        |levels: &[(Item, f64)]| moved(look(2, "Normal", levels, 10.0), PAR, 1.0, 12.0, false);
    let basis = look(1, "Normal", &[(PAR, 0.4)], 2.0);
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        up(e, 2, t);
    };
    // At the bottom of the third wave.
    let off = |e: &mut Engine, t: f64| e.release_playback(2, t).unwrap();
    let at = |want: &[(f64, f64)]| -> Vec<(f64, f64)> {
        want.iter().map(|w| (w.0 + 10.0, w.1)).collect()
    };
    let got = play(
        &[basis.clone(), wave(&[])],
        PAR,
        22.0,
        &[(0.0, &start), (10.0, &off)],
    );
    gives(
        &got,
        &at(&[
            (0.0, 0.0),
            (1.0, 16.0),
            (2.0, 37.0),
            (2.5, 40.0),
            (5.0, 20.0),
            (7.5, 40.0),
            (10.0, 40.0),
        ]),
    );
    let got = play(
        &[basis, wave(&[(PAR, 1.0)])],
        PAR,
        22.0,
        &[(0.0, &start), (10.0, &off)],
    );
    gives(
        &got,
        &at(&[
            (0.0, 0.0),
            (1.0, 37.0),
            (2.0, 74.0),
            (2.5, 75.0),
            (3.0, 65.0),
            (4.0, 36.0),
            (5.0, 25.0),
            (10.0, 40.0),
        ]),
    );
    no_step(&got, 10.0);
}

#[test]
fn eng_32_situation_7_a_dim_cell_of_a_bar_with_one_dimmer() {
    let bar = [look(1, "Normal", &[(BAR, 1.0), (BAR_1, 0.2)], 10.0)];
    let start = |e: &mut Engine, t: f64| up(e, 1, t);
    let off = |e: &mut Engine, t: f64| e.release_playback(1, t).unwrap();
    let take = |e: &mut Engine, _| hand(e, BAR_2, 0.5);
    let acts: [Act; 3] = [(0.0, &start), (1.0, &off), (4.0, &take)];
    let one = [
        (1.0, 20.0),
        (3.0, 29.0),
        (5.0, 31.0),
        (7.0, 27.0),
        (9.0, 17.0),
        (11.0, 0.0),
    ];
    gives(&play(&bar, BAR_1, 12.0, &acts[..2]), &one);
    gives(&play(&bar, BAR_1, 12.0, &acts), &one);
    gives(
        &play(&bar, BAR_2, 12.0, &acts[..2]),
        &[(1.0, 100.0), (3.0, 80.0), (6.0, 50.0), (11.0, 0.0)],
    );
    gives(
        &play(&bar, BAR_2, 12.0, &acts),
        &[(3.0, 80.0), (4.0, 35.0), (6.0, 25.0), (11.0, 0.0)],
    );
}

// ---- the hard cases of the report ------------------------------------------------------------

#[test]
fn eng_30_hard_cases_on_a_lamp() {
    // 5: a dark High look let go, the full look under it 1 s later.
    let two = [
        look(1, "Normal", &[(PAR, 1.0)], 4.0),
        look(2, "High", &[(PAR, 0.0)], 4.0),
    ];
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        up(e, 2, t);
    };
    let high = |e: &mut Engine, t: f64| e.release_playback(2, t).unwrap();
    let low = |e: &mut Engine, t: f64| e.release_playback(1, t).unwrap();
    let got = play(&two, PAR, 6.0, &[(0.0, &start), (1.0, &high), (2.0, &low)]);
    gives(
        &got,
        &[
            (1.0, 0.0),
            (2.0, 25.0),
            (3.0, 38.0),
            (4.0, 38.0),
            (6.0, 0.0),
        ],
    );
    // 8c: a Low full look and its dip on a playback of its own, let go together.
    let two = [
        look(1, "Low", &[(PAR, 1.0)], 4.0),
        moved(look(2, "Low", &[], 2.0), PAR, 0.8, 30.0, false),
    ];
    let both = |e: &mut Engine, t: f64| {
        e.release_playback(1, t).unwrap();
        e.release_playback(2, t).unwrap();
    };
    let got = play(&two, PAR, 6.0, &[(0.0, &start), (1.5, &both)]);
    gives(
        &got,
        &[
            (1.5, 60.0),
            (2.0, 35.0),
            (2.5, 60.0),
            (3.0, 62.5),
            (4.0, 37.5),
            (5.5, 0.0),
        ],
    );
    // 10b: a dark Very High look over 100 % by hand; Clear, Blind, Release and Blind off.
    let dark = [look(1, "VeryHigh", &[(PAR, 0.0)], 1.0)];
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        hand(e, PAR, 1.0);
    };
    let clear = |e: &mut Engine, _| {
        e.clear_timed(5.0, None).unwrap();
    };
    let on = |e: &mut Engine, _| e.enter_blind();
    let off = |e: &mut Engine, _| {
        e.leave_blind(0.0, false).unwrap();
    };
    let acts: [Act; 5] = [
        (0.0, &start),
        (0.5, &clear),
        (0.75, &on),
        (1.0, &low),
        (2.5, &off),
    ];
    let got = play(&dark, PAR, 6.0, &acts);
    gives(
        &got,
        &[
            (0.5, 0.0),
            (1.5, 40.0),
            (2.5, 60.0),
            (3.0, 50.0),
            (5.5, 0.0),
        ],
    );
    no_step(&got, 0.0);
}

/// 10a: a value by hand that never was on stage and its Clear, both in Blind.
#[test]
fn prg_107_a_clear_made_in_blind_does_not_reach_the_stage_when_blind_ends() {
    let full = [look(1, "Normal", &[(PAR, 1.0)], 4.0)];
    let start = |e: &mut Engine, t: f64| up(e, 1, t);
    let blind = |e: &mut Engine, _| {
        e.enter_blind();
        hand(e, PAR, 0.0);
    };
    let clear = |e: &mut Engine, _| {
        e.clear_timed(2.0, None).unwrap();
    };
    let off = |e: &mut Engine, _| {
        e.leave_blind(0.0, false).unwrap();
    };
    let acts: [Act; 4] = [(0.0, &start), (1.0, &blind), (1.5, &clear), (2.0, &off)];
    let got = play(&full, PAR, 5.0, &acts);
    assert!(got.iter().all(|l| *l > 99.0), "{got:?}");
}

#[test]
fn eng_32_hard_cases_on_a_cell_of_a_bar() {
    // 9b (FIX-303): Very High has the cell at 20 %, the hand has it at full; the looks go, the Clear comes 1 s later.
    let looks = [
        look(1, "Normal", &[(BAR, 1.0)], 4.0),
        look(2, "VeryHigh", &[(BAR_1, 0.2)], 4.0),
    ];
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        up(e, 2, t);
        hand(e, BAR_1, 1.0);
    };
    let both = |e: &mut Engine, t: f64| {
        e.release_playback(1, t).unwrap();
        e.release_playback(2, t).unwrap();
    };
    let clear = |e: &mut Engine, _| {
        e.clear_timed(4.0, None).unwrap();
    };
    let got = play(
        &looks,
        BAR_1,
        6.0,
        &[(0.0, &start), (1.0, &both), (2.0, &clear)],
    );
    gives(&got, &[(1.0, 20.0), (2.0, 30.0), (3.0, 30.0), (5.0, 0.0)]);
    no_step(&got, 0.0);
    // 6c: the look had the cell at 0 and the hand sets it to full.
    let dark = [look(1, "Normal", &[(BAR, 1.0), (BAR_1, 0.0)], 4.0)];
    let start = |e: &mut Engine, t: f64| up(e, 1, t);
    let off = |e: &mut Engine, t: f64| e.release_playback(1, t).unwrap();
    let take = |e: &mut Engine, _| hand(e, BAR_1, 1.0);
    let got = play(
        &dark,
        BAR_1,
        6.0,
        &[(0.0, &start), (1.0, &off), (2.0, &take)],
    );
    gives(
        &got,
        &[
            (1.0, 0.0),
            (1.5, 11.0),
            (2.0, 75.0),
            (3.0, 50.0),
            (5.0, 0.0),
        ],
    );
}

/// FIX-223: a cell that a look keeps at 0 rises over the release time under a hand that stays on the bar.
#[test]
fn eng_32_a_cell_kept_at_0_rises_over_the_release_time() {
    for own in [0.0, 0.1] {
        let bar = [look(1, "Normal", &[(BAR, 1.0), (BAR_1, own)], 4.0)];
        let start = |e: &mut Engine, t: f64| {
            up(e, 1, t);
            hand(e, BAR, 1.0);
        };
        let off = |e: &mut Engine, t: f64| e.release_playback(1, t).unwrap();
        let got = play(&bar, BAR_1, 6.0, &[(0.0, &start), (1.0, &off)]);
        let own = own * 100.0;
        gives(
            &got,
            &[
                (1.0, own),
                (3.0, (own + 100.0) / 2.0),
                (5.0, 100.0),
                (6.0, 100.0),
            ],
        );
        no_step(&got, 0.0);
    }
}

/// ENG-30: a list let go while its cue takes a cell without a Dimmer channel from an intensity shape to a level or to
/// nothing goes evenly to what lies below.
#[test]
fn eng_30_a_cell_without_a_dimmer_goes_evenly_from_between_a_shape_and_a_level() {
    for (from, to) in [
        (None, None),
        (None, Some(0.5)),
        (Some(0.5), Some(0.5)),
        (Some(1.0), None),
    ] {
        for (below, size) in [(1.0, 1.0), (0.5, 1.0), (1.0, 0.5)] {
            let cue = |n: u32, level: Option<f64>| {
                let values = level.map_or(json!({}), |l| json!({"901.1": {"Dimmer": l}}));
                json!({"number": n, "values": values, "fade_in": if n == 1 { 0.0 } else { 4.0 }})
            };
            let mut first = cue(1, from);
            first["effects"] = json!([{"shape": {"Wave": "Square"}, "attributes": ["Dimmer"], "members": ["901.1"],
                "blend": "Over", "params": {"size": size, "bpm": 0.0, "mode": "Absolute"}}]);
            let low = look(1, "Low", &[(BAR, 1.0), (BAR_1, below)], 0.0);
            let list = json!({"id": 2, "release_time": 4.0, "cues": [first, cue(2, to)],
                "list": {"tracking": false, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal"}});
            let start = |e: &mut Engine, t: f64| {
                up(e, 1, t);
                up(e, 2, t);
            };
            let go = |e: &mut Engine, t: f64| e.cuelist(Some(2), ListAction::Go, t).unwrap();
            let off = |e: &mut Engine, t: f64| e.release_playback(2, t).unwrap();
            let got = play(
                &[low, list],
                BAR_1,
                8.0,
                &[(0.0, &start), (1.0, &go), (3.0, &off)],
            );
            let (at, end) = (got[120], below * 100.0);
            let want: Vec<(f64, f64)> = (0..=4)
                .map(|k| f64::from(k) / 4.0)
                .map(|part| (3.0 + 4.0 * part, at + (end - at) * part))
                .collect();
            gives(&got, &want);
        }
    }
}

/// ENG-31: on such a cell a shape covers all at once, so it fades in from the light without it, also while another look of its
/// priority is on its way out.
#[test]
fn eng_31_a_shape_on_a_cell_without_a_dimmer_comes_in_beside_a_look_that_goes() {
    let low = look(1, "Low", &[(BAR, 1.0)], 0.0);
    let dim = look(2, "Normal", &[(BAR_1, 0.2)], 2.0);
    let list = json!({"id": 3, "cues": [{"number": 1, "values": {}, "fade_in": 8.0, "effects": [shape_of(BAR_1, 0.5)]}, {"number": 2, "values": {}}],
        "list": {"tracking": false, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal"}});
    let start = |e: &mut Engine, t: f64| {
        up(e, 1, t);
        up(e, 2, t);
    };
    let off = |e: &mut Engine, t: f64| e.release_playback(2, t).unwrap();
    let shape = |e: &mut Engine, t: f64| up(e, 3, t);
    let acts: [Act; 3] = [(0.0, &start), (1.0, &off), (2.0, &shape)];
    let got = play(&[low, dim, list], BAR_1, 11.0, &acts);
    no_step(&got, 0.5);
    gives(
        &got,
        &[(1.0, 20.0), (2.0, 60.0), (3.0, 100.0), (10.5, 100.0)],
    );
}

// ---- the hand has a lamp at once ---------------------------------------------------------------

/// ENG-10, 10c and 10d of the report: a touch on the whole fixture ends the Clear that still runs on its cells.
#[test]
fn eng_10_a_touch_on_the_fixture_has_its_cells_at_once() {
    for (first, second) in [(1.0, 0.4), (0.2, 1.0)] {
        let cell = |e: &mut Engine, _| hand(e, STRIP_1, first);
        let clear = |e: &mut Engine, _| {
            e.clear_timed(5.0, None).unwrap();
        };
        let whole = |e: &mut Engine, _| hand(e, STRIP, second);
        let acts: [Act; 4] = [(0.0, &cell), (0.5, &clear), (1.0, &whole), (1.5, &clear)];
        let got = play(&[], STRIP_1, 7.0, &acts);
        let (first, second) = (f64::from(first) * 100.0, f64::from(second) * 100.0);
        gives(
            &got,
            &[
                (0.5, first),
                (0.95, first * 0.91),
                (1.0, second),
                (1.5, second),
                (4.0, second / 2.0),
                (6.5, 0.0),
            ],
        );
    }
}

/// The hand takes a cell within the Clear of its fixture and clears it again: it goes by its own Clear.
#[test]
fn eng_10_a_second_clear_on_a_cell_goes_by_itself() {
    let whole = |e: &mut Engine, _| hand(e, STRIP, 1.0);
    let clear = |t: f32| {
        move |e: &mut Engine, _: f64| {
            e.clear_timed(t, None).unwrap();
        }
    };
    let cell = |e: &mut Engine, _| hand(e, STRIP_1, 0.2);
    let (long, short) = (clear(8.0), clear(2.0));
    let acts: [Act; 4] = [(0.0, &whole), (1.0, &long), (3.0, &cell), (3.5, &short)];
    let got = play(&[], STRIP_1, 10.0, &acts);
    // Under it the Clear of the whole strip runs on: that is what the cell goes to.
    gives(
        &got,
        &[
            (2.0, 87.5),
            (3.0, 20.0),
            (3.5, 20.0),
            (5.5, 43.75),
            (9.0, 0.0),
        ],
    );
    no_step(&got, 3.1);
}

/// FX-106: what a Clear lets go is dipped as the hand was: by a Very High dip only.
#[test]
fn fx_106_a_value_on_its_way_out_is_dipped_as_the_hand_was() {
    for (priority, half) in [("VeryHigh", 10.0), ("Normal", 50.0)] {
        let dip = [moved(look(1, priority, &[], 2.0), STRIP_1, 0.8, 0.0, false)];
        let start = |e: &mut Engine, t: f64| {
            up(e, 1, t);
            hand(e, STRIP, 1.0);
        };
        let clear = |e: &mut Engine, _| {
            e.clear_timed(2.0, None).unwrap();
        };
        let got = play(&dip, STRIP_1, 4.0, &[(0.0, &start), (1.0, &clear)]);
        gives(&got, &[(1.0, 2.0 * half), (2.0, half), (3.0, 0.0)]);
    }
}

// ---- around it ---------------------------------------------------------------------------------

/// ENG-30: a look without an intensity that its playback group takes out does not show as releasing.
#[test]
fn eng_30_a_look_without_an_intensity_leaves_nothing_behind() {
    let one = |id: u32, values: Json| json!({ "id": id, "group": 1, "fader_mode": 1, "cues": [ { "values": values, "fade_out": 3.0 } ] });
    let mut e = rig(&[
        one(1, json!({})),
        one(2, json!({ "201": { "Dimmer": 1.0 } })),
    ]);
    up(&mut e, 1, 0.0);
    e.tick(0.0);
    up(&mut e, 2, TICK);
    e.tick(TICK);
    let state = e.playback_state(1).unwrap();
    assert!(!state.is_active() && !state.is_releasing());
}

/// PBK-52: a Release between two ticks leaves the clocks of the others alone: a chase that ends just then still goes by
/// itself, and a Go that waits for its tick starts there.
#[test]
fn pbk_52_a_release_between_ticks_does_not_move_a_list_or_a_chase() {
    let run = |release: bool| {
        let once = json!({ "id": 1, "kind": "Chase", "release_time": 1.0, "chase": { "bpm": 60.0, "crossfade": 0.0,
            "direction": "Forward", "loop": "Release", "speed_source": "Free" },
            "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] });
        let list = json!({ "id": 2, "list": { "tracking": true, "fader": "KillWithOff", "fire_first_cue": true,
            "loop": "StopOnFinal" }, "cues": [ { "number": 1, "values": { "903": { "Dimmer": 0.2 } } },
            { "number": 2, "values": { "903": { "Dimmer": 1.0 } }, "fade_in": 1.0 } ] });
        let mut e = rig(&[once, list, look(3, "Normal", &[(BAR, 1.0)], 2.0)]);
        for id in 1..=3 {
            up(&mut e, id, 0.0);
        }
        (0..100)
            .map(|i| {
                let t = f64::from(i) * TICK;
                if i == 40 {
                    e.cuelist(Some(2), ListAction::Go, t - 0.01).unwrap();
                    if release {
                        e.release_playback(3, t).unwrap();
                    }
                }
                e.tick(t);
                (dmx(&e, 1), dmx(&e, 31))
            })
            .collect::<Vec<_>>()
    };
    let alone = run(false);
    assert_eq!(alone[99], (0, 255), "the chase is gone, the list in Q2");
    assert_eq!(run(true), alone);
}

// ---- random shows ------------------------------------------------------------------------------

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

const ALL: [Item; 10] = [
    PAR,
    BAR,
    BAR_1,
    BAR_2,
    STRIP,
    STRIP_1,
    item(902, 2),
    DUO,
    DUO_1,
    item(903, 2),
];
const LIGHTS: [Item; 7] = [
    PAR,
    BAR_1,
    BAR_2,
    STRIP_1,
    item(902, 2),
    DUO_1,
    item(903, 2),
];

/// What a random show has beside looks.
#[derive(Clone, Copy, Debug, Default)]
struct Has {
    /// Dips on one lamp or cell.
    dips: bool,
    /// Dips on a whole fixture with cells, and relative effects: they switch on and off (FIX-304).
    switches: bool,
    hand: bool,
    blind: bool,
}

/// A random show: what is wrong with its light. No step of more than 20 of 255 at a tick on which nothing comes on, never above
/// full, dark at the end; and looks let go within one tick in any order give the same light.
fn wrong(seed: u64, has: Has) -> Option<String> {
    let mut r = Rng(seed * 7919 + 13);
    let count = 2 + r.below(3) as u32;
    let mut looks = Vec::new();
    for id in 1..=count {
        let mut levels = Vec::new();
        for of in ALL {
            if r.below(if of.cell.is_none() { 2 } else { 4 }) == 0 {
                levels.push((of, r.of(&[0.0, 0.2, 0.5, 0.8, 1.0])));
            }
        }
        let (moves, bare) = (r.below(2) == 0, r.below(2) == 0);
        let (on, whole) = (r.of(&LIGHTS), r.of(&ALL));
        let (size, bpm, relative) = (r.of(&[0.4, 0.8]), r.of(&[0.0, 10.0]), r.below(2) == 0);
        let priority = r.of(&["Low", "Normal", "High", "VeryHigh"]);
        let time = r.of(&[1.5, 3.0, 5.0]);
        let effect = moves && (has.dips || has.switches);
        if effect && bare {
            levels.clear();
        }
        let new = look(id, priority, &levels, time);
        looks.push(match (effect, has.switches) {
            (false, _) => new,
            (true, false) => moved(new, on, size, bpm, false),
            (true, true) => moved(new, whole, size, bpm, relative),
        });
    }
    // Two of three shows let their looks go at one moment.
    let together = r.below(3) > 0;
    let end = 60 + r.below(40);
    let on: Vec<(usize, usize)> = (0..count)
        .map(|_| {
            let start = r.below(50);
            let off = start + 10 + r.below(60);
            (start, if together { end } else { off })
        })
        .collect();
    let mut held = Vec::new();
    // With Blind the hand comes back to the same two, so that one thing lies on another.
    let few = [r.of(&ALL), r.of(&ALL)];
    for _ in 0..1 + r.below(if has.blind { 6 } else { 2 }) {
        let start = r.below(80);
        let of = if has.blind { r.of(&few) } else { r.of(&ALL) };
        let what = (of, r.of(&[0.0, 0.5, 1.0]));
        held.push((start, what, start + 5 + r.below(50), r.of(&[1.5, 3.0])));
    }
    let blind = r.below(100);
    // Up to three times in Blind: one clear or fade may run through more than one end of it.
    let mut blinds = vec![(blind, blind + 5 + r.below(60), r.of(&[0.0, 1.5, 3.0]))];
    for _ in 0..r.below(3) {
        let start = blinds[blinds.len() - 1].1 + 1 + r.below(20);
        blinds.push((start, start + 1 + r.below(15), r.of(&[0.0, 1.5, 3.0])));
    }
    if !has.hand {
        held.clear();
    }
    let run = |backwards: bool| -> Vec<([f64; 7], [bool; 7])> {
        let mut e = rig(&looks);
        let mut edited = false;
        (0..360)
            .map(|i| {
                let t = i as f64 * TICK;
                let mut comes = [false; 7];
                let mut ids: Vec<u32> = (1..=count).collect();
                if backwards {
                    ids.reverse();
                }
                for id in ids {
                    let (start, off) = on[id as usize - 1];
                    if start == i {
                        up(&mut e, id, t);
                        comes = [true; 7];
                    }
                    if off == i {
                        e.release_playback(id, t).unwrap();
                    }
                }
                if has.blind && blinds.iter().any(|b| b.0 == i) {
                    edited = false;
                    e.enter_blind();
                }
                for &(start, (of, level), off, time) in &held {
                    if start == i {
                        hand(&mut e, of, level);
                        edited = true;
                        if !e.blind() {
                            comes = [true; 7];
                        }
                    }
                    if off == i {
                        edited = true;
                        e.clear_timed(time, None).unwrap();
                    }
                }
                for b in blinds.iter().filter(|b| has.blind && b.1 == i) {
                    e.leave_blind(b.2, false).unwrap();
                    // On the cell of a bar what is new comes in at once (FIX-289).
                    (comes[1], comes[2]) = (true, true);
                    // Without a time what was done in Blind is there at once; when nothing was, nothing moves.
                    if b.2 == 0.0 && edited {
                        comes = [true; 7];
                    }
                }
                e.tick(t);
                (LIGHTS.map(|l| light(&e, l) * 2.55), comes)
            })
            .collect()
    };
    let got = run(false);
    let mut was = [0.0; 7];
    for (i, (now, comes)) in got.iter().enumerate() {
        for (l, (now, was)) in now.iter().zip(was).enumerate() {
            if !comes[l] && (now - was).abs() > 20.0 {
                return Some(format!(
                    "{}, tick {i}: {was:.0} to {now:.0}",
                    name(LIGHTS[l])
                ));
            }
        }
        was = *now;
    }
    // A hand that is not cleared, or taken again, may still hold something.
    if !has.hand && was.iter().any(|l| *l > 0.0) {
        return Some(format!("not dark at the end: {was:?}"));
    }
    if together {
        let other = run(true);
        for (i, (a, b)) in got.iter().zip(&other).enumerate() {
            if a.0.iter().zip(b.0).any(|(a, b)| (a - b).abs() > 1.5) {
                return Some(format!("tick {i}: the order counts, {a:?} or {b:?}"));
            }
        }
    }
    None
}

/// An intensity shape that stands still, on one lamp or cell.
fn shape_of(of: Item, size: f64) -> Json {
    json!({"shape": {"Wave": "Square"}, "attributes": ["Dimmer"], "members": [name(of)], "blend": "Over",
        "params": {"size": size, "bpm": 0.0, "mode": "Absolute"}})
}

/// A random show of memories and lists with levels and standing intensity shapes: the first step of more than 20 of 255 at a tick on
/// which no look and no cue comes in.
fn wrong_shapes(seed: u64) -> Option<String> {
    let mut r = Rng(seed * 7919 + 13);
    let lights = [PAR, BAR_1, DUO_1];
    let count = 2 + r.below(3) as u32;
    // A cell that only a shape speaks for is not worked out on its own (FIX-312): this look speaks for them all.
    let all = [BAR, BAR_1, DUO, DUO_1, PAR].map(|of| (of, 1.0));
    let (mut looks, mut acts) = (vec![look(9, "Low", &all, 0.0)], Vec::new());
    for id in 1..=count {
        let list = r.below(2) == 0;
        let (mut cues, mut had) = (Vec::new(), [false; 3]);
        for number in 1..=if list { 2 } else { 1 } {
            let (mut values, mut effects) = (json!({}), Vec::new());
            for (of, had) in lights.into_iter().zip(&mut had) {
                // A cell that the next cue leaves out steps as the fade ends (FIX-313): there it keeps a level.
                let keeps = std::mem::take(had);
                if r.below(2) == 0 || keeps {
                    *had = true;
                    values[name(of)] = json!({ "Dimmer": r.of(&[0.0, 0.2, 0.5, 1.0]) });
                }
                if r.below(2) == 0 {
                    effects.push(shape_of(of, r.of(&[0.2, 0.5, 1.0])));
                    *had = true;
                }
            }
            for bar in [BAR, DUO] {
                values[name(bar)] = json!({ "Dimmer": 1.0 });
            }
            cues.push(
                json!({"number": number, "values": values, "effects": effects,
                "fade_in": r.of(&[1.5, 4.0, 8.0])}),
            );
        }
        let priority = r.of(&["Low", "Normal", "Normal", "High"]);
        let mut look = json!({"id": id, "priority": priority, "release_time": r.of(&[1.5, 3.0, 5.0]), "cues": cues});
        if list {
            look["list"] = json!({"tracking": false, "fader": "KillWithOff", "fire_first_cue": true,
                "loop": "StopOnFinal"});
        }
        looks.push(look);
        let start = r.below(120);
        acts.push((
            start,
            start + 20 + r.below(60),
            start + 20 + r.below(200),
            list,
        ));
    }
    let mut e = rig(&looks);
    up(&mut e, 9, 0.0);
    let mut was = [0.0; 3];
    for i in 0..560 {
        let t = i as f64 * TICK;
        let mut comes = i == 0;
        for (id, &(start, go, off, list)) in (1..).zip(&acts) {
            if i == start {
                up(&mut e, id, t);
            }
            // The fade in of a memory leaves 0 a tick after it is fired.
            comes |= i == start || i == start + 1;
            if i == go && list && go < off {
                e.cuelist(Some(id), ListAction::Go, t).unwrap();
                comes = true;
            }
            if i == off {
                e.release_playback(id, t).unwrap();
            }
        }
        e.tick(t);
        let now = lights.map(|l| light(&e, l) * 2.55);
        for (l, (now, was)) in lights.iter().zip(now.iter().zip(was)) {
            if !comes && (now - was).abs() > 20.0 {
                return Some(format!("{}, tick {i}: {was:.0} to {now:.0}", name(*l)));
            }
        }
        was = now;
    }
    None
}

#[test]
fn eng_31_random_shapes_come_in_and_go_without_a_step() {
    let bad: Vec<_> = (1..=shows())
        .filter_map(|seed| wrong_shapes(seed).map(|why| (seed, why)))
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {} shows step, {:?}",
        bad.len(),
        shows(),
        &bad[..bad.len().min(8)]
    );
}

/// `LET_GO_SHOWS` sets how many of each kind.
fn shows() -> u64 {
    std::env::var("LET_GO_SHOWS").map_or(200, |n| n.parse().unwrap())
}

#[track_caller]
fn at_most(has: Has, most: usize) {
    let bad: Vec<_> = (1..=shows())
        .filter_map(|seed| wrong(seed, has).map(|why| (seed, why)))
        .collect();
    assert!(
        bad.len() <= most,
        "{has:?}: {} of {} shows step, {:?}",
        bad.len(),
        shows(),
        &bad[..bad.len().min(8)]
    );
}

#[test]
fn eng_30_random_looks_on_fixtures_and_cells_go_without_a_step() {
    at_most(Has::default(), 0);
}

#[test]
fn fx_108_random_dips_on_fixtures_and_cells_go_without_a_step() {
    let dips = true;
    at_most(
        Has {
            dips,
            ..Has::default()
        },
        0,
    );
}

#[test]
fn eng_10_random_clears_on_fixtures_and_cells_go_without_a_step() {
    let hand = true;
    at_most(
        Has {
            hand,
            ..Has::default()
        },
        0,
    );
    let dips = true;
    at_most(
        Has {
            hand,
            dips,
            ..Has::default()
        },
        0,
    );
}

#[test]
fn prg_107_random_clears_with_blind_go_without_a_step() {
    let (hand, blind) = (true, true);
    at_most(
        Has {
            hand,
            blind,
            ..Has::default()
        },
        0,
    );
}

/// The same for what is no intensity: Pan of a lamp, and Zoom of a strip and its two cells. Nothing steps but by a touch on
/// stage (`whole`: also of the strip as a whole), and what the hand holds for a lamp or cell itself is there when the fade out of Blind is over.
fn wrong_ltp(seed: u64, whole: bool) -> Option<String> {
    let mut r = Rng(seed * 7919 + 13);
    let ltp = |n: &str, c: u16| json!({ "name": n, "group": "P", "kind": "Ltp", "channel": c });
    let mode = |footprint: u16, attributes: Json, cells: Json| {
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [
            { "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells } ] })
    };
    let cell = |c: u16| json!({ "attributes": [ltp("Zoom", c)] });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "PRG-107",
        "profiles": { "head": mode(1, json!([ltp("Pan", 1)]), json!([])),
            "strip": mode(2, json!([]), json!([cell(1), cell(2)])) },
        "patch": [ { "id": 201, "profile": "head", "universe": 1, "address": 1 },
            { "id": 902, "profile": "strip", "universe": 1, "address": 2 } ],
        "playbacks": [ { "id": 1, "cues": [ { "values": { "201": { "Pan": 0.3 }, "902": { "Zoom": 0.3 } } } ] } ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    let items = [
        (PAR, "Pan"),
        (STRIP, "Zoom"),
        (STRIP_1, "Zoom"),
        (item(902, 2), "Zoom"),
    ];
    let own = [items[0], items[2], items[3]];
    let mut was = [77.0; 3];
    // The tick at which every fade out of Blind is over, and whether nothing was done since the last.
    let (mut end, mut quiet) = (0, false);
    let mut edited = false;
    for i in 0..400 {
        let mut touched = false;
        if i > 2 && i < 250 && r.below(12) == 0 {
            match r.below(5) {
                0 | 1 => {
                    let (of, name) = if whole { r.of(&items) } else { r.of(&own) };
                    e.set_item_value(of, name, r.of(&[0.0, 0.5, 1.0])).unwrap();
                    touched = !e.blind();
                    edited = true;
                    quiet = false;
                }
                2 => {
                    e.clear_timed(r.of(&[1.5, 3.0]), None).unwrap();
                    edited = true;
                    quiet = false;
                }
                _ if e.blind() => {
                    let time = r.of(&[0.0, 1.5, 3.0]);
                    touched = time == 0.0 && edited;
                    e.leave_blind(time, false).unwrap();
                    end = end.max(i + (f64::from(time) / TICK).round() as usize);
                    quiet = true;
                }
                _ => {
                    e.enter_blind();
                    (quiet, edited) = (false, false);
                }
            }
        }
        e.tick(i as f64 * TICK);
        let now = [1, 2, 3].map(|a| f64::from(dmx(&e, a)));
        for l in 0..3 {
            if !touched && (now[l] - was[l]).abs() > 20.0 {
                return Some(format!(
                    "{}, tick {i}: {} to {}",
                    name(own[l].0),
                    was[l],
                    now[l]
                ));
            }
            let held = e.programmer().stored_item(own[l].0, own[l].1);
            if let (true, Some(v)) = (quiet && i == end, held) {
                let Stored::Value(v) = v else {
                    panic!("no value")
                };
                if (now[l] - f64::from(v.level()) * 255.0).abs() > 2.0 {
                    return Some(format!(
                        "{}, tick {i}: {} and not {v:?}",
                        name(own[l].0),
                        now[l]
                    ));
                }
            }
        }
        was = now;
    }
    None
}

#[test]
fn prg_107_random_clears_of_positions_with_blind_go_without_a_step() {
    // FIX-305: a Clear on a cell over one on its whole fixture steps. Counted, so that it does not grow.
    for (whole, most) in [(false, 0), (true, shows() as usize * 5 / 200)] {
        let bad: Vec<_> = (1..=shows())
            .filter_map(|seed| wrong_ltp(seed, whole).map(|why| (seed, why)))
            .collect();
        assert!(
            bad.len() <= most,
            "whole {whole}: {} of {} shows, {:?}",
            bad.len(),
            shows(),
            &bad[..bad.len().min(8)]
        );
    }
}

/// FIX-304: a dip on a whole fixture skips a cell with a value of its own, and a relative effect needs a level: both turn on or off
/// at once as the last level on a lamp ends. Counted, so that it does not grow.
#[test]
fn eng_32_random_effects_that_switch_step_as_seldom_as_they_did() {
    let (dips, hand, switches) = (true, true, true);
    at_most(
        Has {
            dips,
            hand,
            switches,
            ..Has::default()
        },
        shows() as usize * 7 / 200,
    );
}
