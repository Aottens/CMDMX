//! Spreads over the members (P2-09): `specs/modules/effects.md` FX-76..81 and `showfile.md`
//! SHW-40. FX-80's byte check of every older scenario is `tests/fx_67_golden.rs`
//! (`fx_80_golden.txt`), its allocation check `tests/fx_spreads_alloc.rs`.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `Params.size_to: f32` (a fraction, 0..=2, default 1.0) and `Params.speed_to: f32` (0.25..=4,
//!   default 1.0): the factor at the last position, the first being 1. Saved and sent only when
//!   not 1.0, so an older show saves the bytes it saved before.
//! - `Beats::{Count(f32), Spread, Steps}`, serde a number, `"Spread"` or `"Steps"`;
//!   `Params.beats: Beats` (default `Count(1.0)`); `EffectSet::Beats(Beats)`,
//!   `EffectSet::SizeTo(f32)` (`"size_to"`), `EffectSet::SpeedTo(f32)` (`"speed_to"`).
//! - `Entry::cycle_beats(&self, p: &Params) -> f32`: the beats a cycle lasts with `p` on this
//!   entry's positions and steps (FX-78).
//! - `Engine::effect_member_theta(EntryId, member: usize) -> Option<f64>`: the clock member
//!   `member` (an index into `members`) runs on: its own (FX-77) or the entry's.
//! - The effect wheels (FX-17) end with `"Size →"` and `"Speed →"` (FX-81).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{
    Beats, EffectApply, EffectSet, Entry, EntryId, Params, Shape, Stack, StepsOp, Wave,
};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::playback::{CueNumber, ListAction, PlaybackRecord};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Resolution::Coarse;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::undo::History;
use common::{church, dmx, select};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;

fn entry(e: &Engine, id: EntryId) -> &Entry {
    e.effects().iter().find(|x| x.id == id).unwrap()
}

fn params(e: &Engine, id: EntryId) -> Params {
    entry(e, id).params
}

fn beats(e: &Engine, id: EntryId) -> f32 {
    let x = entry(e, id);
    x.cycle_beats(&x.params)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn member_theta(e: &Engine, id: EntryId, i: usize) -> f64 {
    e.effect_member_theta(id, i).unwrap()
}

/// Tick from `from` (exclusive) to `to` (inclusive) in TICK steps, ending exactly on `to`.
fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

/// DMX of pars 201.. (addresses 21..) for `n` pars.
fn pars(e: &Engine, n: u16) -> Vec<u8> {
    (21..21 + n).map(|a| dmx(e, a)).collect()
}

fn assert_pars(e: &Engine, expected: &[u8]) {
    let got = pars(e, expected.len() as u16);
    let near = got.iter().zip(expected).all(|(g, x)| g.abs_diff(*x) <= 1);
    assert!(near, "pars: expected {expected:?}, got {got:?}");
}

/// A `RampUp` on the dimmers of `ids`: absolute (FX-05 on Htp), size 1, 60 BPM, spread 0, so a
/// member's output is 1 − size · (1 − frac θ) and θ grows by 1 a second.
fn ramp(e: &mut Engine, ids: &[FixtureId]) -> EntryId {
    select(e, ids);
    let id = e
        .effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::RampUp),
            attribute: None,
        })
        .unwrap();
    for set in [
        EffectSet::Size(1.0),
        EffectSet::Bpm(60.0),
        EffectSet::Spread(0.0),
    ] {
        e.effect_set(set).unwrap();
    }
    id
}

fn set(e: &mut Engine, sets: impl IntoIterator<Item = EffectSet>) {
    for s in sets {
        e.effect_set(s).unwrap();
    }
}

fn palette(id: u32, number: u32) -> Palette {
    Palette {
        id,
        number,
        window: Window::Beams,
        handle: u16::try_from(number).unwrap(),
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: Vec::new(),
    }
}

