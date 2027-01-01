//! After a jump the stage is right: `specs/modules/timeline.md` TML-09, TML-14 (edits while it
//! runs) and the engine's part of TML-34 (what a tick and a jump cost).
//!
//! TML-09 promises that for memories and tracking lists a jump to T gives the frames that playing
//! from 0 to T gives, within 1 DMX step. `same_after_jump` proves it: many shows from a fixed
//! random sequence, at many positions, compared at T and for the three seconds after it, for a
//! jump from the start and for one from somewhere else. The API is that of `timeline_run.rs`.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackChange, PlaybackId};
use cmdmx_core::programmer::Item;
use cmdmx_core::scenario::{build_engine, Scenario};
use cmdmx_core::timeline::{Put, TimelineChange};
use cmdmx_core::undo::History;
use cmdmx_core::value::Value;
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;
const TL: PlaybackId = 99;
const FIXTURES: u32 = 6;
/// The channels of a bar.
const WIDE: u32 = 12;
/// A show from this seed on is of bars, with values on cells (FIX-131).
const CELLS: u64 = 1 << 32;
/// A show from this seed on also has pixel-map effects on the cells (FIX-154).
const MAPS: u64 = 2 << 32;
/// From this one on on fixtures again, with most playbacks in one of two groups (FIX-132).
const GROUPS: u64 = 3 << 32;
/// From this one on some looks have become lists since: clips on linked cues (FIX-133).
const CLIP_LISTS: u64 = 4 << 32;
/// From this one on cues also have effects that stand still: levels, dips and movement (FIX-285).
const EFFECTS: u64 = 5 << 32;
/// From here on whatever a clip does falls on whole seconds, so that events of several tracks meet, and a chase plays along.
const MEETS: u64 = 6 << 32;

fn engine_of(fixtures: u32, playbacks: Vec<Json>) -> Engine {
    let patch: Vec<Json> = (1..=fixtures)
        .map(|i| {
            json!({"id": i, "profile": "mover", "universe": (i - 1) / 128 + 1,
                   "address": ((i - 1) % 128) * 4 + 1})
        })
        .collect();
    patched(patch, playbacks)
}

/// Bars instead: a mover with two cells of a colour and a white, `WIDE` channels each.
fn bars(playbacks: Vec<Json>) -> Engine {
    let patch = (1..=FIXTURES)
        .map(|i| json!({"id": i, "profile": "bar", "universe": 1, "address": (i - 1) * WIDE + 1}))
        .collect();
    patched(patch, playbacks)
}

fn patched(patch: Vec<Json>, playbacks: Vec<Json>) -> Engine {
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "TML-09",
        "profiles": {"mover": {"attributes": [
            {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1},
            {"name": "Pan", "group": "P", "kind": "Ltp", "channel": 2},
            {"name": "Tilt", "group": "P", "kind": "Ltp", "channel": 3},
            {"name": "Zoom", "group": "B", "kind": "Ltp", "channel": 4}
        ]}, "bar": {"modes": [{"name": "12ch", "footprint": 12, "attributes": [
            {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1},
            {"name": "Pan", "group": "P", "kind": "Ltp", "channel": 2},
            {"name": "Tilt", "group": "P", "kind": "Ltp", "channel": 3},
            {"name": "Zoom", "group": "B", "kind": "Ltp", "channel": 4}
        ], "cells": [
            {"colour": {"system": "RGB", "components": [{"channel": 5}, {"channel": 6}, {"channel": 7}]},
             "attributes": [{"name": "White", "group": "C", "kind": "Ltp", "channel": 8, "emitter": true}]},
            {"colour": {"system": "RGB", "components": [{"channel": 9}, {"channel": 10}, {"channel": 11}]},
             "attributes": [{"name": "White", "group": "C", "kind": "Ltp", "channel": 12, "emitter": true}]}
        ]}]}, "duo": {"modes": [{"name": "3ch", "footprint": 3, "attributes": [
            {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1}
        ], "cells": [
            {"attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 2}]},
            {"attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 3}]}
        ]}]}},
        "patch": patch, "playbacks": playbacks, "expect": []
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

/// xorshift: the same shows on every machine and every run.
struct Dice(u64, Kind);

/// What the values of a random show are on.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Fixtures,
    Groups,
    ClipLists,
    Effects,
    Meets,
    Cells,
    Maps,
}

fn kind(seed: u64) -> Kind {
    match seed {
        MEETS.. => Kind::Meets,
        EFFECTS.. => Kind::Effects,
        CLIP_LISTS.. => Kind::ClipLists,
        GROUPS.. => Kind::Groups,
        MAPS.. => Kind::Maps,
        CELLS.. => Kind::Cells,
        _ => Kind::Fixtures,
    }
}

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 33) as u32 % n
    }
    fn one(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len() as u32) as usize]
    }
    fn level(&mut self) -> f32 {
        self.pick(&[0.0, 0.2, 0.5, 0.8, 1.0])
    }
}

/// Values for one to three fixtures: not every look holds every attribute.
fn values(d: &mut Dice) -> Json {
    if d.1 >= Kind::Cells {
        return cell_values(d);
    }
    let mut out = serde_json::Map::new();
    for _ in 0..=d.below(3) {
        let mut a = serde_json::Map::new();
        for name in ["Dimmer", "Pan", "Tilt", "Zoom"] {
            if !d.one(3) {
                a.insert(name.into(), json!(d.level()));
            }
        }
        out.insert((1 + d.below(FIXTURES)).to_string(), a.into());
    }
    out.into()
}

/// Values for one to three bars or cells of them.
fn cell_values(d: &mut Dice) -> Json {
    let mut out = serde_json::Map::new();
    for _ in 0..=d.below(3) {
        let (fixture, cell) = (1 + d.below(FIXTURES), d.below(3));
        let (key, names) = match cell {
            0 => (
                fixture.to_string(),
                &["Dimmer", "Pan", "Zoom", "Colour", "White"][..],
            ),
            c => (format!("{fixture}.{c}"), &["Dimmer", "Colour", "White"][..]),
        };
        let mut a = serde_json::Map::new();
        for name in names {
            if !d.one(3) {
                let value = match *name {
                    "Colour" => json!({"r": d.level(), "g": d.level(), "b": d.level()}),
                    _ => json!(d.level()),
                };
                a.insert((*name).into(), value);
            }
        }
        out.insert(key, a.into());
    }
    out.into()
}

const TIMES: [f64; 6] = [0.0, 0.0, 0.5, 1.0, 1.73, 4.0];

fn cue(d: &mut Dice, n: u32) -> Json {
    let mut cue = json!({
        "number": n, "values": values(d), "fade_in": d.pick(&TIMES), "delay": d.pick(&[0.0, 0.0, 0.6]),
        "overlap": d.pick(&[100.0, 100.0, 50.0])
    });
    if d.one(2) {
        cue["fade_out"] = json!(d.pick(&TIMES));
    }
    if d.1 == Kind::Effects && !d.one(3) {
        cue["effects"] = (0..=d.below(2)).map(|_| still_effect(d)).collect();
    }
    if d.1 == Kind::Maps && !d.one(3) {
        let members: Vec<String> = (0..=d.below(3))
            .map(|_| format!("{}.{}", 1 + d.below(FIXTURES), 1 + d.below(2)))
            .collect();
        cue["effects"] = json!([map(d.pick(&["Colour", "Dimmer"]), &members)]);
    }
    cue
}

/// An effect that stands still, for a jump starts it at its beginning (TML-09).
fn still_effect(d: &mut Dice) -> Json {
    let members: Vec<String> = (0..=d.below(3))
        .map(|k| (1 + (k + d.below(2) * 3) % FIXTURES).to_string())
        .collect();
    let members: Vec<&String> = members
        .iter()
        .enumerate()
        .filter(|(i, m)| !members[..*i].contains(m))
        .map(|m| m.1)
        .collect();
    let (attribute, blend, mode) = d.pick(&[
        ("Dimmer", "Over", "Absolute"),
        ("Dimmer", "Multiply", "Absolute"),
        ("Dimmer", "Over", "Relative"),
        ("Pan", "Over", "Relative"),
        ("Tilt", "Over", "Absolute"),
    ]);
    json!({"shape": {"Wave": d.pick(&["Square", "RampDown"])}, "attributes": [attribute], "members": members,
        "blend": blend, "params": {"size": d.pick(&[0.2, 0.5]), "bpm": 0.0, "mode": mode}})
}

/// A pixel-map effect over `members`. All its colours are the same, so it looks the same wherever
/// its clock is: effects start at their beginning after a jump (TML-09).
fn map(output: &str, members: &[impl AsRef<str>]) -> Json {
    let blue = json!({"r": 0.0, "g": 0.0, "b": 1.0});
    let members: Vec<Json> = (members.iter())
        .map(|m| serde_json::to_value(m.as_ref().parse::<Item>().unwrap()).unwrap())
        .collect();
    json!({"shape": {"Map": "Linear"}, "attributes": [output], "members": members,
           "colours": [blue, blue], "map": {"output": output}})
}

fn playback(d: &mut Dice, id: u32) -> Json {
    let mut pb = json!({
        "id": id, "release_time": d.pick(&TIMES),
        "priority": d.pick(&["Normal", "Normal", "Normal", "High"])
    });
    if d.1 == Kind::Groups && !d.one(4) {
        pb["group"] = json!(1 + d.below(2));
    }
    if d.one(2) {
        pb["cues"] = json!([cue(d, 1)]);
        pb["fader_mode"] = json!(d.pick(&[0, 1, 2]));
        pb["kill_point"] = json!(d.pick(&["FadeOutComplete", "FaderAtZero"]));
        if d.one(3) {
            pb["release_mask"] = json!(["P"]);
        }
        return pb;
    }
    let cues: Vec<Json> = (1..=3 + d.below(3))
        .map(|n| {
            let mut c = cue(d, n);
            let offset = d.pick(&[0.0, 0.5, 2.2]);
            match d.below(4) {
                0 => c["link"] = json!({"type": "After", "offset": offset}),
                1 => c["link"] = json!({"type": "With", "offset": offset}),
                _ => {}
            }
            c
        })
        .collect();
    pb["cues"] = json!(cues);
    let fader = match d.1 {
        Kind::ClipLists => d.pick(&["KillWithOff", "KillAtZero"]),
        _ => "KillWithOff",
    };
    pb["list"] = json!({"tracking": true, "fader": fader, "fire_first_cue": true,
                        "loop": d.pick(&["StopOnFinal", "StopOnFinal", "Loop"])});
    pb
}

/// A show of `playbacks` looks and lists, and a timeline of `length` ms with about `items` clips
/// and events on them.
fn show(seed: u64, playbacks: u32, length: u32, items: u32) -> Engine {
    let d = &mut Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, kind(seed));
    let mut all: Vec<Json> = (1..=playbacks).map(|id| playback(d, id)).collect();
    let meets = d.1 == Kind::Meets;
    let grid = if meets { 1_000 } else { 1 };
    if meets {
        // On a fixture that `same_after_jump` leaves out: a chase starts at its beginning after a jump (TML-09).
        let step = |level: f32| json!({"values": {FIXTURES.to_string(): {"Dimmer": level}}});
        let id = d.below(playbacks + 1) + 1;
        all.retain(|p| p["id"] != json!(id));
        all.push(json!({"id": id, "kind": "Chase", "priority": d.pick(&["Normal", "High"]), "release_time": d.pick(&TIMES),
            "cues": [step(d.level()), step(d.level())]}));
    }
    let mut tracks = Vec::new();
    let mut next_id = 1;
    for pb in &all {
        let list = pb.get("list").is_some() && !(d.1 == Kind::ClipLists && d.one(2));
        let mut times: Vec<u32> = (0..1 + items / playbacks)
            .map(|_| {
                if d.one(6) {
                    0
                } else {
                    d.below(length) / grid * grid
                }
            })
            .collect();
        times.sort_unstable();
        times.dedup();
        let mut clips = Vec::new();
        let mut cues = Vec::new();
        for (i, &start) in times.iter().enumerate() {
            next_id += 1;
            if list {
                let count = pb["cues"].as_array().unwrap().len() as u32;
                let mut event = json!({"id": next_id, "time": start});
                if !d.one(4) {
                    event["cue"] = json!(1 + d.below(count));
                }
                cues.push(event);
                continue;
            }
            let room = times.get(i + 1).copied().unwrap_or(length) - start;
            // Some end early, some touch the next one, some run past it.
            let long = match d.below(4) {
                0 => room,
                1 => room + 700,
                _ => (1 + d.below(room.max(1))).next_multiple_of(grid),
            }
            .max(1);
            let mut points = vec![json!([0, d.level()])];
            for k in 1..=d.below(3) {
                let at = u64::from(long) * u64::from(k) / 4;
                if at > 0 && at < u64::from(long) && long > 8 {
                    points.push(json!([at, d.level()]));
                }
            }
            points.push(json!([long, d.level()]));
            clips.push(json!({"id": next_id, "start": start, "points": points}));
        }
        tracks.push(json!({"playback": pb["id"], "clips": clips, "cues": cues}));
    }
    all.push(json!({"id": TL, "kind": "Timeline", "cues": [], "page": 20, "slot": 1,
        "timeline": {"length": length, "tracks": tracks, "at_end": "Hold", "next_id": next_id + 1}}));
    if kind(seed) >= Kind::Cells {
        return bars(all);
    }
    engine_of(FIXTURES, all)
}

fn frame(e: &Engine) -> Vec<u8> {
    let wide = e.fixtures().next().is_some_and(|f| f.profile == "bar");
    let channels = u16::try_from(FIXTURES * if wide { WIDE } else { 4 }).unwrap();
    (1..=channels)
        .map(|a| e.frame(1).unwrap().channel(a).unwrap())
        .collect()
}

/// The frames at `t` and for `after` seconds, after playing to `t` from the start in ticks.
fn played(e: &mut Engine, t: f64, after: f64) -> Vec<Vec<u8>> {
    let mut now = 100.0;
    e.tick(now);
    now += TICK;
    e.timeline_play(TL, now).unwrap();
    let begin = now;
    // Counted, not summed: a sum ends a hair before `t` and would tick twice at that moment.
    for position in (0..).map(|k| f64::from(k) * TICK) {
        if position > t - 1e-9 {
            break;
        }
        e.tick(begin + position);
    }
    frames(e, begin + t, after)
}

fn frames(e: &mut Engine, from: f64, after: f64) -> Vec<Vec<u8>> {
    (0..=(after / TICK) as u32)
        .map(|i| {
            e.tick(from + f64::from(i) * TICK);
            frame(e)
        })
        .collect()
}

/// The frames from `t` on after playing to `before` and jumping there.
fn jumped(e: &mut Engine, before: f64, t: f64, after: f64) -> Vec<Vec<u8>> {
    let mut now = 100.0;
    e.tick(now);
    now += TICK;
    e.timeline_play(TL, now).unwrap();
    for _ in 0..(before / TICK) as u32 {
        e.tick(now);
        now += TICK;
    }
    e.timeline_seek(TL, t, now).unwrap();
    frames(e, now, after)
}

fn close(a: &[Vec<u8>], b: &[Vec<u8>], what: &str) {
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        for (channel, (x, y)) in a.iter().zip(b).enumerate() {
            assert!(
                x.abs_diff(*y) <= 1,
                "{what}: {:.3} s after the jump, address {}: played {x}, jumped {y}",
                i as f64 * TICK,
                channel + 1
            );
        }
    }
}

