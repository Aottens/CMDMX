//! Gobos: which one is in and what it does, the stand-ins and the inspector's row.
//! `specs/modules/visualiser.md` VIS-97, VIS-98 (the stand-ins) and VIS-101 (V3k).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_core::profile::{Mode, Profile};
use cmdmx_scene::{
    decode, gobo_number, gobo_slot, inspector, slot_does, stand_in, Deck, Gobo, Inspector, Item,
    Picture, Scene, SlotDoes, Stage, NOT_SHARED, STAND_INS,
};
use serde_json::{json, Value};

/// *Kerk*'s Phantom 25 LED Spot, typed from its channel list: (name, from, to).
const PHANTOM: [(&str, u8, u8); 22] = [
    ("Open", 0, 5),
    ("Gobo 1", 6, 11),
    ("Gobo 2", 12, 17),
    ("Gobo 3", 18, 23),
    ("Gobo 4", 24, 29),
    ("Gobo 5", 30, 35),
    ("Gobo 6", 36, 41),
    ("Gobo 7", 42, 47),
    ("Gobo 8", 48, 53),
    ("Gobo 9", 54, 63),
    ("Gobo 9 shake", 64, 73),
    ("Gobo 8 shake", 74, 79),
    ("Gobo 7 shake", 80, 85),
    ("Gobo 6 shake", 86, 91),
    ("Gobo 5 shake", 92, 97),
    ("Gobo 4 shake", 98, 103),
    ("Gobo 3 shake", 104, 109),
    ("Gobo 2 shake", 110, 115),
    ("Gobo 1 shake", 116, 121),
    ("Open", 122, 127),
    ("Rotate CW slow → fast", 128, 191),
    ("Rotate CCW slow → fast", 192, 255),
];

fn slots(list: &[(&str, u8, u8)]) -> Value {
    (list.iter())
        .map(|(n, a, b)| json!({"name": n, "from": a, "to": b}))
        .collect()
}

fn wheel(name: &str, channel: u16, list: &[(&str, u8, u8)]) -> Value {
    json!({"name": name, "group": "G", "kind": "Ltp", "channel": channel, "slots": slots(list)})
}

fn profile(attributes: &[Value]) -> Value {
    json!({"manufacturer": "Acme", "model": "Spot", "modes": [{"name": "m", "footprint": 8, "attributes": attributes}]})
}

fn mode(attributes: &[Value]) -> Mode {
    let p = Profile::from_json(&profile(attributes).to_string()).unwrap();
    p.modes.into_iter().next().unwrap()
}

