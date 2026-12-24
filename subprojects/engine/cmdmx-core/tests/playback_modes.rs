//! Playback behaviour (VS2-21): `specs/modules/playbacks.md` PBK-15..23, 25..30. What reaches
//! the frame is mostly in the scenarios `tests/scenarios/PBK-*.json`; these tests cover the
//! state the IPC will show (active, releasing, Flash, Latch, DBO), references while fading and
//! the cases a scenario cannot express.
//!
//! API these tests fix (on top of VS2-20):
//! - `Engine::set_flash(id, on, now)`, `set_swop(id, on, now)`, `latch_flash(id, now)` (toggles,
//!   PBK-28), `release_playback(id, now)` (PBK-22), `set_dbo(on)`, `dbo()`.
//! - `PlaybackState`: `is_active()` (in the merge), `is_releasing()` (killed, its masked
//!   attributes still fading back, PBK-20), `flash` and `swop` (held), `latched`.
//! - Scenario actions `flash`/`swop {playback, on}`, `latch {playback}`, `release {playback}`,
//!   `dbo {on}`.
//! - Time model: *m* = effective level · fade-in progress (PBK-15); in mode 1 a fall of the
//!   target makes *m* fall linearly from its value at that tick at full scale per `fade_out`
//!   (PBK-16); every time counts from the tick in which the action reached the engine.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::attribute::AttributeGroup::{B, P};
use cmdmx_core::engine::{Engine, PlaybackSettingsChange};
use cmdmx_core::palette::{Cell, Record, RecordMode, Window};
use cmdmx_core::playback::{FaderMode, KillPoint, Kind, Playback, PlaybackRecord, Values};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::Meta;
use cmdmx_core::value::{Reference, Stored, Value};

const TICK: f64 = 0.025;

/// `common::church()`: wash 101 at 1 (Dimmer 1, Pan 2–3, Tilt 4, Zoom 5), dimmers 201… from 21.
fn rig() -> Engine {
    common::church()
}

fn values(entries: &[(u32, &str, f32)]) -> Values {
    let mut v: Values = BTreeMap::new();
    for (id, name, level) in entries {
        v.entry((*id).into())
            .or_default()
            .insert((*name).to_string(), (*level).into());
    }
    v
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

fn ch(e: &Engine, address: u16) -> u8 {
    e.frame(1).unwrap().channel(address).unwrap()
}

fn active(e: &Engine, id: u32) -> bool {
    e.playback_state(id).unwrap().is_active()
}

fn releasing(e: &Engine, id: u32) -> bool {
    e.playback_state(id).unwrap().is_releasing()
}

// ---- PBK-19: kill point ---------------------------------------------------------------------

#[test]
fn pbk_19_fade_out_complete_keeps_the_playback_active_until_it_is_out() {
    let mut e = rig();
    let mut pb = Playback {
        fader_mode: FaderMode::Mode1,
        ..Playback::new(1, 1, 1, values(&[(101, "Dimmer", 1.0)]))
    };
    pb.cues[0].fade_out = Some(1.0);
    e.add_playback(pb);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.75);
    assert!(active(&e, 1), "still fading out");
    assert_eq!(ch(&e, 1), 191, "a quarter of the way down over 1 s");
    run(&mut e, 0.775, 1.6);
    assert!(!active(&e, 1), "killed once the fade-out is complete");
    assert_eq!(ch(&e, 1), 0);
}

#[test]
fn pbk_19_fader_at_zero_kills_at_once() {
    let mut e = rig();
    let mut pb = Playback {
        fader_mode: FaderMode::Mode1,
        kill_point: KillPoint::FaderAtZero,
        ..Playback::new(1, 1, 1, values(&[(101, "Dimmer", 1.0)]))
    };
    pb.cues[0].fade_out = Some(4.0);
    e.add_playback(pb);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.5);
    assert!(!active(&e, 1));
    assert_eq!(ch(&e, 1), 0);
}

// ---- PBK-17: a Mode 2 look at fader 0 is back where it came from (FIX-160) ---------------------

/// Playback 1 in fader mode 2 with Zoom 1.0 and Tilt 0.6 on wash 101, whose Zoom stands at 0.2
/// and Tilt at its default 0: what a hazer's Haze and Fan Speed are.
fn mode2_look() -> Engine {
    let mut e = rig();
    e.add_playback(Playback::new(9, 1, 8, values(&[(101, "Zoom", 0.2)])));
    e.add_playback(Playback {
        fader_mode: FaderMode::Mode2,
        ..Playback::new(1, 1, 1, values(&[(101, "Zoom", 1.0), (101, "Tilt", 0.6)]))
    });
    e.set_fader(9, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.set_fader(9, 0.0, TICK).unwrap();
    e.tick(TICK);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0));
    e
}

#[test]
fn pbk_17_mode2_goes_back_from_any_level_and_every_time() {
    let mut e = mode2_look();
    let mut t = 1.0;
    for level in [0.1, 0.5, 1.0, 0.1] {
        e.set_fader(1, level, t).unwrap();
        run(&mut e, t, t + 0.5);
        let up = ((0.2 + 0.8 * level) * 255.0_f32).round() as u8;
        assert_eq!(ch(&e, 5), up, "at {level}");
        e.set_fader(1, 0.0, t + 0.525).unwrap();
        e.tick(t + 0.525);
        assert!(!active(&e, 1) && !releasing(&e, 1));
        assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0), "the first tick, {level}");
        run(&mut e, t + 0.55, t + 0.9);
        assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0), "and after it, {level}");
        t += 1.0;
    }
}

