//! A timeline playing (TML-05..13, `specs/modules/timeline.md`): the transport, the clock and
//! what a track does. One timeline is on at a time. Each tick the position moves from `p0` to
//! `p1`; whatever lies in between happens at its own moment, `now - (p1 - position)`, through the
//! same code as by hand (`settle`, `update_one`), so nothing depends on the tick grid and a jump
//! is the same walk from 0 (TML-09). Live state, never saved.

use std::cmp::Ordering;

use super::*;
use crate::cuelist::ListRun;
use crate::timeline::{AtEnd, Clip, Ms, Reading, Timeline, TimelineLive, Track};

const EPS: f64 = 1e-9;
/// A link never wakes sooner than this after the event that armed it.
const MIN_LINK: f64 = 0.025;
/// A line that starts at 0 and rises fires the playback with this.
const TINY: f32 = 1e-6;
/// TML-05: a reading this far behind the position makes it wait; further back is a jump.
const WAIT: f64 = 0.1;
/// TML-09: a reading this far ahead of what was expected is a jump.
const LEAP: f64 = 0.25;

/// TML-09, 34: a jump replays the last events in full as far as their work adds up to `BUDGET`;
/// before them only what the state needs (`jump_plan`). An event's work is `FIXED` plus the
/// values of the cue or look it fires. ponytail: in a show with more work than that before the
/// position, an LTP value that an even older clip left behind can differ from playing; `BUDGET`
/// is the dial (measured on the limits show: the plan's minimum, not the budget, sets the cost below it).
const BUDGET: usize = 150_000;
const FIXED: usize = 50;
/// One tick of what the ticks between two events would have done, and how many at most.
const STEP: f64 = 0.025;
const STEPS: usize = 64;
/// A link chain that has run this many links without an event is looked at for a loop.
const CHAIN: usize = 64;
/// TML-34: a list looping by its links, in a jump, is skipped by whole rounds only once a round
/// ended as the one before did (`same_round`). ponytail: after `CREEP` links without that it is
/// skipped anyway, so a jump stays bounded; a list that never settles may then differ from
/// playing. Raise it or compare more if that shows.
const CREEP: usize = 1024;
/// TML-09: what is done at a moment of its own may sit this far after it or before a tick
/// (float error of the subtraction that places it).
const SLACK: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Wake {
    /// TML-07: the link of the list's current cue falls due.
    Link(CueNumber),
    /// TML-07: a Mode 1 fall reaches 0.
    Fallen,
}

#[derive(Debug, Clone)]
struct TrackRun {
    playback: PlaybackId,
    /// The timeline drives it; false once a hand took it (TML-10).
    driven: bool,
    hand: bool,
    wake: Option<(f64, Wake)>,
    /// The clip whose line governs: (start, id).
    clip: Option<(Ms, u32)>,
    /// Whether its playback was a list when it was last put right.
    list: bool,
    /// The links run since the last event while a jump replays: (cue, position).
    chain: Vec<(CueNumber, f64)>,
    /// The cue of the last link that closed a round of a looping list, and the list as it was
    /// then: the next round is skipped only if it ends the same (TML-34).
    round: Option<(CueNumber, ListRun)>,
    /// The links run in this loop since the rounds were last skipped (see `CREEP`).
    links: usize,
}

impl TrackRun {
    fn new(playback: PlaybackId) -> TrackRun {
        TrackRun {
            playback,
            driven: true,
            hand: false,
            wake: None,
            clip: None,
            list: false,
            chain: Vec::new(),
            round: None,
            links: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct TimelineRun {
    pub(super) id: PlaybackId,
    position: f64,
    playing: bool,
    /// The next step also runs the events at `position` itself.
    inclusive: bool,
    last: Option<Timestamp>,
    jump: Option<f64>,
    /// Stop took the position to the start with the lights as they were: Play puts them right.
    stale: bool,
    tracks: Vec<TrackRun>,
    /// The LTP values when the timeline was started, which a jump goes back to.
    base: BTreeMap<Item, BTreeMap<String, Value>>,
    /// A jump is replaying: what a chase does in it happens now, so that it starts at its beginning.
    jumping: bool,
    /// The tracks as the run last played them, to see an edit (TML-14).
    seen: Vec<Track>,
    /// Tracks that a replay leaves alone (a hand has them).
    skip: Vec<bool>,
    /// Tracks that must be put right at the next tick as an edit does (unmuted).
    touch: BTreeSet<PlaybackId>,
    /// What a jump replays in full and what only in short (`jump_plan`).
    plan: Option<Plan>,
    /// While a jump replays: the playbacks that hold something of each fixture, which are the
    /// only ones its merges have to look at.
    holders: Option<BTreeMap<FixtureId, Vec<PlaybackId>>>,
    /// While a jump replays: the LTP attributes a playback (going to a cue) settles, resolved once.
    pairs: Cache<BTreeMap<PairKey, std::sync::Arc<Vec<Ltp>>>>,
    /// The same of the `Htp` attributes a playback can bring (`htp_reach`).
    reach: Cache<BTreeMap<PlaybackId, std::sync::Arc<Vec<Htp>>>>,
    /// When the event that is being done was on the line.
    at: Timestamp,
    /// More happens at that moment.
    meets: bool,
    /// ENG-29, *Changing over*: the looks an event at `at` changed, with what they covered as that moment began.
    before: Vec<(PlaybackId, Covered)>,
    /// Where the pass that is running ends.
    until: f64,
    /// The cells that are in play whatever the playbacks do (`cells_without_playbacks`), found
    /// when first asked for in a tick.
    other_cells: std::sync::OnceLock<BTreeSet<Item>>,
    /// Whether any fixture has cells, as of this tick: without, nothing is done for them.
    cells: bool,
    /// The tracks' playbacks with an effect in a cue, as of this tick: an event of theirs starts the effects at its
    /// own moment, for they fade in and out with their cues (FX-26).
    effects: BTreeSet<PlaybackId>,
}

impl TimelineRun {
    /// Back to 0; a wake is a position, so it moves along and keeps its time left.
    fn rewind(&mut self) {
        for (at, _) in self.tracks.iter_mut().filter_map(|t| t.wake.as_mut()) {
            *at -= self.position;
        }
        self.position = 0.0;
    }
}

type PairKey = (PlaybackId, Option<CueNumber>);

/// A cache that a clone starts empty.
#[derive(Debug, Default)]
struct Cache<T>(std::sync::Mutex<T>);

impl<T: Default> Clone for Cache<T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}
type ModeKey<'a> = (*const Mode, Option<u16>, &'a str);

/// An LTP attribute of a playback with what the merge needs of its definition.
#[derive(Debug, Clone)]
struct Ltp {
    item: Item,
    name: std::sync::Arc<str>,
    group: AttributeGroup,
    emitter: bool,
    sixteen_bit: bool,
    default: Value,
}

/// An `Htp` attribute a playback can bring, with what its cover needs of its definition.
#[derive(Debug, Clone)]
struct Htp {
    item: Item,
    name: std::sync::Arc<str>,
    group: AttributeGroup,
    /// Only what is said of the item itself counts, not what is said of its fixture.
    alone: bool,
    /// ENG-32: whoever proposes covers all of it.
    full: bool,
}

/// What some looks cover ([`Engine::covers_of`]), and the cells they put in play: any other cell takes the cover of its
/// fixture.
type Covered = (Covers, BTreeSet<Item>);

/// What a jump replays of one track before `Plan::from`.
#[derive(Debug, Clone, Default)]
struct TrackPlan {
    /// This track replays in full from here: the plan's start, and as far before it as the
    /// playback's fades and links reach, as the master and the fades under way remember that.
    from: f64,
    /// The events (indices) that count.
    cues: Vec<usize>,
    /// The last clip that began before, and its last point (or end) before.
    clip: Option<usize>,
    point: Option<usize>,
}

#[derive(Debug, Clone)]
struct Plan {
    tracks: Vec<TrackPlan>,
}

/// The place in a pass of one thing: by position, then track, then kind and index.
#[derive(Debug, Clone, Copy)]
struct Key {
    pos: f64,
    track: usize,
    kind: u8,
    sub: usize,
}

impl Key {
    fn order(&self, other: &Key) -> Ordering {
        (self.pos.total_cmp(&other.pos))
            .then(self.track.cmp(&other.track))
            .then(self.kind.cmp(&other.kind))
            .then(self.sub.cmp(&other.sub))
    }
}

#[derive(Debug, Clone, Copy)]
enum Thing {
    Wake,
    Cue(usize),
    Start(usize),
    Point(usize),
    Cross,
    End,
}

/// Positions in `(from, upto]`, or `[from, upto]` when inclusive.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: f64,
    inclusive: bool,
    upto: f64,
}

impl Span {
    fn holds(&self, pos: f64) -> bool {
        let after = if self.inclusive {
            pos >= self.from - EPS
        } else {
            pos > self.from + EPS
        };
        after && pos <= self.upto + EPS
    }
}

fn secs(ms: Ms) -> f64 {
    f64::from(ms) / 1000.0
}

/// Where a clip ends, in seconds.
fn clip_end(clip: &Clip) -> f64 {
    secs(clip.start) + clip.points.last().map_or(0.0, |p| secs(p.0))
}

fn find_clip(track: &Track, (start, id): (Ms, u32)) -> Option<&Clip> {
    let at = track
        .clips
        .partition_point(|c| (c.start, c.id) < (start, id));
    track
        .clips
        .get(at)
        .filter(|c| (c.start, c.id) == (start, id))
}

/// The level of a clip's line at `pos` seconds, and whether the line rises there.
fn level_at(clip: &Clip, pos: f64) -> (f32, bool) {
    // A position that is a hair before a point (the float sum of ticks) is at it: EPS in ms.
    let rel = pos * 1000.0 - f64::from(clip.start);
    let i = clip
        .points
        .partition_point(|p| f64::from(p.0) <= rel + EPS * 1000.0);
    let before = i.checked_sub(1).and_then(|k| clip.points.get(k));
    match (before, clip.points.get(i)) {
        (Some(a), Some(b)) => {
            let k = ((rel - f64::from(a.0)) / (f64::from(b.0) - f64::from(a.0))) as f32;
            (a.1 + (b.1 - a.1) * k, b.1 > a.1)
        }
        (Some(a), None) => (a.1, false),
        (None, Some(b)) => (b.1, false),
        (None, None) => (0.0, false),
    }
}

/// The level of the next point of a clip after `pos`, when there is one.
fn next_level(clip: &Clip, pos: f64) -> Option<f32> {
    let rel = pos * 1000.0 - f64::from(clip.start);
    let i = clip
        .points
        .partition_point(|p| f64::from(p.0) <= rel + EPS * 1000.0);
    clip.points.get(i).map(|p| p.1)
}

/// What a clip event needs of its clip.
#[derive(Debug, Clone, Copy)]
struct Seg {
    start: Ms,
    id: u32,
    level: f32,
    /// The level at the next point, none at the end.
    next: Option<f32>,
}

fn seg(clip: &Clip, j: usize) -> Option<Seg> {
    Some(Seg {
        start: clip.start,
        id: clip.id,
        level: clip.points.get(j)?.1,
        next: clip.points.get(j + 1).map(|p| p.1),
    })
}

fn refused<T>(message: impl Into<String>) -> Result<T, CoreError> {
    Err(CoreError::TimelineRefused(message.into()))
}

impl Engine {
    fn timeline_ref(&self, id: PlaybackId) -> Result<&Timeline, CoreError> {
        let p = (self.playbacks.get(&id))
            .filter(|_| !hidden(id))
            .ok_or(CoreError::UnknownPlayback(id))?;
        match &p.timeline {
            Some(t) => Ok(t),
            None => refused(format!("{}.{} holds no timeline", p.page, p.slot)),
        }
    }

    // ---- transport ---------------------------------------------------------

    /// TML-05: what the clock says for the next tick and after, until it is changed; `None` is
    /// the tick's own time.
    pub fn timeline_reading(&mut self, reading: Option<Reading>) {
        self.timeline_reading = reading;
    }

    /// TML-06: position, whether it plays, the muted tracks; for any timeline.
    pub fn timeline_live(&self, id: PlaybackId) -> Option<TimelineLive> {
        self.timeline_ref(id).ok()?;
        let run = self.timeline.as_ref().filter(|r| r.id == id);
        Some(TimelineLive {
            position: run.map_or_else(
                || self.timeline_start.get(&id).copied().unwrap_or(0.0),
                |r| r.position,
            ),
            running: run.is_some_and(|r| r.playing),
            muted: (self.timeline_muted.get(&id))
                .map_or_else(Vec::new, |m| m.iter().copied().collect()),
        })
    }

    /// TML-11: the timeline that is on: playing, paused, or holding at its end.
    pub fn running_timeline(&self) -> Option<PlaybackId> {
        self.timeline.as_ref().map(|t| t.id)
    }

