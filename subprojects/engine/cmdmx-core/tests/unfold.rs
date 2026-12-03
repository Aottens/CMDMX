//! Unfold (UNF-01, IDEA-46, P1-46): `specs/modules/cuelists.md` CUE-70..74. The frame over time
//! (an unfolded fader's times, Flash on both buttons, leaving with the release time) is in the
//! scenarios `tests/scenarios/CUE-72-*.json` and `CUE-73-*.json`; these tests cover the live state,
//! the cue pages, refusals, what does not change on stage and the Insert numbering.
//!
//! API these tests fix:
//! - `Engine::set_unfold(id: Option<PlaybackId>, now) -> Result<(), CoreError>` (`unfold.set`,
//!   CUE-70, 73): `Some` unfolds a cue list or chase (a memory, a master or an unknown id is
//!   refused and changes nothing), `None` leaves.
//! - `Engine::unfold() -> Option<Unfold>` with `Unfold { playback, cue_page, cue_pages }`
//!   (`Debug, Clone, Copy, PartialEq`, in `playback`).
//! - `Engine::unfold_slots() -> Vec<UnfoldSlot>`: the `faders_per_page` slots of the current cue
//!   page, `UnfoldSlot::{Cue(CueNumber), Append, Empty}` (`Debug, Clone, Copy, PartialEq`, in
//!   `playback`); empty while nothing is unfolded.
//! - `Engine::set_page(n)` while unfolded moves the cue page (1..=cue_pages, else refused);
//!   `Engine::page()` stays the playback page, which shows again when Unfold is left.
//! - `Engine::set_cue_fader(id, cue, level, now)` and `Engine::press_cue_button(id, cue,
//!   HandleButton, on, now)` (CUE-72): refused when `id` is not unfolded or holds no such cue.
//! - `Engine::cue_state(id, cue) -> Option<&PlaybackState>`: the unfolded cue's own source.
//! - `PlaybackRecord::before: Option<CueNumber>` with `add: Some(AddCue::Insert)` (CUE-74).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::palette::RecordMode;
use cmdmx_core::playback::{
    AddCue, Cue, CueNumber, HandleButton, Kind, Link, ListAction, ListOptions, MasterKind, Paging,
    Playback, PlaybackChange, PlaybackRecord, Unfold, UnfoldSlot, Values,
};
use cmdmx_core::show::Meta;
use common::dmx;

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

fn add(e: &mut Engine, id: u32, page: u16, slot: u16, cues: Vec<Cue>) {
    e.add_playback(Playback {
        cues,
        ..Playback::new(id, page, slot, Values::new())
    });
}

fn tracking(e: &mut Engine, id: u32, on: bool) {
    e.change_playback(
        id,
        &PlaybackChange {
            list: Some(ListOptions {
                tracking: on,
                ..ListOptions::default()
            }),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
}

/// The church rig with list 1 on 1.1: Q1 par 201 at 0.4, Q2 par 202 at 0.8, Q3 par 203 at full,
/// zero times, tracking on. Pars 201, 202, 203 are DMX 21, 22, 23.
fn three() -> Engine {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 0.4)]),
            cue(2.0, &[(202, "Dimmer", 0.8)]),
            cue(3.0, &[(203, "Dimmer", 1.0)]),
        ],
    );
    e
}

/// List 1 on 1.1 with Q1..Qn, par 201 at 1/n·k in Qk.
fn many(n: u32) -> Engine {
    let mut e = common::church();
    let cues = (1..=n)
        .map(|k| cue(f64::from(k), &[(201, "Dimmer", k as f32 / n as f32)]))
        .collect();
    add(&mut e, 1, 1, 1, cues);
    e
}

fn meta() -> Meta {
    Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    }
}

fn frame(e: &Engine) -> Vec<u8> {
    e.frame(1).unwrap().slots().to_vec()
}

fn slots(e: &Engine) -> Vec<UnfoldSlot> {
    e.unfold_slots()
}

fn cues(range: std::ops::RangeInclusive<u32>) -> Vec<UnfoldSlot> {
    range.map(|n| UnfoldSlot::Cue(q(f64::from(n)))).collect()
}

fn level(e: &Engine, id: u32, n: f64) -> f32 {
    e.cue_state(id, q(n)).map_or(0.0, |s| s.level)
}

fn active(e: &Engine, id: u32, n: f64) -> bool {
    e.cue_state(id, q(n)).is_some_and(|s| s.is_active())
}

