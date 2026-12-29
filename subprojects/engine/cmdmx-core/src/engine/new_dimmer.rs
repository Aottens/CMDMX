//! PAT-54: an update that gives a lamp with only emitters its virtual Dimmer keeps the looks.
//! What was stored said nothing about a Dimmer, so it would play dark; it gets the Dimmer at full,
//! and the emitters it did not hold stay at the value they had then.

use std::collections::{BTreeMap, BTreeSet};

use super::{hidden, is_list, resolve_mode, resolve_stored, taken, Engine};
use crate::attribute::{AttributeGroup, AttributeKind};
use crate::effect::{Entry, Stack};
use crate::palette::{GlobalValue, Palette};
use crate::patch::{Fixture, FixtureId};
use crate::playback::{Origin, Playback, PlaybackState, Track};
use crate::profile::{Mode, Profile, DIMMER};
use crate::programmer::Item;
use crate::value::{Stored, Value};

/// Emitters by the lamp or cell they are on.
type Added = BTreeSet<(Item, String)>;

/// A fixture that just got the virtual Dimmer.
pub(crate) struct Lamp<'a> {
    pub(crate) fixture: &'a Fixture,
    mode: &'a Mode,
    /// Name, old default and new default of each emitter.
    pub(crate) emitters: Vec<(String, Value, Value)>,
}

impl Lamp<'_> {
    pub(crate) fn id(&self) -> FixtureId {
        self.fixture.id
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.emitters.iter().any(|(n, ..)| n == name)
    }
}

/// The lamp of a fixture that went from nothing that dims to a virtual Dimmer, without colour.
fn gained<'a>(fixture: &'a Fixture, old: &Mode, new: &'a Mode) -> Option<Lamp<'a>> {
    let dimmed = (old.attributes.iter())
        .chain(old.cells.iter().flat_map(|c| &c.attributes))
        .any(|a| a.group == AttributeGroup::I && a.kind == AttributeKind::Htp);
    if dimmed || old.has_virtual_dimmer() || !new.has_virtual_dimmer() || new.has_colour() {
        return None;
    }
    let emitters: Vec<_> = (new.logical_attributes())
        .filter(|l| l.emitter)
        .map(|l| {
            let was = old.logical(l.name).map_or(Value::Level(0.0), |o| o.default);
            (l.name.to_string(), was, l.default)
        })
        .collect();
    (!emitters.is_empty()).then_some(Lamp {
        fixture,
        mode: new,
        emitters,
    })
}

/// The effects running in each Block cue of a playback, by index (FX-27).
fn blocked(playback: &Playback) -> Vec<(usize, Vec<Entry>)> {
    (playback.cues.iter().enumerate())
        .filter(|(_, c)| c.track == Track::Block)
        .map(|(k, _)| (k, playback.effect_state(k)))
        .filter(|(_, effects)| !effects.is_empty())
        .collect()
}

/// FX-27: the values added to a Block cue stop effects that tracked into it (`before`:
/// [`blocked`] without them). The cue gets those as its own, so they run on. After every lamp of
/// the update: an entry then goes over whole, and its members alone give the spread, also when
/// the show is opened again.
/// ponytail: a member the cue itself stopped is not in it, so the others close up at a reopen.
fn keep_effects(playback: &mut Playback, before: Vec<(usize, Vec<Entry>)>) {
    for (at, effects) in before {
        let mut put = 0;
        for mut entry in effects {
            let now = playback.effect_state(at);
            let runs = |m: &Item| {
                (now.iter()).any(|e| {
                    e.id == entry.id && e.attributes == entry.attributes && e.members.contains(m)
                })
            };
            let still: Vec<Item> = entry.members.iter().filter(|m| runs(m)).copied().collect();
            if still.len() == entry.members.len() {
                continue;
            }
            if entry.stack != Stack::Replace {
                entry.drop_members(|m| still.contains(m)); // or they would add twice
            }
            if let Some(cue) = playback.cues.get_mut(at) {
                cue.effects.insert(put, entry); // below the cue's own, as it tracked in
                put += 1;
            }
        }
    }
}

/// One emitter in each part of a lamp: the lamp itself first, then its cells.
type Parts = Vec<Option<Value>>;

