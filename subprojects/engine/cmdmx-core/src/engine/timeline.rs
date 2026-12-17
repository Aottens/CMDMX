//! Timelines in the engine (TML-01..04, `specs/modules/timeline.md`): the edits, the places a
//! delete or a renumber reaches, and the check after loading. What a timeline holds is
//! `timeline.rs`. Every edit checks first on a copy and then replaces the timeline, so a refusal
//! changes nothing.

use super::*;
use crate::timeline::song_length;
use crate::timeline::{
    Clip, CueEvent, Marker, Ms, Put, Timeline, TimelineChange, Track, MAX_ITEMS, MAX_LENGTH,
    MAX_MARKERS, MAX_TRACKS, MIN_LENGTH,
};

fn refuse<T>(message: impl Into<String>) -> Result<T, CoreError> {
    Err(CoreError::TimelineRefused(message.into()))
}

/// "2.3", the handle the operator knows a playback by.
fn handle_of(p: &Playback) -> String {
    format!("{}.{}", p.page, p.slot)
}

/// What a track of this playback holds: clips for a memory or chase, events for a cue list;
/// `None` for a master or a timeline, which cannot be on a track.
fn takes_events(p: &Playback) -> Option<bool> {
    match p.kind {
        PlaybackKind::Chase => Some(false),
        PlaybackKind::Cues => Some(p.is_cue_list()),
        _ => None,
    }
}

/// Seconds as whole milliseconds, 0 to 6 hours.
fn ms(seconds: f64) -> Result<Ms, CoreError> {
    let ms = (seconds * 1000.0).round();
    if !(0.0..=f64::from(MAX_LENGTH)).contains(&ms) {
        return refuse("A time is 0 to 6 hours");
    }
    Ok(ms as Ms)
}

/// Whether an item may start at `time`: a clip before the end, an event up to it.
fn fits(time: Ms, clip: bool, length: Ms) -> bool {
    time < length || (!clip && time == length)
}

/// Takes the item with this id off whichever track holds it.
fn take(t: &mut Timeline, id: u32) -> bool {
    for track in &mut t.tracks {
        if let Some(i) = track.clips.iter().position(|c| c.id == id) {
            track.clips.remove(i);
            return true;
        }
        if let Some(i) = track.cues.iter().position(|c| c.id == id) {
            track.cues.remove(i);
            return true;
        }
    }
    false
}

impl Engine {
    fn timelines(&self) -> impl Iterator<Item = &Timeline> {
        self.playbacks.values().filter_map(|p| p.timeline.as_ref())
    }

    /// Runs `f` on a copy of the timeline of playback `id` and keeps it when `f` allows.
    fn edit_timeline(
        &mut self,
        id: PlaybackId,
        f: impl FnOnce(&Engine, &mut Timeline) -> Result<(), CoreError>,
    ) -> Result<(), CoreError> {
        let p = (self.playbacks.get(&id))
            .filter(|_| !hidden(id))
            .ok_or(CoreError::UnknownPlayback(id))?;
        let Some(mut t) = p.timeline.clone() else {
            return refuse(format!("{} holds no timeline", handle_of(p)));
        };
        f(self, &mut t)?;
        if let Some(p) = self.playbacks.get_mut(&id) {
            p.timeline = Some(t);
        }
        Ok(())
    }

    /// TML-01: an empty timeline of 3 minutes on a handle, or the first free one.
    pub fn timeline_create(
        &mut self,
        handle: Option<(u16, u16)>,
        name: Option<&str>,
    ) -> Result<PlaybackId, CoreError> {
        let legend = name.unwrap_or("");
        check_legend(legend)?;
        let free = || {
            (1..=PAGES)
                .flat_map(|page| (1..=self.settings.faders_per_page).map(move |slot| (page, slot)))
                .find(|&(page, slot)| self.playback_at(page, slot, false).is_none())
        };
        let Some((page, slot)) = handle.or_else(free) else {
            return refuse("There is no free handle");
        };
        self.check_empty_handle(page, slot)?;
        let id = self.playback_next_id;
        self.add_playback(Playback {
            kind: PlaybackKind::Timeline,
            timeline: Some(Timeline::default()),
            legend: legend.to_string(),
            cues: Vec::new(),
            ..Playback::new(id, page, slot, Values::new())
        });
        Ok(id)
    }

