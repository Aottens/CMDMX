//! Zones (P2-14, IDEA-63, ADR-015; `specs/modules/zones.md` ZON-01..07, 10, 11, 16): a rectangle
//! on the plan with a stack of layers, composed into one picture that the members inside the
//! rectangle show. Pure data and maths; the engine owns the state and calls in here
//! (`engine/zones.rs`). The zone as a fixture (ZON-08, 09) is ZNB-02's.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::colour::TargetColour;
use crate::effect::{check_text, sample_map, Map, MapOutput, MapSource};
use crate::image::{Image, ImageId};
use crate::palette::{GlobalValue, Palette, PaletteId};
use crate::patch::Handle;
use crate::profile::{COLOUR, DIMMER};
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

fn one() -> f32 {
    1.0
}

fn default_bpm() -> f32 {
    30.0
}

fn white() -> TargetColour {
    TargetColour::WHITE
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
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rot: f32,
}

impl Rect {
    pub fn validate(&self) -> Result<(), CoreError> {
        if ![self.x, self.y, self.w, self.h, self.rot]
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
    fn image(&self) -> Option<ImageId> {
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

    fn image(&self) -> Option<ImageId> {
        match self {
            Mask::Image { image, .. } => Some(*image),
            _ => None,
        }
    }
}

/// ZON-04.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub content: Content,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub offset: [f32; 2],
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "white")]
    pub tint: TargetColour,
    #[serde(default)]
    pub brightness: f32,
    #[serde(default = "one")]
    pub contrast: f32,
    #[serde(default = "one")]
    pub speed: f32,
    #[serde(default)]
    pub mask: Mask,
}

impl Layer {
    pub fn new(content: Content) -> Layer {
        Layer {
            content,
            opacity: 1.0,
            blend: Blend::Over,
            offset: [0.0, 0.0],
            scale: 1.0,
            rotation: 0.0,
            tint: TargetColour::WHITE,
            brightness: 0.0,
            contrast: 1.0,
            speed: 1.0,
            mask: Mask::None,
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        self.content.validate()?;
        self.mask.validate()?;
        in_range("opacity", self.opacity, 0.0, 1.0)?;
        for v in self.offset {
            in_range("offset", v, -1.0, 1.0)?;
        }
        in_range("scale", self.scale, 0.1, 10.0)?;
        in_range("rotation", self.rotation, 0.0, 360.0)?;
        check_colour("tint", self.tint)?;
        in_range("brightness", self.brightness, -1.0, 1.0)?;
        in_range("contrast", self.contrast, 0.0, 2.0)?;
        in_range("speed", self.speed, -4.0, 4.0)
    }

    /// The images this layer needs: its content's and its mask's.
    pub fn images(&self) -> impl Iterator<Item = ImageId> {
        self.content.image().into_iter().chain(self.mask.image())
    }
}

/// One change to a layer (`zone.layer_set`: `{"opacity": 0.5}`).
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
    /// The layer as it is with this change, validated; the layer itself is left alone.
    pub fn applied(&self, layer: &Layer) -> Result<Layer, CoreError> {
        let mut l = layer.clone();
        match self.clone() {
            LayerSet::Content(v) => l.content = v,
            LayerSet::Opacity(v) => l.opacity = v,
            LayerSet::Blend(v) => l.blend = v,
            LayerSet::Offset(v) => l.offset = v,
            LayerSet::Scale(v) => l.scale = v,
            LayerSet::Rotation(v) => l.rotation = v,
            LayerSet::Tint(v) => l.tint = v,
            LayerSet::Brightness(v) => l.brightness = v,
            LayerSet::Contrast(v) => l.contrast = v,
            LayerSet::Speed(v) => l.speed = v,
            LayerSet::Mask(v) => l.mask = v,
        }
        l.validate()?;
        Ok(l)
    }
}

/// ZON-01: a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: ZoneId,
    pub name: String,
    pub handle: Handle,
    pub rect: Rect,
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
    /// Kelvin; stored, no effect yet.
    #[serde(default)]
    pub white: Option<f32>,
    #[serde(default)]
    pub intensity: f32,
    #[serde(default)]
    pub layers: Vec<Layer>,
}

