//! FX-67 (P2-07): every scenario that existed before FX layers gives the bytes it gave before.
//! FX-80 (P2-09): the same for every scenario that existed before spreads, from `fx_80_golden.txt`
//! (taken from `main` at a01e25c, schema 23).
//! FX-89 (P2-10): the same for every scenario that existed before pixel effects, from
//! `fx_89_golden.txt` (taken from `main` at ee4e0cc, schema 24).
//! FX-112 (P1-49): the same for every scenario that existed before dips, from `fx_112_golden.txt`
//! (taken from `main` at 82923ead, schema 34).
//!
//! `fx_67_golden.txt` holds, per scenario file of `tests/scenarios` before P2-07, an FNV-1a hash
//! of every universe's frame after every tick of its run (`scenario::run_watching`), taken from
//! the engine of `main` at e1f13b6 (schema 21). A scenario added later is not in it and is not
//! checked here. `CMDMX_GOLDEN=write cargo test --test fx_67_golden` rewrites the file; do that
//! only for a change that is meant to alter old output, with the owner's word.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use cmdmx_core::scenario::{run_watching, Scenario};

fn scenario_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios")
        .canonicalize()
        .expect("tests/scenarios directory exists at the repo root")
}

fn golden_path(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(file)
}

/// FNV-1a over (universe, slots) of every frame after every tick.
fn digest(scenario: &Scenario) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let result = run_watching(scenario, |e| {
        for (u, frame) in e.universes() {
            u.to_le_bytes().into_iter().for_each(&mut eat);
            frame.slots().iter().copied().for_each(&mut eat);
        }
        eat(0xFF); // tick boundary
    });
    match result {
        Ok(_) => format!("{h:016x}"),
        Err(e) => format!("error: {e}"),
    }
}

#[test]
fn fx_67_every_older_scenario_gives_its_old_bytes() {
    check("fx_67_golden.txt");
}

#[test]
fn fx_80_every_older_scenario_gives_its_old_bytes() {
    check("fx_80_golden.txt");
}

#[test]
fn fx_89_every_older_scenario_gives_its_old_bytes() {
    check("fx_89_golden.txt");
}

#[test]
fn fx_112_every_older_scenario_gives_its_old_bytes() {
    check("fx_112_golden.txt");
}

/// Compare every scenario named in `file` with its digest now; `CMDMX_GOLDEN=write` rewrites it.
fn check(file: &str) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(scenario_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let now: BTreeMap<String, String> = files
        .iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let scenario: Scenario =
                serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
            (name, digest(&scenario))
        })
        .collect();
    if std::env::var("CMDMX_GOLDEN").as_deref() == Ok("write") {
        let text: String = now.iter().map(|(n, d)| format!("{n} {d}\n")).collect();
        std::fs::write(golden_path(file), text).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(golden_path(file)).unwrap();
    let mut checked = 0;
    let mut differ = Vec::new();
    for line in golden.lines() {
        let (name, old) = line.split_once(' ').unwrap();
        match now.get(name) {
            Some(new) if new == old => checked += 1,
            Some(new) => differ.push(format!("{name}: was {old}, now {new}")),
            None => differ.push(format!("{name}: missing")),
        }
    }
    assert!(checked >= 100, "only {checked} scenarios checked");
    assert!(
        differ.is_empty(),
        "{} older scenario(s) changed bytes:\n{}",
        differ.len(),
        differ.join("\n")
    );
}
