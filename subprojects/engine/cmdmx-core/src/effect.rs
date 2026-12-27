//! Effects: shape functions, member positions, phase and clock (`specs/modules/effects.md`
//! FX-01..13, FX-30; FXB-01). Pure and deterministic: time comes in as `dt`, never from a clock.
//! The programmer, the playbacks and the palettes use these (FXB-02, FXB-03).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::attribute::{AttributeGroup, AttributeKind};
use crate::colour::TargetColour;
use crate::image::{Image, ImageId};
use crate::palette::PaletteId;
use crate::patch::FixtureId;
use crate::profile::Mode as ProfileMode;
use crate::programmer::Item;
use crate::value::{Stored, Value};
use crate::zone::{Map3, Source3};
use crate::CoreError;

use std::f64::consts::TAU;

/// FX-01: scalar waves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wave {
    Sine,
    Triangle,
    RampUp,
    RampDown,
    Square,
    Random,
    /// FX-49.
    Pulse,
    HalfSine,
    Flicker,
    Lightning,
    Burst,
}

/// FX-02: position paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Path {
    Circle,
    Eight,
    Square,
    Triangle,
    LinePan,
    LineTilt,
    /// FX-50.
    Ballyhoo,
    Spiral,
    Star,
    RandomPosition,
}

/// FX-03: colour shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourShape {
    Rainbow,
    HueShift,
    ColourMix,
    /// FX-51.
    Fire,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Wave(Wave),
    Path(Path),
    Colour(ColourShape),
    /// FX-69, ADR-013: a recorded list of steps (`Entry::steps`).
    Steps,
    /// FX-82, ADR-014: a picture over the plan, one colour per member's place (`Entry::map`).
    Map(MapSource),
}

/// FX-82, 84: where a map's colours come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapSource {
    Linear,
    Radial,
    Sweep,
    Noise,
    /// FX-84: `Map::text` scrolling across the canvas.
    Text,
    /// FX-84: an image of the show (`Map::image`) filling the canvas.
    Image,
}

/// FX-85: what a map drives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapOutput {
    #[default]
    Colour,
    Dimmer,
    Both,
}

/// FX-83: where the picture lies on the canvas. The colours are `Entry::colours`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub output: MapOutput,
    /// Degrees 0..=360.
    pub angle: f32,
    /// 0.1..=10; 1 is the whole canvas.
    pub zoom: f32,
    /// Each 0..=1.
    pub centre: [f32; 2],
    /// 1..=16.
    pub repeat: u8,
    /// FX-84: what a `Text` map shows; 1..=64 characters the font has.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// FX-84: the image an `Image` map shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageId>,
}

impl Default for Map {
    fn default() -> Self {
        Map {
            output: MapOutput::Colour,
            angle: 0.0,
            zoom: 1.0,
            centre: [0.5, 0.5],
            repeat: 1,
            text: String::new(),
            image: None,
        }
    }
}

impl Map {
    /// FX-83, 89: refuse anything outside the ranges (NaN included).
    pub fn validate(&self) -> Result<(), CoreError> {
        let bad =
            |what: &str, shown: String| Err(CoreError::InvalidOption(format!("{what} {shown}")));
        if !(0.0..=360.0).contains(&self.angle) {
            return bad("angle", format!("{} (expected 0 to 360)", self.angle));
        }
        if !(0.1..=10.0).contains(&self.zoom) {
            return bad("zoom", format!("{} (expected 0.1 to 10)", self.zoom));
        }
        if !self.centre.iter().all(|c| (0.0..=1.0).contains(c)) {
            return bad(
                "centre",
                format!("{:?} (expected 0 to 1 each)", self.centre),
            );
        }
        if !(1..=16).contains(&self.repeat) {
            return bad("repeat", format!("{} (expected 1 to 16)", self.repeat));
        }
        check_text(&self.text, true)?;
        Ok(())
    }
}

/// FX-84: a text of at most 64 characters the font can draw (`empty_ok`: none yet is fine).
pub fn check_text(text: &str, empty_ok: bool) -> Result<(), CoreError> {
    let n = text.chars().count();
    if n > 64 || (n == 0 && !empty_ok) || !text.chars().all(|c| glyph(c).is_some()) {
        return Err(CoreError::InvalidOption(format!(
            "text {text:?} (expected 1 to 64 characters the font has)"
        )));
    }
    Ok(())
}

