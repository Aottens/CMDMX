//! Recording steps (P2-08, ADR-013): `specs/modules/effects.md` FX-72. Playing steps is
//! `tests/step_effects.rs`.
//!
//! API under test (`cmdmx_core::effect` unless noted):
//! - `StepsOp` (serde internally tagged by `"op"`, snake_case): `Add`, `Finish`,
//!   `Update { index }`, `Insert { index }`, `Remove { index }`, `Move { index, to }`,
//!   `Set { index, time: Option<u8>, fade: Option<f32>, ease: Option<Ease> }`; indices are
//!   0-based positions in the step list.
//! - `Engine::effect_steps(&StepsOp, group: Option<AttributeGroup>) -> Result<EntryId>`: `group`
//!   is the attribute group `Add`, `Update` and `Insert` take values from (`None`: all groups);
//!   it returns the entry acted on. Refusals change nothing.
//!   `Add` with no current `Steps` entry being recorded makes one on the targets that hold a
//!   value on the taken attributes (in target order, FX-14: the members leave their other
//!   programmer entries on those attributes), `recording: true`, current; else it adds a step at
//!   the end. Every other op acts on the current `Steps` entry (recording or running).
//!   A recording entry outputs nothing of its own; `Finish` (two steps or more) ends recording and
//!   starts its clock from 0.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{Ease, EffectSet, Shape, StepsOp, MAX_STEPS};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Timing, Window};
use cmdmx_core::patch::{Fixture, FixtureId};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::undo::History;
use cmdmx_core::value::{Stored, Value};
use common::{church, dmx, select};

const TICK: f64 = 0.025;
const C: Option<AttributeGroup> = Some(AttributeGroup::C);

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

fn patch(e: &mut Engine, id: FixtureId, profile: &str, address: u16) {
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
        profile: profile.into(),
        mode: None,
        universe: 1,
        address,
    })
    .unwrap();
}

/// The church rig plus RGB pars 251 @41 (Dimmer 41, R 42, G 43, B 44) and 252 @45.
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    patch(&mut e, 251, "rgb", 41);
    patch(&mut e, 252, "rgb", 45);
    e
}

const RED: TargetColour = TargetColour {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};
const GREEN: TargetColour = TargetColour {
    r: 0.0,
    g: 1.0,
    b: 0.0,
};
const BLUE: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 1.0,
};
const WHITE: TargetColour = TargetColour::WHITE;

/// Put `c` on `ids` in the programmer.
fn colour(e: &mut Engine, ids: &[FixtureId], c: TargetColour) {
    for &id in ids {
        e.set_programmer_value(id, "Colour", Value::Colour(c))
            .unwrap();
    }
}

fn add(e: &mut Engine) -> u32 {
    e.effect_steps(&StepsOp::Add, C).unwrap()
}

/// 251 and 252 at full, selected; steps recorded from `colours` on C.
fn recorded(colours: &[TargetColour]) -> Engine {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 1.0).unwrap();
    e.set_programmer_value(252, "Dimmer", 1.0).unwrap();
    select(&mut e, &[251, 252]);
    for &c in colours {
        colour(&mut e, &[251, 252], c);
        add(&mut e);
    }
    e
}

fn steps_entry(e: &Engine) -> &cmdmx_core::effect::Entry {
    e.effects()
        .iter()
        .find(|x| x.shape == Shape::Steps)
        .expect("a step entry")
}

/// The colour each step of the step entry holds.
fn step_colours(e: &Engine) -> Vec<TargetColour> {
    (steps_entry(e).steps.iter())
        .map(|s| match s.values.get("Colour") {
            Some(Stored::Value(Value::Colour(c))) => *c,
            other => panic!("step colour {other:?}"),
        })
        .collect()
}

fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

fn assert_rgb(e: &Engine, address: u16, (r, g, b): (u8, u8, u8), what: &str) {
    let got = (
        dmx(e, address + 1),
        dmx(e, address + 2),
        dmx(e, address + 3),
    );
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(got.0, r) && near(got.1, g) && near(got.2, b),
        "{what}: {address} shows {got:?}, expected {:?}",
        (r, g, b)
    );
}

