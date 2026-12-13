//! The show file on disk (`specs/modules/showfile.md` SHW-09..14). Implementation: SHW-b.
//!
//! The shows folder, the last-show state file, opening with recovery and backup, and autosave.
//! The tick never touches the disk for a show except at a switch: `Autosave` only decides, the
//! saver thread writes (SHW-11).

use std::fs;
use std::io::{self, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use cmdmx_core::engine::{Engine, Keep};
use cmdmx_core::show::{Meta, Show};
use serde::Serialize;

use crate::output::NodeMessage;

const EXT: &str = ".cmdmx.json";
const DEMO: &str = "Demo";
/// SHW-11: the autosave looks for a change this often.
const AUTOSAVE_EVERY: f64 = 5.0;

/// SHW-09: 1–64 characters, no `/` or `:`, not starting with `.`.
pub fn valid_name(name: &str) -> Result<(), String> {
    let len = name.chars().count();
    if !(1..=64).contains(&len) || name.contains(['/', ':']) || name.starts_with('.') {
        return Err(format!(
            "'{name}' is not a show name (1-64 characters, no / or :, not starting with .)"
        ));
    }
    Ok(())
}

/// `<path>` with `suffix` appended to the whole file name.
fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(suffix);
    PathBuf::from(p)
}

/// SHW-22: move `from` and, when there is one, its `.bak` to `to`. A missing `from` is fine
/// (an unsaved show has no file yet).
fn move_with_bak(from: &Path, to: &Path) -> io::Result<()> {
    for (a, b) in [
        (from.to_path_buf(), to.to_path_buf()),
        (suffixed(from, ".bak"), suffixed(to, ".bak")),
    ] {
        match fs::rename(&a, &b) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// SHW-48: the stage file next to a show file: `<dir>/<name>.cmdmx.json` -> `<dir>/<name>.mvr`.
pub(crate) fn stage(path: &Path) -> PathBuf {
    let file = path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or_default();
    path.with_file_name(format!("{}.mvr", file.strip_suffix(EXT).unwrap_or(file)))
}

/// SHW-48: move or copy the stage file of show file `from` to that of `to`. No stage file is
/// fine; a failure is a warning, never a failed show operation. A copy goes via `.tmp`.
fn carry_stage(from: &Path, to: &Path, copy: bool) -> Option<String> {
    let (a, b) = (stage(from), stage(to));
    let tmp = suffixed(&b, ".tmp");
    let result = match copy {
        true => fs::copy(&a, &tmp).and_then(|_| fs::rename(&tmp, &b)),
        false => fs::rename(&a, &b),
    };
    match result {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            let name = to.file_name().and_then(|f| f.to_str()).unwrap_or_default();
            let verb = if copy { "copy" } else { "move" };
            Some(format!("{name}: could not {verb} its stage file: {e}"))
        }
        _ => None,
    }
}

/// SHW-11: write `<path>.tmp`, `fsync` it and rename it over `path`, so `path` is always either
/// the previous or the new complete file. The folder is created when missing.
pub fn write_atomic(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = suffixed(path, ".tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(contents.as_ref())?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

/// CTL-23: set one key of the state file and keep the others. An unreadable file starts afresh.
pub fn update_state(path: &Path, key: &str, value: serde_json::Value) -> io::Result<()> {
    let mut state = fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| match v {
            serde_json::Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    state.insert(key.into(), value);
    write_atomic(path, serde_json::Value::Object(state).to_string())
}

/// (year, month, day, hour, minute, second) of seconds since the epoch, in UTC.
fn civil(secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day, rem / 3600, rem % 3600 / 60, rem % 60)
}

fn epoch_secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `YYYY-MM-DDTHH:MM:SSZ` (the core never reads the clock, SHW-01).
pub fn iso_utc(t: SystemTime) -> String {
    let (y, mo, d, h, mi, s) = civil(epoch_secs(t));
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

/// SHW-23: `yyyy-mm-dd hhmm` in local time (UTC where the local zone is unknown).
pub fn local_minute(t: SystemTime) -> String {
    let secs = epoch_secs(t);
    #[cfg(unix)]
    {
        // SAFETY: `tm` is plain data that localtime_r fills in; both pointers are valid.
        let tm = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            let at = secs as libc::time_t;
            (!libc::localtime_r(&at, &mut tm).is_null()).then_some(tm)
        };
        if let Some(tm) = tm {
            return format!(
                "{:04}-{:02}-{:02} {:02}{:02}",
                tm.tm_year + 1900,
                tm.tm_mon + 1,
                tm.tm_mday,
                tm.tm_hour,
                tm.tm_min
            );
        }
    }
    let (y, mo, d, h, mi, _) = civil(secs);
    format!("{y:04}-{mo:02}-{d:02} {h:02}{mi:02}")
}

/// SHW-23: what a file looked like when we last wrote or read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stamp {
    len: u64,
    modified: SystemTime,
}

/// `None` when the file is missing or unreadable.
fn stamp(path: &Path) -> Option<Stamp> {
    let m = fs::metadata(path).ok()?;
    Some(Stamp {
        len: m.len(),
        modified: m.modified().ok()?,
    })
}

/// SHW-23: the open show's file and what we know of it.
struct OpenFile {
    path: PathBuf,
    /// After our last write or open.
    stamp: Option<Stamp>,
    /// The outside stamp `show.list` has already told about.
    told: Option<Stamp>,
}

/// The show name a path holds.
fn file_show(path: &Path) -> String {
    let file = path.file_name().map(|f| f.to_string_lossy().into_owned());
    let file = file.unwrap_or_default();
    file.strip_suffix(EXT).unwrap_or(&file).to_string()
}

/// Meta of a show that starts now.
pub fn new_meta(name: &str, wall: &str) -> Meta {
    Meta {
        name: name.into(),
        created: wall.into(),
        modified: wall.into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    }
}

/// SHW-15: one row of `show.list`.
#[derive(Debug, Serialize)]
pub struct ShowEntry {
    pub name: String,
    pub modified: String,
}

/// SHW-12: a show as opened. `show` is what the file held (`None` for a Demo that was built).
pub struct Opened {
    pub name: String,
    pub engine: Engine,
    pub meta: Meta,
    pub show: Option<Show>,
    pub warnings: Vec<String>,
    /// SHW-24: run this Mac's output nodes instead of those in the file.
    pub keep_output: bool,
    /// SHW-23: the file as read (`None` for a show that was not read from disk).
    pub stamp: Option<Stamp>,
    /// SHW-23: a reload of the open show; the running show is written under this name first.
    pub before: Option<String>,
}

// The engine has no `Debug`; `Result::unwrap_err` wants one.
impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opened")
            .field("name", &self.name)
            .field("warnings", &self.warnings)
            .finish_non_exhaustive()
    }
}

/// SHW-09: the shows folder and the file that remembers the last open show.
pub struct Shows {
    dir: PathBuf,
    state_file: PathBuf,
    /// SHW-22: where a deleted show goes.
    trash: PathBuf,
    /// SHW-23: the open show's file.
    open: Mutex<Option<OpenFile>>,
    /// MED-09: the media folder, answered with the list so the app can play and reveal files.
    media_dir: Option<PathBuf>,
}

impl Shows {
    pub fn new(dir: PathBuf, state_file: PathBuf) -> Shows {
        let trash = dir.join("Trash");
        Shows {
            dir,
            state_file,
            trash,
            open: Mutex::new(None),
            media_dir: None,
        }
    }

    /// SHW-22: delete into this folder (the user's Trash) instead of `<dir>/Trash`.
    pub fn with_trash(self, trash: PathBuf) -> Shows {
        Shows { trash, ..self }
    }