    /// TML-06: Play. Another timeline that is on is released first, except the playbacks the
    /// new one has tracks for (TML-11). Nothing when it plays already.
    pub fn timeline_play(&mut self, id: PlaybackId, now: Timestamp) -> Result<(), CoreError> {
        let length = secs(self.timeline_ref(id)?.length);
        if let Some(run) = self.timeline.as_mut().filter(|r| r.id == id) {
            if run.playing {
                return Ok(());
            }
            if run.position >= length - EPS {
                run.rewind();
                run.jump = Some(0.0);
            } else if std::mem::take(&mut run.stale) {
                run.jump = Some(run.position);
            }
            // The position counts from the first tick after Play, as after any pause.
            (run.playing, run.last) = (true, None);
            self.timeline_up(id);
            return Ok(());
        }
        let tracks: Vec<PlaybackId> = (self.timeline_ref(id)?.tracks.iter())
            .map(|t| t.playback)
            .collect();
        if let Some(old) = self.timeline.take() {
            self.timeline_release_with(old, now, Some(&tracks));
        }
        let start = self.timeline_start.remove(&id).unwrap_or(0.0);
        self.timeline = Some(TimelineRun {
            id,
            position: start.clamp(0.0, length),
            playing: true,
            inclusive: true,
            last: None,
            jump: (start > 0.0).then_some(start),
            stale: false,
            tracks: tracks.into_iter().map(|p| self.track_run(p)).collect(),
            base: self.held.clone(),
            jumping: false,
            seen: self.timeline_ref(id)?.tracks.clone(),
            skip: Vec::new(),
            touch: BTreeSet::new(),
            plan: None,
            holders: None,
            pairs: Default::default(),
            reach: Default::default(),
            at: now,
            meets: false,
            before: Vec::new(),
            until: 0.0,
            other_cells: Default::default(),
            cells: false,
            effects: BTreeSet::new(),
        });
        self.timeline_up(id);
        Ok(())
    }

    fn track_run(&self, playback: PlaybackId) -> TrackRun {
        TrackRun {
            list: self.playbacks.get(&playback).is_some_and(is_list),
            ..TrackRun::new(playback)
        }
    }

    /// Play: the fader to full when it is at 0, the Go block (when `auto_connect`), the group.
    fn timeline_up(&mut self, id: PlaybackId) {
        if let Some(state) = self.states.get_mut(&id) {
            if state.level <= 0.0 {
                state.level = 1.0;
            }
        }
        if self.settings.auto_connect {
            self.connected = Some(id);
        }
        self.fire(id);
    }

    /// TML-06: Pause holds the position and what is on stage. Nothing on one that is off.
    pub fn timeline_pause(&mut self, id: PlaybackId, _now: Timestamp) -> Result<(), CoreError> {
        self.timeline_ref(id)?;
        if let Some(run) = self.timeline.as_mut().filter(|r| r.id == id) {
            run.playing = false;
        }
        Ok(())
    }

    /// TML-06: Stop is Pause; on a paused one, or one at its end, back to the start with the
    /// lights as they are.
    pub fn timeline_stop(&mut self, id: PlaybackId, _now: Timestamp) -> Result<(), CoreError> {
        self.timeline_ref(id)?;
        if let Some(run) = self.timeline.as_mut().filter(|r| r.id == id) {
            if run.playing {
                run.playing = false;
            } else {
                run.rewind();
                (run.inclusive, run.stale, run.jump) = (true, true, None);
            }
        }
        Ok(())
    }

    /// TML-06, 09: Seek to a time. Off: only where Play starts. On: a jump at the next tick.
    pub fn timeline_seek(
        &mut self,
        id: PlaybackId,
        seconds: f64,
        _now: Timestamp,
    ) -> Result<(), CoreError> {
        let length = secs(self.timeline_ref(id)?.length);
        if !(0.0..=length).contains(&seconds) {
            return refused(format!("A position is 0 to {length} seconds"));
        }
        match self.timeline.as_mut().filter(|r| r.id == id) {
            Some(run) => run.jump = Some(seconds),
            None => {
                self.timeline_start.insert(id, seconds);
            }
        }
        Ok(())
    }

    /// TML-10: mute a track, or unmute it: the timeline then puts it where it belongs.
    pub fn timeline_mute(
        &mut self,
        id: PlaybackId,
        playback: PlaybackId,
        on: bool,
    ) -> Result<(), CoreError> {
        if !self
            .timeline_ref(id)?
            .tracks
            .iter()
            .any(|t| t.playback == playback)
        {
            return refused("That playback has no track on this timeline");
        }
        let muted = self.timeline_muted.entry(id).or_default();
        let changed = if on {
            muted.insert(playback)
        } else {
            muted.remove(&playback)
        };
        if muted.is_empty() {
            self.timeline_muted.remove(&id);
        }
        // TML-14: the track is put where it belongs at the next tick, the others carry on.
        if let Some(run) = self
            .timeline
            .as_mut()
            .filter(|r| changed && !on && r.id == id)
        {
            run.touch.insert(playback);
        }
        Ok(())
    }

    /// TML-13: Go, Stop, Back and Release on a timeline; the rest has no meaning for it.
    pub(super) fn timeline_action(
        &mut self,
        id: PlaybackId,
        action: ListAction,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        match action {
            ListAction::Go => self.timeline_play(id, now),
            ListAction::Stop => self.timeline_stop(id, now),
            ListAction::Release => self.release_playback(id, now),
            ListAction::Back => {
                let position = self.timeline_live(id).map_or(0.0, |l| l.position);
                let markers = &self.timeline_ref(id)?.markers;
                let before = markers.iter().rev().find(|m| secs(m.time) < position - 1.0);
                let to = before.map_or(0.0, |m| secs(m.time));
                self.timeline_seek(id, to, now)
            }
            ListAction::Goto(_) | ListAction::Next(_) => refused("A timeline has no cues to go to"),
        }
    }

    /// TML-06: Release ends it.
    pub(super) fn timeline_release(&mut self, now: Timestamp) {
        if let Some(run) = self.timeline.take() {
            self.timeline_release_with(run, now, None);
        }
    }

    /// Every driven playback goes as its own Release, except those in `keep`; the timeline's
    /// own state goes inactive and where Play starts is 0 again.
    pub(super) fn timeline_release_with(
        &mut self,
        run: TimelineRun,
        now: Timestamp,
        keep: Option<&[PlaybackId]>,
    ) {
        for t in run.tracks.iter().filter(|t| t.driven) {
            if keep.is_some_and(|k| k.contains(&t.playback)) {
                // TML-11: the link goes over with its list (a killed list has none, PBK-25).
                if let (Some((at, Wake::Link(cue))), Some(state)) =
                    (t.wake, self.states.get_mut(&t.playback))
                {
                    if state.is_active() {
                        // A playing position is as of its last tick.
                        let from = run.last.filter(|_| run.playing).unwrap_or(now);
                        state.run.give_link(cue, (at - run.position).max(0.0), from);
                    }
                }
                continue;
            }
            self.release_inner(t.playback, now);
            if let Some(state) = self.states.get_mut(&t.playback) {
                state.over = None;
            }
        }
        self.timeline_start.remove(&run.id);
        self.kill_playback(run.id, true, None);
    }

    /// TML-14: what goes with a deleted playback.
    pub(super) fn timeline_deleted(&mut self, id: PlaybackId) {
        if self.timeline.as_ref().is_some_and(|t| t.id == id) {
            self.timeline_release(self.last_tick.unwrap_or_default());
        }
        self.timeline_start.remove(&id);
        self.timeline_muted.remove(&id);
    }

    /// TML-10: a hand on a playback the timeline drives. The timeline lets go of it until its
    /// next clip or cue event; the fader keeps the light it gave (`over` goes into `level`) and
    /// a link on its way goes back to the list.
    pub(super) fn timeline_hand(&mut self, id: PlaybackId) {
        let Some(run) = self.timeline.as_mut() else {
            return;
        };
        let Some(track) = run.tracks.iter_mut().find(|t| t.playback == id && t.driven) else {
            return;
        };
        (track.driven, track.hand) = (false, true);
        let link = match track.wake.take() {
            Some((pos, Wake::Link(cue))) => Some((cue, (pos - run.position).max(0.0))),
            _ => None,
        };
        let now = self.last_tick.unwrap_or_default();
        if let Some(state) = self.states.get_mut(&id) {
            state.level *= state.over.take().unwrap_or(1.0);
            // CUE-17: a killed list has no link.
            if let Some((cue, left)) = link.filter(|_| state.is_active()) {
                state.run.give_link(cue, left, now);
            }
        }
    }

    // ---- the tick ----------------------------------------------------------

    /// TML-05: the clock, the events up to where it says, the lines of the clips, the end.
    pub(super) fn timeline_tick(&mut self, now: Timestamp) {
        let Some(mut run) = self.timeline.take() else {
            return;
        };
        let Some(tl) = self
            .playbacks
            .get(&run.id)
            .and_then(|p| p.timeline.as_ref())
        else {
            self.timeline_release_with(run, now, None);
            return;
        };
        let (length, at_end) = (secs(tl.length), tl.at_end);
        run.other_cells = Default::default();
        run.cells = self
            .fixtures
            .values()
            .any(|f| resolve_mode(&self.profiles, f).is_some_and(|m| !m.cells.is_empty()));
        let starts = |id: &PlaybackId| {
            self.playbacks
                .get(id)
                .is_some_and(|p| p.cues.iter().any(|c| !c.effects.is_empty()))
        };
        run.effects = (tl.tracks.iter().map(|t| t.playback))
            .filter(starts)
            .collect();
        if run.seen != tl.tracks || !run.touch.is_empty() {
            self.timeline_edited(&mut run, now);
        }
        let dt = run.last.replace(now).map_or(0.0, |l| (now - l).max(0.0));
        let level = self.states.get(&run.id).map_or(1.0, |s| s.level);
        for t in run.tracks.iter().filter(|t| t.driven) {
            if let Some(state) = self.states.get_mut(&t.playback) {
                state.over = Some(level);
            }
        }

        let mut jump = run.jump.take();
        let mut p1 = run.position;
        if run.playing && jump.is_none() {
            match self.timeline_reading.filter(|r| r.position.is_finite()) {
                None if self.timeline_reading.is_some() => {}
                None => p1 += dt,
                Some(r) if !r.running => {}
                Some(r) => {
                    let behind = run.position - r.position;
                    if behind > WAIT || r.position > run.position + dt + LEAP {
                        jump = Some(r.position);
                    } else if behind <= 0.0 {
                        p1 = r.position;
                    }
                }
            }
        }
        let moved = jump.is_some() || (run.playing && (p1 > run.position + EPS || run.inclusive));
        if let Some(t) = jump {
            let t = if t.is_finite() {
                t.clamp(0.0, length)
            } else {
                0.0
            };
            self.timeline_jump(&mut run, t, now);
            (run.position, run.inclusive, run.stale) = (t, false, false);
        } else if run.playing && (p1 > run.position + EPS || run.inclusive) {
            let span = Span {
                from: run.position,
                inclusive: run.inclusive,
                upto: p1.min(length),
            };
            self.timeline_advance(&mut run, span, p1, now);
            (run.position, run.inclusive) = (span.upto, false);
            if p1 >= length - EPS {
                match at_end {
                    AtEnd::Release => {
                        self.timeline_release_with(run, now, None);
                        return;
                    }
                    AtEnd::Loop if self.timeline_reading.is_none_or(|r| r.song) => {
                        self.timeline_loop(&mut run, length, p1, now);
                    }
                    _ => (run.playing, run.position) = (false, length),
                }
            }
        }
        if moved {
            self.timeline_between(&run, run.position, now);
        }
        self.timeline_follow(&run);
        self.timeline = Some(run);
    }

