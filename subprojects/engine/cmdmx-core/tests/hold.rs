//! ENG-28: a playback of higher priority takes the light over in its fade in and lets it go to what is below
//! (`specs/modules/engine-merge.md`; CUE-13 and PBK-47 as amended by FIX-270 and FIX-283).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::{
    Cue, CueNumber, FaderMode, Kind, ListAction, ListOptions, Playback, Priority, Track, Values,
};
use cmdmx_core::scenario::{build_engine, Scenario};
use common::dmx;
use serde_json::{json, Value};

const TICK: f64 = 0.025;
/// Par 201 of the church rig.
const PAR: u16 = 21;
const LOOK: u32 = 1;

fn at(level: f32) -> Values {
    pars(&[(201, level)])
}

fn pars(entries: &[(u32, f32)]) -> Values {
    let mut v: Values = BTreeMap::new();
    for (id, level) in entries {
        (v.entry((*id).into()).or_default()).insert("Dimmer".to_string(), (*level).into());
    }
    v
}

fn cue(n: f64, values: Values, fade_in: f32) -> Cue {
    Cue {
        number: CueNumber::new(n).unwrap(),
        fade_in,
        ..Cue::new(values)
    }
}

/// An engine and the index of its next tick on the 25 ms grid.
struct Run(Engine, u64);

impl Run {
    /// A Normal look with par 201 at `level`, up from t = 0.
    fn over(level: f32) -> Run {
        let mut e = common::church();
        e.add_playback(Playback::new(LOOK, 1, 1, at(level)));
        e.set_fader(LOOK, 1.0, 0.0).unwrap();
        let mut r = Run(e, 0);
        r.to(0.5);
        r
    }

    fn high(&mut self, id: u32, cues: Vec<Cue>) {
        self.add(Playback {
            priority: Priority::High,
            cues,
            ..Playback::new(id, 1, id as u16, Values::new())
        });
    }

    fn add(&mut self, p: Playback) {
        self.0.add_playback(p);
    }

    fn to(&mut self, t: f64) {
        while self.1 as f64 * TICK <= t + 1e-9 {
            self.0.tick(self.1 as f64 * TICK);
            self.1 += 1;
        }
    }

    /// Tick up to just before `t`, then `f`, then the tick at `t`.
    fn at(&mut self, t: f64, f: impl FnOnce(&mut Engine)) {
        self.to(t - TICK);
        f(&mut self.0);
        self.to(t);
    }

    fn fader(&mut self, t: f64, id: u32, level: f32) {
        self.at(t, |e| e.set_fader(id, level, t).unwrap());
    }

    fn act(&mut self, t: f64, id: u32, action: ListAction) {
        self.at(t, |e| e.cuelist(Some(id), action, t).unwrap());
    }

    fn release(&mut self, t: f64, id: u32) {
        self.at(t, |e| e.release_playback(id, t).unwrap());
    }

    /// Par 201 at `t` is `level` within 2 DMX steps.
    fn is(&mut self, t: f64, level: f32) {
        self.to(t);
        let (got, want) = (dmx(&self.0, PAR), level * 255.0);
        assert!(
            (f32::from(got) - want).abs() <= 2.0,
            "t {t}: {got}, wanted {want}"
        );
    }

    /// Every tick up to `t` par 201 is between `lo` and `hi`.
    fn stays(&mut self, t: f64, lo: f32, hi: f32) {
        while self.1 as f64 * TICK <= t + 1e-9 {
            let now = self.1 as f64 * TICK;
            self.to(now);
            let got = f32::from(dmx(&self.0, PAR)) / 255.0;
            assert!(got >= lo - 0.01 && got <= hi + 0.01, "t {now}: {got}");
        }
    }
}

// ---- coming in -------------------------------------------------------------------------------

#[test]
fn eng_28_a_memory_fades_from_the_look_below_to_its_level() {
    for (level, half) in [(0.2, 0.6), (0.0, 0.5), (1.0, 1.0)] {
        let mut r = Run::over(1.0);
        r.high(2, vec![cue(1.0, at(level), 4.0)]);
        r.fader(1.0, 2, 1.0);
        r.is(3.0, half);
        r.is(5.0, level);
        r.stays(6.0, level, level);
    }
}