#[test]
fn pbk_17_mode2_goes_back_with_a_slow_fader() {
    let mut e = mode2_look();
    for i in 0..=40 {
        let level = 1.0 - i as f32 / 40.0;
        let t = 1.0 + f64::from(i) * TICK;
        e.set_fader(1, level, t).unwrap();
        e.tick(t);
        let expected = ((0.2 + 0.8 * level) * 255.0).round() as u8;
        assert_eq!(ch(&e, 5), expected, "at {level}");
    }
    run(&mut e, 2.025, 2.5);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0));
}

#[test]
fn pbk_17_mode2_goes_back_at_either_kill_point_whatever_the_times() {
    for kill_point in [KillPoint::FadeOutComplete, KillPoint::FaderAtZero] {
        let mut e = mode2_look();
        let mut pb = Playback {
            fader_mode: FaderMode::Mode2,
            kill_point,
            ..Playback::new(2, 1, 2, values(&[(101, "Zoom", 1.0)]))
        };
        pb.cues[0].delay = 1.0;
        pb.cues[0].fade_in = 3.0;
        pb.cues[0].fade_out = Some(4.0);
        e.add_playback(pb);
        e.set_fader(2, 0.5, 1.0).unwrap();
        e.tick(1.0);
        assert_eq!(ch(&e, 5), 153);
        e.set_fader(2, 0.0, 1.025).unwrap();
        e.tick(1.025);
        assert_eq!(ch(&e, 5), 51, "{kill_point:?}");
    }
}

#[test]
fn pbk_26_a_flash_swop_or_latch_at_fader_zero_leaves_nothing_in_mode2() {
    let mut e = mode2_look();
    let press = |e: &mut Engine, how: usize, on: bool, t: f64| match how {
        0 => e.set_flash(1, on, t).unwrap(),
        1 => e.set_swop(1, on, t).unwrap(),
        _ => e.latch_flash(1, t).unwrap(),
    };
    for how in 0..3 {
        let t = 1.0 + how as f64;
        press(&mut e, how, true, t);
        run(&mut e, t, t + 0.2);
        assert_eq!((ch(&e, 5), ch(&e, 4)), (255, 153), "held, {how}");
        press(&mut e, how, false, t + 0.225);
        run(&mut e, t + 0.225, t + 0.5);
        assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0), "let go, {how}");
        assert!(!active(&e, 1));
    }
}

#[test]
fn pbk_17_mode2_gives_way_to_what_else_holds_the_attribute() {
    // Under it: the other playback's value, not the captured one.
    let mut e = mode2_look();
    e.add_playback(Playback::new(2, 1, 2, values(&[(101, "Zoom", 0.4)])));
    e.set_fader(2, 1.0, 1.0).unwrap();
    e.tick(1.0);
    e.set_fader(1, 0.5, 1.025).unwrap();
    e.tick(1.025);
    e.set_fader(1, 0.0, 1.05).unwrap();
    run(&mut e, 1.05, 1.2);
    assert_eq!(ch(&e, 5), 102, "the playback under it");

    // On top of it, fired later: stays, and its own mode 0 kill holds as ever.
    let mut e = mode2_look();
    e.add_playback(Playback::new(2, 1, 2, values(&[(101, "Zoom", 0.4)])));
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    e.set_fader(2, 1.0, 1.025).unwrap();
    e.tick(1.025);
    e.set_fader(1, 0.0, 1.05).unwrap();
    run(&mut e, 1.05, 1.2);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (102, 0), "the playback on top");
    e.set_fader(2, 0.0, 1.225).unwrap();
    run(&mut e, 1.225, 1.4);
    assert_eq!(ch(&e, 5), 102);

    // The programmer.
    let mut e = mode2_look();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    e.set_programmer_value(101, "Zoom", 0.4).unwrap();
    e.tick(1.025);
    e.set_fader(1, 0.0, 1.05).unwrap();
    run(&mut e, 1.05, 1.2);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (102, 0), "the programmer");
}

#[test]
fn pbk_17_two_mode2_looks_out_in_one_tick_end_where_the_first_began() {
    for (first, second) in [(1, 2), (2, 1)] {
        let mut e = mode2_look();
        e.add_playback(Playback {
            fader_mode: FaderMode::Mode2,
            ..Playback::new(2, 1, 2, values(&[(101, "Zoom", 0.8)]))
        });
        e.set_fader(first, 0.5, 1.0).unwrap();
        e.tick(1.0);
        e.set_fader(second, 0.5, 1.025).unwrap();
        e.tick(1.025);
        e.set_fader(1, 0.0, 1.05).unwrap();
        e.set_fader(2, 0.0, 1.05).unwrap();
        run(&mut e, 1.05, 1.2);
        assert_eq!(ch(&e, 5), 51, "{first} then {second}");
    }
}

#[test]
fn pbk_20_a_mask_still_releases_over_its_time_in_mode2() {
    let mut e = mode2_look();
    e.change_playback(
        1,
        &cmdmx_core::playback::PlaybackChange {
            release_mask: Some(Some(vec![B])),
            release_time: Some(Some(1.0)),
            ..Default::default()
        },
    )
    .unwrap();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (153, 77));
    e.set_fader(1, 0.0, 1.025).unwrap();
    e.tick(1.025);
    assert!(releasing(&e, 1));
    assert_eq!(
        (ch(&e, 5), ch(&e, 4)),
        (153, 0),
        "Zoom (B) starts its release, Tilt (P) is not in the mask and is back"
    );
    run(&mut e, 1.05, 1.525);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (102, 0), "half way");
    run(&mut e, 1.55, 2.1);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0));
    assert!(!releasing(&e, 1));
}

