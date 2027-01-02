//! The masters reach a lamp that has no dimmer: `specs/modules/engine-merge.md` ENG-34, and a lamp
//! kept out of them: `patch.md` PAT-55.
//!
//! API under test: `Engine::patch_ignore_masters(&[FixtureId], bool)`, `Fixture::ignore_masters`.
//!
//! `no_dimmer_golden.txt` holds an FNV-1a hash of every frame of each random show below with its
//! masters at full, taken from the engine before ENG-34 (4640de20). `CMDMX_GOLDEN=write` rewrites it;
//! only for a change that is meant to alter old output, with the owner's word.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{EffectApply, Shape, Wave};
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::playback::{
    AddCue, CueChange, FaderMode, GroupMaster, GroupMode, ListAction, Master, PlaybackChange,
    PlaybackRecord,
};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::value::Value;

/// An emitter, a strobe or a dimmer on a channel.
fn channel(name: &str, n: u16) -> String {
    let (group, kind, emitter) = match name {
        "Dimmer" => ("I", "Htp", false),
        "Strobe" => ("I", "Ltp", false),
        _ => ("C", "Ltp", true),
    };
    format!(
        r#"{{ "name": "{name}", "group": "{group}", "kind": "{kind}", "channel": {n}, "emitter": {emitter} }}"#
    )
}

/// One lamp type, its mode "M".
fn lamp(rest: &str) -> Profile {
    Profile::from_json(&format!(
        r#"{{ "manufacturer": "T", "model": "Lamp", "source": "user",
             "modes": [ {{ "name": "M", {rest} }} ] }}"#
    ))
    .unwrap()
}

const RGB: &str = r#""colour": { "system": "RGB", "components": [
    { "channel": 1 }, { "channel": 2 }, { "channel": 3 } ] }"#;

/// Name, type and footprint. The first three have no dimmer; the third mixes its white itself.
fn types() -> [(&'static str, Profile, u16); 5] {
    let whites = [
        channel("White", 1),
        channel("Amber", 2),
        channel("Strobe", 3),
    ]
    .join(", ");
    let cell = |n| {
        format!(
            r#"{{ "name": "{n}", "attributes": [ {} ] }}"#,
            channel("White", n)
        )
    };
    [
        (
            "white",
            lamp(&format!(r#""footprint": 3, "attributes": [ {whites} ]"#)),
            3,
        ),
        (
            "bar",
            lamp(&format!(
                r#""footprint": 2, "attributes": [], "cells": [ {}, {} ]"#,
                cell(1),
                cell(2)
            )),
            2,
        ),
        (
            "plain",
            lamp(&format!(
                r#""footprint": 4, "automix": true, {RGB}, "attributes": [ {{ "name": "White",
                    "group": "C", "kind": "Ltp", "channel": 4, "emitter": true, "output": 0.5,
                    "cie": [0.3127, 0.329] }} ]"#
            )),
            4,
        ),
        (
            "virtual",
            lamp(&format!(
                r#""footprint": 3, "virtual_dimmer": true, {RGB}, "attributes": []"#
            )),
            3,
        ),
        (
            "dimmer",
            lamp(&format!(
                r#""footprint": 1, "attributes": [ {} ]"#,
                channel("Dimmer", 1)
            )),
            1,
        ),
    ]
}

/// A patched lamp: its id, type, and which of its channels are light.
#[derive(Debug, Clone)]
struct Lamp {
    id: u32,
    kind: &'static str,
    light: Vec<u16>,
}

/// Two of each type on universe 1; the first of each is in group 1.
fn rig() -> (Engine, Vec<Lamp>) {
    let mut e = Engine::new(Settings::default());
    let (mut lamps, mut at) = (Vec::new(), 1);
    for (kind, profile, footprint) in types() {
        e.add_profile(kind, profile).unwrap();
        for _ in 0..2 {
            let id = e
                .patch_add(&PatchAdd {
                    profile: kind.into(),
                    mode: Some("M".into()),
                    count: 1,
                    universe: 1,
                    address: Some(at),
                    number: None,
                })
                .unwrap()[0];
            let light = (at..at + footprint)
                .filter(|c| !(kind == "white" && *c == at + 2))
                .collect();
            lamps.push(Lamp { id, kind, light });
            at += footprint;
        }
    }
    for l in lamps.iter().step_by(2) {
        e.select_fixture(l.id).unwrap();
    }
    e.record_group(1).unwrap();
    e.clear_selection();
    (e, lamps)
}

fn frame(e: &Engine) -> Vec<u8> {
    (1..=26)
        .map(|c| e.frame(1).unwrap().channel(c).unwrap())
        .collect()
}

/// The bytes of a lamp's light.
fn light(frame: &[u8], l: &Lamp) -> Vec<u8> {
    l.light.iter().map(|&c| frame[usize::from(c) - 1]).collect()
}

struct Rng(u32);

impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % n
    }
    fn level(&mut self) -> f32 {
        [0.0, 0.2, 0.5, 0.8, 1.0][self.next(5) as usize]
    }
}

/// A random value for a random lamp into the programmer.
fn touch(e: &mut Engine, lamps: &[Lamp], r: &mut Rng) {
    let l = &lamps[r.next(lamps.len() as u32) as usize];
    let level = Value::Level(r.level());
    let colour = Value::Colour(TargetColour {
        r: r.level(),
        g: r.level(),
        b: r.level(),
    });
    let whole = Item::fixture(l.id);
    let (item, name, value) = match (l.kind, r.next(3)) {
        ("white", 0) => (whole, "Amber", level),
        ("white", 1) => (whole, "Strobe", level),
        ("bar", n @ 1..) => (Item::cell(l.id, n as u16), "White", level),
        ("plain", 0..=1) => (whole, "Colour", colour),
        ("virtual", 0) => (whole, "Colour", colour),
        ("virtual" | "dimmer", _) => (whole, "Dimmer", level),
        _ => (whole, "White", level),
    };
    e.clear_selection();
    e.select_fixture(l.id).unwrap();
    e.set_item_value(item, name, value).unwrap();
}

fn empty(e: &mut Engine) {
    e.clear();
    e.clear();
}

/// A random show: looks in each fader mode, a list with fades and an effect, and three group
/// masters of group 1 (Scale, Limit, Htp) on 1.6 to 1.8, at full.
fn show(seed: u32) -> (Engine, Vec<Lamp>, Vec<u32>, [u32; 3]) {
    let mut r = Rng(seed);
    let (mut e, lamps) = rig();
    for slot in 1..=4 {
        let cues = if slot == 4 { 3 } else { 1 };
        for cue in 0..cues {
            for _ in 0..6 {
                touch(&mut e, &lamps, &mut r);
            }
            if r.next(3) == 0 {
                let l = &lamps[r.next(6) as usize];
                empty(&mut e);
                e.select_fixture(l.id).unwrap();
                e.effect_apply(&EffectApply::Shape {
                    shape: Shape::Wave(Wave::Sine),
                    attribute: Some("White".into()),
                })
                .unwrap();
            }
            e.record_playback(&PlaybackRecord {
                add: (cue > 0).then_some(AddCue::Append),
                ..PlaybackRecord::at(1, slot)
            })
            .unwrap();
            empty(&mut e);
        }
    }
    let looks: Vec<u32> = e.playbacks().map(|p| p.id).collect();
    for (k, &id) in looks.iter().enumerate() {
        let cues: Vec<_> = (e.playback(id).unwrap().cues.iter())
            .map(|c| c.number)
            .collect();
        let change = CueChange {
            fade_in: Some([0.0, 0.5, 2.0][r.next(3) as usize]),
            ..CueChange::default()
        };
        e.change_cues(id, &cues, &change).unwrap();
        if k < 3 {
            let mode = [FaderMode::Mode0, FaderMode::Mode1, FaderMode::Mode2][k];
            let change = PlaybackChange {
                fader_mode: Some(mode),
                ..PlaybackChange::default()
            };
            e.change_playback(id, &change).unwrap();
        }
    }
    let masters = [
        (6, GroupMode::Scale),
        (7, GroupMode::Limit),
        (8, GroupMode::Htp),
    ]
    .map(|(slot, mode)| {
        let id = e.record_group_master(1, slot, 1).unwrap();
        let change = PlaybackChange {
            master: Some(Master::Group(GroupMaster {
                mode,
                ..GroupMaster::new(1)
            })),
            ..PlaybackChange::default()
        };
        e.change_playback(id, &change).unwrap();
        // An Htp master at full would hold the group up: it stays at 0 but where a test moves it.
        let level = if mode == GroupMode::Htp { 0.0 } else { 1.0 };
        e.set_fader(id, level, 0.0).unwrap();
        id
    });
    (e, lamps, looks, masters)
}

/// Six seconds of random playing, the same for every engine with this seed; `each` runs before
/// every tick. The frames after every tick.
fn play(
    seed: u32,
    e: &mut Engine,
    lamps: &[Lamp],
    looks: &[u32],
    mut each: impl FnMut(&mut Engine, usize, f64),
) -> Vec<Vec<u8>> {
    let mut r = Rng(seed ^ 0x5eed);
    let mut out = Vec::new();
    for step in 0..120 {
        let t = step as f64 * 0.05;
        if step % 4 == 0 {
            match r.next(8) {
                0..=2 => {
                    let id = looks[r.next(4) as usize];
                    let level = r.level();
                    e.set_fader(id, level, t).unwrap();
                }
                3 => drop(e.cuelist(Some(looks[3]), ListAction::Go, t)),
                4 | 5 => touch(e, lamps, &mut r),
                6 => empty(e),
                _ => {
                    let l = &lamps[r.next(lamps.len() as u32) as usize];
                    e.clear_selection();
                    e.select_fixture(l.id).unwrap();
                    if r.next(2) == 0 {
                        e.locate(&[AttributeGroup::I, AttributeGroup::C]).unwrap();
                    } else {
                        let on = r.next(2) == 0;
                        drop(e.set_highlight(on));
                    }
                }
            }
        }
        each(e, step, t);
        e.tick(t);
        out.push(frame(e));
    }
    out
}