fn numbers(e: &Engine, id: u32) -> Vec<f64> {
    (e.playback(id).unwrap().cues.iter())
        .map(|c| c.number.as_f64())
        .collect()
}

fn program(e: &mut Engine, fixture: u32, level: f32) {
    e.clear_selection();
    e.clear();
    common::select(e, &[fixture]);
    e.set_programmer_value(fixture, "Dimmer", level).unwrap();
}

fn insert_before(e: &mut Engine, n: f64) -> Result<u32, cmdmx_core::CoreError> {
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Insert),
        before: Some(q(n)),
        ..PlaybackRecord::at(1, 1)
    })
}

// ---- CUE-70 Unfold a list ----------------------------------------------------------------------

#[test]
fn cue_70_unfold_a_list_and_leave_it() {
    let mut e = three();
    assert_eq!(e.unfold(), None);
    e.set_unfold(Some(1), 0.0).unwrap();
    assert_eq!(
        e.unfold(),
        Some(Unfold {
            playback: 1,
            cue_page: 1,
            cue_pages: 1
        })
    );
    e.set_unfold(None, 0.1).unwrap();
    assert_eq!(e.unfold(), None);
    assert!(e.unfold_slots().is_empty());
}

#[test]
fn cue_70_a_chase_unfolds() {
    let mut e = three();
    e.change_playback(
        1,
        &PlaybackChange {
            kind: Some(Kind::Chase),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.set_unfold(Some(1), 0.0).unwrap();
    assert_eq!(e.unfold().map(|u| u.playback), Some(1));
}

#[test]
fn cue_70_a_memory_a_master_or_an_unknown_id_is_refused_and_changes_nothing() {
    let mut e = three();
    add(&mut e, 3, 1, 3, vec![cue(1.0, &[(204, "Dimmer", 1.0)])]);
    let err = e.set_unfold(Some(3), 0.0).unwrap_err().to_string();
    assert!(
        err.contains("Unfold needs a cue list or chase: 1.3 holds one cue"),
        "{err}"
    );
    let master = e.record_master(1, 4, MasterKind::Bpm, 1).unwrap();
    assert!(e.set_unfold(Some(master), 0.0).is_err());
    assert!(e.set_unfold(Some(99), 0.0).is_err());
    assert_eq!(e.unfold(), None);
    // A refusal while a list is unfolded leaves it unfolded.
    e.set_unfold(Some(1), 0.0).unwrap();
    assert!(e.set_unfold(Some(3), 0.0).is_err());
    assert_eq!(e.unfold().map(|u| u.playback), Some(1));
}

#[test]
fn cue_70_entering_changes_nothing_on_stage() {
    let mut e = three();
    // A memory on 1.2, a Locked memory on 2.8, the list running at Q2.
    add(&mut e, 2, 1, 2, vec![cue(1.0, &[(205, "Dimmer", 1.0)])]);
    add(&mut e, 4, 2, 8, vec![cue(1.0, &[(206, "Dimmer", 0.6)])]);
    e.change_playback(
        4,
        &PlaybackChange {
            paging: Some(Paging::Locked),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    for id in [1, 2, 4] {
        e.set_fader(id, 1.0, 0.0).unwrap();
    }
    e.tick(0.0);
    e.cuelist(Some(1), ListAction::Go, 0.1).unwrap();
    e.tick(0.1);
    let before = frame(&e);
    let live = e.list_live(1);
    let states: Vec<(f32, bool)> = [1, 2, 4]
        .iter()
        .map(|id| {
            let s = e.playback_state(*id).unwrap();
            (s.level, s.is_active())
        })
        .collect();
    e.set_unfold(Some(1), 0.2).unwrap();
    e.tick(0.2);
    e.tick(0.3);
    assert_eq!(frame(&e), before);
    assert_eq!(e.list_live(1), live);
    let after: Vec<(f32, bool)> = [1, 2, 4]
        .iter()
        .map(|id| {
            let s = e.playback_state(*id).unwrap();
            (s.level, s.is_active())
        })
        .collect();
    assert_eq!(after, states);
}

#[test]
fn cue_70_unfold_is_not_saved() {
    let mut e = three();
    let saved_before = e.to_show(meta()).playbacks.playbacks.len();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(2.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    let show = e.to_show(meta());
    assert_eq!(
        show.playbacks.playbacks.len(),
        saved_before,
        "an unfolded cue's source is not a playback of the show"
    );
    assert!(e.playbacks().all(|p| p.id == 1));
    let (opened, _) = Engine::from_show(&show);
    assert_eq!(opened.unfold(), None);
}

#[test]
fn cue_70_unfold_is_not_undoable() {
    let mut e = three();
    let state = e.edit_state();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.restore_edit_state(state);
    e.tick(0.025);
    assert_eq!(
        e.unfold().map(|u| u.playback),
        Some(1),
        "restore leaves Unfold"
    );
    assert_eq!(level(&e, 1, 1.0), 1.0, "and the raised fader");
    assert_eq!(dmx(&e, 21), 102);
}

#[test]
fn cue_70_unfolding_another_list_leaves_the_first() {
    let mut e = three();
    add(
        &mut e,
        5,
        1,
        5,
        vec![
            cue(1.0, &[(206, "Dimmer", 1.0)]),
            cue(2.0, &[(207, "Dimmer", 1.0)]),
        ],
    );
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 21), 102);
    e.set_unfold(Some(5), 0.1).unwrap();
    e.tick(0.1);
    assert_eq!(e.unfold().map(|u| u.playback), Some(5));
    assert_eq!(level(&e, 1, 1.0), 0.0);
    assert!(!active(&e, 1, 1.0));
    assert_eq!(dmx(&e, 21), 0);
}

// ---- CUE-71 Cue pages --------------------------------------------------------------------------

#[test]
fn cue_71_seven_cues_fill_cue_page_1_with_the_append_slot_on_8() {
    let mut e = many(7);
    let fpp = e.settings().faders_per_page;
    assert_eq!(fpp, 8);
    e.set_unfold(Some(1), 0.0).unwrap();
    let mut want = cues(1..=7);
    want.push(UnfoldSlot::Append);
    assert_eq!(slots(&e), want);
    assert_eq!(e.unfold().unwrap().cue_pages, 1);
}

#[test]
fn cue_71_append_q8_makes_two_cue_pages() {
    let mut e = many(7);
    e.set_unfold(Some(1), 0.0).unwrap();
    program(&mut e, 208, 1.0);
    e.record_playback(&PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    assert_eq!(e.unfold().unwrap().cue_pages, 2);
    assert_eq!(slots(&e), cues(1..=8));
    e.set_page(2).unwrap();
    let mut want = vec![UnfoldSlot::Append];
    want.extend(std::iter::repeat_n(UnfoldSlot::Empty, 7));
    assert_eq!(slots(&e), want);
}

#[test]
fn cue_71_cue_pages_count_faders_per_page() {
    let mut e = Engine::new(Settings {
        faders_per_page: 4,
        ..Settings::default()
    });
    let cues: Vec<Cue> = (1..=7).map(|n| cue(f64::from(n), &[])).collect();
    add(&mut e, 1, 1, 1, cues);
    e.set_unfold(Some(1), 0.0).unwrap();
    assert_eq!(e.unfold().unwrap().cue_pages, 2, "⌈(7 + 1) / 4⌉");
    assert_eq!(slots(&e).len(), 4);
    e.set_page(2).unwrap();
    assert_eq!(
        slots(&e),
        [
            UnfoldSlot::Cue(q(5.0)),
            UnfoldSlot::Cue(q(6.0)),
            UnfoldSlot::Cue(q(7.0)),
            UnfoldSlot::Append
        ]
    );
}

#[test]
fn cue_71_page_set_moves_cue_pages_and_the_playback_page_comes_back() {
    let mut e = many(9);
    e.set_page(3).unwrap();
    e.set_unfold(Some(1), 0.0).unwrap();
    assert_eq!(
        e.unfold().unwrap().cue_page,
        1,
        "Unfold opens on cue page 1"
    );
    assert_eq!(e.unfold().unwrap().cue_pages, 2);
    e.set_page(2).unwrap();
    assert_eq!(e.unfold().unwrap().cue_page, 2);
    assert_eq!(slots(&e)[0], UnfoldSlot::Cue(q(9.0)));
    assert_eq!(slots(&e)[1], UnfoldSlot::Append);
    assert_eq!(
        e.set_page(3).unwrap_err().to_string(),
        "cue page 3 does not exist (the list on 1.1 has 1 to 2)",
        "only two cue pages"
    );
    assert!(e.set_page(0).is_err());
    assert_eq!(e.unfold().unwrap().cue_page, 2);
    assert_eq!(e.page(), 3);
    e.set_unfold(None, 0.1).unwrap();
    assert_eq!(e.page(), 3, "the playback page that showed before");
}

#[test]
fn cue_71_a_locked_slot_shows_a_cue() {
    let mut e = three();
    add(&mut e, 4, 2, 1, vec![cue(1.0, &[(206, "Dimmer", 1.0)])]);
    e.change_playback(
        4,
        &PlaybackChange {
            paging: Some(Paging::Locked),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.set_unfold(Some(1), 0.0).unwrap();
    assert_eq!(slots(&e)[0], UnfoldSlot::Cue(q(1.0)));
    e.set_unfold(None, 0.1).unwrap();
    assert_eq!(e.page_slots()[0], Some(4), "the lock is back");
}

#[test]
fn cue_71_slots_follow_the_number_order_at_every_change() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.delete_cue(1, q(2.0)).unwrap();
    assert_eq!(
        &slots(&e)[..3],
        [
            UnfoldSlot::Cue(q(1.0)),
            UnfoldSlot::Cue(q(3.0)),
            UnfoldSlot::Append
        ]
    );
    e.renumber_cue(1, q(1.0), q(4.0)).unwrap();
    assert_eq!(
        &slots(&e)[..3],
        [
            UnfoldSlot::Cue(q(3.0)),
            UnfoldSlot::Cue(q(4.0)),
            UnfoldSlot::Append
        ]
    );
    program(&mut e, 204, 1.0);
    insert_before(&mut e, 3.0).unwrap();
    assert_eq!(slots(&e)[0], UnfoldSlot::Cue(q(1.5)));
}

// ---- CUE-72 An unfolded fader ---------------------------------------------------------------

#[test]
fn cue_72_a_raised_fader_plays_the_cue_state_beside_the_list() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    // Tracking on: Q3's state holds Q1's and Q2's levels.
    assert_eq!((dmx(&e, 21), dmx(&e, 22), dmx(&e, 23)), (102, 204, 255));
    assert_eq!(level(&e, 1, 3.0), 1.0);
    assert!(active(&e, 1, 3.0));
    // Beside the list, never through it.
    assert_eq!(e.list_live(1).unwrap().current, None);
    assert!(!e.playback_state(1).is_some_and(|s| s.is_active()));
}

#[test]
fn cue_72_tracking_off_plays_the_cues_own_values() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!((dmx(&e, 21), dmx(&e, 22), dmx(&e, 23)), (0, 0, 255));
}

#[test]
fn cue_72_the_fader_is_the_level_and_zero_kills() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 0.5, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 23), 128);
    e.set_cue_fader(1, q(3.0), 0.0, 0.1).unwrap();
    e.tick(0.1);
    assert_eq!(dmx(&e, 23), 0);
    assert!(!active(&e, 1, 3.0));
}

