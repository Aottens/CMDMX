//! Cue lists running (VS3-03): `specs/modules/cuelists.md` CUE-03, 05..08 (with a running list),
//! CUE-10..27, 49..53, 55. What reaches the frame is mostly in the scenarios
//! `tests/scenarios/CUE-*.json`; these tests cover the live state the IPC will show (current,
//! next, paused, progress), the connected list, handle buttons, refusals, tracking edits and the
//! cases a scenario cannot express. Chases, Tap and speed masters running are VS3-04.
//!
//! API these tests fix (on top of `tests/cuelists.rs`):
//! - `Engine::cuelist(id: Option<PlaybackId>, action: ListAction, now) -> Result<(), CoreError>`
//!   with `ListAction::{Go, Back, Stop, Goto(CueNumber), Next(CueNumber), Release}`
//!   (`cuelist.go/back/stop/goto/next` and `playback.release`, CUE-10..12, 18, 19, 27). `None`
//!   acts on the connected list; with none it is refused ("No cue list connected"). On a playback
//!   that is not a cue list (a memory, a master) it is refused. Go at the end is refused with
//!   "Q<n> … is the last cue".
//! - `Engine::connect_list(id)` (CUE-26; a memory or a master is refused) and
//!   `Engine::connected() -> Option<PlaybackId>`: the connected list, or the first list (cue list
//!   or chase) in handle order (page, then slot) when none is connected or it is no list any more.
//! - `Engine::list_live(id) -> Option<ListLive>` for a cue list (`None` for anything else):
//!   `ListLive { current: Option<CueNumber>, next: Option<CueNumber>, paused: bool, progress:
//!   f32 }` (`Debug, Clone, Copy, PartialEq`; the CUE-40 `cue` object). `progress` is the
//!   current transition's (0 while off).
//! - `Engine::press_button(id, HandleButton::{Upper, Lower}, on, now)` (CUE-55; `"upper"` /
//!   `"lower"` in JSON) does what `handle_buttons` assigns to the playback's kind (CUE-25).
//!   `set_flash` on a master is refused.
//! - `PlaybackRecord::update_mode` takes effect (CUE-52); Replace/Merge/Update without a `cue`
//!   act on a running list's current cue (CUE-06); Insert goes after the current cue (CUE-05).
//! - Scenario format (`src/scenario.rs`): playbacks gain `kind`, `list`, `chase`, `master`; a cue
//!   without `number` counts 1, 2, 3 … in file order; actions `go`, `back`, `stop`
//!   `{playback?}`, `goto` / `next` `{playback?, cue}`, `connect {playback}`, `button {playback,
//!   button, on}`; `settings` gains `handle_buttons` and `update_mode`.
//! - Time model: an action takes effect in the next tick, every timer counts from that tick's
//!   timestamp (PBK, Timing). A transition fades each attribute from its value in that tick.
//!   Stop and Go take effect in the tick they reach: the list's time stands still from the Stop
//!   tick to the Go tick, so the output of the Stop tick is what freezes. A link is due on the
//!   first tick at or after its time (allow 1e-6 s for float error).
//! - Owner, 2026-10-21 (spec amended): a transition's duration counts only the attributes it
//!   fades (a cue that changes nothing is complete at once); Update on a tracking list takes the
//!   cue's state, tracked values included; KillAtZero kills when the level falls to 0, so Go at
//!   fader 0 runs the list with its HTP out; a Solo cue before *n* is not there for *n*.
//! - VS3-05, CUE-54: `Engine::cue_view(id, cue) -> Result<CueView, CoreError>` with `CueView =
//!   BTreeMap<FixtureId, BTreeMap<String, CueValue>>` and `CueValue { value: Stored, from:
//!   CueNumber }` (`Debug, Clone, PartialEq`; in `playback`): the cue's state (CUE-50), `from`
//!   the cue the value is hard in. Unknown playback or cue refused. `Engine::remove_cue_value(id,
//!   cue, item: Item, attribute: Option<&str>)` takes a hard value (or all of the fixture's) out of
//!   the cue; a value the cue does not hold is refused and changes nothing; an edit to the
//!   current state is on stage at once (CUE-53).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::engine::{Engine, PlaybackSettingsChange};
use cmdmx_core::palette::RecordMode;
use cmdmx_core::playback::{
    AddCue, Button, ButtonKind, Cue, CueChange, CueNumber, CueValue, FaderMode, GroupTime,
    HandleButton, HandleButtons, Kind, Link, ListAction, ListFader, ListLive, ListOptions,
    LoopAction, MasterKind, Playback, PlaybackChange, PlaybackRecord, Priority, Track, UpdateMode,
    Values,
};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::value::{Stored, Value};
use common::dmx;

const TICK: f64 = 0.025;

// ---- helpers -------------------------------------------------------------------------------

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

fn levels(entries: &[(u32, &str, f32)]) -> Values {
    let mut v: Values = BTreeMap::new();
    for (id, name, level) in entries {
        v.entry((*id).into())
            .or_default()
            .insert((*name).to_string(), (*level).into());
    }
    v
}

fn cue(n: f64, entries: &[(u32, &str, f32)]) -> Cue {
    Cue {
        number: q(n),
        ..Cue::new(levels(entries))
    }
}

/// Playback `id` on handle `page.slot` with these cues.
fn add(e: &mut Engine, id: u32, page: u16, slot: u16, cues: Vec<Cue>) {
    e.add_playback(Playback {
        cues,
        ..Playback::new(id, page, slot, Values::new())
    });
}

/// The church rig with list 1 on 1.1: Q1 par 201, Q2 par 202, Q3 par 203, each at full, zero
/// times. Par 201 is DMX 21, 202 is 22, 203 is 23.
fn three() -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 1.0)]),
            cue(2.0, &[(202, "Dimmer", 1.0)]),
            cue(3.0, &[(203, "Dimmer", 1.0)]),
        ],
    );
    e
}

fn tick(e: &mut Engine, t: f64) {
    e.tick(t);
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

fn live(e: &Engine) -> ListLive {
    e.list_live(1).unwrap()
}

fn current(e: &Engine) -> Option<f64> {
    live(e).current.map(CueNumber::as_f64)
}

fn next(e: &Engine) -> Option<f64> {
    live(e).next.map(CueNumber::as_f64)
}

fn frame(e: &Engine) -> Vec<u8> {
    e.frame(1).unwrap().slots().to_vec()
}

fn options(e: &mut Engine, id: u32, list: ListOptions) {
    e.change_playback(
        id,
        &PlaybackChange {
            list: Some(list),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
}

fn change(e: &mut Engine, n: f64, change: CueChange) {
    e.change_cue(1, q(n), &change).unwrap();
}

fn settings(e: &mut Engine, change: PlaybackSettingsChange) {
    e.set_playback_settings(&change).unwrap();
}

/// Selection and programmer hold exactly `fixture` `attribute` at `level`.
fn program(e: &mut Engine, fixture: u32, attribute: &str, level: f32) {
    e.clear_selection();
    e.clear();
    common::select(e, &[fixture]);
    e.set_programmer_value(fixture, attribute, level).unwrap();
}

/// Add `fixture` `attribute` at `level` to what the programmer holds.
fn also(e: &mut Engine, fixture: u32, attribute: &str, level: f32) {
    common::select(e, &[fixture]);
    e.set_programmer_value(fixture, attribute, level).unwrap();
}

fn record(
    e: &mut Engine,
    cue: Option<f64>,
    mode: RecordMode,
    update: Option<UpdateMode>,
) -> Result<u32, cmdmx_core::CoreError> {
    e.record_playback(&PlaybackRecord {
        cue: cue.map(q),
        mode: Some(mode),
        update_mode: update,
        ..PlaybackRecord::at(1, 1)
    })
}

/// Record, then empty the programmer so it does not reach the frame.
fn record_clean(e: &mut Engine, cue: Option<f64>, mode: RecordMode, update: Option<UpdateMode>) {
    record(e, cue, mode, update).unwrap();
    e.clear_selection();
    e.clear();
}

/// The hard value of `fixture` `attribute` in cue `n` of list 1.
fn hard(e: &Engine, n: f64, fixture: u32, attribute: &str) -> Option<f32> {
    let cue = e
        .playback(1)
        .unwrap()
        .cues
        .iter()
        .find(|c| c.number == q(n))
        .unwrap();
    cue.values
        .get(&Item::fixture(fixture))
        .and_then(|a| a.get(attribute))
        .map(|s| match s {
            Stored::Value(Value::Level(v)) => *v,
            other => panic!("not a level: {other:?}"),
        })
}

fn meta() -> Meta {
    Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    }
}

// ---- CUE-10: Go ------------------------------------------------------------------------------

#[test]
fn cue_10_go_moves_the_current_and_the_next_cue() {
    let mut e = three();
    assert_eq!(live(&e).current, None);
    assert_eq!(next(&e), Some(1.0), "off: the first cue is next");
    assert!(!live(&e).paused);
    act(&mut e, ListAction::Go, 0.0);
    assert!(e.playback_state(1).unwrap().is_active());
    assert_eq!((current(&e), next(&e)), (Some(1.0), Some(2.0)));
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!((current(&e), next(&e)), (Some(2.0), Some(3.0)));
    act(&mut e, ListAction::Go, 2.0);
    assert_eq!((current(&e), next(&e)), (Some(3.0), None));
}

#[test]
fn cue_10_go_at_the_end_is_refused_and_changes_nothing() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    for t in [0.0, 1.0, 2.0] {
        act(&mut e, ListAction::Go, t);
    }
    let (before, out) = (live(&e), frame(&e));
    let err = e.cuelist(Some(1), ListAction::Go, 3.0).unwrap_err();
    assert!(err.to_string().contains("is the last cue"), "{err}");
    run(&mut e, 3.0, 3.5);
    assert_eq!(live(&e), before);
    assert_eq!(frame(&e), out);
}

#[test]
fn cue_10_list_actions_on_a_memory_or_a_master_are_refused() {
    let mut e = three();
    add(&mut e, 2, 1, 2, vec![cue(1.0, &[(204, "Dimmer", 1.0)])]);
    let master = e.record_master(1, 3, MasterKind::Bpm, 1).unwrap();
    for id in [2, master] {
        assert!(e.cuelist(Some(id), ListAction::Go, 0.0).is_err());
        assert!(e.list_live(id).is_none());
    }
    tick(&mut e, 0.0);
    assert_eq!(dmx(&e, 24), 0);
}

// ---- CUE-11: Back ----------------------------------------------------------------------------

#[test]
fn cue_11_back_starts_the_previous_cue_and_makes_the_one_after_it_next() {
    let mut e = three();
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Go, 2.0);
    act(&mut e, ListAction::Back, 3.0);
    assert_eq!((current(&e), next(&e)), (Some(2.0), Some(3.0)));
}