    /// TML-02: length (1 s to 6 h), beat grid and what happens at the end.
    pub fn timeline_set(
        &mut self,
        id: PlaybackId,
        change: &TimelineChange,
    ) -> Result<(), CoreError> {
        self.edit_timeline(id, |e, t| {
            if let Some(song) = change.song {
                if let Some(m) = song {
                    let Some(m) = e
                        .media
                        .iter()
                        .find(|x| x.id == m && x.kind == MediaKind::Audio)
                    else {
                        return refuse(format!("Media {m} is no sound of the library"));
                    };
                    if !t.length_typed {
                        t.length = song_length(m.duration);
                    }
                }
                t.song = song;
            }
            if let Some(seconds) = change.length {
                let length = ms(seconds)?;
                if length < MIN_LENGTH {
                    return refuse("A timeline is 1 second to 6 hours long");
                }
                (t.length, t.length_typed) = (length, true);
            }
            if let Some(grid) = change.grid {
                if grid.is_some_and(|g| !g.valid()) {
                    return refuse("A beat grid is 1 to 600 BPM");
                }
                t.grid = grid;
            }
            if let Some(at_end) = change.at_end {
                t.at_end = at_end;
            }
            Ok(())
        })
    }

    /// TML-02: a track for a playback, empty, or none.
    pub fn timeline_track(
        &mut self,
        id: PlaybackId,
        playback: PlaybackId,
        on: bool,
    ) -> Result<(), CoreError> {
        self.edit_timeline(id, |e, t| {
            let at = t.tracks.iter().position(|x| x.playback == playback);
            match (on, at) {
                (true, Some(_)) => return refuse("That playback has a track already"),
                (false, None) => return refuse("That playback has no track"),
                (false, Some(i)) => {
                    t.tracks.remove(i);
                }
                (true, None) => {
                    e.track_target(playback)?;
                    if t.tracks.len() >= MAX_TRACKS {
                        return refuse(format!("A timeline has at most {MAX_TRACKS} tracks"));
                    }
                    t.tracks.push(Track::new(playback));
                }
            }
            Ok(())
        })
    }

    /// The playback a track may point to, and whether it takes events.
    fn track_target(&self, playback: PlaybackId) -> Result<(&Playback, bool), CoreError> {
        let p = (self.playbacks.get(&playback))
            .filter(|_| !hidden(playback))
            .ok_or(CoreError::UnknownPlayback(playback))?;
        match takes_events(p) {
            Some(events) => Ok((p, events)),
            None => refuse(format!("{} cannot be on a track", handle_of(p))),
        }
    }

    /// TML-02: put clips and events, making the tracks they need; an `id` replaces that item,
    /// also from another track. All or nothing.
    pub fn timeline_put(&mut self, id: PlaybackId, puts: &[Put]) -> Result<(), CoreError> {
        self.edit_timeline(id, |e, t| {
            let mut items = t.item_count();
            for put in puts {
                let (p, events) = e.track_target(put.playback)?;
                let start = ms(put.start)?;
                let (points, cue) = match (&put.points, put.cue) {
                    (Some(points), None) if !events => (Some(points), None),
                    (None, Some(cue)) if events => (None, Some(cue)),
                    (Some(_), None) => {
                        return refuse(format!("{} is a cue list: it takes events", handle_of(p)))
                    }
                    (None, Some(_)) => {
                        return refuse(format!("{} takes clips, not events", handle_of(p)))
                    }
                    _ => return refuse("An item is a clip with points or an event with a cue"),
                };
                if !fits(start, points.is_some(), t.length) {
                    return refuse("An item lies within the timeline");
                }
                if let Some(n) = cue
                    .flatten()
                    .filter(|n| !p.cues.iter().any(|c| c.number == *n))
                {
                    return Err(CoreError::UnknownCue(n));
                }
                let clip = match points {
                    Some(points) => {
                        let points = (points.iter())
                            .map(|&(time, level)| Ok((ms(time)?, level)))
                            .collect::<Result<Vec<_>, CoreError>>()?;
                        let clip = Clip {
                            id: 0,
                            start,
                            points,
                        };
                        if !clip.valid() {
                            return refuse(
                                "A clip has two or more points, from 0, rising, at 0 to 100 %",
                            );
                        }
                        Some(clip)
                    }
                    None => None,
                };
                if let Some(old) = put.id {
                    if !take(t, old) {
                        return refuse(format!("There is no item {old} on this timeline"));
                    }
                    items -= 1;
                }
                if items >= MAX_ITEMS {
                    return refuse(format!(
                        "A timeline has at most {MAX_ITEMS} clips and events"
                    ));
                }
                items += 1;
                let new = match put.id {
                    Some(old) => old,
                    None => {
                        let next = t.next_id;
                        t.next_id = next
                            .checked_add(1)
                            .map_or_else(|| refuse("No ids left"), Ok)?;
                        next
                    }
                };
                let at = match t.tracks.iter().position(|x| x.playback == put.playback) {
                    Some(i) => i,
                    None if t.tracks.len() >= MAX_TRACKS => {
                        return refuse(format!("A timeline has at most {MAX_TRACKS} tracks"))
                    }
                    None => {
                        t.tracks.push(Track::new(put.playback));
                        t.tracks.len() - 1
                    }
                };
                let Some(track) = t.tracks.get_mut(at) else {
                    return Ok(());
                };
                match clip {
                    Some(clip) => track.clips.push(Clip { id: new, ..clip }),
                    None => track.cues.push(CueEvent {
                        id: new,
                        time: start,
                        cue: cue.flatten(),
                    }),
                }
            }
            // One sort at the end keeps a put of thousands from costing a sort each.
            t.sort();
            Ok(())
        })
    }

