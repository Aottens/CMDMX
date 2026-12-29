//! Move In Dark (MID-01): `specs/modules/cuelists.md` CUE-75..78 and `showfile.md` SHW-35. What
//! reaches the frame is also in the scenarios `tests/scenarios/CUE-76-*.json`; these tests cover
//! the options, the live `mid_moving`, the programmer, Stop, Back, kills and the show file.
//!
//! API these tests fix:
//! - `playback::MoveInDark { Off, Early, Late }` (default `Off`) and `ListOptions { move_in_dark,
//!   mid_delay: f32 (default 1.0), mid_fade: f32 (default 2.0), .. }`; the three keys are left out
//!   of the show file at their defaults. `change_playback` refuses a delay or fade outside 0–60 s.
//! - `playback::Mid { List, Never }` (default `List`), `Cue.mid`, left out at `List`;
//!   `CueChange.mid: Option<Mid>` sets it.
//! - `ListLive.mid_moving: u32`: fixtures whose move in the dark is decided and not finished (its
//!   delay counts).
//! - Timing: a cue's move is decided in the tick its transition completes (the dark check reads
//!   that tick's output), and fades from `completion + mid_delay` over `mid_fade` in list time.
//! - `SCHEMA_VERSION` 19 with the step "18 -> 19".

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::patch::Fixture;
use cmdmx_core::playback::{
    Cue, CueChange, CueNumber, ListAction, ListOptions, LoopAction, Mid, MoveInDark, Playback,
    PlaybackChange, Values,
};
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use common::dmx;
use serde_json::json;

const TICK: f64 = 0.025;

// DMX addresses: spot 1 Dimmer 1, Pan 2, Tilt 3; spot 2 Dimmer 4, Pan 5, Tilt 6; par 3 on 7;
// RGB par 4 Red 8, Green 9, Blue 10.
const D1: u16 = 1;
const P1: u16 = 2;
const D2: u16 = 4;
const P2: u16 = 5;
const RED: u16 = 8;

// ---- rig -------------------------------------------------------------------------------------

fn attr(name: &str, group: AttributeGroup, kind: AttributeKind, channel: u16) -> AttributeDef {
    AttributeDef::new(name, group, kind, channel)
}

fn fixture(id: u32, profile: &str, address: u16) -> Fixture {
    Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        frozen_cells: Default::default(),
        place: None,
        uuid: None,
        id,
        number: 0,
        name: String::new(),
        handle: None,
        profile: profile.into(),
        mode: None,
        universe: 1,
        address,
    }
}