#[test]
fn cue_11_back_on_the_first_cue_or_off_is_refused() {
    let mut e = three();
    assert!(e.cuelist(Some(1), ListAction::Back, 0.0).is_err(), "off");
    act(&mut e, ListAction::Go, 0.0);
    let before = live(&e);
    assert!(e.cuelist(Some(1), ListAction::Back, 1.0).is_err(), "first");
    tick(&mut e, 1.0);
    assert_eq!(live(&e), before, "never wraps to the last cue");
}

// ---- CUE-12: Stop ----------------------------------------------------------------------------

#[test]
fn cue_12_stop_pauses_and_go_resumes_without_starting_the_next_cue() {
    let mut e = three();
    change(
        &mut e,
        1.0,
        CueChange {
            fade_in: Some(4.0),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    run(&mut e, 0.0, 1.0);
    act(&mut e, ListAction::Stop, 1.0);
    assert!(live(&e).paused);
    let progress = live(&e).progress;
    run(&mut e, 1.0, 3.0);
    assert_eq!(live(&e).progress, progress, "frozen");
    act(&mut e, ListAction::Go, 3.0);
    assert!(!live(&e).paused);
    assert_eq!(current(&e), Some(1.0));
    run(&mut e, 3.0, 4.0);
    assert!(
        (live(&e).progress - 0.5).abs() < 1e-3,
        "{}",
        live(&e).progress
    );
}

#[test]
fn cue_12_stop_on_a_paused_list_goes_back() {
    let mut e = three();
    change(
        &mut e,
        2.0,
        CueChange {
            fade_in: Some(4.0),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Stop, 2.0);
    act(&mut e, ListAction::Stop, 3.0);
    assert_eq!((current(&e), next(&e)), (Some(1.0), Some(2.0)));
    assert!(!live(&e).paused);
}

#[test]
fn cue_12_stop_with_nothing_running_does_nothing() {
    let mut e = three();
    act(&mut e, ListAction::Go, 0.0);
    run(&mut e, 0.0, 1.0);
    let before = live(&e);
    act(&mut e, ListAction::Stop, 1.0);
    assert_eq!(live(&e), before);
    act(&mut e, ListAction::Stop, 1.5);
    assert_eq!(live(&e), before, "not paused, so no Back either");
}

// ---- CUE-13: the transition ------------------------------------------------------------------

#[test]
fn cue_13_progress_runs_over_the_transition() {
    let mut e = three();
    change(
        &mut e,
        2.0,
        CueChange {
            delay: Some(1.0),
            fade_in: Some(2.0),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    assert_eq!(live(&e).progress, 1.0, "zero times: complete at once");
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.0, 2.5);
    assert!(
        (live(&e).progress - 0.5).abs() < 1e-3,
        "{}",
        live(&e).progress
    );
    run(&mut e, 2.5, 4.0);
    assert_eq!(live(&e).progress, 1.0);
}

#[test]
fn cue_13_a_cue_that_changes_nothing_is_complete_at_once() {
    // Owner, 2026-10-21: the duration counts only what the transition fades.
    let mut e = common::church();
    let mut q2 = cue(2.0, &[(201, "Dimmer", 1.0)]);
    q2.fade_in = 5.0;
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 1.0)]), q2]);
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(live(&e).progress, 1.0);
}

/// The amendment of FIX-270: a Normal look with pars 201 and 202 at full under playback 1 of `kind`, whose first
/// cue holds 201 at full and 202 at 0, the second the other way round.
fn over_a_look(kind: Kind, priority: Priority) -> Engine {
    let mut e = common::church();
    let look = levels(&[(201, "Dimmer", 1.0), (202, "Dimmer", 1.0)]);
    e.add_playback(Playback::new(2, 1, 2, look));
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.add_playback(Playback {
        kind,
        priority,
        cues: vec![
            cue(1.0, &[(201, "Dimmer", 1.0), (202, "Dimmer", 0.0)]),
            cue(2.0, &[(201, "Dimmer", 0.0), (202, "Dimmer", 1.0)]),
        ],
        ..Playback::new(1, 1, 1, Values::new())
    });
    tick(&mut e, 0.0);
    assert_eq!([dmx(&e, 21), dmx(&e, 22)], [255, 255], "the look");
    e
}

#[test]
fn cue_13_a_stored_0_keeps_a_lower_priority_out_from_the_first_cue() {
    for kind in [Kind::Cues, Kind::Chase] {
        let mut e = over_a_look(kind, Priority::High);
        e.set_fader(1, 1.0, 0.1).unwrap();
        tick(&mut e, 0.1);
        assert_eq!([dmx(&e, 21), dmx(&e, 22)], [255, 0], "{kind:?}, first cue");
        act(&mut e, ListAction::Go, 0.2);
        assert_eq!([dmx(&e, 21), dmx(&e, 22)], [0, 255], "{kind:?}, second");
        act(&mut e, ListAction::Release, 0.3);
        run(&mut e, 0.3, 2.4); // over the release time of 2 s (PBK-47)
        assert_eq!([dmx(&e, 21), dmx(&e, 22)], [255, 255], "{kind:?}, off");
    }
}

#[test]
fn cue_13_a_stored_0_at_equal_priority_changes_nothing() {
    for kind in [Kind::Cues, Kind::Chase] {
        let mut e = over_a_look(kind, Priority::Normal);
        e.set_fader(1, 1.0, 0.1).unwrap();
        tick(&mut e, 0.1);
        assert_eq!([dmx(&e, 21), dmx(&e, 22)], [255, 255], "{kind:?}");
    }
}

#[test]
fn cue_13_a_stored_0_keeps_nothing_out_while_the_fader_is_at_0() {
    let mut e = over_a_look(Kind::Cues, Priority::High);
    act(&mut e, ListAction::Go, 0.1);
    assert_eq!([dmx(&e, 21), dmx(&e, 22)], [255, 255], "Go at fader 0");
    e.set_fader(1, 0.5, 0.2).unwrap();
    tick(&mut e, 0.2);
    assert_eq!([dmx(&e, 21), dmx(&e, 22)], [128, 0], "lifted");
}

#[test]
fn cue_13_an_attribute_the_cue_does_not_hold_stays_open_to_a_lower_priority() {
    let mut e = common::church();
    let look = levels(&[(201, "Dimmer", 1.0), (202, "Dimmer", 1.0)]);
    e.add_playback(Playback::new(2, 1, 2, look));
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.add_playback(Playback {
        priority: Priority::High,
        cues: vec![
            cue(1.0, &[(201, "Dimmer", 0.0)]),
            cue(2.0, &[(203, "Dimmer", 1.0)]),
        ],
        ..Playback::new(1, 1, 1, Values::new())
    });
    e.set_fader(1, 1.0, 0.1).unwrap();
    tick(&mut e, 0.1);
    assert_eq!([dmx(&e, 21), dmx(&e, 22)], [0, 255]);
}

#[test]
fn cue_13_a_stored_0_waits_out_no_delay_and_adds_no_time() {
    let mut e = common::church();
    e.add_playback(Playback::new(2, 1, 2, levels(&[(202, "Dimmer", 1.0)])));
    e.set_fader(2, 1.0, 0.0).unwrap();
    let mut q1 = cue(1.0, &[(202, "Dimmer", 0.0)]);
    (q1.delay, q1.fade_in, q1.overlap) = (1.0, 5.0, 0.0);
    e.add_playback(Playback {
        priority: Priority::High,
        cues: vec![q1, cue(2.0, &[(203, "Dimmer", 1.0)])],
        ..Playback::new(1, 1, 1, Values::new())
    });
    e.set_fader(1, 1.0, 0.1).unwrap();
    tick(&mut e, 0.1);
    assert_eq!(dmx(&e, 22), 0, "from the start of the cue");
    assert_eq!(live(&e).progress, 1.0, "nothing fades: complete at once");
}

// ---- CUE-15: the fader -----------------------------------------------------------------------

