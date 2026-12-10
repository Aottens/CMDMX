//! Zones in the engine (ZNB-01, `specs/modules/zones.md` ZON-01..07, 10, 11, 16): the commands,
//! the live members and composites a tick keeps, and the show conversion. The maths is `zone.rs`.

use super::*;
use crate::zone::{
    self, Content, Layer, LayerSet, Live, Media, Member, Placed, Rect, Zone, ZoneId, ZoneSet,
    MAX_LAYERS, MAX_ZONES,
};

fn missing(id: ZoneId) -> CoreError {
    CoreError::InvalidOption(format!("zone {id} (not in the show)"))
}

impl Engine {
    /// ZON-01: the zones, in zone order (the first zone wins an item both hold).
    pub fn zones(&self) -> &[Zone] {
        &self.zones
    }

    pub fn zone(&self, id: ZoneId) -> Option<&Zone> {
        self.zones.iter().find(|z| z.id == id)
    }

    /// SHW-43: the video files of the show.
    pub fn media(&self) -> &[Media] {
        &self.media
    }

    /// ZON-02: the members of a zone, as the last zone command or tick made them.
    pub fn zone_members(&self, id: ZoneId) -> Option<&[Member]> {
        self.zone_live.members(id)
    }

    /// ZON-05: the composite (colour, alpha) at canvas point (u, v), at the layers' clocks of the
    /// last tick.
    pub fn zone_composite(&self, id: ZoneId, u: f32, v: f32) -> Option<(TargetColour, f32)> {
        self.zone_live
            .composite(&self.zones, &self.palettes, id, (u, v))
    }

    fn zone_at(&self, id: ZoneId) -> Result<usize, CoreError> {
        (self.zones.iter().position(|z| z.id == id)).ok_or_else(|| missing(id))
    }

    fn zone_mut(&mut self, id: ZoneId) -> Result<&mut Zone, CoreError> {
        (self.zones.iter_mut().find(|z| z.id == id)).ok_or_else(|| missing(id))
    }

