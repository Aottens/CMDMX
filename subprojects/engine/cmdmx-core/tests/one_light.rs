//! One light per lamp (`specs/modules/engine-merge.md`, ENG-28..33): priorities taking over and letting go.
//!
//! [`Model`] is `tests/models/one_light.py` in Rust: the light of one lamp by the one rule, tick by tick. Random
//! shows are played on the model and on the engine: the model has to pass the checks of ENG-31 and to fail them with
//! a fault built in, and the engine has to give the light of the model.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::{Engine, PlaybackSettingsChange, Source};
use cmdmx_core::playback::{
    ChaseOptions, Cue, CueNumber, FaderMode, Kind, Link, ListAction, LoopAction, Playback,
    Priority, Track, Values,
};
use cmdmx_core::scenario::{build_engine, Scenario};
use common::dmx;
use serde_json::{json, Value as Json};

/// Ticks per second.
const HZ: f32 = 40.0;
/// Ticks of a chase step at 120 BPM.
const STEP: u32 = 20;
/// The level of [`still`] at size 0.5 on nothing else.
const SHAPE: f32 = 0.5;
const PRIORITIES: [Priority; 5] = [
    Priority::Low,
    Priority::Normal,
    Priority::High,
    Priority::Programmer,
    Priority::VeryHigh,
];

fn time(tick: u32) -> f64 {
    f64::from(tick) / f64::from(HZ)
}

// ---- a random show ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Memory,
    List,
    Chase,
    /// A level in the programmer.
    Hand,
    /// A memory whose level comes from an effect; the cue stores none.
    Shape,
    /// An effect that dips; `level` is its size.
    Dip,
}

#[derive(Clone, Debug)]
struct Look {
    what: What,
    priority: usize,
    level: f32,
    fade_in: f32,
    release: f32,
    /// The later cues of a list: level and fade.
    cues: Vec<(f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
enum Act {
    On(usize),
    Off(usize),
    Go(usize),
    Fader(usize, f32),
    Flash(usize, bool),
    Unflash(usize),
}

struct Show {
    looks: Vec<Look>,
    acts: Vec<(u32, Act)>,
    end: u32,
}

struct Rng(u64);

impl Rng {
    fn to(&mut self, n: u64) -> u64 {
        self.0 = (self.0.wrapping_mul(6_364_136_223_846_793_005))
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn pick<V: Copy>(&mut self, of: &[V]) -> V {
        of[self.to(of.len() as u64) as usize]
    }

    /// A tick between two times.
    fn at(&mut self, from: f32, to: f32) -> u32 {
        (from * HZ) as u32 + self.to(((to - from) * HZ).max(1.0) as u64) as u32
    }
}

/// What a show has beside memories.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Plain,
    Lists,
    Chases,
    Hands,
    Faders,
    Flashes,
    Effects,
    All,
    /// All of it, every look at one priority.
    OnePriority,
}

const KINDS: [Of; 9] = [
    Of::Plain,
    Of::Lists,
    Of::Chases,
    Of::Hands,
    Of::Faders,
    Of::Flashes,
    Of::Effects,
    Of::All,
    Of::OnePriority,
];

fn random(of: Of, seed: u64) -> Show {
    let mut r = Rng(seed.wrapping_mul(7919).wrapping_add(of as u64 + 1));
    let has = |x: Of| of == x || matches!(of, Of::All | Of::OnePriority);
    let count = 2 + r.to(4) as usize;
    let mut looks: Vec<Look> = Vec::new();
    for i in 0..count {
        let priority = if of == Of::OnePriority {
            2
        } else {
            r.to(5) as usize
        };
        let hand = has(Of::Hands) && priority == 3 && looks.iter().all(|l| l.what != What::Hand);
        let what = if hand {
            What::Hand
        } else if has(Of::Chases) && i == 0 {
            What::Chase
        } else if has(Of::Lists) && r.to(5) < 3 {
            What::List
        } else if has(Of::Effects) && r.to(2) == 0 {
            r.pick(&[What::Shape, What::Dip])
        } else {
            What::Memory
        };
        let later = |r: &mut Rng| (r.pick(&[0.0, 0.4, 1.0]), r.pick(&[1.0, 2.0]));
        looks.push(Look {
            what,
            priority,
            level: match what {
                What::Shape => SHAPE,
                What::Dip => r.pick(&[0.3, 0.6, 1.0]),
                _ => r.pick(&[0.0, 0.3, 0.5, 0.8, 1.0]),
            },
            fade_in: r.pick(&[1.0, 2.0, 4.0]),
            release: r.pick(&[1.0, 2.0, 4.0]),
            cues: vec![later(&mut r), later(&mut r)],
        });
    }
    let mut acts = Vec::new();
    for (i, look) in looks.iter().enumerate() {
        let on = r.at(0.1, 4.0);
        let off = on + r.at(0.1, 6.0);
        acts.push((on, Act::On(i)));
        if look.what == What::List {
            for _ in 0..2 {
                acts.push((on + 1 + r.to(u64::from(off - on)) as u32, Act::Go(i)));
            }
        }
        acts.push((off, Act::Off(i)));
        if r.to(3) == 0 {
            let again = off + r.at(0.05, 3.0);
            acts.push((again, Act::On(i)));
            acts.push((again + r.at(0.1, 6.0), Act::Off(i)));
        }
        if has(Of::Faders) && look.what != What::Hand {
            for _ in 0..3 {
                let to = 0.05 + 0.95 * r.to(1000) as f32 / 1000.0;
                acts.push((r.at(0.0, 9.0), Act::Fader(i, to)));
            }
        }
    }
    if has(Of::Flashes) {
        let i = r.to(count as u64) as usize;
        if matches!(looks[i].what, What::Memory | What::List) {
            let at = r.at(0.5, 6.0);
            acts.push((at, Act::Flash(i, r.to(5) < 2)));
            acts.push((at + r.at(0.1, 1.5), Act::Unflash(i)));
        }
    }
    acts.sort_by_key(|a| a.0);
    let end = acts.last().map_or(0, |a| a.0) + 9 * HZ as u32;
    Show { looks, acts, end }
}

// ---- the model -------------------------------------------------------------------------------

/// A fault built into the model, that the checks have to find.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    None,
    /// The cover is at 1 at once.
    Hold,
    /// A fall starts from the full level.
    Full,
    /// What was let go is forgotten at once.
    Forgets,
}

#[derive(Clone, Default)]
struct Live {
    on: Option<u32>,
    /// The fade that runs: its start, time, and the level and cover it goes from.
    start: u32,
    fade: f32,
    from: (f32, f32),
    to: f32,
    next: usize,
    fader: f32,
    goal: f32,
    flash: bool,
    by_flash: bool,
    /// Its level and cover at the last tick.
    shown: (f32, f32),
}

struct Fall {
    priority: usize,
    hand: bool,
    from: (f32, f32),
    start: u32,
    time: f32,
}

impl Fall {
    fn now(&self, tick: u32) -> (f32, f32) {
        let left = (1.0 - (tick - self.start) as f32 / HZ / self.time).max(0.0);
        (self.from.0 * left, self.from.1 * left)
    }
}

/// The level and cover of what stands at one priority, and of what was let go at it.
type Part = (Vec<(f32, f32)>, Vec<(f32, f32)>);

struct Model<'a> {
    show: &'a Show,
    fault: Fault,
    live: Vec<Live>,
    falls: Vec<Fall>,
    /// The dips let go: priority, depth, start and time.
    dips: Vec<(usize, f32, u32, f32)>,
    swop: Option<usize>,
    /// The widest cover of each priority at the last tick, as if nothing were silenced.
    wide: [f32; 5],
}

/// One tick of a show.
#[derive(Clone, Copy, Default)]
struct Tick {
    light: f32,
    /// A cut was asked for: a step may be of any size.
    cut: bool,
    /// The level of a look that is fully in with nothing above it.
    full: Option<f32>,
}

impl<'a> Model<'a> {
    fn new(show: &'a Show, fault: Fault) -> Self {
        let live = Live {
            fader: 1.0,
            goal: 1.0,
            ..Live::default()
        };
        Model {
            show,
            fault,
            live: vec![live; show.looks.len()],
            falls: Vec::new(),
            dips: Vec::new(),
            swop: None,
            wide: [0.0; 5],
        }
    }

    fn play(show: &'a Show, fault: Fault) -> Vec<Tick> {
        let mut m = Model::new(show, fault);
        (0..=show.end).map(|k| m.tick(k)).collect()
    }

    /// Level and cover of the fade that runs, before the fader.
    fn path(&self, i: usize, k: u32) -> (f32, f32) {
        let l = &self.live[i];
        if l.on.is_none() {
            return (0.0, 0.0);
        }
        let p = if l.fade <= 0.0 {
            1.0
        } else {
            ((k - l.start) as f32 / HZ / l.fade).min(1.0)
        };
        let to = |from: f32, to: f32| from + (to - from) * p;
        (to(l.from.0, l.to), to(l.from.1, 1.0))
    }

    /// Level and cover of a look: both scaled by its fader.
    fn item(&self, i: usize, k: u32) -> (f32, f32) {
        let (l, look) = (&self.live[i], &self.show.looks[i]);
        let (mut level, cover) = self.path(i, k);
        if look.what == What::Chase && l.on.is_some_and(|on| (k - on) / STEP % 2 == 1) {
            level = 0.0;
        }
        let fader = if l.flash { 1.0 } else { l.fader };
        (level * fader, cover * fader)
    }

    /// Per priority, from the lowest: the looks that stand and those let go.
    fn parts(&self, k: u32, swop: bool) -> Vec<Part> {
        let owner = self.swop.filter(|_| swop);
        (0..5)
            .map(|p| {
                let stand = (self.show.looks.iter().enumerate())
                    .filter(|(i, l)| {
                        l.priority == p
                            && l.what != What::Dip
                            && self.live[*i].on.is_some()
                            && (l.what == What::Hand || owner.is_none_or(|o| o == *i))
                    })
                    .map(|(i, _)| self.item(i, k));
                let falls = (self.falls.iter())
                    .filter(|f| f.priority == p && (f.hand || owner.is_none()))
                    .map(|f| f.now(k));
                (stand.collect(), falls.collect())
            })
            .collect()
    }

