//! ZON-12, 13 (ZNB-04, `specs/modules/zones.md`): the media library on disk and the media helper.
//!
//! The daemon is the only one to talk to `cmdmx-media` (Swift, AVFoundation, in the app bundle).
//! It starts the helper when the show first wants a video or an NDI source (`Engine::zone_videos`,
//! `Engine::zone_ndi`) and stops it when none is left, asks it for one stream per such layer and
//! copies each stream's newest frame into the core (`Engine::zone_video_frame`). If the helper exits, hangs (no new frame for 2 s on
//! a stream that is open and not failed) or writes a malformed frame, the layers keep their last
//! frame, one warning is logged for the failure, and the helper is started again after
//! `backoff(n)` seconds: 1, 2, 4 … 30. The count goes back to 0 once a helper has run 30 s.
//!
//! # The helper's protocol
//!
//! - `cmdmx-media --probe <path>`: prints one JSON line `{"width", "height", "duration", "fps",
//!   "codec"}` (codec `h264`, `hevc` or `prores`, else what the file has) and exits 0; or a message
//!   on stderr and exits non-zero.
//! - `cmdmx-media --probe-sound <path>` (TML-15): prints one JSON line `{"duration", "codec"}` (the
//!   length in seconds, the codec such as `lpcm`, `mp3`, `aac`, `flac`) and exits 0; or a message
//!   on stderr and exits non-zero. The daemon waits at most 60 s for it, then kills it.
//! - `cmdmx-media --waveform <path>` (TML-19): prints one JSON line `{"per_second", "peaks"}`: the
//!   peaks of a sound file, one byte each (0..255, the loudest sample of any channel), as base64, at
//!   most 100 a second and 120,000 in all. The daemon waits at most 120 s for it, then kills it.
//! - `cmdmx-media`: reads JSON lines on stdin and exits when stdin closes:
//!   - `{"op":"open","stream":N,"ring":"/abs/path","source":{"kind":"file","path":"/abs"},
//!     "max_side":256}`; `source.kind` is `file` or `ndi` (`{"kind":"ndi","name":…}`, ZON-14).
//!   - `{"op":"close","stream":N}`.
//! - `cmdmx-media --ndi-find`: prints `{"available":bool,"sources":[names]}` once a second until
//!   killed; `available` false (no NDI runtime) is printed once and the helper exits. The daemon's
//!   [`NdiFinder`] runs it while a client asked in the last 10 s.
//!
//! # The ring (one file per stream, created and sized by the daemon, mapped by both)
//!
//! Little-endian. Header, 64 bytes: `magic` u32 at 0 = 0x47524D43 ("CMRG"), `version` u32 at 4 =
//! 1, `slots` u32 at 8 = 3, `slot_bytes` u32 at 12 = 256·256·4, `want` f64 at 16 (the position in
//! seconds the daemon wants now, written every tick, video only), `status` u32 at 24 (the helper's:
//! 0 fine, 1 the source cannot be opened, 2 an NDI source that sends nothing: the helper then
//! writes a 1 x 1 transparent frame every 0.5 s, so a silent stream is no hang). Then `slots` slots, slot *i* at 64 + *i*·(32 + `slot_bytes`):
//! `seq` u64 at 0 (0 while written), `width` u32 at 8, `height` u32 at 12, `position` f64 at 16,
//! `len` u32 at 24, pixels at 32: `len` bytes of 8-bit RGBA, rows top first (the top is the back
//! of the zone). The helper writes into the slot after its last one: `seq` = 0, the fields and
//! pixels, then `seq` = its next number (1, 2, 3 … over all slots). It writes at most 30 frames a
//! second and at least one every 0.5 s while a stream is open (the same picture again when nothing
//! changed). The daemon reads the slot with the highest `seq`, copies it, and keeps the copy only
//! if `seq` is unchanged after the copy. A frame with a side of 0 or over 256 or a `len` other than
//! width·height·4 is malformed.
//!
//! # The library
//!
//! `import` copies a MOV, MP4 or M4V file of at most 2 GB with a codec of H.264, HEVC or ProRes
//! (probed by the helper) into the media folder (`~/Documents/CMDMX/Media`, `<show-dir>/Media`
//! with `--show-dir`) and returns its `Media` (id 0, the core gives one): the name is the file's
//! stem, `file` the copy's name in the folder (`clip.mov`, or `clip-2.mov` when a different file of
//! that name is there; the same bytes reuse the file), `sha256` lowercase hex. `relink` checks a
//! file's hash against the media's and copies it into the folder as `media.file`. Both run on a
//! worker thread: a 2 GB copy never holds up the tick.

use crate::images;
use cmdmx_core::engine::Engine;
use cmdmx_core::zone::{Frame, Media, MediaId, MediaKind, FRAME_MAX_SIDE};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{fence, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MAGIC: u32 = 0x4752_4D43;
const SLOTS: usize = 3;
const SLOT_BYTES: usize = (FRAME_MAX_SIDE * FRAME_MAX_SIDE * 4) as usize;
const SLOT_STRIDE: usize = 32 + SLOT_BYTES;
const RING_BYTES: usize = 64 + SLOTS * SLOT_STRIDE;
/// A stream with no new frame for this long (status fine) is a hang.
const HANG_SECS: f64 = 2.0;
/// A helper that ran this long counts as healthy: the backoff starts over.
const HEALTHY_SECS: f64 = 30.0;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// TML-15: the largest sound file.
const MAX_SOUND_BYTES: u64 = 500 * 1024 * 1024;
/// TML-15: how long a sound's probe may take; a helper that hangs on a hostile file is killed.
const SOUND_PROBE_SECS: u64 = 60;

/// ZON-13: seconds to wait before start number `failures + 1`: 1, 2, 4 … 30.
pub fn backoff(failures: u32) -> f64 {
    f64::from(1u32 << failures.min(5)).min(30.0)
}

/// One stream's ring file, mapped read/write; unmapped and deleted on drop.
struct Ring {
    ptr: *mut u8,
    path: PathBuf,
}

impl Ring {
    fn create(path: &Path) -> std::io::Result<Ring> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        file.set_len(RING_BYTES as u64)?;
        // SAFETY: a fresh shared mapping of a file we just sized to RING_BYTES; the result is
        // checked before use and the mapping outlives the file handle.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                RING_BYTES,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            drop(std::fs::remove_file(path));
            return Err(std::io::Error::last_os_error());
        }
        let ring = Ring {
            ptr: ptr.cast(),
            path: path.to_path_buf(),
        };
        ring.put(0, MAGIC);
        ring.put(4, 1u32);
        ring.put(8, SLOTS as u32);
        ring.put(12, SLOT_BYTES as u32);
        ring.put(16, 0.0f64);
        Ok(ring)
    }

    fn in_bounds<T>(off: usize) -> bool {
        off.checked_rem(std::mem::align_of::<T>()) == Some(0)
            && off
                .checked_add(std::mem::size_of::<T>())
                .is_some_and(|e| e <= RING_BYTES)
    }

    fn get<T: Copy + Default>(&self, off: usize) -> T {
        if !Self::in_bounds::<T>(off) {
            return T::default();
        }
        // SAFETY: in bounds of the live mapping and aligned for T; volatile because the helper
        // process writes the same memory.
        unsafe { std::ptr::read_volatile(self.ptr.add(off).cast::<T>()) }
    }

    fn put<T: Copy>(&self, off: usize, v: T) {
        if Self::in_bounds::<T>(off) {
            // SAFETY: as `get`.
            unsafe { std::ptr::write_volatile(self.ptr.add(off).cast::<T>(), v) }
        }
    }

    fn seq(&self, slot: usize) -> u64 {
        let off = 64 + slot * SLOT_STRIDE;
        if !Self::in_bounds::<u64>(off) {
            return 0;
        }
        // SAFETY: in bounds, 8-aligned (the mapping is page-aligned, the stride a multiple of 8).
        unsafe { AtomicU64::from_ptr(self.ptr.add(off).cast::<u64>()) }.load(Ordering::Acquire)
    }

    /// Copies `len` bytes at `off` into `buf` (reused); false when out of bounds.
    fn copy_out(&self, off: usize, len: usize, buf: &mut Vec<u8>) -> bool {
        if off.checked_add(len).is_none_or(|e| e > RING_BYTES) {
            return false;
        }
        buf.clear();
        buf.reserve(len);
        // SAFETY: the source range is inside the mapping (checked), the destination has room for
        // `len` bytes after `reserve`, and u8 has no invalid values.
        unsafe {
            std::ptr::copy_nonoverlapping(self.ptr.add(off), buf.as_mut_ptr(), len);
            buf.set_len(len);
        }
        true
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        // SAFETY: the pointer and length are those mmap returned and nothing uses them after this.
        unsafe { libc::munmap(self.ptr.cast(), RING_BYTES) };
        drop(std::fs::remove_file(&self.path));
    }
}