/// What a list shows for one emitter as it goes through its cues (CUE-13, PRG-51): a cell its own
/// value, else the last the list held for the lamp, else what the cell kept, else the default.
/// `None` is the new default: where a look shows that, it changed.
#[derive(Clone)]
struct Shown {
    lamp: Option<Value>,
    cells: Parts,
    default: Option<Value>,
}

impl Shown {
    fn new(parts: usize, default: Option<Value>) -> Self {
        Shown {
            lamp: None,
            cells: vec![None; parts],
            default,
        }
    }

    /// On to a cue with this state.
    fn step(&mut self, state: &Parts) -> Parts {
        let mut own = state.iter().copied();
        self.lamp = own.next().flatten().or(self.lamp);
        let (lamp, default) = (self.lamp, self.default);
        let mut out = vec![lamp.or(default)];
        for (kept, own) in self.cells.iter_mut().skip(1).zip(own) {
            *kept = own.or(lamp).or(*kept);
            out.push(kept.or(default));
        }
        out
    }
}

/// `own` where it holds something, else `under`.
fn over(under: &Parts, own: &Parts) -> Parts {
    (under.iter().zip(own)).map(|(u, o)| o.or(*u)).collect()
}

/// Where the old default goes in a cue that needs one ([`Look::missing`]).
#[derive(Clone, Copy, PartialEq)]
enum Put {
    /// On the lamp where that alone does it, else on the cells that need it.
    Either,
    /// On the cells.
    Cells,
    /// On the lamp, and the cells that then differ get their own level.
    Lamp,
}

/// The cues of a playback, for one emitter.
struct Look<'a> {
    /// What each cue holds.
    held: Vec<Parts>,
    /// The cues that make up the state of each (CUE-50, 51).
    states: &'a [Vec<usize>],
    /// Whether the new Dimmer is in that state: the look has light.
    lit: &'a [bool],
    /// Per cue the cells this cue or one before it holds something for: the others show what the
    /// lamp does.
    awake: &'a [Vec<bool>],
    /// The parts that have the emitter.
    parts: Vec<usize>,
    was: Value,
}

impl Look<'_> {
    /// Bring `so_far`, the state of the cues `of`, to what the cue at `k` takes over. A list that
    /// tracks on only adds to it, so a long one is not walked again for every cue.
    fn track(&self, held: &[Parts], k: usize, (of, so_far): &mut (Vec<usize>, Parts)) {
        let cues = self.states.get(k).map_or(&[][..], Vec::as_slice);
        let before = cues.strip_suffix(&[k]).unwrap_or(cues);
        if !before.starts_with(of) {
            of.clear();
            so_far.fill(None);
        }
        for i in before.iter().skip(of.len()) {
            if let Some(cue) = held.get(*i) {
                *so_far = over(so_far, cue);
            }
        }
        *of = before.to_vec();
    }

    fn is_awake(&self, k: usize, part: usize) -> bool {
        (self.awake.get(k)).and_then(|c| c.get(part)) == Some(&true)
    }

    /// What to add, as (cue, part, value), so that every lit cue shows after the update what it
    /// did before: after the cues before it, when it is up during the update, and fired on its
    /// own where it then showed the same.
    fn missing(&self, how: Put) -> Vec<(usize, usize, Value)> {
        let parts = self.held.first().map_or(0, Vec::len);
        let mut held = self.held.clone();
        let mut tracked = (Vec::new(), vec![None; parts]);
        let mut tracked_new = tracked.clone();
        let mut old = Shown::new(parts, Some(self.was));
        let mut new = Shown::new(parts, None);
        let mut out = Vec::new();
        for (k, lit) in self.lit.iter().enumerate() {
            let Some(own) = self.held.get(k) else {
                continue;
            };
            self.track(&self.held, k, &mut tracked);
            self.track(&held, k, &mut tracked_new);
            let before = over(&tracked.1, own);
            let want = old.step(&before);
            let alone = Shown::new(parts, Some(self.was)).step(&before);
            // The cue is up during the update.
            let mut up = old.clone();
            up.default = None;
            let differs = |own: &Parts, part: usize| {
                let state = over(&tracked_new.1, own);
                let shows = |from: &Shown| from.clone().step(&state).get(part).copied().flatten();
                let want = want.get(part).copied().flatten();
                shows(&new) != want
                    || shows(&up) != want
                    || alone.get(part).copied().flatten() == want
                        && shows(&Shown::new(parts, None)) != want
            };
            let mut own = own.clone();
            if *lit {
                let any = |own: &Parts| self.parts.iter().any(|p| differs(own, *p));
                let asleep = |part: usize| part > 0 && !self.is_awake(k, part);
                let for_lamp = (self.parts.iter())
                    .find(|p| asleep(**p) && differs(&own, **p))
                    .and_then(|p| want.get(*p).copied().flatten())
                    .or_else(|| {
                        let none = before.first().is_some_and(Option::is_none);
                        (none && any(&own)).then_some(self.was)
                    })
                    .filter(|_| how != Put::Cells && own.first().is_some_and(Option::is_none));
                if let Some(v) = for_lamp {
                    let mut trial = own.clone();
                    if let Some(slot) = trial.first_mut() {
                        *slot = Some(v);
                    }
                    if how == Put::Lamp || !any(&trial) {
                        own = trial;
                        out.push((k, 0, v));
                    }
                }
                for part in &self.parts {
                    let v = want.get(*part).copied().flatten();
                    if let Some(v) = v.filter(|_| differs(&own, *part)) {
                        if let Some(slot) = own.get_mut(*part) {
                            *slot = Some(v);
                            out.push((k, *part, v));
                        }
                    }
                }
            }
            new.step(&over(&tracked_new.1, &own));
            if let Some(slot) = held.get_mut(k) {
                *slot = own;
            }
        }
        out
    }
}