fn same_after_jump(seed: u64, playbacks: u32, length: u32, items: u32) {
    let d = &mut Dice(seed | 1 << 40, Kind::Fixtures);
    let end = f64::from(length) / 1000.0;
    for k in 0..4 {
        // Mostly anywhere; also onto the exact moment of an event.
        let t = if k == 0 {
            let e = show(seed, playbacks, length, items);
            let tracks = e.playback(TL).unwrap().timeline.clone().unwrap().tracks;
            let starts: Vec<u32> = (tracks.iter())
                .flat_map(|t| {
                    t.clips
                        .iter()
                        .map(|c| c.start)
                        .chain(t.cues.iter().map(|c| c.time))
                })
                .collect();
            f64::from(d.pick(&starts)) / 1000.0
        } else {
            f64::from(d.below(length)) / 1000.0
        };
        let after = (end - t).min(3.0);
        let seen = |mut frames: Vec<Vec<u8>>| {
            if kind(seed) == Kind::Meets {
                let but_the_chase = 4 * (FIXTURES as usize - 1);
                frames.iter_mut().for_each(|f| f.truncate(but_the_chase));
            }
            frames
        };
        let make = || show(seed, playbacks, length, items);
        let expected = seen(played(&mut make(), t, after));
        let from_start = seen(jumped(&mut make(), 0.0, t, after));
        close(&expected, &from_start, &format!("show {seed}, to {t}"));
        let before = f64::from(d.below(length)) / 1000.0;
        let elsewhere = seen(jumped(&mut make(), before, t, after));
        close(
            &expected,
            &elsewhere,
            &format!("show {seed}, from {before} to {t}"),
        );
    }
}

// ---- TML-09 ----------------------------------------------------------------------------------

#[test]
fn tml_09_a_jump_gives_the_frames_that_playing_there_gives() {
    for seed in 1..=60 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

#[test]
fn tml_09_also_in_a_busy_show() {
    for seed in 1000..=1002 {
        same_after_jump(seed, 12, 60_000, 250);
    }
}

#[test]
fn tml_09_also_in_a_show_too_long_to_play_again() {
    same_after_jump(2002, 10, 600_000, 2_500);
}

/// The shows a wide sweep found different once, each reduced below by its cause.
#[test]
fn tml_09_in_the_shows_a_wide_sweep_once_found() {
    for seed in [
        365, 1539, 1822, 2794, 3200, 3923, 3944, 4556, 4634, 6274, 7094, 7404, 8067, 8266, 8501,
        8680, 10149, 11041, 12647, 14801, 22904,
    ] {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// FIX-131: the same with values on cells.
#[test]
fn tml_09_also_with_values_on_cells() {
    for seed in CELLS + 1..=CELLS + 60 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// FIX-154: the same with pixel-map effects on cells.
#[test]
fn tml_09_also_with_map_effects_on_cells() {
    for seed in MAPS + 1..=MAPS + 30 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// FIX-132: the same with playback groups (PBK-25).
#[test]
fn tml_09_also_with_playback_groups() {
    for seed in GROUPS + 1..=GROUPS + 30 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// FIX-133: the same with clips on lists.
#[test]
fn tml_09_also_with_clips_on_lists() {
    for seed in CLIP_LISTS + 1..=CLIP_LISTS + 30 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// FX-26, FIX-285: the same with effects in the cues.
#[test]
fn tml_09_also_with_effects_in_the_cues() {
    for seed in EFFECTS + 1..=EFFECTS + 30 {
        same_after_jump(seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// ENG-30, ENG-33: once a jump and playing took another way to one letting go: a list released while a cue takes it from a
/// shape to a stored level went out with the square of what was left.
#[test]
fn tml_09_let_go_on_the_way_from_a_shape_to_a_level() {
    for k in [307, 435, 462, 1129, 1132, 1493, 2829, 2970] {
        same_after_jump(EFFECTS + k, 1 + (k % 6) as u32, 20_000, 12);
    }
}

/// ENG-33: a clip that goes to 0 while an older one is still open: its look fires again there, from the covers of then.
#[test]
fn tml_09_a_clip_that_ends_over_an_older_one() {
    same_after_jump(3681, 4, 20_000, 12);
    same_after_jump(GROUPS + 3146, 3, 20_000, 12);
    same_after_jump(CLIP_LISTS + 3680, 3, 20_000, 12);
    // The end of a clip and the start of the next are in two ticks here.
    same_after_jump(GROUPS + 10305, 4, 20_000, 12);
}

/// A look on fixture 1 with its clip, up from the first moment to the end: (id, priority, level, fade in, clip).
type Lit = (u32, &'static str, f32, f64, (u32, u32));

/// Fixture 1 (of 255) at each moment, played there and after a jump there, which must be the same.
fn lit(looks: &[Lit], at: &[f64]) -> Vec<u8> {
    let make = || {
        let mut all: Vec<Json> = (looks.iter())
            .map(|(id, priority, level, fade, _)| {
                json!({"id": id, "priority": priority, "release_time": 2.0, "fader_mode": 1,
                    "cues": [{"values": {"1": {"Dimmer": level}}, "fade_in": fade, "fade_out": 1.0}]})
            })
            .collect();
        let tracks: Vec<Json> = (looks.iter())
            .map(|(id, .., (from, to))| {
                json!({"playback": id, "clips": [{"id": id, "start": from, "points": [[0, 1.0], [to - from, 1.0]]}]})
            })
            .collect();
        all.push(
            json!({"id": TL, "kind": "Timeline", "cues": [], "page": 20, "slot": 1,
            "timeline": {"length": 20_000, "tracks": tracks, "at_end": "Hold", "next_id": 50}}),
        );
        engine_of(FIXTURES, all)
    };
    (at.iter())
        .map(|&t| {
            let play = played(&mut make(), t, 0.0)[0][0];
            let jump = jumped(&mut make(), 0.0, t, 0.0)[0][0];
            assert!(
                play.abs_diff(jump) <= 1,
                "at {t}: played {play}, jumped {jump}"
            );
            play
        })
        .collect()
}

fn near(got: &[u8], want: &[f64]) {
    for (g, w) in got.iter().zip(want) {
        assert!(
            (f64::from(*g) - w * 2.55).abs() <= 3.0,
            "{got:?}, not {want:?} %"
        );
    }
}

/// FIX-284: a clip of a higher priority fades over the look below as any playback does, up and down.
#[test]
fn eng_33_a_clip_of_a_higher_priority_fades_over_the_look_below() {
    let looks = [
        (1, "Normal", 1.0, 0.0, (0, 20_000)),
        (2, "High", 0.2, 4.0, (2_000, 10_000)),
    ];
    let got = lit(&looks, &[1.0, 3.0, 4.0, 5.0, 6.0, 9.0, 10.5, 12.0]);
    near(&got, &[100.0, 80.0, 60.0, 40.0, 20.0, 20.0, 60.0, 100.0]);
}

/// ENG-29, *Changing over*: while two clips of one priority relieve each other the look below stays hidden, also after a
/// jump between the two.
#[test]
fn eng_33_two_clips_of_one_priority_relieve_each_other_over_a_look_below() {
    let looks = [
        (1, "Normal", 1.0, 0.0, (0, 20_000)),
        (2, "High", 0.0, 0.0, (1_000, 6_000)),
        (3, "High", 0.0, 4.0, (5_000, 15_000)),
    ];
    let got = lit(&looks, &[2.0, 5.5, 6.5, 7.5, 8.5, 9.5]);
    near(&got, &[0.0; 6]);
}

/// Shows where clips of several tracks meet and a chase plays along.
#[test]
fn tml_09_also_where_clips_meet_and_beside_a_chase() {
    for seed in 1..=60 {
        same_after_jump(MEETS + seed, 1 + (seed % 6) as u32, 20_000, 12);
    }
}

/// A chase starts at the jump, but what the other looks do meanwhile counts from its clip.
#[test]
fn tml_09_a_chase_on_the_way_moves_no_other_look() {
    let look = json!({"id": 1, "fader_mode": 1, "cues": [{"fade_in": 8.0, "fade_out": 8.0,
        "values": {"1": {"Dimmer": 1.0}, "2": {"Dimmer": 1.0}}}]});
    let step = |l: f32| json!({"values": {"2": {"Dimmer": l}}});
    let chase = json!({"id": 2, "kind": "Chase", "cues": [step(1.0), step(0.5)]});
    let clip = |id: u32, from: u32, to: u32| json!({"playback": id, "clips": [{"id": id, "start": from, "points": [[0, 1.0], [to - from, 1.0]]}]});
    let tl = json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9,
        "tracks": [clip(1, 0, 4_000), clip(2, 2_000, 15_000)]}});
    for t in [4.5, 6.0, 8.0] {
        let make = || engine_of(FIXTURES, vec![look.clone(), chase.clone(), tl.clone()]);
        let (a, b) = (
            played(&mut make(), t, 0.0),
            jumped(&mut make(), 0.0, t, 0.0),
        );
        close(
            &[a[0][..4].to_vec()],
            &[b[0][..4].to_vec()],
            &format!("to {t}"),
        );
    }
}

/// A clip that starts while the line of another look reaches 0: what that one leaves is of that moment.
#[test]
fn tml_09_a_clip_that_starts_as_another_ends_leaves_it_its_own_values() {
    for mode in [0, 1, 2] {
        let a = json!({"id": 2, "fader_mode": mode, "release_time": 4.0, "release_mask": ["P"],
            "cues": [{"fade_in": 8.0, "values": {"1": {"Dimmer": 1.0, "Pan": 1.0}}}]});
        let b = json!({"id": 1, "values": {"1": {"Dimmer": 0.5}}});
        let tl = json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 5_000, "points": [[0, 1.0], [9_000, 1.0]]}]},
            {"playback": 2, "clips": [{"id": 2, "start": 0, "points": [[0, 1.0], [4_000, 1.0], [5_000, 0.0]]}]}]}});
        for t in [5.0, 5.5, 7.0] {
            let make = || engine_of(FIXTURES, vec![b.clone(), a.clone(), tl.clone()]);
            let (a, b) = (
                played(&mut make(), t, 0.0),
                jumped(&mut make(), 0.0, t, 0.0),
            );
            close(&a, &b, &format!("mode {mode}, to {t}"));
        }
    }
}

/// A clip: its start and its points, in ms.
type Line = (u32, Vec<(u32, f32)>);

/// A random show of looks on a lamp, a bar whose cells have a Dimmer of their own and one whose cells have none, a clip
/// or two each: what the clips give, what faders moved by hand along the same lines give, and a jump. Some shows loop, have a chase, a muted track or a track that a hand takes. `None`: all the same.
fn by_hand_differs(seed: u64) -> Option<String> {
    let d = &mut Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, Kind::Fixtures);
    let length = 10_000;
    let turns = d.one(2);
    let rounds = if turns { 3 } else { 1 };
    // TML-10: a muted track does nothing; a hand that takes a track has it from then on. What a hand runs does not count for
    // *Changing over* on the timeline (ENG-33), so that look has a priority of its own and no cells.
    let muted = d.one(4).then(|| 2 + d.below(3));
    let taken = (!turns && d.one(4)).then_some(2);
    let mut chases = false;
    let white = |cell: &str| json!({cell: {"Colour": {"r": 1.0, "g": 1.0, "b": 1.0}}});
    let mut floor = json!({"id": 1, "priority": "Low", "values": white("3.1")});
    floor["values"]["3.2"] = white("3.2")["3.2"].clone();
    for of in ["1", "2", "3"] {
        floor["values"][of] = json!({"Dimmer": 1.0});
    }
    let mut all = vec![floor];
    let mut lines: Vec<Vec<Line>> = vec![vec![(0, vec![(0, 1.0), (length, 1.0)])]];
    for id in 2..=3 + d.below(3) {
        let mut values = serde_json::Map::new();
        for of in ["1", "2", "2.1", "2.2", "3", "3.1", "3.2"] {
            if d.one(2) && !(taken == Some(id) && of.contains('.')) {
                values.insert(of.into(), json!({"Dimmer": d.pick(&[0.0, 0.0, 0.5, 1.0])}));
            }
        }
        let on_cells = values.keys().any(|of| of.contains('.'));
        let mut cue =
            json!({"values": values, "fade_in": d.pick(&[0.0, 2.0, 4.0]), "fade_out": 0.0});
        if d.one(4) {
            cue["effects"] = json!([{"shape": {"Wave": "Square"}, "attributes": ["Dimmer"],
                "members": [if taken == Some(id) { "1" } else { d.pick(&["1", "2", "2.1", "3.1"]) }],
                "blend": "Over", "params": {"size": 0.5, "bpm": 0.0, "mode": "Absolute"}}]);
        }
        let prio = d.pick(&["Normal", "High", "High"]);
        let prio = if taken == Some(id) { "VeryHigh" } else { prio };
        all.push(
            json!({"id": id, "priority": prio, "release_time": d.pick(&[0.0, 2.0]),
            "fader_mode": d.pick(&[0, 1]), "cues": [cue]}),
        );
        if d.one(6) {
            chases = true;
            let step = |l: f32| json!({"values": {"1": {"Dimmer": l}, "2": {"Dimmer": 1.0 - l}}});
            if let Some(look) = all.last_mut() {
                look["kind"] = json!("Chase");
                look["cues"] = json!([step(1.0), step(0.0)]);
            }
        }
        let mut clips: Vec<Line> = Vec::new();
        let mut from = d.below(8) * 500;
        for _ in 0..1 + d.below(2) {
            let mut points = vec![(0, d.pick(&[1.0, 1.0, 0.5]))];
            let (mut at, more) = (0, d.below(3));
            for k in 0..=more {
                at += 500 * (1 + d.below(5));
                // Nor does it on a cell, which is out of play for that tick.
                let low = if k < more && on_cells { 0.5 } else { 0.0 };
                let level = d.pick(&[low, 0.5, 1.0, 1.0]);
                // A hand that touches 0 comes up a tick later than a line does: at a moment of its own.
                let alone = if k < more && level == 0.0 { 50 * id } else { 0 };
                points.push((at + alone, level));
            }
            if from + at < length {
                clips.push((from, points));
            }
            from += at + 500 * (1 + d.below(4));
        }
        // Where a round ends one look relieves another: one starts at 0, one ends at the end or runs on past it.
        let alone = clips.len() == 1 || clips.first().is_some_and(|c| c.0 > 0);
        if turns && d.one(2) {
            let first = clips.first().map_or(0, |c| c.0);
            clips.iter_mut().for_each(|c| c.0 -= first);
        } else if let Some(c) = clips.last_mut().filter(|_| turns && alone) {
            c.0 = length - c.1.last().unwrap().0 + d.pick(&[0, 0, 500]);
        }
        lines.push(clips);
    }
    let mut next = 0;
    let tracks: Vec<Json> = (lines.iter().zip(1..))
        .map(|(clips, id)| {
            let clips: Vec<Json> = (clips.iter())
                .map(|(start, points)| {
                    next += 1;
                    json!({"id": next, "start": start, "points": points})
                })
                .collect();
            json!({"playback": id, "clips": clips})
        })
        .collect();
    let tl = json!({"id": TL, "kind": "Timeline", "cues": [], "page": 20, "slot": 1,
        "timeline": {"length": length, "tracks": tracks, "at_end": if turns { "Loop" } else { "Hold" }, "next_id": 50}});
    let make = |with: Option<&Json>| {
        let patch = vec![
            json!({"id": 1, "profile": "mover", "universe": 1, "address": 1}),
            json!({"id": 2, "profile": "duo", "universe": 1, "address": 5}),
            json!({"id": 3, "profile": "bar", "universe": 1, "address": 8}),
        ];
        patched(patch, all.iter().chain(with).cloned().collect())
    };
    let level = |clips: &[Line], ms: u32| {
        let clip = clips
            .iter()
            .find(|c| c.0 <= ms && ms < c.0 + c.1.last().unwrap().0);
        clip.map_or(0.0, |(start, points)| {
            let at = ms - start;
            let w = points
                .windows(2)
                .find(|w| w[0].0 <= at && at < w[1].0)
                .unwrap();
            w[0].1 + (w[1].1 - w[0].1) * (at - w[0].0) as f32 / (w[1].0 - w[0].0) as f32
        })
    };
    // Every output but the colours that only follow the cell's own intensity.
    let out = |e: &Engine| [1, 5, 6, 7, 8, 12, 16].map(|a| e.frame(1).unwrap().channel(a).unwrap());
    let (mut hand, mut clips) = (make(None), make(Some(&tl)));
    hand.tick(100.0);
    clips.tick(100.0);
    let mute = |e: &mut Engine| {
        if let Some(id) = muted.filter(|id| *id as usize <= lines.len()) {
            e.timeline_mute(TL, id, true).unwrap();
        }
    };
    mute(&mut clips);
    clips.timeline_play(TL, 100.0).unwrap();
    // After its last clip began.
    let taken_at = taken.map(|id| {
        let from = lines[id as usize - 1].last().map_or(0, |c| c.0) / 25 + 4 + d.below(40);
        (id, from, d.pick(&[0.0, 0.5, 1.0]))
    });
    let (mut by_hand, mut seen) = (Vec::new(), Vec::new());
    for k in 0..rounds * length / 25 {
        let now = 100.0 + f64::from(k) * TICK;
        for (line, id) in lines.iter().zip(1..).filter(|(_, id)| muted != Some(*id)) {
            let at = match taken_at {
                Some((of, from, to)) if of == id && k >= from => {
                    if k == from {
                        clips.set_fader(id, to, now).unwrap();
                    }
                    to
                }
                _ => level(line, k * 25 % length),
            };
            hand.set_fader(id, at, now).unwrap();
        }
        hand.tick(now);
        clips.tick(now);
        by_hand.push(out(&hand));
        seen.push(out(&clips));
    }
    for (k, got) in seen.iter().enumerate() {
        // A hand comes a tick later (up to 26 of 255 on the steepest line), and at 0 it lets go for a tick where a line that rises again does not.
        let near = &by_hand[k.saturating_sub(2)..(k + 3).min(by_hand.len())];
        for (at, got) in got.iter().enumerate() {
            let low = near.iter().map(|o| o[at]).min().unwrap().saturating_sub(27);
            let high = near.iter().map(|o| o[at]).max().unwrap().saturating_add(27);
            if !(low..=high).contains(got) {
                return Some(format!(
                    "at {}: by hand {:?}, clips {:?}",
                    k * 25,
                    by_hand[k],
                    seen[k]
                ));
            }
        }
    }
    // TML-09: a chase starts at its beginning, and a hand has lost what it took.
    if chases || taken.is_some() {
        return None;
    }
    let k = d.below(length / 25);
    let mut jump = make(Some(&tl));
    mute(&mut jump);
    jump.tick(100.0);
    jump.timeline_play(TL, 100.0).unwrap();
    jump.timeline_seek(TL, f64::from(k) * TICK, 100.0).unwrap();
    jump.tick(100.0);
    let (a, b) = (seen[k as usize], out(&jump));
    let same = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    (!same).then(|| format!("to {}: played {a:?}, jumped {b:?}", k * 25))
}

