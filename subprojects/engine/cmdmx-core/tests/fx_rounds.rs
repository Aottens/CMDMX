//! A round in seconds and a Speed wheel that rests (IDEA-99, FXL-01): `specs/modules/effects.md`
//! FX-104 (the wire) and FX-101 (the wheel).
//!
//! API under test:
//! - `EffectView::round_s: Option<f64>`: the seconds of one cycle at the effective speed (`beats`,
//!   a BPM master's tempo and a Rate master's level included), `None` while it stands still.
//! - `EffectSet::RoundS(f64)` (serde `round_s`, name `"round_s"`): 0..=86400, 0 stops; sets the own
//!   `bpm` that makes `round_s` read that value back. Refused over 600 BPM, on a Rate master at 0
//!   and while the entry follows a BPM master that exists; a refusal changes nothing.
//! - `WheelState::follows: Option<u8>` (left out of the JSON while `None`): the number of the BPM
//!   master the Speed effect wheel rests for. Its `value` is then that master's tempo / 600, held
//!   at 1, and a turn is accepted and changes nothing.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{Beats, EffectApply, EffectSet, Entry, EntryId, SpeedSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::playback::{BpmFader, BpmMaster, Master, MasterKind, PlaybackChange, RateMaster};
use cmdmx_core::programmer::{Resolution::Coarse, WheelState};
use common::{church, select};
use serde_json::json;

/// The church rig with a circle on washes 101 and 102 as the current entry, wheels on.
fn circle() -> (Engine, EntryId) {
    let mut e = church();
    select(&mut e, &[101, 102]);
    let id = e.effect_apply(&EffectApply::Look("Circle".into())).unwrap();
    e.set_effect_wheels(true);
    (e, id)
}

fn change(e: &mut Engine, id: u32, master: Master) {
    let change = PlaybackChange {
        master: Some(master),
        ..PlaybackChange::default()
    };
    e.change_playback(id, &change).unwrap();
}

/// BPM master 1 on handle 1.3 at `bpm`.
fn bpm_master(e: &mut Engine, bpm: f32) -> u32 {
    let id = e.record_master(1, 3, MasterKind::Bpm, 1).unwrap();
    let master = BpmMaster {
        number: 1,
        bpm,
        multiplier: 1.0,
        fader: BpmFader::Bpm,
        fader_max: 240.0,
    };
    change(e, id, Master::Bpm(master));
    id
}

/// Rate master 1 on handle 1.4 with its fader at `level`.
fn rate_master(e: &mut Engine, level: f32) -> u32 {
    let id = e.record_master(1, 4, MasterKind::Rate, 1).unwrap();
    let master = RateMaster {
        number: 1,
        rate_scale: 100,
    };
    change(e, id, Master::Rate(master));
    e.set_fader(id, level, 0.0).unwrap();
    id
}

fn round_s(e: &Engine) -> Option<f64> {
    let view = e.programmer_view();
    view.effects.iter().find(|x| x.current).unwrap().round_s
}

fn bpm(e: &Engine, id: EntryId) -> f32 {
    e.effects().iter().find(|x| x.id == id).unwrap().params.bpm
}

fn speed(e: &Engine) -> WheelState {
    let view = e.programmer_view();
    (view.wheels.into_iter())
        .find(|w| w.attribute == "Speed")
        .unwrap()
}

/// The refusal of `round_s: value`, which must leave the BPM alone.
fn refused(e: &mut Engine, id: EntryId, value: f64) -> String {
    let before = bpm(e, id);
    let error = e.effect_set(EffectSet::RoundS(value)).unwrap_err();
    assert_eq!(bpm(e, id), before, "a refusal changes nothing");
    error.to_string()
}

// ---------- FX-104: round_s in the entries ----------