#[test]
fn pbk_19_mode2_leaves_what_its_cue_no_longer_holds() {
    let mut e = mode2_look();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    e.set_programmer_value(101, "Zoom", 1.0).unwrap();
    e.record_playback(&PlaybackRecord {
        mode: Some(RecordMode::Replace),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear();
    e.add_playback(Playback::new(2, 1, 2, values(&[(101, "Tilt", 0.8)])));
    e.set_fader(2, 1.0, 1.025).unwrap();
    e.tick(1.025);
    e.set_fader(2, 0.0, 1.05).unwrap();
    e.tick(1.05);
    assert_eq!(ch(&e, 4), 204, "held by the kill of playback 2");
    e.set_fader(1, 0.0, 1.075).unwrap();
    run(&mut e, 1.075, 1.2);
    assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 204));
}

#[test]
fn pbk_19_modes_0_and_1_and_a_group_kill_still_hold() {
    for fader_mode in [FaderMode::Mode0, FaderMode::Mode1] {
        let mut e = mode2_look();
        e.add_playback(Playback {
            fader_mode,
            ..Playback::new(2, 1, 2, values(&[(101, "Zoom", 0.8)]))
        });
        e.set_fader(2, 0.5, 1.0).unwrap();
        e.tick(1.0);
        e.set_fader(2, 0.0, 1.025).unwrap();
        run(&mut e, 1.025, 1.2);
        assert_eq!(ch(&e, 5), 204, "{fader_mode:?}");
    }
    // PBK-25: killed by its group with the fader up, a Mode 2 look is not at fader 0.
    let mut e = rig();
    for (id, mode) in [(1, FaderMode::Mode2), (2, FaderMode::Mode0)] {
        let name = if id == 1 { "Zoom" } else { "Tilt" };
        e.add_playback(Playback {
            fader_mode: mode,
            group: Some(1),
            ..Playback::new(id, 1, id as u16, values(&[(101, name, 1.0)]))
        });
    }
    e.set_fader(1, 0.5, 0.0).unwrap();
    e.tick(0.0);
    e.set_fader(2, 1.0, TICK).unwrap();
    run(&mut e, TICK, 0.2);
    assert!(!active(&e, 1));
    assert_eq!(ch(&e, 5), 128);
}

// ---- PBK-17, 13: what is merged into a running Mode 2 look follows its fader (FIX-163) ----------

/// Playback 1 in fader mode 2 with only Tilt 0.6 on wash 101, whose Zoom stands at 0.2.
fn tilt_look() -> Engine {
    let mut e = mode2_look();
    e.add_playback(Playback {
        fader_mode: FaderMode::Mode2,
        ..Playback::new(1, 1, 1, values(&[(101, "Tilt", 0.6)]))
    });
    e
}

/// What the operator does: `name` at `level` in the programmer, a tick, Merge onto playback 1,
/// Clear.
fn merge_in(e: &mut Engine, fixture: u32, name: &str, level: f32, t: f64) {
    e.set_programmer_value(fixture, name, level).unwrap();
    e.tick(t);
    e.record_playback(&PlaybackRecord {
        mode: Some(RecordMode::Merge),
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear();
}

#[test]
fn pbk_17_what_is_merged_into_a_running_mode2_look_follows_its_fader() {
    let mut e = tilt_look();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    merge_in(&mut e, 101, "Zoom", 1.0, 1.025);
    // Another fixture than the cue held, and an HTP value beside it.
    merge_in(&mut e, 102, "Zoom", 0.8, 1.05);
    merge_in(&mut e, 102, "Dimmer", 1.0, 1.075);
    let zoom = |e: &Engine| (ch(e, 5), ch(e, 10), ch(e, 6));
    let mut t = 1.1;
    for (level, expected) in [
        (0.5, (153, 102, 128)),
        (1.0, (255, 204, 255)),
        (0.25, (102, 51, 64)),
        (0.0, (51, 0, 0)),
        (0.5, (153, 102, 128)),
        (0.0, (51, 0, 0)),
    ] {
        e.set_fader(1, level, t).unwrap();
        run(&mut e, t, t + 0.1);
        assert_eq!(zoom(&e), expected, "at {level}, {t:.2} s");
        t += 0.125;
    }
    assert_eq!(ch(&e, 4), 0, "and Tilt, held from the start");
}

#[test]
fn pbk_17_a_merge_in_the_tick_that_ends_a_mode2_look_goes_back_too() {
    let mut e = tilt_look();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    merge_in(&mut e, 101, "Zoom", 1.0, 1.025);
    e.set_fader(1, 0.0, 1.05).unwrap();
    run(&mut e, 1.05, 1.2);
    assert!(!active(&e, 1));
    assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0));
}