/// FX-84: the built-in 5 x 7 font: a row per byte from the top, bit 4 the leftmost column.
/// Lower case reads as upper case; `None` for a character without a glyph.
pub fn glyph(c: char) -> Option<[u8; 7]> {
    #[rustfmt::skip]
    const FONT: [[u8; 7]; 44] = [
        [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // A
        [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E], // B
        [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E], // C
        [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E], // D
        [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F], // E
        [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10], // F
        [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F], // G
        [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // H
        [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E], // I
        [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C], // J
        [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11], // K
        [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F], // L
        [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11], // M
        [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11], // N
        [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // O
        [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10], // P
        [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D], // Q
        [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11], // R
        [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E], // S
        [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04], // T
        [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // U
        [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04], // V
        [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11], // W
        [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11], // X
        [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04], // Y
        [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F], // Z
        [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E], // 0
        [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E], // 1
        [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F], // 2
        [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E], // 3
        [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02], // 4
        [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E], // 5
        [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E], // 6
        [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08], // 7
        [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E], // 8
        [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C], // 9
        [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C], // .
        [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08], // ,
        [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04], // !
        [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04], // ?
        [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00], // -
        [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00], // +
        [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00], // :
        [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10], // /
    ];
    #[rustfmt::skip]
    const MORE: [(char, [u8; 7]); 3] = [
        ('\'', [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00]),
        ('(', [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02]),
        (')', [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08]),
    ];
    let c = c.to_ascii_uppercase();
    let at = match c {
        'A'..='Z' => c as usize - 'A' as usize,
        '0'..='9' => 26 + c as usize - '0' as usize,
        '.' => 36,
        ',' => 37,
        '!' => 38,
        '?' => 39,
        '-' => 40,
        '+' => 41,
        ':' => 42,
        '/' => 43,
        ' ' => return Some([0; 7]),
        _ => return MORE.iter().find(|(m, _)| *m == c).map(|(_, g)| *g),
    };
    FONT.get(at).copied()
}

/// FX-82: the canvas points of an entry's members (`None`: no place), and the place state they
/// were made for. Derived at edit time and by the engine's place check, never per tick; not part
/// of what makes two entries equal.
#[derive(Debug, Clone, Default)]
pub(crate) struct Canvas {
    pub(crate) points: Vec<Option<(f32, f32)>>,
    /// The engine's fingerprint of the places the points were made from; 0 is stale.
    pub(crate) epoch: u64,
    /// FX-84: the image an `Image` map shows, as the show has it now; `None`: it is gone.
    pub(crate) image: Option<Image>,
    /// FX-86: the gone image has been warned of.
    pub(crate) warned: bool,
}

impl PartialEq for Canvas {
    fn eq(&self, _: &Canvas) -> bool {
        true
    }
}

/// FX-82: the places (x, y metres) on the canvas: the box of the placed ones, its longer side
/// 0..1, the shorter centred with its aspect kept; one member or all on one spot sit in the
/// middle. u = x, v = y.
pub fn canvas_points(places: &[Option<(f32, f32)>]) -> Vec<Option<(f32, f32)>> {
    let (mut lo, mut hi) = (
        (f32::INFINITY, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NEG_INFINITY),
    );
    for &(x, y) in places.iter().flatten() {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let side = (hi.0 - lo.0).max(hi.1 - lo.1);
    let (cx, cy) = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    places
        .iter()
        .map(|p| {
            p.map(|(x, y)| {
                if side > 0.0 && side.is_finite() {
                    (0.5 + (x - cx) / side, 0.5 + (y - cy) / side)
                } else {
                    (0.5, 0.5)
                }
            })
        })
        .collect()
}

/// FX-84: value noise in 0..=1 over a lattice (x, y, z), smooth in all three, from `seed`.
fn value_noise(seed: u64, (x, y, z): (f64, f64, f64)) -> f32 {
    let (ix, iy, iz) = (x.floor(), y.floor(), z.floor());
    let smooth = |f: f64| {
        let f = f as f32;
        f * f * (3.0 - 2.0 * f)
    };
    let (fx, fy, fz) = (smooth(x - ix), smooth(y - iy), smooth(z - iz));
    let (ix, iy, iz) = (ix as i64, iy as i64, iz as i64);
    let at = |dx: i64, dy: i64, dz: i64| {
        let n = ix.wrapping_add(dx).wrapping_shl(32) ^ (iz.wrapping_add(dz) & 0xFFFF_FFFF);
        unit(seed, iy.wrapping_add(dy) as u32, n)
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |dz: i64| {
        mix(
            mix(at(0, 0, dz), at(1, 0, dz), fx),
            mix(at(0, 1, dz), at(1, 1, dz), fx),
            fy,
        )
    };
    mix(plane(0), plane(1), fz).clamp(0.0, 1.0)
}

/// FX-84: the colour at `n` (0..=1) on the gradient through `colours`: the first at 0, the last at 1.
fn gradient(colours: &[TargetColour], n: f32) -> Option<TargetColour> {
    let last = colours.len().checked_sub(1)?;
    let p = n.clamp(0.0, 1.0) * last as f32;
    let i = (p.floor() as usize).min(last);
    let a = *colours.get(i)?;
    let b = *colours.get((i + 1).min(last))?;
    Some(lerp_colour(a, b, p - i as f32))
}

/// FX-84: the colour of a `Text` or `Image` map at the offset (du, dv) from its centre. Rows
/// run from the back (row 0) to the front; outside them is the background (the second colour).
/// A gone image (`None`) shows black (FX-86). Allocation-free.
fn picture(
    source: MapSource,
    m: &Map,
    colours: &[TargetColour],
    image: Option<&Image>,
    (du, dv): (f64, f64),
    t: f64,
) -> Option<TargetColour> {
    let (s, c) = f64::from(m.angle).to_radians().sin_cos();
    let zoom = f64::from(m.zoom);
    let along = 0.5 + ((du * c - dv * s) / zoom) * 0.9999;
    let back = 0.5 - ((du * s + dv * c) / zoom) * 0.9999; // 1 - q'
    let background = colours.get(1).copied();
    if source == MapSource::Image {
        let Some(img) = image else {
            return Some(TargetColour {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            });
        };
        let x = frac(along * f64::from(m.repeat) - t) * f64::from(img.width);
        let y = (back * f64::from(img.height)).floor();
        let px = if y >= 0.0 {
            img.at(x as usize, y as usize)
        } else {
            None
        };
        return match px {
            Some([r, g, b]) => Some(TargetColour {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
            }),
            None => background,
        };
    }
    let row = (back * 7.0).floor();
    let n = m.text.chars().count();
    let width = 6.0 * n as f64;
    let p = frac(t);
    let col = ((along - 1.0 + p * (1.0 + width / 7.0)) * 7.0).floor();
    let lit = (|| {
        if !(0.0..7.0).contains(&row) || !(0.0..width).contains(&col) {
            return None;
        }
        let (ci, within) = (col as usize / 6, col as usize % 6);
        let rows = glyph(m.text.chars().nth(ci)?)?;
        let bits = *rows.get(row as usize)?;
        (within < 5 && bits >> (4 - within) & 1 == 1).then_some(())
    })();
    match lit {
        Some(()) => colours.first().copied(),
        None => background,
    }
}

/// FX-84, ZON-07: the colour of a map source at canvas point (u, v) at clock `t` (cycles), shared
/// by an entry's map and a zone's generator layer. `settings` is the colours, the crossfade and
/// the noise seed. Allocation-free.
pub(crate) fn sample_map(
    source: MapSource,
    m: &Map,
    (colours, crossfade, seed): (&[TargetColour], f32, u64),
    image: Option<&Image>,
    (u, v): (f32, f32),
    t: f64,
) -> Option<TargetColour> {
    let (du, dv) = (
        f64::from(u) - f64::from(m.centre[0]),
        f64::from(v) - f64::from(m.centre[1]),
    );
    let (repeat, zoom) = (f64::from(m.repeat), f64::from(m.zoom));
    match source {
        MapSource::Linear => {
            let (s, c) = f64::from(m.angle).to_radians().sin_cos();
            // The canvas is half-open: the far edge lies in the last band.
            let band = 0.5 + ((du * c - dv * s) / zoom) * 0.9999;
            colour_mix(colours, band * repeat - t, crossfade)
        }
        MapSource::Radial => {
            let ring = 0.9999 * 2.0 * du.hypot(dv) / zoom;
            colour_mix(colours, ring * repeat - t, crossfade)
        }
        MapSource::Sweep => {
            let turn = (-dv).atan2(du) / TAU - f64::from(m.angle) / 360.0 - t;
            colour_mix(colours, repeat * turn, crossfade)
        }
        MapSource::Noise => {
            let at = (
                f64::from(u) * 4.0 / zoom,
                f64::from(v) * 4.0 / zoom,
                sane(t),
            );
            gradient(colours, value_noise(seed, at))
        }
        MapSource::Text | MapSource::Image => picture(source, m, colours, image, (du, dv), sane(t)),
    }
}

/// ZON-23: the colour of a 3D source at the point (u, v, w) of a volume at clock `t` (cycles).
/// `settings` is the colours, the crossfade and the noise seed. Allocation-free.
pub(crate) fn sample_volume(
    source: Source3,
    m: &Map3,
    (colours, crossfade, seed): (&[TargetColour], f32, u64),
    (u, v, w): (f32, f32, f32),
    t: f64,
) -> Option<TargetColour> {
    let d = (
        f64::from(u) - f64::from(m.centre[0]),
        f64::from(v) - f64::from(m.centre[1]),
        f64::from(w) - f64::from(m.centre[2]),
    );
    let (repeat, zoom) = (f64::from(m.repeat), f64::from(m.zoom));
    match source {
        Source3::Plane3 => {
            let (sp, cp) = f64::from(m.pan).to_radians().sin_cos();
            let (st, ct) = f64::from(m.tilt).to_radians().sin_cos();
            let along = d.0 * (ct * cp) + d.1 * (-ct * sp) + d.2 * st;
            let band = 0.5 + (along / zoom) * 0.9999;
            colour_mix(colours, band * repeat - t, crossfade)
        }
        Source3::Sphere => {
            let ring = 0.9999 * 2.0 * (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt() / zoom;
            colour_mix(colours, ring * repeat - t, crossfade)
        }
        Source3::Noise3 => {
            // One new field per cycle, eased between the two the clock stands in.
            let t = sane(t);
            let cell = t.floor();
            let k = (t - cell) as f32;
            let k = k * k * (3.0 - 2.0 * k);
            let at = (
                f64::from(u) * 4.0 / zoom,
                f64::from(v) * 4.0 / zoom,
                f64::from(w) * 4.0 / zoom,
            );
            let field = |n: i64| value_noise(hash(seed, 0, n), at);
            let (a, b) = (field(cell as i64), field((cell as i64).wrapping_add(1)));
            gradient(colours, a + (b - a) * k)
        }
    }
}

/// FX-70: how a step's fade eases.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ease {
    #[default]
    Linear,
    Smooth,
    In,
    Out,
}

/// FX-70: `t` (clamped to 0..=1, non-finite reads 0) through the ease.
pub fn ease(e: Ease, t: f32) -> f32 {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match e {
        Ease::Linear => t,
        Ease::Smooth => 0.5 - 0.5 * (std::f64::consts::PI * f64::from(t)).cos() as f32,
        Ease::In => t * t,
        Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
    }
}

/// FX-72: one edit of a step effect's list, on the current `Steps` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum StepsOp {
    Add,
    Finish,
    Update {
        index: usize,
    },
    Insert {
        index: usize,
    },
    Remove {
        index: usize,
    },
    Move {
        index: usize,
        to: usize,
    },
    Set {
        index: usize,
        #[serde(default)]
        time: Option<u8>,
        #[serde(default)]
        fade: Option<f32>,
        #[serde(default)]
        ease: Option<Ease>,
    },
}

/// FX-69: the most steps an entry holds.
pub const MAX_STEPS: usize = 32;

fn one_time() -> u8 {
    1
}

fn full_fade() -> f32 {
    1.0
}

/// FX-69: one step: `time` parts of the cycle, the last `fade` of it fading to the next step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    #[serde(default = "one_time")]
    pub time: u8,
    #[serde(default = "full_fade")]
    pub fade: f32,
    #[serde(default)]
    pub ease: Ease,
    #[serde(default)]
    pub values: BTreeMap<String, Stored>,
}

/// FX-05: how the effect sits on the base value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Relative,
    Absolute,
}

/// FX-08.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Forward,
    Backward,
    Bounce,
}

/// FX-06 / FX-09: where the tempo comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedSource {
    Free,
    Bpm(u8),
    Rate(u8),
}

/// FX-55: where the size comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeSource {
    #[default]
    Own,
    Size(u8),
}