    /// TML-14: the timeline's tracks are not what they were. The tracks that changed (also new
    /// ones, those that changed kind and unmuted ones) go to the state of TML-09 at the
    /// position, a track that was taken away is off at once, and the others carry on as they
    /// were: only the LTP order numbers come from the replay, so that who wins stays right.
    fn timeline_edited(&mut self, run: &mut TimelineRun, now: Timestamp) {
        let Some(tracks) = (self.playbacks.get(&run.id))
            .and_then(|p| p.timeline.as_ref())
            .map(|t| t.tracks.clone())
        else {
            return;
        };
        let old = std::mem::take(&mut run.tracks);
        for o in &old {
            if !tracks.iter().any(|t| t.playback == o.playback) && o.driven {
                self.timeline_reset(&run.base, o.playback, None);
            }
        }
        let touch = std::mem::take(&mut run.touch);
        let mut changed = Vec::with_capacity(tracks.len());
        for t in &tracks {
            let known = old.iter().find(|o| o.playback == t.playback);
            let list = self.playbacks.get(&t.playback).is_some_and(is_list);
            let same = known.is_some_and(|o| o.list == list)
                && run.seen.iter().find(|s| s.playback == t.playback) == Some(t)
                && !touch.contains(&t.playback);
            changed.push(!same);
            run.tracks
                .push(known.cloned().unwrap_or_else(|| self.track_run(t.playback)));
            if let Some(last) = run.tracks.last_mut().filter(|_| !same) {
                last.list = list;
            }
        }
        run.seen = tracks;
        if !changed.contains(&true) {
            return;
        }
        let muted = self
            .timeline_muted
            .get(&run.id)
            .cloned()
            .unwrap_or_default();
        let live = |t: &TrackRun| !muted.contains(&t.playback);
        let edited = |ti: usize| changed.get(ti).copied().unwrap_or(true);
        run.skip = (run.tracks.iter().enumerate())
            .map(|(ti, t)| t.hand && !edited(ti))
            .collect();
        // What the tracks that carry on hold now.
        let mut kept: Vec<(usize, PlaybackState, Option<CueFx>, Vec<Fall>)> = Vec::new();
        let mut held: BTreeMap<(Item, String), Option<Value>> = BTreeMap::new();
        let mut moved: BTreeSet<(Item, String)> = BTreeSet::new();
        for (ti, t) in run.tracks.iter().enumerate() {
            let Some(p) = self.playbacks.get(&t.playback) else {
                continue;
            };
            let pairs = self.touched(p);
            if changed.get(ti).copied().unwrap_or(true) {
                moved.extend(pairs);
            } else if live(t) && !t.hand {
                for (item, name) in pairs {
                    let own = self.held.get(&item).and_then(|a| a.get(&name)).copied();
                    held.insert((item, name), own);
                }
                if let Some(state) = self.states.get(&t.playback) {
                    let state = state.clone();
                    let of = |f: &Fall| f.of == t.playback;
                    let falls = self.falls.iter().filter(|f| of(f)).cloned().collect();
                    kept.push((ti, state, self.cue_fx.remove(&t.playback), falls));
                }
            }
        }
        let carry: Vec<TrackRun> = kept
            .iter()
            .filter_map(|(ti, ..)| run.tracks.get(*ti).cloned())
            .collect();
        self.timeline_jump(run, run.position, now);
        run.inclusive = false;
        run.skip.clear();
        for ((ti, mut state, fx, falls), track) in kept.into_iter().zip(carry) {
            let Some(pb) = run
                .tracks
                .get_mut(ti)
                .map(|t| std::mem::replace(t, track).playback)
            else {
                continue;
            };
            if let Some(new) = self.states.get(&pb) {
                state.activated = new
                    .activated
                    .filter(|_| state.activated.is_some())
                    .or(state.activated);
                state.triggered = new
                    .triggered
                    .filter(|_| state.triggered.is_some())
                    .or(state.triggered);
                state.run.take_order(&new.run);
            }
            let (activated, fx) = (state.activated, fx);
            self.states.insert(pb, state);
            self.cue_fx.remove(&pb);
            self.falls.retain(|f| f.of != pb);
            self.falls.extend(falls);
            if let Some(mut fx) = fx {
                fx.activated = activated.unwrap_or(fx.activated);
                self.cue_fx.insert(pb, fx);
            }
        }
        for ((item, name), v) in held {
            if !moved.contains(&(item, name.clone())) {
                set_held(&mut self.held, item, &name, v);
            }
        }
    }

    /// A playback that a track no longer drives is off at once, its LTP values back to what they
    /// were when the timeline started.
    fn timeline_reset(
        &mut self,
        base: &BTreeMap<Item, BTreeMap<String, Value>>,
        pb: PlaybackId,
        over: Option<f32>,
    ) {
        self.cue_fx.remove(&pb);
        self.falls.retain(|f| f.of != pb);
        let Some(state) = self.states.get_mut(&pb) else {
            return;
        };
        *state = PlaybackState {
            over,
            ..PlaybackState::default()
        };
        let Some(p) = self.playbacks.get(&pb) else {
            return;
        };
        for (item, name) in touched_keys(&self.fixtures, &self.profiles, p) {
            let v = base.get(&item).and_then(|a| a.get(name)).copied();
            set_held(&mut self.held, item, name, v);
        }
    }

    /// The LTP attributes a playback's cues can set, with those of the cells they reach.
    fn touched(&self, p: &Playback) -> BTreeSet<(Item, String)> {
        let keys = touched_keys(&self.fixtures, &self.profiles, p);
        keys.into_iter().map(|(i, n)| (i, n.to_string())).collect()
    }

    /// TML-12: clips still open end with the song, then a new round from 0 with the overshoot.
    fn timeline_loop(&mut self, run: &mut TimelineRun, length: f64, p1: f64, now: Timestamp) {
        let end = now - (p1 - length).max(0.0);
        for ti in 0..run.tracks.len() {
            let open = run
                .tracks
                .get(ti)
                .is_some_and(|t| t.clip.is_some() && !t.hand);
            if open && !self.timeline_muted_at(run, ti) {
                self.clip_end(run, ti, length, end, false);
            }
        }
        for t in &mut run.tracks {
            t.clip = None;
            // TML-07: a link runs on into the new round; a killed list has none (CUE-17).
            let active = self.states.get(&t.playback).is_some_and(|s| s.is_active());
            t.wake = match t.wake {
                Some((at, link @ Wake::Link(_))) if active => Some(((at - length).max(0.0), link)),
                _ => None,
            };
        }
        let rest = (p1 - length).max(0.0) % length;
        let span = Span {
            from: 0.0,
            inclusive: true,
            upto: rest,
        };
        self.timeline_advance(run, span, rest, now);
        (run.position, run.inclusive) = (rest, false);
    }

    fn timeline_muted_at(&self, run: &TimelineRun, ti: usize) -> bool {
        let playback = run.tracks.get(ti).map(|t| t.playback);
        let muted = self.timeline_muted.get(&run.id);
        playback.is_some_and(|p| muted.is_some_and(|m| m.contains(&p)))
    }

    /// The lines of the open clips at the position, as the faders of their playbacks.
    fn timeline_follow(&mut self, run: &TimelineRun) {
        self.timeline_lines(run, run.position);
    }

    /// The lines of the open clips as the faders of their playbacks at `pos`; before an event
    /// too, so that what it merges and settles is the output of its own moment.
    fn timeline_lines(&mut self, run: &TimelineRun, pos: f64) {
        let Some(tl) = self
            .playbacks
            .get(&run.id)
            .and_then(|p| p.timeline.as_ref())
        else {
            return;
        };
        let muted = self.timeline_muted.get(&run.id);
        for (ti, t) in run.tracks.iter().enumerate() {
            let Some(clip) = (t.clip.filter(|_| !t.hand))
                .filter(|_| !muted.is_some_and(|m| m.contains(&t.playback)))
                .and_then(|c| find_clip(tl.tracks.get(ti)?, c))
            else {
                continue;
            };
            let (level, rising) = level_at(clip, pos);
            if let Some(state) = self.states.get_mut(&t.playback) {
                state.level = if level <= 0.0 && rising { TINY } else { level };
            }
        }
    }

    /// TML-09: every track that is not muted goes where playing from 0 to `t` would leave it.
    /// The state of the track is reset, its LTP values go back to what they were at Play, and the
    /// events from 0 to `t` are replayed at their own moments (what of them: `jump_plan`).
    fn timeline_jump(&mut self, run: &mut TimelineRun, t: f64, now: Timestamp) {
        let muted = self
            .timeline_muted
            .get(&run.id)
            .cloned()
            .unwrap_or_default();
        let level = self.states.get(&run.id).map_or(1.0, |s| s.level);
        // What the jump plays again; the effects of the others on stage go on as they are (TML-10).
        let mut replayed = BTreeSet::new();
        for ti in 0..run.tracks.len() {
            let pb = match run.tracks.get(ti) {
                Some(t) if !muted.contains(&t.playback) && run.skip.get(ti) != Some(&true) => {
                    t.playback
                }
                _ => continue,
            };
            let fresh = self.track_run(pb);
            if let Some(t) = run.tracks.get_mut(ti) {
                *t = fresh;
            }
            self.timeline_reset(&run.base, pb, Some(level));
            replayed.insert(pb);
        }
        let span = Span {
            from: 0.0,
            inclusive: true,
            upto: t,
        };
        run.holders = Some(self.fixture_holders());
        run.plan = self.jump_plan(run, t);
        run.jumping = true;
        self.timeline_advance(run, span, t, now);
        (run.jumping, run.plan, run.holders) = (false, None, None);
        if let Ok(mut m) = run.pairs.0.lock() {
            m.clear();
        }
        if let Ok(mut m) = run.reach.0.lock() {
            m.clear();
        }
        // The ticks that were not there let the releases that are over go; one that ends at
        // `now` still merges in this tick (PBK-20).
        self.timeline_between(run, t, now);
        // TML-09: effects start at their beginning, not as if they had run since their event.
        for (_, fx) in self.cue_fx.iter_mut().filter(|f| replayed.contains(f.0)) {
            for r in &mut fx.runs {
                r.clock.restart();
                r.members.clear();
                r.last = r.last.max(now);
            }
        }
    }

    /// TML-09: what happens between the events at moments of its own: the master under a
    /// falling line, looks whose master reaches 0, releases that end. Done at those moments
    /// in a jump and in every tick that moved the position alike (not paused or held), so playing
    /// does not depend on where its ticks fall. `pos` is the position on the line at `now`.
    fn timeline_between(&mut self, run: &TimelineRun, pos: f64, now: Timestamp) {
        self.timeline_substeps(run, pos, now);
        self.timeline_late_kills(run, pos, now);
        self.timeline_expire(run, pos, now - EPS);
        self.timeline_let_go(run, now);
    }

    /// TML-34: a list that loops by its links, in a jump: after `CHAIN` links without an event
    /// it is where it was one round ago, so whole rounds are skipped (its list clock and its
    /// wake move along) up to a round before the next event of any track, or the end of the jump.
    /// A round is skipped only once it ended as the one before (`same_round`), or after `CREEP`
    /// links. `s` is the moment of the event, `pos` its position on the line.
    // ponytail: events of other tracks inside the skipped time see the list as it will be after
    // it; shorter rounds of skipping if that ever shows.
    fn timeline_skip_rounds(
        &mut self,
        run: &mut TimelineRun,
        ti: usize,
        pos: f64,
        s: f64,
        cue: CueNumber,
    ) {
        let Some(track) = run.tracks.get_mut(ti) else {
            return;
        };
        track.chain.push((cue, pos));
        if track.chain.len() > 2 * CHAIN {
            track.chain.drain(..CHAIN);
        }
        let before = (track.chain.iter().rev().skip(1)).find(|c| c.0 == cue);
        let (Some(&(_, before)), Some((wake, _)), true) =
            (before, track.wake, track.chain.len() > CHAIN)
        else {
            return;
        };
        track.links += 1;
        let Some(list) = self.states.get(&track.playback).map(|st| &st.run) else {
            return;
        };
        if track.links < CREEP {
            match &track.round {
                Some((c, _)) if *c != cue => return,
                Some((_, b)) if list.same_round(b, s, pos - before) => {}
                _ => {
                    track.round = Some((cue, list.clone()));
                    return;
                }
            }
        }
        let period = pos - before;
        let next = (self.playbacks.get(&run.id))
            .and_then(|p| p.timeline.as_ref())
            .map_or(f64::INFINITY, |tl| {
                let after = |t: Ms| secs(t) > pos + EPS;
                let first = |track: &Track| {
                    let cue = track.cues.iter().map(|e| e.time).find(|t| after(*t));
                    let start = track.clips.iter().map(|c| c.start).find(|t| after(*t));
                    let points = track.clips.iter().filter_map(|c| {
                        let mut at = c.points.iter().map(|p| c.start.saturating_add(p.0));
                        at.find(|t| after(*t))
                    });
                    let clip = start.into_iter().chain(points).min();
                    cue.into_iter().chain(clip).map(secs).min_by(f64::total_cmp)
                };
                (tl.tracks.iter().filter_map(first)).fold(f64::INFINITY, f64::min)
            });
        let rounds = ((run.until.min(next) - wake) / period).floor() - 1.0;
        if period <= EPS || rounds < 1.0 {
            return;
        }
        let by = rounds * period;
        track.chain.clear();
        (track.round, track.links) = (None, 0);
        if let Some(w) = track.wake.as_mut() {
            w.0 += by;
        }
        let pb = track.playback;
        if let Some(state) = self.states.get_mut(&pb) {
            state.run.skip_time(by);
        }
        if let Some(fx) = self.cue_fx.get_mut(&pb) {
            fx.skip_time(by);
        }
        for f in self.falls.iter_mut().filter(|f| f.of == pb) {
            f.skip_time(by);
        }
    }

    /// How many (item, attribute) pairs the cues of a playback set between them.
    fn attribute_count(pb: &Playback) -> usize {
        let keys = sorted_keys(pb.cues.iter().map(|c| &c.values));
        keys.iter().filter(|k| !k.1.is_empty()).count()
    }