    /// FX-106: what dips a priority: the deepest of its own or a higher one, also while it is let go (FX-108). A
    /// Swop stops the others'.
    fn dip(&self, p: usize, k: u32, swop: bool) -> f32 {
        let owner = self.swop.filter(|_| swop);
        let stand = (self.show.looks.iter().enumerate())
            .filter(|(i, l)| {
                l.what == What::Dip
                    && l.priority >= p
                    && self.live[*i].on.is_some()
                    && owner.is_none_or(|o| o == *i)
            })
            .map(|(i, l)| l.level * self.item(i, k).1);
        let falls = (self.dips.iter())
            .filter(|d| d.0 >= p && owner.is_none())
            .map(|&(_, depth, start, time)| {
                depth * (1.0 - (k - start) as f32 / HZ / time).max(0.0)
            });
        1.0 - stand.chain(falls).fold(0.0, f32::max)
    }

    /// The widest cover of a priority.
    fn widest(&self, (stand, falls): &Part) -> f32 {
        if self.fault == Fault::Hold && !stand.is_empty() {
            return 1.0;
        }
        (stand.iter().chain(falls)).map(|s| s.1).fold(0.0, f32::max)
    }

    fn fire(&mut self, i: usize, k: u32) {
        let look = &self.show.looks[i];
        let at_once = matches!(look.what, What::Hand | What::Chase);
        let cover = if look.what == What::Dip {
            0.0 // its fader is its depth; it covers nothing
        } else {
            self.wide[look.priority]
        };
        let l = &mut self.live[i];
        (l.on, l.start, l.next) = (Some(k), k, 0);
        l.fade = if at_once { 0.0 } else { look.fade_in };
        (l.from, l.to, l.shown) = ((0.0, cover), look.level, (0.0, 0.0));
    }

    fn let_go(&mut self, i: usize, k: u32) {
        let look = &self.show.looks[i];
        // What the last tick showed.
        let mut from = self.live[i].shown;
        if look.what == What::Dip {
            let depth = look.level * from.1;
            self.dips.push((look.priority, depth, k, look.release));
        } else {
            if self.fault == Fault::Full {
                from.0 = look.level;
            }
            if self.fault != Fault::Forgets {
                self.falls.push(Fall {
                    priority: look.priority,
                    hand: look.what == What::Hand,
                    from,
                    start: k,
                    time: look.release,
                });
            }
        }
        (self.live[i].on, self.live[i].flash) = (None, false);
        if self.swop == Some(i) {
            self.swop = None;
        }
    }

    fn act(&mut self, act: Act, k: u32) -> bool {
        let looks = &self.show.looks;
        let mut cut = false;
        match act {
            Act::On(i) => {
                if self.live[i].on.is_none() {
                    if looks[i].what == What::Hand {
                        self.falls.retain(|f| !f.hand); // PRG-20: a touch ends the Clear
                    }
                    self.fire(i, k);
                    cut = matches!(looks[i].what, What::Hand | What::Chase);
                }
                self.live[i].by_flash = false;
            }
            Act::Off(i) => {
                if self.live[i].on.is_some() {
                    cut = self.swop == Some(i);
                    self.let_go(i, k);
                }
            }
            Act::Go(i) => {
                let next = looks[i].cues.get(self.live[i].next).copied();
                if let (Some(_), Some((level, fade))) = (self.live[i].on, next) {
                    let from = self.path(i, k);
                    let l = &mut self.live[i];
                    l.next += 1;
                    // The value it has or goes to: its fade runs on.
                    if level != l.to {
                        (l.start, l.fade, l.from, l.to) = (k, fade, from, level);
                    }
                }
            }
            Act::Fader(i, to) => self.live[i].goal = to,
            Act::Flash(i, swop) => {
                // A list only when it is on: a Flash would leave it on.
                let on = self.live[i].on.is_some();
                if on || looks[i].what == What::Memory {
                    if !on {
                        self.fire(i, k);
                        self.live[i].by_flash = true;
                    }
                    if looks[i].what == What::Memory {
                        self.live[i].fade = 0.0; // PBK-26: it ends the fade in
                    }
                    self.live[i].flash = true;
                    self.swop = swop.then_some(i);
                    cut = true;
                }
            }
            Act::Unflash(i) => {
                if self.live[i].flash {
                    self.live[i].flash = false;
                    self.swop = None;
                    if self.live[i].by_flash {
                        self.live[i].on = None;
                    }
                    cut = true;
                }
            }
        }
        cut
    }

    fn tick(&mut self, k: u32) -> Tick {
        self.falls
            .retain(|f| f.now(k) != (0.0, 0.0) || f.start == k);
        // The step of a chase, also of one that is let go on it.
        let mut cut = (self.live.iter().zip(&self.show.looks)).any(|(l, look)| {
            look.what == What::Chase && l.on.is_some_and(|on| (k - on).is_multiple_of(STEP))
        });
        for (_, act) in (self.show.acts.iter()).filter(|a| a.0 == k) {
            cut |= self.act(*act, k);
        }
        for l in &mut self.live {
            // A hand on a fader: its whole way takes a second.
            l.fader += (l.goal - l.fader).clamp(-1.0 / HZ, 1.0 / HZ);
        }
        let parts = self.parts(k, true);
        let (mut light, mut full, mut over) = (0.0, None, 0.0_f32);
        for (p, part) in parts.iter().enumerate().rev() {
            let dip = self.dip(p, k, true);
            let levels = part.0.iter().chain(&part.1).map(|s| s.0 * dip);
            light += levels.fold(0.0, f32::max) * (1.0 - over);
            if over <= 1e-6 && part.0.iter().any(|s| s.1 >= 1.0) {
                full = Some(part.0.iter().map(|s| s.0 * dip).fold(0.0, f32::max));
            }
            over = 1.0 - (1.0 - over) * (1.0 - self.widest(part));
        }
        for (p, part) in self.parts(k, false).iter().enumerate() {
            self.wide[p] = self.widest(part);
        }
        for i in 0..self.live.len() {
            self.live[i].shown = self.item(i, k);
        }
        Tick { light, cut, full }
    }
}

/// ENG-31: what is wrong with the light of a show, if anything. What was a cut comes from the model.
fn wrong(model: &[Tick], light: &[f32]) -> Option<String> {
    let mut last = 0.0;
    for (k, (tick, &now)) in (0..).zip(model.iter().zip(light)) {
        // A chase step may come a tick apart.
        let cut = tick.cut || (k > 0 && model[k as usize - 1].cut);
        if !cut && (now - last).abs() > 24.0 / 255.0 {
            return Some(format!("tick {k}: a step from {last} to {now}"));
        }
        if !(-0.001..=1.001).contains(&now) {
            return Some(format!("tick {k}: {now}"));
        }
        if !cut && tick.full.is_some_and(|full| now < full - 0.012) {
            return Some(format!(
                "tick {k}: {now}, a look fully in at {:?}",
                tick.full
            ));
        }
        last = now;
    }
    (last > 0.001).then(|| format!("not dark at the end: {last}"))
}

/// How many of `n` random shows of a kind the model fails with `fault`.
fn failing(of: Of, n: u64, fault: Fault) -> usize {
    (0..n)
        .filter(|seed| {
            let show = random(of, *seed);
            let model = Model::play(&show, fault);
            let light: Vec<f32> = model.iter().map(|t| t.light).collect();
            wrong(&model, &light).is_some()
        })
        .count()
}

#[test]
fn eng_31_the_model_makes_no_jump_and_a_fault_built_in_is_found() {
    for of in KINDS {
        assert_eq!(failing(of, 100, Fault::None), 0, "{of:?}");
    }
    for fault in [Fault::Hold, Fault::Full, Fault::Forgets] {
        assert!(failing(Of::Plain, 500, fault) > 0, "{fault:?}");
    }
}

// ---- the engine ------------------------------------------------------------------------------

fn par() -> Engine {
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-31",
        "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
            "name": "m", "footprint": 1, "cells": [],
            "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
        "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 } ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    let change = PlaybackSettingsChange {
        go_guard: Some(0.0),
        ..Default::default()
    };
    e.set_playback_settings(&change).unwrap();
    e
}

/// A cue with an effect only: [`still`].
fn effect(blend: &str, size: f32, fade_in: f32) -> Cue {
    let look = json!({ "values": {}, "effects": still(blend, size) });
    let mut cue = (with_cues(&look, &[]).0.playback(1).unwrap().cues[0]).clone();
    cue.fade_in = fade_in;
    cue
}

fn at(level: f32) -> Values {
    let mut v = Values::new();
    (v.entry(201_u32.into()).or_default()).insert("Dimmer".to_string(), level.into());
    v
}

fn cue(n: f64, values: Values, fade_in: f32) -> Cue {
    Cue {
        number: CueNumber::new(n).unwrap(),
        fade_in,
        ..Cue::new(values)
    }
}