/// Two spots (1, 2: Dimmer, Pan, Tilt), a one-channel par (3) and an RGB par without a dimmer (4).
fn rig() -> Engine {
    use AttributeGroup::*;
    use AttributeKind::*;
    let mut e = Engine::new(Settings::default());
    e.add_profile(
        "spot",
        Profile::from_attributes(vec![
            attr("Dimmer", I, Htp, 1),
            attr("Pan", P, Ltp, 2),
            attr("Tilt", P, Ltp, 3),
        ]),
    )
    .unwrap();
    e.add_profile(
        "par",
        Profile::from_attributes(vec![attr("Dimmer", I, Htp, 1)]),
    )
    .unwrap();
    e.add_profile(
        "rgb",
        Profile::from_attributes(vec![
            attr("Red", C, Ltp, 1),
            attr("Green", C, Ltp, 2),
            attr("Blue", C, Ltp, 3),
        ]),
    )
    .unwrap();
    e.patch(fixture(1, "spot", 1)).unwrap();
    e.patch(fixture(2, "spot", 4)).unwrap();
    e.patch(fixture(3, "par", 7)).unwrap();
    e.patch(fixture(4, "rgb", 8)).unwrap();
    e
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

fn cue(n: f64, entries: &[(u32, &str, f32)]) -> Cue {
    let mut v: Values = BTreeMap::new();
    for (id, name, level) in entries {
        v.entry((*id).into())
            .or_default()
            .insert((*name).to_string(), (*level).into());
    }
    Cue {
        number: q(n),
        ..Cue::new(v)
    }
}

fn faded(mut c: Cue, fade: f32) -> Cue {
    c.fade_in = fade;
    c
}

fn spots(dimmer: f32, pan: Option<f32>) -> Vec<(u32, &'static str, f32)> {
    let mut v = vec![(1, "Dimmer", dimmer), (2, "Dimmer", dimmer)];
    if let Some(pan) = pan {
        v.extend([(1, "Pan", pan), (2, "Pan", pan)]);
    }
    v
}

/// Q1 spots lit at Pan 0, Q2 spots dark, Q2.5 only the par, Q3 spots lit at Pan 1 over 2 s.
fn church_cues() -> Vec<Cue> {
    vec![
        cue(1.0, &spots(1.0, Some(0.0))),
        cue(2.0, &spots(0.0, None)),
        cue(2.5, &[(3, "Dimmer", 1.0)]),
        faded(cue(3.0, &spots(1.0, Some(1.0))), 2.0),
    ]
}

fn options(mid: MoveInDark) -> ListOptions {
    ListOptions {
        move_in_dark: mid,
        ..ListOptions::default()
    }
}

/// An engine with list 1 on 1.1 and a tick clock on the 25 ms grid.
struct Run {
    e: Engine,
    /// Index of the next tick.
    next: u64,
}

impl Run {
    fn new(cues: Vec<Cue>, list: ListOptions) -> Run {
        let mut e = rig();
        e.add_playback(Playback {
            cues,
            list,
            ..Playback::new(1, 1, 1, Values::new())
        });
        Run { e, next: 0 }
    }

    /// The church list with `mid`, fired at t = 0 (Q1 on stage).
    fn church(mid: MoveInDark) -> Run {
        let mut r = Run::new(church_cues(), options(mid));
        r.fader(0.0, 1.0);
        r
    }

    /// Tick every grid point up to and including `t`.
    fn to(&mut self, t: f64) {
        while self.next as f64 * TICK <= t + 1e-9 {
            self.e.tick(self.next as f64 * TICK);
            self.next += 1;
        }
    }

    /// Tick up to just before `t`, then `f` at `t`, then the tick at `t`.
    fn at(&mut self, t: f64, f: impl FnOnce(&mut Engine)) {
        while (self.next as f64 * TICK) < t - 1e-9 {
            self.e.tick(self.next as f64 * TICK);
            self.next += 1;
        }
        f(&mut self.e);
        self.to(t);
    }

    fn act(&mut self, t: f64, action: ListAction) {
        self.at(t, |e| e.cuelist(Some(1), action, t).unwrap());
    }

    fn go(&mut self, t: f64) {
        self.act(t, ListAction::Go);
    }

    fn fader(&mut self, t: f64, level: f32) {
        self.at(t, |e| e.set_fader(1, level, t).unwrap());
    }

    /// The DMX value of `address` at `t`.
    fn dmx(&mut self, t: f64, address: u16) -> u8 {
        self.to(t);
        dmx(&self.e, address)
    }

    fn moving(&mut self, t: f64) -> u32 {
        self.to(t);
        self.e.list_live(1).unwrap().mid_moving
    }
}

/// Selection and programmer hold exactly `fixture` `attribute` at `level`.
fn program(e: &mut Engine, fixture: u32, attribute: &str, level: f32) {
    e.clear_selection();
    e.clear();
    common::select(e, &[fixture]);
    e.set_programmer_value(fixture, attribute, level).unwrap();
}

fn clear(e: &mut Engine) {
    e.clear_selection();
    e.clear();
}

fn meta() -> Meta {
    Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    }
}

// ---- CUE-75: the setting ---------------------------------------------------------------------

#[test]
fn cue_75_defaults_are_off_one_second_two_seconds_and_list() {
    let list = ListOptions::default();
    assert_eq!(list.move_in_dark, MoveInDark::Off);
    assert_eq!(list.mid_delay, 1.0);
    assert_eq!(list.mid_fade, 2.0);
    assert_eq!(Cue::new(Values::new()).mid, Mid::List);
}

#[test]
fn cue_75_off_moves_nothing_in_the_dark() {
    let mut r = Run::church(MoveInDark::Off);
    r.go(1.0);
    assert_eq!(r.dmx(1.5, D1), 0, "Q2 is dark");
    assert_eq!(r.dmx(5.0, P1), 0, "Off: still at Q1's Pan");
    assert_eq!(r.moving(5.0), 0);
    // Q3 then fades Pan with the intensity (CUE-13 as always).
    r.act(6.0, ListAction::Goto(q(3.0)));
    assert_eq!(r.dmx(7.0, P1), 128);
    assert_eq!(r.dmx(7.0, D1), 128);
}

