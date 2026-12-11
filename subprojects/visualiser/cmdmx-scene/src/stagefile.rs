//! VIS-31: which stage file belongs to the show the daemon has open. Pure: the I/O is the window's.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// `Kerk.cmdmx.json` -> `Kerk.mvr`; any other extension is replaced by `.mvr`.
pub fn stage_for_show(show: &Path) -> PathBuf {
    let name = show
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let stem = name
        .strip_suffix(".cmdmx.json")
        .unwrap_or_else(|| show.file_stem().and_then(|s| s.to_str()).unwrap_or(name));
    show.with_file_name(format!("{stem}.mvr"))
}

/// `Kerk.mvr` -> `Kerk (unreadable).mvr` for `n` = 1, `Kerk (unreadable 2).mvr` for 2, ...
pub fn unreadable_name(path: &Path, n: u32) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let tag = if n <= 1 {
        "unreadable".to_string()
    } else {
        format!("unreadable {n}")
    };
    path.with_file_name(format!("{stem} ({tag}).mvr"))
}

/// What the window does with the stage file.
#[derive(Debug, PartialEq)]
pub enum Move {
    /// Read this file (a missing one means V1's deck).
    Open(PathBuf),
    /// The show was renamed: point at this file, read nothing.
    Rename(PathBuf),
}

/// Reads the daemon's messages for the shows folder and the show's name.
#[derive(Default)]
pub struct Follow {
    dir: Option<String>,
    name: Option<String>,
    open: Option<PathBuf>,
}

impl Follow {
    pub fn apply(&mut self, text: &str) -> Option<Move> {
        let v: Value = serde_json::from_str(text).ok()?;
        let s = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
        match v.get("type")?.as_str()? {
            "show.list" => self.dir = Some(s(v.get("dir"))?),
            "snapshot" => self.name = Some(s(v.get("show")?.get("name"))?),
            "show" => {
                let new = s(v.get("name"))?;
                if self.name.as_ref() == Some(&new) {
                    return None;
                }
                self.name = Some(new);
                if let (Some(_), Some(path)) = (&self.open, self.path()) {
                    self.open = Some(path.clone());
                    return Some(Move::Rename(path));
                }
            }
            _ => return None,
        }
        let path = self.path()?;
        (self.open.as_ref() != Some(&path)).then(|| {
            self.open = Some(path.clone());
            Move::Open(path)
        })
    }

    fn path(&self) -> Option<PathBuf> {
        Some(Path::new(self.dir.as_ref()?).join(format!("{}.mvr", self.name.as_ref()?)))
    }
}
