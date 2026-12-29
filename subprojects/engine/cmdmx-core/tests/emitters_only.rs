//! A lamp with only white, UV or amber LEDs gets a Dimmer (FIX-234): `fixture-library.md` LIB-08,
//! `patch.md` PAT-54, `programmer.md` PRG-39.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::effect::{EffectApply, Shape, Stack, Wave};
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::library::channel_list::{build, ChannelList, ChannelType};
use cmdmx_core::library::qlcplus::import;
use cmdmx_core::palette::{Cell, GlobalValue, Record, Timing, Window};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::playback::{
    AddCue, CueChange, FaderMode, ListAction, Playback, PlaybackRecord, Track,
};
use cmdmx_core::profile::{Mode, Profile};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, ShowPalette};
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

fn meta() -> Meta {
    Meta {
        name: "T".into(),
        created: "2026-12-28T09:00:00Z".into(),
        modified: "2026-12-28T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn go(e: &mut Engine, id: u32, t: f64) {
    e.cuelist(Some(id), ListAction::Go, t).unwrap();
    e.tick(t);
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

/// A tracking list on a warm/cool lamp as an old show holds it: cue 1 warm, cue 2 nothing on the
/// lamp (it holds the second lamp only), cue 3 cool.
fn list(new: &Profile, fade: f32) -> (Engine, u32, u32) {
    let (mut e, id) = rig(&old(new));
    let other = e
        .patch_add(&PatchAdd {
            profile: "K".into(),
            mode: Some("M".into()),
            count: 1,
            universe: 1,
            address: Some(11),
            number: Some(2),
        })
        .unwrap()[0];
    record(&mut e, id, &[("Warm White", 1.0)], false);
    record(&mut e, other, &[("Warm White", 0.5)], true);
    record(&mut e, id, &[("Cool White", 0.8)], true);
    let p = e.playbacks().next().unwrap().id;
    if fade > 0.0 {
        let cues: Vec<_> = e
            .playback(p)
            .unwrap()
            .cues
            .iter()
            .map(|c| c.number)
            .collect();
        let change = CueChange {
            fade_in: Some(fade),
            ..CueChange::default()
        };
        e.change_cues(p, &cues, &change).unwrap();
    }
    e.set_fader(p, 1.0, 0.0).unwrap();
    (e, id, p)
}

fn played(new: &Profile, update: bool) -> Vec<Vec<u8>> {
    let (mut e, _, p) = list(new, 0.0);
    if update {
        e.update_profile("K", new.clone()).unwrap();
    }
    e.tick(0.0);
    let mut out = vec![bytes(&e, 2)];
    for t in [1.0, 2.0] {
        go(&mut e, p, t);
        out.push(bytes(&e, 2));
    }
    out
}

#[test]
fn pat_54_a_tracking_list_plays_the_same_bytes() {
    let new = lamp(&[WARM, COOL], &[]);
    let want = vec![vec![255, 0], vec![255, 0], vec![255, 204]];
    assert_eq!(played(&new, false), want);
    assert_eq!(played(&new, true), want);
}

#[test]
fn pat_54_an_update_under_a_running_and_a_fading_cue() {
    let new = lamp(&[WARM, COOL], &[]);
    // At rest in cue 2, which holds nothing of the lamp.
    let (mut e, _, p) = list(&new, 0.0);
    e.tick(0.0);
    go(&mut e, p, 1.0);
    e.update_profile("K", new.clone()).unwrap();
    e.tick(1.025);
    assert_eq!(bytes(&e, 2), [255, 0]);
    // Halfway the fade into cue 1, and on to the end of it.
    let (mut e, _, _) = list(&new, 4.0);
    e.tick(0.0);
    e.tick(2.0);
    let half = bytes(&e, 2);
    assert_eq!(half, [128, 0]);
    e.update_profile("K", new.clone()).unwrap();
    e.tick(2.0);
    assert_eq!(bytes(&e, 2), half);
    e.tick(3.0);
    assert_eq!(bytes(&e, 2), [191, 0]);
    e.tick(5.0);
    assert_eq!(bytes(&e, 2), [255, 0]);
}

#[test]
fn pat_54_release_after_an_update_fades_the_dimmer_only() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, _, p) = list(&new, 0.0);
    e.tick(0.0);
    e.update_profile("K", new).unwrap();
    e.tick(0.025);
    e.set_fader(p, 0.0, 0.025).unwrap();
    e.tick(0.05);
    e.tick(10.0);
    assert_eq!(bytes(&e, 2), [0, 0]);
}

#[test]
fn pat_54_an_effect_on_an_emitter_keeps_its_light() {
    let new = lamp(&[WARM, COOL], &[]);
    let build = || {
        let (mut e, id) = rig(&old(&new));
        e.select_fixture(id).unwrap();
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: Some("Warm White".into()),
        })
        .unwrap();
        e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        e.clear();
        e.clear();
        let p = e.playbacks().next().unwrap();
        assert!(p.cues[0].values.is_empty());
        let p = p.id;
        e.set_fader(p, 1.0, 0.0).unwrap();
        e.tick(0.0);
        e.tick(0.2);
        e
    };
    let (mut e, mut before) = (build(), build());
    e.update_profile("K", new.clone()).unwrap();
    let mut lit = false;
    for t in [0.225, 0.4, 0.7, 0.9] {
        e.tick(t);
        before.tick(t);
        assert_eq!(bytes(&e, 2), bytes(&before, 2), "at {t}");
        lit |= bytes(&e, 1) != [0];
    }
    assert!(lit);
}

