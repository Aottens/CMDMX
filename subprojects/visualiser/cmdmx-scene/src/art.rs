//! VIS-98: where a gobo's picture comes from: the fixture's GDTF file, else the QLC+ set, else a
//! stand-in. Pure: the host reads the files and hands the bytes in.

use crate::gobo::{self, gobo_number, gobo_slot, slot_does, Picture, SlotDoes};
use crate::{gdtf, Body, Scene};
use cmdmx_core::profile::{Mode, Slot};
use std::collections::BTreeSet;
use std::path::{Component, Path};
use std::sync::Arc;

/// What a gobo is drawn as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GoboArt<'a> {
    /// The name of a read picture, for [`Scene::picture`].
    Picture(&'a str),
    /// One of the twelve stand-ins, 1..=12.
    StandIn(u32),
}

/// VIS-98: the gobo in the light of a body at some time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GoboNow<'a> {
    pub art: GoboArt<'a>,
    /// Degrees, as [`gobo::Gobo::angle`].
    pub angle: f32,
}

/// The QLC+ file's path in `source`, when it is a plain relative one.
fn qlc_path(source: &str) -> Option<&str> {
    let rel = source.strip_prefix("qlcplus:")?;
    let plain = Path::new(rel)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    (plain && !rel.is_empty()).then_some(rel)
}

fn gdtf_name(profile: &str, media: &str) -> String {
    format!("gdtf:{profile}:{media}")
}

fn slots_mut(mode: &mut Mode) -> impl Iterator<Item = (u16, &mut Slot)> {
    let cells = mode.cells.iter_mut().flat_map(|c| c.attributes.iter_mut());
    (mode.attributes.iter_mut().chain(cells)).flat_map(|a| {
        let channel = a.channel;
        a.slots.iter_mut().map(move |s| (channel, s))
    })
}

/// VIS-20: a strobe range a GDTF file names by a number only reads as open, so the function's own
/// name goes into its range, over the slots it covers. Safe to run again: its own slot is replaced.
fn put_strobes(mode: &mut Mode, strobes: &[(u16, Slot)]) {
    let cells = mode.cells.iter_mut().flat_map(|c| c.attributes.iter_mut());
    for a in mode.attributes.iter_mut().chain(cells) {
        for (_, strobe) in strobes.iter().filter(|(c, _)| *c == a.channel) {
            a.slots
                .retain(|s| s.from < strobe.from || s.from > strobe.to);
            for s in a
                .slots
                .iter_mut()
                .filter(|s| s.from < strobe.from && s.to >= strobe.from)
            {
                s.to = strobe.from.saturating_sub(1);
            }
            a.slots.push(strobe.clone());
            a.slots.sort_by_key(|s| s.from);
        }
    }
}

impl Scene {
    /// VIS-98: did anything the pictures depend on come in since the last call? The host asks this
    /// first, so a DMX frame costs no look through the slots.
    pub fn art_is_new(&mut self) -> bool {
        std::mem::take(&mut self.art_new)
    }

    /// VIS-98: the (profile key, path under the QLC+ `fixtures` folder) of each QLC+ file to read,
    /// for the profiles bodies use that came from the set; each is handed out once per answer.
    pub fn qlcplus_wanted(&mut self) -> Vec<(String, String)> {
        let keys: BTreeSet<&String> = self.bodies.iter().map(|b| &b.profile).collect();
        let out: Vec<(String, String)> = keys
            .into_iter()
            .filter(|k| !self.qlc_handed.contains(*k))
            .filter_map(|k| {
                let rel = qlc_path(&self.profiles.get(k)?.source)?;
                Some((k.clone(), rel.to_string()))
            })
            .collect();
        self.qlc_handed.extend(out.iter().map(|(k, _)| k.clone()));
        out
    }

