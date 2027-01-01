//! FX-26, FIX-295: a Go of a cue list never makes its effects step, whatever still fades. Movement, colour, relative
//! dimmer effects and dips; intensity shapes have their own random shows in `one_light.rs`.
//! FX-62, FIX-296: nor does an effect that comes in or goes by its master over another.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use cmdmx_core::effect::{EffectApply, EffectSet};
use cmdmx_core::engine::{Engine, PlaybackSettingsChange};
use cmdmx_core::playback::{CueNumber, ListAction, Playback, ShapeBehaviour, ShapeSize};
use cmdmx_core::scenario::{build_engine, Scenario};
use cmdmx_core::undo::History;
use serde_json::{json, Value as Json};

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
}

const WIDE: u16 = 5;
const NAMES: [&str; WIDE as usize] = ["Dimmer", "Pan", "Red", "Green", "Blue"];

/// Two lamps with a Dimmer, Pan and RGB; memory 1 holds them at `base`, the others come from `playbacks`.
fn engine(base: f32, playbacks: Vec<Json>) -> Engine {
    let look = json!({"Dimmer": base, "Pan": base, "Colour": {"r": base, "g": 0.2, "b": 0.8}});
    let mut all = vec![json!({"id": 1, "priority": "Low", "values": {"1": look, "2": look}})];
    all.extend(playbacks);
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "FX-26",
        "profiles": {"spot": {"manufacturer": "T", "model": "T", "source": "channel-list", "modes": [{
            "name": "m", "footprint": WIDE, "cells": [],
            "colour": {"system": "RGB", "components": [{"channel": 3}, {"channel": 4}, {"channel": 5}]},
            "attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1},
                {"name": "Pan", "group": "P", "kind": "Ltp", "channel": 2}]},
            {"name": "bare", "footprint": WIDE, "cells": [],
                "attributes": [{"name": "Zoom", "group": "B", "kind": "Ltp", "channel": 5}]}]}},
        "patch": [{"id": 1, "profile": "spot", "universe": 1, "address": 1},
            {"id": 2, "profile": "spot", "universe": 1, "address": 1 + WIDE}],
        "playbacks": all,
        "expect": [],
    }))
    .unwrap();
    let mut e = build_engine(&scenario).unwrap();
    e.set_playback_settings(&PlaybackSettingsChange {
        go_guard: Some(0.0),
        ..Default::default()
    })
    .unwrap();
    e.set_fader(1, 1.0, 0.0).unwrap();
    e
}

fn list(id: u32, priority: &str, cues: Vec<Json>) -> Json {
    json!({"id": id, "priority": priority, "kind": "Cues", "cues": cues, "list": {"tracking": true,
        "fader": "KillWithOff", "fire_first_cue": true, "loop": "Loop"}})
}

fn frame(e: &Engine) -> Vec<u8> {
    let f = e.frame(1).unwrap();
    (1..=2 * WIDE).map(|a| f.channel(a).unwrap()).collect()
}

/// An effect that stands still, so that only fades move the light.
fn still(shape: Json, attribute: &str, (blend, stack, mode): (&str, &str, &str)) -> Json {
    json!({"shape": shape, "attributes": [attribute], "members": ["1", "2"], "blend": blend, "stack": stack,
        "params": {"size": 0.4, "bpm": 0.0, "mode": mode, "spread": 130.0, "phase": 40.0}})
}

fn wave(name: &str) -> Json {
    json!({"Wave": name})
}

// ---- by hand ---------------------------------------------------------------------------------

/// The light just before and just after a Go `after` seconds into the cue with the effect, the first of the list or a
/// later one, to a cue with `next`.
fn at_the_go(
    effect: &Json,
    next: Option<&Json>,
    later: bool,
    after: f64,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let effects = |of: Option<&Json>| json!(of.into_iter().collect::<Vec<_>>());
    let cue = |n: u32, of| json!({"number": n, "values": {}, "effects": effects(of), "delay": 0.5, "fade_in": 4.0});
    let mut cues = vec![cue(2, Some(effect)), cue(3, next)];
    if later {
        cues.insert(0, cue(1, None));
    }
    let mut l = list(2, "Normal", cues);
    l["list"]["tracking"] = json!(false);
    let mut e = engine(0.5, vec![l]);
    e.tick(0.0);
    e.set_fader(2, 1.0, 1.0).unwrap();
    if later {
        e.tick(1.0);
        e.cuelist(Some(2), ListAction::Go, 1.0).unwrap();
    }
    let go = 1.0 + after;
    let mut t = 1.0;
    while t < go - 0.001 {
        e.tick(t);
        t += 0.025;
    }
    let plain = frame(&engine_at_rest());
    e.tick(go - 0.001);
    let before = frame(&e);
    e.cuelist(Some(2), ListAction::Go, go).unwrap();
    e.tick(go + 0.001);
    (plain, before, frame(&e))
}

