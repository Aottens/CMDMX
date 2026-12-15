//! LIB-13: every file of the bundled QLC+ library imports or fails cleanly (VS2-11).
//! LIB-46: every gobo picture they name is in the set.
//! Needs `scripts/fetch-qlcplus.sh`; skipped (passes) when `vendor/qlcplus` is absent, e.g. in CI.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cmdmx_core::library::qlcplus::import;

fn qxf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            qxf_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "qxf") {
            out.push(path);
        }
    }
}

#[test]
fn lib_13_bundled_qlcplus_library_imports() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vendor/qlcplus/fixtures");
    if !dir.is_dir() {
        eprintln!("skipped: run scripts/fetch-qlcplus.sh first");
        return;
    }
    let mut files = Vec::new();
    qxf_files(&dir, &mut files);
    files.sort();
    let mut failures = Vec::new();
    for path in &files {
        let xml = std::fs::read_to_string(path).unwrap();
        let source = path.strip_prefix(&dir).unwrap().display().to_string();
        if let Err(e) = import(&xml, &source) {
            failures.push(e.to_string());
        }
    }
    let ok = files.len() - failures.len();
    eprintln!("{ok} of {} QLC+ files imported", files.len());
    for f in &failures {
        eprintln!("  {f}");
    }
    // Every failure is a clean error (no panic got us here); at most 1 % may fail.
    assert!(
        failures.len() * 100 <= files.len(),
        "{} failures",
        failures.len()
    );
}

/// A set fetched before LIB-46 has no `gobos` folder: run the script again.
#[test]
fn lib_46_every_named_picture_is_in_the_bundled_set() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vendor/qlcplus");
    if !root.join("gobos").is_dir() {
        eprintln!("skipped: run scripts/fetch-qlcplus.sh first");
        return;
    }
    let mut files = Vec::new();
    qxf_files(&root.join("fixtures"), &mut files);
    let mut pictures = BTreeSet::new();
    for path in &files {
        let xml = std::fs::read_to_string(path).unwrap();
        if let Ok(i) = import(&xml, "") {
            let slots = (i.profile.modes.iter())
                .flat_map(|m| {
                    m.attributes
                        .iter()
                        .chain(m.cells.iter().flat_map(|c| &c.attributes))
                })
                .flat_map(|a| &a.slots);
            pictures.extend(slots.filter_map(|s| s.picture.clone()));
        }
    }
    eprintln!("{} pictures named", pictures.len());
    assert!(!pictures.is_empty());
    let missing: Vec<_> = (pictures.iter())
        .filter(|p| !root.join("gobos").join(p).is_file())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