/// ENG-33: what a timeline drives gives the light of the same faders by hand, on lamps and on cells; `HAND_SHOWS` sets how many.
#[test]
fn eng_33_random_clips_give_the_light_of_faders_by_hand() {
    let shows = std::env::var("HAND_SHOWS").map_or(100, |n| n.parse().unwrap());
    let bad: Vec<_> = (1..=shows)
        .filter_map(|s| by_hand_differs(s).map(|why| (s, why)))
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {shows} shows differ: {:#?}",
        bad.len(),
        &bad[..bad.len().min(8)]
    );
}

/// ENG-29, *Changing over*: two clips that meet, without a release time: the look below does not flash through.
#[test]
fn eng_33_two_clips_that_meet_keep_the_look_below_hidden() {
    for mode in [0, 1, 2] {
        let look = |id: u32, priority: &str, level: f32, fade: f64| {
            json!({"id": id, "priority": priority, "release_time": 0.0, "fader_mode": mode,
                "cues": [{"fade_in": fade, "values": {"1": {"Dimmer": level}}}]})
        };
        // Whichever track comes first.
        for (a, b) in [(2, 3), (3, 2)] {
            let tl = json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
                {"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [20_000, 1.0]]}]},
                {"playback": a, "clips": [{"id": 2, "start": 1_000, "points": [[0, 1.0], [4_000, 1.0]]}]},
                {"playback": b, "clips": [{"id": 3, "start": 5_000, "points": [[0, 1.0], [9_000, 1.0]]}]}]}});
            let all = vec![
                look(1, "Normal", 1.0, 0.0),
                look(2, "High", 0.0, 0.0),
                look(3, "High", 0.0, 0.0),
                tl,
            ];
            let make = || {
                let mut all = all.clone();
                all[b as usize - 1]["cues"][0]["fade_in"] =
                    json!(if mode == 2 { 0.0 } else { 4.0 });
                engine_of(FIXTURES, all)
            };
            for t in [4.5, 5.0, 5.5, 7.0, 9.5] {
                let (played, jumped) = (
                    played(&mut make(), t, 0.0),
                    jumped(&mut make(), 0.0, t, 0.0),
                );
                assert_eq!(
                    (played[0][0], jumped[0][0]),
                    (0, 0),
                    "mode {mode}, {a} then {b}, at {t}"
                );
            }
        }
    }
}

/// The same over many more shows, a minute or two on all cores: by hand, with
/// `--release -- --ignored`. `FROM` and `TO` choose other seeds.
#[test]
#[ignore]
fn tml_09_over_many_shows() {
    let seed = |name: &str, or: u64| {
        let set = std::env::var(name).ok();
        set.map_or(or, |v| v.parse().unwrap())
    };
    let small = (seed("FROM", 1)..=seed("TO", 9_000)).map(|s| (s, 1 + (s % 6) as u32, 20_000, 12));
    let busy = (1000..=1030).map(|s| (s, 12, 60_000, 250));
    let long = (2000..=2008).map(|s| (s, 10, 600_000, 2_500));
    let shows: Vec<_> = small.chain(busy).chain(long).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&(seed, playbacks, length, items)) = shows.get(k) else {
                    break;
                };
                same_after_jump(seed, playbacks, length, items);
            });
        }
    });
}

/// How many plain shows differ, and which: by hand as above.
#[test]
#[ignore]
fn tml_09_over_many_plain_shows() {
    over_many(0);
}

/// How many shows with cells differ, and which: by hand as above; `FROM` and `TO` count from `CELLS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_with_cells() {
    over_many(CELLS);
}

/// The same with pixel-map effects, counted from `MAPS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_with_map_effects() {
    over_many(MAPS);
}

/// The same with playback groups, counted from `GROUPS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_with_groups() {
    over_many(GROUPS);
}

/// The same with clips on lists, counted from `CLIP_LISTS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_with_clips_on_lists() {
    over_many(CLIP_LISTS);
}

/// The same with effects, counted from `EFFECTS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_with_effects() {
    over_many(EFFECTS);
}

/// The same where clips meet and a chase plays along, counted from `MEETS`.
#[test]
#[ignore]
fn tml_09_over_many_shows_where_clips_meet() {
    over_many(MEETS);
}

fn over_many(first: u64) {
    let seed = |name: &str, or: u64| {
        let set = std::env::var(name).ok();
        set.map_or(or, |v| v.parse().unwrap())
    };
    let (from, to) = (seed("FROM", 1), seed("TO", 3_000));
    let next = std::sync::atomic::AtomicU64::new(from);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::panic::set_hook(Box::new(|_| {}));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k > to {
                    break;
                }
                let one = || same_after_jump(first + k, 1 + (k % 6) as u32, 20_000, 12);
                if let Err(e) = std::panic::catch_unwind(one) {
                    let what = e.downcast_ref::<String>().cloned().unwrap_or_default();
                    wrong.lock().unwrap().push((1 + k % 6, k, what));
                }
            });
        }
    });
    let _ = std::panic::take_hook();
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    for (playbacks, seed, what) in wrong.iter().take(12) {
        println!("{seed} ({playbacks} playbacks): {what}");
    }
    assert!(
        wrong.is_empty(),
        "{} of {} shows differ",
        wrong.len(),
        to + 1 - from
    );
}

#[test]
fn tml_09_playing_does_not_depend_on_the_tick_grid() {
    for seed in (1..=40)
        .chain(CELLS + 1..=CELLS + 40)
        .chain(MAPS + 1..=MAPS + 20)
    {
        let t = 13.371;
        let grid = played(&mut show(seed, 4, 20_000, 14), t, 3.0);
        let e = &mut show(seed, 4, 20_000, 14);
        e.tick(100.0);
        e.timeline_play(TL, 100.025).unwrap();
        let mut at = 0.0;
        while at < t {
            e.tick(100.025 + at);
            at += 0.0413;
        }
        close(
            &grid,
            &frames(e, 100.025 + t, 3.0),
            &format!("show {seed}, other ticks"),
        );
    }
}

#[test]
fn tml_09_a_list_that_loops_by_its_links_stands_where_it_would_after_hours() {
    let link = json!({"type": "After", "offset": 0.4});
    let pb = |id: u32, f: u32| {
        json!({"id": id, "cues": [
            {"number": 1, "fade_in": 0.6, "link": link, "values": {f.to_string(): {"Dimmer": 1.0, "Pan": 0.2}}},
            {"number": 2, "fade_in": 0.6, "link": link, "values": {f.to_string(): {"Dimmer": 0.5, "Pan": 0.9}}},
            {"number": 3, "fade_in": 1.0, "link": link, "values": {f.to_string(): {"Dimmer": 0.1}}}],
            "list": {"tracking": true, "fader": "KillWithOff", "fire_first_cue": true, "loop": "Loop"}})
    };
    let make = || {
        engine_of(
            FIXTURES,
            vec![
                pb(1, 1),
                pb(2, 2),
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 21_600_000, "next_id": 9,
                "tracks": [{"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}]},
                           {"playback": 2, "cues": [{"id": 2, "time": 100, "cue": 2}]}]}}),
            ],
        )
    };
    // A round is 3.4 s: 5 000 rounds on it stands as at 34.9 s, well within the first hours.
    let soon = jumped(&mut make(), 0.0, 34.9, 4.0);
    close(&played(&mut make(), 34.9, 4.0), &soon, "soon");
    let started = std::time::Instant::now();
    let late = jumped(&mut make(), 0.0, 34.9 + 5_000.0 * 3.4, 4.0);
    close(&soon, &late, "hours later");
    assert!(started.elapsed().as_secs_f64() < 5.0, "not round by round");
}

#[test]
fn tml_09_a_muted_track_stays_as_it_is_and_a_hand_is_taken_back() {
    let look = |id: u32| json!({"id": id, "values": {id.to_string(): {"Dimmer": 1.0}}});
    let clip = json!([{"id": 1, "start": 5_000, "points": [[0, 1.0], [10_000, 1.0]]}]);
    let mut e = engine_of(
        FIXTURES,
        vec![
            look(1),
            look(2),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9,
            "tracks": [{"playback": 1, "clips": clip}, {"playback": 2, "clips": clip}]}}),
        ],
    );
    e.tick(0.0);
    e.timeline_play(TL, 0.025).unwrap();
    e.timeline_mute(TL, 2, true).unwrap();
    e.tick(0.025);
    e.timeline_seek(TL, 6.0, 0.05).unwrap();
    e.tick(0.05);
    assert_eq!((frame(&e)[0], frame(&e)[4]), (255, 0));
    e.set_fader(1, 0.2, 0.075).unwrap();
    e.tick(0.075);
    assert_eq!(frame(&e)[0], 51);
    e.timeline_seek(TL, 7.0, 0.1).unwrap();
    e.tick(0.1);
    assert_eq!((frame(&e)[0], frame(&e)[4]), (255, 0));
}

#[test]
fn tml_09_a_chase_starts_at_its_first_step_and_nothing_flashes_by() {
    let step = |f: u32| json!({"values": {f.to_string(): {"Dimmer": 1.0}}});
    let mut e = engine_of(
        FIXTURES,
        vec![
            json!({"id": 1, "kind": "Chase", "cues": [step(1), step(2), step(3)]}),
            json!({"id": 2, "values": {"6": {"Dimmer": 1.0}}}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9,
            "tracks": [{"playback": 1, "clips": [{"id": 1, "start": 1_000, "points": [[0, 1.0], [50_000, 1.0]]}]},
                       {"playback": 2, "clips": [{"id": 2, "start": 2_000, "points": [[0, 1.0], [500, 1.0]]}]}]}}),
        ],
    );
    e.tick(0.0);
    e.timeline_play(TL, 0.025).unwrap();
    e.timeline_seek(TL, 30.2, 0.025).unwrap();
    e.tick(0.025);
    assert_eq!((frame(&e)[0], frame(&e)[4], frame(&e)[20]), (255, 0, 0));
}

// ---- TML-14: editing while it runs -----------------------------------------------------------

/// Looks 1 and 2 from 2 s to 12 s, list 3 at cue 1 from 0 s; on until 5 s.
fn running() -> (Engine, f64) {
    let look = |id: u32| json!({"id": id, "cues": [{"fade_in": 1.0, "values": {id.to_string(): {"Dimmer": 1.0}}}]});
    let clip = |id: u32| json!([{"id": id, "start": 2_000, "points": [[0, 1.0], [10_000, 1.0]]}]);
    let cue = |f: u32| json!({"values": {f.to_string(): {"Dimmer": 1.0}}});
    let mut e = engine_of(
        FIXTURES,
        vec![
            look(1),
            look(2),
            json!({"id": 3, "cues": [cue(3), cue(4)],
                   "list": {"tracking": false, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal"}}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9,
            "tracks": [{"playback": 1, "clips": clip(1)}, {"playback": 2, "clips": clip(2)},
                       {"playback": 3, "cues": [{"id": 3, "time": 0, "cue": 1}]}]}}),
        ],
    );
    let mut now = 10.0;
    e.tick(now);
    e.timeline_play(TL, now).unwrap();
    for _ in 0..200 {
        now += TICK;
        e.tick(now);
    }
    (e, now)
}

/// The Dimmers of fixtures 1..=4 after one more tick.
fn after(e: &mut Engine, now: &mut f64) -> [u8; 4] {
    *now += TICK;
    e.tick(*now);
    let f = frame(e);
    [f[0], f[4], f[8], f[12]]
}

#[test]
fn tml_14_an_edit_counts_from_the_next_tick_and_undo_too() {
    let (mut e, mut now) = running();
    let mut h = History::default();
    assert_eq!(after(&mut e, &mut now), [255, 255, 255, 0]);
    h.edit(&mut e, "Move", None, |e| e.timeline_move(TL, &[1], 20.0))
        .unwrap();
    assert_eq!(
        after(&mut e, &mut now),
        [0, 255, 255, 0],
        "its clip is later now"
    );
    h.edit(&mut e, "Remove", None, |e| e.timeline_track(TL, 2, false))
        .unwrap();
    assert_eq!(after(&mut e, &mut now), [0, 0, 255, 0]);
    h.undo(&mut e).unwrap();
    h.undo(&mut e).unwrap();
    assert_eq!(
        after(&mut e, &mut now),
        [255, 255, 255, 0],
        "without fading in again"
    );
}

#[test]
fn tml_14_the_tracks_an_edit_leaves_alone_carry_on() {
    let (mut e, mut now) = running();
    // A hand on look 2, and list 3 gone on to its second cue.
    e.set_fader(2, 0.2, now).unwrap();
    e.cuelist(Some(3), ListAction::Go, now).unwrap();
    assert_eq!(after(&mut e, &mut now), [255, 51, 0, 255]);
    e.timeline_move(TL, &[1], 20.0).unwrap();
    assert_eq!(after(&mut e, &mut now), [0, 51, 0, 255]);
    // The track that is edited does go to what the timeline says.
    let change = Put {
        playback: 3,
        id: Some(3),
        start: 1.0,
        points: None,
        cue: Some(Some(CueNumber::new(1.0).unwrap())),
    };
    e.timeline_put(TL, &[change]).unwrap();
    assert_eq!(after(&mut e, &mut now), [0, 51, 255, 0]);
}