/// One stream's identity: zone, layer, the medium (`None`: an NDI source) and the file or source.
type Key = (u32, usize, Option<u32>, String);

/// What the core wants of the helper: a video file at a position, or an NDI source.
struct Want {
    key: Key,
    position: f64,
    max_side: u32,
}

struct Stream {
    id: u64,
    key: Key,
    ring: Ring,
    opened: f64,
    last_seq: u64,
    last_new: f64,
    buf: Vec<u8>,
    cannot_play: bool,
    /// The core was told this NDI source is silent.
    silent: bool,
}

/// ZON-13: the media helper process and its streams, stepped once per tick by the daemon.
pub struct Helper {
    cmd: Vec<String>,
    ring_dir: PathBuf,
    media_dir: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// A write to the helper failed: treated as its death on the next step.
    broken: bool,
    started_at: f64,
    streams: Vec<Stream>,
    next_stream: u64,
    failures: u32,
    next_start: f64,
    /// The wanted set the files were last checked for.
    checked: Vec<Key>,
}

impl Helper {
    pub fn new(cmd: Vec<String>, ring_dir: PathBuf, media_dir: PathBuf) -> Helper {
        Helper {
            cmd,
            ring_dir,
            media_dir,
            child: None,
            stdin: None,
            broken: false,
            started_at: 0.0,
            streams: Vec::new(),
            next_stream: 1,
            failures: 0,
            next_start: 0.0,
            checked: Vec::new(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// One tick's work; returns the warnings to log.
    pub fn step(&mut self, engine: &mut Engine, now: f64) -> Vec<String> {
        let mut warns = Vec::new();
        let mut wants = self.collect(engine);
        let keys = |w: &[Want]| -> Vec<Key> { w.iter().map(|v| v.key.clone()).collect() };
        if keys(&wants) != self.checked {
            // ZON-12: a file that is gone is marked missing (the core warns once) and not streamed.
            for (_, _, media, file) in wants.iter().map(|w| &w.key) {
                if let Some(media) = media {
                    let exists = self.media_dir.join(file).is_file();
                    engine.media_set_missing(*media, !exists);
                }
            }
            wants = self.collect(engine);
            self.checked = keys(&wants);
        }
        if wants.is_empty() {
            self.stop();
            self.failures = 0;
            return warns;
        }
        if let Some(child) = self.child.as_mut() {
            let gone = match child.try_wait() {
                Ok(Some(status)) => Some(format!("the media helper stopped ({status})")),
                Ok(None) if self.broken => Some("the media helper stopped answering".to_string()),
                _ => None,
            };
            if let Some(w) = gone {
                warns.push(w);
                self.fail(now);
            }
        }
        if self.child.is_none() {
            if now < self.next_start {
                return warns;
            }
            if let Err(e) = self.spawn(now) {
                warns.push(format!("cannot start the media helper: {e}"));
                self.fail(now);
                return warns;
            }
        }
        self.reconcile(engine, &wants, now);
        if let Some(w) = self.read(engine, &wants, now) {
            warns.extend(w);
        }
        warns
    }

    fn collect(&self, engine: &Engine) -> Vec<Want> {
        let videos = engine.zone_videos().filter_map(|v| {
            let file = engine
                .media()
                .iter()
                .find(|m| m.id == v.media)?
                .file
                .clone();
            Some(Want {
                key: (v.zone, v.layer, Some(v.media), file),
                position: v.position,
                max_side: v.max_side,
            })
        });
        let ndi = engine.zone_ndi().map(|n| Want {
            key: (n.zone, n.layer, None, n.source.to_string()),
            position: 0.0,
            max_side: n.max_side,
        });
        videos.chain(ndi).collect()
    }

    fn spawn(&mut self, now: f64) -> Result<(), String> {
        let (prog, args) = self.cmd.split_first().ok_or("no helper command")?;
        let mut child = Command::new(prog)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("{prog}: {e}"))?;
        self.stdin = child.stdin.take();
        self.child = Some(child);
        self.broken = false;
        self.started_at = now;
        Ok(())
    }

    /// Stops the helper if it runs: stdin closed, up to 200 ms to leave, then killed; always reaped.
    fn stop(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let until = Instant::now() + Duration::from_millis(200);
            while Instant::now() < until {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            drop(child.kill());
            drop(child.wait());
        }
        self.streams.clear();
    }

    /// The helper failed: kill it, forget the streams, wait longer before the next start.
    fn fail(&mut self, now: f64) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            drop(child.kill());
            drop(child.wait());
        }
        self.streams.clear();
        if now - self.started_at >= HEALTHY_SECS {
            self.failures = 0;
        }
        self.next_start = now + backoff(self.failures);
        self.failures += 1;
    }

    fn send(&mut self, msg: &serde_json::Value) {
        let ok = self.stdin.as_mut().is_some_and(|w| {
            let mut line = msg.to_string();
            line.push('\n');
            w.write_all(line.as_bytes())
                .and_then(|()| w.flush())
                .is_ok()
        });
        if !ok {
            self.broken = true;
        }
    }

    /// One stream per wanted (zone, layer, media); closes the ones that went away.
    fn reconcile(&mut self, engine: &mut Engine, wants: &[Want], now: f64) {
        let gone: Vec<_> = (self.streams.iter())
            .filter(|s| !wants.iter().any(|w| s.key == w.key))
            .map(|s| s.id)
            .collect();
        for id in gone {
            self.send(&serde_json::json!({"op": "close", "stream": id}));
            self.streams.retain(|s| s.id != id);
        }
        for w in wants {
            let key = w.key.clone();
            if self.streams.iter().any(|s| s.key == key) {
                continue;
            }
            if key.2.is_none() {
                // A new stream starts unsilenced; it says again if the source still sends nothing.
                engine.ndi_set_silent(&key.3, false);
            }
            let id = self.next_stream;
            self.next_stream += 1;
            let path = self.ring_dir.join(format!("stream-{id}.ring"));
            let Ok(ring) = Ring::create(&path) else {
                continue; // tried again next step; the layer holds its last frame
            };
            let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
            let source = match key.2 {
                Some(_) => {
                    serde_json::json!({"kind": "file", "path": abs(&self.media_dir.join(&key.3))})
                }
                None => serde_json::json!({"kind": "ndi", "name": key.3}),
            };
            self.send(&serde_json::json!({
                "op": "open",
                "stream": id,
                "ring": abs(&path),
                "source": source,
                "max_side": w.max_side,
            }));
            self.streams.push(Stream {
                id,
                key,
                ring,
                opened: now,
                last_seq: 0,
                last_new: now,
                buf: Vec::new(),
                cannot_play: false,
                silent: false,
            });
        }
    }