    /// MED-09: answer this media folder with the show list.
    pub fn with_media_dir(self, dir: PathBuf) -> Shows {
        Shows {
            media_dir: Some(dir),
            ..self
        }
    }

    pub fn media_dir(&self) -> Option<&Path> {
        self.media_dir.as_deref()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn open_file<R>(&self, f: impl FnOnce(&mut Option<OpenFile>) -> R) -> R {
        f(&mut self.open.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// SHW-23: `name` is the open show, its file as `stamp` says.
    pub fn set_open(&self, name: &str, stamp: Option<Stamp>) {
        let path = self.path(name);
        self.open_file(|o| {
            *o = Some(OpenFile {
                path,
                stamp,
                told: None,
            })
        });
    }

    /// SHW-23: the open show's file moved to `to`.
    pub fn rename_open(&self, to: &str) {
        let path = self.path(to);
        self.open_file(|o| {
            if let Some(o) = o {
                o.path = path;
            }
        });
    }

    /// SHW-23: `None` when `name` is not the open show, else whether its file changed outside.
    /// The stat happens outside the lock.
    pub fn outside(&self, name: &str) -> Option<bool> {
        let (path, known) = self.open_file(|o| o.as_ref().map(|o| (o.path.clone(), o.stamp)))?;
        if file_show(&path).to_lowercase() != name.to_lowercase() {
            return None;
        }
        let now = stamp(&path);
        Some(now.is_some() && now != known)
    }

    /// SHW-23: tell once per change that the open file changed outside.
    pub fn outside_notice(&self) -> Option<String> {
        let path = self.open_file(|o| o.as_ref().map(|o| o.path.clone()))?;
        let now = stamp(&path);
        self.open_file(|o| {
            let o = o.as_mut().filter(|o| o.path == path)?;
            if now.is_none() || now == o.stamp || now == o.told {
                return None;
            }
            o.told = now;
            let name = file_show(&path);
            Some(format!(
                "{name}{EXT} was changed outside CMDMX: Open {name} to load it, or the next save keeps it aside"
            ))
        })
    }

    /// SHW-23: `<name> <what> <yyyy-mm-dd hhmm>`, valid (SHW-09) and free.
    pub fn aside_name(&self, name: &str, what: &str, now: SystemTime) -> String {
        let tail = format!(" {what} {}", local_minute(now));
        (1..)
            .map(|n| {
                let tail = if n == 1 {
                    tail.clone()
                } else {
                    format!("{tail} {n}")
                };
                let keep = 64usize.saturating_sub(tail.chars().count());
                format!("{}{tail}", name.chars().take(keep).collect::<String>())
            })
            .find(|c| !self.exists(c))
            .unwrap_or_default()
    }

    /// SHW-23: before the saver writes `path`: when it is the open file and changed outside,
    /// move it aside and say so.
    /// `known` is the stamp from when the job was made; `last` is what the saver wrote itself.
    fn keep_aside(
        &self,
        path: &Path,
        known: Option<Option<Stamp>>,
        last: Option<Stamp>,
    ) -> io::Result<Option<String>> {
        let now = stamp(path);
        if known.is_none() || now.is_none() || now == known.flatten() || now == last {
            return Ok(None);
        }
        let name = file_show(path);
        let aside = self.aside_name(&name, "outside", SystemTime::now());
        fs::rename(path, self.path(&aside))?;
        Ok(Some(format!(
            "{name}{EXT} was changed outside CMDMX: kept as {aside}"
        )))
    }

    /// SHW-23: remember what the file looks like after our own write.
    fn wrote(&self, path: &Path) -> Option<Stamp> {
        let now = stamp(path);
        self.open_file(|o| {
            if let Some(o) = o.as_mut().filter(|o| o.path == path) {
                o.stamp = now;
            }
        });
        now
    }

    /// SHW-23: the stamp of `path` when it is the open file (memory only, no stat).
    pub fn known(&self, path: &Path) -> Option<Option<Stamp>> {
        self.open_file(|o| o.as_ref().filter(|o| o.path == path).map(|o| o.stamp))
    }

    /// SHW-22: rename a show's file and its `.bak`. `fs::rename` overwrites, so a taken name
    /// is refused first.
    pub fn rename(&self, name: &str, to: &str) -> Result<Option<String>, String> {
        if !self.exists(name) {
            return Err(format!("there is no show named {name}"));
        }
        if self.exists(to) {
            return Err(format!("a show named {to} already exists"));
        }
        let (from, dest) = (self.path(name), self.path(to));
        move_with_bak(&from, &dest).map_err(|e| format!("cannot rename {name}: {e}"))?;
        Ok(carry_stage(&from, &dest, false)) // SHW-48
    }

    /// SHW-22: move a show's file and its `.bak` to the Trash, never over what is there.
    pub fn trash(&self, name: &str) -> Result<Option<String>, String> {
        if !self.exists(name) {
            return Err(format!("there is no show named {name}"));
        }
        let dest = fs::create_dir_all(&self.trash)
            .map(|()| {
                (1..)
                    .map(|n| match n {
                        1 => self.trash.join(format!("{name}{EXT}")),
                        n => self.trash.join(format!("{name} {n}{EXT}")),
                    })
                    .find(|p| !p.exists())
            })
            .map_err(|e| format!("cannot delete {name}: {e}"))?;
        match dest {
            Some(dest) => {
                let from = self.path(name);
                move_with_bak(&from, &dest).map_err(|e| format!("cannot delete {name}: {e}"))?;
                Ok(carry_stage(&from, &dest, false)) // SHW-48
            }
            None => Err(format!("cannot delete {name}")),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}{EXT}"))
    }

    pub fn state_file(&self) -> &Path {
        &self.state_file
    }

    /// Only `*.cmdmx.json` files, sorted by name ignoring case.
    pub fn list(&self) -> Vec<ShowEntry> {
        let mut list: Vec<ShowEntry> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().into_string().ok()?;
                let name = file.strip_suffix(EXT)?.to_string();
                let modified = entry.metadata().and_then(|m| m.modified()).ok()?;
                Some(ShowEntry {
                    name,
                    modified: iso_utc(modified),
                })
            })
            .collect();
        list.sort_by_key(|e| e.name.to_lowercase());
        list
    }

    /// Names are unique ignoring case (APFS).
    pub fn exists(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.list().iter().any(|e| e.name.to_lowercase() == name)
    }

    /// SHW-27: read another show without opening it. An older schema is migrated in memory only;
    /// nothing is written and a `.tmp` beside the file is left alone. Returns the name as the file
    /// has it.
    pub fn read_other(&self, name: &str) -> Result<(String, Show), String> {
        valid_name(name)?;
        if self.outside(name).is_some() {
            return Err(format!("{name} is the open show; pick another one"));
        }
        let lower = name.to_lowercase();
        let name = self
            .list()
            .into_iter()
            .find(|e| e.name.to_lowercase() == lower)
            .map_or_else(|| name.to_string(), |e| e.name);
        let json = fs::read_to_string(self.path(&name)).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => format!("there is no show named {name}"),
            _ => format!("cannot read {name}: {e}"),
        })?;
        match Show::from_json(&json) {
            Ok((show, _)) => Ok((name, show)),
            Err(cmdmx_core::CoreError::ShowTooNew {
                found, supported, ..
            }) => Err(format!(
                "{name} was made by a newer CMDMX (schema {found}; this one reads up to {supported})"
            )),
            Err(e) => Err(format!("{name}: {e}")),
        }
    }

    /// SHW-14 and SHW-04/07/12: settle a leftover `.tmp`, read the file, build the engine and
    /// keep the original as `.bak` when the load left something out or migrated.
    pub fn open(&self, name: &str) -> Result<Opened, String> {
        // Keep the casing the file has.
        let lower = name.to_lowercase();
        let name = self
            .list()
            .into_iter()
            .find(|e| e.name.to_lowercase() == lower)
            .map_or_else(|| name.to_string(), |e| e.name);
        let name = name.as_str();
        let path = self.path(name);
        let mut warnings = Vec::new();
        let tmp = suffixed(&path, ".tmp");
        if let Ok(tmp_time) = fs::metadata(&tmp).and_then(|m| m.modified()) {
            let newer = fs::metadata(&path)
                .and_then(|m| m.modified())
                .map_or(true, |show_time| tmp_time > show_time);
            let usable =
                newer && fs::read_to_string(&tmp).is_ok_and(|json| Show::from_json(&json).is_ok());
            if usable && fs::rename(&tmp, &path).is_ok() {
                warnings.push(format!(
                    "{name}: recovered the autosave of {}",
                    iso_utc(tmp_time)
                ));
            } else {
                let _ = fs::remove_file(&tmp);
                warnings.push(format!("{name}: discarded an unfinished autosave"));
            }
        }
        let json = fs::read_to_string(&path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => format!("there is no show named {name}"),
            _ => format!("cannot read {name}: {e}"),
        })?;
        let (show, migrations) = Show::from_json(&json).map_err(|e| match e {
            // The core names meta.name from inside the file; a copy has another name.
            cmdmx_core::CoreError::ShowTooNew {
                found, supported, ..
            } => format!(
                "{name} was made by a newer CMDMX (schema {found}; this one reads up to {supported})"
            ),
            e => format!("{name}: {e}"),
        })?;
        let stamp = stamp(&path);
        let (mut engine, lost) = Engine::from_show(&show);
        // PAT-52: a missing uuid is filled without a word; a clash is named once.
        let dup = engine.give_uuids(&mut crate::uuid_v4);
        if !dup.is_empty() {
            let list: Vec<String> = dup.iter().map(u32::to_string).collect();
            warnings.push(format!(
                "{name}: fixture(s) {} had a uuid another fixture holds; each got a new one",
                list.join(", ")
            ));
        }
        if !lost.is_empty() || !migrations.is_empty() {
            let bak = suffixed(&path, ".bak");
            warnings.push(match fs::copy(&path, &bak) {
                Ok(_) => format!("{name}: the original file is kept as {name}{EXT}.bak"),
                Err(e) => format!("{name}: could not keep the original as {name}{EXT}.bak: {e}"),
            });
        }
        warnings.extend(lost.into_iter().map(|w| format!("{name}: {w}")));
        warnings.extend(
            migrations
                .into_iter()
                .map(|m| format!("{name}: migrated {m}")),
        );
        let mut meta = show.meta.clone();
        meta.name = name.into();
        Ok(Opened {
            name: name.into(),
            engine,
            meta,
            show: Some(show),
            warnings,
            keep_output: false,
            stamp,
            before: None,
        })
    }

    /// The name in `state.json`.
    pub fn last(&self) -> Option<String> {
        let json = fs::read_to_string(self.state_file()).ok()?;
        let v: serde_json::Value = serde_json::from_str(&json).ok()?;
        Some(v.get("last_show")?.as_str()?.to_string())
    }

    pub fn remember(&self, name: &str) -> io::Result<()> {
        update_state(self.state_file(), "last_show", name.into())
    }

    /// SHW-10: the last show; else (also when it is refused) Demo from its file, else the
    /// built-in Demo. A refused file is only reported, never written (`Opened::show` is `None`
    /// for the built Demo, and a refused show is never the one that autosaves).
    pub fn start(&self, demo: impl FnOnce() -> Engine, wall: &str) -> Opened {
        let mut warnings = Vec::new();
        let mut opened = None;
        for name in self.last().into_iter().chain([DEMO.to_string()]) {
            match self.open(&name) {
                Ok(o) => {
                    opened = Some(o);
                    break;
                }
                // A show that is merely gone is not worth a warning; a refused one is.
                Err(e) if self.exists(&name) => warnings.push(e),
                Err(_) => {}
            }
        }
        let mut opened = opened.unwrap_or_else(|| {
            // A Demo file that was refused is never overwritten: take the first free name.
            let name = (2..)
                .map(|n| format!("{DEMO} {n}"))
                .find(|n| !self.exists(n))
                .filter(|_| self.exists(DEMO))
                .unwrap_or_else(|| DEMO.into());
            Opened {
                meta: new_meta(&name, wall),
                name,
                engine: demo(),
                show: None,
                warnings: Vec::new(),
                keep_output: false,
                stamp: None,
                before: None,
            }
        });
        warnings.append(&mut opened.warnings);
        opened.warnings = warnings;
        opened
    }
}

