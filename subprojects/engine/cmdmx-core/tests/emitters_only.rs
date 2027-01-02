//! A lamp with only white, UV or amber LEDs gets a Dimmer (FIX-234): `fixture-library.md` LIB-08,
//! `patch.md` PAT-54, `programmer.md` PRG-39.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::attribute::{AttributeGroup, AttributeKind};
use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{EffectApply, Shape, Wave};
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::library::channel_list::{build, ChannelList, ChannelType};
use cmdmx_core::library::qlcplus::import;
use cmdmx_core::palette::{Cell, Record, RecordAs, Window};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::playback::{AddCue, PlaybackRecord};
use cmdmx_core::profile::{Mode, Profile};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::Meta;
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
            "Chauvet COLORstrip Mini: red and green sit on another channel",
            lamp(&[("Strobe/Green", ""), ("Blue", "IntensityBlue")], &[]),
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

/// The masters darken its LEDs themselves (ENG-34), so there is nothing to warn about.
#[test]
fn pat_54_a_lamp_with_only_emitters_is_silent() {
    for p in [
        lamp(&[UV], &[]),
        lamp(&[WARM, AMBER, ("Strobe", "ShutterStrobeSlowFast")], &[]),
        lamp(&[WARM, COOL], &[&[0], &[1]]),
    ] {
        let (e, _) = rig(&old(&p));
        assert!(e.undimmed().is_empty());
        assert_eq!(e.undimmed_notice("K", "M", Some(&p)), None);
    }
}

/// What a dimmer of its own holds, or a colour on another channel, stays lit: it is named.
#[test]
fn pat_54_a_lamp_with_a_part_the_masters_do_not_reach_is_named() {
    for p in [
        lamp(&[UV, ("Moon Flower Dimmer", "")], &[]),
        lamp(&[("Strobe/Green", ""), ("Blue", "IntensityBlue")], &[]),
    ] {
        let (e, _) = rig(&p);
        assert_eq!(e.undimmed().len(), 1);
        assert_eq!(
            e.undimmed_notice("K", "M", Some(&p)).unwrap(),
            "Lamp, M (1): blackout and the masters darken its LEDs only: the rest of it has no dimmer."
        );
    }
}

