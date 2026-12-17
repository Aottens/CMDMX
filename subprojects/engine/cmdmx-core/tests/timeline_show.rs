//! The timeline in the show: `specs/modules/timeline.md` TML-01..04 (the kind, what it holds and
//! its limits, the references that follow) and `showfile.md` SHW-52. Playing it is in
//! `tests/timeline_run.rs`, jumps in `tests/timeline_jump.rs`, the wire in the daemon.
//!
//! API these tests fix (`cmdmx_core::timeline`, `Engine`):
//! - `playback::Kind::Timeline` and `Playback::timeline: Option<Timeline>` (left out of the file
//!   while `None`); a timeline has no cues. Times are whole milliseconds (`Ms = u32`).
//! - `Timeline { length, tracks: Vec<Track>, markers: Vec<Marker { time, name }>, grid:
//!   Option<Grid { bpm: f32, first_beat: Ms }>, at_end: AtEnd::{Hold (default), Release, Loop},
//!   next_id: u32 }`, `Track { playback, clips: Vec<Clip>, cues: Vec<CueEvent> }`,
//!   `Clip { id, start: Ms, points: Vec<(Ms, f32)> }` (times from the clip's start, the first 0,
//!   rising; the last is its end), `CueEvent { id, time: Ms, cue: Option<CueNumber> }` (`None` is
//!   *off*). Clips and events are kept in time order, their ids count per timeline.
//! - Serde: `grid` left out while `None`, `at_end` always written, empty `clips`, `cues` and
//!   `markers` left out. What cannot be read (a track, clip, event, marker, grid) is dropped and
//!   counted, never an error (TML-04).
//! - `Engine::timeline_create(handle: Option<(u16, u16)>, name: Option<&str>) ->
//!   Result<PlaybackId, CoreError>`: an empty timeline of 3 minutes on that handle, or on the
//!   first free one.
//! - `Engine::timeline_set(id, &TimelineChange { length: Option<f64>, grid: Option<Option<Grid>>,
//!   at_end: Option<AtEnd> })`; the length in seconds.
//! - `Engine::timeline_track(id, playback, on: bool)` adds or removes a track.
//! - `Engine::timeline_put(id, &[Put])`: `Put { playback, id: Option<u32>, start: f64, points:
//!   Option<Vec<(f64, f32)>>, cue: Option<Option<CueNumber>> }`, seconds; `points` for a clip
//!   (memory, chase), `cue` for an event (cue list); it makes the track when needed, an `id`
//!   replaces that item (also from another track). All or nothing.
//! - `Engine::timeline_remove(id, &[u32])`, `timeline_move(id, &[u32], by: f64)` (seconds; none
//!   may land before 0 or after the end), `timeline_markers(id, Vec<Marker>)`.
//! - `Engine::timeline_places(&[PlaybackId]) -> (usize, usize)`: the clips and events on tracks of
//!   these playbacks (a track without any counts 1) and the number of timelines they are on;
//!   `Engine::timeline_cue_places(id, &[CueNumber]) -> (usize, usize)` the events on these cues.
//! - Refusals are `CoreError::TimelineRefused(String)` with the sentence the operator reads.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::type_complexity
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::merge::{contents, Request, Slot};
use cmdmx_core::playback::{
    AddCue, BlockTo, Cue, CueNumber, GroupMaster, Kind, Layout, Master, Playback, PlaybackChange,
    PlaybackRecord, Values,
};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::timeline::{AtEnd, Grid, Marker, Put, Timeline, TimelineChange};
use cmdmx_core::undo::History;

// ---- helpers -------------------------------------------------------------------------------

fn meta() -> Meta {
    Meta {
        name: "Kerk".into(),
        created: "2026-12-16T09:00:00Z".into(),
        modified: "2026-12-16T09:00:00Z".into(),
        app_version: "test".into(),
    }
}