#[test]
fn tml_14_what_carries_on_keeps_its_fade() {
    let (mut e, mut now) = running();
    let slow = PlaybackChange {
        fade_in: Some(8.0),
        ..PlaybackChange::default()
    };
    e.change_playback(2, &slow).unwrap();
    e.timeline_seek(TL, 5.0, now).unwrap();
    let [_, before, ..] = after(&mut e, &mut now);
    assert!((94..=98).contains(&before), "{before}");
    e.timeline_move(TL, &[1], 20.0).unwrap();
    let [_, next, ..] = after(&mut e, &mut now);
    assert!(next.abs_diff(before) <= 1, "{before} then {next}");
}

#[test]
fn tml_14_deleting_the_running_timeline_releases_it_first() {
    let (mut e, mut now) = running();
    let mut h = History::default();
    for id in [1, 2, 3] {
        let cut = PlaybackChange {
            release_time: Some(Some(0.0)),
            ..PlaybackChange::default()
        };
        e.change_playback(id, &cut).unwrap();
    }
    h.edit(&mut e, "Delete", None, |e| e.delete_playback(TL))
        .unwrap();
    after(&mut e, &mut now);
    assert_eq!(after(&mut e, &mut now), [0, 0, 0, 0]);
    assert_eq!(e.running_timeline(), None);
    h.undo(&mut e).unwrap();
    assert_eq!(
        after(&mut e, &mut now),
        [0, 0, 0, 0],
        "back, and not playing"
    );
}

#[test]
fn tml_14_undoing_its_creation_releases_it_too() {
    let mut e = engine_of(
        FIXTURES,
        vec![json!({"id": 1, "release_time": 0.0, "values": {"1": {"Dimmer": 1.0}}})],
    );
    let mut h = History::default();
    let mut id = 0;
    h.edit(&mut e, "New timeline", None, |e| {
        id = e.timeline_create(None, None)?;
        let clip = Put {
            playback: 1,
            id: None,
            start: 0.0,
            points: Some(vec![(0.0, 1.0), (9.0, 1.0)]),
            cue: None,
        };
        e.timeline_put(id, &[clip])
    })
    .unwrap();
    let mut now = 0.0;
    e.timeline_play(id, now).unwrap();
    assert_eq!(after(&mut e, &mut now)[0], 255);
    h.undo(&mut e).unwrap();
    after(&mut e, &mut now);
    assert_eq!(after(&mut e, &mut now)[0], 0);
    assert_eq!(e.running_timeline(), None);
}

#[test]
fn tml_14_deleting_a_look_that_plays() {
    let (mut e, mut now) = running();
    e.delete_playback(1).unwrap();
    assert_eq!(after(&mut e, &mut now), [0, 255, 255, 0]);
}

#[test]
fn tml_14_made_shorter_than_where_it_is_it_ends() {
    let (mut e, mut now) = running();
    e.timeline_set(
        TL,
        &TimelineChange {
            length: Some(4.0),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    assert_eq!(after(&mut e, &mut now), [255, 255, 255, 0]);
    let live = e.timeline_live(TL).unwrap();
    assert!(!live.running);
    assert_eq!(live.position, 4.0);
}

/// A clip that starts on a Mode 2 look which is up by hand fires it again: what is merged in
/// after that goes back to where it was before the clip, not before the hand.
#[test]
fn pbk_17_a_merge_after_a_clip_refires_a_mode2_look_goes_back_to_before_the_clip() {
    let look = |id: u32, values: Json| json!({"id": id, "page": 1, "slot": id, "cues": [{"values": {"1": values}}]});
    let mut one = look(1, json!({"Dimmer": 1.0}));
    one["fader_mode"] = json!(2);
    let timeline = json!({"id": TL, "kind": "Timeline", "page": 20, "slot": 1, "cues": [],
        "timeline": {"length": 20_000, "next_id": 2, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 1_000, "points": [[0, 1.0], [2_000, 0.0]]}]}]}});
    let mut e = engine_of(1, vec![one, look(2, json!({"Pan": 0.6})), timeline]);
    let mut now = 0.0;
    let mut run = |e: &mut Engine, seconds: f64| {
        for _ in 0..(seconds / TICK).round() as u32 {
            now += TICK;
            e.tick(now);
        }
        now
    };
    let pan = |e: &Engine| e.frame(1).unwrap().channel(2).unwrap();
    let t = run(&mut e, 0.1);
    e.set_fader(1, 1.0, t).unwrap();
    let t = run(&mut e, 0.1);
    e.set_fader(2, 1.0, t).unwrap();
    let t = run(&mut e, 0.1);
    e.set_fader(2, 0.0, t).unwrap();
    let t = run(&mut e, 0.1);
    assert_eq!(pan(&e), 153, "left there by look 2");
    e.timeline_play(TL, t).unwrap();
    run(&mut e, 1.5);
    e.set_programmer_value(1, "Pan", 1.0).unwrap();
    run(&mut e, 0.1);
    e.record_playback(&cmdmx_core::playback::PlaybackRecord {
        mode: Some(cmdmx_core::palette::RecordMode::Merge),
        ..cmdmx_core::playback::PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear();
    run(&mut e, 0.1);
    assert!(pan(&e) > 153, "on its way with the clip");
    run(&mut e, 2.0);
    assert_eq!(pan(&e), 153);
}

// ---- TML-34: what it costs -------------------------------------------------------------------

/// 64 tracks, 5000 clips and events and 500 markers on 100 movers: TML-02's limits.
fn limits() -> Engine {
    big(64, 5_000, 600_000, 0, false)
}

/// Movers, or with `cells` bars whose looks set both cells.
fn big(playbacks: u32, items: u32, length: u32, mode: u8, cells: bool) -> Engine {
    let d = &mut Dice(0xC0FFEE, Kind::Fixtures);
    let fixtures = 100;
    let mut all = Vec::new();
    let mut tracks = Vec::new();
    for id in 1..=playbacks {
        let mut value = || {
            let mut out = serde_json::Map::new();
            for f in 0..20u32 {
                let fixture = (id * 7 + f) % fixtures + 1;
                out.insert(fixture.to_string(), json!({"Dimmer": d.level(), "Pan": d.level(), "Tilt": d.level(), "Zoom": d.level()}));
                for c in (1..=2).filter(|_| cells) {
                    out.insert(format!("{fixture}.{c}"), json!({"White": d.level(), "Colour": {"r": d.level(), "g": d.level(), "b": d.level()}}));
                }
            }
            json!({"fade_in": 1.0, "fade_out": 2.0, "values": out})
        };
        let list = id % 2 == 0;
        let mut pb = json!({"id": id, "page": 1 + id / 40, "slot": 1 + id % 40, "fader_mode": mode, "cues": [value()]});
        if list {
            pb["cues"] = json!((0..8).map(|_| value()).collect::<Vec<_>>());
            pb["list"] = json!({"tracking": true, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal"});
        }
        all.push(pb);
        let n = items / playbacks + u32::from(id <= items % playbacks);
        let item = |i: u32| {
            let at = i * (length / n) + (id * 131) % 5_000;
            match list {
                true => json!({"id": id * 1_000 + i, "time": at, "cue": 1 + i % 8}),
                false => {
                    json!({"id": id * 1_000 + i, "start": at, "points": [[0, 1.0], [2_000, 0.5], [6_000, 1.0]]})
                }
            }
        };
        let items: Vec<Json> = (0..n).map(item).collect();
        tracks.push(json!({"playback": id, if list { "cues" } else { "clips" }: items}));
    }
    let markers: Vec<Json> = (0..500)
        .map(|i| json!({"time": i * 1000, "name": "m"}))
        .collect();
    all.push(
        json!({"id": TL, "kind": "Timeline", "cues": [], "page": 20, "slot": 1,
        "timeline": {"length": length, "tracks": tracks, "markers": markers, "next_id": 100_000}}),
    );
    if cells {
        let patch = (0..fixtures).map(|i| {
            json!({"id": i + 1, "profile": "bar", "universe": i / 40 + 1, "address": i % 40 * WIDE + 1})
        });
        return patched(patch.collect(), all);
    }
    engine_of(fixtures, all)
}

fn jumps() -> u32 {
    std::env::var("JUMPS").map_or(400, |j| j.parse().unwrap())
}

/// `cargo test --release --test timeline_jump -- --ignored --nocapture tml_34`
#[test]
#[ignore = "a measurement: release build only"]
fn tml_34_a_tick_costs_at_most_2_ms_more_and_a_jump_at_most_10_ms() {
    let time = |f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        t.elapsed().as_secs_f64() * 1000.0
    };
    let sorted = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v
    };
    let show = |name: &str, v: &[f64]| {
        println!(
            "{name}: median {:.2} ms, worst {:.2} ms",
            v[v.len() / 2],
            v[v.len() - 1]
        );
    };
    // The same playbacks up by hand: what the tick costs without a timeline.
    let mut e = limits();
    let mut now = 0.0;
    e.tick(now);
    for id in 1..=64 {
        e.set_fader(id, 1.0, now).unwrap();
    }
    let mut base = Vec::new();
    for _ in 0..400 {
        now += TICK;
        base.push(time(&mut || e.tick(now)));
    }
    let base = sorted(base);
    show("tick, everything up by hand", &base);

    let mut e = limits();
    let mut now = 0.0;
    e.tick(now);
    e.timeline_play(TL, now).unwrap();
    let mut play = Vec::new();
    for _ in 0..4_000 {
        now += TICK;
        play.push(time(&mut || e.tick(now)));
    }
    let play = sorted(play);
    show("tick, playing", &play);

    let at = |v: &[f64], share: f64| v[((v.len() - 1) as f64 * share) as usize];
    println!(
        "  playing costs {:.2} ms at 99 %",
        at(&play, 0.99) - at(&base, 0.5)
    );
    // A tick with a jump and, right after it, one without: what the jump adds, at the median and
    // at 99 %, so that a busy machine weighs on both.
    let jump_costs = |name: &str, mut e: Engine, mut now: f64, length: u32| {
        let d = &mut Dice(77, Kind::Fixtures);
        let (mut jump, mut plain) = (Vec::new(), Vec::new());
        for _ in 0..jumps() {
            now += TICK;
            e.timeline_seek(TL, f64::from(d.below(length)) / 1000.0, now)
                .unwrap();
            jump.push(time(&mut || e.tick(now)));
            now += TICK;
            plain.push(time(&mut || e.tick(now)));
        }
        let (jump, plain) = (sorted(jump), sorted(plain));
        show(&format!("tick with a jump, {name}"), &jump);
        let more = |share| at(&jump, share) - at(&plain, 0.5);
        println!(
            "  the jump costs {:.1} ms at the median, {:.1} ms at 99 %",
            more(0.5),
            more(0.99)
        );
        more(0.99)
    };
    let of = |name, playbacks, items, length, mode, cells| {
        let mut e = big(playbacks, items, length, mode, cells);
        e.timeline_play(TL, 0.0).unwrap();
        jump_costs(name, e, 0.0, length)
    };
    // Only to see: the song TML-34 names for the app, 5 minutes with 20 tracks and 500 clips and
    // events. Near its end a jump takes more than 10 ms (FIX-130).
    of("a song", 20, 500, 300_000, 0, false);
    of("a song, all in Mode 1", 20, 500, 300_000, 1, false);
    of("a song on cells", 20, 500, 300_000, 0, true);
    let mut song = big(20, 500, 300_000, 0, false);
    for id in 1..=20 {
        let d = &mut Dice(u64::from(id), Kind::Effects);
        let mut p = song.playback(id).unwrap().clone();
        for c in &mut p.cues {
            c.effects = serde_json::from_value(json!([still_effect(d), still_effect(d)])).unwrap();
        }
        song.add_playback(p);
    }
    song.timeline_play(TL, 0.0).unwrap();
    jump_costs("a song with effects in every cue", song, 0.0, 300_000);
    of("the limits on cells", 64, 5_000, 600_000, 0, true);
    let costs = [
        jump_costs("the limits", e, now, 600_000),
        of("the limits, all in Mode 1", 64, 5_000, 600_000, 1, false),
    ];

    assert!(at(&play, 0.99) - at(&base, 0.5) <= 2.0);
    assert!(costs.iter().all(|c| *c <= 10.0), "{costs:?}");
}

// ---- TML-09: what the ticks between two events do (reduced from a wide sweep) -----------------

/// A reduced show of `playbacks` (JSON), a timeline of 20 s, jumped to `t` against played to `t`.
fn reduced(playbacks: &str, t: f64) {
    let all: Vec<Json> = serde_json::from_str(playbacks).unwrap();
    let after = (20.0 - t).min(3.0);
    let expected = played(&mut engine_of(FIXTURES, all.clone()), t, after);
    let got = jumped(&mut engine_of(FIXTURES, all), 0.0, t, after);
    close(&expected, &got, &format!("to {t}"));
}

/// Bars 1 to 6 with looks (id, start, end in ms, values), jumped to `t` from the start and from
/// `before`, against played to `t`; gives what playing leaves in channels 5..=8, cell 1 of bar 1.
fn on_cells(looks: &[(u32, u32, u32, Json)], before: f64, t: f64) -> [u8; 4] {
    let mut all: Vec<Json> = Vec::new();
    let mut tracks: Vec<Json> = Vec::new();
    for (id, start, end, values) in looks {
        if !all.iter().any(|p| p["id"] == *id) {
            all.push(json!({"id": id, "release_time": 0.0, "values": values}));
            tracks.push(json!({"playback": id, "clips": []}));
        }
        let track = tracks.iter_mut().find(|t| t["playback"] == *id).unwrap();
        track["clips"].as_array_mut().unwrap().push(
            json!({"id": start + 1, "start": start, "points": [[0, 1.0], [end - start, 1.0]]}),
        );
    }
    all.push(json!({"id": TL, "kind": "Timeline", "cues": [],
        "timeline": {"length": 20_000, "tracks": tracks, "next_id": 20_001}}));
    let expected = played(&mut bars(all.clone()), t, 1.0);
    for from in [0.0, before] {
        let got = jumped(&mut bars(all.clone()), from, t, 1.0);
        close(&expected, &got, &format!("from {from} to {t}"));
    }
    expected[0][4..8].try_into().unwrap()
}

/// FIX-131: a cell keeps the values of a look that is over, and shows them when it is in play again.
#[test]
fn tml_09_a_cell_keeps_what_a_look_that_is_over_left_it() {
    let red =
        json!({"1.1": {"Dimmer": 1.0, "Colour": {"r": 1.0, "g": 0.0, "b": 0.0}, "White": 0.2}});
    let looks = [
        (1, 0, 2_000, red),
        (
            2,
            5_000,
            15_000,
            json!({"1": {"Dimmer": 1.0}, "1.1": {"Dimmer": 1.0}}),
        ),
    ];
    assert_eq!(on_cells(&looks, 12.0, 8.0), [255, 0, 0, 51]);
}

/// FIX-131: what a cell keeps is what it got while a look spoke for it, also from a look on its
/// whole bar, and nothing of what the bar got after that.
#[test]
fn tml_09_a_cell_keeps_what_its_bar_got_while_it_was_in_play() {
    let looks = [
        (
            1,
            0,
            4_000,
            json!({"1": {"Dimmer": 1.0}, "1.1": {"Dimmer": 1.0}}),
        ),
        (2, 1_000, 2_000, json!({"1": {"White": 0.2}})),
        (3, 5_000, 6_000, json!({"1": {"White": 1.0}})),
        (1, 8_000, 15_000, json!({})),
    ];
    assert_eq!(on_cells(&looks, 12.0, 9.0)[3], 51);
    assert_eq!(on_cells(&looks, 12.0, 3.0)[3], 51);
}

/// FIX-131: a jump back takes away what a cell got later: it follows its bar again.
#[test]
fn tml_09_a_jump_back_leaves_a_cell_nothing_of_later() {
    let looks = [
        (1, 0, 1_000, json!({"1": {"White": 0.2}})),
        (
            2,
            2_000,
            6_000,
            json!({"1": {"Dimmer": 1.0}, "1.1": {"Dimmer": 1.0}}),
        ),
        (3, 8_000, 9_000, json!({"1.1": {"White": 1.0}})),
    ];
    assert_eq!(on_cells(&looks, 12.0, 3.0)[3], 51);
}

/// FIX-132: a look whose group mate is fired by the timeline is killed in the middle of its fade:
/// what it leaves is what it had at that moment, and its release starts there.
#[test]
fn tml_09_a_look_killed_by_its_group_leaves_what_it_had_then() {
    // Mask P: the pan of the look that is killed is released over 2 s, its zoom stays.
    let all = vec![
        json!({"id": 1, "group": 1, "release_time": 2.0, "release_mask": ["P"],
            "cues": [{"fade_in": 8.0, "values": {"1": {"Dimmer": 1.0, "Pan": 1.0, "Zoom": 1.0}}}]}),
        json!({"id": 2, "group": 1, "release_time": 0.0, "values": {"2": {"Dimmer": 1.0}}}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [19_000, 1.0]]}]},
            {"playback": 2, "clips": [{"id": 2, "start": 4_000, "points": [[0, 1.0], [2_000, 1.0]]}]}]}}),
    ];
    for t in [4.0, 5.0, 9.0] {
        let expected = played(&mut engine_of(FIXTURES, all.clone()), t, 3.0);
        assert!(expected[1][3].abs_diff(128) <= 1, "{}", expected[1][3]);
        for from in [0.0, 12.0] {
            let got = jumped(&mut engine_of(FIXTURES, all.clone()), from, t, 3.0);
            close(&expected, &got, &format!("from {from} to {t}"));
        }
    }
}