const SHOWS: u32 = 300;

/// At full the masters change nothing: every byte is what the engine before ENG-34 gave.
#[test]
fn eng_34_with_the_masters_at_full_the_light_is_as_before() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/no_dimmer_golden.txt");
    let mut now = String::new();
    let mut lit: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 0..SHOWS {
        let (mut e, lamps, looks, _) = show(seed);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for f in play(seed, &mut e, &lamps, &looks, |_, _, _| {}) {
            for l in &lamps {
                *lit.entry(l.kind).or_default() += usize::from(light(&f, l).iter().any(|b| *b > 0));
            }
            for b in f {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        now += &format!("{seed} {hash:016x}\n");
    }
    for (kind, n) in lit {
        assert!(n > 2000, "the shows light a {kind} in {n} frames only");
    }
    if std::env::var("CMDMX_GOLDEN").as_deref() == Ok("write") {
        std::fs::write(path, &now).unwrap();
    }
    let golden = std::fs::read_to_string(path).unwrap();
    let other: Vec<_> = (now.lines().zip(golden.lines()))
        .filter(|(a, b)| a != b)
        .collect();
    assert!(other.is_empty(), "{} shows differ: {other:?}", other.len());
}

/// The same show with the masters moving: half, dark, a group master down, and back, half a second
/// each. Some lamps are kept out of the masters.
#[test]
fn eng_34_pat_55_the_masters_darken_every_lamp_but_one_kept_out() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum At {
        Full,
        Half,
        Zero,
        Dbo,
        GroupHalf,
        GroupZero,
        GroupLimit,
        GroupHtp,
    }
    use At::{Dbo, Full, GroupHalf, GroupHtp, GroupLimit, GroupZero, Half, Zero};
    const WAY: [At; 8] = [
        Full, Dbo, Half, GroupZero, GroupHtp, GroupHalf, Zero, GroupLimit,
    ];
    for seed in 0..SHOWS {
        let (mut a, lamps, looks, _) = show(seed);
        let full = play(seed, &mut a, &lamps, &looks, |_, _, _| {});
        let (mut b, _, _, [scale, limit, htp]) = show(seed);
        let out: Vec<u32> = (lamps.iter().enumerate())
            .filter(|(k, _)| (seed >> (k % 5)) & 1 == (*k as u32) % 2)
            .map(|(_, l)| l.id)
            .collect();
        if !out.is_empty() {
            b.patch_ignore_masters(&out, true).unwrap();
        }
        let way = |step: usize| WAY[(step / 10 + seed as usize) % 8];
        let moved = play(seed, &mut b, &lamps, &looks, |e, step, t| {
            let at = way(step);
            e.set_grand_master(match at {
                Half => 0.5,
                Zero => 0.0,
                _ => 1.0,
            })
            .unwrap();
            e.set_dbo(at == Dbo);
            let group = match at {
                GroupHalf => 0.5,
                GroupZero => 0.0,
                _ => 1.0,
            };
            e.set_fader(scale, group, t).unwrap();
            e.set_fader(limit, if at == GroupLimit { 0.0 } else { 1.0 }, t)
                .unwrap();
            e.set_fader(htp, if at == GroupHtp { 1.0 } else { 0.0 }, t)
                .unwrap();
        });
        for (step, (a, b)) in full.iter().zip(&moved).enumerate() {
            for (k, l) in lamps.iter().enumerate() {
                let (at, kept) = (way(step), out.contains(&l.id));
                let in_group = k % 2 == 0;
                let (want, got) = (light(a, l), light(b, l));
                let what = format!("show {seed}, step {step}, {at:?}, {l:?}, kept out {kept}");
                let half = || {
                    (want.iter().zip(&got))
                        .all(|(w, g)| (i32::from(*w) - 2 * i32::from(*g)).abs() <= 2)
                };
                match at {
                    Dbo | Zero if !kept => assert!(got.iter().all(|g| *g == 0), "{what}: {got:?}"),
                    Half if !kept => assert!(half(), "{what}: {want:?} {got:?}"),
                    GroupZero | GroupLimit if in_group => {
                        assert!(got.iter().all(|g| *g == 0), "{what}: {got:?}");
                    }
                    GroupHalf if in_group => assert!(half(), "{what}: {want:?} {got:?}"),
                    // The group's level lights a lamp with a dimmer; it never lights one without.
                    GroupHtp if in_group && ["virtual", "dimmer"].contains(&l.kind) => {}
                    _ => assert_eq!(got, want, "{what}"),
                }
                if l.kind == "white" {
                    let strobe = usize::from(l.light[0]) + 1;
                    assert_eq!(b[strobe], a[strobe], "{what}: the strobe is no light");
                }
            }
        }
    }
}

