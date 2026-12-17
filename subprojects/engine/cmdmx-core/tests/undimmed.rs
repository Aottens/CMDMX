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
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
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

// ---- PAT-54: a channel that becomes a Dimmer with a range (LIB-49, LIB-50; DIM-03) ----------

/// The par with a shutter of this name on channel 1, as the import made it before DIM-03.
fn shutter(name: &str) -> Profile {
    par(
        &format!(r#"{{ "name": "{name}", "group": "I", "kind": "Ltp", "channel": 1, {SLOTS} }}"#),
        false,
    )
}

const SLOTS: &str = r#""slots": [ { "name": "Closed", "from": 0, "to": 14 },
    { "name": "Open", "from": 15, "to": 255 } ]"#;

/// The same par as the import makes it now.
fn split(partner: &str) -> Profile {
    par(
        &format!(
            r#"{{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1,
                  "range": {{ "dark": 0, "from": 15, "to": 15 }} }},
               {{ "name": "{partner}", "group": "I", "kind": "Ltp", "channel": 1, {SLOTS} }}"#
        ),
        false,
    )
}

#[test]
fn pat_54_an_update_that_splits_a_channel_a_cue_holds_is_refused_under_the_same_name() {
    let (mut e, ids) = rig(shutter("Shutter"));
    e.set_programmer_value(ids[0], "Shutter", Value::Level(1.0))
        .unwrap();
    let by_programmer = e.update_profile(KEY, split("Shutter")).unwrap_err();
    assert!(
        by_programmer
            .to_string()
            .contains("Shutter is used by the programmer"),
        "{by_programmer}"
    );
    // Only in a cue: its light would be gone, as nothing in it brings the new Dimmer up.
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    e.clear();
    let by_cue = e.update_profile(KEY, split("Shutter")).unwrap_err();
    assert!(
        by_cue
            .to_string()
            .contains("Shutter is used by cue 1 of list 1"),
        "{by_cue}"
    );
    assert_eq!(e.profile(KEY), Some(&shutter("Shutter")), "nothing changed");
    assert_eq!(
        notice(&e, Some(&split("Shutter"))).unwrap(),
        format!(
            "Par, 7 channel (101–108): {PLAIN} Update from library would mend it, but Shutter is \
             used by cue 1 of list 1."
        )
    );
}

#[test]
fn pat_54_an_update_that_splits_a_channel_nothing_holds_goes_through() {
    let (mut e, ids) = rig(shutter("Shutter"));
    // A value for another channel does not stand in the way.
    e.set_programmer_value(ids[0], "Red", Value::Level(1.0))
        .unwrap();
    assert_eq!(
        notice(&e, Some(&split("Shutter"))).unwrap(),
        format!("Par, 7 channel (101–108): {PLAIN} Update from library mends it.")
    );
    assert_eq!(e.update_profile(KEY, split("Shutter")), Ok(8));
    assert!(e.undimmed().is_empty());
    // Held by the new profile, it is the new Shutter's: a later update is not in its way.
    e.set_programmer_value(ids[0], "Shutter", Value::Level(0.5))
        .unwrap();
    e.set_programmer_value(ids[0], "Dimmer", Value::Level(0.5))
        .unwrap();
    let mut next = split("Shutter");
    next.modes[0].attributes[2].default = 0.5;
    assert_eq!(e.update_profile(KEY, next), Ok(8));
}

#[test]
fn pat_54_a_level_of_an_old_dimmer_that_also_strobed_holds_the_update_up() {
    // The old "Dimmer" was the whole byte: its 100 % was the open range, its 60 % a strobe.
    let (mut e, ids) = rig(shutter("Dimmer"));
    e.set_programmer_value(ids[0], "Dimmer", Value::Level(0.6))
        .unwrap();
    let refused = e.update_profile(KEY, split("Strobe")).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("Dimmer is used by the programmer"),
        "{refused}"
    );
}

#[test]
fn pat_54_a_palette_that_holds_the_old_shutter_of_a_cell_counts() {
    let cells = |a: &str| {
        Profile::from_json(&format!(
            r#"{{ "manufacturer": "T", "model": "Par", "source": "user", "modes": [
  {{ "name": "7 channel", "footprint": 1, "attributes": [], "cells": [ {{ "attributes": [ {a} ] }} ] }} ] }}"#
        ))
        .unwrap()
    };
    let old = cells(&format!(
        r#"{{ "name": "Shutter", "group": "I", "kind": "Ltp", "channel": 1, {SLOTS} }}"#
    ));
    let new = cells(&format!(
        r#"{{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1,
              "range": {{ "dark": 0, "from": 15, "to": 15 }} }},
           {{ "name": "Shutter", "group": "I", "kind": "Ltp", "channel": 1, {SLOTS} }}"#
    ));
    for item in [Item::cell(1, 1), Item::fixture(1)] {
        let (mut e, ids) = rig(old.clone());
        let item = Item {
            fixture: ids[0],
            ..item
        };
        e.set_item_value(item, "Shutter", Value::Level(1.0))
            .unwrap();
        assert!(e.update_profile(KEY, new.clone()).is_err(), "{item:?}");
    }
}
