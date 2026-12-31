//! Plays the same shows on the model (`model.rs`) and on the engine of the checkout. See README.md for what each mode answers.
mod designs;
mod model;
mod points;
mod seven;

use cmdmx_core::engine::Engine;
use cmdmx_core::programmer::Item as CoreItem;
use cmdmx_core::scenario::{build_engine, Scenario};
use model::{Fault, Fx, Item, Look, Model, On, Rules, Time, PROG};
use serde_json::{json, Value as Json};

pub const TICK: f64 = 0.025;
pub const NAMES: [&str; 7] = [
    "par",
    "bar cell 1",
    "bar cell 2",
    "strip cell 1",
    "strip cell 2",
    "duo cell 1",
    "duo cell 2",
];

/// What happens in a show, in the order in which it is asked.
#[derive(Clone, Copy, Debug)]
pub enum Act {
    Up(usize),
    Release(usize),
    /// The hand takes the item of this look.
    Touch(usize),
    /// A timed Clear.
    Clear(f64),
    /// The fader to 0: a cut.
    Kill(usize),
    /// The fader of a look that is on, elsewhere.
    Fader(usize, f64),
    /// Blind on: from here the hand works beside the stage.
    Blind,
    /// Blind off, with a fade.
    Leave(f64),
}

#[derive(Clone, Debug)]
pub struct Show {
    pub looks: Vec<Look>,
    pub acts: Vec<(i32, Act)>,
    pub ticks: i32,
}

// ---- the engine

const P1: u16 = 1;
const BAR: u16 = 31;
const STRIP: u16 = 41;
const DUO: u16 = 51;

fn name(i: Item) -> String {
    if i.1 == 0 {
        i.0.to_string()
    } else {
        format!("{}.{}", i.0, i.1)
    }
}