    /// TML-02: take clips and events off by id; refused when one is not there.
    pub fn timeline_remove(&mut self, id: PlaybackId, items: &[u32]) -> Result<(), CoreError> {
        let items: BTreeSet<u32> = items.iter().copied().collect();
        self.edit_timeline(id, |_, t| {
            let before = t.item_count();
            for track in &mut t.tracks {
                track.clips.retain(|c| !items.contains(&c.id));
                track.cues.retain(|c| !items.contains(&c.id));
            }
            if before - t.item_count() != items.len() {
                return refuse("Some of these items are not on this timeline");
            }
            Ok(())
        })
    }

    /// TML-02: move clips and events by seconds, none before 0 or past the end.
    pub fn timeline_move(
        &mut self,
        id: PlaybackId,
        items: &[u32],
        by: f64,
    ) -> Result<(), CoreError> {
        let items: BTreeSet<u32> = items.iter().copied().collect();
        let by = (by * 1000.0).round();
        if !(-f64::from(MAX_LENGTH)..=f64::from(MAX_LENGTH)).contains(&by) {
            return refuse("A time is 0 to 6 hours");
        }
        self.edit_timeline(id, |_, t| {
            let length = t.length;
            let to = |time: Ms, clip: bool| {
                (i64::from(time).checked_add(by as i64))
                    .and_then(|n| Ms::try_from(n).ok())
                    .filter(|&n| fits(n, clip, length))
                    .map_or_else(
                        || refuse("Nothing goes before the start or past the end"),
                        Ok,
                    )
            };
            let mut found = 0;
            for track in &mut t.tracks {
                for clip in track.clips.iter_mut().filter(|c| items.contains(&c.id)) {
                    clip.start = to(clip.start, true)?;
                    found += 1;
                }
                for event in track.cues.iter_mut().filter(|c| items.contains(&c.id)) {
                    event.time = to(event.time, false)?;
                    found += 1;
                }
            }
            if found != items.len() {
                return refuse("Some of these items are not on this timeline");
            }
            t.sort();
            Ok(())
        })
    }

    /// TML-02: replace the markers, kept in time order.
    pub fn timeline_markers(
        &mut self,
        id: PlaybackId,
        markers: Vec<Marker>,
    ) -> Result<(), CoreError> {
        self.edit_timeline(id, |_, t| {
            if markers.len() > MAX_MARKERS {
                return refuse(format!("A timeline has at most {MAX_MARKERS} markers"));
            }
            if markers.iter().any(|m| !m.valid() || m.time > t.length) {
                return refuse(
                    "A marker is within the timeline, with a name of at most 32 characters",
                );
            }
            t.markers = markers;
            t.sort();
            Ok(())
        })
    }

