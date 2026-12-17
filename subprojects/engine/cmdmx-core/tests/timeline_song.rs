//! The song of a timeline, core side (TLB-02): `specs/modules/timeline.md` TML-02, 12, 15 and
//! `media.md` MED-01, 04, 05. Playing it is the daemon's (`cmdmx-daemon/src/sound.rs`).
//!
//! API these tests fix:
//! - `MediaKind::Audio` (serde `"Audio"`): an entry with a file, a hash and a duration over 0; it
//!   has no size in pixels and no fps, and these are not saved.
//! - `Timeline::song: Option<MediaId>` (left out of the file while `None`) and
//!   `Timeline::length_typed: bool` (left out while false): true once `TimelineChange::length` was
//!   given. While it is false a song sets the length to its own, held to 1 s .. 6 h.
//! - `TimelineChange::song: Option<Option<MediaId>>`; only an `Audio` entry of the library. A length
//!   in the same change wins and counts as typed. Taking the song away leaves the length.
//! - `media_replace` of a song sets the length of the timelines it is on, when not typed.
//! - `UserKind::Timeline` (serde `"Timeline"`): `media_users` names each timeline with the song,
//!   `playback` its id, `label` `timeline "Opening"` (the legend) or `timeline 9.1` without one.
//! - Loading: a `song` that is no `Audio` entry of the show is left out, with TML-04's warning.
//! - `Reading::song: bool`: the clock is the song's own, so at the end *Loop* goes round as on the
//!   internal clock; with any other reading it holds (TML-12).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::engine::Engine;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::timeline::{AtEnd, Reading, Timeline, TimelineChange};
use cmdmx_core::undo::History;
use cmdmx_core::zone::{Media, MediaKind, UserKind};

fn meta() -> Meta {
    Meta {
        name: "Lied".into(),
        created: "2026-12-17T09:00:00Z".into(),
        modified: "2026-12-17T09:00:00Z".into(),
        app_version: "test".into(),
    }
}

fn audio(name: &str, seconds: f64) -> Media {
    Media {
        kind: MediaKind::Audio,
        name: name.into(),
        file: format!("{name}.wav"),
        sha256: format!("{name:0>64}"),
        bytes: 1_000,
        duration: seconds,
        codec: "lpcm".into(),
        ..Media::default()
    }
}

fn timeline(e: &Engine, id: u32) -> &Timeline {
    e.playback(id).unwrap().timeline.as_ref().unwrap()
}

fn song(media: Option<u32>) -> TimelineChange {
    TimelineChange {
        song: Some(media),
        ..TimelineChange::default()
    }
}

fn with_song(seconds: f64) -> (Engine, u32, u32) {
    let mut e = common::church();
    let m = e.media_add(audio("opening", seconds)).unwrap();
    let id = e.timeline_create(Some((9, 1)), Some("Opening")).unwrap();
    e.timeline_set(id, &song(Some(m))).unwrap();
    (e, id, m)
}

#[test]
fn med_01_an_audio_entry_has_a_file_a_hash_and_a_length() {
    let mut e = common::church();
    for bad in [
        Media {
            file: " ".into(),
            ..audio("a", 10.0)
        },
        Media {
            sha256: String::new(),
            ..audio("a", 10.0)
        },
        audio("a", 0.0),
        audio("a", f64::NAN),
        audio("a", f64::INFINITY),
        audio("a", -1.0),
    ] {
        assert!(e.media_add(bad).is_err());
    }
    let id = e.media_add(audio("a", 10.0)).unwrap();
    assert_eq!(e.media_add(audio("a", 10.0)).unwrap(), id, "the same file");
    let json = e.to_show(meta()).to_json();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let entry = &v["media"][0];
    assert_eq!(entry["kind"], "Audio");
    assert_eq!(entry["duration"], 10.0);
    for key in ["width", "height", "fps", "thumbnail"] {
        assert!(entry.get(key).is_none(), "{key}");
    }
    let (again, warnings) = Engine::from_show(&Show::from_json(&json).unwrap().0);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(again.media(), e.media());
}

#[test]
fn tml_15_a_song_gives_the_timeline_its_length_when_none_was_typed() {
    let (mut e, id, m) = with_song(225.25);
    assert_eq!(timeline(&e, id).song, Some(m));
    assert_eq!(timeline(&e, id).length, 225_250);
    let long = e.media_add(audio("long", 30_000.0)).unwrap();
    e.timeline_set(id, &song(Some(long))).unwrap();
    assert_eq!(timeline(&e, id).length, 21_600_000, "at most 6 hours");
    let short = e.media_add(audio("short", 0.2)).unwrap();
    e.timeline_set(id, &song(Some(short))).unwrap();
    assert_eq!(timeline(&e, id).length, 1_000, "at least a second");
    e.timeline_set(id, &song(None)).unwrap();
    assert_eq!(
        (timeline(&e, id).song, timeline(&e, id).length),
        (None, 1_000)
    );

    // Typed, also when it is the length it had: it stays.
    e.timeline_set(
        id,
        &TimelineChange {
            length: Some(1.0),
            ..TimelineChange::default()
        },
    )
    .unwrap();
    e.timeline_set(id, &song(Some(m))).unwrap();
    assert_eq!(timeline(&e, id).length, 1_000);

    let other = e.timeline_create(None, None).unwrap();
    e.timeline_set(
        other,
        &TimelineChange {
            length: Some(60.0),
            ..song(Some(m))
        },
    )
    .unwrap();
    assert_eq!(timeline(&e, other).length, 60_000, "typed with the song");
}