    /// TML-34: a jump replays the last events at or before `t` (a `BUDGET` of work) in full, and of the older
    /// ones only what the state needs, per track: a clip track the last clip that began before
    /// the full part, its start and its last point (or end) before it; a list track, when its
    /// last event before it is *off*, the cue event that began that session and the *off*, else
    /// the events since its last *off* that still matter (a cue after every kept cue in list
    /// order, as a later cue's tracked state holds the earlier ones), at most 8. `None`
    /// replays everything.
    fn jump_plan(&self, run: &TimelineRun, t: f64) -> Option<Plan> {
        let tl = self.playbacks.get(&run.id)?.timeline.as_ref()?;
        let muted = self.timeline_muted.get(&run.id);
        let live = |ti: usize, p: PlaybackId| {
            !muted.is_some_and(|m| m.contains(&p)) && run.skip.get(ti) != Some(&true)
        };
        let (mut total, mut times, mut short) = (0, Vec::new(), 0);
        // What one value costs: it is merged with everything else that holds its fixture.
        let holding = (run.holders.as_ref()).map_or(1, |h| {
            (h.values().map(Vec::len).sum::<usize>() / h.len().max(1)).max(1)
        });
        for (ti, track) in tl.tracks.iter().enumerate() {
            if !live(ti, track.playback) {
                continue;
            }
            let work = FIXED
                + holding
                    * self.playbacks.get(&track.playback).map_or(0, |p| {
                        let values =
                            |c: &crate::playback::Cue| c.values.values().map(|a| a.len()).sum();
                        p.cues.iter().map(values).max().unwrap_or(0)
                    });
            short += 3 * work;
            let cues = track.cues.partition_point(|e| secs(e.time) <= t + EPS);
            let clips = track.clips.partition_point(|c| secs(c.start) <= t + EPS);
            total += (cues + clips) * work;
            let cap = BUDGET / work + 1;
            let last = |n: usize| n.saturating_sub(cap)..n;
            let cues = track.cues.get(last(cues)).into_iter().flatten();
            let clips = track.clips.get(last(clips)).into_iter().flatten();
            times.extend(cues.map(|e| (secs(e.time), work)));
            times.extend(clips.map(|c| (secs(c.start), work)));
        }
        if total <= BUDGET {
            return None;
        }
        let room = BUDGET.saturating_sub(short);
        times.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut spent = 0;
        let mut from = times.last()?.0;
        for (at, work) in &times {
            spent += work;
            if spent > room {
                from = *at;
                break;
            }
        }
        let tracks = (tl.tracks.iter().enumerate())
            .map(|(ti, track)| {
                let mut plan = TrackPlan::default();
                if !live(ti, track.playback) {
                    return plan;
                }
                let reach = self.playbacks.get(&track.playback).map_or(0.0, |p| {
                    let cue = |c: &crate::playback::Cue| {
                        let link = match c.link {
                            crate::playback::Link::Wait => 0.0,
                            crate::playback::Link::After { offset }
                            | crate::playback::Link::With { offset } => offset,
                        };
                        let groups = c.group_times.values().map(|g| g.delay + g.fade);
                        (c.delay + c.fade_in)
                            .max(c.delay_out_in_force() + c.fade_out_in_force())
                            .max(groups.fold(0.0, f32::max))
                            + link
                    };
                    let most = p.cues.iter().map(cue).fold(0.0, f32::max);
                    f64::from(p.release_time.unwrap_or(self.settings.release_time) + 2.0 * most)
                });
                plan.from = from - reach;
                let cut = plan.from - EPS;
                let clips = track.clips.partition_point(|c| secs(c.start) < cut);
                if let Some((i, clip)) =
                    (clips.checked_sub(1)).and_then(|i| Some((i, track.clips.get(i)?)))
                {
                    let base = secs(clip.start);
                    let points = clip.points.partition_point(|p| base + secs(p.0) < cut);
                    (plan.clip, plan.point) = (Some(i), points.checked_sub(1).filter(|&j| j >= 1));
                }
                let cues = track.cues.partition_point(|e| secs(e.time) < cut);
                let before = track.cues.get(..cues).unwrap_or_default();
                let order = |e: &crate::timeline::CueEvent| {
                    let cues = self.playbacks.get(&track.playback).map(|p| &p.cues);
                    let at = e.cue.and_then(|n| cues?.iter().position(|c| c.number == n));
                    at.map_or(0, |a| a + 1)
                };
                let Some(last) = before.len().checked_sub(1) else {
                    return plan;
                };
                let off = |e: &crate::timeline::CueEvent| e.cue.is_none();
                if before.get(last).is_some_and(off) {
                    let began = (before.get(..last).unwrap_or_default().iter())
                        .rposition(off)
                        .map_or(0, |q| q + 1);
                    plan.cues = vec![began.min(last), last];
                    plan.cues.dedup();
                } else {
                    let mut high = before.get(last).map_or(0, order);
                    plan.cues.push(last);
                    for i in (0..last).rev().take(256) {
                        let Some(e) = before.get(i).filter(|e| !off(e)) else {
                            break;
                        };
                        if order(e) > high && plan.cues.len() < 8 {
                            (high, plan.cues) = (order(e), [vec![i], plan.cues].concat());
                        }
                    }
                }
                // What an older session left behind (LTP stays after its off): the last event
                // that holds each attribute no kept event holds, and the off after it.
                if let Some(pb) = self.playbacks.get(&track.playback) {
                    let keys = |e: &crate::timeline::CueEvent| {
                        let cue = e.cue.and_then(|n| pb.cues.iter().find(|c| c.number == n));
                        (cue.into_iter()).flat_map(|c| {
                            (c.values.iter())
                                .flat_map(|(i, v)| v.keys().map(move |n| (*i, n.as_str())))
                        })
                    };
                    let mut have: Vec<(Item, &str)> = (plan.cues.iter())
                        .filter_map(|i| before.get(*i))
                        .flat_map(keys)
                        .collect();
                    have.sort_unstable();
                    have.dedup();
                    let all = Self::attribute_count(pb);
                    if have.len() < all {
                        let mut more = Vec::new();
                        for i in (0..last).rev() {
                            let Some(e) = before.get(i) else { continue };
                            if keys(e).all(|k| have.binary_search(&k).is_ok()) {
                                continue;
                            }
                            have.extend(keys(e));
                            have.sort_unstable();
                            have.dedup();
                            more.push(i);
                            let off = (before.iter().enumerate().skip(i + 1)).find(|(_, e)| off(e));
                            more.extend(off.map(|(q, _)| q));
                            if have.len() >= all {
                                break;
                            }
                        }
                        plan.cues.extend(more);
                        plan.cues.sort_unstable();
                        plan.cues.dedup();
                    }
                }
                plan
            })
            .collect();
        Some(Plan { tracks })
    }

    /// The playbacks that have values for something of each fixture, in id order.
    fn fixture_holders(&self) -> BTreeMap<FixtureId, Vec<PlaybackId>> {
        let mut holders: BTreeMap<FixtureId, Vec<PlaybackId>> = BTreeMap::new();
        for (id, p) in &self.playbacks {
            let items = p
                .cues
                .iter()
                .flat_map(|c| c.values.keys().chain(c.dormant.keys()));
            let fixtures: BTreeSet<FixtureId> = items.map(|i| i.fixture).collect();
            for f in fixtures {
                holders.entry(f).or_default().push(*id);
            }
        }
        holders
    }

    // ---- the events --------------------------------------------------------

    /// Does everything that happens in `span`, each at its own moment: position `x` happened at
    /// `now - (stamp_end - x)`.
    fn timeline_advance(
        &mut self,
        run: &mut TimelineRun,
        span: Span,
        stamp_end: f64,
        now: Timestamp,
    ) {
        let connected = self.connected;
        run.until = span.upto;
        let mut after = None;
        while let Some((key, thing)) = self.timeline_peek(run, span, after) {
            let chase = run.jumping
                && (run.tracks.get(key.track))
                    .and_then(|t| self.playbacks.get(&t.playback))
                    .is_some_and(|p| p.kind == PlaybackKind::Chase);
            // An event on the moment of a tick happens exactly then: no float error left.
            let behind = stamp_end - key.pos;
            let at = if behind > EPS { now - behind } else { now };
            // TML-09: a chase starts at its beginning.
            let s = if chase { now } else { at };
            // One moment, also when two ticks share its events and count it a hair apart.
            if (run.at - at).abs() > EPS {
                run.before.clear();
            }
            run.at = at;
            let next = self.timeline_peek(run, span, Some(key));
            run.meets = next.is_some_and(|(k, _)| k.pos - key.pos <= EPS);
            self.timeline_do(run, key, thing, s, at, now);
            after = Some(key);
        }
        self.connected = connected; // TML-13: a chase the timeline fires takes no Go block

        // TML-10: a link that falls due on a muted track lapses.
        if let Some(muted) = self.timeline_muted.get(&run.id) {
            for t in run.tracks.iter_mut() {
                if muted.contains(&t.playback)
                    && matches!(t.wake, Some((at, Wake::Link(_))) if at <= span.upto + EPS)
                {
                    t.wake = None;
                }
            }
        }
    }

    /// The next thing after `after` in `span`, over all tracks that are not muted: a wake, an
    /// event, a clip start, and the points, trigger crossing and end of the clip that governs.
    /// Binary searches, no allocation.
    fn timeline_peek(
        &self,
        run: &TimelineRun,
        span: Span,
        after: Option<Key>,
    ) -> Option<(Key, Thing)> {
        let tl = self.playbacks.get(&run.id)?.timeline.as_ref()?;
        let muted = self.timeline_muted.get(&run.id);
        let trigger = self.settings.ltp_trigger_level;
        // TML-12: where the last state holds, a clip drawn up to the end does not end there.
        let holds = match tl.at_end {
            AtEnd::Hold => true,
            AtEnd::Loop => self.timeline_reading.is_some_and(|r| !r.song),
            AtEnd::Release => false,
        };
        let last = secs(tl.length) - EPS;
        let mut best: Option<(Key, Thing)> = None;
        for (ti, tr) in run.tracks.iter().enumerate() {
            if muted.is_some_and(|m| m.contains(&tr.playback)) || run.skip.get(ti) == Some(&true) {
                continue;
            }
            let Some(track) = tl.tracks.get(ti).filter(|t| t.playback == tr.playback) else {
                continue;
            };
            // Whether it can be the next thing here; the best of all tracks is kept as well.
            // Before the full part of a jump only what its plan keeps.
            let kept = run.plan.as_ref().and_then(|p| p.tracks.get(ti));
            let cut = kept.map(|k| k.from - EPS);
            let early = |pos: f64| cut.is_some_and(|c| pos < c);
            let lo = after.map_or(span.from, |a| a.pos.max(span.from)) - EPS;
            let mut offer = |pos: f64, kind: u8, sub: usize, thing: Thing| {
                let key = Key {
                    pos,
                    track: ti,
                    kind,
                    sub,
                };
                let valid = span.holds(pos) && after.is_none_or(|a| a.order(&key).is_lt());
                if valid && best.is_none_or(|(b, _)| key.order(&b).is_lt()) {
                    best = Some((key, thing));
                }
                valid
            };
            if let Some((pos, _)) = tr.wake {
                offer(pos, 0, 0, Thing::Wake);
            }
            // Before the cut only what the plan keeps; from there on everything.
            let first = track.cues.partition_point(|e| secs(e.time) < lo);
            let late = cut.map_or(first, |c| {
                first.max(track.cues.partition_point(|e| secs(e.time) < c))
            });
            for &i in kept.map_or(&[][..], |k| k.cues.as_slice()) {
                let pos = (i >= first && i < late)
                    .then(|| track.cues.get(i))
                    .flatten()
                    .map(|e| secs(e.time));
                if pos.is_some_and(|pos| pos <= span.upto + EPS) {
                    offer(pos.unwrap_or_default(), 1, i, Thing::Cue(i));
                }
            }
            for (i, e) in track.cues.iter().enumerate().skip(late) {
                let pos = secs(e.time);
                if pos > span.upto + EPS || offer(pos, 1, i, Thing::Cue(i)) {
                    break;
                }
            }
            let first = track.clips.partition_point(|c| secs(c.start) < lo);
            let late = cut.map_or(first, |c| {
                first.max(track.clips.partition_point(|c2| secs(c2.start) < c))
            });
            if let Some(i) = kept
                .and_then(|k| k.clip)
                .filter(|&i| i >= first && i < late)
            {
                if let Some(c) = track.clips.get(i) {
                    if secs(c.start) <= span.upto + EPS {
                        offer(secs(c.start), 2, i, Thing::Start(i));
                    }
                }
            }
            for (i, c) in track.clips.iter().enumerate().skip(late) {
                let pos = secs(c.start);
                if pos > span.upto + EPS || offer(pos, 2, i, Thing::Start(i)) {
                    break;
                }
            }
            let Some(clip) = tr.clip.and_then(|c| find_clip(track, c)) else {
                continue;
            };
            let (base, points) = (secs(clip.start), &clip.points);
            let first = points.partition_point(|p| base + secs(p.0) < lo);
            for j in first.max(2).saturating_sub(1)..points.len() {
                let (Some(a), Some(b)) = (points.get(j - 1), points.get(j)) else {
                    break;
                };
                if base + secs(a.0) > span.upto + EPS {
                    break;
                }
                let end = base + secs(b.0);
                if early(end) && kept.is_none_or(|k| k.point.is_none_or(|p| j > p)) {
                    continue;
                }
                if a.1 < trigger && b.1 >= trigger && !early(end) {
                    let k = f64::from((trigger - a.1) / (b.1 - a.1));
                    let pos = base + secs(a.0) + k * (secs(b.0) - secs(a.0));
                    if offer(pos, 4, j, Thing::Cross) {
                        break;
                    }
                }
                let thing = if j + 1 == points.len() {
                    if holds && end >= last {
                        break;
                    }
                    (5, Thing::End)
                } else {
                    (3, Thing::Point(j))
                };
                if offer(base + secs(b.0), thing.0, j, thing.1) {
                    break;
                }
            }
        }
        best
    }