fn engine_at_rest() -> Engine {
    let mut e = engine(0.5, Vec::new());
    e.tick(0.0);
    e
}

/// FIX-295: a Go while an effect still comes in, in its delay, halfway and near the end, in the first cue and in a later
/// one, goes on from what is there: to no effect and to another one.
#[test]
fn fx_26_a_go_on_the_way_goes_on_from_what_is_there() {
    let over = ("Over", "Replace", "Relative");
    let kinds = [
        (
            "movement",
            still(wave("Triangle"), "Pan", over),
            still(wave("Sine"), "Pan", over),
        ),
        (
            "dimmer",
            still(wave("Triangle"), "Dimmer", over),
            still(wave("Sine"), "Dimmer", over),
        ),
        (
            "dip",
            still(
                wave("Square"),
                "Dimmer",
                ("Multiply", "Replace", "Absolute"),
            ),
            still(wave("Sine"), "Dimmer", ("Multiply", "Replace", "Absolute")),
        ),
        (
            "added",
            still(wave("Triangle"), "Pan", ("Over", "Add", "Relative")),
            still(wave("Sine"), "Pan", ("Over", "Add", "Relative")),
        ),
        (
            "colour",
            still(
                json!({"Colour": "Rainbow"}),
                "Colour",
                ("Over", "Replace", "Absolute"),
            ),
            still(json!({"Colour": "HueShift"}), "Colour", over),
        ),
    ];
    for (name, effect, other) in &kinds {
        for later in [false, true] {
            for after in [0.3, 1.5, 4.2] {
                for next in [None, Some(other)] {
                    let (plain, before, now) = at_the_go(effect, next, later, after);
                    let case = format!("{name}, later {later}, {after} s, next {}", next.is_some());
                    let step = |a: &[u8], b: &[u8]| {
                        a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
                    };
                    assert!(step(&before, &now) <= 1, "{case}: {before:?} -> {now:?}");
                    let moved = step(&plain, &before);
                    assert!((moved > 4) == (after > 1.0), "{case}: it is in by {moved}");
                }
            }
        }
    }
}

/// The largest distance from the plain light before and after a Go 1 s into a fade in of 4 s, to a cue without the
/// effect that fades it out over `out`, after `delay`.
fn farthest(effect: &Json, channel: usize, (delay, out): (f64, f64)) -> (u8, u8) {
    let mut l = list(
        2,
        "Normal",
        vec![
            json!({"number": 1, "values": {}, "effects": [effect], "fade_in": 4.0}),
            json!({"number": 2, "values": {}, "delay_out": delay, "fade_out": out}),
        ],
    );
    l["list"]["tracking"] = json!(false);
    let mut e = engine(0.5, vec![l]);
    let plain = frame(&engine_at_rest())[channel];
    let (mut before, mut after) = (0, 0);
    e.tick(0.0);
    e.set_fader(2, 1.0, 1.0).unwrap();
    for k in 40..900_u32 {
        let t = f64::from(k) * 0.025;
        if k == 80 {
            e.cuelist(Some(2), ListAction::Go, t).unwrap();
        }
        e.tick(t);
        let far = frame(&e)[channel].abs_diff(plain);
        if k <= 80 {
            before = far.max(before);
        } else {
            after = far.max(after);
        }
    }
    (before, after)
}

/// FX-26: a dip that a Go takes away on its way in goes out from the depth it had reached; it gets no deeper first.
#[test]
fn fx_26_a_dip_taken_away_on_its_way_in_gets_no_deeper() {
    let dip = still(
        wave("Triangle"),
        "Dimmer",
        ("Multiply", "Replace", "Absolute"),
    );
    for times in [(0.0, 4.0), (0.0, 12.0), (2.0, 4.0)] {
        let (before, after) = farthest(&dip, 0, times);
        assert!(
            before > 5 && after <= before + 1,
            "{times:?}: {before} away at the Go, {after} after it"
        );
    }
}

