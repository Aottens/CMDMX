//! The song of a timeline, the daemon's side (TML-16, 17, 18; `specs/modules/timeline.md`).
//!
//! `cmdmx-media --sound` plays the song; this file starts it, talks to it and follows it. Each tick
//! the main loop calls `before(&mut engine, now)`, then `engine.tick(now)`, then `after(&engine, now)`.
//! None of them waits for anything: the process is started, written to, read from and reaped on
//! threads of its own, and the tick only sends on and reads from channels (TML-17). A helper that
//! dies, hangs or never starts leaves the lights running on their own clock; it is started again
//! after `media::backoff(n)` seconds (ZON-13), and one warning says what is silent.
//!
//! # The light follows the sound (TML-16)
//!
//! One position `pos`, the light's, moves each tick by `dt * (1 + corr)`; `corr` pulls it towards
//! the sound card's own clock by at most 10 %, so the light never steps. It is handed to the core as
//! the timeline's reading (`Reading`) while the same timeline with the same song goes on. Whatever
//! else happens (a seek, Loop's round, another song, a Release and Play between two ticks) is a new
//! start: a `play` at the light's position. Light = sound + offset (TML-18): the position sent for
//! the sound is `pos - offset`.
//!
//! # The protocol of `cmdmx-media --sound`
//!
//! Starts, reads JSON lines on stdin, prints JSON lines on stdout (flushed per line), exits when
//! stdin closes or stdout breaks. Every time `at` is in whole nanoseconds of the machine's uptime
//! clock (`CLOCK_UPTIME_RAW`, what `mach_absolute_time` counts), the same for both processes. A
//! `position` is in seconds of the file, and always what a listener HEARS at that moment: the
//! output's latency (`presentationLatency`) is counted in.
//!
//! stdin:
//! - `{"op":"output","uid":null}`: play on the system's default output and follow it when the user
//!   picks another; `"uid":"…"`: on that Core Audio device and no other, ever. Sent first; may be
//!   sent again at any time, also with the same value (then nothing happens).
//! - `{"op":"play","seq":N,"path":"/abs/file","position":S,"at":T}`: at time T position S is to be
//!   heard. Replaces what the last `play` started (that one goes in 10 ms, without a click). It
//!   starts as soon as it can, at the position that belongs to the moment it starts, so it is in
//!   step from its first sample. S < 0: it starts later, with the first sample. A start from the
//!   beginning (S < 0.05) that comes less than 0.5 s late begins with the first sample all the
//!   same: nothing of the start is lost. At or past the end of the file: state `ended`.
//! - `{"op":"stop","seq":N,"fade":F}`: what plays goes to silence in F seconds (0: in 10 ms), then
//!   it is gone. A `play` that follows starts at once beside what is still fading.
//!
//! stdout:
//! - `{"outputs":[{"uid":"…","name":"…"}]}`: devices with output channels, at the start and
//!   whenever the list changes.
//! - `{"seq":N,"state":"…","position":S,"at":T,"why":"…"}`: ten times a second as long as the
//!   helper lives, and at once when `state` changes. `seq`: the last `play` or `stop` taken up (0:
//!   none yet). `position` and `at` only with `playing`, `why` only with `no_file` and `no_output`.
//!   States:
//!   - `idle`: the output is ready and nothing plays (also after the output changed or came back:
//!     the player lost its song, and the daemon sends `play` again);
//!   - `starting`: a `play` was taken up and nothing is heard yet;
//!   - `playing`; `ended` (the file is over);
//!   - `no_output`: the chosen device is not there, or there is none at all, or it cannot be
//!     started;
//!   - `no_file`: the file cannot be opened or played.
//!
//! The daemon ignores a line that is broken, not finite, out of range or too long.

use cmdmx_core::engine::Engine;
use cmdmx_core::playback::PlaybackId;
use cmdmx_core::timeline::Reading;
use cmdmx_core::zone::{Media, MediaId};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A line of the helper is at most this long; the rest of a longer one is thrown away.
const MAX_LINE: u64 = 64 * 1024;
const MAX_OUTPUTS: usize = 64;
const MAX_TEXT: usize = 256;
/// TML-18: the offset, in ms, either way.
const MAX_OFFSET: i32 = 500;
/// A helper that has not printed for this long after its first line hangs; before its first line it has longer.
const QUIET: f64 = 1.0;
const SLOW: f64 = 10.0;
/// One whose song stands still for this long while it says `playing` hangs too.
const FROZEN: f64 = 2.0;
/// A client's question keeps the helper this long.
const ASKED: f64 = 10.0;
/// A helper that ran this long counts as healthy: the backoff starts over (ZON-13).
const HEALTHY: f64 = 30.0;
/// The light is this far from the sound before the sound is started again, at most every 2 s.
const FAR: f64 = 0.5;
const REJOIN: f64 = 2.0;
/// The light follows the sound at most this much faster or slower.
const PULL: f64 = 0.1;