/// MID-02 run: the warning the app shows names Move in dark's own range, not the cue times' 0–600 s.
#[test]
fn cue_79_a_refused_mid_time_names_its_0_to_60_range() {
    let mut e = rig();
    e.add_playback(Playback {
        cues: church_cues(),
        ..Playback::new(1, 1, 1, Values::new())
    });
    let change = PlaybackChange {
        list: Some(ListOptions {
            mid_fade: 61.0,
            ..ListOptions::default()
        }),
        ..PlaybackChange::default()
    };
    let error = e.change_playback(1, &change).unwrap_err().to_string();
    assert_eq!(error, "invalid Move in dark time 61 (expected 0 to 60 s)");
}

#[test]
fn cue_75_delay_and_fade_outside_0_to_60_are_refused_and_change_nothing() {
    let mut e = rig();
    e.add_playback(Playback {
        cues: church_cues(),
        ..Playback::new(1, 1, 1, Values::new())
    });
    for (delay, fade) in [(61.0, 2.0), (-0.1, 2.0), (1.0, 60.5), (1.0, -1.0)] {
        let change = PlaybackChange {
            list: Some(ListOptions {
                move_in_dark: MoveInDark::Early,
                mid_delay: delay,
                mid_fade: fade,
                ..ListOptions::default()
            }),
            ..PlaybackChange::default()
        };
        assert!(e.change_playback(1, &change).is_err(), "{delay} {fade}");
        assert_eq!(e.playback(1).unwrap().list, ListOptions::default());
    }
    let ok = ListOptions {
        move_in_dark: MoveInDark::Late,
        mid_delay: 0.0,
        mid_fade: 60.0,
        ..ListOptions::default()
    };
    let change = PlaybackChange {
        list: Some(ok.clone()),
        ..PlaybackChange::default()
    };
    e.change_playback(1, &change).unwrap();
    assert_eq!(e.playback(1).unwrap().list, ok);
}

#[test]
fn cue_75_change_cue_sets_mid() {
    let mut e = rig();
    e.add_playback(Playback {
        cues: church_cues(),
        ..Playback::new(1, 1, 1, Values::new())
    });
    let change = CueChange {
        mid: Some(Mid::Never),
        ..CueChange::default()
    };
    e.change_cue(1, q(2.0), &change).unwrap();
    let p = e.playback(1).unwrap();
    assert_eq!(p.cues[1].mid, Mid::Never);
    assert_eq!(p.cues[0].mid, Mid::List);
}

#[test]
fn cue_75_switching_on_applies_from_the_next_cue_that_completes() {
    let mut r = Run::church(MoveInDark::Off);
    r.go(1.0);
    // Q2 has completed with the option off; switching on now moves nothing while Q2 is current.
    r.at(2.0, |e| {
        let change = PlaybackChange {
            list: Some(options(MoveInDark::Early)),
            ..PlaybackChange::default()
        };
        e.change_playback(1, &change).unwrap();
    });
    assert_eq!(r.dmx(6.0, P1), 0);
    assert_eq!(r.moving(6.0), 0);
    // Q2.5 completes at 7 with Early: the spots (still dark) move from 8 over 2 s.
    r.go(7.0);
    assert_eq!(r.dmx(8.0, P1), 0);
    assert_eq!(r.dmx(9.0, P1), 128);
    assert_eq!(r.dmx(10.0, P1), 255);
}

#[test]
fn cue_75_mid_never_moves_nothing_while_that_cue_is_current() {
    let mut cues = church_cues();
    cues[1].mid = Mid::Never;
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(5.0, P1), 0);
    assert_eq!(r.moving(5.0), 0);
    // Early waits for the next cue that allows it: Q2.5.
    r.go(6.0);
    assert_eq!(r.dmx(8.0, P1), 128);
    assert_eq!(r.dmx(9.0, P1), 255);
}

// ---- CUE-76: when a fixture moves ------------------------------------------------------------