/// The rig of `cmdmx-core/tests/fx_dip.rs`, as far as it is used here.
fn engine(looks: &[Look]) -> Engine {
    let rgb = |a: u16| json!({ "system": "RGB", "components": [{ "channel": a }, { "channel": a + 1 }, { "channel": a + 2 }] });
    let dimmer = |c: u16| json!({ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c });
    let mode = |footprint: u16, attributes: Json, cells: Json| {
        json!({ "manufacturer": "T", "model": "T", "source": "channel-list",
        "modes": [{ "name": "m", "footprint": footprint, "attributes": attributes, "cells": cells }] })
    };
    let mut playbacks = Vec::new();
    for (i, l) in looks.iter().enumerate().filter(|(_, l)| l.prio != PROG) {
        let mut values = json!({});
        for (item, v) in &l.values {
            values[name(*item)] = json!({ "Dimmer": v });
        }
        let mut effects = json!([]);
        if let Some((item, fx)) = l.fx {
            let ((size, bpm), kind, blend) = match fx {
                Fx::Dip(s, b) => ((s, b), "Absolute", "Multiply"),
                Fx::Relative(s, b) => ((s, b), "Relative", "Over"),
            };
            effects = json!([{ "shape": { "Wave": "Sine" }, "attributes": ["Dimmer"], "members": [name(item)], "blend": blend,
                "params": { "size": size, "bpm": bpm, "mode": kind } }]);
        }
        let priority = ["Low", "Normal", "High", "", "VeryHigh"][l.prio as usize];
        playbacks.push(json!({ "id": i + 1, "priority": priority,
            "release_time": l.release, "cues": [{ "values": values, "effects": effects, "fade_in": l.fade_in }] }));
    }
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "model",
        "profiles": {
            "par": mode(1, json!([dimmer(1)]), json!([])),
            "bar": mode(7, json!([dimmer(1)]), json!([{ "colour": rgb(2), "attributes": [] }, { "colour": rgb(5), "attributes": [] }])),
            "strip": mode(2, json!([]), json!([{ "attributes": [dimmer(1)] }, { "attributes": [dimmer(2)] }])),
            "duo": mode(3, json!([dimmer(1)]), json!([{ "attributes": [dimmer(2)] }, { "attributes": [dimmer(3)] }])),
        },
        "patch": [
            { "id": 201, "profile": "par", "universe": 1, "address": P1 },
            { "id": 901, "profile": "bar", "universe": 1, "address": BAR },
            { "id": 902, "profile": "strip", "universe": 1, "address": STRIP },
            { "id": 903, "profile": "duo", "universe": 1, "address": DUO },
        ],
        "groups": [], "playbacks": playbacks, "expect": [],
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

/// The seven lights per tick on the engine, 0 to 255.
pub fn on_engine(show: &Show) -> Vec<[f64; 7]> {
    let mut e = engine(&show.looks);
    let mut out = Vec::new();
    for i in 0..show.ticks {
        let t = f64::from(i) * TICK;
        for (_, act) in show.acts.iter().filter(|a| a.0 == i) {
            match *act {
                Act::Up(n) => e.set_fader(n as u32 + 1, 1.0, t).map(|_| ()).unwrap(),
                Act::Fader(n, to) => e.set_fader(n as u32 + 1, to as f32, t).map(|_| ()).unwrap(),
                Act::Kill(n) => e.set_fader(n as u32 + 1, 0.0, t).map(|_| ()).unwrap(),
                Act::Release(n) => e.release_playback(n as u32 + 1, t).map(|_| ()).unwrap(),
                Act::Touch(n) => {
                    let ((fixture, cell), v) = show.looks[n].values[0];
                    let item = CoreItem {
                        fixture,
                        cell: (cell > 0).then_some(cell),
                    };
                    e.set_item_value(item, "Dimmer", v as f32)
                        .map(|_| ())
                        .unwrap();
                }
                Act::Blind => e.enter_blind(),
                Act::Leave(fade) => e.leave_blind(fade as f32, false).unwrap(),
                Act::Clear(time) => e.clear_timed(time as f32, None).map(|_| ()).unwrap(),
            }
        }
        e.tick(t);
        let l = |a: u16| f64::from(e.frame(1).and_then(|f| f.channel(a)).unwrap());
        let of = |m: u16, a: u16| l(m) * l(a) / 255.0;
        out.push([
            l(P1),
            of(BAR, BAR + 1),
            of(BAR, BAR + 4),
            l(STRIP),
            l(STRIP + 1),
            of(DUO, DUO + 1),
            of(DUO, DUO + 2),
        ]);
    }
    out
}

// ---- the model

fn seven(l: [f64; 8]) -> [f64; 7] {
    [l[0], l[1], l[2], l[3], l[4], l[5] * l[6], l[5] * l[7]].map(|x| x * 255.0)
}

pub struct Played {
    pub out: Vec<[f64; 7]>,
    /// What stands gives, without any glide.
    pub live: Vec<[f64; 7]>,
    pub on: Vec<Vec<Option<On>>>,
    /// The hand changes the stage in this tick, itself or as Blind ends.
    pub hand: Vec<bool>,
}

/// `apart`: each thing let go within a tick by itself, in this order (true) or as one moment (false).
pub fn on_model(show: &Show, rules: Rules, apart: bool, backwards: bool) -> Played {
    let mut m = Model::new(&show.looks, rules);
    let mut p = Played {
        out: Vec::new(),
        live: Vec::new(),
        on: Vec::new(),
        hand: Vec::new(),
    };
    let hands = |n: usize| show.looks[n].prio == PROG;
    let same =
        |a: usize, b: usize| hands(a) && show.looks[a].values[0].0 == show.looks[b].values[0].0;
    // PRG-105: in Blind what the hand does goes here, not to the stage.
    let mut desk: Option<Vec<usize>> = None;
    for i in 0..show.ticks {
        let mut hand = false;
        let t = f64::from(i) * TICK;
        let (mut fire, mut go): (Vec<(usize, On)>, Vec<(usize, f64)>) = Default::default();
        for (_, act) in show.acts.iter().filter(|a| a.0 == i) {
            match *act {
                Act::Up(n) => fire.push((n, On { at: t, fader: 1.0 })),
                Act::Blind => {
                    desk.get_or_insert_with(|| {
                        (0..show.looks.len())
                            .filter(|&n| hands(n) && m.on[n].is_some())
                            .collect()
                    });
                }
                Act::Touch(n) if desk.is_some() => {
                    for d in desk.iter_mut() {
                        d.retain(|&j| !same(j, n));
                        d.push(n);
                    }
                }
                Act::Clear(_) if desk.is_some() => desk = Some(Vec::new()),
                Act::Leave(fade) => {
                    let Some(d) = desk.take() else { continue };
                    for j in (0..show.looks.len()).filter(|&j| hands(j)) {
                        match (m.on[j].is_some(), d.contains(&j)) {
                            (true, false) if d.iter().any(|&n| same(j, n)) => m.on[j] = None,
                            (true, false) => go.push((j, fade)),
                            (false, true) => fire.push((j, On { at: t, fader: 1.0 })),
                            _ => continue,
                        }
                        hand = true;
                    }
                }
                Act::Touch(n) => {
                    hand = true;
                    // The hand has one value per item.
                    for (j, l) in show.looks.iter().enumerate() {
                        if l.prio == PROG && l.values[0].0 == show.looks[n].values[0].0 {
                            m.on[j] = None;
                        }
                    }
                    fire.push((n, On { at: t, fader: 1.0 }));
                }
                Act::Kill(n) => m.on[n] = None,
                Act::Fader(n, to) => {
                    if let Some(o) = &mut m.on[n] {
                        o.fader = to;
                    }
                }
                Act::Release(n) => {
                    fire.retain(|f| f.0 != n);
                    go.push((n, show.looks[n].release));
                }
                Act::Clear(time) => {
                    for (j, l) in show
                        .looks
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| l.prio == PROG)
                    {
                        let _ = l;
                        fire.retain(|f| f.0 != j);
                        go.push((j, time));
                    }
                }
            }
        }
        if backwards {
            go.reverse();
        }
        if apart && !go.is_empty() {
            for g in &go {
                m.step(t, &[], &[*g]);
            }
            m.step(t, &fire, &[]);
        } else {
            m.step(t, &fire, &go);
        }
        let on = m.on.clone();
        let mut out = [0.0; 8];
        let mut live = [0.0; 8];
        let stage: Vec<(&Look, On)> = show
            .looks
            .iter()
            .zip(&on)
            .filter_map(|(l, o)| Some((l, (*o)?)))
            .collect();
        for lamp in 0..8 {
            out[lamp] = m.out(lamp, &on, t);
            live[lamp] = model::live(lamp, &stage, t);
        }
        p.out.push(seven(out));
        p.live.push(seven(live));
        p.on.push(on);
        p.hand.push(hand);
    }
    p
}

