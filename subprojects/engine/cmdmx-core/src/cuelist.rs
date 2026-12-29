//! Cue lists and chases running (VS3-03, VS3-04, `specs/modules/cuelists.md` CUE-10..22, 28..34,
//! 50, 51, 53).
//!
//! The live state of a list ([`ListRun`], never saved, CUE-24): current and next cue, the actions
//! since the last tick, the pause, the link timer and one fade per fixture attribute. An action
//! only records what to do; the next tick performs it at its own timestamp (PBK, Timing), so every
//! timer counts from that tick. List time stands still while the list is paused (CUE-12). The
//! merge reads the fades through [`ListRun::fade_value`]. A chase is a list whose steps are
//! started by a step clock instead of links. Nothing here reads a clock.

use std::collections::{BTreeMap, BTreeSet};

use crate::attribute::{AttributeGroup, AttributeKind};
use crate::engine::{resolve_mode, resolve_stored};
use crate::palette::{Palette, PaletteId};
use crate::patch::{Fixture, FixtureId};
use crate::playback::{
    fade_progress, stagger_ranks, Covers, Cue, CueNumber, Direction, Kind, Link, ListAction,
    ListLive, LoopAction, Mid, MoveInDark, Origin, Origins, Playback,
};
use crate::profile::{Mode, Profile, DIMMER};
use crate::programmer::Item;
use crate::value::{Stored, Value};
use crate::Timestamp;

/// Allowance for float error when a link falls due (CUE-20).
const EPSILON: f64 = 1e-6;
/// TML-34: two levels this close are the same when rounds of a list are compared.
const LEVEL_NEAR: f32 = 1e-5;

/// item → attribute → the list's value for it.
type Fades = BTreeMap<Item, BTreeMap<String, ListFade>>;

/// One attribute of a running list: from its value when the cue started to the cue state's value.
#[derive(Debug, Clone, PartialEq)]
struct ListFade {
    from: Value,
    /// Kept as stored so a palette reference stays live (CUE-13).
    to: Stored,
    /// List time the fade starts: the cue's start plus delay and overlap stagger.
    start: f64,
    fade: f32,
    /// LTP order (ENG-02): the cue start that last changed it.
    order: u64,
    /// CUE-13: a cell value the cue does not hold, fading to its fixture; gone once it is there.
    released: bool,
    /// LIB-25: the list put a value out before this fade, so `from` is its own.
    taken: bool,
    /// ENG-29: the cover an `Htp` fade starts from; it goes to 1 with the value.
    from_cover: f32,
    /// The cells of a fixture's fade that start from another cover than it.
    cells_from: Vec<(u16, f32)>,
}

impl ListFade {
    /// LIB-25: how far the list has taken the attribute: 0 in its delay, 1 when it is all its own.
    fn taken(&self, clock: f64) -> f32 {
        if self.taken {
            return 1.0;
        }
        fade_progress((clock - self.start) as f32, self.fade)
    }

    /// ENG-29: how far the list lies over what is below it in priority, before its fader; `cell`
    /// when it is asked for a cell without a fade of its own.
    fn cover(&self, clock: f64, cell: Option<u16>) -> f32 {
        let k = fade_progress((clock - self.start) as f32, self.fade);
        let own = (self.cells_from.iter()).find(|(c, _)| Some(*c) == cell);
        let from = own.map_or(self.from_cover, |(_, from)| *from);
        from + (1.0 - from) * k
    }

    fn value(&self, clock: f64, resolve: impl Fn(Stored) -> Value) -> Value {
        let k = fade_progress((clock - self.start) as f32, self.fade);
        self.from.lerp(resolve(self.to), k)
    }
}

/// CUE-76: one fixture's move in the dark: the attributes it moves to the values of cue `m`.
#[derive(Debug, Clone, PartialEq)]
struct Move {
    fixture: FixtureId,
    pairs: Vec<(Item, String, Stored)>,
    /// List time the fade starts: the decision plus the delay.
    start: f64,
    fade: f32,
    /// The fade is in `fades`; before that the move is pending.
    started: bool,
    /// The cues n and m: while a cue in between starts, the pairs keep their values.
    hold: Option<(CueNumber, CueNumber)>,
}

impl Move {
    /// Pending, or its fade not yet finished.
    fn live(&self, clock: f64) -> bool {
        !self.started || clock < self.start + f64::from(self.fade) - EPSILON
    }
}

/// CUE-76: does cue `c` lie strictly after `n` and strictly before `m` in list order (wrapping)?
fn between(cues: &[Cue], n: CueNumber, m: CueNumber, c: CueNumber) -> bool {
    let at = |x: CueNumber| cues.iter().position(|q| q.number == x);
    let (Some(n), Some(m), Some(c)) = (at(n), at(m), at(c)) else {
        return false;
    };
    if n < m {
        n < c && c < m
    } else {
        c > n || c < m
    }
}

/// CUE-20: the cue a link will start, when.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Due {
    cue: CueNumber,
    /// List time.
    at: f64,
    /// The tick that armed it: a link never fires in its own tick.
    armed: u64,
}

/// How a cue starts: Go, Go to cue and links (`Run`) use the cue's times and follow links;
/// Back has no delay and no links (CUE-11); `Snap` is an edit to the current state (CUE-53).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Run,
    Back,
    Snap,
}

/// What a tick reads from the engine.
pub(crate) struct Env<'a> {
    pub(crate) fixtures: &'a BTreeMap<FixtureId, Fixture>,
    pub(crate) profiles: &'a BTreeMap<String, Profile>,
    pub(crate) palettes: &'a BTreeMap<PaletteId, Palette>,
    /// The output of the LTP attributes (the previous tick's).
    pub(crate) held: &'a BTreeMap<Item, BTreeMap<String, Value>>,
    /// ENG-29: the covers of the last tick.
    pub(crate) covers: &'a Covers,
    /// ENG-29: how far the list's own shapes cover an attribute, before its fader.
    pub(crate) shapes: &'a dyn Fn(Item, &str) -> f32,
}

impl<'a> Env<'a> {
    fn lookup(&self, fixture: FixtureId) -> Option<(&'a Fixture, &'a Mode)> {
        let fixture = self.fixtures.get(&fixture)?;
        Some((fixture, resolve_mode(self.profiles, fixture)?))
    }

    /// ENG-29: the widest cover `playback`'s priority had on the attribute, or its own shapes there.
    fn covered(&self, playback: &Playback, item: Item, name: &str) -> f32 {
        crate::playback::covered(self.covers, playback.priority, item, name)
            .max((self.shapes)(item, name))
    }