#[test]
fn pbk_26_a_merge_under_flash_swop_or_latch_goes_back_in_mode2() {
    let press = |e: &mut Engine, how: usize, on: bool, t: f64| match how {
        0 => e.set_flash(1, on, t).unwrap(),
        1 => e.set_swop(1, on, t).unwrap(),
        _ => e.latch_flash(1, t).unwrap(),
    };
    for how in 0..3 {
        let mut e = tilt_look();
        press(&mut e, how, true, 1.0);
        e.tick(1.0);
        merge_in(&mut e, 101, "Zoom", 1.0, 1.025);
        run(&mut e, 1.05, 1.1);
        assert_eq!(ch(&e, 5), 255, "held, {how}");
        press(&mut e, how, false, 1.125);
        run(&mut e, 1.125, 1.3);
        assert_eq!((ch(&e, 5), ch(&e, 4)), (51, 0), "let go, {how}");
    }
}

#[test]
fn pbk_20_22_what_is_merged_in_releases_to_where_it_was() {
    // `wait`: whether a tick runs between the merge and the end of the look.
    for wait in [true, false] {
        for by_release in [true, false] {
            let mut e = tilt_look();
            e.change_playback(
                1,
                &cmdmx_core::playback::PlaybackChange {
                    release_mask: Some(Some(vec![B])),
                    release_time: Some(Some(1.0)),
                    ..Default::default()
                },
            )
            .unwrap();
            e.set_fader(1, 1.0, 1.0).unwrap();
            e.tick(1.0);
            merge_in(&mut e, 101, "Zoom", 1.0, 1.025);
            if wait {
                e.tick(1.05);
            }
            if by_release {
                e.release_playback(1, 1.075).unwrap();
            } else {
                e.set_fader(1, 0.0, 1.075).unwrap();
            }
            e.tick(1.075);
            assert!(releasing(&e, 1), "wait {wait}, release {by_release}");
            run(&mut e, 1.1, 2.2);
            assert_eq!(ch(&e, 5), 51, "wait {wait}, release {by_release}");
        }
    }
}

#[test]
fn pbk_17_a_merge_under_a_later_look_leaves_that_look_alone() {
    let mut e = tilt_look();
    e.set_fader(1, 0.5, 1.0).unwrap();
    e.tick(1.0);
    // Playback 2 moves Zoom while playback 1 is up, and holds it.
    e.add_playback(Playback::new(2, 1, 2, values(&[(101, "Zoom", 0.4)])));
    e.set_fader(2, 1.0, 1.025).unwrap();
    e.tick(1.025);
    merge_in(&mut e, 101, "Zoom", 1.0, 1.05);
    e.tick(1.075);
    assert_eq!(ch(&e, 5), 102, "the later fire keeps it");
    e.set_fader(1, 0.0, 1.1).unwrap();
    run(&mut e, 1.1, 1.2);
    assert_eq!(ch(&e, 5), 102, "it still holds it");
}

#[test]
fn pbk_13_a_merge_into_a_running_mode0_or_mode1_look_snaps_and_holds() {
    for fader_mode in [FaderMode::Mode0, FaderMode::Mode1] {
        let mut e = mode2_look();
        let mut pb = Playback {
            fader_mode,
            ..Playback::new(1, 1, 1, values(&[(101, "Tilt", 0.6)]))
        };
        pb.cues[0].fade_in = 1.0;
        e.add_playback(pb);
        e.set_fader(1, 0.5, 1.0).unwrap();
        e.tick(1.0);
        merge_in(&mut e, 101, "Zoom", 0.8, 1.025);
        e.tick(1.05);
        assert_eq!(ch(&e, 5), 204, "without a fade, {fader_mode:?}");
        e.set_fader(1, 0.0, 1.075).unwrap();
        run(&mut e, 1.075, 1.3);
        assert_eq!(ch(&e, 5), 204, "held, {fader_mode:?}");
    }
}

// ---- PBK-20, 21: release ----------------------------------------------------------------------

/// Playback 1 on wash 101: Zoom 1.0, fader mode 0, no local mask or time.
fn zoom_playback() -> Engine {
    let mut e = rig();
    e.add_playback(Playback::new(1, 1, 1, values(&[(101, "Zoom", 1.0)])));
    e
}

#[test]
fn pbk_20_without_a_mask_ltp_values_are_held() {
    let mut e = zoom_playback();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 3.0);
    assert_eq!(ch(&e, 5), 255);
    assert!(!releasing(&e, 1), "nothing in the (empty, global) mask");
}

#[test]
fn pbk_20_the_global_mask_and_time_apply_without_local_ones() {
    let mut e = zoom_playback();
    e.set_playback_settings(&PlaybackSettingsChange {
        release_mask: Some(vec![B]),
        release_time: Some(1.0),
        ..PlaybackSettingsChange::default()
    })
    .unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.75);
    assert!(releasing(&e, 1));
    assert!(!active(&e, 1), "killed, but still releasing");
    assert_eq!(ch(&e, 5), 191, "a quarter of the way back over 1 s");
    run(&mut e, 0.775, 1.6);
    assert_eq!(
        ch(&e, 5),
        0,
        "back to the value before the playback took it"
    );
    assert!(!releasing(&e, 1), "done");
}

#[test]
fn pbk_20_a_local_mask_overrides_the_global_one() {
    let mut e = zoom_playback();
    e.set_playback_settings(&PlaybackSettingsChange {
        release_mask: Some(vec![B]),
        release_time: Some(0.0),
        ..PlaybackSettingsChange::default()
    })
    .unwrap();
    e.change_playback(
        1,
        &cmdmx_core::playback::PlaybackChange {
            release_mask: Some(Some(vec![P])),
            ..Default::default()
        },
    )
    .unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 1.0);
    assert_eq!(ch(&e, 5), 255, "the local mask (P) does not hold Zoom (B)");
}