// ---- random shows

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn of<X: Copy>(&mut self, all: &[X]) -> X {
        all[self.below(all.len())]
    }
}

const ALL: [Item; 10] = [
    (201, 0),
    (901, 0),
    (901, 1),
    (901, 2),
    (902, 0),
    (902, 1),
    (902, 2),
    (903, 0),
    (903, 1),
    (903, 2),
];

/// The shows of `jumps` in `fx_dip.rs`, draw for draw. `rich` adds, from a generator of its own: fades in, dips that move, relative
/// effects, looks let go together and faders pulled to 0.
fn show(seed: u64, dips: bool, hand: bool, rich: bool) -> Show {
    let mut r = Rng(seed * 7919 + 13);
    let mut x = Rng(seed * 104_729 + 7);
    let count = 2 + r.below(3);
    let mut looks = Vec::new();
    for _ in 0..count {
        let mut values = Vec::new();
        for item in ALL {
            if r.below(if item.1 == 0 { 2 } else { 4 }) == 0 {
                values.push((item, r.of(&[0.0, 0.2, 0.5, 0.8, 1.0])));
            }
        }
        let mut fx = None;
        if dips && r.below(2) == 0 {
            let on = r.of(&ALL);
            fx = Some((on, Fx::Dip(r.of(&[0.4, 0.8]), 0.0)));
            if r.below(2) == 0 {
                values = Vec::new();
            }
        }
        let prio = r.of(&[0, 1, 2, 4]);
        let release = r.of(&[1.5, 3.0, 5.0]);
        let mut fade_in = 0.0;
        if rich {
            fade_in = x.of(&[0.0, 0.0, 1.0, 2.0]);
            let bpm = x.of(&[0.0, 10.0, 20.0]);
            fx = match fx {
                Some((i, Fx::Dip(s, _))) if x.below(3) > 0 => Some((i, Fx::Dip(s, bpm))),
                Some((i, _)) => Some((i, Fx::Relative(x.of(&[0.3, 0.6]), bpm))),
                None => None,
            };
        }
        looks.push(Look {
            prio,
            values,
            fx,
            fade_in,
            release,
        });
    }
    let mut acts = Vec::new();
    for n in 0..count {
        let start = r.below(60) as i32;
        acts.push((start, Act::Up(n)));
        acts.push((start + 10 + r.below(60) as i32, Act::Release(n)));
    }
    if rich {
        if x.below(2) == 0 {
            // Together: the first two (or all) go in one tick.
            let at = acts
                .iter()
                .filter(|a| matches!(a.1, Act::Up(_)))
                .map(|a| a.0)
                .max()
                .unwrap_or(0)
                + 5
                + x.below(40) as i32;
            let most = if x.below(2) == 0 { 2 } else { count };
            for a in acts
                .iter_mut()
                .filter(|a| matches!(a.1, Act::Release(n) if n < most))
            {
                a.0 = at;
            }
        }
        if x.below(4) == 0 {
            let n = x.below(count);
            let up = acts
                .iter()
                .find(|a| matches!(a.1, Act::Up(m) if m == n))
                .map_or(0, |a| a.0);
            acts.push((up + 5 + x.below(60) as i32, Act::Kill(n)));
        }
    }
    acts.sort_by_key(|a| a.0);
    for _ in 0..if hand { 1 + r.below(2) } else { 0 } {
        let start = r.below(80) as i32;
        let (item, v) = (r.of(&ALL), r.of(&[0.0, 0.5, 1.0]));
        let end = start + 5 + r.below(50) as i32;
        let time = r.of(&[1.5, 3.0]);
        looks.push(Look {
            prio: PROG,
            values: vec![(item, v)],
            fx: None,
            fade_in: 0.0,
            release: time,
        });
        acts.push((start, Act::Touch(looks.len() - 1)));
        acts.push((end, Act::Clear(time)));
    }
    acts.sort_by_key(|a| a.0);
    Show {
        looks,
        acts,
        ticks: 340,
    }
}

