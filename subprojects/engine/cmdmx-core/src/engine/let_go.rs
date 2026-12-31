//! ENG-30: a look that is let go stays in the merge of ENG-28, frozen as it was, while its level and
//! its cover go to 0 over its release time (`specs/modules/engine-merge.md`).

use super::*;

/// The keys of falls: above the sources of unfolded cues (CUE-72), never a playback.
const FALL_BASE: PlaybackId = 0xFFFF_0000;

/// One look on its way out.
#[derive(Debug, Clone)]
pub(super) struct Fall {
    /// Its own id in the merge.
    pub(super) key: PlaybackId,
    /// The playback it came from.
    pub(super) of: PlaybackId,
    /// The playback as it was, stripped: no group, the first cue of a memory, no cues of a list.
    pub(super) playback: Playback,
    pub(super) state: PlaybackState,
    pub(super) fx: CueFx,
    /// Set by the first tick after the release.
    pub(super) start: Option<Timestamp>,
    pub(super) duration: f32,
    /// The moment it stands still at: ramps, fades and covers are read there.
    pub(super) at: Timestamp,
}

impl Fall {
    fn progress(&self, now: Timestamp) -> f32 {
        fade_progress(self.start.map_or(0.0, |s| (now - s) as f32), self.duration)
    }

    /// When it is over, once its clock runs.
    pub(super) fn end(&self) -> Option<Timestamp> {
        self.start.map(|s| s + f64::from(self.duration))
    }

    fn finished(&self, now: Timestamp) -> bool {
        self.start
            .is_some_and(|s| (now - s) as f32 >= self.duration)
    }

    /// TML-34: what it is read at moves along with a jump.
    pub(super) fn skip_time(&mut self, by: f64) {
        self.start = self.start.map(|s| s + by);
        self.at += by;
        self.state.run.skip_time(by);
        self.fx.skip_time(by);
    }
}

fn find(falls: &[Fall], id: PlaybackId) -> Option<&Fall> {
    (id >= FALL_BASE)
        .then(|| falls.iter().find(|f| f.key == id))
        .flatten()
}

/// One source of a merge: a playback, or a look that is let go; with the moment to read it at.
pub(super) type Looked<'a> = (PlaybackId, &'a Playback, &'a PlaybackState, Timestamp);

impl<'a> MergeSources<'a> {
    /// The falls as sources.
    pub(super) fn looks_let_go(&self) -> impl Iterator<Item = Looked<'a>> {
        (self.falls.iter()).map(|f| (f.key, &f.playback, &f.state, f.at))
    }

    /// The playback `id` came from: itself, unless it is a fall.
    pub(super) fn of(&self, id: PlaybackId) -> PlaybackId {
        find(self.falls, id).map_or(id, |f| f.of)
    }

    /// PBK-27: a held Swop silences it.
    pub(super) fn silenced(&self, id: PlaybackId) -> bool {
        self.swop_owner.is_some_and(|o| o != id)
    }
}

impl<'a> EffectSources<'a> {
    pub(super) fn playback(&self, id: PlaybackId) -> Option<&'a Playback> {
        self.playbacks
            .get(&id)
            .or_else(|| find(self.falls, id).map(|f| &f.playback))
    }

    pub(super) fn state(&self, id: PlaybackId) -> Option<&'a PlaybackState> {
        self.states
            .get(&id)
            .or_else(|| find(self.falls, id).map(|f| &f.state))
    }

    pub(super) fn fx(&self, id: PlaybackId) -> Option<&'a CueFx> {
        self.cue_fx
            .get(&id)
            .or_else(|| find(self.falls, id).map(|f| &f.fx))
    }

    /// The effects of every playback, then of every fall.
    pub(super) fn all_fx(&self) -> impl Iterator<Item = (PlaybackId, &'a CueFx)> {
        (self.cue_fx.iter().map(|(id, f)| (*id, f)))
            .chain(self.falls.iter().map(|f| (f.key, &f.fx)))
    }

    pub(super) fn fall(&self, id: PlaybackId) -> Option<&'a Fall> {
        find(self.falls, id)
    }
}

impl Engine {
    /// The release time of a playback.
    pub(super) fn release_time(&self, id: PlaybackId) -> f32 {
        let own = self.playbacks.get(&id).and_then(|p| p.release_time);
        own.unwrap_or(self.settings.release_time)
    }