/// SHW-15: what `show.*` asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum ShowRequest {
    List,
    New {
        name: String,
        /// SHW-19/20: what to take over from the open show.
        keep: Keep,
    },
    Open {
        name: String,
        /// SHW-24: run this Mac's output nodes instead of those in the file.
        keep_output: bool,
    },
    SaveAs {
        name: String,
    },
    /// SHW-21: write the show under a new name; the open show stays open.
    SaveCopy {
        name: String,
    },
    /// SHW-22: rename a show; the open one is written under the new name first.
    Rename {
        name: String,
        to: String,
    },
    /// SHW-22: move a show to the Trash; the open one is refused.
    Delete {
        name: String,
    },
    /// SHW-27: read another show's contents; handed to the tick with the show in memory.
    MergeRead {
        name: String,
    },
    /// MED-07: write the open show and the media files it uses into the folder `path`.
    Collect {
        path: String,
    },
    /// SHW-31: merge from another show (or only plan it).
    Merge {
        name: String,
        request: cmdmx_core::merge::Request,
        dry_run: bool,
    },
}

/// SHW-15: the `show` part of the snapshot and the `show` delta.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShowState {
    pub name: String,
    pub saved_at: Option<String>,
    pub autosave_ok: bool,
}

/// SHW-11: a copy of the show for the saver thread.
pub struct Job {
    pub path: PathBuf,
    pub json: String,
    pub show: Show,
    /// SHW-21: a Save Copy job; its client notice and fresh list follow the write.
    pub copy: bool,
    /// SHW-22: move this file and its `.bak` to `path` before writing.
    pub from: Option<PathBuf>,
    /// SHW-23: `Some(stamp)` when `path` was the open file, with this known stamp, when the job
    /// was made; `None` = no outside check.
    pub known: Option<Option<Stamp>>,
    /// SHW-48: copy the stage file of this show file to that of `path` after the write.
    pub stage_from: Option<PathBuf>,
}

/// SHW-11/13: the saver's answer to one [`Job`]; `at` is when the write ended.
pub struct Done {
    pub show: Show,
    pub result: Result<(), String>,
    pub at: String,
    /// SHW-21: copied from the [`Job`].
    pub copy: bool,
    /// SHW-23: the warning when a file changed outside was moved aside before this write.
    pub kept: Option<String>,
    /// SHW-22: copied from the [`Job`]; a file was moved.
    pub from: Option<PathBuf>,
    /// SHW-48: the warning when the stage file could not be moved or copied.
    pub stage: Option<String>,
}

/// SHW-11/13: decides when the open show needs writing; the tick owns it, the saver writes.
pub struct Autosave {
    path: PathBuf,
    meta: Meta,
    /// The last show known to be on disk (as read, or as written successfully).
    saved: Option<Show>,
    checked: f64,
    saved_at: Option<String>,
    ok: bool,
}