#[test]
fn cue_76_early_moves_after_the_cue_completes_plus_the_delay_over_the_fade() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    assert_eq!(r.dmx(1.0, D1), 0);
    assert_eq!(r.dmx(2.0, P1), 0, "1 s delay");
    assert_eq!(r.dmx(3.0, P1), 128, "half of the 2 s fade");
    assert_eq!(r.dmx(3.0, P2), 128, "both spots");
    assert_eq!(r.dmx(4.0, P1), 255);
    assert_eq!(r.dmx(4.0, D1), 0, "still dark");
    // Q3 fades only the intensity.
    r.act(5.0, ListAction::Goto(q(3.0)));
    assert_eq!(r.dmx(6.0, P1), 255);
    assert_eq!(r.dmx(6.0, D1), 128);
    assert_eq!(r.dmx(7.0, D2), 255);
}

/// CUE-13 (FIX-270): the list holds a 0 stored in its first cue, so the spots are dark from there.
#[test]
fn cue_76_a_spot_stored_dark_in_the_first_cue_moves_there() {
    let cues = vec![
        cue(1.0, &spots(0.0, Some(0.0))),
        cue(2.0, &spots(1.0, Some(1.0))),
    ];
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    assert_eq!(r.dmx(1.0, P1), 0, "1 s delay");
    assert_eq!(r.dmx(2.0, P1), 128, "half of the 2 s fade");
    assert_eq!((r.dmx(3.0, P1), r.dmx(3.0, D1)), (255, 0));
}

#[test]
fn cue_76_the_list_delay_and_fade_are_used() {
    let list = ListOptions {
        move_in_dark: MoveInDark::Early,
        mid_delay: 0.5,
        mid_fade: 1.0,
        ..ListOptions::default()
    };
    let mut r = Run::new(church_cues(), list);
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(1.5, P1), 0);
    assert_eq!(r.dmx(2.0, P1), 128);
    assert_eq!(r.dmx(2.5, P1), 255);
}

#[test]
fn cue_76_the_move_waits_until_the_whole_transition_is_done() {
    let mut cues = church_cues();
    // Q2 fades the spots out over 3 s: complete at 4, the move runs 5..7.
    cues[1].fade_in = 3.0;
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(4.9, P1), 0);
    assert_eq!(r.dmx(6.0, P1), 128);
    assert_eq!(r.dmx(7.0, P1), 255);
}

#[test]
fn cue_76_late_moves_only_in_the_cue_right_before_the_target() {
    let mut r = Run::church(MoveInDark::Late);
    r.go(1.0);
    assert_eq!(r.dmx(4.0, P1), 0, "Q2.5 comes between Q2 and Q3");
    r.go(5.0);
    assert_eq!(r.dmx(6.0, P1), 0);
    assert_eq!(r.dmx(7.0, P1), 128);
    assert_eq!(r.dmx(8.0, P1), 255);
}

#[test]
fn cue_76_a_spot_lit_by_the_programmer_is_not_moved() {
    let mut r = Run::church(MoveInDark::Early);
    r.at(0.5, |e| program(e, 1, "Dimmer", 1.0));
    r.go(1.0);
    assert_eq!(r.dmx(4.0, D1), 255, "the programmer lights spot 1");
    assert_eq!(r.dmx(4.0, P1), 0, "lit: not moved");
    assert_eq!(r.dmx(4.0, P2), 255, "spot 2 is dark and moved");
    assert_eq!(r.moving(4.0), 0);
}

#[test]
fn cue_76_a_fixture_that_goes_dark_later_is_looked_at_again() {
    let mut r = Run::church(MoveInDark::Early);
    r.at(0.5, |e| program(e, 1, "Dimmer", 1.0));
    r.go(1.0);
    assert_eq!(r.dmx(4.0, P1), 0);
    // Dark from 5 while Q2 is still current: the move runs 6..8.
    r.at(5.0, clear);
    assert_eq!(r.dmx(5.5, D1), 0);
    assert_eq!(r.dmx(6.0, P1), 0);
    assert_eq!(r.dmx(7.0, P1), 128);
    assert_eq!(r.dmx(8.0, P1), 255);
}

