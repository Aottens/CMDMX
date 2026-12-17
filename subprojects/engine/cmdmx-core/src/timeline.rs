//! TML-01..04: what a timeline holds and how it is read from the show file
//! (`specs/modules/timeline.md`). Pure data; the edits are `engine/timeline.rs`.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::playback::{CueNumber, PlaybackId};
use crate::zone::MediaId;

/// Whole milliseconds from the start of the timeline or of a clip.
pub type Ms = u32;

/// TML-02: 1 s to 6 h, and 3 minutes when none is typed.
pub const MIN_LENGTH: Ms = 1_000;
pub const MAX_LENGTH: Ms = 21_600_000;
pub const DEFAULT_LENGTH: Ms = 180_000;
/// TML-02: the most tracks, clips and events together, and markers.
pub const MAX_TRACKS: usize = 64;
pub const MAX_ITEMS: usize = 5000;
pub const MAX_MARKERS: usize = 500;
/// A marker's name, as a legend.
pub const MAX_NAME: usize = 32;

/// TML-02: what a timeline does at its end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtEnd {
    #[default]
    Hold,
    Release,
    Loop,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub bpm: f32,
    pub first_beat: Ms,
}

impl Grid {
    pub fn valid(&self) -> bool {
        (1.0..=600.0).contains(&self.bpm) && self.first_beat <= MAX_LENGTH
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub time: Ms,
    pub name: String,
}

impl Marker {
    pub fn valid(&self) -> bool {
        self.time <= MAX_LENGTH && self.name.chars().count() <= MAX_NAME
    }
}

/// A block of a memory or chase: straight lines between `points` (time from its start, level).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: u32,
    pub start: Ms,
    pub points: Vec<(Ms, f32)>,
}

impl Clip {
    /// The first point is 0, times rise, levels are 0..=1; times stay within 6 h so no sum wraps.
    pub fn valid(&self) -> bool {
        self.start <= MAX_LENGTH
            && self.points.len() >= 2
            && self.points.first().is_some_and(|p| p.0 == 0)
            && self
                .points
                .windows(2)
                .all(|w| matches!(w, [a, b] if a.0 < b.0))
            && self.points.last().is_some_and(|p| p.0 <= MAX_LENGTH)
            && self.points.iter().all(|p| (0.0..=1.0).contains(&p.1))
    }
}

/// At `time`, go to `cue` of the list; `None` is off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueEvent {
    pub id: u32,
    pub time: Ms,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue: Option<CueNumber>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub playback: PlaybackId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<Clip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<CueEvent>,
}

impl Track {
    pub fn new(playback: PlaybackId) -> Track {
        Track {
            playback,
            clips: Vec::new(),
            cues: Vec::new(),
        }
    }
}

/// TML-15: the length a song gives a timeline, seconds as whole milliseconds, 1 s to 6 h.
pub fn song_length(seconds: f64) -> Ms {
    ((seconds * 1000.0)
        .round()
        .clamp(f64::from(MIN_LENGTH), f64::from(MAX_LENGTH))) as Ms
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timeline {
    pub length: Ms,
    /// TML-15: the sound that plays with it; an `Audio` entry of the media library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song: Option<MediaId>,
    /// TML-15: a length was typed, so a song does not set it.
    #[serde(skip_serializing_if = "is_false")]
    pub length_typed: bool,
    pub tracks: Vec<Track>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
    pub at_end: AtEnd,
    /// The id the next clip or event gets; above every id in use.
    pub next_id: u32,
    /// Reading left something out (TML-04); `Engine::from_show` says so once and clears it.
    #[serde(skip)]
    pub left_out: bool,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline {
            length: DEFAULT_LENGTH,
            song: None,
            length_typed: false,
            tracks: Vec::new(),
            markers: Vec::new(),
            grid: None,
            at_end: AtEnd::Hold,
            next_id: 1,
            left_out: false,
        }
    }
}

/// TML-02: one item to put on a timeline, times in seconds. `points` makes a clip (memory,
/// chase), `cue` an event (cue list; `Some(None)` is off). An `id` replaces that item.
#[derive(Debug, Clone, PartialEq)]
pub struct Put {
    pub playback: PlaybackId,
    pub id: Option<u32>,
    pub start: f64,
    pub points: Option<Vec<(f64, f32)>>,
    pub cue: Option<Option<CueNumber>>,
}

/// TML-02: what `Engine::timeline_set` changes; the length in seconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimelineChange {
    pub length: Option<f64>,
    /// TML-15: `Some(None)` takes the song away.
    pub song: Option<Option<MediaId>>,
    pub grid: Option<Option<Grid>>,
    pub at_end: Option<AtEnd>,
}

impl Timeline {
    /// Clips and events on all tracks.
    pub fn item_count(&self) -> usize {
        (self.tracks.iter())
            .map(|t| t.clips.len() + t.cues.len())
            .sum()
    }