#[test]
fn fx_104_a_round_counts_the_beats() {
    let (mut e, _) = circle();
    e.effect_set(EffectSet::Bpm(3.0)).unwrap();
    assert_eq!(round_s(&e), Some(20.0), "3 BPM at one beat a round");
    e.effect_set(EffectSet::Beats(Beats::Count(4.0))).unwrap();
    assert_eq!(round_s(&e), Some(80.0));
    // FX-78: `Spread` lasts count · 360 / spread beats: two washes over 180° is 4.
    e.effect_set(EffectSet::Spread(180.0)).unwrap();
    e.effect_set(EffectSet::Beats(Beats::Spread)).unwrap();
    assert_eq!(round_s(&e), Some(80.0));
}

#[test]
fn fx_104_a_round_counts_the_master() {
    let (mut e, _) = circle();
    e.effect_set(EffectSet::Bpm(3.0)).unwrap();
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Bpm(1)))
        .unwrap();
    assert_eq!(round_s(&e), Some(20.0), "no BPM 1 yet: the own tempo");
    let master = bpm_master(&mut e, 6.0);
    assert_eq!(round_s(&e), Some(10.0));
    e.set_bpm(master, 12.0).unwrap();
    assert_eq!(round_s(&e), Some(5.0), "a new tempo shows");
    e.set_fader(master, 0.0, 0.0).unwrap(); // `playback.bpm` starts at 1 (CUE-34)
    assert_eq!(round_s(&e), None);

    e.effect_set(EffectSet::SpeedSource(SpeedSource::Rate(1)))
        .unwrap();
    assert_eq!(round_s(&e), Some(20.0), "no Rate 1 yet");
    let rate = rate_master(&mut e, 0.5);
    assert_eq!(round_s(&e), Some(40.0));
    e.set_fader(rate, 0.0, 0.0).unwrap();
    assert_eq!(round_s(&e), None);
}

#[test]
fn fx_104_a_stopped_effect_has_no_round() {
    let (mut e, _) = circle();
    e.effect_set(EffectSet::Bpm(0.0)).unwrap();
    assert_eq!(round_s(&e), None);
}

// ---------- FX-104: effect.set round_s ----------

#[test]
fn fx_104_a_round_set_reads_back() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::RoundS(20.0)).unwrap();
    assert_eq!((bpm(&e, id), round_s(&e)), (3.0, Some(20.0)));
    for beats in [0.25, 1.0, 4.0] {
        e.effect_set(EffectSet::Beats(Beats::Count(beats))).unwrap();
        for s in [0.4, 7.0, 12.3, 20.0, 33.3, 240.0, 86_399.0, 86_400.0] {
            e.effect_set(EffectSet::RoundS(s)).unwrap();
            assert_eq!(round_s(&e), Some(s), "at {beats} beats");
        }
    }
}

#[test]
fn fx_104_a_round_set_on_a_rate_master_counts_it() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Rate(1)))
        .unwrap();
    let rate = rate_master(&mut e, 0.5);
    e.effect_set(EffectSet::RoundS(20.0)).unwrap();
    assert_eq!(bpm(&e, id), 6.0, "at 50 % the own tempo is twice as fast");
    assert_eq!(round_s(&e), Some(20.0));
    e.set_fader(rate, 0.0, 0.0).unwrap();
    assert_eq!(refused(&mut e, id, 20.0), "Rate 1 stands at 0");
}

#[test]
fn fx_104_a_round_of_0_stops() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::RoundS(0.0)).unwrap();
    assert_eq!((bpm(&e, id), round_s(&e)), (0.0, None));
    e.effect_set(EffectSet::RoundS(10.0)).unwrap();
    assert_eq!(round_s(&e), Some(10.0), "and runs again");
}

#[test]
fn fx_104_a_round_over_the_limit_is_refused() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::RoundS(0.1)).unwrap();
    assert_eq!((bpm(&e, id), round_s(&e)), (600.0, Some(0.1)));
    let fastest = "The fastest here is 0.1 s a round";
    assert_eq!(refused(&mut e, id, 0.09), fastest);
    e.effect_set(EffectSet::Beats(Beats::Count(4.0))).unwrap();
    let fastest = "The fastest here is 0.4 s a round";
    assert_eq!(refused(&mut e, id, 0.1), fastest);
    e.effect_set(EffectSet::RoundS(0.4)).unwrap();
    for bad in [-1.0, 86_401.0, f64::NAN, f64::INFINITY] {
        refused(&mut e, id, bad);
    }
}