/// FIX-132: a list that its group killed stays off: the link that was on its way went with it.
#[test]
fn tml_09_a_list_killed_by_its_group_does_not_come_back_by_its_link() {
    let all = vec![
        json!({"id": 1, "group": 1, "release_time": 0.0,
            "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true},
            "cues": [{"number": 1, "values": {"1": {"Dimmer": 1.0}}},
                {"number": 2, "link": {"type": "After", "offset": 4.0}, "values": {"1": {"Dimmer": 0.5}}}]}),
        json!({"id": 2, "group": 1, "release_time": 0.0, "values": {"2": {"Dimmer": 1.0}}}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
            {"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}]},
            {"playback": 2, "clips": [{"id": 2, "start": 2_000, "points": [[0, 1.0], [15_000, 1.0]]}]}]}}),
    ];
    let expected = played(&mut engine_of(FIXTURES, all.clone()), 8.0, 1.0);
    assert_eq!((expected[0][0], expected[0][4]), (0, 255));
    let got = jumped(&mut engine_of(FIXTURES, all), 0.0, 8.0, 1.0);
    close(&expected, &got, "to 8");
}

/// FIX-133: a look that has become a list keeps its clips (TML-02): one fires the list at its
/// first cue, and from there its links run on, also in a jump.
#[test]
fn tml_09_the_links_of_a_list_that_a_clip_fires_run_on() {
    let link = json!({"type": "After", "offset": 0.5});
    let all = vec![
        json!({"id": 1, "release_time": 0.0,
            "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true},
            "cues": [
                {"number": 1, "fade_in": 1.0, "values": {"1": {"Dimmer": 1.0, "Pan": 0.2}}},
                {"number": 2, "fade_in": 1.0, "link": link, "values": {"1": {"Pan": 0.8}}},
                {"number": 3, "fade_in": 2.0, "link": link, "values": {"1": {"Pan": 0.4}}}]}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 1_010, "points": [[0, 0.5], [10_000, 0.5]]}]}]}}),
    ];
    for t in [3.0, 4.7, 9.0] {
        let expected = played(&mut engine_of(FIXTURES, all.clone()), t, 3.0);
        // The links leave the level to the clip.
        assert!(expected[80][0].abs_diff(128) <= 1, "{}", expected[80][0]);
        for from in [0.0, 12.0] {
            let got = jumped(&mut engine_of(FIXTURES, all.clone()), from, t, 3.0);
            close(&expected, &got, &format!("from {from} to {t}"));
        }
    }
}

/// FIX-155: a jump kills a look of the group that a hand raised, but leaves its values: the event
/// that kills it lies before the moment it was raised.
#[test]
fn tml_09_a_jump_leaves_the_values_of_a_group_mate_raised_by_hand() {
    let clip = |id: u32, start: u32, long: u32| json!({"playback": id, "clips": [{"id": id, "start": start, "points": [[0, 1.0], [long, 1.0]]}]});
    // The second time a look with a clip after the position can touch that pan too.
    for tracks in [
        json!([clip(1, 2_000, 50_000)]),
        json!([clip(1, 2_000, 50_000), clip(2, 55_000, 1_000)]),
    ] {
        let mut e = engine_of(
            FIXTURES,
            vec![
                json!({"id": 1, "group": 1, "values": {"2": {"Dimmer": 1.0}}}),
                json!({"id": 2, "values": {"1": {"Pan": 0.5}}}),
                json!({"id": 5, "group": 1, "release_mask": [], "cues": [{"fade_in": 1.0, "values": {"1": {"Pan": 1.0}}}]}),
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": tracks}}),
            ],
        );
        played(&mut e, 1.0, 0.0);
        e.timeline_seek(TL, 0.5, 101.025).unwrap();
        e.set_fader(5, 1.0, 101.05).unwrap();
        let at = frames(&mut e, 101.05, 1.2).pop().unwrap();
        assert_eq!((at[1], at[4]), (255, 0));
        e.timeline_seek(TL, 40.0, 102.275).unwrap();
        let after = frames(&mut e, 102.275, 5.0);
        assert_eq!((after[0][1], after[200][1], after[0][4]), (255, 255, 255));
    }
}

/// A list with a cue at Pan 0.2 and one at 0.8, `offset` seconds after it.
fn linked(id: u32, offset: f64) -> Json {
    json!({"id": id, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true},
        "cues": [{"number": 1, "values": {"1": {"Pan": 0.2}}},
            {"number": 2, "link": {"type": "After", "offset": offset}, "values": {"1": {"Pan": 0.8}}}]})
}

/// FIX-156: the link of a list runs on when the timeline starts again (`Loop`), after a clip and
/// after a cue event.
#[test]
fn tml_12_a_link_runs_on_into_the_next_round() {
    let clip = json!({"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [9_000, 1.0]]}]});
    let event = json!({"playback": 1, "cues": [{"id": 1, "time": 6_000, "cue": 1}]});
    // Open at the end and falling; a list has no fader modes (CUE-15).
    let open = json!({"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [20_000, 0.2]]}]});
    // From 0 s and from 6 s: due at 12 s.
    for (track, offset, mode) in [(clip, 12.0, 0), (event, 6.0, 0), (open, 12.0, 1)] {
        let mut list = linked(1, offset);
        list["fader_mode"] = json!(mode);
        let mut e = engine_of(
            FIXTURES,
            vec![
                list,
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 10_000, "next_id": 9,
                    "at_end": "Loop", "tracks": [track]}}),
            ],
        );
        let pan: Vec<u8> = (played(&mut e, 11.8, 0.4).iter()).map(|f| f[1]).collect();
        assert_eq!((pan[0], pan[7], pan[9]), (51, 51, 204), "{pan:?}");
    }
}

/// FIX-156, review of #609: a list that its group killed has no link any more (CUE-17): a hand
/// that raises it later, in the same round or the next, starts no cue.
#[test]
fn tml_10_a_hand_on_a_killed_list_gets_no_old_link() {
    for raised in [9.5, 10.5] {
        let mut list = linked(1, 8.0);
        list["list"]["fire_first_cue"] = json!(false);
        list["group"] = json!(1);
        list["release_time"] = json!(0.0);
        let mut e = engine_of(
            FIXTURES,
            vec![
                list,
                json!({"id": 2, "group": 1, "release_time": 0.0, "values": {"2": {"Dimmer": 1.0}}}),
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 10_000, "next_id": 9, "at_end": "Loop", "tracks": [
                    {"playback": 1, "cues": [{"id": 1, "time": 5_000, "cue": 1}]},
                    {"playback": 2, "clips": [{"id": 2, "start": 7_000, "points": [[0, 1.0], [2_000, 1.0]]}]}]}}),
            ],
        );
        played(&mut e, raised, 0.0);
        let now = 100.025 + raised + TICK;
        e.set_fader(1, 0.0, now).unwrap();
        e.set_fader(1, 1.0, now).unwrap();
        // To 14 s: past where the link was due, before the event of the next round.
        let pan: Vec<u8> = (frames(&mut e, now, 13.9 - raised).iter())
            .map(|f| f[1])
            .collect();
        assert!(pan.iter().all(|p| *p != 204), "raised at {raised}: {pan:?}");
    }
}

/// FIX-157: a link whose moment passes while its track is muted lapses: no cue starts when a hand
/// (also after a loop) or another timeline takes the list. One that is not due yet stays.
#[test]
fn tml_10_a_link_that_falls_due_on_a_muted_track_lapses() {
    // The length, at its end, when it is taken, a seek before that, and the pan it ends at.
    for (length, at_end, at, seek, end) in [
        (60_000, "Hold", 21.0, None, 51),
        (10_000, "Loop", 25.0, None, 51),
        // Due right at the end, where the position stays.
        (12_000, "Hold", 21.0, None, 51),
        // Lapsed is lapsed, also after a seek back; and a seek past it counts too.
        (60_000, "Hold", 22.0, Some(5.0), 51),
        (60_000, "Hold", 5.0, Some(12.0), 51),
        (60_000, "Hold", 10.0, None, 204),
        (10_000, "Loop", 10.5, None, 204),
        (60_000, "Hold", 3.0, Some(10.0), 204),
    ] {
        for hand in [false, true] {
            let mut e = engine_of(
                FIXTURES,
                vec![
                    linked(1, 12.0),
                    json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": length, "next_id": 9, "at_end": at_end, "tracks": [
                        {"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}]}]}}),
                    json!({"id": 98, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": [
                        {"playback": 1, "cues": [{"id": 1, "time": 50_000, "cue": 1}]}]}}),
                ],
            );
            played(&mut e, 1.0, 0.0);
            e.timeline_mute(TL, 1, true).unwrap();
            let now = 100.025 + at;
            frames(&mut e, 101.05, at - 1.075);
            if let Some(to) = seek {
                e.timeline_seek(TL, to, now - TICK).unwrap();
                e.tick(now - TICK);
            }
            if hand {
                e.set_fader(1, 0.5, now).unwrap();
            } else {
                e.timeline_play(98, now).unwrap();
            }
            // 8 s: past where a link that came back after the seek to 5 s would be due.
            let pan: Vec<u8> = (frames(&mut e, now, 8.0).iter()).map(|f| f[1]).collect();
            let what = format!("hand {hand}, {length} ms, at {at}, seek {seek:?}");
            assert_eq!((pan[0], pan[318]), (51, end), "{what}");
        }
    }
}

/// FIX-156: the link of a list goes over with it to the timeline that takes it (TML-11).
#[test]
fn tml_11_a_link_goes_over_with_its_list() {
    let mut e = engine_of(
        FIXTURES,
        vec![
            linked(1, 12.0),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": [
                {"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [50_000, 1.0]]}]}]}}),
            json!({"id": 98, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": [
                {"playback": 1, "clips": [{"id": 1, "start": 50_000, "points": [[0, 1.0], [5_000, 1.0]]}]}]}}),
        ],
    );
    played(&mut e, 5.0, 0.0);
    e.timeline_play(98, 105.025).unwrap();
    let pan: Vec<u8> = (frames(&mut e, 105.05, 8.0).iter()).map(|f| f[1]).collect();
    // 7 s left when it goes over.
    assert_eq!((pan[0], pan[276], pan[282]), (51, 51, 204));
}

/// FIX-156, review of #609: Stop on a paused timeline puts its position at the start; the link
/// keeps the time it had left, for a timeline that takes the list and for a hand.
#[test]
fn tml_06_a_link_keeps_its_time_left_when_stop_goes_back_to_the_start() {
    for hand in [false, true] {
        let mut e = engine_of(
            FIXTURES,
            vec![
                linked(1, 12.0),
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": [
                    {"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}]}]}}),
                json!({"id": 98, "kind": "Timeline", "cues": [], "timeline": {"length": 60_000, "next_id": 9, "tracks": [
                    {"playback": 1, "cues": [{"id": 1, "time": 50_000, "cue": 1}]}]}}),
            ],
        );
        played(&mut e, 10.0, 0.0);
        e.timeline_stop(TL, 110.05).unwrap();
        e.timeline_stop(TL, 110.05).unwrap();
        if hand {
            e.set_fader(1, 0.5, 110.05).unwrap();
        } else {
            e.timeline_play(98, 110.05).unwrap();
        }
        let pan: Vec<u8> = (frames(&mut e, 110.05, 3.0).iter()).map(|f| f[1]).collect();
        // 2 s left when it stopped.
        assert_eq!((pan[0], pan[76], pan[84]), (51, 51, 204), "hand {hand}");
    }
}

/// FIX-154: the review's show: a look with a map effect on its cells keeps them in play, so they
/// keep the white they had when it ended.
#[test]
fn tml_09_the_cells_of_a_map_effect_are_in_play() {
    let on = |id: u32, values: Json| json!({"id": id, "release_time": 0.0, "values": values});
    let clip = |id: u32, start: u32, long: u32| json!({"playback": id, "clips": [{"id": id, "start": start, "points": [[0, 1.0], [long, 1.0]]}]});
    // The effect's look holds the bar itself, or nothing of it: its cells are in play all the same.
    for own in [true, false] {
        let mut first = on(1, json!({}));
        let white = json!({"1": {"Dimmer": 1.0, "White": 0.2}});
        first["cues"] = json!([{"values": if own { white.clone() } else { json!({}) },
            "effects": [map("Colour", &["1.1", "1.2"])]}]);
        let all = vec![
            first,
            on(2, json!({"1": {"White": 1.0}})),
            on(3, json!({"1": {"Dimmer": 1.0}, "1.1": {"Dimmer": 1.0}})),
            on(4, if own { json!({}) } else { white }),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9,
                "tracks": [clip(1, 0, 4_000), clip(2, 5_000, 1_000), clip(3, 8_000, 7_000), clip(4, 1_000, 1_000)]}}),
        ];
        let expected = played(&mut bars(all.clone()), 9.0, 1.0);
        assert_eq!(expected[0][7], 51);
        for from in [0.0, 2.0, 12.0] {
            let got = jumped(&mut bars(all.clone()), from, 9.0, 1.0);
            close(&expected, &got, &format!("own {own}, from {from}"));
        }
    }
}

/// FIX-154: the map effect of the cue before fades out over 4 s: until then its cells are in play
/// and take the bar's white; what they had at that moment they show when they are in play again.
#[test]
fn tml_09_the_cells_of_a_map_effect_that_fades_out_are_in_play_until_it_is_gone() {
    let all = vec![
        json!({"id": 1, "release_time": 0.0, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": false},
            "cues": [
                {"number": 1, "values": {"1": {"Dimmer": 1.0}}, "effects": [map("Colour", &["1.1", "1.2"])]},
                {"number": 2, "fade_out": 4.0, "values": {"1": {"Dimmer": 1.0}}}]}),
        json!({"id": 2, "release_time": 0.0, "cues": [{"fade_in": 8.0, "values": {"1": {"White": 1.0}}}]}),
        json!({"id": 3, "release_time": 0.0, "values": {"1.1": {"Dimmer": 1.0}}}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
            {"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}, {"id": 2, "time": 2_010, "cue": 2}]},
            {"playback": 2, "clips": [{"id": 3, "start": 2_010, "points": [[0, 1.0], [10_000, 1.0]]}]},
            {"playback": 3, "clips": [{"id": 4, "start": 14_000, "points": [[0, 1.0], [5_000, 1.0]]}]}]}}),
    ];
    // While it fades, just after it is gone, and long after it.
    for t in [4.0, 6.1, 9.0, 15.0] {
        let expected = played(&mut bars(all.clone()), t, 1.0);
        if t > 14.0 {
            // Half of the 8 s fade, whichever tick it was.
            assert!(expected[0][7].abs_diff(128) <= 1, "{}", expected[0][7]);
        }
        for from in [0.0, 5.0, 18.0] {
            let got = jumped(&mut bars(all.clone()), from, t, 1.0);
            close(&expected, &got, &format!("from {from} to {t}"));
        }
    }
}