/// The cues of one playback; returns those that got something (by index) and what was added.
fn cues(
    playback: &mut Playback,
    lamp: &Lamp,
    palettes: &BTreeMap<u32, Palette>,
    blocked: &[(usize, Vec<Entry>)],
) -> (BTreeSet<usize>, Added) {
    let item = Item::fixture(lamp.id());
    let (mut changed, mut added) = (BTreeSet::new(), Added::new());
    let runs = |effects: &[Entry]| {
        effects.iter().any(|e| {
            e.members.iter().any(|m| m.fixture == lamp.id())
                && e.attributes.iter().any(|n| lamp.has(n))
        })
    };
    // FX-27: an effect runs on through a Block cue, so that cue needs a Dimmer of its own.
    let touched: Vec<bool> = (playback.cues.iter().enumerate())
        .map(|(k, cue)| {
            let value = (cue.values.iter())
                .any(|(i, a)| i.fixture == lamp.id() && a.keys().any(|n| lamp.has(n)));
            let through = || {
                blocked
                    .iter()
                    .any(|(at, effects)| *at == k && runs(effects))
            };
            value || runs(&cue.effects) || through()
        })
        .collect();
    if !touched.contains(&true) {
        return (changed, added);
    }
    let states: Vec<Vec<usize>> = (0..playback.cues.len())
        .map(|k| playback.state_cues(k).map(|(i, _)| i).collect())
        .collect();
    let lit: Vec<bool> = (states.iter())
        .map(|s| s.iter().any(|i| touched.get(*i) == Some(&true)))
        .collect();
    let items: Vec<Item> = std::iter::once(item)
        .chain(
            (1..)
                .zip(&lamp.mode.cells)
                .map(|(c, _)| Item::cell(lamp.id(), c)),
        )
        .collect();
    let mut so_far = vec![false; items.len()];
    let awake: Vec<Vec<bool>> = (playback.cues.iter())
        .map(|cue| {
            for (awake, i) in so_far.iter_mut().zip(&items) {
                *awake |= cue.values.contains_key(i);
            }
            so_far.clone()
        })
        .collect();
    let mut puts: Vec<(usize, Item, &String, Value)> = Vec::new();
    for (name, was, _) in &lamp.emitters {
        let on = |i: &Item| lamp.mode.item_logical(i.cell, name).is_some();
        let own = lamp.mode.attributes.iter().any(|a| a.name == *name);
        let look = Look {
            held: (playback.cues.iter())
                .map(|cue| {
                    (items.iter())
                        .map(|i| {
                            // PAL-11: a reference is what its palette gives now.
                            let v = *cue.values.get(i)?.get(name)?;
                            on(i).then(|| {
                                resolve_stored(palettes, *i, lamp.fixture, lamp.mode, name, v)
                            })
                        })
                        .collect()
                })
                .collect(),
            states: &states,
            lit: &lit,
            awake: &awake,
            parts: (items.iter().enumerate())
                .filter(|(_, i)| if i.cell.is_none() { own } else { on(i) })
                .map(|(k, _)| k)
                .collect(),
            was: *was,
        };
        // A cell that comes into play no longer follows an effect on its lamp (PRG-51), so first
        // the way that brings in the fewest, then the one that adds the fewest other levels.
        let cost = |m: &Vec<(usize, usize, Value)>| {
            let wakes =
                |(k, part, _): &&(usize, usize, Value)| *part > 0 && !look.is_awake(*k, *part);
            (
                m.iter().filter(wakes).count(),
                m.iter().filter(|(.., v)| v != was).count(),
            )
        };
        let mut missing = look.missing(Put::Either);
        for how in [Put::Cells, Put::Lamp] {
            if cost(&missing) > (0, 0) {
                let other = look.missing(how);
                if cost(&other) < cost(&missing) {
                    missing = other;
                }
            }
        }
        puts.extend(
            (missing.into_iter()).filter_map(|(k, part, v)| Some((k, *items.get(part)?, name, v))),
        );
    }
    for (k, on, name, v) in puts {
        if let Some(cue) = playback.cues.get_mut(k) {
            (cue.values.entry(on).or_default()).insert(name.clone(), Stored::Value(v));
            // CUE-61: never both on and off.
            if let Some(off) = cue.dormant.get_mut(&on) {
                off.remove(name);
            }
            cue.dormant.retain(|_, a| !a.is_empty());
            added.insert((on, name.clone()));
            changed.insert(k);
        }
    }
    for (k, cue) in playback.cues.iter_mut().enumerate() {
        if touched.get(k) == Some(&true) {
            let held = cue.values.entry(item).or_default();
            if !held.contains_key(DIMMER) {
                held.insert(DIMMER.to_string(), Stored::Value(Value::Level(1.0)));
                changed.insert(k);
            }
        }
    }
    (changed, added)
}

