//! The effect wheels follow the entry (P2-11): `specs/modules/effects.md` FX-93 (amends FX-17
//! and FX-81). The wheel names and steps of the other kinds are `fx_17_…` in
//! `tests/effect_programmer.rs` and `fx_81_…` in `tests/fx_spreads.rs`.
//!
//! API under test: `Engine::wheel_layout()` while the effect wheels are on is built from the
//! current entry (FX-38's rule for the editor: Width only on a Square, Pulse or Burst; Crossfade
//! only on a ColourMix; Top only in Absolute mode); a `Map` entry gets Size, Speed, Angle, Zoom,
//! Repeat, Crossfade, Top (output Dimmer or Both) and Beats. `Engine::turn_wheel` steps per
//! `Coarse` step: Angle 15° (endless, kept in 0..360), Zoom 10 % (0.1..=10), Repeat 1 (1..=16),
//! a map's Crossfade 5 % (0..=1). `programmer_view().wheels` carries the same names, each value a
//! fraction of its range: Angle / 360, (Zoom − 0.1) / 9.9, (Repeat − 1) / 15, Crossfade.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{EffectApply, EffectSet, Entry, EntryId, Map, Shape, Wave};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Resolution::Coarse;
use common::{church, select};
use serde_json::json;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

/// The church rig plus RGB pars 251 and 252 at 41 and 45.
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (id, address) in [(251, 41), (252, 45)] {
        e.patch(cmdmx_core::patch::Fixture {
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
            universe: 1,
            address,
        })
        .unwrap();
    }
    e
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn entry(e: &Engine, id: EntryId) -> &Entry {
    e.effects().iter().find(|x| x.id == id).unwrap()
}

fn map(e: &Engine, id: EntryId) -> &Map {
    entry(e, id).map.as_ref().unwrap()
}

/// A `Linear` map with `output` on pars 251 and 252 through an effect palette, wheels on.
fn map_on_pars(output: &str) -> (Engine, EntryId) {
    let mut e = rig();
    let attributes = match output {
        "Colour" => json!(["Colour"]),
        "Dimmer" => json!(["Dimmer"]),
        _ => json!(["Colour", "Dimmer"]),
    };
    let entry: Entry = serde_json::from_value(json!({
        "shape": {"Map": "Linear"},
        "attributes": attributes,
        "params": {"size": 1.0, "bpm": 20.0, "crossfade": 0.5, "mode": "Absolute"},
        "colours": [{"r": 1.0, "g": 0.0, "b": 0.0}, {"r": 0.0, "g": 0.0, "b": 1.0}],
        "map": {"output": output},
    }))
    .unwrap();
    e.add_palette(Palette {
        id: 101,
        number: 1,
        window: Window::Colours,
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
    select(&mut e, &[251, 252]);
    let id = e.effect_apply(&EffectApply::Palette(1)).unwrap();
    e.set_effect_wheels(true);
    (e, id)
}

// ---------- the other kinds: what the entry does not use is left out ----------

#[test]
fn fx_93_a_wave_without_a_width_leaves_it_out() {
    let mut e = rig();
    select(&mut e, &[201, 202]);
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: None,
    })
    .unwrap();
    e.set_effect_wheels(true);
    assert_eq!(
        e.wheel_layout(),
        names(&[
            "Size",
            "Speed",
            "Spread",
            "Phase",
            "Top",
            "Beats",
            "Wings",
            "Size →",
            "Speed →"
        ])
    );
}

#[test]
fn fx_93_a_relative_entry_leaves_out_top() {
    let mut e = rig();
    select(&mut e, &[101]);
    e.effect_apply(&EffectApply::Look("Circle".into())).unwrap();
    e.set_effect_wheels(true);
    assert_eq!(
        e.wheel_layout(),
        names(&[
            "Size",
            "Speed",
            "Spread",
            "Phase",
            "Beats",
            "Wings",
            "Size →",
            "Speed →"
        ])
    );
}

#[test]
fn fx_93_a_square_keeps_every_wheel() {
    let mut e = rig();
    select(&mut e, &[201, 202, 203, 204]);
    e.effect_apply(&EffectApply::Look("Dimmer chase".into()))
        .unwrap();
    e.set_effect_wheels(true);
    assert_eq!(e.wheel_layout().len(), 10);
}

// ---------- a map ----------

