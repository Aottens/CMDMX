//! A lamp with only white, UV or amber LEDs gets a Dimmer (FIX-234): `fixture-library.md` LIB-08,
//! `patch.md` PAT-54, `programmer.md` PRG-39.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::library::qlcplus::import;
use cmdmx_core::palette::{Cell, Record, Timing, Window};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::playback::{Playback, PlaybackRecord};
use cmdmx_core::profile::{Mode, Profile};
use cmdmx_core::programmer::Item;
use cmdmx_core::undo::History;
use cmdmx_core::value::Value;

/// (name, preset or "" for a channel of group Intensity); `heads` hold 0-based channels.
fn lamp(channels: &[(&str, &str)], heads: &[&[u16]]) -> Profile {
    let defs: String = (channels.iter())
        .map(|(n, p)| match *p {
            "" => format!(r#"<Channel Name="{n}"><Group Byte="0">Intensity</Group></Channel>"#),
            p => format!(r#"<Channel Name="{n}" Preset="{p}"/>"#),
        })
        .collect();
    let used: String = (channels.iter().enumerate())
        .map(|(i, (n, _))| format!(r#"<Channel Number="{i}">{n}</Channel>"#))
        .collect();
    let heads: String = (heads.iter())
        .map(|h| {
            let c: String = h
                .iter()
                .map(|n| format!("<Channel>{n}</Channel>"))
                .collect();
            format!("<Head>{c}</Head>")
        })
        .collect();
    let xml = format!(
        r#"<FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
        <Manufacturer>T</Manufacturer><Model>Lamp</Model><Type>Other</Type>
        {defs}<Mode Name="M">{used}{heads}</Mode></FixtureDefinition>"#
    );
    import(&xml, "test.qxf").unwrap().profile
}

const WARM: (&str, &str) = ("Warm White", "IntensityWhite");
const COOL: (&str, &str) = ("Cool White", "IntensityWhite");
const AMBER: (&str, &str) = ("Amber", "IntensityAmber");
const UV: (&str, &str) = ("UV", "IntensityUV");

fn mode(p: &Profile) -> &Mode {
    &p.modes[0]
}

/// The profile as a show from before this change holds it: no virtual Dimmer, emitters at 0.
fn old(p: &Profile) -> Profile {
    let mut p = p.clone();
    let m = &mut p.modes[0];
    m.virtual_dimmer = false;
    for a in (m.attributes.iter_mut()).chain(m.cells.iter_mut().flat_map(|c| &mut c.attributes)) {
        (a.default, a.locate, a.highlight) = (0.0, None, None);
    }
    p
}

fn rig(p: &Profile) -> (Engine, u32) {
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", p.clone()).unwrap();
    let ids = e
        .patch_add(&PatchAdd {
            profile: "K".into(),
            mode: Some("M".into()),
            count: 1,
            universe: 1,
            address: Some(1),
            number: Some(1),
        })
        .unwrap();
    (e, ids[0])
}

fn bytes(e: &Engine, n: u16) -> Vec<u8> {
    (1..=n)
        .map(|c| e.frame(1).unwrap().channel(c).unwrap())
        .collect()
}

fn stored(e: &Engine) -> Vec<Playback> {
    e.playbacks().cloned().collect()
}

#[test]
fn lib_08_a_lamp_with_only_emitters_has_a_virtual_dimmer() {
    for (what, p) in [
        ("UV", lamp(&[UV], &[])),
        ("two whites", lamp(&[WARM, COOL], &[])),
        (
            "a strobe beside it",
            lamp(&[UV, ("Strobing", "ShutterStrobeSlowFast")], &[]),
        ),
        (
            "per cell",
            lamp(
                &[WARM, COOL, ("White 3", "IntensityWhite")],
                &[&[0], &[1], &[2]],
            ),
        ),
    ] {
        assert!(mode(&p).has_virtual_dimmer(), "{what}");
        assert!(!mode(&p).undimmed(), "{what}");
    }
}

#[test]
fn lib_08_a_lamp_that_dims_otherwise_or_in_part_gets_none() {
    for (what, p) in [
        ("a Dimmer", lamp(&[UV, ("Dimmer", "IntensityDimmer")], &[])),
        (
            "numbered dimmers",
            lamp(&[UV, ("Dimmer 1", ""), ("Dimmer 2", "")], &[]),
        ),
        (
            "a part's dimmer",
            lamp(&[UV, ("Moon Flower Dimmer", "")], &[]),
        ),
    ] {
        assert!(!mode(&p).virtual_dimmer, "{what}");
    }
    let p = lamp(&[UV, ("Dimmer 1", ""), ("Dimmer 2", "")], &[]);
    assert!(!mode(&p).undimmed(), "the numbered ones stay HTP");
    let p = lamp(&[UV, ("Moon Flower Dimmer", "")], &[]);
    assert!(mode(&p).undimmed(), "and PAT-54 still names the lamp");
}

#[test]
fn lib_08_the_dimmer_alone_lights_the_white_and_blackout_darkens_it() {
    let p = lamp(&[WARM, COOL, AMBER, UV], &[]);
    let (mut e, id) = rig(&p);
    e.tick(0.0);
    assert_eq!(bytes(&e, 4), [0; 4], "dark as patched");
    e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
        .unwrap();
    e.tick(0.025);
    assert_eq!(bytes(&e, 4), [255, 255, 0, 0]);
    e.set_grand_master(0.5).unwrap();
    e.tick(0.05);
    assert_eq!(bytes(&e, 4), [128, 128, 0, 0]);
    e.set_grand_master(0.0).unwrap();
    e.tick(0.075);
    assert_eq!(bytes(&e, 4), [0; 4]);
    // Without a white one, every LED.
    let (mut e, id) = rig(&lamp(&[AMBER, UV], &[]));
    e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
        .unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 2), [255, 255]);
}

#[test]
fn lib_08_prg_39_locate_and_highlight_light_the_white() {
    let p = lamp(&[WARM, COOL, UV], &[]);
    let (mut e, id) = rig(&p);
    e.select_fixture(id).unwrap();
    e.locate(&[AttributeGroup::I, AttributeGroup::C]).unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 3), [255, 255, 0]);
    let (mut e, id) = rig(&p);
    e.select_fixture(id).unwrap();
    e.set_programmer_value(id, "Warm White", Value::Level(0.0))
        .unwrap();
    e.set_highlight(true).unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 3), [255, 255, 0]);
}