#[test]
fn cue_15_a_zero_sent_again_does_not_kill_a_kill_at_zero_list_started_by_go() {
    let mut e = three();
    options(
        &mut e,
        1,
        ListOptions {
            fader: ListFader::KillAtZero,
            ..ListOptions::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    e.set_fader(1, 0.0, 0.1).unwrap(); // a touched fader at 0: no fall
    tick(&mut e, 0.1);
    assert_eq!(current(&e), Some(1.0));
}

#[test]
fn cue_15_fader_modes_and_the_kill_point_do_not_apply_to_a_cue_list() {
    let mut e = three();
    e.change_playback(
        1,
        &PlaybackChange {
            fader_mode: Some(FaderMode::Mode1),
            fade_out: Some(Some(4.0)),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    assert_eq!(dmx(&e, 21), 255);
    e.set_fader(1, 0.0, 1.0).unwrap();
    tick(&mut e, 1.0);
    assert_eq!(dmx(&e, 21), 0, "m follows the fader at once");
    run(&mut e, 1.0, 6.0);
    assert!(
        e.playback_state(1).unwrap().is_active(),
        "KillWithOff: still on its cue"
    );
    assert_eq!(current(&e), Some(1.0));
}

// ---- CUE-16: fire first cue ------------------------------------------------------------------

#[test]
fn cue_16_without_fire_first_cue_the_fader_makes_the_list_active_without_a_cue() {
    let mut e = three();
    options(
        &mut e,
        1,
        ListOptions {
            fire_first_cue: false,
            ..ListOptions::default()
        },
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert!(e.playback_state(1).unwrap().is_active());
    assert_eq!((current(&e), next(&e)), (None, Some(1.0)));
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(current(&e), Some(1.0));
}

// ---- CUE-17: kill and reset ------------------------------------------------------------------

#[test]
fn cue_17_release_resets_the_list_to_its_first_cue() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Release, 2.0);
    assert!(!e.playback_state(1).unwrap().is_active());
    assert_eq!(live(&e).current, None);
    assert_eq!(next(&e), Some(1.0));
    assert!(!live(&e).paused);
}

#[test]
fn cue_17_a_kill_cancels_the_link_timers() {
    let mut e = three();
    change(
        &mut e,
        2.0,
        CueChange {
            link: Some(Link::With { offset: 1.0 }),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Release, 0.5);
    run(&mut e, 0.5, 3.0);
    assert_eq!(live(&e).current, None);
    assert_eq!(dmx(&e, 22), 0);
}

// ---- CUE-18, 19: Go to cue, Set next ---------------------------------------------------------

#[test]
fn cue_18_goto_fires_a_list_that_is_off_at_that_cue() {
    let mut e = three();
    act(&mut e, ListAction::Goto(q(2.0)), 0.0);
    assert!(e.playback_state(1).unwrap().is_active());
    assert_eq!((current(&e), next(&e)), (Some(2.0), Some(3.0)));
    act(&mut e, ListAction::Goto(q(1.0)), 1.0);
    assert_eq!((current(&e), next(&e)), (Some(1.0), Some(2.0)));
}

#[test]
fn cue_18_19_an_unknown_cue_is_refused() {
    let mut e = three();
    for action in [ListAction::Goto(q(2.5)), ListAction::Next(q(7.0))] {
        assert!(e.cuelist(Some(1), action, 0.0).is_err());
    }
    tick(&mut e, 0.0);
    assert_eq!(live(&e).current, None);
    assert_eq!(next(&e), Some(1.0));
}

#[test]
fn cue_19_set_next_works_on_and_off_without_changing_the_stage() {
    let mut e = three();
    act(&mut e, ListAction::Next(q(3.0)), 0.0);
    assert_eq!((live(&e).current, next(&e)), (None, Some(3.0)));
    assert!(!e.playback_state(1).is_some_and(|s| s.is_active()));
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(current(&e), Some(3.0), "Go fires the list at the next cue");
    e.set_fader(1, 1.0, 2.0).unwrap();
    tick(&mut e, 2.0);
    let out = frame(&e);
    act(&mut e, ListAction::Next(q(1.0)), 3.0);
    assert_eq!(frame(&e), out);
    assert_eq!((current(&e), next(&e)), (Some(3.0), Some(1.0)));
}

// ---- CUE-20: links ---------------------------------------------------------------------------

#[test]
fn cue_20_a_looping_chain_of_zero_links_moves_one_cue_per_tick() {
    let mut e = three();
    options(
        &mut e,
        1,
        ListOptions {
            looping: LoopAction::Loop,
            ..ListOptions::default()
        },
    );
    for n in [1.0, 2.0, 3.0] {
        change(
            &mut e,
            n,
            CueChange {
                link: Some(Link::With { offset: 0.0 }),
                ..CueChange::default()
            },
        );
    }
    act(&mut e, ListAction::Go, 0.0);
    let order = [1.0, 2.0, 3.0];
    let mut last = current(&e).unwrap();
    for i in 1..=9 {
        tick(&mut e, f64::from(i) * TICK);
        let now = current(&e).unwrap();
        let at = order.iter().position(|&n| n == last).unwrap();
        assert_eq!(now, order[(at + 1) % 3], "tick {i}: one cue per tick");
        last = now;
    }
}

#[test]
fn cue_20_go_while_a_link_is_pending_starts_the_pending_cue_at_once() {
    let mut e = three();
    change(
        &mut e,
        2.0,
        CueChange {
            link: Some(Link::With { offset: 5.0 }),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(current(&e), Some(2.0));
    run(&mut e, 1.0, 7.0);
    assert_eq!(
        current(&e),
        Some(2.0),
        "the link did not fire a second time"
    );
}

#[test]
fn cue_20_stop_pauses_the_link_timers() {
    let mut e = three();
    change(
        &mut e,
        2.0,
        CueChange {
            link: Some(Link::With { offset: 1.0 }),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Stop, 0.5);
    run(&mut e, 0.5, 3.0);
    assert_eq!(current(&e), Some(1.0));
    act(&mut e, ListAction::Go, 3.0);
    run(&mut e, 3.0, 3.45);
    assert_eq!(current(&e), Some(1.0), "0.5 s left");
    run(&mut e, 3.475, 3.5);
    assert_eq!(current(&e), Some(2.0));
}

// ---- CUE-21: end of list ---------------------------------------------------------------------

#[test]
fn cue_21_loop_makes_the_first_cue_next_after_the_last() {
    let mut e = three();
    for t in [0.0, 1.0, 2.0] {
        act(&mut e, ListAction::Go, t);
    }
    assert_eq!(next(&e), None, "StopOnFinal");
    options(
        &mut e,
        1,
        ListOptions {
            looping: LoopAction::Loop,
            ..ListOptions::default()
        },
    );
    act(&mut e, ListAction::Goto(q(3.0)), 3.0);
    assert_eq!(next(&e), Some(1.0));
    act(&mut e, ListAction::Go, 4.0);
    assert_eq!((current(&e), next(&e)), (Some(1.0), Some(2.0)));
}

// ---- CUE-24: live state is not saved ---------------------------------------------------------

#[test]
fn cue_24_a_running_list_loads_off_with_its_first_cue_next() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Stop, 1.5);
    let text = e.to_show(meta()).to_json();
    for key in ["\"current\"", "\"paused\"", "\"progress\"", "\"connected\""] {
        assert!(!text.contains(key), "{key} saved");
    }
    let (show, _) = Show::from_json(&text).unwrap();
    let (loaded, _) = Engine::from_show(&show);
    let l = loaded.list_live(1).unwrap();
    assert_eq!((l.current, l.next, l.paused), (None, Some(q(1.0)), false));
    assert!(!loaded.playback_state(1).is_some_and(|s| s.is_active()));
}

// ---- CUE-25, 55: handle buttons --------------------------------------------------------------

#[test]
fn cue_25_best_practice_memory_buttons_are_swop_and_flash() {
    let mut e = three();
    add(&mut e, 2, 1, 2, vec![cue(1.0, &[(204, "Dimmer", 1.0)])]);
    e.press_button(2, HandleButton::Upper, true, 0.0).unwrap();
    assert!(e.playback_state(2).unwrap().swop);
    e.press_button(2, HandleButton::Upper, false, 0.1).unwrap();
    e.press_button(2, HandleButton::Lower, true, 0.2).unwrap();
    let s = e.playback_state(2).unwrap();
    assert!(s.flash && !s.swop);
}

#[test]
fn cue_25_a_cue_list_upper_button_is_go_on_the_press() {
    let mut e = three();
    e.press_button(1, HandleButton::Upper, true, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(current(&e), Some(1.0));
    e.press_button(1, HandleButton::Upper, false, 0.5).unwrap();
    tick(&mut e, 0.5);
    assert_eq!(current(&e), Some(1.0), "the release does nothing");
    let s = e.playback_state(1).unwrap();
    assert!(!s.swop && !s.flash);
    e.press_button(1, HandleButton::Lower, true, 1.0).unwrap();
    assert!(e.playback_state(1).unwrap().flash);
}

#[test]
fn cue_25_a_memory_that_becomes_a_list_takes_the_list_buttons() {
    let mut e = common::church();
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 1.0)])]);
    program(&mut e, 202, "Dimmer", 1.0);
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.press_button(1, HandleButton::Upper, true, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert!(!e.playback_state(1).unwrap().swop);
    assert_eq!(current(&e), Some(1.0));
}

#[test]
fn cue_25_titan_puts_swop_and_flash_on_a_cue_list() {
    let mut e = three();
    settings(
        &mut e,
        PlaybackSettingsChange {
            handle_buttons: Some(HandleButtons::Titan),
            ..PlaybackSettingsChange::default()
        },
    );
    e.press_button(1, HandleButton::Upper, true, 0.0).unwrap();
    assert!(e.playback_state(1).unwrap().swop);
}

#[test]
fn cue_25_custom_buttons_per_kind() {
    let mut e = three();
    let pairs = BTreeMap::from([
        (ButtonKind::CueList, [Button::Back, Button::Stop]),
        (ButtonKind::Memory, [Button::Release, Button::None]),
    ]);
    settings(
        &mut e,
        PlaybackSettingsChange {
            handle_buttons: Some(HandleButtons::Custom(pairs)),
            ..PlaybackSettingsChange::default()
        },
    );
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    e.press_button(1, HandleButton::Upper, true, 2.0).unwrap();
    tick(&mut e, 2.0);
    assert_eq!(current(&e), Some(1.0), "upper is Back");

    add(&mut e, 2, 1, 2, vec![cue(1.0, &[(204, "Dimmer", 1.0)])]);
    e.set_fader(2, 1.0, 3.0).unwrap();
    tick(&mut e, 3.0);
    e.press_button(2, HandleButton::Lower, true, 3.5).unwrap();
    tick(&mut e, 3.5);
    assert!(
        e.playback_state(2).unwrap().is_active(),
        "None does nothing"
    );
    e.press_button(2, HandleButton::Upper, true, 4.0).unwrap();
    tick(&mut e, 4.0);
    assert!(
        !e.playback_state(2).unwrap().is_active(),
        "upper is Release"
    );
}

#[test]
fn cue_55_flash_on_a_master_is_refused() {
    let mut e = three();
    let master = e.record_master(1, 3, MasterKind::Rate, 1).unwrap();
    assert!(e.set_flash(master, true, 0.0).is_err());
    e.press_button(master, HandleButton::Upper, true, 0.0)
        .unwrap();
    e.press_button(master, HandleButton::Lower, true, 0.0)
        .unwrap();
    tick(&mut e, 0.0);
    assert!(!e.playback_state(master).is_some_and(|s| s.is_active()));
}

// ---- CUE-26, 27: the connected list ----------------------------------------------------------

fn two_lists() -> Engine {
    let mut e = three();
    add(
        &mut e,
        2,
        1,
        2,
        vec![
            cue(1.0, &[(221, "Dimmer", 1.0)]),
            cue(2.0, &[(222, "Dimmer", 1.0)]),
        ],
    );
    e
}

#[test]
fn cue_26_without_a_connection_the_first_list_in_handle_order_is_connected() {
    let mut e = common::church();
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 1.0)])]);
    let two = vec![
        cue(1.0, &[(202, "Dimmer", 1.0)]),
        cue(2.0, &[(203, "Dimmer", 1.0)]),
    ];
    add(&mut e, 2, 2, 1, two.clone());
    add(&mut e, 3, 1, 4, two.clone());
    add(&mut e, 4, 1, 6, two);
    assert_eq!(e.connected(), Some(3), "page 1 slot 4 before page 2 slot 1");
    e.delete_playback(3).unwrap();
    assert_eq!(e.connected(), Some(4));
    e.delete_cue(4, q(2.0)).unwrap();
    assert_eq!(e.connected(), Some(2), "a memory is no list");
    e.delete_playback(2).unwrap();
    assert_eq!(e.connected(), None);
}