/// Every lamp at full by hand, the rig as it stands at t = 0.
fn lit() -> (Engine, Vec<Lamp>) {
    let (mut e, lamps) = rig();
    for l in &lamps {
        let name = match l.kind {
            "virtual" | "dimmer" => "Dimmer",
            _ => "White",
        };
        e.set_programmer_value(l.id, name, Value::Level(1.0))
            .unwrap();
    }
    e.tick(0.0);
    (e, lamps)
}

fn on(e: &Engine, l: &Lamp) -> bool {
    light(&frame(e), l).iter().any(|b| *b > 0)
}

/// What a show has that 0.14.0 saved: lamps with only white, UV or amber LEDs without a dimmer.
#[test]
fn eng_34_shw_53_a_show_of_0_14_0_goes_dark_without_an_update() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/shows/no-dimmer-v0.14.0.cmdmx.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let (show, _) = cmdmx_core::show::Show::from_json(&text).unwrap();
    let (mut e, _) = Engine::from_show(&show);
    assert!(e.fixtures().all(|f| !f.ignore_masters));
    assert!(e.undimmed().is_empty(), "nothing to warn about");
    let look = e.playbacks().next().unwrap().id;
    e.set_fader(look, 1.0, 0.0).unwrap();
    let mut out = |t: f64, gm: f32, dbo: bool| {
        e.set_grand_master(gm).unwrap();
        e.set_dbo(dbo);
        e.tick(t);
        frame(&e)[..8].to_vec()
    };
    // White; UV and its strobe; two ambers; red, green, blue.
    assert_eq!(out(0.0, 1.0, false), [255, 255, 0, 255, 255, 255, 255, 255]);
    assert_eq!(out(0.1, 1.0, true), [0; 8]);
    assert_eq!(out(0.2, 1.0, false), [255, 255, 0, 255, 255, 255, 255, 255]);
    assert_eq!(out(0.3, 0.5, false), [128, 128, 0, 128, 128, 128, 128, 128]);
    assert_eq!(out(0.4, 0.0, false), [0; 8]);
}

/// The masters are named, and the value is the one that leaves.
#[test]
fn eng_34_eng_25_explain_names_the_masters_on_a_lamp_without_a_dimmer() {
    use cmdmx_core::engine::Modifier;
    let (mut e, lamps) = lit();
    let (white, other, bar) = (&lamps[0], &lamps[1], &lamps[2]);
    e.set_item_value(Item::cell(bar.id, 2), "White", Value::Level(0.8))
        .unwrap();
    let master = e.record_group_master(1, 6, 1).unwrap();
    e.set_fader(master, 0.5, 0.0).unwrap();
    e.set_grand_master(0.5).unwrap();
    e.tick(0.1);
    let find = |e: &Engine, l: &Lamp, cell: Option<u16>, name: &str| {
        let all = e.explain(l.id).unwrap();
        (all.into_iter())
            .find(|x| x.cell == cell && x.name == name)
            .unwrap()
    };
    let group = Modifier::Master {
        playback: master,
        mode: GroupMode::Scale,
        level: 0.5,
        enabled: true,
    };
    let x = find(&e, white, None, "White");
    assert_eq!(x.value, Value::Level(0.25));
    assert_eq!(x.base.value, Value::Level(1.0), "what it is without them");
    assert_eq!(x.modifiers, [group.clone(), Modifier::GrandMaster(0.5)]);
    let x = find(&e, bar, Some(2), "White");
    assert_eq!(x.value, Value::Level(0.2));
    assert_eq!(x.modifiers, [group.clone(), Modifier::GrandMaster(0.5)]);
    assert_eq!(
        find(&e, other, None, "White").modifiers,
        [Modifier::GrandMaster(0.5)]
    );
    assert_eq!(find(&e, white, None, "Strobe").modifiers, []);
    e.set_dbo(true);
    e.tick(0.2);
    let x = find(&e, white, None, "White");
    assert_eq!(x.value, Value::Level(0.0));
    assert_eq!(x.modifiers, [group.clone(), Modifier::Dbo]);
    // A lamp with a virtual dimmer: its Dimmer alone names them, as it did.
    let x = find(&e, &lamps[6], None, "Dimmer");
    assert_eq!(x.modifiers, [group.clone(), Modifier::Dbo]);
    assert_eq!(find(&e, &lamps[6], None, "Colour").modifiers, []);
    // PAT-55: kept out, the group master is left.
    e.patch_ignore_masters(&[white.id, lamps[6].id], true)
        .unwrap();
    e.tick(0.3);
    let x = find(&e, white, None, "White");
    assert_eq!(x.value, Value::Level(0.5));
    assert_eq!(x.modifiers, std::slice::from_ref(&group));
    assert_eq!(find(&e, &lamps[6], None, "Dimmer").modifiers, [group]);
}

