//! Letting go (ENG-30, PBK-47, FX-108): the one way a playback leaves the stage. What it shows by itself is
//! captured and stays a source of the merge until its time is up ([`put_falls`]).

use super::*;

/// FX-108: a playback as it was just before it was let go, and the time its fall got.
#[derive(Debug)]
pub(super) struct WasOn {
    state: PlaybackState,
    fx: Option<CueFx>,
    duration: f32,
}

/// What one capture reads besides its playback: who goes with it, the empty programmer and the cells in play.
struct Capture<'a> {
    going: &'a [PlaybackId],
    on_stage: Option<u64>,
    none: &'a Programmer,
    cells: &'a BTreeSet<Item>,
    now: Timestamp,
}

fn no_highlight() -> Highlight {
    Highlight {
        on: false,
        targets: Vec::new(),
        others: Vec::new(),
        lowlight: 0.0,
    }
}

fn cells_of(cells: &BTreeSet<Item>, id: FixtureId) -> impl Iterator<Item = (Item, u16)> + '_ {
    (cells.range(Item::cell(id, 0)..=Item::cell(id, u16::MAX)))
        .filter_map(|&item| Some((item, item.cell?)))
}

impl Engine {
    /// PBK-52: each with its own release time.
    pub(super) fn release_times(&self, ids: &[PlaybackId]) -> Vec<(PlaybackId, f32)> {
        (ids.iter())
            .map(|&id| {
                let own = self.playbacks.get(&id).and_then(|p| p.release_time);
                (id, own.unwrap_or(self.settings.release_time))
            })
            .collect()
    }

    /// ENG-30: let `going` go, each over its time (0 is at once); `all` as `kill_playback` (false: the release
    /// mask). Releases within one tick go as one in any order: what was let go since the last tick is put back as
    /// it was and goes again, with the others.
    pub(super) fn let_go(&mut self, going: &[(PlaybackId, f32)], all: bool, now: Timestamp) {
        let going: Vec<_> = (going.iter().copied())
            .filter(|g| self.states.get(&g.0).is_some_and(PlaybackState::is_active))
            .collect();
        if going.is_empty() {
            return;
        }
        let mut gone = self.gone.take();
        // `None` during a tick, where no activation is ignored and every release has its own moment.
        let on_stage = gone.is_some().then_some(self.tick_seq);
        let seen = |state: &PlaybackState| {
            (state.activated).is_some_and(|a| on_stage.is_none_or(|last| a <= last))
        };
        // FX-108: between two ticks the fades of the looks and the effect clocks are brought to `now` first, so a look
        // goes from where it is then. A list or a chase steps in a tick only, but for one that goes now.
        if on_stage.is_some() {
            self.timers_to(&going, now, &seen);
            self.run_clocks_to(now);
        }
        // So are the falls that ran already, as they were before a release since the last tick acted on them.
        for fall in self.states.values_mut().flat_map(|s| &mut s.falls) {
            if let Some((entries, cells)) = fall.before.take() {
                (fall.entries, fall.cells) = (entries, cells);
            }
        }
        // What is captured: what goes and was on stage, and what went before since the last tick.
        let mut falling = Vec::new();
        let mut back = Vec::new();
        for (&id, was) in gone.iter().flatten() {
            if going.iter().any(|g| g.0 == id) || !self.playbacks.contains_key(&id) {
                continue;
            }
            let Some(state) = self.states.get_mut(&id).filter(|s| !s.is_active()) else {
                continue;
            };
            let mut before = was.state.clone();
            before.falls = state.falls.clone();
            // Its falls of this moment are worked out anew; an empty one shows its dips and stays.
            (before.falls).retain(|f| f.start.is_some() || f.entries.is_empty());
            let own = std::mem::replace(state, before);
            let own_fx = match &was.fx {
                Some(fx) => self.cue_fx.insert(id, fx.clone()),
                None => self.cue_fx.remove(&id),
            };
            back.push((id, own, own_fx));
            falling.push((id, was.duration));
        }
        for &(id, duration) in &going {
            let Some(state) = self.states.get(&id).filter(|s| seen(s)) else {
                continue;
            };
            falling.push((id, duration));
            if let Some(gone) = &mut gone {
                let was = WasOn {
                    state: state.clone(),
                    fx: self.cue_fx.get(&id).cloned(),
                    duration,
                };
                gone.insert(id, was);
            }
        }
        let (falls, lowered) = self.capture_all(&falling, on_stage, now);
        for (id, n, item, name, level) in lowered {
            let fall = (self.states.get_mut(&id)).and_then(|s| s.falls.get_mut(n));
            let Some(fall) = fall else { continue };
            if on_stage.is_some() && fall.before.is_none() {
                fall.before = Some((fall.entries.clone(), fall.cells.clone()));
            }
            match name {
                Some(name) => {
                    let whole = (fall.entries.get(&Item::fixture(item.fixture)))
                        .and_then(|a| a.get(&name))
                        .copied();
                    let of = fall.entries.entry(item).or_default();
                    if let Some(held) = of.get(&name).copied().or(whole) {
                        of.insert(name, Held { level, ..held });
                    }
                }
                None => {
                    fall.cells.insert(item, level);
                }
            }
        }
        for (id, mut own, own_fx) in back {
            if let Some(state) = self.states.get_mut(&id) {
                own.falls = std::mem::take(&mut state.falls);
                *state = own;
            }
            match own_fx {
                Some(fx) => self.cue_fx.insert(id, fx),
                None => self.cue_fx.remove(&id),
            };
        }
        for (id, fall) in falls {
            // One that gave no light leaves nothing behind; `keep_dips` has a fall of its own.
            let gives = !fall.entries.is_empty() || !fall.cells.is_empty();
            if let Some(state) = self.states.get_mut(&id).filter(|_| gives) {
                state.falls.push(fall);
            }
        }
        self.gone = gone;
        for (id, duration) in going {
            let on_stage = self.states.get(&id).is_some_and(seen);
            let dips = self.take_dips(id, duration, now, on_stage);
            self.kill_playback(id, all, None);
            self.keep_dips(id, dips, now);
        }
        self.note(now);
    }