/// A `Steps` entry on Dimmer, absolute, size 1, 60 BPM, spread 0; one step per `(time, level)`,
/// each snapping (fade 0). Applied to `ids` from effect palette 9.
fn steps(e: &mut Engine, ids: &[FixtureId], list: &[(u8, f32)]) -> EntryId {
    let list: Vec<Json> = (list.iter())
        .map(|(time, level)| json!({"time": time, "fade": 0.0, "values": {"Dimmer": level}}))
        .collect();
    let stored: Entry = serde_json::from_value(json!({
        "shape": "Steps", "attributes": ["Dimmer"],
        "params": {"size": 1.0, "bpm": 60.0, "spread": 0.0, "mode": "Absolute"},
        "steps": list,
    }))
    .unwrap();
    let mut fx = palette(909, 9);
    fx.effects.push(stored);
    e.add_palette(fx).unwrap();
    select(e, ids);
    let id = e.effect_apply(&EffectApply::Palette(9)).unwrap();
    e.effect_set(EffectSet::Size(1.0)).unwrap(); // copies the palette's parameters (FX-16)
    id
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// Empty the programmer: values, selection and effects.
fn clear(e: &mut Engine) {
    e.clear();
    e.clear();
    assert!(e.effects().is_empty(), "the programmer still holds effects");
}

fn record_cue(e: &mut Engine, n: f64) -> u32 {
    let record = PlaybackRecord {
        cue: Some(q(n)),
        ..PlaybackRecord::at(1, 1)
    };
    e.record_playback(&record).unwrap()
}

/// List 1.1 with Q1 and Q2 recorded from the programmer by `q1` and `q2`; Q2 fades in and out
/// over 1 s.
fn list(e: &mut Engine, q1: impl FnOnce(&mut Engine), q2: impl FnOnce(&mut Engine)) -> u32 {
    q1(e);
    let pb = record_cue(e, 1.0);
    q2(e);
    record_cue(e, 2.0);
    clear(e);
    let mut p = e.playback(pb).unwrap().clone();
    p.cues[1].fade_in = 1.0;
    p.cues[1].fade_out = Some(1.0);
    e.add_playback(p);
    pb
}

/// Fader up, Go on Q1 at 0, run to 2.25 and Go on Q2.
fn go_go(e: &mut Engine, pb: u32) {
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.cuelist(Some(pb), ListAction::Go, 0.0).unwrap();
    e.tick(0.0);
    tick_to(e, 0.0, 2.25);
    e.cuelist(Some(pb), ListAction::Go, 2.25).unwrap();
    e.tick(2.25);
}

fn meta() -> Meta {
    Meta {
        name: "Spreads".into(),
        created: "2026-12-08T09:00:00Z".into(),
        modified: "2026-12-08T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

// ---------- FX-76: size and speed over the members ----------

#[test]
fn fx_76_size_to_runs_from_full_at_the_first_position_to_the_factor_at_the_last() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202, 203, 204]);
    assert_eq!(params(&e, id).size_to, 1.0, "default 100 %");
    assert_eq!(params(&e, id).speed_to, 1.0, "default 100 %");
    e.effect_set(EffectSet::SizeTo(0.25)).unwrap();
    e.tick(0.0);
    // f = 0, ⅓, ⅔, 1: sizes 1, 0.75, 0.5, 0.25; at θ 0 the ramp gives 1 − size.
    assert_pars(&e, &[0, 64, 128, 191]);
}

#[test]
fn fx_76_wings_two_run_full_at_both_ends_and_flip_turns_it_round() {
    let mut e = church();
    ramp(&mut e, &[201, 202, 203, 204, 205, 206, 207, 208]);
    set(&mut e, [EffectSet::Wings(2), EffectSet::SizeTo(0.25)]);
    e.tick(0.0);
    // Positions 0 1 2 3 3 2 1 0 of 4: full at both ends, a quarter in the middle.
    assert_pars(&e, &[0, 64, 128, 191, 191, 128, 64, 0]);
    e.effect_set(EffectSet::Flip(true)).unwrap();
    e.tick(0.0);
    assert_pars(&e, &[191, 128, 64, 0, 0, 64, 128, 191]);
}

#[test]
fn fx_76_groups_three_give_every_third_par_the_same_size() {
    let mut e = church();
    ramp(&mut e, &[201, 202, 203, 204, 205, 206]);
    set(&mut e, [EffectSet::Groups(3), EffectSet::SizeTo(0.25)]);
    e.tick(0.0);
    // Positions 0 1 2 0 1 2 of 3: sizes 1, 0.625, 0.25.
    assert_pars(&e, &[0, 96, 191, 0, 96, 191]);
}

#[test]
fn fx_76_one_position_runs_at_the_entrys_size() {
    let mut e = church();
    ramp(&mut e, &[201]);
    e.effect_set(EffectSet::SizeTo(0.25)).unwrap();
    e.tick(0.0);
    assert_pars(&e, &[0]); // f = 0 when N is 1
}