/// What the reaper does with the child: let it be, close it in a second, kill it now.
const RUN: u8 = 0;
const STOP: u8 = 1;
const KILL: u8 = 2;

/// Nanoseconds of the machine's uptime clock; the clock of every `at` and `position` pair.
pub fn host_ns() -> u64 {
    #[cfg(target_os = "macos")]
    const CLOCK: libc::clockid_t = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_os = "macos"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid timespec that lives through the call.
    unsafe { libc::clock_gettime(CLOCK, &mut t) };
    (t.tv_sec as u64)
        .saturating_mul(1_000_000_000)
        .saturating_add(t.tv_nsec as u64)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Output {
    pub uid: String,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Starting,
    Playing,
    Ended,
    NoOutput,
    NoFile,
}

struct Report {
    seq: u64,
    state: State,
    position: f64,
    at: u64,
}

enum Event {
    Started(u32),
    Failed(String),
    Exited,
    Outputs(Vec<Output>),
    Report(Report),
}

/// An event with the number of the helper it came from, so that nothing of an older one counts.
struct Msg {
    gen: u64,
    event: Event,
}

/// What a `playing` report said: `position` of the file was heard at `at` (host ns).
struct Heard {
    position: f64,
    at: u64,
}

/// One running helper, as the tick knows it.
struct Helper {
    gen: u64,
    lines: SyncSender<String>,
    ctl: Arc<AtomicU8>,
    pid: Option<u32>,
    born: f64,
    /// When it last printed a line; none before its first.
    last: Option<f64>,
    /// It has reported its state.
    ready: bool,
    /// The newest `seq` we sent, and since when it is not taken up.
    sent: u64,
    unconfirmed: Option<f64>,
    /// Since when it reports `starting` for our `seq`.
    starting: Option<f64>,
    heard: Option<Heard>,
}

impl Helper {
    /// Never waits: a full pipe (a helper that reads nothing) drops the line.
    fn send(&mut self, line: &Value) {
        drop(self.lines.try_send(format!("{line}\n")));
    }
}

impl Drop for Helper {
    /// A helper we let go of while it still runs is killed; `STOP` (set first) lets it close by itself.
    fn drop(&mut self) {
        let _ = self
            .ctl
            .compare_exchange(RUN, KILL, Ordering::Relaxed, Ordering::Relaxed);
    }
}

/// The song and the timeline the light follows now, and where it was after the last tick.
struct Seen {
    id: PlaybackId,
    media: MediaId,
    file: String,
    position: f64,
}

pub struct Sound {
    cmd: Vec<String>,
    dir: PathBuf,
    state_file: PathBuf,
    /// The host clock when `now` was 0.
    host0: u64,
    output: Option<Output>,
    offset: i32,
    outputs: Vec<Output>,
    tx: SyncSender<Msg>,
    rx: Receiver<Msg>,
    gen: u64,
    helper: Option<Helper>,
    failures: u32,
    retry_at: f64,
    asked_until: f64,
    /// Some timeline has a song.
    wanted: bool,
    /// The timeline whose song is asked for, and the last `seq` sent.
    sounding: Option<PlaybackId>,
    seq: u64,
    seen: Option<Seen>,
    /// The position handed to the core this tick; none when it ran its own clock.
    given: Option<f64>,
    /// The light's position, which may be below 0 while the light waits for a late sound.
    pos: f64,
    last_now: f64,
    rejoined: f64,
    /// The offset changed: the song is asked for again, at the light.
    again: bool,
    /// The settings wait to be written, and when the last write was.
    dirty: bool,
    written: f64,
    /// The song that should sound now.
    expect: Option<MediaId>,
    /// What is silent: (it is the output, why).
    problem: Option<(bool, String)>,
    /// What the last warning was about (the output or not, the song), until a song sounds.
    warned: Option<(bool, MediaId)>,
    warnings: Vec<String>,
}

/// A plain file name, never a path out of the media folder.
fn plain(file: &str) -> bool {
    Path::new(file).file_name() == Some(file.as_ref())
}

fn text(v: Option<&Value>) -> Option<String> {
    v?.as_str()
        .filter(|s| s.len() <= MAX_TEXT)
        .map(str::to_string)
}

fn output_of(v: &Value) -> Option<Output> {
    Some(Output {
        uid: text(v.get("uid"))?,
        name: text(v.get("name"))?,
    })
}

/// The output and the offset kept in `state.json`; anything broken is the default.
fn kept(path: &Path) -> (Option<Output>, i32) {
    let state = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("sound").cloned());
    let output = state
        .as_ref()
        .and_then(|s| s.get("output"))
        .and_then(output_of);
    let offset = (state.as_ref().and_then(|s| s.get("offset")))
        .and_then(Value::as_i64)
        .and_then(|o| i32::try_from(o).ok())
        .filter(|o| (-MAX_OFFSET..=MAX_OFFSET).contains(o));
    (output, offset.unwrap_or(0))
}