#[test]
fn eng_28_the_hold_of_a_memory_is_its_fade_whatever_the_fader_stands_at() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.4), 4.0)]);
    r.fader(1.0, 2, 0.5);
    r.is(3.0, 0.6); // half of the way from 1 to 0.4 at half the fader
    r.is(5.0, 0.2);
}

#[test]
fn eng_28_in_its_delay_a_source_is_not_there() {
    let mut r = Run::over(1.0);
    let mut c = cue(1.0, at(0.0), 2.0);
    c.delay = 1.0;
    r.high(2, vec![c]);
    r.fader(1.0, 2, 1.0);
    r.is(1.9, 1.0);
    r.is(3.0, 0.5);
    r.is(4.0, 0.0);
}

#[test]
fn eng_28_without_a_fade_in_it_is_a_cut() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.2), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 0.2);
}

#[test]
fn eng_28_a_flash_takes_over_at_once() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.2), 4.0)]);
    r.at(1.0, |e| e.set_flash(2, true, 1.0).unwrap());
    r.is(1.0, 0.2);
}

#[test]
fn eng_28_at_equal_priority_the_highest_level_wins_as_ever() {
    let mut r = Run::over(0.5);
    r.add(Playback {
        cues: vec![cue(1.0, at(1.0), 4.0)],
        ..Playback::new(2, 1, 2, Values::new())
    });
    r.fader(1.0, 2, 1.0);
    r.is(2.0, 0.5);
    r.is(4.0, 0.75);
}

#[test]
fn eng_28_three_priorities_stack_from_the_lowest_up() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 4.0)]);
    r.add(Playback {
        priority: Priority::VeryHigh,
        cues: vec![cue(1.0, at(1.0), 4.0)],
        ..Playback::new(3, 1, 3, Values::new())
    });
    r.fader(1.0, 2, 1.0);
    r.fader(3.0, 3, 1.0);
    r.is(3.0, 0.5);
    r.is(5.0, 0.5); // High is at 0 with hold 1, VeryHigh at half
    r.is(7.0, 1.0);
}

// ---- a cue list and a chase ------------------------------------------------------------------

#[test]
fn cue_13_a_stored_0_fades_out_the_look_below_in_the_cues_time() {
    let mut r = Run::over(1.0);
    r.high(
        2,
        vec![cue(1.0, at(0.0), 5.0), cue(2.0, pars(&[(203, 1.0)]), 0.0)],
    );
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 1.0);
    let progress = r.0.list_live(2).unwrap().progress;
    assert!(progress < 0.1, "it counts in the progress: {progress}");
    r.is(3.5, 0.5);
    r.is(6.0, 0.0);
    r.stays(7.0, 0.0, 0.0);
}

#[test]
fn cue_13_a_chase_takes_over_in_its_crossfade_and_cuts_without_one() {
    for (crossfade, half) in [(0.0, 0.0), (100.0, 0.5)] {
        let mut r = Run::over(1.0);
        let mut chase = cmdmx_core::playback::ChaseOptions::default();
        (chase.bpm, chase.crossfade) = (30.0, crossfade); // a step of 2 s
        r.add(Playback {
            priority: Priority::High,
            kind: Kind::Chase,
            chase,
            cues: vec![cue(1.0, at(0.0), 9.0), cue(2.0, at(0.0), 9.0)],
            ..Playback::new(2, 1, 2, Values::new())
        });
        r.fader(1.0, 2, 1.0);
        r.is(2.0, half);
        r.is(3.5, 0.0);
    }
}

#[test]
fn cue_13_go_halfway_goes_on_from_the_hold_it_has() {
    // Q2 has the par at 0.2 over 2 s; Q1 was halfway to 0.6.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.6), 4.0), cue(2.0, at(0.2), 2.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(2.975, 0.8);
    r.act(3.0, 2, ListAction::Go);
    r.is(3.0, 0.8);
    r.is(4.0, 0.5);
    r.is(5.0, 0.2);
}

#[test]
fn cue_13_go_halfway_to_a_cue_that_drops_it_goes_dark_and_stays() {
    let mut r = Run::over(1.0);
    let mut q2 = cue(2.0, pars(&[(203, 1.0)]), 2.0);
    q2.track = Track::Block;
    r.high(2, vec![cue(1.0, at(0.8), 4.0), q2]);
    r.fader(1.0, 2, 1.0);
    r.act(3.0, 2, ListAction::Go);
    r.is(3.0, 0.9);
    r.is(4.0, 0.45);
    r.is(5.0, 0.0);
    r.stays(6.0, 0.0, 0.0);
}

