//! A timeline playing: `specs/modules/timeline.md` TML-05..08 and TML-10..13. What a track puts
//! in the frame is mostly in the scenarios `tests/scenarios/TML-*.json`; jumps (TML-09) and edits
//! while it runs (TML-14) are in `tests/timeline_jump.rs`, its data in `tests/timeline_show.rs`.
//!
//! API these tests fix (`Engine`, on top of `timeline_show.rs`):
//! - `timeline_play(id, now)`, `timeline_pause(id, now)`, `timeline_stop(id, now)`,
//!   `timeline_seek(id, seconds, now)`, `timeline_mute(id, playback, on)`; Release is
//!   `release_playback(id, now)`. Live, never an undo step. Anything but a timeline is refused.
//! - `timeline_reading(Option<Reading { position: f64, running: bool }>)`: what the clock says for
//!   the next tick; `None` (the default) is the internal clock, the tick's own time.
//! - `timeline_live(id) -> Option<TimelineLive { position: f64, running: bool, muted:
//!   Vec<PlaybackId> }>` for any timeline, and `running_timeline() -> Option<PlaybackId>`: the one
//!   that is on (playing, paused, or holding at its end).
//! - Time model: the position counts from the first tick after Play, as every timer does. An event
//!   at position t acts with the moment the position was t, also when that lies between two ticks,
//!   so fades do not depend on the tick grid.
//! - `cuelist(Some(timeline) | None when it is connected, Go | Back | Stop | Release, now)` and
//!   `connect_list(timeline)` (TML-13); `handle_buttons` gives `[Button::Go, Button::Stop]`, and
//!   the app shows Go as Play.
//! - Scenario format: a playback takes `kind: "Timeline"` with `timeline` as in the show file
//!   (times in ms); actions `pause {playback}`, `seek {playback, to}` (seconds) and `mute
//!   {playback, track, on}`; Play, Stop, Back and Release are `go`, `stop`, `back`, `release`.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use cmdmx_core::engine::{Engine, PlaybackSettingsChange};
use cmdmx_core::playback::{
    Button, HandleButton, ListAction, PlaybackChange, PlaybackId, ReleaseScope,
};

use cmdmx_core::scenario::{build_engine, Scenario};
use cmdmx_core::timeline::{Put, Reading, TimelineChange};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;
const TL: PlaybackId = 9;

/// Six movers (Dimmer on 1, 3, 5 …, Pan on 2, 4, 6 …) and these playbacks.
fn engine(playbacks: Json) -> Engine {
    let patch: Vec<Json> = (1..=6)
        .map(|i| json!({"id": i, "profile": "mover", "universe": 1, "address": i * 2 - 1}))
        .collect();
    let scenario: Scenario = serde_json::from_value(json!({
        "spec": "TML",
        "profiles": {"mover": {"attributes": [
            {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1},
            {"name": "Pan", "group": "P", "kind": "Ltp", "channel": 2}
        ]}},
        "patch": patch, "playbacks": playbacks, "expect": []
    }))
    .unwrap();
    build_engine(&scenario).unwrap()
}

fn tl(tracks: Json) -> Json {
    json!({"id": TL, "kind": "Timeline", "cues": [], "legend": "Opening",
           "timeline": {"length": 60_000, "tracks": tracks, "at_end": "Hold", "next_id": 100}})
}

fn look(id: u32, fixture: u32) -> Json {
    json!({"id": id, "values": {fixture.to_string(): {"Dimmer": 1.0, "Pan": 1.0}}})
}

fn clip(id: u32, start: u32, end: u32) -> Json {
    json!({"id": id, "start": start, "points": [[0, 1.0], [end - start, 1.0]]})
}