    /// ZON-01: a handle no fixture or zone holds yet.
    pub(super) fn zone_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.zones.iter().map(|z| z.handle)
    }

    /// ZON-07: what a layer's content names must exist in the show.
    fn check_refs(&self, layer: &Layer) -> Result<(), CoreError> {
        for id in layer.images() {
            if !self.images.iter().any(|i| i.id == id) {
                return Err(CoreError::InvalidOption(format!(
                    "image {id} (not in the show)"
                )));
            }
        }
        if let Content::Video { media, .. } = &layer.content {
            if !self.media.iter().any(|m| m.id == *media) {
                return Err(CoreError::InvalidOption(format!(
                    "media {media} (not in the show)"
                )));
            }
        }
        Ok(())
    }

    pub fn zone_create(&mut self, name: &str, rect: Rect) -> Result<ZoneId, CoreError> {
        zone::check_name(name)?;
        rect.validate()?;
        if self.zones.len() >= MAX_ZONES {
            return Err(CoreError::InvalidOption(format!(
                "zones (at most {MAX_ZONES})"
            )));
        }
        let handle = (self.first_free_handle())
            .ok_or_else(|| CoreError::InvalidOption("no free handle for a zone".into()))?;
        let id = self.zone_next_id;
        self.zone_next_id = id.saturating_add(1);
        self.zones.push(Zone::new(id, name, handle, rect));
        self.rebuild_zones();
        Ok(id)
    }

    /// ZON-01: a zone around the selected items that have a place, a quarter metre to each side.
    pub fn zone_from_selection(&mut self, name: &str) -> Result<ZoneId, CoreError> {
        let points: Vec<(f32, f32)> = (self.programmer.items().iter())
            .filter_map(|item| {
                let p = self.fixtures.get(&item.fixture)?.place?;
                Some(match item.cell {
                    None => (p.x, p.y),
                    Some(c) => p.cell_xy(
                        usize::from(c).saturating_sub(1),
                        self.cell_count(item.fixture),
                    ),
                })
            })
            .collect();
        if points.is_empty() {
            return Err(CoreError::InvalidOption(
                "zone from selection (nothing selected has a place)".into(),
            ));
        }
        let fold = |pick: fn(&(f32, f32)) -> f32| {
            let lo = points.iter().map(pick).fold(f32::INFINITY, f32::min);
            let hi = points.iter().map(pick).fold(f32::NEG_INFINITY, f32::max);
            ((lo + hi) / 2.0, hi - lo + 0.5)
        };
        let ((x, w), (y, h)) = (fold(|p| p.0), fold(|p| p.1));
        self.zone_create(
            name,
            Rect {
                x,
                y,
                w,
                h,
                rot: 0.0,
            },
        )
    }

    /// ZON-01, 04: several values at once; all are checked before any is set.
    pub fn zone_set(&mut self, id: ZoneId, sets: &[ZoneSet]) -> Result<(), CoreError> {
        self.zone_at(id)?;
        sets.iter().try_for_each(ZoneSet::validate)?;
        let zone = self.zone_mut(id)?;
        for set in sets {
            set.apply(zone);
        }
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_rename(&mut self, id: ZoneId, name: &str) -> Result<(), CoreError> {
        zone::check_name(name)?;
        self.zone_mut(id)?.name = name.trim().to_string();
        Ok(())
    }

    /// ZON-02: put a zone before `before`, or last.
    pub fn zone_order(&mut self, id: ZoneId, before: Option<ZoneId>) -> Result<(), CoreError> {
        let from = self.zone_at(id)?;
        let to = match before {
            Some(b) if b == id => return Err(missing(b)),
            Some(b) => Some(self.zone_at(b)?),
            None => None,
        };
        let zone = self.zones.remove(from);
        let at = to.map_or(self.zones.len(), |t| if t > from { t - 1 } else { t });
        self.zones.insert(at, zone);
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_delete(&mut self, id: ZoneId) -> Result<(), CoreError> {
        let at = self.zone_at(id)?;
        self.zones.remove(at);
        self.rebuild_zones();
        Ok(())
    }

    /// ZON-02: keep items out of a zone.
    pub fn zone_exclude(&mut self, id: ZoneId, items: &[Item]) -> Result<(), CoreError> {
        let zone = self.zone_mut(id)?;
        for item in items {
            if !zone.exclude.contains(item) {
                zone.exclude.push(*item);
            }
        }
        zone.exclude.sort();
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_include(&mut self, id: ZoneId, items: &[Item]) -> Result<(), CoreError> {
        self.zone_mut(id)?.exclude.retain(|i| !items.contains(i));
        self.rebuild_zones();
        Ok(())
    }

    /// ZON-04: add a layer at `at` (0 = bottom), or on top; its index.
    pub fn zone_layer_add(
        &mut self,
        id: ZoneId,
        content: Content,
        at: Option<usize>,
    ) -> Result<usize, CoreError> {
        let layer = Layer::new(content);
        layer.validate()?;
        self.check_refs(&layer)?;
        let zone = self.zone_mut(id)?;
        if zone.layers.len() >= MAX_LAYERS {
            return Err(CoreError::InvalidOption(format!(
                "layers (at most {MAX_LAYERS})"
            )));
        }
        let at = at.unwrap_or(zone.layers.len());
        if at > zone.layers.len() {
            return Err(CoreError::InvalidOption(format!(
                "layer {at} (the zone has {})",
                zone.layers.len()
            )));
        }
        zone.layers.insert(at, layer);
        self.rebuild_zones();
        Ok(at)
    }

    fn layer_check(zone: &Zone, layer: usize) -> Result<(), CoreError> {
        if layer < zone.layers.len() {
            Ok(())
        } else {
            Err(CoreError::InvalidOption(format!(
                "layer {layer} (the zone has {})",
                zone.layers.len()
            )))
        }
    }

    pub fn zone_layer_remove(&mut self, id: ZoneId, layer: usize) -> Result<(), CoreError> {
        let zone = self.zone_mut(id)?;
        Self::layer_check(zone, layer)?;
        zone.layers.remove(layer);
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_layer_move(&mut self, id: ZoneId, from: usize, to: usize) -> Result<(), CoreError> {
        let zone = self.zone_mut(id)?;
        Self::layer_check(zone, from)?;
        Self::layer_check(zone, to)?;
        let layer = zone.layers.remove(from);
        zone.layers.insert(to, layer);
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_layer_set(
        &mut self,
        id: ZoneId,
        layer: usize,
        set: LayerSet,
    ) -> Result<(), CoreError> {
        let zone = self.zone_mut(id)?;
        Self::layer_check(zone, layer)?;
        let current = (zone.layers.get(layer)).ok_or_else(|| missing(id))?;
        let changed = set.applied(current)?;
        self.check_refs(&changed)?;
        if let Some(slot) = self.zone_mut(id)?.layers.get_mut(layer) {
            *slot = changed;
        }
        self.rebuild_zones();
        Ok(())
    }

    /// FX-86: the name of the first zone that uses an image.
    pub(super) fn zone_using_image(&self, id: ImageId) -> Option<&str> {
        (self.zones.iter())
            .find(|z| z.images().any(|i| i == id))
            .map(|z| z.name.as_str())
    }

    /// ZON-02, 03: every placed, unparked item with its place on the plan: a fixture with cells as
    /// its cells.
    fn zone_placed(&self) -> Vec<Placed> {
        let mut out = Vec::new();
        for (id, f) in &self.fixtures {
            let (Some(p), false) = (f.place, f.parked) else {
                continue;
            };
            let mode = self.mode_of(*id);
            let cells = mode.map_or(0, |m| m.cells.len());
            if cells == 0 {
                out.push(Placed {
                    item: Item::fixture(*id),
                    xy: (p.x, p.y),
                    colour: mode.is_some_and(Mode::has_colour),
                });
            }
            for c in 1..=cells {
                let Ok(n) = u16::try_from(c) else {
                    break;
                };
                out.push(Placed {
                    item: Item::cell(*id, n),
                    xy: p.cell_xy(c - 1, cells),
                    colour: mode
                        .and_then(|m| m.cell(n))
                        .is_some_and(|cell| cell.colour.is_some()),
                });
            }
        }
        out
    }

    /// ZON-02, 03: work the members out again, now. Keeps the clocks.
    pub(super) fn rebuild_zones(&mut self) {
        let placed = self.zone_placed();
        let mut live = Live::build(&self.zones, &placed, &self.images, &self.zone_live);
        live.fingerprint = self.zone_fingerprint();
        self.zone_live = live;
        // A zone that is new has no composites yet: fill them with the clocks as they are.
        self.zone_live.refill(&self.zones, &self.palettes);
    }

    /// ZON-02: what the members are made from, as one number (never 0): the places, whether they
    /// are parked, the profiles, the images and the zones' rectangles and order.
    fn zone_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: u64| h = (h ^ x).wrapping_mul(0x0100_0000_01b3);
        for (id, f) in &self.fixtures {
            let Some(p) = f.place else {
                continue;
            };
            eat(u64::from(*id));
            eat(u64::from(f.parked));
            for v in [p.x, p.y, p.rot, p.cell_pitch] {
                eat(u64::from(v.to_bits()));
            }
            eat(self.cell_count(*id) as u64);
            f.profile.bytes().for_each(|b| eat(u64::from(b)));
            f.mode
                .iter()
                .flat_map(|m| m.bytes())
                .for_each(|b| eat(u64::from(b)));
        }
        for i in &self.images {
            eat(u64::from(i.id));
        }
        for z in &self.zones {
            eat(u64::from(z.id));
            eat(z.exclude.len() as u64);
            for v in [z.rect.x, z.rect.y, z.rect.w, z.rect.h, z.rect.rot] {
                eat(u64::from(v.to_bits()));
            }
        }
        h | 1
    }

    /// ZON-02, 07, 10: the zones' part of a tick: the members when the places moved, then the
    /// clocks and composites. Allocates nothing while the places stand still.
    pub(super) fn tick_zones(&mut self, now: Timestamp) {
        if self.zones.is_empty() && self.zone_live.fingerprint == 0 {
            return;
        }
        if self.zone_live.fingerprint != self.zone_fingerprint() {
            self.rebuild_zones();
        }
        self.zone_live.advance(&self.zones, &self.palettes, now);
    }

    /// SHW-43: zones as the show file has them: invalid ones, repeated ids and handles that clash
    /// are told of and left out or moved.
    pub(super) fn load_zones(&mut self, show: &Show, warnings: &mut Vec<String>) {
        self.media.clear();
        for m in &show.media {
            if self.media.iter().any(|o| o.id == m.id) {
                warnings.push(format!("media {} left out: the id is already used", m.id));
            } else {
                self.media.push(m.clone());
            }
        }
        for z in &show.zones {
            let name = z.name.clone();
            if self.zones.len() >= MAX_ZONES {
                warnings.push(format!("zone {name:?} left out: at most {MAX_ZONES} zones"));
                continue;
            }
            if self.zones.iter().any(|o| o.id == z.id) {
                warnings.push(format!("zone {name:?} left out: the id is already used"));
                continue;
            }
            if let Err(e) = z.validate() {
                warnings.push(format!("zone {name:?} left out: {e}"));
                continue;
            }
            let mut z = z.clone();
            let taken = |engine: &Engine, h: Handle| {
                (engine.fixtures.values().any(|f| f.handle == Some(h)))
                    || engine.zone_handles().any(|o| o == h)
            };
            if taken(self, z.handle) {
                if let Some(h) = self.first_free_handle() {
                    warnings.push(format!("zone {name:?}: its handle was taken, moved"));
                    z.handle = h;
                }
            }
            self.zone_next_id = self.zone_next_id.max(z.id.saturating_add(1));
            self.zones.push(z);
        }
        self.rebuild_zones();
    }
}