#[test]
fn pat_54_a_global_palette_and_a_reference_keep_the_white() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, id) = rig(&old(&new));
    e.select_fixture(id).unwrap();
    e.set_programmer_value(id, "Warm White", Value::Level(0.25))
        .unwrap();
    e.record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    e.clear();
    e.clear();
    // As a show with a global level holds it.
    let mut show = e.to_show(meta());
    for p in &mut show.palettes.palettes {
        let ShowPalette::Palette(p) = p else {
            continue;
        };
        p.shared.clear();
        p.fixtures.clear();
        let full = GlobalValue::Value(Value::Level(1.0));
        p.global.insert("Warm White".into(), full);
    }
    let (mut e, _) = Engine::from_show(&show);
    e.select_fixture(id).unwrap();
    e.apply_palette(1, Timing::default()).unwrap();
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 2), [255, 0]);
    e.update_profile("K", new).unwrap();
    assert!(e
        .drain_notices()
        .iter()
        .any(|n| n == "Added Dimmer to 1 cue and 1 palette"));
    e.tick(0.025);
    assert_eq!(bytes(&e, 2), [255, 0], "the programmer's reference");
    e.clear();
    e.clear();
    let p = e.playbacks().next().unwrap().id;
    e.set_fader(p, 1.0, 0.025).unwrap();
    e.tick(0.05);
    assert_eq!(bytes(&e, 2), [255, 0], "the cue's reference");
    e.set_fader(p, 0.0, 0.05).unwrap();
    e.tick(0.075);
    e.tick(10.0);
    e.select_fixture(id).unwrap();
    e.apply_palette(1, Timing::default()).unwrap();
    e.tick(10.025);
    assert_eq!(bytes(&e, 2), [255, 0], "the palette anew");
}

#[test]
fn pat_54_an_update_in_blind_keeps_the_stage() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, id) = rig(&old(&new));
    e.select_fixture(id).unwrap();
    e.set_programmer_value(id, "Warm White", Value::Level(1.0))
        .unwrap();
    e.tick(0.0);
    e.enter_blind();
    e.set_programmer_value(id, "Warm White", Value::Level(0.2))
        .unwrap();
    e.update_profile("K", new).unwrap();
    e.tick(0.025);
    assert_eq!(bytes(&e, 2), [255, 0]);
    e.leave_blind(0.0, false).unwrap();
    e.tick(0.05);
    assert_eq!(bytes(&e, 2), [51, 0]);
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

/// The type's other mode has a dimmer of its own: a shared palette must not bring it up.
#[test]
fn pat_54_a_shared_palette_leaves_another_modes_dimmer_alone() {
    let mut new = lamp(&[WARM], &[]);
    let mut other = lamp(&[WARM, ("Dimmer", "IntensityDimmer")], &[])
        .modes
        .remove(0);
    other.name = "D".into();
    new.modes.push(other);
    let (mut e, id) = rig(&old(&new));
    let second = e
        .patch_add(&PatchAdd {
            profile: "K".into(),
            mode: Some("D".into()),
            count: 1,
            universe: 1,
            address: Some(11),
            number: Some(2),
        })
        .unwrap()[0];
    for i in [id, second] {
        e.select_fixture(i).unwrap();
        e.set_programmer_value(i, "White", Value::Level(1.0))
            .unwrap();
    }
    e.record_palette(&Record::at(Cell::new(Window::Colours, 1)))
        .unwrap();
    e.clear();
    e.clear();
    e.update_profile("K", new).unwrap();
    e.apply_palette(1, Timing::default()).unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 1), [255]);
    assert_eq!(bytes(&e, 12)[10..], [255, 0], "its own dimmer stays down");
}

/// Warm 100 % in cue 1 and 50 % in cue 2, whatever cue 2 takes over from cue 1.
#[test]
fn pat_54_a_cue_that_tracks_nothing_keeps_the_other_white_off() {
    let new = lamp(&[WARM, COOL], &[]);
    for (what, tracking, one, two) in [
        ("tracking off", false, Track::Track, Track::Track),
        ("Block", true, Track::Track, Track::Block),
        ("Solo", true, Track::Track, Track::Solo),
        ("after a Cue Only", true, Track::CueOnly, Track::Track),
        ("tracked", true, Track::Track, Track::Track),
    ] {
        let (mut e, id) = rig(&old(&new));
        record(&mut e, id, &[("Warm White", 1.0)], false);
        record(&mut e, id, &[("Warm White", 0.5)], true);
        let p = e.playbacks().next().unwrap().id;
        // As a show with these options holds it.
        let mut show = e.to_show(meta());
        for pb in &mut show.playbacks.playbacks {
            pb.list.tracking = tracking;
            pb.cues[0].track = one;
            pb.cues[1].track = two;
        }
        let (mut e, _) = Engine::from_show(&show);
        e.set_fader(p, 1.0, 0.0).unwrap();
        e.tick(0.0);
        go(&mut e, p, 1.0);
        assert_eq!(bytes(&e, 2), [128, 0], "{what}, before");
        e.update_profile("K", new.clone()).unwrap();
        e.tick(1.025);
        assert_eq!(bytes(&e, 2), [128, 0], "{what}, after");
    }
}