/// Blind for a while, somewhere in the show.
fn blind(s: &mut Show, seed: u64) {
    let mut x = Rng(seed * 15_485_863 + 11);
    let on = 10 + x.below(90) as i32;
    s.acts.push((on, Act::Blind));
    s.acts.push((on + 10 + x.below(90) as i32, Act::Leave(0.0)));
    s.acts.sort_by_key(|a| a.0);
}

// ---- measuring

#[derive(Default, Clone, Debug)]
struct Seen {
    shows: u64,
    jump: u64,
    jump_at: String,
    down: u64,
    up: u64,
    worst: f64,
    worst_at: String,
    /// Lighter while nothing that stands gives light.
    lighter: u64,
    lighter_at: String,
    /// A look that is fully in, above all that was let go and all that stands, does not show its level.
    late: u64,
    late_ticks: u64,
    late_at: String,
}

/// The lamps that make each of the seven lights.
const OF: [&[usize]; 7] = [&[0], &[1], &[2], &[3], &[4], &[5, 6], &[5, 7]];

fn measure(s: &Show, seed: u64, p: &Played, out: &[[f64; 7]], seen: &mut Seen) {
    // PRG-47: a look that fades in on a cell of a bar cuts there, today too, in the tick after its fader comes up.
    let cuts_in = |i: i32| {
        s.acts
            .iter()
            .any(|a| a.0 + 1 == i && matches!(a.1, Act::Up(n) if s.looks[n].fade_in > 0.0))
    };
    let cut = |i: i32| {
        s.acts.iter().any(|a| {
            a.0 == i
                && match a.1 {
                    Act::Up(n) => s.looks[n].fade_in == 0.0 || s.looks[n].fx.is_some(),
                    Act::Kill(_) => true,
                    _ => false,
                }
        })
    };
    let (mut jump, mut down, mut up, mut lighter, mut late) = (false, false, false, false, 0);
    for i in 1..out.len() {
        let t = i as f64 * TICK;
        for l in 0..7 {
            let step = out[i][l] - out[i - 1][l];
            if !cut(i as i32) && !p.hand[i] && !((l == 1 || l == 2) && cuts_in(i as i32)) {
                if step.abs() > 20.0 {
                    if !jump && seen.jump < 6 {
                        seen.jump_at += &format!(
                            " [seed {seed} tick {i} {}: {:.0} to {:.0}]",
                            NAMES[l],
                            out[i - 1][l],
                            out[i][l]
                        );
                    }
                    jump = true;
                    down |= step < 0.0;
                    up |= step > 0.0;
                }
                if step.abs() > seen.worst {
                    seen.worst = step.abs();
                    seen.worst_at = format!(
                        "seed {seed} tick {i} {}: {:.0} to {:.0}",
                        NAMES[l],
                        out[i - 1][l],
                        out[i][l]
                    );
                }
                let gone = s
                    .acts
                    .iter()
                    .any(|a| a.0 < i as i32 && matches!(a.1, Act::Release(_) | Act::Clear(_)));
                if step > 2.0 && p.live[i][l] < 0.5 && p.live[i - 1][l] < 0.5 && gone {
                    if !lighter && seen.lighter < 3 {
                        seen.lighter_at += &format!(
                            " [seed {seed} tick {i} {}: {:.0} to {:.0}]",
                            NAMES[l],
                            out[i - 1][l],
                            out[i][l]
                        );
                    }
                    lighter = true;
                }
            }
            // Highest of all, fully in, a level on each channel of this light, no effect about.
            let full = |n: usize| {
                let look = &s.looks[n];
                p.on[i][n].is_some_and(|o| look.cover(&o, t) >= 1.0)
                    && OF[l].iter().all(|&k| look.touches(k))
                    && if l == 1 || l == 2 {
                        look.values.iter().any(|v| v.0 == (901, 0))
                            && look.values.iter().any(|v| v.0 == (901, l as u16))
                    } else {
                        true
                    }
                    && !look.values.is_empty()
            };
            let above = |n: usize| {
                (0..s.looks.len()).all(|m| {
                    let o = &s.looks[m];
                    m == n
                        || !OF[l].iter().any(|&k| o.touches(k))
                        || (o.prio < s.looks[n].prio && o.fx.is_none())
                })
            };
            let ruled = (0..s.looks.len()).any(|n| s.looks[n].fx.is_none() && full(n) && above(n));
            if ruled && (out[i][l] - p.live[i][l]).abs() > 20.0 {
                if late == 0 && seen.late < 3 {
                    seen.late_at += &format!(
                        " [seed {seed} tick {i} {}: {:.0}, asked {:.0}]",
                        NAMES[l], out[i][l], p.live[i][l]
                    );
                }
                late += 1;
            }
        }
    }
    seen.shows += 1;
    seen.jump += u64::from(jump);
    seen.down += u64::from(down);
    seen.up += u64::from(up);
    seen.lighter += u64::from(lighter);
    seen.late += u64::from(late > 0);
    seen.late_ticks += late;
}

