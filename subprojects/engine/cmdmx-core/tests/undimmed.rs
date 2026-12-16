//! A lamp blackout cannot darken says so (DIM-02): `specs/modules/patch.md` PAT-54.
//!
//! API under test: `Engine::undimmed()` gives the profile keys and modes in use that nothing
//! dims, with their fixtures; `Engine::undimmed_notice(key, mode, library)` the sentence for one.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::profile::Profile;
use cmdmx_core::value::Value;

const KEY: &str = "T/Par";
const PLAIN: &str = "blackout and the masters do not darken it: its profile has no dimmer.";

/// A par whose first channel is `attribute`; the mode "7 channel" also mixes colour.
fn par(attribute: &str, virtual_dimmer: bool) -> Profile {
    Profile::from_json(&format!(
        r#"{{ "manufacturer": "T", "model": "Par", "source": "user", "modes": [
  {{ "name": "7 channel", "footprint": 4, "virtual_dimmer": {virtual_dimmer}, "attributes": [
    {attribute},
    {{ "name": "Red", "group": "C", "kind": "Ltp", "channel": 2 }},
    {{ "name": "Green", "group": "C", "kind": "Ltp", "channel": 3 }},
    {{ "name": "Blue", "group": "C", "kind": "Ltp", "channel": 4 }} ] }} ] }}"#
    ))
    .unwrap()
}

const LTP: &str = r#"{ "name": "Master Dimmer", "group": "I", "kind": "Ltp", "channel": 1 }"#;
const HTP: &str = r#"{ "name": "Master Dimmer", "group": "I", "kind": "Htp", "channel": 1 }"#;
const DIMMER: &str = r#"{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 }"#;

fn add(e: &mut Engine, count: u32, number: u32, address: u16) -> Vec<u32> {
    e.patch_add(&PatchAdd {
        profile: KEY.into(),
        mode: Some("7 channel".into()),
        count,
        universe: 1,
        address: Some(address),
        number: Some(number),
    })
    .unwrap()
}

/// Eight pars, 101..108, of a profile without a dimmer.
fn rig(profile: Profile) -> (Engine, Vec<u32>) {
    let mut e = Engine::new(Settings::default());
    e.add_profile(KEY, profile).unwrap();
    let ids = add(&mut e, 8, 101, 1);
    (e, ids)
}

fn notice(e: &Engine, library: Option<&Profile>) -> Option<String> {
    e.undimmed_notice(KEY, "7 channel", library)
}

#[test]
fn pat_54_a_lamp_that_blackout_cannot_darken_is_named_once_per_profile_and_mode() {
    let (mut e, ids) = rig(par(LTP, false));
    let found = e.undimmed();
    assert_eq!(found.len(), 1, "ten fixtures, one message: {found:?}");
    let key = (KEY.to_string(), "7 channel".to_string());
    assert_eq!(found[&key].iter().copied().collect::<Vec<_>>(), ids);
    assert_eq!(
        notice(&e, None).unwrap(),
        format!("Par, 7 channel (101–108): {PLAIN}")
    );
    // A gap and a lone number.
    add(&mut e, 1, 120, 101);
    add(&mut e, 2, 110, 201);
    assert_eq!(
        notice(&e, None).unwrap(),
        format!("Par, 7 channel (101–108, 110–111, 120): {PLAIN}")
    );
}

#[test]
fn pat_54_a_lamp_the_masters_reach_is_silent() {
    for (what, profile) in [
        ("a Dimmer", par(DIMMER, false)),
        ("another HTP intensity", par(HTP, false)),
        ("a virtual dimmer", par(LTP, true)),
        (
            "no intensity at all",
            par(
                r#"{ "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 }"#,
                false,
            ),
        ),
    ] {
        let (e, _) = rig(profile);
        assert!(e.undimmed().is_empty(), "{what}");
        assert_eq!(notice(&e, None), None, "{what}");
    }
}

#[test]
fn pat_54_a_dimmer_in_a_cell_counts() {
    let cells = |kind: &str| {
        Profile::from_json(&format!(
            r#"{{ "manufacturer": "T", "model": "Par", "source": "user", "modes": [
  {{ "name": "7 channel", "footprint": 2, "attributes": [], "cells": [
    {{ "name": "1", "attributes": [ {{ "name": "Dimmer", "group": "I", "kind": "{kind}", "channel": 1 }} ] }},
    {{ "name": "2", "attributes": [ {{ "name": "Dimmer", "group": "I", "kind": "{kind}", "channel": 2 }} ] }} ] }} ] }}"#
        ))
        .unwrap()
    };
    assert!(rig(cells("Htp")).0.undimmed().is_empty());
    assert_eq!(rig(cells("Ltp")).0.undimmed().len(), 1);
}

#[test]
fn pat_54_update_profile_is_named_only_when_it_mends_the_lamp() {
    let (mut e, _) = rig(par(LTP, false));
    let mended = par(DIMMER, false);
    assert_eq!(
        notice(&e, Some(&mended)).unwrap(),
        format!("Par, 7 channel (101–108): {PLAIN} Update from library mends it.")
    );
    // The library's copy is no better, or does not have the mode.
    for library in [par(LTP, false), {
        let mut p = par(DIMMER, false);
        p.modes[0].name = "Other".into();
        p
    }] {
        assert_eq!(
            notice(&e, Some(&library)).unwrap(),
            format!("Par, 7 channel (101–108): {PLAIN}")
        );
    }
    // Asking changed nothing; the update then mends it.
    assert_eq!(e.profile(KEY), Some(&par(LTP, false)));
    assert_eq!(e.update_profile(KEY, mended), Ok(8));
    assert!(e.undimmed().is_empty());
    assert_eq!(notice(&e, None), None);
}

#[test]
fn pat_54_an_update_that_would_be_refused_gives_its_reason() {
    let (mut e, ids) = rig(par(LTP, false));
    e.set_programmer_value(ids[0], "Master Dimmer", Value::Level(1.0))
        .unwrap();
    assert_eq!(
        notice(&e, Some(&par(DIMMER, false))).unwrap(),
        format!(
            "Par, 7 channel (101–108): {PLAIN} Update from library would mend it, but Master Dimmer \
             is used by the programmer."
        )
    );
}