    /// Positions out, frames in; `Some(warnings)` also means the helper was failed.
    fn read(&mut self, engine: &mut Engine, wants: &[Want], now: f64) -> Option<Vec<String>> {
        let mut warns = Vec::new();
        let mut failed = false;
        for s in &mut self.streams {
            let ndi = s.key.2.is_none();
            if let (Some(w), false) = (wants.iter().find(|w| s.key == w.key), ndi) {
                s.ring.put(16, w.position);
            }
            // ZON-14: status 2, or 1 on an NDI stream, is a source that sends nothing: the core
            // draws it transparent and says so; the helper is left alone.
            let status = s.ring.get::<u32>(24);
            if ndi && (status == 2 || status == 1) && !s.silent {
                s.silent = true;
                engine.ndi_set_silent(&s.key.3, true);
            }
            if status == 1 {
                if !s.cannot_play {
                    s.cannot_play = true;
                    let what = if ndi {
                        "the NDI source cannot be received (is the NDI runtime installed?)"
                    } else {
                        "the video file cannot be played"
                    };
                    warns.push(format!("{what}: {}", s.key.3));
                }
                continue;
            }
            let newest = (0..SLOTS).map(|i| (s.ring.seq(i), i)).max();
            if let Some((seq, slot)) = newest.filter(|(q, _)| *q > s.last_seq) {
                let off = 64 + slot * SLOT_STRIDE;
                let (w, h): (u32, u32) = (s.ring.get(off + 8), s.ring.get(off + 12));
                let len: u32 = s.ring.get(off + 24);
                fence(Ordering::Acquire);
                if s.ring.seq(slot) != seq {
                    continue; // overwritten while read: next step
                }
                let sane = (1..=FRAME_MAX_SIDE).contains(&w)
                    && (1..=FRAME_MAX_SIDE).contains(&h)
                    && u64::from(len) == u64::from(w) * u64::from(h) * 4
                    && len as usize <= SLOT_BYTES;
                if !sane {
                    warns.push(format!(
                        "the media helper wrote a malformed frame ({w} x {h}, {len} bytes)"
                    ));
                    failed = true;
                    break;
                }
                if !s.ring.copy_out(off + 32, len as usize, &mut s.buf) {
                    continue;
                }
                fence(Ordering::Acquire);
                if s.ring.seq(slot) != seq {
                    continue;
                }
                s.last_seq = seq;
                s.last_new = now;
                if ndi && status == 0 && s.silent {
                    s.silent = false;
                    engine.ndi_set_silent(&s.key.3, false);
                }
                // An Err is a layer that changed since the want was read; ignored.
                drop(engine.zone_video_frame(
                    s.key.0,
                    s.key.1,
                    Frame {
                        width: w,
                        height: h,
                        rgba: &s.buf,
                    },
                ));
            } else if now - s.last_new >= HANG_SECS && now - s.opened >= HANG_SECS {
                warns.push(format!(
                    "the media helper sent no frame for 2 s ({})",
                    s.key.3
                ));
                failed = true;
                break;
            }
        }
        if failed {
            self.fail(now);
        }
        (!warns.is_empty()).then_some(warns)
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.stop();
        drop(std::fs::remove_dir(&self.ring_dir));
    }
}

/// ZON-14: how long the finder keeps running after the last `ndi.sources` request.
const FINDER_SECS: f64 = 10.0;

/// ZON-14: runs `cmdmx-media --ndi-find` while a client asked for the sources in the last 10 s and
/// puts what it prints into the engine (`Engine::ndi_set`); the last list stays when it stops.
pub struct NdiFinder {
    cmd: Vec<String>,
    child: Option<Child>,
    lines: Option<std::sync::mpsc::Receiver<(bool, Vec<String>)>>,
    last_request: Option<f64>,
    /// The finder exited by itself since the last request: it is started again by the next one.
    spent: bool,
}

impl NdiFinder {
    pub fn new(cmd: Vec<String>) -> NdiFinder {
        NdiFinder {
            cmd,
            child: None,
            lines: None,
            last_request: None,
            spent: false,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// A client wants the list (`ndi.sources`).
    pub fn request(&mut self, now: f64) {
        self.last_request = Some(now);
        self.spent = false;
    }

    fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            drop(child.kill());
            drop(child.wait());
        }
    }

    fn spawn(&mut self) {
        let Some((prog, args)) = self.cmd.split_first() else {
            self.spent = true;
            return;
        };
        let child = Command::new(prog)
            .args(args)
            .arg("--ndi-find")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn();
        let Ok(mut child) = child else {
            self.spent = true;
            return;
        };
        if let Some(out) = child.stdout.take() {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for line in
                    std::io::BufRead::lines(std::io::BufReader::new(out)).map_while(Result::ok)
                {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
                        continue;
                    };
                    let available = v
                        .get("available")
                        .and_then(|a| a.as_bool())
                        .unwrap_or(false);
                    let sources = (v
                        .get("sources")
                        .and_then(|s| s.as_array())
                        .into_iter()
                        .flatten())
                    .filter_map(|n| n.as_str().map(str::to_string))
                    .collect();
                    if tx.send((available, sources)).is_err() {
                        break;
                    }
                }
            });
            self.lines = Some(rx);
        }
        self.child = Some(child);
    }

    /// One tick's work; true when what `Engine::ndi` returns changed.
    pub fn step(&mut self, engine: &mut Engine, now: f64) -> bool {
        let asked = self.last_request.is_some_and(|r| now - r < FINDER_SECS);
        if !asked {
            self.kill();
            return false;
        }
        if self.child.is_none() && !self.spent {
            self.spawn();
        }
        let mut changed = false;
        while let Some((available, sources)) = self.lines.as_ref().and_then(|r| r.try_recv().ok()) {
            if engine.ndi() != (available, sources.as_slice()) {
                engine.ndi_set(available, sources);
                changed = true;
            }
        }
        if let Some(child) = self.child.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
                self.child = None;
                self.spent = true;
            }
        }
        changed
    }
}

