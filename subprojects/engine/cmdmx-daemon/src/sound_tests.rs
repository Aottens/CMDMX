//! The song of a timeline, daemon side (TLB-02): `specs/modules/timeline.md` TML-16, 17, 18,
//! against `tests/fake-sound.py`. The protocol is the module doc of `sound.rs`.
//!
//! API under test (`crate::sound`):
//! - `Sound::load(cmd: Vec<String>, media_dir: PathBuf, state_file: PathBuf, started: Instant)`:
//!   `cmd` is the media helper's command, `--sound` is added; `started` is the tick's clock.
//! - Each tick, with that tick's `now`: `before(&mut Engine, now)`, then `Engine::tick(now)`, then
//!   `after(&Engine, now)`. Neither waits for anything.
//! - `take_warnings() -> Vec<String>`; `pid()`; `heard(now) -> Option<f64>`: where the song is now
//!   by the last report, `None` while nothing is heard.
//! - `set(output: Option<Option<Output>>, offset: Option<i32>) -> Result<(), String>` with
//!   `Output { uid, name }` and the offset in ms: light = sound + offset. Kept in `state.json`,
//!   key `sound` `{output: {uid, name}|null, offset}`.
//! - `info() -> Value`: `{output, offset, outputs: [{uid, name}], sound, why}`; `sound` is `off` (no
//!   helper is needed), `starting`, `ready`, `playing` or `silent`, `why` the reason of `silent`.
//! - `request(now)`: a client wants the list of outputs: the helper runs for 10 s.

use super::*;
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::timeline::{AtEnd, TimelineChange};
use cmdmx_core::zone::{Media, MediaKind};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A command reaches the helper within this. The 100 ms of TML-16 are for a Mac that does not run a
/// thousand tests beside it: they are measured in the run (`tests/manual/runs/2026-12-17-TLB-02.md`).
const REACH: u64 = 250_000_000;
const TICK: Duration = Duration::from_millis(25);

fn fake(options: &str) -> Vec<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sound.py");
    vec![
        script.to_string_lossy().into_owned(),
        format!("sound;{options}"),
    ]
}

/// A timeline of 60 s with a song of 12.5 s (the fake's) on 9.1, and the daemon's side of it.
struct Rig {
    e: Engine,
    s: Sound,
    start: Instant,
    next: Instant,
    id: u32,
    dir: PathBuf,
    /// `(now, position)` of every tick while it ran.
    line: Vec<(f64, f64)>,
    /// The longest `before` and `after` of a tick.
    slowest: Duration,
    warned: Vec<String>,
}

fn song(name: &str, seconds: f64) -> Media {
    Media {
        kind: MediaKind::Audio,
        name: name.into(),
        file: format!("{name}.wav"),
        sha256: format!("{name:0>64}"),
        bytes: 5,
        duration: seconds,
        ..Media::default()
    }
}

fn set_length(e: &mut Engine, id: u32, seconds: f64) {
    let change = TimelineChange {
        length: Some(seconds),
        ..TimelineChange::default()
    };
    e.timeline_set(id, &change).unwrap();
}

fn set_song(e: &mut Engine, id: u32, media: Option<u32>) {
    let change = TimelineChange {
        song: Some(media),
        ..TimelineChange::default()
    };
    e.timeline_set(id, &change).unwrap();
}

impl Rig {
    fn new(test: &str, options: &str) -> Rig {
        let dir = Rig::dir(test);
        let log = dir.join("log");
        let options = options.replace("ONCE", &format!("once={}", dir.join("once").display()));
        Rig::with(dir, fake(&format!("{options};log={}", log.display())))
    }

