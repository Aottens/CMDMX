//! VIS-98: the QLC+ set's gobo pictures, read for a scene by the thread that follows the source
//! (never the window's).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use cmdmx_scene::Scene;

use crate::warn;

/// The most a QLC+ file or a gobo picture may be, in bytes.
const MAX_FILE: u64 = 20 * 1024 * 1024;

/// Where the QLC+ `fixtures` folder is without `--qlcplus-dir`: in the app bundle, under the
/// `Contents` of `CMDMX.app` that holds the helper (`Contents/Helpers/CMDMXVIZ.app/Contents/MacOS/`
/// is where `exe` is), when `there` says the folder is; else the one in the source tree.
pub fn default_dir(exe: &Path, there: impl Fn(&Path) -> bool) -> PathBuf {
    let bundled = (exe.ancestors().nth(5)).map(|c| c.join("Resources/qlcplus/fixtures"));
    match bundled {
        Some(dir) if there(&dir) => dir,
        _ => PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../engine/vendor/qlcplus/fixtures"
        )),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > MAX_FILE {
        return Err("larger than 20 MB".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// VIS-98: reads what `scene` asks for from the QLC+ set at `fixtures` (its pictures are in the
/// folder `gobos` beside it) and logs each new note of the scene once.
pub fn fill(scene: &mut Scene, fixtures: &Path, logged: &mut HashSet<String>) {
    if !scene.art_is_new() {
        return;
    }
    for (key, rel) in scene.qlcplus_wanted() {
        let xml =
            read(&fixtures.join(rel)).and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()));
        scene.set_qlcplus(&key, xml);
    }
    let gobos = fixtures.with_file_name("gobos");
    for name in scene.pictures_wanted() {
        scene.set_picture(&name, read(&gobos.join(&name)));
    }
    for note in scene.notes() {
        if logged.insert(note.clone()) {
            warn(&note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vis_98_the_set_is_found_next_to_the_app() {
        let exe = Path::new("/A/CMDMX.app/Contents/Helpers/CMDMXVIZ.app/Contents/MacOS/cmdmx-viz");
        let app = Path::new("/A/CMDMX.app/Contents/Resources/qlcplus/fixtures");
        assert_eq!(default_dir(exe, |d| d == app), app);
        let source = default_dir(exe, |_| false);
        assert!(
            source.ends_with("engine/vendor/qlcplus/fixtures"),
            "{source:?}"
        );
        assert_eq!(default_dir(Path::new("cmdmx-viz"), |_| true), source);
    }
}
