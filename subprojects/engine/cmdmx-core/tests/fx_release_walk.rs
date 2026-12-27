//! FX-108 (FIX-214, FIX-215): nothing gets lighter on the way out. One rig, five kinds of lamp, and a walk over what
//! can stand in the way: a look on the whole fixture or on its cells too, an effect on either, a dip, a chase or a
//! relative one, of the look's own playback or of another, at each priority, with a look of a higher priority on top,
//! for every way in which all of it is let go at once. The light of a cell is its master Dimmer times its own.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::{ListAction, ReleaseScope};
use cmdmx_core::scenario::{build_engine, Scenario};
use common::dmx;
use serde_json::{json, Map, Value as Json};

const TICK: f64 = 0.025;

/// A par; a bar with a master Dimmer and two RGB cells; a strip of two cells with a Dimmer channel each and no master;
/// a bar of two RGB cells and no Dimmer at all; a bar with a master and a Dimmer per cell.
const LAMPS: [(&str, u16, bool); 5] = [
    ("201", 1, false),
    ("901", 11, true),
    ("902", 21, true),
    ("903", 31, true),
    ("904", 41, true),
];

/// What leaves lamp `n`, per cell: 0 to 1.
fn light(e: &Engine, n: usize) -> [f64; 2] {
    let c = |a: u16| f64::from(dmx(e, a)) / 255.0;
    let at = LAMPS[n].1;
    match n {
        0 => [c(at), c(at)],
        1 => [c(at) * c(at + 1), c(at) * c(at + 4)],
        2 => [c(at), c(at + 1)],
        3 => [c(at), c(at + 3)],
        _ => [c(at) * c(at + 1), c(at) * c(at + 2)],
    }
}

fn rig(playbacks: &Json) -> Engine {
    let rgb = |a: u16| {
        json!({ "attributes": [], "colour": { "system": "RGB", "components": [
        { "channel": a }, { "channel": a + 1 }, { "channel": a + 2 } ] } })
    };
    let dimmer = |c: u16| json!({ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c });
    let own = |c: u16| json!({ "attributes": [dimmer(c)] });
    let mode = |footprint: u16, attributes: Json, cells: Json, virtual_dimmer: bool| {
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [
            { "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells,
              "virtual_dimmer": virtual_dimmer } ] })
    };
    let patch: Vec<Json> = ["par", "bar", "strip", "plain", "both"]
        .iter()
        .zip(LAMPS)
        .map(|(profile, (id, address, _))| {
            json!({ "id": id.parse::<u16>().unwrap(), "profile": profile, "universe": 1, "address": address })
        })
        .chain([json!({ "id": 202, "profile": "par", "universe": 1, "address": 51 })])
        .collect();
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "FX-108",
        "profiles": {
            "par": mode(1, json!([dimmer(1)]), json!([]), false),
            "bar": mode(7, json!([dimmer(1)]), json!([rgb(2), rgb(5)]), false),
            "strip": mode(2, json!([]), json!([own(1), own(2)]), false),
            "plain": mode(6, json!([]), json!([rgb(1), rgb(4)]), true),
            "both": mode(3, json!([dimmer(1)]), json!([own(2), own(3)]), false),
        },
        "patch": patch,
        "groups": [ { "id": 1, "fixtures": [901] } ],
        "playbacks": playbacks,
        "expect": [],
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

fn cells() -> Vec<String> {
    (LAMPS.iter().filter(|l| l.2))
        .flat_map(|l| [format!("{}.1", l.0), format!("{}.2", l.0)])
        .chain(["201".to_string()])
        .collect()
}

fn whole() -> Vec<String> {
    LAMPS.iter().map(|l| l.0.to_string()).collect()
}

/// Every lamp at `level`; with `on_cells` their cells at 0.6 as well.
fn values(level: f32, on_cells: bool) -> Json {
    let mut out = Map::new();
    for id in whole() {
        out.insert(id, json!({ "Dimmer": level }));
    }
    if on_cells {
        for id in cells().into_iter().filter(|c| c.contains('.')) {
            out.insert(id, json!({ "Dimmer": 0.6 }));
        }
    }
    Json::Object(out)
}