/// Undo and redo with the look up: the fader dims as the profile of that moment does.
#[test]
fn pat_54_undo_and_redo_under_a_look_that_is_up() {
    let new = lamp(&[WARM, COOL], &[]);
    let build = |mode2: bool| {
        let (mut e, id) = rig(&old(&new));
        record(&mut e, id, &[("Warm White", 1.0)], false);
        let p = e.playbacks().next().unwrap().id;
        let mut show = e.to_show(meta());
        if mode2 {
            show.playbacks.playbacks[0].fader_mode = FaderMode::Mode2;
        }
        let (mut e, _) = Engine::from_show(&show);
        e.set_fader(p, 1.0, 0.0).unwrap();
        e.tick(0.0);
        (e, p)
    };
    let sweep = |e: &mut Engine, p: u32| {
        let mut out = Vec::new();
        for (k, level) in [1.0, 0.5, 0.0].into_iter().enumerate() {
            let t = 1.0 + k as f64;
            e.set_fader(p, level, t).unwrap();
            e.tick(t);
            e.tick(t + 0.9);
            out.push(bytes(e, 2));
        }
        out
    };
    for mode2 in [false, true] {
        let (mut plain, p) = build(mode2);
        let want = sweep(&mut plain, p);
        let (mut updated, _) = build(mode2);
        updated.update_profile("K", new.clone()).unwrap();
        updated.tick(0.025);
        let after = sweep(&mut updated, p);

        let (mut e, _) = build(mode2);
        let mut h = History::default();
        h.edit(&mut e, "Update profile Lamp", None, |e| {
            e.update_profile("K", new.clone())
        })
        .unwrap();
        e.tick(0.025);
        h.undo(&mut e).unwrap();
        e.tick(0.05);
        assert_eq!(bytes(&e, 2), [255, 0], "undone, mode2 {mode2}");
        assert_eq!(sweep(&mut e, p), want, "undone, mode2 {mode2}");

        let (mut e, _) = build(mode2);
        let mut h = History::default();
        h.edit(&mut e, "Update profile Lamp", None, |e| {
            e.update_profile("K", new.clone())
        })
        .unwrap();
        e.tick(0.025);
        h.undo(&mut e).unwrap();
        e.tick(0.05);
        h.redo(&mut e).unwrap();
        e.tick(0.075);
        assert_eq!(sweep(&mut e, p), after, "redone, mode2 {mode2}");
    }
}

#[test]
fn pat_54_cue_61_an_emitter_that_is_off_is_not_on_as_well() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, id) = rig(&old(&new));
    record(
        &mut e,
        id,
        &[("Warm White", 0.5), ("Cool White", 0.8)],
        false,
    );
    let p = e.playbacks().next().unwrap().id;
    let mut show = e.to_show(meta());
    let item = Item::fixture(id);
    let cue = &mut show.playbacks.playbacks[0].cues[0];
    let off = cue
        .values
        .get_mut(&item)
        .unwrap()
        .remove("Cool White")
        .unwrap();
    cue.dormant
        .entry(item)
        .or_default()
        .insert("Cool White".into(), off);
    let (mut e, _) = Engine::from_show(&show);
    e.set_fader(p, 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(bytes(&e, 2), [128, 0]);
    e.update_profile("K", new).unwrap();
    e.tick(0.025);
    assert_eq!(bytes(&e, 2), [128, 0]);
    let cue = &e.playback(p).unwrap().cues[0];
    assert!(cue.values[&item].contains_key("Cool White"));
    assert!(cue.dormant.is_empty(), "never both on and off");
}

/// The old show, edited as a file, and its first playback up in cue 1.
fn loaded(mut e: Engine, edit: impl FnOnce(&mut Playback)) -> (Engine, u32) {
    let mut show = {
        e.clear();
        e.to_show(meta())
    };
    let pb = &mut show.playbacks.playbacks[0];
    edit(pb);
    let p = pb.id;
    let (mut e, _) = Engine::from_show(&show);
    e.set_fader(p, 1.0, 0.0).unwrap();
    e.tick(0.0);
    (e, p)
}

/// Without tracking, cue 2 leaves the cool white where cue 1 put it: before the update, and with
/// the update at rest in cue 1 or in cue 2, also where cue 1 put it at 0.
#[test]
fn pat_54_an_emitter_an_earlier_cue_held_stays_where_it_was() {
    let new = lamp(&[WARM, COOL], &[]);
    for (cool, dmx) in [(0.8, 204), (0.0, 0), (1.0, 255)] {
        for in_cue_2 in [false, true] {
            let (mut e, id) = rig(&old(&new));
            record(
                &mut e,
                id,
                &[("Warm White", 1.0), ("Cool White", cool)],
                false,
            );
            record(&mut e, id, &[("Warm White", 0.5)], true);
            let (mut e, p) = loaded(e, |pb| pb.list.tracking = false);
            let mut h = History::default();
            if in_cue_2 {
                go(&mut e, p, 1.0);
                assert_eq!(bytes(&e, 2), [128, dmx], "as it was");
            }
            h.edit(&mut e, "Update profile Lamp", None, |e| {
                e.update_profile("K", new.clone())
            })
            .unwrap();
            if !in_cue_2 {
                go(&mut e, p, 1.0);
            }
            e.tick(1.025);
            assert_eq!(bytes(&e, 2), [128, dmx], "{cool}, in cue 2: {in_cue_2}");
            h.undo(&mut e).unwrap();
            e.tick(1.05);
            assert_eq!(bytes(&e, 2), [128, dmx], "undone");
            h.redo(&mut e).unwrap();
            e.tick(1.075);
            assert_eq!(bytes(&e, 2), [128, dmx], "redone");
        }
    }
}