    fn held(&self, item: Item, name: &str) -> Option<Value> {
        crate::engine::held_value(self.held, item, name)
    }
}

/// The list, the engine's view and the tick a list action is performed in.
pub(crate) struct Ctx<'a> {
    pub(crate) playback: &'a Playback,
    /// Where the list's LTP attributes release to (PBK-20).
    pub(crate) from: &'a mut Origins,
    pub(crate) env: Env<'a>,
    /// The engine's activation counter.
    pub(crate) seq: &'a mut u64,
    pub(crate) now: Timestamp,
    /// A chase's effective tempo at this tick (CUE-29); 0 stops it.
    pub(crate) bpm: f32,
}

/// A fade the transition starts, before the overlap stagger.
struct Plan<'a> {
    item: Item,
    name: &'a str,
    ltp: bool,
    from: Value,
    to: Stored,
    delay: f32,
    fade: f32,
    order: u64,
    released: bool,
    /// Takes part in the overlap stagger and the duration (not an LTP value that is only held).
    spread: bool,
    /// CUE-13, ENG-29: a stored 0 coming in only covers: it fades in the cue's time, but the cue's overlap and
    /// duration are what they are without it.
    unranked: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ListRun {
    pub(crate) current: Option<CueNumber>,
    /// `None` is the end of the list, or the first cue while off.
    pub(crate) next: Option<CueNumber>,
    /// Go, Back, Stop and Go to cue since the last tick.
    pub(crate) pending: Vec<ListAction>,
    /// CUE-16: fired by its fader; the first tick starts the next cue unless Go does.
    pub(crate) fire_first: bool,
    /// CUE-80: a `Release` chase's last step is over; the engine releases the playback.
    pub(crate) done: bool,
    /// CUE-53: stored cues changed; the next tick puts the current state on stage.
    pub(crate) edited: bool,
    ticks: u64,
    /// CUE-28: how far the step clock is into the current step, in steps.
    phase: f64,
    /// The chase's previous tick, for Δt.
    last: Option<Timestamp>,
    /// CUE-32: Stop paused the step clock. `paused_at` freezes the fades; Back and Go to cue
    /// let those run while the clock stays held.
    held: bool,
    /// CUE-33: a tap asks for the next step at the next tick, the clock counting from here.
    pub(crate) sync: Option<Timestamp>,
    /// CUE-30: the last step of a bounce went down.
    down: bool,
    /// CUE-30: the step shown before the current one (Back on Random). ponytail: one step deep,
    /// a second Back on Random is refused; a history if that ever matters.
    prev: Option<CueNumber>,
    /// CUE-30: steps started since the chase fired, and the state of its random sequence.
    shown: usize,
    rng: u64,
    /// List time = tick time − `offset`; frozen at `paused_at` while paused.
    offset: f64,
    paused_at: Option<Timestamp>,
    started: f64,
    duration: f32,
    progress: f32,
    fades: Fades,
    /// Some fade in `fades` may be released: without, nothing is looked for.
    releasing: bool,
    /// No fade has a later LTP order than this (TML-34: a merge can pass the list by).
    pub(crate) latest: u64,
    link: Option<Due>,
    /// CUE-75: the mode in force for the current cue, taken when its transition completed.
    mid_mode: Option<MoveInDark>,
    /// CUE-76: fixtures looked at since the current cue started.
    mid_seen: BTreeSet<FixtureId>,
    mids: Vec<Move>,
    mid_moving: u32,
}

impl ListRun {
    fn clock(&self, now: Timestamp) -> f64 {
        self.paused_at.unwrap_or(now) - self.offset
    }

    /// CUE-12, 32: Stop held the list (a chase: its step clock).
    pub(crate) fn paused(&self) -> bool {
        self.paused_at.is_some() || self.held
    }

    /// CUE-10: the cue Go starts; the first cue while the list has not started one (a chase
    /// going `Backward` starts on its last step, CUE-28).
    pub(crate) fn next_cue(&self, playback: &Playback) -> Option<CueNumber> {
        self.next.or_else(|| {
            let backward =
                playback.kind == Kind::Chase && playback.chase.direction == Direction::Backward;
            let first = self.current.is_none().then(|| match backward {
                true => playback.cues.last(),
                false => playback.cues.first(),
            });
            first.flatten().map(|c| c.number)
        })
    }

    /// CUE-11, 32: the cue or step Back starts; a chase goes one step against its direction.
    pub(crate) fn back_cue(&self, playback: &Playback) -> Option<CueNumber> {
        let current = self.current?;
        if playback.kind != Kind::Chase {
            return playback.cue_before(current);
        }
        let cues = &playback.cues;
        let at = cues.iter().position(|c| c.number == current)?;
        let number = |i: usize| cues.get(i).map(|c| c.number);
        let to = |by: isize| at.checked_add_signed(by).and_then(number);
        let looping = playback.chase.looping == LoopAction::Loop;
        let wrap = |i: usize| number(i).filter(|_| looping);
        match playback.chase.direction {
            Direction::Forward => to(-1).or_else(|| wrap(cues.len().saturating_sub(1))),
            Direction::Backward => to(1).or_else(|| wrap(0)),
            Direction::Bounce => {
                let way = if self.down { -1 } else { 1 };
                to(-way).or_else(|| to(way).filter(|_| looping))
            }
            Direction::Random => self.prev,
        }
    }

    /// CUE-66: the step after (`forward`) or before the current one, wrapping with `Loop`.
    pub(crate) fn step_by(&self, playback: &Playback, forward: bool) -> Option<CueNumber> {
        let cues = &playback.cues;
        let at = cues.iter().position(|c| Some(c.number) == self.current)?;
        let number = |i: usize| cues.get(i).map(|c| c.number);
        let wrap = |i: usize| number(i).filter(|_| playback.chase.looping == LoopAction::Loop);
        match forward {
            true => number(at + 1).or_else(|| wrap(0)),
            false => at
                .checked_sub(1)
                .and_then(number)
                .or_else(|| wrap(cues.len().saturating_sub(1))),
        }
    }

    pub(crate) fn live(&self, playback: &Playback) -> ListLive {
        ListLive {
            current: self.current,
            next: self.next_cue(playback),
            paused: self.paused(),
            progress: self.progress,
            mid_moving: self.mid_moving,
        }
    }