/// A playback that is up: where it releases to follows the new default, as `held` does (LIB-25);
/// an emitter added here releases to the value it was added at.
fn origins(state: &mut PlaybackState, lamp: &Lamp, added: &Added) {
    for (item, attributes) in &mut state.from {
        if item.fixture != lamp.id() {
            continue;
        }
        for (name, was, now) in &lamp.emitters {
            if added.contains(&(*item, name.clone())) {
                continue;
            }
            if let Some(o) = attributes.get_mut(name).filter(|o| o.value == *was) {
                o.value = *now;
            }
        }
    }
    for (item, name) in added {
        let Some((_, was, _)) = lamp.emitters.iter().find(|(n, ..)| n == name) else {
            continue;
        };
        let origin = Origin {
            value: *was,
            lag: 0.0,
        };
        (state.from.entry(*item).or_default())
            .entry(name.clone())
            .or_insert(origin);
    }
}

/// Where an emitter comes from, and how far it is, when the playback that shows it is still
/// taking it (LIB-25) and no other holds it.
fn on_its_way(
    playbacks: &BTreeMap<u32, Playback>,
    states: &BTreeMap<u32, PlaybackState>,
    item: Item,
    name: &str,
    now: f64,
) -> Option<(f32, Value)> {
    let all = || {
        states.iter().filter_map(|(id, state)| {
            let p = playbacks.get(id)?;
            let (k, order, from) = taken(p, state, item, name, AttributeGroup::C, now)?;
            Some((p.priority, order, k, from))
        })
    };
    if all().any(|(_, _, k, _)| k >= 1.0) {
        return None;
    }
    let (_, _, k, from) = all().max_by_key(|(priority, order, ..)| (*priority, *order))?;
    Some((k, from?))
}