#[test]
fn fx_93_a_colour_map_has_its_own_wheels() {
    let (e, _) = map_on_pars("Colour");
    assert_eq!(
        e.wheel_layout(),
        names(&[
            "Size",
            "Speed",
            "Angle",
            "Zoom",
            "Repeat",
            "Crossfade",
            "Beats"
        ])
    );
}

#[test]
fn fx_93_a_map_with_a_dimmer_output_gains_top() {
    for output in ["Dimmer", "Both"] {
        let (e, _) = map_on_pars(output);
        assert_eq!(
            e.wheel_layout(),
            names(&[
                "Size",
                "Speed",
                "Angle",
                "Zoom",
                "Repeat",
                "Crossfade",
                "Top",
                "Beats"
            ]),
            "{output}"
        );
    }
}

#[test]
fn fx_93_angle_turns_endlessly() {
    let (mut e, id) = map_on_pars("Colour");
    e.effect_set(EffectSet::Angle(350.0)).unwrap();
    e.turn_wheel("Angle", 1, Coarse).unwrap();
    assert!((map(&e, id).angle - 5.0).abs() < 1e-4, "350° + 15° → 5°");
    e.turn_wheel("Angle", -1, Coarse).unwrap();
    assert!((map(&e, id).angle - 350.0).abs() < 1e-4, "5° − 15° → 350°");
    e.turn_wheel("Angle", 48, Coarse).unwrap();
    assert!((map(&e, id).angle - 350.0).abs() < 1e-3, "two turns");
}

#[test]
fn fx_93_zoom_repeat_and_crossfade_step_and_hold_at_their_ends() {
    let (mut e, id) = map_on_pars("Colour");
    e.turn_wheel("Zoom", 2, Coarse).unwrap();
    assert!((map(&e, id).zoom - 1.2).abs() < 1e-4, "zoom 10 % a step");
    e.turn_wheel("Zoom", -100, Coarse).unwrap();
    assert!((map(&e, id).zoom - 0.1).abs() < 1e-4, "held at 10 %");
    e.turn_wheel("Zoom", 1000, Coarse).unwrap();
    assert!((map(&e, id).zoom - 10.0).abs() < 1e-4, "held at 1000 %");
    e.turn_wheel("Repeat", 3, Coarse).unwrap();
    assert_eq!(map(&e, id).repeat, 4, "repeat 1 a step");
    e.turn_wheel("Repeat", 100, Coarse).unwrap();
    assert_eq!(map(&e, id).repeat, 16);
    e.turn_wheel("Repeat", -100, Coarse).unwrap();
    assert_eq!(map(&e, id).repeat, 1);
    e.turn_wheel("Crossfade", 2, Coarse).unwrap();
    let cf = entry(&e, id).params.crossfade;
    assert!(
        (cf - 0.6).abs() < 1e-4,
        "a map's crossfade 5 % a step: {cf}"
    );
    e.turn_wheel("Crossfade", 100, Coarse).unwrap();
    assert!((entry(&e, id).params.crossfade - 1.0).abs() < 1e-6);
    e.turn_wheel("Size", -10, Coarse).unwrap();
    assert!((entry(&e, id).params.size - 0.9).abs() < 1e-4);
    e.turn_wheel("Speed", 5, Coarse).unwrap();
    let bpm = entry(&e, id).params.bpm;
    assert!((bpm - 23.185).abs() < 0.01, "speed 3 % a step: {bpm}");
    assert!(
        e.turn_wheel("Spread", 1, Coarse).is_err(),
        "a map has no Spread wheel"
    );
}

#[test]
fn fx_93_the_wheels_in_engine_state_follow_the_map() {
    let (mut e, _) = map_on_pars("Dimmer");
    e.effect_set(EffectSet::Angle(90.0)).unwrap();
    e.effect_set(EffectSet::Zoom(5.05)).unwrap();
    e.effect_set(EffectSet::Repeat(4)).unwrap();
    let wheels = e.programmer_view().wheels;
    let got: Vec<&str> = wheels.iter().map(|w| w.attribute.as_str()).collect();
    assert_eq!(
        got,
        [
            "Size",
            "Speed",
            "Angle",
            "Zoom",
            "Repeat",
            "Crossfade",
            "Top",
            "Beats"
        ]
    );
    let value = |name: &str| wheels.iter().find(|w| w.attribute == name).unwrap().value;
    assert!((value("Angle") - 0.25).abs() < 1e-4);
    assert!((value("Zoom") - 0.5).abs() < 1e-4);
    assert!((value("Repeat") - 0.2).abs() < 1e-4);
    assert!((value("Crossfade") - 0.5).abs() < 1e-4);
}