    fn dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cmdmx-sound-{test}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn with(dir: PathBuf, cmd: Vec<String>) -> Rig {
        let mut e = Engine::new(Settings::default());
        std::fs::write(dir.join("opening.wav"), b"sound").unwrap();
        let m = e.media_add(song("opening", 12.5)).unwrap();
        let id = e.timeline_create(Some((9, 1)), None).unwrap();
        set_length(&mut e, id, 60.0);
        set_song(&mut e, id, Some(m));
        let start = Instant::now();
        let s = Sound::load(cmd, dir.clone(), dir.join("state.json"), start);
        Rig {
            e,
            s,
            start,
            next: start,
            id,
            dir,
            line: Vec::new(),
            slowest: Duration::ZERO,
            warned: Vec::new(),
        }
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn tick(&mut self) {
        std::thread::sleep(self.next.saturating_duration_since(Instant::now()));
        self.next = Instant::now() + TICK;
        let now = self.now();
        let t = Instant::now();
        self.s.before(&mut self.e, now);
        let mut spent = t.elapsed();
        self.e.tick(now);
        let t = Instant::now();
        self.s.after(&self.e, now);
        spent += t.elapsed();
        self.slowest = self.slowest.max(spent);
        self.warned.extend(self.s.take_warnings());
        let live = self.e.timeline_live(self.id).unwrap();
        if live.running {
            self.line.push((now, live.position));
        }
    }

    fn run(&mut self, seconds: f64) {
        let until = self.now() + seconds;
        while self.now() < until {
            self.tick();
        }
    }

    /// Ticks until `f`, at most 10 s.
    fn until(&mut self, what: &str, f: impl Fn(&Rig) -> bool) {
        let end = self.now() + 10.0;
        while !f(self) {
            assert!(self.now() < end, "never: {what}; {:?}", self.warned);
            self.tick();
        }
    }

    fn ready(&mut self) {
        self.until("ready", |r| r.s.info()["sound"] == "ready");
    }

    /// Play once the helper is ready, and on until the song is heard.
    fn play(&mut self) {
        self.ready();
        self.start_now();
        self.until("heard", |r| r.s.heard(r.now()).is_some());
    }

    /// Until another process than `first` is heard, and a second on.
    fn joined_again(&mut self, first: u32) {
        self.until("heard again", |r| {
            r.s.pid() != Some(first) && r.s.heard(r.now()).is_some()
        });
        self.run(1.0);
    }

    fn start_now(&mut self) {
        let now = self.now();
        self.e.timeline_play(self.id, now).unwrap();
    }

    fn position(&self) -> f64 {
        self.e.timeline_live(self.id).unwrap().position
    }

    /// Light minus sound, in seconds.
    fn apart(&self) -> f64 {
        let (now, position) = *self.line.last().unwrap();
        position - self.s.heard(now).expect("the song is heard")
    }

    /// What the fake read, oldest first.
    fn log(&self) -> Vec<Value> {
        (std::fs::read_to_string(self.dir.join("log")).unwrap_or_default())
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn ops(&self, op: &str) -> Vec<Value> {
        (self.log().into_iter()).filter(|m| m["op"] == op).collect()
    }

    /// TML-17: the position went on at every tick, at most 11 % faster or slower than the time.
    fn no_step(&self) {
        for w in self.line.windows(2) {
            let ((t0, p0), (t1, p1)) = (w[0], w[1]);
            let (dt, dp) = (t1 - t0, p1 - p0);
            assert!(
                dp > dt * 0.89 - 1e-6 && dp < dt * 1.11 + 1e-6,
                "a step of {dp} s in {dt} s at {p0}"
            );
        }
    }
}

fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

fn gone(pid: u32) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while alive(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    !alive(pid)
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

// ---- TML-16: the helper and the clock ------------------------------------------------------------

#[test]
fn tml_16_the_helper_runs_while_a_timeline_has_a_song() {
    let mut r = Rig::new("runs", "");
    let m = r.e.media()[0].id;
    let id = r.id;
    set_song(&mut r.e, id, None);
    r.run(0.3);
    assert_eq!(
        (r.s.pid(), r.s.info()["sound"].clone()),
        (None, json!("off"))
    );
    set_song(&mut r.e, id, Some(m));
    r.ready();
    let pid = r.s.pid().unwrap();
    assert_eq!(r.log()[0]["op"], "output", "which output comes first");
    assert_eq!(r.log()[0]["uid"], Value::Null);
    assert!(r.ops("play").is_empty(), "nothing plays by itself");
    set_song(&mut r.e, id, None);
    r.run(0.3);
    assert_eq!(r.s.pid(), None);
    assert!(gone(pid), "stopped and reaped");
    assert!(r.warned.is_empty(), "{:?}", r.warned);
}

#[test]
fn tml_16_play_starts_the_song_and_the_light_is_with_it() {
    let mut r = Rig::new("play", "");
    r.ready();
    let pressed = host_ns();
    r.play();
    r.run(2.0);
    let play = r.ops("play");
    assert_eq!(play.len(), 1, "{play:?}");
    assert_eq!(play[0]["path"], json!(r.dir.join("opening.wav")));
    assert!(f(&play[0]["position"]).abs() < 0.03, "{play:?}");
    let took = (play[0]["got"].as_u64().unwrap() - pressed) as f64 / 1e6;
    assert!(took < REACH as f64 / 1e6, "{took} ms");
    assert!(r.apart().abs() < 0.01, "{} s apart", r.apart());
    r.no_step();
    assert_eq!(r.s.info()["sound"], "playing");
    assert!(r.warned.is_empty(), "{:?}", r.warned);
}

#[test]
fn tml_16_the_light_follows_the_clock_of_the_sound_card() {
    for rate in ["1.03", "0.97"] {
        let mut r = Rig::new(&format!("drift-{rate}"), &format!("rate={rate}"));
        r.play();
        r.run(5.0);
        // On the machine's clock it would be 150 ms off by now, and more every second.
        assert!(r.apart().abs() < 0.045, "{rate}: {} s apart", r.apart());
        r.no_step();
        assert_eq!(r.ops("play").len(), 1, "never started again for it");
    }
}

#[test]
fn tml_16_a_slow_start_loses_nothing_and_the_light_slides_to_it() {
    let mut r = Rig::new("slow-start", "start=0.3");
    r.play();
    r.run(4.5);
    assert!(r.apart().abs() < 0.02, "{} s apart", r.apart());
    r.no_step();
    assert_eq!(r.ops("play").len(), 1);
}

#[test]
fn tml_16_seek_pause_and_play_reach_the_sound_at_once() {
    let mut r = Rig::new("seek", "");
    r.play();
    r.run(0.5);
    let t = host_ns();
    r.e.timeline_seek(r.id, 8.0, 0.0).unwrap();
    r.tick();
    assert!((r.position() - 8.0).abs() < 1e-6);
    r.run(0.5);
    let seek = r.ops("play").pop().unwrap();
    assert!((f(&seek["position"]) - 8.0).abs() < 0.001, "{seek}");
    assert!(seek["got"].as_u64().unwrap() - t < REACH);
    assert!(r.apart().abs() < 0.01, "{}", r.apart());

    let t = host_ns();
    r.e.timeline_pause(r.id, 0.0).unwrap();
    r.run(0.3);
    let stop = r.ops("stop").pop().unwrap();
    assert!(stop["got"].as_u64().unwrap() - t < REACH);
    assert_eq!(stop["fade"], 0.0);
    assert_eq!(r.s.heard(r.now()), None);
    let at = r.position();
    // Paused: the stage moves with the playhead, the song stays silent.
    r.e.timeline_seek(r.id, 3.0, 0.0).unwrap();
    r.run(0.2);
    assert_eq!(r.ops("play").len(), 2, "still silent at {at}");
    r.start_now();
    r.run(0.4);
    let again = r.ops("play").pop().unwrap();
    assert!((f(&again["position"]) - 3.0).abs() < 0.05, "{again}");
    assert!(r.apart().abs() < 0.01);
    let seqs: Vec<u64> = (r.log().iter().filter_map(|m| m["seq"].as_u64())).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]), "{seqs:?}");
}