/// FX-27: a Block cue lets an effect of cue 1 run on; the update leaves it running, as it was.
#[test]
fn pat_54_fx_27_an_effect_tracks_on_through_a_block_cue() {
    let new = lamp(&[WARM, COOL], &[]);
    let build = || {
        let (mut e, id) = rig(&old(&new));
        e.select_fixture(id).unwrap();
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: Some("Cool White".into()),
        })
        .unwrap();
        e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        record(&mut e, id, &[("Warm White", 0.5)], true);
        loaded(e, |pb| pb.cues[1].track = Track::Block)
    };
    for in_cue_2 in [false, true] {
        let ((mut e, p), (mut before, _)) = (build(), build());
        if !in_cue_2 {
            e.update_profile("K", new.clone()).unwrap();
        }
        go(&mut e, p, 1.0);
        go(&mut before, p, 1.0);
        if in_cue_2 {
            e.update_profile("K", new.clone()).unwrap();
        }
        let mut seen = std::collections::BTreeSet::new();
        for k in 1..40 {
            let t = 1.0 + f64::from(k) * 0.05;
            e.tick(t);
            before.tick(t);
            assert_eq!(bytes(&e, 2), bytes(&before, 2), "at {t}, {in_cue_2}");
            seen.insert(bytes(&e, 2)[1]);
        }
        assert!(seen.len() > 3, "it moves: {seen:?}");
    }
}

#[test]
fn pat_54_a_mode_2_fader_dims_a_cells_white_once() {
    let bar = lamp(
        &[("White 1", "IntensityWhite"), ("White 2", "IntensityWhite")],
        &[&[0], &[1]],
    );
    let (mut e, id) = rig(&old(&bar));
    e.set_item_value(Item::cell(id, 1), "White", Value::Level(1.0))
        .unwrap();
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    let (mut e, p) = loaded(e, |pb| pb.fader_mode = FaderMode::Mode2);
    e.update_profile("K", bar).unwrap();
    e.tick(0.025);
    e.set_fader(p, 0.5, 0.05).unwrap();
    e.tick(0.05);
    e.tick(1.0);
    assert_eq!(bytes(&e, 2), [128, 0]);
}

/// Cue 1 warm, cue 2 cool: a timed release of cue 1 is the same after a redo as after the update.
#[test]
fn pat_54_undo_10_a_redo_releases_as_the_update_does() {
    let new = lamp(&[WARM, COOL], &[]);
    let release = |redo: bool| {
        let (mut e, id) = rig(&old(&new));
        record(&mut e, id, &[("Warm White", 1.0)], false);
        record(&mut e, id, &[("Cool White", 1.0)], true);
        let (mut e, p) = loaded(e, |pb| pb.release_time = Some(2.0));
        let mut h = History::default();
        h.edit(&mut e, "Update profile Lamp", None, |e| {
            e.update_profile("K", new.clone())
        })
        .unwrap();
        e.tick(0.025);
        if redo {
            h.undo(&mut e).unwrap();
            e.tick(0.05);
            h.redo(&mut e).unwrap();
        }
        e.tick(0.075);
        e.release_playback(p, 0.1).unwrap();
        (1..25)
            .map(|k| {
                e.tick(0.1 + f64::from(k) * 0.1);
                bytes(&e, 2)
            })
            .collect::<Vec<_>>()
    };
    let after = release(false);
    assert!(
        after.iter().all(|b| b[1] == 0),
        "cool stays dark: {after:?}"
    );
    assert_eq!(release(true), after);
}

/// CUE-72: a raised cue of an unfolded list lets the lamp go after an undo as if never updated.
#[test]
fn pat_54_cue_72_undo_under_a_raised_cue() {
    let new = lamp(&[WARM, COOL], &[]);
    let play = |undone: bool| {
        let (mut e, id) = rig(&old(&new));
        record(&mut e, id, &[("Warm White", 1.0)], false);
        record(&mut e, id, &[("Cool White", 1.0)], true);
        let mut show = e.to_show(meta());
        let pb = &mut show.playbacks.playbacks[0];
        pb.release_mask = Some(vec![AttributeGroup::I, AttributeGroup::C]);
        let (p, number) = (pb.id, pb.cues[0].number);
        let (mut e, _) = Engine::from_show(&show);
        e.set_unfold(Some(p), 0.0).unwrap();
        e.set_cue_fader(p, number, 1.0, 0.0).unwrap();
        e.tick(0.0);
        assert_eq!(bytes(&e, 2), [255, 0]);
        if undone {
            let mut h = History::default();
            h.edit(&mut e, "Update profile Lamp", None, |e| {
                e.update_profile("K", new.clone())
            })
            .unwrap();
            e.tick(0.05);
            h.undo(&mut e).unwrap();
        }
        e.tick(0.075);
        assert_eq!(bytes(&e, 2), [255, 0]);
        e.set_cue_fader(p, number, 0.0, 0.1).unwrap();
        e.tick(0.1);
        e.tick(9.0);
        bytes(&e, 2)
    };
    assert_eq!(play(false), [0, 0], "never updated");
    assert_eq!(play(true), [0, 0], "updated and undone");
}

