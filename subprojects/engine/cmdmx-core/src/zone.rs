//! Zones (P2-14, IDEA-63, ADR-015; `specs/modules/zones.md` ZON-01..07, 10, 11, 16): a rectangle
//! on the plan with a stack of layers, composed into one picture that the members inside the
//! rectangle show. Pure data and maths; the engine owns the state and calls in here
//! (`engine/zones.rs`). ZON-08, 09 (ZNB-02): a zone's intensity and each layer's opacity, content
//! pick, transform, tint, speed and brightness are the attributes of a fixture the zone owns
//! ([`ZONE_PROFILE`]), so every source that drives a fixture drives them; the engine reads them
//! back each tick as [`ZoneVals`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use crate::colour::TargetColour;
use crate::effect::{check_text, sample_map, sample_volume, Map, MapOutput, MapSource};
use crate::image::{Image, ImageId};
use crate::palette::{GlobalValue, Palette, PaletteId};
use crate::patch::{FixtureId, Handle};
use crate::profile::{Mode, Profile, COLOUR, DIMMER};
use crate::programmer::{Item, Programmer};
use crate::value::Value;
use crate::{CoreError, Timestamp};

pub type ZoneId = u32;
pub type MediaId = u32;

/// ZON-01: zones in a show.
pub const MAX_ZONES: usize = 32;
/// ZON-04: layers in a zone.
pub const MAX_LAYERS: usize = 8;
/// ZON-13: the long side of a video frame the core takes.
pub const FRAME_MAX_SIDE: u32 = 256;

/// ZON-13: one video frame, 8-bit RGBA, row 0 the back of the zone (v = 1).
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

/// ZON-13: a frame the core wants from the helper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoWant {
    pub zone: ZoneId,
    pub layer: usize,
    pub media: MediaId,
    pub position: f64,
    pub max_side: u32,
}

/// ZON-14: an NDI source the core wants frames of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NdiWant<'a> {
    pub zone: ZoneId,
    pub layer: usize,
    pub source: &'a str,
    pub max_side: u32,
}

/// ZON-07: where a video stands (seconds) when its layer's video clock reads `t`.
pub fn video_position(mode: VideoMode, t: f64, duration: f64, fps: f32) -> f64 {
    if !t.is_finite() || !duration.is_finite() || duration <= 0.0 {
        return 0.0;
    }
    let fps = f64::from(fps);
    let last = if fps.is_finite() && fps > 0.0 {
        (duration - 1.0 / fps).max(0.0)
    } else {
        duration
    };
    match mode {
        VideoMode::Loop => t.rem_euclid(duration),
        VideoMode::Once => t.clamp(0.0, last),
        VideoMode::Bounce => {
            let m = t.rem_euclid(2.0 * duration);
            (if m > duration { 2.0 * duration - m } else { m }).min(last)
        }
        VideoMode::Hold => 0.0,
    }
}

/// ZON-04: layer entries in a layer's content list (`Ln Content` picks one by its index).
pub const MAX_CONTENTS: usize = 64;

/// ZON-08: the profile of every zone's fixture; the engine makes it, a show never holds it.
pub const ZONE_PROFILE: &str = "cmdmx:zone";
/// ZON-08: the zone's own attribute.
pub const INTENSITY: &str = "Intensity";

fn one() -> f32 {
    1.0
}

fn default_bpm() -> f32 {
    30.0
}

fn bad<T>(what: &str, shown: impl std::fmt::Display, expected: &str) -> Result<T, CoreError> {
    Err(CoreError::InvalidOption(format!(
        "{what} {shown} (expected {expected})"
    )))
}

fn in_range(what: &str, v: f32, lo: f32, hi: f32) -> Result<(), CoreError> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        bad(what, v, &format!("{lo} to {hi}"))
    }
}

fn check_colour(what: &str, c: TargetColour) -> Result<(), CoreError> {
    [c.r, c.g, c.b]
        .into_iter()
        .try_for_each(|v| in_range(what, v, 0.0, 1.0))
}

/// ZON-01: metres on the plan, x and y the centre, `rot` degrees clockwise seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    /// ZON-21: the height of the centre (metres); 0 and absent from a file for a flat zone.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub z: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rot: f32,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// ZON-21: the plane a zone's rect stands on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Plane {
    #[default]
    Top,
    Front,
    Side,
    /// `tilt` about x (a positive tilt lifts the back edge), then `pan` about z, degrees.
    Tilted {
        pan: f32,
        tilt: f32,
    },
    /// ZON-23: a box of space, [`Zone::volume`].
    Volume,
}

impl Plane {
    pub fn validate(&self) -> Result<(), CoreError> {
        if let Plane::Tilted { pan, tilt } = *self {
            in_range("plane pan", pan, -360.0, 360.0)?;
            in_range("plane tilt", tilt, -360.0, 360.0)?;
        }
        Ok(())
    }

    /// The frame (e_u, e_v, n) of the plane.
    fn frame(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        match *self {
            Plane::Top => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            Plane::Front => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            Plane::Side => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]),
            // ZON-23: a volume has no frame; `Live::build` reads its box.
            Plane::Volume => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            Plane::Tilted { pan, tilt } => {
                let (st, ct) = tilt.to_radians().sin_cos();
                let (sp, cp) = pan.to_radians().sin_cos();
                // Turn about z clockwise seen from above.
                let turn = |[x, y, z]: [f32; 3]| [x * cp + y * sp, y * cp - x * sp, z];
                (
                    turn([1.0, 0.0, 0.0]),
                    turn([0.0, ct, st]),
                    turn([0.0, -st, ct]),
                )
            }
        }
    }
}

/// ZON-23: a box of space: the centre (metres), the size along x (`w`), y (`d`) and z (`h`), and
/// `rot` degrees about z clockwise seen from above, as a rect's.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Box3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
    pub d: f32,
    pub h: f32,
    #[serde(default)]
    pub rot: f32,
}

impl Box3 {
    pub fn validate(&self) -> Result<(), CoreError> {
        let all = [self.x, self.y, self.z, self.w, self.d, self.h, self.rot];
        if !all.iter().all(|v| v.is_finite()) {
            return bad("box", format!("{self:?}"), "finite numbers");
        }
        if self.w < 0.1 || self.d < 0.1 || self.h < 0.1 {
            return bad(
                "box size",
                format!("{} x {} x {}", self.w, self.d, self.h),
                "at least 0.1",
            );
        }
        in_range("box rot", self.rot, 0.0, 360.0)
    }

    /// ZON-23: the point (u, v, w) of a place, each 0..1 inside: u left to right, v front to
    /// back (turned back by `rot` as ZON-03 does), w bottom to top.
    fn point(&self, (x, y, z): (f32, f32, f32)) -> (f32, f32, f32) {
        let (dx, dy) = (x - self.x, y - self.y);
        let (s, c) = self.rot.to_radians().sin_cos();
        let (rx, ry) = (dx * c - dy * s, dx * s + dy * c);
        (
            0.5 + rx / self.w,
            0.5 + ry / self.d,
            0.5 + (z - self.z) / self.h,
        )
    }
}

/// ZON-23: which 2D canvas of a volume the layers' 2D contents and masks draw on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slice {
    /// (u, v) through w.
    Top,
    /// (u, w) through v.
    #[default]
    Front,
    /// (v, w) through u.
    Side,
}

impl Slice {
    /// A volume point (u, v, w) as the canvas point (a, b) and the third axis c.
    fn to_slice(self, (u, v, w): (f32, f32, f32)) -> (f32, f32, f32) {
        match self {
            Slice::Top => (u, v, w),
            Slice::Front => (u, w, v),
            Slice::Side => (v, w, u),
        }
    }

    /// The volume point (u, v, w) of the canvas point (a, b) and the third axis c.
    fn unslice(self, (a, b): (f32, f32), c: f32) -> (f32, f32, f32) {
        match self {
            Slice::Top => (a, b, c),
            Slice::Front => (a, c, b),
            Slice::Side => (c, a, b),
        }
    }
}

/// ZON-22: which distances from the plane a member may have; a missing bound does not limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Depth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub far: Option<f32>,
}

