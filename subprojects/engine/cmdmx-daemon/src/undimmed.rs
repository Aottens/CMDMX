//! PAT-54: a lamp that blackout cannot darken says so, once per profile and mode.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use cmdmx_core::patch::FixtureId;
use cmdmx_core::profile::Profile;

use crate::{ipc, Worked};

pub type Found = BTreeMap<(String, String), BTreeSet<FixtureId>>;

/// The (profile, mode) pairs with a lamp `reported` lacks; `reported` becomes `now`.
pub fn new_entries(reported: &mut Found, now: Found) -> Vec<(String, String)> {
    let new = (now.iter())
        .filter(|(k, ids)| reported.get(*k).is_none_or(|r| !ids.is_subset(r)))
        .map(|(k, _)| k.clone())
        .collect();
    *reported = now;
    new
}

/// Waits (not on the tick) for the library, then fetches its copy of each profile.
pub fn spawn(
    library: ipc::SharedLibrary,
    show: u64,
    entries: Vec<(String, String)>,
    tx: &Sender<Worked>,
) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(30);
        let found = loop {
            let guard = library.read();
            let lib = match &guard {
                Ok(g) => g.as_ref(),
                Err(_) => break None,
            };
            let ready = lib.is_some();
            if ready || Instant::now() >= deadline {
                let copy = |key: &str| {
                    let (m, p) = key.split_once('/')?;
                    lib?.profile(m, p).ok()
                };
                break Some(entries.iter().map(|(k, _)| (k.clone(), copy(k))).collect());
            }
            drop(guard);
            std::thread::sleep(Duration::from_millis(100));
        };
        let found: BTreeMap<String, Option<Profile>> = found.unwrap_or_default();
        let out = (entries.into_iter())
            .map(|(k, m)| {
                let copy = found.get(&k).cloned().flatten();
                (k, m, copy)
            })
            .collect();
        drop(tx.send(Worked::Undimmed(show, out)));
    });
}
