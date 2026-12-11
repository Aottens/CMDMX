//! VIS-31: the stage file's I/O: open it, save it a few seconds after a change (a temp file, then a
//! rename over it), and keep a file that cannot be read. Which file is `cmdmx_scene::Follow`'s.

use cmdmx_scene::{unreadable_name, Deck, Stage};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long after the first unsaved change the stage is written.
#[allow(dead_code)] // the scene server (a later build) calls it
pub const SAVE_AFTER: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct StageFile {
    path: Option<PathBuf>,
    /// The file exists but could not be read: it is moved aside before the first save.
    unreadable: bool,
    due: Option<Instant>,
}

impl StageFile {
    #[allow(dead_code)] // the scene server (a later build) calls it
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Saves a pending change to the old file, then reads `path` into `stage`. Returns a status
    /// note, empty when all is well.
    pub fn open(&mut self, stage: &mut Stage, path: Option<PathBuf>, v1: &Deck) -> String {
        if self.due.is_some() {
            if let Err(e) = self.save(stage) {
                crate::warn(&e);
            }
        }
        self.due = None;
        self.unreadable = false;
        let mut note = String::new();
        *stage = match path.as_deref().map(|p| (p, std::fs::read(p))) {
            None => Stage::v1(v1),
            Some((_, Err(e))) if e.kind() == std::io::ErrorKind::NotFound => Stage::v1(v1),
            Some((p, read)) => match read
                .map_err(|e| e.to_string())
                .and_then(|b| Stage::from_mvr(&b))
            {
                Ok(s) => s,
                Err(e) => {
                    self.unreadable = true;
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    let kept = unreadable_name(p, 1);
                    let kept = kept
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default();
                    note = format!("{name} is unreadable ({e}); it will be kept as {kept}");
                    crate::warn(&note);
                    Stage::v1(v1)
                }
            },
        };
        self.path = path;
        note
    }