impl Depth {
    pub fn validate(&self) -> Result<(), CoreError> {
        for v in [self.near, self.far].into_iter().flatten() {
            if !v.is_finite() {
                return bad("depth", v, "a finite number");
            }
        }
        match (self.near, self.far) {
            (Some(n), Some(f)) if n > f => bad("depth near", n, &format!("at most far {f}")),
            _ => Ok(()),
        }
    }

    fn holds(&self, d: f32) -> bool {
        self.near.is_none_or(|n| d >= n) && self.far.is_none_or(|f| d <= f)
    }
}

impl Rect {
    pub fn validate(&self) -> Result<(), CoreError> {
        if ![self.x, self.y, self.z, self.w, self.h, self.rot]
            .iter()
            .all(|v| v.is_finite())
        {
            return bad("rect", format!("{self:?}"), "finite numbers");
        }
        if self.w < 0.1 || self.h < 0.1 {
            return bad(
                "rect size",
                format!("{} x {}", self.w, self.h),
                "at least 0.1",
            );
        }
        in_range("rect rot", self.rot, 0.0, 360.0)
    }

    /// ZON-03: the canvas point (u, v) of a place: turned back by `rot` around the centre, then
    /// 0..1 across the width and the height. Inside means 0 ≤ u, v ≤ 1.
    pub fn canvas_point(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (dx, dy) = (x - self.x, y - self.y);
        let (s, c) = self.rot.to_radians().sin_cos();
        let (rx, ry) = (dx * c - dy * s, dx * s + dy * c);
        (0.5 + rx / self.w, 0.5 + ry / self.h)
    }

    /// ZON-21: the canvas point (u, v) and the distance from the plane of a place (x, y, z).
    /// `Top` keeps [`Rect::canvas_point`]'s maths; its distance is z − centre z.
    fn project(&self, plane: Plane, (x, y, z): (f32, f32, f32)) -> (f32, f32, f32) {
        if plane == Plane::Top {
            let (u, v) = self.canvas_point((x, y));
            return (u, v, z - self.z);
        }
        let (eu, ev, n) = plane.frame();
        let d = [x - self.x, y - self.y, z - self.z];
        let dot = |e: [f32; 3]| d[0] * e[0] + d[1] * e[1] + d[2] * e[2];
        let (a, b) = (dot(eu), dot(ev));
        let (s, c) = self.rot.to_radians().sin_cos();
        let (rx, ry) = (a * c - b * s, a * s + b * c);
        (0.5 + rx / self.w, 0.5 + ry / self.h, dot(n))
    }
}

/// ZON-05: how a layer meets the composite below it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    #[default]
    Over,
    Add,
    Max,
    Multiply,
    Screen,
}

/// ZON-05: layer colour `c` at alpha `a` over the composite `(v, below)`: each component moves
/// from `v` towards what the blend makes of `v` and `c`, by `a`; alpha grows to a + below·(1 − a).
pub fn blend(
    (v, below): (TargetColour, f32),
    c: TargetColour,
    a: f32,
    mode: Blend,
) -> (TargetColour, f32) {
    let f = |v: f32, c: f32| {
        let m = match mode {
            Blend::Over => c,
            Blend::Add => v + c,
            Blend::Max => v.max(c),
            Blend::Multiply => v * c,
            Blend::Screen => 1.0 - (1.0 - v) * (1.0 - c),
        };
        (v + (m - v) * a).clamp(0.0, 1.0)
    };
    (
        TargetColour {
            r: f(v.r, c.r),
            g: f(v.g, c.g),
            b: f(v.b, c.b),
        },
        (a + below * (1.0 - a)).clamp(0.0, 1.0),
    )
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoMode {
    #[default]
    Loop,
    Once,
    Bounce,
    Hold,
}

/// ZON-07: what a layer shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Content {
    /// A colour, or a reference to a palette's global Colour (`colour` is the fallback).
    Solid {
        colour: TargetColour,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        palette: Option<PaletteId>,
    },
    /// FX-84's pictures over the zone's canvas; `map.output` is unused.
    Generator {
        source: MapSource,
        #[serde(default)]
        map: Map,
        colours: Vec<TargetColour>,
        #[serde(default)]
        crossfade: f32,
    },
    /// ZNB-04: composes as transparent until then.
    Video {
        media: MediaId,
        #[serde(default)]
        mode: VideoMode,
    },
    /// ZNB-05: composes as transparent until then.
    Ndi { source: String },
    /// ZON-23: a picture in 3D, read at the member's point in the volume (on a flat zone, at its
    /// canvas through the middle of the third axis).
    Generator3 {
        source: Source3,
        #[serde(default)]
        map: Map3,
        colours: Vec<TargetColour>,
        #[serde(default)]
        crossfade: f32,
    },
}

/// ZON-23: what a `Generator3` draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source3 {
    Plane3,
    Sphere,
    Noise3,
}

/// ZON-23: where and how a `Generator3` draws, in (u, v, w).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map3 {
    pub pan: f32,
    pub tilt: f32,
    pub centre: [f32; 3],
    pub zoom: f32,
    pub repeat: u8,
}

impl Default for Map3 {
    fn default() -> Map3 {
        Map3 {
            pan: 0.0,
            tilt: 0.0,
            centre: [0.5; 3],
            zoom: 1.0,
            repeat: 1,
        }
    }
}

impl Map3 {
    fn validate(&self) -> Result<(), CoreError> {
        in_range("map pan", self.pan, -360.0, 360.0)?;
        in_range("map tilt", self.tilt, -360.0, 360.0)?;
        self.centre
            .iter()
            .try_for_each(|c| in_range("map centre", *c, 0.0, 1.0))?;
        in_range("map zoom", self.zoom, 0.1, 10.0)?;
        in_range("map repeat", f32::from(self.repeat), 1.0, 16.0)
    }
}

impl Content {
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            Content::Solid { colour, .. } => check_colour("colour", *colour),
            Content::Generator {
                source,
                map,
                colours,
                crossfade,
            } => {
                map.validate()?;
                if *source == MapSource::Text {
                    check_text(&map.text, true)?;
                }
                if !(2..=8).contains(&colours.len()) {
                    return bad("colours", colours.len(), "2 to 8 colours");
                }
                colours
                    .iter()
                    .try_for_each(|c| check_colour("colour", *c))?;
                in_range("crossfade", *crossfade, 0.0, 1.0)
            }
            Content::Generator3 {
                map,
                colours,
                crossfade,
                ..
            } => {
                map.validate()?;
                if !(2..=8).contains(&colours.len()) {
                    return bad("colours", colours.len(), "2 to 8 colours");
                }
                colours
                    .iter()
                    .try_for_each(|c| check_colour("colour", *c))?;
                in_range("crossfade", *crossfade, 0.0, 1.0)
            }
            Content::Video { .. } => Ok(()),
            Content::Ndi { source } => {
                let n = source.chars().count();
                if (1..=256).contains(&n) {
                    Ok(())
                } else {
                    bad("ndi source", n, "1 to 256 characters")
                }
            }
        }
    }

    /// The image a generator shows.
    pub(crate) fn image(&self) -> Option<ImageId> {
        match self {
            Content::Generator { map, .. } => map.image,
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskShape {
    Rect,
    Ellipse,
}

/// ZON-06.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Mask {
    #[default]
    None,
    Below {
        #[serde(default)]
        invert: bool,
    },
    Shape {
        shape: MaskShape,
        #[serde(default)]
        softness: f32,
        #[serde(default)]
        invert: bool,
    },
    Image {
        image: ImageId,
        #[serde(default)]
        invert: bool,
    },
}

impl Mask {
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            Mask::Shape { softness, .. } => in_range("softness", *softness, 0.0, 1.0),
            _ => Ok(()),
        }
    }

    pub(crate) fn image(&self) -> Option<ImageId> {
        match self {
            Mask::Image { image, .. } => Some(*image),
            _ => None,
        }
    }
}

/// SHW-43: a layer's `contents`, or the one `content` of a show saved before ZON-09.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Content>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        Many(Vec<Content>),
        One(Content),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::Many(v) => v,
        OneOrMany::One(c) => vec![c],
    })
}