#[test]
fn pat_54_a_lamp_with_only_emitters_is_named() {
    let new = lamp(&[UV], &[]);
    let (e, _) = rig(&old(&new));
    assert_eq!(e.undimmed().len(), 1);
    let text = e.undimmed_notice("K", "M", Some(&new)).unwrap();
    assert!(text.ends_with("Update from library mends it."), "{text}");
}

/// Update while `set` is on stage from the programmer, then from a cue: the same light, and dark
/// under the Grand Master at 0. Undo gives the show back.
fn keeps(new: &Profile, set: &[(Option<u16>, &str, f32)], want: &[u8]) {
    let n = u16::try_from(want.len()).unwrap();
    for from_cue in [false, true] {
        let (mut e, id) = rig(&old(new));
        for &(cell, name, v) in set {
            let item = cell.map_or(Item::fixture(id), |c| Item::cell(id, c));
            e.set_item_value(item, name, Value::Level(v)).unwrap();
        }
        if from_cue {
            e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
            e.clear();
            e.clear();
            let p = e.playbacks().next().unwrap().id;
            e.set_fader(p, 1.0, 0.0).unwrap();
        }
        e.tick(0.0);
        e.tick(1.0);
        assert_eq!(bytes(&e, n), want, "before, from_cue {from_cue}");
        let playbacks = stored(&e);
        let mut h = History::default();
        h.edit(&mut e, "Update profile Lamp", None, |e| {
            e.update_profile("K", new.clone())
        })
        .unwrap();
        e.tick(1.025);
        assert_eq!(bytes(&e, n), want, "after, from_cue {from_cue}");
        e.set_grand_master(0.0).unwrap();
        e.tick(1.05);
        assert_eq!(
            bytes(&e, n),
            vec![0; want.len()],
            "blackout, from_cue {from_cue}"
        );
        if from_cue {
            assert!(e
                .drain_notices()
                .iter()
                .any(|n| n == "Added Dimmer to 1 cue"));
            assert_ne!(stored(&e), playbacks);
            h.undo(&mut e).unwrap();
            assert_eq!(stored(&e), playbacks);
        }
    }
}

#[test]
fn pat_54_an_update_keeps_a_look_with_white() {
    keeps(&lamp(&[UV], &[]), &[(None, "UV", 0.6)], &[153]);
    // The cool white the look never held stays off.
    keeps(
        &lamp(&[WARM, COOL], &[]),
        &[(None, "Warm White", 1.0)],
        &[255, 0],
    );
    let bar = lamp(
        &[("White 1", "IntensityWhite"), ("White 2", "IntensityWhite")],
        &[&[0], &[1]],
    );
    keeps(&bar, &[(Some(1), "White", 1.0)], &[255, 0]);
}

#[test]
fn pat_54_an_update_keeps_a_palette_with_white() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, id) = rig(&old(&new));
    e.select_fixture(id).unwrap();
    e.set_programmer_value(id, "Warm White", Value::Level(1.0))
        .unwrap();
    e.record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    e.clear();
    e.clear();
    e.update_profile("K", new).unwrap();
    e.select_fixture(id).unwrap();
    e.apply_palette(1, Timing::default()).unwrap();
    e.tick(0.0);
    e.tick(1.0);
    assert_eq!(bytes(&e, 2), [255, 0]);
}

#[test]
fn pat_54_an_update_adds_no_dimmer_to_other_looks() {
    let new = lamp(&[UV, ("Strobing", "ShutterStrobeSlowFast")], &[]);
    let (mut e, id) = rig(&old(&new));
    e.set_programmer_value(id, "Strobe", Value::Level(0.5))
        .unwrap();
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    let before = stored(&e);
    e.update_profile("K", new).unwrap();
    assert_eq!(stored(&e), before);
}