#[test]
fn cue_72_two_raised_faders_merge_htp() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!((dmx(&e, 21), dmx(&e, 23)), (102, 255));
    e.set_cue_fader(1, q(3.0), 0.0, 0.1).unwrap();
    e.tick(0.1);
    assert_eq!((dmx(&e, 21), dmx(&e, 23)), (102, 0), "Q1 stays up");
}

#[test]
fn cue_72_what_the_list_outputs_stays_underneath() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.cuelist(Some(1), ListAction::Goto(q(2.0)), 0.0).unwrap();
    e.tick(0.025);
    assert_eq!(dmx(&e, 22), 204);
    e.set_unfold(Some(1), 0.05).unwrap();
    e.set_cue_fader(1, q(3.0), 1.0, 0.05).unwrap();
    e.tick(0.05);
    assert_eq!((dmx(&e, 22), dmx(&e, 23)), (204, 255));
    assert_eq!(
        e.list_live(1).unwrap().current,
        Some(q(2.0)),
        "no current cue moved"
    );
    e.set_cue_fader(1, q(3.0), 0.0, 0.1).unwrap();
    e.tick(0.1);
    assert_eq!((dmx(&e, 22), dmx(&e, 23)), (204, 0));
}

#[test]
fn cue_72_a_raised_fader_follows_no_link() {
    let mut e = three();
    e.change_cue(
        1,
        q(2.0),
        &cmdmx_core::playback::CueChange {
            link: Some(Link::After { offset: 0.0 }),
            ..Default::default()
        },
    )
    .unwrap();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    for i in 0..40 {
        e.tick(f64::from(i) * 0.025);
    }
    assert_eq!((dmx(&e, 21), dmx(&e, 22)), (102, 0));
    assert_eq!(e.list_live(1).unwrap().current, None);
}