    /// One thing, at the moment `s`; `at` is when it was on the line, which is not `s` for a chase
    /// in a jump. What it puts out of its group goes at `at`.
    fn timeline_do(
        &mut self,
        run: &mut TimelineRun,
        key: Key,
        thing: Thing,
        s: Timestamp,
        at: Timestamp,
        now: Timestamp,
    ) {
        let ti = key.track;
        self.timeline_substeps(run, key.pos, at);
        self.timeline_late_kills(run, key.pos, at);
        self.timeline_expire(run, key.pos, at);
        self.timeline_lines(run, key.pos);
        self.timeline_let_go(run, at);
        let Some(t) = run.tracks.get(ti) else {
            return;
        };
        let (pb, hand, wake) = (t.playback, t.hand, t.wake);
        let active = self.states.get(&pb).is_some_and(PlaybackState::is_active);
        let clip = !matches!(thing, Thing::Wake | Thing::Cue(_));
        // PBK-25: the wake of a playback that was killed since goes with it.
        if matches!(thing, Thing::Wake) && !active {
            if let Some(t) = run.tracks.get_mut(ti) {
                t.wake = None;
            }
            return;
        }
        // PBK-25: the event may fire it and so kill its group mates; what they have at `s` is
        // settled first, as the ticks would have.
        let mut mates = if active {
            Vec::new()
        } else {
            self.active_group_mates(pb)
        };
        // `s` lies in the past in a jump: a mate it does not replay is as of now already, so it
        // is settled at the end of the jump.
        if run.jumping {
            let muted = self.timeline_muted.get(&run.id);
            let mut as_of_now = Vec::new();
            mates.retain(|&mate| {
                let replayed = (run.tracks.iter().enumerate()).any(|(ti, t)| {
                    t.playback == mate
                        && t.driven
                        && run.skip.get(ti) != Some(&true)
                        && !muted.is_some_and(|m| m.contains(&mate))
                });
                if !replayed {
                    as_of_now.push(mate);
                }
                replayed
            });
            for mate in as_of_now {
                self.timeline_settle_to(mate, now, None, run);
            }
        }
        for &mate in &mates {
            self.timeline_settle_to(mate, at, None, run);
            // PBK-25: a mode 1 look falls from the master it has at `at`.
            if !self.playbacks.get(&mate).is_some_and(is_list) {
                self.update_one(mate, at);
            }
        }
        if let Some(state) = self.states.get_mut(&pb) {
            state.run.finish(s);
        }
        // TML-07: a clip event finds the link in the list, as the ticks would; a list that was
        // killed since has none.
        if let (true, false, Some((at, Wake::Link(cue)))) = (clip, hand, wake) {
            if let Some(state) = self.states.get_mut(&pb).filter(|_| active) {
                state.run.give_link(cue, (at - key.pos).max(0.0), s);
            }
            if let Some(t) = run.tracks.get_mut(ti) {
                t.wake = None;
            }
        }
        let target = match (thing, wake) {
            (Thing::Cue(i), _) => (self.playbacks.get(&run.id))
                .and_then(|p| p.timeline.as_ref())
                .and_then(|tl| tl.tracks.get(ti)?.cues.get(i)?.cue),
            (Thing::Wake, Some((_, Wake::Link(cue)))) => Some(cue),
            // A clip fires an inactive list into the cue Go would start.
            _ if clip && !active => (self.playbacks.get(&pb).filter(|p| is_list(p)))
                .and_then(|p| self.states.get(&pb)?.run.next_cue(p)),
            _ => None,
        };
        // What `held` says at this moment, for what the event reads and for a kill; then what
        // the ticks between the last event and this one would have done: the master (and a
        // kill) follows the line up to here.
        // A point that neither triggers nor kills, and a crossing of a playback that is up
        // already, read nothing from `held`.
        let quiet = self.states.get(&pb).is_some_and(|st| {
            st.triggered.is_some() && st.fall.is_none() && st.level > 0.0 && st.master > 0.0
        });
        let reads = match thing {
            Thing::Point(j) => !(quiet && self.point_level(run, ti, j).is_some_and(|l| l > 0.0)),
            Thing::Cross => !quiet,
            _ => true,
        };
        if reads && (!hand || matches!(thing, Thing::Cue(_) | Thing::Start(_))) {
            self.timeline_settle_to(pb, s, target, run);
        }
        // What reads the covers of this moment after this: another event, or this one, where a line touches 0 and rises.
        let touches = matches!(thing, Thing::Point(j) if self.point_level(run, ti, j).is_some_and(|l| l <= 0.0));
        let changed = std::iter::once(&pb).chain(&mates);
        for &id in changed.filter(|_| run.meets || touches) {
            if run.before.iter().any(|(was, _)| *was == id) {
                continue;
            }
            let reach = self.timeline_reach(run, id);
            let all: Vec<&Htp> = reach.iter().filter(|k| !k.full).collect();
            let covers = self.covers_of(run, &[id], &all);
            run.before.push((id, covers));
        }
        if !hand {
            self.update_one(pb, s);
        }
        // The covers of the last tick say nothing here: what fires reads those of its own moment (`timeline_reads`).
        let of_tick = std::mem::take(&mut self.covers);
        let track = (self.playbacks.get(&run.id))
            .and_then(|p| p.timeline.as_ref())
            .and_then(|tl| tl.tracks.get(ti));
        // The data of the event, copied out so the engine can change.
        let (event, start, point) = match (thing, track) {
            (Thing::Cue(i), Some(tk)) => (tk.cues.get(i).map(|e| e.cue), None, None),
            (Thing::Start(i), Some(tk)) => (None, tk.clips.get(i).and_then(|c| seg(c, 0)), None),
            (Thing::Point(j), Some(tk)) => {
                let clip = tr_clip(run, ti).and_then(|c| find_clip(tk, c));
                (None, None, clip.and_then(|c| seg(c, j)))
            }
            _ => (None, None, None),
        };
        match thing {
            Thing::Cue(_) => {
                if let Some(cue) = event {
                    self.take_track(run, ti, true);
                    if let Some(state) = self.states.get_mut(&pb).filter(|_| cue.is_some()) {
                        state.level = 1.0; // a link leaves the level as it is
                    }
                    self.cue_event(run, ti, key.pos, s, cue);
                }
            }
            Thing::Start(_) => {
                if let Some(seg) = start {
                    self.clip_start(run, ti, seg, key.pos, s);
                }
            }
            _ if hand => {
                // Nothing of the clip that was running is the timeline's while a hand has it.
                if let (Thing::End, Some(t)) = (thing, run.tracks.get_mut(ti)) {
                    t.clip = None;
                }
                if let Some(t) = run.tracks.get_mut(ti) {
                    t.wake = None;
                }
            }
            Thing::Wake => match run.tracks.get_mut(ti).and_then(|t| t.wake.take()) {
                Some((_, Wake::Link(cue))) => {
                    self.cue_event(run, ti, key.pos, s, Some(cue));
                    if run.jumping {
                        self.timeline_skip_rounds(run, ti, key.pos, s, cue);
                    }
                }
                Some((_, Wake::Fallen)) | None => {}
            },
            Thing::Point(_) => {
                if let Some(seg) = point {
                    self.clip_point(run, pb, seg, s);
                }
            }
            Thing::Cross => self.set_line(run, pb, self.settings.ltp_trigger_level, s),
            Thing::End => self.clip_end(run, ti, key.pos, s, true),
        }
        if clip && run.tracks.get(ti).is_some_and(|t| t.driven) {
            self.take_link(run, ti, key.pos, s);
        }
        if run.effects.contains(&pb) && run.tracks.get(ti).is_some_and(|t| t.driven) {
            if self.covers.is_empty() {
                self.timeline_reads(run, pb); // what fired has read them already
            }
            let mut fx = std::mem::take(&mut self.cue_fx);
            // What has faded out goes here as it does in a tick, or a jump over many cues carries all of it along.
            // The cells of a pixel map are let go first (`timeline_let_go`).
            if let Some(f) = fx.get_mut(&pb) {
                f.drop_gone(s, |r| run.cells && r.entry.map.is_some());
            }
            if let Some(playback) = self.playbacks.get(&pb) {
                self.start_cue_runs(&mut fx, pb, playback, s);
            }
            self.cue_fx = fx;
        }
        self.covers = of_tick;
        for mate in mates {
            if !self.states.get(&mate).is_some_and(PlaybackState::is_active) {
                self.update_one(mate, at); // its release counts from `at`
            }
        }
    }

    /// The `Htp` attributes the cues of a playback can bring, with those of the cells they reach.
    fn htp_reach(&self, id: PlaybackId) -> Vec<Htp> {
        let Some(p) = self.playbacks.get(&id) else {
            return Vec::new();
        };
        let mut keys = sorted_keys(p.cues.iter().map(|c| &c.values));
        for e in p.cues.iter().flat_map(|c| &c.effects) {
            let of = |i: &Item| {
                e.attributes
                    .iter()
                    .map(|a| (*i, a.as_str()))
                    .collect::<Vec<_>>()
            };
            keys.extend(e.members.iter().flat_map(of));
        }
        keys.sort_unstable();
        keys.dedup();
        let reached = |item: Item| {
            let cells = (self.fixtures.get(&item.fixture))
                .filter(|_| item.cell.is_none())
                .and_then(|f| resolve_mode(&self.profiles, f))
                .map_or(0, |m| u16::try_from(m.cells.len()).unwrap_or(u16::MAX));
            // A cell that nothing covers takes the cover of its fixture.
            let own = [item, Item::fixture(item.fixture)];
            own.into_iter()
                .chain((1..=cells).map(move |c| Item::cell(item.fixture, c)))
        };
        // What is said of a fixture reaches every cell that has the attribute (`known` leaves out the others).
        let mut keys: Vec<(Item, &str)> = (keys.into_iter())
            .flat_map(|(item, name)| reached(item).map(move |i| (i, name)))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let known = |(item, name): (Item, &str)| {
            let mode = resolve_mode(&self.profiles, self.fixtures.get(&item.fixture)?)?;
            let l =
                (mode.item_logical(item.cell, name)).filter(|l| l.kind == AttributeKind::Htp)?;
            let own = item
                .cell
                .is_some_and(|c| name == DIMMER && mode.virtual_cell_dimmer(c));
            Some(Htp {
                item,
                name: name.into(),
                group: l.group,
                alone: own || item.cell.is_none(),
                full: own || l.default != Value::Level(0.0),
            })
        };
        keys.into_iter().filter_map(known).collect()
    }

    /// ENG-33: what fires `pb` now finds in `covers` those of the moment of the event.
    fn timeline_reads(&mut self, run: &TimelineRun, pb: PlaybackId) {
        self.covers = self.timeline_covers(run, pb);
    }

    /// [`Self::htp_reach`], worked out once.
    fn timeline_reach(&self, run: &TimelineRun, id: PlaybackId) -> std::sync::Arc<Vec<Htp>> {
        let cached = (run.holders.is_some())
            .then(|| run.reach.0.lock().ok())
            .flatten()
            .map(|mut m| {
                let reach = m.entry(id);
                (reach.or_insert_with(|| std::sync::Arc::new(self.htp_reach(id)))).clone()
            });
        cached.unwrap_or_else(|| std::sync::Arc::new(self.htp_reach(id)))
    }