/// FX-26: the effects of a list fade in and out with their cues, the first cue's too; a jump past a fade finds it done,
/// one into it goes on from where it would be. The effects stand still, for they start at their beginning after a jump.
#[test]
fn tml_09_the_effects_of_a_list_are_as_far_in_as_their_cues() {
    let still = |wave: &str, top: f32| {
        json!([{"shape": {"Wave": wave}, "attributes": ["Dimmer"], "members": ["1"], "blend": "Over",
            "params": {"size": 0.0, "top": top, "bpm": 0.0, "mode": "Absolute"}}])
    };
    let full = json!({"1": {"Dimmer": 1.0}});
    for (stored, delay, next) in [
        (json!({}), 0.0, json!([])), // Q2 tracks the effect of Q1
        (full, 0.0, json!([])),
        (json!({}), 1.5, still("Triangle", 0.3)), // Q2 has another one
    ] {
        let all = vec![
            json!({"id": 1, "release_time": 0.0, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true},
                "cues": [
                    {"number": 1, "values": stored, "effects": still("Sine", 0.8), "fade_in": 4.0, "delay": delay},
                    {"number": 2, "values": {"2": {"Dimmer": 1.0}}, "effects": next, "fade_in": 4.0}]}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
                {"playback": 1, "cues": [{"id": 1, "time": 1_000, "cue": 1}, {"id": 2, "time": 9_000, "cue": 2}]}]}}),
        ];
        for t in [1.5, 3.0, 8.0, 10.0, 15.0] {
            let expected = played(&mut bars(all.clone()), t, 3.0);
            for from in [0.0, 5.0, 18.0] {
                let got = jumped(&mut bars(all.clone()), from, t, 3.0);
                close(
                    &expected,
                    &got,
                    &format!("delay {delay}, from {from} to {t}"),
                );
            }
        }
    }
}

/// TML-09: effects start at their beginning after a jump, whatever the jump played on the way there. An *off*, of another
/// playback or of its own before it is fired again, moves no wave: the light is that of the show without that *off*.
#[test]
fn tml_09_an_off_on_the_way_moves_no_wave() {
    let wave = |attribute: &str, blend: &str, mode: &str, speed_to: f32| {
        json!([{"shape": {"Wave": "Sine"}, "attributes": [attribute], "members": ["1", "2", "3"], "blend": blend,
            "params": {"size": 1.0, "bpm": 20.0, "mode": mode, "spread": 90.0, "speed_to": speed_to}}])
    };
    let list = json!({"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true});
    let full = json!({"1": {"Dimmer": 1.0}, "2": {"Dimmer": 1.0}, "3": {"Dimmer": 1.0}});
    for (what, stored, effects) in [
        ("shape", json!({}), wave("Dimmer", "Over", "Absolute", 1.0)),
        (
            "shape, faster to the last",
            json!({}),
            wave("Dimmer", "Over", "Absolute", 3.0),
        ),
        (
            "relative",
            full.clone(),
            wave("Dimmer", "Over", "Relative", 1.0),
        ),
        ("dip", full, wave("Dimmer", "Multiply", "Absolute", 1.0)),
        ("movement", json!({}), wave("Pan", "Over", "Relative", 1.0)),
    ] {
        // `own`: the *off* is of the list itself, which is fired again after it.
        let jump = |off: Option<u32>, own: bool, release: f32| {
            let cue = |id: u32, time: u32, cue: Json| json!({"id": id, "time": time, "cue": cue});
            let mut first = vec![cue(1, 1_000, json!(1))];
            let mut other = vec![cue(2, 1_000, json!(1))];
            if let Some(at) = off {
                (if own { &mut first } else { &mut other }).push(cue(3, at, json!(null)));
            }
            first.push(cue(4, 7_000, json!(1)));
            let all = vec![
                json!({"id": 1, "release_time": release, "list": list, "cues": [
                    {"number": 1, "values": stored, "effects": effects}, {"number": 2, "values": {}}]}),
                json!({"id": 2, "release_time": release, "list": list, "cues": [
                    {"number": 1, "values": {"6": {"Dimmer": 1.0}}}, {"number": 2, "values": {}}]}),
                json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
                    {"playback": 1, "cues": first}, {"playback": 2, "cues": other}]}}),
            ];
            let mut frames = jumped(&mut bars(all), 0.0, 10.0, 3.0);
            // The three lamps of the effect: the lamp of list 2 goes out.
            frames
                .iter_mut()
                .for_each(|f| f.truncate(3 * WIDE as usize));
            frames
        };
        let want = jump(None, false, 0.0);
        assert!(want.iter().any(|f| f != &want[0]), "{what}: it moves");
        for off in [1_500, 2_750, 4_010, 5_500, 6_900] {
            for (own, release) in [(false, 0.0), (false, 2.0), (true, 0.0), (true, 2.0)] {
                let got = jump(Some(off), own, release);
                close(
                    &want,
                    &got,
                    &format!("{what}, off at {off}, own {own}, release {release}"),
                );
            }
        }
    }
}

/// TML-10: a muted track keeps what is on stage, its effects too: a jump and an edit or unmute of another track, which
/// jump as well, leave its wave where it is.
#[test]
fn tml_10_a_jump_leaves_the_effects_of_a_muted_track_alone() {
    let wave = |attribute: &str, blend: &str| {
        json!([{"shape": {"Wave": "Sine"}, "attributes": [attribute], "members": ["1", "2"], "blend": blend,
            "params": {"size": 1.0, "bpm": 20.0, "mode": "Absolute", "spread": 90.0, "speed_to": 2.0}}])
    };
    let list = json!({"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true});
    let full = json!({"1": {"Dimmer": 1.0}, "2": {"Dimmer": 1.0}});
    for (attribute, blend) in [("Dimmer", "Over"), ("Dimmer", "Multiply"), ("Pan", "Over")] {
        let cues = json!([{"number": 1, "values": full, "effects": wave(attribute, blend)}, {"number": 2, "values": {}}]);
        let clip = |id: u32| json!([{"id": id, "start": 0, "points": [[0, 1.0], [15_000, 1.0]]}]);
        let all = vec![
            json!({"id": 1, "list": list, "cues": cues}),
            json!({"id": 2, "values": {"6": {"Dimmer": 1.0}}}),
            json!({"id": 3, "values": {"5": {"Dimmer": 1.0}}}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
                {"playback": 1, "cues": [{"id": 1, "time": 0, "cue": 1}]},
                {"playback": 2, "clips": clip(2)}, {"playback": 3, "clips": clip(3)}]}}),
        ];
        let after = |act: &dyn Fn(&mut Engine, f64)| {
            let mut e = bars(all.clone());
            e.tick(0.0);
            e.timeline_play(TL, 0.0).unwrap();
            e.timeline_mute(TL, 1, true).unwrap();
            e.timeline_mute(TL, 1, false).unwrap();
            frames(&mut e, TICK, 0.2);
            e.timeline_mute(TL, 1, true).unwrap();
            e.timeline_mute(TL, 3, true).unwrap();
            frames(&mut e, 0.25, 0.75);
            act(&mut e, 1.025);
            let mut seen = frames(&mut e, 1.025, 2.0);
            seen.iter_mut().for_each(|f| f.truncate(2 * WIDE as usize));
            seen
        };
        let want = after(&|_, _| ());
        assert!(
            want.iter().any(|f| f != &want[0]),
            "{attribute} {blend}: it moves"
        );
        let edit = Put {
            playback: 2,
            id: Some(2),
            start: 0.5,
            points: Some(vec![(0.0, 1.0), (15.0, 1.0)]),
            cue: None,
        };
        let seek = after(&|e, now| e.timeline_seek(TL, 6.0, now).unwrap());
        let unmute = after(&|e, _| e.timeline_mute(TL, 3, false).unwrap());
        let edited = after(&|e, _| {
            e.timeline_put(TL, std::slice::from_ref(&edit)).unwrap();
        });
        for (what, got) in [("seek", seek), ("unmute", unmute), ("edit", edited)] {
            close(&want, &got, &format!("{attribute} {blend}, {what}"));
        }
    }
}

/// TML-34: a jump over many cues whose effects take turns costs a little per cue: what has faded out is not carried along.
#[test]
fn tml_34_a_jump_over_many_cues_with_effects_costs_no_more_per_cue() {
    let mut jump = [500_u32, 2_000].map(|events| {
        let effect = |attribute: &str| {
            json!([{"shape": {"Wave": "Sine"}, "attributes": [attribute], "members": ["1", "2", "3", "4", "5", "6"],
                "blend": "Over", "params": {"size": 0.5, "bpm": 20.0, "mode": "Relative"}}])
        };
        let cues: Vec<Json> = (0..events).map(|i| json!({"id": i + 1, "time": i * 500, "cue": 1 + i % 2})).collect();
        let e = bars(vec![
            json!({"id": 1, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": false}, "cues": [
                {"number": 1, "values": {}, "effects": effect("Pan"), "fade_in": 1.0},
                {"number": 2, "values": {}, "effects": effect("Dimmer"), "fade_in": 1.0}]}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": events * 500, "next_id": events + 2,
                "tracks": [{"playback": 1, "cues": cues}]}}),
        ]);
        (e, 0.0, f64::from(events) / 2.0 - 0.1, f64::INFINITY)
    });
    for (e, now, ..) in &mut jump {
        e.tick(*now);
        e.timeline_play(TL, *now).unwrap();
    }
    // The quickest of eight, by turns: a busy machine weighs on both.
    for _ in 0..8 {
        for (e, now, end, best) in &mut jump {
            *now += TICK;
            e.timeline_seek(TL, *end, *now).unwrap();
            let t = std::time::Instant::now();
            e.tick(*now);
            *best = best.min(t.elapsed().as_secs_f64());
        }
    }
    let (few, many) = (jump[0].3, jump[1].3);
    println!(
        "500 cues {:.2} ms, 2000 cues {:.2} ms",
        few * 1e3,
        many * 1e3
    );
    assert!(
        many < 9.0 * few,
        "4 times the cues cost {:.1} times as much",
        many / few
    );
}

/// FIX-131: a cell item without any attribute puts its cell in play too.
#[test]
fn tml_09_a_cell_item_without_attributes_is_in_play_too() {
    let list = json!({"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true});
    let all = vec![
        json!({"id": 1, "fader_mode": 0, "kill_point": "FaderAtZero", "release_time": 0.0,
            "cues": [{"number": 1, "values": {"4.1": {}}}]}),
        json!({"id": 2, "release_time": 1.73, "list": list, "cues": [
            {"number": 1, "values": {"4": {"Colour": {"r": 0.8, "g": 1.0, "b": 0.5}}}},
            {"number": 2, "values": {}}]}),
        json!({"id": 3, "fader_mode": 2, "kill_point": "FadeOutComplete", "release_time": 0.0,
            "cues": [{"number": 1, "values": {}}]}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 16,
            "tracks": [
                {"playback": 1, "clips": [{"id": 2, "start": 747, "points": [[0, 1.0], [970, 1.0]]},
                    {"id": 4, "start": 5342, "points": [[0, 0.2], [782, 1.0]]}]},
                {"playback": 2, "cues": [{"id": 7, "time": 0, "cue": 1}, {"id": 8, "time": 1491}]}]}}),
    ];
    let expected = played(&mut bars(all.clone()), 3.677, 3.0);
    for from in [0.0, 12.0] {
        let got = jumped(&mut bars(all.clone()), from, 3.677, 3.0);
        close(&expected, &got, &format!("from {from}"));
    }
}

/// FIX-131: a cell that the programmer keeps in play gets what its bar gets.
#[test]
fn tml_09_a_cell_in_the_programmer_is_in_play_too() {
    let make = || {
        let mut e = bars(vec![
            json!({"id": 1, "release_time": 0.0, "values": {"1": {"White": 0.2}}}),
            json!({"id": 2, "release_time": 0.0, "values": {"1.1": {"White": 1.0}}}),
            json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9, "tracks": [
                {"playback": 1, "clips": [{"id": 1, "start": 1_000, "points": [[0, 1.0], [1_000, 1.0]]}]},
                {"playback": 2, "clips": [{"id": 2, "start": 0, "points": [[0, 1.0], [500, 1.0]]}]}]}}),
        ]);
        e.set_item_value(Item::cell(1, 1), "Dimmer", Value::Level(1.0))
            .unwrap();
        e
    };
    let expected = played(&mut make(), 8.0, 1.0);
    assert_eq!(expected[0][7], 51);
    for from in [0.0, 12.0] {
        close(
            &expected,
            &jumped(&mut make(), from, 8.0, 1.0),
            &format!("from {from}"),
        );
    }
}

/// Bars with lists (id, release time, cues) and their events (ms, cue), jumped to `t`.
fn lists_on_cells(lists: &[(u32, f64, Json, Json)], t: f64) {
    let mut all: Vec<Json> = Vec::new();
    let mut tracks: Vec<Json> = Vec::new();
    for (id, release_time, cues, events) in lists {
        all.push(json!({"id": id, "release_time": release_time, "cues": cues}));
        let events: Vec<Json> = (events.as_array().unwrap().iter().enumerate())
            .map(|(i, e)| json!({"id": id * 10 + i as u32, "time": e[0], "cue": e[1]}))
            .collect();
        tracks.push(json!({"playback": id, "cues": events}));
    }
    all.push(json!({"id": TL, "kind": "Timeline", "cues": [],
        "timeline": {"length": 20_000, "tracks": tracks, "next_id": 99}}));
    let expected = played(&mut bars(all.clone()), t, 1.0);
    for from in [0.0, 12.0] {
        let got = jumped(&mut bars(all.clone()), from, t, 1.0);
        close(&expected, &got, &format!("from {from} to {t}"));
    }
}

/// FIX-131: a cell a list let go of is released; once that arrived it follows its bar, also
/// when a release that ends later is under way.
#[test]
fn tml_09_a_released_cell_arrives_before_a_later_release_ends() {
    lists_on_cells(
        &[
            (
                2,
                0.0,
                json!([{"number": 3, "delay": 0.6, "values": {}},
                    {"number": 4, "delay": 0.6, "values": {"1.2": {"White": 0.8}}}]),
                json!([[8378, 4], [10341, 3]]),
            ),
            (
                3,
                0.5,
                json!([{"number": 1, "values": {}}, {"number": 3, "values": {"1": {"White": 1.0}}}]),
                json!([[6519, 3], [10750, null]]),
            ),
        ],
        11.98,
    );
}