impl Autosave {
    pub fn new(path: PathBuf, meta: Meta, saved: Option<Show>, now: f64) -> Autosave {
        Autosave {
            path,
            meta,
            // The file is there: it was saved when it says so.
            saved_at: saved.as_ref().map(|s| s.meta.modified.clone()),
            saved,
            checked: now,
            ok: true,
        }
    }

    /// Show data only: live state is not in `to_show`, and `meta` is left out of the comparison.
    fn changed(&self, engine: &Engine, wall: &str) -> Option<Job> {
        let known = self.saved.as_ref().map(|s| s.meta.clone());
        let mut show = engine.to_show(known.unwrap_or_else(|| self.meta.clone()));
        if self.saved.as_ref() == Some(&show) {
            return None;
        }
        show.meta = Meta {
            modified: wall.into(),
            ..self.meta.clone()
        };
        Some(Job {
            path: self.path.clone(),
            json: show.to_json(),
            show,
            copy: false,
            from: None,
            known: None,
            stage_from: None,
        })
    }

    /// SHW-22: the open show carries on under `name`: its file moves, then it is written.
    pub fn rename(&mut self, path: PathBuf, name: &str, engine: &Engine, wall: &str) -> Job {
        let from = std::mem::replace(&mut self.path, path);
        self.meta.name = name.into();
        let show = engine.to_show(Meta {
            modified: wall.into(),
            ..self.meta.clone()
        });
        Job {
            path: self.path.clone(),
            json: show.to_json(),
            show,
            copy: false,
            from: Some(from),
            known: None,
            stage_from: None,
        }
    }

    /// At most every 5 s; a failed save is retried by the same rule (SHW-13).
    pub fn poll(&mut self, engine: &Engine, now: f64, wall: &str) -> Option<Job> {
        if now - self.checked < AUTOSAVE_EVERY {
            return None;
        }
        self.checked = now;
        self.changed(engine, wall)
    }

    /// Before a show switch: no wait (SHW-11).
    pub fn flush(&mut self, engine: &Engine, wall: &str) -> Option<Job> {
        self.changed(engine, wall)
    }

    /// The saver's answer. Returns a warning on the first failure of a streak and a
    /// notice on the first success after one (SHW-13).
    pub fn finished(&mut self, done: Done) -> Option<NodeMessage> {
        use NodeMessage::{Notice, Warning};
        let name = done.show.meta.name.clone();
        if name != self.meta.name {
            // The flush of a show we have left: report a failure, change nothing here.
            return done
                .result
                .err()
                .map(|e| Warning(format!("saving {name} failed: {e}")));
        }
        match done.result {
            Ok(()) => {
                let was_failing = !std::mem::replace(&mut self.ok, true);
                self.saved_at = Some(done.at);
                self.saved = Some(done.show);
                was_failing.then(|| Notice(format!("autosave of {name} works again")))
            }
            Err(e) => {
                let first = std::mem::replace(&mut self.ok, false);
                first.then(|| {
                    Warning(format!(
                        "autosave of {name} failed: {e}; retrying every 5 s"
                    ))
                })
            }
        }
    }

    pub fn state(&self) -> ShowState {
        ShowState {
            name: self.meta.name.clone(),
            saved_at: self.saved_at.clone(),
            autosave_ok: self.ok,
        }
    }
}

/// SHW-11: the thread that does the disk writes, so the tick never waits. A panic in a write
/// is caught and comes back as a failed save.
pub fn spawn_saver(shows: Arc<Shows>) -> io::Result<(Sender<Job>, Receiver<Done>)> {
    let (jobs, job_rx) = channel::<Job>();
    let (done_tx, done) = channel();
    std::thread::Builder::new()
        .name("show-saver".into())
        .spawn(move || {
            // The stamp of the last file this thread wrote, per path.
            let mut last: Option<(PathBuf, Stamp)> = None;
            for job in job_rx {
                let mut kept = None;
                let mut stage = None;
                let result = catch_unwind(AssertUnwindSafe(|| {
                    match job.from.as_deref().filter(|f| *f != job.path) {
                        Some(from) => move_with_bak(from, &job.path).map(|()| {
                            stage = carry_stage(from, &job.path, false); // SHW-48
                        }),
                        None => Ok(()),
                    }
                    .and_then(|()| match job.copy {
                        true => Ok(()),
                        false => {
                            let mine = last.as_ref().filter(|l| l.0 == job.path).map(|l| l.1);
                            shows
                                .keep_aside(&job.path, job.known, mine)
                                .map(|k| kept = k)
                        }
                    })
                    .and_then(|()| write_atomic(&job.path, &job.json))
                    .map(|()| {
                        if let Some(from) = &job.stage_from {
                            stage = carry_stage(from, &job.path, true); // SHW-48
                        }
                        if !job.copy {
                            last = shows.wrote(&job.path).map(|st| (job.path.clone(), st));
                        }
                    })
                }))
                .unwrap_or_else(|_| Err(io::Error::other("the writer panicked")))
                .map_err(|e| e.to_string());
                let at = iso_utc(SystemTime::now());
                if done_tx
                    .send(Done {
                        show: job.show,
                        result,
                        at,
                        copy: job.copy,
                        kept,
                        from: job.from,
                        stage,
                    })
                    .is_err()
                {
                    return;
                }
            }
        })?;
    Ok((jobs, done))
}

#[cfg(test)]
#[allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]
mod tests {
    use super::*;
    use cmdmx_core::engine::Engine;
    use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    const WALL: &str = "2026-10-18T09:00:00Z";