impl Drop for NdiFinder {
    fn drop(&mut self) {
        self.kill();
    }
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hash.update(buf.get(..n).unwrap_or_default());
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Copies `src` to `dst` through a `.part` file, so a half copy never has the final name.
fn copy_into(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(dir) = dst.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut part = dst.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let copied = std::fs::copy(src, &part).and_then(|_| std::fs::rename(&part, dst));
    copied.map_err(|e| {
        drop(std::fs::remove_file(&part));
        format!("{}: {e}", dst.display())
    })
}

/// Runs the helper with `flag` (`--probe`, `--probe-sound`) on `src`; with a `limit` a helper
/// that is still running by then is killed and that is an error.
fn probe(
    src: &Path,
    helper: &[String],
    flag: &str,
    limit: Option<Duration>,
) -> Result<serde_json::Value, String> {
    let (prog, args) = helper.split_first().ok_or("no media helper")?;
    let mut child = Command::new(prog)
        .args(args)
        .arg(flag)
        .arg(src)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run the media helper: {e}"))?;
    // Both pipes are read on threads, so a full pipe never keeps the helper from exiting.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                drop(p.read_to_end(&mut buf));
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let deadline = limit.map(|l| Instant::now() + l);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if deadline.is_some_and(|d| Instant::now() >= d) => {
                drop(child.kill());
                drop(child.wait());
                return Err(format!(
                    "cannot read {}: the helper took too long",
                    src.display()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("cannot run the media helper: {e}")),
        }
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if !status.success() {
        let why = String::from_utf8_lossy(&err);
        return Err(format!("cannot read {}: {}", src.display(), why.trim()));
    }
    serde_json::from_slice(&out)
        .map_err(|e| format!("{}: the media helper's answer: {e}", src.display()))
}

fn file_stem(p: &Path) -> String {
    (p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Copies `src` into the media folder as `stem.ext` and returns the name. The same bytes reuse
/// the file; other bytes of that name get `stem-2.ext`, `stem-3.ext` ….
fn place(
    src: &Path,
    stem: &str,
    ext: &str,
    sha256: &str,
    media_dir: &Path,
) -> Result<String, String> {
    let mut n = 1;
    loop {
        let name = match (n, ext.is_empty()) {
            (1, true) => stem.to_string(),
            (1, false) => format!("{stem}.{ext}"),
            (_, true) => format!("{stem}-{n}"),
            (_, false) => format!("{stem}-{n}.{ext}"),
        };
        let dst = media_dir.join(&name);
        if !dst.exists() {
            copy_into(src, &dst)?;
            return Ok(name);
        }
        if sha256_hex(&dst).is_ok_and(|h| h == sha256) {
            return Ok(name);
        }
        n += 1;
    }
}

/// ZON-12: copy a video into the media folder and describe it.
pub fn import(src: &Path, media_dir: &Path, helper: &[String]) -> Result<Media, String> {
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !["mov", "mp4", "m4v"].contains(&ext.as_str()) {
        return Err(format!("{}: only MOV, MP4 and M4V files", src.display()));
    }
    let size = std::fs::metadata(src)
        .map_err(|e| format!("{}: {e}", src.display()))?
        .len();
    if size > MAX_FILE_BYTES {
        return Err(format!("{}: over 2 GB", src.display()));
    }
    let facts = probe(src, helper, "--probe", None)?;
    let codec = facts
        .get("codec")
        .and_then(|c| c.as_str())
        .unwrap_or("unknown");
    if !["h264", "hevc", "prores"].contains(&codec) {
        return Err(format!(
            "{}: codec {codec} (H.264, HEVC or ProRes only)",
            src.display()
        ));
    }
    let num = |k: &str| {
        facts
            .get(k)
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
    };
    let (Some(width), Some(height), Some(duration), Some(fps)) =
        (num("width"), num("height"), num("duration"), num("fps"))
    else {
        return Err(format!(
            "{}: the helper could not read its size",
            src.display()
        ));
    };
    let sha256 = sha256_hex(src)?;
    let stem = file_stem(src);
    let orig = src
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = place(src, &stem, &orig, &sha256, media_dir)?;
    Ok(Media {
        id: 0,
        name: stem,
        file,
        sha256,
        width: width as u32,
        height: height as u32,
        duration,
        fps: fps as f32,
        bytes: size,
        thumbnail: (facts.get("thumbnail").and_then(|t| t.as_str()))
            .unwrap_or_default()
            .to_string(),
        ..Media::default()
    })
}

/// TML-15: copy a sound file into the media folder and describe it.
pub fn import_sound(src: &Path, media_dir: &Path, helper: &[String]) -> Result<Media, String> {
    let named = |why: &str| format!("{}: {why}", src.display());
    let size = std::fs::metadata(src)
        .map_err(|e| named(&e.to_string()))?
        .len();
    if size > MAX_SOUND_BYTES {
        return Err(named("over 500 MB"));
    }
    let limit = Some(Duration::from_secs(SOUND_PROBE_SECS));
    let facts = probe(src, helper, "--probe-sound", limit)?;
    let duration = (facts.get("duration").and_then(|v| v.as_f64()))
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or_else(|| named("the helper could not read its length"))?;
    let codec = facts.get("codec").and_then(|c| c.as_str());
    let sha256 = sha256_hex(src)?;
    let stem = file_stem(src);
    let ext = (src.extension())
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = place(src, &stem, &ext, &sha256, media_dir)?;
    Ok(Media {
        kind: MediaKind::Audio,
        name: stem,
        file,
        sha256,
        bytes: size,
        duration,
        codec: codec.unwrap_or("unknown").to_string(),
        ..Media::default()
    })
}

/// TML-19: the peaks of a song, `per_second` of them a second, one byte each, as base64.
#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    pub per_second: f64,
    pub peaks: String,
}

/// TML-19: how long the helper may take to read a song; a cache file is far smaller than this.
const WAVEFORM_SECS: u64 = 120;
const MAX_PEAKS: usize = 120_000;
const MAX_CACHE_BYTES: u64 = 256 * 1024;

/// What the helper or the cache says, or why it is no waveform.
fn waveform_of(v: &serde_json::Value) -> Result<Waveform, String> {
    let per_second = (v.get("per_second").and_then(|n| n.as_f64()))
        .filter(|n| n.is_finite() && *n > 0.0 && *n <= 100.0)
        .ok_or("the waveform has no rate")?;
    let peaks = v.get("peaks").and_then(|p| p.as_str()).unwrap_or_default();
    let bytes = data_encoding::BASE64
        .decode(peaks.as_bytes())
        .map_err(|_| "the waveform is not base64")?;
    if !(1..=MAX_PEAKS).contains(&bytes.len()) {
        return Err("the waveform has no peaks or too many".into());
    }
    Ok(Waveform {
        per_second,
        peaks: peaks.to_string(),
    })
}

/// TML-19: the waveform of a song, from the cache folder (`<sha256>.json`) or made by the helper
/// and kept there. Only for a sound whose file is a plain name and whose hash is 64 hex digits,
/// which is checked before anything is run or read. A cache that cannot be written is no error.
// ponytail: one lock around look-and-make, so a file is never read twice; a song that takes the
// helper its 120 s holds the other askers up that long. Per-hash locks when that is felt.
pub fn waveform(
    media: &Media,
    media_dir: &Path,
    cache_dir: &Path,
    helper: &[String],
) -> Result<Waveform, String> {
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let name = &media.name;
    if media.kind != MediaKind::Audio {
        return Err(format!("{name} is no sound"));
    }
    if Path::new(&media.file).file_name() != Some(media.file.as_ref()) {
        return Err(format!("{}: not a file name", media.file));
    }
    if media.sha256.len() != 64 || !media.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{name} has no hash"));
    }
    let _one_at_a_time = MAKING.lock().unwrap_or_else(|p| p.into_inner());
    let kept = cache_dir.join(format!("{}.json", media.sha256.to_ascii_lowercase()));
    let cached = std::fs::File::open(&kept).ok().and_then(|f| {
        let mut text = Vec::new();
        f.take(MAX_CACHE_BYTES).read_to_end(&mut text).ok()?;
        waveform_of(&serde_json::from_slice(&text).ok()?).ok()
    });
    if let Some(w) = cached {
        return Ok(w);
    }
    let limit = Some(Duration::from_secs(WAVEFORM_SECS));
    let made = probe(&media_dir.join(&media.file), helper, "--waveform", limit)?;
    let w = waveform_of(&made).map_err(|e| format!("{name}: {e}"))?;
    let line = serde_json::json!({"per_second": w.per_second, "peaks": w.peaks}).to_string();
    let part = kept.with_extension(format!("json.{}.part", std::process::id()));
    let written = std::fs::create_dir_all(cache_dir)
        .and_then(|()| std::fs::write(&part, line))
        .and_then(|()| std::fs::rename(&part, &kept));
    if written.is_err() {
        drop(std::fs::remove_file(&part));
    }
    Ok(w)
}

/// ZON-12: put a found file back as `media.file`, if it is the same file; returns the name.
pub fn relink(media: &Media, src: &Path, media_dir: &Path) -> Result<String, String> {
    if Path::new(&media.file).file_name() != Some(media.file.as_ref()) {
        return Err(format!("{}: not a file name", media.file));
    }
    if !sha256_hex(src)?.eq_ignore_ascii_case(&media.sha256) {
        return Err(format!(
            "{} is not the file of {}",
            src.display(),
            media.name
        ));
    }
    copy_into(src, &media_dir.join(&media.file))?;
    Ok(media.file.clone())
}

// ---------- MLB-01: stills, many files, missing files, collect ----------

/// MED-01: a still of at most this many bytes is taken.
const MAX_STILL_BYTES: u64 = 50 * 1024 * 1024;
/// MED-01: a still is scaled down to this on its long side.
const STILL_MAX_SIDE: u32 = 4096;
/// MED-02: the pixels the core gets of a still (zones, masks).
const STILL_COPY_SIDE: u32 = 512;

/// A scratch file in the temp folder; unique per call.
fn scratch(ext: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "cmdmx-media-{}-{}.{ext}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ))
}

/// `sips -g pixelWidth -g pixelHeight`: the size of a picture the decoders cannot read.
fn sips_size(src: &Path) -> Result<(u32, u32), String> {
    let out = Command::new("sips")
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .arg(src)
        .output()
        .map_err(|e| format!("cannot run sips: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let get = |key: &str| {
        (text.lines()).find_map(|l| {
            l.trim()
                .strip_prefix(key)?
                .strip_prefix(':')?
                .trim()
                .parse()
                .ok()
        })
    };
    get("pixelWidth")
        .zip(get("pixelHeight"))
        .ok_or_else(|| format!("{}: sips cannot read its size", src.display()))
}

/// `sips`: `src` as `format` (`jpeg` or `png`), at most `max_side` on the long side when given.
fn sips_convert(src: &Path, format: &str, max_side: Option<u32>, out: &Path) -> Result<(), String> {
    let mut cmd = Command::new("sips");
    cmd.args(["-s", "format", format]);
    if let Some(side) = max_side {
        cmd.arg("-Z").arg(side.to_string());
    }
    let done = cmd.arg(src).arg("--out").arg(out).output();
    match done {
        Ok(o) if o.status.success() && out.is_file() => Ok(()),
        Ok(o) => Err(format!(
            "{}: sips failed: {}",
            src.display(),
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("{}: cannot run sips: {e}", src.display())),
    }
}

/// MED-01: copy a still into the media folder and describe it. PNG and JPEG up to 4096 on the
/// long side are copied as they are; larger ones are scaled down, HEIC and TIFF become JPEG and
/// PNG (macOS `sips`), so the folder only holds PNG and JPEG.
pub fn import_still(src: &Path, media_dir: &Path) -> Result<Media, String> {
    let ext = (src.extension())
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let named = |why: &str| format!("{}: {why}", src.display());
    let bytes = images::read_bytes(src, MAX_STILL_BYTES, "still")
        .map_err(|_| named("over 50 MB or unreadable"))?;
    // The output format of a conversion, and the extension of the copy.
    let (format, out_ext) = match ext.as_str() {
        "png" | "tif" | "tiff" => ("png", "png"),
        "jpg" | "jpeg" => ("jpeg", if ext == "jpeg" { "jpeg" } else { "jpg" }),
        "heic" => ("jpeg", "jpg"),
        _ => return Err(named("only PNG, JPEG, HEIC and TIFF stills")),
    };
    let size = if matches!(ext.as_str(), "heic" | "tif" | "tiff") {
        None
    } else {
        Some(images::size_of(&bytes).map_err(|e| named(&e))?)
    };
    let big = size.is_some_and(|(w, h)| w.max(h) > STILL_MAX_SIDE);
    let convert = size.is_none() || big;
    // `made` is the file to copy: the source, or sips' result.
    let (made, bytes) = if convert {
        let (w, h) = match size {
            Some(s) => s,
            None => sips_size(src)?,
        };
        let tmp = scratch(out_ext);
        let cap = (w.max(h) > STILL_MAX_SIDE).then_some(STILL_MAX_SIDE);
        sips_convert(src, format, cap, &tmp)?;
        let done = images::read_bytes(&tmp, MAX_STILL_BYTES, "still");
        match done {
            Ok(b) => (tmp, b),
            Err(e) => {
                drop(std::fs::remove_file(&tmp));
                return Err(named(&e));
            }
        }
    } else {
        (src.to_path_buf(), bytes)
    };
    let result = describe_still(src, &made, &bytes, out_ext, media_dir);
    if convert {
        drop(std::fs::remove_file(&made));
    }
    result
}

fn describe_still(
    src: &Path,
    made: &Path,
    bytes: &[u8],
    out_ext: &str,
    media_dir: &Path,
) -> Result<Media, String> {
    let (width, height, rgb) =
        images::decode(bytes).map_err(|e| format!("{}: {e}", src.display()))?;
    let sha256 = sha256_hex(made)?;
    let stem = file_stem(src);
    let file = place(made, &stem, out_ext, &sha256, media_dir)?;
    Ok(Media {
        kind: MediaKind::Still,
        name: stem,
        file,
        sha256,
        bytes: bytes.len() as u64,
        width,
        height,
        thumbnail: images::thumbnail_of(width, height, &rgb, 96),
        ..Media::default()
    })
}

/// MED-01: import each file by its extension; every refused or failed file is one warning
/// naming it. The files that came in keep the order given.
pub fn import_many(
    paths: &[String],
    media_dir: &Path,
    helper: &[String],
) -> (Vec<Media>, Vec<String>) {
    let (mut added, mut warnings) = (Vec::new(), Vec::new());
    for path in paths {
        let src = Path::new(path);
        let ext = (src.extension())
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let done = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "heic" | "tif" | "tiff" => import_still(src, media_dir),
            "mov" | "mp4" | "m4v" => import(src, media_dir, helper),
            "wav" | "aif" | "aiff" | "mp3" | "m4a" | "flac" => {
                import_sound(src, media_dir, helper)
            }
            _ => Err(format!(
                "{path}: only PNG, JPEG, HEIC, TIFF, MOV, MP4, M4V, WAV, AIFF, MP3, M4A and FLAC files"
            )),
        };
        match done {
            Ok(m) => added.push(m),
            Err(e) => warnings.push(e),
        }
    }
    (added, warnings)
}

/// MED-02: a still's file as pixels fitted to 512; run on a worker thread.
pub fn decode_still(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = images::read_bytes(path, MAX_STILL_BYTES, "still")?;
    let (w, h, rgb) = images::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, h, rgb) = cmdmx_core::image::fit(w, h, &rgb, STILL_COPY_SIDE)
        .ok_or_else(|| format!("{}: no pixels", path.display()))?;
    Ok((u32::from(w), u32::from(h), rgb))
}

/// MED-02: decode every still the core wants and hand it the pixels; a file that cannot be read
/// is a warning. (The daemon's loop does this on worker threads with `decode_still`.)
#[cfg_attr(not(test), allow(dead_code))] // the loop uses `decode_still` on workers
pub fn load_stills(engine: &mut Engine, media_dir: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    for (id, file, sha) in engine.media_stills_wanted() {
        let done = decode_still(&media_dir.join(&file)).and_then(|(w, h, rgb)| {
            engine
                .media_still_pixels(id, &sha, w, h, &rgb)
                .map_err(|e| e.to_string())
        });
        if let Err(e) = done {
            warnings.push(e);
        }
    }
    warnings
}

/// SHW-44: write the stills that only live in the show as PNG files in the media folder.
pub fn write_stills(engine: &mut Engine, media_dir: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    for (id, image) in engine.media_unwritten() {
        let tmp = scratch("png");
        let written = (|| {
            let png = images::png_bytes(
                u32::from(image.width),
                u32::from(image.height),
                &image.pixels,
            )
            .ok_or("cannot encode the picture")?;
            std::fs::write(&tmp, &png).map_err(|e| e.to_string())?;
            let sha = sha256_hex(&tmp)?;
            let stem: String = (image.name.chars())
                .map(|c| {
                    if matches!(c, '/' | ':' | '\\') {
                        '-'
                    } else {
                        c
                    }
                })
                .collect();
            let stem = if stem.trim().is_empty() {
                "Image".into()
            } else {
                stem
            };
            let file = place(&tmp, &stem, "png", &sha, media_dir)?;
            let (w, h) = (u32::from(image.width), u32::from(image.height));
            let thumb = images::thumbnail_of(w, h, &image.pixels, 96);
            engine
                .media_still_written(id, &file, &sha, png.len() as u64, &thumb)
                .map_err(|e| e.to_string())
        })();
        drop(std::fs::remove_file(&tmp));
        if let Err(e) = written {
            warnings.push(format!("{}: {e}", image.name));
        }
    }
    warnings
}

/// What the search for one missing file found.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// The file is in the media folder under this name.
    File(String),
    Missing,
}

/// MED-06: for every `(id, file, sha256, bytes)` whose file is not in `media_dir`: the file of the
/// same hash, in `show_media` first, then in `media_dir`; found in `show_media` it is copied into
/// `media_dir`. Only files of `bytes` length are hashed (any length when `bytes` is 0). Pure of
/// the engine, so a worker thread can run it.
pub fn search(
    entries: &[(MediaId, String, String, u64)],
    show_media: Option<&Path>,
    media_dir: &Path,
) -> Vec<(MediaId, Found)> {
    let show_media = show_media.filter(|d| *d != media_dir);
    let dirs: Vec<&Path> = show_media.into_iter().chain([media_dir]).collect();
    let mut out = Vec::new();
    for (id, file, sha, bytes) in entries {
        if media_dir.join(file).is_file() {
            continue;
        }
        let hit = dirs.iter().find_map(|dir| {
            std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
                let meta = e.metadata().ok()?;
                let same = meta.is_file() && (*bytes == 0 || meta.len() == *bytes);
                (same && !sha.is_empty() && sha256_hex(&e.path()).ok()?.eq_ignore_ascii_case(sha))
                    .then(|| (*dir, e.path()))
            })
        });
        let found = match hit {
            Some((dir, path)) if Some(dir) == show_media => {
                let name = Path::new(file);
                let (stem, ext) = (
                    file_stem(name),
                    name.extension()
                        .map(|e| e.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
                place(&path, &stem, &ext, &sha.to_lowercase(), media_dir)
                    .map_or(Found::Missing, Found::File)
            }
            Some((_, path)) => path.file_name().map_or(Found::Missing, |n| {
                Found::File(n.to_string_lossy().into_owned())
            }),
            None => Found::Missing,
        };
        out.push((*id, found));
    }
    out
}

/// MED-06: the entries `search` takes: stills and videos with a file.
pub fn search_entries(engine: &Engine) -> Vec<(MediaId, String, String, u64)> {
    (engine.media().iter())
        .filter(|m| m.kind != MediaKind::Source && !m.file.is_empty())
        .map(|m| (m.id, m.file.clone(), m.sha256.clone(), m.bytes))
        .collect()
}

/// MED-06: relink what was found, mark the rest missing (one warning).
pub fn apply_search(engine: &mut Engine, found: &[(MediaId, Found)]) {
    let mut gone = Vec::new();
    for (id, f) in found {
        match f {
            Found::File(name) => {
                if let Err(e) = engine.media_relink(*id, name) {
                    eprintln!("warning: {e}");
                }
            }
            Found::Missing => gone.push(*id),
        }
    }
    engine.media_mark_missing(&gone);
}

/// MED-06: `search` and `apply_search` in one go.
#[cfg_attr(not(test), allow(dead_code))] // the loop splits it over a worker
pub fn resolve(engine: &mut Engine, show_media: Option<&Path>, media_dir: &Path) {
    let found = search(&search_entries(engine), show_media, media_dir);
    apply_search(engine, &found);
}

/// MED-07: the show and its files in one folder: `dest/<show>.cmdmx.json` and `dest/Media/<file>`.
/// Refused, with nothing written, when they need more than `free_bytes`; a copy that fails takes
/// back what it made. `progress(done, total)` after each file.
pub fn collect(
    show_json: &str,
    show: &str,
    files: &[String],
    media_dir: &Path,
    dest: &Path,
    free_bytes: u64,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(), String> {
    let mut need = show_json.len() as u64;
    for f in files {
        if Path::new(f).file_name() != Some(f.as_ref()) {
            return Err(format!("{f}: not a file name"));
        }
        let size = std::fs::metadata(media_dir.join(f))
            .map_err(|e| format!("{f}: {e}"))?
            .len();
        need = need.saturating_add(size);
    }
    if need > free_bytes {
        return Err(format!(
            "not enough room for {}: {} MB needed, {} MB free",
            dest.display(),
            need / 1_000_000,
            free_bytes / 1_000_000
        ));
    }
    let made_dest = !dest.exists();
    let mut made: Vec<PathBuf> = Vec::new();
    let done = (|| {
        for (i, f) in files.iter().enumerate() {
            let to = dest.join("Media").join(f);
            let existed = to.exists();
            copy_into(&media_dir.join(f), &to)?;
            if !existed {
                made.push(to);
            }
            progress(i + 1, files.len());
        }
        if files.is_empty() {
            progress(0, 0);
        }
        let json = dest.join(format!("{show}.cmdmx.json"));
        let part = dest.join(format!("{show}.cmdmx.json.part"));
        std::fs::write(&part, show_json)
            .and_then(|()| std::fs::rename(&part, &json))
            .map_err(|e| format!("{}: {e}", json.display()))?;
        Ok(())
    })();
    if done.is_err() {
        for f in &made {
            drop(std::fs::remove_file(f));
        }
        drop(std::fs::remove_dir(dest.join("Media")));
        if made_dest {
            drop(std::fs::remove_dir(dest));
        }
    }
    done
}

/// MED-07: the free space of the volume `path` is on (its nearest existing ancestor).
pub fn free_bytes(path: &Path) -> u64 {
    let Some(dir) = path.ancestors().find(|d| d.exists()) else {
        return 0;
    };
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else {
        return 0;
    };
    // SAFETY: `c` is a valid C string and `st` is a zeroed statvfs the call fills.
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut st) != 0 {
            return 0;
        }
        (st.f_bavail as u64).saturating_mul(st.f_frsize as u64)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use cmdmx_core::engine::{Engine, Settings};
    use cmdmx_core::zone::{Content, Media, Rect, VideoMode, ZoneSet};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn fake(mode: &str) -> Vec<String> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-media.py");
        vec![
            script.to_string_lossy().into_owned(),
            "--fake".into(),
            mode.into(),
        ]
    }