#[test]
fn cue_72_both_buttons_flash_whatever_handle_buttons_say() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    for button in [HandleButton::Upper, HandleButton::Lower] {
        e.press_cue_button(1, q(3.0), button, true, 0.0).unwrap();
        e.tick(0.0);
        assert_eq!(dmx(&e, 23), 255, "{button:?} flashes");
        assert!(active(&e, 1, 3.0));
        e.press_cue_button(1, q(3.0), button, false, 0.1).unwrap();
        e.tick(0.1);
        assert_eq!(dmx(&e, 23), 0, "{button:?} let go");
        assert_eq!(e.list_live(1).unwrap().current, None, "no Go on the list");
    }
}

#[test]
fn cue_72_refused_when_not_unfolded_or_without_that_cue() {
    let mut e = three();
    assert!(
        e.set_cue_fader(1, q(1.0), 1.0, 0.0).is_err(),
        "not unfolded"
    );
    e.set_unfold(Some(1), 0.0).unwrap();
    assert!(e.set_cue_fader(1, q(7.0), 1.0, 0.0).is_err(), "no Q7");
    assert!(
        e.set_cue_fader(2, q(1.0), 1.0, 0.0).is_err(),
        "not the unfolded list"
    );
    assert!(
        (e.press_cue_button(1, q(7.0), HandleButton::Upper, true, 0.0)).is_err(),
        "no Q7"
    );
    assert!(
        e.set_cue_fader(1, q(1.0), 1.5, 0.0).is_err(),
        "level out of range"
    );
}

