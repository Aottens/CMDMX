//! MVR import (VZE-09, PAT-53): planned from the open state first; only then, and not on a dry
//! run, is anything changed, so a refusal changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use super::Engine;
use crate::mvr::{Mvr, Plan, Planned, Request, Source};
use crate::patch::Fixture;
use crate::CoreError;

impl Engine {
    /// The plan for `mvr` (never changes anything), and unless `dry_run` the import: the show's
    /// copies of the profiles it lacks, then every fixture. Any clash refuses the whole import.
    /// One undo step is the caller's (`History::edit`).
    pub fn import_mvr(
        &mut self,
        mvr: &Mvr,
        sources: &BTreeMap<String, Result<Source, String>>,
        request: &Request,
        dry_run: bool,
    ) -> Result<Plan, CoreError> {
        let plan = self.plan_mvr(mvr, sources, request);
        if dry_run {
            return Ok(plan);
        }
        if let Some(clash) = plan.fixtures.iter().find_map(|f| f.clash.clone()) {
            return Err(CoreError::InvalidCommand(clash));
        }
        let before = self.edit_state();
        let done = self.apply_mvr(&plan, sources);
        if done.is_err() {
            self.restore_edit_state(before);
        }
        done.map(|()| plan)
    }

    fn plan_mvr(
        &self,
        mvr: &Mvr,
        sources: &BTreeMap<String, Result<Source, String>>,
        request: &Request,
    ) -> Plan {
        let mut taken: BTreeSet<u32> = self.numbers.keys().copied().collect();
        // (universe, first, last, number) of the clash-free fixtures planned so far.
        let mut spans: Vec<(u16, u32, u32, u32)> = Vec::new();
        let mut profiles: Vec<String> = Vec::new();
        let mut fixtures = Vec::new();
        for f in mvr
            .fixtures
            .iter()
            .filter(|f| !request.skip.contains(&f.uuid))
        {
            let number = match f.fixture_id {
                Some(n) if n != 0 && !taken.contains(&n) => n,
                _ => taken.last().map_or(1, |m| m.saturating_add(1)),
            };
            taken.insert(number);
            let source = sources.get(&f.gdtf_spec);
            let key = source.and_then(|s| s.as_ref().ok()).map(|s| s.key.clone());
            let clash = (|| {
                let s = match source {
                    Some(Ok(s)) => s,
                    Some(Err(e)) => return Some(e.clone()),
                    None => return Some(format!("{}: no profile", f.gdtf_spec)),
                };
                let profile = self.profiles.get(&s.key).unwrap_or(&s.profile);
                let name = (!f.gdtf_mode.is_empty()).then_some(f.gdtf_mode.as_str());
                let Some(mode) = profile.mode(name) else {
                    return Some(format!("{}: no mode {} in {}", f.name, f.gdtf_mode, s.key));
                };
                let Some((universe, address)) = f.address else {
                    return Some(format!("{} has no address", f.name));
                };
                let footprint = mode.footprint.max(1);
                let at = u32::from(address);
                if let Err(e) = self.check_place(number, universe, at, footprint, &[]) {
                    return Some(e.to_string());
                }
                let end = at + u32::from(footprint);
                let hit = spans
                    .iter()
                    .find(|(u, first, last, _)| *u == universe && at <= *last && *first < end);
                if let Some(&(_, first, _, other)) = hit {
                    return Some(
                        CoreError::PatchOverlap {
                            number,
                            other,
                            universe,
                            address: u16::try_from(at.max(first)).unwrap_or(address),
                        }
                        .to_string(),
                    );
                }
                spans.push((universe, at, end - 1, number));
                None
            })();
            if let (Some(Ok(s)), true) = (source, clash.is_none()) {
                if s.new && !profiles.contains(&s.key) {
                    profiles.push(s.key.clone());
                }
            }
            let [dx, dy, dz] = request.offset;
            fixtures.push(Planned {
                uuid: f.uuid.clone(),
                name: f.name.clone(),
                number,
                profile: key,
                mode: f.gdtf_mode.clone(),
                universe: f.address.map(|a| a.0),
                address: f.address.map(|a| a.1),
                place: f.place.map(|p| crate::patch::Place {
                    x: p.x + dx,
                    y: p.y + dy,
                    z: p.z + dz,
                    ..p
                }),
                clash,
            });
        }
        Plan { fixtures, profiles }
    }

    fn apply_mvr(
        &mut self,
        plan: &Plan,
        sources: &BTreeMap<String, Result<Source, String>>,
    ) -> Result<(), CoreError> {
        for s in sources.values().flatten() {
            if !self.has_profile(&s.key)
                && plan
                    .fixtures
                    .iter()
                    .any(|f| f.profile.as_ref() == Some(&s.key))
            {
                self.add_profile(s.key.clone(), s.profile.clone())?;
            }
        }
        let mut uuids: BTreeSet<String> = self.fixtures().filter_map(|f| f.uuid.clone()).collect();
        for p in &plan.fixtures {
            let (Some(profile), Some(universe), Some(address)) =
                (&p.profile, p.universe, p.address)
            else {
                continue; // a planned fixture without these has a clash, refused above
            };
            let first_on_universe = self.universe_is_empty(universe);
            self.patch(Fixture {
                id: self.next_id,
                number: p.number,
                name: p.name.clone(),
                profile: profile.clone(),
                mode: (!p.mode.is_empty()).then(|| p.mode.clone()),
                universe,
                address,
                handle: None,
                parked: false,
                behaviour: Default::default(),
                frozen_cells: Default::default(),
                swap_pan_tilt: false,
                ignore_masters: false,
                place: p.place,
                uuid: uuids.insert(p.uuid.clone()).then(|| p.uuid.clone()),
            })?;
            self.add_default_nodes(universe, first_on_universe);
        }
        Ok(())
    }
}