#[test]
fn fx_104_a_round_is_refused_while_a_bpm_master_is_followed() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Bpm(1)))
        .unwrap();
    e.effect_set(EffectSet::RoundS(20.0)).unwrap();
    assert_eq!(
        bpm(&e, id),
        3.0,
        "a master that is not there does not count"
    );
    bpm_master(&mut e, 6.0);
    assert_eq!(refused(&mut e, id, 30.0), "The effect follows BPM 1");
}

// ---------- FX-101: the Speed wheel rests ----------

#[test]
fn fx_101_the_speed_wheel_rests_while_a_bpm_master_is_followed() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::Bpm(20.0)).unwrap();
    let master = bpm_master(&mut e, 96.0);
    assert_eq!(speed(&e).follows, None);
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Bpm(1)))
        .unwrap();
    let wheel = speed(&e);
    assert_eq!(wheel.follows, Some(1));
    assert!((wheel.value - 96.0 / 600.0).abs() < 1e-6, "{}", wheel.value);
    e.turn_wheel("Speed", 5, Coarse).unwrap();
    assert_eq!(bpm(&e, id), 20.0, "no speed changes unseen");
    e.turn_wheel("Size", 1, Coarse).unwrap();
    assert!(
        (e.programmer_view().wheels.iter())
            .filter(|w| w.attribute != "Speed")
            .all(|w| w.follows.is_none()),
        "only the Speed wheel follows"
    );
    // The own tempo comes back as it was, and the wheel turns again.
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Free))
        .unwrap();
    assert_eq!(speed(&e).follows, None);
    e.turn_wheel("Speed", 1, Coarse).unwrap();
    assert!((bpm(&e, id) - 20.6).abs() < 0.01);
    // A tempo over the wheel's range holds it at its end.
    e.effect_set(EffectSet::SpeedSource(SpeedSource::Bpm(1)))
        .unwrap();
    let fast = BpmMaster {
        number: 1,
        bpm: 600.0,
        multiplier: 4.0,
        fader: BpmFader::Bpm,
        fader_max: 240.0,
    };
    change(&mut e, master, Master::Bpm(fast));
    assert_eq!(speed(&e).value, 1.0);
}

#[test]
fn fx_101_the_speed_wheel_turns_on_a_missing_and_on_a_rate_master() {
    let (mut e, id) = circle();
    e.effect_set(EffectSet::Bpm(20.0)).unwrap();
    rate_master(&mut e, 0.5);
    for source in [SpeedSource::Bpm(3), SpeedSource::Rate(1)] {
        e.effect_set(EffectSet::SpeedSource(source)).unwrap();
        assert_eq!(speed(&e).follows, None, "{source:?}");
        let before = bpm(&e, id);
        e.turn_wheel("Speed", 1, Coarse).unwrap();
        assert!(bpm(&e, id) > before, "{source:?}");
    }
}

/// FX-23: the master of a palette's entry counts too, and a resting wheel does not unhook it.
#[test]
fn fx_101_a_resting_wheel_leaves_the_effect_palette_alone() {
    let (mut e, _) = circle();
    bpm_master(&mut e, 6.0);
    let entry: Entry = serde_json::from_value(json!({
        "shape": {"Path": "Circle"},
        "attributes": ["Pan", "Tilt"],
        "params": {"size": 0.2, "bpm": 20.0, "speed_source": {"Bpm": 1}},
    }))
    .unwrap();
    e.add_palette(Palette {
        id: 101,
        number: 1,
        window: Window::Positions,
        handle: 1,
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: vec![entry],
    })
    .unwrap();
    let id = e.effect_apply(&EffectApply::Palette(1)).unwrap();
    assert_eq!((speed(&e).follows, round_s(&e)), (Some(1), Some(10.0)));
    e.turn_wheel("Speed", 3, Coarse).unwrap();
    let entry = e.effects().iter().find(|x| x.id == id).unwrap();
    assert!(entry.palette.is_some(), "still points at the palette");
}