#[test]
fn fx_76_size_to_above_100_percent_grows_the_last() {
    let mut e = church();
    ramp(&mut e, &[201, 202]);
    set(&mut e, [EffectSet::Size(0.5), EffectSet::SizeTo(2.0)]);
    e.tick(0.0);
    assert_pars(&e, &[128, 0]); // sizes 0.5 and 1.0
}

#[test]
fn fx_76_speed_to_runs_the_last_member_at_the_factor() {
    let mut e = church();
    ramp(&mut e, &[201, 202, 203]);
    e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.2);
    // Rates 1, 1.5, 2 cycles a second: θ 0.2, 0.3, 0.4.
    assert_pars(&e, &[51, 77, 102]);
}

#[test]
fn fx_76_a_step_effect_takes_size_to() {
    let mut e = church();
    steps(&mut e, &[201, 202], &[(1, 1.0), (1, 1.0)]);
    e.effect_set(EffectSet::SizeTo(0.5)).unwrap();
    e.tick(0.0);
    assert_pars(&e, &[255, 128]); // lerp(base 0, step 1, size)
}

#[test]
fn fx_76_a_cue_runs_size_to_and_speed_to_as_the_programmer_does() {
    let mut e = church();
    ramp(&mut e, &[201, 202, 203]);
    set(&mut e, [EffectSet::SizeTo(0.5), EffectSet::SpeedTo(2.0)]);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.2);
    // θ 0.2, 0.3, 0.4; sizes 1, 0.75, 0.5: 1 − size · (1 − θ).
    assert_pars(&e, &[51, 121, 179]);
}

// ---------- FX-77: a clock per member ----------

#[test]
fn fx_77_at_speed_to_100_every_member_runs_on_the_entrys_clock() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202, 203]);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.4);
    let theta = e.effect_theta(id).unwrap();
    assert!(close(theta, 0.4), "{theta}");
    for i in 0..3 {
        assert_eq!(member_theta(&e, id, i), theta);
    }
}

#[test]
fn fx_77_a_change_of_speed_or_speed_to_never_jumps_a_members_phase() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.25);
    assert!(close(member_theta(&e, id, 1), 0.5));
    e.effect_set(EffectSet::SpeedTo(1.0)).unwrap();
    e.tick(0.25);
    assert!(close(member_theta(&e, id, 1), 0.5), "no jump back to 0.25");
    tick_to(&mut e, 0.25, 0.5);
    // Both now at one cycle a second; the second keeps its lead.
    assert!(close(member_theta(&e, id, 0), 0.5));
    assert!(close(member_theta(&e, id, 1), 0.75));
    assert_pars(&e, &[128, 191]);
    e.effect_set(EffectSet::Bpm(120.0)).unwrap();
    e.effect_set(EffectSet::SpeedTo(4.0)).unwrap();
    e.tick(0.5);
    assert!(
        close(member_theta(&e, id, 1), 0.75),
        "no jump at a new speed"
    );
    tick_to(&mut e, 0.5, 0.6);
    assert!(close(member_theta(&e, id, 0), 0.7)); // 2 cycles a second
    assert!(close(member_theta(&e, id, 1), 1.55)); // 8 cycles a second
}

#[test]
fn fx_77_restart_sets_every_member_clock_to_zero() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    e.effect_restart();
    assert_eq!(member_theta(&e, id, 0), 0.0);
    assert_eq!(member_theta(&e, id, 1), 0.0);
    e.tick(0.3);
    assert_pars(&e, &[0, 0]);
    tick_to(&mut e, 0.3, 0.5);
    assert_pars(&e, &[51, 102]); // in step again: θ 0.2 and 0.4
}

#[test]
fn fx_77_a_taps_beat_sync_sets_each_member_to_its_own_nearest_beat() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
    e.tick(0.0);
    e.effect_tap(0.0).unwrap();
    tick_to(&mut e, 0.0, 0.3);
    // θ 0.3 and 0.6; the second tap (1 s later: 60 BPM) syncs each to its nearest beat.
    e.effect_tap(1.0).unwrap();
    assert!(close(member_theta(&e, id, 0), 0.0));
    assert!(close(member_theta(&e, id, 1), 1.0));
    assert_eq!(params(&e, id).bpm, 60.0);
}

