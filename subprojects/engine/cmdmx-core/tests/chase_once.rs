//! Chases that run once (P2-06, CYC-02): `specs/modules/cuelists.md` CUE-80, and SHW-37's chase
//! side. Effects on chase steps (CUE-81) are the scenarios `tests/scenarios/CUE-81-*.json`.
//!
//! API under test (CYC-02):
//! - `LoopAction::Release` (serde `"Release"`), for chases only: the chase runs one round as
//!   `StopOnFinal` does (CUE-30) and, when the last step's time is up, is released as a Release
//!   would release it (CUE-17, 32), over its release time. A cue list refuses it.
//! - Go on a `StopOnFinal` chase that has ended its round starts a new round from its first step
//!   (the last for `Backward`), as a fire does (CUE-28).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::{
    ChaseOptions, Cue, CueNumber, Direction, Kind, ListAction, ListOptions, LoopAction, Playback,
    PlaybackChange, Values,
};
use cmdmx_core::show::{Meta, Show};

const TICK: f64 = 0.025;

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// `n` steps, step k = par 200 + k at full (DMX 20 + k).
fn steps(n: u32) -> Vec<Cue> {
    (1..=n)
        .map(|k| {
            let mut values = Values::new();
            values
                .entry((200 + k).into())
                .or_default()
                .insert("Dimmer".to_string(), 1.0.into());
            Cue {
                number: q(f64::from(k)),
                ..Cue::new(values)
            }
        })
        .collect()
}

fn opts(bpm: f32, direction: Direction, looping: LoopAction) -> ChaseOptions {
    ChaseOptions {
        bpm,
        direction,
        looping,
        ..ChaseOptions::default()
    }
}

fn chase(n: u32, chase: ChaseOptions) -> Engine {
    let mut e = common::church();
    e.add_playback(Playback {
        kind: Kind::Chase,
        chase,
        cues: steps(n),
        ..Playback::new(1, 1, 1, Values::new())
    });
    e
}

/// Tick from `from` to `to` (inclusive) on the 25 ms grid.
fn run(e: &mut Engine, from: f64, to: f64) {
    let mut i = (from / TICK).round() as u64;
    loop {
        let t = i as f64 * TICK;
        if t > to + 1e-9 {
            break;
        }
        e.tick(t);
        i += 1;
    }
}

fn act(e: &mut Engine, action: ListAction, now: f64) {
    e.cuelist(Some(1), action, now).unwrap();
    e.tick(now);
}

fn step(e: &Engine) -> Option<f64> {
    e.list_live(1).unwrap().current.map(CueNumber::as_f64)
}

/// The steps a chase shows, one entry per change, from `from` to `to`.
fn shown(e: &mut Engine, from: f64, to: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut i = (from / TICK).round() as u64;
    loop {
        let t = i as f64 * TICK;
        if t > to + 1e-9 {
            break;
        }
        e.tick(t);
        if let Some(s) = step(e) {
            if out.last() != Some(&s) {
                out.push(s);
            }
        }
        i += 1;
    }
    out
}