    /// VIS-98: a profile's QLC+ file (its XML), or why it could not be read.
    pub fn set_qlcplus(&mut self, profile: &str, xml: Result<String, String>) {
        let source = self.profiles.get(profile).map(|p| p.source.clone());
        let source = source.unwrap_or_default();
        let read = xml.and_then(|x| {
            cmdmx_core::library::qlcplus::import(&x, &source)
                .map(|i| Arc::new(i.profile))
                .map_err(|e| e.to_string())
        });
        self.qlc_files.insert(profile.to_string(), read);
        self.art_changed();
    }

    /// VIS-98: the names of the QLC+ pictures the gobo slots in use need, each handed out once.
    pub fn pictures_wanted(&mut self) -> Vec<String> {
        let mut names = BTreeSet::new();
        for b in &self.bodies {
            let mode = (self.profiles.get(&b.profile)).and_then(|p| p.mode(b.mode.as_deref()));
            let Some(mode) = mode else { continue };
            for s in gobo::wheels(mode).into_iter().flat_map(|a| &a.slots) {
                let Some(n) = s.picture.as_ref() else {
                    continue;
                };
                let gobo = matches!(slot_does(&s.name, true), SlotDoes::Gobo { .. });
                if gobo && !n.starts_with("gdtf:") && !self.pictures.contains_key(n) {
                    names.insert(n.clone());
                }
            }
        }
        names.retain(|n| !self.pictures_handed.contains(n));
        self.pictures_handed.extend(names.iter().cloned());
        names.into_iter().collect()
    }

    /// VIS-98: a QLC+ picture's file, or why it could not be read.
    pub fn set_picture(&mut self, name: &str, bytes: Result<Vec<u8>, String>) {
        let read = bytes.and_then(|b| Picture::read(&b)).map(Arc::new);
        self.pictures.insert(name.to_string(), read);
    }

    /// VIS-98: a read picture.
    pub fn picture(&self, name: &str) -> Option<&Arc<Picture>> {
        self.pictures.get(name)?.as_ref().ok()
    }