    /// ENG-29, 33: how far the driven looks, those on their way out included, cover as the moment of the event begins what
    /// `pb` can bring and does not hold yet, so that a jump finds what playing finds. Looks run by hand do not count.
    fn timeline_covers(&mut self, run: &TimelineRun, pb: PlaybackId) -> Covers {
        let (Some(p), Some(state)) = (self.playbacks.get(&pb), self.states.get(&pb)) else {
            return Covers::new();
        };
        // A look that is up goes on; only its effects may start anew.
        if !is_list(p) && state.is_active() && !run.effects.contains(&pb) {
            return Covers::new();
        }
        let reach = self.timeline_reach(run, pb);
        // What a list has goes on from its own cover (`ListRun::start_cover`).
        let new = |k: &&Htp| !k.full && state.run.cover(k.item, &k.name, run.at).is_none();
        let keys: Vec<&Htp> = reach.iter().filter(new).collect();
        if keys.is_empty() {
            return Covers::new();
        }
        // The driven looks that can say something of one of these fixtures.
        let muted = self.timeline_muted.get(&run.id);
        let holds = |id: PlaybackId| {
            let Some(holders) = run.holders.as_ref() else {
                return true;
            };
            let mut same = keys.chunk_by(|a, b| a.item.fixture == b.item.fixture);
            run.effects.contains(&id)
                || same.any(|k| {
                    let of = k.first().and_then(|k| holders.get(&k.item.fixture));
                    of.is_some_and(|ids| ids.binary_search(&id).is_ok())
                })
        };
        let changed = |id: PlaybackId| run.before.iter().any(|(was, _)| *was == id);
        let ids: Vec<PlaybackId> = (run.tracks.iter())
            .filter(|t| t.driven && !muted.is_some_and(|m| m.contains(&t.playback)))
            .map(|t| t.playback)
            .filter(|id| !changed(*id) && holds(*id))
            .collect();
        let (mut covers, mut cells) = self.covers_of(run, &ids, &keys);
        for (_, (before, own)) in &run.before {
            cells.extend(own);
            for k in &keys {
                let was = before.get(&k.item).and_then(|a| a.get(&*k.name));
                let now = (covers.get_mut(&k.item)).and_then(|a| a.get_mut(&*k.name));
                if let (Some(was), Some(now)) = (was, now) {
                    *now = widest(*now, *was);
                }
            }
        }
        let others = self.other_cells(run);
        covers.retain(|i, _| i.cell.is_none() || cells.contains(i) || others.contains(i));
        covers
    }

    /// How far the looks `ids` and what they have on its way out cover each of `keys` at the moment of the event, per
    /// priority: read from the looks themselves, which it leaves as they are.
    fn covers_of(&mut self, run: &TimelineRun, ids: &[PlaybackId], keys: &[&Htp]) -> Covered {
        let (s, mut covers) = (run.at, Covers::new());
        // Their masters as they are at `s`, put back below, and what is left of what is let go.
        let mut masters = Vec::new();
        for &id in ids {
            if let (Some(p), Some(state)) = (self.playbacks.get(&id), self.states.get_mut(&id)) {
                if state.is_active() {
                    masters.push((id, state.moving()));
                    move_master(p, state, s);
                }
            }
        }
        for f in self.falls.iter_mut().filter(|f| ids.contains(&f.of)) {
            f.state.gone = f.progress(s);
        }
        let src = EffectSources {
            programmer: &[],
            live: &self.effect_live,
            programmer_activated: 0,
            palettes: &self.palettes,
            playbacks: &self.playbacks,
            states: &self.states,
            cue_fx: &self.cue_fx,
            falls: &self.falls,
            swop_owner: None,
            swop_shapes: self.settings.swop_shapes,
            size_factors: self.size_factors(),
        };
        let up = (ids.iter()).filter_map(|id| {
            let state = self.states.get(id).filter(|st| st.is_active())?;
            Some((*id, self.playbacks.get(id)?, state, s))
        });
        let falls = (self.falls.iter().filter(|f| ids.contains(&f.of)))
            .map(|f| (f.key, &f.playback, &f.state, f.at));
        let looks: Vec<_> = up.chain(falls).collect();
        for k in keys {
            let both = [k.item, Item::fixture(k.item.fixture)];
            let items = if k.alone {
                std::slice::from_ref(&k.item)
            } else {
                both.as_slice()
            };
            let mut slots = [0.0_f32; 5];
            for &(id, playback, state, at) in &looks {
                let Some(most) = slots.get_mut(playback.priority as usize) else {
                    continue;
                };
                if *most >= 1.0 {
                    continue;
                }
                let says = if is_list(playback) {
                    state.run.cover(k.item, &k.name, at).is_some()
                } else {
                    let has = |v: &Values| {
                        let on = |i| v.get(i).is_some_and(|a| a.contains_key(&*k.name));
                        items.iter().any(on)
                    };
                    playback.values().is_some_and(has)
                };
                if says {
                    *most = most.max(htp_cover(playback, state, false, items, &k.name, at));
                }
                let shape = (src.fx(id)).filter(|f| {
                    let on = f.shown.get(&k.item);
                    on.is_some_and(|a| a.contains_key(&*k.name))
                });
                let of = (k.item, k.group, true);
                if let Some(layer) = shape.and_then(|f| layer_of(&src, id, f, of, None)) {
                    *most = most.max(shape_cover(&src, &layer, (k.item, &k.name), at));
                }
            }
            (covers.entry(k.item).or_default()).insert(k.name.to_string(), slots);
        }
        let mut cells = BTreeSet::new();
        for k in keys.iter().filter(|k| k.item.cell.is_some()) {
            if looks.iter().any(|(_, p, st, _)| speaks_for(p, st, k.item)) {
                cells.insert(k.item);
            }
        }
        for (id, ..) in &looks {
            cells.extend(src.fx(*id).into_iter().flat_map(|fx| self.cells_driven(fx)));
        }
        for (id, was) in masters {
            if let Some(state) = self.states.get_mut(&id) {
                state.put_back(was);
            }
        }
        (covers, cells)
    }

    /// The other active playbacks of a playback's group (PBK-25); nothing without a group.
    fn active_group_mates(&self, id: PlaybackId) -> Vec<PlaybackId> {
        let Some(group) = self.playbacks.get(&id).and_then(|p| p.group) else {
            return Vec::new();
        };
        let active = |other| self.states.get(other).is_some_and(PlaybackState::is_active);
        (self.playbacks.iter())
            .filter(|(other, p)| **other != id && p.group == Some(group) && active(other))
            .map(|(other, _)| *other)
            .collect()
    }

    /// A clip start or a cue event takes the track back from a hand.
    fn take_track(&mut self, run: &mut TimelineRun, ti: usize, wake_goes: bool) {
        let level = self.states.get(&run.id).map_or(1.0, |s| s.level);
        let Some(t) = run.tracks.get_mut(ti) else {
            return;
        };
        (t.driven, t.hand) = (true, false);
        if wake_goes || matches!(t.wake, Some((_, Wake::Fallen))) {
            t.wake = None;
        }
        if let Some(state) = self.states.get_mut(&t.playback) {
            state.over = Some(level);
        }
    }

    /// The level of point `j` of the clip that governs on the track.
    fn point_level(&self, run: &TimelineRun, ti: usize, j: usize) -> Option<f32> {
        let tk = (self.playbacks.get(&run.id))
            .and_then(|p| p.timeline.as_ref())?
            .tracks
            .get(ti)?;
        find_clip(tk, tr_clip(run, ti)?)?.points.get(j).map(|p| p.1)
    }

    /// TML-07: Go to cue (or Off) on a list, at the moment `s`; an event on something that is
    /// no list any more fires it at full (off releases it).
    fn cue_event(
        &mut self,
        run: &mut TimelineRun,
        ti: usize,
        pos: f64,
        s: Timestamp,
        cue: Option<CueNumber>,
    ) {
        let Some(pb) = run.tracks.get(ti).map(|t| t.playback) else {
            return;
        };
        let list = self.playbacks.get(&pb).is_some_and(is_list);
        let Some(n) = cue else {
            self.timeline_masters(run, pb, s);
            self.release_inner(pb, s);
            self.update_one(pb, s); // the falls count from `s`
            return;
        };
        if let Some(state) = self.states.get_mut(&pb) {
            state.blocked = false;
            if list {
                state.run.pending.push(ListAction::Goto(n));
            }
        }
        self.timeline_reads(run, pb);
        self.fire(pb);
        self.update_one(pb, s);
        self.take_link(run, ti, pos, s);
    }

    /// FX-108: a release starts from the level on stage, which looks of a higher priority and values on cells decide
    /// too, so their masters are brought to `s` first: a jump has not ticked them, and playing has them a tick behind.
    /// Both must give the same frames (TML-09).
    fn timeline_masters(&mut self, run: &TimelineRun, going: PlaybackId, s: Timestamp) {
        let Some(own) = self.playbacks.get(&going).map(|p| p.priority) else {
            return;
        };
        for t in run.tracks.iter().filter(|t| t.playback != going) {
            let on_cells = |p: &Playback| {
                (p.values().into_iter().flatten()).any(|(item, _)| item.cell.is_some())
            };
            let counts = |p: &&Playback| !is_list(p) && (p.priority > own || on_cells(p));
            if self.playbacks.get(&t.playback).filter(counts).is_some() {
                self.update_one(t.playback, s);
            }
        }
    }

    /// CUE-20: an armed link is the timeline's, so it stands still while it is paused.
    fn take_link(&mut self, run: &mut TimelineRun, ti: usize, pos: f64, s: Timestamp) {
        let Some(t) = run.tracks.get_mut(ti) else {
            return;
        };
        let link = (self.states.get_mut(&t.playback)).and_then(|st| st.run.take_link(s));
        if let Some((cue, left)) = link {
            t.wake = Some((pos + left.max(MIN_LINK), Wake::Link(cue)));
        }
    }

    /// Writes the level the line has at the moment `s`, then lets it do what a fader does.
    fn set_line(&mut self, run: &TimelineRun, pb: PlaybackId, level: f32, s: Timestamp) {
        if level > 0.0 {
            self.timeline_reads(run, pb);
        }
        if let Some(state) = self.states.get_mut(&pb) {
            state.level = level;
        }
        self.settle(pb);
        self.update_one(pb, s);
    }

    /// Mode 1: after a point from which the line falls, the slowest fall counts from `s`.
    fn fall_from(&mut self, pb: PlaybackId, next: Option<f32>, level: f32, s: Timestamp) {
        let mode1 = self
            .playbacks
            .get(&pb)
            .is_some_and(|p| p.fader_mode == FaderMode::Mode1 && !is_list(p)); // CUE-15
        if let Some(state) = self.states.get_mut(&pb).filter(|_| mode1) {
            if next.is_some_and(|n| n < level) {
                state.fall = Some((s, state.master));
            }
        }
    }

    /// TML-07: a clip starts. It fires its playback always; when the clip before on the track
    /// touches it the level just goes on, when a hand had the playback up it fires anew without
    /// a dip.
    fn clip_start(&mut self, run: &mut TimelineRun, ti: usize, seg: Seg, pos: f64, s: Timestamp) {
        let Some(t) = run.tracks.get(ti) else {
            return;
        };
        let pb = t.playback;
        let touching = (t.clip.filter(|_| !t.hand))
            .and_then(|c| {
                let tl = self.playbacks.get(&run.id)?.timeline.as_ref()?;
                find_clip(tl.tracks.get(ti)?, c)
            })
            .is_some_and(|c| clip_end(c) >= pos - EPS);
        self.take_track(run, ti, false); // a link runs on under a new clip
        if let Some(t) = run.tracks.get_mut(ti) {
            t.clip = Some((seg.start, seg.id));
        }
        let level = match seg.next {
            Some(n) if seg.level <= 0.0 && n > 0.0 => TINY,
            _ => seg.level,
        };
        let active = self.states.get(&pb).is_some_and(PlaybackState::is_active);
        self.activation_seq = self.activation_seq.saturating_add(1);
        let seq = self.activation_seq;
        if let Some(state) = self.states.get_mut(&pb) {
            state.blocked = false;
            if active && !touching {
                state.activated = Some(seq);
                (state.triggered, state.fired_at, state.trigger_at) = (None, None, None);
                (state.faded_in, state.release) = (true, None);
            }
        }
        self.set_line(run, pb, level, s);
        if !self.states.get(&pb).is_some_and(PlaybackState::is_active) {
            self.timeline_reads(run, pb);
            if self.fire(pb) {
                self.list_fired(pb); // a line that starts at 0 and stays there
                self.update_one(pb, s);
            }
        }
        self.fall_from(pb, seg.next, level, s);
    }

    /// TML-07: a point of the clip that governs: the fader goes to its level. A point at 0 from
    /// which the line rises again lets go first and then comes in with the tiny level.
    fn clip_point(&mut self, run: &TimelineRun, pb: PlaybackId, seg: Seg, s: Timestamp) {
        if seg.level <= 0.0 && seg.next.is_some_and(|n| n > 0.0) {
            self.set_line(run, pb, 0.0, s);
            self.set_line(run, pb, TINY, s);
        } else {
            self.set_line(run, pb, seg.level, s);
        }
        self.fall_from(pb, seg.next, seg.level, s);
    }