#[test]
fn cue_26_a_chase_is_a_list_too() {
    let mut e = two_lists();
    e.move_playback(1, 2, 1).unwrap();
    add(
        &mut e,
        3,
        1,
        1,
        vec![
            cue(1.0, &[(223, "Dimmer", 1.0)]),
            cue(2.0, &[(224, "Dimmer", 1.0)]),
        ],
    );
    e.change_playback(
        3,
        &PlaybackChange {
            kind: Some(Kind::Chase),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    assert_eq!(e.connected(), Some(3));
    e.connect_list(2).unwrap();
    assert_eq!(e.connected(), Some(2));
    e.connect_list(3).unwrap();
    assert_eq!(e.connected(), Some(3));
}

#[test]
fn cue_26_auto_connect_follows_the_list_that_fires_or_gets_go() {
    let mut e = two_lists();
    assert_eq!(e.connected(), Some(1));
    e.set_fader(2, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(e.connected(), Some(2), "fired by its fader");
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(e.connected(), Some(1), "Go on list 1");
    e.cuelist(Some(2), ListAction::Next(q(2.0)), 2.0).unwrap();
    tick(&mut e, 2.0);
    assert_eq!(e.connected(), Some(2), "Set next on list 2");
    e.press_button(1, HandleButton::Upper, true, 3.0).unwrap();
    tick(&mut e, 3.0);
    assert_eq!(e.connected(), Some(1), "Go from its own handle");
}

#[test]
fn cue_26_without_auto_connect_only_connect_changes_it() {
    let mut e = two_lists();
    settings(
        &mut e,
        PlaybackSettingsChange {
            auto_connect: Some(false),
            ..PlaybackSettingsChange::default()
        },
    );
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.cuelist(Some(2), ListAction::Go, 0.5).unwrap();
    tick(&mut e, 0.5);
    assert_eq!(e.connected(), Some(1));
    e.connect_list(2).unwrap();
    assert_eq!(e.connected(), Some(2));
}

#[test]
fn cue_26_connect_never_changes_the_stage_and_refuses_what_is_no_list() {
    let mut e = two_lists();
    add(&mut e, 3, 1, 3, vec![cue(1.0, &[(204, "Dimmer", 1.0)])]);
    let master = e.record_master(1, 4, MasterKind::Bpm, 1).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    let out = frame(&e);
    e.connect_list(2).unwrap();
    run(&mut e, 0.5, 1.0);
    assert_eq!(frame(&e), out);
    assert!(e.connect_list(3).is_err(), "a memory");
    assert!(e.connect_list(master).is_err(), "a master");
    assert!(e.connect_list(99).is_err());
    assert_eq!(e.connected(), Some(2));
}

#[test]
fn cue_27_commands_without_an_id_act_on_the_connected_list() {
    let mut e = two_lists();
    e.connect_list(2).unwrap();
    e.cuelist(None, ListAction::Go, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(e.list_live(2).unwrap().current, Some(q(1.0)));
    assert_eq!(live(&e).current, None);
    e.cuelist(None, ListAction::Release, 1.0).unwrap();
    tick(&mut e, 1.0);
    assert!(!e.playback_state(2).unwrap().is_active());
}

#[test]
fn cue_27_without_a_connected_list_they_are_refused() {
    let mut e = common::church();
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 1.0)])]);
    for action in [
        ListAction::Go,
        ListAction::Back,
        ListAction::Stop,
        ListAction::Goto(q(1.0)),
        ListAction::Next(q(1.0)),
        ListAction::Release,
    ] {
        let err = e.cuelist(None, action, 0.0).unwrap_err();
        assert_eq!(err.to_string(), "No cue list connected");
    }
}

// ---- CUE-49: refusals and determinism --------------------------------------------------------

/// A list with fades, a link and tracking, driven through Go, Stop, Back and the fader.
fn busy(e: &mut Engine) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    for i in 0..=320u32 {
        let t = f64::from(i) * TICK;
        match i {
            0 => e.set_fader(1, 1.0, t).unwrap(),
            40 | 120 | 200 => e.cuelist(Some(1), ListAction::Go, t).unwrap(),
            80 => e.cuelist(Some(1), ListAction::Stop, t).unwrap(),
            100 => e.cuelist(Some(1), ListAction::Go, t).unwrap(),
            160 => e.cuelist(Some(1), ListAction::Back, t).unwrap(),
            240 => e.set_fader(1, 0.4, t).unwrap(),
            _ => {}
        }
        e.tick(t);
        frames.push(frame(e));
    }
    frames
}

fn busy_list() -> Engine {
    let mut e = three();
    for (n, fade) in [(1.0, 1.0), (2.0, 2.5), (3.0, 0.5)] {
        change(
            &mut e,
            n,
            CueChange {
                fade_in: Some(fade),
                fade_out: Some(Some(fade)),
                ..CueChange::default()
            },
        );
    }
    change(
        &mut e,
        3.0,
        CueChange {
            link: Some(Link::After { offset: 0.5 }),
            ..CueChange::default()
        },
    );
    e
}

#[test]
fn cue_49_same_actions_give_the_same_frames() {
    let (mut a, mut b) = (busy_list(), busy_list());
    assert_eq!(busy(&mut a), busy(&mut b));
}

#[test]
fn cue_49_refused_actions_change_nothing() {
    let mut e = three();
    act(&mut e, ListAction::Go, 0.0);
    let (before, out) = (live(&e), frame(&e));
    for action in [
        ListAction::Back,
        ListAction::Goto(q(9.0)),
        ListAction::Next(q(0.5)),
    ] {
        assert!(e.cuelist(Some(1), action, 1.0).is_err());
    }
    assert!(e.cuelist(Some(99), ListAction::Go, 1.0).is_err());
    tick(&mut e, 1.0);
    assert_eq!((live(&e), frame(&e)), (before, out));
}

// ---- CUE-03, 05..08 with a running list ------------------------------------------------------

#[test]
fn cue_03_append_on_the_last_cue_makes_the_new_cue_next() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Goto(q(3.0)), 1.0);
    assert_eq!(next(&e), None);
    let out = frame(&e);
    program(&mut e, 204, "Dimmer", 1.0);
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear_selection();
    e.clear();
    tick(&mut e, 2.0);
    assert_eq!(next(&e), Some(4.0));
    assert_eq!(frame(&e), out, "the output does not change");
}

#[test]
fn cue_03_append_elsewhere_keeps_the_next_cue() {
    let mut e = three();
    act(&mut e, ListAction::Go, 0.0);
    program(&mut e, 204, "Dimmer", 1.0);
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    assert_eq!(next(&e), Some(2.0));
}

#[test]
fn cue_03_a_memory_on_stage_that_becomes_a_list_keeps_its_output() {
    let mut e = common::church();
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 1.0)])]);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    let out = frame(&e);
    program(&mut e, 202, "Dimmer", 1.0);
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear_selection();
    e.clear();
    run(&mut e, 0.525, 1.0);
    assert_eq!(frame(&e), out, "the output does not change");
    assert_eq!((current(&e), next(&e)), (Some(1.0), Some(2.0)));
}

#[test]
fn cue_05_insert_goes_after_the_current_cue_and_becomes_next() {
    let mut e = three();
    act(&mut e, ListAction::Goto(q(2.0)), 0.0);
    program(&mut e, 204, "Dimmer", 1.0);
    let insert = PlaybackRecord {
        add: Some(AddCue::Insert),
        ..PlaybackRecord::at(1, 1)
    };
    e.record_playback(&insert).unwrap();
    let numbers: Vec<f64> = (e.playback(1).unwrap().cues.iter())
        .map(|c| c.number.as_f64())
        .collect();
    assert_eq!(numbers, [1.0, 2.0, 2.5, 3.0]);
    assert_eq!((current(&e), next(&e)), (Some(2.0), Some(2.5)));
    act(&mut e, ListAction::Goto(q(3.0)), 1.0);
    e.record_playback(&insert).unwrap();
    assert_eq!(next(&e), Some(4.0), "⌊current⌋ + 1 after the last cue");
}

#[test]
fn cue_06_without_a_number_modes_act_on_the_current_cue() {
    let mut e = three();
    act(&mut e, ListAction::Goto(q(2.0)), 0.0);
    program(&mut e, 205, "Dimmer", 0.5);
    record(&mut e, None, RecordMode::Merge, None).unwrap();
    assert_eq!(hard(&e, 2.0, 205, "Dimmer"), Some(0.5));
    assert_eq!(hard(&e, 2.0, 202, "Dimmer"), Some(1.0));
    record(&mut e, None, RecordMode::Replace, None).unwrap();
    assert_eq!(hard(&e, 2.0, 202, "Dimmer"), None);
    assert_eq!(hard(&e, 2.0, 205, "Dimmer"), Some(0.5));
    assert_eq!(hard(&e, 1.0, 205, "Dimmer"), None);
}

#[test]
fn cue_07_deleting_the_current_cue_keeps_the_output_and_go_runs_the_one_after() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    let out = frame(&e);
    e.delete_cue(1, q(2.0)).unwrap();
    run(&mut e, 1.5, 2.0);
    assert_eq!(frame(&e), out);
    act(&mut e, ListAction::Go, 3.0);
    assert_eq!(current(&e), Some(3.0));
}

#[test]
fn cue_08_current_and_next_follow_their_cue() {
    let mut e = three();
    act(&mut e, ListAction::Goto(q(2.0)), 0.0);
    e.renumber_cue(1, q(2.0), q(5.0)).unwrap();
    assert_eq!((current(&e), next(&e)), (Some(5.0), Some(3.0)));
    e.renumber_cues(1).unwrap();
    assert_eq!((current(&e), next(&e)), (Some(3.0), Some(2.0)));
}

// ---- CUE-52: Update modes --------------------------------------------------------------------

/// Q1 par 201 at 50 % and wash 101 Pan 0.2; Q2 par 202; Q3 par 203; Q4 par 201 at 80 %.
fn update_list() -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.5), (101, "Pan", 0.2)]),
            cue(2.0, &[(202, "Dimmer", 1.0)]),
            cue(3.0, &[(203, "Dimmer", 1.0)]),
            cue(4.0, &[(201, "Dimmer", 0.8)]),
        ],
    );
    e
}

#[test]
fn cue_52_forwards_stores_in_the_cue_and_later_cues_track_it() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::Forwards),
    )
    .unwrap();
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), None);
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), Some(0.8));
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.5));
}

#[test]
fn cue_52_cue_only_protects_the_cue_after_it() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(
        hard(&e, 3.0, 201, "Dimmer"),
        Some(0.5),
        "the old state value"
    );
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), Some(0.8));
}