// ---- changing over at one priority -----------------------------------------------------------

#[test]
fn eng_28_a_high_look_that_takes_over_from_a_high_look_never_shows_the_one_below() {
    for mode in [FaderMode::Mode0, FaderMode::Mode1] {
        let mut r = Run::over(1.0);
        for id in [2, 3] {
            let mut c = cue(1.0, at(0.0), if id == 2 { 0.0 } else { 4.0 });
            c.delay = if id == 2 { 0.0 } else { 1.0 };
            r.add(Playback {
                priority: Priority::High,
                fader_mode: mode,
                group: Some(1),
                cues: vec![c],
                ..Playback::new(id, 1, id as u16, Values::new())
            });
        }
        r.fader(1.0, 2, 1.0);
        r.is(1.0, 0.0);
        r.at(2.0, |e| e.set_fader(3, 1.0, 2.0).unwrap());
        r.stays(9.0, 0.0, 0.0);
    }
}

#[test]
fn eng_28_a_release_while_another_high_look_comes_in_does_not_show_the_one_below() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.high(3, vec![cue(1.0, at(0.0), 4.0)]);
    r.fader(1.0, 2, 1.0);
    r.fader(2.0, 3, 1.0);
    r.release(3.0, 2);
    r.stays(8.0, 0.0, 0.0);
}

#[test]
fn eng_28_a_lamp_in_hand_is_no_change_over() {
    // The par is held by hand while a High look comes in under it; let go halfway it shows the mix.
    let mut r = Run::over(1.0);
    common::select(&mut r.0, &[201]);
    r.0.set_programmer_value(201, "Dimmer", 1.0).unwrap();
    r.high(2, vec![cue(1.0, at(0.0), 4.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(2.0, 1.0);
    r.at(3.0, |e| {
        e.clear_selection();
        e.clear();
    });
    r.is(3.0, 0.5);
    r.is(5.0, 0.0);
}

// ---- letting go ------------------------------------------------------------------------------

#[test]
fn pbk_47_a_release_goes_evenly_to_the_look_below() {
    for kind in [Kind::Cues, Kind::Chase] {
        for (level, half) in [(0.2, 0.6), (1.0, 1.0), (0.0, 0.5)] {
            let mut r = Run::over(1.0);
            r.add(Playback {
                priority: Priority::High,
                kind,
                cues: vec![cue(1.0, at(level), 0.0), cue(2.0, at(level), 0.0)],
                ..Playback::new(2, 1, 2, Values::new())
            });
            r.fader(1.0, 2, 1.0);
            r.is(1.0, level);
            r.release(2.0, 2); // 2 s, the default
            r.is(3.0, half);
            r.is(4.0, 1.0);
            r.stays(5.0, 1.0, 1.0);
        }
    }
}

#[test]
fn pbk_47_a_memory_goes_evenly_to_the_look_below() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.2), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.release(2.0, 2);
    r.is(3.0, 0.6);
    r.is(4.0, 1.0);
}

#[test]
fn eng_28_a_release_halfway_the_fade_in_goes_back_from_there() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 4.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(2.975, 0.5);
    r.release(3.0, 2);
    r.is(3.0, 0.5);
    r.is(4.0, 0.75);
    r.is(5.0, 1.0);
}