/// ZON-04, 09: a layer: the list its `Ln Content` picks from, and what is the layer's own.
/// Opacity, offset, scale, rotation, tint, speed and brightness are the zone fixture's (ZON-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// 1 to 64 entries; entry `i` is picked by the level [`content_level`]`(i)`. A show saved
    /// before content lists (schema 27, #425) has one `content`: it is read as the list of one.
    #[serde(alias = "content", deserialize_with = "one_or_many")]
    pub contents: Vec<Content>,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default = "one")]
    pub contrast: f32,
    #[serde(default)]
    pub mask: Mask,
}

impl Layer {
    pub fn new(content: Content) -> Layer {
        Layer {
            contents: vec![content],
            blend: Blend::Over,
            contrast: 1.0,
            mask: Mask::None,
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if !(1..=MAX_CONTENTS).contains(&self.contents.len()) {
            return bad("contents", self.contents.len(), "1 to 64 entries");
        }
        self.contents.iter().try_for_each(Content::validate)?;
        self.mask.validate()?;
        in_range("contrast", self.contrast, 0.0, 2.0)
    }

    /// The images this layer needs: its contents' and its mask's.
    pub fn images(&self) -> impl Iterator<Item = ImageId> + '_ {
        (self.contents.iter().filter_map(Content::image)).chain(self.mask.image())
    }
}

/// ZON-09: the level that picks content entry `index`.
pub fn content_level(index: usize) -> f32 {
    index as f32 / 255.0
}

/// ZON-09: the entry a level picks.
pub fn content_index(level: f32) -> usize {
    (level.clamp(0.0, 1.0) * 255.0).round() as usize
}

/// One change to a layer (`zone.layer_set`: `{"opacity": 0.5}`). Blend, contrast and mask are
/// the layer's own; the rest goes to the zone fixture's attributes (ZON-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerSet {
    Content(Content),
    Opacity(f32),
    Blend(Blend),
    Offset([f32; 2]),
    Scale(f32),
    Rotation(f32),
    Tint(TargetColour),
    Brightness(f32),
    Contrast(f32),
    Speed(f32),
    Mask(Mask),
}

impl LayerSet {
    /// The range of the value, and a content or mask entry on its own.
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            LayerSet::Content(c) => c.validate(),
            LayerSet::Opacity(v) => in_range("opacity", *v, 0.0, 1.0),
            LayerSet::Blend(_) => Ok(()),
            LayerSet::Offset(v) => v.iter().try_for_each(|v| in_range("offset", *v, -1.0, 1.0)),
            LayerSet::Scale(v) => in_range("scale", *v, 0.1, 10.0),
            LayerSet::Rotation(v) => in_range("rotation", *v, 0.0, 360.0),
            LayerSet::Tint(c) => check_colour("tint", *c),
            LayerSet::Brightness(v) => in_range("brightness", *v, -1.0, 1.0),
            LayerSet::Contrast(v) => in_range("contrast", *v, 0.0, 2.0),
            LayerSet::Speed(v) => in_range("speed", *v, -4.0, 4.0),
            LayerSet::Mask(m) => m.validate(),
        }
    }

    /// The layer as it is with this change if the layer owns it (else as it is), validated.
    pub fn applied(&self, layer: &Layer) -> Result<Layer, CoreError> {
        self.validate()?;
        let mut l = layer.clone();
        match self.clone() {
            LayerSet::Blend(v) => l.blend = v,
            LayerSet::Contrast(v) => l.contrast = v,
            LayerSet::Mask(v) => l.mask = v,
            _ => {}
        }
        l.validate()?;
        Ok(l)
    }

    /// ZON-08: the attributes (name after `Ln `) and levels the zone fixture takes for this change.
    pub fn levels(&self) -> Vec<(&'static str, Value)> {
        let l = |v: f32| Value::Level(v.clamp(0.0, 1.0));
        match self {
            LayerSet::Opacity(v) => vec![("Opacity", l(*v))],
            LayerSet::Offset([u, v]) => vec![
                ("Offset U", l((u + 1.0) / 2.0)),
                ("Offset V", l((v + 1.0) / 2.0)),
            ],
            LayerSet::Scale(v) => vec![("Scale", l((v * 10.0).log10() / 2.0))],
            LayerSet::Rotation(v) => vec![("Rotation", l(v / 360.0))],
            LayerSet::Tint(c) => vec![("Tint", Value::Colour(*c))],
            LayerSet::Speed(v) => vec![("Speed", l((v + 4.0) / 8.0))],
            LayerSet::Brightness(v) => vec![("Brightness", l((v + 1.0) / 2.0))],
            LayerSet::Content(_)
            | LayerSet::Blend(_)
            | LayerSet::Contrast(_)
            | LayerSet::Mask(_) => Vec::new(),
        }
    }
}

/// ZON-01: a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: ZoneId,
    pub name: String,
    pub handle: Handle,
    /// ZON-08: the fixture that carries the zone's values; 0 in a file made before there was one
    /// (loading gives it one).
    #[serde(default)]
    pub fixture: FixtureId,
    pub rect: Rect,
    /// ZON-21.
    #[serde(default, skip_serializing_if = "is_top")]
    pub plane: Plane,
    /// ZON-22.
    #[serde(default, skip_serializing_if = "is_unbounded")]
    pub depth: Depth,
    /// ZON-23: the box of a `Volume` zone (kept, unused, on another plane).
    #[serde(rename = "box", default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<Box3>,
    /// ZON-23: the canvas 2D contents and masks draw on in a volume.
    #[serde(default, skip_serializing_if = "is_front")]
    pub slice: Slice,
    /// Items kept out; a whole-fixture item keeps all its cells out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<Item>,
    #[serde(default = "default_bpm")]
    pub bpm: f32,
    /// `None`: automatic (ZON-10).
    #[serde(default)]
    pub output: Option<MapOutput>,
    #[serde(default = "one")]
    pub top: f32,
    #[serde(default = "one")]
    pub gamma: f32,
    #[serde(default)]
    pub layers: Vec<Layer>,
}

fn is_top(p: &Plane) -> bool {
    *p == Plane::Top
}

fn is_front(s: &Slice) -> bool {
    *s == Slice::Front
}

fn is_unbounded(d: &Depth) -> bool {
    *d == Depth::default()
}

impl Zone {
    pub fn new(id: ZoneId, name: &str, handle: Handle, rect: Rect) -> Zone {
        Zone {
            id,
            name: name.trim().to_string(),
            handle,
            fixture: 0,
            rect,
            plane: Plane::Top,
            depth: Depth::default(),
            volume: None,
            slice: Slice::Front,
            exclude: Vec::new(),
            bpm: default_bpm(),
            output: None,
            top: 1.0,
            gamma: 1.0,
            layers: Vec::new(),
        }
    }

    /// ZON-26: the corners (x, y, z) of a `Tilted` canvas at (u, v) = (0,0), (1,0), (1,1), (0,1).
    pub fn corners(&self) -> Option<[[f32; 3]; 4]> {
        if !matches!(self.plane, Plane::Tilted { .. }) {
            return None;
        }
        let (eu, ev, _) = self.plane.frame();
        let r = self.rect;
        let (s, c) = r.rot.to_radians().sin_cos();
        Some(
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(u, v)| {
                // The inverse of the turn in `Rect::project`.
                let (rx, ry) = (u * r.w, v * r.h);
                let (a, b) = (rx * c + ry * s, ry * c - rx * s);
                [
                    r.x + a * eu[0] + b * ev[0],
                    r.y + a * eu[1] + b * ev[1],
                    r.z + a * eu[2] + b * ev[2],
                ]
            }),
        )
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        check_name(&self.name)?;
        self.rect.validate()?;
        self.plane.validate()?;
        self.depth.validate()?;
        match (self.plane, &self.volume) {
            (Plane::Volume, None) => {
                return Err(CoreError::InvalidOption("plane Volume needs a box".into()))
            }
            (_, Some(b)) => b.validate()?,
            _ => {}
        }
        for set in [
            ZoneSet::Bpm(self.bpm),
            ZoneSet::Top(self.top),
            ZoneSet::Gamma(self.gamma),
        ] {
            set.validate()?;
        }
        if self.layers.len() > MAX_LAYERS {
            return bad("layers", self.layers.len(), "at most 8");
        }
        self.layers.iter().try_for_each(Layer::validate)
    }

    /// Every image the layers use.
    pub fn images(&self) -> impl Iterator<Item = ImageId> + '_ {
        self.layers.iter().flat_map(Layer::images)
    }
}