#[test]
fn cue_52_cue_only_on_an_attribute_the_state_did_not_hold() {
    let mut e = update_list();
    program(&mut e, 204, "Dimmer", 0.6);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    assert_eq!(hard(&e, 3.0, 204, "Dimmer"), Some(0.0), "HTP gets 0");
    program(&mut e, 102, "Pan", 0.7);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    assert_eq!(hard(&e, 2.0, 102, "Pan"), Some(0.7));
    assert_eq!(hard(&e, 3.0, 102, "Pan"), None, "LTP tracks on");
}

#[test]
fn cue_52_cue_only_leaves_a_cue_that_holds_it_or_blocks() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(3.0),
        RecordMode::Merge,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), Some(0.8), "Q4 holds it");
    change(
        &mut e,
        3.0,
        CueChange {
            track: Some(Track::Block),
            ..CueChange::default()
        },
    );
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), Some(0.3), "Q3 kept its own");
}

#[test]
fn cue_52_backwards_stores_where_the_value_tracks_from_and_protects() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::QuickMerge,
        Some(UpdateMode::Backwards),
    )
    .unwrap();
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.3), "the source cue");
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), None);
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), Some(0.5), "protected");
}

#[test]
fn cue_52_both_stores_where_the_value_tracks_from_without_protection() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::QuickMerge,
        Some(UpdateMode::Both),
    )
    .unwrap();
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), None);
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), None);
}

#[test]
fn cue_52_update_takes_the_cue_state_tracked_values_included() {
    // Owner, 2026-10-21.
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    also(&mut e, 205, "Dimmer", 0.9);
    record(
        &mut e,
        Some(2.0),
        RecordMode::QuickMerge,
        Some(UpdateMode::Forwards),
    )
    .unwrap();
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(hard(&e, 2.0, 205, "Dimmer"), None, "not in the state");
}

#[test]
fn cue_52_without_tracking_every_mode_stores_in_the_cue() {
    let mut e = update_list();
    options(
        &mut e,
        1,
        ListOptions {
            tracking: false,
            ..ListOptions::default()
        },
    );
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Merge,
        Some(UpdateMode::Backwards),
    )
    .unwrap();
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.5));
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), None);
    program(&mut e, 201, "Dimmer", 0.1);
    assert!(
        record(&mut e, Some(3.0), RecordMode::QuickMerge, None).is_err(),
        "Update without tracking takes only what Q3 holds"
    );
}

#[test]
fn cue_52_the_setting_is_the_default_mode() {
    let mut e = update_list();
    settings(
        &mut e,
        PlaybackSettingsChange {
            update_mode: Some(UpdateMode::CueOnly),
            ..PlaybackSettingsChange::default()
        },
    );
    program(&mut e, 201, "Dimmer", 0.3);
    record(&mut e, Some(2.0), RecordMode::Merge, None).unwrap();
    assert_eq!(hard(&e, 3.0, 201, "Dimmer"), Some(0.5));
}

#[test]
fn cue_52_replace_stores_the_new_contents_only() {
    let mut e = update_list();
    program(&mut e, 201, "Dimmer", 0.3);
    record(
        &mut e,
        Some(2.0),
        RecordMode::Replace,
        Some(UpdateMode::CueOnly),
    )
    .unwrap();
    let q2 = &e.playback(1).unwrap().cues[1];
    assert_eq!(q2.values, levels(&[(201, "Dimmer", 0.3)]));
    assert_eq!(
        hard(&e, 3.0, 201, "Dimmer"),
        None,
        "later cues track from it"
    );
}

// ---- CUE-53: tracking follows the stored order -----------------------------------------------

#[test]
fn cue_53_after_a_delete_later_cues_track_from_the_cue_before() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.5)]),
            cue(2.0, &[(201, "Dimmer", 1.0)]),
            cue(3.0, &[(202, "Dimmer", 1.0)]),
        ],
    );
    e.delete_cue(1, q(2.0)).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.cuelist(Some(1), ListAction::Goto(q(3.0)), 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    assert_eq!(dmx(&e, 21), 128);
}

/// List on 1.1: Q1 par 201 at 50 %, Q2 par 202 with a 5 s fade, running on Q2 at full.
fn on_q2() -> Engine {
    let mut e = common::church();
    let mut q2 = cue(2.0, &[(202, "Dimmer", 1.0)]);
    q2.fade_in = 5.0;
    add(&mut e, 1, 1, 1, vec![cue(1.0, &[(201, "Dimmer", 0.5)]), q2]);
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.0, 7.0);
    assert_eq!(dmx(&e, 21), 128);
    e
}

#[test]
fn cue_53_an_edit_to_the_current_state_is_on_stage_at_once() {
    let mut e = on_q2();
    program(&mut e, 201, "Dimmer", 0.2);
    record_clean(&mut e, Some(1.0), RecordMode::Merge, None);
    tick(&mut e, 7.025);
    assert_eq!(dmx(&e, 21), 51, "no fade");
}

#[test]
fn cue_53_a_cue_recorded_before_the_current_one_tracks_into_it() {
    let mut e = on_q2();
    program(&mut e, 201, "Dimmer", 0.2);
    e.record_playback(&PlaybackRecord {
        cue: Some(q(1.5)),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear_selection();
    e.clear();
    tick(&mut e, 7.025);
    assert_eq!(dmx(&e, 21), 51);
}

#[test]
fn cue_53_a_track_change_to_the_current_cue_is_on_stage_at_once() {
    let mut e = on_q2();
    change(
        &mut e,
        2.0,
        CueChange {
            track: Some(Track::Block),
            ..CueChange::default()
        },
    );
    tick(&mut e, 7.025);
    assert_eq!(dmx(&e, 21), 0, "Q1's par no longer tracks into Q2");
    assert_eq!(dmx(&e, 22), 255);
}

// ---- CUE-54: the Cue view and removing a hard value (VS3-05) ----------------------------------

fn viewed(e: &Engine, n: f64, fixture: u32, attribute: &str) -> Option<(f32, f64)> {
    let view = e.cue_view(1, q(n)).unwrap();
    view.get(&Item::fixture(fixture))
        .and_then(|a| a.get(attribute))
        .map(|v: &CueValue| match v.value {
            Stored::Value(Value::Level(l)) => (l, v.from.as_f64()),
            ref other => panic!("not a level: {other:?}"),
        })
}

#[test]
fn cue_54_view_shows_hard_and_tracked_values_with_their_cue() {
    let e = update_list();
    assert_eq!(
        viewed(&e, 3.0, 203, "Dimmer"),
        Some((1.0, 3.0)),
        "hard here"
    );
    assert_eq!(
        viewed(&e, 3.0, 201, "Dimmer"),
        Some((0.5, 1.0)),
        "tracked from Q1"
    );
    assert_eq!(viewed(&e, 3.0, 101, "Pan"), Some((0.2, 1.0)));
    assert_eq!(viewed(&e, 4.0, 201, "Dimmer"), Some((0.8, 4.0)));
    assert_eq!(
        viewed(&e, 1.0, 202, "Dimmer"),
        None,
        "nothing tracks backwards"
    );
}

#[test]
fn cue_54_view_without_tracking_is_the_cue_s_own_values() {
    let mut e = update_list();
    options(
        &mut e,
        1,
        ListOptions {
            tracking: false,
            ..ListOptions::default()
        },
    );
    assert_eq!(viewed(&e, 3.0, 201, "Dimmer"), None);
    assert_eq!(viewed(&e, 3.0, 203, "Dimmer"), Some((1.0, 3.0)));
}

#[test]
fn cue_54_view_follows_block() {
    let mut e = update_list();
    change(
        &mut e,
        3.0,
        CueChange {
            track: Some(Track::Block),
            ..CueChange::default()
        },
    );
    assert_eq!(viewed(&e, 3.0, 201, "Dimmer"), None);
    assert_eq!(viewed(&e, 3.0, 203, "Dimmer"), Some((1.0, 3.0)));
}

#[test]
fn cue_54_view_refuses_unknown_playback_or_cue() {
    let e = update_list();
    assert!(e.cue_view(1, q(9.0)).is_err());
    assert!(e.cue_view(99, q(1.0)).is_err());
}

#[test]
fn cue_54_remove_takes_a_hard_value_out_so_it_tracks_again() {
    let mut e = update_list();
    e.remove_cue_value(1, q(4.0), Item::fixture(201), Some("Dimmer"))
        .unwrap();
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), None);
    assert_eq!(viewed(&e, 4.0, 201, "Dimmer"), Some((0.5, 1.0)));
}

#[test]
fn cue_54_remove_without_attribute_takes_all_of_the_fixture() {
    let mut e = update_list();
    e.remove_cue_value(1, q(1.0), Item::fixture(101), None)
        .unwrap();
    assert_eq!(hard(&e, 1.0, 101, "Pan"), None);
    assert_eq!(
        hard(&e, 1.0, 201, "Dimmer"),
        Some(0.5),
        "other fixtures stay"
    );
}

#[test]
fn cue_54_remove_refuses_a_value_the_cue_does_not_hold() {
    let mut e = update_list();
    let before = e.playback(1).unwrap().clone();
    assert!(
        e.remove_cue_value(1, q(3.0), Item::fixture(201), Some("Dimmer"))
            .is_err(),
        "tracked"
    );
    assert!(e
        .remove_cue_value(1, q(3.0), Item::fixture(204), None)
        .is_err());
    assert!(e
        .remove_cue_value(1, q(9.0), Item::fixture(203), None)
        .is_err());
    assert_eq!(e.playback(1).unwrap(), &before);
}

#[test]
fn cue_54_remove_on_the_current_cue_is_on_stage_at_once() {
    let mut e = on_q2();
    e.remove_cue_value(1, q(2.0), Item::fixture(202), None)
        .unwrap();
    tick(&mut e, 7.025);
    assert_eq!(dmx(&e, 22), 0);
    assert_eq!(dmx(&e, 21), 128, "Q1 still tracks");
}

// ---- CUE-56, 57: As In ---------------------------------------------------------------------

/// CUE-56's example: list 1 on 1.1, Q2 par 201 at 80 % (DMX 204), Q3 at 20 % (DMX 51), Q3's
/// `fade_in` 3 s and nothing else set. The fader goes up at 0 (Q2 on stage); Go runs Q3.
fn as_in_list() -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(2.0, &[(201, "Dimmer", 0.8)]),
            Cue {
                fade_in: 3.0,
                ..cue(3.0, &[(201, "Dimmer", 0.2)])
            },
        ],
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(dmx(&e, 21), 204);
    e
}