#[test]
fn fx_77_on_a_go_that_continues_the_entry_the_member_clocks_continue() {
    let mut e = church();
    let pb = list(
        &mut e,
        |e| {
            ramp(e, &[201, 202]);
            e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
        },
        |e| e.effect_set(EffectSet::Size(0.5)).unwrap(),
    );
    go_go(&mut e, pb);
    tick_to(&mut e, 2.25, 2.75);
    // θ 2.75 and 5.5 (the clocks went on), size halfway 1 → 0.5: 1 − 0.75 · (1 − frac θ).
    assert_pars(&e, &[207, 159]);
}

#[test]
fn fx_77_on_a_go_size_to_fades_with_size() {
    let mut e = church();
    let pb = list(
        &mut e,
        |e| {
            ramp(e, &[201, 202]);
        },
        |e| e.effect_set(EffectSet::SizeTo(0.0)).unwrap(),
    );
    go_go(&mut e, pb);
    tick_to(&mut e, 2.25, 2.75);
    // θ 2.75; size_to halfway 1 → 0: the second at size 0.5.
    assert_pars(&e, &[191, 223]);
    tick_to(&mut e, 2.75, 3.5);
    assert_pars(&e, &[128, 255]); // size_to 0: the second stays at the top
}

#[test]
fn fx_77_with_cycles_each_member_counts_against_its_own_clock() {
    let mut e = church();
    e.set_programmer_value(201, "Dimmer", 0.2).unwrap();
    e.set_programmer_value(202, "Dimmer", 0.2).unwrap();
    ramp(&mut e, &[201, 202]);
    set(&mut e, [EffectSet::SpeedTo(2.0), EffectSet::Cycles(1.0)]);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.75);
    // The first at θ 0.75; the second ran its cycle by 0.5 and rests at its base.
    assert_pars(&e, &[191, 51]);
    assert!(!e.programmer_view().effects[0].finished);
    tick_to(&mut e, 0.75, 1.1);
    assert_pars(&e, &[51, 51]);
    assert!(e.programmer_view().effects[0].finished);
}

// ---------- FX-78: beats from the spread or the steps ----------

#[test]
fn fx_78_beats_spread_lasts_n_times_360_over_spread_beats() {
    let mut e = church();
    select(&mut e, &[201, 202, 203, 204, 205, 206, 207, 208]);
    let id = e
        .effect_apply(&EffectApply::Look("Dimmer wave".into()))
        .unwrap();
    e.effect_set(EffectSet::Beats(Beats::Spread)).unwrap();
    assert_eq!(params(&e, id).beats, Beats::Spread);
    assert_eq!(beats(&e, id), 8.0); // spread 360° over 8
    e.effect_set(EffectSet::Wings(2)).unwrap();
    assert_eq!(beats(&e, id), 4.0); // 4 positions
    e.effect_set(EffectSet::Spread(720.0)).unwrap();
    assert_eq!(beats(&e, id), 2.0);
    e.effect_set(EffectSet::Beats(Beats::Count(4.0))).unwrap();
    assert_eq!(beats(&e, id), 4.0);
}

#[test]
fn fx_78_beats_spread_moves_one_position_per_beat() {
    let mut e = church();
    ramp(&mut e, &[201, 202]);
    set(
        &mut e,
        [EffectSet::Spread(360.0), EffectSet::Beats(Beats::Spread)],
    );
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.5);
    // 2 beats a cycle at 60 BPM: θ 0.25; the second half a cycle behind.
    assert_pars(&e, &[64, 191]);
}

#[test]
fn fx_78_spread_zero_runs_as_one_beat_and_says_so() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    e.drain_warnings();
    e.effect_set(EffectSet::Beats(Beats::Spread)).unwrap();
    let warnings = e.drain_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(
        warnings[0].message,
        "Spread is 0: Beats from spread runs as 1"
    );
    assert_eq!(beats(&e, id), 1.0);
    e.effect_set(EffectSet::Spread(360.0)).unwrap();
    assert!(e.drain_warnings().is_empty());
    e.effect_set(EffectSet::Spread(0.0)).unwrap();
    assert_eq!(e.drain_warnings().len(), 1, "back at spread 0");
    e.effect_set(EffectSet::Beats(Beats::Count(1.0))).unwrap();
    e.effect_set(EffectSet::Spread(0.0)).unwrap();
    assert!(e.drain_warnings().is_empty(), "not on Spread");
}