pub fn check_name(name: &str) -> Result<(), CoreError> {
    if name.trim().is_empty() || name.chars().count() > 64 {
        return bad("zone name", format!("{name:?}"), "1 to 64 characters");
    }
    Ok(())
}

/// One change to a zone's own values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneSet {
    Rect(Rect),
    Plane(Plane),
    Depth(Depth),
    Box(Box3),
    Slice(Slice),
    Bpm(f32),
    Output(Option<MapOutput>),
    Top(f32),
    Gamma(f32),
    Intensity(f32),
}

impl ZoneSet {
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            ZoneSet::Rect(r) => r.validate(),
            ZoneSet::Plane(p) => p.validate(),
            ZoneSet::Depth(d) => d.validate(),
            ZoneSet::Box(b) => b.validate(),
            ZoneSet::Slice(_) => Ok(()),
            ZoneSet::Bpm(v) => in_range("bpm", *v, 1.0, 300.0),
            ZoneSet::Output(_) => Ok(()),
            ZoneSet::Top(v) => in_range("top", *v, 0.0, 1.0),
            ZoneSet::Gamma(v) => in_range("gamma", *v, 0.5, 3.0),
            ZoneSet::Intensity(v) => in_range("intensity", *v, 0.0, 1.0),
        }
    }

    /// The zone's own part; `Intensity` is the fixture's (ZON-08).
    pub fn apply(&self, z: &mut Zone) {
        match *self {
            ZoneSet::Rect(v) => z.rect = v,
            ZoneSet::Plane(v) => z.plane = v,
            ZoneSet::Depth(v) => z.depth = v,
            ZoneSet::Box(v) => z.volume = Some(v),
            ZoneSet::Slice(v) => z.slice = v,
            ZoneSet::Bpm(v) => z.bpm = v,
            ZoneSet::Output(v) => z.output = v,
            ZoneSet::Top(v) => z.top = v,
            ZoneSet::Gamma(v) => z.gamma = v,
            ZoneSet::Intensity(_) => {}
        }
    }
}

/// ZON-02: a member and where it lies on the zone's canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub item: Item,
    pub u: f32,
    pub v: f32,
    /// ZON-23: the height in a volume; `None` on a plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f32>,
}

/// MED-01: what an entry of the media library is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    /// A picture file; the core keeps copies of its pixels (MED-02).
    Still,
    /// A video file (ZNB-04 plays it).
    #[default]
    Video,
    /// An NDI source, kept by its NDI name (MED-03).
    Source,
    /// TML-15: a sound file, the song of a timeline.
    Audio,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

fn is_zero_u64(n: &u64) -> bool {
    *n == 0
}

fn is_zero_f64(n: &f64) -> bool {
    *n == 0.0
}

fn is_zero_f32(n: &f32) -> bool {
    *n == 0.0
}

/// ZON-07, SHW-43, MED-01: an entry of the media library. Only the fields of its kind are set
/// and saved: a still has no duration, a source no file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub id: MediaId,
    #[serde(default)]
    pub kind: MediaKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub width: u32,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub height: u32,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub duration: f64,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub fps: f32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub codec: String,
    /// A source's NDI name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ndi_name: String,
    /// MED-08: a 96 x 96 PNG, base64; empty until the helper made one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thumbnail: String,
}

/// MED-04: what a user of an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum UserKind {
    Layer,
    Mask,
    Effect,
    /// TML-15: the song of a timeline; `playback` is the timeline.
    Timeline,
}

/// MED-04: one place that uses an entry; only what applies to its kind is set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MediaUser {
    pub kind: UserKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<ZoneId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback: Option<crate::playback::PlaybackId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<crate::playback::CueNumber>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<u32>,
    pub label: String,
}

/// ZON-19: what *New zone* in the Composer fills a zone with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Template {
    /// One `Ndi` layer with `Colour` output; `None`: the first source the finder found.
    Ambilight {
        source: Option<String>,
    },
    ColourWave,
    Ripple,
    Text,
    /// `None`: the library's first video.
    Video {
        media: Option<MediaId>,
    },
}

/// ZON-15: one layer's values of the last tick, decoded; `content` is the entry drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerLook {
    pub opacity: f32,
    pub content: usize,
    pub offset: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub tint: TargetColour,
    pub speed: f32,
    pub brightness: f32,
}

/// ZON-15: the zone fixture's values of the last tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneLook {
    pub intensity: f32,
    pub layers: Vec<LayerLook>,
}

/// A placed, unparked item and where it lies on the plan (the engine makes the list).
pub(crate) struct Placed {
    pub item: Item,
    pub xy: (f32, f32),
    pub z: f32,
    pub colour: bool,
}

/// ZON-13: the newest frame of a video layer; `rgba` has room for the largest frame, so a new
/// one is copied in without allocating. No frame while `width` is 0.
#[derive(Debug, Clone, Default)]
pub(crate) struct VideoFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl VideoFrame {
    fn with_room() -> VideoFrame {
        VideoFrame {
            rgba: Vec::with_capacity((FRAME_MAX_SIDE * FRAME_MAX_SIDE * 4) as usize),
            ..VideoFrame::default()
        }
    }

    /// Bilinear between pixel centres, clamped at the edges; `None` outside the picture.
    fn sample(&self, p: (f32, f32)) -> Option<(TargetColour, f32)> {
        if self.width == 0 || !(0.0..=1.0).contains(&p.0) || !(0.0..=1.0).contains(&p.1) {
            return None;
        }
        let (w, h) = (self.width as usize, self.height as usize);
        let x = (p.0 * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = ((1.0 - p.1) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |ix: usize, iy: usize| -> [f32; 4] {
            let at = (iy * w + ix) * 4;
            match self.rgba.get(at..at + 4) {
                Some(&[r, g, b, a]) => [r, g, b, a].map(|c| f32::from(c) / 255.0),
                _ => [0.0; 4],
            }
        };
        let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
        let mix = |k: usize| {
            let at = |q: &[f32; 4]| q.get(k).copied().unwrap_or(0.0);
            let top = at(&a) + (at(&b) - at(&a)) * fx;
            let bot = at(&c) + (at(&d) - at(&c)) * fx;
            top + (bot - top) * fy
        };
        Some((
            TargetColour {
                r: mix(0),
                g: mix(1),
                b: mix(2),
            },
            mix(3),
        ))
    }
}

/// ZON-08: the layer attributes of the zone profile, after `Ln `: group, kind and default level.
const LAYER_ATTRIBUTES: [(&str, AttributeGroup, AttributeKind, f32); 9] = [
    ("Opacity", AttributeGroup::I, AttributeKind::Htp, 1.0),
    ("Content", AttributeGroup::G, AttributeKind::Ltp, 0.0),
    ("Offset U", AttributeGroup::P, AttributeKind::Ltp, 0.5),
    ("Offset V", AttributeGroup::P, AttributeKind::Ltp, 0.5),
    ("Scale", AttributeGroup::P, AttributeKind::Ltp, 0.5),
    ("Rotation", AttributeGroup::P, AttributeKind::Ltp, 0.0),
    ("Tint", AttributeGroup::C, AttributeKind::Ltp, 1.0),
    ("Speed", AttributeGroup::Fx, AttributeKind::Ltp, 0.625),
    ("Brightness", AttributeGroup::B, AttributeKind::Ltp, 0.5),
];

/// ZON-08: the attribute `what` of layer `index` (0-based): `L1 Opacity`.
pub fn layer_attribute(index: usize, what: &str) -> String {
    format!("L{} {what}", index + 1)
}

/// ZON-08: the layer (0-based) and the part of a zone attribute name; `None` for `Intensity`.
pub(crate) fn split_attribute(name: &str) -> Option<(usize, &str)> {
    let rest = name.strip_prefix('L')?;
    let (n, what) = rest.split_once(' ')?;
    Some((n.parse::<usize>().ok()?.checked_sub(1)?, what))
}

/// ZON-08: the mode of a zone with `layers` layers.
pub fn mode_name(layers: usize) -> String {
    layers.to_string()
}

/// ZON-08: the profile the engine gives every zone's fixture: footprint 0, no output, a mode for
/// 0 to 8 layers.
pub fn zone_profile() -> Profile {
    let attribute = |name: String, group, kind, default: f32, colour: bool| AttributeDef {
        default,
        colour,
        ..AttributeDef::new(name, group, kind, 0)
    };
    let modes = (0..=MAX_LAYERS)
        .map(|n| {
            let mut attributes = vec![attribute(
                INTENSITY.into(),
                AttributeGroup::I,
                AttributeKind::Htp,
                0.0,
                false,
            )];
            for i in 0..n {
                for (what, group, kind, default) in LAYER_ATTRIBUTES {
                    attributes.push(attribute(
                        layer_attribute(i, what),
                        group,
                        kind,
                        default,
                        what == "Tint",
                    ));
                }
            }
            Mode {
                name: mode_name(n),
                footprint: 0,
                attributes,
                colour: None,
                virtual_dimmer: false,
                automix: false,
                cells: Vec::new(),
                pan_degrees: None,
                tilt_degrees: None,
                zoom_degrees: None,
            }
        })
        .collect();
    Profile {
        manufacturer: "CMDMX".into(),
        model: "Zone".into(),
        source: "engine".into(),
        gdtf_file: None,
        modes,
    }
}

/// ZON-09: which entries a layer draws: `a` alone, or `a` fading into `b` by `k` (0 < k < 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pick {
    pub a: usize,
    pub b: usize,
    pub k: f32,
}

/// ZON-08: what a layer's attributes say this tick, decoded (offset −1..1, scale 0.1..10,
/// rotation degrees, speed −4..4, brightness −1..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayerVals {
    pub opacity: f32,
    pub pick: Pick,
    pub offset: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub tint: TargetColour,
    pub speed: f32,
    pub brightness: f32,
}