    /// One playback goes: with a `duration` its look stays as a fall of that length.
    pub(super) fn release_now(
        &mut self,
        id: PlaybackId,
        duration: Option<f32>,
        all: bool,
        now: Timestamp,
    ) {
        // What is let go is what the last tick showed; within a timeline's event, what it is at the event.
        let at = self.last_tick.filter(|t| *t <= now).unwrap_or(now);
        if let Some(duration) = duration.filter(|d| *d > 0.0) {
            if let Some(was) = self.frozen(id) {
                if self.leaves_fall(id, &was, at) {
                    self.push_fall(id, was, duration, at);
                }
            }
        }
        self.kill_playback(id, all, None);
    }

    /// The state of an active playback as a fall keeps it.
    fn frozen(&self, id: PlaybackId) -> Option<PlaybackState> {
        let state = self.states.get(&id).filter(|s| s.is_active())?;
        let mut was = state.clone();
        // The fader level it had, for its effects' clocks (FX-57) and a Mode 2 cover.
        was.level = was.effective_level();
        (was.flash, was.swop, was.latched) = (false, false, false);
        (was.release, was.before, was.triggered) = (None, None, None);
        was.from.clear();
        Some(was)
    }

    /// ENG-30: has it a level or a cover above 0, or an effect, on some `Htp` attribute?
    fn leaves_fall(&self, id: PlaybackId, state: &PlaybackState, now: Timestamp) -> bool {
        let Some(playback) = self.playbacks.get(&id) else {
            return false;
        };
        let effect = self.cue_fx.get(&id).is_some_and(|fx| {
            fx.runs.iter().any(|r| {
                (r.entry.attributes.iter()).any(|a| r.entry.members.iter().any(|&m| self.htp(m, a)))
            })
        });
        if effect {
            return true;
        }
        let shows = |item: Item, name: &str, stored: Option<Stored>| {
            let fixture = self.fixtures.get(&item.fixture)?;
            let mode = resolve_mode(&self.profiles, fixture)?;
            let l = mode
                .item_logical(item.cell, name)
                .filter(|l| l.kind == AttributeKind::Htp)?;
            let resolve = |s| resolve_stored(&self.palettes, item, fixture, mode, l.name, s);
            let value = match stored {
                Some(s) => resolve(s),
                None => state.run.fade_value(item, l.name, now, resolve)?.0,
            };
            let own_only = item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c)) && name == DIMMER;
            let full = own_only || l.default != Value::Level(0.0);
            let cover = htp_cover(playback, state, full, &[item], l.name, now);
            (value.level() * state.out_master() > 0.0 || cover > 0.0).then_some(())
        };
        if is_list(playback) {
            (state.run.attributes()).any(|(i, n)| shows(i, n, None).is_some())
        } else {
            playback.values().is_some_and(|v| {
                v.iter()
                    .any(|(&i, a)| a.iter().any(|(n, &s)| shows(i, n, Some(s)).is_some()))
            })
        }
    }

    fn push_fall(&mut self, id: PlaybackId, was: PlaybackState, duration: f32, at: Timestamp) {
        let fx = self.cue_fx.remove(&id);
        let (Some(playback), Some(state)) = (self.playbacks.get(&id), self.states.get_mut(&id))
        else {
            return;
        };
        let mut copy = playback.clone();
        copy.group = None;
        if is_list(&copy) {
            // Its values are in `state.run`. Without cues a list is one no more, a chase is.
            copy.cues.clear();
            copy.kind = PlaybackKind::Chase;
        } else {
            copy.cues.truncate(1);
        }
        state.falling = true;
        self.falls_made = self.falls_made.wrapping_add(1);
        self.falls.push(Fall {
            key: FALL_BASE + (self.falls_made & 0xFFFF),
            of: id,
            playback: copy,
            state: was,
            fx: fx.unwrap_or_default(),
            start: None,
            duration,
            at,
        });
    }

    /// Start the clocks of the new falls and work out how far each is let go at `now`. A fall
    /// that is over goes before the merge, as does one of a playback that is no more.
    pub(super) fn clock_falls(&mut self, now: Timestamp) {
        if self.falls.is_empty() && !self.states.values().any(|s| s.falling) {
            return;
        }
        let playbacks = &self.playbacks;
        self.falls.retain_mut(|f| {
            f.start.get_or_insert(now);
            f.state.gone = f.progress(now);
            !f.finished(now) && playbacks.contains_key(&f.of)
        });
        for (id, state) in &mut self.states {
            state.falling = self.falls.iter().any(|f| f.of == *id);
        }
    }

    /// The effect clocks of the falls run on.
    pub(super) fn advance_falls(&mut self, now: Timestamp) {
        let mut falls = std::mem::take(&mut self.falls);
        for f in &mut falls {
            let level = f.state.level;
            for r in &mut f.fx.runs {
                self.advance_run(r, Some(&f.playback), level, (now, f.at));
                r.refresh(&self.palettes);
            }
        }
        self.falls = falls;
    }
}