/// The gobo of a fixture at address 1 with `bytes` on its first channels.
fn gobo(mode: &Mode, bytes: &[u8]) -> Option<Gobo> {
    decode(mode, 1, bytes).head.gobo
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The name of the slot whose gobo is in the light at time `t`.
fn in_light(mode: &Mode, g: &Gobo, t: f64) -> String {
    let a = mode.attributes.iter().find(|a| a.channel == g.channel);
    let slots = &a.unwrap().slots;
    slots[gobo_slot(slots, g, t).unwrap()].name.clone()
}

// ---- VIS-97: which gobo is in, and what it does ---------------------------------------------

#[test]
fn vis_97_the_phantoms_slots_by_name() {
    let m = mode(&[wheel("Gobo", 1, &PHANTOM)]);
    for (i, (name, from, to)) in PHANTOM.iter().enumerate().take(20) {
        for v in [*from, *to] {
            let g = gobo(&m, &[v]);
            if *name == "Open" {
                assert_eq!(g, None, "{name} at {v}");
                continue;
            }
            let g = g.unwrap_or_else(|| panic!("no gobo for {name} at {v}"));
            assert_eq!((g.channel, g.slot), (1, i), "{name} at {v}");
            assert_eq!(g.shake > 0.0, name.contains("shake"), "{name} at {v}");
            assert_eq!((g.turn, g.run, g.index), (0.0, 0.0, 0.0), "{name} at {v}");
            assert_eq!(in_light(&m, &g, 3.0), *name);
        }
    }
    // The same gobo, still or shaking: the same number, so the same picture.
    let s = &m.attributes[0].slots;
    assert_eq!((gobo_number(s, 3), gobo_number(s, 16)), (3, 3));
}

#[test]
fn vis_97_a_shake_swings_5_degrees_to_each_side_1_to_5_times_a_second() {
    let m = mode(&[wheel(
        "Gobo",
        1,
        &[
            ("Open", 0, 9),
            ("Gobo 1 shake slow → fast", 10, 109),
            ("Gobo 2 shake, fast to slow", 110, 209),
        ],
    )]);
    for (v, hz) in [(10, 1.0), (109, 5.0), (110, 5.0), (209, 1.0)] {
        let g = gobo(&m, &[v]).unwrap();
        assert!(close(g.shake, hz), "{v}: {} Hz, want {hz}", g.shake);
    }
    let g = gobo(&m, &[10]).unwrap();
    // 1 Hz: over one second it reaches both sides and is back.
    let swing: Vec<f32> = (0..100)
        .map(|k| g.angle(f64::from(k) / 100.0))
        .map(|a| if a > 180.0 { a - 360.0 } else { a })
        .collect();
    let (lo, hi) = (swing.iter()).fold((0.0_f32, 0.0_f32), |(l, h), a| (l.min(*a), h.max(*a)));
    assert!(close(lo, -5.0) && close(hi, 5.0), "{lo}..{hi}");
    assert!(close(g.angle(0.3), g.angle(1.3)));
}

#[test]
fn vis_97_the_wheel_runs_and_ccw_runs_backwards() {
    let m = mode(&[wheel("Gobo", 1, &PHANTOM)]);
    for (v, want) in [(128, 5.0), (191, 180.0), (192, -5.0), (255, -180.0)] {
        let g = gobo(&m, &[v]).unwrap();
        assert!(close(g.run, want), "{v}: {} degrees/s, want {want}", g.run);
        assert_eq!((g.turn, g.shake), (0.0, 0.0), "the gobos do not turn");
    }
    // Its gobos come by one after the other: nine of them, so 40° of wheel each. At 180°/s that
    // is one every 0.222 s.
    let next = 40.0 / 180.0;
    let names = |v: u8| -> Vec<String> {
        let g = gobo(&m, &[v]).unwrap();
        (0..10)
            .map(|k| in_light(&m, &g, (f64::from(k) + 0.5) * next))
            .collect()
    };
    let on: Vec<String> = (1..=9).chain([1]).map(|n| format!("Gobo {n}")).collect();
    assert_eq!(names(191), on, "no open and no shake slot twice");
    let back: Vec<String> = (1..=9)
        .rev()
        .chain([9])
        .map(|n| format!("Gobo {n}"))
        .collect();
    assert_eq!(names(255), back);
}

#[test]
fn vis_97_a_wheel_without_gobos_has_none_to_run() {
    let m = mode(&[wheel(
        "Gobo",
        1,
        &[("Open", 0, 99), ("Rotate CW", 100, 255)],
    )]);
    assert_eq!(gobo(&m, &[200]), None);
}

#[test]
fn vis_97_rotating_gobo_1_is_a_gobo_and_not_a_running_wheel() {
    let m = mode(&[wheel(
        "Gobo",
        1,
        &[("Open", 0, 9), ("Rotating Gobo 1", 10, 255)],
    )]);
    let g = gobo(&m, &[10]).unwrap();
    assert_eq!((g.slot, g.run, g.turn), (1, 0.0, 0.0));
}

#[test]
fn vis_97_gobo_index_turns_the_gobo_0_to_360_degrees() {
    let one = [("Gobo 1", 0, 255)];
    let m = mode(&[
        wheel("Gobo", 1, &one),
        json!({"name": "Gobo Index", "group": "G", "kind": "Ltp", "channel": 2, "fine_channel": 3}),
    ]);
    for (hi, lo, deg) in [(0, 0, 0.0), (0x40, 0x00, 90.0), (0x80, 0x00, 180.0)] {
        let g = gobo(&m, &[0, hi, lo]).unwrap();
        assert!(close(g.index, deg), "{}, want {deg}", g.index);
        assert!(close(g.angle(0.0), deg) && close(g.angle(9.0), deg));
    }
    assert!(close(gobo(&m, &[0, 255, 255]).unwrap().index, 360.0));
}

#[test]
fn vis_97_gobo_rotation_by_its_slots_names() {
    let m = mode(&[
        wheel("Gobo", 1, &[("Gobo 1", 0, 255)]),
        wheel(
            "Gobo Rotation",
            2,
            &[
                ("No function", 0, 9),
                ("CW rotation slow to fast", 10, 109),
                ("Stop rotation", 110, 119),
                ("CCW rotation fast to slow", 120, 219),
                ("Stop", 220, 255),
            ],
        ),
    ]);
    let table = [
        (0, 0.0),
        (10, 5.0),
        (109, 180.0),
        (115, 0.0),
        (120, -180.0),
        (219, -5.0),
        (240, 0.0),
    ];
    for (v, want) in table {
        let g = gobo(&m, &[0, v]).unwrap();
        assert!(close(g.turn, want), "{v}: {}, want {want}", g.turn);
        assert_eq!(g.run, 0.0, "the gobo turns, the wheel does not run");
    }
    // Clockwise is a growing angle; it wraps after a turn and is as exact after a day.
    let on = gobo(&m, &[0, 109]).unwrap();
    let back = gobo(&m, &[0, 120]).unwrap();
    for t in [0.0, 86_400.0] {
        assert!(close(on.angle(t + 0.5), 90.0), "{}", on.angle(t + 0.5));
        assert!(close(back.angle(t + 0.5), 270.0), "{}", back.angle(t + 0.5));
        assert!(close(on.angle(t + 2.5), 90.0));
    }
}

#[test]
fn vis_97_gobo_rotation_without_slots_is_still_in_the_middle_and_faster_to_either_side() {
    let m = mode(&[
        wheel("Gobo", 1, &[("Gobo 1", 0, 255)]),
        json!({"name": "Gobo Rotation", "group": "G", "kind": "Ltp", "channel": 2}),
    ]);
    let turn = |v: u8| gobo(&m, &[0, v]).unwrap().turn;
    assert_eq!((turn(127), turn(128)), (0.0, 0.0), "no byte is the middle");
    assert!(close(turn(255), 180.0) && close(turn(0), -180.0));
    assert!((5.0..10.0).contains(&turn(130)), "{}", turn(130));
    assert!((-10.0..-5.0).contains(&turn(125)), "{}", turn(125));
    assert!(turn(160) < turn(200) && turn(100) > turn(60));
}

#[test]
fn vis_97_a_gobo_channel_without_slots_shows_no_gobo() {
    let m = mode(&[
        json!({"name": "Gobo", "group": "G", "kind": "Ltp", "channel": 1}),
        json!({"name": "Gobo Rotation", "group": "G", "kind": "Ltp", "channel": 2}),
    ]);
    assert_eq!(gobo(&m, &[200, 200]), None);
}

#[test]
fn vis_97_only_group_g_is_a_gobo_channel() {
    let mut a = wheel("Gobo", 1, &[("Gobo 1", 0, 255)]);
    a["group"] = json!("C");
    assert_eq!(gobo(&mode(&[a]), &[0]), None);
}

#[test]
fn vis_97_a_wheel_by_any_name_with_gobo_in_it() {
    for name in [
        "Rotating Gobo Wheel",
        "Static Gobo 2",
        "Fixed Gobos",
        "Rotation Gobo",
        "Rotate Gobo 1",
        "Pattern Gobo",
    ] {
        let m = mode(&[wheel(name, 1, &[("Gobo 1", 0, 255)])]);
        assert!(gobo(&m, &[0]).is_some(), "{name}");
    }
}

#[test]
fn vis_97_a_turner_by_any_name_turns_and_is_no_wheel() {
    let turner = |name: &str| json!({"name": name, "group": "G", "kind": "Ltp", "channel": 2});
    let of = |name: &str| {
        let m = mode(&[
            wheel("Rotating Gobo Wheel", 1, &[("Gobo 1", 0, 255)]),
            turner(name),
        ]);
        let g = gobo(&m, &[0, 255]).unwrap();
        (g.channel, g.turn > 0.0, g.index > 0.0)
    };
    for name in [
        "Gobo Rotation",
        "Gobo Wheel 1 Rotation",
        "Gobo Wheel 1 Rotate",
        "Rotating gobo index, rotation",
    ] {
        assert_eq!(of(name), (1, true, false), "{name}");
    }
    for name in ["Gobo Index", "Gobo indexing", "Rotating gobo index"] {
        assert_eq!(of(name), (1, false, true), "{name}");
    }
    for name in ["Gobo Rotation Fine", "Gobo Time", "Gobo Wheel 2 Rotation"] {
        assert_eq!(of(name), (1, false, false), "{name}");
    }
}

#[test]
fn vis_97_gobo_pictures_make_a_channel_a_wheel_whatever_it_is_called() {
    let mut m = mode(&[wheel(
        "Rotating Gobos, Continuous Rotation",
        1,
        &[("Gobo 1", 0, 255)],
    )]);
    assert!(gobo(&m, &[0]).is_none(), "a turner by its name");
    m.attributes[0].slots[0].picture = Some("a.svg".into());
    assert!(gobo(&m, &[0]).is_some());
}

#[test]
fn vis_97_of_two_wheels_the_turning_ones_gobo_is_drawn_else_the_first_ones() {
    let list = [("Open", 0, 99), ("Gobo 1", 100, 255)];
    let m = mode(&[
        wheel("Gobo", 1, &list),
        wheel("Gobo 2", 2, &list),
        json!({"name": "Gobo Index 2", "group": "G", "kind": "Ltp", "channel": 3}),
        json!({"name": "Gobo Rotation 2", "group": "G", "kind": "Ltp", "channel": 4}),
    ]);
    let both = gobo(&m, &[200, 200, 0, 255]).unwrap();
    assert_eq!((both.channel, both.turn), (2, 180.0));
    let first = gobo(&m, &[200, 0, 64, 255]).unwrap();
    assert_eq!(
        (first.channel, first.turn, first.index),
        (1, 0.0, 0.0),
        "wheel 2's rotation does not turn wheel 1's gobo"
    );
    let second = gobo(&m, &[0, 200, 0, 127]).unwrap();
    assert_eq!((second.channel, second.turn), (2, 0.0));

    // Both still, no channel turns either: the first.
    let m = mode(&[wheel("Gobo", 1, &list), wheel("Gobo 2", 2, &list)]);
    assert_eq!(gobo(&m, &[200, 200]).unwrap().channel, 1);
    // The gobos of the second are on a turning wheel by their names.
    let m = mode(&[
        wheel("Gobo Wheel 1", 1, &list),
        wheel("Gobo Wheel 2", 2, &[("Rotating Gobo 1", 0, 255)]),
    ]);
    assert_eq!(gobo(&m, &[200, 200]).unwrap().channel, 2);
}

#[test]
fn vis_97_every_cell_has_the_fixtures_gobo() {
    let mut p = profile(&[wheel("Gobo", 1, &[("Gobo 1", 0, 255)])]);
    p["modes"][0]["cells"] = json!([
        {"attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 2}]},
        {"attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 3}]}]);
    let m = Profile::from_json(&p.to_string()).unwrap().modes.remove(0);
    let d = decode(&m, 1, &[0, 255, 255]);
    assert!(d.head.gobo.is_some());
    assert!(d.cells.iter().all(|c| c.gobo == d.head.gobo));
}

#[test]
fn vis_97_names_of_the_qlc_library_and_what_each_does() {
    let gobo = |n: u32| SlotDoes::Gobo {
        number: Some(n),
        shake: false,
    };
    let shake = |n: u32| SlotDoes::Gobo {
        number: Some(n),
        shake: true,
    };
    let (run, back) = (SlotDoes::Run { back: false }, SlotDoes::Run { back: true });
    // (name, has a picture, what it does).
    let table = [
        ("Open", true, SlotDoes::Open),
        ("Open", false, SlotDoes::Open),
        ("No Gobo", true, SlotDoes::Open),
        ("No function", false, SlotDoes::Open),
        ("Reserved", false, SlotDoes::Open),
        // FIX-118: QLC+ gives "None" a picture too (`Others/open.svg`).
        ("None", true, SlotDoes::Open),
        ("NONE", true, SlotDoes::Open),
        ("Empty", true, SlotDoes::Open),
        ("(Empty)", true, SlotDoes::Open),
        ("Empty position", true, SlotDoes::Open),
        ("Gobo 3 (none)", true, gobo(3)),
        (
            "Nonet",
            true,
            SlotDoes::Gobo {
                number: None,
                shake: false,
            },
        ),
        ("Stop", false, SlotDoes::Open),
        ("Gobo Wheel Stop", false, SlotDoes::Open),
        ("Gobo 4", false, gobo(4)),
        ("GOBO 12", true, gobo(12)),
        ("Gobo3", false, gobo(3)),
        ("Gobo #7", false, gobo(7)),
        ("Gobo 5 White", true, gobo(5)),
        ("Rotating Gobo 1", true, gobo(1)),
        ("Gobo 6 Shake", true, shake(6)),
        ("Shaking Gobo 2", true, shake(2)),
        ("Gobo 3 shake, slow to fast", false, shake(3)),
        ("Shake 8", false, shake(8)),
        ("Gobo 1 bounce", false, shake(1)),
        ("Open Shake", true, SlotDoes::Open),
        ("Gobo shake", false, SlotDoes::Open),
        ("Scroll CW", false, run),
        ("Scroll CCW", false, back),
        ("CW rotation slow to fast", false, run),
        ("Counter-clockwise rotation, slow to fast", false, back),
        ("Gobo Wheel Rotation, Fast -> Slow, CCW", false, back),
        ("Spin CW", false, run),
        ("No Rotation", false, SlotDoes::Open),
        ("No Spin", true, SlotDoes::Open),
        ("Gobo rotation off", false, SlotDoes::Open),
        ("Reverse gobo wheel rotation", false, back),
        ("Rotation backwards", false, back),
        ("Anti-clockwise rotation", false, back),
        ("Rotation, opposite direction", false, back),
        ("Negative rotation", false, back),
        (
            "Star",
            true,
            SlotDoes::Gobo {
                number: None,
                shake: false,
            },
        ),
        (
            "Star shake",
            true,
            SlotDoes::Gobo {
                number: None,
                shake: true,
            },
        ),
        ("Star", false, SlotDoes::Open),
    ];
    for (name, picture, want) in table {
        assert_eq!(
            slot_does(name, picture),
            want,
            "{name:?}, picture {picture}"
        );
    }
}

/// FIX-118: the Clay Paky Mythos: at rest its static wheel stands on "None", which has a picture.
#[test]
fn vis_97_a_wheel_on_none_leaves_the_light_to_the_other_wheels_gobo() {
    let mut m = mode(&[
        wheel("Static Gobo Wheel", 1, &[("None", 0, 9), ("Star", 10, 255)]),
        wheel("Gobo Wheel 2", 2, &[("None", 0, 9), ("Leaves", 10, 255)]),
    ]);
    for a in &mut m.attributes {
        for s in &mut a.slots {
            s.picture = Some("Others/open.svg".into());
        }
    }
    let at = |one: u8, two: u8| gobo(&m, &[one, two]).map(|g| (g.channel, g.slot));
    assert_eq!(at(0, 100), Some((2, 1)), "the second wheel's gobo");
    assert_eq!(at(100, 0), Some((1, 1)));
    assert_eq!(at(0, 0), None, "both open");
}

#[test]
fn vis_97_a_gobo_without_a_number_counts_by_its_place_on_the_wheel() {
    let m = mode(&[wheel(
        "Gobo",
        1,
        &[
            ("Open", 0, 9),
            ("Star", 10, 19),
            ("Leaves", 20, 29),
            ("Gobo 7", 30, 255),
        ],
    )]);
    let mut slots = m.attributes[0].slots.clone();
    for s in &mut slots[1..3] {
        s.picture = Some("Others/gobo00001.svg".into());
    }
    let numbers: Vec<u32> = (1..4).map(|i| gobo_number(&slots, i)).collect();
    assert_eq!(numbers, [1, 2, 7]);
}

// ---- VIS-98: the stand-ins ------------------------------------------------------------------

/// The share of the picture's circle that lets light through.
fn share(p: &Picture) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for i in 0..200 {
        for j in 0..200 {
            let (x, y) = (
                (i as f32 + 0.5) / 100.0 - 1.0,
                (j as f32 + 0.5) / 100.0 - 1.0,
            );
            if x * x + y * y <= 1.0 {
                sum += p.light(x, y);
                n += 1.0;
            }
        }
    }
    sum / n
}

#[test]
fn vis_98_the_twelve_stand_ins_let_10_to_70_percent_through() {
    assert_eq!(STAND_INS.len(), 12);
    for (n, name) in (1..).zip(STAND_INS) {
        let s = share(&stand_in(n));
        assert!((0.1..=0.7).contains(&s), "{name}: {s}");
    }
}

#[test]
fn vis_98_the_twelve_stand_ins_all_differ() {
    let all: Vec<Picture> = (1..=12).map(stand_in).collect();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            let mut apart = 0.0;
            for k in 0..10_000 {
                let (x, y) = ((k % 100) as f32 / 50.0 - 1.0, (k / 100) as f32 / 50.0 - 1.0);
                apart += (a.light(x, y) - b.light(x, y)).abs() / 10_000.0;
            }
            assert!(
                apart > 0.05,
                "{} and {}: {apart}",
                STAND_INS[i],
                STAND_INS[j]
            );
        }
    }
}

#[test]
fn vis_98_the_stand_ins_start_again_after_twelve() {
    assert!(stand_in(13) == stand_in(1) && stand_in(24) == stand_in(12));
    assert!(stand_in(1) != stand_in(2));
}

#[test]
fn vis_98_a_stand_in_is_black_outside_its_circle() {
    for n in 1..=12 {
        let p = stand_in(n);
        for k in 0..72 {
            let (s, c) = (k as f32 * 5.0).to_radians().sin_cos();
            assert_eq!(
                p.light(1.03 * c, 1.03 * s),
                0.0,
                "{}",
                STAND_INS[n as usize - 1]
            );
        }
    }
}

#[test]
fn vis_98_a_triangle_points_up() {
    let p = stand_in(5);
    assert_eq!(STAND_INS[4], "triangle");
    assert!(p.light(0.0, 0.5) > 0.9 && p.light(0.35, 0.5) < 0.1 && p.light(0.35, -0.2) > 0.9);
}

#[test]
fn vis_98_a_star_points_up() {
    let p = stand_in(6);
    assert_eq!(STAND_INS[5], "star");
    assert!(p.light(0.0, 0.8) > 0.9 && p.light(0.0, -0.8) < 0.1);
}

// ---- VIS-101: the inspector names it --------------------------------------------------------

/// Fixtures 1 and 2 with the Phantom's wheel, 3 with a gobo channel without slots, 4 without one.
fn rig(bytes: [u8; 2]) -> Scene {
    let dim = json!({"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 2});
    let bare = json!({"name": "Gobo", "group": "G", "kind": "Ltp", "channel": 1});
    let mut s = Scene::new(Deck::default());
    let fixtures: Vec<Value> = [(1, "A"), (2, "A"), (3, "B"), (4, "C")]
        .iter()
        .map(|(id, p)| {
            json!({"id": id, "number": id, "name": "", "kind": "mover", "cells": 0, "parked": false,
                   "profile": p, "mode": "m", "universe": 1, "address": id * 10,
                   "place": {"x": id, "y": 1, "z": 4}})
        })
        .collect();
    s.apply(&json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string());
    let a = profile(&[wheel("Gobo", 1, &PHANTOM), dim.clone()]);
    for (k, p) in [
        ("A", a),
        ("B", profile(&[bare, dim.clone()])),
        ("C", profile(&[dim])),
    ] {
        let reply = json!({"v": 1, "type": "patch.profile", "profile_key": k, "profile": p});
        assert_eq!(s.apply(&reply.to_string()).faults, vec![]);
    }
    let mut line = vec![0u8; 512];
    (line[9], line[19]) = (bytes[0], bytes[1]);
    s.set_line(1, &line);
    s
}

/// The inspector's *Gobo* row for `ids`: what the window shows; `None` without the row.
fn row(s: &Scene, ids: &[u32]) -> Option<String> {
    let items: Vec<Item> = ids.iter().map(|i| Item::Fixture(*i)).collect();
    let i: Inspector = inspector(Some(s), &Stage::new(), &items, "CMDMX");
    let live = i.sections.iter().find(|s| s.title == "Live")?;
    let l = live.lines.iter().find(|l| l.label == "Gobo")?;
    assert_eq!((l.unit, l.field), ("", None));
    Some(l.value.clone().unwrap_or_else(|| NOT_SHARED.into()))
}

#[test]
fn vis_101_the_row_names_the_slot_and_says_stand_in() {
    for (v, want) in [
        (0, "Open"),
        (18, "Gobo 3 (stand-in)"),
        (104, "Gobo 3 shake (stand-in)"),
        (122, "Open"),
    ] {
        assert_eq!(row(&rig([v, 0]), &[1]).as_deref(), Some(want), "{v}");
    }
}

#[test]
fn vis_101_a_long_name_is_cut_and_keeps_stand_in() {
    let got = row(&rig([128, 0]), &[1]).unwrap();
    assert!(
        got.starts_with("Rotate CW") && got.ends_with("… (stand-in)"),
        "{got}"
    );
    assert!("Gobo".len() + got.chars().count() <= cmdmx_scene::LINE_CHARS);
}

#[test]
fn vis_101_the_row_stands_under_the_light() {
    let i = inspector(Some(&rig([18, 0])), &Stage::new(), &[Item::Fixture(1)], "");
    let live = i.sections.iter().find(|s| s.title == "Live").unwrap();
    let labels: Vec<&str> = live.lines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Intensity",
            "Colour",
            "Pan",
            "Tilt",
            "Zoom",
            "Strobe",
            "Gobo"
        ]
    );
}

#[test]
fn vis_101_no_slots_and_no_gobo_channel() {
    let s = rig([0, 0]);
    assert_eq!(row(&s, &[3]).as_deref(), Some("no slots"));
    assert_eq!(row(&s, &[4]), None, "no gobo channel, no row");
}

#[test]
fn vis_101_a_selection_that_differs_shows_a_dash() {
    assert_eq!(
        row(&rig([18, 18]), &[1, 2]).as_deref(),
        Some("Gobo 3 (stand-in)"),
        "shared"
    );
    assert_eq!(row(&rig([18, 24]), &[1, 2]).as_deref(), Some(NOT_SHARED));
    assert_eq!(
        row(&rig([18, 18]), &[1, 4]).as_deref(),
        Some(NOT_SHARED),
        "one has no gobo channel"
    );
    assert_eq!(row(&rig([0, 0]), &[4]), None);
}