impl SizeSource {
    fn is_own(&self) -> bool {
        *self == SizeSource::Own
    }
}

/// θ made safe: FX-04 reads a non-finite θ as 0.
fn sane(theta: f64) -> f64 {
    if theta.is_finite() {
        theta
    } else {
        0.0
    }
}

fn frac(theta: f64) -> f64 {
    sane(theta).rem_euclid(1.0)
}

/// splitmix64 finalizer over the three inputs.
fn hash(seed: u64, k: u32, cycle: i64) -> u64 {
    let mut z = seed
        .wrapping_add(u64::from(k).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add((cycle as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// FX-01: `hash` as a value in 0..=1.
fn unit(seed: u64, k: u32, n: i64) -> f32 {
    (hash(seed, k, n) >> 40) as f32 / 16_777_215.0
}

/// FX-49: smooth noise in 0..=1, `points` random points per cycle (0 reads as 1), eased
/// between them by ½ − ½cos πt; the last segment runs into the next cycle's first point.
pub fn noise(theta: f64, seed: u64, k: u32, points: u32) -> f32 {
    let n = i64::from(points.max(1));
    let c = sane(theta).floor() as i64;
    let p = frac(theta) * n as f64;
    let j = (p.floor() as i64).min(n - 1);
    let t = (p - j as f64).clamp(0.0, 1.0);
    let (a, b) = (
        unit(seed, k, n.wrapping_mul(c).wrapping_add(j)),
        unit(seed, k, n.wrapping_mul(c).wrapping_add(j + 1)),
    );
    let e = 0.5 - 0.5 * (std::f64::consts::PI * t).cos() as f32;
    (a + (b - a) * e).clamp(0.0, 1.0)
}

/// FX-01 / FX-04: a wave value in 0..=1. `theta` is unwrapped (cycles); `width` is the
/// fraction a `Square` stays high; `Random` holds one value per whole cycle per position `k`.
pub fn wave(w: Wave, theta: f64, width: f32, seed: u64, k: u32) -> f32 {
    let f = frac(theta) as f32;
    let v = match w {
        Wave::Sine => 0.5 - 0.5 * (TAU * f64::from(f)).cos() as f32,
        Wave::Triangle => 1.0 - (2.0 * f - 1.0).abs(),
        Wave::RampUp => f,
        Wave::RampDown => 1.0 - f,
        Wave::Square => {
            if f < width {
                1.0
            } else {
                0.0
            }
        }
        Wave::Random => {
            let cycle = sane(theta).floor() as i64;
            unit(seed, k, cycle)
        }
        Wave::Pulse => {
            if f < width {
                0.5 - 0.5 * (TAU * f64::from(f / width)).cos() as f32
            } else {
                0.0
            }
        }
        Wave::HalfSine => (std::f64::consts::PI * f64::from(f)).sin().abs() as f32,
        Wave::Flicker => noise(theta, seed, k, 8),
        Wave::Lightning => {
            let u = unit(seed, k, sane(theta).floor() as i64);
            let s = 1.6 * u;
            let on = |a: f32, b: f32| f >= s + a && f < s + b;
            if u < 0.5 && (on(0.0, 0.03) || on(0.07, 0.10)) {
                1.0
            } else {
                0.0
            }
        }
        Wave::Burst => {
            let x = 6.0 * f / width;
            if f < width && x - x.floor() < 0.5 {
                1.0
            } else {
                0.0
            }
        }
    };
    v.clamp(0.0, 1.0)
}

fn outline(corners: &[(f32, f32)], f: f64) -> (f32, f32) {
    let n = corners.len();
    let p = f * n as f64;
    let i = (p.floor() as usize).min(n.saturating_sub(1));
    let t = (p - i as f64) as f32;
    match (corners.get(i), corners.get((i + 1) % n.max(1))) {
        (Some(a), Some(b)) => (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
        _ => (0.0, 0.0),
    }
}

/// FX-02 / FX-04: (x, y) of a path, each in -0.5..=0.5.
pub fn path(p: Path, theta: f64) -> (f32, f32) {
    path_seeded(p, theta, 0, 0)
}

/// FX-02 / FX-50: as [`path`]; `RandomPosition` draws its points from `seed` and position `k`.
pub fn path_seeded(p: Path, theta: f64, seed: u64, k: u32) -> (f32, f32) {
    let f = frac(theta);
    let (s, c) = (TAU * f).sin_cos();
    match p {
        Path::Circle => (0.5 * s as f32, 0.5 * c as f32),
        Path::Eight => (0.5 * s as f32, 0.5 * (2.0 * TAU * f).sin() as f32),
        Path::Square => outline(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)], f),
        Path::Triangle => outline(&[(0.0, 0.5), (0.5, -0.5), (-0.5, -0.5)], f),
        Path::LinePan => (0.5 * s as f32, 0.0),
        Path::LineTilt => (0.0, 0.5 * s as f32),
        Path::Ballyhoo => (0.5 * s as f32, 0.5 * (3.0 * TAU * f).sin() as f32),
        Path::Spiral => {
            let r = 0.5 * (1.0 - (2.0 * f - 1.0).abs());
            let (s, c) = (4.0 * TAU * f).sin_cos();
            ((r * s) as f32, (r * c) as f32)
        }
        Path::Star => {
            let corners: [(f32, f32); 5] = std::array::from_fn(|j| {
                let (s, c) = (144.0_f64 * j as f64).to_radians().sin_cos();
                (0.5 * s as f32, 0.5 * c as f32)
            });
            outline(&corners, f)
        }
        Path::RandomPosition => {
            let c = sane(theta).floor() as i64;
            let point = |c: i64| {
                (
                    unit(seed, k, c.wrapping_mul(2)) - 0.5,
                    unit(seed, k, c.wrapping_mul(2).wrapping_add(1)) - 0.5,
                )
            };
            let (a, b) = (point(c.wrapping_sub(1)), point(c));
            let e = (0.5 - 0.5 * (std::f64::consts::PI * f).cos()) as f32;
            (a.0 + (b.0 - a.0) * e, a.1 + (b.1 - a.1) * e)
        }
    }
}

/// FX-02: factor for y so a circle is round on stage: pan degrees / tilt degrees when both
/// are known and positive, else 1.
pub fn round_factor(pan_degrees: Option<f32>, tilt_degrees: Option<f32>) -> f32 {
    match (pan_degrees, tilt_degrees) {
        (Some(p), Some(t)) if p.is_finite() && t.is_finite() && p > 0.0 && t > 0.0 => p / t,
        _ => 1.0,
    }
}

/// FX-03: the target colour of hue θ · 360°, saturation 1, intensity 1.
pub fn rainbow(theta: f64) -> TargetColour {
    TargetColour::from_hsv(frac(theta) as f32, 1.0, 1.0)
}

/// FX-03: the base with its hue turned by `turn` (fractions of the circle); saturation and
/// intensity kept, so white stays white.
pub fn hue_shift(base: TargetColour, turn: f32) -> TargetColour {
    let (h, s, v) = base.to_hsv();
    let turn = if turn.is_finite() { turn } else { 0.0 };
    TargetColour::from_hsv(h + turn, s, v)
}

/// FX-51: the fire colour for noise `n` in 0..=1.
pub fn fire(n: f32) -> TargetColour {
    let n = if n.is_finite() {
        n.clamp(0.0, 1.0)
    } else {
        0.0
    };
    TargetColour::from_hsv((5.0 + 40.0 * n) / 360.0, 1.0, 0.5 + 0.5 * n)
}

/// FX-51: the water colour for noise `n` in 0..=1.
pub fn water(n: f32) -> TargetColour {
    let n = if n.is_finite() {
        n.clamp(0.0, 1.0)
    } else {
        0.0
    };
    TargetColour::from_hsv((185.0 + 45.0 * n) / 360.0, 1.0 - 0.3 * n, 0.7 + 0.3 * n)
}

fn lerp_colour(a: TargetColour, b: TargetColour, t: f32) -> TargetColour {
    TargetColour {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    }
}

/// FX-03: steps through `colours` once per cycle, fading over the last `crossfade` part of
/// each step (0 snaps). `None` for an empty list.
pub fn colour_mix(colours: &[TargetColour], theta: f64, crossfade: f32) -> Option<TargetColour> {
    let k = colours.len();
    let p = frac(theta) * k as f64;
    let s = (p.floor() as usize).min(k.saturating_sub(1));
    let f = (p - s as f64) as f32;
    let cf = if crossfade.is_finite() {
        crossfade.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = if cf > 0.0 {
        ((f - (1.0 - cf)) / cf).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a = *colours.get(s)?;
    let b = *colours.get((s + 1) % k)?;
    Some(lerp_colour(a, b, t))
}

/// FX-05: Absolute for a wave on an HTP attribute, Rainbow and ColourMix; Relative otherwise.
pub fn default_mode(shape: Shape, htp: bool) -> Mode {
    match shape {
        Shape::Wave(_) if htp => Mode::Absolute,
        Shape::Colour(
            ColourShape::Rainbow | ColourShape::ColourMix | ColourShape::Fire | ColourShape::Water,
        )
        | Shape::Steps
        | Shape::Map(_) => Mode::Absolute,
        _ => Mode::Relative,
    }
}

/// FX-05: a scalar wave value on the base. Not clamped here (ENG-16 clamps in the merge).
pub fn scalar(mode: Mode, base: f32, size: f32, top: f32, w: f32) -> f32 {
    match mode {
        Mode::Relative => base + size * (w - 0.5),
        Mode::Absolute => top - size * (1.0 - w),
    }
}

/// FX-05: absolute colour effect: lerp(base, effect, size).
pub fn colour_absolute(base: TargetColour, effect: TargetColour, size: f32) -> TargetColour {
    lerp_colour(base, effect, size)
}

/// FX-06: the values `beats` takes.
pub const BEATS: [f32; 7] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// FX-78: what a cycle of an effect lasts in beats: a count (FX-06), the spread's or the steps'.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beats {
    Count(f32),
    /// One beat per position: `N · 360 / spread`.
    Spread,
    /// The sum of the step times (a `Steps` entry only).
    Steps,
}

impl Default for Beats {
    fn default() -> Self {
        Beats::Count(1.0)
    }
}

impl Serialize for Beats {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Beats::Count(b) => s.serialize_f32(*b),
            Beats::Spread => s.serialize_str("Spread"),
            Beats::Steps => s.serialize_str("Steps"),
        }
    }
}

impl<'de> Deserialize<'de> for Beats {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Count(f32),
            Name(String),
        }
        match Raw::deserialize(d)? {
            Raw::Count(b) => Ok(Beats::Count(b)),
            Raw::Name(n) if n == "Spread" => Ok(Beats::Spread),
            Raw::Name(n) if n == "Steps" => Ok(Beats::Steps),
            Raw::Name(n) => Err(serde::de::Error::custom(format!(
                "beats {n} (expected a number, \"Spread\" or \"Steps\")"
            ))),
        }
    }
}