/// Per cell: without tracking and in a Block cue, a cell keeps what an earlier cue gave it.
#[test]
fn pat_54_a_cell_an_earlier_cue_held_stays_where_it_was() {
    let bar = lamp(
        &[
            ("White 1", "IntensityWhite"),
            ("White 2", "IntensityWhite"),
            ("White 3", "IntensityWhite"),
        ],
        &[&[0], &[1], &[2]],
    );
    let set = |e: &mut Engine, id: u32, cells: &[(u16, f32)], add: bool| {
        for &(c, v) in cells {
            e.set_item_value(Item::cell(id, c), "White", Value::Level(v))
                .unwrap();
        }
        e.record_playback(&PlaybackRecord {
            add: add.then_some(AddCue::Append),
            ..PlaybackRecord::at(1, 1)
        })
        .unwrap();
        e.clear();
        e.clear();
    };
    for block in [false, true] {
        for in_cue_2 in [false, true] {
            let (mut e, id) = rig(&old(&bar));
            set(&mut e, id, &[(1, 1.0), (2, 0.8)], false);
            set(&mut e, id, &[(1, 0.5)], true);
            let (mut e, p) = loaded(e, |pb| {
                pb.list.tracking = block;
                pb.cues[1].track = if block { Track::Block } else { Track::Track };
            });
            assert_eq!(bytes(&e, 3), [255, 204, 0]);
            if in_cue_2 {
                go(&mut e, p, 1.0);
                assert_eq!(bytes(&e, 3), [128, 204, 0], "as it was, block {block}");
            }
            e.update_profile("K", bar.clone()).unwrap();
            if !in_cue_2 {
                e.tick(0.5);
                assert_eq!(bytes(&e, 3), [255, 204, 0], "cue 1, block {block}");
                go(&mut e, p, 1.0);
            }
            e.tick(1.025);
            assert_eq!(
                bytes(&e, 3),
                [128, 204, 0],
                "block {block}, in cue 2: {in_cue_2}"
            );
        }
    }
}

/// A white held at 0 through a palette, as it is and after the palette was edited to 0.
#[test]
fn pat_54_a_white_held_at_0_through_a_palette_stays_dark() {
    let new = lamp(&[WARM, COOL], &[]);
    for edited in [false, true] {
        let (mut e, id) = rig(&old(&new));
        let first = if edited { 0.8 } else { 0.0 };
        e.select_fixture(id).unwrap();
        for (name, v) in [("Warm White", 1.0), ("Cool White", first)] {
            e.set_programmer_value(id, name, Value::Level(v)).unwrap();
        }
        e.record_palette(&Record::at(Cell::new(Window::Colours, 1)))
            .unwrap();
        let number = e.palettes().next().unwrap().number;
        e.clear();
        e.clear();
        e.select_fixture(id).unwrap();
        e.apply_palette(number, Timing::default()).unwrap();
        e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        record(&mut e, id, &[("Warm White", 0.5)], true);
        let mut show = e.to_show(meta());
        show.playbacks.playbacks[0].list.tracking = false;
        for p in &mut show.palettes.palettes {
            let ShowPalette::Palette(p) = p else { continue };
            for a in (p.fixtures.values_mut()).chain(p.shared.values_mut()) {
                if let Some(v) = a.get_mut("Cool White") {
                    *v = Value::Level(0.0);
                }
            }
            for v in p.global.values_mut() {
                if matches!(v, GlobalValue::Value(Value::Level(l)) if *l == first && *l < 1.0) {
                    *v = GlobalValue::Value(Value::Level(0.0));
                }
            }
        }
        let p = show.playbacks.playbacks[0].id;
        assert!(matches!(
            show.playbacks.playbacks[0].cues[0].values[&Item::fixture(id)]["Cool White"],
            cmdmx_core::value::Stored::Reference(_)
        ));
        let (mut e, _) = Engine::from_show(&show);
        e.set_fader(p, 1.0, 0.0).unwrap();
        e.tick(0.0);
        assert_eq!(bytes(&e, 2), [255, 0], "edited {edited}");
        go(&mut e, p, 1.0);
        assert_eq!(bytes(&e, 2), [128, 0]);
        e.update_profile("K", new.clone()).unwrap();
        e.tick(1.025);
        assert_eq!(bytes(&e, 2), [128, 0], "edited {edited}");
    }
}

/// FX-27: several lamps under one effect keep their spread through the Block cue, also when the
/// show is saved and opened again.
#[test]
fn pat_54_fx_27_a_block_cue_keeps_the_spread_after_a_reopen() {
    let new = lamp(&[WARM, COOL], &[]);
    for stack in [Stack::Replace, Stack::Add] {
        let mut e = Engine::new(Settings::default());
        e.add_profile("K", old(&new)).unwrap();
        let ids = e
            .patch_add(&PatchAdd {
                profile: "K".into(),
                mode: Some("M".into()),
                count: 4,
                universe: 1,
                address: Some(1),
                number: Some(1),
            })
            .unwrap();
        for &id in &ids {
            e.select_fixture(id).unwrap();
        }
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: Some("Cool White".into()),
        })
        .unwrap();
        e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        e.clear();
        e.clear();
        for &id in &ids {
            e.set_programmer_value(id, "Warm White", Value::Level(0.5))
                .unwrap();
        }
        e.record_playback(&PlaybackRecord {
            add: Some(AddCue::Append),
            ..PlaybackRecord::at(1, 1)
        })
        .unwrap();
        let (mut before, p) = loaded(e, |pb| {
            pb.cues[1].track = Track::Block;
            assert_eq!(pb.cues[0].effects[0].members.len(), 4);
            pb.cues[0].effects[0].params.spread = 360.0;
            pb.cues[0].effects[0].stack = stack;
        });
        let show = before.to_show(meta());
        let (mut live, _) = Engine::from_show(&show);
        live.update_profile("K", new.clone()).unwrap();
        assert_eq!(live.playback(p).unwrap().cues[1].effects.len(), 1);
        let json = serde_json::to_string(&live.to_show(meta())).unwrap();
        let (mut opened, _) = Engine::from_show(&serde_json::from_str(&json).unwrap());
        for e in [&mut live, &mut opened] {
            e.set_fader(p, 1.0, 0.0).unwrap();
            e.tick(0.0);
        }
        for e in [&mut before, &mut live, &mut opened] {
            go(e, p, 1.0);
        }
        let mut spread = false;
        for k in 1..40 {
            let t = 1.0 + f64::from(k) * 0.05;
            for e in [&mut before, &mut live, &mut opened] {
                e.tick(t);
            }
            let want = bytes(&before, 8);
            assert_eq!(bytes(&live, 8), want, "{stack:?} at {t}");
            assert_eq!(bytes(&opened, 8), want, "{stack:?} reopened, at {t}");
            spread |= want[1] != want[3];
        }
        assert!(spread, "the lamps differ");
    }
}

