//! A timeline playing (TML-05..13, `specs/modules/timeline.md`): the transport, the clock and
//! what a track does. One timeline is on at a time. Each tick the position moves from `p0` to
//! `p1`; whatever lies in between happens at its own moment, `now - (p1 - position)`, through the
//! same code as by hand (`settle`, `update_one`), so nothing depends on the tick grid and a jump
//! is the same walk from 0 (TML-09). Live state, never saved.

use std::cmp::Ordering;

use super::*;
use crate::timeline::{AtEnd, Clip, Ms, Reading, Timeline, TimelineLive, Track};

const EPS: f64 = 1e-9;
/// A link never wakes sooner than this after the event that armed it.
const MIN_LINK: f64 = 0.025;
/// A line that starts at 0 and rises fires the playback with this.
const TINY: f32 = 1e-6;
/// TML-05: a reading this far behind the position makes it wait; further back is a jump.
const WAIT: f64 = 0.1;
/// TML-05: a reading or a tick this far ahead of what was expected is a jump.
const LEAP: f64 = 0.25;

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
}

impl TrackRun {
    fn new(playback: PlaybackId) -> TrackRun {
        TrackRun {
            playback,
            driven: true,
            hand: false,
            wake: None,
            clip: None,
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
    let rel = pos * 1000.0 - f64::from(clip.start);
    let i = clip.points.partition_point(|p| f64::from(p.0) <= rel);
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

/// The LTP attributes a playback's cues can set.
fn touched(p: &Playback) -> BTreeSet<(Item, String)> {
    let values = p
        .cues
        .iter()
        .flat_map(|c| c.values.iter().chain(&c.dormant));
    values
        .flat_map(|(i, a)| a.keys().map(move |n| (*i, n.clone())))
        .collect()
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
                (run.position, run.jump) = (0.0, Some(0.0));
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
            self.timeline_release_run(old, now, Some(&tracks));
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
            tracks: tracks.into_iter().map(TrackRun::new).collect(),
            base: self.held.clone(),
        });
        self.timeline_up(id);
        Ok(())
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
                (run.position, run.inclusive, run.stale, run.jump) = (0.0, true, true, None);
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
        // Simplest for now: the whole timeline jumps to where it is (TML-09).
        if let Some(run) = self
            .timeline
            .as_mut()
            .filter(|r| changed && !on && r.id == id)
        {
            run.jump.get_or_insert(run.position);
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
            self.timeline_release_run(run, now, None);
        }
    }