/// PAT-26, PAT-27: a lamp that leaves the patch, or the mode with the attribute, while the effects crossfade and comes
/// back by an undo goes on in that fade, as if nothing had happened.
#[test]
fn pat_26_an_undo_finds_the_fade_that_was_running() {
    let over = ("Over", "Replace", "Relative");
    let level = ("Over", "Replace", "Absolute");
    let dip = ("Multiply", "Replace", "Absolute");
    let pair = |attribute, how| {
        [
            still(wave("Triangle"), attribute, how),
            still(wave("RampDown"), attribute, how),
        ]
    };
    let colour = ["Rainbow", "ColourMix"].map(|c| {
        let mut e = still(json!({"Colour": c}), "Colour", level);
        e["colours"] = json!([{"r": 1.0, "g": 0.0, "b": 0.2}, {"r": 0.0, "g": 1.0, "b": 0.5}]);
        e
    });
    let kinds = [
        ("movement", pair("Pan", over)),
        ("dimmer", pair("Dimmer", over)),
        ("shape", pair("Dimmer", level)),
        ("dip", pair("Dimmer", dip)),
        ("colour", colour),
    ];
    let take = |e: &mut Engine, what: &str| match what {
        "remove" => e.patch_remove(&[1]).unwrap(),
        _ => e.patch_change_mode(1, "bare").unwrap(),
    };
    for (name, [one, two]) in &kinds {
        for what in ["remove", "mode"] {
            for away in [0_u32, 1, 20] {
                let run = |touch: bool| {
                    let cue = |n: u32, e: &Json| json!({"number": n, "values": {}, "effects": [e], "fade_in": 4.0});
                    let mut l = list(2, "Normal", vec![cue(1, one), cue(2, two)]);
                    l["list"]["tracking"] = json!(false);
                    let mut e = engine(0.5, vec![l]);
                    let mut h = History::default();
                    e.tick(0.0);
                    e.set_fader(2, 1.0, 0.5).unwrap();
                    let mut seen = Vec::new();
                    for k in 20..400_u32 {
                        let t = f64::from(k) * 0.025;
                        if k == 140 {
                            e.cuelist(Some(2), ListAction::Go, t).unwrap();
                        }
                        if touch && k == 180 {
                            h.edit(&mut e, "Away", None, |e| {
                                take(e, what);
                                Ok(())
                            })
                            .unwrap();
                        }
                        if touch && k == 180 + away {
                            h.undo(&mut e).unwrap();
                        }
                        e.tick(t);
                        if k >= 180 + away {
                            seen.push(frame(&e));
                        }
                    }
                    seen
                };
                let (want, got) = (run(false), run(true));
                assert!(want[0] != want[want.len() - 1], "{name}: it fades");
                for (k, (a, b)) in want.iter().zip(&got).enumerate() {
                    let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
                    assert!(
                        off <= Some(1),
                        "{name}, {what}, back after {away} ticks, {k} later: {a:?}, {b:?}"
                    );
                }
            }
        }
    }
}

// ---- random shows ----------------------------------------------------------------------------

struct Show {
    playbacks: Vec<Json>,
    base: f32,
    /// When, which list, and the cue to go to (`None`: the next one).
    gos: Vec<(f64, u32, Option<u32>)>,
}

const CUES: u32 = 6;
const LAST: f64 = 9.0;

/// One list, or with `two` a second one of the same or a higher priority over the same lamps.
fn random(seed: u64, two: bool) -> Show {
    let r = &mut Rng(seed.wrapping_mul(7919).wrapping_add(3));
    let mut playbacks = Vec::new();
    let mut gos = Vec::new();
    for id in 2..=if two { 3 } else { 2 } {
        // Entries of one shape pair on a Go and what is no size changes at once then: so each shape is one kind.
        let attribute = r.pick(&["Dimmer", "Pan", "Colour"]);
        let shapes: Vec<Json> = match attribute {
            "Colour" => ["Rainbow", "HueShift", "ColourMix"]
                .map(|c| json!({"Colour": c}))
                .to_vec(),
            _ => ["Triangle", "Sine", "Square", "RampUp", "RampDown"]
                .map(wave)
                .to_vec(),
        };
        let pool: Vec<Json> = (shapes.into_iter())
            .map(|shape| {
                let stack = r.pick(&["Replace", "Add"]);
                let (blend, mode) = match attribute {
                    "Dimmer" => r.pick(&[
                        ("Over", "Relative"),
                        ("Over", "Relative"),
                        ("Multiply", "Absolute"),
                    ]),
                    "Colour" if shape["Colour"] != "HueShift" => ("Over", "Absolute"),
                    "Colour" => ("Over", "Relative"),
                    _ => r.pick(&[
                        ("Over", "Relative"),
                        ("Over", "Absolute"),
                        ("Max", "Absolute"),
                    ]),
                };
                let mut e = still(shape, attribute, (blend, stack, mode));
                e["params"]["spread"] = json!(r.pick(&[0.0, 90.0, 200.0]));
                e["params"]["phase"] = json!(r.pick(&[0.0, 45.0, 130.0, 260.0]));
                if e["shape"]["Colour"] == "ColourMix" {
                    e["colours"] =
                        json!([{"r": 1.0, "g": 0.0, "b": 0.2}, {"r": 0.0, "g": 1.0, "b": 0.5}]);
                }
                e
            })
            .collect();
        let cues: Vec<Json> = (1..=CUES).map(|number| {
            let mut effects: Vec<Json> = Vec::new();
            for _ in 0..r.pick(&[0, 1, 1, 2, 3]) {
                let mut e = r.pick(&(0..pool.len()).collect::<Vec<_>>());
                // Not twice the same shape in a cue: which pairs with which is FX-65's.
                while effects.iter().any(|x| x["shape"] == pool[e]["shape"]) {
                    e = (e + 1) % pool.len();
                }
                let mut e = pool[e].clone();
                // Two lists with `Add` entries that leave the range of the channel are clamped once (FX-62).
                e["params"]["size"] = json!(if two { r.pick(&[0.1, 0.2]) } else { r.pick(&[0.2, 0.5, 1.0]) });
                // Which place a lamp has in a spread is no fade either: only without one the lamps differ per cue.
                if e["params"]["spread"] == 0.0 && r.to(3) == 0 {
                    e["members"] = json!([r.pick(&["1", "2"])]);
                }
                effects.push(e);
            }
            json!({"number": number, "values": {}, "effects": effects, "delay": r.pick(&[0.0, 0.0, 0.6]),
                "fade_in": r.pick(&[1.0, 1.7, 4.0]), "fade_out": r.pick(&[None, Some(1.0), Some(2.5)])})
        }).collect();
        let priority = if id == 3 {
            r.pick(&["Normal", "High"])
        } else {
            "Normal"
        };
        playbacks.push(list(id, priority, cues));
        let mut t = 0.5 + r.to(1500) as f64 / 1000.0;
        while t < LAST {
            gos.push((
                t,
                id,
                (r.to(4) == 0).then(|| 1 + r.to(u64::from(CUES)) as u32),
            ));
            t += 0.05 + r.to(2500) as f64 / 1000.0;
        }
    }
    gos.sort_by(|a, b| a.0.total_cmp(&b.0));
    let base = if two { 0.5 } else { r.pick(&[0.5, 0.9]) };
    Show {
        playbacks,
        base,
        gos,
    }
}