#[test]
fn tml_16_release_and_play_in_one_tick_begins_at_the_beginning() {
    let mut r = Rig::new("again", "");
    r.play();
    r.run(1.0);
    r.e.release_playback(r.id, 0.0).unwrap();
    r.start_now();
    r.line.clear();
    r.run(0.4);
    assert!(r.position() < 0.5, "{}", r.position());
    assert!(f(&r.ops("play").pop().unwrap()["position"]) < 0.05);
    r.no_step();
}

#[test]
fn tml_06_release_fades_the_song_over_the_timelines_release_time() {
    let mut r = Rig::new("release", "");
    r.play();
    r.e.release_playback(r.id, 0.0).unwrap();
    r.run(0.2);
    let stop = r.ops("stop").pop().unwrap();
    assert_eq!(stop["fade"], 2.0, "the general release time");
}

#[test]
fn tml_11_another_song_begins_while_the_first_fades() {
    let mut r = Rig::new("other", "");
    let m = r.e.media_add(song("second", 8.0)).unwrap();
    std::fs::write(r.dir.join("second.wav"), b"sound").unwrap();
    let other = r.e.timeline_create(None, None).unwrap();
    set_song(&mut r.e, other, Some(m));
    r.play();
    r.run(0.3);
    let now = r.now();
    r.e.timeline_play(other, now).unwrap();
    r.run(0.2);
    let log = r.log();
    let [stop, play] = &log[log.len() - 2..] else {
        panic!()
    };
    assert_eq!((&stop["op"], &stop["fade"]), (&json!("stop"), &json!(2.0)));
    assert_eq!(play["op"], "play");
    assert!(play["path"].as_str().unwrap().ends_with("second.wav"));
    assert!(f(&play["position"]).abs() < 0.03);
}