/// Per light of a show the first moment at which engine and model are more than 20 apart for a tenth of a second, by what came last.
fn differ(
    s: &Show,
    real: &[[f64; 7]],
    ours: &[[f64; 7]],
    kinds: &mut std::collections::BTreeMap<String, (u64, String)>,
    seed: u64,
) {
    for l in 0..7 {
        let far = |i: usize| (real[i][l] - ours[i][l]).abs() > 20.0;
        let Some(i) = (0..real.len() - 4).find(|&i| (i..i + 4).all(far)) else {
            continue;
        };
        let on = |n: usize| OF[l].iter().any(|&k| s.looks[n].touches(k));
        let acts = s.acts.iter().filter(|a| a.0 <= i as i32);
        let gone = |a: &Act| match *a {
            Act::Release(n) => on(n),
            Act::Clear(_) => (0..s.looks.len()).any(|n| s.looks[n].prio == PROG && on(n)),
            _ => false,
        };
        let goes = acts.clone().filter(|a| gone(&a.1)).count();
        let last = acts
            .filter(|a| {
                gone(&a.1) || matches!(a.1, Act::Up(n) | Act::Touch(n) | Act::Kill(n) if on(n))
            })
            .last();
        let what = match last.map(|a| a.1) {
            None => "before anything on this lamp",
            _ if goes == 0 => "before anything is let go",
            Some(Act::Up(_)) => "a look comes in while the lamp glides",
            Some(Act::Touch(_)) => "the hand takes it while the lamp glides",
            Some(Act::Kill(_)) => "what stood is cut while the lamp glides",
            Some(Act::Release(n)) if s.looks[n].fx.is_some() => {
                "a look or effect with a dip or relative effect is let go"
            }
            _ if goes == 1 => "one thing is let go",
            _ => "a second thing is let go",
        };
        let light = ["par, strip", "bar cell", "duo"][if l == 1 || l == 2 {
            1
        } else if l > 4 {
            2
        } else {
            0
        }];
        let at = kinds.entry(format!("{what} ({light})")).or_default();
        at.0 += 1;
        if at.0 <= 3 {
            at.1 += &format!(
                " [seed {seed} tick {i} {}: engine {:.0} model {:.0}]",
                NAMES[l], real[i][l], ours[i][l]
            );
        }
    }
}