#[test]
fn tml_15_only_a_sound_of_the_library_is_a_song() {
    let (mut e, id, m) = with_song(20.0);
    let source = e.media_source_add("STUDIO (Cam)", None).unwrap();
    for wrong in [source, 99] {
        assert!(e.timeline_set(id, &song(Some(wrong))).is_err());
        assert_eq!(timeline(&e, id).song, Some(m), "nothing changed");
    }
}

#[test]
fn tml_15_the_song_is_used_by_its_timeline() {
    let (mut e, id, m) = with_song(20.0);
    let bare = e.timeline_create(Some((9, 2)), None).unwrap();
    e.timeline_set(bare, &song(Some(m))).unwrap();
    let users = e.media_users(m);
    let seen: Vec<_> = (users.iter())
        .map(|u| (u.kind, u.playback, u.label.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (UserKind::Timeline, Some(id), "timeline \"Opening\""),
            (UserKind::Timeline, Some(bare), "timeline 9.2"),
        ]
    );
    let why = e.media_remove(m).unwrap_err().to_string();
    assert!(why.contains("timeline \"Opening\""), "{why}");
    assert!(e.media_remove_unused().is_empty());
    e.delete_playback(id).unwrap();
    e.timeline_set(bare, &song(None)).unwrap();
    e.media_remove(m).unwrap();
}

#[test]
fn med_05_a_replaced_song_gives_its_length_again() {
    let (mut e, id, m) = with_song(20.0);
    let typed = e.timeline_create(None, None).unwrap();
    e.timeline_set(
        typed,
        &TimelineChange {
            length: Some(60.0),
            ..song(Some(m))
        },
    )
    .unwrap();
    let mut h = History::default();
    h.edit(&mut e, "Replace media", None, |e| {
        e.media_replace(m, audio("take2", 31.5))
    })
    .unwrap();
    assert_eq!(
        (timeline(&e, id).length, timeline(&e, typed).length),
        (31_500, 60_000)
    );
    assert_eq!(timeline(&e, id).song, Some(m));
    h.undo(&mut e).unwrap();
    assert_eq!(timeline(&e, id).length, 20_000);
    assert_eq!(e.media()[0].file, "opening.wav");
}

#[test]
fn shw_52_a_song_round_trips_and_a_broken_one_is_left_out() {
    let (e, id, _) = with_song(20.0);
    let json = e.to_show(meta()).to_json();
    let (again, warnings) = Engine::from_show(&Show::from_json(&json).unwrap().0);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(again.playback(id), e.playback(id));
    assert_eq!(again.to_show(meta()).to_json(), json);

    for bad in [
        serde_json::json!(99),
        serde_json::json!("x"),
        serde_json::json!(-1),
    ] {
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let all = v["playbacks"]["playbacks"].as_array_mut().unwrap();
        let p = all.iter_mut().find(|p| p["id"] == id).unwrap();
        p["timeline"]["song"] = bad;
        let (e, warnings) = Engine::from_show(&Show::from_json(&v.to_string()).unwrap().0);
        assert_eq!(timeline(&e, id).song, None);
        assert_eq!(timeline(&e, id).length, 20_000);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("Opening"), "{warnings:?}");
    }
}

#[test]
fn tml_12_loop_goes_round_on_the_songs_clock_and_holds_on_another() {
    for (own, after) in [(true, (0.01, true)), (false, (20.0, false))] {
        let (mut e, id, _) = with_song(20.0);
        e.timeline_set(
            id,
            &TimelineChange {
                at_end: Some(AtEnd::Loop),
                ..TimelineChange::default()
            },
        )
        .unwrap();
        e.timeline_seek(id, 19.9, 1.0).unwrap();
        e.timeline_play(id, 1.0).unwrap();
        for (i, position) in [19.9, 19.95, 20.01].into_iter().enumerate() {
            e.timeline_reading(Some(Reading {
                position,
                running: true,
                song: own,
            }));
            e.tick(1.0 + i as f64 * 0.05);
        }
        let live = e.timeline_live(id).unwrap();
        assert!((live.position - after.0).abs() < 1e-6, "{own}: {live:?}");
        assert_eq!(live.running, after.1);
    }
}

#[test]
fn tml_15_a_missing_song_dropped_in_again_is_there_again() {
    let (mut e, id, m) = with_song(20.0);
    e.media_mark_missing(&[m]);
    let mut again = audio("opening", 20.0);
    again.file = "opening-2.wav".into();
    again.sha256 = e.media()[0].sha256.clone();
    assert_eq!(e.media_add(again).unwrap(), m);
    assert!(!e.media_missing(m));
    assert_eq!(e.media()[0].file, "opening-2.wav");
    assert_eq!(timeline(&e, id).song, Some(m));
}