/// The light of the engine at every tick of the show.
fn play(show: &Show) -> Vec<f32> {
    let mut e = par();
    for (i, look) in show.looks.iter().enumerate() {
        let id = i as u32 + 1;
        let first = cue(1.0, at(look.level), look.fade_in);
        let (kind, cues) = match look.what {
            What::Hand => continue,
            What::Memory => (None, vec![first]),
            What::Shape => (None, vec![effect("Over", 0.5, look.fade_in)]),
            What::Dip => (None, vec![effect("Multiply", look.level, look.fade_in)]),
            What::List => {
                let later = look.cues.iter().zip([2.0, 3.0]);
                let later = later.map(|(&(level, fade), n)| cue(n, at(level), fade));
                (Some(Kind::Cues), [first].into_iter().chain(later).collect())
            }
            What::Chase => (Some(Kind::Chase), vec![first, cue(2.0, Values::new(), 0.0)]),
        };
        let new = Playback::new(id, 1, id as u16, Values::new());
        e.add_playback(Playback {
            priority: PRIORITIES[look.priority],
            kind: kind.unwrap_or(new.kind),
            release_time: Some(look.release),
            cues,
            ..new
        });
    }
    // The model says when a fader moves and what a Go or a Flash finds.
    let mut m = Model::new(show, Fault::None);
    let mut out = Vec::new();
    for k in 0..=show.end {
        let t = time(k);
        let mut on: Vec<bool> = m.live.iter().map(|l| l.on.is_some()).collect();
        for (_, act) in show.acts.iter().filter(|a| a.0 == k) {
            match *act {
                Act::On(i) => on[i] = true,
                Act::Off(i) => on[i] = false,
                _ => {}
            }
            match *act {
                Act::On(i) if show.looks[i].what == What::Hand => {
                    e.set_programmer_value(201, "Dimmer", show.looks[i].level)
                        .unwrap();
                }
                Act::On(i) => {
                    let id = i as u32 + 1;
                    e.set_fader(id, 0.0, t).unwrap();
                    e.set_fader(id, m.live[i].fader, t).unwrap();
                }
                Act::Off(i) if show.looks[i].what == What::Hand => {
                    e.clear_timed(show.looks[i].release, None).unwrap();
                }
                Act::Off(i) => {
                    let id = i as u32 + 1;
                    e.release_playback(id, t).unwrap();
                    e.set_flash(id, false, t).unwrap();
                    e.set_swop(id, false, t).unwrap();
                    // PBK-22: a fader that stays up is blocked, and a Flash would leave it on.
                    e.set_fader(id, 0.0, t).unwrap();
                }
                Act::Go(i) if m.live[i].on.is_some() && m.live[i].next < 2 => {
                    e.cuelist(Some(i as u32 + 1), ListAction::Go, t).unwrap();
                }
                Act::Flash(i, swop) => {
                    // A list only when it is on, as the model.
                    if on[i] || show.looks[i].what == What::Memory {
                        let id = i as u32 + 1;
                        if swop {
                            e.set_swop(id, true, t).unwrap();
                        } else {
                            e.set_flash(id, true, t).unwrap();
                        }
                    }
                }
                Act::Unflash(i) => {
                    e.set_flash(i as u32 + 1, false, t).unwrap();
                    e.set_swop(i as u32 + 1, false, t).unwrap();
                }
                Act::Go(_) | Act::Fader(..) => {}
            }
        }
        let before: Vec<f32> = m.live.iter().map(|l| l.fader).collect();
        m.tick(k);
        for (i, l) in m.live.iter().enumerate() {
            if l.on.is_some() && !l.by_flash && l.fader != before[i] {
                e.set_fader(i as u32 + 1, l.fader, t).unwrap();
            }
        }
        e.tick(t);
        out.push(f32::from(dmx(&e, 1)) / 255.0);
    }
    out
}

/// Random shows of a kind: no jump, and the light of the model.
fn engine_plays(of: Of, seeds: std::ops::Range<u64>) {
    let (n, mut bad) = (seeds.end - seeds.start, Vec::new());
    for seed in seeds {
        let show = random(of, seed);
        let model = Model::play(&show, Fault::None);
        let light = play(&show);
        let mut why = wrong(&model, &light);
        for (k, (m, &got)) in model.iter().zip(&light).enumerate() {
            let near = m.cut || (k > 0 && model[k - 1].cut);
            if why.is_none() && !near && (m.light - got).abs() > 3.0 / 255.0 {
                why = Some(format!("tick {k}: {got}, the model has {}", m.light));
            }
        }
        if let Some(why) = why {
            bad.push(format!(
                "seed {seed}: {why}\n{:#?}\n{:?}",
                show.looks, show.acts
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{of:?}: {} of {n} shows, the first: {}",
        bad.len(),
        bad[0]
    );
}

#[test]
fn eng_31_random_shows_make_no_jump_and_follow_the_rule() {
    let shows = std::env::var("ONE_LIGHT_SHOWS").map_or(100, |_| flat_shows());
    for of in KINDS {
        engine_plays(of, 0..shows);
    }
}

/// ENG-30: a playback let go while its own Swop, or that of another, is held.
#[test]
fn eng_30_a_letting_go_under_a_swop_goes_as_without_it() {
    engine_plays(Of::All, 1777..1778);
    for seed in [703, 766, 973, 982, 1370] {
        engine_plays(Of::OnePriority, seed..seed + 1);
    }
}

/// ENG-30: a chase whose last step is over goes by itself (CUE-80), in its own Swop or with another held below it.
#[test]
fn eng_30_a_chase_that_ends_in_its_own_swop_goes_without_a_dark_tick() {
    for (other, stays) in [(false, false), (true, false), (true, true)] {
        let mut r = Run::over(0.0);
        let mut chase = high(2, vec![cue(1.0, at(1.0), 0.0), cue(2.0, at(1.0), 0.0)]);
        chase.kind = Kind::Chase;
        chase.release_time = Some(1.0);
        chase.chase.bpm = 60.0;
        chase.chase.looping = LoopAction::Release;
        r.0.add_playback(chase);
        r.high(3, vec![cue(1.0, at(0.5), 0.0)]);
        r.fader(1.0, 3, 1.0);
        if other {
            r.at(1.5, |e| e.set_swop(3, true, 1.5).unwrap());
        }
        r.fader(2.0, 2, 1.0);
        r.at(2.0 + time(1), |e| e.set_swop(2, true, 2.0).unwrap());
        if other && !stays {
            r.at(2.5, |e| e.set_swop(3, false, 2.5).unwrap());
        }
        // Full until its end at 4 s; then its fall, or what the other Swop lets through.
        r.stays(4.0 - time(1), 0.98, 1.0);
        r.stays(4.25, if stays { 0.49 } else { 0.7 }, 1.0);
        r.is(5.5, 0.5);
    }
}

// ---- by hand ---------------------------------------------------------------------------------

/// An engine and the next tick.
struct Run(Engine, u32);

impl Run {
    /// A Normal look (playback 1) with the par at `level`, up from t = 0.
    fn over(level: f32) -> Run {
        let mut e = par();
        e.add_playback(Playback::new(1, 1, 1, at(level)));
        e.set_fader(1, 1.0, 0.0).unwrap();
        let mut r = Run(e, 0);
        r.to(0.5);
        r
    }

    fn high(&mut self, id: u32, cues: Vec<Cue>) {
        self.0.add_playback(high(id, cues));
    }

    fn to(&mut self, t: f64) {
        while time(self.1) <= t + 1e-9 {
            self.0.tick(time(self.1));
            self.1 += 1;
        }
    }

    /// Tick up to just before `t`, then `f`, then the tick at `t`.
    fn at(&mut self, t: f64, f: impl FnOnce(&mut Engine)) {
        self.to(t - time(1));
        f(&mut self.0);
        self.to(t);
    }

    fn fader(&mut self, t: f64, id: u32, level: f32) {
        self.at(t, |e| e.set_fader(id, level, t).unwrap());
    }

    fn go(&mut self, t: f64, id: u32) {
        self.at(t, |e| e.cuelist(Some(id), ListAction::Go, t).unwrap());
    }

    /// The par at `t` is `level` within 2 DMX steps.
    #[track_caller]
    fn is(&mut self, t: f64, level: f32) {
        self.to(t);
        let (got, want) = (dmx(&self.0, 1), level * 255.0);
        assert!(
            (f32::from(got) - want).abs() <= 2.0,
            "t {t}: {got}, wanted {want}"
        );
    }

    /// At every tick up to `t` the par is between `lo` and `hi`.
    #[track_caller]
    fn stays(&mut self, t: f64, lo: f32, hi: f32) {
        while time(self.1) <= t + 1e-9 {
            let now = time(self.1);
            self.to(now);
            let got = f32::from(dmx(&self.0, 1)) / 255.0;
            assert!(got >= lo - 0.01 && got <= hi + 0.01, "t {now}: {got}");
        }
    }
}

fn high(id: u32, cues: Vec<Cue>) -> Playback {
    Playback {
        priority: Priority::High,
        cues,
        ..Playback::new(id, 1, id as u16, Values::new())
    }
}

#[test]
fn eng_29_a_high_memory_glides_in_from_the_look_below() {
    for (level, half) in [(0.2, 0.6), (0.0, 0.5), (1.0, 1.0)] {
        let mut r = Run::over(1.0);
        r.high(2, vec![cue(1.0, at(level), 4.0)]);
        r.fader(1.0, 2, 1.0);
        r.is(1.0, 1.0);
        r.is(3.0, half);
        r.is(5.0, level);
        r.stays(6.0, level, level);
    }
}

#[test]
fn eng_29_in_its_delay_it_is_not_there_and_without_a_fade_it_cuts() {
    let mut r = Run::over(1.0);
    let mut late = cue(1.0, at(0.0), 2.0);
    late.delay = 1.0;
    r.high(2, vec![late]);
    r.high(3, vec![cue(1.0, at(0.2), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.stays(1.975, 1.0, 1.0);
    r.is(3.0, 0.5);
    r.is(4.0, 0.0);
    r.fader(5.0, 3, 1.0);
    r.is(5.0, 0.2);
}

#[test]
fn eng_29_the_fader_glides_between_the_look_below_and_its_own_level() {
    for mode in [FaderMode::Mode0, FaderMode::Mode2] {
        for (level, half) in [(0.2, 0.6), (0.0, 0.5), (1.0, 1.0)] {
            let mut r = Run::over(1.0);
            r.0.add_playback(Playback {
                fader_mode: mode,
                ..high(2, vec![cue(1.0, at(level), 0.0)])
            });
            r.fader(1.0, 2, 1.0);
            r.is(1.0, level);
            r.fader(2.0, 2, 0.5);
            r.is(2.0, half);
            r.fader(3.0, 2, 0.0);
            r.is(3.0, 1.0);
        }
    }
}

#[test]
fn eng_29_in_mode_1_the_fader_at_0_lets_go_over_the_fade_out() {
    let mut r = Run::over(1.0);
    let mut dark = cue(1.0, at(0.0), 0.0);
    dark.fade_out = Some(2.0);
    r.0.add_playback(Playback {
        fader_mode: FaderMode::Mode1,
        ..high(2, vec![dark])
    });
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 0.0);
    r.fader(2.0, 2, 0.0);
    r.is(3.0, 0.5);
    r.is(4.0, 1.0);
}

#[test]
fn eng_29_a_flash_and_a_swop_cover_at_once() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.2), 4.0)]);
    r.at(1.0, |e| e.set_flash(2, true, 1.0).unwrap());
    r.is(1.0, 0.2);
    r.at(2.0, |e| e.set_flash(2, false, 2.0).unwrap());
    r.is(2.0, 1.0);
    // What a Swop silences has neither level nor cover.
    r.high(3, vec![cue(1.0, at(0.0), 0.0)]);
    r.fader(3.0, 3, 1.0);
    r.is(3.0, 0.0);
    r.at(4.0, |e| e.set_swop(1, true, 4.0).unwrap());
    r.is(4.0, 1.0);
}