/// A palette, at each level that holds an emitter of the lamp above 0; `true` when it got
/// something. `alone`: every patched lamp of the type gained the Dimmer; else what is shared would
/// put another mode's own dimmer at full, so the lamp gets it for itself.
fn palette(p: &mut Palette, lamp: &Lamp, alone: bool) -> bool {
    let (id, key) = (lamp.id(), &lamp.fixture.profile);
    let lit = |a: &BTreeMap<String, Value>| a.iter().any(|(n, v)| lamp.has(n) && v.level() > 0.0);
    let mut changed = false;
    let global = p
        .global
        .iter()
        .any(|(n, v)| matches!(v, GlobalValue::Value(v) if lamp.has(n) && v.level() > 0.0));
    let of_type = p.shared.get(key).is_some_and(lit)
        || (p.shared_cells.get(key)).is_some_and(|c| c.values().any(lit));
    let typed = global || of_type;
    if typed && alone {
        let shared = p.shared.entry(key.clone()).or_default();
        for (name, was, _) in &lamp.emitters {
            if !p.global.contains_key(name) && !shared.contains_key(name) {
                shared.insert(name.clone(), *was);
                changed = true;
            }
        }
        if !shared.contains_key(DIMMER) {
            shared.insert(DIMMER.to_string(), Value::Level(1.0));
            changed = true;
        }
    }
    if typed && !alone || p.fixtures.iter().any(|(i, a)| i.fixture == id && lit(a)) {
        let item = Item::fixture(id);
        let missing: Vec<_> = (lamp.emitters.iter())
            .filter(|(n, ..)| p.resolve(item, lamp.fixture, lamp.mode, n).is_none())
            .map(|(n, was, _)| (n.clone(), *was))
            .collect();
        let own = p.fixtures.entry(item).or_default();
        for (name, was) in missing {
            own.insert(name, was);
            changed = true;
        }
        if !own.contains_key(DIMMER) {
            own.insert(DIMMER.to_string(), Value::Level(1.0));
            changed = true;
        }
    }
    changed
}

/// The emitters of the lamp that a cue holds in `new` and the same cue does not in `old`.
fn gone_on(old: &Playback, new: &Playback, lamp: &Lamp) -> Added {
    let mut out = Added::new();
    for cue in &new.cues {
        let Some(before) = old.cues.iter().find(|o| o.number == cue.number) else {
            continue;
        };
        for (item, held) in cue.values.iter().filter(|(i, _)| i.fixture == lamp.id()) {
            let had = |n: &String| before.values.get(item).is_some_and(|a| a.contains_key(n));
            let names = held.keys().filter(|n| lamp.has(n) && !had(n));
            out.extend(names.map(|n| (*item, n.clone())));
        }
    }
    out
}

impl Engine {
    /// PAT-54, UNDO-10: undo or redo of such an update under a playback that is up: where it
    /// releases to goes back, or forward again, with the profile. Before `playbacks` is replaced
    /// by `next`; `old` and `was` are the profiles and fixtures from before the step.
    pub(super) fn restore_origins(
        &mut self,
        old: &BTreeMap<String, Profile>,
        was: &BTreeMap<FixtureId, Fixture>,
        next: &BTreeMap<u32, Playback>,
    ) {
        let now = self.last_tick.unwrap_or(0.0);
        for (id, fixture) in &self.fixtures {
            let Some(before) = (was.get(id))
                .filter(|o| (&o.profile, &o.mode) == (&fixture.profile, &fixture.mode))
                .and_then(|o| resolve_mode(old, o))
            else {
                continue;
            };
            let Some(after) = resolve_mode(&self.profiles, fixture) else {
                continue;
            };
            let forward = gained(fixture, before, after);
            let undone = forward.is_none();
            let Some(lamp) = forward.or_else(|| {
                let mut lamp = gained(fixture, after, before)?;
                for (_, was, now) in &mut lamp.emitters {
                    std::mem::swap(was, now);
                }
                Some(lamp)
            }) else {
                continue;
            };
            if undone {
                for (name, was, to) in &lamp.emitters {
                    let shown = |item| on_its_way(&self.playbacks, &self.states, item, name, now);
                    for (item, held) in (self.held.iter_mut()).filter(|(i, _)| i.fixture == *id) {
                        // On the lamp itself a fade that has not begun is done (`refresh_held`).
                        let from = shown(*item)
                            .filter(|(k, v)| *v == *was && (*k > 0.0 || item.cell.is_some()));
                        if let (Some((k, _)), Some(v)) = (from, held.get_mut(name)) {
                            let step = (to.level() - was.level()) * (1.0 - k);
                            *v = Value::Level((v.level() + step).clamp(0.0, 1.0));
                        }
                    }
                    for state in self.states.values_mut() {
                        state.run.rebase(*id, name, *was, *to);
                    }
                }
            }
            for (id, state) in self.states.iter_mut().filter(|(_, s)| s.is_active()) {
                // CUE-72: a raised cue is not in `next`; it goes with its list.
                let id = match self.unfold {
                    Some((list, _)) if hidden(*id) => list,
                    _ => *id,
                };
                if let (Some(o), Some(n)) = (self.playbacks.get(&id), next.get(&id)) {
                    origins(state, &lamp, &gone_on(o, n, &lamp));
                }
            }
        }
    }