#[test]
fn pbk_21_firing_again_ends_the_release() {
    let mut e = zoom_playback();
    e.change_playback(
        1,
        &cmdmx_core::playback::PlaybackChange {
            release_mask: Some(Some(vec![B])),
            release_time: Some(Some(4.0)),
            ..Default::default()
        },
    )
    .unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 1.5);
    assert!(releasing(&e, 1));
    e.set_fader(1, 1.0, 1.5).unwrap();
    run(&mut e, 1.5, 1.5);
    assert!(!releasing(&e, 1));
    assert!(active(&e, 1));
    assert_eq!(ch(&e, 5), 255);
}

// ---- PBK-22: Release + handle -------------------------------------------------------------------

#[test]
fn pbk_22_release_needs_the_fader_through_zero_to_fire_again() {
    let mut e = zoom_playback();
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.release_playback(1, 0.5).unwrap();
    run(&mut e, 0.5, 3.0);
    assert!(!active(&e, 1));
    assert_eq!(ch(&e, 5), 0, "everything released, over the global 2 s");
    e.set_fader(1, 0.5, 3.0).unwrap();
    run(&mut e, 3.0, 3.1);
    assert!(!active(&e, 1), "a fader still up does not fire it again");
    e.set_fader(1, 0.0, 3.1).unwrap();
    e.set_fader(1, 1.0, 3.2).unwrap();
    run(&mut e, 3.2, 3.2);
    assert!(active(&e, 1));
}

#[test]
fn pbk_22_release_on_an_inactive_playback_does_nothing() {
    let mut e = zoom_playback();
    run(&mut e, 0.0, 0.1);
    let before = e.frame(1).unwrap().slots().to_vec();
    e.release_playback(1, 0.1).unwrap();
    run(&mut e, 0.1, 0.2);
    assert_eq!(e.frame(1).unwrap().slots().to_vec(), before);
    assert!(!releasing(&e, 1));
    assert!(e.release_playback(9, 0.2).is_err(), "unknown playback");
}

// ---- PBK-18: references while fading ------------------------------------------------------------

#[test]
fn pbk_18_a_fade_runs_towards_the_references_current_value() {
    let mut e = rig();
    // Palette 1 on Beams cell 1: wash 101 Zoom 1.0.
    common::select(&mut e, &[101]);
    e.set_programmer_value(101, "Zoom", 1.0).unwrap();
    e.record_palette(&Record::at(Cell::new(Window::Beams, 1)))
        .unwrap();
    e.clear_selection();
    e.clear();
    let palette = e.palette(1).unwrap().id;
    let mut pb = Playback::new(
        1,
        1,
        1,
        BTreeMap::from([(
            Item::fixture(101),
            BTreeMap::from([(
                "Zoom".to_string(),
                Stored::Reference(Reference {
                    palette,
                    value: Value::Level(1.0),
                }),
            )]),
        )]),
    );
    pb.cues[0].fade_in = 2.0;
    e.add_playback(pb);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 1.0);
    assert_eq!(ch(&e, 5), 128, "half way to 1.0");
    // The palette becomes Zoom 0.6 half way through the fade.
    common::select(&mut e, &[101]);
    e.set_programmer_value(101, "Zoom", 0.6).unwrap();
    e.record_palette(&Record {
        mode: Some(RecordMode::Replace),
        ..Record::at(Cell::new(Window::Beams, 1))
    })
    .unwrap();
    e.clear_selection();
    e.clear();
    run(&mut e, 1.025, 2.0);
    assert_eq!(ch(&e, 5), 153, "the fade ends on the palette's new value");
}

// ---- PBK-25: playback groups --------------------------------------------------------------------

#[test]
fn pbk_25_the_other_playback_of_the_group_is_killed() {
    let mut e = rig();
    for (id, fixture) in [(1, 201), (2, 202), (3, 203)] {
        let mut pb = Playback::new(id, 1, id as u16, values(&[(fixture, "Dimmer", 1.0)]));
        pb.group = if id == 3 { Some(2) } else { Some(1) };
        e.add_playback(pb);
    }
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_fader(3, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(2, 1.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.6);
    assert!(!active(&e, 1));
    assert!(active(&e, 2));
    assert!(active(&e, 3), "another group is not touched");
    assert_eq!(
        e.playback_state(1).unwrap().level,
        1.0,
        "its fader stays up"
    );
}

/// Playbacks 1 (dimmer 201 and Zoom of wash 101) and 2 (dimmer 202), group 1, playback 1 in `mode`
/// with a fade-out of 2 s; 1 at full from t = 0, then 2 fired at t = 1.
fn group_pair(mode: FaderMode, change: impl FnOnce(&mut Playback)) -> Engine {
    let mut e = rig();
    let mut one = Playback {
        fader_mode: mode,
        group: Some(1),
        ..Playback::new(1, 1, 1, values(&[(201, "Dimmer", 1.0), (101, "Zoom", 0.8)]))
    };
    one.cues[0].fade_out = Some(2.0);
    change(&mut one);
    e.add_playback(one);
    e.add_playback(Playback {
        group: Some(1),
        ..Playback::new(2, 1, 2, values(&[(202, "Dimmer", 1.0)]))
    });
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 1.0);
    e.set_fader(2, 1.0, 1.0).unwrap();
    e
}