#[test]
fn eng_28_a_release_with_nothing_below_falls_to_0_as_ever() {
    let mut r = Run::over(0.0);
    r.high(2, vec![cue(1.0, at(1.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.release(2.0, 2);
    r.is(3.0, 0.5);
    r.is(4.0, 0.0);
}

#[test]
fn eng_28_a_fall_does_not_hold_back_another_fall() {
    // High at 0 is let go over 2 s, and halfway the look below too: down from the level on stage, no jump.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.release(2.0, 2);
    r.release(3.0, LOOK);
    r.is(3.0, 0.5);
    r.is(4.0, 0.25);
    r.is(5.0, 0.0);
}

// ---- what stays as it was --------------------------------------------------------------------

#[test]
fn eng_28_a_list_at_fader_0_holds_nothing() {
    let mut r = Run::over(1.0);
    r.add(Playback {
        priority: Priority::High,
        list: ListOptions::default(), // KillWithOff
        cues: vec![cue(1.0, at(0.2), 0.0), cue(2.0, at(0.2), 0.0)],
        ..Playback::new(2, 1, 2, Values::new())
    });
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 0.2);
    r.fader(2.0, 2, 0.0);
    r.is(2.0, 1.0);
}

#[test]
fn eng_28_a_swop_below_silences_the_hold_above() {
    let mut r = Run::over(0.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.add(Playback::new(3, 1, 3, at(1.0)));
    r.fader(1.0, 2, 1.0);
    r.at(2.0, |e| e.set_swop(3, true, 2.0).unwrap());
    r.is(2.0, 1.0);
}

// ---- effects ---------------------------------------------------------------------------------

/// Par 201 at DMX 1: a Normal look at full, and a High playback that comes in over 4 s.
fn with_effects(below: Value, above: Value) -> Engine {
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-28",
        "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
            "name": "m", "footprint": 1, "cells": [],
            "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
        "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 } ],
        "playbacks": [
            { "id": 1, "cues": [ below ] },
            { "id": 2, "priority": "High", "cues": [ above ] },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e
}

/// A standing (0 BPM) sine on the Dimmer of par 201.
fn still(blend: &str, size: f32) -> Value {
    json!([ { "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": ["201"], "blend": blend,
        "params": { "size": size, "bpm": 0.0, "mode": "Absolute" } } ])
}

/// Par 201 before, at, halfway and after the fade in of playback 2, fired at t = 1.
fn taking_over(e: &mut Engine) -> [u8; 4] {
    let mut t = 0.0;
    let mut to = |e: &mut Engine, end: f64| {
        while t <= end + 1e-9 {
            e.tick(t);
            t += TICK;
        }
        dmx(e, 1)
    };
    let before = to(e, 0.975);
    e.set_fader(2, 1.0, 1.0).unwrap();
    [before, to(e, 1.0), to(e, 3.0), to(e, 6.0)]
}

#[test]
fn eng_28_a_dip_below_fades_out_with_its_look() {
    let dipped =
        json!({ "values": { "201": { "Dimmer": 1.0 } }, "effects": still("Multiply", 0.5) });
    let above = json!({ "values": { "201": { "Dimmer": 0.0 } }, "fade_in": 4.0 });
    let [before, start, half, end] = taking_over(&mut with_effects(dipped, above));
    assert!(before.abs_diff(128) <= 2, "{before}");
    assert!(start.abs_diff(before) <= 1, "no jump: {before} to {start}");
    assert!(half.abs_diff(before / 2) <= 2, "{half}");
    assert_eq!(end, 0);
}

#[test]
fn eng_28_an_intensity_shape_takes_over_in_the_fade_in() {
    let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let above = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let [before, start, half, end] = taking_over(&mut with_effects(look, above));
    assert_eq!(before, 255);
    assert!(start >= 253, "no cut to the shape: {start}");
    assert!(end < 200, "the shape is below the look: {end}");
    let between = (u16::from(before) + u16::from(end)) / 2;
    assert!(u16::from(half).abs_diff(between) <= 2, "{half} of {end}");
}

#[test]
fn eng_28_a_shape_only_look_and_a_high_look_change_over_without_showing_the_one_below() {
    // A High shape without a stored intensity and a High look at 0, one taking over from the other.
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let dark = json!({ "values": { "201": { "Dimmer": 0.0 } }, "fade_in": 4.0 });
    for (first, second) in [(&shape, &dark), (&dark, &shape)] {
        let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
        let scenario: Scenario = serde_json::from_value(json!({
            "spec": "ENG-28",
            "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list",
                "modes": [ { "name": "m", "footprint": 1, "cells": [], "attributes": [
                    { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
            "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 } ],
            "playbacks": [
                { "id": 1, "cues": [ look ] },
                { "id": 2, "priority": "High", "cues": [ first ] },
                { "id": 3, "priority": "High", "cues": [ second ] },
            ],
            "expect": [],
        }))
        .unwrap();
        let mut e = build_engine(&scenario).unwrap();
        e.set_fader(1, 1.0, 0.0).unwrap();
        let [before, _, _, end] = taking_over(&mut e);
        assert_eq!(before, 255);
        assert!(end < 200, "{end}");
        e.set_fader(3, 1.0, 6.025).unwrap();
        e.release_playback(2, 6.025).unwrap();
        // The shape gives the same level throughout; nothing may rise above it.
        let top = end.max(128) + 2;
        let mut t = 6.025;
        while t <= 12.0 {
            e.tick(t);
            let got = dmx(&e, 1);
            assert!(got <= top, "t {t}: {got}, at most {top}");
            t += TICK;
        }
    }
}

#[test]
fn eng_28_a_clip_a_timeline_drives_comes_in_at_hold_1() {
    // High at 40 % with a delay of 1 s and a fade in of 4 s, in a clip from 1 s on.
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-28",
        "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list",
            "modes": [ { "name": "m", "footprint": 1, "cells": [], "attributes": [
                { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
        "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 } ],
        "playbacks": [
            { "id": 1, "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "priority": "High",
              "cues": [ { "values": { "201": { "Dimmer": 0.4 } }, "delay": 1.0, "fade_in": 4.0 } ] },
            { "id": 9, "kind": "Timeline", "cues": [], "page": 20, "slot": 1, "timeline": {
                "length": 20000, "at_end": "Hold", "next_id": 2, "tracks": [ { "playback": 2,
                    "clips": [ { "id": 1, "start": 1000, "points": [[0, 1.0], [15000, 1.0]] } ],
                    "cues": [] } ] } },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.timeline_play(9, 0.0).unwrap();
    let mut t = 0.0;
    let mut at = |e: &mut Engine, end: f64| {
        while t <= end + 1e-9 {
            e.tick(t);
            t += TICK;
        }
        dmx(e, 1)
    };
    assert_eq!(at(&mut e, 1.9), 255, "in its delay it is not there");
    let half = at(&mut e, 4.0); // half of the fade: 20 %, and nothing of the look below
    assert!(half.abs_diff(51) <= 3, "{half}");
    assert!(at(&mut e, 7.0).abs_diff(102) <= 2);
}

// ---- cells, and nothing on stage -------------------------------------------------------------

#[test]
fn eng_28_cells_with_a_channel_of_their_own_are_taken_over_and_let_go() {
    let dimmer = |c: u8| json!({ "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c } ] });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-28",
        "profiles": { "bar": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
            "name": "m", "footprint": 2, "attributes": [], "cells": [ dimmer(1), dimmer(2) ] } ] } },
        "patch": [ { "id": 201, "profile": "bar", "universe": 1, "address": 1 } ],
        "playbacks": [
            { "id": 1, "cues": [ { "values": { "201.1": { "Dimmer": 1.0 }, "201.2": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "priority": "High", "release_time": 4.0,
              "cues": [ { "values": { "201.1": { "Dimmer": 0.0 } }, "fade_in": 4.0 } ] },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    let mut n = 0_u32;
    let mut to = |e: &mut Engine, end: f64| {
        while f64::from(n) * TICK <= end + 1e-9 {
            e.tick(f64::from(n) * TICK);
            n += 1;
        }
        (dmx(e, 1), dmx(e, 2))
    };
    assert_eq!(to(&mut e, 0.975), (255, 255));
    e.set_fader(2, 1.0, 1.0).unwrap();
    let (half, other) = to(&mut e, 3.0);
    assert!(half.abs_diff(128) <= 2 && other == 255, "{half}, {other}");
    assert_eq!(to(&mut e, 5.975), (0, 255));
    e.release_playback(2, 6.0).unwrap();
    let (half, other) = to(&mut e, 8.0);
    assert!(half.abs_diff(128) <= 2 && other == 255, "{half}, {other}");
    assert_eq!(to(&mut e, 11.0), (255, 255));
}

#[test]
fn eng_28_a_release_with_the_fader_at_0_moves_nothing() {
    // The fader is down already: the look below is back, and the Release must not dip it.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 1.0), cue(2.0, at(0.0), 1.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(3.0, 0.0);
    r.fader(3.5, 2, 0.0);
    r.is(3.6, 1.0);
    r.release(4.0, 2);
    r.stays(7.0, 1.0, 1.0);
}

#[test]
fn eng_28_two_looks_let_go_together_fall_in_one_line() {
    // Release all: a Normal and a High look, both at full, over 2 s.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(1.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.at(2.0, |e| {
        e.release_playback(LOOK, 2.0).unwrap();
        e.release_playback(2, 2.0).unwrap();
    });
    for (t, level) in [(2.5, 0.75), (3.0, 0.5), (3.5, 0.25), (4.0, 0.0)] {
        r.is(t, level);
    }
}

#[test]
fn eng_28_two_looks_let_go_together_fall_in_one_line_to_the_look_below() {
    // Release all over a Low look at half: High and Normal at full go in one line to it.
    let mut r = Run::over(1.0);
    r.add(Playback {
        priority: Priority::Low,
        cues: vec![cue(1.0, at(0.5), 0.0)],
        ..Playback::new(3, 1, 3, Values::new())
    });
    r.high(2, vec![cue(1.0, at(1.0), 0.0)]);
    r.fader(1.0, 3, 1.0);
    r.fader(1.0, 2, 1.0);
    r.at(2.0, |e| {
        e.release_playback(LOOK, 2.0).unwrap();
        e.release_playback(2, 2.0).unwrap();
    });
    for (t, level) in [(2.5, 0.875), (3.0, 0.75), (3.5, 0.625), (4.0, 0.5)] {
        r.is(t, level);
    }
    r.stays(5.0, 0.5, 0.5);
}

#[test]
fn eng_28_a_fall_that_starts_over_another_fall_never_lifts_the_light() {
    // The High look is let go 1 s after the Normal one, over nothing.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(1.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.release(2.0, LOOK);
    r.release(3.0, 2);
    let mut last = f32::from(dmx(&r.0, PAR)) / 255.0;
    for k in 121..=220 {
        r.to(f64::from(k) * TICK);
        let got = f32::from(dmx(&r.0, PAR)) / 255.0;
        assert!(
            got <= last && last - got <= 0.03,
            "tick {k}: {last} to {got}"
        );
        last = got;
    }
    assert_eq!(last, 0.0);
}

/// A Normal look at 80 %, a second one at 40 % that lets go over `below` seconds and a High look
/// at `level`, both released at t = 2.
fn two_released_over_a_standing_one(level: f32, below: f32) -> Run {
    let mut r = Run::over(0.8);
    r.add(Playback {
        release_time: Some(below),
        cues: vec![cue(1.0, at(0.4), 0.0)],
        ..Playback::new(3, 1, 3, Values::new())
    });
    r.high(2, vec![cue(1.0, at(level), 0.0)]);
    r.fader(1.0, 3, 1.0);
    r.fader(1.0, 2, 1.0);
    r.is(1.975, level);
    r.at(2.0, |e| {
        e.release_playback(3, 2.0).unwrap();
        e.release_playback(2, 2.0).unwrap();
    });
    r
}

#[test]
fn eng_28_a_fall_under_a_standing_look_does_not_weaken_a_higher_fall() {
    // The High look goes over 2 s from `level` to the standing 80 %: its own level and hold fall
    // evenly, and the 40 % falling below never shows. One straight line, q of the way at t.
    for (level, below) in [(0.8, 2.0), (0.0, 2.0), (0.3, 8.0)] {
        let mut r = two_released_over_a_standing_one(level, below);
        for k in 80..=200 {
            let t = f64::from(k) * TICK;
            let q = (((t - 2.0) / 2.0) as f32).min(1.0);
            r.is(t, level + q * (0.8 - level));
        }
    }
}

/// A Normal and a VeryHigh look at full, and a High memory or cue list at full with a 4 s fade in.
fn three(list: bool, very_high_fade: f32) -> Run {
    let mut r = Run::over(1.0);
    r.add(Playback {
        priority: Priority::VeryHigh,
        cues: vec![cue(1.0, at(1.0), very_high_fade)],
        ..Playback::new(3, 1, 3, Values::new())
    });
    let mut cues = vec![cue(1.0, at(1.0), 4.0)];
    if list {
        cues.push(cue(2.0, at(1.0), 4.0));
    }
    r.high(2, cues);
    r
}

#[test]
fn eng_28_a_look_under_a_half_faded_higher_priority_makes_no_step() {
    for list in [false, true] {
        // The higher one is halfway in.
        let mut r = three(list, 4.0);
        r.fader(1.0, 3, 1.0);
        r.fader(3.0, 2, 1.0);
        r.stays(8.0, 1.0, 1.0);
        // The higher one is halfway out (2 s).
        let mut r = three(list, 0.0);
        r.fader(1.0, 3, 1.0);
        r.release(2.0, 3);
        r.fader(3.0, 2, 1.0);
        r.stays(8.0, 1.0, 1.0);
    }
}

#[test]
fn eng_28_a_look_that_comes_in_hidden_keeps_the_one_below_hidden() {
    // VeryHigh at 0 % is fully in; High at 0 % comes in under it, and VeryHigh is let go meanwhile.
    for list in [false, true] {
        let mut r = Run::over(1.0);
        r.add(Playback {
            priority: Priority::VeryHigh,
            cues: vec![cue(1.0, at(0.0), 0.0)],
            ..Playback::new(3, 1, 3, Values::new())
        });
        let mut cues = vec![cue(1.0, at(0.0), 4.0)];
        if list {
            cues.push(cue(2.0, at(0.0), 4.0));
        }
        r.high(2, cues);
        r.fader(1.0, 3, 1.0);
        r.fader(2.0, 2, 1.0);
        r.release(3.0, 3);
        r.stays(8.0, 0.0, 0.0);
    }
}

// ---- one release after the other ---------------------------------------------------------------

/// Every tick from now to `t` par 201 moves at most `step` (0..=1) from the tick before.
fn no_step(r: &mut Run, t: f64, step: f32, what: &str) {
    let mut last = f32::from(dmx(&r.0, PAR));
    while r.1 as f64 * TICK <= t + 1e-9 {
        let now = r.1 as f64 * TICK;
        r.to(now);
        let got = f32::from(dmx(&r.0, PAR));
        assert!(
            (got - last).abs() <= step * 255.0 + 1.0,
            "{what}, t {now}: {last} to {got}"
        );
        last = got;
    }
}

#[test]
fn eng_28_a_look_let_go_under_a_falling_one_goes_on_from_the_stage() {
    // The higher look is falling (2 s) when the lower one is let go too: no drop at that moment.
    for (low, high) in [(0.5, 1.0), (0.6, 0.8), (0.3, 0.5), (1.0, 0.0), (0.5, 0.0)] {
        for list in [false, true] {
            let mut r = Run::over(low);
            let mut cues = vec![cue(1.0, at(high), 0.0)];
            if list {
                cues.push(cue(2.0, at(high), 0.0));
            }
            r.high(2, cues);
            r.fader(1.0, 2, 1.0);
            r.release(2.0, 2);
            r.to(2.975);
            r.at(3.0, |e| e.release_playback(LOOK, 3.0).unwrap());
            let mut again = Run::over(low);
            again.high(2, vec![cue(1.0, at(high), 0.0)]);
            again.fader(1.0, 2, 1.0);
            again.release(2.0, 2);
            again.to(3.0);
            let (got, want) = (dmx(&r.0, PAR), dmx(&again.0, PAR));
            assert!(got.abs_diff(want) <= 2, "{low}/{high}: {got}, was {want}");
            no_step(&mut r, 6.0, 0.03, &format!("{low}/{high}, list {list}"));
            r.is(6.0, 0.0);
        }
    }
}

#[test]
fn eng_28_a_look_let_go_between_a_fall_and_a_fade_in_makes_no_step() {
    // High at 0 % falls, VeryHigh at 0 % comes in over it, and the Normal look is let go meanwhile.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.add(Playback {
        priority: Priority::VeryHigh,
        cues: vec![cue(1.0, at(0.0), 4.0)],
        ..Playback::new(3, 1, 3, Values::new())
    });
    r.fader(1.0, 2, 1.0);
    r.release(2.0, 2);
    r.fader(2.25, 3, 1.0);
    r.to(2.475);
    let before = dmx(&r.0, PAR);
    r.release(2.5, LOOK);
    let after = dmx(&r.0, PAR);
    assert!(after.abs_diff(before) <= 8, "{before} to {after}");
    no_step(&mut r, 7.0, 0.03, "after the release");
    r.is(7.0, 0.0);
}