impl Default for LayerVals {
    fn default() -> LayerVals {
        LayerVals {
            opacity: 1.0,
            pick: Pick { a: 0, b: 0, k: 0.0 },
            offset: [0.0, 0.0],
            scale: 1.0,
            rotation: 0.0,
            tint: TargetColour::WHITE,
            speed: 1.0,
            brightness: 0.0,
        }
    }
}

impl LayerVals {
    /// Take the level (or colour) of the attribute `what` of the layer.
    pub(crate) fn set(&mut self, what: &str, v: Value) {
        let l = v.level();
        match what {
            "Opacity" => self.opacity = l,
            "Offset U" => self.offset[0] = 2.0 * l - 1.0,
            "Offset V" => self.offset[1] = 2.0 * l - 1.0,
            "Scale" => self.scale = 0.1 * 100.0_f32.powf(l),
            "Rotation" => self.rotation = 360.0 * l,
            "Tint" => {
                self.tint = match v {
                    Value::Colour(c) => c,
                    Value::Level(_) => TargetColour::WHITE,
                }
            }
            "Speed" => self.speed = 8.0 * l - 4.0,
            "Brightness" => self.brightness = 2.0 * l - 1.0,
            _ => {}
        }
    }
}

/// ZON-08: a zone's values of one tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ZoneVals {
    pub intensity: f32,
    pub layers: [LayerVals; MAX_LAYERS],
}

impl Default for ZoneVals {
    fn default() -> ZoneVals {
        ZoneVals {
            intensity: 0.0,
            layers: [LayerVals::default(); MAX_LAYERS],
        }
    }
}

/// What the layers of a zone need to compose a point: the clocks, this tick's values, the resolved
/// palette colours of the two entries a layer draws, the images and the video frames.
#[derive(Debug)]
pub(crate) struct LayerState {
    clocks: [f64; MAX_LAYERS],
    vals: [LayerVals; MAX_LAYERS],
    /// ZON-07: seconds of video, moved by Δt · speed.
    video_clocks: [f64; MAX_LAYERS],
    /// The video each layer plays now: the medium (not missing) of the entry it draws, or fades
    /// into. ponytail: one stream per layer, so a video-to-video crossfade draws the old one as
    /// nothing; a second frame per layer if that shows.
    video_of: [Option<(MediaId, VideoMode)>; MAX_LAYERS],
    /// ZON-14: the entry of each layer that is an NDI source and drawn (or faded into) now.
    ndi_of: [Option<usize>; MAX_LAYERS],
    frames: [VideoFrame; MAX_LAYERS],
    solid: [[TargetColour; 2]; MAX_LAYERS],
    /// Per layer, per content entry.
    content_image: Vec<Vec<Option<Image>>>,
    /// Per layer, per content entry: the playable video (not missing).
    content_video: Vec<Vec<Option<(MediaId, VideoMode)>>>,
    /// Per layer, per content entry: the NDI source and whether it is silent (ZON-14).
    content_ndi: Vec<Vec<Option<(String, bool)>>>,
    mask_image: [Option<Image>; MAX_LAYERS],
}

impl LayerState {
    fn new(
        zone: &Zone,
        images: &[Image],
        missing: &BTreeSet<MediaId>,
        silent: &BTreeSet<String>,
    ) -> LayerState {
        let find = |id: Option<ImageId>| {
            id.and_then(|id| images.iter().find(|i| i.id == id))
                .cloned()
        };
        let mut s = LayerState {
            clocks: [0.0; MAX_LAYERS],
            vals: [LayerVals::default(); MAX_LAYERS],
            video_clocks: [0.0; MAX_LAYERS],
            video_of: [None; MAX_LAYERS],
            ndi_of: [None; MAX_LAYERS],
            frames: std::array::from_fn(|_| VideoFrame::default()),
            solid: [[TargetColour::WHITE; 2]; MAX_LAYERS],
            content_image: zone
                .layers
                .iter()
                .map(|l| l.contents.iter().map(|c| find(c.image())).collect())
                .collect(),
            content_video: zone
                .layers
                .iter()
                .map(|l| {
                    (l.contents.iter())
                        .map(|c| match c {
                            Content::Video { media, mode } if !missing.contains(media) => {
                                Some((*media, *mode))
                            }
                            _ => None,
                        })
                        .collect()
                })
                .collect(),
            content_ndi: zone
                .layers
                .iter()
                .map(|l| {
                    (l.contents.iter())
                        .map(|c| match c {
                            Content::Ndi { source } => {
                                Some((source.clone(), silent.contains(source)))
                            }
                            _ => None,
                        })
                        .collect()
                })
                .collect(),
            mask_image: std::array::from_fn(|_| None),
        };
        for (i, l) in zone.layers.iter().enumerate() {
            if let Some(slot) = s.mask_image.get_mut(i) {
                *slot = find(l.mask.image());
            }
            let plays = (s.content_video.get(i)).is_some_and(|c| c.iter().any(Option::is_some))
                || (s.content_ndi.get(i)).is_some_and(|c| c.iter().any(Option::is_some));
            if let (true, Some(f)) = (plays, s.frames.get_mut(i)) {
                *f = VideoFrame::with_room();
            }
        }
        s
    }

    fn resolve_solid(&mut self, zone: &Zone, palettes: &BTreeMap<PaletteId, Palette>) {
        resolve_solid(zone, palettes, &self.vals, &mut self.solid);
    }

    /// ZON-13: the video layer `i` plays is the one of the entry it draws (or fades into); a
    /// change starts it from 0 with no frame. Allocation-free.
    fn follow_video(&mut self, i: usize) {
        let Some(lv) = self.vals.get(i) else {
            return;
        };
        let drawn = if lv.pick.k > 0.0 {
            lv.pick.b
        } else {
            lv.pick.a
        };
        let now = (self.content_video.get(i))
            .and_then(|c| c.get(drawn))
            .copied()
            .flatten();
        if let (Some(of), Some(clock), Some(frame)) = (
            self.video_of.get_mut(i),
            self.video_clocks.get_mut(i),
            self.frames.get_mut(i),
        ) {
            if *of != now {
                *of = now;
                *clock = 0.0;
                frame.width = 0;
            }
        }
    }
}