#[test]
fn tml_12_the_song_goes_round_with_loop_and_stops_with_hold() {
    let mut r = Rig::new("end", "");
    let id = r.id;
    set_length(&mut r.e, id, 3.0);
    let change = TimelineChange {
        at_end: Some(AtEnd::Loop),
        ..TimelineChange::default()
    };
    r.e.timeline_set(id, &change).unwrap();
    r.e.timeline_seek(id, 2.0, 0.0).unwrap();
    r.play();
    r.until("round", |r| r.position() < 1.0);
    r.run(0.3);
    assert!(r.e.timeline_live(id).unwrap().running);
    assert!(f(&r.ops("play").pop().unwrap()["position"]) < 0.05);
    assert!(r.apart().abs() < 0.05, "{}", r.apart());
    let change = TimelineChange {
        at_end: Some(AtEnd::Hold),
        ..TimelineChange::default()
    };
    r.e.timeline_set(id, &change).unwrap();
    r.until("held", |r| !r.e.timeline_live(id).unwrap().running);
    r.run(0.1);
    let log = r.log();
    assert_eq!(log.last().unwrap()["op"], "stop", "a song longer than it");
    assert!(r.warned.is_empty(), "{:?}", r.warned);
}

#[test]
fn tml_16_a_song_shorter_than_the_timeline_ends_and_the_light_goes_on() {
    let mut r = Rig::new("shorter", "");
    r.e.timeline_seek(r.id, 11.5, 0.0).unwrap();
    r.play();
    r.run(2.0);
    assert!(r.position() > 13.0);
    r.no_step();
    assert_eq!(r.ops("play").len(), 1);
    r.e.timeline_seek(r.id, 30.0, 0.0).unwrap();
    r.line.clear();
    r.run(0.5);
    r.no_step();
    assert_eq!(r.ops("play").len(), 1, "there is no song at 30 s");
    r.e.timeline_seek(r.id, 2.0, 0.0).unwrap();
    r.line.clear();
    r.run(0.5);
    r.no_step();
    assert!((f(&r.ops("play").pop().unwrap()["position"]) - 2.0).abs() < 0.001);
    assert!(r.warned.is_empty(), "{:?}", r.warned);
}

#[test]
fn tml_14_another_song_on_the_running_timeline_plays_from_where_it_is() {
    let mut r = Rig::new("edit", "");
    let m = r.e.media_add(song("second", 12.5)).unwrap();
    std::fs::write(r.dir.join("second.wav"), b"sound").unwrap();
    r.play();
    r.run(1.0);
    let (id, at) = (r.id, r.position());
    set_song(&mut r.e, id, Some(m));
    r.run(0.4);
    let play = r.ops("play").pop().unwrap();
    assert!(play["path"].as_str().unwrap().ends_with("second.wav"));
    assert!((f(&play["position"]) - at).abs() < 0.1, "{play}");
    set_song(&mut r.e, id, None);
    r.run(0.3);
    assert_eq!(r.log().last().unwrap()["op"], "stop");
    assert_eq!(r.s.pid(), None, "no song anywhere");
    r.no_step();
}

// ---- TML-17: the lights never wait for the sound --------------------------------------------------

