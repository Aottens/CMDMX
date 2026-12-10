//! Zones in the engine (ZNB-01, `specs/modules/zones.md` ZON-01..07, 10, 11, 16): the commands,
//! the live members and composites a tick keeps, and the show conversion. The maths is `zone.rs`.

use super::*;
use crate::zone::{
    self, content_index, layer_attribute, split_attribute, Content, Frame, Layer, LayerSet, Live,
    Media, MediaId, Member, Pick, Placed, Rect, Template, VideoWant, Zone, ZoneId, ZoneLook,
    ZoneSet, ZoneVals, FRAME_MAX_SIDE, INTENSITY, MAX_CONTENTS, MAX_LAYERS, MAX_ZONES,
    ZONE_PROFILE,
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

    /// ZON-12: add a video file to the show; the id given is ignored.
    pub fn media_add(&mut self, mut m: Media) -> Result<MediaId, CoreError> {
        zone::check_name(&m.name)?;
        let sane = !m.file.trim().is_empty()
            && m.width > 0
            && m.height > 0
            && m.duration.is_finite()
            && m.duration > 0.0
            && m.fps.is_finite()
            && m.fps > 0.0;
        if !sane {
            return Err(CoreError::InvalidOption(
                "media (a file name, sizes, duration and fps over 0)".into(),
            ));
        }
        m.id = (self.media.iter().map(|o| o.id).max()).map_or(1, |i| i.saturating_add(1));
        m.name = m.name.trim().to_string();
        let id = m.id;
        self.media.push(m);
        Ok(id)
    }

    fn media_find(&mut self, id: MediaId) -> Result<&mut Media, CoreError> {
        (self.media.iter_mut().find(|m| m.id == id))
            .ok_or_else(|| CoreError::InvalidOption(format!("media {id} (not in the show)")))
    }

    pub fn media_rename(&mut self, id: MediaId, name: &str) -> Result<(), CoreError> {
        zone::check_name(name)?;
        self.media_find(id)?.name = name.trim().to_string();
        Ok(())
    }

    /// Refused while a zone layer plays it, the message naming the first zone.
    pub fn media_remove(&mut self, id: MediaId) -> Result<(), CoreError> {
        self.media_find(id)?;
        let uses = |c: &Content| matches!(c, Content::Video { media, .. } if *media == id);
        if let Some(z) =
            (self.zones.iter()).find(|z| z.layers.iter().any(|l| l.contents.iter().any(uses)))
        {
            return Err(CoreError::InvalidOption(format!(
                "media {id} is used by zone {:?}",
                z.name
            )));
        }
        self.media.retain(|m| m.id != id);
        self.media_missing.remove(&id);
        Ok(())
    }

    /// The file is found again, under this name.
    pub fn media_relink(&mut self, id: MediaId, file: &str) -> Result<(), CoreError> {
        if file.trim().is_empty() {
            return Err(CoreError::InvalidOption("media file (empty)".into()));
        }
        self.media_find(id)?.file = file.to_string();
        if self.media_missing.remove(&id) {
            self.rebuild_zones();
        }
        Ok(())
    }

    /// ZON-12: the daemon cannot find the file (or can again). The first time: one warning.
    pub fn media_set_missing(&mut self, id: MediaId, missing: bool) {
        if !missing {
            if self.media_missing.remove(&id) {
                self.rebuild_zones();
            }
            return;
        }
        let Some(file) = (self.media.iter().find(|m| m.id == id)).map(|m| m.file.clone()) else {
            return;
        };
        if self.media_missing.insert(id) {
            self.warnings.push(Warning {
                at: self.last_tick.unwrap_or(0.0),
                message: format!("Video file missing: {file}"),
            });
            self.rebuild_zones();
        }
    }

    pub fn media_missing(&self, id: MediaId) -> bool {
        self.media_missing.contains(&id)
    }

    /// ZON-15: what is wrong with a zone, one line each.
    pub fn zone_status(&self, id: ZoneId) -> Vec<String> {
        let Some(zone) = self.zone(id) else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for c in zone.layers.iter().flat_map(|l| &l.contents) {
            let line = match c {
                Content::Video { media, .. } if self.media_missing.contains(media) => self
                    .media
                    .iter()
                    .find(|m| m.id == *media)
                    .map(|m| format!("Video file missing: {}", m.file)),
                Content::Ndi { source } if self.ndi_silent.contains(source) => {
                    Some(format!("NDI source silent: {source}"))
                }
                _ => None,
            };
            if let Some(l) = line.filter(|l| !out.contains(l)) {
                out.push(l);
            }
        }
        out
    }

    /// ZON-14: the NDI sources the core wants frames of. Allocation-free.
    pub fn zone_ndi(&self) -> impl Iterator<Item = zone::NdiWant<'_>> + '_ {
        self.zone_live.ndi(&self.zones)
    }

    /// ZON-14: a source sends nothing (or sends again). Live state; the first time it goes silent
    /// the engine warns once.
    pub fn ndi_set_silent(&mut self, source: &str, silent: bool) {
        if silent {
            if self.ndi_silent.insert(source.to_string()) {
                self.warnings.push(Warning {
                    at: self.last_tick.unwrap_or(0.0),
                    message: format!("NDI source silent: {source}"),
                });
            }
        } else {
            self.ndi_silent.remove(source);
        }
        self.zone_live.set_silent(source, silent);
    }

    /// ZON-14: what the daemon's finder last found. Live state: not saved, not undone.
    pub fn ndi_set(&mut self, available: bool, sources: Vec<String>) {
        self.ndi_found = (available, sources);
    }

    pub fn ndi(&self) -> (bool, &[String]) {
        (self.ndi_found.0, &self.ndi_found.1)
    }

    /// ZON-13: the frames the core wants, for the helper. Allocation-free.
    pub fn zone_videos(&self) -> impl Iterator<Item = VideoWant> + '_ {
        self.zone_live.videos(&self.zones, &self.media)
    }

    /// ZON-13: the newest frame of a video layer, used from the next tick on. Refused (and the
    /// layer keeps its last frame) for a layer that is no playable video, a side of 0 or over
    /// `FRAME_MAX_SIDE`, or pixels that do not fit the size.
    pub fn zone_video_frame(
        &mut self,
        id: ZoneId,
        layer: usize,
        frame: Frame,
    ) -> Result<(), CoreError> {
        let zone = self.zone(id).ok_or_else(|| missing(id))?;
        Self::layer_check(zone, layer)?;
        let fits = (1..=FRAME_MAX_SIDE).contains(&frame.width)
            && (1..=FRAME_MAX_SIDE).contains(&frame.height)
            && frame.rgba.len() == frame.width as usize * frame.height as usize * 4;
        if !fits {
            return Err(CoreError::InvalidOption(format!(
                "frame {} x {} with {} bytes (1 to {FRAME_MAX_SIDE} per side, 4 bytes a pixel)",
                frame.width,
                frame.height,
                frame.rgba.len()
            )));
        }
        if !self.zone_live.set_frame(id, layer, frame) {
            return Err(CoreError::InvalidOption(format!(
                "layer {layer} (not a video that plays)"
            )));
        }
        Ok(())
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

    /// ZON-15: a `side` x `side` 8-bit RGBA picture of a zone (`layer`: that layer alone), rows
    /// top first, the top row the back of the canvas. False, and `out` untouched, for an unknown
    /// zone or layer.
    pub fn zone_preview(
        &self,
        id: ZoneId,
        layer: Option<usize>,
        side: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let at = |x: usize, y: usize| {
            let u = (x as f32 + 0.5) / side as f32;
            let v = 1.0 - (y as f32 + 0.5) / side as f32;
            self.zone_live
                .preview_point(&self.zones, &self.palettes, id, layer, (u, v))
        };
        if at(0, 0).is_none() {
            return false;
        }
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.clear();
        out.reserve(side * side * 4);
        for y in 0..side {
            for x in 0..side {
                let Some((c, a)) = at(x, y) else {
                    return false;
                };
                out.extend([byte(c.r), byte(c.g), byte(c.b), byte(a)]);
            }
        }
        true
    }

    /// ZON-15: the zone fixture's values of the last tick.
    pub fn zone_look(&self, id: ZoneId) -> Option<ZoneLook> {
        self.zone_live.look(&self.zones, id)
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

    /// ZON-07: what a layer's contents and mask name must exist in the show.
    fn check_refs(&self, layer: &Layer) -> Result<(), CoreError> {
        for id in layer.images() {
            if !self.images.iter().any(|i| i.id == id) {
                return Err(CoreError::InvalidOption(format!(
                    "image {id} (not in the show)"
                )));
            }
        }
        layer.contents.iter().try_for_each(|c| self.check_media(c))
    }

    fn check_media(&self, content: &Content) -> Result<(), CoreError> {
        match content {
            Content::Video { media, .. } if !self.media.iter().any(|m| m.id == *media) => Err(
                CoreError::InvalidOption(format!("media {media} (not in the show)")),
            ),
            _ => Ok(()),
        }
    }

    /// ZON-08: the fixture a zone owns: its handle, no number, no output.
    fn zone_fixture(zone: &Zone) -> Fixture {
        Fixture {
            id: zone.fixture,
            number: 0,
            name: zone.name.clone(),
            profile: ZONE_PROFILE.into(),
            mode: Some(zone::mode_name(zone.layers.len())),
            universe: 0,
            address: 1,
            handle: Some(zone.handle),
            parked: false,
            behaviour: Default::default(),
            frozen_cells: Default::default(),
            swap_pan_tilt: false,
            place: None,
        }
    }

    /// ZON-08: a zone has its fixture's handle (the fixture's can move, PAT-14).
    pub(super) fn sync_zone_handles(&mut self) {
        for z in &mut self.zones {
            if let Some(h) = self.fixtures.get(&z.fixture).and_then(|f| f.handle) {
                z.handle = h;
            }
        }
    }

    /// ZON-08: the fixture's mode follows the zone's number of layers; the values of attributes
    /// it keeps stay (they sit at their layer's position).
    fn sync_zone_mode(&mut self, id: ZoneId) {
        let Some(zone) = self.zones.iter().find(|z| z.id == id) else {
            return;
        };
        let (fixture, mode) = (zone.fixture, zone::mode_name(zone.layers.len()));
        let old =
            (self.fixtures.get(&fixture)).and_then(|f| resolve_mode(&self.profiles, f).cloned());
        if let Some(f) = self.fixtures.get_mut(&fixture) {
            f.mode = Some(mode);
        }
        self.refresh_held(fixture, old.as_ref());
    }

    /// ZON-08: put a level on one of the zone's attributes in the programmer.
    fn zone_put(&mut self, id: ZoneId, name: &str, value: Value) -> Result<(), CoreError> {
        let fixture = self.zone(id).ok_or_else(|| missing(id))?.fixture;
        self.set_item_value(Item::fixture(fixture), name, value)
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
        let mut zone = Zone::new(id, name, handle, rect);
        zone.fixture = self.next_id;
        self.install(Self::zone_fixture(&zone))?; // ZON-08
        self.zones.push(zone);
        self.rebuild_zones();
        Ok(id)
    }

    /// ZON-01: a zone around the selected items that have a place, a quarter metre to each side.
    pub fn zone_from_selection(&mut self, name: &str) -> Result<ZoneId, CoreError> {
        self.zone_from_selection_with(name, None)
    }

    /// ZON-19: [`Engine::zone_from_selection`] with a template.
    pub fn zone_from_selection_with(
        &mut self,
        name: &str,
        template: Option<Template>,
    ) -> Result<ZoneId, CoreError> {
        let points: Vec<(f32, f32)> = (self.programmer.items().iter())
            .filter_map(|item| self.item_place_xy(*item))
            .collect();
        let rect = Self::points_rect(&points).ok_or_else(|| {
            CoreError::InvalidOption("zone from selection (nothing selected has a place)".into())
        })?;
        self.zone_create_with(name, Some(rect), template)
    }

    /// The place of an item on the plan: a cell's own point.
    fn item_place_xy(&self, item: Item) -> Option<(f32, f32)> {
        let p = self.fixtures.get(&item.fixture)?.place?;
        Some(match item.cell {
            None => (p.x, p.y),
            Some(c) => p.cell_xy(
                usize::from(c).saturating_sub(1),
                self.cell_count(item.fixture),
            ),
        })
    }

    /// The box around points, a quarter metre to each side; none for no points.
    fn points_rect(points: &[(f32, f32)]) -> Option<Rect> {
        if points.is_empty() {
            return None;
        }
        let fold = |pick: fn(&(f32, f32)) -> f32| {
            let lo = points.iter().map(pick).fold(f32::INFINITY, f32::min);
            let hi = points.iter().map(pick).fold(f32::NEG_INFINITY, f32::max);
            ((lo + hi) / 2.0, hi - lo + 0.5)
        };
        let ((x, w), (y, h)) = (fold(|p| p.0), fold(|p| p.1));
        Some(Rect {
            x,
            y,
            z: 0.0,
            w,
            h,
            rot: 0.0,
        })
    }

    /// ZON-19: [`Engine::zone_create`] with the rectangle optional (the box around every placed,
    /// unparked fixture, else 4 x 3 m around the origin) and a template. Everything is checked
    /// before the zone is made, so a refusal makes none.
    pub fn zone_create_with(
        &mut self,
        name: &str,
        rect: Option<Rect>,
        template: Option<Template>,
    ) -> Result<ZoneId, CoreError> {
        let rect = rect.unwrap_or_else(|| {
            let points: Vec<(f32, f32)> = (self.fixtures.values())
                .filter(|f| !f.parked)
                .filter_map(|f| f.place.map(|p| (p.x, p.y)))
                .collect();
            Self::points_rect(&points).unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 4.0,
                h: 3.0,
                rot: 0.0,
            })
        });
        let Some(template) = template else {
            return self.zone_create(name, rect);
        };
        let bpm = (template == Template::ColourWave).then_some(10.0);
        let ambilight = matches!(template, Template::Ambilight { .. });
        let layers = self.template_layers(name, template)?;
        let id = self.zone_create(name, rect)?;
        let made = (|| {
            for (content, blend) in layers {
                let at = self.zone_layer_add(id, content, None)?;
                if blend != zone::Blend::Over {
                    self.zone_layer_set(id, at, LayerSet::Blend(blend))?;
                }
            }
            let mut sets = vec![ZoneSet::Intensity(0.0)];
            if ambilight {
                sets.push(ZoneSet::Output(Some(crate::effect::MapOutput::Colour)));
            }
            sets.extend(bpm.map(ZoneSet::Bpm));
            self.zone_set(id, &sets)
        })();
        if let Err(e) = made {
            let _ = self.zone_delete(id);
            return Err(e);
        }
        Ok(id)
    }

    /// ZON-19: the layers (bottom first) a template makes, checked.
    fn template_layers(
        &self,
        name: &str,
        template: Template,
    ) -> Result<Vec<(Content, zone::Blend)>, CoreError> {
        use crate::effect::{check_text, Map, MapSource};
        // The global colours of the first two colour palettes by number, else LEE 105 and 119.
        let mut numbered: Vec<(u32, TargetColour)> = (self.palettes.values())
            .filter(|p| p.window == crate::palette::Window::Colours)
            .filter_map(|p| match p.global.get("Colour") {
                Some(GlobalValue::Value(Value::Colour(c))) => Some((p.number, *c)),
                _ => None,
            })
            .collect();
        numbered.sort_by_key(|(n, _)| *n);
        let gels = crate::gel::GelTable::lee();
        let fallback = |n: u32, d: TargetColour| gels.colour(n).unwrap_or(d);
        let colours = [
            numbered
                .first()
                .map_or_else(|| fallback(105, TargetColour::WHITE), |p| p.1),
            numbered.get(1).map_or_else(
                || {
                    fallback(
                        119,
                        TargetColour {
                            r: 0.0,
                            g: 0.0,
                            b: 1.0,
                        },
                    )
                },
                |p| p.1,
            ),
        ];
        let generator = |source, colours: Vec<TargetColour>, map, crossfade| Content::Generator {
            source,
            map,
            colours,
            crossfade,
        };
        let layers = match template {
            Template::Ambilight { source } => {
                let source = match source {
                    Some(s) => s,
                    None => (self.ndi_found.1.first().cloned())
                        .ok_or_else(|| CoreError::InvalidOption("No NDI source found".into()))?,
                };
                vec![(Content::Ndi { source }, zone::Blend::Over)]
            }
            Template::ColourWave => vec![(
                generator(MapSource::Linear, colours.to_vec(), Map::default(), 1.0),
                zone::Blend::Over,
            )],
            Template::Ripple => vec![(
                generator(MapSource::Radial, colours.to_vec(), Map::default(), 1.0),
                zone::Blend::Over,
            )],
            Template::Text => {
                let text = if check_text(name.trim(), false).is_ok() {
                    name.trim()
                } else {
                    "Text"
                };
                let map = Map {
                    text: text.to_string(),
                    ..Map::default()
                };
                let black = TargetColour {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                };
                vec![
                    (
                        Content::Solid {
                            colour: colours[0],
                            palette: None,
                        },
                        zone::Blend::Over,
                    ),
                    (
                        generator(MapSource::Text, vec![TargetColour::WHITE, black], map, 0.0),
                        zone::Blend::Max,
                    ),
                ]
            }
            Template::Video { media } => {
                let media = match media {
                    Some(m) => m,
                    None => (self.media.first().map(|m| m.id))
                        .ok_or_else(|| CoreError::InvalidOption("Import a video first".into()))?,
                };
                vec![(
                    Content::Video {
                        media,
                        mode: zone::VideoMode::Loop,
                    },
                    zone::Blend::Over,
                )]
            }
        };
        for (c, _) in &layers {
            c.validate()?;
            self.check_media(c)?;
        }
        Ok(layers)
    }

    /// ZON-01, 04: several values at once; all are checked before any is set.
    pub fn zone_set(&mut self, id: ZoneId, sets: &[ZoneSet]) -> Result<(), CoreError> {
        self.zone_at(id)?;
        sets.iter().try_for_each(ZoneSet::validate)?;
        let zone = self.zone_mut(id)?;
        for set in sets {
            set.apply(zone);
        }
        for set in sets {
            if let ZoneSet::Intensity(v) = set {
                self.zone_put(id, INTENSITY, Value::Level(*v))?; // ZON-08
            }
        }
        self.rebuild_zones();
        Ok(())
    }

    pub fn zone_rename(&mut self, id: ZoneId, name: &str) -> Result<(), CoreError> {
        zone::check_name(name)?;
        let zone = self.zone_mut(id)?;
        zone.name = name.trim().to_string();
        let (fixture, name) = (zone.fixture, zone.name.clone());
        if let Some(f) = self.fixtures.get_mut(&fixture) {
            f.name = name;
        }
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
        let zone = self.zones.remove(at);
        // ZON-08: its values leave the programmer, the cues and the palettes as a fixture's do.
        if self.fixtures.contains_key(&zone.fixture) {
            self.patch_remove(&[zone.fixture])?;
        }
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
        self.sync_zone_mode(id);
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
        self.sync_zone_mode(id);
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

    /// ZON-09: add an entry to a layer's content list; its index.
    pub fn zone_content_add(
        &mut self,
        id: ZoneId,
        layer: usize,
        content: Content,
    ) -> Result<usize, CoreError> {
        content.validate()?;
        self.check_media(&content)?;
        let zone = self.zone_mut(id)?;
        Self::layer_check(zone, layer)?;
        let entry = (zone.layers.get_mut(layer)).ok_or_else(|| missing(id))?;
        if entry.contents.len() >= MAX_CONTENTS {
            return Err(CoreError::InvalidOption(format!(
                "contents (at most {MAX_CONTENTS})"
            )));
        }
        entry.contents.push(content);
        let index = entry.contents.len() - 1;
        self.rebuild_zones();
        Ok(index)
    }

    /// ZON-08, 09: Blend, Contrast and Mask are the layer's; the rest goes to the zone fixture's
    /// attributes in the programmer, a content as the level of its entry (listed first if new).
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
        let mut levels = set.levels();
        if let LayerSet::Content(c) = &set {
            let at = match changed.contents.iter().position(|e| e == c) {
                Some(at) => at,
                None => self.zone_content_add(id, layer, c.clone())?,
            };
            levels.push(("Content", Value::Level(zone::content_level(at))));
        } else if let Some(slot) = self.zone_mut(id)?.layers.get_mut(layer) {
            *slot = changed;
        }
        for (what, value) in levels {
            self.zone_put(id, &layer_attribute(layer, what), value)?;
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
                    z: p.z,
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
                    z: p.z,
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
        let mut live = Live::build(
            &self.zones,
            &placed,
            &self.images,
            &self.media_missing,
            &self.ndi_silent,
            &self.zone_live,
        );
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
            for v in [p.x, p.y, p.z, p.rot, p.cell_pitch] {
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
            for v in [z.rect.x, z.rect.y, z.rect.z, z.rect.w, z.rect.h, z.rect.rot] {
                eat(u64::from(v.to_bits()));
            }
        }
        h | 1
    }

    /// ZON-02, 07, 10: the zones' part of a tick: the members when the places moved, then the
    /// clocks and composites. Allocates nothing while the places stand still.
    pub(super) fn tick_zones(&mut self, now: Timestamp, vals: &[(ZoneId, ZoneVals)]) {
        if self.zones.is_empty() && self.zone_live.fingerprint == 0 {
            return;
        }
        if self.zone_live.fingerprint != self.zone_fingerprint() {
            self.rebuild_zones();
        }
        self.zone_live
            .advance(&self.zones, &self.palettes, now, vals);
    }

    /// ZON-08, 09: what each zone's fixture says this tick: merged like any fixture (with no zone
    /// acting on it): the sources, held values, effects, masters and the Grand Master. Opacity is
    /// the merge winner alone (nobody proposing it is 100 %). A `Ln Content` that a cue list is
    /// fading between two entries is the pair and how far the fade is (the entries between are
    /// never drawn). Allocates nothing once `out` has room.
    pub(super) fn zone_values(&mut self, now: Timestamp, out: &mut Vec<(ZoneId, ZoneVals)>) {
        if self.zones.is_empty() {
            return;
        }
        let empty = Live::default();
        merge_parts!(self, stage, sources, masters, highlight, effects);
        let pass = Pass {
            sources: &sources,
            masters: &masters,
            highlight: &highlight,
            effects: &effects,
            zones: &empty,
            grand_master: self.grand_master,
            dbo: self.dbo,
            now,
        };
        for zone in &self.zones {
            let Some(fixture) = self.fixtures.get(&zone.fixture) else {
                continue;
            };
            let Some(mode) = resolve_mode(&self.profiles, fixture) else {
                continue;
            };
            let item = Item::fixture(fixture.id);
            let held = self.held.entry(item).or_default();
            let mut vals = ZoneVals::default();
            for l in mode.logical_attributes() {
                let layer = split_attribute(l.name);
                let merge =
                    || merge_attribute(&sources, fixture, mode, &l, now, (None, &|_| false), None);
                if let Some((i, "Opacity")) = layer {
                    let v = merge().map_or(Value::Level(1.0), |c| c.value);
                    if let Some(lv) = vals.layers.get_mut(i) {
                        lv.set("Opacity", v);
                    }
                    continue;
                }
                let o = pass.fixture_value(fixture, mode, &l, 1.0, held, None);
                if let Some(v) = o.held {
                    match held.get_mut(l.name) {
                        Some(slot) => *slot = v,
                        None => {
                            held.insert(l.name.to_string(), v);
                        }
                    }
                }
                let Some((i, what)) = layer else {
                    if l.name == INTENSITY {
                        vals.intensity = o.value.level();
                        if o.after_masters.is_some_and(|v| v > 0.0) {
                            self.mid_lit.push(fixture.id);
                        }
                    }
                    continue;
                };
                let Some(lv) = vals.layers.get_mut(i) else {
                    continue;
                };
                lv.set(what, o.value);
                if what == "Content" {
                    let single = content_index(o.value.level());
                    lv.pick = Pick {
                        a: single,
                        b: single,
                        k: 0.0,
                    };
                    let fade = merge().and_then(|c| match c.via.playback {
                        Some((id, true)) => {
                            sources
                                .states
                                .get(&id)?
                                .run
                                .fade_parts(item, l.name, now, |s| {
                                    resolve_stored(&self.palettes, item, fixture, mode, l.name, s)
                                })
                        }
                        _ => None,
                    });
                    if let Some((from, to, k)) = fade {
                        let (a, b) = (content_index(from.level()), content_index(to.level()));
                        lv.pick = match (a == b, k) {
                            (true, _) => Pick { a, b: a, k: 0.0 },
                            (_, k) if k <= 0.0 => Pick { a, b: a, k: 0.0 },
                            (_, k) if k >= 1.0 => Pick { a: b, b, k: 0.0 },
                            (_, k) => Pick { a, b, k },
                        };
                    }
                }
            }
            out.push((zone.id, vals));
        }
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
            // ZON-08: the fixture keeps its id unless a fixture already has it (or the file has
            // none, as one made before there were fixtures).
            if z.fixture == 0 || self.fixtures.contains_key(&z.fixture) {
                if z.fixture != 0 {
                    warnings.push(format!("zone {name:?}: its fixture id was taken, moved"));
                }
                z.fixture = self.next_id;
            }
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
            if let Err(e) = self.install(Self::zone_fixture(&z)) {
                warnings.push(format!("zone {name:?} left out: {e}"));
                continue;
            }
            self.zone_next_id = self.zone_next_id.max(z.id.saturating_add(1));
            self.zones.push(z);
        }
        self.rebuild_zones();
    }
}