    /// The list's value for an attribute at `now` and its LTP order, for the merge.
    pub(crate) fn fade_value(
        &self,
        item: Item,
        name: &str,
        now: Timestamp,
        resolve: impl Fn(Stored) -> Value,
    ) -> Option<(Value, u64)> {
        let fade = self.fades.get(&item).and_then(|a| a.get(name))?;
        Some((fade.value(self.clock(now), resolve), fade.order))
    }

    /// ENG-29: the cover of an attribute at `now`, before the fader; a cell without a fade of its
    /// own has its fixture's.
    pub(crate) fn cover(&self, item: Item, name: &str, now: Timestamp) -> Option<f32> {
        self.cover_at(item, name, self.clock(now))
    }

    fn cover_at(&self, item: Item, name: &str, clock: f64) -> Option<f32> {
        let fade = |i: Item| self.fades.get(&i).and_then(|a| a.get(name));
        let own = fade(item).map(|f| f.cover(clock, None));
        own.or_else(|| Some(fade(Item::fixture(item.fixture))?.cover(clock, item.cell)))
    }

    /// ENG-29, *Changing over*: the cover a new fade of `item` starts from, and the cells of a
    /// fixture that start from another. What the list did not have starts from what its priority
    /// has there. Asked before the transition writes any fade.
    fn start_cover(&self, cx: &Ctx, item: Item, name: &str, clock: f64) -> (f32, Vec<(u16, f32)>) {
        let from = |i: Item| {
            let had = self.cover_at(i, name, clock);
            match had {
                Some(c) if self.fades.get(&i).is_some_and(|a| a.contains_key(name)) => c,
                _ => (cx.env.covered(cx.playback, i, name)).max(had.unwrap_or(0.0)),
            }
        };
        let own = from(item);
        let cells = match cx.env.lookup(item.fixture) {
            Some((_, mode)) if item.cell.is_none() => mode.cells.len() as u16,
            _ => 0,
        };
        let cells = (1..=cells)
            .map(|c| (c, from(Item::cell(item.fixture, c))))
            .filter(|(_, c)| *c != own)
            .collect();
        (own, cells)
    }

    /// `fade_value`, but the value only when the fade's order is above `beat`.
    pub(crate) fn fade_value_over(
        &self,
        item: Item,
        name: &str,
        now: Timestamp,
        beat: Option<u64>,
        resolve: impl Fn(Stored) -> Value,
    ) -> Option<(Option<Value>, u64)> {
        let fade = self.fades.get(&item).and_then(|a| a.get(name))?;
        let over = beat.is_none_or(|b| fade.order > b);
        Some((
            over.then(|| fade.value(self.clock(now), resolve)),
            fade.order,
        ))
    }

    /// ZON-09: where an attribute's fade comes from and goes to, and how far it is (0..=1).
    pub(crate) fn fade_parts(
        &self,
        item: Item,
        name: &str,
        now: Timestamp,
        resolve: impl Fn(Stored) -> Value,
    ) -> Option<(Value, Value, f32)> {
        let fade = self.fades.get(&item).and_then(|a| a.get(name))?;
        let k = fade_progress((self.clock(now) - fade.start) as f32, fade.fade);
        Some((fade.from, resolve(fade.to), k))
    }

    /// LIB-25: how far the list has taken an attribute from what was there (0..=1), its LTP order
    /// and where its fade comes from.
    pub(crate) fn taken(
        &self,
        item: Item,
        name: &str,
        now: Timestamp,
    ) -> Option<(f32, u64, Value)> {
        let fade = self.fades.get(&item).and_then(|a| a.get(name))?;
        Some((fade.taken(self.clock(now)), fade.order, fade.from))
    }

    /// LIB-25: a default went from `was` to `to`: a fade that comes from it, and not from a value of
    /// the list, comes from the new one.
    pub(crate) fn rebase(&mut self, fixture: FixtureId, name: &str, was: Value, to: Value) {
        for (_, attributes) in self.fades.iter_mut().filter(|(i, _)| i.fixture == fixture) {
            if let Some(f) = (attributes.get_mut(name)).filter(|f| !f.taken && f.from == was) {
                f.from = to;
            }
        }
    }

    /// FX-48: does the list have a fade for any item of `fixture`?
    pub(crate) fn holds(&self, fixture: FixtureId) -> bool {
        self.fades.keys().any(|i| i.fixture == fixture)
    }