/// FIX-176.
#[test]
fn pbk_25_a_mode1_look_fades_out_when_its_group_puts_it_out() {
    let mut e = group_pair(FaderMode::Mode1, |_| {});
    run(&mut e, 1.0, 2.0);
    assert!(!active(&e, 1) && releasing(&e, 1), "off, still fading");
    assert_eq!((ch(&e, 21), ch(&e, 22)), (128, 255));
    assert_eq!(ch(&e, 5), 204, "LTP values are held");
    run(&mut e, 2.025, 3.0);
    assert_eq!(ch(&e, 21), 0);
    assert!(!releasing(&e, 1));
    assert_eq!(ch(&e, 5), 204);
}

#[test]
fn pbk_25_other_looks_still_go_out_at_once() {
    type Change = fn(&mut Playback);
    let cases: [(&str, FaderMode, Change); 4] = [
        ("mode 0", FaderMode::Mode0, |_| {}),
        ("mode 2", FaderMode::Mode2, |_| {}),
        ("no fade-out", FaderMode::Mode1, |p| {
            p.cues[0].fade_out = Some(0.0);
        }),
        ("kill point fader at 0", FaderMode::Mode1, |p| {
            p.kill_point = KillPoint::FaderAtZero;
        }),
    ];
    for (what, mode, change) in cases {
        let mut e = group_pair(mode, change);
        run(&mut e, 1.0, 1.025);
        assert_eq!(ch(&e, 21), 0, "{what}");
        assert!(!active(&e, 1) && !releasing(&e, 1), "{what}");
        assert_eq!(ch(&e, 5), 204, "{what}: LTP values are held");
    }
}

#[test]
fn pbk_25_a_look_that_is_still_fading_in_falls_from_where_it_is() {
    // Half way a fade-in of 2 s, so half the fade-out is left.
    let mut e = group_pair(FaderMode::Mode1, |p| p.cues[0].fade_in = 2.0);
    run(&mut e, 1.0, 1.5);
    assert_eq!(ch(&e, 21), 64);
    run(&mut e, 1.525, 2.0);
    assert_eq!(ch(&e, 21), 0);
    assert!(!releasing(&e, 1));
}

#[test]
fn pbk_25_a_look_already_fading_out_goes_on_as_it_was() {
    let mut e = rig();
    let mut one = Playback {
        fader_mode: FaderMode::Mode1,
        group: Some(1),
        ..Playback::new(1, 1, 1, values(&[(201, "Dimmer", 1.0)]))
    };
    one.cues[0].fade_out = Some(2.0);
    e.add_playback(one);
    e.add_playback(Playback {
        group: Some(1),
        ..Playback::new(2, 1, 2, values(&[(202, "Dimmer", 1.0)]))
    });
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.0);
    e.set_fader(1, 0.0, 1.0).unwrap();
    run(&mut e, 1.0, 1.975);
    e.set_fader(2, 1.0, 2.0).unwrap();
    run(&mut e, 2.0, 2.5);
    assert!((63..=68).contains(&ch(&e, 21)), "{}", ch(&e, 21));
    run(&mut e, 2.525, 3.025);
    assert_eq!(ch(&e, 21), 0);
}

#[test]
fn pbk_25_firing_again_during_the_fade_runs_beside_it() {
    let mut e = group_pair(FaderMode::Mode1, |_| {});
    run(&mut e, 1.0, 1.475);
    // Its fader has to go to 0 first.
    e.set_fader(1, 0.9, 1.5).unwrap();
    run(&mut e, 1.5, 1.5);
    assert!(!active(&e, 1));
    e.set_fader(1, 0.0, 1.525).unwrap();
    e.set_fader(1, 0.25, 1.525).unwrap();
    run(&mut e, 1.525, 2.0);
    assert!(active(&e, 1) && !active(&e, 2));
    assert_eq!(ch(&e, 21), 128, "the fall is still above the fader");
    run(&mut e, 2.025, 3.0);
    assert_eq!(ch(&e, 21), 64, "then the fader holds it");
}

#[test]
fn pbk_25_dbo_and_release_during_the_fade() {
    let mut e = group_pair(FaderMode::Mode1, |_| {});
    run(&mut e, 1.0, 1.475);
    e.release_playback(1, 1.5).unwrap();
    e.set_dbo(true);
    run(&mut e, 1.5, 1.5);
    assert_eq!((ch(&e, 21), ch(&e, 22)), (0, 0));
    e.set_dbo(false);
    run(&mut e, 1.525, 2.0);
    assert_eq!(ch(&e, 21), 128, "a Release of what is off changes nothing");
}

#[test]
fn pbk_25_a_cue_list_or_chase_goes_out_at_once_whatever_its_fader_mode() {
    for kind in [Kind::Cues, Kind::Chase] {
        let mut e = group_pair(FaderMode::Mode1, |p| {
            let mut second = p.cues[0].clone();
            second.number = 2.0.into();
            p.cues.push(second);
            p.kind = kind;
        });
        assert_eq!(ch(&e, 21), 255, "{kind:?}");
        run(&mut e, 1.0, 1.025);
        assert_eq!((ch(&e, 21), ch(&e, 22)), (0, 255), "{kind:?}");
        assert!(!active(&e, 1), "{kind:?}");
    }
}

// ---- PBK-26..28: Flash, Swop, Latch -------------------------------------------------------------