#[test]
fn tml_17_a_helper_that_dies_gives_no_step_and_joins_again() {
    let mut r = Rig::new("dies", "die=1;ONCE");
    r.play();
    let first = r.s.pid().unwrap();
    r.run(1.3);
    assert_eq!(r.s.heard(r.now()), None, "silent");
    assert_eq!(r.s.info()["sound"], "silent");
    r.joined_again(first);
    let plays = r.ops("play");
    assert_eq!(plays.len(), 2, "{plays:?}");
    let joined = f(&plays[1]["position"]);
    assert!((1.8..6.0).contains(&joined), "where the light is: {joined}");
    assert!(r.apart().abs() < 0.02, "{}", r.apart());
    r.no_step();
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
    assert!(r.warned[0].contains("silent"), "{:?}", r.warned);
}

#[test]
fn tml_17_a_helper_that_hangs_is_restarted_and_no_tick_waits() {
    let mut r = Rig::new("hangs", "hang=1;ONCE");
    r.play();
    let first = r.s.pid().unwrap();
    r.run(1.0);
    // It reads nothing any more: what a hand on the playhead sends must not fill a pipe we wait on.
    for i in 0..2000 {
        r.e.timeline_seek(r.id, 2.0 + f64::from(i % 5), 0.0)
            .unwrap();
        let now = r.now();
        r.s.before(&mut r.e, now);
        r.e.tick(now);
        r.s.after(&r.e, now);
    }
    r.line.clear();
    r.joined_again(first);
    assert!(gone(first), "the hung one is gone");
    r.no_step();
    assert!(r.apart().abs() < 0.02, "{}", r.apart());
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
    assert!(
        r.slowest < Duration::from_millis(200), // a busy test machine; waiting would be a second
        "a tick took {:?}",
        r.slowest
    );
}

#[test]
fn tml_17_without_a_helper_the_lights_run() {
    let dir = Rig::dir("none");
    let cmd = vec![dir.join("no-such-helper").to_string_lossy().into_owned()];
    let mut r = Rig::with(dir, cmd);
    r.start_now();
    r.run(2.5);
    r.no_step();
    assert!((r.position() - 2.5).abs() < 0.1, "{}", r.position());
    assert_eq!(r.warned.len(), 1, "once, not per try: {:?}", r.warned);
    assert_eq!(r.s.info()["sound"], "silent");
}

#[test]
fn tml_17_a_helper_that_fails_before_play_is_named_at_play() {
    let dir = Rig::dir("none-later");
    let cmd = vec![dir.join("no-such-helper").to_string_lossy().into_owned()];
    let mut r = Rig::with(dir, cmd);
    r.run(1.6); // two tries; the next comes 2 s later
    assert!(r.warned.is_empty(), "nothing plays: {:?}", r.warned);
    r.start_now();
    r.run(0.2);
    assert_eq!(r.warned.len(), 1, "at once: {:?}", r.warned);
}

#[test]
fn tml_17_a_place_that_stands_still_is_a_helper_that_hangs() {
    let mut r = Rig::new("freeze", "freeze=1;ONCE");
    r.play();
    let first = r.s.pid().unwrap();
    r.joined_again(first);
    assert!(r.apart().abs() < 0.02, "{}", r.apart());
    r.no_step();
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
}

#[test]
fn tml_17_each_song_that_is_missing_is_named() {
    let mut r = Rig::new("two-missing", "");
    let first = r.e.media()[0].id;
    let m = r.e.media_add(song("second", 8.0)).unwrap();
    let other = r.e.timeline_create(None, None).unwrap();
    set_song(&mut r.e, other, Some(m));
    r.e.media_mark_missing(&[first, m]);
    r.ready();
    r.start_now();
    r.run(0.3);
    let now = r.now();
    r.e.timeline_play(other, now).unwrap();
    r.run(0.3);
    assert_eq!(r.warned.len(), 2, "{:?}", r.warned);
    assert!(r.warned[1].contains("second"), "{:?}", r.warned);
}