fn meta() -> Meta {
    Meta {
        name: "T".into(),
        created: "2026-12-28T09:00:00Z".into(),
        modified: "2026-12-28T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn record(e: &mut Engine, id: u32, set: &[(&str, f32)], add: bool) {
    e.clear();
    e.clear();
    e.select_fixture(id).unwrap();
    for &(n, v) in set {
        e.set_programmer_value(id, n, Value::Level(v)).unwrap();
    }
    let add = add.then_some(AddCue::Append);
    e.record_playback(&PlaybackRecord {
        add,
        ..PlaybackRecord::at(1, 1)
    })
    .unwrap();
    e.clear();
    e.clear();
}

/// What may hold the light of the lamp, by the place the refusal names.
type Held = (&'static str, fn(&mut Engine, u32));

fn white(e: &mut Engine, id: u32) {
    e.select_fixture(id).unwrap();
    e.set_programmer_value(id, "Warm White", Value::Level(1.0))
        .unwrap();
}

fn wave(e: &mut Engine, id: u32) {
    e.select_fixture(id).unwrap();
    e.effect_apply(&EffectApply::Shape {
        shape: Shape::Wave(Wave::Sine),
        attribute: Some("Warm White".into()),
    })
    .unwrap();
}

fn empty(e: &mut Engine) {
    e.clear();
    e.clear();
}

fn look(e: &mut Engine) {
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    empty(e);
}

fn palette(e: &mut Engine, window: Window, record_as: RecordAs) {
    e.record_palette(&Record {
        record_as,
        ..Record::at(Cell::new(window, 1))
    })
    .unwrap();
    empty(e);
}

/// An update that gives a lamp its first Dimmer is refused where a look would go dark with it, and
/// changes nothing: no cue, no palette, no programmer, no frame.
#[test]
fn pat_54_a_first_dimmer_is_refused_while_something_holds_the_light() {
    let cases: [Held; 9] = [
        ("the programmer", white),
        ("the programmer", wave),
        ("the programmer", |e, id| {
            e.select_fixture(id).unwrap();
            e.locate(&[AttributeGroup::C]).unwrap();
        }),
        ("the programmer", |e, id| {
            white(e, id);
            e.enter_blind();
            empty(e);
        }),
        ("cue 1 of list 1", |e, id| {
            white(e, id);
            look(e);
        }),
        ("cue 1 of list 1", |e, id| {
            wave(e, id);
            look(e);
        }),
        ("cue 1 of list 1", |e, id| {
            e.select_fixture(id).unwrap();
            e.set_item_value(Item::cell(id, 1), "White", Value::Level(0.0))
                .unwrap();
            look(e);
        }),
        ("palette 1", |e, id| {
            white(e, id);
            palette(e, Window::Colours, RecordAs::Normal);
        }),
        ("palette 1", |e, id| {
            white(e, id);
            palette(e, Window::Colours, RecordAs::Shared);
        }),
    ];
    let plain = lamp(&[WARM, COOL], &[]);
    let cells = lamp(
        &[("White 1", "IntensityWhite"), ("White 2", "IntensityWhite")],
        &[&[0], &[1]],
    );
    // A real dimmer as well as a virtual one.
    let mut real = old(&plain);
    real.modes[0].attributes.remove(1);
    let mut dimmer = plain.modes[0].attributes[1].clone();
    (dimmer.name, dimmer.emitter) = ("Dimmer".into(), false);
    (dimmer.group, dimmer.kind) = (AttributeGroup::I, AttributeKind::Htp);
    (dimmer.default, dimmer.locate, dimmer.highlight) = (0.0, None, None);
    real.modes[0].attributes.push(dimmer);
    for (k, (place, hold)) in cases.into_iter().enumerate() {
        let news: &[&Profile] = if k == 6 { &[&cells] } else { &[&plain, &real] };
        for &new in news {
            let (mut e, id) = rig(&old(if k == 6 { &cells } else { &plain }));
            hold(&mut e, id);
            e.tick(0.0);
            e.drain_notices();
            let (before, show) = (bytes(&e, 2), e.to_show(meta()));
            let refused = e.update_profile("K", new.clone()).unwrap_err().to_string();
            // Of several whites that are held the first by name is told.
            let told = |message: &str| {
                ["White", "Warm White", "Cool White"]
                    .iter()
                    .any(|w| message == format!("{w} is used by {place}"))
            };
            assert!(told(&refused), "case {k}: {refused}");
            let edited = e.save_profile("K", new.clone()).unwrap_err().to_string();
            assert!(told(&edited), "case {k}, LIB-25: {edited}");
            e.tick(0.0);
            assert_eq!(bytes(&e, 2), before, "case {k}");
            assert_eq!(e.to_show(meta()), show, "case {k}");
            assert!(e.drain_notices().is_empty(), "case {k}");
        }
    }
}

/// The Colour of a lamp that mixes colour without a dimmer counts as its LEDs do.
#[test]
fn pat_54_a_first_dimmer_is_refused_while_a_cue_holds_the_colour() {
    let new = lamp(
        &[
            ("Red", "IntensityRed"),
            ("Green", "IntensityGreen"),
            ("Blue", "IntensityBlue"),
        ],
        &[],
    );
    let mut was = new.clone();
    was.modes[0].virtual_dimmer = false;
    let (mut e, id) = rig(&was);
    e.select_fixture(id).unwrap();
    let red = TargetColour {
        r: 1.0,
        g: 0.0,
        b: 0.0,
    };
    e.set_programmer_value(id, "Colour", Value::Colour(red))
        .unwrap();
    look(&mut e);
    let refused = e.update_profile("K", new).unwrap_err().to_string();
    assert!(
        refused.contains("Colour is used by cue 1 of list 1"),
        "{refused}"
    );
}

/// Nothing holds its light: the update goes through, LEDs a look left on go out with it, and what
/// holds another channel, or an effect in a palette, which names no lamp, does not stand in the way. Undo gives it back.
#[test]
fn pat_54_a_first_dimmer_goes_through_when_nothing_holds_the_light() {
    let new = lamp(&[WARM, COOL, ("Strobe", "ShutterStrobeSlowFast")], &[]);
    let (mut e, id) = rig(&old(&new));
    let strobe = (old(&new).modes[0].attributes.iter())
        .find(|a| !a.emitter)
        .map(|a| a.name.clone())
        .unwrap();
    white(&mut e, id);
    look(&mut e);
    let playback = (e.playbacks().next().unwrap()).id;
    e.set_fader(playback, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.release_playback(playback, 0.1).unwrap();
    e.tick(0.1);
    e.delete_playback(playback).unwrap();
    e.tick(0.15);
    assert_eq!(bytes(&e, 1), [255], "left on");
    record(&mut e, id, &[(strobe.as_str(), 0.0)], false);
    wave(&mut e, id);
    palette(&mut e, Window::Colours, RecordAs::Normal);
    let mut h = History::default();
    h.edit(&mut e, "Update profile Lamp", None, |e| {
        e.update_profile("K", new.clone())
    })
    .unwrap();
    e.tick(0.2);
    assert_eq!(bytes(&e, 1), [0]);
    e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
        .unwrap();
    e.tick(0.3);
    assert_eq!(bytes(&e, 1), [255], "its Dimmer lights it");
    empty(&mut e);
    h.undo(&mut e).unwrap();
    assert_eq!(e.profile("K"), Some(&old(&new)));
}

#[test]
fn lib_08_a_typed_channel_list_follows_the_same_rule() {
    let p = build(&ChannelList {
        manufacturer: "T".into(),
        model: "Lamp".into(),
        mode: "M".into(),
        channels: vec![ChannelType::WarmWhite, ChannelType::UV],
    })
    .unwrap();
    assert!(mode(&p).has_virtual_dimmer());
    let levels: Vec<_> = (mode(&p).attributes.iter())
        .map(|a| (a.default, a.locate, a.highlight))
        .collect();
    assert_eq!(
        levels,
        [(1.0, Some(1.0), Some(1.0)), (0.0, Some(0.0), Some(0.0))]
    );
}

/// LIB-25: an edit of a default reaches the output under a look below its trigger point, and not
/// under one that holds the attribute.
#[test]
fn lib_25_a_new_default_under_a_look_that_is_not_there_yet() {
    let was = lamp(&[UV, ("Strobe", "StrobeModeShutter")], &[]);
    let was = old(&was);
    let name = was.modes[0].attributes[1].name.clone();
    let mut now = was.clone();
    now.modes[0].attributes[1].default = 0.5;
    for (level, want) in [(0.01, 128), (1.0, 0)] {
        let (mut e, id) = rig(&was);
        record(&mut e, id, &[(name.as_str(), 0.0)], false);
        let p = e.playbacks().next().unwrap().id;
        e.set_fader(p, level, 0.0).unwrap();
        e.tick(0.0);
        e.tick(0.1);
        e.update_profile("K", now.clone()).unwrap();
        e.tick(0.2);
        assert_eq!(bytes(&e, 2)[1], want, "fader at {level}");
    }
}