#[test]
fn cue_76_an_rgb_par_without_a_dimmer_is_not_moved() {
    let cues = vec![
        cue(1.0, &[(4, "Red", 0.0), (3, "Dimmer", 1.0)]),
        cue(2.0, &[(3, "Dimmer", 0.0)]),
        faded(cue(3.0, &[(4, "Red", 1.0)]), 2.0),
    ];
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(
        r.dmx(5.0, RED),
        0,
        "no I attribute: its colour never comes early"
    );
    assert_eq!(r.moving(5.0), 0);
    r.go(6.0);
    assert_eq!(r.dmx(7.0, RED), 128);
}

#[test]
fn cue_76_without_a_cue_that_lights_it_nothing_moves() {
    let cues = vec![
        cue(1.0, &spots(1.0, Some(0.0))),
        cue(2.0, &spots(0.0, None)),
        cue(3.0, &[(1, "Pan", 1.0), (2, "Pan", 1.0)]),
    ];
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(5.0, P1), 0, "Q3 does not light them: no target cue");
    assert_eq!(r.moving(5.0), 0);
}

#[test]
fn cue_76_the_target_wraps_on_a_looping_list_but_not_on_stop_on_final() {
    let cues = vec![
        cue(1.0, &spots(1.0, Some(0.0))),
        cue(2.0, &[(1, "Pan", 1.0), (2, "Pan", 1.0)]),
        cue(3.0, &spots(0.0, None)),
    ];
    for (looping, moved) in [(LoopAction::Loop, true), (LoopAction::StopOnFinal, false)] {
        let list = ListOptions {
            looping,
            ..options(MoveInDark::Early)
        };
        let mut r = Run::new(cues.clone(), list);
        r.fader(0.0, 1.0);
        r.go(1.0);
        assert_eq!(r.dmx(1.0, P1), 255);
        r.go(2.0);
        // Q3 is dark; Q1 lights them at Pan 0 only when the list loops.
        let pan = r.dmx(6.0, P1);
        assert_eq!(pan, if moved { 0 } else { 255 }, "{looping:?}");
    }
}

// ---- CUE-76: the hold until m ----------------------------------------------------------------

/// Q2.5 holds the spots' Pan tracked from Q1 (`hard: None`) or hard at 0.3, and fades over 2 s.
fn hold_run(hard: Option<f32>) -> Run {
    let mut cues = church_cues();
    let mut between = vec![(3, "Dimmer", 1.0)];
    if let Some(pan) = hard {
        between.extend([(1, "Pan", pan), (2, "Pan", pan)]);
    }
    cues[2] = faded(cue(2.5, &between), 2.0);
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r
}

#[test]
fn cue_76_a_cue_in_between_after_the_move_leaves_the_moved_pan() {
    for hard in [None, Some(0.3)] {
        let mut r = hold_run(hard);
        r.go(1.0);
        assert_eq!(r.dmx(4.0, P1), 255);
        r.go(5.0);
        assert_eq!(r.dmx(6.0, P1), 255, "{hard:?}: no fade back in the dark");
        assert_eq!(r.dmx(8.0, P1), 255, "{hard:?}");
        assert_eq!(r.dmx(8.0, D1), 0);
        r.go(9.0);
        assert_eq!(
            r.dmx(10.0, P1),
            255,
            "{hard:?}: Q3 fades only the intensity"
        );
        assert_eq!(r.dmx(10.0, D1), 128);
    }
}

#[test]
fn cue_76_a_cue_in_between_during_the_move_lets_it_go_on_to_the_target() {
    for hard in [None, Some(0.3)] {
        let mut r = hold_run(hard);
        r.go(1.0);
        assert_eq!(r.dmx(3.0, P1), 128);
        r.go(3.0);
        assert_eq!(r.dmx(3.5, P1), 191, "{hard:?}: the move goes on");
        assert_eq!(r.dmx(4.0, P1), 255, "{hard:?}");
        assert_eq!(r.dmx(6.0, P1), 255, "{hard:?}");
        r.go(7.0);
        assert_eq!(r.dmx(8.0, P1), 255, "{hard:?}");
        assert_eq!(r.dmx(8.0, D1), 128);
    }
}