#[test]
fn tml_17_a_file_that_cannot_be_played_is_one_warning() {
    let mut r = Rig::new("no-file", "nofile");
    r.ready();
    r.start_now();
    r.run(1.0);
    r.e.timeline_seek(r.id, 4.0, 0.0).unwrap();
    r.line.clear();
    r.run(1.0);
    r.no_step();
    assert!((r.position() - 5.0).abs() < 0.1);
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
    assert!(r.warned[0].contains("opening"), "{:?}", r.warned);
}

#[test]
fn tml_17_a_missing_file_and_one_outside_the_folder_are_never_asked_for() {
    let mut r = Rig::new("outside", "");
    let m = r.e.media()[0].id;
    r.e.media_mark_missing(&[m]);
    r.ready();
    r.start_now();
    r.run(0.5);
    assert!(r.ops("play").is_empty());
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
    r.e.media_relink(m, "opening.wav").unwrap();
    r.run(0.3);
    assert_eq!(r.ops("play").len(), 1, "found again: it joins");
    r.e.media_relink(m, "../../etc/opening.wav").unwrap();
    r.run(0.5);
    assert_eq!(r.ops("play").len(), 1);
    r.no_step();
}

#[test]
fn tml_17_broken_lines_of_the_helper_change_nothing() {
    let mut r = Rig::new("junk", "junk");
    r.play();
    r.run(1.0);
    assert!(r.apart().abs() < 0.01);
    r.no_step();
    assert!(r.warned.is_empty(), "{:?}", r.warned);
}

// ---- TML-18: the output and the offset -------------------------------------------------------------

#[test]
fn tml_18_the_offset_moves_the_light_and_is_kept_on_this_mac() {
    let mut r = Rig::new("offset", "");
    std::fs::write(r.dir.join("state.json"), r#"{"last_show":"Kerk"}"#).unwrap();
    for bad in [-501, 501] {
        assert!(r.s.set(None, Some(bad)).is_err());
    }
    r.s.set(None, Some(200)).unwrap();
    r.play();
    r.run(1.5);
    assert!((r.apart() - 0.2).abs() < 0.01, "{}", r.apart());
    assert!(f(&r.ops("play")[0]["position"]) < -0.15, "it starts later");
    // Changed while it plays: the song moves, the light does not.
    r.s.set(None, Some(-100)).unwrap();
    r.run(1.0);
    assert!((r.apart() + 0.1).abs() < 0.01, "{}", r.apart());
    r.no_step();
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(r.dir.join("state.json")).unwrap()).unwrap();
    assert_eq!(state["sound"], json!({"output": null, "offset": -100}));
    assert_eq!(state["last_show"], "Kerk");
    let again = Sound::load(
        fake(""),
        r.dir.clone(),
        r.dir.join("state.json"),
        Instant::now(),
    );
    assert_eq!(again.info()["offset"], -100);
}

#[test]
fn tml_18_a_light_that_is_late_waits_at_the_start_and_the_song_loses_nothing() {
    let mut r = Rig::new("late", "");
    r.s.set(None, Some(-400)).unwrap();
    r.play();
    r.run(1.5);
    assert!(f(&r.ops("play")[0]["position"]).abs() < 0.001, "all of it");
    assert!((r.apart() + 0.4).abs() < 0.01, "{}", r.apart());
    let at_0 = || r.line.iter().filter(|(_, p)| *p == 0.0).map(|(t, _)| *t);
    let waited = at_0().next_back().unwrap() - at_0().next().unwrap();
    assert!((0.35..0.5).contains(&waited), "{waited} s at 0");
}

#[test]
fn tml_18_a_late_light_just_past_the_beginning_starts_the_song_once() {
    let mut r = Rig::new("late-past", "");
    r.s.set(None, Some(-200)).unwrap();
    r.e.timeline_seek(r.id, 0.03, 0.0).unwrap();
    r.play();
    r.run(1.2);
    assert_eq!(r.ops("play").len(), 1);
    assert!((r.apart() + 0.2).abs() < 0.02, "{}", r.apart());
}