/// FIX-131: the released cell has arrived before a look dies under its line: the cell has
/// taken that look's colour by then.
#[test]
fn tml_09_a_released_cell_arrives_before_a_look_dies() {
    let list = json!({"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true});
    let all = vec![
        json!({"id": 1, "release_time": 0.0, "list": list, "priority": "High", "cues": [
            {"number": 2, "delay": 0.6, "values": {}},
            {"number": 4, "values": {"2.1": {"Colour": {"r": 0.5, "g": 1.0, "b": 0.8}}}}]}),
        json!({"id": 2, "release_time": 0.0, "fader_mode": 1, "kill_point": "FadeOutComplete",
            "cues": [{"number": 1, "fade_out": 4.0,
                "values": {"2": {"Colour": {"r": 1.0, "g": 0.2, "b": 0.8}}}}]}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 20_000, "next_id": 9,
            "tracks": [
                {"playback": 1, "cues": [{"id": 1, "time": 3835, "cue": 4}, {"id": 2, "time": 14273, "cue": 2}]},
                {"playback": 2, "clips": [{"id": 3, "start": 11406, "points": [[0, 1.0], [1600, 0.8]]}]}]}}),
    ];
    let expected = played(&mut bars(all.clone()), 16.51, 1.0);
    for from in [0.0, 18.0] {
        let got = jumped(&mut bars(all.clone()), from, 16.51, 1.0);
        close(&expected, &got, &format!("from {from}"));
    }
}

/// FIX-131: released cells of two lists arrive between the same two events: each is let go at
/// its own moment, the first first.
#[test]
fn tml_09_released_cells_are_let_go_in_the_order_they_arrive() {
    let all: Vec<Json> = vec![
        json!({"cues": [{"delay": 0.6, "fade_in": 4.0, "link": {"offset": 0.5, "type": "After"}, "number": 1, "overlap": 100.0, "values": {}}, {"delay": 0.0, "fade_in": 0.0, "number": 2, "overlap": 100.0, "values": {"1.2": {"Colour": {"b": 0.0, "g": 0.0, "r": 0.2}}}}, {"delay": 0.0, "fade_in": 0.0, "number": 3, "overlap": 100.0, "values": {}}], "id": 1, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "Loop", "tracking": true}, "priority": "Normal", "release_time": 0.0}),
        json!({"cues": [{"delay": 0.0, "fade_in": 4.0, "number": 2, "overlap": 100.0, "values": {}}, {"delay": 0.0, "fade_in": 0.0, "number": 3, "overlap": 100.0, "values": {"1.2": {"Colour": {"b": 0.8, "g": 0.5, "r": 0.2}}}}], "id": 2, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal", "tracking": true}, "priority": "Normal", "release_time": 0.0}),
        json!({"cues": [{"delay": 0.0, "fade_in": 1.73, "number": 1, "overlap": 100.0, "values": {"1.2": {"Colour": {"b": 0.5, "g": 0.2, "r": 0.8}}}}], "fader_mode": 0, "id": 3, "kill_point": "FadeOutComplete", "priority": "Normal", "release_mask": ["P"], "release_time": 0.0}),
        json!({"cues": [{"delay": 0.0, "fade_in": 0.0, "number": 3, "overlap": 100.0, "values": {}}], "id": 4, "list": {"fader": "KillWithOff", "fire_first_cue": true, "loop": "Loop", "tracking": true}, "priority": "Normal", "release_time": 0.0}),
        json!({"cues": [{"delay": 0.0, "fade_in": 0.0, "number": 1, "overlap": 100.0, "values": {}}], "fader_mode": 1, "id": 5, "kill_point": "FadeOutComplete", "priority": "Normal", "release_time": 0.0}),
        json!({"cues": [], "id": 99, "kind": "Timeline", "page": 20, "slot": 1, "timeline": {"at_end": "Hold", "length": 20000, "next_id": 16, "tracks": [{"clips": [], "cues": [{"cue": 3, "id": 2, "time": 0}], "playback": 1}, {"clips": [], "cues": [{"cue": 3, "id": 5, "time": 0}, {"cue": 2, "id": 6, "time": 803}], "playback": 2}, {"clips": [{"id": 8, "points": [[0, 0.8], [2422, 0.2]], "start": 0}], "cues": [], "playback": 3}]}}),
    ];
    let expected = played(&mut bars(all.clone()), 8.266, 1.0);
    for from in [0.0, 12.0] {
        let got = jumped(&mut bars(all.clone()), from, 8.266, 1.0);
        close(&expected, &got, &format!("from {from}"));
    }
}

/// A release that starts at the very position and takes no time still merges in that tick (PBK-20): the stage there is the stage playing gives.
#[test]
fn tml_09_a_release_of_no_time_that_starts_at_the_position_still_merges_there() {
    reduced(
        r#"[{"cues":[{"delay":0.0,"fade_in":4.0,"link":{"offset":0.5,"type":"With"},"number":1,"overlap":100.0,"values":{"6":{"Dimmer":0.5,"Tilt":0.5,"Zoom":0.5}}},{"delay":0.0,"fade_in":0.0,"fade_out":4.0,"number":2,"overlap":100.0,"values":{"3":{"Pan":1.0,"Tilt":0.20000000298023224,"Zoom":1.0}}},{"delay":0.0,"fade_in":4.0,"fade_out":0.0,"number":3,"overlap":100.0,"values":{"4":{"Dimmer":0.0,"Tilt":0.0,"Zoom":0.5},"6":{}}},{"delay":0.6,"fade_in":0.5,"number":4,"overlap":50.0,"values":{"2":{"Dimmer":0.800000011920929,"Pan":0.800000011920929,"Zoom":0.800000011920929},"4":{}}},{"delay":0.0,"fade_in":4.0,"number":5,"overlap":100.0,"values":{"1":{"Dimmer":0.0,"Zoom":0.5}}}],"id":4,"list":{"fader":"KillWithOff","fire_first_cue":true,"loop":"StopOnFinal","tracking":true},"priority":"High","release_time":0.0},{"cues":[{"delay":0.0,"fade_in":4.0,"fade_out":0.0,"number":1,"overlap":50.0,"values":{"1":{"Dimmer":0.0},"3":{"Dimmer":0.800000011920929,"Pan":0.0,"Tilt":0.800000011920929,"Zoom":0.800000011920929},"5":{"Tilt":0.5,"Zoom":0.20000000298023224}}},{"delay":0.0,"fade_in":1.73,"link":{"offset":2.2,"type":"After"},"number":2,"overlap":100.0,"values":{"5":{"Pan":0.800000011920929,"Zoom":1.0}}},{"delay":0.0,"fade_in":0.0,"fade_out":0.0,"link":{"offset":0.5,"type":"With"},"number":3,"overlap":100.0,"values":{"5":{"Dimmer":0.20000000298023224,"Pan":0.0,"Zoom":1.0},"6":{"Dimmer":1.0,"Zoom":0.5}}}],"id":5,"list":{"fader":"KillWithOff","fire_first_cue":true,"loop":"StopOnFinal","tracking":true},"priority":"Normal","release_time":1.0},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":20,"tracks":[{"clips":[],"cues":[{"cue":5,"id":11,"time":0},{"id":12,"time":41}],"playback":4},{"clips":[],"cues":[{"cue":3,"id":14,"time":0}],"playback":5}]}}]"#,
        0.041,
    );
}

/// A look in Mode 1 whose line went to 0 at an event falls to 0 slowly; it is killed when its master reaches 0, which is before the next event or the position, and its LTP values stop there.
#[test]
fn tml_09_a_fall_to_zero_between_two_events_kills_at_its_own_moment() {
    reduced(
        r#"[{"cues":[{"delay":0.6,"fade_in":4.0,"number":1,"overlap":100.0,"values":{"4":{"Dimmer":0.800000011920929,"Pan":0.20000000298023224,"Tilt":0.20000000298023224},"6":{"Dimmer":0.800000011920929,"Zoom":0.800000011920929}}}],"fader_mode":1,"id":1,"kill_point":"FadeOutComplete","priority":"Normal","release_mask":["P"],"release_time":1.0},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":19,"tracks":[{"clips":[{"id":2,"points":[[0,0.5],[351,0.5],[703,0.5],[1407,0.20000000298023224]],"start":4201},{"id":3,"points":[[0,0.0],[22,0.0],[91,0.0]],"start":4908}],"cues":[],"playback":1}]}}]"#,
        5.524,
    );
}

/// A Mode 1 look under a falling line keeps its master up with the ticks that are not there.
#[test]
fn tml_09_a_look_follows_a_falling_line_through_the_ticks_between_events() {
    reduced(
        r#"[{"cues":[{"delay":0.0,"fade_in":4.0,"number":1,"overlap":50.0,"values":{"1":{"Dimmer":0.0,"Pan":1.0,"Tilt":0.0},"5":{"Dimmer":0.5,"Zoom":0.0}}}],"fader_mode":1,"id":4,"kill_point":"FadeOutComplete","priority":"Normal","release_time":0.5},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":17,"tracks":[{"clips":[{"id":11,"points":[[0,0.0],[974,0.800000011920929],[1949,1.0],[3898,0.0]],"start":3576}],"cues":[],"playback":4}]}}]"#,
        17.445,
    );
}

/// The same on the way from the last event to the position.
#[test]
fn tml_09_the_ticks_between_the_last_event_and_the_position_count_too() {
    reduced(
        r#"[{"cues":[{"delay":0.0,"fade_in":1.73,"fade_out":4.0,"number":1,"overlap":100.0,"values":{"1":{"Dimmer":0.5,"Tilt":0.5,"Zoom":0.5},"2":{"Dimmer":1.0,"Zoom":0.20000000298023224}}}],"fader_mode":1,"id":1,"kill_point":"FadeOutComplete","priority":"Normal","release_time":1.0},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":16,"tracks":[{"clips":[{"id":3,"points":[[0,0.0],[1614,1.0],[3228,0.20000000298023224],[6457,0.0]],"start":864}],"cues":[],"playback":1}]}}]"#,
        3.831,
    );
}

/// The same for a look whose master was still 0 at its last event.
#[test]
fn tml_09_a_look_that_has_just_fired_falls_slowly_too() {
    reduced(
        r#"[{"cues":[{"delay":0.0,"fade_in":0.5,"fade_out":4.0,"number":1,"overlap":100.0,"values":{"2":{"Dimmer":1.0,"Pan":0.800000011920929,"Zoom":0.0}}}],"fader_mode":1,"id":5,"kill_point":"FadeOutComplete","priority":"Normal","release_time":0.5},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":17,"tracks":[{"clips":[{"id":14,"points":[[0,0.800000011920929],[1313,0.0],[2626,0.20000000298023224],[5253,0.20000000298023224]],"start":9731}],"cues":[],"playback":5}]}}]"#,
        11.014,
    );
}

/// The moment a delay ends is a step of the master of its own.
#[test]
fn tml_09_the_end_of_a_delay_is_a_moment_of_its_own_under_a_falling_line() {
    reduced(
        r#"[{"cues":[{"delay":0.6,"fade_in":0.0,"fade_out":4.0,"number":1,"overlap":100.0,"values":{"1":{"Dimmer":0.800000011920929,"Pan":0.800000011920929,"Tilt":1.0},"2":{"Dimmer":0.0,"Tilt":1.0,"Zoom":0.0}}}],"fader_mode":1,"id":3,"kill_point":"FaderAtZero","priority":"Normal","release_time":1.73},{"cues":[],"id":99,"kind":"Timeline","page":20,"slot":1,"timeline":{"at_end":"Hold","length":20000,"next_id":18,"tracks":[{"clips":[{"id":10,"points":[[0,0.800000011920929],[233,1.0],[934,0.20000000298023224]],"start":0}],"cues":[],"playback":3}]}}]"#,
        0.691,
    );
}

// ---- TML-09: the causes a sweep over 24 000 shows found (FIX-125) ------------------------------

/// `reduced`, and playing with ticks of 2 ms gives those frames too: what happens between two
/// ticks happens at its own moment, so it does not matter where they lie.
fn on_any_grid(playbacks: &str, t: f64) {
    reduced(playbacks, t);
    let all: Vec<Json> = serde_json::from_str(playbacks).unwrap();
    let after = (20.0 - t).min(3.0);
    let coarse = played(&mut engine_of(FIXTURES, all.clone()), t, after);
    let e = &mut engine_of(FIXTURES, all);
    e.tick(100.0);
    e.timeline_play(TL, 100.025).unwrap();
    for at in (0..).map(|k| f64::from(k) * 0.002) {
        if at > t - 1e-9 {
            break;
        }
        e.tick(100.025 + at);
    }
    close(
        &frames(e, 100.025 + t, after),
        &coarse,
        &format!("to {t}, ticks of 2 ms and of 25 ms"),
    );
}

/// Seeds 3923, 7094: a look in Mode 1 reaches 0 between two events while a Mode 2 line of another track moves the same attribute: its release starts from what that line gives then.
#[test]
fn tml_09_a_kill_between_two_events_finds_the_other_faders_where_they_are_then() {
    on_any_grid(
        r#"[{"cues":[{"fade_out":1,"values":{"2":{"Tilt":1.0}}}],"fader_mode":1,"id":1,"priority":"High","release_mask":["P"]},{"cues":[{"values":{"2":{"Tilt":0.0}}}],"fader_mode":2,"id":4,"priority":"High"},{"id":99,"timeline":{"tracks":[{"clips":[{"id":1,"points":[[0,0],[6000,1.0]],"start":5000}],"playback":1},{"clips":[{"id":0,"points":[[0,0],[1,1],[6000,0]],"start":8000}],"playback":4}]}}]"#,
        12.0,
    );
    on_any_grid(
        r#"[{"cues":[{"values":{"5":{"Pan":0.0}}}],"fader_mode":2,"id":1},{"cues":[{"fade_in":1,"values":{"5":{"Pan":1}}}],"fader_mode":1,"id":3,"release_mask":["P"]},{"id":99,"timeline":{"tracks":[{"clips":[{"id":5,"points":[[0,1],[1000,0]],"start":11000}],"playback":1},{"clips":[{"id":1,"points":[[0,1.0],[5000,0.0]],"start":7000},{"id":0,"points":[[0,0.0],[6000,0.0]],"start":11000}],"playback":3}]}}]"#,
        12.0,
    );
}

/// Seeds 4556, 3944: the link falls due at the very moment a cut that waited out its delay is done.
#[test]
fn tml_09_a_link_that_falls_due_as_a_delayed_cut_ends_finds_it_done() {
    on_any_grid(
        r#"[{"cues":[{"values":{}},{"values":{}},{"delay":1,"values":{"5":{"Dimmer":1.0}}},{"fade_in":1,"link":{"offset":0.0,"type":"After"},"values":{"5":{"Dimmer":0}}}],"id":1},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":3,"id":0,"time":15890}],"playback":1}]}}]"#,
        14.1,
    );
    on_any_grid(
        r#"[{"cues":[{"delay":0.5,"link":{"offset":0.0,"type":"With"},"values":{}},{"delay":1,"link":{"offset":0.0,"type":"After"},"values":{"2":{"Dimmer":1.0}}},{"values":{}}],"id":1,"list":{"fader":"KillWithOff","fire_first_cue":true,"loop":"Loop","tracking":true}},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":3,"id":0,"time":15725}],"playback":1}]}}]"#,
        13.603,
    );
}

/// Seeds 3200, 22904: a list that loops faster than its fades is not where it was a round ago.
#[test]
fn tml_09_a_loop_that_is_quicker_than_its_fades_is_not_skipped_before_they_are_done() {
    on_any_grid(
        r#"[{"cues":[{"link":{"offset":0.0,"type":"With"},"values":{}},{"fade_in":1,"link":{"offset":0.0,"type":"With"},"values":{"2":{"Pan":1}}}],"id":2,"list":{"fader":"KillWithOff","fire_first_cue":true,"loop":"Loop","tracking":true}},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":1,"id":0,"time":0}],"playback":2}]}}]"#,
        14.0,
    );
    on_any_grid(
        r#"[{"cues":[{"link":{"offset":0.0,"type":"With"},"values":{"6":{"Pan":1}}},{"link":{"offset":0.0,"type":"With"},"values":{}},{"delay":1,"fade_in":1,"link":{"offset":0.0,"type":"After"},"values":{}}],"id":1,"list":{"fader":"KillWithOff","fire_first_cue":true,"loop":"Loop","tracking":true}},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":3,"id":0,"time":0}],"playback":1}]}}]"#,
        4.0,
    );
}

/// Seeds 2794, 8266: a release that ends between two ticks is over at the second, and of two that end in one tick the first lets go first.
#[test]
fn tml_09_a_release_that_ends_between_two_ticks_ends_at_its_own_moment() {
    on_any_grid(
        r#"[{"cues":[{"values":{"4":{"Dimmer":1.0}}}, {"values":{}}],"id":1,"priority":"High","release_time":1.0},{"cues":[{"values":{"4":{"Dimmer":1}}}, {"values":{}}],"id":4},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":1,"id":2,"time":0},{"id":1,"time":8755}],"playback":1},{"cues":[{"cue":1,"id":0,"time":0}],"playback":4}]}}]"#,
        9.775,
    );
    on_any_grid(
        r#"[{"cues":[{"values":{"2":{"Pan":1}}}],"id":2,"release_mask":["P"],"release_time":4.0},{"cues":[{"values":{"2":{"Pan":0}}},{"values":{}}],"id":5,"release_time":4.0},{"id":99,"timeline":{"tracks":[{"clips":[{"id":5,"points":[[0,1],[6655,0.0]],"start":0}],"playback":2},{"cues":[{"cue":1,"id":1,"time":0},{"id":0,"time":6675}],"playback":5}]}}]"#,
        15.0,
    );
}

/// Seeds 8680, 7404, 1539: a look in Mode 1 that reaches 0 between two ticks, or on one, stops its moving values at that moment and not a tick before it.
#[test]
fn tml_09_a_look_that_reaches_0_between_two_ticks_stops_its_fade_there() {
    on_any_grid(
        r#"[{"cues":[{"delay":0.5,"fade_in":1.0,"values":{"1":{"Pan":1.0}}}],"fader_mode":1,"id":1},{"id":99,"timeline":{"tracks":[{"clips":[{"id":0,"points":[[0,0],[1000,1]],"start":0}],"playback":1}]}}]"#,
        2.0,
    );
    on_any_grid(
        r#"[{"cues":[{"fade_in":0.5,"values":{"1":{"Pan":1.0}}}],"fader_mode":1,"id":1},{"id":99,"timeline":{"tracks":[{"clips":[{"id":1,"points":[[0,0.0],[2000,0]],"start":0},{"id":0,"points":[[0,0],[342,0.0],[500,1]],"start":1}],"playback":1}]}}]"#,
        2.0,
    );
    on_any_grid(
        r#"[{"cues":[{"fade_in":1.0,"values":{"4":{"Tilt":1.0}}}],"fader_mode":1,"id":4},{"id":99,"timeline":{"tracks":[{"clips":[{"id":0,"points":[[0,0.0],[462,1.0]],"start":1}],"playback":4}]}}]"#,
        9.0,
    );
}

/// Seeds 4634, 8067: under a steep line, and where the fade in ends between two ticks, the master turns between the ticks.
#[test]
fn tml_09_the_master_turns_at_its_own_moment_under_a_falling_line() {
    on_any_grid(
        r#"[{"cues":[{"fade_in":1,"values":{"4":{"Tilt":1}}}],"fader_mode":1,"id":1},{"id":99,"timeline":{"tracks":[{"clips":[{"id":0,"points":[[0,0],[20,1],[41,0.0]],"start":3217}],"playback":1}]}}]"#,
        5.0,
    );
    on_any_grid(
        r#"[{"cues":[{"delay":1,"fade_in":0.5,"fade_out":4.0,"values":{"4":{"Dimmer":1}}}],"fader_mode":1,"id":2},{"id":99,"timeline":{"tracks":[{"clips":[{"id":0,"points":[[0,0],[1000,1.0],[2000,0.5]],"start":8031}],"playback":2}]}}]"#,
        11.0,
    );
}

/// Seeds 10149, 12647, 14801: an event on the very moment of a tick happens in it, not a float's hair before it, so its fade in has not begun.
#[test]
fn tml_09_an_event_on_the_moment_of_a_tick_happens_at_that_moment() {
    reduced(
        r#"[{"cues":[{"values":{"5":{"Dimmer":1}}},{"values":{}}],"id":1},{"cues":[{"fade_in":1,"values":{"5":{"Dimmer":0}}}],"id":2,"priority":"High"},{"id":99,"timeline":{"tracks":[{"cues":[{"cue":1,"id":1,"time":0}],"playback":1},{"clips":[{"id":0,"points":[[0,1],[1,0]],"start":4701}],"playback":2}]}}]"#,
        3.001,
    );
}

/// Review of #581: paused on a falling line, a Mode 1 look settles at the line as it stands, as
/// on a line that is flat there (TML-06: Pause holds the position).
#[test]
fn tml_09_paused_on_a_falling_line_the_master_settles_at_the_line() {
    let paused = |points: &str| {
        let show = format!(
            r#"[{{"cues":[{{"fade_out":4.0,"values":{{"5":{{"Dimmer":1.0}}}}}}],"fader_mode":1,"id":1}},{{"id":99,"timeline":{{"length":20000,"tracks":[{{"clips":[{{"id":1,"points":{points},"start":3576}}],"playback":1}}]}}}}]"#
        );
        let mut e = engine_of(FIXTURES, serde_json::from_str(&show).unwrap());
        played(&mut e, 4.676, 0.0);
        let now = 100.0 + TICK + 4.676;
        e.timeline_pause(TL, now).unwrap();
        frames(&mut e, now + TICK, 10.0).pop().unwrap()
    };
    let falling = paused("[[0,1.0],[1000,1.0],[1200,0.0]]");
    let flat = paused("[[0,1.0],[1000,1.0],[1050,0.5],[5000,0.5]]");
    close(&[flat], &[falling], "paused 10 s");
}

/// FIX-176, PBK-25: a chase starts at its beginning after a jump, but the looks its clip put out went
/// at the clip's own moment: a mode 1 fall (and a release) that is over by then does not come back.
#[test]
fn tml_09_a_look_that_a_chase_put_out_long_ago_stays_out() {
    let all = vec![
        json!({"id": 1, "group": 1, "fader_mode": 1, "release_time": 2.0, "release_mask": ["P"],
            "cues": [{"fade_out": 2.0, "values": {"1": {"Dimmer": 1.0, "Pan": 1.0, "Zoom": 1.0}}}]}),
        json!({"id": 2, "group": 1, "kind": "Chase", "release_time": 0.0, "cues": [
            {"number": 1, "values": {"2": {"Dimmer": 1.0}}}, {"number": 2, "values": {"2": {"Dimmer": 0.5}}}]}),
        json!({"id": 3, "group": 1, "fader_mode": 1, "values": {"3": {"Dimmer": 1.0}}}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 30_000, "next_id": 9, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [25_000, 1.0]]}]},
            {"playback": 2, "clips": [{"id": 2, "start": 10_000, "points": [[0, 1.0], [8_000, 1.0]]}]},
            {"playback": 3, "clips": [{"id": 3, "start": 15_000, "points": [[0, 1.0], [10_000, 1.0]]}]}]}}),
    ];
    // Fixture 1 and 3; the chase's own fixture 2 may differ.
    let looks = |frames: Vec<Vec<u8>>| -> Vec<Vec<u8>> {
        (frames.iter())
            .map(|f| f[0..4].iter().chain(&f[8..12]).copied().collect())
            .collect()
    };
    for t in [10.5, 11.0, 13.0, 14.9, 15.5, 20.0] {
        let expected = looks(played(&mut engine_of(FIXTURES, all.clone()), t, 3.0));
        if t > 12.0 {
            assert_eq!(expected[1][0], 0, "at {t}");
        }
        for from in [0.0, 12.0, 25.0] {
            let got = looks(jumped(&mut engine_of(FIXTURES, all.clone()), from, t, 3.0));
            close(&expected, &got, &format!("from {from} to {t}"));
        }
    }
}