/// FX-06: the parameters of an effect entry. A saved entry may leave any out (FX-29).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    pub size: f32,
    pub top: f32,
    pub bpm: f32,
    pub beats: Beats,
    pub speed_source: SpeedSource,
    /// FX-55, SHW-36: absent from a saved show while `Own`.
    #[serde(skip_serializing_if = "SizeSource::is_own")]
    pub size_source: SizeSource,
    pub spread: f32,
    pub phase: f32,
    /// Fraction 0.01..=1 (Square).
    pub width: f32,
    /// Fraction 0..=1 (ColourMix).
    pub crossfade: f32,
    pub direction: Direction,
    pub wings: u8,
    pub groups: u8,
    pub blocks: u8,
    /// FX-06, FX-07 step 4: *k* ← *N* − 1 − *k*; absent from a saved show while false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
    /// FX-58, SHW-37: 0 = endless, else 0.1..=1000 cycles; absent from a saved show while 0.
    #[serde(skip_serializing_if = "is_endless")]
    pub cycles: f32,
    /// FX-76, SHW-40: the size factor at the last position (0..=2); absent from a saved show at 1.
    #[serde(skip_serializing_if = "is_unit")]
    pub size_to: f32,
    /// FX-76, SHW-40: the speed factor of the last position (0.25..=4); absent at 1.
    #[serde(skip_serializing_if = "is_unit")]
    pub speed_to: f32,
    pub mode: Mode,
}

fn is_endless(c: &f32) -> bool {
    *c == 0.0
}

fn is_unit(c: &f32) -> bool {
    *c == 1.0
}

impl Params {
    pub const DEFAULT: Params = Params {
        size: 0.5,
        top: 1.0,
        bpm: 120.0,
        beats: Beats::Count(1.0),
        speed_source: SpeedSource::Free,
        size_source: SizeSource::Own,
        spread: 0.0,
        phase: 0.0,
        width: 0.5,
        crossfade: 0.0,
        direction: Direction::Forward,
        wings: 1,
        groups: 0,
        blocks: 1,
        flip: false,
        cycles: 0.0,
        size_to: 1.0,
        speed_to: 1.0,
        mode: Mode::Relative,
    };

    /// FX-06: refuse anything outside the ranges (NaN included), naming the parameter.
    pub fn validate(&self) -> Result<(), CoreError> {
        fn bad(name: &str, shown: impl std::fmt::Display, range: &str) -> CoreError {
            CoreError::InvalidOption(format!("{name} {shown} (expected {range})"))
        }
        let float = |name: &str, v: f32, lo: f32, hi: f32| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(bad(name, v, &format!("{lo} to {hi}")))
            }
        };
        let int = |name: &str, v: u8, lo: u8, hi: u8| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(bad(name, v, &format!("{lo} to {hi}")))
            }
        };
        float("size", self.size, 0.0, 1.0)?;
        float("top", self.top, 0.0, 1.0)?;
        float("bpm", self.bpm, 0.0, 600.0)?;
        if let Beats::Count(b) = self.beats {
            if !BEATS.contains(&b) {
                return Err(bad("beats", b, "1/4, 1/2, 1, 2, 4, 8 or 16"));
            }
        }
        float("size_to", self.size_to, 0.0, 2.0)?;
        float("speed_to", self.speed_to, 0.25, 4.0)?;
        match self.speed_source {
            SpeedSource::Free => {}
            SpeedSource::Bpm(n) => int("bpm master", n, 1, 8)?,
            SpeedSource::Rate(n) => int("rate master", n, 1, 4)?,
        }
        if let SizeSource::Size(n) = self.size_source {
            int("size master", n, 1, 4)?;
        }
        float("spread", self.spread, 0.0, 1440.0)?;
        float("phase", self.phase, 0.0, 360.0)?;
        float("width", self.width, 0.01, 1.0)?;
        float("crossfade", self.crossfade, 0.0, 1.0)?;
        if self.cycles != 0.0 {
            float("cycles", self.cycles, 0.1, 1000.0)?;
        }
        int("wings", self.wings, 1, 8)?;
        if self.groups != 0 {
            int("groups", self.groups, 2, 32)?;
        }
        int("blocks", self.blocks, 1, 32)
    }
}

impl Default for Params {
    fn default() -> Self {
        Params::DEFAULT
    }
}

/// FX-07: position `k` per member (in order) and the number of positions `N`.
/// Wings mirror every odd part, groups repeat every `groups`-th member, blocks merge
/// neighbours; with `flip` (PRG-73) *k* ← *N* − 1 − *k*. Computed when the entry or its members
/// change, never per tick.
pub fn positions(n: usize, wings: u8, groups: u8, blocks: u8, flip: bool) -> (Vec<u32>, u32) {
    if n == 0 {
        return (Vec::new(), 0);
    }
    let w = usize::from(wings.max(1));
    let b = usize::from(blocks.max(1));
    let g = usize::from(groups);
    let l = n.div_ceil(w);
    let mut total = l;
    if g > 0 {
        total = total.min(g);
    }
    let total = total.div_ceil(b);
    let ks = (0..n)
        .map(|i| {
            let mut j = i % l;
            if (i / l) % 2 == 1 {
                j = l - 1 - j;
            }
            if g > 0 {
                j %= g;
            }
            (j / b) as u32
        })
        .map(|k| {
            if flip {
                (total as u32).saturating_sub(1 + k)
            } else {
                k
            }
        })
        .collect();
    (ks, total as u32)
}

/// FX-07: φ = spread/360° · k/N (cycles); 0 when there are no positions.
pub fn phase_offset(spread_deg: f32, k: u32, n: u32) -> f64 {
    if n == 0 {
        return 0.0;
    }
    f64::from(spread_deg) / 360.0 * f64::from(k) / f64::from(n)
}

/// FX-08: the member's unwrapped θ; the shape functions take the fraction.
pub fn member_theta(direction: Direction, theta_total: f64, phase_deg: f32, offset: f64) -> f64 {
    let dir = match direction {
        Direction::Forward => theta_total,
        Direction::Backward => -theta_total,
        Direction::Bounce => {
            let u = sane(theta_total).rem_euclid(2.0);
            if u < 1.0 {
                u
            } else {
                2.0 - u
            }
        }
    };
    dir + f64::from(phase_deg) / 360.0 - offset
}