/// A lamp, and the same lamp with a virtual dimmer: RGB and two whites, mixed or not, on the lamp or
/// in a cell.
fn pair(in_cell: bool, automix: bool) -> [Profile; 2] {
    let white = |name: &str, n: u16, cie: &str| {
        format!(
            r#"{{ "name": "{name}", "group": "C", "kind": "Ltp", "channel": {n}, "emitter": true,
                "cie": {cie} }}"#
        )
    };
    let light = format!(
        r#"{RGB}, "attributes": [ {}, {} ]"#,
        white("White", 4, "[0.3127, 0.329]"),
        white("Amber", 5, "[0.57, 0.42]")
    );
    let light = if in_cell {
        format!(r#""attributes": [], "cells": [ {{ "name": "1", {light} }} ]"#)
    } else {
        light
    };
    [false, true].map(|dimmer| {
        lamp(&format!(
            r#""footprint": 5, "automix": {automix}, "virtual_dimmer": {dimmer}, {light}"#
        ))
    })
}

/// The rule itself, with no case of its own: whatever is done, a lamp without a dimmer gives what
/// the same lamp with a virtual dimmer at full gives. A freeze that holds all its light holds that
/// dimmer too (PAT-48).
#[test]
fn eng_34_pat_48_a_lamp_without_a_dimmer_is_one_with_a_virtual_dimmer_at_full() {
    use cmdmx_core::patch::BehaviourEdit;
    const LIGHT: [&str; 3] = ["Colour", "White", "Amber"];
    let (mut frozen_in_a_blackout, mut dark) = (0, 0);
    for seed in 0..600u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut pick = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) % n
        };
        let in_cell = pick(2) == 1;
        let pair = pair(in_cell, pick(2) == 1);
        let mut twins = pair.map(|p| {
            let mut e = Engine::new(Settings::default());
            e.add_profile("K", p).unwrap();
            let id = e
                .patch_add(&PatchAdd {
                    profile: "K".into(),
                    mode: Some("M".into()),
                    count: 1,
                    universe: 1,
                    address: Some(1),
                    number: None,
                })
                .unwrap()[0];
            e.select_fixture(id).unwrap();
            e.record_group(1).unwrap();
            e.clear_selection();
            let master = e.record_group_master(1, 1, 1).unwrap();
            e.set_fader(master, 1.0, 0.0).unwrap();
            (e, id)
        });
        let id = twins[0].1;
        twins[1]
            .0
            .set_programmer_value(id, "Dimmer", Value::Level(1.0))
            .unwrap();
        let master = twins[0].0.playbacks().next().unwrap().id;
        let mut frozen = [false; 3];
        twins[0].0.tick(0.0);
        twins[1].0.tick(0.0);
        let mut last = frame(&twins[0].0)[..5].to_vec();
        let mut log = Vec::new();
        for step in 0..14 {
            let (what, at) = (pick(8), pick(11) as f32 / 10.0);
            let (which, on) = (pick(3) as usize, pick(2) == 1);
            let colour = TargetColour {
                r: at,
                g: pick(11) as f32 / 10.0,
                b: pick(11) as f32 / 10.0,
            };
            let mask = pick(8);
            let (low, high) = (pick(4) as f32 / 10.0, 1.0 - pick(5) as f32 / 10.0);
            let mode = [GroupMode::Scale, GroupMode::Limit, GroupMode::Htp][pick(3) as usize];
            let item = if in_cell && pick(3) > 0 {
                Item::cell(id, 1)
            } else {
                Item::fixture(id)
            };
            if what == 5 {
                for (k, f) in frozen.iter_mut().enumerate() {
                    if mask == 0 || mask & (1 << k) != 0 {
                        *f = on;
                    }
                }
            }
            log.push(format!(
                "{what} {at} {which} {on} {mask} {colour:?} {item:?}"
            ));
            for (k, (e, _)) in twins.iter_mut().enumerate() {
                match what {
                    0 => e.set_grand_master(at).unwrap(),
                    1 => e.set_dbo(on),
                    2 => e.set_fader(master, at, f64::from(step)).unwrap(),
                    3 | 4 => {
                        let value = if which == 0 {
                            Value::Colour(colour)
                        } else {
                            Value::Level(at)
                        };
                        e.set_item_value(item, LIGHT[which], value).unwrap();
                    }
                    5 => {
                        let mut names: Vec<String> = (LIGHT.iter().enumerate())
                            .filter(|(i, _)| mask & (1 << i) != 0)
                            .map(|(_, n)| n.to_string())
                            .collect();
                        let all = mask == 0;
                        e.patch_freeze(&[id], (!all).then_some(&names), on).unwrap();
                        // Its virtual dimmer is held as long as all its light is.
                        if k == 1 && !all {
                            names = vec!["Dimmer".into()];
                            e.patch_freeze(&[id], Some(&names), frozen == [true; 3])
                                .unwrap();
                        }
                    }
                    6 => {
                        let edit = BehaviourEdit {
                            invert: Some(on),
                            low: Some(low),
                            high: Some(high),
                            ..BehaviourEdit::default()
                        };
                        e.patch_behaviour(&[id], LIGHT[1 + which % 2], &edit)
                            .unwrap();
                    }
                    _ if on => e.patch_ignore_masters(&[id], mask < 4).unwrap(),
                    _ => {
                        let change = PlaybackChange {
                            master: Some(Master::Group(GroupMaster {
                                mode,
                                ..GroupMaster::new(1)
                            })),
                            ..PlaybackChange::default()
                        };
                        e.change_playback(master, &change).unwrap();
                    }
                }
                e.tick(f64::from(step));
            }
            let [a, b] = [0, 1].map(|k| frame(&twins[k].0)[..5].to_vec());
            assert_eq!(a, b, "show {seed}, step {step}: {log:#?}");
            if what == 5 && on {
                assert_eq!(
                    a, last,
                    "a freeze of the lamp is no jump, show {seed}: {log:#?}"
                );
            }
            last.clone_from(&a);
            dark += usize::from(a == [0; 5]);
            frozen_in_a_blackout += usize::from(what == 1 && on && frozen != [false; 3]);
        }
    }
    assert!(
        dark > 500 && frozen_in_a_blackout > 50,
        "{dark} {frozen_in_a_blackout}"
    );
}