impl LayerState {
    /// ZON-14: the NDI layer `i` follows the entry it draws (or fades into); a change of entry
    /// starts with no frame. Allocation-free.
    fn follow_ndi(&mut self, i: usize) {
        let Some(lv) = self.vals.get(i) else {
            return;
        };
        let drawn = if lv.pick.k > 0.0 {
            lv.pick.b
        } else {
            lv.pick.a
        };
        let now = (self.content_ndi.get(i))
            .and_then(|c| c.get(drawn))
            .and_then(|c| c.as_ref().map(|_| drawn));
        if let (Some(of), Some(frame)) = (self.ndi_of.get_mut(i), self.frames.get_mut(i)) {
            if *of != now {
                *of = now;
                frame.width = 0;
            }
        }
    }
}

/// A `Solid` entry's colour: the palette's global Colour while it resolves, else its own; for the
/// entry each layer draws (and the one it fades into).
fn resolve_solid(
    zone: &Zone,
    palettes: &BTreeMap<PaletteId, Palette>,
    vals: &[LayerVals; MAX_LAYERS],
    solid: &mut [[TargetColour; 2]; MAX_LAYERS],
) {
    for ((l, slots), v) in zone.layers.iter().zip(solid.iter_mut()).zip(vals) {
        for (slot, entry) in slots.iter_mut().zip([v.pick.a, v.pick.b]) {
            if let Some(Content::Solid { colour, palette }) = l.contents.get(entry) {
                let global = palette
                    .and_then(|id| palettes.get(&id))
                    .and_then(|p| p.global.get(COLOUR));
                *slot = match global {
                    Some(GlobalValue::Value(Value::Colour(c))) => *c,
                    _ => *colour,
                };
            }
        }
    }
}

/// ZON-05, 06, 09: the composite (colour, alpha) of a zone at canvas point (u, v). Allocation-free.
pub(crate) fn compose(
    zone: &Zone,
    st: &LayerState,
    solid: &[[TargetColour; 2]; MAX_LAYERS],
    uv: (f32, f32, f32),
) -> (TargetColour, f32) {
    compose_only(zone, st, solid, uv, None)
}

/// [`compose`], or with `only` one layer alone (ZON-15): at full opacity, over nothing, a `Below`
/// mask as if under white.
pub(crate) fn compose_only(
    zone: &Zone,
    st: &LayerState,
    solid: &[[TargetColour; 2]; MAX_LAYERS],
    (u, v, third): (f32, f32, f32),
    only: Option<usize>,
) -> (TargetColour, f32) {
    let mut acc = (
        TargetColour {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        0.0_f32,
    );
    for (i, l) in zone.layers.iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        let lv = st.vals.get(i).copied().unwrap_or_default();
        let [ox, oy] = lv.offset;
        let (s, c) = lv.rotation.to_radians().sin_cos();
        let (x, y) = (u - 0.5 - ox, v - 0.5 - oy);
        let p = (
            (x * c - y * s) / lv.scale + 0.5,
            (x * s + y * c) / lv.scale + 0.5,
        );
        let clock = st.clocks.get(i).copied().unwrap_or(0.0);
        // The colour and alpha entry `entry` draws at this point, `slot` its palette colour;
        // `None` draws nothing.
        let picked = |entry: usize, slot: usize| match l.contents.get(entry)? {
            Content::Solid { .. } => solid.get(i)?.get(slot).map(|c| (*c, 1.0)),
            Content::Generator {
                source,
                map,
                colours,
                crossfade,
            } => {
                let seed = u64::from(zone.id) << 8 | i as u64;
                let image = (st.content_image.get(i))
                    .and_then(|c| c.get(entry))
                    .and_then(Option::as_ref);
                sample_map(*source, map, (colours, *crossfade, seed), image, p, clock)
                    .map(|c| (c, 1.0))
            }
            Content::Generator3 {
                source,
                map,
                colours,
                crossfade,
            } => {
                let seed = u64::from(zone.id) << 8 | i as u64;
                let at = zone.slice.unslice(p, third);
                sample_volume(*source, map, (colours, *crossfade, seed), at, clock)
                    .map(|c| (c, 1.0))
            }
            Content::Video { .. } => st.frames.get(i).and_then(|f| f.sample(p)),
            Content::Ndi { .. } => {
                let silent = (st.content_ndi.get(i))
                    .and_then(|c| c.get(entry))
                    .is_some_and(|c| c.as_ref().is_some_and(|(_, s)| *s));
                if silent {
                    None
                } else {
                    st.frames.get(i).and_then(|f| f.sample(p))
                }
            }
        };
        let Pick { a, b, k } = lv.pick;
        let first = picked(a, 0);
        // ZON-09: a fade between two entries draws both; one that draws nothing has alpha 0 and
        // takes the other's colour.
        let lerp = |x: f32, y: f32| x + (y - x) * k;
        let picked = if k > 0.0 && a != b {
            match (first, picked(b, 1)) {
                (Some((x, ax)), Some((y, ay))) => Some((
                    TargetColour {
                        r: lerp(x.r, y.r),
                        g: lerp(x.g, y.g),
                        b: lerp(x.b, y.b),
                    },
                    lerp(ax, ay),
                )),
                (Some((x, ax)), None) => Some((x, ax * (1.0 - k))),
                (None, Some((y, ay))) => Some((y, ay * k)),
                (None, None) => None,
            }
        } else {
            first
        };
        let Some((col, content_alpha)) = picked else {
            continue;
        };
        let shaped =
            |x: f32, t: f32| ((x * t - 0.5) * l.contrast + 0.5 + lv.brightness).clamp(0.0, 1.0);
        let col = TargetColour {
            r: shaped(col.r, lv.tint.r),
            g: shaped(col.g, lv.tint.g),
            b: shaped(col.b, lv.tint.b),
        };
        let keep = |m: f32, invert: bool| if invert { 1.0 - m } else { m };
        let m = match &l.mask {
            Mask::None => 1.0,
            Mask::Below { invert } => {
                let below = if only.is_some() {
                    1.0
                } else {
                    acc.0.r.max(acc.0.g).max(acc.0.b)
                };
                keep(below, *invert)
            }
            Mask::Shape {
                shape,
                softness,
                invert,
            } => {
                let (du, dv) = ((p.0 - 0.5).abs(), (p.1 - 0.5).abs());
                let d = match shape {
                    MaskShape::Rect => 2.0 * du.max(dv),
                    MaskShape::Ellipse => 2.0 * du.hypot(dv),
                };
                let m = if d <= 1.0 - softness {
                    1.0
                } else if d >= 1.0 {
                    0.0
                } else {
                    (1.0 - d) / softness
                };
                keep(m, *invert)
            }
            Mask::Image { invert, .. } => {
                let m = st
                    .mask_image
                    .get(i)
                    .and_then(Option::as_ref)
                    .and_then(|img| {
                        let col = (p.0 * f32::from(img.width)).floor();
                        let row = ((1.0 - p.1) * f32::from(img.height)).floor();
                        if col < 0.0 || row < 0.0 {
                            return None;
                        }
                        img.at(col as usize, row as usize)
                    })
                    .map_or(0.0, |[r, g, b]| f32::from(r.max(g).max(b)) / 255.0);
                keep(m, *invert)
            }
        };
        let opacity = if only.is_some() { 1.0 } else { lv.opacity };
        let alpha = content_alpha * opacity * m;
        if alpha > 0.0 {
            acc = blend(
                acc,
                col,
                alpha,
                if only.is_some() { Blend::Over } else { l.blend },
            );
        }
    }
    acc
}

/// The live side of one zone: not saved, not undone (ZON-02, 11).
#[derive(Debug)]
pub(crate) struct Run {
    id: ZoneId,
    members: Vec<Member>,
    /// Per member: its canvas point (a, b) and the third axis c, worked out in `build`.
    points: Vec<(f32, f32, f32)>,
    has_colour: Vec<bool>,
    composite: Vec<(TargetColour, f32)>,
    layers: LayerState,
    intensity: f32,
    top: f32,
    gamma: f32,
    /// What the zone drives, the automatic output worked out (ZON-10).
    output: MapOutput,
}