#[test]
fn tml_18_a_named_output_that_goes_is_silence_and_comes_back() {
    let mut r = Rig::new("output", "out=1.5:3");
    let usb = Output {
        uid: "usb".into(),
        name: "USB Interface".into(),
    };
    r.s.set(Some(Some(usb)), None).unwrap();
    r.play();
    assert_eq!(r.ops("output").pop().unwrap()["uid"], "usb");
    r.until("silent", |r| r.s.info()["sound"] == "silent");
    let info = r.s.info();
    assert!(
        info["why"].as_str().unwrap().contains("USB Interface"),
        "{info}"
    );
    assert_eq!(info["output"]["uid"], "usb", "the choice stays");
    r.until("back", |r| r.s.info()["sound"] == "playing");
    r.run(0.5);
    assert!(r.apart().abs() < 0.02, "{}", r.apart());
    r.no_step();
    assert_eq!(r.warned.len(), 1, "{:?}", r.warned);
    let uids: Vec<Value> = (r.ops("output").iter()).map(|m| m["uid"].clone()).collect();
    let chosen = uids.iter().position(|u| *u == "usb").unwrap();
    assert!(uids[chosen..].iter().all(|u| *u == "usb"), "{uids:?}");
    // What is in a broken state file is the default, never a panic.
    std::fs::write(
        r.dir.join("state.json"),
        r#"{"sound":{"output":7,"offset":"x"}}"#,
    )
    .unwrap();
    let again = Sound::load(
        fake(""),
        r.dir.clone(),
        r.dir.join("state.json"),
        Instant::now(),
    );
    assert_eq!(
        (&again.info()["output"], &again.info()["offset"]),
        (&Value::Null, &json!(0))
    );
}

#[test]
fn tml_18_the_outputs_are_listed_when_a_client_asks() {
    let mut r = Rig::new("list", "");
    let id = r.id;
    set_song(&mut r.e, id, None);
    r.run(0.2);
    assert_eq!(r.s.pid(), None);
    assert_eq!(r.s.info()["outputs"], json!([]));
    let now = r.now();
    r.s.request(now);
    r.until("the list", |r| r.s.info()["outputs"] != json!([]));
    assert_eq!(
        r.s.info()["outputs"][1],
        json!({"uid": "usb", "name": "USB Interface"})
    );
    let now = r.now() + 10.5;
    r.s.before(&mut r.e, now);
    assert_eq!(r.s.pid(), None, "10 s after the last question");
    assert_eq!(r.s.info()["outputs"].as_array().unwrap().len(), 2);
}

#[test]
fn tml_18_an_offset_set_in_the_tick_of_a_pause_leaves_nothing_playing() {
    let mut r = Rig::new("offset-pause", "");
    r.play();
    r.s.set(None, Some(100)).unwrap();
    r.e.timeline_pause(r.id, 0.0).unwrap();
    r.run(0.4);
    assert_eq!(r.log().last().unwrap()["op"], "stop");
    assert_eq!(r.s.info()["sound"], "ready");
    // Past the song's own end by the new offset: it stops too.
    r.e.timeline_seek(r.id, 12.3, 0.0).unwrap();
    r.start_now();
    r.tick();
    r.s.set(None, Some(-400)).unwrap();
    r.run(0.4);
    assert_eq!(r.log().last().unwrap()["op"], "stop");
}

#[test]
fn tml_18_a_dragged_offset_is_not_written_at_every_step() {
    let mut r = Rig::new("offset-drag", "");
    let kept = |r: &Rig| {
        let text = std::fs::read_to_string(r.dir.join("state.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["sound"]["offset"].clone()
    };
    for ms in 1..=100 {
        r.s.set(None, Some(ms)).unwrap();
        assert_eq!(r.s.info()["offset"], ms);
    }
    assert_eq!(kept(&r), 1, "the first at once");
    r.run(1.3);
    assert_eq!(kept(&r), 100, "the last within a second");
}

#[test]
fn tml_06_the_song_fades_also_when_its_timeline_is_deleted() {
    let mut r = Rig::new("deleted", "");
    r.play();
    let pid = r.s.pid().unwrap();
    let id = r.id;
    r.e.delete_playback(id).unwrap();
    let end = r.now() + 1.5;
    while r.now() < end {
        std::thread::sleep(TICK);
        let now = r.now();
        r.s.before(&mut r.e, now);
        r.e.tick(now);
        r.s.after(&r.e, now);
    }
    assert_eq!(r.ops("stop").pop().unwrap()["fade"], 2.0);
    assert_eq!(r.s.pid(), Some(pid), "still fading");
}