#[test]
fn fx_72_add_makes_a_recording_entry_that_does_not_act() {
    let mut e = recorded(&[RED]);
    let entry = steps_entry(&e);
    assert!(entry.recording);
    assert_eq!(entry.members, vec![Item::fixture(251), Item::fixture(252)]);
    assert_eq!(entry.attributes, vec!["Colour".to_string()]);
    assert_eq!(entry.steps.len(), 1);
    let id = entry.id;
    assert_eq!(e.current_effect(), Some(id));
    colour(&mut e, &[251, 252], BLUE);
    assert_eq!(add(&mut e), id, "the next add adds to the same entry");
    assert_eq!(step_colours(&e), [RED, BLUE]);
    assert_eq!(e.effects().len(), 1);
    // While recording the operator sees the programmer's look.
    colour(&mut e, &[251, 252], GREEN);
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.6);
    assert_rgb(&e, 41, (0, 255, 0), "the programmer's green");
}

#[test]
fn fx_72_values_and_palette_references_stay_in_the_programmer() {
    let mut e = recorded(&[RED]);
    let p = e.programmer();
    assert_eq!(
        p.stored_item(Item::fixture(251), "Colour"),
        Some(Stored::Value(Value::Colour(RED))),
        "the step's values stay in the programmer"
    );
    // A palette reference is taken as a reference.
    let mut pal = Palette {
        id: 150,
        number: 50,
        window: Window::Colours,
        handle: 50,
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: Vec::new(),
    };
    for (f, c) in [(251, GREEN), (252, BLUE)] {
        pal.fixtures
            .entry(Item::fixture(f))
            .or_default()
            .insert("Colour".into(), Value::Colour(c));
    }
    e.add_palette(pal).unwrap();
    e.apply_palette(50, Timing::default()).unwrap();
    add(&mut e);
    let step = &steps_entry(&e).steps[1];
    assert!(
        matches!(step.values.get("Colour"), Some(Stored::Reference(r)) if r.palette == 150),
        "{step:?}"
    );
    assert!(e.drain_warnings().is_empty(), "a reference does not warn");
}

#[test]
fn fx_72_no_group_takes_every_attribute() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 0.5).unwrap();
    colour(&mut e, &[251], RED);
    select(&mut e, &[251]);
    e.effect_steps(&StepsOp::Add, None).unwrap();
    let entry = steps_entry(&e);
    let mut attributes = entry.attributes.clone();
    attributes.sort();
    assert_eq!(attributes, ["Colour", "Dimmer"]);
    let held: Vec<&String> = entry.steps[0].values.keys().collect();
    assert_eq!(held, ["Colour", "Dimmer"]);
}

#[test]
fn fx_72_differing_raw_values_take_the_first_targets_with_one_warning() {
    let mut e = rig();
    e.set_programmer_value(251, "Dimmer", 0.5).unwrap();
    e.set_programmer_value(252, "Dimmer", 0.8).unwrap();
    colour(&mut e, &[251], RED);
    colour(&mut e, &[252], GREEN);
    select(&mut e, &[252, 251]);
    e.drain_warnings();
    e.effect_steps(&StepsOp::Add, None).unwrap();
    let step = &steps_entry(&e).steps[0];
    assert_eq!(
        step.values.get("Colour"),
        Some(&Stored::Value(Value::Colour(GREEN))),
        "252 is first in the selection"
    );
    assert_eq!(
        step.values.get("Dimmer"),
        Some(&Stored::Value(Value::Level(0.8)))
    );
    let warnings = e.drain_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0]
            .message
            .contains("Steps hold one value per attribute"),
        "{warnings:?}"
    );
}