fn near(e: &Engine, address: u16, expected: u8, what: &str) {
    let got = dmx(e, address);
    assert!(
        got.abs_diff(expected) <= 1,
        "{what}: DMX {address} is {got}, expected {expected}"
    );
}

#[test]
fn cue_56_as_in_falls_over_the_fade_in() {
    let mut e = as_in_list();
    assert_eq!(e.playback(1).unwrap().cues[1].fade_out, None);
    assert_eq!(e.playback(1).unwrap().cues[1].delay_out, None);
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 2.5);
    near(&e, 21, 128, "half-way over 3 s");
    run(&mut e, 2.525, 4.0);
    near(&e, 21, 51, "down after 3 s");
}

#[test]
fn cue_56_a_typed_fade_out_overrides_and_as_in_links_again() {
    let mut e = as_in_list();
    let set = |fade_out| CueChange {
        fade_out: Some(fade_out),
        ..CueChange::default()
    };
    change(&mut e, 3.0, set(Some(5.0)));
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 3.5);
    near(&e, 21, 128, "half-way over 5 s");
    run(&mut e, 3.525, 6.0);
    near(&e, 21, 51, "down after 5 s");

    change(&mut e, 3.0, set(None));
    assert_eq!(e.playback(1).unwrap().cues[1].fade_out, None);
    act(&mut e, ListAction::Goto(q(2.0)), 6.025);
    near(&e, 21, 204, "Q2 snaps back up");
    act(&mut e, ListAction::Go, 6.05);
    run(&mut e, 6.075, 7.55);
    near(&e, 21, 128, "half-way over 3 s again");
}

#[test]
fn cue_56_a_typed_zero_snaps_down() {
    let mut e = as_in_list();
    change(
        &mut e,
        3.0,
        CueChange {
            fade_out: Some(Some(0.0)),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 1.0);
    near(&e, 21, 51, "a zero is not As In");
}

/// Q1: par 201 at 80 %, par 202 at 0, wash 101 Pan at 0. Q2 sets par 201 to 0, par 202 to full,
/// Pan to full, with `delay` 1 and `fade_in` 2: only 201 falls.
fn crossing(delay_out: Option<f32>, fade_out: Option<f32>) -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.8), (101, "Pan", 0.0)]),
            Cue {
                delay: 1.0,
                fade_in: 2.0,
                delay_out,
                fade_out,
                ..cue(
                    2.0,
                    &[
                        (201, "Dimmer", 0.0),
                        (202, "Dimmer", 1.0),
                        (101, "Pan", 1.0),
                    ],
                )
            },
        ],
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    e
}

#[test]
fn cue_56_delay_out_as_in_is_the_delay() {
    let mut e = crossing(None, None);
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 2.0);
    near(&e, 21, 204, "holds for the delay");
    run(&mut e, 2.025, 3.0);
    near(&e, 21, 102, "half-way down: delay 1, fade 2");
}

#[test]
fn cue_56_a_falling_htp_waits_delay_out_and_the_rest_keeps_delay_and_fade_in() {
    let mut e = crossing(Some(3.0), Some(4.0));
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 3.0);
    near(&e, 22, 128, "rising HTP: delay 1, fade in 2");
    assert_eq!(dmx(&e, 2), 128, "LTP Pan: delay 1, fade in 2");
    near(&e, 21, 204, "falling HTP still waits");
    run(&mut e, 3.025, 4.0);
    near(&e, 21, 204, "delay out 3 ends now");
    run(&mut e, 4.025, 6.0);
    near(&e, 21, 102, "half-way over fade out 4");
    run(&mut e, 6.025, 8.0);
    assert_eq!(dmx(&e, 21), 0);
}

#[test]
fn cue_56_back_has_no_delay_out() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            Cue {
                delay: 5.0,
                delay_out: Some(5.0),
                fade_in: 2.0,
                ..cue(1.0, &[(201, "Dimmer", 0.2)])
            },
            cue(2.0, &[(201, "Dimmer", 1.0)]),
        ],
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 10.0);
    act(&mut e, ListAction::Go, 10.0);
    near(&e, 21, 255, "Q2 at once");
    act(&mut e, ListAction::Back, 11.0);
    run(&mut e, 11.025, 12.0);
    near(&e, 21, 153, "half-way 100 → 20 %, started at once");
}

#[test]
fn cue_56_the_duration_and_an_after_link_use_the_out_times() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 1.0)]),
            Cue {
                fade_in: 1.0,
                delay_out: Some(1.0),
                fade_out: Some(3.0),
                ..cue(2.0, &[(201, "Dimmer", 0.0)])
            },
            Cue {
                link: Link::After { offset: 0.0 },
                ..cue(3.0, &[(202, "Dimmer", 1.0)])
            },
        ],
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 3.0);
    assert!(
        (live(&e).progress - 0.5).abs() < 0.02,
        "2 of 4 s: {}",
        live(&e).progress
    );
    run(&mut e, 3.025, 4.9);
    assert_eq!(current(&e), Some(2.0), "the fall of 1 + 3 s still runs");
    run(&mut e, 4.925, 5.1);
    assert_eq!(current(&e), Some(3.0), "Q3 follows the fall");
}

#[test]
fn cue_56_group_times_replace_the_out_times() {
    let mut e = crossing(Some(9.0), Some(9.0));
    change(
        &mut e,
        2.0,
        CueChange {
            group_times: Some(BTreeMap::from([(
                AttributeGroup::I,
                GroupTime {
                    delay: 0.0,
                    fade: 2.0,
                },
            )])),
            ..CueChange::default()
        },
    );
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.025, 2.0);
    near(&e, 21, 102, "half-way over the group's 2 s");
}

#[test]
fn cue_56_a_chase_ignores_the_out_times() {
    let mut e = common::church();
    e.add_playback(Playback {
        kind: Kind::Chase,
        cues: vec![
            Cue {
                delay_out: Some(9.0),
                fade_out: Some(9.0),
                ..cue(1.0, &[(201, "Dimmer", 1.0)])
            },
            Cue {
                delay_out: Some(9.0),
                fade_out: Some(9.0),
                ..cue(2.0, &[(202, "Dimmer", 1.0)])
            },
        ],
        ..Playback::new(1, 1, 1, Values::new())
    });
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(dmx(&e, 21), 255);
    act(&mut e, ListAction::Go, 0.1);
    assert_eq!(
        dmx(&e, 21),
        0,
        "a step falls with the crossfade (0), at once"
    );
    assert_eq!(dmx(&e, 22), 255);
}

#[test]
fn cue_56_out_of_range_is_refused_as_a_whole() {
    let mut e = as_in_list();
    let before = e.playback(1).unwrap().clone();
    for delay_out in [601.0, -1.0] {
        let cue = CueChange {
            legend: Some("changed".into()),
            delay_out: Some(Some(delay_out)),
            ..CueChange::default()
        };
        assert!(e.change_cue(1, q(3.0), &cue).is_err());
        let playback = PlaybackChange {
            delay_out: Some(Some(delay_out)),
            ..PlaybackChange::default()
        };
        assert!(e.change_playback(1, &playback).is_err());
    }
    assert_eq!(e.playback(1).unwrap(), &before);
}

#[test]
fn cue_56_a_recorded_cue_is_as_in() {
    let mut e = common::church();
    settings(
        &mut e,
        PlaybackSettingsChange {
            fade_in: Some(3.0),
            ..PlaybackSettingsChange::default()
        },
    );
    program(&mut e, 201, "Dimmer", 0.8);
    record_clean(&mut e, Some(2.0), RecordMode::Replace, None);
    program(&mut e, 201, "Dimmer", 0.2);
    record_clean(&mut e, Some(3.0), RecordMode::Replace, None);
    let stored = e.playback(1).unwrap().cues[1].clone();
    assert_eq!((stored.fade_out, stored.delay_out), (None, None));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 4.0);
    near(&e, 21, 204, "Q2 up over 3 s");
    act(&mut e, ListAction::Go, 4.0);
    run(&mut e, 4.025, 5.5);
    near(&e, 21, 128, "Q3 down over the 3 s of fade in");
}

#[test]
fn cue_57_the_new_cue_times_are_as_in_until_a_time_is_set() {
    let mut e = common::church();
    let s = e.settings();
    assert_eq!((s.cue_fade_out, s.cue_delay_out), (None, None));
    settings(
        &mut e,
        PlaybackSettingsChange {
            fade_out: Some(Some(4.0)),
            delay_out: Some(Some(1.0)),
            ..PlaybackSettingsChange::default()
        },
    );
    let s = e.settings();
    assert_eq!((s.cue_fade_out, s.cue_delay_out), (Some(4.0), Some(1.0)));
    program(&mut e, 201, "Dimmer", 0.8);
    record_clean(&mut e, Some(1.0), RecordMode::Replace, None);
    let stored = e.playback(1).unwrap().cues[0].clone();
    assert_eq!((stored.fade_out, stored.delay_out), (Some(4.0), Some(1.0)));

    settings(&mut e, PlaybackSettingsChange::default());
    assert_eq!(
        e.settings().cue_fade_out,
        Some(4.0),
        "absent changes nothing"
    );
    settings(
        &mut e,
        PlaybackSettingsChange {
            fade_out: Some(None),
            delay_out: Some(None),
            ..PlaybackSettingsChange::default()
        },
    );
    program(&mut e, 201, "Dimmer", 0.2);
    record_clean(&mut e, Some(2.0), RecordMode::Replace, None);
    let stored = e.playback(1).unwrap().cues[1].clone();
    assert_eq!((stored.fade_out, stored.delay_out), (None, None));
}

#[test]
fn cue_57_a_setting_out_of_range_is_refused_as_a_whole() {
    let mut e = common::church();
    let before = e.settings().clone();
    let change = PlaybackSettingsChange {
        fade_in: Some(2.0),
        delay_out: Some(Some(601.0)),
        ..PlaybackSettingsChange::default()
    };
    assert!(e.set_playback_settings(&change).is_err());
    assert_eq!(e.settings(), &before);
}

// ---- PBK-47: Release fades HTP over the release time -----------------------------------------