/// PAT-54, against the engine itself: random lists on a lamp of two white cells and a UV. Every
/// cue that lights the lamp looks as in the show that was never updated, whether the update came
/// before the list or while any cue of it was up.
#[test]
fn pat_54_every_cue_looks_the_same_after_the_update() {
    let new = lamp(
        &[
            ("White 1", "IntensityWhite"),
            ("White 2", "IntensityWhite"),
            UV,
        ],
        &[&[0], &[1]],
    );
    let (_, id) = rig(&old(&new));
    let mut seed = 54_u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    let mut template = {
        let (mut e, id) = rig(&old(&new));
        record(&mut e, id, &[("UV", 0.5)], false);
        for _ in 0..3 {
            record(&mut e, id, &[("UV", 0.5)], true);
        }
        e.to_show(meta())
    };
    for show in 0..400 {
        let pb = &mut template.playbacks.playbacks[0];
        pb.list.tracking = next(3) > 0;
        let p = pb.id;
        for cue in &mut pb.cues {
            cue.track = [
                Track::Track,
                Track::Track,
                Track::Block,
                Track::CueOnly,
                Track::Solo,
            ][next(5) as usize];
            cue.values.clear();
            for (item, name) in [
                (Item::fixture(id), "White"),
                (Item::cell(id, 1), "White"),
                (Item::cell(id, 2), "White"),
                (Item::fixture(id), "UV"),
            ] {
                let level = [None, None, Some(0.0), Some(0.4), Some(0.8)][next(5) as usize];
                if let Some(v) = level {
                    (cue.values.entry(item).or_default())
                        .insert(name.into(), Value::Level(v).into());
                }
            }
        }
        // Whether the Dimmer the update adds is in the state of the cue.
        let lit: Vec<bool> = (0..pb.cues.len())
            .map(|k| {
                let own = |i: usize| !pb.cues[i].values.is_empty();
                let alone =
                    !pb.list.tracking || matches!(pb.cues[k].track, Track::Block | Track::Solo);
                let first = (0..k).rev().find(|&i| pb.cues[i].track == Track::Block);
                own(k)
                    || !alone
                        && (first.unwrap_or(0)..k).any(|i| {
                            own(i) && !matches!(pb.cues[i].track, Track::CueOnly | Track::Solo)
                        })
            })
            .collect();
        let cues: Vec<_> = (pb.cues.iter())
            .map(|c| (c.track, c.values.clone()))
            .collect();
        let tracking = pb.list.tracking;
        // `at`: the cue that is up during the update; `None` before the list starts.
        let play = |at: Option<Option<usize>>| {
            let (mut e, _) = Engine::from_show(&template);
            if at == Some(None) {
                e.update_profile("K", new.clone()).unwrap();
            }
            e.set_fader(p, 1.0, 0.0).unwrap();
            e.tick(0.0);
            (0..4)
                .map(|k| {
                    let t = k as f64;
                    if k > 0 {
                        go(&mut e, p, t);
                    }
                    e.tick(t + 0.3);
                    if at == Some(Some(k)) {
                        e.update_profile("K", new.clone()).unwrap();
                        e.tick(t + 0.4);
                    }
                    bytes(&e, 3)
                })
                .collect::<Vec<_>>()
        };
        let before = play(None);
        for at in [None, Some(0), Some(1), Some(2), Some(3)] {
            let after = play(Some(at));
            for k in at.unwrap_or(0)..4 {
                let want = if lit[k] {
                    before[k].clone()
                } else {
                    vec![0; 3]
                };
                assert_eq!(
                    after[k],
                    want,
                    "show {show}, cue {}, updated in {at:?}, tracking {tracking}: {cues:#?}",
                    k + 1
                );
            }
        }
    }
}