#[test]
fn fx_72_finish_starts_the_clock_and_needs_two_steps() {
    let mut e = recorded(&[RED]);
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    let refused = e.effect_steps(&StepsOp::Finish, None).unwrap_err();
    assert!(refused.to_string().contains("two steps"), "{refused}");
    assert!(steps_entry(&e).recording, "still recording");
    colour(&mut e, &[251, 252], BLUE);
    add(&mut e);
    for index in [0, 1] {
        let snap = StepsOp::Set {
            index,
            time: None,
            fade: Some(0.0),
            ease: None,
        };
        e.effect_steps(&snap, None).unwrap();
    }
    e.tick(0.0);
    tick_to(&mut e, 0.0, 5.6); // the entry exists, recording, for 5.6 s
    let id = steps_entry(&e).id;
    let entry = e.effect_steps(&StepsOp::Finish, None).unwrap();
    assert_eq!(entry, id);
    assert!(!steps_entry(&e).recording);
    e.effect_steps(&StepsOp::Finish, None)
        .expect_err("nothing is recording");
    tick_to(&mut e, 5.6, 5.7);
    assert_rgb(&e, 41, (255, 0, 0), "θ 0.1 from Finish: the first step");
    tick_to(&mut e, 5.7, 6.2);
    assert_rgb(&e, 41, (0, 0, 255), "θ 0.6: the second step");
}

#[test]
fn fx_72_update_insert_remove_move_and_set_edit_the_steps() {
    let mut e = recorded(&[RED, GREEN, BLUE]);
    colour(&mut e, &[251, 252], WHITE);
    e.effect_steps(&StepsOp::Update { index: 1 }, C).unwrap();
    assert_eq!(step_colours(&e), [RED, WHITE, BLUE]);
    let yellow = TargetColour {
        r: 1.0,
        g: 1.0,
        b: 0.0,
    };
    colour(&mut e, &[251, 252], yellow);
    e.effect_steps(&StepsOp::Insert { index: 0 }, C).unwrap();
    assert_eq!(step_colours(&e), [yellow, RED, WHITE, BLUE]);
    e.effect_steps(&StepsOp::Remove { index: 0 }, None).unwrap();
    assert_eq!(step_colours(&e), [RED, WHITE, BLUE]);
    e.effect_steps(&StepsOp::Move { index: 0, to: 2 }, None)
        .unwrap();
    assert_eq!(step_colours(&e), [WHITE, BLUE, RED]);
    let set = StepsOp::Set {
        index: 1,
        time: Some(4),
        fade: Some(0.25),
        ease: Some(Ease::Out),
    };
    e.effect_steps(&set, None).unwrap();
    let s = &steps_entry(&e).steps[1];
    assert_eq!((s.time, s.fade, s.ease), (4, 0.25, Ease::Out));
    // Out of range: refused, nothing changes.
    let before = steps_entry(&e).clone();
    for bad in [
        StepsOp::Set {
            index: 1,
            time: Some(0),
            fade: None,
            ease: None,
        },
        StepsOp::Set {
            index: 1,
            time: Some(17),
            fade: None,
            ease: None,
        },
        StepsOp::Set {
            index: 1,
            time: None,
            fade: Some(f32::NAN),
            ease: None,
        },
        StepsOp::Set {
            index: 1,
            time: None,
            fade: Some(1.5),
            ease: None,
        },
        StepsOp::Set {
            index: 3,
            time: Some(2),
            fade: None,
            ease: None,
        },
        StepsOp::Update { index: 3 },
        StepsOp::Insert { index: 4 },
        StepsOp::Remove { index: 3 },
        StepsOp::Move { index: 0, to: 3 },
        StepsOp::Move { index: 3, to: 0 },
    ] {
        assert!(e.effect_steps(&bad, C).is_err(), "{bad:?} refused");
        assert_eq!(steps_entry(&e), &before, "{bad:?} changed nothing");
    }
}