    /// TML-07: the end of the clip that governs is the fader at 0, unless a clip that started
    /// later is still open (`others`); then that one governs. In Mode 1 the fall that is left
    /// wakes the track when it reaches 0.
    // ponytail: looks at every clip of the track that started by now, at the end of a clip only.
    fn clip_end(&mut self, run: &mut TimelineRun, ti: usize, pos: f64, s: Timestamp, others: bool) {
        let Some(t) = run.tracks.get_mut(ti) else {
            return;
        };
        let (pb, ended) = (t.playback, t.clip.take());
        let covering = (self.playbacks.get(&run.id))
            .and_then(|p| p.timeline.as_ref())
            .and_then(|tl| tl.tracks.get(ti))
            .filter(|_| others)
            .and_then(|tk| {
                let started = tk.clips.partition_point(|c| secs(c.start) <= pos + EPS);
                let open = |c: &&Clip| Some((c.start, c.id)) != ended && clip_end(c) > pos + EPS;
                let clip = tk.clips.iter().take(started).rev().find(open)?;
                Some((
                    (clip.start, clip.id),
                    level_at(clip, pos).0,
                    next_level(clip, pos),
                ))
            });
        if let (Some((c, level, next)), Some(t)) = (covering, run.tracks.get_mut(ti)) {
            t.clip = Some(c);
            self.set_line(run, pb, level, s);
            self.fall_from(pb, next, level, s);
            return;
        }
        self.set_line(run, pb, 0.0, s);
        let fall = self.states.get(&pb).and_then(|st| st.fall);
        let fade_out = self
            .playbacks
            .get(&pb)
            .map_or(0.0, |p| f64::from(p.times().fade_out));
        // The fall reaches 0 `from * fade_out` after it began, which can be before `s`.
        if let (Some((since, from)), Some(t)) = (fall, run.tracks.get_mut(ti)) {
            let at = pos - (s - since) + f64::from(from) * fade_out + SLACK;
            t.wake = Some((at.max(pos), Wake::Fallen));
        }
    }

    /// A look under a falling line in Mode 1 follows it with a master that falls no faster than
    /// its fade out, which depends on where the ticks were; between two events the ticks that
    /// were not there are done in at most `STEPS` steps of a quarter of `STEP`, for any gap
    /// since its master moved (the line is read at each).
    fn timeline_substeps(&mut self, run: &TimelineRun, pos: f64, s: Timestamp) {
        let Some(tl) = (self.playbacks.get(&run.id)).and_then(|p| p.timeline.as_ref()) else {
            return;
        };
        let mut steps = std::mem::take(&mut self.timeline_steps);
        for (ti, t) in run.tracks.iter().enumerate() {
            let (Some(state), Some(p)) = (
                self.states.get(&t.playback),
                self.playbacks.get(&t.playback),
            ) else {
                continue;
            };
            let Some(clip) =
                (t.clip.filter(|_| !t.hand)).and_then(|c| find_clip(tl.tracks.get(ti)?, c))
            else {
                continue;
            };
            let Some(moved) = state.moved.filter(|m| s > *m) else {
                continue;
            };
            let slow = p.fader_mode == FaderMode::Mode1 && p.times().fade_out > 0.0;
            let falling = level_at(clip, pos - (s - moved)).0 > level_at(clip, pos).0;
            if is_list(p) || !slow || !falling || state.over.is_none() || !state.is_active() {
                continue;
            }
            let n = (((s - moved) / (STEP / 4.0)).ceil() as usize).clamp(1, STEPS);
            // Where its fade in begins and ends the master changes its way: a step on each.
            let times = p.times();
            let kinks = state.fired_at.into_iter().flat_map(|f| {
                let begin = f + f64::from(times.delay);
                [begin, begin + f64::from(times.fade_in)]
            });
            let kinks = kinks.filter(|u| *u > moved && *u < s);
            let even = (1..n).map(|k| moved + (s - moved) * k as f64 / n as f64);
            for u in even.chain(kinks) {
                let (level, rising) = level_at(clip, pos - (s - u));
                let level = if level <= 0.0 && rising { TINY } else { level };
                steps.push((t.playback, level, u, steps.len()));
            }
        }
        steps.sort_unstable_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        for (id, level, u, _) in steps.drain(..) {
            let mut settled = false;
            if let Some(state) = self.states.get_mut(&id) {
                // The master only moves, which reads nothing, unless it starts or ends here.
                settled = level > 0.0 && state.triggered.is_some();
                state.level = level;
            }
            if !settled {
                self.timeline_settle_to(id, u, None, run);
            }
            self.update_one(id, u);
        }
        self.timeline_steps = steps;
    }

    /// A look whose fader fell to 0 slowly (Mode 1) is killed when its master reaches 0, which the
    /// ticks between the events would have seen: it is updated at that moment, with the level
    /// the last event left (the line is read for the new event after this). Each is done at its
    /// moment, with the lines of the other tracks as they were then (`pos` is the position
    /// at `s`); `SLACK` keeps one that falls on `s` from being lost to float error.
    fn timeline_late_kills(&mut self, run: &TimelineRun, pos: f64, s: Timestamp) {
        let mut late: Vec<(Timestamp, PlaybackId)> = Vec::new();
        for t in &run.tracks {
            let (Some(state), Some(p)) = (
                self.states.get(&t.playback),
                self.playbacks.get(&t.playback),
            ) else {
                continue;
            };
            let slow = f64::from(p.times().fade_out);
            if is_list(p) || slow <= 0.0 || state.over.is_none() || !state.is_active() {
                continue;
            }
            if state.effective_level() > 0.0 || state.master <= 0.0 {
                continue;
            }
            let at = match (state.fall, state.moved) {
                (Some((since, from)), _) => Some(since + f64::from(from) * slow),
                (None, Some(m)) => Some(m + f64::from(state.master) * slow),
                _ => None,
            };
            late.extend(
                at.map(|at| at + SLACK)
                    .filter(|at| *at <= s + 2.0 * SLACK)
                    .map(|at| (at, t.playback)),
            );
        }
        late.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (at, id) in late {
            self.timeline_expire(run, pos - (s - at), at); // what ended before it, in its order
            self.timeline_lines(run, pos - (s - at));
            self.timeline_let_go(run, at);
            self.timeline_settle_to(id, at, None, run);
            self.update_one(id, at);
        }
    }

    fn timeline_write_held(
        &mut self,
        all: &[(Item, &str, Option<&Ltp>)],
        s: Timestamp,
        run: &TimelineRun,
    ) {
        let mut held = std::mem::take(&mut self.held);
        self.timeline_write(&mut held, all, s, run);
        self.held = held;
    }

    /// CUE-13: the released cell fades that arrived by `s` are let go, each at the moment it
    /// arrived, as the ticks that are not there would have done: the cell stops where the fade
    /// went and then follows its fixture. So too the cells of a map effect that has faded out
    /// (FX-26, 82), which are then no longer in play. Nothing without cells.
    fn timeline_let_go(&mut self, run: &TimelineRun, s: Timestamp) {
        if !run.cells {
            return;
        }
        let driven = || run.tracks.iter().filter(|t| t.driven);
        loop {
            let states = &self.states;
            let arrived = || {
                driven()
                    .filter_map(|t| states.get(&t.playback))
                    .flat_map(|st| st.run.arrived(s))
            };
            let maps = || {
                driven()
                    .filter_map(|t| self.cue_fx.get(&t.playback))
                    .flat_map(|f| f.runs.iter().map(move |r| (f, r)))
                    .filter(|(_, r)| r.entry.map.is_some())
                    // FX-26: what still shows stays; the tick drops it.
                    .filter(|(f, r)| !shows(&f.shown, r, s) && !shows(&f.layers, r, s))
                    .filter_map(|(f, r)| Some((r, r.gone(f, s).filter(|end| *end <= s)?)))
            };
            let ends = arrived().map(|a| a.2).chain(maps().map(|m| m.1));
            let Some(at) = ends.min_by(f64::total_cmp) else {
                return;
            };
            let mut keys: Vec<(Item, &str)> = (maps().filter(|m| m.1 <= at + SLACK))
                .flat_map(|(r, _)| &r.entry.members)
                .filter(|i| i.cell.is_some())
                .map(|i| (*i, ""))
                .collect();
            keys.sort_unstable();
            cell_pairs(&self.fixtures, &self.profiles, &mut keys, false);
            keys.extend(arrived().filter(|a| a.2 <= at + SLACK).map(|a| (a.0, a.1)));
            keys.sort_unstable();
            keys.dedup();
            let pairs: Vec<(Item, String)> =
                keys.into_iter().map(|(i, n)| (i, n.to_string())).collect();
            let all: Vec<(Item, &str, Option<&Ltp>)> =
                pairs.iter().map(|(i, n)| (*i, n.as_str(), None)).collect();
            self.timeline_write_held(&all, at, run);
            for t in driven() {
                if let Some(state) = self.states.get_mut(&t.playback) {
                    state.run.let_go(at + SLACK);
                }
                if let Some(fx) = self.cue_fx.get_mut(&t.playback) {
                    let gone = |r: &Run| {
                        r.entry.map.is_some()
                            && r.gone(fx, s).is_some_and(|end| end <= at + SLACK)
                            && !shows(&fx.shown, r, s)
                            && !shows(&fx.layers, r, s)
                    };
                    let stays: Vec<bool> = fx.runs.iter().map(|r| !gone(r)).collect();
                    let mut stays = stays.into_iter();
                    fx.runs.retain(|_| stays.next().unwrap_or(true));
                }
            }
            self.timeline_write_held(&all, at, run);
        }
    }

    /// What a tick does to a release that is over: its end value goes into `held` and it is
    /// dropped. For the playbacks of the tracks at the moment an event happens, each at the
    /// moment its release ended, with the lines of the other tracks as they were then (`pos` is
    /// the position at `s`).
    fn timeline_expire(&mut self, run: &TimelineRun, pos: f64, s: Timestamp) {
        // In the order they ended: a release that ends later was still merging with the others.
        let mut over: Vec<(Timestamp, PlaybackId)> = Vec::new();
        for t in &run.tracks {
            let Some(state) = self.states.get(&t.playback) else {
                continue;
            };
            let falls = (self.falls.iter()).filter(|f| f.of == t.playback);
            let ends = (state.release.iter())
                .filter_map(|r| Some(r.start? + f64::from(r.duration)))
                .chain(falls.filter_map(Fall::end))
                .filter(|end| *end <= s);
            over.extend(ends.map(|end| (end, t.playback)));
        }
        over.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (end, id) in over {
            self.timeline_lines(run, pos - (s - end));
            self.timeline_let_go(run, end);
            self.timeline_settle_to(id, end, None, run);
            // It has had its last tick: a later settle must not see it again.
            if let Some(state) = self.states.get_mut(&id) {
                if state.release.as_ref().is_some_and(|r| r.finished(end)) {
                    state.release = None;
                }
            }
            self.falls
                .retain(|f| f.of != id || f.end().is_none_or(|e| e > end));
        }
    }

    /// The LTP attributes a playback's cue (or its one look) sets, sorted, resolved against the
    /// fixtures' modes.
    fn ltp_base(&self, id: PlaybackId, cue: Option<CueNumber>) -> Vec<Ltp> {
        let Some(p) = self.playbacks.get(&id) else {
            return Vec::new();
        };
        let mut keys = if is_list(p) {
            let at = cue.and_then(|n| p.cues.iter().position(|c| c.number == n));
            sorted_keys(at.into_iter().flat_map(|at| p.state_values(at)))
        } else {
            sorted_keys(p.values().into_iter())
        };
        cell_pairs(&self.fixtures, &self.profiles, &mut keys, true);
        let mut out = Vec::with_capacity(keys.len());
        // What a mode says of a name is looked up once, not for every fixture.
        let mut memo: Vec<(ModeKey, Option<Ltp>)> = Vec::new();
        for (item, name) in keys {
            let Some(mode) =
                (self.fixtures.get(&item.fixture)).and_then(|f| resolve_mode(&self.profiles, f))
            else {
                continue;
            };
            let key = (std::ptr::from_ref(mode), item.cell, name);
            let found = match memo.iter().find(|(k, _)| *k == key) {
                Some((_, f)) => f.clone(),
                None => {
                    let l = mode
                        .item_logical(item.cell, name)
                        .filter(|l| l.kind == AttributeKind::Ltp);
                    let f = l.map(|l| Ltp {
                        item,
                        name: name.into(),
                        group: l.group,
                        emitter: l.emitter,
                        sixteen_bit: l.sixteen_bit,
                        default: l.default,
                    });
                    memo.push((key, f.clone()));
                    f
                }
            };
            out.extend(found.map(|f| Ltp { item, ..f }));
        }
        out
    }