#[test]
fn pbk_47_a_list_falls_from_where_its_fade_is() {
    let mut e = three();
    change(
        &mut e,
        1.0,
        CueChange {
            fade_in: Some(2.0),
            ..CueChange::default()
        },
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    run(&mut e, 0.025, 1.0);
    assert_eq!(dmx(&e, 21), 128, "halfway its cue fade");
    act(&mut e, ListAction::Release, 1.0);
    assert_eq!(dmx(&e, 21), 128);
    assert!(!e.playback_state(1).unwrap().is_active());
    assert!(e.playback_state(1).unwrap().is_releasing());
    assert_eq!(live(&e).current, None, "CUE-17 holds");
    run(&mut e, 1.025, 2.0);
    assert_eq!(dmx(&e, 21), 64, "the global release time, 2 s");
    run(&mut e, 2.025, 3.0);
    assert_eq!(dmx(&e, 21), 0);
    assert!(!e.playback_state(1).unwrap().is_releasing());
}

// ---- CUE-61: Off and On --------------------------------------------------------------------

// API: `Engine::set_cue_off(id, cue, item: Item, attribute: Option<&str>, off: bool)` moves a hard
// value (or all of an item's) between `Cue.values` and `Cue.dormant`; refused, changing nothing,
// when the side it comes from does not hold it.

fn dormant(e: &Engine, n: f64, fixture: u32, attribute: &str) -> Option<f32> {
    let cue = (e.playback(1).unwrap().cues.iter())
        .find(|c| c.number == q(n))
        .unwrap();
    cue.dormant
        .get(&Item::fixture(fixture))
        .and_then(|a| a.get(attribute))
        .map(|s| match s {
            Stored::Value(Value::Level(v)) => *v,
            other => panic!("not a level: {other:?}"),
        })
}

fn off(e: &mut Engine, n: f64, fixture: u32, attribute: Option<&str>, off: bool) {
    e.set_cue_off(1, q(n), Item::fixture(fixture), attribute, off)
        .unwrap();
}

#[test]
fn cue_61_off_moves_a_hard_value_out_of_play_and_on_brings_it_back() {
    let mut e = update_list();
    off(&mut e, 4.0, 201, Some("Dimmer"), true);
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), None);
    assert_eq!(dormant(&e, 4.0, 201, "Dimmer"), Some(0.8));
    assert_eq!(
        viewed(&e, 4.0, 201, "Dimmer"),
        Some((0.5, 1.0)),
        "it tracks as if the cue did not hold it"
    );
    off(&mut e, 4.0, 201, Some("Dimmer"), false);
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), Some(0.8));
    assert_eq!(dormant(&e, 4.0, 201, "Dimmer"), None);
    assert!(e.playback(1).unwrap().cues[3].dormant.is_empty());
}

#[test]
fn cue_61_without_an_attribute_it_moves_all_of_the_item() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(
                1.0,
                &[(101, "Pan", 0.2), (101, "Tilt", 0.3), (201, "Dimmer", 0.5)],
            ),
            cue(2.0, &[(201, "Dimmer", 1.0)]),
        ],
    );
    off(&mut e, 1.0, 101, None, true);
    assert_eq!(hard(&e, 1.0, 101, "Pan"), None);
    assert_eq!(dormant(&e, 1.0, 101, "Tilt"), Some(0.3));
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.5), "others stay");
    off(&mut e, 1.0, 101, None, false);
    assert_eq!(hard(&e, 1.0, 101, "Pan"), Some(0.2));
    assert_eq!(hard(&e, 1.0, 101, "Tilt"), Some(0.3));
}

#[test]
fn cue_61_a_tracked_value_or_one_that_is_not_there_is_refused() {
    let mut e = update_list();
    let before = e.playback(1).unwrap().clone();
    let item = Item::fixture(201);
    let tracked = e.set_cue_off(1, q(3.0), item, Some("Dimmer"), true);
    assert!(tracked
        .unwrap_err()
        .to_string()
        .contains("Q3 holds no Dimmer"));
    assert!(e.set_cue_off(1, q(3.0), item, None, true).is_err());
    assert!(e
        .set_cue_off(1, q(4.0), item, Some("Dimmer"), false)
        .is_err());
    assert!(e.set_cue_off(1, q(4.0), item, None, false).is_err());
    assert!(e.set_cue_off(1, q(9.0), item, None, true).is_err());
    assert!(e.set_cue_off(9, q(4.0), item, None, true).is_err());
    assert_eq!(e.playback(1).unwrap(), &before);
}

#[test]
fn cue_61_on_the_live_cue_it_shows_on_the_next_tick() {
    let mut e = on_q2();
    assert_eq!(dmx(&e, 22), 255);
    off(&mut e, 2.0, 202, Some("Dimmer"), true);
    tick(&mut e, 7.025);
    assert_eq!(dmx(&e, 22), 0);
    assert_eq!(dmx(&e, 21), 128, "Q1 still tracks");
    off(&mut e, 2.0, 202, Some("Dimmer"), false);
    tick(&mut e, 7.05);
    assert_eq!(dmx(&e, 22), 255);
}

#[test]
fn cue_61_go_into_a_cue_skips_a_dormant_value() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.5)]),
            cue(2.0, &[(201, "Dimmer", 1.0), (202, "Dimmer", 1.0)]),
        ],
    );
    off(&mut e, 2.0, 201, Some("Dimmer"), true);
    e.set_fader(1, 1.0, 0.0).unwrap();
    tick(&mut e, 0.0);
    assert_eq!(dmx(&e, 21), 128);
    act(&mut e, ListAction::Go, 1.0);
    run(&mut e, 1.0, 1.1);
    assert_eq!(dmx(&e, 21), 128, "the attribute tracks from Q1");
    assert_eq!(dmx(&e, 22), 255);
}

#[test]
fn cue_61_record_or_merge_stores_the_new_value_and_drops_the_dormant_one() {
    let mut e = update_list();
    off(&mut e, 1.0, 201, Some("Dimmer"), true);
    off(&mut e, 1.0, 101, Some("Pan"), true);
    program(&mut e, 201, "Dimmer", 0.3);
    record_clean(&mut e, Some(1.0), RecordMode::Merge, None);
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(dormant(&e, 1.0, 201, "Dimmer"), None);
    assert_eq!(
        dormant(&e, 1.0, 101, "Pan"),
        Some(0.2),
        "another attribute stays off"
    );
}

#[test]
fn cue_61_merge_on_a_list_without_tracking_drops_the_dormant_one_too() {
    let mut e = update_list();
    options(
        &mut e,
        1,
        ListOptions {
            tracking: false,
            ..ListOptions::default()
        },
    );
    off(&mut e, 4.0, 201, Some("Dimmer"), true);
    program(&mut e, 201, "Dimmer", 0.3);
    record_clean(&mut e, Some(4.0), RecordMode::Merge, None);
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), Some(0.3));
    assert_eq!(dormant(&e, 4.0, 201, "Dimmer"), None);
}

#[test]
fn cue_61_replace_drops_all_of_the_cues_dormant_values() {
    let mut e = update_list();
    off(&mut e, 1.0, 101, Some("Pan"), true);
    program(&mut e, 201, "Dimmer", 0.3);
    record_clean(&mut e, Some(1.0), RecordMode::Replace, None);
    assert_eq!(hard(&e, 1.0, 201, "Dimmer"), Some(0.3));
    assert!(e.playback(1).unwrap().cues[0].dormant.is_empty());
}

#[test]
fn cue_61_update_does_not_read_a_dormant_value() {
    let mut e = update_list();
    options(
        &mut e,
        1,
        ListOptions {
            tracking: false,
            ..ListOptions::default()
        },
    );
    off(&mut e, 4.0, 201, Some("Dimmer"), true);
    program(&mut e, 201, "Dimmer", 0.3);
    // Update stores only what the cue holds, and it does not hold this any more.
    let _ = record(&mut e, Some(4.0), RecordMode::QuickMerge, None);
    assert_eq!(hard(&e, 4.0, 201, "Dimmer"), None);
    assert_eq!(dormant(&e, 4.0, 201, "Dimmer"), Some(0.8));
}

#[test]
fn cue_61_copy_keeps_them_and_a_removed_fixture_takes_them_along() {
    let mut e = update_list();
    off(&mut e, 4.0, 201, Some("Dimmer"), true);
    e.copy_cue(1, q(4.0), q(5.0)).unwrap();
    assert_eq!(dormant(&e, 5.0, 201, "Dimmer"), Some(0.8));
    let usage = e.fixture_usage(&[201]);
    assert_eq!(usage.cues, 3, "Q1 and the dormant value in Q4 and Q5 count");
    e.patch_remove(&[201]).unwrap();
    assert_eq!(dormant(&e, 4.0, 201, "Dimmer"), None);
    assert!(e.playback(1).unwrap().cues[3].dormant.is_empty());
}

#[test]
fn cue_61_a_cue_left_with_only_a_dormant_value_of_a_gone_fixture_counts_as_empty() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.5)]),
            cue(2.0, &[(202, "Dimmer", 1.0)]),
        ],
    );
    off(&mut e, 2.0, 202, Some("Dimmer"), true);
    assert_eq!(e.fixture_usage(&[202]).empty_cues, 1);
    assert_eq!(e.fixture_usage(&[201]).empty_cues, 1);
}

#[test]
fn cue_61_a_new_engine_keeps_them_through_save_and_load() {
    let mut e = update_list();
    off(&mut e, 4.0, 201, Some("Dimmer"), true);
    let show = e.to_show(meta());
    let (loaded, _) = Engine::from_show(&show);
    assert_eq!(dormant(&loaded, 4.0, 201, "Dimmer"), Some(0.8));
}

// ---- PBK-48: Include a cue ------------------------------------------------------------------

/// List 1: Q1 par 201 at 50 %; Q2 par 202 full and par 203 at 40 %, the 203 off (CUE-61); Q3 par 204.
fn include_list() -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.5)]),
            cue(2.0, &[(202, "Dimmer", 1.0), (203, "Dimmer", 0.4)]),
            cue(3.0, &[(204, "Dimmer", 1.0)]),
        ],
    );
    off(&mut e, 2.0, 203, Some("Dimmer"), true);
    e
}

fn in_programmer(e: &Engine, fixture: u32, attribute: &str) -> Option<f32> {
    e.programmer()
        .stored(fixture, attribute)
        .map(|s| match s.value() {
            Value::Level(v) => v,
            other => panic!("not a level: {other:?}"),
        })
}

#[test]
fn pbk_48_a_named_cue_loads_its_hard_values_not_what_tracks_or_is_off() {
    let mut e = include_list();
    e.include_playback(1, Some(q(2.0)), None).unwrap();
    assert_eq!(in_programmer(&e, 202, "Dimmer"), Some(1.0));
    assert_eq!(in_programmer(&e, 201, "Dimmer"), None, "tracked from Q1");
    assert_eq!(in_programmer(&e, 203, "Dimmer"), None, "dormant");
    assert_eq!(e.programmer().items(), [Item::fixture(202)]);
}