    /// A fresh, empty folder per test.
    fn tmp(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cmdmx-shw-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn shows(test: &str) -> Shows {
        let dir = tmp(test);
        Shows::new(dir.join("Shows"), dir.join("state.json"))
    }

    fn demo() -> Engine {
        crate::demo_engine().unwrap()
    }

    fn meta(name: &str) -> Meta {
        Meta {
            name: name.into(),
            created: WALL.into(),
            modified: WALL.into(),
            app_version: "0.1.0".into(),
        }
    }

    /// Write `engine` as show `name` the way autosave would.
    fn save(shows: &Shows, name: &str, engine: &Engine) -> String {
        let json = engine.to_show(meta(name)).to_json();
        write_atomic(&shows.path(name), &json).unwrap();
        json
    }

    fn set_mtime(path: &Path, secs_ago: u64) {
        let t = SystemTime::now() - Duration::from_secs(secs_ago);
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    fn tmp_path(shows: &Shows, name: &str) -> PathBuf {
        let mut p = shows.path(name).into_os_string();
        p.push(".tmp");
        PathBuf::from(p)
    }

    fn bak_path(shows: &Shows, name: &str) -> PathBuf {
        let mut p = shows.path(name).into_os_string();
        p.push(".bak");
        PathBuf::from(p)
    }

    // ---- SHW-09 --------------------------------------------------------------

    #[test]
    fn shw_09_name_rules() {
        for ok in ["Kerk", "Kerst 2026", "a", &"x".repeat(64)] {
            assert!(valid_name(ok).is_ok(), "{ok:?}");
        }
        for bad in ["", &"x".repeat(65), "a/b", "a:b", ".hidden"] {
            assert!(valid_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn shw_09_show_file_name_and_folder() {
        let s = shows("folder");
        assert!(s.path("Kerk").ends_with("Shows/Kerk.cmdmx.json"));
        save(&s, "Kerk", &demo());
        assert!(
            s.path("Kerk").is_file(),
            "the folder is created when missing"
        );
    }

    #[test]
    fn shw_09_list_holds_shows_sorted_ignoring_case() {
        let s = shows("list");
        for name in ["Zondag", "avond", "Kerk"] {
            save(&s, name, &demo());
        }
        fs::write(s.path("Kerk").with_file_name("notes.txt"), "x").unwrap();
        fs::write(tmp_path(&s, "Kerk"), "x").unwrap();
        let list = s.list();
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["avond", "Kerk", "Zondag"]);
        assert!(list[0].modified.ends_with('Z') && list[0].modified.len() == 20);
    }

    #[test]
    fn shw_09_names_are_unique_ignoring_case() {
        let s = shows("unique");
        save(&s, "Kerk", &demo());
        assert!(s.exists("Kerk"));
        assert!(s.exists("kerk"));
        assert!(!s.exists("Kerst"));
    }

    #[test]
    fn shw_09_last_show_is_remembered() {
        let s = shows("remember");
        assert_eq!(s.last(), None);
        s.remember("Kerk").unwrap();
        assert_eq!(s.last().as_deref(), Some("Kerk"));
        let again = Shows::new(s.path("x").parent().unwrap().into(), s.state_file().into());
        assert_eq!(again.last().as_deref(), Some("Kerk"));
    }

    // ---- SHW-10 --------------------------------------------------------------

    #[test]
    fn shw_10_start_opens_the_last_show() {
        let s = shows("start-last");
        let mut e = demo();
        e.patch_name(101, "Left wash").unwrap();
        save(&s, "Kerk", &e);
        s.remember("Kerk").unwrap();
        let opened = s.start(demo, WALL);
        assert_eq!(opened.name, "Kerk");
        assert_eq!(opened.engine.fixture(101).unwrap().name, "Left wash");
        assert!(opened.warnings.is_empty(), "{:?}", opened.warnings);
    }

    #[test]
    fn shw_10_without_a_last_show_the_demo_is_built() {
        let s = shows("start-none");
        let opened = s.start(demo, WALL);
        assert_eq!(opened.name, "Demo");
        assert!(
            opened.show.is_none(),
            "not on disk yet: the first autosave writes it"
        );
        assert_eq!(opened.engine.fixtures().count(), demo().fixtures().count());
        assert_eq!(opened.meta.created, WALL);
    }

    #[test]
    fn shw_10_an_existing_demo_file_is_opened_not_rebuilt() {
        let s = shows("start-demo-file");
        let mut e = demo();
        e.patch_name(101, "From the file").unwrap();
        save(&s, "Demo", &e);
        let opened = s.start(demo, WALL);
        assert_eq!(opened.name, "Demo");
        assert_eq!(opened.engine.fixture(101).unwrap().name, "From the file");
    }

    #[test]
    fn shw_10_a_missing_last_show_falls_back_to_demo() {
        let s = shows("start-missing");
        s.remember("Gone").unwrap();
        assert_eq!(s.start(demo, WALL).name, "Demo");
    }

    #[test]
    fn shw_10_a_refused_last_show_falls_back_to_demo_and_is_never_written() {
        let s = shows("start-refused");
        let json = save(&s, "Kerk", &demo()).replace(
            &format!("\"schema_version\": {SCHEMA_VERSION}"),
            &format!("\"schema_version\": {}", SCHEMA_VERSION + 1),
        );
        fs::write(s.path("Kerk"), &json).unwrap();
        s.remember("Kerk").unwrap();
        let opened = s.start(demo, WALL);
        assert_eq!(opened.name, "Demo");
        assert!(
            opened
                .warnings
                .iter()
                .any(|w| w.contains("Kerk") && w.contains("newer")),
            "{:?}",
            opened.warnings
        );
        assert_eq!(fs::read_to_string(s.path("Kerk")).unwrap(), json);
        assert!(!bak_path(&s, "Kerk").exists());
    }

    // ---- SHW-11 --------------------------------------------------------------

    #[test]
    fn shw_11_write_atomic_replaces_and_leaves_no_tmp() {
        let s = shows("atomic");
        write_atomic(&s.path("Kerk"), "one").unwrap();
        write_atomic(&s.path("Kerk"), "two").unwrap();
        assert_eq!(fs::read_to_string(s.path("Kerk")).unwrap(), "two");
        assert!(!tmp_path(&s, "Kerk").exists());
    }

    /// An autosave for show "Kerk" whose file holds `engine` as it is now.
    fn autosave(s: &Shows, engine: &Engine) -> Autosave {
        let show = engine.to_show(meta("Kerk"));
        Autosave::new(s.path("Kerk"), meta("Kerk"), Some(show), 0.0)
    }

    #[test]
    fn shw_11_autosave_writes_show_changes_within_five_seconds() {
        let s = shows("autosave-change");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        assert!(a.poll(&e, 1.0, WALL).is_none(), "nothing changed");
        e.patch_name(101, "Left wash").unwrap();
        assert!(a.poll(&e, 2.0, WALL).is_none(), "checked every 5 s");
        let job = a.poll(&e, 5.0, "2026-10-18T09:00:05Z").unwrap();
        assert_eq!(job.path, s.path("Kerk"));
        assert_eq!(job.show.meta.modified, "2026-10-18T09:00:05Z");
        assert_eq!(job.show.meta.created, WALL);
        assert_eq!(job.json, job.show.to_json());
        assert!(job.json.contains("Left wash"));
    }

    #[test]
    fn shw_15_an_opened_show_was_saved_when_its_file_says() {
        let s = shows("saved-at");
        let a = autosave(&s, &demo());
        assert_eq!(a.state().saved_at.as_deref(), Some(WALL));
    }

    #[test]
    fn shw_11_live_state_is_not_a_show_change() {
        let s = shows("autosave-live");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        e.set_fader(1, 0.7, 0.0).unwrap();
        e.set_grand_master(0.5).unwrap();
        e.select_group(1).unwrap();
        e.tick(1.0);
        assert!(a.poll(&e, 5.0, WALL).is_none());
    }

    #[test]
    fn shw_11_a_written_show_is_not_written_again() {
        let s = shows("autosave-done");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        e.patch_name(101, "Left wash").unwrap();
        let job = a.poll(&e, 5.0, WALL).unwrap();
        assert!(a
            .finished(Done {
                show: job.show,
                result: Ok(()),
                at: WALL.into(),
                copy: false,
                kept: None,
                stage: None,
                from: None,
            })
            .is_none());
        assert!(a.poll(&e, 10.0, WALL).is_none());
        assert_eq!(a.state().saved_at.as_deref(), Some(WALL));
    }

    #[test]
    fn shw_11_flush_writes_at_once_but_only_a_change() {
        let s = shows("autosave-flush");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        assert!(a.flush(&e, WALL).is_none());
        e.patch_name(101, "Left wash").unwrap();
        assert!(a.flush(&e, WALL).is_some(), "no 5 s wait before a switch");
    }

    #[test]
    fn shw_11_a_new_show_without_a_file_is_written_on_the_first_poll() {
        let s = shows("autosave-new");
        let e = demo();
        let mut a = Autosave::new(s.path("Demo"), meta("Demo"), None, 0.0);
        assert_eq!(a.state().saved_at, None);
        assert!(a.poll(&e, 5.0, WALL).is_some());
    }

    #[test]
    fn shw_11_saver_thread_writes_the_job() {
        let s = Arc::new(shows("saver"));
        let e = demo();
        let mut a = Autosave::new(s.path("Demo"), meta("Demo"), None, 0.0);
        let job = a.poll(&e, 5.0, WALL).unwrap();
        let json = job.json.clone();
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(job).unwrap();
        let done = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert!(done.at.ends_with('Z'));
        assert_eq!(fs::read_to_string(s.path("Demo")).unwrap(), json);
    }

    // ---- SHW-12 --------------------------------------------------------------

    #[test]
    fn shw_12_a_lossy_load_keeps_the_original_as_bak() {
        let s = shows("bak");
        let json = save(&s, "Kerk", &demo());
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v["groups"][0]["items"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("999"));
        let broken = Show::from_json(&v.to_string()).unwrap().0.to_json();
        fs::write(s.path("Kerk"), &broken).unwrap();
        let opened = s.open("Kerk").unwrap();
        assert!(opened.warnings.iter().any(|w| w.contains("999")));
        assert!(
            opened.warnings.iter().any(|w| w.contains(".bak")),
            "{:?}",
            opened.warnings
        );
        assert_eq!(fs::read_to_string(bak_path(&s, "Kerk")).unwrap(), broken);
    }

    #[test]
    fn shw_12_a_clean_load_makes_no_bak() {
        let s = shows("no-bak");
        save(&s, "Kerk", &demo());
        let opened = s.open("Kerk").unwrap();
        assert!(opened.warnings.is_empty(), "{:?}", opened.warnings);
        assert!(opened.show.is_some());
        assert!(!bak_path(&s, "Kerk").exists());
    }

    // ---- SHW-13 --------------------------------------------------------------

    #[test]
    fn shw_13_a_failing_autosave_warns_once_and_retries() {
        let s = shows("autosave-fail");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        e.patch_name(101, "Left wash").unwrap();
        let fail = |a: &mut Autosave, job: Job| {
            a.finished(Done {
                show: job.show,
                result: Err("disk full".into()),
                at: WALL.into(),
                copy: false,
                kept: None,
                stage: None,
                from: None,
            })
        };
        let job = a.poll(&e, 5.0, WALL).unwrap();
        let warning = format!("{:?}", fail(&mut a, job).unwrap());
        assert!(warning.contains("disk full"), "{warning}");
        assert!(!a.state().autosave_ok);
        let job = a.poll(&e, 10.0, WALL).expect("retried after 5 s");
        assert!(fail(&mut a, job).is_none(), "warned once");
        let job = a.poll(&e, 15.0, WALL).unwrap();
        let back = a.finished(Done {
            show: job.show,
            result: Ok(()),
            at: WALL.into(),
            copy: false,
            kept: None,
            stage: None,
            from: None,
        });
        assert!(
            format!("{:?}", back.unwrap()).contains("works again"),
            "said once when it works again"
        );
        assert!(a.state().autosave_ok);
        e.patch_name(101, "Right wash").unwrap();
        let job = a.poll(&e, 20.0, WALL).unwrap();
        assert!(
            fail(&mut a, job).is_some(),
            "fails anew after it worked: warn again"
        );
    }

    #[test]
    fn shw_13_works_again_is_a_notice() {
        let s = shows("autosave-again-notice");
        let mut e = demo();
        let mut a = autosave(&s, &e);
        e.patch_name(101, "Left wash").unwrap();
        let done = |job: Job, result: Result<(), String>| Done {
            show: job.show,
            result,
            at: WALL.into(),
            copy: false,
            kept: None,
            stage: None,
            from: None,
        };
        let job = a.poll(&e, 5.0, WALL).unwrap();
        let failed = a.finished(done(job, Err("disk full".into())));
        assert!(
            matches!(&failed, Some(NodeMessage::Warning(w)) if w.contains("disk full")),
            "a failing save stays a warning: {failed:?}"
        );
        let job = a.poll(&e, 10.0, WALL).unwrap();
        let back = a.finished(done(job, Ok(())));
        assert!(
            matches!(&back, Some(NodeMessage::Notice(n)) if n == "autosave of Kerk works again"),
            "works again is good news, a notice: {back:?}"
        );
    }

    // ---- SHW-14 --------------------------------------------------------------

    #[test]
    fn shw_14_a_newer_valid_tmp_is_recovered() {
        let s = shows("recover");
        save(&s, "Kerk", &demo());
        set_mtime(&s.path("Kerk"), 60);
        let mut e = demo();
        e.patch_name(101, "Unsaved").unwrap();
        fs::write(tmp_path(&s, "Kerk"), e.to_show(meta("Kerk")).to_json()).unwrap();
        let opened = s.open("Kerk").unwrap();
        assert_eq!(opened.engine.fixture(101).unwrap().name, "Unsaved");
        assert!(
            opened.warnings.iter().any(|w| w.contains("recovered")),
            "{:?}",
            opened.warnings
        );
        assert!(!tmp_path(&s, "Kerk").exists());
        assert!(fs::read_to_string(s.path("Kerk"))
            .unwrap()
            .contains("Unsaved"));
    }

    #[test]
    fn shw_14_an_invalid_or_older_tmp_is_deleted() {
        let s = shows("tmp-delete");
        save(&s, "Kerk", &demo());
        fs::write(tmp_path(&s, "Kerk"), "{\"truncat").unwrap();
        let opened = s.open("Kerk").unwrap();
        assert_eq!(opened.warnings.len(), 1, "{:?}", opened.warnings);
        assert!(!tmp_path(&s, "Kerk").exists());

        let mut e = demo();
        e.patch_name(101, "Old").unwrap();
        fs::write(tmp_path(&s, "Kerk"), e.to_show(meta("Kerk")).to_json()).unwrap();
        set_mtime(&tmp_path(&s, "Kerk"), 60);
        let opened = s.open("Kerk").unwrap();
        assert_ne!(opened.engine.fixture(101).unwrap().name, "Old");
        assert!(!tmp_path(&s, "Kerk").exists());
    }

    #[test]
    fn shw_10_a_refused_demo_file_is_never_written_either() {
        let s = shows("start-refused-demo");
        let json = save(&s, "Demo", &demo()).replace(
            &format!("\"schema_version\": {SCHEMA_VERSION}"),
            &format!("\"schema_version\": {}", SCHEMA_VERSION + 1),
        );
        fs::write(s.path("Demo"), &json).unwrap();
        let opened = s.start(demo, WALL);
        assert_eq!(opened.name, "Demo 2", "the built Demo gets a free name");
        assert!(opened.show.is_none());
        assert!(
            opened.warnings.iter().any(|w| w.contains("newer")),
            "{:?}",
            opened.warnings
        );
        assert_eq!(fs::read_to_string(s.path("Demo")).unwrap(), json);
    }

    #[test]
    fn shw_09_open_keeps_the_name_as_the_file_has_it() {
        let s = shows("case");
        save(&s, "Kerk", &demo());
        let opened = s.open("kerk").unwrap();
        assert_eq!(opened.name, "Kerk");
        assert_eq!(opened.meta.name, "Kerk");
    }

    #[test]
    fn shw_04_a_refusal_names_the_file_not_the_name_inside_it() {
        // A copy of Kerk saved by a newer version under another file name (SHW-c run).
        let s = shows("refused-copy");
        let json = save(&s, "Kerk", &demo()).replace(
            &format!("\"schema_version\": {SCHEMA_VERSION}"),
            &format!("\"schema_version\": {}", SCHEMA_VERSION + 1),
        );
        fs::write(s.path("Toekomst"), json).unwrap();
        let err = s.open("Toekomst").unwrap_err();
        assert!(err.contains("Toekomst") && err.contains("newer"), "{err}");
        assert!(!err.contains("Kerk"), "{err}");
    }

    #[test]
    fn brd_06_the_refusal_names_cmdmx() {
        let s = shows("refused-brand");
        let json = save(&s, "Kerk", &demo()).replace(
            &format!("\"schema_version\": {SCHEMA_VERSION}"),
            &format!("\"schema_version\": {}", SCHEMA_VERSION + 1),
        );
        fs::write(s.path("Toekomst"), json).unwrap();
        let err = s.open("Toekomst").unwrap_err();
        assert!(err.contains("made by a newer CMDMX"), "{err}");
    }

    #[test]
    fn shw_14_open_of_an_unknown_show_is_refused() {
        let s = shows("unknown");
        assert!(s.open("Nope").unwrap_err().contains("Nope"));
    }

    // ---- SHW-22 --------------------------------------------------------------

    #[test]
    fn shw_22_rename_moves_the_file_and_its_bak() {
        let s = shows("rename");
        let json = save(&s, "Kerk oud", &demo());
        fs::write(bak_path(&s, "Kerk oud"), "old").unwrap();
        s.rename("Kerk oud", "Kerk archief").unwrap();
        assert!(!s.path("Kerk oud").exists());
        assert!(!bak_path(&s, "Kerk oud").exists());
        assert_eq!(fs::read_to_string(s.path("Kerk archief")).unwrap(), json);
        assert_eq!(
            fs::read_to_string(bak_path(&s, "Kerk archief")).unwrap(),
            "old"
        );
    }

    #[test]
    fn shw_22_rename_refuses_an_unknown_show_and_a_taken_name() {
        let s = shows("rename-refused");
        save(&s, "Kerk", &demo());
        let zondag = save(&s, "Zondag", &demo());
        assert!(s.rename("Nope", "Iets").unwrap_err().contains("Nope"));
        let err = s.rename("Kerk", "zondag").unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(fs::read_to_string(s.path("Zondag")).unwrap(), zondag);
        assert!(s.path("Kerk").is_file(), "a refused rename moves nothing");
    }

    #[test]
    fn shw_22_delete_moves_the_file_and_its_bak_to_the_trash() {
        let s = shows("trash");
        let trash = s.path("x").parent().unwrap().join("Trash");
        save(&s, "Kerk oud", &demo());
        fs::write(bak_path(&s, "Kerk oud"), "old").unwrap();
        s.trash("Kerk oud").unwrap();
        assert!(!s.path("Kerk oud").exists());
        assert!(!bak_path(&s, "Kerk oud").exists());
        assert!(trash.join("Kerk oud.cmdmx.json").is_file());
        assert!(trash.join("Kerk oud.cmdmx.json.bak").is_file());
        // A second show of that name never overwrites the first in the Trash.
        save(&s, "Kerk oud", &demo());
        s.trash("Kerk oud").unwrap();
        assert!(trash.join("Kerk oud 2.cmdmx.json").is_file());
        assert!(s.list().is_empty(), "the Trash folder holds no shows");
        assert!(s.trash("Nope").unwrap_err().contains("Nope"));
    }

    #[test]
    fn shw_22_the_trash_can_be_the_users_trash() {
        let s = shows("trash-home");
        let home_trash = s.state_file().parent().unwrap().join(".Trash");
        let s = s.with_trash(home_trash.clone());
        save(&s, "Kerk", &demo());
        s.trash("Kerk").unwrap();
        assert!(home_trash.join("Kerk.cmdmx.json").is_file());
    }

    #[test]
    fn shw_22_the_folder_is_known() {
        let s = shows("dir");
        assert_eq!(s.dir(), s.path("x").parent().unwrap());
    }

    #[test]
    fn shw_22_renaming_the_open_show_moves_its_file_and_bak_then_writes_it() {
        let s = Arc::new(shows("rename-open"));
        save(&s, "Demo", &demo());
        fs::write(bak_path(&s, "Demo"), "bak").unwrap();
        let mut e = demo();
        let mut a = Autosave::new(
            s.path("Demo"),
            meta("Demo"),
            Some(e.to_show(meta("Demo"))),
            0.0,
        );
        e.patch_name(101, "Left wash").unwrap();
        let job = a.rename(s.path("Kerk"), "Kerk", &e, WALL);
        assert_eq!(a.state().name, "Kerk");
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(job).unwrap();
        let done = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert!(a.finished(done).is_none());
        assert!(!s.path("Demo").exists());
        assert!(!bak_path(&s, "Demo").exists());
        assert_eq!(fs::read_to_string(bak_path(&s, "Kerk")).unwrap(), "bak");
        let saved = Show::from_json(&fs::read_to_string(s.path("Kerk")).unwrap())
            .unwrap()
            .0;
        assert_eq!(saved.meta.name, "Kerk");
        assert_eq!(saved.meta.created, WALL, "the same show, renamed");
        assert!(fs::read_to_string(s.path("Kerk"))
            .unwrap()
            .contains("Left wash"));
        assert!(
            a.poll(&e, 10.0, WALL).is_none(),
            "written under the new name: nothing left to save"
        );
    }

    #[test]
    fn shw_22_renaming_an_open_show_that_has_no_file_yet_writes_it() {
        let s = Arc::new(shows("rename-unsaved"));
        let e = demo();
        let mut a = Autosave::new(s.path("Demo"), meta("Demo"), None, 0.0);
        let job = a.rename(s.path("Kerk"), "Kerk", &e, WALL);
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(job).unwrap();
        let done = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert!(s.path("Kerk").is_file());
        assert!(!s.path("Demo").exists());
    }

    // ---- SHW-23 --------------------------------------------------------------

    /// Kerk on disk, opened and known as the open show.
    fn open_kerk(test: &str) -> (Arc<Shows>, Opened) {
        let s = shows(test);
        save(&s, "Kerk", &demo());
        let opened = s.open("Kerk").unwrap();
        assert!(opened.stamp.is_some(), "an opened file is stamped");
        assert!(opened.before.is_none());
        s.set_open("Kerk", opened.stamp);
        (Arc::new(s), opened)
    }

    /// Someone copies another version of the show over its file.
    fn copy_over(s: &Shows, name: &str) -> String {
        let mut e = demo();
        e.patch_name(101, "From home").unwrap();
        let json = e.to_show(meta(name)).to_json();
        fs::write(s.path(name), &json).unwrap();
        set_mtime(&s.path(name), 60);
        json
    }

    #[test]
    fn shw_23_only_the_open_shows_file_is_watched() {
        let (s, _) = open_kerk("outside-open");
        save(&s, "Zondag", &demo());
        assert_eq!(s.outside("Kerk"), Some(false));
        assert_eq!(s.outside("kerk"), Some(false), "names ignore case");
        assert_eq!(s.outside("Zondag"), None, "not the open show");
        copy_over(&s, "Kerk");
        assert_eq!(s.outside("Kerk"), Some(true));
    }

    #[test]
    fn shw_23_show_list_tells_once_per_change() {
        let (s, _) = open_kerk("outside-notice");
        assert_eq!(s.outside_notice(), None);
        copy_over(&s, "Kerk");
        let n = s.outside_notice().unwrap();
        assert!(
            n.contains("Kerk.cmdmx.json was changed outside CMDMX: Open Kerk to load it"),
            "{n}"
        );
        assert_eq!(s.outside_notice(), None, "once");
        set_mtime(&s.path("Kerk"), 30);
        assert!(s.outside_notice().is_some(), "a new change tells again");
    }

    #[test]
    fn shw_23_an_autosave_keeps_a_file_changed_outside_aside() {
        let (s, opened) = open_kerk("outside-autosave");
        let copied = copy_over(&s, "Kerk");
        let mut e = opened.engine;
        let mut a = Autosave::new(s.path("Kerk"), opened.meta, opened.show, 0.0);
        e.patch_name(101, "At church").unwrap();
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        let mut job = a.poll(&e, 5.0, WALL).unwrap();
        job.known = s.known(&job.path); // as `hand_off` does
        jobs.send(job).unwrap();
        let d = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(d.result.is_ok(), "{:?}", d.result);
        let kept = d.kept.clone().unwrap();
        assert!(
            kept.starts_with("Kerk.cmdmx.json was changed outside CMDMX: kept as Kerk outside 20"),
            "{kept}"
        );
        let aside = kept.split("kept as ").nth(1).unwrap();
        assert_eq!(fs::read_to_string(s.path(aside)).unwrap(), copied);
        assert!(fs::read_to_string(s.path("Kerk"))
            .unwrap()
            .contains("At church"));
        a.finished(d);
        // Its own write is not a change from outside.
        assert_eq!(s.outside("Kerk"), Some(false));
        e.patch_name(101, "Again").unwrap();
        let mut job = a.poll(&e, 10.0, WALL).unwrap();
        job.known = s.known(&job.path); // as `hand_off` does
        jobs.send(job).unwrap();
        let d = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(d.result.is_ok(), "{:?}", d.result);
        assert!(d.kept.is_none(), "{:?}", d.kept);
    }

    #[test]
    fn shw_23_the_last_flush_of_a_show_that_is_left_is_still_checked() {
        let (s, opened) = open_kerk("outside-switch");
        let mut e = opened.engine;
        let mut a = Autosave::new(s.path("Kerk"), opened.meta, opened.show, 0.0);
        e.patch_name(101, "Not saved yet").unwrap();
        // The switch: the flush is made while Kerk is open, the next show is set at once.
        let mut job = a.flush(&e, WALL).unwrap();
        job.known = s.known(&job.path);
        assert!(job.known.is_some(), "Kerk is the open file");
        s.set_open("Zondag", None);
        let copied = copy_over(&s, "Kerk");
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(job).unwrap();
        let d = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(d.result.is_ok(), "{:?}", d.result);
        let kept = d.kept.expect("kept aside, never overwritten");
        let aside = kept.split("kept as ").nth(1).unwrap();
        assert_eq!(fs::read_to_string(s.path(aside)).unwrap(), copied);
        assert_eq!(
            s.known(&s.path("Kerk")),
            None,
            "Kerk is no longer the open file"
        );
    }

    #[test]
    fn shw_23_a_job_made_before_the_last_write_is_not_an_outside_change() {
        let (s, opened) = open_kerk("outside-queued");
        let mut e = opened.engine;
        let mut a = Autosave::new(s.path("Kerk"), opened.meta, opened.show, 0.0);
        e.patch_name(101, "One").unwrap();
        let mut first = a.poll(&e, 5.0, WALL).unwrap();
        first.known = s.known(&first.path);
        e.patch_name(101, "Two").unwrap();
        // A slow disk: the second job is made before the saver answered the first.
        let mut second = a.poll(&e, 10.0, WALL).unwrap();
        second.known = s.known(&second.path);
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(first).unwrap();
        jobs.send(second).unwrap();
        for _ in 0..2 {
            let d = done.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(d.result.is_ok(), "{:?}", d.result);
            assert!(d.kept.is_none(), "our own write: {:?}", d.kept);
        }
    }

    #[test]
    fn shw_23_a_renamed_open_show_is_still_its_own_file() {
        let (s, opened) = open_kerk("outside-rename");
        let mut a = Autosave::new(s.path("Kerk"), opened.meta, opened.show, 0.0);
        let job = a.rename(s.path("Kerk 16 nov"), "Kerk 16 nov", &opened.engine, WALL);
        s.rename_open("Kerk 16 nov");
        let (jobs, done) = spawn_saver(Arc::clone(&s)).unwrap();
        jobs.send(job).unwrap();
        let d = done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(d.result.is_ok(), "{:?}", d.result);
        assert!(d.kept.is_none(), "{:?}", d.kept);
        assert_eq!(d.from, Some(s.path("Kerk")));
        assert_eq!(s.outside("Kerk 16 nov"), Some(false));
        assert_eq!(s.outside("Kerk"), None);
    }

    #[test]
    fn shw_23_an_aside_name_is_valid_and_free() {
        let s = shows("aside-name");
        let now = SystemTime::now();
        let minute = local_minute(now);
        assert_eq!(minute.len(), 15, "{minute}");
        assert!(
            minute.chars().enumerate().all(|(i, c)| match i {
                4 | 7 => c == '-',
                10 => c == ' ',
                _ => c.is_ascii_digit(),
            }),
            "{minute}"
        );
        let first = s.aside_name("Kerk", "outside", now);
        assert_eq!(first, format!("Kerk outside {minute}"));
        save(&s, &first, &demo());
        assert_eq!(
            s.aside_name("Kerk", "outside", now),
            format!("Kerk outside {minute} 2")
        );
        let name = s.aside_name(&"x".repeat(64), "before open", now);
        assert!(valid_name(&name).is_ok(), "{name}");
        assert!(name.ends_with(&format!(" before open {minute}")), "{name}");
    }

    // ---- times ---------------------------------------------------------------

    #[test]
    fn iso_utc_formats_seconds_since_the_epoch() {
        assert_eq!(iso_utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            iso_utc(UNIX_EPOCH + Duration::from_secs(1_760_000_000)),
            "2025-10-09T08:53:20Z"
        );
        assert_eq!(
            iso_utc(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "2000-02-29T00:00:00Z"
        );
    }

    // ---- PAT-52 uuids on load --------------------------------------------------------------

    fn uuids(e: &Engine) -> Vec<(u32, Option<String>)> {
        e.fixtures().map(|f| (f.id, f.uuid.clone())).collect()
    }

    #[test]
    fn pat_52_an_old_show_gets_a_uuid_per_fixture_on_load_saved_with_the_next_save() {
        let s = shows("pat52-old");
        let json = save(&s, "Kerk", &demo());
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        for f in v["patch"]["fixtures"].as_array_mut().unwrap() {
            f.as_object_mut().unwrap().remove("uuid");
        }
        fs::write(s.path("Kerk"), v.to_string()).unwrap();
        let opened = s.open("Kerk").unwrap();
        let got = uuids(&opened.engine);
        assert!(got.iter().all(|(_, u)| u.is_some()), "{got:?}");
        let distinct: std::collections::BTreeSet<_> = got.iter().map(|(_, u)| u).collect();
        assert_eq!(distinct.len(), got.len());
        assert!(
            !opened.warnings.iter().any(|w| w.contains("uuid")),
            "missing uuids are no warning: {:?}",
            opened.warnings
        );
        let saved = opened.engine.to_show(meta("Kerk")).to_json();
        let v: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert!(v["patch"]["fixtures"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["uuid"].is_string()));
    }

    #[test]
    fn pat_52_a_duplicate_uuid_in_a_file_gets_a_new_one_for_the_later_fixture_and_one_warning() {
        let s = shows("pat52-dup");
        let json = save(&s, "Kerk", &demo());
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let fixtures = v["patch"]["fixtures"].as_array_mut().unwrap();
        let first = fixtures[0]["uuid"].clone();
        assert!(first.is_string(), "the demo has uuids");
        let later_id = fixtures[1]["id"].as_u64().unwrap() as u32;
        fixtures[1]["uuid"] = first.clone();
        fs::write(s.path("Kerk"), v.to_string()).unwrap();
        let opened = s.open("Kerk").unwrap();
        let first_id = v["patch"]["fixtures"][0]["id"].as_u64().unwrap() as u32;
        let e = &opened.engine;
        assert_eq!(e.fixture(first_id).unwrap().uuid.as_deref(), first.as_str());
        let later = e.fixture(later_id).unwrap().uuid.clone().unwrap();
        assert_ne!(Some(later.as_str()), first.as_str());
        let dup_warnings: Vec<_> = opened
            .warnings
            .iter()
            .filter(|w| w.contains("uuid"))
            .collect();
        assert_eq!(dup_warnings.len(), 1, "{:?}", opened.warnings);
    }
}