#[test]
fn cue_72_a_fader_left_up_when_its_cue_page_goes_away_keeps_playing() {
    let mut e = many(9);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.set_page(2).unwrap();
    e.tick(0.1);
    assert!(active(&e, 1, 1.0));
    assert_eq!(dmx(&e, 21), 28, "Q1 at 1/9");
}

// ---- CUE-73 Leaving ------------------------------------------------------------------------

#[test]
fn cue_73_leaving_pulls_every_raised_fader_down() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(1.0), 1.0, 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 0.5, 0.0).unwrap();
    e.tick(0.0);
    e.set_unfold(None, 0.1).unwrap();
    e.tick(0.1);
    for n in [1.0, 3.0] {
        assert_eq!(level(&e, 1, n), 0.0);
        assert!(!active(&e, 1, n));
    }
    assert_eq!((dmx(&e, 21), dmx(&e, 23)), (0, 0));
}

#[test]
fn cue_73_deleting_the_list_leaves() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(2.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.delete_playback(1).unwrap();
    e.tick(0.1);
    assert_eq!(e.unfold(), None);
    assert_eq!(dmx(&e, 22), 0);
}

#[test]
fn cue_73_an_undo_that_removes_the_list_leaves() {
    let mut e = common::church();
    let state = e.edit_state();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 1.0)]),
            cue(2.0, &[(202, "Dimmer", 1.0)]),
        ],
    );
    e.set_unfold(Some(1), 0.0).unwrap();
    e.restore_edit_state(state);
    assert_eq!(e.unfold(), None);
}

#[test]
fn cue_73_a_cue_deleted_with_its_fader_up_is_released() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(2.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(dmx(&e, 22), 204);
    e.delete_cue(1, q(2.0)).unwrap();
    e.tick(0.1);
    assert_eq!(dmx(&e, 22), 0);
    assert!(e.cue_state(1, q(2.0)).is_none_or(|s| !s.is_active()));
}

#[test]
fn cue_73_a_new_show_has_nothing_unfolded() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    let (fresh, _) = e.new_keeping(cmdmx_core::engine::Keep::Looks);
    assert_eq!(fresh.unfold(), None);
}

// ---- CUE-74 Editing through an unfolded slot -------------------------------------------------

