//! PAT-54: an update that gives a lamp with only emitters its virtual Dimmer keeps the looks.
//! What was stored said nothing about a Dimmer, so it would play dark; it gets the Dimmer at full,
//! and the emitters it did not hold stay at the value they had then.

use std::collections::{BTreeMap, BTreeSet};

use super::{hidden, is_list, resolve_mode, resolve_stored, Engine};
use crate::attribute::{AttributeGroup, AttributeKind};
use crate::effect::{Entry, Stack};
use crate::palette::{GlobalValue, Palette};
use crate::patch::{Fixture, FixtureId};
use crate::playback::{Origin, Playback, PlaybackState, Track, Values};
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

/// What a cue holds for an emitter of `part`, the lamp or a cell: a cell follows its lamp
/// (PRG-51). With the item it is stored on.
fn held_by(values: &Values, part: Item, name: &str) -> Option<(Item, Stored)> {
    let on = |i: Item| Some((i, *values.get(&i)?.get(name)?));
    on(part).or_else(|| on(Item::fixture(part.fixture)))
}

/// The cues of one playback; returns those that got something (by index) and what was added.
fn cues(
    playback: &mut Playback,
    lamp: &Lamp,
    palettes: &BTreeMap<u32, Palette>,
) -> (BTreeSet<usize>, Added) {
    let item = Item::fixture(lamp.id());
    let (mut changed, mut added) = (BTreeSet::new(), Added::new());
    // Each emitter with the parts of the lamp that have it: its cells, else the lamp.
    let emitters: Vec<(&String, Value, Vec<Item>)> = (lamp.emitters.iter())
        .map(|(name, was, _)| {
            let own = lamp.mode.attributes.iter().any(|a| a.name == *name);
            let cells = (1..).zip(&lamp.mode.cells).map(|(c, _)| c);
            let mut parts: Vec<Item> = cells
                .filter(|c| !own && lamp.mode.item_logical(Some(*c), name).is_some())
                .map(|c| Item::cell(lamp.id(), c))
                .collect();
            if parts.is_empty() {
                parts.push(item);
            }
            (name, *was, parts)
        })
        .collect();
    // What the cues so far held before the update: LTP, so it stays where nothing tracks too. At
    // the old default it counts as not held: that value would follow the new default (LIB-25).
    let mut stays = Added::new();
    for k in 0..playback.cues.len() {
        // What the cue takes over from cues before it (CUE-50, 51); those were done first.
        let mut covered = stays.clone();
        for (_, c) in playback.state_cues(k).filter(|(i, _)| *i < k) {
            for (name, _, parts) in &emitters {
                let held = parts
                    .iter()
                    .filter(|p| held_by(&c.values, **p, name).is_some());
                covered.extend(held.map(|p| (*p, (*name).clone())));
            }
        }
        let Some(cue) = playback.cues.get_mut(k) else {
            continue;
        };
        for (name, was, parts) in &emitters {
            for part in parts {
                let Some((on, v)) = held_by(&cue.values, *part, name) else {
                    continue;
                };
                // PAL-11: a reference is what its palette gives now.
                let v = resolve_stored(palettes, on, lamp.fixture, lamp.mode, name, v);
                let key = (*part, (*name).clone());
                covered.insert(key.clone());
                if v == *was {
                    stays.remove(&key);
                } else {
                    stays.insert(key);
                }
            }
        }
        let value = (cue.values.iter())
            .any(|(i, a)| i.fixture == lamp.id() && a.keys().any(|n| lamp.has(n)));
        let effect = cue.effects.iter().any(|e| {
            e.members.iter().any(|m| m.fixture == lamp.id())
                && e.attributes.iter().any(|n| lamp.has(n))
        });
        if !value && !effect {
            continue;
        }
        let held = cue.values.entry(item).or_default();
        if !held.contains_key(DIMMER) {
            held.insert(DIMMER.to_string(), Stored::Value(Value::Level(1.0)));
            changed.insert(k);
        }
        for (name, was, parts) in &emitters {
            let mut missing: Vec<Item> = (parts.iter())
                .filter(|p| !covered.contains(&(**p, (*name).clone())))
                .copied()
                .collect();
            if missing.len() == parts.len() {
                missing = vec![item]; // no cell has one of its own: once, for the lamp
            }
            for part in missing {
                let held = cue.values.entry(part).or_default();
                held.insert((*name).clone(), Stored::Value(*was));
                // CUE-61: never both on and off; on, it is as dark as off was.
                if let Some(off) = cue.dormant.get_mut(&part) {
                    off.remove(*name);
                }
                added.insert((part, (*name).clone()));
                changed.insert(k);
            }
        }
        cue.dormant.retain(|_, a| !a.is_empty());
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
            let Some(lamp) = forward.or_else(|| {
                let mut lamp = gained(fixture, after, before)?;
                for (_, was, now) in &mut lamp.emitters {
                    std::mem::swap(was, now);
                }
                Some(lamp)
            }) else {
                continue;
            };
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
        let effects: Vec<_> = (self.playbacks.iter())
            .map(|(id, p)| (*id, blocked(p)))
            .collect();
        for lamp in &lamps {
            for (&id, playback) in &mut self.playbacks {
                let (changed, added) = cues(playback, lamp, &self.palettes);
                if let Some(state) = self.states.get_mut(&id).filter(|s| s.is_active()) {
                    origins(state, lamp, &added);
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