fn effect(blend: &str, mode: &str, members: &[String]) -> Json {
    json!({ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": members, "blend": blend,
        "params": { "size": 0.8, "bpm": 60.0, "mode": mode } })
}

/// A playback that can be let go in each of the ways: `fade_out` is what a group kill takes.
fn pb(id: u32, values: &Json, effects: &[Json], priority: &str, time: f32, group: bool) -> Json {
    let mut p = json!({ "id": id, "priority": priority, "release_time": time, "fader_mode": 1,
        "cues": [ { "values": values, "effects": effects, "fade_out": time } ] });
    if group {
        p["group"] = json!(1);
    }
    p
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Release all (PBK-52).
    All,
    /// Another playback of the group fires (PBK-25).
    Group,
    /// The timeline that drives them is released (TML-06).
    Timeline,
}

/// Lets everything go at `at` and says that no lamp gets lighter from there, nor jumps when it falls.
fn let_go(e: &mut Engine, way: Way, at: f64, falls: bool, what: &str) {
    let before: Vec<[f64; 2]> = (0..LAMPS.len()).map(|n| light(e, n)).collect();
    match way {
        Way::All => e.release_scope(ReleaseScope::All, at).unwrap(),
        Way::Group => e.set_fader(8, 1.0, at).unwrap(),
        Way::Timeline => e.release_playback(9, at).unwrap(),
    }
    let mut last = before.clone();
    let mut t = at + TICK;
    while t < at + 6.0 {
        e.tick(t);
        for (n, lamp) in LAMPS.iter().enumerate() {
            let now = light(e, n);
            for c in 0..2 {
                assert!(
                    now[c] <= last[n][c] + 0.009,
                    "{what}: lamp {} cell {} goes from {:.3} to {:.3} at {:.3} s",
                    lamp.0,
                    c + 1,
                    last[n][c],
                    now[c],
                    t - at
                );
                assert!(
                    !falls || t > at + 1.5 * TICK || now[c] >= before[n][c] - 0.012,
                    "{what}: lamp {} cell {} drops from {:.3} to {:.3} at once",
                    lamp.0,
                    c + 1,
                    before[n][c],
                    now[c]
                );
            }
            last[n] = now;
        }
        t += if t < at + 0.1 { TICK } else { 0.15 };
    }
    assert!(last.iter().flatten().all(|l| *l < 0.01), "{what}: {last:?}");
}

#[test]
fn fx_108_nothing_gets_lighter_on_the_way_out_of_a_release_all() {
    walk(Way::All);
}

#[test]
fn fx_108_nothing_gets_lighter_on_the_way_out_of_a_group() {
    walk(Way::Group);
}

#[test]
fn fx_108_nothing_gets_lighter_on_the_way_out_of_a_timeline() {
    walk(Way::Timeline);
}