    /// Every driven playback goes as its own Release, except those in `keep`; the timeline's
    /// own state goes inactive and where Play starts is 0 again.
    fn timeline_release_run(
        &mut self,
        run: TimelineRun,
        now: Timestamp,
        keep: Option<&[PlaybackId]>,
    ) {
        for t in run.tracks.iter().filter(|t| t.driven) {
            if keep.is_some_and(|k| k.contains(&t.playback)) {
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
            if let Some((cue, left)) = link {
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
            self.timeline_release_run(run, now, None);
            return;
        };
        let (length, at_end) = (secs(tl.length), tl.at_end);
        let synced = run.tracks.len() == tl.tracks.len()
            && (run.tracks.iter().zip(&tl.tracks)).all(|(a, b)| a.playback == b.playback);
        if !synced {
            let old = std::mem::take(&mut run.tracks);
            let known = |p: PlaybackId| old.iter().find(|o| o.playback == p).cloned();
            run.tracks = (tl.tracks.iter())
                .map(|t| known(t.playback).unwrap_or_else(|| TrackRun::new(t.playback)))
                .collect();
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
                None if dt > LEAP => jump = Some(run.position + dt),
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
                        self.timeline_release_run(run, now, None);
                        return;
                    }
                    AtEnd::Loop if self.timeline_reading.is_none() => {
                        self.timeline_loop(&mut run, length, p1, now);
                    }
                    _ => (run.playing, run.position) = (false, length),
                }
            }
        }
        self.timeline_follow(&run);
        self.timeline = Some(run);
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
            (t.clip, t.wake) = (None, None);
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
            let (level, rising) = level_at(clip, run.position);
            if let Some(state) = self.states.get_mut(&t.playback) {
                state.level = if level <= 0.0 && rising { TINY } else { level };
            }
        }
    }

    /// TML-09: every track that is not muted goes where playing from 0 to `t` would leave it.
    /// For now that is just that: the state of the track reset, its LTP values back to what they
    /// were at Play, and the events from 0 to `t` replayed at their own moments.
    fn timeline_jump(&mut self, run: &mut TimelineRun, t: f64, now: Timestamp) {
        let muted = self
            .timeline_muted
            .get(&run.id)
            .cloned()
            .unwrap_or_default();
        let level = self.states.get(&run.id).map_or(1.0, |s| s.level);
        for track in run
            .tracks
            .iter_mut()
            .filter(|t| !muted.contains(&t.playback))
        {
            *track = TrackRun::new(track.playback);
            self.cue_fx.remove(&track.playback);
            let Some(state) = self.states.get_mut(&track.playback) else {
                continue;
            };
            *state = PlaybackState {
                over: Some(level),
                ..PlaybackState::default()
            };
            let attributes = (self.playbacks.get(&track.playback)).map(touched);
            for (item, name) in attributes.into_iter().flatten() {
                if let Some(v) = run.base.get(&item).and_then(|a| a.get(&name)) {
                    self.put_held(item, &name, *v);
                }
            }
        }
        let span = Span {
            from: 0.0,
            inclusive: true,
            upto: t,
        };
        self.timeline_advance(run, span, t, now);
    }

    /// Sets what an LTP attribute holds; a cell without an entry of its own follows its fixture.
    fn put_held(&mut self, item: Item, name: &str, value: Value) {
        if item.cell.is_some() && held_value(&self.held, item, name).is_none() {
            return;
        }
        let own = self.held.get_mut(&item).and_then(|a| a.get_mut(name));
        match (own, item.cell) {
            (Some(slot), _) => *slot = value,
            (None, None) => {
                self.held
                    .entry(item)
                    .or_default()
                    .insert(name.to_string(), value);
            }
            (None, Some(_)) => {}
        }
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
        let mut after = None;
        while let Some((key, thing)) = self.timeline_peek(run, span, after) {
            let s = now - (stamp_end - key.pos).max(0.0);
            self.timeline_do(run, key, thing, s);
            after = Some(key);
        }
        self.connected = connected; // TML-13: a chase the timeline fires takes no Go block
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
        let mut best: Option<(Key, Thing)> = None;
        for (ti, tr) in run.tracks.iter().enumerate() {
            if muted.is_some_and(|m| m.contains(&tr.playback)) {
                continue;
            }
            let Some(track) = tl.tracks.get(ti).filter(|t| t.playback == tr.playback) else {
                continue;
            };
            // Whether it can be the next thing here; the best of all tracks is kept as well.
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
            let first = track
                .cues
                .partition_point(|e| secs(e.time) < span.from - EPS);
            for (i, e) in track.cues.iter().enumerate().skip(first) {
                if secs(e.time) > span.upto + EPS || offer(secs(e.time), 1, i, Thing::Cue(i)) {
                    break;
                }
            }
            let first = track
                .clips
                .partition_point(|c| secs(c.start) < span.from - EPS);
            for (i, c) in track.clips.iter().enumerate().skip(first) {
                if secs(c.start) > span.upto + EPS || offer(secs(c.start), 2, i, Thing::Start(i)) {
                    break;
                }
            }
            let Some(clip) = tr.clip.and_then(|c| find_clip(track, c)) else {
                continue;
            };
            let (base, points) = (secs(clip.start), &clip.points);
            let lo = points.partition_point(|p| base + secs(p.0) < span.from - EPS);
            for j in lo.max(2).saturating_sub(1)..points.len() {
                let (Some(a), Some(b)) = (points.get(j - 1), points.get(j)) else {
                    break;
                };
                if base + secs(a.0) > span.upto + EPS {
                    break;
                }
                if a.1 < trigger && b.1 >= trigger {
                    let k = f64::from((trigger - a.1) / (b.1 - a.1));
                    let pos = base + secs(a.0) + k * (secs(b.0) - secs(a.0));
                    if offer(pos, 4, j, Thing::Cross) {
                        break;
                    }
                }
                let thing = if j + 1 == points.len() {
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

    /// One thing, at the moment `s`.
    fn timeline_do(&mut self, run: &mut TimelineRun, key: Key, thing: Thing, s: Timestamp) {
        let ti = key.track;
        let Some(t) = run.tracks.get(ti) else {
            return;
        };
        let (pb, hand) = (t.playback, t.hand);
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
                Some((_, Wake::Link(cue))) => self.cue_event(run, ti, key.pos, s, Some(cue)),
                Some((_, Wake::Fallen)) => {
                    self.timeline_settle(pb, s);
                    self.update_one(pb, s);
                }
                None => {}
            },
            Thing::Point(_) => {
                if let Some(seg) = point {
                    self.clip_point(pb, seg, s);
                }
            }
            Thing::Cross => {
                self.timeline_settle(pb, s);
                self.set_line(pb, self.settings.ltp_trigger_level, s);
            }
            Thing::End => self.clip_end(run, ti, key.pos, s, true),
        }
    }

    /// A clip start or a cue event takes the track back from a hand.
    fn take_track(&mut self, run: &mut TimelineRun, ti: usize, wake_goes: bool) {
        let level = self.states.get(&run.id).map_or(1.0, |s| s.level);
        let Some(t) = run.tracks.get_mut(ti) else {
            return;
        };
        (t.driven, t.hand) = (true, false);
        if wake_goes {
            t.wake = None;
        }
        if let Some(state) = self.states.get_mut(&t.playback) {
            state.over = Some(level);
        }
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
        self.timeline_settle(pb, s);
        let list = self.playbacks.get(&pb).is_some_and(is_list);
        let Some(n) = cue else {
            self.release_inner(pb, s);
            self.update_one(pb, s); // the falls count from `s`
            return;
        };
        if let Some(state) = self.states.get_mut(&pb) {
            state.level = 1.0;
            state.blocked = false;
            if list {
                state.run.pending.push(ListAction::Goto(n));
            }
        }
        self.fire(pb);
        self.update_one(pb, s);
        // CUE-20: the link the cue armed is the timeline's, so it stands still while it is paused.
        let link = self.states.get_mut(&pb).and_then(|st| st.run.take_link(s));
        if let (Some((cue, left)), Some(t)) = (link, run.tracks.get_mut(ti)) {
            t.wake = Some((pos + left.max(MIN_LINK), Wake::Link(cue)));
        }
    }

    /// Writes the level the line has at the moment `s`, then lets it do what a fader does.
    fn set_line(&mut self, pb: PlaybackId, level: f32, s: Timestamp) {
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
            .is_some_and(|p| p.fader_mode == FaderMode::Mode1);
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
        self.take_track(run, ti, true);
        if let Some(t) = run.tracks.get_mut(ti) {
            t.clip = Some((seg.start, seg.id));
        }
        self.timeline_settle(pb, s);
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
        self.set_line(pb, level, s);
        if !self.states.get(&pb).is_some_and(PlaybackState::is_active) && self.fire(pb) {
            self.list_fired(pb); // a line that starts at 0 and stays there
            self.update_one(pb, s);
        }
        self.fall_from(pb, seg.next, level, s);
    }

    /// TML-07: a point of the clip that governs: the fader goes to its level. A point at 0 from
    /// which the line rises again lets go first and then comes in with the tiny level.
    fn clip_point(&mut self, pb: PlaybackId, seg: Seg, s: Timestamp) {
        self.timeline_settle(pb, s);
        if seg.level <= 0.0 && seg.next.is_some_and(|n| n > 0.0) {
            self.set_line(pb, 0.0, s);
            self.set_line(pb, TINY, s);
        } else {
            self.set_line(pb, seg.level, s);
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
                Some(((clip.start, clip.id), level_at(clip, pos).0))
            });
        self.timeline_settle(pb, s);
        if let (Some((c, level)), Some(t)) = (covering, run.tracks.get_mut(ti)) {
            t.clip = Some(c);
            self.set_line(pb, level, s);
            return;
        }
        self.set_line(pb, 0.0, s);
        let fall = self.states.get(&pb).and_then(|st| st.fall);
        let fade_out = self
            .playbacks
            .get(&pb)
            .map_or(0.0, |p| f64::from(p.times().fade_out));
        if let (Some((_, from)), Some(t)) = (fall, run.tracks.get_mut(ti)) {
            t.wake = Some((pos + f64::from(from) * fade_out + 1e-6, Wake::Fallen));
        }
    }

    /// What `held` has to say at the moment `s` for what the playback can touch, so that a Go,
    /// a fade or a release that starts then finds the LTP output as it was, and a release
    /// that is over by then has put its end value there.
    fn timeline_settle(&mut self, id: PlaybackId, s: Timestamp) {
        let mut pairs: Vec<(Item, String)> = Vec::new();
        if let (Some(p), Some(state)) = (self.playbacks.get(&id), self.states.get(&id)) {
            if is_list(p) {
                pairs.extend(state.run.attributes().map(|(i, n)| (i, n.to_string())));
            } else if let Some(values) = p.values() {
                for (i, a) in values {
                    pairs.extend(a.keys().map(|n| (*i, n.clone())));
                }
            }
            for (i, a) in &state.from {
                pairs.extend(a.keys().map(|n| (*i, n.clone())));
            }
            for (i, a) in state.release.iter().flat_map(|r| &r.entries) {
                pairs.extend(a.keys().map(|n| (*i, n.clone())));
            }
        }
        pairs.sort();
        pairs.dedup();
        let src = MergeSources {
            playbacks: &self.playbacks,
            states: &self.states,
            programmer: self.blind.as_ref().unwrap_or(&self.programmer),
            palettes: &self.palettes,
            swop_owner: self.swop_owner,
        };
        let values: Vec<(Item, String, Value)> = (pairs.into_iter())
            .filter_map(|(item, name)| {
                let fixture = self.fixtures.get(&item.fixture)?;
                let mode = resolve_mode(&self.profiles, fixture)?;
                let l = mode
                    .item_logical(item.cell, &name)
                    .filter(|l| l.kind == AttributeKind::Ltp)?;
                let held =
                    merge_attribute(&src, fixture, mode, &l, s, (item.cell, &|_| false), None);
                Some((item, name, held?.value))
            })
            .collect();
        for (item, name, value) in values {
            self.put_held(item, &name, value);
        }
        if let Some(state) = self.states.get_mut(&id) {
            if state.release.as_ref().is_some_and(|r| r.finished(s)) {
                state.release = None;
            }
            state.falls.retain(|f| !f.finished(s));
        }
    }
}

/// The clip that governs a track now.
fn tr_clip(run: &TimelineRun, ti: usize) -> Option<(Ms, u32)> {
    run.tracks.get(ti)?.clip
}