    /// Writes into `held` (the engine's, taken out) what each of the attributes has at the moment `s`, as the tick does
    /// (`all` fixture by fixture, an item's attributes together).
    fn timeline_write(
        &self,
        into: &mut BTreeMap<Item, BTreeMap<String, Value>>,
        all: &[(Item, &str, Option<&Ltp>)],
        s: Timestamp,
        run: &TimelineRun,
    ) {
        // By fixture: the fixture, its mode and its holders are looked up once.
        let programmer = self.blind.as_ref().unwrap_or(&self.programmer);
        let (mut on, mut going): (Vec<Holder>, Vec<Holder>) = (Vec::new(), Vec::new());
        // The holders of the fixture that speak for anything, falls included (`cell_in_play`).
        let mut near: Vec<Holder> = Vec::new();
        // The playbacks that can propose or release anything now.
        let active: Vec<Holder> = (self.playbacks.iter())
            .filter_map(|(id, p)| Some((*id, p, self.states.get(id)?)))
            .filter(|(_, _, st)| st.activated.is_some() || st.release.is_some() || st.falling)
            .collect();
        // FX-82: empty, and nothing allocated, without map effects in cues.
        let maps: BTreeSet<Item> = self.map_cells().collect();
        for group in all.chunk_by(|a, b| a.0.fixture == b.0.fixture) {
            let Some(fixture) = group
                .first()
                .and_then(|(i, ..)| self.fixtures.get(&i.fixture))
            else {
                continue;
            };
            let Some(mode) = resolve_mode(&self.profiles, fixture) else {
                continue;
            };
            // Of the holders only those that can propose or release anything count.
            let holding = (run.holders.as_ref()).and_then(|h| h.get(&fixture.id));
            on.clear();
            going.clear();
            near.clear();
            // Both lists are in id order.
            let mut up = active.iter().peekable();
            for id in holding.into_iter().flatten() {
                while up.next_if(|a| a.0 < *id).is_some() {}
                if let Some(a) = up.next_if(|a| a.0 == *id) {
                    near.push(*a);
                    if a.2.activated.is_some() {
                        on.push(*a);
                    }
                    if a.2.release.is_some() {
                        going.push(*a);
                    }
                }
            }
            // The latest first: the others are then passed by without a look at their values.
            on.sort_by_key(|(_, p, st)| std::cmp::Reverse((p.priority, ltp_latest(p, st))));
            let src = MergeSources {
                playbacks: &self.playbacks,
                states: &self.states,
                falls: &[],
                programmer,
                palettes: &self.palettes,
                swop_owner: self.swop_owner,
                only: holding.map(|_| (on.as_slice(), going.as_slice())),
            };
            for same in group.chunk_by(|a, b| a.0 == b.0) {
                let Some(&(item, ..)) = same.first() else {
                    continue;
                };
                // As the tick: a cell gets an entry of its own only while it is in play.
                let speaking = if holding.is_some() { &near } else { &active };
                if item.cell.is_some()
                    && !maps.contains(&item)
                    && !self.cell_in_play(item, run, speaking)
                {
                    continue;
                }
                // The item's held attributes, fetched once.
                let mut inner = into.get_mut(&item);
                for &(_, name, known) in same {
                    let l = match known {
                        Some(k) => LogicalAttribute {
                            name,
                            group: k.group,
                            kind: AttributeKind::Ltp,
                            emitter: k.emitter,
                            sixteen_bit: k.sixteen_bit,
                            default: k.default,
                        },
                        None => match mode.item_logical(item.cell, name) {
                            Some(l) if l.kind == AttributeKind::Ltp => l,
                            _ => continue,
                        },
                    };
                    let held =
                        merge_attribute(&src, fixture, mode, &l, s, (item.cell, &|_| false), None);
                    let Some(h) = held else {
                        continue;
                    };
                    if inner.is_none() {
                        inner = Some(into.entry(item).or_default());
                    }
                    if let Some(a) = inner.as_deref_mut() {
                        match a.get_mut(name) {
                            Some(slot) => *slot = h.value,
                            None => {
                                a.insert(name.to_string(), h.value);
                            }
                        }
                    }
                }
            }
        }
    }

    /// PRG-51: whether the tick would merge the cell on its own now (`cells_in_play`).
    fn cell_in_play(&self, item: Item, run: &TimelineRun, active: &[Holder]) -> bool {
        self.other_cells(run).contains(&item)
            || (active.iter()).any(|(_, p, st)| speaks_for(p, st, item))
            || (self.falls.iter()).any(|f| speaks_for(&f.playback, &f.state, item))
    }

    /// The cells in play whatever the playbacks do.
    fn other_cells<'a>(&self, run: &'a TimelineRun) -> &'a BTreeSet<Item> {
        run.other_cells.get_or_init(|| {
            let programmer = self.blind.as_ref().unwrap_or(&self.programmer);
            let low = self.settings.lowlight_level;
            self.cells_without_playbacks(&Highlight::new(self.highlight, programmer, low))
        })
    }

    /// What `held` has to say at the moment `s` for what the playback can touch, so that a Go,
    /// a fade or a release that starts then finds the LTP output as it was, and a release
    /// that is over by then has put its end value there.
    /// For a list that goes to `cue` also what the state of that cue holds.
    fn timeline_settle_to(
        &mut self,
        id: PlaybackId,
        s: Timestamp,
        cue: Option<CueNumber>,
        run: &TimelineRun,
    ) {
        let cached = (run.holders.is_some())
            .then(|| run.pairs.0.lock().ok())
            .flatten()
            .map(|mut m| {
                (m.entry((id, cue)))
                    .or_insert_with(|| std::sync::Arc::new(self.ltp_base(id, cue)))
                    .clone()
            });
        let base = cached.unwrap_or_else(|| std::sync::Arc::new(self.ltp_base(id, cue)));
        // Out of the way while `all` borrows names from the engine; nothing below reads it.
        let mut held = std::mem::take(&mut self.held);
        // What else the playback has running: fades of a cue it left, what it fades from, a release.
        let mut extra: Vec<(Item, &str)> = Vec::new();
        if let (Some(p), Some(state)) = (self.playbacks.get(&id), self.states.get(&id)) {
            if is_list(p) {
                lacking(&base, state.run.attributes(), &mut extra);
            }
            let from = state.from.iter();
            lacking(&base, from.flat_map(attributes), &mut extra);
            for going in state.release.iter() {
                let entries = going.entries.iter();
                lacking(&base, entries.flat_map(attributes), &mut extra);
            }
        }
        // FX-82: the cells its map effects drive now.
        let maps = self.cue_fx.get(&id).into_iter().flat_map(|f| &f.runs);
        for r in maps.filter(|r| r.entry.map.is_some()) {
            let cells = r.entry.members.iter().filter(|i| i.cell.is_some());
            extra.extend(cells.map(|i| (*i, "")));
        }
        extra.sort_unstable();
        extra.dedup();
        // What `base` holds has its cells in it already (`ltp_base`).
        cell_pairs(&self.fixtures, &self.profiles, &mut extra, true);
        let mut all: Vec<(Item, &str, Option<&Ltp>)> =
            base.iter().map(|b| (b.item, &*b.name, Some(b))).collect();
        all.extend(extra.into_iter().map(|(i, n)| (i, n, None)));
        self.timeline_write(&mut held, &all, s, run);
        self.held = held;
        if let Some(state) = self.states.get_mut(&id) {
            if state.release.as_ref().is_some_and(|r| r.finished(s)) {
                state.release = None;
            }
            self.falls
                .retain(|f| f.of != id || f.end().is_none_or(|e| e > s));
        }
    }
}

/// The distinct (item, attribute) pairs of some value maps, sorted. The names are sorted per item
/// (a few each), never all of them at once. A cell item without attributes is there with the name
/// "": it puts its cell in play all the same (`cell_pairs`).
fn sorted_keys<'a>(maps: impl Iterator<Item = &'a Values>) -> Vec<(Item, &'a str)> {
    let mut per: BTreeMap<Item, Vec<&str>> = BTreeMap::new();
    for (item, attributes) in maps.flatten() {
        let names = per.entry(*item).or_default();
        for n in attributes.keys() {
            if !names.contains(&n.as_str()) {
                names.push(n);
            }
        }
    }
    let sorted = per.into_iter().flat_map(|(item, mut names)| {
        if names.is_empty() && item.cell.is_some() {
            names.push("");
        }
        names.sort_unstable();
        names.into_iter().map(move |n| (item, n))
    });
    sorted.collect()
}

/// Adds what playing writes for cells besides the pairs themselves: every attribute of a cell
/// item, and a whole fixture's attribute on each of its cells that has it. With `parents` also
/// the fixture's attribute of a cell item, which a cell without an entry of its own reads.
/// Nothing to do, and nothing allocated, on fixtures without cells.
fn cell_pairs<'a>(
    fixtures: &BTreeMap<FixtureId, Fixture>,
    profiles: &'a BTreeMap<String, Profile>,
    keys: &mut Vec<(Item, &'a str)>,
    parents: bool,
) {
    let mut more = Vec::new();
    // The mode with cells of the last fixture asked for: the keys come fixture by fixture.
    let mut last: Option<(FixtureId, Option<&Mode>)> = None;
    for &(item, name) in keys.iter() {
        let found = match last {
            Some((f, m)) if f == item.fixture => m,
            _ => (fixtures.get(&item.fixture))
                .and_then(|f| resolve_mode(profiles, f))
                .filter(|m| !m.cells.is_empty()),
        };
        last = Some((item.fixture, found));
        let Some(mode) = found else {
            continue;
        };
        // Only what `keys` lacks: a cue that sets all of it adds nothing and nothing is sorted.
        let mut add = |i: Item, n: &'a str| {
            if keys.binary_search(&(i, n)).is_err() {
                more.push((i, n));
            }
        };
        let fixture = Item::fixture(item.fixture);
        if let Some(c) = item.cell {
            for l in mode.cell_attributes(c) {
                if l.kind == AttributeKind::Ltp {
                    add(item, l.name);
                }
            }
            if !parents || mode.logical(name).is_none() {
                continue;
            }
            add(fixture, name);
        }
        // The fixture's attribute, also when a cell brought it in: it shows on every cell.
        for c in 1..=u16::try_from(mode.cells.len()).unwrap_or(u16::MAX) {
            let ltp = |l: LogicalAttribute| l.kind == AttributeKind::Ltp;
            if mode.item_logical(Some(c), name).is_some_and(ltp) {
                add(Item::cell(item.fixture, c), name);
            }
        }
    }
    if !more.is_empty() {
        keys.append(&mut more);
        keys.sort_unstable();
        keys.dedup();
    }
}

/// The pairs a playback's cues can set, with those of the cells they reach.
fn touched_keys<'a>(
    fixtures: &BTreeMap<FixtureId, Fixture>,
    profiles: &'a BTreeMap<String, Profile>,
    p: &'a Playback,
) -> Vec<(Item, &'a str)> {
    let mut keys = sorted_keys(p.cues.iter().flat_map(|c| [&c.values, &c.dormant]));
    // FX-82: a map effect reaches its cells without values of their own.
    let maps = p.cues.iter().flat_map(|c| &c.effects);
    for e in maps.filter(|e| e.map.is_some()) {
        let cells = e.members.iter().filter(|i| i.cell.is_some());
        keys.extend(cells.map(|i| (*i, "")));
    }
    keys.sort_unstable();
    keys.dedup();
    cell_pairs(fixtures, profiles, &mut keys, false);
    keys
}

/// The (item, attribute) pairs of an item's attribute map.
fn attributes<'a, V>(
    (item, a): (&Item, &'a BTreeMap<String, V>),
) -> impl Iterator<Item = (Item, &'a str)> {
    let item = *item;
    a.keys().map(move |n| (item, n.as_str()))
}

/// Of `names` (sorted) those the sorted `base` lacks, walking the base once.
fn lacking<'a>(
    base: &[Ltp],
    names: impl Iterator<Item = (Item, &'a str)>,
    out: &mut Vec<(Item, &'a str)>,
) {
    let mut at = 0;
    for (i, n) in names {
        while base.get(at).is_some_and(|b| (b.item, &*b.name) < (i, n)) {
            at += 1;
        }
        if base.get(at).is_none_or(|b| (b.item, &*b.name) != (i, n)) {
            out.push((i, n));
        }
    }
}

/// Puts an LTP attribute back to what an item itself held: `None` takes a cell's own entry away,
/// so that it follows its fixture again.
pub(super) fn set_held(
    held: &mut BTreeMap<Item, BTreeMap<String, Value>>,
    item: Item,
    name: &str,
    value: Option<Value>,
) {
    let slot = held.get_mut(&item).and_then(|a| a.get_mut(name));
    match (slot, value) {
        (Some(slot), Some(v)) => *slot = v,
        (None, Some(v)) => {
            held.entry(item).or_default().insert(name.to_string(), v);
        }
        (Some(_), None) if item.cell.is_some() => {
            if let Some(a) = held.get_mut(&item) {
                a.remove(name);
            }
        }
        _ => {}
    }
}

/// The clip that governs a track now.
fn tr_clip(run: &TimelineRun, ti: usize) -> Option<(Ms, u32)> {
    run.tracks.get(ti)?.clip
}