fn print(name: &str, s: &Seen) {
    println!("{name:28} jump {:5} (down {}, up {}) worst {:.0} ({}) | lighter {} | late {} shows, {} ticks",
        s.jump, s.down, s.up, s.worst, s.worst_at, s.lighter, s.late, s.late_ticks);
    if !s.jump_at.is_empty() {
        println!("{:28} jump:{}", "", s.jump_at);
    }
    if !s.lighter_at.is_empty() {
        println!("{:28} lighter:{}", "", s.lighter_at);
    }
    if !s.late_at.is_empty() {
        println!("{:28} late:{}", "", s.late_at);
    }
}

pub const PLAIN: Rules = Rules {
    time: Time::Longest,
    over: false,
    bar: false,
    fault: Fault::None,
};
pub const OVER: Rules = Rules {
    over: true,
    ..PLAIN
};
pub const FULL: Rules = Rules {
    time: Time::Longest,
    over: true,
    bar: true,
    fault: Fault::None,
};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let kind = a.get(1).map_or("points", String::as_str);
    if kind == "points" {
        return points::all();
    }
    if kind == "seven" {
        return seven::all();
    }
    if a.get(1).is_some_and(|k| k.starts_with("designs")) {
        return designs_main(&a);
    }
    let n: u64 = a.get(2).map_or(500, |x| x.parse().unwrap());
    if kind == "show" {
        let has = |c: char| a[3].contains(c);
        let mut s = show(n, has('d'), has('h'), has('r'));
        if has('f') {
            designs::faders(&mut s, n);
        }
        if has('b') {
            blind(&mut s, n);
        }
        if has('B') {
            designs::blind(&mut s, n);
        }
        return points::one(
            &s,
            a[4].parse().unwrap(),
            a[5].parse().unwrap(),
            a[6].parse().unwrap(),
        );
    }
    let first: u64 = a.get(3).map_or(1, |x| x.parse().unwrap());
    let (hand, rich) = (kind.contains("hand"), kind.contains("rich"));
    let rules = [
        ("model, the bare rule", PLAIN),
        ("model, + comes in over", OVER),
        ("model, + bar", FULL),
        (
            "model, last one sets time",
            Rules {
                time: Time::Last,
                ..OVER
            },
        ),
        (
            "fault: from the full level",
            Rules {
                fault: Fault::FromFull,
                ..OVER
            },
        ),
        (
            "fault: forgets a glide",
            Rules {
                fault: Fault::Forget,
                ..OVER
            },
        ),
    ];
    let mut seen = vec![Seen::default(); rules.len() + 1];
    let (mut wrong, mut compared, mut wrong_at) = (0u64, 0u64, String::new());
    let mut kinds = std::collections::BTreeMap::new();
    let (mut order, mut together) = ([0u64; 2], 0u64);
    for seed in first..first + n {
        for dips in [false, true] {
            let mut s = show(seed, dips, hand, rich);
            if kind.contains("blind") {
                blind(&mut s, seed);
            }
            let real = on_engine(&s);
            let base = on_model(&s, PLAIN, false, false);
            // Until something is let go the model's merge has to be the engine's.
            let until = s
                .acts
                .iter()
                .filter(|a| matches!(a.1, Act::Release(_) | Act::Clear(_) | Act::Kill(_)))
                .map(|a| a.0)
                .min()
                .unwrap_or(0);
            for i in 0..until as usize {
                for l in 0..7 {
                    compared += 1;
                    if (real[i][l] - base.live[i][l]).abs() > 2.5 {
                        wrong += 1;
                        if wrong_at.len() < 400 {
                            wrong_at += &format!(
                                " [{seed} {dips} tick {i} {}: engine {:.0} model {:.0}]",
                                NAMES[l], real[i][l], base.live[i][l]
                            );
                        }
                    }
                }
            }
            measure(&s, seed, &base, &real, &mut seen[0]);
            for (k, (_, r)) in rules.iter().enumerate() {
                let p = on_model(&s, *r, false, false);
                if k == 1 {
                    differ(&s, &real, &p.out, &mut kinds, seed);
                }
                measure(&s, seed, &p, &p.out, &mut seen[k + 1]);
            }
            let many = (0..s.ticks).any(|i| {
                s.acts
                    .iter()
                    .filter(|a| a.0 == i && matches!(a.1, Act::Release(_) | Act::Clear(_)))
                    .count()
                    > 1
            });
            if many {
                together += 1;
                for (k, apart) in [false, true].into_iter().enumerate() {
                    let (x, y) = (
                        on_model(&s, OVER, apart, false),
                        on_model(&s, OVER, apart, true),
                    );
                    let far = x
                        .out
                        .iter()
                        .zip(&y.out)
                        .any(|(x, y)| x.iter().zip(y).any(|(x, y)| (x - y).abs() > 2.0));
                    order[k] += u64::from(far);
                }
            }
        }
    }
    println!("== {kind}: {} shows", seen[0].shows);
    println!("merge against the engine before the first letting go: {wrong} of {compared} lights differ{wrong_at}");
    print("engine of this branch", &seen[0]);
    for (s, (name, _)) in seen[1..].iter().zip(&rules) {
        print(name, s);
    }
    println!("lights on which engine and model (comes in over) part by more than 20:");
    for (k, (n, at)) in &kinds {
        println!("  {n:5} {k}{at}");
    }
    println!("order within a tick, {together} shows with several let go at once: as one moment {} differ, one after the other {}", order[0], order[1]);
}