    /// The items the list has a fade for (the tick finds the cells it must merge on their own).
    pub(crate) fn items(&self) -> impl Iterator<Item = Item> + '_ {
        self.fades.keys().copied()
    }

    /// The (item, attribute) pairs the list has a fade for (PBK-47).
    pub(crate) fn attributes(&self) -> impl Iterator<Item = (Item, &str)> + '_ {
        (self.fades.iter()).flat_map(|(i, a)| a.keys().map(move |n| (*i, n.as_str())))
    }

    /// TML-09: a fade that ends within `EPSILON` of `now` ends at `now`: a link that falls due as
    /// a delayed cut ends must see the fade as done, as a tick on that moment would.
    pub(crate) fn finish(&mut self, now: Timestamp) {
        let clock = self.clock(now);
        for f in self.fades.values_mut().flat_map(|a| a.values_mut()) {
            let end = f.start + f64::from(f.fade);
            if (end - clock).abs() < EPSILON {
                f.start -= end - clock;
            }
        }
    }

    /// TML-34: is this list at `now` where `before` was one `period` ago? Every fade must stand
    /// at the same point of its way, with the same ends (a level within `LEVEL_NEAR`), and the
    /// same release; then a round of the list's links has changed nothing and can be skipped.
    pub(crate) fn same_round(&self, before: &ListRun, now: Timestamp, period: f64) -> bool {
        let clock = self.clock(now);
        // How far along its fade (in seconds, at most the fade) a fade stands at `at`.
        let stand = |x: &ListFade, at: f64| (at - x.start).min(f64::from(x.fade));
        let near = |a: Value, b: Value| match (a, b) {
            (Value::Level(a), Value::Level(b)) => (a - b).abs() < LEVEL_NEAR,
            _ => a == b,
        };
        let to = |a: Stored, b: Stored| {
            a == b || matches!((a, b), (Stored::Value(a), Stored::Value(b)) if near(a, b))
        };
        let fade = |(n, x): (&String, &ListFade), (m, y): (&String, &ListFade)| {
            n == m
                && x.released == y.released
                && (stand(x, clock) - stand(y, clock - period)).abs() < EPSILON
                && near(x.from, y.from)
                && (x.from_cover - y.from_cover).abs() < LEVEL_NEAR
                && x.cells_from.len() == y.cells_from.len()
                && (x.cells_from.iter().zip(&y.cells_from))
                    .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < LEVEL_NEAR)
                && to(x.to, y.to)
        };
        let item = |(i, a): (&Item, &BTreeMap<String, ListFade>),
                    (j, b): (&Item, &BTreeMap<String, ListFade>)| {
            i == j && a.len() == b.len() && a.iter().zip(b).all(|(x, y)| fade(x, y))
        };
        self.fades.len() == before.fades.len()
            && (self.fades.iter().zip(&before.fades)).all(|(a, b)| item(a, b))
    }

    /// TML-09: a timeline skipped `by` seconds of whole rounds of this list; its own clock stays.
    pub(crate) fn skip_time(&mut self, by: f64) {
        self.offset += by;
    }

    /// TML-14: the LTP order of the fades takes over that of the same fades in `from`.
    pub(crate) fn take_order(&mut self, from: &ListRun) {
        for (item, attributes) in &mut self.fades {
            for (name, fade) in attributes {
                let new = from.fades.get(item).and_then(|a| a.get(name));
                fade.order = new.map_or(fade.order, |n| n.order);
            }
        }
        self.latest = self.latest.max(from.latest);
    }

    /// TML-07: the armed link taken out as (cue, seconds left); a timeline keeps its time.
    pub(crate) fn take_link(&mut self, now: Timestamp) -> Option<(CueNumber, f64)> {
        let due = self.link.take()?;
        Some((due.cue, (due.at - self.clock(now)).max(0.0)))
    }

    /// TML-10: a hand takes the list; the link goes back with its time left.
    pub(crate) fn give_link(&mut self, cue: CueNumber, left: f64, now: Timestamp) {
        self.link = Some(Due {
            cue,
            at: self.clock(now) + left,
            armed: self.ticks,
        });
    }

    /// CUE-07, 08: the current and next cue follow a renumbered cue.
    pub(crate) fn renumbered(&mut self, map: impl Fn(CueNumber) -> CueNumber) {
        self.current = self.current.map(&map);
        self.next = self.next.map(&map);
    }

    /// UNDO-21: after an undo or redo the current cue that no longer exists is the cue the step
    /// renumbered (found as the cue `new` holds that `old` did not, equal but for its number), else
    /// the nearest below, else the first (the stage then stays as it is, as CUE-07); the next cue is
    /// then worked out again.
    pub(crate) fn restored(&mut self, old: &Playback, new: &Playback) {
        let has = |n: CueNumber| new.cues.iter().any(|c| c.number == n);
        let follow = |n: CueNumber| {
            let was = old.cues.iter().find(|c| c.number == n)?;
            (new.cues.iter())
                .filter(|x| !old.cues.contains(x))
                .find(|x| {
                    Cue {
                        number: x.number,
                        ..was.clone()
                    } == **x
                })
                .map(|x| x.number)
        };
        let Some(c) = self.current else { return };
        let moved = !has(c);
        if moved {
            let first = new.cues.first().map(|c| c.number);
            let followed = follow(c);
            // UNDO-21: a current cue taken away is not re-snapped; nothing changes until the next Go.
            if followed.is_none() {
                self.edited = false;
            }
            self.current = followed.or_else(|| new.cue_before(c)).or(first);
        }
        if !moved && self.next.is_none_or(has) {
            return;
        }
        let next = self
            .next
            .filter(|&n| has(n))
            .or_else(|| self.next.and_then(follow))
            .filter(|&n| Some(n) != self.current);
        match (new.kind == Kind::Chase, next) {
            (_, Some(n)) => self.next = Some(n),
            (true, None) => self.redirect(new),
            (false, None) => self.next = self.current.and_then(|c| new.cue_after(c)),
        }
    }

    /// CUE-12: is a fade, delay, stagger or link timer unfinished?
    fn running(&self, clock: f64) -> bool {
        let unfinished = |f: &ListFade| clock < f.start + f64::from(f.fade) - EPSILON;
        self.link.is_some()
            || self.mids.iter().any(|m| !m.started)
            || self.fades.values().flatten().any(|(_, f)| unfinished(f))
    }

    /// The released cell values that have arrived by `now`, each with when it did.
    pub(crate) fn arrived(&self, now: Timestamp) -> impl Iterator<Item = (Item, &str, Timestamp)> {
        let clock = self.clock(now);
        let fades = self.releasing.then_some(&self.fades);
        fades.into_iter().flatten().flat_map(move |(i, a)| {
            a.iter().filter_map(move |(n, f)| {
                let end = f.start + f64::from(f.fade);
                (f.released && clock >= end - EPSILON)
                    .then(|| (*i, n.as_str(), now - (clock - end).max(0.0)))
            })
        })
    }

    /// Whether the list has, or had, a fade for the item (as `items`).
    pub(crate) fn has_item(&self, item: Item) -> bool {
        self.fades.contains_key(&item)
    }

    /// CUE-13: a released cell value that has arrived is let go.
    pub(crate) fn let_go(&mut self, now: Timestamp) {
        if !self.releasing {
            return;
        }
        let clock = self.clock(now);
        let mut left = false;
        for a in self.fades.values_mut() {
            a.retain(|_, f| !(f.released && clock >= f.start + f64::from(f.fade) - EPSILON));
            left |= a.values().any(|f| f.released);
        }
        self.releasing = left;
    }

    fn resume(&mut self, now: Timestamp) {
        if let Some(at) = self.paused_at.take() {
            self.offset += now - at;
        }
    }

    /// Perform the actions since the last tick, follow a due link, put an edit on stage and
    /// update the progress. Only for a list that is in the merge.
    pub(crate) fn tick(&mut self, cx: &mut Ctx) {
        if cx.playback.kind == Kind::Chase {
            return self.tick_chase(cx);
        }
        self.ticks += 1;
        let go = |a: &ListAction| matches!(a, ListAction::Go | ListAction::Goto(_));
        if std::mem::take(&mut self.fire_first) && !self.pending.iter().any(go) {
            self.pending.insert(0, ListAction::Go);
        }
        for action in std::mem::take(&mut self.pending) {
            match action {
                ListAction::Go if self.paused() => self.resume(cx.now),
                ListAction::Go => {
                    if let Some(next) = self.next_cue(cx.playback) {
                        self.start(cx, next, How::Run);
                    }
                }
                ListAction::Back => {
                    self.resume(cx.now);
                    self.back(cx);
                }
                // Stop pauses what runs; Stop on a paused list goes back (CUE-12).
                ListAction::Stop if self.paused() => {
                    self.resume(cx.now);
                    self.back(cx);
                }
                ListAction::Stop => {
                    if self.running(self.clock(cx.now)) {
                        self.paused_at = Some(cx.now);
                    }
                }
                ListAction::Goto(cue) => {
                    self.resume(cx.now);
                    self.start(cx, cue, How::Run);
                }
                ListAction::Next(_) | ListAction::Release => {}
            }
        }
        let clock = self.clock(cx.now);
        if let Some(due) = self.link.filter(|d| !self.paused() && d.armed < self.ticks) {
            if clock >= due.at - EPSILON {
                self.start(cx, due.cue, How::Run);
            }
        }
        if std::mem::take(&mut self.edited) {
            self.snap(cx);
        }
        self.let_go(cx.now);
        self.progress = match self.current {
            None => 0.0,
            Some(_) if self.duration <= 0.0 => 1.0,
            Some(_) => ((clock - self.started) / f64::from(self.duration)).clamp(0.0, 1.0) as f32,
        };
    }

    fn back(&mut self, cx: &mut Ctx) {
        if let Some(before) = self.back_cue(cx.playback) {
            self.start(cx, before, How::Back);
        }
    }

    /// CUE-28, 32, 33: a chase tick. The actions since the last tick first, then a tap's beat
    /// sync, else the step clock moves by Δt · BPM / 60 and starts the next step when it
    /// reaches one (at most one step per tick; a tick that started a step by an action or a
    /// sync does not also move the clock).
    fn tick_chase(&mut self, cx: &mut Ctx) {
        let now = cx.now;
        let dt = (now - self.last.replace(now).unwrap_or(now)).max(0.0);
        let go = |a: &ListAction| matches!(a, ListAction::Go | ListAction::Goto(_));
        if std::mem::take(&mut self.fire_first) && !self.pending.iter().any(go) {
            self.pending.insert(0, ListAction::Go);
        }
        let acted = !self.pending.is_empty();
        for action in std::mem::take(&mut self.pending) {
            match action {
                ListAction::Go if self.held => {
                    self.resume(now);
                    self.held = false;
                }
                ListAction::Go => {
                    // CUE-80: Go on an ended round starts a new one, as a fire does (CUE-28).
                    if self.next.is_none() && self.current.is_some() {
                        self.current = None;
                        self.shown = 0;
                        self.down = false;
                        self.prev = None;
                    }
                    if let Some(next) = self.next_cue(cx.playback) {
                        self.start_step(cx, next);
                    }
                }
                // Stop on a held chase goes back (CUE-32); it stays held.
                ListAction::Back => self.step_back(cx),
                ListAction::Stop if self.held => self.step_back(cx),
                ListAction::Stop => {
                    self.held = true;
                    if self.running(self.clock(now)) {
                        self.paused_at = Some(now);
                    }
                }
                ListAction::Goto(cue) => {
                    self.resume(now);
                    self.start_step(cx, cue);
                }
                ListAction::Next(_) | ListAction::Release => {}
            }
        }
        let bpm = f64::from(cx.bpm);
        let mut synced = false;
        if let Some(at) = self.sync.take().filter(|_| !self.held) {
            if !acted {
                self.step_next(cx);
            }
            self.phase = ((now - at) * bpm / 60.0).max(0.0) % 1.0;
            synced = true;
        }
        let moving = !(acted || synced || self.held) && self.current.is_some() && bpm > 0.0;
        // CUE-80: a `Release` chase times its last step out too, then asks to be released.
        let once = cx.playback.chase.looping == LoopAction::Release;
        if moving && (self.next.is_some() || once) {
            self.phase += dt * bpm / 60.0;
            if self.phase >= 1.0 - EPSILON {
                let rest = (self.phase - 1.0).max(0.0) % 1.0;
                if self.next.is_some() {
                    self.step_next(cx);
                } else {
                    self.done = true;
                }
                self.phase = rest;
            }
        }
        if std::mem::take(&mut self.edited) {
            self.snap(cx);
        }
        self.let_go(now);
        self.progress = match self.current {
            Some(_) => self.phase.clamp(0.0, 1.0) as f32,
            None => 0.0,
        };
    }

    /// CUE-32: Back on a chase starts the step before; the fades run, the clock stays as it is.
    fn step_back(&mut self, cx: &mut Ctx) {
        self.resume(cx.now);
        if let Some(step) = self.back_cue(cx.playback) {
            self.start_step(cx, step);
            self.prev = None;
        }
    }

    fn step_next(&mut self, cx: &mut Ctx) {
        if let Some(next) = self.next {
            self.start_step(cx, next);
        }
    }

    /// CUE-28, 29: start a step now: its values fade in over the crossfade, the step clock
    /// restarts and the step after it is chosen (CUE-30).
    fn start_step(&mut self, cx: &mut Ctx, cue: CueNumber) {
        let cues = &cx.playback.cues;
        let Some(index) = cues.iter().position(|c| c.number == cue) else {
            return;
        };
        if self.current.is_none() {
            // CUE-30: a fixed sequence per playback and step count, restarted by a kill.
            self.rng = (u64::from(cx.playback.id) << 32) ^ (cues.len() as u64);
        }
        if let Some(from) = self.current.filter(|&c| c != cue) {
            self.down = cue < from;
            self.prev = Some(from);
        }
        self.current = Some(cue);
        self.shown += 1;
        self.phase = 0.0;
        self.next = self.chase_next(cx.playback, index);
        self.transition(cx, index, How::Run);
    }

    /// CUE-66: the direction changed; the step after the current one is chosen again.
    pub(crate) fn redirect(&mut self, playback: &Playback) {
        let at = self
            .current
            .and_then(|cue| playback.cues.iter().position(|c| c.number == cue));
        if let Some(at) = at {
            self.next = self.chase_next(playback, at);
        }
    }

    /// CUE-30: the step after the one at `at`, none at the end of a `StopOnFinal` round.
    fn chase_next(&mut self, playback: &Playback, at: usize) -> Option<CueNumber> {
        let cues = &playback.cues;
        let number = |i: usize| cues.get(i).map(|c| c.number);
        let to = |by: isize| at.checked_add_signed(by).and_then(number);
        let looping = playback.chase.looping == LoopAction::Loop;
        let wrap = |i: usize| number(i).filter(|_| looping);
        match playback.chase.direction {
            Direction::Forward => to(1).or_else(|| wrap(0)),
            Direction::Backward => to(-1).or_else(|| wrap(cues.len().saturating_sub(1))),
            // On: the way it went, else back; the round ends on the first step on the way down.
            Direction::Bounce if !looping && self.down && at == 0 => None,
            Direction::Bounce => {
                let way = if self.down { -1 } else { 1 };
                to(way).or_else(|| to(-way)).or_else(|| number(at))
            }
            Direction::Random if !looping && self.shown >= cues.len() => None,
            Direction::Random => number(self.random_other(cues.len(), at)),
        }
    }

    /// CUE-30: a pseudo-random step other than `at` (splitmix64: no clock, no crate).
    fn random_other(&mut self, len: usize, at: usize) -> usize {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let others = len.saturating_sub(1);
        let k = usize::try_from(z).unwrap_or(0).checked_rem(others);
        match k {
            Some(k) if k >= at => k + 1,
            Some(k) => k,
            None => at,
        }
    }

    /// CUE-13: start a cue now; the next cue is the one after it (CUE-21) and, unless it was a
    /// Back, its link is armed (CUE-20).
    fn start(&mut self, cx: &mut Ctx, cue: CueNumber, how: How) {
        self.link = None;
        let Some(index) = cx.playback.cues.iter().position(|c| c.number == cue) else {
            return;
        };
        let clock = self.clock(cx.now);
        self.mid_cue_start(cx.playback, cue);
        self.current = Some(cue);
        self.next = cx.playback.cue_after(cue);
        self.started = clock;
        self.duration = self.transition(cx, index, how);
        if how != How::Run {
            return;
        }
        let next = self
            .next
            .and_then(|n| cx.playback.cues.iter().find(|c| c.number == n));
        self.link = next.and_then(|next| {
            let (offset, from) = match next.link {
                Link::Wait => return None,
                Link::After { offset } => (offset, clock + f64::from(self.duration)),
                Link::With { offset } => (offset, clock),
            };
            let at = from + f64::from(offset);
            Some(Due {
                cue: next.number,
                at,
                armed: self.ticks,
            })
        });
    }

    /// CUE-76: does a move hold this attribute while the cues in between play?
    fn mid_held(&self, item: Item, name: &str) -> bool {
        let pair = |(i, n, _): &(Item, String, Stored)| *i == item && n == name;
        (self.mids.iter()).any(|m| m.hold.is_some() && m.pairs.iter().any(pair))
    }

    /// CUE-76: a cue starts. A hold ends when it is m or lies outside the cues between n and m;
    /// the move goes with it (the new cue's transition takes the attributes, CUE-13). The mode
    /// and the fixtures looked at begin again.
    fn mid_cue_start(&mut self, playback: &Playback, cue: CueNumber) {
        for m in &mut self.mids {
            if let Some((n, to)) = m.hold {
                if !between(&playback.cues, n, to, cue) {
                    m.hold = None;
                }
            }
        }
        self.mids.retain(|m| m.hold.is_some());
        self.mid_mode = None;
        self.mid_seen.clear();
    }

    /// CUE-75..77: after the merge. `lit` are the fixtures (sorted) an intensity attribute lights
    /// in this tick's output. A move lit before it starts is dropped; due moves start; a cue whose
    /// transition has completed looks at its dark fixtures; the live count is kept.
    pub(crate) fn move_in_dark(&mut self, cx: &mut Ctx, lit: &[FixtureId]) {
        let clock = self.clock(cx.now);
        let seen = &mut self.mid_seen;
        self.mids.retain(|m| {
            let lit = !m.started && lit.binary_search(&m.fixture).is_ok();
            if lit {
                seen.remove(&m.fixture);
            }
            !lit
        });
        self.start_moves(cx, clock);
        self.decide_moves(cx, clock, lit);
        let live = |m: &Move| m.live(clock);
        let count = (self.mids.iter().enumerate())
            .filter(|&(i, m)| {
                live(m)
                    && !self
                        .mids
                        .iter()
                        .take(i)
                        .any(|o| o.fixture == m.fixture && live(o))
            })
            .count();
        self.mid_moving = u32::try_from(count).unwrap_or(u32::MAX);
    }

    /// CUE-76: a pending move that is due fades from where the attribute is to the values of m.
    fn start_moves(&mut self, cx: &mut Ctx, clock: f64) {
        let mut mids = std::mem::take(&mut self.mids);
        let env = &cx.env;
        for mv in mids
            .iter_mut()
            .filter(|m| !m.started && clock >= m.start - EPSILON)
        {
            mv.started = true;
            let Some((fx, mode)) = env.lookup(mv.fixture) else {
                continue;
            };
            *cx.seq = cx.seq.saturating_add(1);
            for (item, name, to) in &mv.pairs {
                let Some(l) = mode.item_logical(item.cell, name) else {
                    continue;
                };
                let resolve = |s: Stored| resolve_stored(env.palettes, *item, fx, mode, name, s);
                let old = self.fades.get(item).and_then(|a| a.get(name));
                let ltp = l.kind == AttributeKind::Ltp;
                let from = match old {
                    _ if ltp => env.held(*item, name).unwrap_or(l.default),
                    Some(o) => o.value(clock, resolve),
                    None => Value::Level(0.0),
                };
                if ltp {
                    // PBK-20, as `transition`.
                    (cx.from.entry(*item).or_default())
                        .entry(name.clone())
                        .or_insert(Origin {
                            value: from,
                            lag: 0.0,
                        });
                }
                self.latest = *cx.seq;
                let (from_cover, cells_from) = self.start_cover(cx, *item, name, clock);
                let fade = ListFade {
                    from,
                    to: *to,
                    start: mv.start,
                    fade: mv.fade,
                    order: *cx.seq,
                    released: false,
                    taken: old.is_some_and(|o| o.taken(clock) > 0.0),
                    from_cover,
                    cells_from,
                };
                self.fades
                    .entry(*item)
                    .or_default()
                    .insert(name.clone(), fade);
            }
        }
        self.mids = mids;
    }

    /// CUE-75, 76: once the current cue has completed, decide the moves of its dark fixtures.
    fn decide_moves(&mut self, cx: &Ctx, clock: f64, lit: &[FixtureId]) {
        let pb = cx.playback;
        let Some(n) = self.current else { return };
        let Some(at) = pb.cues.iter().position(|c| c.number == n) else {
            return;
        };
        if self.paused() {
            return;
        }
        if self.mid_mode.is_none() && clock >= self.started + f64::from(self.duration) - EPSILON {
            let never = pb.cues.get(at).is_some_and(|c| c.mid == Mid::Never);
            self.mid_mode = Some(if never {
                MoveInDark::Off
            } else {
                pb.list.move_in_dark
            });
        }
        let mode_in_force = self.mid_mode.unwrap_or_default();
        if mode_in_force == MoveInDark::Off {
            return;
        }
        let env = &cx.env;
        let looping = pb.list.looping == LoopAction::Loop;
        let is_i = |mode: &Mode, item: Item, name: &str| {
            (mode.item_logical(item.cell, name)).is_some_and(|l| l.group == AttributeGroup::I)
        };
        let (mut looked, mut moves) = (Vec::new(), Vec::new());
        let mut last = None;
        for &Item { fixture: f, .. } in self.fades.keys() {
            if last.replace(f) == Some(f) || self.mid_seen.contains(&f) {
                continue;
            }
            let pending = self.mids.iter().any(|m| m.fixture == f && !m.started);
            let own = Item::fixture(f);
            let (Some((fx, mode)), Some(own_fades)) = (env.lookup(f), self.fades.get(&own)) else {
                continue;
            };
            if pending || lit.binary_search(&f).is_ok() {
                continue;
            }
            // CUE-76: dark = every intensity fade of the fixture is at 0 and goes to 0.
            // ponytail: cells are not looked at; a cell with its own dimmer needs a need.
            let mut intensity = false;
            let mut dark = true;
            for (name, fade) in own_fades.iter().filter(|(n, _)| is_i(mode, own, n)) {
                let resolve = |s: Stored| resolve_stored(env.palettes, own, fx, mode, name, s);
                intensity = true;
                let target = resolve(fade.to).level();
                dark &= target <= 0.0 && fade.value(clock, resolve).level() <= 0.0;
            }
            if !(intensity && dark) {
                continue;
            }
            looked.push(f);
            // The first cue after n (wrapping on a loop, never n) that lights the fixture.
            // ponytail: a cue state per candidate and fixture, once per cue; cache if lists grow.
            let wrap = if looping { 0..at } else { 0..0 };
            let target = (at + 1..pb.cues.len()).chain(wrap).find_map(|k| {
                let state = pb.cue_state(k);
                let lights = (state.get(&own)).is_some_and(|a| {
                    let on = |(name, &(s, _)): (&&str, &(Stored, usize))| {
                        is_i(mode, own, name)
                            && resolve_stored(env.palettes, own, fx, mode, name, s).level() > 0.0
                    };
                    a.iter().any(on)
                });
                lights.then_some((k, state))
            });
            let Some((k, state)) = target else {
                continue;
            };
            let Some(m) = pb.cues.get(k).map(|c| c.number) else {
                continue;
            };
            if mode_in_force == MoveInDark::Late && pb.cue_after(n) != Some(m) {
                continue;
            }
            let mut pairs = Vec::new();
            let items = state.range(own..=Item::cell(f, u16::MAX));
            for (&item, attributes) in items {
                for (name, &(stored, _)) in attributes {
                    let Some(l) = mode.item_logical(item.cell, name) else {
                        continue;
                    };
                    let to = resolve_stored(env.palettes, item, fx, mode, name, stored);
                    let old = self.fades.get(&item).and_then(|a| a.get(*name));
                    let same = old.is_some_and(|o| !o.released && o.to == stored);
                    if l.group != AttributeGroup::I && !same && to.same_kind(&l.default) {
                        pairs.push((item, name.to_string(), stored));
                    }
                }
            }
            if !pairs.is_empty() {
                moves.push(Move {
                    fixture: f,
                    pairs,
                    start: clock + f64::from(pb.list.mid_delay),
                    fade: pb.list.mid_fade,
                    started: false,
                    hold: Some((n, m)),
                });
            }
        }
        self.mid_seen.extend(looked);
        self.mids.extend(moves);
    }

    /// CUE-53: the current cue's state as it is now, at once; the cue deleted leaves the output.
    fn snap(&mut self, cx: &mut Ctx) {
        let index = self
            .current
            .and_then(|n| cx.playback.cues.iter().position(|c| c.number == n));
        if let Some(index) = index {
            self.transition(cx, index, How::Snap);
        }
    }

    /// CUE-13, 14: fade every attribute to the state of the cue at `index`; returns the duration
    /// (the longest delay + stagger + fade of what it fades, 0 when nothing changes).
    fn transition(&mut self, cx: &mut Ctx, index: usize, how: How) -> f32 {
        let Some(cue) = cx.playback.cues.get(index) else {
            return 0.0;
        };
        let (env, clock) = (&cx.env, self.clock(cx.now));
        let state = cx.playback.cue_state(index);
        *cx.seq = cx.seq.saturating_add(1);
        let order = *cx.seq;
        self.latest = order;
        let zero = Stored::Value(Value::Level(0.0));
        // CUE-29: a chase step fades over the crossfade of its step time, with no delay, group
        // times or stagger.
        let chase_fade = (cx.playback.kind == Kind::Chase).then(|| {
            let step = if cx.bpm > 0.0 { 60.0 / cx.bpm } else { 0.0 };
            step * cx.playback.chase.crossfade / 100.0
        });
        // Delay and fade of an attribute of `group` (CUE-14, 11).
        let times = |group: AttributeGroup, rising: bool| {
            let (delay, fade) = match (chase_fade, cue.group_times.get(&group)) {
                (Some(fade), _) => (0.0, fade),
                (None, Some(g)) => (g.delay, g.fade),
                // CUE-56: falling HTP waits the delay out and falls over the fade out.
                (None, None) if rising => (cue.delay, cue.fade_in),
                (None, None) => (cue.delay_out_in_force(), cue.fade_out_in_force()),
            };
            match how {
                How::Run => (delay, fade),
                How::Back => (0.0, fade),
                How::Snap => (0.0, 0.0),
            }
        };
        let mut plans: Vec<Plan> = Vec::new();
        for (&item, attributes) in &state {
            let Some((fx, mode)) = env.lookup(item.fixture) else {
                continue;
            };
            let resolve =
                |s: Stored, name: &str| resolve_stored(env.palettes, item, fx, mode, name, s);
            // The fades of the item and, for a cell, of its fixture: looked up once per item.
            let item_fades = self.fades.get(&item);
            let fixture_fades = item
                .cell
                .and_then(|_| self.fades.get(&Item::fixture(item.fixture)));
            for (&name, &(stored, _)) in attributes {
                // PRG-53: a cell the mode lacks has no attributes: kept in the cue, plays nothing.
                let Some(l) = mode.item_logical(item.cell, name) else {
                    continue;
                };
                if self.mid_held(item, name) {
                    continue;
                }
                let old = item_fades.and_then(|a| a.get(name));
                let ltp = l.kind == AttributeKind::Ltp;
                // CUE-13 amendment (VS2-40): a cell HTP the list does not hold comes in from where
                // the cell is within the list: full for the virtual Dimmer, else its fixture's fade.
                let from_list = match item.cell {
                    Some(cell) if old.is_none() && !ltp => {
                        if name == DIMMER && mode.virtual_cell_dimmer(cell) {
                            l.default
                        } else {
                            (fixture_fades)
                                .and_then(|a| a.get(name))
                                .map_or(Value::Level(0.0), |o| o.value(clock, |s| resolve(s, name)))
                        }
                    }
                    _ => Value::Level(0.0),
                };
                // The same value as it has or fades to: nothing changes. A value the list does not
                // hold always changes something: the list holds it from now on (ENG-29: a 0 covers).
                let same = old.is_some_and(|o| !o.released && o.to == stored);
                let to = resolve(stored, name);
                if same || !to.same_kind(&l.default) {
                    continue;
                }
                let current = match old {
                    Some(o) if !ltp => o.value(clock, |s| resolve(s, name)),
                    _ if !ltp => from_list,
                    _ => env.held(item, name).unwrap_or(l.default),
                };
                let (delay, fade) = times(l.group, ltp || to.level() >= current.level());
                plans.push(Plan {
                    item,
                    name: l.name,
                    ltp,
                    from: current,
                    to: stored,
                    delay,
                    fade,
                    order,
                    released: false,
                    spread: true,
                    unranked: old.is_none()
                        && item.cell.is_none()
                        && !ltp
                        && stored == zero
                        && l.default == Value::Level(0.0),
                });
            }
        }
        // What the list had and the state does not hold: HTP fades out, LTP keeps its value.
        // CUE-13 amendment: a cell value (HTP and LTP) instead fades to its fixture's value in
        // the state and is then let go, so the merge gives the cell that value (PRG-51).
        for (&item, attributes) in &self.fades {
            let Some((fx, mode)) = env.lookup(item.fixture) else {
                continue;
            };
            let held_in_state = state.get(&item);
            let fixture_state = item
                .cell
                .and_then(|_| state.get(&Item::fixture(item.fixture)));
            for (name, old) in attributes {
                if held_in_state.is_some_and(|a| a.contains_key(name.as_str()))
                    || self.mid_held(item, name)
                {
                    continue;
                }
                let Some(l) = mode.item_logical(item.cell, name) else {
                    continue;
                };
                let resolve = |s: Stored| resolve_stored(env.palettes, item, fx, mode, name, s);
                if let Some(cell) = item.cell.filter(|_| !old.released) {
                    let ltp = l.kind == AttributeKind::Ltp;
                    let current = if ltp {
                        env.held(item, name).unwrap_or(l.default)
                    } else {
                        old.value(clock, resolve)
                    };
                    let own = (fixture_state)
                        .and_then(|a| a.get(name.as_str()))
                        .map(|&(stored, _)| stored);
                    let to = if name == DIMMER && mode.virtual_cell_dimmer(cell) {
                        Stored::Value(l.default)
                    } else {
                        own.unwrap_or(if ltp { Stored::Value(current) } else { zero })
                    };
                    // Released: HTP over `fade_out`, LTP over `fade_in`.
                    let (delay, fade) = times(l.group, ltp);
                    plans.push(Plan {
                        item,
                        name: l.name,
                        ltp,
                        from: current,
                        to,
                        delay,
                        fade,
                        order: old.order,
                        released: true,
                        spread: true,
                        unranked: false,
                    });
                    continue;
                }
                if old.released {
                    continue;
                }
                if l.kind == AttributeKind::Ltp {
                    let current = env.held(item, name).unwrap_or(l.default);
                    plans.push(Plan {
                        item,
                        name: l.name,
                        ltp: true,
                        from: current,
                        to: Stored::Value(current),
                        delay: 0.0,
                        fade: 0.0,
                        order: old.order,
                        released: false,
                        spread: false,
                        unranked: false,
                    });
                } else if old.to != zero {
                    let (delay, fade) = times(l.group, false);
                    plans.push(Plan {
                        item,
                        name: l.name,
                        ltp: false,
                        from: old.value(clock, resolve),
                        to: zero,
                        delay,
                        fade,
                        order: old.order,
                        released: false,
                        spread: true,
                        unranked: false,
                    });
                }
            }
        }
        // PBK-15: the fixtures that fade start one after the other in user-number order, or by
        // the cue's order (PRG-80).
        let rank_of = stagger_ranks(
            &cue.order,
            (plans.iter().filter(|p| p.spread && !p.unranked))
                .filter_map(|p| Some((env.fixtures.get(&p.item.fixture)?.number, p.item))),
        );
        let stagger = if chase_fade.is_some() {
            0.0
        } else {
            1.0 - cue.overlap / 100.0
        };
        let mut duration = 0.0_f32;
        // ENG-29: before the first fade is written, as a cell looks at its fixture's.
        let starts: Vec<_> = (plans.iter())
            .map(|p| match p.ltp {
                true => (0.0, Vec::new()),
                false => self.start_cover(cx, p.item, p.name, clock),
            })
            .collect();
        for (p, (from_cover, cells_from)) in plans.into_iter().zip(starts) {
            let rank = rank_of.get(&p.item).copied().unwrap_or(0);
            let spread = p.spread && !p.unranked;
            let lag = if spread {
                rank as f32 * p.fade * stagger
            } else {
                0.0
            };
            if spread {
                duration = duration.max(p.delay + lag + p.fade);
            }
            if p.ltp {
                // PBK-20: a kill releases to what the attribute was before the list took it.
                let origins = cx.from.entry(p.item).or_default();
                if !origins.contains_key(p.name) {
                    let origin = Origin {
                        value: p.from,
                        lag: 0.0,
                    };
                    origins.insert(p.name.to_string(), origin);
                }
            }
            let fade = ListFade {
                from: p.from,
                to: p.to,
                start: clock + f64::from(p.delay + lag),
                fade: p.fade,
                order: p.order,
                released: p.released,
                taken: false,
                from_cover,
                cells_from,
            };
            self.releasing |= p.released;
            let slot = self.fades.entry(p.item).or_default();
            match slot.get_mut(p.name) {
                Some(old) => {
                    let taken = old.taken(clock) > 0.0;
                    *old = ListFade { taken, ..fade };
                }
                None => {
                    slot.insert(p.name.to_string(), fade);
                }
            }
        }
        duration
    }
}