/// PAT-48: frozen whole it stays through a blackout, also in a show that knows no held dimmer;
/// with one LED frozen the blackout darkens it, and that LED is there again after.
#[test]
fn eng_34_pat_48_a_lamp_frozen_whole_stays_through_a_blackout() {
    use cmdmx_core::engine::Modifier;
    use cmdmx_core::patch::Behaviour;
    let (mut e, lamps) = lit();
    let (whole, part) = (lamps[0].id, lamps[1].id);
    let (at, on) = (|e: &Engine| (frame(e)[0], frame(e)[3]), Value::Level(1.0));
    e.set_grand_master(0.5).unwrap();
    e.patch_freeze(&[whole], None, true).unwrap();
    e.patch_freeze(&[part], Some(&["White".to_string()]), true)
        .unwrap();
    e.tick(0.1);
    assert_eq!(at(&e), (128, 128));
    e.set_dbo(true);
    e.set_programmer_value(part, "White", Value::Level(0.0))
        .unwrap();
    e.tick(0.2);
    assert_eq!(at(&e), (128, 0));
    let why = |e: &Engine, id| {
        let mut x = e.explain(id).unwrap().into_iter();
        let x = x.find(|x| x.name == "White").unwrap();
        (x.value.level(), x.modifiers)
    };
    assert_eq!(why(&e, whole), (0.5, vec![Modifier::Frozen(on)]));
    let (value, modifiers) = why(&e, part);
    assert_eq!((value, modifiers[0].clone()), (0.0, Modifier::Frozen(on)));
    assert_eq!(modifiers.last(), Some(&Modifier::Dbo));
    e.set_dbo(false);
    e.set_grand_master(1.0).unwrap();
    e.tick(0.3);
    assert_eq!(at(&e), (128, 255));
    // One LED let go: its light is no longer held whole, so the masters reach the lamp.
    e.patch_freeze(&[whole], Some(&["Amber".to_string()]), false)
        .unwrap();
    e.set_dbo(true);
    e.tick(0.4);
    assert_eq!(at(&e).0, 0);

    // As an older show has it: every attribute frozen, no dimmer held.
    let (mut e, lamps) = lit();
    let mut f = e.fixture(lamps[0].id).unwrap().clone();
    for name in ["White", "Amber", "Strobe"] {
        let held = Behaviour {
            frozen: Some(on),
            ..Behaviour::default()
        };
        f.behaviour.insert(name.into(), held);
    }
    e.patch_remove(&[f.id]).unwrap();
    e.patch(f).unwrap();
    e.set_programmer_value(lamps[0].id, "White", Value::Level(0.0))
        .unwrap();
    e.set_dbo(true);
    e.tick(0.1);
    assert_eq!(frame(&e)[0], 255);
}