/// A `Release` chase of `n` steps at 60 BPM whose release takes `release` seconds.
fn once(n: u32, direction: Direction, release: f32) -> Engine {
    let mut e = chase(n, opts(60.0, direction, LoopAction::Release));
    e.change_playback(
        1,
        &PlaybackChange {
            release_time: Some(Some(release)),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e
}

fn active(e: &Engine) -> bool {
    e.playback_state(1).is_some_and(|s| s.is_active())
}

fn dmx(e: &Engine, address: u16) -> u8 {
    common::dmx(e, address)
}

fn meta() -> Meta {
    Meta {
        name: "Chase once".into(),
        created: "2026-12-07T09:00:00Z".into(),
        modified: "2026-12-07T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

// ---------- CUE-80: a chase that runs once ----------

#[test]
fn cue_80_a_release_chase_fired_by_go_runs_one_round_and_goes() {
    let mut e = once(4, Direction::Forward, 0.0);
    act(&mut e, ListAction::Go, 0.0);
    assert!(active(&e));
    assert_eq!(shown(&mut e, 0.0, 3.9), vec![1.0, 2.0, 3.0, 4.0]);
    assert!(active(&e), "the fourth step runs its whole time");
    run(&mut e, 3.925, 4.1);
    assert!(!active(&e), "released after its fourth step");
    assert_eq!([21, 22, 23, 24].map(|a| dmx(&e, a)), [0; 4]);
    run(&mut e, 4.125, 6.0);
    assert!(!active(&e), "it does not come back");
    // Go fires it again from its first step.
    act(&mut e, ListAction::Go, 6.0);
    assert!(active(&e));
    assert_eq!(step(&e), Some(1.0));
}

#[test]
fn cue_80_a_release_chase_goes_over_its_release_time() {
    // Fired by its fader this time: Go at fader 0 runs with HTP out (CUE-31).
    let mut e = once(4, Direction::Forward, 1.0);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 4.5);
    let half = dmx(&e, 24);
    assert!((60..=200).contains(&half), "fading out: {half}");
    run(&mut e, 4.525, 5.2);
    assert_eq!(dmx(&e, 24), 0);
    assert!(!active(&e));
}

#[test]
fn cue_80_a_release_chase_backward_runs_from_the_last_step_once() {
    let mut e = once(3, Direction::Backward, 0.0);
    act(&mut e, ListAction::Go, 0.0);
    assert_eq!(shown(&mut e, 0.0, 2.9), vec![3.0, 2.0, 1.0]);
    run(&mut e, 2.925, 3.1);
    assert!(!active(&e));
}

#[test]
fn cue_80_go_on_an_ended_stop_on_final_chase_starts_a_new_round() {
    let mut e = chase(3, opts(120.0, Direction::Forward, LoopAction::StopOnFinal));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 2.0);
    assert_eq!(step(&e), Some(3.0), "the round ended on its last step");
    assert_eq!(e.list_live(1).unwrap().next, None);
    act(&mut e, ListAction::Go, 2.0);
    assert_eq!(step(&e), Some(1.0), "Go starts a new round");
    assert_eq!(shown(&mut e, 2.025, 4.0), vec![1.0, 2.0, 3.0]);
    assert_eq!(step(&e), Some(3.0), "and stops on its last step again");
}

#[test]
fn cue_80_go_on_an_ended_backward_chase_starts_from_its_last_step() {
    let mut e = chase(3, opts(120.0, Direction::Backward, LoopAction::StopOnFinal));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 2.0);
    assert_eq!(step(&e), Some(1.0));
    act(&mut e, ListAction::Go, 2.0);
    assert_eq!(step(&e), Some(3.0));
}

#[test]
fn cue_80_go_mid_round_still_starts_the_next_step() {
    let mut e = chase(3, opts(60.0, Direction::Forward, LoopAction::StopOnFinal));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    act(&mut e, ListAction::Go, 0.5);
    assert_eq!(step(&e), Some(2.0));
}

#[test]
fn cue_80_a_cue_list_refuses_release() {
    let mut e = common::church();
    e.add_playback(Playback::new(1, 1, 1, steps(1).remove(0).values));
    let refused = e.change_playback(
        1,
        &PlaybackChange {
            list: Some(ListOptions {
                looping: LoopAction::Release,
                ..ListOptions::default()
            }),
            ..PlaybackChange::default()
        },
    );
    assert!(refused.is_err(), "Release is a chase's loop only");
    assert_eq!(e.playback(1).unwrap().list.looping, LoopAction::StopOnFinal);
}

#[test]
fn shw_37_a_release_chase_round_trips() {
    let e = chase(4, opts(60.0, Direction::Forward, LoopAction::Release));
    let json = e.to_show(meta()).to_json();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        v["playbacks"]["playbacks"][0]["chase"]["loop"],
        serde_json::json!("Release")
    );
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        loaded.playback(1).unwrap().chase.looping,
        LoopAction::Release
    );
    assert_eq!(loaded.to_show(meta()).to_json(), json);
}

// ---------- CUE-66 on a chase that has ended its round (FIX-19) ----------

fn direction(e: &Engine) -> Direction {
    e.playback(1).unwrap().chase.direction
}

/// A four-step one-round chase at 60 BPM, fired by Go and standing on its end at 3.5 s, where
/// `next` is `None`: `StopOnFinal` and `Release` (whose last step runs its whole time).
fn at_the_end(direction: Direction) -> [Engine; 2] {
    [
        chase(4, opts(60.0, direction, LoopAction::StopOnFinal)),
        once(4, direction, 0.0),
    ]
    .map(|mut e| {
        act(&mut e, ListAction::Go, 0.0);
        run(&mut e, 0.025, 3.5);
        assert_eq!(
            e.list_live(1).unwrap().next,
            None,
            "the round is at its end"
        );
        e
    })
}

#[test]
fn cue_66_back_on_an_ended_forward_chase_steps_back_and_sets_backward() {
    for mut e in at_the_end(Direction::Forward) {
        assert_eq!(step(&e), Some(4.0));
        act(&mut e, ListAction::Back, 3.5);
        assert_eq!(step(&e), Some(3.0));
        assert_eq!(direction(&e), Direction::Backward, "Back sets Backward");
    }
}

#[test]
fn cue_66_back_on_a_backward_chase_at_its_end_is_refused() {
    for e in at_the_end(Direction::Backward).iter_mut() {
        assert_eq!(step(e), Some(1.0));
        assert!(
            e.cuelist(Some(1), ListAction::Back, 3.5).is_err(),
            "Q1 is the first cue"
        );
        e.tick(3.5);
        assert_eq!(step(e), Some(1.0), "TTN-03: Back never steps up");
        assert_eq!(direction(e), Direction::Backward);
    }
}