    /// Items in time order (ties by id), markers by time.
    pub fn sort(&mut self) {
        for track in &mut self.tracks {
            track.clips.sort_by_key(|c| (c.start, c.id));
            track.cues.sort_by_key(|c| (c.time, c.id));
        }
        self.markers.sort_by_key(|m| m.time);
    }

    /// TML-04: what the file holds; what cannot be read or breaks a rule is left out and
    /// `left_out` says so. An item past the end is not broken (TML-02).
    fn read(value: &Value) -> Timeline {
        let mut t = Timeline::default();
        let Some(object) = value.as_object() else {
            t.left_out = true;
            return t;
        };
        if let Some(v) = object.get("length") {
            match v.as_u64().and_then(|n| Ms::try_from(n).ok()) {
                Some(n) if (MIN_LENGTH..=MAX_LENGTH).contains(&n) => t.length = n,
                _ => t.left_out = true,
            }
        }
        match object.get("song") {
            None | Some(Value::Null) => {}
            Some(v) => match v.as_u64().and_then(|n| MediaId::try_from(n).ok()) {
                Some(id) => t.song = Some(id),
                None => t.left_out = true,
            },
        }
        match object.get("length_typed") {
            None => {}
            Some(v) => match v.as_bool() {
                Some(b) => t.length_typed = b,
                None => t.left_out = true,
            },
        }
        if let Some(v) = object.get("at_end") {
            match AtEnd::deserialize(v) {
                Ok(a) => t.at_end = a,
                Err(_) => t.left_out = true,
            }
        }
        match object.get("grid") {
            None | Some(Value::Null) => {}
            Some(v) => match Grid::deserialize(v) {
                Ok(g) if g.valid() => t.grid = Some(g),
                _ => t.left_out = true,
            },
        }
        for v in array(object.get("markers"), &mut t.left_out) {
            match Marker::deserialize(v) {
                Ok(m) if m.valid() && t.markers.len() < MAX_MARKERS => t.markers.push(m),
                _ => t.left_out = true,
            }
        }
        let mut ids = BTreeSet::new();
        for v in array(object.get("tracks"), &mut t.left_out) {
            let playback = (v.get("playback").and_then(Value::as_u64))
                .and_then(|p| PlaybackId::try_from(p).ok());
            let Some(playback) = playback.filter(|p| t.tracks.iter().all(|x| x.playback != *p))
            else {
                t.left_out = true;
                continue;
            };
            if t.tracks.len() >= MAX_TRACKS {
                t.left_out = true;
                continue;
            }
            let mut track = Track::new(playback);
            // An item stays when it is valid, has an id of its own and the limit allows it.
            let mut items = t
                .tracks
                .iter()
                .map(|x| x.clips.len() + x.cues.len())
                .sum::<usize>();
            let mut keep = |id: u32, valid: bool| {
                let keep = valid && items < MAX_ITEMS && id < u32::MAX && ids.insert(id);
                items += usize::from(keep);
                keep
            };
            for c in array(v.get("clips"), &mut t.left_out) {
                match Clip::deserialize(c) {
                    Ok(c) if keep(c.id, c.valid()) => track.clips.push(c),
                    _ => t.left_out = true,
                }
            }
            for c in array(v.get("cues"), &mut t.left_out) {
                match CueEvent::deserialize(c) {
                    Ok(c) if keep(c.id, c.time <= MAX_LENGTH) => track.cues.push(c),
                    _ => t.left_out = true,
                }
            }
            t.tracks.push(track);
        }
        let above = (ids.last().copied()).map_or(1, |id| id.saturating_add(1));
        let next = object.get("next_id").and_then(Value::as_u64);
        t.next_id = next
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n < u32::MAX)
            .unwrap_or(1)
            .max(above);
        t.sort();
        t
    }
}

/// The elements of an array that is there; anything else counts as left out.
fn array<'a>(v: Option<&'a Value>, left_out: &mut bool) -> &'a [Value] {
    match v {
        None | Some(Value::Null) => &[],
        Some(Value::Array(a)) => a,
        Some(_) => {
            *left_out = true;
            &[]
        }
    }
}

impl<'de> Deserialize<'de> for Timeline {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Timeline::read(&Value::deserialize(deserializer)?))
    }
}

/// TML-05: what the clock says for the next tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Seconds from the start of the timeline.
    pub position: f64,
    pub running: bool,
    /// TML-12, TML-15: the clock is the song's own, so *Loop* goes round at the end.
    pub song: bool,
}

/// TML-06: the live state of a timeline, on or off.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineLive {
    /// Seconds; where Play starts when it is off.
    pub position: f64,
    /// Playing (on and not paused, not at the end).
    pub running: bool,
    /// TML-10: the playbacks of the muted tracks, in id order.
    pub muted: Vec<PlaybackId>,
}