/// One line of the helper; none for what is broken, not finite or out of range.
fn parse(line: &[u8]) -> Option<Event> {
    let v: Value = serde_json::from_slice(line).ok()?;
    if let Some(list) = v.get("outputs").and_then(Value::as_array) {
        let outputs = list.iter().take(MAX_OUTPUTS).filter_map(output_of);
        return Some(Event::Outputs(outputs.collect()));
    }
    let seq = v.get("seq")?.as_u64()?;
    let state = match v.get("state")?.as_str()? {
        "idle" => State::Idle,
        "starting" => State::Starting,
        "playing" => State::Playing,
        "ended" => State::Ended,
        "no_output" => State::NoOutput,
        "no_file" => State::NoFile,
        _ => return None,
    };
    let (mut position, mut at) = (0.0, 0);
    if state == State::Playing {
        position = v.get("position")?.as_f64()?;
        at = v.get("at")?.as_u64()?;
        if !(0.0..=1e7).contains(&position) || !(1..1 << 62).contains(&at) {
            return None;
        }
    }
    Some(Event::Report(Report {
        seq,
        state,
        position,
        at,
    }))
}

/// The helper's stdout, a line at a time; ends with the pipe. A report is dropped when the tick
/// does not keep up; it never waits for ever.
fn read_lines(stdout: ChildStdout, gen: u64, tx: &SyncSender<Msg>) {
    let mut input = BufReader::new(stdout);
    let mut line = Vec::new();
    loop {
        line.clear();
        let mut long = false;
        loop {
            let read = (&mut input).take(MAX_LINE).read_until(b'\n', &mut line);
            if !matches!(read, Ok(n) if n > 0) {
                return;
            }
            if line.ends_with(b"\n") {
                break;
            }
            line.clear();
            long = true;
        }
        match parse(&line).filter(|_| !long) {
            Some(event @ Event::Report(_)) => drop(tx.try_send(Msg { gen, event })),
            Some(event) => drop(tx.send(Msg { gen, event })),
            None => {}
        }
    }
}