    fn tmp(name: &str) -> PathBuf {
        // A fixed name per test: a run clears what the last one left.
        let d = std::env::temp_dir().join(format!("cmdmx-media-test-{name}"));
        drop(std::fs::remove_dir_all(&d));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// An engine with one zone (Intensity 100 %) whose only layer plays `clouds.mov`, which is in
    /// `media_dir` when `present`.
    fn video_show(media_dir: &Path, present: bool) -> (Engine, u32, u32) {
        if present {
            std::fs::write(media_dir.join("clouds.mov"), b"movie").unwrap();
        }
        let mut e = Engine::new(Settings::default());
        let m = e
            .media_add(Media {
                id: 0,
                name: "Clouds".into(),
                file: "clouds.mov".into(),
                sha256: "ab".repeat(32),
                width: 1280,
                height: 720,
                duration: 4.0,
                fps: 25.0,
                thumbnail: String::new(),
                ..Media::default()
            })
            .unwrap();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Z", rect).unwrap();
        e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
        e.zone_layer_add(
            z,
            Content::Video {
                media: m,
                mode: VideoMode::Loop,
            },
            None,
        )
        .unwrap();
        (e, z, m)
    }

    /// Ticks the engine and steps the helper every 10 ms for `secs`, from `start`; the warnings,
    /// and every pid the helper had, in order.
    fn run(
        h: &mut Helper,
        e: &mut Engine,
        start: Instant,
        secs: f64,
        pids: &mut Vec<u32>,
    ) -> Vec<String> {
        let mut warned = Vec::new();
        let until = start.elapsed().as_secs_f64() + secs;
        loop {
            let now = start.elapsed().as_secs_f64();
            if now > until {
                return warned;
            }
            warned.extend(h.step(e, now));
            e.tick(now);
            if let Some(p) = h.pid() {
                if pids.last() != Some(&p) {
                    pids.push(p);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn red(e: &Engine, z: u32) -> bool {
        let (c, a) = e.zone_composite(z, 0.5, 0.5).unwrap();
        a > 0.99 && c.r > 0.99 && c.g < 0.01 && c.b < 0.01
    }

    fn alive(pid: u32) -> bool {
        // SAFETY: signal 0 only checks that the process exists.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }

    // ---- ZON-13 the helper ------------------------------------------------------------------

    #[test]
    fn zon_13_the_restart_waits_1_2_4_up_to_30_s() {
        let got: Vec<f64> = (0..7).map(backoff).collect();
        assert_eq!(got, vec![1.0, 2.0, 4.0, 8.0, 16.0, 30.0, 30.0]);
    }

    #[test]
    fn zon_13_the_helper_starts_with_the_first_video_and_stops_with_the_last() {
        let dir = tmp("start-stop");
        let mut e = Engine::new(Settings::default());
        let mut h = Helper::new(fake("ok"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        run(&mut h, &mut e, start, 0.3, &mut pids);
        assert!(pids.is_empty(), "no video: no helper");
        let (mut e, z, _) = video_show(&dir, true);
        let warned = run(&mut h, &mut e, start, 1.0, &mut pids);
        assert!(warned.is_empty(), "{warned:?}");
        assert_eq!(pids.len(), 1);
        assert!(red(&e, z), "the fake's red frame reached the zone");
        e.zone_layer_remove(z, 0).unwrap();
        run(&mut h, &mut e, start, 0.5, &mut pids);
        assert_eq!(h.pid(), None);
        assert!(!alive(pids[0]), "the helper was stopped and reaped");
    }

    #[test]
    fn zon_13_a_helper_that_dies_is_restarted_and_the_last_frame_holds() {
        let dir = tmp("dies");
        let (mut e, z, _) = video_show(&dir, true);
        let mut h = Helper::new(fake("die_after:5"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 0.8, &mut pids);
        assert_eq!(warned.len(), 1, "logged once: {warned:?}");
        assert!(red(&e, z), "the last frame holds");
        assert_eq!(pids.len(), 1, "not restarted before 1 s");
        let warned = run(&mut h, &mut e, start, 1.2, &mut pids);
        assert!(pids.len() >= 2, "restarted after 1 s");
        assert!(warned.len() <= 2, "{warned:?}");
        assert!(red(&e, z));
    }

    #[test]
    fn zon_13_a_helper_that_hangs_is_restarted_after_2_s() {
        let dir = tmp("hangs");
        let (mut e, z, _) = video_show(&dir, true);
        let mut h = Helper::new(fake("hang_after:3"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 1.5, &mut pids);
        assert!(warned.is_empty(), "{warned:?}");
        let warned = run(&mut h, &mut e, start, 2.2, &mut pids);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(!alive(pids[0]), "the hung helper was stopped");
        run(&mut h, &mut e, start, 1.0, &mut pids);
        assert_eq!(pids.len(), 2, "started again after 1 s");
        assert!(red(&e, z), "the last frame held throughout");
    }

    #[test]
    fn zon_13_a_malformed_frame_stops_the_helper_and_is_not_shown() {
        let dir = tmp("malformed");
        let (mut e, z, _) = video_show(&dir, true);
        let mut h = Helper::new(fake("malformed"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 0.7, &mut pids);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].contains("malformed"), "{warned:?}");
        assert_eq!(e.zone_composite(z, 0.5, 0.5).unwrap().1, 0.0);
        assert!(!alive(pids[0]));
    }

    #[test]
    fn zon_13_a_helper_that_cannot_start_is_retried_with_backoff() {
        let dir = tmp("cannot-start");
        let (mut e, _, _) = video_show(&dir, true);
        let missing = vec![dir.join("no-such-helper").to_string_lossy().into_owned()];
        let mut h = Helper::new(missing, dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 1.5, &mut pids);
        assert!(
            (1..=2).contains(&warned.len()),
            "once per attempt, not per tick: {warned:?}"
        );
    }

    // ---- ZON-12 the library ------------------------------------------------------------------

    #[test]
    fn zon_12_a_missing_file_asks_for_no_stream_and_warns_once() {
        let dir = tmp("missing");
        let (mut e, z, m) = video_show(&dir, false);
        let mut h = Helper::new(fake("ok"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        run(&mut h, &mut e, start, 0.5, &mut pids);
        assert!(pids.is_empty(), "no stream, no helper");
        assert!(e.media_missing(m));
        let warned: Vec<_> = e.drain_warnings().into_iter().map(|w| w.message).collect();
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].contains("clouds.mov"));
        assert!(!e.zone_status(z).is_empty());
    }

    #[test]
    fn zon_12_import_copies_the_file_and_records_its_hash() {
        let dir = tmp("import");
        let (src, media) = (dir.join("src"), dir.join("Media"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("clip.mov"), b"abc").unwrap();
        let m = import(&src.join("clip.mov"), &media, &fake("ok")).unwrap();
        assert_eq!(m.name, "clip");
        assert_eq!(m.file, "clip.mov");
        assert_eq!(m.sha256, ABC_SHA256);
        assert_eq!(
            (m.width, m.height, m.duration, m.fps),
            (1280, 720, 4.0, 25.0)
        );
        assert_eq!(std::fs::read(media.join("clip.mov")).unwrap(), b"abc");
        // The same bytes again use the same file; other bytes of the same name get their own.
        assert_eq!(
            import(&src.join("clip.mov"), &media, &fake("ok"))
                .unwrap()
                .file,
            "clip.mov"
        );
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("clip.mov"), b"abcd").unwrap();
        let m2 = import(&other.join("clip.mov"), &media, &fake("ok")).unwrap();
        assert_eq!(m2.file, "clip-2.mov");
        assert_eq!(std::fs::read(media.join("clip-2.mov")).unwrap(), b"abcd");
    }

    #[test]
    fn zon_15_import_keeps_the_helpers_thumbnail() {
        let dir = tmp("thumbnail");
        std::fs::write(dir.join("clip.mov"), b"abc").unwrap();
        let m = import(&dir.join("clip.mov"), &dir.join("Media"), &fake("ok")).unwrap();
        assert_eq!(m.thumbnail, "iVBORw0KGgo=");
    }

    #[test]
    fn med_01_a_video_entry_carries_its_size_in_bytes() {
        // FIX-36: MED-01 lists `bytes` for a video as for a still.
        let dir = tmp("video-bytes");
        std::fs::write(dir.join("clip.mov"), b"abcdef").unwrap();
        let m = import(&dir.join("clip.mov"), &dir.join("Media"), &fake("ok")).unwrap();
        assert_eq!(m.bytes, 6);
    }

    #[test]
    fn zon_12_import_refuses_other_files_and_codecs() {
        let dir = tmp("refuse");
        let media = dir.join("Media");
        std::fs::write(dir.join("clip.avi"), b"abc").unwrap();
        std::fs::write(dir.join("clip.mp4"), b"abc").unwrap();
        assert!(import(&dir.join("clip.avi"), &media, &fake("ok")).is_err());
        assert!(import(&dir.join("gone.mov"), &media, &fake("ok")).is_err());
        let vp9 = fake("probe:vp9");
        let err = import(&dir.join("clip.mp4"), &media, &vp9).unwrap_err();
        assert!(err.contains("vp9"), "{err}");
        assert!(!media.join("clip.mp4").exists(), "nothing copied");
        for ext in ["mov", "MP4", "m4v"] {
            let p = dir.join(format!("ok.{ext}"));
            std::fs::write(&p, b"abc").unwrap();
            assert!(import(&p, &media, &fake("ok")).is_ok(), "{ext}");
        }
    }

    #[test]
    fn zon_12_relink_checks_the_hash() {
        let dir = tmp("relink");
        let media = dir.join("Media");
        let m = Media {
            id: 1,
            name: "Clip".into(),
            file: "clip.mov".into(),
            sha256: ABC_SHA256.into(),
            width: 1280,
            height: 720,
            duration: 4.0,
            fps: 25.0,
            thumbnail: String::new(),
            ..Media::default()
        };
        std::fs::write(dir.join("wrong.mov"), b"xyz").unwrap();
        assert!(relink(&m, &dir.join("wrong.mov"), &media).is_err());
        std::fs::write(dir.join("found.mov"), b"abc").unwrap();
        assert_eq!(
            relink(&m, &dir.join("found.mov"), &media).unwrap(),
            "clip.mov"
        );
        assert_eq!(std::fs::read(media.join("clip.mov")).unwrap(), b"abc");
    }

    // ---- ZON-14 NDI (ZNB-05) ----------------------------------------------------------------
    //
    // API under test: `Helper::step` also streams every `Engine::zone_ndi()` layer, with
    // `source {"kind":"ndi","name":…}`; ring `status` 2 is a silent source (the helper still writes
    // a 1 × 1 transparent frame every 0.5 s, so it is no hang) and, for an NDI stream, 1 is one that
    // cannot be received (no runtime): both `Engine::ndi_set_silent(name, true)`, never a restart.
    // `NdiFinder::new(cmd)`, `request(now)` (from `ndi.sources`), `step(&mut Engine, now) -> bool`
    // (true when `Engine::ndi()` changed), `pid()`: runs `<cmd> --ndi-find` while a request is
    // under 10 s old and puts each line it prints (`{"available":…,"sources":[…]}`) into the engine.
    // The fake's NDI sources: a name with `SILENT` is silent, one with `NORUNTIME` cannot be had.

    /// An engine with one zone (Intensity 100 %): a blue Solid with an NDI layer on top.
    fn ndi_show(source: &str) -> (Engine, u32) {
        let mut e = Engine::new(Settings::default());
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("N", rect).unwrap();
        e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
        let blue = cmdmx_core::colour::TargetColour {
            r: 0.0,
            g: 0.0,
            b: 1.0,
        };
        e.zone_layer_add(
            z,
            Content::Solid {
                colour: blue,
                palette: None,
            },
            None,
        )
        .unwrap();
        e.zone_layer_add(
            z,
            Content::Ndi {
                source: source.into(),
            },
            None,
        )
        .unwrap();
        (e, z)
    }

    fn blue(e: &Engine, z: u32) -> bool {
        let (c, _) = e.zone_composite(z, 0.5, 0.5).unwrap();
        c.b > 0.99 && c.r < 0.01
    }

    #[test]
    fn zon_14_an_ndi_layer_is_streamed_and_its_frames_reach_the_zone() {
        let dir = tmp("ndi-ok");
        let (mut e, z) = ndi_show("STUDIO (Screen)");
        let mut h = Helper::new(fake("ok"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 1.0, &mut pids);
        assert!(warned.is_empty(), "{warned:?}");
        assert_eq!(pids.len(), 1, "the helper starts for an NDI layer alone");
        assert!(red(&e, z), "the fake's red frame reached the zone");
        e.zone_layer_remove(z, 1).unwrap();
        run(&mut h, &mut e, start, 0.5, &mut pids);
        assert_eq!(h.pid(), None, "and stops with the last one");
    }

    #[test]
    fn zon_14_a_silent_source_is_transparent_warns_once_and_is_no_hang() {
        let dir = tmp("ndi-silent");
        let (mut e, z) = ndi_show("STUDIO (SILENT)");
        let mut h = Helper::new(fake("ok"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 2.6, &mut pids);
        assert!(warned.is_empty(), "no helper warning: {warned:?}");
        assert_eq!(pids.len(), 1, "never restarted");
        assert!(blue(&e, z), "the layer below shows through");
        let core: Vec<_> = (e.drain_warnings().into_iter())
            .map(|w| w.message)
            .filter(|m| m.contains("NDI"))
            .collect();
        assert_eq!(core.len(), 1, "said once: {core:?}");
        assert_eq!(
            e.zone_status(z),
            vec!["NDI source silent: STUDIO (SILENT)".to_string()]
        );
    }

    #[test]
    fn zon_14_without_the_runtime_ndi_is_transparent_and_video_still_plays() {
        let dir = tmp("ndi-none");
        let (mut e, v, _) = video_show(&dir, true);
        let rect = Rect {
            x: 5.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
            h: 1.0,
            rot: 0.0,
        };
        let n = e.zone_create("N", rect).unwrap();
        e.zone_set(n, &[ZoneSet::Intensity(1.0)]).unwrap();
        e.zone_layer_add(
            n,
            Content::Ndi {
                source: "STUDIO (NORUNTIME)".into(),
            },
            None,
        )
        .unwrap();
        let mut h = Helper::new(fake("ok"), dir.join("rings"), dir.clone());
        let start = Instant::now();
        let mut pids = Vec::new();
        let warned = run(&mut h, &mut e, start, 2.6, &mut pids);
        assert!(warned.len() <= 1, "{warned:?}");
        assert_eq!(pids.len(), 1, "never restarted");
        assert!(red(&e, v), "the video plays");
        assert_eq!(e.zone_composite(n, 0.5, 0.5).unwrap().1, 0.0, "transparent");
        assert!(!e.zone_status(n).is_empty(), "the zone says so");
    }

    /// Steps the finder (and nothing else) every 10 ms until `until` seconds after `start`.
    fn find(f: &mut NdiFinder, e: &mut Engine, start: Instant, until: f64) -> bool {
        let mut changed = false;
        while start.elapsed().as_secs_f64() < until {
            changed |= f.step(e, start.elapsed().as_secs_f64());
            std::thread::sleep(Duration::from_millis(10));
        }
        changed
    }

    #[test]
    fn zon_14_the_finder_lists_the_sources_and_stops_10_s_after_the_last_request() {
        let mut e = Engine::new(Settings::default());
        let mut f = NdiFinder::new(fake("ndi:STUDIO (Screen);STUDIO (Cam)"));
        let start = Instant::now();
        assert!(
            !find(&mut f, &mut e, start, 0.2),
            "nobody asked: nothing runs"
        );
        assert_eq!(f.pid(), None);
        f.request(start.elapsed().as_secs_f64());
        assert!(find(&mut f, &mut e, start, 2.0), "a change to send");
        let (available, sources) = e.ndi();
        assert!(available);
        assert_eq!(
            sources,
            &["STUDIO (Screen)".to_string(), "STUDIO (Cam)".to_string()][..]
        );
        let pid = f.pid().expect("the finder runs while asked");
        // Ten seconds after the last request it is stopped; the list stays.
        assert!(!f.step(&mut e, 5.0), "the same list is no change");
        assert_eq!(f.pid(), Some(pid), "still asked within 10 s");
        f.step(&mut e, 12.5);
        assert_eq!(f.pid(), None);
        assert!(!alive(pid), "stopped and reaped");
        assert!(e.ndi().0);
    }

    #[test]
    fn zon_14_without_the_runtime_the_finder_says_ndi_is_not_available() {
        let mut e = Engine::new(Settings::default());
        e.ndi_set(true, vec!["OLD (1)".into()]);
        let mut f = NdiFinder::new(fake("ndi:none"));
        let start = Instant::now();
        f.request(0.0);
        assert!(find(&mut f, &mut e, start, 1.5));
        assert_eq!(e.ndi(), (false, &[][..]));
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "media_library_tests.rs"]
mod library_tests;