#[test]
fn pbk_48_record_merge_after_it_turns_nothing_tracked_into_hard() {
    let mut e = include_list();
    e.include_playback(1, Some(q(2.0)), None).unwrap();
    e.set_programmer_value(202, "Dimmer", 0.3).unwrap();
    record(&mut e, Some(2.0), RecordMode::Merge, None).unwrap();
    assert_eq!(hard(&e, 2.0, 202, "Dimmer"), Some(0.3));
    assert_eq!(hard(&e, 2.0, 201, "Dimmer"), None);
    assert_eq!(dormant(&e, 2.0, 203, "Dimmer"), Some(0.4));
}

#[test]
fn pbk_48_without_a_cue_a_running_list_gives_its_current_and_one_that_is_off_is_refused() {
    let mut e = include_list();
    let refused = e.include_playback(1, None, None).unwrap_err();
    assert!(refused.to_string().starts_with("Name a cue"), "{refused}");
    assert!(e.programmer().is_empty(), "a refusal changes nothing");
    act(&mut e, ListAction::Go, 0.0);
    act(&mut e, ListAction::Go, 0.5); // CUE-68: past the Go guard
    assert_eq!(current(&e), Some(2.0));
    e.include_playback(1, None, None).unwrap();
    assert_eq!(in_programmer(&e, 202, "Dimmer"), Some(1.0));
    assert_eq!(in_programmer(&e, 201, "Dimmer"), None);
}

#[test]
fn pbk_48_without_a_cue_a_memory_gives_its_cue_in_the_cues_order() {
    let mut e = common::church();
    common::select(&mut e, &[203, 201]);
    e.set_programmer_value(203, "Dimmer", 0.7).unwrap();
    e.set_programmer_value(201, "Dimmer", 0.6).unwrap();
    let id = e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
    e.clear_selection();
    e.clear();
    e.include_playback(id, None, None).unwrap();
    assert_eq!(in_programmer(&e, 203, "Dimmer"), Some(0.7));
    assert_eq!(in_programmer(&e, 201, "Dimmer"), Some(0.6));
    assert_eq!(
        e.programmer().items(),
        [Item::fixture(203), Item::fixture(201)],
        "the selection in the cue's order"
    );
}

#[test]
fn pbk_48_values_there_are_overwritten_others_stay_and_it_is_on_stage_at_once() {
    let mut e = include_list();
    program(&mut e, 202, "Dimmer", 0.2);
    also(&mut e, 205, "Dimmer", 0.25);
    e.include_playback(1, Some(q(2.0)), None).unwrap();
    assert_eq!(in_programmer(&e, 202, "Dimmer"), Some(1.0));
    assert_eq!(in_programmer(&e, 205, "Dimmer"), Some(0.25));
    assert_eq!(e.programmer().items(), [Item::fixture(202)]);
    tick(&mut e, 0.0);
    assert_eq!(dmx(&e, 22), 255, "par 202 from the programmer, no fader up");
}

#[test]
fn pbk_48_a_reference_stays_a_reference() {
    let mut e = include_list();
    let reference = Stored::Reference(cmdmx_core::value::Reference {
        palette: 7,
        value: Value::Level(0.9),
    });
    let mut held = e.playback(1).unwrap().clone();
    held.cues[0]
        .values
        .entry(Item::fixture(201))
        .or_default()
        .insert("Dimmer".into(), reference);
    e.add_playback(held);
    e.include_playback(1, Some(q(1.0)), None).unwrap();
    assert_eq!(e.programmer().stored(201, "Dimmer"), Some(reference));
}

#[test]
fn pbk_48_the_mask_limits_it() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(101, "Dimmer", 0.5), (101, "Pan", 0.2)]),
            cue(2.0, &[(101, "Pan", 0.3)]),
        ],
    );
    e.include_playback(1, Some(q(1.0)), Some(&[AttributeGroup::I]))
        .unwrap();
    assert_eq!(in_programmer(&e, 101, "Dimmer"), Some(0.5));
    assert_eq!(in_programmer(&e, 101, "Pan"), None);
    e.clear_selection();
    e.clear();
    // Nothing of the mask in the cue: refused, the selection stays.
    common::select(&mut e, &[201]);
    let refused = e
        .include_playback(1, Some(q(2.0)), Some(&[AttributeGroup::I]))
        .unwrap_err();
    assert_eq!(refused.to_string(), "Q2 holds nothing to include");
    assert_eq!(e.programmer().items(), [Item::fixture(201)]);
}

#[test]
fn pbk_48_unknown_and_empty_are_refused() {
    let mut e = include_list();
    assert!(e.include_playback(99, None, None).is_err());
    assert!(e.include_playback(1, Some(q(9.0)), None).is_err());
    // Everything of Q2 off: nothing of its own to load.
    off(&mut e, 2.0, 202, Some("Dimmer"), true);
    let refused = e.include_playback(1, Some(q(2.0)), None).unwrap_err();
    assert_eq!(refused.to_string(), "Q2 holds nothing to include");
    assert!(e.programmer().is_empty());
}

// ---- CUE-68: a second Go too soon is ignored (TTN-05) --------------------------------------
//
// API these tests fix: `Settings::go_guard: f32` (s, default 0.5) and
// `PlaybackSettingsChange::go_guard: Option<f32>` (0–2, else refused as a whole). `cuelist`'s
// `now` is the time the daemon received the command. A Go that comes less than `go_guard` after
// the last Go the list accepted is refused with `CoreError::ListRefused("Go ignored: 0.3 s after
// the last Go (guard 0.5 s)")` and changes nothing. Back, Stop, Go to cue, Set next and a Go that
// resumes a paused list are never guarded.

fn guard(e: &mut Engine, seconds: f32) -> Result<(), cmdmx_core::CoreError> {
    e.set_playback_settings(&PlaybackSettingsChange {
        go_guard: Some(seconds),
        ..PlaybackSettingsChange::default()
    })
}

#[test]
fn cue_68_the_guard_is_half_a_second_by_default() {
    assert_eq!(cmdmx_core::engine::Settings::default().go_guard, 0.5);
}

#[test]
fn cue_68_a_second_go_within_the_guard_is_ignored_with_a_warning() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(current(&e), Some(1.0));
    let refused = e.cuelist(Some(1), ListAction::Go, 1.3).unwrap_err();
    assert_eq!(
        refused,
        cmdmx_core::CoreError::ListRefused(
            "Go ignored: 0.3 s after the last Go (guard 0.5 s)".into()
        )
    );
    tick(&mut e, 1.3);
    assert_eq!(current(&e), Some(1.0), "the second Go changed nothing");
    act(&mut e, ListAction::Go, 1.5);
    assert_eq!(
        current(&e),
        Some(2.0),
        "0.5 s after the last accepted Go is not too soon"
    );
}

#[test]
fn cue_68_a_refused_go_does_not_restart_the_guard() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    assert!(e.cuelist(Some(1), ListAction::Go, 1.4).is_err());
    act(&mut e, ListAction::Go, 1.6);
    assert_eq!(
        current(&e),
        Some(2.0),
        "counted from the Go at 1.0, not the refused one"
    );
}

#[test]
fn cue_68_a_guard_of_zero_is_titan() {
    let mut e = three();
    guard(&mut e, 0.0).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Go, 1.0);
    assert_eq!(current(&e), Some(2.0));
}

#[test]
fn cue_68_the_guard_is_set_from_zero_to_two_seconds() {
    let mut e = three();
    guard(&mut e, 2.0).unwrap();
    assert_eq!(e.settings().go_guard, 2.0);
    for bad in [-0.1, 2.1, f32::NAN] {
        assert!(guard(&mut e, bad).is_err(), "{bad}");
        assert_eq!(
            e.settings().go_guard,
            2.0,
            "a refused value changes nothing"
        );
    }
    guard(&mut e, 1.0).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    let refused = e.cuelist(Some(1), ListAction::Go, 1.7).unwrap_err();
    assert_eq!(
        refused,
        cmdmx_core::CoreError::ListRefused(
            "Go ignored: 0.7 s after the last Go (guard 1.0 s)".into()
        )
    );
}

#[test]
fn cue_68_back_goto_next_and_stop_are_never_guarded() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Go, 1.5);
    assert_eq!(current(&e), Some(2.0));
    act(&mut e, ListAction::Back, 1.6);
    assert_eq!(current(&e), Some(1.0));
    act(&mut e, ListAction::Goto(q(3.0)), 1.65);
    assert_eq!(current(&e), Some(3.0));
    e.cuelist(Some(1), ListAction::Next(q(2.0)), 1.7).unwrap();
    e.cuelist(Some(1), ListAction::Stop, 1.75).unwrap();
}

#[test]
fn cue_68_a_go_that_resumes_a_paused_chase_is_never_guarded() {
    let mut e = common::church();
    e.add_playback(Playback {
        kind: Kind::Chase,
        cues: vec![
            cue(1.0, &[(201, "Dimmer", 1.0)]),
            cue(2.0, &[(202, "Dimmer", 1.0)]),
        ],
        ..Playback::new(1, 1, 1, Values::new())
    });
    e.set_fader(1, 1.0, 0.0).unwrap();
    act(&mut e, ListAction::Go, 1.0);
    act(&mut e, ListAction::Stop, 1.1);
    assert!(live(&e).paused);
    act(&mut e, ListAction::Go, 1.2);
    assert!(!live(&e).paused, "resumed 0.2 s after the Go");
    assert!(
        e.cuelist(Some(1), ListAction::Go, 1.3).is_err(),
        "a resume is a Go the list accepted, so the guard counts from it"
    );
}

#[test]
fn cue_68_each_list_has_its_own_guard() {
    let mut e = three();
    add(
        &mut e,
        2,
        1,
        2,
        vec![
            cue(1.0, &[(204, "Dimmer", 1.0)]),
            cue(2.0, &[(205, "Dimmer", 1.0)]),
        ],
    );
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.cuelist(Some(1), ListAction::Go, 1.0).unwrap();
    e.cuelist(Some(2), ListAction::Go, 1.1).unwrap();
}

#[test]
fn cue_68_a_handle_button_go_is_guarded_too() {
    let mut e = three(); // best practice: the upper button of a cue list is Go (CUE-25)
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.press_button(1, HandleButton::Upper, true, 1.0).unwrap();
    tick(&mut e, 1.0);
    assert!(e.press_button(1, HandleButton::Upper, true, 1.2).is_err());
    tick(&mut e, 1.2);
    assert_eq!(current(&e), Some(1.0));
}