#[test]
fn cue_76_back_to_before_n_ends_the_hold() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    assert_eq!(r.dmx(4.0, P1), 255);
    r.act(5.0, ListAction::Back);
    // Q1 with zero times: lit at its own Pan at once (CUE-13).
    assert_eq!(r.dmx(5.0, P1), 0);
    assert_eq!(r.dmx(5.0, D1), 255);
    assert_eq!(r.moving(5.0), 0);
}

#[test]
fn cue_76_go_to_a_cue_past_the_target_ends_the_hold() {
    let mut cues = church_cues();
    cues.push(cue(4.0, &spots(1.0, Some(0.5))));
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(4.0, P1), 255);
    r.act(5.0, ListAction::Goto(q(4.0)));
    assert_eq!(r.dmx(5.0, P1), 128);
    assert_eq!(r.dmx(5.0, D1), 255);
}

#[test]
fn cue_76_a_release_ends_the_move() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    assert_eq!(r.moving(2.9), 2);
    r.act(3.0, ListAction::Release);
    // The list is off: the move ends and Pan is released to where it was before the list (PBK-20).
    assert_eq!(r.dmx(5.0, P1), 0);
    assert_eq!(r.e.list_live(1).unwrap().mid_moving, 0);
    assert_eq!(r.e.list_live(1).unwrap().current, None);
}

// ---- CUE-77: lit again before m --------------------------------------------------------------

#[test]
fn cue_77_lit_while_the_move_runs_keeps_moving() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    assert_eq!(r.dmx(3.0, P1), 128);
    r.at(3.0, |e| program(e, 1, "Dimmer", 1.0));
    assert_eq!(r.dmx(3.5, D1), 255);
    assert_eq!(r.dmx(4.0, P1), 255, "nothing is undone");
}

#[test]
fn cue_77_lit_before_the_move_starts_does_not_move_until_dark_again() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    r.at(1.5, |e| program(e, 1, "Dimmer", 1.0));
    assert_eq!(r.dmx(4.0, P1), 0, "lit in the delay: spot 1 does not move");
    assert_eq!(r.dmx(4.0, P2), 255, "spot 2 does");
    r.at(5.0, clear);
    assert_eq!(r.dmx(7.0, P1), 128, "dark again at 5: moves 6..8");
    assert_eq!(r.dmx(8.0, P1), 255);
}

#[test]
fn cue_77_go_to_the_target_during_the_move_lets_it_finish() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    r.act(3.0, ListAction::Goto(q(3.0)));
    assert_eq!(r.dmx(3.5, P1), 191);
    assert_eq!(r.dmx(4.0, P1), 255);
    assert_eq!(r.dmx(5.0, D1), 255);
}

#[test]
fn cue_77_back_during_the_move_fades_from_where_it_is() {
    let mut cues = church_cues();
    cues[0].fade_in = 2.0;
    let mut r = Run::new(cues, options(MoveInDark::Early));
    r.fader(0.0, 1.0);
    r.go(2.0);
    // The move runs 3..5. Back to Q1 at 4 (no delay, its 2 s fade): from about 128 (the last
    // output, CUE-13) to Q1's 0, so about 64 at 5, neither 255 nor 0.
    r.act(4.0, ListAction::Back);
    let half = r.dmx(5.0, P1);
    assert!((58..=70).contains(&half), "{half}");
    assert_eq!(r.dmx(6.0, P1), 0);
}

#[test]
fn cue_77_stop_pauses_the_move_with_the_list() {
    let mut r = Run::church(MoveInDark::Early);
    r.go(1.0);
    r.act(3.0, ListAction::Stop);
    assert_eq!(r.dmx(4.9, P1), 128);
    assert!(r.e.list_live(1).unwrap().paused);
    r.go(5.0);
    assert_eq!(r.dmx(5.5, P1), 191);
    assert_eq!(r.dmx(6.0, P1), 255);
}

// ---- CUE-78: tracking off and the live count -------------------------------------------------

#[test]
fn cue_78_without_tracking_a_cue_that_leaves_the_spots_out_is_dark() {
    let cues = vec![
        cue(1.0, &spots(1.0, Some(0.0))),
        cue(2.0, &[(3, "Dimmer", 1.0)]),
        faded(cue(3.0, &spots(1.0, Some(1.0))), 2.0),
    ];
    let list = ListOptions {
        tracking: false,
        ..options(MoveInDark::Early)
    };
    let mut r = Run::new(cues, list);
    r.fader(0.0, 1.0);
    r.go(1.0);
    assert_eq!(r.dmx(1.0, D1), 0);
    assert_eq!(r.dmx(3.0, P1), 128);
    assert_eq!(r.dmx(4.0, P1), 255);
    r.go(5.0);
    assert_eq!(r.dmx(6.0, P1), 255);
    assert_eq!(r.dmx(6.0, D1), 128);
}