#[test]
fn cue_74_insert_before_numbers_halfway() {
    let mut e = three();
    e.set_unfold(Some(1), 0.0).unwrap();
    program(&mut e, 204, 1.0);
    insert_before(&mut e, 3.0).unwrap();
    assert_eq!(numbers(&e, 1), [1.0, 2.0, 2.5, 3.0]);
    insert_before(&mut e, 1.0).unwrap();
    assert_eq!(
        numbers(&e, 1),
        [0.5, 1.0, 2.0, 2.5, 3.0],
        "first cue: n / 2"
    );
    insert_before(&mut e, 2.5).unwrap();
    assert_eq!(numbers(&e, 1), [0.5, 1.0, 2.0, 2.25, 2.5, 3.0]);
    insert_before(&mut e, 2.25).unwrap();
    assert_eq!(
        numbers(&e, 1),
        [0.5, 1.0, 2.0, 2.125, 2.25, 2.5, 3.0],
        "2.125 has three decimals"
    );
    insert_before(&mut e, 2.125).unwrap();
    assert!(
        numbers(&e, 1).contains(&2.062),
        "2.0625 cut to three decimals: {:?}",
        numbers(&e, 1)
    );
}

#[test]
fn cue_74_insert_before_is_refused_when_no_number_fits() {
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(1.0, &[(201, "Dimmer", 1.0)]),
            cue(1.001, &[(202, "Dimmer", 1.0)]),
        ],
    );
    program(&mut e, 204, 1.0);
    assert!(insert_before(&mut e, 1.001).is_err(), "1.0005 cuts to Q1");
    assert_eq!(numbers(&e, 1), [1.0, 1.001]);
    let mut e = common::church();
    add(
        &mut e,
        1,
        1,
        1,
        vec![
            cue(0.001, &[(201, "Dimmer", 1.0)]),
            cue(1.0, &[(202, "Dimmer", 1.0)]),
        ],
    );
    program(&mut e, 204, 1.0);
    assert!(insert_before(&mut e, 0.001).is_err(), "0.0005 cuts to 0");
    assert!(insert_before(&mut e, 7.0).is_err(), "no Q7");
}

#[test]
fn cue_74_insert_before_leaves_the_next_cue() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.cuelist(Some(1), ListAction::Goto(q(1.0)), 0.0).unwrap();
    e.tick(0.025);
    assert_eq!(e.list_live(1).unwrap().next, Some(q(2.0)));
    program(&mut e, 204, 1.0);
    insert_before(&mut e, 3.0).unwrap();
    assert_eq!(e.list_live(1).unwrap().next, Some(q(2.0)), "unlike CUE-05");
}

#[test]
fn cue_74_before_goes_only_with_insert() {
    let mut e = three();
    program(&mut e, 204, 1.0);
    for add in [None, Some(AddCue::Append)] {
        let r = e.record_playback(&PlaybackRecord {
            add,
            before: Some(q(2.0)),
            ..PlaybackRecord::at(1, 1)
        });
        assert!(r.is_err(), "{add:?}");
    }
    assert_eq!(numbers(&e, 1), [1.0, 2.0, 3.0]);
}

#[test]
fn cue_74_record_to_an_unfolded_cue_edits_that_cue() {
    let mut e = three();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.cuelist(Some(1), ListAction::Goto(q(1.0)), 0.0).unwrap();
    e.tick(0.025);
    e.set_unfold(Some(1), 0.05).unwrap();
    program(&mut e, 205, 0.5);
    e.record_playback(&PlaybackRecord {
        mode: Some(RecordMode::Merge),
        cue: Some(q(3.0)),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    let q3 = &e.playback(1).unwrap().cues[2];
    assert!(
        q3.values.contains_key(&205.into()),
        "Q3, not the current Q1"
    );
    let q1 = &e.playback(1).unwrap().cues[0];
    assert!(!q1.values.contains_key(&205.into()));
}

#[test]
fn cue_72_a_source_is_reached_through_its_cue_not_by_id_but_release_all_reaches_it() {
    let mut e = three();
    tracking(&mut e, 1, false);
    e.set_unfold(Some(1), 0.0).unwrap();
    e.set_cue_fader(1, q(3.0), 1.0, 0.0).unwrap();
    e.tick(0.0);
    for id in [0xFFF0_0000, 0xFFF0_0001, u32::MAX] {
        assert!(e.set_fader(id, 0.0, 0.1).is_err(), "{id:#x}");
        assert!(e.set_flash(id, true, 0.1).is_err(), "{id:#x}");
        assert!(e.release_playback(id, 0.1).is_err(), "{id:#x}");
    }
    e.tick(0.1);
    assert_eq!(dmx(&e, 23), 255);
    e.release_scope(cmdmx_core::playback::ReleaseScope::All, 0.2)
        .unwrap();
    e.tick(0.2);
    assert!(!active(&e, 1, 3.0));
}