    /// VIS-98: the gobo in the light of body `index` at time `t`; `None` for no gobo, and while its
    /// profile's QLC+ or GDTF file, or the slot's picture, is not read yet.
    pub fn gobo(&self, index: usize, t: f64) -> Option<GoboNow<'_>> {
        let b = self.bodies.get(index)?;
        let g = b.head?.gobo?;
        if self.waiting(b) {
            return None;
        }
        let mode = self.profiles.get(&b.profile)?.mode(b.mode.as_deref())?;
        let slots = &gobo::wheels(mode)
            .into_iter()
            .find(|a| a.channel == g.channel)?
            .slots;
        let i = gobo_slot(slots, &g, t)?;
        let art = match slots.get(i)?.picture.as_deref() {
            Some(name) => match self.pictures.get(name) {
                Some(Ok(_)) => GoboArt::Picture(name),
                Some(Err(_)) => GoboArt::StandIn(stand_in_of(slots, i)),
                None => return None,
            },
            None => GoboArt::StandIn(stand_in_of(slots, i)),
        };
        Some(GoboNow {
            art,
            angle: g.angle(t),
        })
    }

    /// Is the body's profile still waiting for its QLC+ file or its GDTF file?
    fn waiting(&self, b: &Body) -> bool {
        let qlc = (self.profiles.get(&b.profile)).is_some_and(|p| {
            qlc_path(&p.source).is_some() && !self.qlc_files.contains_key(&b.profile)
        });
        let gdtf = matches!(self.gdtf_paths.get(&b.profile), Some(Some(_)))
            && !self.gdtf_files.contains_key(&b.profile);
        qlc || gdtf
    }

    /// VIS-98, VIS-101: is the gobo in slot `s` of body `b` drawn as a stand-in? Not while its
    /// picture is still being read.
    pub(crate) fn stand_in(&self, b: &Body, s: &Slot) -> bool {
        if self.waiting(b) {
            return false;
        }
        match &s.picture {
            None => true,
            Some(n) => matches!(self.pictures.get(n), Some(Err(_))),
        }
    }

    /// One line for each QLC+ file and each picture that could not be read.
    pub(crate) fn art_notes(&self) -> Vec<String> {
        let files = self.qlc_files.iter().filter_map(|(k, r)| {
            let e = r.as_ref().err()?;
            Some(format!(
                "QLC+ file of {k} unreadable ({e}): its gobos are stand-ins"
            ))
        });
        let pictures = self.pictures.iter().filter_map(|(n, r)| {
            let e = r.as_ref().err()?;
            Some(format!(
                "gobo picture {n} unreadable ({e}): a stand-in is drawn"
            ))
        });
        files.chain(pictures).collect()
    }

    /// A profile, a GDTF file or a QLC+ file came in: parse what is new, give the slots their
    /// pictures again, decode again.
    pub(crate) fn art_changed(&mut self) {
        self.art_new = true;
        self.parse_gdtf();
        self.apply_art();
        self.redecode(None);
    }

    /// Forgets what was read of a profile's GDTF file.
    // ponytail: a profile key with a colon in it could drop another key's pictures; keys are paths.
    pub(crate) fn drop_gdtf(&mut self, profile: &str) {
        self.gdtf_bodies.retain(|(k, _), _| k != profile);
        self.gdtf_gobos.retain(|(k, _), _| k != profile);
        let prefix = gdtf_name(profile, "");
        self.pictures.retain(|n, _| !n.starts_with(&prefix));
    }

    /// Reads the pictures a GDTF file's wheels name, for a profile and mode.
    pub(crate) fn read_gobos(&mut self, key: &(String, Option<String>), bytes: &[u8]) {
        let mut found = gdtf::gobos(bytes, key.1.as_deref()).unwrap_or_default();
        for (media, file) in std::mem::take(&mut found.media) {
            let read = file.and_then(|b| Picture::read(&b)).map(Arc::new);
            self.pictures
                .entry(gdtf_name(&key.0, &media))
                .or_insert(read);
        }
        self.gdtf_gobos.insert(key.clone(), found);
    }

    /// Every slot of the profiles in use takes the picture of its GDTF file, else of the QLC+ set,
    /// else none. Matched by channel and `from`; the set's by mode name, channel, `from` and `to`.
    fn apply_art(&mut self) {
        let used: BTreeSet<(String, Option<String>)> = (self.bodies.iter())
            .map(|b| (b.profile.clone(), b.mode.clone()))
            .collect();
        for p in self.profiles.values_mut() {
            for s in p.modes.iter_mut().flat_map(slots_mut) {
                s.1.picture = None;
            }
        }
        for key in used {
            let Some(found) = self.gdtf_gobos.get(&key) else {
                continue;
            };
            let profile = self.profiles.get_mut(&key.0);
            let mode = profile.and_then(|p| match &key.1 {
                None => p.modes.first_mut(),
                Some(n) => p.modes.iter_mut().find(|m| m.name == *n),
            });
            let Some(mode) = mode else { continue };
            for (channel, s) in slots_mut(mode) {
                let own = (found.sets.iter()).find(|(c, f, _)| *c == channel && *f == s.from);
                s.picture = own.map(|(_, _, media)| gdtf_name(&key.0, media));
            }
            put_strobes(mode, &found.strobes);
        }
        for (key, set) in &self.qlc_files {
            let (Ok(set), Some(p)) = (set, self.profiles.get_mut(key)) else {
                continue;
            };
            for m in &mut p.modes {
                let Some(from) = set.modes.iter().find(|q| q.name == m.name) else {
                    continue;
                };
                for (channel, s) in slots_mut(m).filter(|(_, s)| s.picture.is_none()) {
                    let same = from.attributes.iter().filter(|a| a.channel == channel);
                    let found =
                        (same.flat_map(|a| &a.slots)).find(|q| q.from == s.from && q.to == s.to);
                    s.picture = found.and_then(|q| q.picture.clone());
                }
            }
        }
    }
}

/// The stand-in of slot `i`: its number, 1..=12, then again.
fn stand_in_of(slots: &[Slot], i: usize) -> u32 {
    (gobo_number(slots, i).max(1) - 1) % 12 + 1
}