#[test]
fn pbk_26_flash_state_and_unknown_playbacks() {
    let mut e = zoom_playback();
    e.set_flash(1, true, 0.0).unwrap();
    run(&mut e, 0.0, 0.0);
    assert!(e.playback_state(1).unwrap().flash);
    assert!(active(&e, 1));
    e.set_flash(1, false, 0.1).unwrap();
    run(&mut e, 0.025, 0.1);
    assert!(!e.playback_state(1).unwrap().flash);
    assert!(!active(&e, 1));
    assert!(e.set_flash(9, true, 0.1).is_err());
    assert!(e.set_swop(9, true, 0.1).is_err());
    assert!(e.latch_flash(9, 0.1).is_err());
}

#[test]
fn pbk_27_the_later_swop_wins() {
    let mut e = rig();
    for (id, fixture) in [(1, 201), (2, 202), (3, 203)] {
        e.add_playback(Playback::new(
            id,
            1,
            id as u16,
            values(&[(fixture, "Dimmer", 1.0)]),
        ));
    }
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_swop(2, true, 0.5).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_swop(3, true, 0.6).unwrap();
    run(&mut e, 0.525, 0.6);
    assert_eq!((ch(&e, 21), ch(&e, 22), ch(&e, 23)), (0, 0, 255));
    assert!(e.playback_state(3).unwrap().swop);
}

#[test]
fn pbk_28_latch_toggles() {
    let mut e = zoom_playback();
    e.latch_flash(1, 0.0).unwrap();
    run(&mut e, 0.0, 0.1);
    assert!(e.playback_state(1).unwrap().latched);
    assert!(active(&e, 1));
    e.latch_flash(1, 0.1).unwrap();
    run(&mut e, 0.1, 0.2);
    assert!(!e.playback_state(1).unwrap().latched);
    assert!(!active(&e, 1));
}

// ---- PBK-30: DBO ------------------------------------------------------------------------------

#[test]
fn pbk_30_dbo_is_live_state_and_works_with_the_grand_master() {
    let mut e = rig();
    e.add_playback(Playback::new(1, 1, 1, values(&[(101, "Dimmer", 1.0)])));
    assert!(!e.dbo());
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_grand_master(0.5).unwrap();
    run(&mut e, 0.0, 0.1);
    assert_eq!(ch(&e, 1), 128);
    let meta = Meta {
        name: "t".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    };
    let show = e.to_show(meta.clone());
    e.set_dbo(true);
    assert!(e.dbo());
    run(&mut e, 0.125, 0.2);
    assert_eq!(ch(&e, 1), 0);
    assert_eq!(e.to_show(meta), show, "DBO is not in the show");
    assert!(
        !Engine::from_show(&show).0.dbo(),
        "off when a show is loaded"
    );
    e.set_dbo(false);
    run(&mut e, 0.225, 0.3);
    assert_eq!(ch(&e, 1), 128);
}

// ---- PBK-43: determinism ------------------------------------------------------------------------

#[test]
fn pbk_43_same_actions_same_frames() {
    let go = || {
        let mut e = rig();
        let mut pb = Playback {
            fader_mode: FaderMode::Mode1,
            ..Playback::new(1, 1, 1, values(&[(101, "Dimmer", 1.0), (101, "Zoom", 1.0)]))
        };
        pb.cues[0].fade_in = 1.0;
        pb.cues[0].fade_out = Some(1.5);
        pb.release_mask = Some(vec![B]);
        e.add_playback(pb);
        let mut frames = Vec::new();
        e.set_fader(1, 0.7, 0.0).unwrap();
        run(&mut e, 0.0, 0.5);
        e.set_flash(1, true, 0.5).unwrap();
        run(&mut e, 0.525, 0.8);
        e.set_flash(1, false, 0.8).unwrap();
        e.set_fader(1, 0.0, 0.9).unwrap();
        for i in 0..80 {
            let t = 0.825 + f64::from(i) * TICK;
            e.tick(t);
            frames.push(e.frame(1).unwrap().slots().to_vec());
        }
        frames
    };
    assert_eq!(go(), go());
}

/// CUE-56 on a memory: As In follows `fade_in`, a typed `fade_out` overrides, `delay_out` is ignored.
fn falling_memory(fade_out: Option<f32>, delay_out: Option<f32>) -> Engine {
    let mut e = rig();
    let mut pb = Playback {
        fader_mode: FaderMode::Mode1,
        ..Playback::new(1, 1, 1, values(&[(101, "Dimmer", 1.0)]))
    };
    pb.cues[0].fade_in = 2.0;
    pb.cues[0].fade_out = fade_out;
    pb.cues[0].delay_out = delay_out;
    e.add_playback(pb);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 3.0);
    assert_eq!(ch(&e, 1), 255);
    e.set_fader(1, 0.0, 3.0).unwrap();
    e
}

#[test]
fn cue_56_a_memory_fades_out_as_in_its_fade_in() {
    let mut e = falling_memory(None, None);
    run(&mut e, 3.0, 4.0);
    assert_eq!(ch(&e, 1), 128, "half-way over the 2 s of fade in");
}

#[test]
fn cue_56_a_memory_takes_a_typed_fade_out() {
    let mut e = falling_memory(Some(4.0), None);
    run(&mut e, 3.0, 4.0);
    assert_eq!(ch(&e, 1), 191, "a quarter over 4 s");
    let mut e = falling_memory(Some(0.0), None);
    run(&mut e, 3.0, 3.025);
    assert_eq!(ch(&e, 1), 0, "a typed 0 follows the fader");
}