/// The same under a line that was falling: the look goes from the level it had at the chase's clip.
#[test]
fn tml_09_a_look_on_a_falling_line_that_a_chase_put_out_falls_from_where_it_was() {
    let all = vec![
        json!({"id": 1, "group": 1, "fader_mode": 1, "release_time": 0.0,
            "cues": [{"fade_out": 4.0, "values": {"1": {"Dimmer": 1.0}}}]}),
        json!({"id": 2, "group": 1, "kind": "Chase", "release_time": 0.0, "cues": [
            {"number": 1, "values": {"2": {"Dimmer": 1.0}}}, {"number": 2, "values": {"2": {"Dimmer": 0.5}}}]}),
        json!({"id": TL, "kind": "Timeline", "cues": [], "timeline": {"length": 30_000, "next_id": 9, "tracks": [
            {"playback": 1, "clips": [{"id": 1, "start": 0, "points": [[0, 1.0], [4_000, 1.0], [6_000, 0.0]]}]},
            {"playback": 2, "clips": [{"id": 2, "start": 5_000, "points": [[0, 1.0], [15_000, 1.0]]}]}]}}),
    ];
    let look = |frames: Vec<Vec<u8>>| -> Vec<Vec<u8>> {
        frames.iter().map(|f| f[0..4].to_vec()).collect()
    };
    for t in [5.5, 7.0, 8.0, 12.0] {
        let expected = look(played(&mut engine_of(FIXTURES, all.clone()), t, 3.0));
        for from in [0.0, 25.0] {
            let got = look(jumped(&mut engine_of(FIXTURES, all.clone()), from, t, 3.0));
            close(&expected, &got, &format!("from {from} to {t}"));
        }
    }
}

/// One event of a list by hand and on a timeline: the time in ms and the cue, `None` lets it go.
type Went = (u32, Option<u32>);

/// A random show of cue lists and memories whose cues hold a fixture, its cells or both: the light of a timeline, of the same Gos by
/// hand, and of a jump. `None`: all the same.
fn lists_by_hand_differs(seed: u64) -> Option<String> {
    let d = &mut Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, Kind::Fixtures);
    let length = 12_000;
    let turns = d.one(2);
    let rounds = if turns { 3 } else { 1 };
    let white = json!({"Colour": {"r": 1.0, "g": 1.0, "b": 1.0}});
    let mut floor = json!({"id": 1, "priority": "Low", "cues": [{"number": 1, "values": {"3.1": white, "3.2": white}}, {"number": 2, "values": {}}]});
    for of in ["1", "2", "3"] {
        floor["cues"][0]["values"][of] = json!({"Dimmer": 1.0});
    }
    let options = |tracking: bool| json!({"tracking": tracking, "fader": "KillWithOff", "fire_first_cue": false, "loop": "StopOnFinal"});
    floor["list"] = options(true);
    let mut all = vec![floor];
    let mut lines: Vec<Vec<Went>> = vec![vec![(0, Some(1))]];
    // No fade ends in the tick of a Go: by hand that reads the tick before, on a timeline its own moment.
    for id in 2..=3 + d.below(3) {
        let mut cues = Vec::new();
        for number in 1..=3 {
            let mut values = serde_json::Map::new();
            for of in ["1", "2", "2.1", "2.2"] {
                if d.one(3) {
                    values.insert(of.into(), json!({"Dimmer": d.pick(&[0.0, 0.0, 0.5, 1.0])}));
                }
            }
            let mut cue = json!({"number": number, "values": values, "fade_in": d.pick(&[0.0, 1.84, 3.84, 7.84])});
            if d.one(4) {
                cue["effects"] = json!([{"shape": {"Wave": "Square"}, "attributes": ["Dimmer"],
                    "members": [d.pick(&["1", "2", "2.1"])],
                    "blend": "Over", "params": {"size": 0.5, "bpm": 0.0, "mode": "Absolute"}}]);
            }
            cues.push(cue);
        }
        all.push(json!({"id": id, "priority": d.pick(&["Normal", "High", "High"]), "release_time": d.pick(&[0.0, 1.84]),
            "list": options(true), "cues": cues}));
        let (mut at, mut events, mut on) = (d.below(8) * 500 + 25 * id, Vec::new(), false);
        for _ in 0..2 + d.below(4) {
            let off = on && d.one(3);
            events.push((at, (!off).then(|| 1 + d.below(3))));
            on = !off;
            at += 500 * (1 + d.below(5));
        }
        events.retain(|e| e.0 < length);
        lines.push(events);
    }
    let mut next = 0;
    let tracks: Vec<Json> = (lines.iter().zip(1..))
        .map(|(events, id)| {
            let cues: Vec<Json> = (events.iter())
                .map(|(time, cue)| {
                    next += 1;
                    match cue {
                        Some(n) => json!({"id": next, "time": time, "cue": f64::from(*n)}),
                        None => json!({"id": next, "time": time}),
                    }
                })
                .collect();
            json!({"playback": id, "cues": cues})
        })
        .collect();
    let tl = json!({"id": TL, "kind": "Timeline", "cues": [], "page": 20, "slot": 1,
        "timeline": {"length": length, "tracks": tracks, "at_end": if turns { "Loop" } else { "Hold" }, "next_id": 50}});
    let make = |with: Option<&Json>| {
        let patch = vec![
            json!({"id": 1, "profile": "mover", "universe": 1, "address": 1}),
            json!({"id": 2, "profile": "duo", "universe": 1, "address": 5}),
            json!({"id": 3, "profile": "bar", "universe": 1, "address": 8}),
        ];
        patched(patch, all.iter().chain(with).cloned().collect())
    };
    let out = |e: &Engine| [1, 5, 6, 7].map(|a| e.frame(1).unwrap().channel(a).unwrap());
    let (mut hand, mut clips) = (make(None), make(Some(&tl)));
    hand.tick(100.0);
    clips.tick(100.0);
    clips.timeline_play(TL, 100.0).unwrap();
    let (mut by_hand, mut seen) = (Vec::new(), Vec::new());
    for k in 0..rounds * length / 25 {
        let now = 100.0 + f64::from(k) * TICK;
        for (events, id) in lines.iter().zip(1..) {
            for (_, cue) in events.iter().filter(|e| e.0 == k * 25 % length) {
                match cue {
                    Some(n) => {
                        hand.set_fader(id, 1.0, now).unwrap();
                        hand.cuelist(
                            Some(id),
                            ListAction::Goto(CueNumber::from(f64::from(*n))),
                            now,
                        )
                        .unwrap();
                    }
                    None => hand.release_playback(id, now).unwrap(),
                }
            }
        }
        hand.tick(now);
        clips.tick(now);
        by_hand.push(out(&hand));
        seen.push(out(&clips));
    }
    for (k, got) in seen.iter().enumerate() {
        let near = &by_hand[k.saturating_sub(2)..(k + 3).min(by_hand.len())];
        for (at, got) in got.iter().enumerate() {
            let low = near.iter().map(|o| o[at]).min().unwrap().saturating_sub(8);
            let high = near.iter().map(|o| o[at]).max().unwrap().saturating_add(8);
            if !(low..=high).contains(got) {
                return Some(format!(
                    "at {}: by hand {:?}, timeline {:?}",
                    k * 25,
                    by_hand[k],
                    seen[k]
                ));
            }
        }
    }
    let k = d.below(length / 25);
    let mut jump = make(Some(&tl));
    jump.tick(100.0);
    jump.timeline_play(TL, 100.0).unwrap();
    jump.timeline_seek(TL, f64::from(k) * TICK, 100.0).unwrap();
    jump.tick(100.0);
    let (a, b) = (seen[k as usize], out(&jump));
    let same = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    (!same).then(|| format!("to {}: played {a:?}, jumped {b:?}", k * 25))
}

/// The third review of #683: a list that holds a whole fixture takes one of its cells over as by hand. `GO_SHOWS` plays more.
#[test]
fn eng_33_random_lists_give_the_light_of_the_same_gos_by_hand() {
    let shows = std::env::var("GO_SHOWS").map_or(100, |s| s.parse().unwrap());
    let wrong: Vec<_> = (1..=shows)
        .filter_map(|s| lists_by_hand_differs(s).map(|w| (s, w)))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {shows} shows differ: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(5)]
    );
}