impl Zone {
    pub fn new(id: ZoneId, name: &str, handle: Handle, rect: Rect) -> Zone {
        Zone {
            id,
            name: name.trim().to_string(),
            handle,
            rect,
            exclude: Vec::new(),
            bpm: default_bpm(),
            output: None,
            top: 1.0,
            gamma: 1.0,
            white: None,
            intensity: 0.0,
            layers: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        check_name(&self.name)?;
        self.rect.validate()?;
        for set in [
            ZoneSet::Bpm(self.bpm),
            ZoneSet::Top(self.top),
            ZoneSet::Gamma(self.gamma),
            ZoneSet::White(self.white),
            ZoneSet::Intensity(self.intensity),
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
    Bpm(f32),
    Output(Option<MapOutput>),
    Top(f32),
    Gamma(f32),
    White(Option<f32>),
    Intensity(f32),
}

impl ZoneSet {
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            ZoneSet::Rect(r) => r.validate(),
            ZoneSet::Bpm(v) => in_range("bpm", *v, 1.0, 300.0),
            ZoneSet::Output(_) => Ok(()),
            ZoneSet::Top(v) => in_range("top", *v, 0.0, 1.0),
            ZoneSet::Gamma(v) => in_range("gamma", *v, 0.5, 3.0),
            ZoneSet::White(Some(k)) => in_range("white", *k, 1000.0, 20000.0),
            ZoneSet::White(None) => Ok(()),
            ZoneSet::Intensity(v) => in_range("intensity", *v, 0.0, 1.0),
        }
    }

    pub fn apply(&self, z: &mut Zone) {
        match *self {
            ZoneSet::Rect(v) => z.rect = v,
            ZoneSet::Bpm(v) => z.bpm = v,
            ZoneSet::Output(v) => z.output = v,
            ZoneSet::Top(v) => z.top = v,
            ZoneSet::Gamma(v) => z.gamma = v,
            ZoneSet::White(v) => z.white = v,
            ZoneSet::Intensity(v) => z.intensity = v,
        }
    }
}

/// ZON-02: a member and where it lies on the zone's canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub item: Item,
    pub u: f32,
    pub v: f32,
}

/// ZON-07, SHW-43: a video file of the show (ZNB-04 plays it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub id: MediaId,
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    pub fps: f32,
}

/// A placed, unparked item and where it lies on the plan (the engine makes the list).
pub(crate) struct Placed {
    pub item: Item,
    pub xy: (f32, f32),
    pub colour: bool,
}

/// What the layers of a zone need to compose a point: the clocks, the resolved palette colours
/// and the images.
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

#[derive(Debug, Clone)]
pub(crate) struct LayerState {
    clocks: [f64; MAX_LAYERS],
    /// ZON-07: seconds of video, moved by Δt · speed.
    video_clocks: [f64; MAX_LAYERS],
    /// The medium of each `Video` layer that can play (not missing).
    video_of: [Option<MediaId>; MAX_LAYERS],
    frames: [VideoFrame; MAX_LAYERS],
    solid: [TargetColour; MAX_LAYERS],
    content_image: [Option<Image>; MAX_LAYERS],
    mask_image: [Option<Image>; MAX_LAYERS],
}

impl LayerState {
    fn new(zone: &Zone, images: &[Image], missing: &BTreeSet<MediaId>) -> LayerState {
        let find = |id: Option<ImageId>| {
            id.and_then(|id| images.iter().find(|i| i.id == id))
                .cloned()
        };
        let mut s = LayerState {
            clocks: [0.0; MAX_LAYERS],
            video_clocks: [0.0; MAX_LAYERS],
            video_of: [None; MAX_LAYERS],
            frames: std::array::from_fn(|_| VideoFrame::default()),
            solid: [TargetColour::WHITE; MAX_LAYERS],
            content_image: std::array::from_fn(|_| None),
            mask_image: std::array::from_fn(|_| None),
        };
        for (i, l) in zone.layers.iter().enumerate() {
            if let Some(slot) = s.content_image.get_mut(i) {
                *slot = find(l.content.image());
            }
            if let Some(slot) = s.mask_image.get_mut(i) {
                *slot = find(l.mask.image());
            }
            if let Content::Video { media, .. } = &l.content {
                if let (false, Some(of), Some(f)) = (
                    missing.contains(media),
                    s.video_of.get_mut(i),
                    s.frames.get_mut(i),
                ) {
                    *of = Some(*media);
                    *f = VideoFrame::with_room();
                }
            }
        }
        s
    }