#[test]
fn eng_29_a_list_glides_in_and_go_halfway_goes_on_from_there() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.6), 4.0), cue(2.0, at(0.2), 2.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(2.975, 0.8);
    r.go(3.0, 2);
    r.is(3.0, 0.8);
    r.is(4.0, 0.5);
    r.is(5.0, 0.2);
    // Q1 at 50 % over 10 s, after 1 s Go to Q2 at 0 % in 0 s: at once.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.5), 10.0), cue(2.0, at(0.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(1.975, 0.95);
    r.go(2.0, 2);
    r.is(2.0, 0.0);
}

#[test]
fn eng_28_a_stored_zero_does_not_lengthen_its_cue() {
    // With one priority the timing is what it was: Q1 brings in only a 0, so what follows it does not wait.
    let mut r = Run(par(), 0);
    let mut next = cue(2.0, at(0.6), 0.0);
    next.link = Link::After { offset: 0.0 };
    r.0.add_playback(Playback {
        priority: Priority::Normal,
        ..high(1, vec![cue(1.0, at(0.0), 4.0), next])
    });
    r.fader(1.0, 1, 1.0);
    r.is(1.1, 0.6);
}

#[test]
fn eng_29_a_cue_or_step_without_the_par_goes_dark_and_keeps_it() {
    let mut r = Run::over(1.0);
    let mut without = cue(2.0, Values::new(), 2.0);
    without.track = Track::Block;
    r.high(2, vec![cue(1.0, at(0.8), 4.0), without]);
    r.fader(1.0, 2, 1.0);
    r.go(3.0, 2);
    r.is(3.0, 0.9);
    r.is(4.0, 0.45);
    r.stays(4.975, 0.0, 0.46);
    r.stays(6.0, 0.0, 0.01);
    // A chase whose second step has not got it.
    let mut r = Run::over(1.0);
    r.0.add_playback(Playback {
        kind: Kind::Chase,
        chase: ChaseOptions {
            bpm: 60.0,
            ..ChaseOptions::default()
        },
        ..high(
            2,
            vec![cue(1.0, at(0.6), 0.0), cue(2.0, Values::new(), 0.0)],
        )
    });
    r.fader(1.0, 2, 1.0);
    r.is(1.5, 0.6);
    r.is(2.5, 0.0);
    r.is(3.5, 0.6);
}

#[test]
fn eng_29_a_chase_takes_over_in_its_crossfade() {
    let mut r = Run::over(1.0);
    r.0.add_playback(Playback {
        kind: Kind::Chase,
        chase: ChaseOptions {
            bpm: 30.0,
            crossfade: 100.0,
            ..ChaseOptions::default()
        },
        ..high(2, vec![cue(1.0, at(0.0), 9.0), cue(2.0, at(0.0), 9.0)])
    });
    r.fader(1.0, 2, 1.0);
    r.is(2.0, 0.5);
    r.is(3.5, 0.0);
}

#[test]
fn eng_29_two_high_looks_changing_over_keep_the_look_below_hidden() {
    // One goes down at once by its fader, the other comes in on the cover it had.
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.high(3, vec![cue(1.0, at(0.0), 4.0)]);
    r.high(4, vec![cue(1.0, at(0.0), 4.0), cue(2.0, at(0.0), 0.0)]);
    r.fader(1.0, 2, 1.0);
    r.fader(2.0, 3, 1.0);
    r.fader(2.5, 2, 0.0);
    r.stays(7.0, 0.0, 0.0);
    r.fader(7.0, 4, 1.0);
    r.fader(7.5, 3, 0.0);
    r.stays(12.0, 0.0, 0.0);
}

#[test]
fn eng_28_three_priorities_stack_from_the_lowest_up() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 4.0)]);
    r.0.add_playback(Playback {
        priority: Priority::VeryHigh,
        ..high(3, vec![cue(1.0, at(1.0), 4.0)])
    });
    r.fader(1.0, 2, 1.0);
    r.fader(3.0, 3, 1.0);
    r.is(3.0, 0.5);
    r.is(5.0, 0.5); // High is at 0 with cover 1, VeryHigh halfway to full
    r.is(7.0, 1.0);
}

#[test]
fn eng_28_a_lamp_in_hand_covers_all_but_very_high() {
    let mut r = Run::over(1.0);
    r.at(1.0, |e| {
        e.set_programmer_value(201, "Dimmer", 0.0).unwrap();
    });
    r.is(1.0, 0.0);
    r.0.add_playback(Playback {
        priority: Priority::VeryHigh,
        ..high(2, vec![cue(1.0, at(0.6), 2.0)])
    });
    r.fader(2.0, 2, 1.0);
    r.is(3.0, 0.3);
    r.is(4.0, 0.6);
}

// ---- shapes, dips and cells ------------------------------------------------------------------

/// The par with a Normal look and High playbacks from id 2 on, each a cue as in a scenario file.
fn with_cues(below: &Json, above: &[&Json]) -> Run {
    let mut playbacks = vec![json!({ "id": 1, "cues": [ below ] })];
    for (id, cue) in (2..).zip(above) {
        playbacks.push(json!({ "id": id, "priority": "High", "cues": [ cue ] }));
    }
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-29",
        "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
            "name": "m", "footprint": 1, "cells": [],
            "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
        "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 } ],
        "playbacks": playbacks,
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    let mut r = Run(e, 0);
    r.to(0.5);
    r
}

thread_local! {
    /// The shapes of [`still`] drive more than intensity.
    static WIDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A sine on the Dimmer of the par that stands still (0 BPM).
fn still(blend: &str, size: f32) -> Json {
    // A dip drives nothing but intensity (FX-105).
    let wider = WIDER.get() && blend != "Multiply";
    let drives = if wider {
        json!(["Dimmer", "Pan"])
    } else {
        json!(["Dimmer"])
    };
    json!([ { "shape": { "Wave": "Sine" }, "attributes": drives, "members": ["201"], "blend": blend,
        "params": { "size": size, "bpm": 0.0, "mode": "Absolute" } } ])
}

fn light(r: &Run) -> f32 {
    f32::from(dmx(&r.0, 1)) / 255.0
}

#[test]
fn eng_29_a_shape_without_a_level_glides_in_with_its_playback() {
    let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let mut r = with_cues(&look, &[&shape]);
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 1.0);
    r.to(6.0);
    let end = light(&r);
    assert!(end < 0.8, "the shape is below the look: {end}");
    let mut r = with_cues(&look, &[&shape]);
    r.fader(1.0, 2, 1.0);
    r.is(3.0, (1.0 + end) / 2.0);
    r.to(6.0);
    r.fader(7.0, 2, 0.5);
    r.is(7.0, (1.0 + end) / 2.0);
}

#[test]
fn eng_29_a_shape_and_a_dark_look_changing_over_keep_the_look_below_hidden() {
    let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let dark = json!({ "values": { "201": { "Dimmer": 0.0 } }, "fade_in": 4.0 });
    for pair in [[&shape, &dark], [&dark, &shape]] {
        let mut r = with_cues(&look, &pair);
        r.fader(1.0, 2, 1.0);
        r.to(6.0);
        let shape_level = 0.5;
        r.fader(6.0, 3, 1.0);
        r.fader(6.5, 2, 0.0);
        r.stays(12.0, 0.0, shape_level);
    }
}

#[test]
fn eng_32_a_dip_acts_on_the_light_it_reaches() {
    let dipped =
        json!({ "values": { "201": { "Dimmer": 1.0 } }, "effects": still("Multiply", 0.5) });
    let dark = json!({ "values": { "201": { "Dimmer": 0.0 } }, "fade_in": 4.0 });
    let full = json!({ "values": { "201": { "Dimmer": 1.0 } }, "fade_in": 4.0 });
    let mut r = with_cues(&dipped, &[&dark, &full]);
    let before = light(&r);
    assert!((before - 0.5).abs() < 0.02, "{before}");
    r.fader(1.0, 2, 1.0);
    r.is(1.0, before);
    r.is(3.0, before / 2.0);
    r.is(5.0, 0.0);
    // A look above the dip is not dipped, what shows below it still is.
    let mut r = with_cues(&dipped, &[&dark, &full]);
    r.fader(1.0, 3, 1.0);
    r.is(3.0, 0.75);
    r.is(5.0, 1.0);
}