/// The live state of all zones, in zone order, and the item → (zone, member) lookup the pass
/// reads. Rebuilt when a zone command runs or a fingerprint of the places changes, never per tick.
#[derive(Debug, Default)]
pub(crate) struct Live {
    /// The engine's fingerprint of what this was built from; 0 is stale.
    pub(crate) fingerprint: u64,
    prev: Option<Timestamp>,
    runs: Vec<Run>,
    lookup: BTreeMap<Item, (usize, usize)>,
}

impl Live {
    /// ZON-02, 03: the members of each zone, in zone order: an item belongs to the first zone
    /// whose rectangle holds it. The clocks of zones that were there before carry over.
    pub(crate) fn build(
        zones: &[Zone],
        placed: &[Placed],
        images: &[Image],
        missing: &BTreeSet<MediaId>,
        silent: &BTreeSet<String>,
        old: &Live,
    ) -> Live {
        let mut claimed: BTreeSet<Item> = BTreeSet::new();
        let mut live = Live {
            fingerprint: 0,
            prev: old.prev,
            runs: Vec::with_capacity(zones.len()),
            lookup: BTreeMap::new(),
        };
        for (zi, zone) in zones.iter().enumerate() {
            let mut members = Vec::new();
            let mut points = Vec::new();
            let mut has_colour = Vec::new();
            for p in placed {
                let out = zone.exclude.contains(&p.item)
                    || (p.item.cell.is_some()
                        && zone.exclude.contains(&Item::fixture(p.item.fixture)));
                if out || claimed.contains(&p.item) {
                    continue;
                }
                let at = (p.xy.0, p.xy.1, p.z);
                let unit = |x: f32| (0.0..=1.0).contains(&x);
                let (m, point) = match (zone.plane, zone.volume) {
                    // ZON-23: the depth range plays no part in a volume.
                    (Plane::Volume, Some(b)) => {
                        let (u, v, w) = b.point(at);
                        if !(unit(u) && unit(v) && unit(w)) {
                            continue;
                        }
                        (
                            Member {
                                item: p.item,
                                u,
                                v,
                                w: Some(w),
                            },
                            zone.slice.to_slice((u, v, w)),
                        )
                    }
                    (Plane::Volume, None) => continue,
                    (plane, _) => {
                        let (u, v, d) = zone.rect.project(plane, at);
                        if !(unit(u) && unit(v) && zone.depth.holds(d)) {
                            continue;
                        }
                        (
                            Member {
                                item: p.item,
                                u,
                                v,
                                w: None,
                            },
                            (u, v, 0.5),
                        )
                    }
                };
                claimed.insert(p.item);
                live.lookup.insert(p.item, (zi, members.len()));
                members.push(m);
                points.push(point);
                has_colour.push(p.colour);
            }
            let mut layers = LayerState::new(zone, images, missing, silent);
            let mut intensity = 0.0;
            if let Some(o) = old.runs.iter().find(|r| r.id == zone.id) {
                layers.clocks = o.layers.clocks;
                layers.vals = o.layers.vals;
                intensity = o.intensity;
            }
            for i in 0..MAX_LAYERS {
                layers.follow_video(i);
                layers.follow_ndi(i);
            }
            if let Some(o) = old.runs.iter().find(|r| r.id == zone.id) {
                // A layer that keeps its video keeps its clock and its frame.
                for i in 0..MAX_LAYERS {
                    let ndi = |l: &LayerState| {
                        let e = l.ndi_of.get(i).copied().flatten()?;
                        l.content_ndi.get(i)?.get(e)?.as_ref().map(|c| c.0.clone())
                    };
                    let same = (layers.video_of.get(i).copied().flatten().is_some()
                        && layers.video_of.get(i) == o.layers.video_of.get(i))
                        || (ndi(&layers).is_some() && ndi(&layers) == ndi(&o.layers));
                    if let (true, Some(c), Some(f), Some(oc), Some(of)) = (
                        same,
                        layers.video_clocks.get_mut(i),
                        layers.frames.get_mut(i),
                        o.layers.video_clocks.get(i),
                        o.layers.frames.get(i),
                    ) {
                        *c = *oc;
                        f.width = of.width;
                        f.height = of.height;
                        f.rgba.extend_from_slice(&of.rgba);
                    }
                }
            }
            let n = members.len();
            live.runs.push(Run {
                id: zone.id,
                composite: vec![
                    (
                        TargetColour {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0
                        },
                        0.0
                    );
                    n
                ],
                members,
                points,
                has_colour,
                layers,
                intensity,
                top: zone.top,
                gamma: zone.gamma,
                output: MapOutput::Colour,
            });
        }
        live
    }

    /// ZON-07, 08, 10: one tick: the zones take their values of this tick, the clocks move by
    /// Δt · bpm / 60 · speed (the first tick by 0), the palette colours are looked up again, and
    /// every member's composite is refilled. Allocation-free.
    pub(crate) fn advance(
        &mut self,
        zones: &[Zone],
        palettes: &BTreeMap<PaletteId, Palette>,
        now: Timestamp,
        vals: &[(ZoneId, ZoneVals)],
    ) {
        let dt = self.prev.map_or(0.0, |p| (now - p).max(0.0));
        self.prev = Some(now);
        for (run, zone) in self.runs.iter_mut().zip(zones) {
            if let Some((_, v)) = vals.iter().find(|(id, _)| *id == run.id) {
                run.intensity = v.intensity;
                run.layers.vals = v.layers;
            }
            let beat = dt * f64::from(zone.bpm) / 60.0;
            let moving = run.layers.vals.iter().zip(run.layers.clocks.iter_mut());
            for (_, (lv, clock)) in zone.layers.iter().zip(moving) {
                *clock += beat * f64::from(lv.speed);
            }
            for i in 0..zone.layers.len() {
                run.layers.follow_video(i);
                run.layers.follow_ndi(i);
            }
            let videos = run
                .layers
                .vals
                .iter()
                .zip(run.layers.video_clocks.iter_mut());
            for (_, (lv, clock)) in zone.layers.iter().zip(videos) {
                *clock += dt * f64::from(lv.speed);
            }
        }
        self.refill(zones, palettes);
    }

    /// ZON-05, 10: the palette colours looked up again and every member's composite refilled,
    /// with the clocks as they are. Allocation-free.
    pub(crate) fn refill(&mut self, zones: &[Zone], palettes: &BTreeMap<PaletteId, Palette>) {
        for (run, zone) in self.runs.iter_mut().zip(zones) {
            run.top = zone.top;
            run.gamma = zone.gamma;
            run.output = zone.output.unwrap_or(if run.has_colour.iter().all(|&c| c) {
                MapOutput::Colour
            } else {
                MapOutput::Both
            });
            run.layers.resolve_solid(zone, palettes);
            let Run {
                points,
                composite,
                layers,
                ..
            } = run;
            for (p, slot) in points.iter().zip(composite.iter_mut()) {
                *slot = compose(zone, layers, &layers.solid, *p);
            }
        }
    }

    /// ZON-13: the newest frame of a layer; false when the zone has no such playable video layer
    /// or the frame does not fit. Allocation-free.
    pub(crate) fn set_frame(&mut self, id: ZoneId, layer: usize, f: Frame) -> bool {
        let Some(slot) = (self.runs.iter_mut().find(|r| r.id == id))
            .and_then(|r| r.layers.frames.get_mut(layer))
        else {
            return false;
        };
        if slot.rgba.capacity() == 0 {
            return false;
        }
        slot.width = f.width;
        slot.height = f.height;
        slot.rgba.clear();
        slot.rgba.extend_from_slice(f.rgba);
        true
    }