/// Looks 1..=3 on fixtures 1..=3: look 1 from 0 s to 4 s and from 8 s to 12 s, look 2 from 2 s to
/// 6 s, look 3 not on the timeline.
fn song() -> Engine {
    engine(json!([
        look(1, 1),
        look(2, 2),
        look(3, 3),
        tl(json!([
            {"playback": 1, "clips": [clip(1, 0, 4_000), clip(2, 8_000, 12_000)]},
            {"playback": 2, "clips": [clip(3, 2_000, 6_000)]}
        ]))
    ]))
}

/// Ticks at 40 Hz with the time of the next one.
struct Run {
    e: Engine,
    now: f64,
}

impl Run {
    fn new(e: Engine) -> Self {
        let mut run = Run { e, now: 100.0 };
        run.tick();
        run
    }
    fn tick(&mut self) {
        self.e.tick(self.now);
        self.now += TICK;
    }
    /// Run on for `seconds`.
    fn go(&mut self, seconds: f64) {
        for _ in 0..(seconds / TICK).round() as usize {
            self.tick();
        }
    }
    fn play(&mut self) {
        self.e.timeline_play(TL, self.now).unwrap();
    }
    fn dmx(&self, address: u16) -> u8 {
        self.e.frame(1).unwrap().channel(address).unwrap()
    }
    /// The Dimmers of fixtures 1..=3.
    fn lit(&self) -> [u8; 3] {
        [self.dmx(1), self.dmx(3), self.dmx(5)]
    }
    fn position(&self) -> f64 {
        self.e.timeline_live(TL).unwrap().position
    }
    fn running(&self) -> bool {
        self.e.timeline_live(TL).unwrap().running
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

// ---- TML-05: the clock -----------------------------------------------------------------------

#[test]
fn tml_05_a_look_at_zero_comes_on_with_the_first_tick() {
    let mut r = Run::new(song());
    r.play();
    assert_eq!(r.lit(), [0, 0, 0]);
    r.tick();
    assert_eq!(r.lit(), [255, 0, 0]);
    near(r.position(), 0.0);
    r.go(2.0);
    near(r.position(), 2.0);
    assert_eq!(
        r.lit(),
        [255, 255, 0],
        "an event at the position itself has run"
    );
}

#[test]
fn tml_05_a_late_tick_is_time_and_no_jump() {
    let step = |f: u32| json!({"values": {f.to_string(): {"Dimmer": 1.0}}});
    let mut r = Run::new(engine(json!([
        {"id": 1, "kind": "Chase", "cues": [step(1), step(2), step(3)]},
        look(4, 4),
        tl(json!([
            {"playback": 1, "clips": [clip(1, 1_000, 30_000)]},
            {"playback": 4, "clips": [clip(2, 0, 30_000)]}
        ]))
    ])));
    r.play();
    r.go(1.7);
    r.e.set_fader(4, 0.5, r.now).unwrap();
    r.tick();
    assert_eq!((r.lit(), r.dmx(7)), ([0, 255, 0], 128));
    // The daemon stalls for 0.4 s. The steps of a chase take 0.5 s.
    let at = r.position();
    r.now += 0.4 - TICK;
    r.tick();
    near(r.position(), at + 0.4);
    assert_eq!(
        r.lit(),
        [0, 0, 255],
        "the chase goes on, not back to its start"
    );
    assert_eq!(r.dmx(7), 128, "the hand keeps its look");
}

#[test]
fn tml_05_every_event_runs_once_whatever_the_tick_length() {
    let mut r = Run::new(song());
    r.play();
    r.tick();
    for step in [
        0.011, 0.24, 0.033, 0.2, 0.19, 0.24, 0.24, 0.24, 0.24, 0.24, 0.24,
    ] {
        r.now += step - TICK;
        r.tick();
    }
    near(r.position(), 0.011 + 0.24 + 0.033 + 0.2 + 0.19 + 6.0 * 0.24);
    assert_eq!(r.lit(), [255, 255, 0]);
}

#[test]
fn tml_05_a_reading_gives_the_position_and_one_a_little_behind_makes_it_wait() {
    let mut r = Run::new(song());
    let read = |r: &mut Run, position: f64| {
        r.e.timeline_reading(Some(Reading {
            position,
            running: true,
            song: false,
        }));
        r.tick();
    };
    r.play();
    read(&mut r, 0.0);
    for i in 1..=80 {
        read(&mut r, f64::from(i) * TICK);
    }
    near(r.position(), 2.0);
    assert_eq!(r.lit(), [255, 255, 0]);
    // Someone takes look 2 down by hand; 100 ms back must not run its event again.
    r.e.set_fader(2, 0.0, r.now).unwrap();
    read(&mut r, 1.95);
    near(r.position(), 2.0);
    read(&mut r, 1.975);
    read(&mut r, 2.0);
    read(&mut r, 2.02);
    near(r.position(), 2.02);
    assert_eq!(r.lit(), [255, 0, 0], "no event runs twice");
    // Ahead by 100 ms is just catching up.
    read(&mut r, 2.145);
    near(r.position(), 2.145);
    // The clock stands still: so does the position.
    r.e.timeline_reading(Some(Reading {
        position: 2.145,
        running: false,
        song: false,
    }));
    r.go(1.0);
    near(r.position(), 2.145);
}

#[test]
fn tml_05_the_same_show_and_ticks_give_the_same_frames() {
    let frames = || {
        let mut r = Run::new(song());
        r.play();
        (0..400)
            .map(|_| {
                r.tick();
                (1..=12).map(|a| r.dmx(a)).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(frames(), frames());
}

#[test]
fn tml_05_the_machine_stood_still_for_a_while() {
    let mut r = Run::new(song());
    r.play();
    r.go(1.0);
    r.now += 4.5;
    r.tick();
    assert_eq!(
        r.lit(),
        [0, 255, 0],
        "where the time now is, without what it passed"
    );
}

// ---- TML-06: transport -----------------------------------------------------------------------

#[test]
fn tml_06_play_brings_the_fader_up_and_pause_holds_what_is_on_stage() {
    let mut r = Run::new(song());
    r.play();
    assert_eq!(r.e.playback_state(TL).unwrap().level, 1.0);
    r.go(1.025);
    r.e.timeline_pause(TL, r.now).unwrap();
    r.go(5.0);
    near(r.position(), 1.0);
    assert!(!r.running());
    assert_eq!(r.lit(), [255, 0, 0]);
    assert_eq!(r.e.running_timeline(), Some(TL), "paused is still on");
    r.play();
    r.go(1.025);
    near(r.position(), 2.0);
    assert_eq!(r.lit(), [255, 255, 0]);
}

#[test]
fn tml_06_play_keeps_a_fader_that_is_up() {
    let mut r = Run::new(song());
    r.e.set_fader(TL, 0.5, r.now).unwrap();
    r.go(1.0);
    assert_eq!(r.e.running_timeline(), None, "a fader never starts it");
    r.play();
    r.tick();
    assert_eq!(r.e.playback_state(TL).unwrap().level, 0.5);
}

#[test]
fn tml_06_stop_pauses_and_stop_again_goes_back_to_the_start_with_the_lights_as_they_are() {
    let mut r = Run::new(song());
    r.play();
    r.go(3.0);
    r.e.timeline_stop(TL, r.now).unwrap();
    r.go(0.5);
    near(r.position(), 2.975);
    assert_eq!(r.lit(), [255, 255, 0]);
    r.e.timeline_stop(TL, r.now).unwrap();
    r.go(0.5);
    near(r.position(), 0.0);
    assert_eq!(r.lit(), [255, 255, 0], "lights as they are");
    r.play();
    r.tick();
    assert_eq!(
        r.lit(),
        [255, 0, 0],
        "from the start, so look 2 is not on yet"
    );
}

#[test]
fn tml_06_release_ends_it_and_each_playback_goes_with_its_own_release_time() {
    let mut e = song();
    let slow = PlaybackChange {
        release_time: Some(Some(2.0)),
        ..PlaybackChange::default()
    };
    let cut = PlaybackChange {
        release_time: Some(Some(0.0)),
        ..PlaybackChange::default()
    };
    e.change_playback(1, &slow).unwrap();
    e.change_playback(2, &cut).unwrap();
    e.set_fader(3, 1.0, 0.0).unwrap();
    let mut r = Run::new(e);
    r.play();
    r.go(3.0);
    assert_eq!(r.lit(), [255, 255, 255]);
    r.e.release_playback(TL, r.now).unwrap();
    r.go(1.025);
    let [one, two, three] = r.lit();
    assert!((126..=129).contains(&one), "{one} is halfway");
    assert_eq!((two, three), (0, 255), "look 3 was never the timeline's");
    assert_eq!(r.e.running_timeline(), None);
    near(r.position(), 0.0);
    r.go(1.5);
    assert_eq!(r.lit(), [0, 0, 255]);
}

#[test]
fn tml_06_seek_on_one_that_is_off_only_sets_where_play_starts() {
    let mut r = Run::new(song());
    r.e.timeline_seek(TL, 5.0, r.now).unwrap();
    r.go(0.5);
    assert_eq!(r.lit(), [0, 0, 0]);
    assert_eq!(r.e.running_timeline(), None);
    near(r.position(), 5.0);
    r.play();
    r.tick();
    near(r.position(), 5.0);
    assert_eq!(r.lit(), [0, 255, 0]);
    for bad in [-0.1, 60.1, f64::NAN] {
        assert!(r.e.timeline_seek(TL, bad, r.now).is_err());
    }
}

#[test]
fn tml_06_seek_while_paused_shows_what_the_playhead_is_on() {
    let mut r = Run::new(song());
    r.play();
    r.go(1.0);
    r.e.timeline_pause(TL, r.now).unwrap();
    r.e.timeline_seek(TL, 9.0, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit(), [255, 0, 0]);
    r.e.timeline_seek(TL, 5.0, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit(), [0, 255, 0]);
    r.go(2.0);
    near(r.position(), 5.0);
    assert_eq!(r.lit(), [0, 255, 0]);
}

#[test]
fn tml_06_play_at_the_end_starts_over() {
    let mut r = Run::new(song());
    r.e.timeline_seek(TL, 59.9, r.now).unwrap();
    r.play();
    r.go(1.0);
    near(r.position(), 60.0);
    assert!(!r.running());
    r.play();
    r.tick();
    near(r.position(), 0.0);
    assert_eq!(r.lit(), [255, 0, 0]);
}

#[test]
fn tml_06_transport_is_for_timelines_only() {
    let mut r = Run::new(song());
    for id in [1, 77] {
        assert!(r.e.timeline_play(id, r.now).is_err());
        assert!(r.e.timeline_pause(id, r.now).is_err());
        assert!(r.e.timeline_stop(id, r.now).is_err());
        assert!(r.e.timeline_seek(id, 1.0, r.now).is_err());
        assert!(r.e.timeline_mute(id, 1, true).is_err());
        assert!(r.e.timeline_live(id).is_none());
    }
    assert!(
        r.e.timeline_mute(TL, 3, true).is_err(),
        "look 3 has no track"
    );
}

// ---- TML-07: what a track does ---------------------------------------------------------------

#[test]
fn tml_07_a_clip_fires_its_playback_also_when_it_was_up_or_released() {
    let mut r = Run::new(song());
    r.e.set_fader(2, 1.0, r.now).unwrap();
    r.go(0.1);
    r.e.release_playback(2, r.now).unwrap(); // its fader is still up: PBK-22's wait
    r.go(2.5); // the default release time
    assert_eq!(r.lit(), [0, 0, 0]);
    r.play();
    r.go(2.025);
    assert_eq!(r.lit(), [255, 255, 0]);

    let mut r = Run::new(song());
    r.e.set_fader(2, 0.4, r.now).unwrap();
    r.play();
    r.go(2.025);
    assert_eq!(
        r.lit(),
        [255, 255, 0],
        "up at 40 %, the clip takes it to full"
    );
    r.go(4.0);
    assert_eq!(r.lit(), [0, 0, 0], "and its end is the fader at 0");
}

#[test]
fn tml_07_a_look_that_is_up_does_not_dip_when_its_clip_starts() {
    let mut e = song();
    let fade = PlaybackChange {
        fade_in: Some(1.0),
        ..PlaybackChange::default()
    };
    e.change_playback(2, &fade).unwrap();
    e.set_fader(2, 1.0, 0.0).unwrap();
    let mut r = Run::new(e);
    r.go(2.0);
    r.play();
    for _ in 0..100 {
        r.tick();
        assert_eq!(r.lit()[1], 255, "at {}", r.position());
    }
}

#[test]
fn tml_07_clips_that_touch_carry_on() {
    let mut r = Run::new(engine(json!([
        {"id": 1, "cues": [{"fade_in": 1.0, "values": {"1": {"Dimmer": 1.0}}}]},
        tl(json!([{"playback": 1, "clips": [clip(1, 0, 3_000), clip(2, 3_000, 6_000)]}]))
    ])));
    r.play();
    r.go(2.0);
    for _ in 0..120 {
        r.tick();
        assert_eq!(r.lit()[0], 255, "at {}", r.position());
    }
}

// ---- TML-08: the timeline's fader ------------------------------------------------------------

#[test]
fn tml_08_its_fader_is_the_master_of_what_it_plays() {
    let mut r = Run::new(song());
    r.e.set_fader(3, 1.0, r.now).unwrap();
    r.play();
    r.go(3.0);
    r.e.set_fader(TL, 0.5, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit(), [128, 128, 255]);
    assert_eq!(
        r.e.playback_state(1).unwrap().level,
        1.0,
        "its own fader stays"
    );
    r.e.set_fader(TL, 0.0, r.now).unwrap();
    r.go(1.0);
    assert_eq!(r.lit(), [0, 0, 255]);
    assert!(r.running(), "at 0 it runs on");
    near(r.position(), 4.0);
    r.go(5.0);
    r.e.set_fader(TL, 1.0, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit(), [255, 0, 255], "the light of 9 s");
}

#[test]
fn tml_08_no_flash_or_swop() {
    let mut r = Run::new(song());
    assert!(r.e.set_flash(TL, true, r.now).is_err());
    assert!(r.e.set_swop(TL, true, r.now).is_err());
    assert!(r.e.latch_flash(TL, r.now).is_err());
}

// ---- TML-10: a hand wins ---------------------------------------------------------------------

#[test]
fn tml_10_a_fader_moved_by_hand_stays_until_the_next_clip_of_that_track() {
    let mut r = Run::new(song());
    r.play();
    r.go(3.0);
    r.e.set_fader(1, 0.4, r.now).unwrap();
    r.go(3.5);
    assert_eq!(
        r.lit(),
        [102, 0, 0],
        "its clip's end at 4 s does nothing, look 2's does"
    );
    r.go(2.0);
    assert_eq!(r.lit(), [255, 0, 0], "its next clip takes it back");
    r.go(4.0);
    assert_eq!(r.lit(), [0, 0, 0]);
}

#[test]
fn tml_10_flash_release_and_release_all_let_go_too() {
    let mut r = Run::new(song());
    r.play();
    r.go(1.0);
    r.e.set_flash(1, true, r.now).unwrap();
    r.tick();
    r.e.set_flash(1, false, r.now).unwrap();
    r.go(4.0);
    assert_eq!(r.lit()[0], 255, "let go: the end of the clip is not for it");

    let mut r = Run::new(song());
    r.play();
    r.go(3.0);
    r.e.release_playback(1, r.now).unwrap();
    r.go(2.025);
    assert_eq!(r.lit(), [0, 255, 0]);
    r.go(4.0);
    assert_eq!(r.lit(), [255, 0, 0], "its next clip");
}

#[test]
fn tml_10_release_all_releases_the_timeline_as_well() {
    let mut r = Run::new(song());
    r.play();
    r.go(3.0);
    r.e.release_scope(ReleaseScope::All, r.now).unwrap();
    r.go(8.0);
    assert_eq!(r.lit(), [0, 0, 0]);
    assert_eq!(r.e.running_timeline(), None);
}

#[test]
fn tml_10_letting_go_keeps_the_light_as_the_timeline_had_it() {
    let mut r = Run::new(song());
    r.play();
    r.e.set_fader(TL, 0.5, r.now).unwrap();
    r.go(1.0);
    r.e.set_flash(1, true, r.now).unwrap();
    r.e.set_flash(1, false, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit()[0], 128);
    r.e.set_fader(TL, 1.0, r.now).unwrap();
    r.tick();
    assert_eq!(r.lit()[0], 128, "no longer under the timeline's fader");
}

#[test]
fn tml_10_go_by_hand_on_a_list_lets_go_until_its_next_cue_event() {
    let cue = |f: u32| json!({"values": {f.to_string(): {"Dimmer": 1.0}}});
    let mut r = Run::new(engine(json!([
        {"id": 1, "kind": "Cues", "cues": [cue(1), cue(2), cue(3)], "release_time": 0.0,
         "list": {"tracking": false, "fader": "KillWithOff", "fire_first_cue": true, "loop": "StopOnFinal"}},
        tl(json!([{"playback": 1, "cues": [
            {"id": 1, "time": 1_000, "cue": 1.0}, {"id": 2, "time": 4_000}, {"id": 3, "time": 6_000, "cue": 1.0}
        ]}]))
    ])));
    r.play();
    r.go(1.5);
    assert_eq!(r.lit(), [255, 0, 0]);
    r.e.cuelist(Some(1), ListAction::Go, r.now).unwrap();
    r.go(1.0);
    assert_eq!(r.lit(), [0, 255, 0]);
    r.go(2.0);
    assert_eq!(
        r.lit(),
        [0, 0, 0],
        "an off is a cue event: the track is the timeline's again"
    );
    r.go(2.0);
    assert_eq!(r.lit(), [255, 0, 0]);
}

#[test]
fn tml_10_a_muted_track_does_nothing_and_muting_leaves_the_stage() {
    let mut r = Run::new(song());
    r.play();
    r.go(1.0);
    r.e.timeline_mute(TL, 1, true).unwrap();
    r.e.timeline_mute(TL, 2, true).unwrap();
    r.go(4.0);
    assert_eq!(r.lit(), [255, 0, 0]);
    assert_eq!(r.e.timeline_live(TL).unwrap().muted, [1, 2]);
    // Unmuted, it is what the timeline says here: look 1 over, look 2 on.
    r.e.timeline_mute(TL, 1, false).unwrap();
    r.e.timeline_mute(TL, 2, false).unwrap();
    r.tick();
    assert_eq!(r.lit(), [0, 255, 0]);
    assert!(r.e.timeline_live(TL).unwrap().muted.is_empty());
}

// ---- TML-11: one at a time -------------------------------------------------------------------

#[test]
fn tml_11_play_on_another_releases_the_first_and_a_shared_look_does_not_go_dark() {
    let mut e = song();
    e.change_playback(
        1,
        &PlaybackChange {
            release_time: Some(Some(0.0)),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
    let other = e.timeline_create(Some((1, 8)), Some("Second")).unwrap();
    e.timeline_put(
        other,
        &[Put {
            playback: 2,
            id: None,
            start: 1.0,
            points: Some(vec![(0.0, 1.0), (2.0, 1.0)]),
            cue: None,
        }],
    )
    .unwrap();
    e.set_fader(3, 1.0, 0.0).unwrap();
    let mut r = Run::new(e);
    r.play();
    r.go(3.0);
    assert_eq!(r.lit(), [255, 255, 255]);
    r.e.timeline_play(other, r.now).unwrap();
    for _ in 0..110 {
        r.tick();
        assert_eq!(
            r.lit(),
            [0, 255, 255],
            "at {}",
            r.e.timeline_live(other).unwrap().position
        );
    }
    assert_eq!(r.e.running_timeline(), Some(other));
    near(r.position(), 0.0);
    r.go(1.0);
    assert_eq!(
        r.lit(),
        [0, 0, 255],
        "its clip on the second timeline is over"
    );
}

// ---- TML-12: the end -------------------------------------------------------------------------

/// `song` of 5 s with this end.
fn short(at_end: &str) -> Run {
    let mut e = song();
    let at_end = serde_json::from_value(json!(at_end)).unwrap();
    let change = TimelineChange {
        length: Some(5.0),
        at_end: Some(at_end),
        ..TimelineChange::default()
    };
    e.timeline_set(TL, &change).unwrap();
    let mut r = Run::new(e);
    r.play();
    r
}

#[test]
fn tml_12_hold_keeps_the_last_state_until_release() {
    let mut r = short("Hold");
    r.go(8.0);
    assert_eq!(r.lit(), [0, 255, 0]);
    near(r.position(), 5.0);
    assert!(!r.running());
    r.e.release_playback(TL, r.now).unwrap();
    r.go(3.0);
    assert_eq!(r.lit(), [0, 0, 0]);
}

#[test]
fn tml_12_a_clip_drawn_up_to_the_end_holds_too() {
    // Look 2's clip now ends on the last moment, where an edge snaps to.
    let mut r = short("Hold");
    let (start, id) = {
        let t = r.e.playback(TL).unwrap().timeline.as_ref().unwrap();
        let c = &t.tracks.iter().find(|t| t.playback == 2).unwrap().clips[0];
        (f64::from(c.start) / 1000.0, c.id)
    };
    let clip = Put {
        playback: 2,
        id: Some(id),
        start,
        points: Some(vec![(0.0, 1.0), (5.0 - start, 1.0)]),
        cue: None,
    };
    r.e.timeline_put(TL, &[clip]).unwrap();
    r.go(8.0);
    assert_eq!(r.lit(), [0, 255, 0]);
    r.e.timeline_seek(TL, 1.0, r.now).unwrap();
    r.e.timeline_seek(TL, 5.0, r.now).unwrap();
    r.go(1.0);
    assert_eq!(r.lit(), [0, 255, 0], "a jump onto the end too");
}

#[test]
fn tml_12_release_releases() {
    let mut r = short("Release");
    r.go(8.0);
    assert_eq!(r.lit(), [0, 0, 0]);
    assert_eq!(r.e.running_timeline(), None);
    near(r.position(), 0.0);
}

#[test]
fn tml_12_loop_starts_again_on_time() {
    let mut r = short("Loop");
    r.go(5.0);
    assert_eq!(r.lit(), [0, 255, 0]);
    r.tick();
    near(r.position(), 0.0);
    assert_eq!(
        r.lit(),
        [255, 0, 0],
        "a new round: look 2's clip ended with the song"
    );
    r.go(2.0);
    assert_eq!(r.lit(), [255, 255, 0]);
    r.go(48.0);
    near(r.position(), 0.0);
    assert!(r.running());
}

// ---- TML-13: the Go block --------------------------------------------------------------------

#[test]
fn tml_13_it_can_be_the_connected_list_but_never_by_default() {
    let mut r = Run::new(song());
    assert_eq!(r.e.connected(), None, "never a timeline by itself");
    assert!(r.e.cuelist(None, ListAction::Go, r.now).is_err());
    r.e.connect_list(TL).unwrap();
    assert_eq!(r.e.connected(), Some(TL));
    r.e.cuelist(None, ListAction::Go, r.now).unwrap();
    r.go(1.0);
    assert_eq!(r.lit(), [255, 0, 0]);
    // A second Go does nothing, however soon or late, and says nothing.
    r.e.cuelist(None, ListAction::Go, r.now).unwrap();
    r.go(1.0);
    near(r.position(), 1.975);
    r.e.cuelist(None, ListAction::Stop, r.now).unwrap();
    r.go(1.0);
    near(r.position(), 1.975);
    assert!(r
        .e
        .cuelist(None, ListAction::Goto(1.0.into()), r.now)
        .is_err());
    r.e.cuelist(None, ListAction::Release, r.now).unwrap();
    assert_eq!(r.e.running_timeline(), None);
}

#[test]
fn tml_13_play_connects_it_as_auto_connect_says() {
    let mut r = Run::new(song());
    r.play();
    assert_eq!(r.e.connected(), Some(TL));

    let mut e = song();
    let off = PlaybackSettingsChange {
        auto_connect: Some(false),
        ..PlaybackSettingsChange::default()
    };
    e.set_playback_settings(&off).unwrap();
    let mut r = Run::new(e);
    r.play();
    assert_eq!(r.e.connected(), None);
}

#[test]
fn tml_13_a_chase_it_fires_does_not_take_the_go_block() {
    let mut r = Run::new(engine(json!([
        {"id": 1, "kind": "Chase", "cues": [
            {"values": {"1": {"Dimmer": 1.0}}}, {"values": {"2": {"Dimmer": 1.0}}}
        ]},
        tl(json!([{"playback": 1, "clips": [clip(1, 1_000, 4_000)]}]))
    ])));
    r.play();
    r.go(2.0);
    assert!(r.e.playback_state(1).unwrap().is_active());
    assert_eq!(r.e.connected(), Some(TL));
}

#[test]
fn tml_13_back_goes_to_the_marker_before_else_the_start() {
    let mut e = song();
    e.timeline_markers(
        TL,
        serde_json::from_value(json!([{"time": 1_000, "name": "A"}, {"time": 5_000, "name": "B"}]))
            .unwrap(),
    )
    .unwrap();
    let mut r = Run::new(e);
    r.play();
    r.go(8.0);
    let back = |r: &mut Run| {
        r.e.cuelist(Some(TL), ListAction::Back, r.now).unwrap();
        r.tick();
        r.position()
    };
    near(back(&mut r), 5.0);
    assert!(r.running(), "it plays on from there");
    r.go(0.5);
    near(back(&mut r), 1.0);
    r.go(0.5);
    near(back(&mut r), 0.0);
}

#[test]
fn tml_13_its_handle_buttons_are_play_and_stop() {
    let mut r = Run::new(song());
    assert_eq!(r.e.handle_buttons(TL), Some([Button::Go, Button::Stop]));
    r.e.press_button(TL, HandleButton::Upper, true, r.now)
        .unwrap();
    r.e.press_button(TL, HandleButton::Upper, false, r.now)
        .unwrap();
    r.go(1.0);
    assert!(r.running());
    r.e.press_button(TL, HandleButton::Lower, true, r.now)
        .unwrap();
    r.e.press_button(TL, HandleButton::Lower, false, r.now)
        .unwrap();
    assert!(!r.running());
}

// ---- TML-01 while it runs: groups and deletes ------------------------------------------------

#[test]
fn tml_01_a_playback_of_its_group_ends_it() {
    let mut e = song();
    let group = |g| PlaybackChange {
        group: Some(Some(g)),
        ..PlaybackChange::default()
    };
    e.change_playback(TL, &group(4)).unwrap();
    e.change_playback(3, &group(4)).unwrap();
    let mut r = Run::new(e);
    r.play();
    r.go(1.0);
    r.e.set_fader(3, 1.0, r.now).unwrap();
    r.go(3.0);
    assert_eq!(r.lit(), [0, 0, 255]);
    assert_eq!(r.e.running_timeline(), None);
}