#[test]
fn eng_32_cells_with_a_channel_of_their_own_each_have_their_own_light() {
    let dimmer = |c: u8| json!({ "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c } ] });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-32",
        "profiles": { "bar": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
            "name": "m", "footprint": 2, "attributes": [], "cells": [ dimmer(1), dimmer(2) ] } ] } },
        "patch": [ { "id": 201, "profile": "bar", "universe": 1, "address": 1 } ],
        "playbacks": [
            { "id": 1, "cues": [ { "values": { "201.1": { "Dimmer": 1.0 }, "201.2": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "priority": "High",
              "cues": [ { "values": { "201.1": { "Dimmer": 0.0 } }, "fade_in": 4.0 } ] },
        ],
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    let mut r = Run(e, 0);
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 1.0);
    r.is(3.0, 0.5);
    assert_eq!(dmx(&r.0, 2), 255);
    r.is(5.0, 0.0);
    assert_eq!(dmx(&r.0, 2), 255);
}

#[test]
fn eng_32_explain_names_the_highest_priority_with_a_cover() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.2), 4.0)]);
    r.fader(1.0, 2, 1.0);
    r.is(3.0, 0.6);
    let all = r.0.explain(201).unwrap();
    let why = all.iter().find(|a| a.name == "Dimmer").unwrap();
    let is =
        |source: &Source, id: u32| matches!(source, Source::Playback { id: n, .. } if *n == id);
    assert!(is(&why.base.source, 2), "{:?}", why.base);
    assert!(
        why.others.iter().any(|o| is(&o.source, 1)),
        "{:?}",
        why.others
    );
}

// ---- letting go ------------------------------------------------------------------------------

impl Run {
    fn release(&mut self, t: f64, ids: &[u32]) {
        self.at(t, |e| {
            for &id in ids {
                e.release_playback(id, t).unwrap();
            }
        });
    }
}

/// A Normal look at `below` and a High one at `level` of `kind`, both all the way in at t = 1.
fn both_in(below: f32, level: f32, kind: Option<Kind>) -> Run {
    let mut r = Run::over(below);
    let mut cues = vec![cue(1.0, at(level), 0.0)];
    if kind.is_some() {
        cues.push(cue(2.0, at(level), 0.0));
    }
    let new = high(2, cues);
    r.0.add_playback(Playback {
        kind: kind.unwrap_or(new.kind),
        ..new
    });
    r.fader(1.0, 2, 1.0);
    r.is(1.0, level);
    r
}

#[test]
fn eng_30_a_release_glides_to_the_look_below() {
    for kind in [None, Some(Kind::Cues), Some(Kind::Chase)] {
        for level in [0.0, 0.2, 1.0] {
            let mut r = both_in(1.0, level, kind);
            r.release(2.0, &[2]); // 2 s, the default
            r.is(2.5, level + (1.0 - level) * 0.25);
            r.is(3.0, (level + 1.0) / 2.0);
            r.is(4.0, 1.0);
            r.stays(5.0, 1.0, 1.0);
        }
    }
}

#[test]
fn eng_30_a_release_halfway_the_fade_in_or_the_fader_goes_back_from_there() {
    let mut r = Run::over(1.0);
    r.high(2, vec![cue(1.0, at(0.0), 4.0)]);
    r.fader(1.0, 2, 1.0);
    r.release(3.0, &[2]);
    r.is(3.0, 0.5);
    r.is(4.0, 0.75);
    r.is(5.0, 1.0);
    let mut r = both_in(1.0, 0.0, None);
    r.fader(1.5, 2, 0.5);
    r.release(2.0, &[2]);
    r.is(2.0, 0.5);
    r.is(3.0, 0.75);
    // A list with its fader at 0 is still on; it leaves nothing behind.
    let mut r = both_in(1.0, 0.0, Some(Kind::Cues));
    r.fader(1.5, 2, 0.0);
    r.release(2.0, &[2]);
    r.stays(5.0, 1.0, 1.0);
}

#[test]
fn eng_30_looks_let_go_together_each_go_by_themselves() {
    let mut r = both_in(1.0, 1.0, None);
    r.release(2.0, &[1, 2]);
    for (t, level) in [(2.5, 0.9375), (3.0, 0.75), (3.5, 0.4375), (4.0, 0.0)] {
        r.is(t, level);
    }
    // The High one 1 s before a Normal look at 50 %.
    let mut r = both_in(0.5, 1.0, None);
    r.release(2.0, &[2]);
    r.release(3.0, &[1]);
    r.is(3.0, 0.75);
    r.is(4.0, 0.25);
    r.is(5.0, 0.0);
    // Hidden light shows as what lies over it goes (accepted by the owner, 2026-12-31).
    let mut r = both_in(1.0, 0.0, None);
    r.release(2.0, &[1, 2]);
    for (t, level) in [(2.5, 0.1875), (3.0, 0.25), (3.5, 0.1875), (4.0, 0.0)] {
        r.is(t, level);
    }
}

#[test]
fn eng_30_a_swop_silences_what_goes_and_the_fall_runs_on() {
    let mut r = both_in(1.0, 0.0, None);
    r.0.add_playback(Playback::new(3, 1, 3, at(0.0)));
    r.at(2.0, |e| e.set_swop(3, true, 2.0).unwrap());
    r.release(2.25, &[1, 2]);
    r.stays(2.45, 0.0, 0.0);
    r.at(2.5, |e| e.set_swop(3, false, 2.5).unwrap());
    // As without the Swop: an eighth on its way.
    r.is(2.5, 0.125 * 0.875);
    r.is(3.25, 0.25);
    r.is(4.25, 0.0);
}

/// Looks on the par: priority, level, fade in, release.
fn looks(of: &[(Priority, f32, f32, f32)]) -> Run {
    let mut e = par();
    for (i, &(priority, level, fade_in, release)) in of.iter().enumerate() {
        let id = i as u32 + 1;
        e.add_playback(Playback {
            priority,
            release_time: Some(release),
            cues: vec![cue(1.0, at(level), fade_in)],
            ..Playback::new(id, 1, id as u16, Values::new())
        });
    }
    Run(e, 0)
}