    fn resolve_solid(&mut self, zone: &Zone, palettes: &BTreeMap<PaletteId, Palette>) {
        resolve_solid(zone, palettes, &mut self.solid);
    }
}

/// A `Solid` layer's colour: the palette's global Colour while it resolves, else its own.
fn resolve_solid(
    zone: &Zone,
    palettes: &BTreeMap<PaletteId, Palette>,
    solid: &mut [TargetColour; MAX_LAYERS],
) {
    for (l, slot) in zone.layers.iter().zip(solid.iter_mut()) {
        if let Content::Solid { colour, palette } = &l.content {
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

/// ZON-05, 06: the composite (colour, alpha) of a zone at canvas point (u, v). Allocation-free.
pub(crate) fn compose(
    zone: &Zone,
    st: &LayerState,
    solid: &[TargetColour; MAX_LAYERS],
    (u, v): (f32, f32),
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
        let [ox, oy] = l.offset;
        let (s, c) = l.rotation.to_radians().sin_cos();
        let (x, y) = (u - 0.5 - ox, v - 0.5 - oy);
        let p = (
            (x * c - y * s) / l.scale + 0.5,
            (x * s + y * c) / l.scale + 0.5,
        );
        let clock = st.clocks.get(i).copied().unwrap_or(0.0);
        let picked = match &l.content {
            Content::Solid { .. } => solid.get(i).map(|c| (*c, 1.0)),
            Content::Generator {
                source,
                map,
                colours,
                crossfade,
            } => {
                let seed = u64::from(zone.id) << 8 | i as u64;
                let image = st.content_image.get(i).and_then(Option::as_ref);
                sample_map(*source, map, (colours, *crossfade, seed), image, p, clock)
                    .map(|c| (c, 1.0))
            }
            Content::Video { .. } => st.frames.get(i).and_then(|f| f.sample(p)),
            Content::Ndi { .. } => None,
        };
        let Some((col, content_alpha)) = picked else {
            continue;
        };
        let shaped =
            |x: f32, t: f32| ((x * t - 0.5) * l.contrast + 0.5 + l.brightness).clamp(0.0, 1.0);
        let col = TargetColour {
            r: shaped(col.r, l.tint.r),
            g: shaped(col.g, l.tint.g),
            b: shaped(col.b, l.tint.b),
        };
        let keep = |m: f32, invert: bool| if invert { 1.0 - m } else { m };
        let m = match &l.mask {
            Mask::None => 1.0,
            Mask::Below { invert } => keep(acc.0.r.max(acc.0.g).max(acc.0.b), *invert),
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
        let alpha = content_alpha * l.opacity * m;
        if alpha > 0.0 {
            acc = blend(acc, col, alpha, l.blend);
        }
    }
    acc
}

/// The live side of one zone: not saved, not undone (ZON-02, 11).
#[derive(Debug)]
pub(crate) struct Run {
    id: ZoneId,
    members: Vec<Member>,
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
            let mut has_colour = Vec::new();
            for p in placed {
                let out = zone.exclude.contains(&p.item)
                    || (p.item.cell.is_some()
                        && zone.exclude.contains(&Item::fixture(p.item.fixture)));
                if out || claimed.contains(&p.item) {
                    continue;
                }
                let (u, v) = zone.rect.canvas_point(p.xy);
                if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                    claimed.insert(p.item);
                    live.lookup.insert(p.item, (zi, members.len()));
                    members.push(Member { item: p.item, u, v });
                    has_colour.push(p.colour);
                }
            }
            let mut layers = LayerState::new(zone, images, missing);
            if let Some(o) = old.runs.iter().find(|r| r.id == zone.id) {
                layers.clocks = o.layers.clocks;
                // A layer that keeps its video keeps its clock and its frame.
                for i in 0..MAX_LAYERS {
                    let same = layers.video_of.get(i).copied().flatten().is_some()
                        && layers.video_of.get(i) == o.layers.video_of.get(i);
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
                has_colour,
                layers,
                intensity: zone.intensity,
                top: zone.top,
                gamma: zone.gamma,
                output: MapOutput::Colour,
            });
        }
        live
    }

    /// ZON-07, 10: one tick: the clocks move by Δt · bpm / 60 · speed (the first tick by 0), the
    /// palette colours are looked up again, and every member's composite is refilled.
    /// Allocation-free.
    pub(crate) fn advance(
        &mut self,
        zones: &[Zone],
        palettes: &BTreeMap<PaletteId, Palette>,
        now: Timestamp,
    ) {
        let dt = self.prev.map_or(0.0, |p| (now - p).max(0.0));
        self.prev = Some(now);
        for (run, zone) in self.runs.iter_mut().zip(zones) {
            let beat = dt * f64::from(zone.bpm) / 60.0;
            for (l, clock) in zone.layers.iter().zip(run.layers.clocks.iter_mut()) {
                *clock += beat * f64::from(l.speed);
            }
            for (l, clock) in zone.layers.iter().zip(run.layers.video_clocks.iter_mut()) {
                *clock += dt * f64::from(l.speed);
            }
        }
        self.refill(zones, palettes);
    }

    /// ZON-05, 10: the palette colours looked up again and every member's composite refilled,
    /// with the clocks as they are. Allocation-free.
    pub(crate) fn refill(&mut self, zones: &[Zone], palettes: &BTreeMap<PaletteId, Palette>) {
        for (run, zone) in self.runs.iter_mut().zip(zones) {
            run.intensity = zone.intensity;
            run.top = zone.top;
            run.gamma = zone.gamma;
            run.output = zone.output.unwrap_or(if run.has_colour.iter().all(|&c| c) {
                MapOutput::Colour
            } else {
                MapOutput::Both
            });
            run.layers.resolve_solid(zone, palettes);
            let Run {
                members,
                composite,
                layers,
                ..
            } = run;
            for (m, slot) in members.iter().zip(composite.iter_mut()) {
                *slot = compose(zone, layers, &layers.solid, (m.u, m.v));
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
            zone.layers.iter().enumerate().filter_map(move |(i, l)| {
                let Content::Video { media: id, mode } = &l.content else {
                    return None;
                };
                run.layers.video_of.get(i).copied().flatten()?;
                let m = media.iter().find(|m| m.id == *id)?;
                let t = run.layers.video_clocks.get(i).copied().unwrap_or(0.0);
                Some(VideoWant {
                    zone: zone.id,
                    layer: i,
                    media: *id,
                    position: video_position(*mode, t, m.duration, m.fps),
                    max_side: FRAME_MAX_SIDE,
                })
            })
        })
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
        resolve_solid(zone, palettes, &mut solid);
        Some(compose(zone, &run.layers, &solid, uv))
    }

    /// The cell items the zones that are up speak for (they merge on their own, PRG-51).
    pub(crate) fn cells(&self) -> impl Iterator<Item = Item> + '_ {
        (self.runs.iter())
            .filter(|r| r.intensity > 0.0)
            .flat_map(|r| r.members.iter().map(|m| m.item))
            .filter(|i| i.cell.is_some())
    }

    /// ZON-10: `base`, the value of `name` for `item` after the effects, as its zone has it: the
    /// colour moves towards the composite by intensity × alpha, the dimmer towards its brightness ×
    /// top. A value the programmer holds is left alone. Allocation-free.
    pub(crate) fn apply(
        &self,
        item: Item,
        name: &str,
        base: Value,
        programmer: &Programmer,
    ) -> Value {
        let Some(&(zi, mi)) = self.lookup.get(&item) else {
            return base;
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