/// FX-09: cycles per second, `bpm / (60 · beats)`; 0 for a bad `beats` or `bpm`.
pub fn rate(bpm: f32, beats: f32) -> f64 {
    if !(beats.is_finite() && beats > 0.0 && bpm.is_finite() && bpm > 0.0) {
        return 0.0;
    }
    f64::from(bpm) / (60.0 * f64::from(beats))
}

/// FX-09..11: an entry's clock, θ_total in cycles. A speed change never jumps the phase.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Clock {
    theta: f64,
}

impl Clock {
    pub fn new() -> Clock {
        Clock { theta: 0.0 }
    }

    pub fn theta(&self) -> f64 {
        self.theta
    }

    /// FX-09: advance by `dt` seconds at `rate` cycles per second. A negative or non-finite
    /// `dt` or a non-finite `rate` changes nothing.
    pub fn advance(&mut self, dt: f64, rate: f64) {
        if dt.is_finite() && dt >= 0.0 && rate.is_finite() {
            self.theta += dt * rate;
        }
    }

    /// FX-10: θ ← round(θ · beats) / beats.
    pub fn beat_sync(&mut self, beats: f32) {
        if beats.is_finite() && beats > 0.0 {
            let b = f64::from(beats);
            self.theta = (self.theta * b).round() / b;
        }
    }

    /// FX-11.
    pub fn restart(&mut self) {
        self.theta = 0.0;
    }
}

pub type EntryId = u32;

/// FX-14: an effect entry of the programmer, a cue or a palette. `attributes` is `["Pan", "Tilt"]`
/// for a path, `["Colour"]` for a colour shape, else the wave's attribute; `positions`/`count` are
/// FX-07's *k* per member and *N*, kept up to date by [`Entry::refresh`], never computed per tick.
/// Saved without `positions`, `count` and the group: the engine recomputes them at load (FX-29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: EntryId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    pub shape: Shape,
    pub attributes: Vec<String>,
    #[serde(default)]
    pub params: Params,
    /// Empty in a palette (FX-22).
    #[serde(default)]
    pub members: Vec<Item>,
    #[serde(skip)]
    pub positions: Vec<u32>,
    #[serde(skip)]
    pub count: u32,
    #[serde(default)]
    pub seed: u64,
    /// FX-03: the `ColourMix` list; empty for other shapes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<TargetColour>,
    /// FX-23: reads the parameters of this effect palette every tick while it exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<PaletteId>,
    /// FX-62: `Replace` ends the stack at this entry, `Add` lays its result on the entries below.
    #[serde(default)]
    pub stack: Stack,
    /// FX-91: how an absolute single-value or colour entry meets the value below it.
    #[serde(default)]
    pub blend: Blend,
    /// FX-69: the steps of a `Steps` entry; empty for other shapes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// FX-82: the map of a `Map` entry; `None` for every other shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<Map>,
    /// FX-72: the entry is being recorded and does not act.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recording: bool,
    /// FX-82: the canvas point per member of a `Map` entry; edit time only.
    #[serde(skip)]
    pub(crate) canvas: Canvas,
    /// FX-70: cumulative step starts as fractions of the cycle, `[0, .., 1]`; edit time only.
    #[serde(skip)]
    pub(crate) bounds: Vec<f64>,
    /// FX-78: the sum of the step times, for `Beats::Steps`; edit time only.
    #[serde(skip)]
    pub(crate) step_beats: f32,
    /// The attribute group of `attributes`, for FX-19 and FX-21.
    #[serde(skip, default = "no_group")]
    pub(crate) group: AttributeGroup,
}

impl Entry {
    /// FX-105: every attribute is `Htp` in the members' modes and none is `Ltp` (a member without
    /// it does not count). Allocation-free; the show migration (SHW-54) asks the same.
    pub(crate) fn htp_only<'a>(
        &self,
        mode_of: &dyn Fn(FixtureId) -> Option<&'a ProfileMode>,
    ) -> bool {
        let htp = |name: &String| {
            let mut kinds = (self.members.iter())
                .filter_map(|m| Some(mode_of(m.fixture)?.item_logical(m.cell, name)?.kind));
            let mut any = false;
            kinds.all(|k| {
                any = true;
                k == AttributeKind::Htp
            }) && any
        };
        !self.attributes.is_empty() && self.attributes.iter().all(htp)
    }
}

/// FX-62: how an entry meets the entries below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stack {
    #[default]
    Replace,
    Add,
}

/// FX-91: how an entry's output meets the value below it in the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Blend {
    #[default]
    Over,
    Add,
    Max,
    Multiply,
}

fn no_group() -> AttributeGroup {
    AttributeGroup::I
}

/// FX-14: what `effect.apply` makes an entry from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectApply {
    Look(String),
    /// A wave without an attribute means Dimmer.
    Shape {
        shape: Shape,
        attribute: Option<String>,
    },
    /// FX-22: the entries of the effect palette with this number.
    Palette(u32),
}

/// FX-111: whether a dimmer effect adds light or dips it; `Other` is neither side of the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light {
    Adds,
    Dips,
    Other,
}

/// FX-16: one parameter of the current entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectSet {
    /// FX-111: the switch of a dimmer effect (`mode` and `blend` in one).
    Light(Light),
    Size(f32),
    Top(f32),
    Bpm(f32),
    /// FX-104: seconds a round; sets the `bpm` that reads back as this, 0 stops.
    RoundS(f64),
    Beats(Beats),
    Spread(f32),
    Phase(f32),
    Width(f32),
    Crossfade(f32),
    SpeedSource(SpeedSource),
    SizeSource(SizeSource),
    Direction(Direction),
    Mode(Mode),
    Wings(u8),
    Groups(u8),
    Blocks(u8),
    /// FX-06: flip the positions.
    Flip(bool),
    /// FX-58: 0 endless, else 0.1..=1000 (two decimals).
    Cycles(f32),
    /// FX-76: the size factor at the last position.
    SizeTo(f32),
    /// FX-76: the speed factor of the last position.
    SpeedTo(f32),
    /// FX-45: reorder the members.
    Order(crate::programmer::Order),
    Colours(Vec<TargetColour>),
    /// FX-53: another form of the same kind.
    Shape(Shape),
    /// FX-64: switch the current entry between `Replace` and `Add`.
    Stack(Stack),
    /// FX-91: how the current entry meets the value below it.
    Blend(Blend),
    /// FX-83: the picture's angle in degrees (a map only).
    Angle(f32),
    Zoom(f32),
    Centre([f32; 2]),
    Repeat(u8),
    /// FX-85: what the map drives.
    Output(MapOutput),
    /// FX-84: the text of a `Text` map (a map only).
    Text(String),
    /// FX-84: the image of an `Image` map, one of the show (a map only).
    Image(ImageId),
}

impl EffectSet {
    /// The parameter's name, for undo labels and coalescing keys (FX-20).
    pub fn name(&self) -> &'static str {
        match self {
            EffectSet::Size(_) => "size",
            EffectSet::Top(_) => "top",
            EffectSet::Bpm(_) => "bpm",
            EffectSet::RoundS(_) => "round_s",
            EffectSet::Beats(_) => "beats",
            EffectSet::Spread(_) => "spread",
            EffectSet::Phase(_) => "phase",
            EffectSet::Width(_) => "width",
            EffectSet::Crossfade(_) => "crossfade",
            EffectSet::SpeedSource(_) => "speed_source",
            EffectSet::SizeSource(_) => "size_source",
            EffectSet::Direction(_) => "direction",
            EffectSet::Mode(_) => "mode",
            EffectSet::Wings(_) => "wings",
            EffectSet::Groups(_) => "groups",
            EffectSet::Blocks(_) => "blocks",
            EffectSet::Flip(_) => "flip",
            EffectSet::Cycles(_) => "cycles",
            EffectSet::SizeTo(_) => "size_to",
            EffectSet::SpeedTo(_) => "speed_to",
            EffectSet::Order(_) => "order",
            EffectSet::Colours(_) => "colours",
            EffectSet::Shape(_) => "shape",
            EffectSet::Stack(_) => "stack",
            EffectSet::Blend(_) => "blend",
            EffectSet::Angle(_) => "angle",
            EffectSet::Zoom(_) => "zoom",
            EffectSet::Centre(_) => "centre",
            EffectSet::Repeat(_) => "repeat",
            EffectSet::Output(_) => "output",
            EffectSet::Text(_) => "text",
            EffectSet::Image(_) => "image",
            EffectSet::Light(_) => "light",
        }
    }
}