/// The situations of `docs/research/letting-go-simple.md`, section B; the first letting go is at 1 s.
#[test]
fn eng_30_situation_1_a_look_let_go_over_another() {
    let mut r = looks(&[
        (Priority::Normal, 0.4, 0.0, 2.0),
        (Priority::Normal, 1.0, 0.0, 10.0),
    ]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.0.set_fader(2, 1.0, 0.0).unwrap();
    r.release(1.0, &[2]);
    // Of one priority: the highest counts.
    for (t, level) in [(1.0, 1.0), (3.5, 0.75), (6.0, 0.5), (8.0, 0.4), (11.0, 0.4)] {
        r.is(t, level);
    }
    let mut r = looks(&[
        (Priority::Normal, 0.4, 0.0, 2.0),
        (Priority::High, 0.2, 0.0, 10.0),
    ]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.0.set_fader(2, 1.0, 0.0).unwrap();
    r.release(1.0, &[2]);
    for (t, level) in [
        (1.0, 0.2),
        (3.0, 0.24),
        (6.0, 0.3),
        (9.0, 0.36),
        (11.0, 0.4),
    ] {
        r.is(t, level);
    }
}

#[test]
fn eng_30_situation_2_the_look_below_goes_too() {
    let mut r = looks(&[
        (Priority::Normal, 0.4, 0.0, 2.0),
        (Priority::High, 0.2, 0.0, 10.0),
    ]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.0.set_fader(2, 1.0, 0.0).unwrap();
    r.release(1.0, &[2]);
    r.release(6.0, &[1]);
    for (t, level) in [
        (6.0, 0.3),
        (6.5, 0.255),
        (7.0, 0.2),
        (7.5, 0.135),
        (8.0, 0.06),
        (9.0, 0.04),
    ] {
        r.is(t, level);
    }
    r.is(11.0, 0.0);
}

#[test]
fn eng_30_situation_3_a_look_comes_in_during_a_release() {
    let at_3_s = |priority, level, fade_in| {
        let mut r = looks(&[
            (Priority::Normal, 1.0, 0.0, 10.0),
            (priority, level, fade_in, 2.0),
        ]);
        r.0.set_fader(1, 1.0, 0.0).unwrap();
        r.release(1.0, &[1]);
        r.fader(4.0, 2, 1.0);
        r
    };
    let checks: [(_, _, _, &[(f64, f32)]); 4] = [
        (
            Priority::Normal,
            1.0,
            4.0,
            &[(4.0, 0.7), (6.0, 0.5), (7.0, 0.75), (8.0, 1.0)],
        ),
        (
            Priority::High,
            1.0,
            4.0,
            &[(4.0, 0.7), (5.0, 0.7), (6.0, 0.75), (7.0, 0.85), (8.0, 1.0)],
        ),
        (
            Priority::High,
            0.2,
            2.0,
            &[
                (4.0, 0.7),
                (4.5, 0.5375),
                (5.0, 0.4),
                (6.0, 0.2),
                (9.0, 0.2),
            ],
        ),
        (
            Priority::High,
            0.0,
            0.0,
            &[(3.9, 0.71), (4.0, 0.0), (6.0, 0.0)],
        ),
    ];
    for (priority, level, fade_in, light) in checks {
        let mut r = at_3_s(priority, level, fade_in);
        for &(t, level) in light {
            if t < 4.0 {
                continue;
            }
            r.is(t, level);
        }
    }
}

#[test]
fn eng_30_situation_4_the_hand_lets_the_lamp_go_back_into_the_release() {
    let mut r = looks(&[(Priority::Normal, 1.0, 0.0, 10.0)]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.release(1.0, &[1]);
    r.at(4.0, |e| {
        e.set_programmer_value(201, "Dimmer", 0.1).unwrap();
    });
    r.stays(7.4, 0.1, 0.1);
    r.at(7.5, |e| {
        e.clear_timed(0.0, None).unwrap();
    });
    r.is(7.6, 0.34);
    r.is(9.0, 0.2);
    r.is(11.0, 0.0);
}

#[test]
fn eng_30_situation_8_a_dark_look_at_once_over_one_that_takes_longer() {
    let mut r = looks(&[
        (Priority::Normal, 1.0, 0.0, 5.0),
        (Priority::High, 0.0, 0.0, 0.0),
    ]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.0.set_fader(2, 1.0, 0.0).unwrap();
    r.release(1.0, &[1, 2]);
    r.is(1.1, 0.98);
    r.is(3.5, 0.5);
    r.is(6.0, 0.0);
}

/// ENG-30: fired again it is a look beside its own fall, and an edit does not touch what goes.
#[test]
fn eng_30_fired_again_or_edited_meanwhile_the_fall_runs_on() {
    let mut r = looks(&[(Priority::Normal, 1.0, 2.0, 4.0)]);
    r.0.set_fader(1, 1.0, 0.0).unwrap();
    r.to(2.5);
    r.release(3.0, &[1]);
    r.at(3.5, |e| {
        let mut p = e.playback(1).unwrap().clone();
        p.cues[0].values = at(0.2);
        e.add_playback(p);
        e.set_fader(1, 0.0, 3.5).unwrap();
    });
    r.is(4.0, 0.75);
    r.fader(4.0 + time(1), 1, 1.0);
    r.is(5.0, 0.5);
    r.is(6.5, 0.2);
    r.is(8.0, 0.2);
}

#[test]
fn eng_30_a_playback_group_lets_go_the_same_way() {
    // Another High look of the group, on another fixture's behalf: it holds nothing on the par.
    let mut r = Run::over(1.0);
    for (id, values) in [(2, at(0.0)), (3, Values::new())] {
        r.0.add_playback(Playback {
            group: Some(1),
            fader_mode: FaderMode::Mode1,
            cues: vec![Cue {
                fade_out: Some(2.0),
                ..cue(1.0, values, 0.0)
            }],
            ..high(id, Vec::new())
        });
    }
    r.fader(1.0, 2, 1.0);
    r.is(1.0, 0.0);
    r.fader(2.0, 3, 1.0);
    r.is(3.0, 0.5);
    r.is(4.0, 1.0);
}

#[test]
fn eng_30_a_low_look_fired_meanwhile_comes_in_as_the_high_one_leaves() {
    let mut r = Run::over(0.0);
    r.high(2, vec![cue(1.0, at(0.0), 0.0)]);
    r.0.add_playback(Playback::new(3, 1, 3, at(1.0)));
    r.fader(1.0, 2, 1.0);
    r.release(2.0, &[2]);
    r.fader(2.5, 3, 1.0);
    r.is(2.5, 0.25);
    r.is(3.0, 0.5);
    r.is(4.0, 1.0);
}

#[test]
fn eng_30_a_shape_without_a_level_glides_back_too() {
    let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let shape = json!({ "values": {}, "effects": still("Over", 0.5) });
    for list in [false, true] {
        let mut r = with_cues(&look, &[&shape]);
        if list {
            let p = r.0.playback(2).unwrap().clone();
            r.0.add_playback(Playback {
                kind: Kind::Cues,
                ..p
            });
        }
        r.fader(1.0, 2, 1.0);
        r.to(1.5);
        let level = light(&r);
        assert!(level < 0.8, "the shape is below the look: {level}");
        r.release(2.0, &[2]);
        r.is(3.0, (1.0 + level) / 2.0);
        r.is(4.0, 1.0);
    }
}

#[test]
fn eng_10_a_timed_clear_glides_from_the_hand_to_the_look_below() {
    for (below, hand) in [(1.0, 0.0), (0.5, 1.0), (0.5, 0.0), (0.0, 1.0)] {
        let mut r = Run::over(below);
        r.at(1.0, |e| {
            e.set_programmer_value(201, "Dimmer", hand).unwrap();
        });
        r.is(1.5, hand);
        r.at(2.0, |e| {
            e.clear_timed(2.0, None).unwrap();
        });
        r.is(2.0, hand);
        r.is(3.0, (hand + below) / 2.0);
        r.is(4.0, below);
        r.stays(5.0, below, below);
    }
}

#[test]
fn eng_10_a_second_clear_lets_go_of_what_the_first_left() {
    // The hand takes the lamp again within its Clear: a touch ends that, so the next Clear starts from the hand.
    let mut r = Run::over(0.5);
    for (t, level) in [(1.0, 1.0), (3.0, 0.2)] {
        r.at(t, |e| {
            e.set_programmer_value(201, "Dimmer", level).unwrap();
        });
        r.is(t, level);
        r.at(t + 1.0, |e| {
            e.clear_timed(2.0, None).unwrap();
        });
    }
    r.is(4.0, 0.2);
    r.is(5.0, 0.35);
    r.is(6.0, 0.5);
}

#[test]
fn eng_32_a_dip_is_let_go_evenly_and_dips_a_look_on_its_way_out() {
    let look = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let dip = json!({ "values": {}, "effects": still("Multiply", 1.0) });
    let mut r = with_cues(&look, &[&dip]);
    r.fader(1.0, 2, 1.0);
    r.to(1.5);
    let dipped = light(&r);
    r.release(2.0, &[2]);
    r.is(3.0, (1.0 + dipped) / 2.0);
    r.is(4.0, 1.0);
    let mut r = with_cues(&look, &[&dip]);
    r.fader(1.0, 2, 1.0);
    r.release(2.0, &[1, 2]);
    // Half the look under half the dip.
    r.is(3.0, 0.5 * (1.0 + dipped) / 2.0);
    r.is(4.0, 0.0);
}

/// FIX-302: a look with a relative Dimmer effect goes under one of higher priority that goes too.
#[test]
fn eng_30_a_relative_effect_goes_with_its_look_without_a_step() {
    for size in [0.3, 1.0] {
        let mut look =
            json!({ "values": { "201": { "Dimmer": 1.0 } }, "effects": still("Over", size) });
        look["effects"][0]["params"]["mode"] = json!("Relative");
        let top = json!({ "values": { "201": { "Dimmer": 0.2 } } });
        let mut r = with_cues(&look, &[&top]);
        r.fader(1.0, 2, 1.0);
        r.release(2.0, &[2]);
        r.release(3.0, &[1]);
        let mut last = light(&r);
        while time(r.1) < 6.0 {
            let t = time(r.1);
            r.to(t);
            let now = light(&r);
            assert!(
                (now - last).abs() < 24.0 / 255.0,
                "size {size}, {t}: {last} to {now}"
            );
            last = now;
        }
        assert!(last < 0.001);
    }
}

// ---- changing over: what was covered at that moment ---------------------------------------------

/// Two pars and a bar of two cells, each cell with a Dimmer channel of its own; the playbacks as in a scenario file.
fn rig(playbacks: &Json) -> Run {
    let dimmer = |c: u8| json!({ "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": c } ] });
    let profile = |mode: Json| json!({ "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ mode ] });
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "ENG-29",
        "profiles": {
            "par": profile(json!({ "name": "m", "footprint": 1, "cells": [],
                "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] })),
            "bar": profile(json!({ "name": "m", "footprint": 2, "attributes": [],
                "cells": [ dimmer(1), dimmer(2) ] })),
        },
        "patch": [
            { "id": 201, "profile": "par", "universe": 1, "address": 1 },
            { "id": 202, "profile": "par", "universe": 1, "address": 2 },
            { "id": 301, "profile": "bar", "universe": 1, "address": 11 },
        ],
        "playbacks": playbacks,
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    let mut r = Run(e, 0);
    r.to(0.5);
    r
}

#[test]
fn eng_29_a_shape_in_a_later_cue_starts_from_what_is_covered_then() {
    let full = json!({ "values": { "201": { "Dimmer": 1.0 } } });
    let mut r = rig(&json!([
        { "id": 1, "cues": [ full ] },
        { "id": 2, "priority": "High", "cues": [ full ] },
        { "id": 3, "priority": "High", "kind": "Cues", "cues": [
            { "values": { "202": { "Dimmer": 1.0 } } },
            { "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 } ] },
    ]));
    r.fader(1.0, 2, 1.0);
    r.fader(1.5, 3, 1.0);
    r.fader(2.0, 2, 0.0);
    r.is(2.5, 1.0);
    r.go(3.0, 3);
    r.is(3.0, 1.0);
    r.is(5.0, 0.75);
    r.is(7.0, 0.5);
}

#[test]
fn eng_29_a_list_at_half_fader_goes_from_a_shape_to_a_level_and_back_without_a_step() {
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let level = json!({ "values": { "201": { "Dimmer": 0.5 } }, "fade_in": 4.0 });
    let mut triangle = still("Over", 0.5);
    triangle[0]["shape"] = json!({ "Wave": "Triangle" });
    let other = json!({ "values": {}, "effects": triangle, "fade_in": 4.0 });
    for next in [&level, &other] {
        let mut r = rig(&json!([
            { "id": 1, "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "priority": "High", "kind": "Cues", "cues": [ shape, next ] },
        ]));
        r.fader(1.0, 2, 0.5);
        r.is(6.0, 0.75); // half of 50 %, and half of the look below
        r.go(7.0, 2);
        let mut last = 0.75;
        while time(r.1) <= 13.0 {
            let now = time(r.1);
            r.to(now);
            let got = light(&r);
            assert!((got - last).abs() < 0.03, "t {now}: {last} to {got}");
            assert!(got < 0.78, "t {now}: the look below shows, {got}");
            last = got;
        }
    }
}

#[test]
fn fx_26_the_first_cue_of_a_list_fades_its_effect_in() {
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    // On an empty stage from 0, over a look below from what it shows.
    for (below, half) in [(0.0, 0.25), (1.0, 0.75)] {
        let mut r = rig(&json!([
            { "id": 1, "cues": [ { "values": { "201": { "Dimmer": below } } } ] },
            { "id": 2, "priority": "High", "kind": "Cues", "cues": [ shape, shape ] },
        ]));
        r.fader(1.0, 2, 1.0);
        r.is(1.0, below);
        r.is(3.0, half);
        r.is(5.0, 0.5);
        // The next cue holds the same effect: nothing moves.
        r.go(6.0, 2);
        r.stays(9.0, 0.5, 0.5);
    }
}

#[test]
fn eng_29_a_fixed_shape_in_a_list_comes_and_goes_with_its_cue() {
    // *Shape size* `Fixed` leaves out the fader, not the fades of the cue.
    let shape = json!({ "values": {}, "effects": still("Over", 0.5), "fade_in": 4.0 });
    let other = |fade: f32| json!({ "values": { "202": { "Dimmer": 1.0 } }, "fade_in": fade });
    let mut r = rig(&json!([
        { "id": 1, "cues": [ { "values": { "201": { "Dimmer": 1.0 } } } ] },
        { "id": 2, "priority": "High", "kind": "Cues",
          "cues": [ other(0.0), shape, other(4.0) ] },
    ]));
    let mut list = r.0.playback(2).unwrap().clone();
    list.shape_size = cmdmx_core::playback::ShapeSize::Fixed;
    list.list.tracking = false;
    r.0.add_playback(list);
    r.fader(1.0, 2, 1.0);
    r.is(1.5, 1.0);
    r.go(2.0, 2);
    r.is(2.0, 1.0);
    r.is(4.0, 0.75);
    r.is(6.0, 0.5);
    r.go(7.0, 2);
    r.is(9.0, 0.75);
    r.is(11.0, 1.0);
}

#[test]
fn eng_29_a_cell_that_waits_for_its_turn_starts_from_its_own_cover() {
    // List 2 has the bar's fixture in, and its cell 2 still waits; what takes over glides that cell from the look below.
    let bar = |cell: bool| match cell {
        true => json!({ "301": { "Dimmer": 0.0 }, "301.2": { "Dimmer": 0.0 } }),
        false => json!({ "301": { "Dimmer": 0.0 } }),
    };
    let next = |cell: bool| json!({ "values": bar(cell), "fade_in": 4.0 });
    let list = |cell: bool| json!({ "id": 3, "priority": "High", "kind": "Cues", "cues": [ next(cell), { "values": {} } ] });
    let memory = |cell: bool| json!({ "id": 3, "priority": "High", "cues": [ next(cell) ] });
    for (what, third) in [
        ("memory", memory(false)),
        ("memory with the cell", memory(true)),
        ("list", list(false)),
        ("list with the cell", list(true)),
    ] {
        let mut r = rig(&json!([
            { "id": 1, "cues": [ { "values": { "301": { "Dimmer": 0.7 } } } ] },
            { "id": 2, "priority": "High", "kind": "Cues", "cues": [ {
                "values": { "201": { "Dimmer": 1.0 }, "202": { "Dimmer": 1.0 },
                    "301": { "Dimmer": 0.0 }, "301.2": { "Dimmer": 1.0 } },
                "fade_in": 2.0, "overlap": 0.0 }, { "values": {} } ] },
            third,
        ]));
        r.fader(1.0, 2, 1.0);
        r.to(3.5);
        assert_eq!((dmx(&r.0, 11), dmx(&r.0, 12)), (0, 179), "{what}");
        r.fader(3.5, 3, 1.0);
        let mut last = 179;
        for k in 0..60 {
            r.to(3.5 + time(k));
            let now = dmx(&r.0, 12);
            assert!(now.abs_diff(last) <= 6, "{what}, tick {k}: {last} to {now}");
            assert_eq!(dmx(&r.0, 11), 0, "{what}, tick {k}: cell 1 stays covered");
            last = now;
        }
    }
}

#[test]
fn eng_29_a_cell_that_was_in_play_once_takes_its_fixtures_cover() {
    let mut r = rig(&json!([
        { "id": 1, "cues": [ { "values": { "301": { "Dimmer": 1.0 } } } ] },
        { "id": 2, "priority": "High", "cues": [ { "values": { "301": { "Dimmer": 0.0 } } } ] },
        { "id": 3, "priority": "High", "kind": "Cues", "cues": [
            { "values": { "301.1": { "Dimmer": 0.0 } }, "fade_in": 4.0 },
            { "values": { "301.1": { "Dimmer": 0.0 } } } ] },
    ]));
    r.at(1.0, |e| {
        e.set_item_value(cmdmx_core::programmer::Item::cell(301, 1), "Dimmer", 0.5)
            .unwrap();
    });
    r.at(1.5, Engine::clear);
    r.fader(2.0, 2, 1.0);
    r.to(2.5);
    assert_eq!(dmx(&r.0, 11), 0);
    r.fader(3.0, 3, 1.0);
    r.fader(3.5, 2, 0.0);
    for k in 0..200 {
        r.to(3.5 + time(k));
        assert_eq!(dmx(&r.0, 11), 0, "tick {k} after the first look went");
    }
    assert_eq!(dmx(&r.0, 12), 255);
}

#[test]
fn eng_28_a_timed_clear_beside_a_dip_lies_under_a_half_open_very_high() {
    let mut r = rig(&json!([
        { "id": 1, "cues": [ { "values": {}, "effects": still("Multiply", 1.0) } ] },
        { "id": 2, "priority": "VeryHigh", "cues": [ { "values": { "201": { "Dimmer": 0.0 } } } ] },
    ]));
    r.at(1.0, |e| {
        e.set_programmer_value(201, "Dimmer", 1.0).unwrap();
    });
    r.fader(2.0, 2, 0.3);
    r.is(2.5, 0.7);
    r.at(3.0, |e| {
        e.clear_timed(10.0, None).unwrap();
    });
    r.is(3.025, 0.7);
    r.is(8.0, 0.35);
}

/// FIX-290: from one shape to another at the same level, whatever the two times are and also on the way.
#[test]
fn fx_26_a_crossfade_of_two_shapes_makes_no_step() {
    let mut triangle = still("Over", 0.5);
    triangle[0]["shape"] = json!({ "Wave": "Triangle" });
    for (fade_in, fade_out) in [(4.0, 1.0), (1.0, 4.0), (4.0, 0.0), (4.0, 4.0)] {
        let look = |effects: &Json| json!({ "values": {}, "effects": effects, "fade_in": fade_in, "fade_out": fade_out });
        let (a, b) = (look(&still("Over", 0.5)), look(&triangle));
        let empty = json!({ "values": { "202": { "Dimmer": 1.0 } } });
        let mut r = rig(&json!([
            { "id": 1, "cues": [ { "values": { "202": { "Dimmer": 1.0 } } } ] },
            { "id": 2, "kind": "Cues", "cues": [ empty, a, b, a ] },
        ]));
        r.fader(0.6, 2, 1.0);
        r.go(1.0, 2);
        r.to(6.0);
        r.go(6.0, 2);
        r.stays(7.5, 0.5, 0.5);
        r.go(7.5, 2); // on the way
        r.stays(16.0, 0.5, 0.5);
    }
}

#[test]
fn eng_29_a_list_cue_with_a_level_and_a_shape_covers_as_far_as_the_shape_is_in() {
    let below = json!({ "values": { "201": { "Dimmer": 0.5 }, "202": { "Dimmer": 0.5 } } });
    for stored in [1.0, 0.5] {
        let mut shape = still("Over", 0.5);
        shape[0]["members"] = json!(["202"]);
        let both = |overlap: f32| {
            json!({ "values": { "201": { "Dimmer": 0.5 }, "202": { "Dimmer": stored } },
            "effects": shape, "fade_in": 4.0, "overlap": overlap })
        };
        // In the first cue, in a later one, in a later one while the lamp waits for its turn, and stopped halfway.
        for (case, overlap) in [(0, 100.0), (1, 100.0), (1, 0.0), (2, 100.0)] {
            if stored == 1.0 && overlap > 0.0 {
                continue; // on its way the light passes the stored level
            }
            let empty = json!({ "values": {} });
            let cues = match case {
                0 => json!([both(overlap), empty]),
                _ => json!([empty, both(overlap)]),
            };
            let mut r = rig(&json!([
                { "id": 1, "cues": [ below ] },
                { "id": 2, "priority": "High", "kind": "Cues", "cues": cues },
            ]));
            r.fader(1.0, 2, 1.0);
            if case > 0 {
                r.go(2.0, 2);
            }
            for k in 0..440 {
                if case == 2 && k == 80 {
                    r.at(3.0, |e| {
                        e.cuelist(Some(2), ListAction::Stop, 3.0).unwrap();
                    });
                }
                r.to(1.0 + time(k));
                let got = dmx(&r.0, 2);
                assert!(
                    got.abs_diff(128) <= 1,
                    "stored {stored}, case {case}, overlap {overlap}, tick {k}: {got}"
                );
            }
        }
    }
}

/// ENG-28, 29: every look holds every lamp at 50 %, by a level, a shape or both, over a Low look at 50 %. However far
/// each lies over the ones below, the light is 50 %. One priority each: two looks of one priority cross as HTP does.
#[test]
fn eng_29_random_looks_at_half_give_half_whatever_fades() {
    let lamps = [201_u32, 202];
    for seed in 0..flat_shows() {
        let mut r = Rng(seed.wrapping_mul(104_729).wrapping_add(11));
        // Where a list stores a level is the same in all its cues, and a lamp without one keeps its shape: a level that
        // takes over from a shape rises from 0 beside it and so dips (FIX-290).
        let look = |r: &mut Rng, how: [u64; 3]| {
            let mut values = serde_json::Map::new();
            let mut effects: Vec<Json> = Vec::new();
            let half = json!({ "Dimmer": 0.5 });
            let shape = |member: String| {
                let mut e = still("Over", 0.5)[0].clone();
                e["members"] = json!([member]);
                e
            };
            for (lamp, how) in lamps.into_iter().zip(how) {
                if how > 0 {
                    values.insert(lamp.to_string(), half.clone());
                }
                if how == 0 || r.to(2) == 0 {
                    effects.push(shape(lamp.to_string()));
                }
            }
            // The bar by its fixture, its cells, or both; with or without a shape on a cell.
            if how[2] != 1 {
                values.insert("301".into(), half.clone());
            }
            if how[2] != 0 {
                values.insert("301.1".into(), half.clone());
                values.insert("301.2".into(), half);
            }
            if r.to(2) == 0 {
                effects.push(shape(format!("301.{}", 1 + r.to(2))));
            }
            json!({ "values": values, "effects": effects,
                "fade_in": r.pick(&[0.0, 1.0, 2.0, 4.0]), "overlap": r.pick(&[0.0, 50.0, 100.0]),
                "fade_out": r.pick(&[0.0, 1.0, 4.0]) })
        };
        let all = json!({ "values": { "201": { "Dimmer": 0.5 }, "202": { "Dimmer": 0.5 }, "301": { "Dimmer": 0.5 } } });
        let mut playbacks = vec![json!({ "id": 1, "priority": "Low", "cues": [ all ] })];
        let mut kinds = Vec::new();
        for (i, priority) in ["Normal", "High", "VeryHigh"].into_iter().enumerate() {
            let list = r.to(3) > 0;
            let how = [r.to(3), r.to(3), r.to(3)];
            let cues = 0..if list { 4 } else { 1 };
            let cues: Vec<Json> = cues.map(|_| look(&mut r, how)).collect();
            // A chase, or a list that runs on by itself: their fades may never end.
            let kind = r.pick(&["Cues", "Cues", "Chase"]);
            let mut p = json!({ "id": i + 2, "priority": priority, "cues": cues });
            if list {
                p["kind"] = json!(kind);
            }
            playbacks.push(p);
            kinds.push(list);
        }
        let mut run = rig(&json!(playbacks));
        let mut fixed = Vec::new();
        for (i, list) in kinds.iter().enumerate() {
            let mut p = run.0.playback(i as u32 + 2).unwrap().clone();
            // A shape that ignores the fader stays whole beside a level that does not.
            if r.to(3) == 0 && *list {
                p.shape_size = cmdmx_core::playback::ShapeSize::Fixed;
                fixed.push(i + 2);
            }
            p.chase.bpm = r.pick(&[30.0, 60.0, 127.0]);
            p.chase.crossfade = r.pick(&[0.0, 50.0, 100.0]);
            if r.to(3) == 0 {
                p.list.looping = LoopAction::Loop;
                let offset = r.pick(&[0.3, 1.0]);
                (p.cues.iter_mut()).for_each(|c| c.link = Link::With { offset });
            }
            run.0.add_playback(p);
        }
        let mut told = Vec::new();
        for k in 20..500 {
            let t = time(k);
            let i = r.to(3) as usize;
            let id = i as u32 + 2;
            let what = r.to(50);
            run.at(t, |e| match what {
                0 | 1 => {
                    let to = r.pick(&[0.0, 0.3, 0.7, 1.0, 1.0]);
                    told.push(format!("t {t}: fader {id} to {to}"));
                    e.set_fader(id, to, t).unwrap();
                }
                2 | 3 if kinds[i] => {
                    told.push(format!("t {t}: Go {id}"));
                    let _ = e.cuelist(Some(id), ListAction::Go, t); // the guard (CUE-68)
                }
                4 if kinds[i] => {
                    told.push(format!("t {t}: Stop {id}"));
                    let _ = e.cuelist(Some(id), ListAction::Stop, t);
                }
                _ => {}
            });
            for address in [1, 2, 11, 12] {
                let got = dmx(&run.0, address);
                assert!(
                    got.abs_diff(128) <= 1,
                    "seed {seed}, t {t}, address {address}: {got}\n{}\n{}",
                    told.join("\n"),
                    show(&playbacks, &fixed)
                );
            }
        }
    }
}

fn flat_shows() -> u64 {
    std::env::var("ONE_LIGHT_SHOWS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(60)
}

/// The random looks in short: per cue its fade in, overlap, levels and shapes.
fn show(playbacks: &[Json], fixed: &[usize]) -> String {
    let mut out = format!("Fixed: {fixed:?}");
    for p in playbacks {
        out += &format!("\nplayback {} {}:", p["id"], p["priority"]);
        for c in p["cues"].as_array().unwrap() {
            let levels: Vec<&String> = c["values"].as_object().unwrap().keys().collect();
            let shapes = c["effects"].as_array().into_iter().flatten();
            let shapes: Vec<String> = shapes.map(|e| e["members"][0].to_string()).collect();
            out += &format!(
                "\n  in {}, overlap {}, levels {levels:?}, shapes {shapes:?}",
                c["fade_in"], c["overlap"]
            );
        }
    }
    out
}

/// FX-26, FX-62: of the shapes a cue lays over each other on a lamp the last entry shows, however the cue was reached,
/// and a Go fades from what was there to it. Random cues of stacked shapes on one lamp, Go on the way.
#[test]
fn fx_26_stacked_shapes_show_the_top_one_however_the_cue_was_reached() {
    const LEVELS: [f32; 4] = [0.8, 0.2, 0.55, 0.35];
    const WAVES: [&str; 4] = ["Sine", "Triangle", "Square", "RampUp"];
    for seed in 0..flat_shows() {
        let mut r = Rng(seed.wrapping_mul(15_485_863).wrapping_add(5));
        // What the list stores for the lamp; its shapes take the place of it.
        let stored = r.pick(&[0.0, 1.0]);
        // The shapes that run in each cue, the top one last: an `Add` lies over the tracked ones, a `Replace` hides them.
        let mut shapes: Vec<Vec<usize>> = vec![Vec::new()];
        let mut cues = Vec::new();
        for _ in 0..5 {
            let mut runs = shapes.last().unwrap().clone();
            let mut effects = Vec::new();
            let replace = r.to(3) > 0;
            for i in 0..r.to(4) {
                let n = r.to(LEVELS.len() as u64) as usize;
                let stack = if i == 0 && replace { "Replace" } else { "Add" };
                if stack == "Replace" {
                    runs.clear();
                } else if runs.contains(&n) {
                    continue;
                }
                runs.push(n);
                effects.push(json!({ "shape": { "Wave": (WAVES[n]) },
                    // One drives more than intensity.
                    "attributes": if n == 2 { json!(["Dimmer", "Pan"]) } else { json!(["Dimmer"]) }, "members": ["201"],
                    "blend": "Over", "stack": stack,
                    "params": { "size": 0.0, "top": (LEVELS[n]), "bpm": 0.0, "mode": "Absolute" } }));
            }
            cues.push(
                json!({ "values": { "201": { "Dimmer": stored } }, "effects": effects,
                "fade_in": r.pick(&[0.0, 1.0, 4.0]), "fade_out": r.pick(&[0.0, 1.0, 4.0]) }),
            );
            shapes.push(runs);
        }
        shapes.remove(0);
        let tops: Vec<Option<usize>> = shapes.iter().map(|s| s.last().copied()).collect();
        let mut run = rig(&json!([ { "id": 1, "kind": "Cues", "cues": cues } ]));
        // Playback 1 is up from 0. The stored level and the shapes of the first cue come in together; every cue stores the same level, so its fade
        // runs on under a Go (CUE-13).
        let first = cues[0]["fade_in"].as_f64().unwrap();
        let done = |t: f64, start: f64, fade: f64| match fade > 0.0 {
            true => ((t - start) / fade).clamp(0.0, 1.0) as f32,
            false => 1.0,
        };
        // The changes a lamp saw: to which shape (`None`: the stored level), from when, how long.
        let mut changes = vec![(tops[0], 0.0, first)];
        let (mut at, mut told) = (0, Vec::new());
        for k in 21..1000 {
            let t = time(k);
            // Past the loop back to the first cue nothing is asked.
            let go = at + 1 < cues.len() && r.to(80) == 0;
            run.at(t, |e| {
                if go && e.cuelist(Some(1), ListAction::Go, t).is_ok() {
                    told.push(format!("t {t}: Go"));
                    at += 1;
                    if tops[at] != tops[at - 1] {
                        // What the cue brings comes in with its fade in; what was under it shows as that goes.
                        let new = tops[at].is_some_and(|n| !shapes[at - 1].contains(&n));
                        let fade = cues[at][if new { "fade_in" } else { "fade_out" }].as_f64();
                        changes.push((tops[at], t, fade.unwrap()));
                    }
                }
            });
            let level = stored * done(t, 0.0, first);
            let want = changes.iter().fold(level, |light, &(to, start, fade)| {
                let to = to.map_or(level, |n| LEVELS[n]);
                light + (to - light) * done(t, start, fade)
            });
            let got = light(&run);
            assert!(
                (got - want).abs() <= 2.0 / 255.0,
                "seed {seed}, t {t}: {got} for {want}\n{}\nshapes {shapes:?}\n{}",
                told.join("\n"),
                cues.iter().map(|c| format!("{c}\n")).collect::<String>()
            );
        }
    }
}

/// ENG-29: an absolute effect that drives more than intensity gives light and covers as one on intensity alone does: every
/// test with a shape once more with such shapes.
#[test]
fn eng_29_a_shape_that_also_drives_pan_covers_the_same() {
    WIDER.set(true);
    eng_29_a_shape_without_a_level_glides_in_with_its_playback();
    eng_29_a_shape_and_a_dark_look_changing_over_keep_the_look_below_hidden();
    eng_32_a_dip_acts_on_the_light_it_reaches();
    eng_29_a_shape_in_a_later_cue_starts_from_what_is_covered_then();
    eng_29_a_list_at_half_fader_goes_from_a_shape_to_a_level_and_back_without_a_step();
    fx_26_the_first_cue_of_a_list_fades_its_effect_in();
    eng_29_a_fixed_shape_in_a_list_comes_and_goes_with_its_cue();
    eng_28_a_timed_clear_beside_a_dip_lies_under_a_half_open_very_high();
    fx_26_a_crossfade_of_two_shapes_makes_no_step();
    eng_29_a_list_cue_with_a_level_and_a_shape_covers_as_far_as_the_shape_is_in();
    eng_29_random_looks_at_half_give_half_whatever_fades();
    eng_30_a_shape_without_a_level_glides_back_too();
    eng_32_a_dip_is_let_go_evenly_and_dips_a_look_on_its_way_out();
}