    /// ZON-13: every playable `Video` layer, in zone order, bottom first, at the video clocks of
    /// the last tick. Allocation-free.
    pub(crate) fn videos<'a>(
        &'a self,
        zones: &'a [Zone],
        media: &'a [Media],
    ) -> impl Iterator<Item = VideoWant> + 'a {
        (self.runs.iter().zip(zones)).flat_map(move |(run, zone)| {
            (0..zone.layers.len()).filter_map(move |i| {
                let (id, mode) = run.layers.video_of.get(i).copied().flatten()?;
                let m = media.iter().find(|m| m.id == id)?;
                let t = run.layers.video_clocks.get(i).copied().unwrap_or(0.0);
                Some(VideoWant {
                    zone: zone.id,
                    layer: i,
                    media: id,
                    position: video_position(mode, t, m.duration, m.fps),
                    max_side: FRAME_MAX_SIDE,
                })
            })
        })
    }

    /// ZON-14: the NDI layers and their sources, in zone order, bottom first. Allocation-free.
    pub(crate) fn ndi<'a>(&'a self, zones: &'a [Zone]) -> impl Iterator<Item = NdiWant<'a>> + 'a {
        (self.runs.iter().zip(zones)).flat_map(move |(run, zone)| {
            (0..zone.layers.len()).filter_map(move |i| {
                let e = run.layers.ndi_of.get(i).copied().flatten()?;
                let (source, _) = run.layers.content_ndi.get(i)?.get(e)?.as_ref()?;
                Some(NdiWant {
                    zone: zone.id,
                    layer: i,
                    source,
                    max_side: FRAME_MAX_SIDE,
                })
            })
        })
    }

    /// ZON-14: a source went silent or sends again; its layers draw nothing while it is silent.
    pub(crate) fn set_silent(&mut self, name: &str, silent: bool) {
        for c in (self.runs.iter_mut())
            .flat_map(|r| r.layers.content_ndi.iter_mut())
            .flatten()
            .flatten()
        {
            if c.0 == name {
                c.1 = silent;
            }
        }
    }

    pub(crate) fn members(&self, id: ZoneId) -> Option<&[Member]> {
        let run = self.runs.iter().find(|r| r.id == id)?;
        Some(&run.members)
    }

    /// ZON-05: the composite of zone `id` at (u, v) with the clocks of the last tick.
    pub(crate) fn composite(
        &self,
        zones: &[Zone],
        palettes: &BTreeMap<PaletteId, Palette>,
        id: ZoneId,
        uv: (f32, f32),
    ) -> Option<(TargetColour, f32)> {
        let zone = zones.iter().find(|z| z.id == id)?;
        let run = self.runs.iter().find(|r| r.id == id)?;
        // The palette is looked up again, so a command shows before the next tick.
        let mut solid = run.layers.solid;
        resolve_solid(zone, palettes, &run.layers.vals, &mut solid);
        Some(compose(zone, &run.layers, &solid, (uv.0, uv.1, 0.5)))
    }

    /// ZON-15: [`Live::composite`], or with `layer` that layer alone. `None` for an unknown zone
    /// or layer.
    pub(crate) fn preview_point(
        &self,
        zones: &[Zone],
        palettes: &BTreeMap<PaletteId, Palette>,
        id: ZoneId,
        layer: Option<usize>,
        uv: (f32, f32),
    ) -> Option<(TargetColour, f32)> {
        let zone = zones.iter().find(|z| z.id == id)?;
        let run = self.runs.iter().find(|r| r.id == id)?;
        if layer.is_some_and(|l| l >= zone.layers.len()) {
            return None;
        }
        let mut solid = run.layers.solid;
        resolve_solid(zone, palettes, &run.layers.vals, &mut solid);
        Some(compose_only(
            zone,
            &run.layers,
            &solid,
            (uv.0, uv.1, 0.5),
            layer,
        ))
    }

    /// ZON-15: the zone fixture's values of the last tick.
    pub(crate) fn look(&self, zones: &[Zone], id: ZoneId) -> Option<ZoneLook> {
        let zone = zones.iter().find(|z| z.id == id)?;
        let run = self.runs.iter().find(|r| r.id == id)?;
        let layers = (run.layers.vals.iter().take(zone.layers.len()))
            .map(|v| LayerLook {
                opacity: v.opacity,
                content: if v.pick.k > 0.5 { v.pick.b } else { v.pick.a },
                offset: v.offset,
                scale: v.scale,
                rotation: v.rotation,
                tint: v.tint,
                speed: v.speed,
                brightness: v.brightness,
            })
            .collect();
        Some(ZoneLook {
            intensity: run.intensity,
            layers,
        })
    }

    /// The cell items the zones that are up speak for (they merge on their own, PRG-51).
    pub(crate) fn cells(&self) -> impl Iterator<Item = Item> + '_ {
        (self.runs.iter())
            .filter(|r| r.intensity > 0.0)
            .flat_map(|r| r.members.iter().map(|m| m.item))
            .filter(|i| i.cell.is_some())
    }

    /// ZON-10: the fixture's own Dimmer, which gates its member cells, opens by the strongest cell.
    fn fixture_dimmer(
        &self,
        item: Item,
        name: &str,
        base: Value,
        programmer: &Programmer,
    ) -> Value {
        let Value::Level(below) = base else {
            return base;
        };
        if item.cell.is_some() || name != DIMMER {
            return base;
        }
        let cells = self
            .lookup
            .range(Item::cell(item.fixture, 0)..=Item::cell(item.fixture, u16::MAX));
        let w = cells
            .filter_map(|(_, &(zi, mi))| {
                let run = self.runs.get(zi)?;
                let (_, a) = *run.composite.get(mi)?;
                let has_colour = run.has_colour.get(mi).copied().unwrap_or(false);
                let counts =
                    matches!(run.output, MapOutput::Dimmer | MapOutput::Both) || !has_colour;
                counts.then_some(run.intensity * a)
            })
            .fold(0.0_f32, f32::max);
        if w <= 0.0 || programmer.stored_item(item, name).is_some() {
            return base;
        }
        Value::Level((below + w * (1.0 - below)).clamp(0.0, 1.0))
    }

    /// ZON-10: `base`, the value of `name` for `item` after the effects, as its zone has it: the
    /// colour moves towards the composite by intensity × alpha, the dimmer towards its brightness ×
    /// top. A value the programmer holds is left alone. A fixture whose cells are members but not
    /// the fixture itself has its own Dimmer opened fully by the strongest cell (ZON-10).
    /// Allocation-free.
    pub(crate) fn apply(
        &self,
        item: Item,
        name: &str,
        base: Value,
        programmer: &Programmer,
    ) -> Value {
        let Some(&(zi, mi)) = self.lookup.get(&item) else {
            return self.fixture_dimmer(item, name, base, programmer);
        };
        let Some(run) = self.runs.get(zi) else {
            return base;
        };
        let Some(&(e, a)) = run.composite.get(mi) else {
            return base;
        };
        let w = run.intensity * a;
        if w <= 0.0 || (name != COLOUR && name != DIMMER) {
            return base;
        }
        let has_colour = run.has_colour.get(mi).copied().unwrap_or(false);
        let includes = |o: MapOutput| run.output == o || run.output == MapOutput::Both;
        let held = programmer.stored_item(item, name).is_some()
            || (item.cell.is_some()
                && programmer
                    .stored_item(Item::fixture(item.fixture), name)
                    .is_some());
        if held {
            return base;
        }
        let g = |x: f32| {
            if run.gamma == 1.0 {
                x
            } else {
                x.powf(run.gamma)
            }
        };
        let (r, gr, b) = (g(e.r), g(e.g), g(e.b));
        match base {
            Value::Colour(below) if name == COLOUR && has_colour && includes(MapOutput::Colour) => {
                let lerp = |x: f32, y: f32| (x + (y - x) * w).clamp(0.0, 1.0);
                Value::Colour(TargetColour {
                    r: lerp(below.r, r),
                    g: lerp(below.g, gr),
                    b: lerp(below.b, b),
                })
            }
            Value::Level(below)
                if name == DIMMER && (includes(MapOutput::Dimmer) || !has_colour) =>
            {
                let l = r.max(gr).max(b);
                Value::Level((below + w * (l * run.top - below)).clamp(0.0, 1.0))
            }
            _ => base,
        }
    }
}