    /// TML-03: the clips and events on tracks of these playbacks (an empty track counts 1) and
    /// the number of timelines they are on, for the confirm of a delete.
    pub fn timeline_places(&self, playbacks: &[PlaybackId]) -> (usize, usize) {
        let (mut places, mut timelines) = (0, 0);
        for t in self.timelines() {
            let on = t.tracks.iter().filter(|x| playbacks.contains(&x.playback));
            let counts: Vec<usize> = on.map(|x| (x.clips.len() + x.cues.len()).max(1)).collect();
            places += counts.iter().sum::<usize>();
            timelines += usize::from(!counts.is_empty());
        }
        (places, timelines)
    }

    /// TML-03: the events on these cues of a list, and the number of timelines they are on.
    pub fn timeline_cue_places(&self, list: PlaybackId, cues: &[CueNumber]) -> (usize, usize) {
        let (mut places, mut timelines) = (0, 0);
        for t in self.timelines() {
            let on = (t.tracks.iter().filter(|x| x.playback == list))
                .flat_map(|x| &x.cues)
                .filter(|e| e.cue.is_some_and(|n| cues.contains(&n)))
                .count();
            places += on;
            timelines += usize::from(on > 0);
        }
        (places, timelines)
    }

    /// TML-03: a delete takes the track of the playback with it.
    pub(super) fn timeline_forget(&mut self, playback: PlaybackId) {
        for t in self
            .playbacks
            .values_mut()
            .filter_map(|p| p.timeline.as_mut())
        {
            t.tracks.retain(|x| x.playback != playback);
        }
    }

    /// TML-03: the events on cues of `list` follow `f`: the cue it is now, or `None` when the
    /// cue is gone from this list. Delete, renumber and move all go through it.
    pub(super) fn timeline_follow_cues(
        &mut self,
        list: PlaybackId,
        mut f: impl FnMut(CueNumber) -> Option<CueNumber>,
    ) {
        for t in self
            .playbacks
            .values_mut()
            .filter_map(|p| p.timeline.as_mut())
        {
            for track in t.tracks.iter_mut().filter(|x| x.playback == list) {
                track.cues.retain_mut(|event| match event.cue.map(&mut f) {
                    None => true, // off names no cue
                    Some(now) => {
                        event.cue = now;
                        now.is_some()
                    }
                });
            }
        }
    }

    /// TML-04: after loading, a track of a playback that cannot have one and an event of a
    /// cue that is not there are left out; with what reading left out that is one warning for
    /// the timeline.
    pub(super) fn check_timelines(&mut self, warnings: &mut Vec<String>) {
        let ids: Vec<PlaybackId> = (self.playbacks.values())
            .filter(|p| p.timeline.is_some())
            .map(|p| p.id)
            .collect();
        for id in ids {
            let Some(mut t) = (self.playbacks.get_mut(&id)).and_then(|p| p.timeline.take()) else {
                continue;
            };
            // TML-15: a song that is no sound of the show is left out, like a track.
            let broken = t.song.is_some_and(|s| {
                !self
                    .media
                    .iter()
                    .any(|m| m.id == s && m.kind == MediaKind::Audio)
            });
            if broken {
                (t.song, t.left_out) = (None, true);
            }
            let before = t.item_count() + t.tracks.len();
            t.tracks.retain_mut(|track| {
                let Some(p) = self
                    .playbacks
                    .get(&track.playback)
                    .filter(|_| !hidden(track.playback))
                else {
                    return false;
                };
                if takes_events(p).is_none() {
                    return false;
                }
                // A look that became a list since keeps its clips: they play as its fader.
                (track.cues).retain(|e| e.cue.is_none_or(|n| p.cues.iter().any(|c| c.number == n)));
                true
            });
            let left_out =
                std::mem::take(&mut t.left_out) || before != t.item_count() + t.tracks.len();
            if let Some(p) = self.playbacks.get_mut(&id) {
                if left_out {
                    let name = if p.legend.is_empty() {
                        handle_of(p)
                    } else {
                        p.legend.clone()
                    };
                    warnings.push(format!(
                        "playback {id} ({name}): parts of the timeline could not be kept and are left out"
                    ));
                }
                p.timeline = Some(t);
            }
        }
    }
}