fn full(fixture: u32) -> Values {
    let mut v = Values::new();
    v.entry(Item::fixture(fixture))
        .or_default()
        .insert("Dimmer".to_string(), 1.0.into());
    v
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// The church rig with memory 1 (1.1), list 2 of four cues (1.2) and chase 3 (1.3).
fn rig() -> Engine {
    let mut e = common::church();
    e.add_playback(Playback::new(1, 1, 1, full(201)));
    let cues = |n: u32| -> Vec<Cue> {
        (1..=n)
            .map(|i| Cue {
                number: q(f64::from(i)),
                ..Cue::new(full(200 + i))
            })
            .collect()
    };
    e.add_playback(Playback {
        cues: cues(4),
        ..Playback::new(2, 1, 2, Values::new())
    });
    e.add_playback(Playback {
        cues: cues(3),
        kind: Kind::Chase,
        ..Playback::new(3, 1, 3, Values::new())
    });
    e
}

fn clip(playback: u32, start: f64, length: f64) -> Put {
    Put {
        playback,
        id: None,
        start,
        points: Some(vec![(0.0, 1.0), (length, 1.0)]),
        cue: None,
    }
}

fn event(playback: u32, start: f64, cue: f64) -> Put {
    Put {
        playback,
        id: None,
        start,
        points: None,
        cue: Some(Some(q(cue))),
    }
}

fn off(playback: u32, start: f64) -> Put {
    Put {
        cue: Some(None),
        ..event(playback, start, 1.0)
    }
}

/// `rig` and an empty timeline on 1.4.
fn with_timeline() -> (Engine, u32) {
    let mut e = rig();
    let id = e.timeline_create(Some((1, 4)), Some("Opening")).unwrap();
    (e, id)
}

fn timeline(e: &Engine, id: u32) -> Timeline {
    e.playback(id).unwrap().timeline.clone().unwrap()
}

/// The refusal's sentence; nothing has changed.
fn refused<T: std::fmt::Debug>(
    e: &mut Engine,
    f: impl FnOnce(&mut Engine) -> Result<T, cmdmx_core::CoreError>,
) -> String {
    let before = e.to_show(meta()).to_json();
    let text = f(e).unwrap_err().to_string();
    assert_eq!(
        e.to_show(meta()).to_json(),
        before,
        "a refusal changes nothing"
    );
    text
}

// ---- TML-01: a playback like any other -------------------------------------------------------

#[test]
fn tml_01_a_new_timeline_is_a_playback_on_a_handle() {
    let (e, id) = with_timeline();
    let p = e.playback(id).unwrap();
    assert_eq!((p.kind, p.page, p.slot), (Kind::Timeline, 1, 4));
    assert_eq!(p.legend, "Opening");
    assert!(p.cues.is_empty());
    let t = timeline(&e, id);
    assert_eq!((t.length, t.at_end), (180_000, AtEnd::Hold));
    assert!(t.tracks.is_empty() && t.markers.is_empty() && t.grid.is_none());
}

#[test]
fn tml_01_without_a_handle_it_takes_the_first_free_one() {
    let mut e = rig();
    let id = e.timeline_create(None, None).unwrap();
    let p = e.playback(id).unwrap();
    assert_eq!((p.page, p.slot, p.legend.as_str()), (1, 4, ""));
    assert!(refused(&mut e, |e| e.timeline_create(Some((1, 1)), None)).contains("1.1"));
    refused(&mut e, |e| {
        e.timeline_create(Some((1, 5)), Some(&"x".repeat(33)))
    });
}

#[test]
fn tml_01_options_pages_moves_and_deletes_work_as_on_any_playback() {
    let (mut e, id) = with_timeline();
    e.change_playback(
        id,
        &PlaybackChange {
            release_time: Some(Some(4.0)),
            group: Some(Some(7)),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    e.move_playback(id, 2, 5).unwrap();
    let p = e.playback(id).unwrap();
    assert_eq!(
        (p.page, p.slot, p.release_time, p.group),
        (2, 5, Some(4.0), Some(7))
    );
    e.delete_playback(id).unwrap();
    assert!(e.playback(id).is_none());
}

#[test]
fn tml_01_its_kind_cannot_change() {
    let (mut e, id) = with_timeline();
    let to = |kind| PlaybackChange {
        kind: Some(kind),
        ..PlaybackChange::default()
    };
    refused(&mut e, |e| e.change_playback(id, &to(Kind::Cues)));
    refused(&mut e, |e| e.change_playback(id, &to(Kind::Chase)));
    refused(&mut e, |e| e.change_playback(1, &to(Kind::Timeline)));
    e.change_playback(id, &to(Kind::Timeline)).unwrap();
}

#[test]
fn tml_01_copy_copies_the_tracks_with_the_same_references() {
    let (mut e, id) = with_timeline();
    e.timeline_put(id, &[clip(1, 2.0, 4.0), event(2, 1.0, 3.0)])
        .unwrap();
    let copy = e.copy_playback(id, 1, 6).unwrap();
    assert_eq!(timeline(&e, copy), timeline(&e, id));
    e.copy_playbacks(&[id], 3, 1, Layout::Bunch).unwrap();
}

#[test]
fn tml_01_record_append_and_unfold_on_it_are_refused() {
    let (mut e, id) = with_timeline();
    e.execute_command(&["201", "@", "100", "Enter"]).unwrap();
    let before = timeline(&e, id);
    for add in [None, Some(AddCue::Append), Some(AddCue::Insert)] {
        let error = e
            .record_playback(&PlaybackRecord {
                add,
                ..PlaybackRecord::at(1, 4)
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "1.4 holds a timeline");
    }
    let new = PlaybackRecord {
        kind: Some(Kind::Timeline),
        ..PlaybackRecord::at(1, 5)
    };
    assert!(
        e.record_playback(&new).is_err(),
        "recording never makes one"
    );
    assert_eq!(
        e.set_unfold(Some(id), 0.0).unwrap_err().to_string(),
        "1.4 holds a timeline"
    );
    assert_eq!(timeline(&e, id), before);
    assert!(e.playback(id).unwrap().cues.is_empty());
}

#[test]
fn tml_01_cues_cannot_move_onto_a_timeline() {
    let (mut e, id) = with_timeline();
    refused(&mut e, |e| {
        e.move_cues(2, &[q(1.0)], BlockTo::End, Some(id))
    });
    refused(&mut e, |e| {
        e.copy_cues(2, &[q(1.0)], BlockTo::End, Some(id))
    });
}

// ---- TML-02: what it holds -------------------------------------------------------------------

#[test]
fn tml_02_a_look_gets_clips_and_a_list_gets_events_in_time_order() {
    let (mut e, id) = with_timeline();
    e.timeline_put(
        id,
        &[
            clip(1, 12.5, 4.0),
            event(2, 8.0, 2.0),
            clip(1, 2.0, 4.0),
            event(2, 1.0, 1.0),
            off(2, 20.0),
        ],
    )
    .unwrap();
    let t = timeline(&e, id);
    assert_eq!(
        t.tracks.iter().map(|t| t.playback).collect::<Vec<_>>(),
        [1, 2]
    );
    let starts: Vec<u32> = t.tracks[0].clips.iter().map(|c| c.start).collect();
    assert_eq!(starts, [2_000, 12_500]);
    assert_eq!(t.tracks[0].clips[0].points, [(0, 1.0), (4_000, 1.0)]);
    let events: Vec<_> = t.tracks[1].cues.iter().map(|c| (c.time, c.cue)).collect();
    assert_eq!(
        events,
        [(1_000, Some(q(1.0))), (8_000, Some(q(2.0))), (20_000, None)]
    );
    let mut ids: Vec<u32> = (t.tracks[0].clips.iter().map(|c| c.id))
        .chain(t.tracks[1].cues.iter().map(|c| c.id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 5, "every item has its own id");
}

#[test]
fn tml_02_put_with_an_id_replaces_that_item_and_move_and_remove_take_ids() {
    let (mut e, id) = with_timeline();
    e.timeline_put(id, &[clip(1, 2.0, 4.0), event(2, 1.0, 1.0)])
        .unwrap();
    let t = timeline(&e, id);
    let (a, b) = (t.tracks[0].clips[0].id, t.tracks[1].cues[0].id);

    let louder = Put {
        id: Some(a),
        points: Some(vec![(0.0, 0.0), (1.0, 0.8), (6.0, 0.8)]),
        ..clip(1, 3.0, 0.0)
    };
    e.timeline_put(id, &[louder]).unwrap();
    let t = timeline(&e, id);
    assert_eq!(t.tracks[0].clips.len(), 1);
    assert_eq!(
        (t.tracks[0].clips[0].id, t.tracks[0].clips[0].start),
        (a, 3_000)
    );
    assert_eq!(
        t.tracks[0].clips[0].points,
        [(0, 0.0), (1_000, 0.8), (6_000, 0.8)]
    );

    // A clip dragged to the track of another look.
    e.timeline_put(
        id,
        &[Put {
            id: Some(a),
            ..clip(3, 3.0, 2.0)
        }],
    )
    .unwrap();
    let t = timeline(&e, id);
    assert!(t.tracks[0].clips.is_empty(), "it left the track of look 1");
    assert_eq!(t.tracks[2].clips[0].id, a);

    e.timeline_move(id, &[a, b], 0.5).unwrap();
    let t = timeline(&e, id);
    assert_eq!(
        (t.tracks[2].clips[0].start, t.tracks[1].cues[0].time),
        (3_500, 1_500)
    );
    refused(&mut e, |e| e.timeline_move(id, &[a, b], -2.0));
    refused(&mut e, |e| e.timeline_move(id, &[a, b], 178.0));
    refused(&mut e, |e| e.timeline_move(id, &[a, 999], 0.1));

    e.timeline_remove(id, &[a]).unwrap();
    assert!(timeline(&e, id).tracks[2].clips.is_empty());
    refused(&mut e, |e| e.timeline_remove(id, &[a]));
    refused(&mut e, |e| {
        e.timeline_put(
            id,
            &[Put {
                id: Some(999),
                ..clip(1, 0.0, 1.0)
            }],
        )
    });
}

#[test]
fn tml_02_an_item_of_the_wrong_kind_or_shape_is_refused() {
    let (mut e, id) = with_timeline();
    let bad = |points: Vec<(f64, f32)>| Put {
        points: Some(points),
        ..clip(1, 1.0, 0.0)
    };
    for put in [
        clip(2, 1.0, 1.0),                             // a clip of a cue list
        event(1, 1.0, 1.0),                            // an event of a memory
        event(3, 1.0, 1.0),                            // an event of a chase
        event(2, 1.0, 9.0),                            // a cue that is not there
        clip(99, 1.0, 1.0),                            // a playback that is not there
        clip(1, -0.5, 1.0),                            // before the start
        clip(1, 180.0, 1.0),                           // a clip starts before the end
        event(2, 180.5, 1.0),                          // past the end
        clip(1, f64::NAN, 1.0),                        //
        clip(1, 1.0, f64::INFINITY),                   //
        bad(vec![(0.0, 1.0)]),                         // no length
        bad(vec![(0.5, 1.0), (1.0, 1.0)]),             // the first point is the start
        bad(vec![(0.0, 1.0), (2.0, 1.0), (1.0, 1.0)]), // back in time
        bad(vec![(0.0, 1.0), (1.0, 1.2)]),             // above full
        bad(vec![(0.0, f32::NAN), (1.0, 1.0)]),        //
        Put {
            cue: Some(None),
            ..clip(1, 1.0, 1.0)
        }, // both at once
        Put {
            points: None,
            ..clip(1, 1.0, 1.0)
        }, // neither
    ] {
        let good = clip(1, 5.0, 1.0);
        refused(&mut e, |e| e.timeline_put(id, &[good.clone(), put.clone()]));
    }
    refused(&mut e, |e| e.timeline_put(1, &[clip(1, 1.0, 1.0)]));
    refused(&mut e, |e| e.timeline_put(77, &[clip(1, 1.0, 1.0)]));
}

#[test]
fn tml_02_masters_and_timelines_cannot_be_on_a_track() {
    let (mut e, id) = with_timeline();
    let other = e.timeline_create(Some((1, 6)), None).unwrap();
    e.add_playback(Playback {
        kind: Kind::GroupMaster,
        master: Some(Master::Group(GroupMaster::new(1))),
        cues: Vec::new(),
        ..Playback::new(50, 1, 8, Values::new())
    });
    for p in [other, id, 50] {
        refused(&mut e, |e| e.timeline_track(id, p, true));
        refused(&mut e, |e| e.timeline_put(id, &[clip(p, 1.0, 1.0)]));
    }
    refused(&mut e, |e| e.timeline_track(id, 99, true));
}

#[test]
fn tml_02_a_playback_has_one_track_and_it_can_be_empty() {
    let (mut e, id) = with_timeline();
    e.timeline_track(id, 2, true).unwrap();
    refused(&mut e, |e| e.timeline_track(id, 2, true));
    e.timeline_put(id, &[event(2, 1.0, 1.0)]).unwrap();
    assert_eq!(timeline(&e, id).tracks.len(), 1);
    e.timeline_track(id, 2, false).unwrap();
    assert!(timeline(&e, id).tracks.is_empty(), "with its events");
    refused(&mut e, |e| e.timeline_track(id, 2, false));
}

#[test]
fn tml_02_length_grid_end_and_markers() {
    let (mut e, id) = with_timeline();
    let set = |length: f64| TimelineChange {
        length: Some(length),
        ..TimelineChange::default()
    };
    e.timeline_set(id, &set(1.0)).unwrap();
    e.timeline_set(id, &set(21_600.0)).unwrap();
    for length in [0.999, 21_600.001, -1.0, f64::NAN, f64::INFINITY] {
        refused(&mut e, |e| e.timeline_set(id, &set(length)));
    }
    let grid = Grid {
        bpm: 128.5,
        first_beat: 350,
    };
    e.timeline_set(
        id,
        &TimelineChange {
            grid: Some(Some(grid)),
            at_end: Some(AtEnd::Loop),
            ..set(225.25)
        },
    )
    .unwrap();
    let t = timeline(&e, id);
    assert_eq!(
        (t.length, t.grid, t.at_end),
        (225_250, Some(grid), AtEnd::Loop)
    );
    for bpm in [0.0, -1.0, 1000.0, f32::NAN] {
        let change = TimelineChange {
            grid: Some(Some(Grid { bpm, first_beat: 0 })),
            ..TimelineChange::default()
        };
        refused(&mut e, |e| e.timeline_set(id, &change));
    }
    e.timeline_set(
        id,
        &TimelineChange {
            grid: Some(None),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    assert!(timeline(&e, id).grid.is_none());

    let marker = |time, name: &str| Marker {
        time,
        name: name.into(),
    };
    e.timeline_markers(id, vec![marker(60_000, "Refrein"), marker(0, "Intro")])
        .unwrap();
    assert_eq!(
        timeline(&e, id).markers,
        [marker(0, "Intro"), marker(60_000, "Refrein")]
    );
    refused(&mut e, |e| {
        e.timeline_markers(id, vec![marker(225_251, "te laat")])
    });
    refused(&mut e, |e| {
        e.timeline_markers(id, vec![marker(0, &"x".repeat(33))])
    });
}

#[test]
fn tml_02_shortening_keeps_what_lies_past_the_end() {
    let (mut e, id) = with_timeline();
    e.timeline_put(id, &[clip(1, 100.0, 4.0)]).unwrap();
    e.timeline_set(
        id,
        &TimelineChange {
            length: Some(60.0),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    assert_eq!(timeline(&e, id).tracks[0].clips.len(), 1);
}

#[test]
fn tml_02_the_limits() {
    let (mut e, id) = with_timeline();
    e.timeline_set(
        id,
        &TimelineChange {
            length: Some(6000.0),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    for i in 0..64 {
        e.add_playback(Playback::new(100 + i, 10, 1 + i as u16, full(201)));
        e.timeline_track(id, 100 + i, true).unwrap();
    }
    assert!(refused(&mut e, |e| e.timeline_track(id, 1, true)).contains("64"));
    assert!(refused(&mut e, |e| e.timeline_put(id, &[clip(1, 0.0, 1.0)])).contains("64"));

    let many: Vec<Put> = (0..5000)
        .map(|i| clip(100 + i % 64, f64::from(i), 0.5))
        .collect();
    e.timeline_put(id, &many).unwrap();
    assert!(refused(&mut e, |e| e.timeline_put(id, &[clip(100, 5500.0, 1.0)])).contains("5000"));
    // Replacing one is no new item.
    let one = timeline(&e, id).tracks[0].clips[0].id;
    e.timeline_put(
        id,
        &[Put {
            id: Some(one),
            ..clip(100, 5500.0, 1.0)
        }],
    )
    .unwrap();

    let marker = |i: u32| Marker {
        time: i,
        name: String::new(),
    };
    e.timeline_markers(id, (0..500).map(marker).collect())
        .unwrap();
    assert!(refused(&mut e, |e| e
        .timeline_markers(id, (0..501).map(marker).collect()))
    .contains("500"));
}

// ---- TML-03: references that follow ----------------------------------------------------------

#[test]
fn tml_03_deleting_a_playback_takes_its_track_in_the_same_undo_step() {
    let (mut e, id) = with_timeline();
    let other = e.timeline_create(None, None).unwrap();
    e.timeline_put(
        id,
        &[clip(1, 2.0, 4.0), clip(1, 9.0, 4.0), event(2, 1.0, 1.0)],
    )
    .unwrap();
    e.timeline_put(other, &[clip(1, 2.0, 4.0)]).unwrap();
    assert_eq!(e.timeline_places(&[1]), (3, 2));
    assert_eq!(e.timeline_places(&[1, 2]), (4, 2));
    assert_eq!(e.timeline_places(&[3]), (0, 0));
    let before = (timeline(&e, id), timeline(&e, other));

    let mut h = History::default();
    h.edit(&mut e, "Delete", None, |e| e.delete_playback(1))
        .unwrap();
    assert_eq!(
        timeline(&e, id)
            .tracks
            .iter()
            .map(|t| t.playback)
            .collect::<Vec<_>>(),
        [2]
    );
    assert!(timeline(&e, other).tracks.is_empty());
    h.undo(&mut e).unwrap();
    assert_eq!((timeline(&e, id), timeline(&e, other)), before);
}

#[test]
fn tml_03_deleting_cues_takes_their_events() {
    let (mut e, id) = with_timeline();
    e.timeline_put(
        id,
        &[
            event(2, 1.0, 1.0),
            event(2, 2.0, 2.0),
            event(2, 3.0, 2.0),
            event(2, 4.0, 3.0),
            off(2, 5.0),
        ],
    )
    .unwrap();
    assert_eq!(e.timeline_cue_places(2, &[q(2.0)]), (2, 1));
    assert_eq!(e.timeline_cue_places(2, &[q(4.0)]), (0, 0));
    let times = |e: &Engine| -> Vec<u32> {
        timeline(e, id).tracks[0]
            .cues
            .iter()
            .map(|c| c.time)
            .collect()
    };
    e.delete_cue(2, q(2.0)).unwrap();
    assert_eq!(times(&e), [1_000, 4_000, 5_000]);
    e.delete_cues(2, &[q(1.0), q(3.0)]).unwrap();
    assert_eq!(times(&e), [5_000], "off names no cue");
}

#[test]
fn tml_03_a_renumbered_cue_keeps_its_events() {
    let (mut e, id) = with_timeline();
    e.timeline_put(
        id,
        &[event(2, 1.0, 1.0), event(2, 2.0, 2.0), event(2, 3.0, 4.0)],
    )
    .unwrap();
    let cues = |e: &Engine| -> Vec<f64> {
        (timeline(e, id).tracks[0].cues.iter())
            .map(|c| c.cue.unwrap().as_f64())
            .collect()
    };
    e.renumber_cue(2, q(2.0), q(2.5)).unwrap();
    assert_eq!(cues(&e), [1.0, 2.5, 4.0]);
    e.move_cues(2, &[q(1.0)], BlockTo::Number(q(8.0)), None)
        .unwrap();
    assert_eq!(cues(&e), [8.0, 2.5, 4.0]);
    e.renumber_cues(2).unwrap();
    assert_eq!(cues(&e), [4.0, 1.0, 3.0]);
    // Moved to another list, the cue is gone from this one.
    e.move_cues(2, &[q(1.0)], BlockTo::End, Some(3)).unwrap();
    assert_eq!(cues(&e), [4.0, 3.0]);
}

// ---- TML-04, SHW-52: the file ----------------------------------------------------------------

#[test]
fn shw_52_the_schema_is_33_or_later_and_an_older_show_names_the_step() {
    assert_eq!(SCHEMA_VERSION, 34);
    let json = rig()
        .to_show(meta())
        .to_json()
        .replace("\"schema_version\": 34", "\"schema_version\": 32");
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(show
        .playbacks
        .playbacks
        .iter()
        .all(|p| p.timeline.is_none()));
    assert!(
        migrations.iter().any(|m| m.starts_with("32 -> 33")),
        "{migrations:?}"
    );
    let newer = json.replace("\"schema_version\": 32", "\"schema_version\": 35");
    assert!(Show::from_json(&newer).is_err());
}

#[test]
fn shw_52_a_show_without_timelines_says_nothing_of_them() {
    assert!(!rig().to_show(meta()).to_json().contains("imeline"));
}

#[test]
fn tml_04_a_timeline_round_trips() {
    let (mut e, id) = with_timeline();
    e.timeline_put(id, &[clip(1, 2.0, 4.0), event(2, 1.0, 1.0), off(2, 9.0)])
        .unwrap();
    e.timeline_track(id, 3, true).unwrap();
    e.timeline_markers(
        id,
        vec![Marker {
            time: 60_000,
            name: "Refrein".into(),
        }],
    )
    .unwrap();
    e.timeline_set(
        id,
        &TimelineChange {
            grid: Some(Some(Grid {
                bpm: 120.0,
                first_beat: 250,
            })),
            at_end: Some(AtEnd::Release),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    let json = e.to_show(meta()).to_json();
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(migrations.is_empty());
    let (again, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(again.playback(id), e.playback(id));
    assert_eq!(again.to_show(meta()).to_json(), json);
}

/// `with_timeline` with two clips, two events and a marker, as JSON, changed by `f`.
fn broken(f: impl FnOnce(&mut serde_json::Value)) -> (Engine, u32, Vec<String>) {
    let (mut e, id) = with_timeline();
    e.timeline_put(
        id,
        &[
            clip(1, 2.0, 4.0),
            clip(1, 9.0, 4.0),
            event(2, 1.0, 1.0),
            event(2, 2.0, 2.0),
        ],
    )
    .unwrap();
    e.timeline_markers(
        id,
        vec![Marker {
            time: 1_000,
            name: "Intro".into(),
        }],
    )
    .unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let playbacks = json["playbacks"]["playbacks"].as_array_mut().unwrap();
    f(playbacks.iter_mut().find(|p| p["id"] == id).unwrap());
    let (show, _) =
        Show::from_json(&json.to_string()).expect("a broken timeline is no broken show");
    let (e, warnings) = Engine::from_show(&show);
    (e, id, warnings)
}

#[test]
fn tml_04_what_is_broken_is_left_out_with_one_warning_naming_the_timeline() {
    let cases: Vec<(Box<dyn FnOnce(&mut serde_json::Value)>, usize, usize)> = vec![
        // (what breaks, clips left, events left)
        (
            Box::new(|p| p["timeline"]["tracks"][0]["clips"][0] = "x".into()),
            1,
            2,
        ),
        (
            Box::new(|p| p["timeline"]["tracks"][0]["clips"][0]["points"] = serde_json::json!([])),
            1,
            2,
        ),
        (
            Box::new(|p| p["timeline"]["tracks"][0]["playback"] = 99.into()),
            0,
            2,
        ),
        (
            Box::new(|p| p["timeline"]["tracks"][0]["playback"] = "x".into()),
            0,
            2,
        ),
        (
            Box::new(|p| p["timeline"]["tracks"][1]["cues"][0]["cue"] = 9.into()),
            2,
            1,
        ),
        (
            Box::new(|p| p["timeline"]["tracks"][1]["cues"][0]["cue"] = "x".into()),
            2,
            1,
        ),
        (Box::new(|p| p["timeline"]["markers"][0] = 3.into()), 2, 2),
        (
            Box::new(|p| p["timeline"]["grid"] = serde_json::json!({"bpm": "x"})),
            2,
            2,
        ),
        (
            Box::new(|p| p["timeline"]["at_end"] = "Explode".into()),
            2,
            2,
        ),
        (Box::new(|p| p["timeline"]["length"] = 5.into()), 2, 2),
        // Two at once are still one warning.
        (
            Box::new(|p| {
                p["timeline"]["tracks"][0]["clips"][0] = "x".into();
                p["timeline"]["tracks"][1]["cues"][0]["cue"] = 9.into();
            }),
            1,
            1,
        ),
    ];
    for (i, (f, clips, events)) in cases.into_iter().enumerate() {
        let (e, id, warnings) = broken(f);
        let t = timeline(&e, id);
        let left =
            |f: fn(&cmdmx_core::timeline::Track) -> usize| t.tracks.iter().map(f).sum::<usize>();
        assert_eq!(
            (left(|t| t.clips.len()), left(|t| t.cues.len())),
            (clips, events),
            "case {i}"
        );
        assert_eq!(warnings.len(), 1, "case {i}: {warnings:?}");
        assert!(warnings[0].contains("Opening"), "case {i}: {warnings:?}");
        assert!((1_000..=21_600_000).contains(&t.length), "case {i}");
    }
}

#[test]
fn tml_04_a_second_track_of_a_playback_and_a_repeated_id_are_left_out() {
    let (e, id, warnings) = broken(|p| {
        let track = p["timeline"]["tracks"][0].clone();
        p["timeline"]["tracks"].as_array_mut().unwrap().push(track);
    });
    assert_eq!(timeline(&e, id).tracks.len(), 2);
    assert_eq!(warnings.len(), 1, "{warnings:?}");

    let (mut e, id, warnings) = broken(|p| {
        let first = p["timeline"]["tracks"][0]["clips"][0]["id"].clone();
        p["timeline"]["tracks"][0]["clips"][1]["id"] = first;
        p["timeline"]["next_id"] = 1.into();
    });
    assert_eq!(timeline(&e, id).tracks[0].clips.len(), 1);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    // A new item never takes an id that is in use.
    e.timeline_put(id, &[clip(1, 20.0, 1.0)]).unwrap();
    let t = timeline(&e, id);
    let mut ids: Vec<u32> = (t.tracks.iter())
        .flat_map(|t| {
            t.clips
                .iter()
                .map(|c| c.id)
                .chain(t.cues.iter().map(|c| c.id))
        })
        .collect();
    ids.sort_unstable();
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");
}

#[test]
fn tml_04_a_timeline_without_its_options_is_left_out() {
    let (e, id, warnings) = broken(|p| {
        p.as_object_mut().unwrap().remove("timeline");
    });
    assert!(e.playback(id).is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn tml_04_a_look_that_became_a_list_keeps_its_clips_in_the_file() {
    let (mut e, id) = with_timeline();
    e.timeline_put(id, &[clip(1, 2.0, 4.0)]).unwrap();
    e.execute_command(&["202", "@", "100", "Enter"]).unwrap();
    let append = PlaybackRecord {
        add: Some(AddCue::Append),
        ..PlaybackRecord::at(1, 1)
    };
    e.record_playback(&append).unwrap();
    let (show, _) = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
    let (again, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(timeline(&again, id), timeline(&e, id));
}

#[test]
fn tml_04_merge_from_another_show_does_not_offer_timelines() {
    let (other, _) = with_timeline();
    let other = other.to_show(meta());
    let mut e = common::church();
    let json = serde_json::to_string(&contents(&e, &other)).unwrap();
    assert!(!json.contains("Opening"), "{json}");
    let request = Request {
        playbacks: vec![Slot { page: 1, slot: 4 }],
        ..Request::default()
    };
    assert!(e.merge(&other, &request, false).is_err());
    assert!(e.playbacks().all(|p| p.kind != Kind::Timeline));
}