    /// The timers of what is on stage at `now` (PBK-15..17), of a list or chase only when it is among `going`: the others
    /// would lose a Go or an end that waits for the tick. What reaches its kill point is left to the tick.
    fn timers_to(
        &mut self,
        going: &[(PlaybackId, f32)],
        now: Timestamp,
        seen: &dyn Fn(&PlaybackState) -> bool,
    ) {
        let tempos: BTreeMap<PlaybackId, f32> = (going.iter())
            .filter_map(|g| self.playbacks.get(&g.0))
            .filter(|p| p.kind == PlaybackKind::Chase)
            .map(|p| (p.id, self.chase_bpm(&p.chase)))
            .collect();
        let mut cx = Update {
            playbacks: &self.playbacks,
            fixtures: &self.fixtures,
            profiles: &self.profiles,
            palettes: &self.palettes,
            held: &self.held,
            covers: &self.covers,
            cue_fx: &self.cue_fx,
            seq: &mut self.activation_seq,
            tempos: &tempos,
            copy: false,
            before: None,
        };
        for (&id, state) in self.states.iter_mut().filter(|(_, s)| seen(s)) {
            let look = self.playbacks.get(&id).is_some_and(|p| !is_list(p));
            if look || going.iter().any(|g| g.0 == id) {
                update_state(&mut cx, id, state, now, &mut Updated::default());
            }
        }
    }

    /// The effect clocks at `now`, as the next tick would set them.
    fn run_clocks_to(&mut self, now: Timestamp) {
        let mut fx = std::mem::take(&mut self.cue_fx);
        for (id, f) in fx.iter_mut() {
            let owner = self.playbacks.get(id);
            let state = self.states.get(id);
            let level = state.map_or(0.0, PlaybackState::effective_level);
            for r in f.runs.iter_mut().filter(|r| now > r.last) {
                self.advance_run(r, owner, level, now);
            }
            let again = state.is_some_and(PlaybackState::is_active);
            for fall in f.falling.iter_mut().filter(|f| now > f.run.last) {
                let level = if again { level } else { fall.level };
                self.advance_run(&mut fall.run, owner, level, now);
            }
        }
        self.cue_fx = fx;
    }