/// `designs[-one][-hand][-rich][-faders][-blind] <shows> [first seed]`: the engine of the checkout and the simple design, the tick in which
/// something comes in counted too.
fn designs_main(a: &[String]) {
    use designs::{judge, simple, Fault, Tally};
    let kind = a[1].as_str();
    let n: u64 = a.get(2).map_or(500, |x| x.parse().unwrap());
    let first: u64 = a.get(3).map_or(1, |x| x.parse().unwrap());
    let (hand, rich) = (kind.contains("hand"), kind.contains("rich"));
    let names = [
        "engine of this checkout",
        "simple",
        "simple, switches gradual",
        "fault: from the full level",
        "fault: forgets what goes",
        "fault: the hand, elsewhere",
    ];
    let faults = [
        (Fault::None, false),
        (Fault::None, true),
        (Fault::FromFull, false),
        (Fault::Forget, false),
        (Fault::Elsewhere, false),
    ];
    let mut tally = vec![Tally::default(); names.len()];
    let (mut wrong, mut compared) = (0u64, 0u64);
    for seed in first..first + n {
        for dips in [false, true] {
            let mut s = show(seed, dips, hand, rich);
            if kind.contains("one") {
                // One priority and nothing that takes light away: plain HTP.
                if dips {
                    continue;
                }
                for l in s.looks.iter_mut().filter(|l| l.prio != PROG) {
                    l.prio = 1;
                    l.fx = None;
                }
            }
            if kind.contains("faders") {
                designs::faders(&mut s, seed);
            }
            if kind.contains("blind") {
                designs::blind(&mut s, seed);
            }
            let real = on_engine(&s);
            let base = on_model(&s, PLAIN, false, false);
            judge(&s, seed, &base.live, &base.on, &real, &mut tally[0]);
            for (k, f) in faults.iter().enumerate() {
                let out = simple(&s, f.0, f.1);
                if k == 0 {
                    // Until something is let go the simple design is the merge of the trial, which is the engine's.
                    let until = s
                        .acts
                        .iter()
                        .filter(|a| matches!(a.1, Act::Release(_) | Act::Clear(_) | Act::Leave(_)))
                        .map(|a| a.0)
                        .min()
                        .unwrap_or(0);
                    for i in 0..until as usize {
                        for l in 0..7 {
                            compared += 1;
                            wrong += u64::from((out[i][l] - base.live[i][l]).abs() > 0.01);
                        }
                    }
                }
                judge(&s, seed, &base.live, &base.on, &out, &mut tally[k + 1]);
            }
        }
    }
    println!("== {kind}: {} shows", tally[0].shows);
    println!("simple against the trial's merge before the first letting go: {wrong} of {compared} lights differ");
    for (t, name) in tally.iter().zip(names) {
        designs::print(name, t);
    }
}