#[test]
fn fx_78_beats_steps_lasts_the_sum_of_the_step_times() {
    let mut e = church();
    let id = steps(&mut e, &[201], &[(1, 0.0), (1, 0.5), (2, 1.0)]);
    e.effect_set(EffectSet::Beats(Beats::Steps)).unwrap();
    assert_eq!(beats(&e, id), 4.0);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 1.5);
    assert_pars(&e, &[128]); // θ 0.375: the second step (with 1 beat it would be the third)
    let op = StepsOp::Set {
        index: 2,
        time: Some(4),
        fade: None,
        ease: None,
    };
    e.effect_steps(&op, None).unwrap();
    assert_eq!(beats(&e, id), 6.0, "follows the steps");
}

#[test]
fn fx_78_beats_steps_is_refused_on_another_shape() {
    let mut e = church();
    let id = ramp(&mut e, &[201]);
    assert!(e.effect_set(EffectSet::Beats(Beats::Steps)).is_err());
    assert_eq!(params(&e, id).beats, Beats::Count(1.0));
}

#[test]
fn fx_78_beats_serialise_as_a_number_or_a_name() {
    assert_eq!(serde_json::to_value(Beats::Count(4.0)).unwrap(), json!(4.0));
    assert_eq!(
        serde_json::to_value(Beats::Spread).unwrap(),
        json!("Spread")
    );
    assert_eq!(serde_json::to_value(Beats::Steps).unwrap(), json!("Steps"));
    let read = |v: Json| serde_json::from_value::<Beats>(v);
    assert_eq!(read(json!(0.5)).unwrap(), Beats::Count(0.5));
    assert_eq!(read(json!("Spread")).unwrap(), Beats::Spread);
    assert_eq!(read(json!("Steps")).unwrap(), Beats::Steps);
    assert!(read(json!("Sideways")).is_err());
    assert!(refuses_three_beats());
}

/// FX-06's numbers stay the only counts.
fn refuses_three_beats() -> bool {
    let mut e = church();
    ramp(&mut e, &[201]);
    e.effect_set(EffectSet::Beats(Beats::Count(3.0))).is_err()
}

// ---------- FX-79: offset between layers ----------

#[test]
fn fx_79_an_added_layer_starts_on_the_clock_of_the_entry_under_it() {
    let mut e = church();
    let under = ramp(&mut e, &[201]);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    let layer = e
        .effect_apply_stacked(
            &EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: None,
            },
            Stack::Add,
        )
        .unwrap();
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    assert!(close(e.effect_theta(layer).unwrap(), 0.3));
    tick_to(&mut e, 0.3, 0.6);
    let (a, b) = (
        e.effect_theta(under).unwrap(),
        e.effect_theta(layer).unwrap(),
    );
    assert!(close(a, b), "in step: {a} and {b}");
}

#[test]
fn fx_79_other_beats_or_a_replace_start_at_zero() {
    let mut e = church();
    ramp(&mut e, &[201]);
    e.effect_set(EffectSet::Beats(Beats::Count(2.0))).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    let sine = EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    };
    let layer = e.effect_apply_stacked(&sine, Stack::Add).unwrap();
    assert_eq!(e.effect_theta(layer).unwrap(), 0.0, "beats 1 on beats 2");
    let mut e = church();
    ramp(&mut e, &[201]);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    let replace = e.effect_apply(&sine).unwrap();
    assert_eq!(e.effect_theta(replace).unwrap(), 0.0);
}

#[test]
fn fx_79_an_added_layer_takes_the_member_clocks_under_it() {
    let mut e = church();
    ramp(&mut e, &[201, 202]);
    e.effect_set(EffectSet::SpeedTo(2.0)).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    let layer = e
        .effect_apply_stacked(
            &EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: None,
            },
            Stack::Add,
        )
        .unwrap();
    assert!(close(member_theta(&e, layer, 0), 0.3));
    assert!(close(member_theta(&e, layer, 1), 0.6));
}

#[test]
fn fx_79_a_layer_on_a_playbacks_entry_joins_its_clock() {
    let mut e = church();
    ramp(&mut e, &[201]);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    clear(&mut e);
    e.set_fader(pb, 1.0, 0.0).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.3);
    select(&mut e, &[201]);
    let layer = e
        .effect_apply_stacked(
            &EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: None,
            },
            Stack::Add,
        )
        .unwrap();
    assert!(close(e.effect_theta(layer).unwrap(), 0.3));
}

// ---------- FX-80: safety ----------