/// The same show with every lamp frozen whole in 0.14.0, which keeps a value per attribute and no
/// dimmer: the file holds enough, they stay lit through a blackout as they did.
#[test]
fn eng_34_pat_48_lamps_frozen_whole_in_a_show_of_0_14_0_stay_lit() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/shows/no-dimmer-v0.14.0.cmdmx.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let open = |whole: bool| {
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        for f in v["patch"]["fixtures"].as_array_mut().unwrap() {
            let (one, rest) = match f["id"].as_u64().unwrap() {
                1 => (serde_json::json!({"White": {"frozen": 1.0}}), None),
                2 => (
                    serde_json::json!({"UV": {"frozen": 1.0}}),
                    Some(("Strobe", serde_json::json!({"frozen": 0.0}))),
                ),
                3 => (serde_json::json!({"Amber": {"frozen": 1.0}}), None),
                _ => (
                    serde_json::json!({"Colour": {"frozen": {"r": 1.0, "g": 1.0, "b": 1.0}}}),
                    Some(("Dimmer", serde_json::json!({"frozen": 1.0}))),
                ),
            };
            f["behaviour"] = one;
            if let Some((name, value)) = rest.filter(|_| whole) {
                f["behaviour"][name] = value;
            }
        }
        let (show, _) = cmdmx_core::show::Show::from_json(&v.to_string()).unwrap();
        let (mut e, _) = Engine::from_show(&show);
        e.set_dbo(true);
        e.tick(0.0);
        frame(&e)[..8].to_vec()
    };
    assert_eq!(open(true), [255, 255, 0, 255, 255, 255, 255, 255]);
    // All the light is what counts, not the strobe; the par has a dimmer, and that is free here.
    assert_eq!(open(false), [255, 255, 0, 255, 255, 0, 0, 0]);
}

/// A freeze while a master is down is no jump, whatever behaviour or the mix makes of the light,
/// frozen whole or in part; and it then goes as on a lamp with a virtual dimmer.
#[test]
fn eng_34_pat_48_a_freeze_under_a_master_is_no_jump() {
    use cmdmx_core::patch::BehaviourEdit;
    let none = BehaviourEdit::default;
    let behaviours = [
        none(),
        BehaviourEdit {
            invert: Some(true),
            ..none()
        },
        BehaviourEdit {
            low: Some(0.4),
            ..none()
        },
        BehaviourEdit {
            high: Some(0.5),
            ..none()
        },
    ];
    for k in 0..128usize {
        let (behaviour, automix) = (&behaviours[k % 4], k & 4 != 0);
        let (in_cell, dbo, colour) = (k & 8 != 0, k & 16 != 0, k & 32 != 0);
        let names = [if colour { "Colour" } else { "White" }.to_string()];
        let part = (k & 64 != 0).then_some(&names[..]);
        let mut rows = Vec::new();
        for (twin, profile) in pair(in_cell, automix).into_iter().enumerate() {
            let mut e = Engine::new(Settings::default());
            e.add_profile("K", profile).unwrap();
            let add = PatchAdd {
                profile: "K".into(),
                mode: Some("M".into()),
                count: 1,
                universe: 1,
                address: Some(1),
                number: None,
            };
            let id = e.patch_add(&add).unwrap()[0];
            if twin == 1 {
                e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
                    .unwrap();
            }
            let item = if in_cell {
                Item::cell(id, 1)
            } else {
                Item::fixture(id)
            };
            e.set_item_value(item, "White", Value::Level(1.0)).unwrap();
            e.patch_behaviour(&[id], "White", behaviour).unwrap();
            e.set_dbo(dbo);
            e.set_grand_master(0.5).unwrap();
            let mut at = |e: &mut Engine, t: f64| {
                e.tick(t);
                rows.push(frame(e)[..5].to_vec());
                rows.len() - 1
            };
            let before = at(&mut e, 0.0);
            e.patch_freeze(&[id], part, true).unwrap();
            let after = at(&mut e, 0.1);
            e.set_dbo(!dbo);
            at(&mut e, 0.2);
            e.set_dbo(false);
            e.set_grand_master(1.0).unwrap();
            at(&mut e, 0.3);
            assert_eq!(rows[before], rows[after], "case {k}, twin {twin}");
        }
        assert_eq!(rows[..4], rows[4..], "case {k}");
    }
}

/// The factor comes last, as a virtual dimmer's: what behaviour makes of a White is dark too.
#[test]
fn eng_34_pat_45_an_inverted_or_limited_white_is_dark_in_a_blackout() {
    use cmdmx_core::patch::BehaviourEdit;
    for edit in [
        BehaviourEdit {
            invert: Some(true),
            ..BehaviourEdit::default()
        },
        BehaviourEdit {
            low: Some(0.4),
            ..BehaviourEdit::default()
        },
    ] {
        let (mut e, lamps) = lit();
        e.set_programmer_value(lamps[0].id, "White", Value::Level(0.0))
            .unwrap();
        e.patch_behaviour(&[lamps[0].id], "White", &edit).unwrap();
        e.tick(0.1);
        let lit = frame(&e)[0];
        assert!(lit > 100, "{lit}");
        e.set_grand_master(0.5).unwrap();
        e.tick(0.2);
        assert_eq!(frame(&e)[0], lit.div_ceil(2));
        e.set_dbo(true);
        e.tick(0.3);
        assert_eq!(frame(&e)[0], 0);
    }
}