#[test]
fn cue_78_mid_moving_counts_the_fixtures_from_the_decision_to_the_end_of_the_move() {
    let mut r = Run::church(MoveInDark::Early);
    assert_eq!(r.moving(0.5), 0);
    r.go(1.0);
    assert_eq!(r.moving(1.0), 2, "decided as Q2 completes");
    assert_eq!(r.moving(1.5), 2, "in the delay");
    assert_eq!(r.moving(3.0), 2);
    assert_eq!(r.moving(4.1), 0, "done");
    r.go(5.0);
    assert_eq!(r.moving(5.5), 0);
}

// ---- SHW-35: schema 19 -----------------------------------------------------------------------

fn mid_show() -> Engine {
    let mut e = rig();
    let mut cues = church_cues();
    cues[1].mid = Mid::Never;
    e.add_playback(Playback {
        cues,
        list: ListOptions {
            move_in_dark: MoveInDark::Late,
            mid_delay: 0.5,
            mid_fade: 3.0,
            ..ListOptions::default()
        },
        ..Playback::new(1, 1, 1, Values::new())
    });
    e.add_playback(Playback {
        cues: church_cues(),
        ..Playback::new(2, 1, 2, Values::new())
    });
    e
}

fn as_json(e: &Engine) -> serde_json::Value {
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

#[test]
fn shw_35_options_save_as_schema_19_and_round_trip() {
    let e = mid_show();
    let v = as_json(&e);
    assert_eq!(v["schema_version"], json!(SCHEMA_VERSION));
    let lists = &v["playbacks"]["playbacks"];
    let first = &lists[0];
    assert_eq!(first["list"]["move_in_dark"], json!("Late"));
    assert_eq!(first["list"]["mid_delay"], json!(0.5));
    assert_eq!(first["list"]["mid_fade"], json!(3.0));
    assert_eq!(first["cues"][1]["mid"], json!("Never"));
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.playback(1), e.playback(1));
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

#[test]
fn shw_35_the_defaults_are_left_out() {
    let v = as_json(&mid_show());
    let second = &v["playbacks"]["playbacks"][1];
    for key in ["move_in_dark", "mid_delay", "mid_fade"] {
        assert!(
            second["list"].get(key).is_none(),
            "{key}: {}",
            second["list"]
        );
    }
    for c in second["cues"].as_array().unwrap() {
        assert!(c.get("mid").is_none(), "{c}");
    }
}

#[test]
fn shw_35_a_schema_18_show_loads_with_every_list_off() {
    let mut v = as_json(&mid_show());
    v["schema_version"] = json!(18);
    let first = v["playbacks"]["playbacks"][0].as_object_mut().unwrap();
    let list = first.get_mut("list").unwrap().as_object_mut().unwrap();
    for key in ["move_in_dark", "mid_delay", "mid_fade"] {
        list.remove(key);
    }
    for c in first.get_mut("cues").unwrap().as_array_mut().unwrap() {
        c.as_object_mut().unwrap().remove("mid");
    }
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 17, "{migrations:?}");
    assert!(migrations[0].starts_with("18 -> 19"), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    for id in [1, 2] {
        let p = loaded.playback(id).unwrap();
        assert_eq!(p.list.move_in_dark, MoveInDark::Off);
        assert_eq!((p.list.mid_delay, p.list.mid_fade), (1.0, 2.0));
        assert!(p.cues.iter().all(|c| c.mid == Mid::List));
    }
}

#[test]
fn shw_35_a_newer_schema_is_refused() {
    let json = mid_show().to_show(meta()).to_json();
    let newer = json.replace(
        &format!("\"schema_version\": {SCHEMA_VERSION}"),
        &format!("\"schema_version\": {}", SCHEMA_VERSION + 1),
    );
    assert_ne!(newer, json);
    assert!(Show::from_json(&newer).is_err());
}