#[test]
fn fx_80_size_to_and_speed_to_outside_their_ranges_are_refused() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    for bad in [
        EffectSet::SizeTo(-0.01),
        EffectSet::SizeTo(2.01),
        EffectSet::SizeTo(f32::NAN),
        EffectSet::SpeedTo(0.2),
        EffectSet::SpeedTo(4.01),
        EffectSet::SpeedTo(f32::INFINITY),
    ] {
        assert!(e.effect_set(bad.clone()).is_err(), "{bad:?}");
        assert_eq!(params(&e, id).size_to, 1.0, "{bad:?}");
        assert_eq!(params(&e, id).speed_to, 1.0, "{bad:?}");
    }
    for good in [
        EffectSet::SizeTo(0.0),
        EffectSet::SizeTo(2.0),
        EffectSet::SpeedTo(0.25),
        EffectSet::SpeedTo(4.0),
    ] {
        e.effect_set(good).unwrap();
    }
}

/// A show with a ramp on 201 and 202 recorded on 1.1, as JSON.
fn show_with_a_ramp(setup: impl FnOnce(&mut Engine)) -> Json {
    let mut e = church();
    ramp(&mut e, &[201, 202]);
    setup(&mut e);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

#[test]
fn fx_80_a_malformed_value_loads_the_entry_at_the_default_with_a_warning() {
    let good = show_with_a_ramp(|_| {});
    let cases: [(&str, &str, Json); 4] = [
        ("size_to", "size_to 3", json!(3.0)),
        ("size_to", "size_to text", json!("x")),
        ("speed_to", "speed_to 0.1", json!(0.1)),
        ("beats", "beats Steps on a wave", json!("Steps")),
    ];
    for (key, what, value) in cases {
        let mut v = good.clone();
        v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"][key] = value;
        let (show, lines) = Show::from_json(&v.to_string()).unwrap();
        assert!(
            lines
                .iter()
                .any(|l| l.contains("effect 1 of cue") && l.contains(key)),
            "{what}: {lines:?}"
        );
        assert!(
            !lines.iter().any(|l| l.contains("left out")),
            "{what}: {lines:?}"
        );
        let (loaded, _) = Engine::from_show(&show);
        let cue = &loaded.playback(1).unwrap().cues[0];
        assert_eq!(cue.effects.len(), 1, "{what}: the entry stays");
        let p = cue.effects[0].params;
        assert_eq!(
            (p.size_to, p.speed_to, p.beats),
            (1.0, 1.0, Beats::Count(1.0)),
            "{what}"
        );
        assert_eq!(p.size, 1.0, "{what}: the rest as saved");
    }
}

#[test]
#[ignore = "benchmark (FX-80): run with --ignored --release"]
fn fx_80_five_hundred_members_with_speed_to_fit_a_tick() {
    const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
      "name": "4ch", "footprint": 4,
      "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
      "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;
    let mut e = Engine::new(Default::default());
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    let ids: Vec<FixtureId> = (1000..1500).collect();
    for (n, &id) in ids.iter().enumerate() {
        e.patch(Fixture {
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
            profile: "rgb".into(),
            mode: None,
            universe: 1 + u16::try_from(n / 128).unwrap(),
            address: 1 + 4 * u16::try_from(n % 128).unwrap(),
        })
        .unwrap();
    }
    select(&mut e, &ids);
    e.effect_apply(&EffectApply::Look("Dimmer wave".into()))
        .unwrap();
    e.effect_apply_stacked(&EffectApply::Look("Rainbow wave".into()), Stack::Replace)
        .unwrap();
    set(
        &mut e,
        [
            EffectSet::SpeedTo(3.0),
            EffectSet::SizeTo(0.5),
            EffectSet::Beats(Beats::Spread),
        ],
    );
    let ticks = 200;
    let start = std::time::Instant::now();
    for i in 0..ticks {
        e.tick(f64::from(i) * 0.025);
    }
    let per_tick = start.elapsed() / ticks;
    assert!(
        per_tick < std::time::Duration::from_millis(25),
        "{per_tick:?} per tick"
    );
}

// ---------- FX-81: spreads everywhere (core side) ----------

#[test]
fn fx_81_recording_a_cue_keeps_size_to_speed_to_and_beats() {
    let mut e = church();
    ramp(&mut e, &[201, 202]);
    set(
        &mut e,
        [
            EffectSet::SizeTo(0.25),
            EffectSet::SpeedTo(2.0),
            EffectSet::Spread(360.0),
            EffectSet::Beats(Beats::Spread),
        ],
    );
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let p = e.playback(pb).unwrap().cues[0].effects[0].params;
    assert_eq!((p.size_to, p.speed_to, p.beats), (0.25, 2.0, Beats::Spread));
}

#[test]
fn fx_81_size_to_and_speed_to_sets_are_undo_steps() {
    let mut e = church();
    let mut h = History::default();
    let id = h
        .edit(&mut e, "Effect", None, |e| {
            select(e, &[201, 202]);
            e.effect_apply(&EffectApply::Look("Dimmer wave".into()))
        })
        .unwrap();
    let key = format!("effect:{id}:size_to");
    for v in [0.5, 0.25] {
        h.edit(&mut e, "Effect size →", Some(&key), |e| {
            e.effect_set(EffectSet::SizeTo(v))
        })
        .unwrap();
    }
    h.edit(&mut e, "Effect speed →", None, |e| {
        e.effect_set(EffectSet::SpeedTo(2.0))
    })
    .unwrap();
    assert_eq!(h.len(), 3, "apply, one coalesced size_to, speed_to");
    h.undo(&mut e).unwrap();
    assert_eq!(params(&e, id).speed_to, 1.0);
    assert_eq!(params(&e, id).size_to, 0.25);
    h.undo(&mut e).unwrap();
    assert_eq!(params(&e, id).size_to, 1.0);
    assert_eq!(EffectSet::SizeTo(1.0).name(), "size_to");
    assert_eq!(EffectSet::SpeedTo(1.0).name(), "speed_to");
}

#[test]
fn fx_81_the_effect_wheels_gain_size_to_and_speed_to() {
    let mut e = church();
    let id = ramp(&mut e, &[201, 202]);
    e.set_effect_wheels(true);
    let layout = e.wheel_layout();
    // FX-93: a RampUp has no width, so the third page closes up after Wings.
    assert_eq!(layout.len(), 9, "{layout:?}");
    assert_eq!(&layout[7..], ["Size →", "Speed →"]);
    e.turn_wheel("Size →", -10, Coarse).unwrap();
    e.turn_wheel("Speed →", 20, Coarse).unwrap();
    assert!((params(&e, id).size_to - 0.9).abs() < 1e-5);
    assert!((params(&e, id).speed_to - 1.2).abs() < 1e-5);
    e.turn_wheel("Size →", -200, Coarse).unwrap();
    assert_eq!(params(&e, id).size_to, 0.0, "held at the end of its range");
    let wheels = e.programmer_view().wheels;
    let size_to = wheels.iter().find(|w| w.attribute == "Size →").unwrap();
    assert_eq!(size_to.value, 0.0); // a fraction of 0..=2
}

// ---------- SHW-40: schema 24 ----------

#[test]
fn shw_40_spreads_save_as_schema_24_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 36);
    let v = show_with_a_ramp(|e| {
        set(
            e,
            [
                EffectSet::SizeTo(0.25),
                EffectSet::SpeedTo(2.0),
                EffectSet::Spread(360.0),
                EffectSet::Beats(Beats::Spread),
            ],
        )
    });
    assert_eq!(v["schema_version"], json!(36));
    let saved = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert_eq!(saved["size_to"], json!(0.25));
    assert_eq!(saved["speed_to"], json!(2.0));
    assert_eq!(saved["beats"], json!("Spread"));
    let json = v.to_string();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let again: Json = serde_json::from_str(&loaded.to_show(meta()).to_json()).unwrap();
    assert_eq!(again, v);
}

#[test]
fn shw_40_an_entry_at_100_percent_saves_as_before() {
    let v = show_with_a_ramp(|_| {});
    let saved = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0]["params"];
    assert!(saved.get("size_to").is_none(), "{saved}");
    assert!(saved.get("speed_to").is_none(), "{saved}");
    assert_eq!(saved["beats"], json!(1.0));
}

#[test]
fn shw_40_a_schema_23_show_loads_with_one_migration_at_100_percent() {
    let mut v = show_with_a_ramp(|_| {});
    v["schema_version"] = json!(23);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 13, "{migrations:?}");
    assert!(migrations[0].starts_with("23 -> 24"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    let p = loaded.playback(1).unwrap().cues[0].effects[0].params;
    assert_eq!((p.size_to, p.speed_to), (1.0, 1.0));
}
