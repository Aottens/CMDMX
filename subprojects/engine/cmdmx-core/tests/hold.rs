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
use common::dmx;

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