fn walk(way: Way) {
    let mut failed: Vec<String> = Vec::new();
    let mut runs = 0;
    for on_cells in [false, true] {
        for members in [whole(), cells()] {
            for (blend, mode) in [
                ("Multiply", "Absolute"),
                ("Over", "Absolute"),
                ("Over", "Relative"),
            ] {
                for owner in ["own", "Low", "Normal", "High"] {
                    for top in [false, true] {
                        for (look, other) in [(2.0, 2.0), (5.0, 0.0), (0.0, 5.0), (5.0, 2.0)] {
                            for start in [1.0, 1.25, 1.5] {
                                let what = format!(
                                    "{way:?}, look on cells {on_cells}, effect on {}, {blend} {mode}, {owner}, \
                                     look on top {top}, {look} s and {other} s, from {start}",
                                    members[0]
                                );
                                let fx = effect(blend, mode, &members);
                                let g = way == Way::Group;
                                let level = values(1.0, on_cells);
                                let none = json!({});
                                let mut all = if owner == "own" {
                                    vec![pb(1, &level, &[fx], "Normal", look, g)]
                                } else {
                                    // The effect's playback has the lower id: it is let go first.
                                    vec![
                                        pb(1, &none, &[fx], owner, other, g),
                                        pb(2, &level, &[], "Normal", look, g),
                                    ]
                                };
                                if top {
                                    all.push(pb(3, &values(0.3, false), &[], "High", other, g));
                                }
                                let ids: Vec<u32> = all
                                    .iter()
                                    .map(|p| p["id"].as_u64().unwrap() as u32)
                                    .collect();
                                all.push(pb(
                                    8,
                                    &json!({ "202": { "Dimmer": 1.0 } }),
                                    &[],
                                    "Normal",
                                    0.0,
                                    g,
                                ));
                                let tracks: Vec<Json> = (ids.iter())
                                    .map(|id| json!({ "playback": id, "clips": [
                                        { "id": id, "start": 0, "points": [[0, 1.0], [60000, 1.0]] }] }))
                                    .collect();
                                all.push(json!({ "id": 9, "kind": "Timeline",
                                    "timeline": { "length": 60000, "tracks": tracks } }));
                                let mut e = rig(&Json::Array(all));
                                if way == Way::Timeline {
                                    e.set_fader(9, 1.0, 0.0).unwrap();
                                    e.cuelist(Some(9), ListAction::Go, 0.0).unwrap();
                                } else {
                                    for id in ids {
                                        e.set_fader(id, 1.0, 0.0).unwrap();
                                    }
                                }
                                let mut t = 0.0;
                                while t <= start + 1e-9 {
                                    e.tick(t);
                                    t += TICK;
                                }
                                runs += 1;
                                // A look that falls starts where it stands. Under one that is on top, that one.
                                let falls = look > 0.0 && !(top && other == 0.0);
                                let ran =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                        let_go(&mut e, way, start, falls, &what);
                                    }));
                                if let Err(why) = ran {
                                    failed.push(
                                        why.downcast_ref::<String>().cloned().unwrap_or_default(),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {runs}:\n{}",
        failed.len(),
        failed
            .iter()
            .step_by(failed.len().div_ceil(25))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// All of it off, from `start`; what is on stage just before.
fn released(playbacks: Json, start: f64) -> (Engine, [f64; 2]) {
    let ids: Vec<u32> = (playbacks.as_array().unwrap().iter())
        .map(|p| p["id"].as_u64().unwrap() as u32)
        .collect();
    let mut e = rig(&playbacks);
    for id in ids {
        e.set_fader(id, 1.0, 0.0).unwrap();
    }
    let mut t = 0.0;
    while t <= start + 1e-9 {
        e.tick(t);
        t += TICK;
    }
    let before = light(&e, 1);
    e.release_scope(ReleaseScope::All, start).unwrap();
    (e, before)
}

fn close(got: f64, expected: f64, what: &str) {
    assert!(
        (got - expected).abs() < 0.012,
        "{what}: {got:.3}, expected {expected:.3}"
    );
}

/// Two looks over the same dipped cells with virtual Dimmers: one is released with 2 s, the other stays, and the dip
/// goes in 2 s as well. The falling one keeps the dip it had, the one that stays gets its light back evenly, and the
/// lamp shows the higher of the two at every moment, without a jump where one passes the other.
#[test]
fn fx_108_a_falling_look_keeps_its_dip_beside_one_that_stays() {
    let dip = json!({ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": ["901.1"],
        "blend": "Multiply", "params": { "size": 0.8, "bpm": 0.0, "mode": "Absolute" } });
    let mut e = rig(&json!([
        pb(1, &values(1.0, false), &[], "Normal", 2.0, false),
        pb(2, &values(0.5, false), &[], "Normal", 2.0, false),
        pb(3, &json!({}), &[dip], "Normal", 2.0, false),
    ]));
    for id in [1, 2, 3] {
        e.set_fader(id, 1.0, 0.0).unwrap();
    }
    e.tick(0.0);
    close(light(&e, 1)[0], 0.2, "at the bottom");
    e.release_playback(1, 0.0).unwrap();
    e.release_playback(3, 0.0).unwrap();
    for i in 1..=100 {
        let t = f64::from(i) * TICK;
        e.tick(t);
        let k = ((t - TICK) / 2.0).min(1.0);
        let expected = ((1.0 - k) * 0.2_f64).max(0.5 * (0.2 + 0.8 * k));
        close(light(&e, 1)[0], expected, &format!("cell 1 at {t:.3} s"));
        close(
            light(&e, 1)[1],
            (1.0 - k).max(0.5),
            &format!("cell 2 at {t:.3} s"),
        );
    }
}

/// A cell that its own value keeps dark stays dark while its master falls (PRG-47).
#[test]
fn fx_108_a_cell_held_dark_by_its_own_value_stays_dark() {
    let mut level = values(1.0, false);
    level["901.1"] = json!({ "Dimmer": 0.0 });
    let (mut e, before) = released(json!([pb(1, &level, &[], "Normal", 2.0, false)]), 1.0);
    assert_eq!(before, [0.0, 1.0]);
    for i in 1..=100 {
        e.tick(1.0 + f64::from(i) * TICK);
        assert_eq!(light(&e, 1)[0], 0.0, "tick {i}");
    }
}

/// A hand or a group master in mode HTP holds the bar's master when the look has gone: its light comes back with the
/// dip, evenly, and not at once at the end of the look's fall.
#[test]
fn fx_108_what_holds_the_bar_gets_its_light_back_evenly() {
    let dip = json!({ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": ["901.1"],
        "blend": "Multiply", "params": { "size": 1.0, "bpm": 0.0, "mode": "Absolute" } });
    let master = json!({ "id": 7, "kind": "GroupMaster", "master":
        { "group": 1, "mode": "Htp", "scale": 100, "enabled": true, "level": 0.0 } });
    for by_hand in [true, false] {
        let mut e = rig(&json!([
            pb(1, &values(1.0, false), &[], "Normal", 2.0, false),
            pb(
                3,
                &json!({}),
                std::slice::from_ref(&dip),
                "Normal",
                4.0,
                false
            ),
            master,
        ]));
        e.set_fader(7, 0.0, 0.0).unwrap();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.set_fader(3, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let mut last = light(&e, 1)[0];
        assert_eq!(last, 0.0);
        e.release_scope(ReleaseScope::All, 0.0).unwrap();
        if by_hand {
            common::select(&mut e, &[901]);
            e.set_programmer_level("Dimmer", 1.0).unwrap();
        } else {
            e.set_fader(7, 1.0, 0.0).unwrap();
        }
        for i in 1..=170 {
            e.tick(f64::from(i) * TICK);
            let now = light(&e, 1)[0];
            assert!(
                (now - last).abs() < 0.02,
                "by hand {by_hand}, tick {i}: {last} -> {now}"
            );
            last = now;
        }
        assert!(last > 0.99, "by hand {by_hand}: {last}");
    }
}

/// Only the look is let go; the effect on its lamps stays, or goes a moment later by a Release or by its fader. A dip
/// that stands still, so whatever moves is the fall: every cell starts where it stands and goes down evenly.
#[test]
fn fx_108_a_look_let_go_under_a_dip_that_stays_falls_from_its_dipped_level() {
    for after in ["stays", "released", "fader"] {
        for members in [whole(), cells()] {
            let mut dip = effect("Multiply", "Absolute", &members);
            dip["params"]["bpm"] = json!(0.0);
            let mut e = rig(&json!([
                pb(1, &values(1.0, false), &[], "Normal", 2.0, false),
                pb(2, &json!({}), &[dip], "Normal", 0.0, false),
            ]));
            for id in [1, 2] {
                e.set_fader(id, 1.0, 0.0).unwrap();
            }
            e.tick(0.0);
            let before: Vec<[f64; 2]> = (0..LAMPS.len()).map(|n| light(&e, n)).collect();
            e.release_playback(1, 0.0).unwrap();
            for i in 1..=82 {
                let t = f64::from(i) * TICK;
                if i == 40 && after == "released" {
                    e.release_playback(2, t).unwrap();
                }
                if i == 40 && after == "fader" {
                    e.set_fader(2, 0.0, t).unwrap();
                }
                e.tick(t);
                let left = 1.0 - ((t - TICK) / 2.0).min(1.0);
                for (n, lamp) in LAMPS.iter().enumerate() {
                    // A master and a cell Dimmer with their own channels both fall.
                    let left = if n == 4 { left * left } else { left };
                    for (c, was) in before[n].iter().enumerate() {
                        close(
                            light(&e, n)[c],
                            was * left,
                            &format!(
                                "dip on {} {after}: lamp {} cell {} at {t:.3} s",
                                members[0],
                                lamp.0,
                                c + 1
                            ),
                        );
                    }
                }
            }
        }
    }
}