/// As above with effects: random lists over two lamps, where a sine on the white or the UV of both
/// starts in a cue, tracks on, runs through a Block cue (FX-27) or is replaced.
#[test]
fn pat_54_fx_27_every_cue_with_an_effect_looks_the_same_after_the_update() {
    let new = lamp(
        &[
            ("White 1", "IntensityWhite"),
            ("White 2", "IntensityWhite"),
            UV,
        ],
        &[&[0], &[1]],
    );
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", old(&new)).unwrap();
    let ids = e
        .patch_add(&PatchAdd {
            profile: "K".into(),
            mode: Some("M".into()),
            count: 2,
            universe: 1,
            address: Some(1),
            number: Some(1),
        })
        .unwrap();
    // Four cues, each with a sine of its own on the white and on the UV.
    for k in 0..4 {
        for &id in &ids {
            e.select_fixture(id).unwrap();
        }
        for name in ["White", "UV"] {
            e.effect_apply(&EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: Some(name.into()),
            })
            .unwrap();
        }
        e.record_playback(&PlaybackRecord {
            add: (k > 0).then_some(AddCue::Append),
            ..PlaybackRecord::at(1, 1)
        })
        .unwrap();
        e.clear();
        e.clear();
    }
    let mut show = e.to_show(meta());
    let sines: Vec<Vec<_>> = (show.playbacks.playbacks[0].cues.iter())
        .map(|c| c.effects.clone())
        .collect();
    assert!(sines
        .iter()
        .all(|s| s.len() == 2 && s[0].members.len() == 2));
    let mut seed = 27_u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % n
    };
    let mut through_block = 0;
    for nr in 0..250 {
        let pb = &mut show.playbacks.playbacks[0];
        pb.list.tracking = next(4) > 0;
        let (p, tracking) = (pb.id, pb.list.tracking);
        for (cue, sines) in pb.cues.iter_mut().zip(&sines) {
            cue.track = [
                Track::Track,
                Track::Track,
                Track::Block,
                Track::Block,
                Track::CueOnly,
                Track::Solo,
            ][next(6) as usize];
            cue.values.clear();
            for &id in &ids {
                for (item, name) in [
                    (Item::fixture(id), "White"),
                    (Item::cell(id, 1), "White"),
                    (Item::fixture(id), "UV"),
                ] {
                    let level = [None, None, None, Some(0.0), Some(0.6)][next(5) as usize];
                    if let Some(v) = level {
                        (cue.values.entry(item).or_default())
                            .insert(name.into(), Value::Level(v).into());
                    }
                }
            }
            cue.effects.clear();
            for sine in sines {
                if next(3) == 0 {
                    let mut sine = sine.clone();
                    sine.stack = [Stack::Replace, Stack::Add][next(2) as usize];
                    sine.params.spread = 180.0;
                    cue.effects.push(sine);
                }
            }
        }
        // Per lamp and cue: is there light after the update? A value or an effect of the lamp in
        // the state of the cue, or an effect that runs on through a Block cue.
        let mut lit = vec![vec![false; 4]; ids.len()];
        for (lamp, &id) in ids.iter().enumerate() {
            let (mut dimmer, mut running) = (false, [false; 2]);
            for (k, cue) in pb.cues.iter().enumerate() {
                let alone = !tracking || cue.track == Track::Solo;
                let starts = ["White", "UV"].map(|n| {
                    cue.effects
                        .iter()
                        .any(|e| e.attributes.iter().any(|a| a == n))
                });
                let mut runs = if alone { [false; 2] } else { running };
                if cue.track == Track::Block {
                    let held = cue.values.get(&Item::fixture(id));
                    for (r, n) in runs.iter_mut().zip(["White", "UV"]) {
                        *r &= !held.is_some_and(|a| a.contains_key(n));
                    }
                }
                let through = cue.track == Track::Block && runs != [false; 2];
                for (r, s) in runs.iter_mut().zip(starts) {
                    *r |= s;
                }
                let own = starts != [false; 2] || cue.values.keys().any(|i| i.fixture == id);
                let before = !alone && cue.track != Track::Block && dimmer;
                lit[lamp][k] = own || before || through;
                through_block += usize::from(through && !own);
                if !matches!(cue.track, Track::CueOnly | Track::Solo) {
                    (dimmer, running) = (lit[lamp][k], runs);
                }
            }
        }
        let text = format!(
            "{:?}",
            (pb.cues.iter())
                .map(|c| {
                    let sines: Vec<_> = (c.effects.iter())
                        .map(|e| (&e.attributes, e.stack))
                        .collect();
                    (c.track, &c.values, sines)
                })
                .collect::<Vec<_>>()
        );
        // The frames of each cue: four moments in the wave.
        let play = |at: Option<Option<usize>>| {
            let (mut e, _) = Engine::from_show(&show);
            if at == Some(None) {
                e.update_profile("K", new.clone()).unwrap();
            }
            e.set_fader(p, 1.0, 0.0).unwrap();
            e.tick(0.0);
            (0..4)
                .map(|k| {
                    let t = k as f64;
                    if k > 0 {
                        go(&mut e, p, t);
                    }
                    e.tick(t + 0.3);
                    if at == Some(Some(k)) {
                        e.update_profile("K", new.clone()).unwrap();
                    }
                    [0.4, 0.55, 0.7, 0.85].map(|d| {
                        e.tick(t + d);
                        bytes(&e, 6)
                    })
                })
                .collect::<Vec<_>>()
        };
        let before = play(None);
        for at in [None, Some(0), Some(1), Some(2), Some(3)] {
            let after = play(Some(at));
            for k in at.unwrap_or(0)..4 {
                for (moment, (after, before)) in after[k].iter().zip(&before[k]).enumerate() {
                    let want: Vec<u8> = (before.iter().enumerate())
                        .map(|(i, b)| if lit[i / 3][k] { *b } else { 0 })
                        .collect();
                    assert_eq!(
                        *after,
                        want,
                        "show {nr}, cue {}, moment {moment}, updated in {at:?}, tracking {tracking}: {text}",
                        k + 1
                    );
                }
            }
        }
    }
    assert!(through_block > 10, "{through_block}");
}