#[test]
fn fx_72_edits_on_a_running_entry_act_from_the_next_tick() {
    let mut e = recorded(&[RED, BLUE]);
    e.effect_set(EffectSet::Bpm(60.0)).unwrap();
    let set = |index| StepsOp::Set {
        index,
        time: None,
        fade: Some(0.0),
        ease: None,
    };
    e.effect_steps(&set(0), None).unwrap();
    e.effect_steps(&set(1), None).unwrap();
    e.effect_steps(&StepsOp::Finish, None).unwrap();
    e.tick(0.0);
    tick_to(&mut e, 0.0, 0.2);
    assert_rgb(&e, 41, (255, 0, 0), "the first step");
    colour(&mut e, &[251, 252], GREEN);
    e.effect_steps(&StepsOp::Update { index: 0 }, C).unwrap();
    tick_to(&mut e, 0.2, 0.225);
    assert_rgb(
        &e,
        41,
        (0, 255, 0),
        "the updated first step, the clock running on",
    );
    // A running entry keeps two steps.
    e.effect_steps(&StepsOp::Remove { index: 0 }, None)
        .expect_err("a step effect needs two steps");
    assert_eq!(steps_entry(&e).steps.len(), 2);
}

#[test]
fn fx_72_each_op_is_one_undo_step() {
    let mut e = recorded(&[RED]);
    let mut h = History::default();
    colour(&mut e, &[251, 252], BLUE);
    h.edit(&mut e, "Add step", None, |e| {
        e.effect_steps(&StepsOp::Add, C)
    })
    .unwrap();
    h.edit(&mut e, "Finish steps", None, |e| {
        e.effect_steps(&StepsOp::Finish, None)
    })
    .unwrap();
    assert!(!steps_entry(&e).recording);
    h.undo(&mut e).unwrap();
    assert!(steps_entry(&e).recording, "undo of Finish records again");
    assert_eq!(steps_entry(&e).steps.len(), 2);
    h.undo(&mut e).unwrap();
    assert_eq!(step_colours(&e), [RED], "undo of Add takes the step back");
}

#[test]
fn fx_72_refusals() {
    let mut e = rig();
    // Nothing selected.
    assert!(e.effect_steps(&StepsOp::Add, C).is_err());
    // No current step entry.
    select(&mut e, &[251]);
    for op in [
        StepsOp::Finish,
        StepsOp::Update { index: 0 },
        StepsOp::Remove { index: 0 },
    ] {
        assert!(e.effect_steps(&op, C).is_err(), "{op:?}");
    }
    // The targets hold nothing in the group.
    assert!(e.effect_steps(&StepsOp::Add, C).is_err());
    assert!(e.effects().is_empty(), "nothing made");
    // At most 32 steps.
    colour(&mut e, &[251], RED);
    for _ in 0..MAX_STEPS {
        add(&mut e);
    }
    assert!(e.effect_steps(&StepsOp::Add, C).is_err(), "a 33rd step");
    assert!(e.effect_steps(&StepsOp::Insert { index: 0 }, C).is_err());
    assert_eq!(steps_entry(&e).steps.len(), MAX_STEPS);
}

#[test]
fn fx_73_an_entry_still_recording_stays_out_of_cues_and_palettes() {
    use cmdmx_core::palette::{Cell, Record};
    use cmdmx_core::playback::PlaybackRecord;
    // FIX-22: one step recorded, not finished.
    let mut e = recorded(&[RED]);
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let cue = &e.playback(pb).unwrap().cues[0];
    assert!(cue.effects.is_empty(), "{:?}", cue.effects);
    assert!(!cue.values.is_empty(), "the values are recorded");
    let pid = e
        .record_palette(&Record::at(Cell::new(Window::Colours, 7)))
        .unwrap();
    let p = e.palettes().find(|p| p.id == pid).unwrap();
    assert!(p.effects.is_empty(), "{:?}", p.effects);
    // Finished, it records.
    colour(&mut e, &[251, 252], BLUE);
    add(&mut e);
    e.effect_steps(&StepsOp::Finish, None).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
    assert_eq!(e.playback(pb).unwrap().cues[0].effects.len(), 1);
}