    /// The show was renamed: the stage follows, nothing is read.
    pub fn rename(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    #[allow(dead_code)] // the scene server (a later build) calls it
    pub fn changed(&mut self, now: Instant) {
        self.due.get_or_insert(now + SAVE_AFTER);
    }

    pub fn due(&self, now: Instant) -> bool {
        self.due.is_some_and(|d| now >= d)
    }

    /// Writes the stage beside the file, then renames it over; an unreadable old file is first
    /// moved to the first free `(unreadable n)` name.
    pub fn save(&mut self, stage: &Stage) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let err = |what: &str, e: std::io::Error| format!("{}: {what}: {e}", path.display());
        if self.unreadable && path.exists() {
            let kept = (1..)
                .map(|n| unreadable_name(&path, n))
                .find(|p| !p.exists());
            if let Some(kept) = kept {
                std::fs::rename(&path, kept)
                    .map_err(|e| err("cannot keep the unreadable file", e))?;
            }
        }
        self.unreadable = false;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let tmp = path.with_file_name(format!(".{name}.tmp"));
        std::fs::write(&tmp, stage.to_mvr()?).map_err(|e| err("cannot write", e))?;
        std::fs::rename(&tmp, &path).map_err(|e| err("cannot save", e))?;
        self.due = None;
        Ok(())
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use cmdmx_scene::{Deck, Part, Shape, Stage};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// A fresh, empty folder of its own under the system temp folder.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cmdmxviz-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn truss(n: u32) -> Part {
        serde_json::from_str(&format!(
            r#"{{"id":"00000000-0000-4000-8000-{n:012}","name":"T","kind":"Truss","at":{{"x":0,"y":0,"z":4.5}},"length":10}}"#
        ))
        .unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    fn is_v1(stage: &Stage) -> bool {
        matches!(stage.parts(), [p] if matches!(p.shape, Shape::Deck { .. }))
    }

    #[test]
    fn vis_31_no_file_is_v1s_deck_and_the_first_save_writes_it() {
        let dir = folder("none");
        let path = dir.join("Kerk.mvr");
        let (mut file, mut stage) = (StageFile::default(), Stage::new());
        let note = file.open(&mut stage, Some(path.clone()), &Deck::default());
        assert_eq!(note, "");
        assert!(is_v1(&stage));
        assert!(names(&dir).is_empty(), "opening writes nothing");
        stage.add(truss(1), None).unwrap();
        file.changed(Instant::now());
        file.save(&stage).unwrap();
        assert_eq!(names(&dir), vec!["Kerk.mvr"], "no temp file left behind");
        let back = Stage::from_mvr(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(back.parts(), stage.parts());
    }

    #[test]
    fn vis_31_the_save_waits_a_few_seconds_after_a_change() {
        let mut file = StageFile::default();
        let t0 = Instant::now();
        assert!(!file.due(t0), "nothing changed");
        file.changed(t0);
        assert!(!file.due(t0 + Duration::from_secs(1)));
        file.changed(t0 + Duration::from_secs(2));
        assert!(
            file.due(t0 + SAVE_AFTER),
            "counted from the first unsaved change, so steady changes still get saved"
        );
    }

    #[test]
    fn vis_31_a_switch_saves_whats_due_then_opens_the_other() {
        let dir = folder("switch");
        let (kerk, demo) = (dir.join("Kerk.mvr"), dir.join("Demo.mvr"));
        let mut other = Stage::new();
        other.add(truss(2), None).unwrap();
        std::fs::write(&demo, other.to_mvr().unwrap()).unwrap();
        let (mut file, mut stage) = (StageFile::default(), Stage::new());
        file.open(&mut stage, Some(kerk.clone()), &Deck::default());
        stage.add(truss(1), None).unwrap();
        file.changed(Instant::now());
        assert_eq!(file.open(&mut stage, Some(demo), &Deck::default()), "");
        assert_eq!(stage.parts(), other.parts(), "Demo's stage");
        let saved = Stage::from_mvr(&std::fs::read(&kerk).unwrap()).unwrap();
        assert_eq!(saved.parts().len(), 2, "Kerk's change went to Kerk.mvr");
        assert!(
            !file.due(Instant::now() + SAVE_AFTER),
            "nothing due for Demo"
        );
    }

    #[test]
    fn vis_31_a_rename_saves_under_the_new_name() {
        let dir = folder("rename");
        let (old, new) = (dir.join("Kerk.mvr"), dir.join("Kerk 2026.mvr"));
        let (mut file, mut stage) = (StageFile::default(), Stage::new());
        file.open(&mut stage, Some(old.clone()), &Deck::default());
        stage.add(truss(1), None).unwrap();
        file.changed(Instant::now());
        file.rename(new.clone());
        assert_eq!(file.path(), Some(new.as_path()));
        assert_eq!(stage.parts().len(), 2, "a rename reads nothing");
        file.save(&stage).unwrap();
        assert_eq!(
            names(&dir),
            vec!["Kerk 2026.mvr"],
            "the old name is not written"
        );
    }

    #[test]
    fn vis_31_an_unreadable_file_is_kept() {
        let dir = folder("unreadable");
        let (good, bad) = (dir.join("Demo.mvr"), dir.join("Kerk.mvr"));
        let mut other = Stage::new();
        other.add(truss(2), None).unwrap();
        std::fs::write(&good, other.to_mvr().unwrap()).unwrap();
        std::fs::write(&bad, b"not a zip").unwrap();
        std::fs::write(dir.join("Kerk (unreadable).mvr"), b"an older one").unwrap();
        let (mut file, mut stage) = (StageFile::default(), Stage::new());
        file.open(&mut stage, Some(good), &Deck::default());
        let note = file.open(&mut stage, Some(bad.clone()), &Deck::default());
        assert!(
            note.contains("Kerk.mvr") && note.contains("unreadable"),
            "{note}"
        );
        assert!(is_v1(&stage), "V1's deck, never the show before's stage");
        assert_eq!(
            std::fs::read(&bad).unwrap(),
            b"not a zip",
            "not written over on open"
        );
        stage.add(truss(1), None).unwrap();
        file.changed(Instant::now());
        file.save(&stage).unwrap();
        assert_eq!(
            std::fs::read(dir.join("Kerk (unreadable 2).mvr")).unwrap(),
            b"not a zip",
            "moved aside before the first save, beside the older one"
        );
        assert_eq!(
            std::fs::read(dir.join("Kerk (unreadable).mvr")).unwrap(),
            b"an older one"
        );
        let saved = Stage::from_mvr(&std::fs::read(&bad).unwrap()).unwrap();
        assert_eq!(saved.parts(), stage.parts());
        // Later saves write over the new file only.
        file.changed(Instant::now());
        file.save(&stage).unwrap();
        assert_eq!(names(&dir).len(), 4);
    }
}