/// LIB-25: a look under its trigger point and a cue in its delay hold nothing yet, and one in its
/// fade holds a part: Undo of the update brings no white up, on a lamp or on a cell.
#[test]
fn pat_54_lib_25_undo_before_a_playback_has_taken_its_values() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Do {
        Nothing,
        /// Update before the start, Undo at the moment.
        Undo,
        /// Update and Undo at the moment.
        Both,
        Update,
        /// Update before the start, Undo and Redo at the moment.
        Redo,
    }
    type Edit = fn(&mut Playback);
    let cases: [(&str, Edit, f32, f64); 11] = [
        ("under the trigger point", |_| {}, 0.01, 0.1),
        ("a look in its delay", |p| p.cues[0].delay = 4.0, 1.0, 1.0),
        (
            "a look at the start of its fade",
            |p| p.cues[0].fade_in = 4.0,
            1.0,
            0.0,
        ),
        ("a look in its fade", |p| p.cues[0].fade_in = 4.0, 1.0, 1.0),
        ("a look that is up", |_| {}, 1.0, 1.0),
        (
            "Mode 2, just open",
            |p| p.fader_mode = FaderMode::Mode2,
            0.01,
            0.1,
        ),
        (
            "Mode 2, half",
            |p| p.fader_mode = FaderMode::Mode2,
            0.5,
            0.1,
        ),
        ("a cue in its delay", |p| p.cues[0].delay = 4.0, 1.0, 1.0),
        (
            "a cue at the start of its fade",
            |p| p.cues[0].fade_in = 4.0,
            1.0,
            0.0,
        ),
        ("a cue in its fade", |p| p.cues[0].fade_in = 4.0, 1.0, 1.0),
        ("a cue that is up", |_| {}, 1.0, 1.0),
    ];
    let two = lamp(&[WARM, COOL], &[]);
    let cells = lamp(
        &[("White 1", "IntensityWhite"), ("White 2", "IntensityWhite")],
        &[&[0], &[1]],
    );
    let mut wrong = Vec::new();
    for (name, edit, level, at) in cases {
        for (new, cell) in [(&two, None), (&cells, Some(1))] {
            let play = |what: Do| {
                let (mut e, id) = rig(&old(new));
                let attribute = ["Warm White", "White"][usize::from(cell.is_some())];
                for (k, v) in [0.6, 0.2].into_iter().enumerate() {
                    if k > 0 && !name.contains("cue") {
                        continue;
                    }
                    let item = cell.map_or(Item::fixture(id), |c| Item::cell(id, c));
                    e.select_fixture(id).unwrap();
                    e.set_item_value(item, attribute, Value::Level(v)).unwrap();
                    e.record_playback(&PlaybackRecord {
                        add: (k > 0).then_some(AddCue::Append),
                        ..PlaybackRecord::at(1, 1)
                    })
                    .unwrap();
                    e.clear();
                    e.clear();
                }
                let mut show = e.to_show(meta());
                let p = show.playbacks.playbacks[0].id;
                edit(&mut show.playbacks.playbacks[0]);
                let (mut e, _) = Engine::from_show(&show);
                let mut h = History::default();
                let update = |e: &mut Engine, h: &mut History| {
                    h.edit(e, "Update profile Lamp", None, |e| {
                        e.update_profile("K", new.clone())
                    })
                    .unwrap();
                };
                e.tick(0.0);
                if matches!(what, Do::Undo | Do::Redo) {
                    update(&mut e, &mut h);
                }
                e.tick(0.5);
                e.set_fader(p, level, 1.0).unwrap();
                e.tick(1.0);
                e.tick(1.0 + at);
                if matches!(what, Do::Both | Do::Update) {
                    update(&mut e, &mut h);
                }
                if matches!(what, Do::Undo | Do::Both | Do::Redo) {
                    h.undo(&mut e).unwrap();
                }
                if what == Do::Redo {
                    h.redo(&mut e).unwrap();
                }
                let mut out = Vec::new();
                for t in [0.025, 0.5, 2.0, 3.5, 6.0] {
                    e.tick(1.0 + at + t);
                    out.push(bytes(&e, 2));
                }
                for (k, level) in [1.0, 0.0].into_iter().enumerate() {
                    // With the update the Dimmer takes the light away at fader 0.
                    if level == 0.0 && matches!(what, Do::Update | Do::Redo) {
                        continue;
                    }
                    let t = 10.0 + 10.0 * k as f64;
                    e.set_fader(p, level, t).unwrap();
                    e.tick(t);
                    e.tick(t + 9.0);
                    out.push(bytes(&e, 2));
                }
                out
            };
            let want = play(Do::Nothing);
            for what in [Do::Undo, Do::Both, Do::Update, Do::Redo] {
                let got = play(what);
                // With the Dimmer a fade in gets there by another curve: where it ends is the same.
                let from = if matches!(what, Do::Undo | Do::Both) || name.contains("is up") {
                    0
                } else if level < 1.0 {
                    5
                } else {
                    4
                };
                if got[from..] != want[from..got.len()] {
                    wrong.push(format!(
                        "{name}, cell {cell:?}, {what:?}:\n  want {want:?}\n  got  {got:?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// LIB-25: a white that cue 1 put at full is the list's own while cue 2 waits to take it down.
#[test]
fn pat_54_lib_25_undo_in_a_delay_keeps_a_white_the_list_holds() {
    let new = lamp(&[WARM, COOL], &[]);
    let (mut e, id) = rig(&old(&new));
    for (cool, add) in [(1.0, false), (0.2, true)] {
        record(
            &mut e,
            id,
            &[("Warm White", 0.6), ("Cool White", cool)],
            add,
        );
    }
    let (mut e, p) = loaded(e, |p| p.cues[1].delay = 4.0);
    let mut h = History::default();
    h.edit(&mut e, "Update profile Lamp", None, |e| {
        e.update_profile("K", new.clone())
    })
    .unwrap();
    e.tick(0.5);
    go(&mut e, p, 1.0);
    e.tick(2.0);
    assert_eq!(bytes(&e, 2), [153, 255]);
    h.undo(&mut e).unwrap();
    e.tick(2.025);
    assert_eq!(bytes(&e, 2), [153, 255], "undone in the delay");
    e.tick(6.0);
    assert_eq!(bytes(&e, 2), [153, 51], "the delay is over");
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