#[test]
fn pat_55_switched_during_a_blackout_and_undone() {
    use cmdmx_core::undo::History;
    let (mut e, lamps) = lit();
    let before = frame(&e);
    let mut h = History::default();
    e.set_dbo(true);
    e.tick(0.1);
    assert!(lamps.iter().all(|l| !on(&e, l)));
    let ids: Vec<u32> = lamps.iter().step_by(2).map(|l| l.id).collect();
    h.edit(&mut e, "Ignore masters", None, |e| {
        e.patch_ignore_masters(&ids, true)
    })
    .unwrap();
    e.tick(0.2);
    for (k, l) in lamps.iter().enumerate() {
        let want = if k % 2 == 0 {
            light(&before, l)
        } else {
            vec![0; l.light.len()]
        };
        assert_eq!(light(&frame(&e), l), want, "{l:?}");
        assert_eq!(e.fixture(l.id).unwrap().ignore_masters, k % 2 == 0);
    }
    h.undo(&mut e).unwrap();
    e.tick(0.3);
    assert!(lamps.iter().all(|l| !on(&e, l)), "undone in the blackout");
    h.redo(&mut e).unwrap();
    e.patch_ignore_masters(&ids, false).unwrap();
    e.tick(0.4);
    assert!(lamps.iter().all(|l| !on(&e, l)), "switched off");
    // All or nothing.
    assert!(e.patch_ignore_masters(&[ids[0], 999], true).is_err());
    assert!(!e.fixture(ids[0]).unwrap().ignore_masters);
}

/// PRG-28: Rem Dim leaves it alone.
#[test]
fn pat_55_rem_dim_leaves_it_alone() {
    let (mut e, lamps) = lit();
    let (kept, other, selected) = (&lamps[6], &lamps[7], &lamps[8]);
    e.patch_ignore_masters(&[kept.id], true).unwrap();
    e.clear_selection();
    e.select_fixture(selected.id).unwrap();
    e.rem_dim().unwrap();
    e.tick(0.1);
    assert!(on(&e, kept));
    assert!(!on(&e, other));
    assert!(on(&e, selected));
}

/// A setting of the lamp: it stays through a mode change, an exchange and an update, goes along
/// with a copy, and the show keeps it.
#[test]
fn pat_55_shw_53_it_belongs_to_the_fixture() {
    use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
    let (mut e, lamps) = lit();
    let id = lamps[9].id;
    let two = |model: &str| {
        let mode = |name: &str| {
            format!(
                r#"{{ "name": "{name}", "footprint": 1, "attributes": [ {} ] }}"#,
                channel("Dimmer", 1)
            )
        };
        Profile::from_json(&format!(
            r#"{{ "manufacturer": "T", "model": "{model}", "source": "user", "modes": [ {}, {} ] }}"#,
            mode("M"),
            mode("N")
        ))
        .unwrap()
    };
    e.patch_ignore_masters(&[id], true).unwrap();
    e.update_profile("dimmer", two("Two")).unwrap();
    e.patch_change_mode(id, "N").unwrap();
    assert!(e.fixture(id).unwrap().ignore_masters);
    e.add_profile("other", two("Other")).unwrap();
    e.patch_exchange(&[id], "other", "M", None).unwrap();
    assert!(e.fixture(id).unwrap().ignore_masters);
    let copy = e.patch_copy(&[id], None).unwrap()[0];
    assert!(e.fixture(copy).unwrap().ignore_masters);
    assert!(!e.fixture(lamps[0].id).unwrap().ignore_masters);

    let meta = Meta {
        name: "T".into(),
        created: "2027-01-02T09:00:00Z".into(),
        modified: "2027-01-02T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    };
    assert_eq!(SCHEMA_VERSION, 36);
    let json = serde_json::to_value(e.to_show(meta)).unwrap();
    let written: Vec<bool> = (json["patch"]["fixtures"].as_array().unwrap().iter())
        .map(|f| f.get("ignore_masters").is_some())
        .collect();
    assert_eq!(written.iter().filter(|w| **w).count(), 2, "only where set");
    let (show, _) = Show::from_json(&json.to_string()).unwrap();
    let (again, _) = Engine::from_show(&show);
    for f in e.fixtures() {
        let kept = again.fixture(f.id).unwrap().ignore_masters;
        assert_eq!(kept, f.ignore_masters, "{}", f.id);
    }
    // The step from schema 35 changes nothing.
    let mut old = json.clone();
    old["schema_version"] = 35.into();
    let (from_35, steps) = Show::from_json(&old.to_string()).unwrap();
    assert_eq!(from_35, show);
    assert_eq!(steps.len(), 1, "{steps:?}");
    assert!(steps[0].starts_with("35 -> 36"), "{steps:?}");
}