/// ENG-16: each component into 0..=1 (a NaN becomes 0).
pub(crate) fn clamp01(v: Value) -> Value {
    let c = |x: f32| {
        if x.is_finite() {
            x.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    match v {
        Value::Level(l) => Value::Level(c(l)),
        Value::Colour(t) => Value::Colour(TargetColour {
            r: c(t.r),
            g: c(t.g),
            b: c(t.b),
        }),
    }
}

impl Entry {
    /// FX-07: recompute *k* and *N* after the members or the parameters changed.
    pub(crate) fn refresh(&mut self) {
        self.refresh_over(|_| false);
    }

    /// PAT-30: as [`Entry::refresh`], worked out over the members `parked` does not accept; those
    /// stay in the entry at position 0 and output nothing.
    pub(crate) fn refresh_over(&mut self, parked: impl Fn(&Item) -> bool) {
        let p = &self.params;
        let live = self.members.iter().filter(|m| !parked(m)).count();
        let (k, count) = positions(live, p.wings, p.groups, p.blocks, p.flip);
        let mut k = k.into_iter();
        self.positions = (self.members.iter())
            .map(|m| if parked(m) { 0 } else { k.next().unwrap_or(0) })
            .collect();
        self.count = count;
        self.canvas.epoch = 0; // FX-82: the points follow the members
        if self.map.is_some() {
            // FX-82: spread, wings, groups, blocks and flip do not apply to a map: one position.
            self.positions = vec![0; self.members.len()];
            self.count = u32::from(live > 0);
        }
        // FX-70: step boundaries, at edit time.
        self.step_beats = self.steps.iter().map(|s| f32::from(s.time)).sum();
        self.bounds.clear();
        let total: f64 = self.steps.iter().map(|s| f64::from(s.time)).sum();
        if total > 0.0 {
            let mut acc = 0.0;
            self.bounds.push(0.0);
            for s in &self.steps {
                acc += f64::from(s.time);
                self.bounds.push(acc / total);
            }
            if let Some(l) = self.bounds.last_mut() {
                *l = 1.0;
            }
        }
    }

    /// FX-74: the step list is sound for the entry's shape.
    pub fn check_steps(&self) -> Result<(), CoreError> {
        let bad = |what: String| Err(CoreError::InvalidOption(what));
        if self.shape != Shape::Steps {
            return if self.steps.is_empty() {
                Ok(())
            } else {
                bad(format!(
                    "steps {} (only a step effect has steps)",
                    self.steps.len()
                ))
            };
        }
        let lo = if self.recording { 0 } else { 2 };
        if !(lo..=MAX_STEPS).contains(&self.steps.len()) {
            return bad(format!(
                "steps {} (expected {lo} to {MAX_STEPS})",
                self.steps.len()
            ));
        }
        for (n, s) in self.steps.iter().enumerate() {
            if !(1..=16).contains(&s.time) {
                return bad(format!("step {} time {} (expected 1 to 16)", n + 1, s.time));
            }
            if !(0.0..=1.0).contains(&s.fade) {
                return bad(format!("step {} fade {} (expected 0 to 1)", n + 1, s.fade));
            }
            if let Some(a) = s.values.keys().find(|a| !self.attributes.contains(a)) {
                return bad(format!(
                    "step {} holds {a}, which the effect does not drive",
                    n + 1
                ));
            }
        }
        Ok(())
    }

    /// Take the members `gone` accepts out, with their positions (*N* stays: the others keep
    /// their place in the spread). `true` when one went.
    pub(crate) fn drop_members(&mut self, gone: impl Fn(&Item) -> bool) -> bool {
        let before = self.members.len();
        let keep: Vec<bool> = self.members.iter().map(|m| !gone(m)).collect();
        let mut flags = keep.iter();
        self.members
            .retain(|_| flags.next().copied().unwrap_or(true));
        let mut flags = keep.iter();
        self.positions
            .retain(|_| flags.next().copied().unwrap_or(true));
        self.canvas.epoch = 0;
        self.members.len() != before
    }

    /// FX-82: how many members have no place, so no point on the canvas.
    pub fn unplaced(&self) -> usize {
        if self.map.is_none() {
            return 0;
        }
        let placed = self.canvas.points.iter().flatten().count();
        self.members.len().saturating_sub(placed)
    }

    /// FX-82, 89: the map is sound for the entry's shape.
    pub fn check_map(&self) -> Result<(), CoreError> {
        match (self.shape, &self.map) {
            (Shape::Map(_), Some(m)) => {
                m.validate()?;
                let ok = |c: &TargetColour| [c.r, c.g, c.b].iter().all(|v| (0.0..=1.0).contains(v));
                if !(2..=8).contains(&self.colours.len()) || !self.colours.iter().all(ok) {
                    return Err(CoreError::InvalidOption(format!(
                        "colours (expected 2 to 8 colours on a map, got {})",
                        self.colours.len()
                    )));
                }
                Ok(())
            }
            (Shape::Map(_), None) => {
                Err(CoreError::InvalidOption("a map effect without map".into()))
            }
            (_, Some(_)) => Err(CoreError::InvalidOption(
                "map (only a map effect has one)".into(),
            )),
            (_, None) => Ok(()),
        }
    }

    /// PAT-26: take the members `gone` accepts out of `entries`, work positions out again and
    /// drop an entry this emptied (one that never had members, as FX-22 records them, stays).
    pub(crate) fn retire(entries: &mut Vec<Entry>, gone: impl Fn(&Item) -> bool) {
        entries.retain_mut(|e| {
            let lost = e.drop_members(&gone);
            e.refresh();
            !(lost && e.members.is_empty())
        });
    }

    /// FX-58: every member is past the entry's cycles on its own clock (FX-77: `members`, one per
    /// position; none = all on `theta`); never while endless.
    pub fn finished(&self, p: &Params, theta: f64, members: &[Clock]) -> bool {
        let done =
            |k: u32, t: f64| t - phase_offset(p.spread, k, self.count) >= f64::from(p.cycles);
        if p.cycles <= 0.0 {
            return false;
        }
        if members.is_empty() {
            return done(self.count.saturating_sub(1), theta);
        }
        members.iter().zip(0_u32..).all(|(c, k)| {
            let k = match p.direction {
                Direction::Backward => self.count.saturating_sub(1 + k),
                _ => k,
            };
            done(k, c.theta())
        })
    }

    /// FX-78: the beats a cycle lasts with `p` on this entry's positions and steps.
    pub fn cycle_beats(&self, p: &Params) -> f32 {
        match p.beats {
            Beats::Count(b) => b,
            Beats::Spread if p.spread > 0.0 && self.count > 0 => {
                self.count as f32 * 360.0 / p.spread
            }
            Beats::Steps if self.step_beats > 0.0 => self.step_beats,
            Beats::Spread | Beats::Steps => 1.0,
        }
    }

    /// FX-69: the value step `k` gives `attribute`: its own, else the nearest step before it
    /// (wrapping) that holds one.
    fn step_held(
        &self,
        k: usize,
        attribute: &str,
        resolve: &dyn Fn(Stored) -> Value,
    ) -> Option<Value> {
        let n = self.steps.len();
        (0..n)
            .filter_map(|d| self.steps.get((k + n - d) % n)?.values.get(attribute))
            .next()
            .map(|s| resolve(*s))
    }

    /// FX-70, FX-71: a step effect at member phase `t` (cycles): hold, then fade over the last
    /// `fade` of the step, then size. Allocation-free.
    fn step_at(
        &self,
        p: &Params,
        t: f64,
        attribute: &str,
        base: Value,
        resolve: &dyn Fn(Stored) -> Value,
    ) -> Option<Value> {
        let n = self.steps.len();
        if n == 0 || self.bounds.len() != n + 1 {
            return None;
        }
        let f = frac(t);
        let k = (0..n).find(|&k| {
            matches!((self.bounds.get(k), self.bounds.get(k + 1)),
                (Some(&lo), Some(&hi)) if lo <= f && f < hi)
        })?;
        let (Some(step), Some(&lo), Some(&hi)) = (
            self.steps.get(k),
            self.bounds.get(k),
            self.bounds.get(k + 1),
        ) else {
            return None;
        };
        let a = self.step_held(k, attribute, resolve)?;
        let q = (f - lo) / (hi - lo);
        let fade = f64::from(step.fade);
        let v = if step.fade <= 0.0 || q < 1.0 - fade {
            a
        } else {
            let u = ((q - (1.0 - fade)) / fade) as f32;
            let e = ease(step.ease, u);
            match (a, self.step_held((k + 1) % n, attribute, resolve)) {
                (Value::Level(x), Some(Value::Level(y))) => Value::Level(x + (y - x) * e),
                (Value::Colour(x), Some(Value::Colour(y))) => Value::Colour(lerp_colour(x, y, e)),
                _ => a,
            }
        };
        Some(match (base, v) {
            (Value::Colour(b), Value::Colour(c)) => Value::Colour(colour_absolute(b, c, p.size)),
            (Value::Level(b), Value::Level(c)) => Value::Level(match p.mode {
                Mode::Absolute => b + (c - b) * p.size,
                Mode::Relative => {
                    // FX-71: around the mean of the steps that hold the attribute.
                    let (sum, held) = (self.steps.iter())
                        .filter_map(|s| s.values.get(attribute))
                        .fold((0.0_f32, 0_u32), |(sum, m), s| match resolve(*s) {
                            Value::Level(l) => (sum + l, m + 1),
                            Value::Colour(_) => (sum, m),
                        });
                    let mean = if held > 0 { sum / held as f32 } else { c };
                    b + p.size * (c - mean)
                }
            }),
            _ => return None,
        })
    }

    /// FX-83..85: member `i` of a map at clock `theta`. Spread, phase, wings, groups, blocks, flip,
    /// size_to and speed_to do not apply; a member without a place stays at `base`.
    /// Allocation-free.
    fn map_at(
        &self,
        source: MapSource,
        m: &Map,
        p: &Params,
        (i, theta): (usize, f64),
        base: Value,
    ) -> Option<Value> {
        let Some(&Some(uv)) = self.canvas.points.get(i) else {
            return None;
        };
        // FX-58: cycles count the clock; the member rests at its base after them.
        if p.cycles > 0.0 && !(0.0..f64::from(p.cycles)).contains(&theta) {
            return None;
        }
        let t = member_theta(p.direction, theta, 0.0, 0.0);
        let sampled = sample_map(
            source,
            m,
            (&self.colours, p.crossfade, self.seed),
            self.canvas.image.as_ref(),
            uv,
            t,
        );
        let e = sampled?;
        Some(match base {
            Value::Colour(b) => Value::Colour(colour_absolute(b, e, p.size)),
            Value::Level(_) => Value::Level(p.top - p.size * (1.0 - e.r.max(e.g).max(e.b))),
        })
    }

    /// ENG-14..16: `base` with member `i`'s effect on `attribute` at clock `theta`, clamped, under
    /// `blend` (FX-91; FX-63: a playback's shape passes `Over`); `base` itself for an attribute the
    /// entry does not drive. `p` is the entry's parameters as they are now (a palette's, FX-23;
    /// faded, FX-26; scaled, FX-25). `round` is FX-02's factor for Tilt. Allocation-free (FX-13).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn at_as(
        &self,
        blend: Blend,
        p: &Params,
        i: usize,
        theta: f64,
        attribute: &str,
        (base, round): (Value, f32),
        resolve: &dyn Fn(Stored) -> Value,
    ) -> Value {
        if self.attributes.iter().any(|a| a == attribute) {
            clamp01(self.at_raw_as(blend, p, i, theta, attribute, (base, round), resolve))
        } else {
            base
        }
    }

    /// FX-62, 91: as [`Entry::at_as`] without the final clamp, for a stack that clamps once. An
    /// absolute single-value or colour entry other than `Over` works out its own output *x* (the `Over` code on a zero base with `top` = size, which
    /// gives size · *w* or size · *e*) and meets `base` (the value below) per component.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn at_raw_as(
        &self,
        blend: Blend,
        p: &Params,
        i: usize,
        theta: f64,
        attribute: &str,
        (base, round): (Value, f32),
        resolve: &dyn Fn(Stored) -> Value,
    ) -> Value {
        if !self.attributes.iter().any(|a| a == attribute) {
            return base;
        }
        let single = match (self.shape, base) {
            (Shape::Wave(_), Value::Level(_)) => true,
            (Shape::Path(_), _) | (Shape::Colour(ColourShape::HueShift), _) => false,
            (Shape::Wave(_), _) => false,
            _ => true,
        };
        if blend != Blend::Over && single && p.mode == Mode::Absolute {
            let size = if matches!(self.shape, Shape::Map(_)) {
                p.size
            } else {
                self.size_scaled(p, i).size
            };
            let q = Params {
                size,
                top: size,
                size_to: 1.0,
                ..*p
            };
            let zero = match base {
                Value::Level(_) => Value::Level(0.0),
                Value::Colour(_) => Value::Colour(TargetColour {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                }),
            };
            return match self.own(&q, i, theta, attribute, (zero, round), resolve) {
                Some(x) => blend.meet(base, x, size),
                None => base,
            };
        }
        self.own(p, i, theta, attribute, (base, round), resolve)
            .unwrap_or(base)
    }

    /// FX-76: the size runs from the entry's at the first position to `size_to` times it.
    fn size_scaled(&self, p: &Params, i: usize) -> Params {
        if p.size_to != 1.0 && self.count > 1 {
            let k = self.positions.get(i).copied().unwrap_or(0);
            let f = k as f32 / (self.count - 1) as f32;
            Params {
                size: p.size * (1.0 + (p.size_to - 1.0) * f),
                ..*p
            }
        } else {
            *p
        }
    }

    /// The entry's own value on `base` (FX-05); `None` when it does not act on the member now.
    fn own(
        &self,
        p: &Params,
        i: usize,
        theta: f64,
        attribute: &str,
        (base, round): (Value, f32),
        resolve: &dyn Fn(Stored) -> Value,
    ) -> Option<Value> {
        if let (Shape::Map(source), Some(map)) = (self.shape, &self.map) {
            return self.map_at(source, map, p, (i, theta), base);
        }
        let k = self.positions.get(i).copied().unwrap_or(0);
        let scaled = self.size_scaled(p, i);
        let p = &scaled;
        let t = if p.cycles > 0.0 {
            // FX-58: member starts after its delay, runs `cycles`, then rests at its base.
            let k = match p.direction {
                Direction::Backward => self.count.saturating_sub(1 + k),
                _ => k,
            };
            let e = theta - phase_offset(p.spread, k, self.count);
            if !(0.0..f64::from(p.cycles)).contains(&e) {
                return None;
            }
            member_theta(p.direction, e, p.phase, 0.0)
        } else {
            member_theta(
                p.direction,
                theta,
                p.phase,
                phase_offset(p.spread, k, self.count),
            )
        };
        if self.shape == Shape::Steps {
            return if self.recording {
                None
            } else {
                self.step_at(p, t, attribute, base, resolve)
            };
        }
        match (self.shape, base) {
            (Shape::Wave(w), Value::Level(b)) => Some(Value::Level(scalar(
                p.mode,
                b,
                p.size,
                p.top,
                wave(w, t, p.width, self.seed, k),
            ))),
            // ponytail: an Absolute path acts as Relative; absolute positions come with a need.
            (Shape::Path(shape), Value::Level(b)) => {
                let (x, y) = path_seeded(shape, t, self.seed, k);
                Some(Value::Level(if attribute == "Pan" {
                    b + p.size * x
                } else {
                    b + p.size * y * round
                }))
            }
            (Shape::Colour(shape), Value::Colour(b)) => Some(Value::Colour(match shape {
                ColourShape::Rainbow => colour_absolute(b, rainbow(t), p.size),
                ColourShape::ColourMix => colour_mix(&self.colours, t, p.crossfade)
                    .map_or(b, |m| colour_absolute(b, m, p.size)),
                ColourShape::Fire => colour_absolute(b, fire(noise(t, self.seed, k, 8)), p.size),
                ColourShape::Water => colour_absolute(b, water(noise(t, self.seed, k, 2)), p.size),
                ColourShape::HueShift => {
                    hue_shift(b, p.size * (wave(Wave::Sine, t, 0.5, 0, 0) - 0.5))
                }
            })),
            _ => None,
        }
    }
}