fn act(e: &mut Engine, (at, id, to): (f64, u32, Option<u32>), first: bool) {
    match to {
        Some(n) => {
            let n = CueNumber::new(f64::from(n)).unwrap();
            e.cuelist(Some(id), ListAction::Goto(n), at).unwrap();
        }
        None if !first => e.cuelist(Some(id), ListAction::Go, at).unwrap(),
        None => {}
    }
    if first {
        e.set_fader(id, 1.0, at).unwrap();
    }
}

/// What is wrong with a show: a step in the light, or another light at the end than going to its cues straight away.
fn fault(show: &Show) -> Option<String> {
    let mut e = engine(show.base, show.playbacks.clone());
    // Fades of 1 s and more over the whole range, a few over each other.
    const TICK: f64 = 0.008;
    let end = LAST + 6.0;
    let (mut t, mut next, mut last) = (0.0, 0, Vec::new());
    let mut on = Vec::new();
    while t < end {
        let mut went = false;
        while let Some(go) = show.gos.get(next).filter(|g| g.0 <= t) {
            act(&mut e, (t, go.1, go.2), !on.contains(&go.1));
            on.push(go.1);
            (next, went) = (next + 1, true);
        }
        e.tick(t);
        let now = frame(&e);
        for (a, (was, is)) in last.iter().zip(&now).enumerate() {
            let (was, is): (&u8, &u8) = (was, is);
            if was.abs_diff(*is) > 9 {
                let name = NAMES[a % NAMES.len()];
                let what = if went { "at a Go" } else { "no Go" };
                return Some(format!(
                    "{t:.3} s, {what}, lamp {} {name}: {was} -> {is}",
                    1 + a / NAMES.len()
                ));
            }
        }
        last = now;
        t += TICK;
    }
    let mut straight = engine(show.base, show.playbacks.clone());
    straight.tick(0.0);
    // In the order they came on: of two at one priority the later is on top (ENG-15).
    let mut order: Vec<u32> = Vec::new();
    for id in on {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    for id in order {
        if let Some(cue) = e.list_live(id).and_then(|s| s.current) {
            straight
                .cuelist(Some(id), ListAction::Goto(cue), 0.1)
                .unwrap();
            straight.set_fader(id, 1.0, 0.1).unwrap();
        }
    }
    for k in 1..200 {
        straight.tick(0.1 + f64::from(k) * 0.05);
    }
    let want = frame(&straight);
    let off = last.iter().zip(&want).any(|(a, b)| a.abs_diff(*b) > 1);
    off.then(|| format!("at the end {last:?}, straight {want:?}"))
}

fn sweep(seeds: std::ops::Range<u64>, two: bool) {
    let all = seeds.end - seeds.start;
    let faults: Vec<String> = seeds
        .filter_map(|seed| Some(format!("show {seed}, {}", fault(&random(seed, two))?)))
        .collect();
    let some: Vec<&String> = faults.iter().take(12).collect();
    assert!(
        faults.is_empty(),
        "{} of {all} shows (two lists: {two}): {some:#?}",
        faults.len()
    );
}

fn shows() -> u64 {
    let n = std::env::var("GO_SHOWS").ok();
    n.and_then(|n| n.parse().ok()).unwrap_or(40)
}

#[test]
fn fx_26_random_gos_make_no_step() {
    sweep(0..shows(), false);
}

/// Also over the effects of another list of the same or a lower priority.
#[test]
fn fx_26_random_gos_over_another_list_make_no_step() {
    sweep(0..shows(), true);
}

// ---- one effect over another, by its master (FX-62) ---------------------------------------------

fn edit(e: &mut Engine, id: u32, f: impl FnOnce(&mut Playback)) {
    let mut p = e.playback(id).unwrap().clone();
    f(&mut p);
    e.add_playback(p);
}

/// A memory with only `effect`, its fade in and its time out: by a Release, or by the fader to 0 (mode 1).
fn memory(id: u32, priority: &str, effect: &Json, (fade_in, out): (f64, f64)) -> Json {
    json!({"id": id, "priority": priority, "fader_mode": 1, "release_time": out,
        "cues": [{"values": {}, "effects": [effect], "fade_in": fade_in, "fade_out": out}]})
}

/// Fire `id`; a fader that is still up after a Release goes down first, else it fires nothing (PBK-22).
fn fire(e: &mut Engine, id: u32, level: f32, t: f64) {
    if e.playback_state(id).is_none_or(|s| !s.is_active()) {
        e.set_fader(id, 0.0, t).unwrap();
    }
    e.set_fader(id, level, t).unwrap();
}

/// A lower and a higher effect that stand still on each kind of attribute.
fn pairs() -> Vec<(&'static str, Json, Json)> {
    let over = ("Over", "Replace", "Relative");
    let size = |mut e: Json, s: f64| {
        e["params"]["size"] = json!(s);
        e
    };
    let mix = |phase: f64| {
        let mut e = still(
            json!({"Colour": "ColourMix"}),
            "Colour",
            ("Over", "Replace", "Absolute"),
        );
        e["colours"] = json!([{"r": 1.0, "g": 0.0, "b": 0.2}, {"r": 0.0, "g": 1.0, "b": 0.5}]);
        e["params"]["phase"] = json!(phase);
        size(e, 1.0)
    };
    let two = |attribute: &str| {
        (
            still(wave("Triangle"), attribute, over),
            size(still(wave("RampDown"), attribute, over), 0.7),
        )
    };
    // Down from a top of its own, whatever lies below.
    let mut absolute = still(wave("RampDown"), "Pan", ("Over", "Replace", "Absolute"));
    absolute["params"]["top"] = json!(0.8);
    let ((a, b), (c, d)) = (two("Pan"), two("Dimmer"));
    let lower = a.clone();
    vec![
        ("movement", a, b),
        ("dimmer", c, d),
        ("colour", mix(0.0), mix(170.0)),
        ("absolute", lower, absolute),
    ]
}

/// The light at `t` with the memories fired as `on` says: when, which, how high.
fn seen(playbacks: &[Json], on: &[(f64, u32, f32)], until: f64) -> Vec<Vec<u8>> {
    let mut e = engine(0.5, playbacks.to_vec());
    let mut out = Vec::new();
    for k in 0..=(until / 0.025).round() as usize {
        let t = k as f64 * 0.025;
        for &(_, id, level) in on.iter().filter(|o| (o.0 / 0.025).round() as usize == k) {
            e.set_fader(id, level, t).unwrap();
        }
        e.tick(t);
        out.push(frame(&e));
    }
    out
}

/// `part` of the way from `a` to `b`, within `off`.
fn between(got: &[u8], (a, b): (&[u8], &[u8]), part: f64, off: f64, what: &str) {
    for ((g, a), b) in got.iter().zip(a).zip(b) {
        let want = f64::from(*a) + (f64::from(*b) - f64::from(*a)) * part;
        assert!(
            (f64::from(*g) - want).abs() <= off,
            "{what} at {part}: {g}, not {want}"
        );
    }
}

#[test]
fn fx_62_an_effect_that_fades_in_takes_over_evenly_from_the_one_below() {
    for (name, low, high) in pairs() {
        for priority in ["Normal", "High"] {
            let looks = [
                memory(2, "Normal", &low, (0.0, 0.0)),
                memory(3, priority, &high, (4.0, 0.0)),
            ];
            let below = seen(&looks, &[(0.0, 2, 1.0)], 1.0).pop().unwrap();
            let over = seen(&looks, &[(0.0, 3, 1.0)], 5.0).pop().unwrap();
            assert_ne!(below, over, "{name}");
            let got = seen(&looks, &[(0.0, 2, 1.0), (1.0, 3, 1.0)], 6.0);
            for (t, part) in [(1.0, 0.0), (2.0, 0.25), (3.0, 0.5), (4.0, 0.75), (5.0, 1.0)] {
                let at = &got[(t / 0.025_f64).round() as usize];
                between(at, (&below, &over), part, 3.0, name);
            }
        }
    }
}

#[test]
fn fx_62_a_fader_at_half_leaves_half_of_the_effect_below() {
    for (name, low, high) in pairs() {
        let looks = [
            memory(2, "Normal", &low, (0.0, 0.0)),
            memory(3, "Normal", &high, (0.0, 0.0)),
        ];
        let at = |on: &[(f64, u32, f32)]| seen(&looks, on, 1.0).pop().unwrap();
        let (below, over) = (at(&[(0.0, 2, 1.0)]), at(&[(0.0, 3, 1.0)]));
        let got = at(&[(0.0, 2, 1.0), (0.5, 3, 0.5)]);
        between(&got, (&below, &over), 0.5, 3.0, name);
    }
}

/// The second review of #680: a relative dimmer effect that is let go, and fired again on its way out.
#[test]
fn fx_62_a_look_fired_again_while_it_is_let_go_makes_no_step() {
    for (name, low, _) in pairs() {
        let mut e = engine(0.5, vec![memory(2, "Normal", &low, (2.0, 5.0))]);
        let mut last: Option<Vec<u8>> = None;
        for k in 0..400 {
            let t = f64::from(k) * 0.025;
            match k {
                0 | 160 => fire(&mut e, 2, 1.0, t),
                120 => e.release_playback(2, t).unwrap(),
                _ => {}
            }
            e.tick(t);
            let now = frame(&e);
            for (was, is) in last.iter().flatten().zip(&now) {
                assert!(was.abs_diff(*is) <= 6, "{name}, {t} s: {was} to {is}");
            }
            last = Some(now);
        }
    }
}

/// ENG-30: every effect of a look that is let go shrinks over its release time, whatever *Shape size* says, and what
/// lies below comes back in the same measure: an effect, or a look without one.
#[test]
fn eng_30_every_effect_of_a_look_let_go_goes_evenly() {
    for (name, low, high) in pairs() {
        for (size, chase) in [
            (ShapeSize::Fader, false),
            (ShapeSize::Fixed, false),
            (ShapeSize::HtpFader, false),
            (ShapeSize::Fader, true),
        ] {
            let mut over = memory(3, "Normal", &high, (0.0, 4.0));
            if chase {
                over = list(3, "Normal", vec![over["cues"][0].clone()]);
                over["release_time"] = json!(4.0);
            }
            let looks = [memory(2, "Normal", &low, (0.0, 0.0)), over];
            for on in [vec![(0.0, 2, 1.0)], vec![]] {
                let below = seen(&looks, &on, 1.0).pop().unwrap();
                let mut e = engine(0.5, looks.to_vec());
                edit(&mut e, 3, |p| p.shape_size = size);
                for &(t, id, level) in &on {
                    e.set_fader(id, level, t).unwrap();
                }
                e.set_fader(3, 1.0, 0.0).unwrap();
                e.tick(0.0);
                e.tick(0.025);
                let shown = frame(&e);
                assert_ne!(shown, below, "{name}");
                e.release_playback(3, 0.025).unwrap();
                for k in 0..=170 {
                    let t = 0.05 + f64::from(k) * 0.025;
                    e.tick(t);
                    let part = (f64::from(k) * 0.025 / 4.0).min(1.0);
                    let what = format!("{name}, {size:?}, list {chase}, {} below", on.len());
                    between(&frame(&e), (&shown, &below), part, 3.0, &what);
                }
            }
        }
    }
}

/// ENG-30, PBK-20: the look also holds values of its own, which glide back in the same time; and PBK-25: a playback group
/// lets it go over its fade out.
#[test]
fn eng_30_an_effect_let_go_with_its_values_or_by_a_group_makes_no_step() {
    for (name, _, high) in pairs() {
        for group in [false, true] {
            let mut look = memory(3, "Normal", &high, (0.0, 4.0));
            if group {
                look["group"] = json!(1);
            } else {
                let own =
                    json!({"Dimmer": 0.7, "Pan": 0.3, "Colour": {"r": 0.1, "g": 0.9, "b": 0.3}});
                look["cues"][0]["values"] = json!({"1": own, "2": own});
            }
            let other = json!({"id": 4, "group": 1, "cues": [{"values": {}}]});
            let mut e = engine(0.5, vec![look, other]);
            e.tick(0.0);
            let rest = frame(&e);
            e.set_fader(3, 1.0, 0.0).unwrap();
            e.tick(0.025);
            let mut last = frame(&e);
            assert_ne!(last, rest, "{name}");
            for k in 2..200 {
                let t = f64::from(k) * 0.025;
                match k {
                    2 if group => e.set_fader(4, 1.0, t).unwrap(),
                    2 => e.release_playback(3, t).unwrap(),
                    _ => {}
                }
                e.tick(t);
                let now = frame(&e);
                for (was, is) in last.iter().zip(&now) {
                    assert!(
                        was.abs_diff(*is) <= 4,
                        "{name}, group {group}, {t} s: {was} to {is}"
                    );
                }
                last = now;
            }
            assert_eq!(last, rest, "{name}, group {group}");
        }
    }
}

/// ENG-30: a list let go while a cue takes it from an intensity shape to a stored level, or back, goes evenly.
#[test]
fn eng_30_let_go_between_a_shape_and_a_level_goes_evenly() {
    let shape = still(wave("Triangle"), "Dimmer", ("Over", "Replace", "Absolute"));
    let level = json!({"number": 2, "values": {"1": {"Dimmer": 0.9}, "2": {"Dimmer": 0.9}}, "fade_in": 4.0});
    let with = |mut cue: Json, effects: Json| {
        cue["effects"] = effects;
        cue
    };
    let first = json!({"number": 1, "values": {"1": {"Dimmer": 0.9}, "2": {"Dimmer": 0.9}}});
    let (stop, none) = (json!([shape]), json!([]));
    for cues in [
        vec![
            with(first.clone(), stop.clone()),
            with(level.clone(), none.clone()),
        ],
        vec![with(first, none), with(level, stop)],
    ] {
        let mut looks = list(2, "Normal", cues);
        looks["list"]["tracking"] = json!(false);
        looks["release_time"] = json!(4.0);
        let mut e = engine(0.0, vec![looks]);
        e.set_fader(2, 1.0, 0.0).unwrap();
        let mut from = Vec::new();
        for k in 0..=250 {
            let t = f64::from(k) * 0.025;
            match k {
                20 => e.cuelist(Some(2), ListAction::Go, t).unwrap(),
                80 => {
                    from = frame(&e);
                    e.release_playback(2, t).unwrap();
                }
                _ => {}
            }
            e.tick(t);
            if k >= 80 {
                let part = (f64::from(k - 80) * 0.025 / 4.0).min(1.0);
                for lamp in [0, usize::from(WIDE)] {
                    let (got, was) = (f64::from(frame(&e)[lamp]), f64::from(from[lamp]));
                    assert!(
                        (got - was * (1.0 - part)).abs() <= 3.0,
                        "{part}: {got} of {was}"
                    );
                }
            }
        }
    }
}

/// FX-66: with *Shape behaviour* LTP a later look holds the effect still, but the same look fired again does not.
#[test]
fn fx_66_a_look_fired_again_does_not_hold_its_own_effect_still() {
    let (_, low, _) = pairs().remove(0);
    let mut look = memory(2, "Normal", &low, (2.0, 5.0));
    look["cues"][0]["values"] = json!({"1": {"Pan": 0.5}, "2": {"Pan": 0.5}});
    let mut e = engine(0.5, vec![look]);
    edit(&mut e, 2, |p| p.shape_behaviour = ShapeBehaviour::Ltp);
    let mut last: Option<Vec<u8>> = None;
    for k in 0..400 {
        let t = f64::from(k) * 0.025;
        match k {
            0 | 160 => fire(&mut e, 2, 1.0, t),
            120 => e.release_playback(2, t).unwrap(),
            _ => {}
        }
        e.tick(t);
        let now = frame(&e);
        for (was, is) in last.iter().flatten().zip(&now) {
            assert!(was.abs_diff(*is) <= 6, "{t} s: {was} to {is}");
        }
        last = Some(now);
    }
}

/// FX-108: a movement fired again on its way out goes on from where it is, as a wave on the Dimmer does.
#[test]
fn fx_108_a_movement_fired_again_on_its_way_out_keeps_its_clock() {
    let (_, mut wave, _) = pairs().remove(0);
    wave["params"]["bpm"] = json!(12.0);
    let looks = vec![memory(2, "Normal", &wave, (0.0, 5.0))];
    let run = |release: bool| {
        let mut e = engine(0.5, looks.clone());
        for k in 0..=200 {
            let t = f64::from(k) * 0.025;
            match k {
                0 => fire(&mut e, 2, 1.0, t),
                100 if release => e.release_playback(2, t).unwrap(),
                140 if release => fire(&mut e, 2, 1.0, t),
                _ => {}
            }
            e.tick(t);
        }
        frame(&e)
    };
    for (a, b) in run(false).iter().zip(&run(true)) {
        assert!(a.abs_diff(*b) <= 3, "{a} on its own, {b} fired again");
    }
}

/// FX-19: a timed Clear of the hand's effect gives the one of a look back in the same measure.
#[test]
fn fx_62_a_timed_clear_gives_the_effect_below_back_evenly() {
    let (_, low, _) = pairs().remove(2);
    let looks = [memory(2, "Normal", &low, (0.0, 0.0))];
    let below = seen(&looks, &[(0.0, 2, 1.0)], 1.0).pop().unwrap();
    let mut e = engine(0.5, looks.to_vec());
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.select_fixture(1).unwrap();
    e.select_fixture(2).unwrap();
    e.effect_apply(&EffectApply::Look("Rainbow".into()))
        .unwrap();
    e.effect_set(EffectSet::Bpm(0.0)).unwrap();
    e.tick(0.025);
    let hand = frame(&e);
    assert_ne!(hand, below);
    e.clear_timed(4.0, None).unwrap();
    for k in 1..=200 {
        let t = 0.025 + f64::from(k) * 0.025;
        e.tick(t);
        // The clock of the Clear starts at its first tick.
        let part = (f64::from(k - 1) * 0.025 / 4.0).min(1.0);
        between(&frame(&e), (&hand, &below), part, 4.0, "clear");
    }
}

/// Looks with an effect each, fired, let go and fired again over one another, with fades of 1 s and more.
fn takeover_fault(seed: u64) -> Option<String> {
    let r = &mut Rng(seed.wrapping_mul(6271).wrapping_add(11));
    let kinds = pairs();
    let (_, a, b) = &kinds[r.to(kinds.len() as u64) as usize];
    let count = 2 + r.to(2) as u32;
    let looks: Vec<Json> = (0..count)
        .map(|n| {
            let mut e = r.pick(&[a, b]).clone();
            // `Add` entries that leave the range of the channel are clamped once (FX-62).
            if e["attributes"][0] != "Colour" {
                e["params"]["size"] = json!(r.pick(&[0.1, 0.25]));
                e["stack"] = json!(r.pick(&["Replace", "Replace", "Add"]));
            }
            e["params"]["phase"] = json!(r.pick(&[0.0, 90.0, 180.0, 260.0]));
            let priority = r.pick(&["Normal", "Normal", "High"]);
            let times = (r.pick(&[1.0, 2.0, 4.0]), r.pick(&[1.0, 2.0, 5.0]));
            memory(2 + n, priority, &e, times)
        })
        .collect();
    let mut acts = Vec::new();
    for id in 2..2 + count {
        let (mut k, mut on, mut by_fader) = (r.to(80), false, false);
        while k < 480 {
            on = !on;
            // A fader pushed up on its way out moves the light by hand: it waits until the look is gone.
            if on && by_fader {
                k += 200;
            }
            by_fader = !on && r.to(3) == 0;
            acts.push((k, id, on.then(|| r.pick(&[1.0, 1.0, 0.5])), by_fader));
            k += 1 + r.to(160);
        }
    }
    let mut e = engine(0.5, looks);
    let mut last: Option<Vec<u8>> = None;
    for k in 0..800_u64 {
        let t = k as f64 * 0.025;
        let mut what = String::new();
        for (_, id, level, by_fader) in acts.iter().filter(|a| a.0 == k) {
            what += &format!(" {id}: {level:?}, by its fader {by_fader}");
            match level {
                Some(level) => fire(&mut e, *id, *level, t),
                None if *by_fader => e.set_fader(*id, 0.0, t).unwrap(),
                None => e.release_playback(*id, t).unwrap(),
            }
        }
        e.tick(t);
        let now = frame(&e);
        for (a, (was, is)) in last.iter().flatten().zip(&now).enumerate() {
            if was.abs_diff(*is) > 24 {
                let name = NAMES[a % NAMES.len()];
                return Some(format!("tick {k} ({what}) {name}: {was} to {is}"));
            }
        }
        last = Some(now);
    }
    None
}

#[test]
fn fx_62_random_looks_with_effects_over_each_other_make_no_step() {
    let faults: Vec<String> = (0..shows())
        .filter_map(|seed| Some(format!("show {seed}, {}", takeover_fault(seed)?)))
        .collect();
    let some: Vec<&String> = faults.iter().take(12).collect();
    assert!(
        faults.is_empty(),
        "{} of {}: {some:#?}",
        faults.len(),
        shows()
    );
}