/// Starts the helper and reaps it, on its own thread (TML-17): the tick never starts a process. The
/// helper is killed at once when `ctl` says `KILL`, and a second after `STOP`.
fn launch(
    cmd: Vec<String>,
    gen: u64,
    tx: SyncSender<Msg>,
    lines: Receiver<String>,
    ctl: Arc<AtomicU8>,
) {
    let send = |event| drop(tx.send(Msg { gen, event }));
    let Some((program, args)) = cmd.split_first() else {
        return send(Event::Failed("there is no command".into()));
    };
    let child = Command::new(program)
        .args(args)
        .arg("--sound")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return send(Event::Failed(e.to_string())),
    };
    send(Event::Started(child.id()));
    if let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) {
        // The writer ends with the sender (stdin closes, the helper exits) or with a broken pipe.
        let writer = std::thread::Builder::new().spawn(move || {
            for line in lines {
                if stdin.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
        });
        let reader_tx = tx.clone();
        let reader = std::thread::Builder::new().spawn(move || read_lines(stdout, gen, &reader_tx));
        if writer.is_err() || reader.is_err() {
            drop(child.kill());
        }
    } else {
        drop(child.kill());
    }
    let mut closing = None;
    while matches!(child.try_wait(), Ok(None)) {
        match ctl.load(Ordering::Relaxed) {
            KILL => drop(child.kill()),
            STOP if closing.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(1) => {
                drop(child.kill());
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    send(Event::Exited);
}

/// The song of the timeline `id`, ok or not.
fn song_of(e: &Engine, id: PlaybackId) -> Option<&Media> {
    let song = e.playback(id)?.timeline.as_ref()?.song?;
    e.media().iter().find(|m| m.id == song)
}

/// How long a Release of this timeline fades what plays (TML-06): its own time, else the general one.
fn release_time(e: &Engine, id: PlaybackId) -> f64 {
    let own = e.playback(id).and_then(|p| p.release_time);
    f64::from(own.unwrap_or(e.settings().release_time))
}

impl Sound {
    /// Nothing starts until a timeline has a song or a client asks. `started` is the tick's clock.
    pub fn load(cmd: Vec<String>, dir: PathBuf, state_file: PathBuf, started: Instant) -> Sound {
        let (tx, rx) = mpsc::sync_channel(256);
        let (output, offset) = kept(&state_file);
        let since = u64::try_from(started.elapsed().as_nanos()).unwrap_or(0);
        Sound {
            cmd,
            dir,
            state_file,
            host0: host_ns().saturating_sub(since),
            output,
            offset,
            outputs: Vec::new(),
            tx,
            rx,
            gen: 0,
            helper: None,
            failures: 0,
            retry_at: 0.0,
            asked_until: 0.0,
            wanted: false,
            sounding: None,
            seq: 0,
            seen: None,
            given: None,
            pos: 0.0,
            last_now: 0.0,
            rejoined: f64::NEG_INFINITY,
            again: false,
            dirty: false,
            written: f64::NEG_INFINITY,
            expect: None,
            problem: None,
            warned: None,
            warnings: Vec::new(),
        }
    }

    /// Host nanoseconds of the tick time `now`.
    fn host_at(&self, now: f64) -> u64 {
        self.host0.saturating_add((now.max(0.0) * 1e9) as u64)
    }

    /// Seconds since the moment of a report; below 0 when it is still to be heard.
    fn age(&self, heard: &Heard, now: f64) -> f64 {
        (self.host_at(now) as f64 - heard.at as f64) / 1e9
    }

    /// TML-16: where the song is now by the last report; none while nothing is heard.
    pub fn heard(&self, now: f64) -> Option<f64> {
        let heard = self.helper.as_ref()?.heard.as_ref()?;
        let age = self.age(heard, now);
        (age < QUIET).then_some(heard.position + age)
    }

    /// Where the light should be by the sound.
    fn target(&self, now: f64) -> Option<f64> {
        Some(self.heard(now)? + f64::from(self.offset) / 1000.0)
    }

    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// Before `Engine::tick`: the helper's news, the helper itself, and the clock of the song as the
    /// timeline's reading, when the same timeline with the same song goes on from where it was.
    pub fn before(&mut self, e: &mut Engine, now: f64) {
        self.drain(now);
        self.supervise(e, now);
        self.keep(now);
        let dt = (now - self.last_now).max(0.0);
        self.last_now = now;
        let goes_on = self.seen.as_ref().is_some_and(|s| {
            e.running_timeline() == Some(s.id)
                && (e.timeline_live(s.id)).is_some_and(|l| l.running && l.position == s.position)
                && song_of(e, s.id).is_some_and(|m| m.id == s.media && m.file == s.file)
        });
        self.given = None;
        if goes_on {
            // The light waiting below 0 is not seen: it is lined up with the sound at once, so that the
            // wait is as long as the song needs. Otherwise the light is compared with the sound at
            // `now` (where it would be without a pull) and follows it by at most 10 %.
            let target = self.target(now);
            self.pos = match target.filter(|t| *t < 0.0 && self.pos + dt < 0.0) {
                Some(t) => t,
                None => {
                    let corr = target.map_or(0.0, |t| (t - self.pos - dt).clamp(-PULL, PULL));
                    self.pos + dt * (1.0 + corr)
                }
            };
            self.given = Some(self.pos.max(0.0));
        }
        let reading = self.given.map(|position| Reading {
            position,
            running: true,
            song: true,
        });
        e.timeline_reading(reading);
    }

    /// After `Engine::tick`: whether the song goes on or begins (again), and what to ask of the helper.
    pub fn after(&mut self, e: &Engine, now: f64) {
        let on = e.running_timeline();
        let live = on.and_then(|id| e.timeline_live(id)).filter(|l| l.running);
        let want = (on.zip(live)).and_then(|(id, l)| Some((id, l.position, song_of(e, id)?)));
        let Some((id, position, m)) = want else {
            return self.nothing(e, now);
        };
        self.expect = Some(m.id);
        if e.media_missing(m.id) || !plain(&m.file) {
            // Never asked for; the light goes on.
            self.seen = None;
            if self.sounding.is_some() {
                self.stop(0.0, now);
            }
            self.problem.get_or_insert((
                false,
                "the file is missing or not in the media folder".into(),
            ));
            return self.speak(e);
        }
        let off = f64::from(self.offset) / 1000.0;
        // The core waits where it is for a reading a little behind it (a late light, TML-18).
        let waits = (self.given.zip(self.seen.as_ref()))
            .is_some_and(|(g, s)| g < position && s.position == position);
        if self.given == Some(position) || waits {
            if let Some(s) = &mut self.seen {
                s.position = position;
            }
        } else {
            // A start: the first, a jump, Loop's round, another song, a Release and Play between
            // two ticks. With a late sound the light waits at 0 so that the song starts whole.
            self.pos = if position < 0.05 && off < 0.0 {
                off
            } else {
                position
            };
            self.seen = Some(Seen {
                id,
                media: m.id,
                file: m.file.clone(),
                position,
            });
            match self.sounding {
                Some(old) if old != id => self.stop(release_time(e, old), now),
                Some(_) if self.pos - off >= m.duration => self.stop(0.0, now),
                _ => {}
            }
            self.sounding = None;
        }
        // The sound is far from the light: ask for it again, at the light's position.
        let far = self.target(now).is_some_and(|t| (t - self.pos).abs() > FAR);
        if far && self.sounding.is_some() && now - self.rejoined >= REJOIN {
            (self.again, self.rejoined) = (true, now);
        }
        if std::mem::take(&mut self.again) && self.sounding.is_some() {
            if self.pos - off >= m.duration {
                self.stop(0.0, now);
            }
            self.sounding = None;
        }
        // Past the song's own end there is nothing to ask for; the light goes on.
        if self.sounding.is_none() && self.pos - off < m.duration {
            self.play(id, m, self.pos - off, now);
        }
        self.speak(e);
    }

    /// Nothing should sound: stop what does, as a Release fades it and as a pause does not.
    fn nothing(&mut self, e: &Engine, now: f64) {
        (self.seen, self.expect, self.again) = (None, None, false);
        // A helper that is not there stays a problem: the next Play names it at once.
        if self.helper.is_some() && self.problem.as_ref().is_some_and(|p| !p.0) {
            self.problem = None;
        }
        let Some(old) = self.sounding else { return };
        let on = e.running_timeline() == Some(old);
        let at_end = (e.playback(old).and_then(|p| p.timeline.as_ref()))
            .zip(e.timeline_live(old))
            .is_some_and(|(t, l)| l.position >= f64::from(t.length) / 1000.0 - 1e-9);
        let left = (self.heard(now))
            .zip(song_of(e, old))
            .map(|(h, m)| m.duration - h);
        // A Hold with the end of the song in sight lets it end by itself.
        if on && at_end && left.is_some_and(|l| l < 1.0) {
            return;
        }
        let fade = if on { 0.0 } else { release_time(e, old) };
        self.stop(fade, now);
    }

    /// One warning per problem, once something should sound; again only after the song sounded.
    fn speak(&mut self, e: &Engine) {
        let (Some((output, why)), Some(id)) = (&self.problem, self.expect) else {
            return;
        };
        if self.warned == Some((*output, id)) {
            return;
        }
        let Some(m) = e.media().iter().find(|m| m.id == id) else {
            return;
        };
        let what = if *output { self.output_name() } else { &m.name };
        let warning = format!("\"{what}\" is silent: {why}; the light goes on");
        self.warned = Some((*output, id));
        self.warnings.push(warning);
    }

    fn output_name(&self) -> &str {
        self.output
            .as_ref()
            .map_or("The default output", |o| o.name.as_str())
    }

    fn play(&mut self, id: PlaybackId, m: &Media, position: f64, now: f64) {
        if self.helper.is_none() {
            return;
        }
        self.seq += 1;
        let path = self.dir.join(&m.file);
        let at = self.host_at(now);
        let line = json!({"op": "play", "seq": self.seq, "path": path.to_string_lossy(),
            "position": position, "at": at});
        self.tell(&line, now);
        self.sounding = Some(id);
    }

    fn stop(&mut self, fade: f64, now: f64) {
        if self.helper.is_some() {
            self.seq += 1;
            self.tell(&json!({"op": "stop", "seq": self.seq, "fade": fade}), now);
            // It fades to the end also when no timeline has a song any more.
            self.asked_until = self.asked_until.max(now + fade + 0.1);
        }
        self.sounding = None;
    }

    /// Sends a `play` or `stop`, whose `seq` the helper must take up.
    fn tell(&mut self, line: &Value, now: f64) {
        if let Some(h) = &mut self.helper {
            h.send(line);
            h.sent = self.seq;
            h.unconfirmed.get_or_insert(now);
            h.heard = None;
        }
    }

    fn send_output(&mut self) {
        let line = json!({"op": "output", "uid": self.output.as_ref().map(|o| &o.uid)});
        if let Some(h) = &mut self.helper {
            h.send(&line);
        }
    }

    /// The helper's news, which reaches the tick through a channel.
    fn drain(&mut self, now: f64) {
        while let Ok(m) = self.rx.try_recv() {
            if self.helper.as_ref().map(|h| h.gen) != Some(m.gen) {
                continue;
            }
            match m.event {
                Event::Started(pid) => self.helper.iter_mut().for_each(|h| h.pid = Some(pid)),
                Event::Failed(why) => {
                    self.fail(now, format!("the sound helper cannot start: {why}"))
                }
                Event::Exited => self.fail(now, "the sound helper stopped".into()),
                Event::Outputs(list) => {
                    self.outputs = list;
                    self.helper.iter_mut().for_each(|h| h.last = Some(now));
                }
                Event::Report(r) => self.report(now, &r),
            }
        }
    }

    fn report(&mut self, now: f64, r: &Report) {
        let ours = r.seq == self.seq && self.sounding.is_some();
        let Some(h) = &mut self.helper else { return };
        (h.last, h.ready) = (Some(now), true);
        if r.seq >= h.sent {
            h.unconfirmed = None;
        }
        let starting = r.state == State::Starting && ours;
        h.starting = if starting {
            h.starting.or(Some(now))
        } else {
            None
        };
        h.heard = (r.state == State::Playing && ours).then_some(Heard {
            position: r.position,
            at: r.at,
        });
        if r.state != State::NoOutput && self.problem.as_ref().is_some_and(|p| p.0) {
            self.problem = None;
        }
        match r.state {
            State::Playing if ours => (self.problem, self.warned) = (None, None),
            // The output came back and the player lost its song: ask again, at the light.
            State::Idle if ours => self.sounding = None,
            State::NoOutput => self.problem = Some((true, "the device is not there".into())),
            State::NoFile if ours => {
                self.problem = Some((false, "the file cannot be played".into()))
            }
            _ => {}
        }
    }

    /// The helper runs while a timeline has a song, while something plays and for 10 s after a
    /// client asked; it is started again after the backoff, and restarted when it hangs.
    fn supervise(&mut self, e: &Engine, now: f64) {
        self.wanted = e
            .playbacks()
            .any(|p| p.timeline.as_ref().is_some_and(|t| t.song.is_some()));
        if !(self.wanted || self.sounding.is_some() || now < self.asked_until) {
            if let Some(h) = self.helper.take() {
                // Stdin closes and the helper goes; the reaper kills it if it does not within a second.
                h.ctl.store(STOP, Ordering::Relaxed);
            }
            (self.sounding, self.problem) = (None, None);
            return;
        }
        let Some(h) = &self.helper else {
            if now >= self.retry_at {
                self.start(now);
            }
            return;
        };
        let quiet = h.last.map_or(now - h.born > SLOW, |l| now - l > QUIET);
        let stuck = (h.unconfirmed.or(h.starting)).is_some_and(|s| now - s > SLOW);
        let frozen = (h.heard.as_ref()).is_some_and(|x| self.age(x, now) > FROZEN);
        if quiet || stuck || frozen {
            self.fail(now, "the sound helper does not answer".into());
        }
    }

    fn start(&mut self, now: f64) {
        self.gen += 1;
        let (lines, rx) = mpsc::sync_channel(64);
        let ctl = Arc::new(AtomicU8::new(RUN));
        let (cmd, tx, gen, c) = (
            self.cmd.clone(),
            self.tx.clone(),
            self.gen,
            Arc::clone(&ctl),
        );
        self.problem = None;
        let thread = std::thread::Builder::new()
            .name("sound-helper".into())
            .spawn(move || launch(cmd, gen, tx, rx, c));
        if let Err(e) = thread {
            return self.fail(now, format!("the sound helper cannot start: {e}"));
        }
        self.helper = Some(Helper {
            gen,
            lines,
            ctl,
            pid: None,
            born: now,
            last: None,
            ready: false,
            sent: 0,
            unconfirmed: None,
            starting: None,
            heard: None,
        });
        self.sounding = None;
        self.send_output();
    }

    /// The helper died, hung or could not start: it is let go of and started again after the
    /// backoff, one more second each time up to 30 (ZON-13). The light goes on.
    fn fail(&mut self, now: f64, why: String) {
        if self.helper.take().is_some_and(|h| now - h.born >= HEALTHY) {
            self.failures = 0;
        }
        self.sounding = None;
        self.retry_at = now + crate::media::backoff(self.failures);
        self.failures += 1;
        self.problem = Some((false, why));
    }
}

impl Sound {
    #[cfg(test)]
    pub fn pid(&self) -> Option<u32> {
        self.helper.as_ref().and_then(|h| h.pid)
    }

    /// TML-18: a client wants the list of outputs: the helper runs for 10 s.
    pub fn request(&mut self, now: f64) {
        self.asked_until = now + ASKED;
    }

    /// TML-18: the output (`Some(None)` is the default one) and the offset in ms, kept in
    /// `state.json`. A changed offset moves the song, not the light.
    pub fn set(
        &mut self,
        output: Option<Option<Output>>,
        offset: Option<i32>,
    ) -> Result<(), String> {
        if let Some(o) = offset.filter(|o| !(-MAX_OFFSET..=MAX_OFFSET).contains(o)) {
            return Err(format!(
                "The offset is {} to {MAX_OFFSET} ms, not {o}",
                -MAX_OFFSET
            ));
        }
        let output = output.unwrap_or_else(|| self.output.clone());
        if output
            .as_ref()
            .is_some_and(|o| o.uid.len() > MAX_TEXT || o.name.len() > MAX_TEXT)
        {
            return Err("That output is not one of the list".into());
        }
        let offset = offset.unwrap_or(self.offset);
        let output_changed = output != self.output;
        self.output = output;
        if output_changed {
            self.send_output();
        }
        if offset != self.offset {
            // The song is asked for again at the light's position, which stays.
            (self.offset, self.again) = (offset, true);
            self.helper.iter_mut().for_each(|h| h.heard = None);
        }
        self.dirty = true;
        self.keep(self.last_now);
        Ok(())
    }

    /// Writes the settings, at most once a second: a dragged offset must not hold up the tick.
    // ponytail: a tiny write on the tick, as `last_show` is.
    fn keep(&mut self, now: f64) {
        if !self.dirty || now - self.written < 1.0 {
            return;
        }
        (self.dirty, self.written) = (false, now);
        let value = json!({"output": self.output, "offset": self.offset});
        if let Err(e) = crate::shows::update_state(&self.state_file, "sound", value) {
            (self.warnings).push(format!("Cannot keep the sound settings: {e}"));
        }
    }

    /// TML-18: `{output, offset, outputs, sound, why}`; `sound` is `off`, `starting`, `ready`,
    /// `playing` or `silent`, and `why` says what is silent.
    pub fn info(&self) -> Value {
        let sound = match (&self.problem, &self.helper) {
            (Some(_), _) => "silent",
            (None, None) if self.wanted => "starting",
            (None, None) => "off",
            (None, Some(h)) if h.heard.is_some() => "playing",
            (None, Some(h)) if h.ready => "ready",
            (None, Some(_)) => "starting",
        };
        let why = self.problem.as_ref().map(|(output, why)| {
            if *output {
                format!("{}: {why}", self.output_name())
            } else {
                why.clone()
            }
        });
        json!({"output": self.output, "offset": self.offset, "outputs": self.outputs,
            "sound": sound, "why": why})
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "sound_tests.rs"]
mod tests;