impl Blend {
    /// FX-91: `v` (the value below) met by `x` (the entry's output, scaled by `size`) per
    /// component; unclamped. Mixed kinds give `v`.
    fn meet(self, v: Value, x: Value, size: f32) -> Value {
        let f = |v: f32, x: f32| match self {
            Blend::Over => x,
            Blend::Add => v + x,
            Blend::Max => v.max(x),
            Blend::Multiply => v * (1.0 - size + x),
        };
        match (v, x) {
            (Value::Level(v), Value::Level(x)) => Value::Level(f(v, x)),
            (Value::Colour(v), Value::Colour(x)) => Value::Colour(TargetColour {
                r: f(v.r, x.r),
                g: f(v.g, x.g),
                b: f(v.b, x.b),
            }),
            _ => v,
        }
    }
}

/// FX-30: a built-in look. Looks are code, not stored; the entry is.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub name: &'static str,
    pub group: AttributeGroup,
    pub shape: Shape,
    /// The attribute a wave look drives; path and colour looks use the group's attributes.
    pub attribute: Option<&'static str>,
    pub params: Params,
    /// Square width is 100 % / N once the selection is known.
    pub width_one_per_position: bool,
    /// FX-88: a map look's repeat (1 for the rest).
    pub repeat: u8,
    /// FX-88: a map look's colours from the first member's base colour; `None` runs the base
    /// and its complement.
    pub colours: Option<fn(TargetColour) -> Vec<TargetColour>>,
}