    fn sources<'a>(
        &'a self,
        programmer: &'a Programmer,
        swop_owner: Option<PlaybackId>,
    ) -> (MergeSources<'a>, EffectSources<'a>) {
        let sources = MergeSources {
            playbacks: &self.playbacks,
            states: &self.states,
            programmer,
            palettes: &self.palettes,
            swop_owner,
            only: None,
            cell: None,
        };
        let effects = EffectSources {
            programmer: &programmer.effects,
            live: &self.effect_live,
            programmer_activated: programmer.activated(),
            palettes: &self.palettes,
            playbacks: &self.playbacks,
            states: &self.states,
            cue_fx: &self.cue_fx,
            swop_owner,
            swop_shapes: self.settings.swop_shapes,
            size_factors: self.size_factors(),
            only: None,
            on_stage: None,
            own: None,
        };
        (sources, effects)
    }

    /// The light of one attribute as the tick has it, without Highlight, zones, Grand Master and group masters.
    fn pass_of(
        &self,
        (sources, effects): (&MergeSources, &EffectSources),
        (fixture, mode, l): (&Fixture, &Mode, &LogicalAttribute),
        cell: Option<u16>,
        now: Timestamp,
    ) -> Out {
        let groups = BTreeMap::new();
        let masters = GroupMasters {
            sources,
            groups: &groups,
            any: false,
        };
        let highlight = no_highlight();
        let zones = ZoneLive::default();
        let pass = Pass {
            sources,
            masters: &masters,
            highlight: &highlight,
            effects,
            zones: &zones,
            grand_master: 1.0,
            dbo: false,
            now,
        };
        match cell {
            Some(c) => pass.cell_value(fixture, mode, l, c, &BTreeMap::new(), None),
            None => pass.fixture_value(fixture, mode, l, 1.0, &BTreeMap::new(), None),
        }
    }

    /// The falls of `falling` (with their times), and what the effects that go made of the falls already running:
    /// (playback, place in its falls, item, attribute or `None` for a cell's factor, the level now).
    #[allow(clippy::type_complexity)]
    fn capture_all(
        &self,
        falling: &[(PlaybackId, f32)],
        on_stage: Option<u64>,
        now: Timestamp,
    ) -> (
        Vec<(PlaybackId, Fall)>,
        Vec<(PlaybackId, usize, Item, Option<String>, f32)>,
    ) {
        let going: Vec<PlaybackId> = falling.iter().map(|g| g.0).collect();
        let none = Programmer::default();
        let cells = self.cells_in_play(&Highlight::new(
            self.highlight,
            self.stage(),
            self.settings.lowlight_level,
        ));
        let cx = Capture {
            going: &going,
            on_stage,
            none: &none,
            cells: &cells,
            now,
        };
        let mut falls: Vec<(PlaybackId, Fall)> = (falling.iter())
            .map(|&(id, duration)| (id, self.capture(&cx, id, duration)))
            .collect();
        // What goes by itself: who stands on a cell is judged live.
        let holders: Vec<_> = (going.iter())
            .filter_map(|&id| Some((id, self.playbacks.get(&id)?, self.states.get(&id)?)))
            .collect();
        let swop = self.swop_owner.filter(|o| going.contains(o));
        let (mut all, mut effects) = self.sources(&none, swop);
        all.only = Some((&holders, &[]));
        effects.only = Some(&going);
        effects.on_stage = on_stage;
        let mut lowered = self.lowered(&effects, &cells, now);
        // FX-108: the virtual cell Dimmers. Where what goes had a level or an effect on the cell, a new fall keeps
        // what that gives it, and one that runs already takes over the light on stage.
        let (stage, _) = self.sources(self.stage(), self.swop_owner);
        // A new fall also keeps what a fall that runs already raises there.
        let level = |cell: Item, new: bool| {
            let on = |f: &(_, Fall)| {
                f.1.entries
                    .get(&cell)
                    .is_some_and(|a| a.contains_key(DIMMER))
            };
            let running = self.states.values().flat_map(|s| &s.falls).any(|f| {
                f.left(now) > 0.0 && f.entries.get(&cell).is_some_and(|a| a.contains_key(DIMMER))
            });
            falls.iter().any(on) || (new && running)
        };
        let effect = |cell: Item, dips: bool| {
            let runs = going.iter().filter_map(|id| self.cue_fx.get(id));
            runs.flat_map(|fx| &fx.runs).any(|r| {
                r.index(cell, DIMMER).is_some()
                    && (dips || !is_dip(&self.palettes, &r.entry, r.htp_only))
            })
        };
        let master = |f: &Fall| {
            (f.entries.iter())
                .filter(|(item, a)| item.cell.is_none() && a.contains_key(DIMMER))
                .map(|(item, _)| item.fixture)
                .collect::<Vec<_>>()
        };
        let factor = |sources: &MergeSources, fixture: FixtureId, older: Option<&Fall>| {
            let mut out = Vec::new();
            let Some((fixture_of, mode)) = self.lamp(fixture) else {
                return out;
            };
            for (cell, c) in cells_of(&cells, fixture) {
                let l = (mode.cell_attributes(c))
                    .find(|l| l.name == DIMMER && mode.virtual_cell_dimmer(c));
                let new = older.is_none();
                let acts = level(cell, new) || effect(cell, new);
                let Some(l) = l.filter(|_| acts || new) else {
                    continue;
                };
                let lamp = (fixture_of, mode, &l);
                let on = self.pass_of((sources, &effects), lamp, Some(c), now);
                let under = on.factor.map_or(on.value.level(), |o| {
                    older.map_or(o.shown, |fall| o.factor(fall))
                });
                let under = stacked(&effects, lamp, cell, under, now);
                // A new fall also keeps what only holds the cell down, a dip that stays.
                if acts || under < 1.0 - 1e-5 {
                    out.push((cell, under));
                }
            }
            out
        };
        for (&id, state) in &self.states {
            for (n, fall) in state.falls.iter().enumerate() {
                if fall.left(now) > 0.0 {
                    for lamp in master(fall) {
                        let cells = factor(&stage, lamp, Some(fall));
                        lowered.extend(cells.into_iter().map(|(c, f)| (id, n, c, None, f)));
                    }
                }
            }
        }
        let new: Vec<_> = (falls.iter())
            .map(|f| {
                let cells = master(&f.1).into_iter().flat_map(|l| factor(&all, l, None));
                cells.collect::<Vec<_>>()
            })
            .collect();
        for (fall, cells) in falls.iter_mut().zip(new) {
            fall.1.cells.extend(cells);
        }
        (falls, lowered)
    }

    fn lamp(&self, id: FixtureId) -> Option<(&Fixture, &Mode)> {
        let fixture = self.fixtures.get(&id)?;
        Some((fixture, resolve_mode(&self.profiles, fixture)?))
    }

    /// What playback `id` shows by itself on every `Htp` attribute of what it holds: the ordinary merge with it as
    /// the only source of levels and shapes, no programmer, the dips, and the layers of what goes.
    fn capture(&self, cx: &Capture, id: PlaybackId, duration: f32) -> Fall {
        let mut fall = Fall {
            start: None,
            duration,
            entries: BTreeMap::new(),
            cells: BTreeMap::new(),
            before: None,
        };
        let (Some(p), Some(state)) = (self.playbacks.get(&id), self.states.get(&id)) else {
            return fall;
        };
        let holder = [(id, p, state)];
        // A held Swop counts only when it is its own.
        let (mut sources, mut effects) =
            self.sources(cx.none, self.swop_owner.filter(|&o| o == id));
        sources.only = Some((&holder, &[]));
        (effects.only, effects.own, effects.on_stage) = (Some(cx.going), Some(id), cx.on_stage);
        let shows = |fixture: &Fixture, mode: &Mode, l: &LogicalAttribute, item: Item| {
            let merge = |parts, exclude: &Excluded| {
                let at = (item.cell, exclude, Parts::Levels);
                let levels = !matches!(parts, Parts::Falls(_));
                levels
                    .then(|| merge_attribute(&sources, fixture, mode, l, cx.now, at, None))
                    .flatten()
            };
            let merged = merge(Parts::All, &|_| false);
            let base = merged.map_or(Value::Level(0.0), |c| c.value);
            let dipped = std::cell::Cell::new(Dipped::of(merged));
            let v = with_effect(
                &effects,
                item,
                (l.name, l.group, true, l.default != Value::Level(0.0)),
                (base, merged),
                1.0,
                cx.now,
                (also_dipped(mode, item, l.name), None, &dipped),
                (&merge, &|s| {
                    resolve_stored(effects.palettes, item, fixture, mode, l.name, s)
                }),
            );
            let (level, d) = (v.unwrap_or(base).level(), dipped.get());
            let at = p.priority as usize;
            let cover = d
                .covers
                .get(at)
                .map_or(0.0, |&c| c.max(d.light.cover(p.priority)));
            // FX-24: a relative effect alone gives no light, it moves that of another.
            let own = merged.is_some() || cover > 0.0;
            Held {
                level: if own { level } else { 0.0 },
                cover,
                under: 0.0,
            }
        };
        let gives = |h: &Held| h.level > 0.0 || h.cover > 0.0;
        for (&fixture_id, fixture) in &self.fixtures {
            let Some((_, mode)) = self
                .lamp(fixture_id)
                .filter(|_| effects.holds(id, fixture_id))
            else {
                continue;
            };
            let item = Item::fixture(fixture_id);
            for l in mode.logical_attributes() {
                if l.kind != AttributeKind::Htp {
                    continue;
                }
                let held = shows(fixture, mode, &l, item);
                if gives(&held) {
                    let of = fall.entries.entry(item).or_default();
                    of.insert(l.name.to_string(), held);
                }
            }
            for (cell, c) in cells_of(cx.cells, fixture_id) {
                for l in mode.cell_attributes(c) {
                    if l.kind != AttributeKind::Htp {
                        continue;
                    }
                    let held = if l.name == DIMMER && mode.virtual_cell_dimmer(c) {
                        // PRG-47: it rises to full from what it stores, also from 0.
                        let at = (Some(c), &(|_| false) as &Excluded, Parts::Levels);
                        merge_attribute(&sources, fixture, mode, &l, cx.now, at, None).map(|m| {
                            Held {
                                level: m.value.level(),
                                cover: 1.0,
                                under: 0.0,
                            }
                        })
                    } else {
                        // A cell with the attribute for real: also its 0 where its fixture has an entry.
                        let real = mode.cell(c).and_then(|x| x.attribute(l.name)).is_some();
                        let of_fixture =
                            (fall.entries.get(&item)).is_some_and(|a| a.contains_key(l.name));
                        real.then(|| shows(fixture, mode, &l, cell))
                            .filter(|h| of_fixture || gives(h))
                    };
                    if let Some(held) = held {
                        let of = fall.entries.entry(cell).or_default();
                        of.insert(l.name.to_string(), held);
                    }
                }
            }
        }
        fall
    }

    /// The falls already running, where a relative effect that goes acted on them: what it made of them, if that
    /// is lower.
    fn lowered(
        &self,
        effects: &EffectSources,
        cells: &BTreeSet<Item>,
        now: Timestamp,
    ) -> Vec<(PlaybackId, usize, Item, Option<String>, f32)> {
        let mut out = Vec::new();
        for (&id, state) in &self.states {
            for (n, fall) in state.falls.iter().enumerate() {
                let k = fall.left(now);
                if k <= 0.0 {
                    continue;
                }
                let through = |item: Item, name: &str, v: f32| {
                    let (fixture, mode) = self.lamp(item.fixture)?;
                    let l = (mode.item_logical(item.cell, name))
                        .filter(|l| l.kind == AttributeKind::Htp)?;
                    let new = stacked(effects, (fixture, mode, &l), item, v, now);
                    // Below this the difference is rounding.
                    (new < v - 1e-5).then_some(new)
                };
                for (&item, attributes) in &fall.entries {
                    for (name, held) in attributes {
                        let virtual_dimmer = name == DIMMER
                            && (item.cell.zip(self.lamp(item.fixture)))
                                .is_some_and(|(c, l)| l.1.virtual_cell_dimmer(c));
                        let new = through(item, name, held.level * k);
                        if let Some(new) = new.filter(|_| !virtual_dimmer) {
                            out.push((id, n, item, Some(name.clone()), new / k));
                        }
                        // A cell in play that shows its fixture's level gets one of its own where it stands lower.
                        for (cell, c) in
                            cells_of(cells, item.fixture).filter(|_| item.cell.is_none())
                        {
                            let real = (self.lamp(item.fixture))
                                .and_then(|l| l.1.cell(c)?.attribute(name))
                                .is_some();
                            let own =
                                (fall.entries.get(&cell)).is_some_and(|a| a.contains_key(name));
                            let new = through(cell, name, held.level * k).filter(|_| real && !own);
                            out.extend(new.map(|v| (id, n, cell, Some(name.clone()), v / k)));
                        }
                    }
                }
                for (&cell, &factor) in &fall.cells {
                    if let Some(new) = through(cell, DIMMER, factor) {
                        out.push((id, n, cell, None, new));
                    }
                }
            }
        }
        out
    }

    /// ENG-30, *does not come back*: each falling level notes how far the falls above it cover it now. Those of
    /// playbacks as if no Swop were held, the programmer's by what a held Swop leaves lit.
    pub(super) fn note(&mut self, now: Timestamp) {
        let stage = self.stage();
        // With one priority nothing falls over anything else (a timeline jump lets many go, TML-09).
        let mut falling = (self.states.iter())
            .filter(|(_, s)| !s.falls.is_empty())
            .filter_map(|(id, _)| self.playbacks.get(id).map(|p| p.priority))
            .chain((!stage.clearings().is_empty()).then_some(Priority::Programmer));
        let first = falling.next();
        if falling.all(|p| Some(p) == first) {
            return;
        }
        // A cell in play without an entry of its own gets its fixture's, to be noted on by itself.
        let cells = self.cells_in_play(&Highlight::new(
            self.highlight,
            stage,
            self.settings.lowlight_level,
        ));
        let real = |item: Item, name: &str| {
            let whole = item.cell.is_none();
            let cells = cells_of(&cells, item.fixture).filter(move |_| whole);
            let mode = self.lamp(item.fixture).map(|l| l.1);
            let name = name.to_string();
            cells.filter_map(move |(cell, c)| {
                let l = mode?.cell(c)?.attribute(&name)?;
                (l.kind == AttributeKind::Htp).then_some(cell)
            })
        };
        let mut falls = Vec::new();
        for (&id, state) in &self.states {
            for (n, fall) in state.falls.iter().enumerate() {
                for (&item, attributes) in &fall.entries {
                    for (name, held) in attributes {
                        for cell in real(item, name) {
                            if !(fall.entries.get(&cell)).is_some_and(|a| a.contains_key(name)) {
                                falls.push((id, n, cell, name.clone(), *held));
                            }
                        }
                    }
                }
            }
        }
        // What the hand lets go: each value of a timed Clear, and the cells in play that show their fixture's.
        let mut held = Vec::new();
        for (&item, attributes) in stage.clearings() {
            for name in attributes.keys() {
                let shown = std::iter::once(item).chain(real(item, name));
                held.extend(shown.map(|i| (i, name.clone())));
            }
        }
        for (id, n, cell, name, held) in falls {
            let fall = (self.states.get_mut(&id)).and_then(|s| s.falls.get_mut(n));
            if let Some(fall) = fall {
                fall.entries.entry(cell).or_default().insert(name, held);
            }
        }
        // How far the falls of higher priorities cover each attribute that has a falling level.
        let stage = self.stage();
        let fell = |item: Item, name: &str, swop: Option<PlaybackId>| {
            let (fixture, mode) = self.lamp(item.fixture)?;
            if name == DIMMER && item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c)) {
                return None;
            }
            let l =
                (mode.item_logical(item.cell, name)).filter(|l| l.kind == AttributeKind::Htp)?;
            let (sources, effects) = self.sources(stage, swop);
            let out = self.pass_of((&sources, &effects), (fixture, mode, &l), item.cell, now);
            Some(out.light.fell)
        };
        let mut notes = Vec::new();
        for (&id, state) in &self.states {
            let priority = (self.playbacks.get(&id)).map_or(Priority::Normal, |p| p.priority);
            for (n, fall) in state.falls.iter().enumerate() {
                for (&item, attributes) in &fall.entries {
                    for name in attributes.keys() {
                        let at = fell(item, name, None);
                        if let Some(&c) = at.as_ref().and_then(|f| f.get(priority as usize)) {
                            notes.push((id, n, item, name.clone(), c));
                        }
                    }
                }
            }
        }
        let mut hand = Vec::new();
        for (item, name) in held {
            let at = fell(item, &name, self.swop_owner);
            if let Some(&c) = at
                .as_ref()
                .and_then(|f| f.get(Priority::Programmer as usize))
            {
                hand.push((item, name, c));
            }
        }
        for (id, n, item, name, under) in notes {
            let fall = (self.states.get_mut(&id)).and_then(|s| s.falls.get_mut(n));
            let held = fall.and_then(|f| f.entries.get_mut(&item)?.get_mut(&name));
            if let Some(held) = held {
                held.under = held.under.max(under);
            }
        }
        let programmer = self.blind.as_mut().unwrap_or(&mut self.programmer);
        for (item, name, under) in hand {
            programmer.note(item, name, under);
        }
    }

    /// FX-106: the cells that show a whole fixture's value and are dipped otherwise than `whole`.
    pub(super) fn cells_dipped(&self, g: &Gone, whole: Value, now: Timestamp) -> Vec<(Item, f32)> {
        let Some((_, mode)) = self.lamp(g.item.fixture).filter(|_| g.item.cell.is_none()) else {
            return Vec::new();
        };
        let cells = (1..=mode.cells.len()).filter_map(|c| u16::try_from(c).ok());
        cells
            .filter(|&c| mode.cell(c).is_some_and(|x| x.attribute(&g.name).is_some()))
            .map(|c| Item {
                cell: Some(c),
                ..g.item
            })
            .map(|item| (item, self.as_dipped(g, item, now).level()))
            .filter(|(_, level)| *level != whole.level())
            .collect()
    }

    /// ENG-10, FX-106: the value of a timed Clear as the dips that reach the programmer leave it; from then on it
    /// is not dipped.
    pub(super) fn as_dipped(&self, g: &Gone, item: Item, now: Timestamp) -> Value {
        let Some((fixture, mode)) = self.lamp(item.fixture) else {
            return g.value;
        };
        let virtual_dimmer =
            g.name == DIMMER && item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c));
        let l = mode.item_logical(item.cell, &g.name);
        let Some(l) = l.filter(|_| !virtual_dimmer) else {
            return g.value;
        };
        let (_, effects) = self.sources(self.stage(), self.swop_owner);
        let resolve = |s| resolve_stored(effects.palettes, item, fixture, mode, l.name, s);
        let items = (item, also_dipped(mode, item, l.name));
        let at = (1.0, now, Some(Priority::Programmer));
        let dip = dip_factor(&effects, items, (l.name, l.group), at, &resolve);
        dip.map_or(g.value, |(_, d)| g.value.scaled(d))
    }

    /// FX-108: move the dips of a playback that is about to go into falls of `duration`; the
    /// falls it already had come along. After a timeline jump effects start at their beginning
    /// (TML-09), so there is no run to take then. One that was not on stage keeps only those.
    fn take_dips(
        &mut self,
        id: PlaybackId,
        duration: f32,
        now: Timestamp,
        on_stage: bool,
    ) -> Vec<DipFall> {
        let (Some(state), Some(fx)) = (self.states.get(&id), self.cue_fx.get_mut(&id)) else {
            return Vec::new();
        };
        let mut falling = std::mem::take(&mut fx.falling);
        if !on_stage {
            return falling;
        }
        let (dips, rest): (Vec<Run>, Vec<Run>) = std::mem::take(&mut fx.runs)
            .into_iter()
            .partition(|r| is_dip(&self.palettes, &r.entry, r.htp_only));
        fx.runs = rest;
        for mut run in dips {
            let mut m = state.out_master() * run.weight(now);
            // Released twice: the deeper one counts, the older ramp is dropped.
            falling.retain(|old| {
                let e = &old.run.entry;
                let same = e.shape == run.entry.shape
                    && e.attributes == run.entry.attributes
                    && e.steps == run.entry.steps
                    && e.members == run.entry.members;
                if same {
                    m = m.max(old.depth(now));
                }
                !same
            });
            (run.ramp, run.out, run.leaving) = (None, None, false);
            if m > 0.0 {
                falling.push(DipFall {
                    run,
                    m,
                    start: None,
                    duration,
                    level: state.effective_level(),
                    activated: fx.activated,
                });
            }
        }
        falling
    }

    /// FX-108: the falls of `take_dips` go on after the kill. An empty [`Fall`] shows the
    /// playback as releasing while they do.
    fn keep_dips(&mut self, id: PlaybackId, falling: Vec<DipFall>, now: Timestamp) {
        let left = |f: &DipFall| f.duration - f.start.map_or(0.0, |s| (now - s) as f32);
        let Some(longest) = falling.iter().map(left).reduce(f32::max) else {
            return;
        };
        self.cue_fx.entry(id).or_default().falling = falling;
        if let Some(state) = self.states.get_mut(&id) {
            state.falls.push(Fall {
                start: None,
                duration: longest.max(0.0),
                entries: BTreeMap::new(),
                cells: BTreeMap::new(),
                before: None,
            });
        }
    }
}