    /// PAT-54: after the profile copy changed (`old` is what it was), in the same edit.
    pub(super) fn keep_looks(&mut self, ids: &[FixtureId], old: &BTreeMap<String, Profile>) {
        let lamps: Vec<Lamp> = (ids.iter())
            .filter_map(|id| {
                let fixture = self.fixtures.get(id)?;
                let new = resolve_mode(&self.profiles, fixture)?;
                gained(fixture, resolve_mode(old, fixture)?, new)
            })
            .collect();
        if lamps.is_empty() {
            return;
        }
        let mut cue_count: BTreeSet<(u32, usize)> = BTreeSet::new();
        let mut palette_count: BTreeSet<u32> = BTreeSet::new();
        let alone = lamps.len() == ids.len();
        let now = self.last_tick.unwrap_or(0.0);
        let effects: BTreeMap<u32, _> = (self.playbacks.iter())
            .map(|(id, p)| (*id, blocked(p)))
            .collect();
        for lamp in &lamps {
            for (&id, playback) in &mut self.playbacks {
                let running = effects.get(&id).map_or(&[][..], Vec::as_slice);
                let (changed, added) = cues(playback, lamp, &self.palettes, running);
                if let Some(state) = self.states.get_mut(&id).filter(|s| s.is_active()) {
                    origins(state, lamp, &added);
                    // What the look now holds is on stage before the next tick: an Undo in the same
                    // tick must not take the new default for it.
                    for (item, name) in &added {
                        let look = taken(playback, state, *item, name, AttributeGroup::C, now)
                            .filter(|(k, ..)| *k > 0.0 && !is_list(playback));
                        let emitter = lamp.emitters.iter().find(|(n, ..)| n == name);
                        let held = self.held.get_mut(item).and_then(|a| a.get_mut(name));
                        if let (Some(_), Some((_, was, to)), Some(v)) = (look, emitter, held) {
                            if *v == *to {
                                *v = *was;
                            }
                        }
                    }
                    // CUE-53: a running list puts its current state on stage at the next tick.
                    if !changed.is_empty() && is_list(playback) {
                        state.run.edited = true;
                    }
                }
                if !hidden(id) {
                    cue_count.extend(changed.into_iter().map(|k| (id, k)));
                }
            }
        }
        for (id, before) in effects {
            if let Some(playback) = self.playbacks.get_mut(&id) {
                keep_effects(playback, before);
            }
        }
        // After the cues, which read them.
        for lamp in &lamps {
            for (&id, p) in &mut self.palettes {
                if palette(p, lamp, alone) {
                    palette_count.insert(id);
                }
            }
            self.programmer.add_dimmer(lamp);
            if let Some(frozen) = &mut self.blind {
                frozen.add_dimmer(lamp);
            }
            if let Some(editing) = &mut self.editing {
                editing.set_aside.add_dimmer(lamp);
            }
        }
        let many = |n: usize, what: &str| {
            (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }))
        };
        let got: Vec<String> = [
            many(cue_count.len(), "cue"),
            many(palette_count.len(), "palette"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !got.is_empty() {
            (self.notices).push(format!("Added Dimmer to {}", got.join(" and ")));
        }
    }
}