const fn p(size: f32, bpm: f32, spread: f32, mode: Mode) -> Params {
    Params {
        size,
        bpm,
        spread,
        mode,
        ..Params::DEFAULT
    }
}

const fn look(
    name: &'static str,
    group: AttributeGroup,
    shape: Shape,
    attribute: Option<&'static str>,
    params: Params,
) -> Look {
    Look {
        name,
        group,
        shape,
        attribute,
        params,
        width_one_per_position: false,
        repeat: 1,
        colours: None,
    }
}

/// FX-88: a pixel look: a map over the members' places, colour output.
const fn pixel(
    name: &'static str,
    source: MapSource,
    params: Params,
    (repeat, colours): (u8, fn(TargetColour) -> Vec<TargetColour>),
) -> Look {
    Look {
        repeat,
        colours: Some(colours),
        ..look(name, C, Shape::Map(source), None, params)
    }
}

fn wipe_colours(_: TargetColour) -> Vec<TargetColour> {
    (0..6)
        .map(|k| TargetColour::from_hsv(k as f32 / 6.0, 1.0, 1.0))
        .collect()
}

fn ripple_colours(base: TargetColour) -> Vec<TargetColour> {
    vec![base, TargetColour::WHITE]
}

fn radar_colours(_: TargetColour) -> Vec<TargetColour> {
    vec![
        TargetColour::WHITE,
        TargetColour {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
    ]
}

fn plasma_colours(_: TargetColour) -> Vec<TargetColour> {
    let c = |r, g, b| TargetColour { r, g, b };
    vec![c(0.0, 0.0, 1.0), c(0.0, 1.0, 1.0), c(1.0, 0.0, 1.0)]
}

fn split_colours(base: TargetColour) -> Vec<TargetColour> {
    vec![base, hue_shift(base, 0.5)]
}

use AttributeGroup::{B, C, I, P};
use Mode::{Absolute as Abs, Relative as Rel};

/// FX-30: the gallery, in this order.
pub static LOOKS: &[Look] = &[
    Look {
        width_one_per_position: true,
        ..look(
            "Dimmer chase",
            I,
            Shape::Wave(Wave::Square),
            Some("Dimmer"),
            p(1.0, 120.0, 360.0, Abs),
        )
    },
    look(
        "Dimmer wave",
        I,
        Shape::Wave(Wave::Sine),
        Some("Dimmer"),
        p(1.0, 60.0, 360.0, Abs),
    ),
    look(
        "Breathe",
        I,
        Shape::Wave(Wave::Sine),
        Some("Dimmer"),
        p(0.5, 20.0, 0.0, Abs),
    ),
    look(
        "Sparkle",
        I,
        Shape::Wave(Wave::Random),
        Some("Dimmer"),
        p(1.0, 240.0, 360.0, Abs),
    ),
    look(
        "Comet",
        I,
        Shape::Wave(Wave::RampDown),
        Some("Dimmer"),
        p(1.0, 90.0, 360.0, Abs),
    ),
    look(
        "Circle",
        P,
        Shape::Path(Path::Circle),
        None,
        p(0.2, 20.0, 0.0, Rel),
    ),
    look(
        "Eight",
        P,
        Shape::Path(Path::Eight),
        None,
        p(0.25, 15.0, 0.0, Rel),
    ),
    look(
        "Fan sweep",
        P,
        Shape::Path(Path::LinePan),
        None,
        Params {
            wings: 2,
            ..p(0.3, 15.0, 180.0, Rel)
        },
    ),
    look(
        "Tilt wave",
        P,
        Shape::Path(Path::LineTilt),
        None,
        p(0.2, 20.0, 360.0, Rel),
    ),
    look(
        "Rainbow",
        C,
        Shape::Colour(ColourShape::Rainbow),
        None,
        p(1.0, 6.0, 0.0, Abs),
    ),
    look(
        "Rainbow wave",
        C,
        Shape::Colour(ColourShape::Rainbow),
        None,
        p(1.0, 6.0, 360.0, Abs),
    ),
    look(
        "Colour chase",
        C,
        Shape::Colour(ColourShape::ColourMix),
        None,
        p(1.0, 60.0, 360.0, Abs),
    ),
    look(
        "Colour fade",
        C,
        Shape::Colour(ColourShape::ColourMix),
        None,
        Params {
            crossfade: 1.0,
            ..p(1.0, 10.0, 0.0, Abs)
        },
    ),
    look(
        "Zoom pulse",
        B,
        Shape::Wave(Wave::Sine),
        Some("Zoom"),
        p(0.3, 30.0, 0.0, Rel),
    ),
    look(
        "Candle",
        I,
        Shape::Wave(Wave::Flicker),
        Some("Dimmer"),
        p(0.3, 30.0, 360.0, Abs),
    ),
    look(
        "Lightning",
        I,
        Shape::Wave(Wave::Lightning),
        Some("Dimmer"),
        p(1.0, 12.0, 360.0, Abs),
    ),
    look(
        "Strobe burst",
        I,
        Shape::Wave(Wave::Burst),
        Some("Dimmer"),
        Params {
            width: 0.25,
            ..p(1.0, 15.0, 0.0, Abs)
        },
    ),
    look(
        "Pulse chase",
        I,
        Shape::Wave(Wave::Pulse),
        Some("Dimmer"),
        Params {
            width: 0.3,
            ..p(1.0, 60.0, 360.0, Abs)
        },
    ),
    look(
        "Bounce",
        I,
        Shape::Wave(Wave::HalfSine),
        Some("Dimmer"),
        p(1.0, 60.0, 360.0, Abs),
    ),
    look(
        "Ballyhoo",
        P,
        Shape::Path(Path::Ballyhoo),
        None,
        p(0.4, 8.0, 90.0, Rel),
    ),
    look(
        "Spiral",
        P,
        Shape::Path(Path::Spiral),
        None,
        p(0.3, 6.0, 0.0, Rel),
    ),
    look(
        "Star",
        P,
        Shape::Path(Path::Star),
        None,
        p(0.25, 10.0, 0.0, Rel),
    ),
    look(
        "Random position",
        P,
        Shape::Path(Path::RandomPosition),
        None,
        p(0.4, 15.0, 360.0, Rel),
    ),
    look(
        "Fire",
        C,
        Shape::Colour(ColourShape::Fire),
        None,
        p(1.0, 30.0, 360.0, Abs),
    ),
    look(
        "Water",
        C,
        Shape::Colour(ColourShape::Water),
        None,
        p(1.0, 8.0, 360.0, Abs),
    ),
    look(
        "Two-colour bounce",
        C,
        Shape::Colour(ColourShape::ColourMix),
        None,
        Params {
            crossfade: 1.0,
            direction: Direction::Bounce,
            ..p(1.0, 20.0, 360.0, Abs)
        },
    ),
    // FX-88: the pixel looks close the gallery.
    pixel(
        "Rainbow wipe",
        MapSource::Linear,
        Params {
            crossfade: 1.0,
            ..p(1.0, 15.0, 0.0, Abs)
        },
        (1, wipe_colours),
    ),
    pixel(
        "Ripple",
        MapSource::Radial,
        p(1.0, 20.0, 0.0, Abs),
        (2, ripple_colours),
    ),
    pixel(
        "Radar",
        MapSource::Sweep,
        Params {
            crossfade: 0.3,
            ..p(1.0, 20.0, 0.0, Abs)
        },
        (1, radar_colours),
    ),
    pixel(
        "Plasma",
        MapSource::Noise,
        p(1.0, 6.0, 0.0, Abs),
        (1, plasma_colours),
    ),
    pixel(
        "Split",
        MapSource::Linear,
        p(1.0, 0.0, 0.0, Abs),
        (1, split_colours),
    ),
];