#[test]
fn cue_56_a_memory_ignores_delay_out() {
    let mut e = falling_memory(None, Some(9.0));
    run(&mut e, 3.0, 4.0);
    assert_eq!(ch(&e, 1), 128, "falls at once");
}

// ---- PBK-47: Release fades HTP over the release time --------------------------------------------

fn dimmer_playback(id: u32, slot: u16, level: f32) -> Playback {
    Playback {
        release_time: Some(2.0),
        ..Playback::new(id, 1, slot, values(&[(101, "Dimmer", level)]))
    }
}

#[test]
fn pbk_47_the_fall_starts_at_the_level_with_the_fader_in_it() {
    let mut e = rig();
    e.add_playback(dimmer_playback(1, 1, 1.0));
    e.set_fader(1, 0.5, 0.0).unwrap();
    run(&mut e, 0.0, 1.0);
    e.release_playback(1, 1.0).unwrap();
    run(&mut e, 1.0, 1.0);
    assert_eq!(ch(&e, 1), 128);
    assert!(!active(&e, 1), "the playback is off");
    assert!(
        releasing(&e, 1),
        "and shown as releasing, with no LTP in it"
    );
    run(&mut e, 1.025, 2.0);
    assert_eq!(ch(&e, 1), 64);
    run(&mut e, 2.025, 3.0);
    assert_eq!(ch(&e, 1), 0);
    assert!(!releasing(&e, 1), "finished");
}

#[test]
fn pbk_47_the_fall_starts_at_a_falling_master() {
    let mut e = rig();
    let mut pb = Playback {
        fader_mode: FaderMode::Mode1,
        ..dimmer_playback(1, 1, 1.0)
    };
    pb.cues[0].fade_out = Some(4.0);
    e.add_playback(pb);
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 1.0);
    e.set_fader(1, 0.0, 1.0).unwrap();
    run(&mut e, 1.0, 3.0);
    assert_eq!(ch(&e, 1), 128, "m halfway down its fade out");
    e.release_playback(1, 3.0).unwrap();
    run(&mut e, 3.0, 4.0);
    assert_eq!(ch(&e, 1), 64, "over the release time, not the fade out");
}

#[test]
fn pbk_47_nothing_falls_below_another_source() {
    let mut e = rig();
    e.add_playback(dimmer_playback(1, 1, 1.0));
    e.add_playback(dimmer_playback(2, 2, 0.5));
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 1.0);
    e.release_playback(1, 1.0).unwrap();
    run(&mut e, 1.0, 1.5);
    assert_eq!(ch(&e, 1), 191, "the fall is the highest");
    run(&mut e, 1.525, 3.5);
    assert_eq!(ch(&e, 1), 128, "the other playback stays, no dip");
}

#[test]
fn pbk_47_a_second_release_runs_beside_the_first() {
    let mut e = rig();
    e.add_playback(dimmer_playback(1, 1, 1.0));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.release_playback(1, 0.5).unwrap();
    run(&mut e, 0.5, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    e.set_fader(1, 0.25, 0.5).unwrap();
    run(&mut e, 0.525, 1.0);
    assert!(active(&e, 1), "fired again");
    e.release_playback(1, 1.0).unwrap();
    run(&mut e, 1.0, 1.5);
    assert_eq!(ch(&e, 1), 128, "the first fall, 1 s in of 2 s");
    run(&mut e, 1.525, 2.5);
    assert_eq!(
        ch(&e, 1),
        16,
        "the first is out; the second, from 25 %, 1.5 s in"
    );
    run(&mut e, 2.525, 3.0);
    assert_eq!(ch(&e, 1), 0);
    assert!(!releasing(&e, 1));
}

#[test]
fn pbk_47_a_kill_by_the_fader_or_a_group_stays_at_once() {
    let mut e = rig();
    e.add_playback(dimmer_playback(1, 1, 1.0));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(1, 0.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.5);
    assert_eq!(ch(&e, 1), 0, "fader");
    assert!(!releasing(&e, 1));

    let mut e = rig();
    let grouped = |id, slot, fixture: u32| Playback {
        group: Some(1),
        release_time: Some(2.0),
        ..Playback::new(id, 1, slot, values(&[(fixture, "Dimmer", 1.0)]))
    };
    e.add_playback(grouped(1, 1, 101));
    e.add_playback(grouped(2, 2, 201));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.set_fader(2, 1.0, 0.5).unwrap();
    run(&mut e, 0.5, 0.5);
    assert_eq!(ch(&e, 1), 0, "playback group");
    assert!(!releasing(&e, 1));
}

#[test]
fn pbk_47_a_swop_silences_the_fall() {
    let mut e = rig();
    e.add_playback(dimmer_playback(1, 1, 1.0));
    e.add_playback(Playback::new(2, 1, 2, values(&[(201, "Dimmer", 1.0)])));
    e.set_fader(1, 1.0, 0.0).unwrap();
    run(&mut e, 0.0, 0.5);
    e.release_playback(1, 0.5).unwrap();
    run(&mut e, 0.5, 0.5);
    assert_eq!(ch(&e, 1), 255);
    e.set_swop(2, true, 0.5).unwrap();
    run(&mut e, 0.525, 0.6);
    assert_eq!(ch(&e, 1), 0);
}
