//! CMDMXVIZ scene: the rig as bodies from the daemon's JSON (`specs/modules/visualiser.md`).
//!
//! Pure: no I/O, no renderer. The show-proof rules of CLAUDE.md apply. Plan coordinates: x to the
//! right as the audience sees it, y from the front edge to the back, z up, metres.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod art;
mod cells;
mod edit;
pub mod gdtf;
mod gobo;
mod gobo_beam;
mod handle;
mod head;
mod intensity;
mod net;
mod panel;
mod picture;
mod scatter;
mod shadow;
mod stage;
mod stagefile;
mod tools;
mod views;
mod wide;
mod window;
pub use art::{GoboArt, GoboNow};
pub use cells::{lay_cells, mix, CellLens, Layout, LensShape, Ray, Source};
use cmdmx_core::profile::Profile;
pub use edit::{
    drag_point, hang, pick, place_each, plane_point, Drag, Item, Moves, Selection, HANG_REACH,
    OWN_GRID,
};
pub use gdtf::Fixture3d;
pub use gobo::{
    gobo_number, gobo_slot, slot_does, stand_in, Gobo, Picture, SlotDoes, GOBO_MARGIN, GOBO_TEXELS,
    SHAKE_DEGREES, SHAKE_FAST, SHAKE_SLOW, STAND_INS, TURN_FAST, TURN_SLOW,
};
pub use gobo_beam::{
    gobo_light, gobo_place, gobo_pool_angles, gobo_steps, held_field, turned, GoboView, GOBO_BLUR,
};
pub use handle::{
    axis_point, grab, handle, move_label, ring_angle, target, turn_each, turn_label, Grip, Handle,
    Ring, Target, Turning, EDGE, HEIGHT_STEP, REACH, RING, TURN_STEP, TURN_STEPS,
};
pub use head::{aim, decode, decode_at, mover_lens, orient, Decoded, Head, Shutter, PIVOT};
pub use net::Network;
pub use panel::{landing, new_part, panel, typed, Panel, Row, Typed, ADDABLE, NOT_SHARED};
pub use scatter::{
    beam_fade, cone_span, haze_at, haze_noise, march_steps, phase, quality_key, scattering,
    unevenness, Cone, Quality, HAZE_DRIFT, HAZE_TEXELS, HAZE_TILE, HAZE_WRAP, MARCH_SIZE,
    MARCH_STEPS, REF_LENS, SCATTER, SCATTER_G, UNEVEN,
};
pub use shadow::{
    air_tubes, cut_air, cut_floor, let_through, pick as pick_cuts, Cut, CutList, Shadow, Tube,
    Tubes, CUT_BEAMS, CUT_TUBES, FLOOR_TUBES,
};
pub use stage::{
    haze_colour, haze_density, haze_key, haze_step, house_brightness, house_key, house_step,
    mesh_bounds, At, Hit, Part, Shape, Stage, HAZE_SHADE, HAZE_START, HAZE_WALL, HOUSE_FULL,
    HOUSE_START, HOUSE_STEP,
};
pub use stagefile::{stage_for_show, unreadable_name, Follow, Move};
pub use tools::{
    drag_zoom, drop_line, hint, model_at, place, placing, spot, tool_key, Nav, Placing, Pointer,
    Spot, Tool, ToolKey, Tools, PLACE_RANGE,
};
pub use views::{Frame, Rect, ViewLayout, ViewType, Views, VIEW_TYPES};
pub use wide::{
    beams_per_ray, fade_pieces, wide_factor, WIDE_BUDGET, WIDE_FROM, WIDE_MOST, WIDE_RATIO,
    WIDE_STEPS,
};
pub use window::{
    caption_at, fit, inspector, label, label_lift, numbers_key, numbers_shown, row_rank, row_shown,
    row_top, scroll, Action, Entry as SidebarEntry, Inspector, Line, RowLabel, RowShow, Section,
    ADD_LIST, CAPTION, LINE_CHARS, SIDEBAR, TOOLTIP_DELAY,
};

/// VIS-09: the colour of `rgb: null` (no colour attributes), 3200 K warm white (`#ffb87a`) as linear light.
pub const WARM_WHITE: [f32; 3] = [1.0, 0.477, 0.196];
/// VIS-08 / PLN-27: the cell pitch when the place does not give one.
pub const DEFAULT_PITCH: f32 = 0.1;
/// VIS-06: the space between two unplaced fixtures in the row.
pub const ROW_SPACING: f32 = 0.5;

/// VIS-07: the deck, `width` × `depth` metres, its top at z = 0; the room floor `height` below.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Deck {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
}

impl Default for Deck {
    fn default() -> Self {
        Deck {
            width: 8.0,
            depth: 6.0,
            height: 0.6,
        }
    }
}

impl Deck {
    /// VIS-07: the deck from `--deck <w>x<d>` and `--deck-height <m>`; `None` takes the default.
    /// Width or depth outside 1 … 100 or a height outside 0 … 5 is refused with a message that
    /// names the flag.
    pub fn from_flags(deck: Option<&str>, height: Option<&str>) -> Result<Deck, String> {
        let d = Deck::default();
        let (width, depth) = match deck {
            None => (d.width, d.depth),
            Some(s) => s
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
                .filter(|(w, h)| (1.0..=100.0).contains(w) && (1.0..=100.0).contains(h))
                .ok_or_else(|| format!("--deck: {s:?} is not <w>x<d> with both 1 ... 100 m"))?,
        };
        let height = match height {
            None => d.height,
            Some(s) => s
                .parse::<f32>()
                .ok()
                .filter(|h| (0.0..=5.0).contains(h))
                .ok_or_else(|| format!("--deck-height: {s:?} is not a number of 0 ... 5 m"))?,
        };
        Ok(Deck {
            width,
            depth,
            height,
        })
    }
}

impl Deck {
    /// VIS-11: the z a beam lands on at plan (x, y): the deck's top (0) inside or on its
    /// outline, the room floor (`-height`) outside it.
    pub fn landing_z(&self, x: f32, y: f32) -> f32 {
        if x.abs() <= self.width / 2.0 && (0.0..=self.depth).contains(&y) {
            0.0
        } else {
            -self.height
        }
    }

    /// VIS-23: how far from `from` along the unit vector `dir` a beam lands: on the deck's top
    /// when that point is inside its outline, else on the room floor; [`MAX_THROW`] when it
    /// meets neither.
    // ponytail: the deck's side faces are ignored; a beam grazing one lands on the floor behind it.
    pub fn throw(&self, from: [f32; 3], dir: [f32; 3]) -> f32 {
        let [x, y, z] = from;
        let dz = dir[2];
        if dz >= 0.0 {
            return MAX_THROW;
        }
        if z >= 0.0 {
            let t = -z / dz;
            if self.landing_z(x + t * dir[0], y + t * dir[1]) == 0.0 {
                return t.min(MAX_THROW);
            }
        }
        ((-self.height - z) / dz).clamp(0.0, MAX_THROW)
    }

    /// VIS-11: how far a beam from a lens at `at` runs straight down; never below 0.
    pub fn beam_length(&self, at: [f32; 3]) -> f32 {
        (at[2] - self.landing_z(at[0], at[1])).max(0.0)
    }
}

/// VIS-23: how far a beam runs when it meets neither deck nor floor (up, level), in metres.
pub const MAX_THROW: f32 = 30.0;

/// VIS-57: a GDTF beam whose field is not wider than its beam takes its softness from BeamType.
pub(crate) const SOFT_SPOT: f32 = 1.3;
pub(crate) const SOFT_PC: f32 = 1.8;
pub(crate) const SOFT_WASH: f32 = 2.0;
pub(crate) const SOFT_FRESNEL: f32 = 2.5;

/// PLN-19: what a fixture is, for its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mover,
    Wash,
    Bar,
    Dimmer,
    Other,
}

impl Kind {
    /// VIS-10: the full beam angle in degrees at rest aim (the bar's is per cell); tuned in the run.
    pub fn beam_angle(&self) -> f32 {
        match self {
            Kind::Mover => 15.0,
            Kind::Wash => 25.0,
            Kind::Bar => 10.0,
            Kind::Dimmer => 30.0,
            Kind::Other => 20.0,
        }
    }

    /// VIS-53: how much wider the field angle is than the beam angle; tuned in the run.
    pub fn softness(&self) -> f32 {
        match self {
            Kind::Mover => 1.3,
            Kind::Wash => 2.0,
            Kind::Dimmer => 2.5,
            Kind::Other => 1.5,
            Kind::Bar => 2.0,
        }
    }

    /// VIS-53: the full field angle (where the light is a tenth) for a beam angle; a zoom changes
    /// the beam, the softness stays.
    pub fn field_angle(&self, beam_deg: f32) -> f32 {
        beam_deg * self.softness()
    }

    /// VIS-36: the lens diameter in metres (a bar's is one cell without a pitch).
    pub fn lens(&self) -> f32 {
        match self {
            Kind::Mover => 0.12,
            Kind::Wash => 0.20,
            Kind::Dimmer => 0.15,
            Kind::Other => 0.10,
            Kind::Bar => 0.04,
        }
    }
}

/// VIS-36: the radius of a beam's pool at distance `d` from a lens `lens` wide, full angle `angle_deg`.
pub fn pool_radius(lens: f32, angle_deg: f32, d: f32) -> f32 {
    lens / 2.0 + d * (angle_deg.to_radians() / 2.0).tan()
}

/// VIS-36, FIX-55: the half angle (radians) of the pool at distance `d`, seen from the lens centre.
/// The spot sits at the lens, so nothing behind the lens is lit; its cone gives the pool's width.
pub fn pool_half_angle(lens: f32, angle_deg: f32, d: f32) -> f32 {
    let r = pool_radius(lens, angle_deg.clamp(0.5, 170.0), d.max(0.0));
    r.atan2(d.max(1e-3))
        .clamp(1e-3, std::f32::consts::FRAC_PI_2 - 0.01)
}

/// VIS-53: the cut-off angle is this much wider than the field angle; tuned in the run.
const CUT_OFF_FACTOR: f32 = 1.2;
/// The widest cut-off a cone or pool is drawn to (a full angle of 180° has no cone).
const MAX_CUT_OFF: f32 = 170.0;
/// VIS-54: the light at the beam angle and at the field angle (relative to the axis).
const AT_BEAM: f32 = 0.5;
const AT_FIELD: f32 = 0.1;
/// VIS-56: the beam angle whose pool keeps the pool's old power.
const POOL_REF_DEG: f32 = 25.0;

/// VIS-53: the full cut-off angle, where the light is gone; held below 180°.
pub fn cut_off(field_deg: f32) -> f32 {
    (field_deg * CUT_OFF_FACTOR).min(MAX_CUT_OFF)
}

/// VIS-54: the four knots `(x, y, slope)` of the falloff curve, `x` in degrees off the axis: 1 on
/// the axis, a half at half the beam angle, a tenth at half the field angle, none at half the
/// cut-off. Fritsch-Butland slopes, flat at both ends. The beam shader gets them in its uniform.
pub fn falloff_knots(beam_deg: f32, field_deg: f32) -> [[f32; 3]; 4] {
    // The field is held where its cut-off reaches `MAX_CUT_OFF`, so the curve is gone exactly where
    // `cut_off` ends the cone and the pool (review of #489).
    let widest = MAX_CUT_OFF / CUT_OFF_FACTOR;
    let b = beam_deg.clamp(0.01, widest - 0.02);
    let f = field_deg.clamp(b + 0.01, widest);
    let c = cut_off(f);
    let (x, y) = (
        [0.0, b / 2.0, f / 2.0, c / 2.0],
        [1.0, AT_BEAM, AT_FIELD, 0.0],
    );
    let slope = |a: usize, b: usize| {
        let at = |v: [f32; 4], i: usize| v.get(i).copied().unwrap_or(0.0);
        (at(y, b) - at(y, a)) / (at(x, b) - at(x, a))
    };
    let harmonic = |p: f32, q: f32| 2.0 * p * q / (p + q);
    let (d0, d1, d2) = (slope(0, 1), slope(1, 2), slope(2, 3));
    [
        [x[0], y[0], 0.0],
        [x[1], y[1], harmonic(d0, d1)],
        [x[2], y[2], harmonic(d1, d2)],
        [x[3], y[3], 0.0],
    ]
}

/// VIS-54: the light (1 on the axis) at `off_deg` off the axis: a half at half the beam angle, a
/// tenth at half the field angle, none from half the cut-off on. A monotone cubic Hermite curve
/// through `falloff_knots`: smooth, never rising.
pub fn falloff(off_deg: f32, beam_deg: f32, field_deg: f32) -> f32 {
    let knots = falloff_knots(beam_deg, field_deg);
    let off = off_deg.abs();
    let Some([p, q]) = knots.windows(2).find_map(|w| match w {
        [p, q] if off < q[0] => Some([*p, *q]),
        _ => None,
    }) else {
        return 0.0;
    };
    let ([x0, y0, m0], [x1, y1, m1]) = (p, q);
    let h = x1 - x0;
    let t = ((off - x0) / h).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    ((2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * h * m0
        + (-2.0 * t3 + 3.0 * t2) * y1
        + (t3 - t2) * h * m1)
        .clamp(0.0, 1.0)
}

/// VIS-56: Bevy's inner and outer cone angles (radians) for a pool at distance `d`. The outer one
/// reaches the cut-off's pool. Bevy 0.20 (`bevy_pbr` `pbr_lighting.wesl` `spot_light`, scale and
/// offset in `render/light.rs`) lights `a^2` with `a = saturate((cos phi - cos o) / (cos i - cos o))`;
/// the inner one makes `a^2` a half at the beam angle's pool. A soft beam cannot reach that, so
/// its inner angle is 0, the softest pool Bevy can draw.
pub fn pool_angles(lens: f32, beam_deg: f32, field_deg: f32, d: f32) -> (f32, f32) {
    let outer = pool_half_angle(lens, cut_off(field_deg), d);
    (pool_inner(lens, beam_deg, d, outer), outer)
}

/// VIS-36, VIS-100: the inner angle for a pool with outer angle `outer`.
pub(crate) fn pool_inner(lens: f32, beam_deg: f32, d: f32, outer: f32) -> f32 {
    let (cos_o, cos_phi) = (outer.cos(), pool_half_angle(lens, beam_deg, d).cos());
    let cos_i = cos_o + (cos_phi - cos_o) / AT_BEAM.sqrt();
    if cos_i >= 1.0 {
        0.0
    } else {
        cos_i.acos()
    }
}

/// VIS-56: a pool's power against a 25° beam's: the solid angle of that cone over its own, so
/// a wider beam spreads the same light thinner.
pub fn pool_power(beam_deg: f32) -> f32 {
    let omega = |deg: f32| 1.0 - (deg.to_radians() / 2.0).cos();
    omega(POOL_REF_DEG) / omega(beam_deg.clamp(0.5, 170.0))
}

/// VIS-56, FIX-98: the range of a pool's light and the power that goes with it. `near` is the
/// nearest place of the pool to the lamp, `len` the distance to its middle and `far` the farthest
/// place, all in m. Bevy fades a light out towards its range, so the range reaches past `far` (a
/// slanted pool must not lose its far side) and the power makes the nearest place as bright as it
/// is with a range of `len` + 1. `far` counts up to 3 × `len`, so the range stops at 4.2 × `len`:
/// the far edge of an almost level beam may never land.
pub fn pool_reach(near: f32, len: f32, far: f32) -> (f32, f32) {
    let near = near.min(len);
    let lit = |range: f32| (1.0 - (near / range).powi(4)).powi(2);
    let range = (1.4 * far.clamp(len, 3.0 * len)).max(len + 1.0);
    (range, lit(len + 1.0) / lit(range).max(1e-6))
}

/// VIS-36, FIX-45: `n` edge rays (start on the lens ring, end on the plane through
/// `from + t * dir` with unit `normal`) of a beam along the unit `dir`.
pub fn beam_edges(
    from: [f32; 3],
    dir: [f32; 3],
    lens: f32,
    angle_deg: f32,
    t: f32,
    normal: [f32; 3],
    n: usize,
) -> Vec<([f32; 3], [f32; 3])> {
    let dot = |[a, b, c]: [f32; 3], [x, y, z]: [f32; 3]| a * x + b * y + c * z;
    let cross =
        |[a, b, c]: [f32; 3], [x, y, z]: [f32; 3]| [b * z - c * y, c * x - a * z, a * y - b * x];
    // a + k * b
    let mad = |[a, b, c]: [f32; 3], k: f32, [x, y, z]: [f32; 3]| [a + k * x, b + k * y, c + k * z];
    let unit = |a: [f32; 3]| {
        let l = dot(a, a).sqrt();
        if l > 0.0 {
            mad([0.0; 3], 1.0 / l, a)
        } else {
            a
        }
    };
    let [_, _, dz] = dir;
    let helper = if dz.abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u1 = unit(cross(dir, helper));
    let u2 = cross(dir, u1);
    let tan = (angle_deg.to_radians() / 2.0).tan();
    let centre = mad(from, t, dir);
    (0..n)
        .map(|i| {
            let (s, c) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
            let u = mad(mad([0.0; 3], c, u1), s, u2);
            let start = mad(from, lens / 2.0, u);
            let ray = unit(mad(dir, tan, u));
            let denom = dot(ray, normal);
            let along = dot(mad(centre, -1.0, start), normal) / denom;
            let d = if denom.abs() > 1e-4 && along.is_finite() && along >= 0.0 {
                along.min(MAX_THROW * 2.0)
            } else {
                t
            };
            (start, mad(start, d, ray))
        })
        .collect()
}

/// VIS-81: a lit lens's brightness on axis at full, as a linear factor on its light's colour; past 1 it
/// shines past white so it blooms. Tuned in the run.
pub const LENS_GLOW: f32 = 6.0;
/// VIS-81: the share of the glow left seen from the side (90° off the axis); one constant for how much
/// facing matters. Tuned in the run.
pub const LENS_SIDE: f32 = 0.15;
/// VIS-81: the camera's bloom intensity. Tuned in the run.
pub const BLOOM: f32 = 0.15;

/// VIS-81: a lens's linear brightness factor on its light's colour. `i` is the intensity 0..1 (at or
/// below 0 is unlit); `facing` the cosine between the lens's beam and the way to the camera, clamped to
/// 0..1 (from behind counts as the side).
pub fn lens_glow(i: f32, facing: f32) -> f32 {
    if i <= 0.0 {
        return 0.0;
    }
    i * LENS_GLOW * (LENS_SIDE + (1.0 - LENS_SIDE) * facing.clamp(0.0, 1.0))
}

/// VIS-94: the lift's power; tuned in the run.
const LIFT_POWER: f32 = 0.35;

/// VIS-94: what beam and pool are multiplied by so a saturated colour reads as bright as the eye sees
/// it: `(largest channel / luminance)^LIFT_POWER` of the linear colour; 1 for black.
pub fn lift(linear: [f32; 3]) -> f32 {
    let [r, g, b] = linear;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if y <= 0.0 {
        return 1.0;
    }
    (r.max(g).max(b) / y).powf(LIFT_POWER)
}

/// VIS-09: a body's or cell's light state from IPC-58.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Light {
    pub i: f32,
    /// The colour shown; `rgb: null` on the wire is [`WARM_WHITE`].
    pub rgb: [f32; 3],
}

impl Light {
    pub const DARK: Light = Light {
        i: 0.0,
        rgb: WARM_WHITE,
    };

    /// VIS-92: the light of lens, beam and pool: `rgb` scaled by `i`. CMDMX's colours are linear already.
    pub fn beam(&self) -> [f32; 3] {
        self.rgb.map(|c| c * self.i)
    }

    /// No beam and a dark lens at `i = 0`.
    pub fn is_lit(&self) -> bool {
        self.i > 0.0
    }
}

/// VIS-08: one emitter of a fixture with cells.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cell {
    pub at: [f32; 3],
    pub light: Light,
    /// VIS-16: decoded from the DMX; `None` until it is.
    pub head: Option<Head>,
}

impl Cell {
    /// VIS-23: the light at time `t` (seconds): dark while a strobe is in its dark part.
    pub fn light_at(&self, t: f64) -> Light {
        flash(self.light, self.head, t)
    }
}

fn flash(light: Light, head: Option<Head>, t: f64) -> Light {
    match head {
        Some(h) if !h.shutter.lit(t) => Light { i: 0.0, ..light },
        _ => light,
    }
}

/// VIS-05: one patched, unparked fixture.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Body {
    pub id: u32,
    pub number: u32,
    /// The fixture's name in CMDMX (VIS-40); empty when it has none.
    pub name: String,
    pub kind: Kind,
    /// False for a fixture in the unplaced row (VIS-06), which carries its number as a label.
    pub placed: bool,
    /// Its place, or its spot in the row.
    pub at: [f32; 3],
    /// Degrees, as PLN-01 (0 in the row).
    pub rot: f32,
    /// Degrees, PLN-33 (0 in the row).
    pub tilt: f32,
    pub roll: f32,
    pub light: Light,
    /// VIS-16: decoded from the DMX; `None` until it is.
    pub head: Option<Head>,
    /// What VIS-15 asks the daemon for and VIS-16 decodes with.
    pub profile: String,
    pub mode: Option<String>,
    pub universe: u16,
    pub address: u16,
    /// One per cell in cell order; empty without cells.
    pub cells: Vec<Cell>,
}

impl Body {
    /// VIS-36: a cell's lens is as wide as the cells are apart.
    pub fn cell_lens(&self) -> f32 {
        match (self.cells.first(), self.cells.get(1)) {
            (Some(p), Some(q)) => {
                let ([a, b, c], [x, y, z]) = (p.at, q.at);
                ((a - x).powi(2) + (b - y).powi(2) + (c - z).powi(2)).sqrt()
            }
            _ => Kind::Bar.lens(),
        }
    }

    /// VIS-23: the light at time `t` (seconds): dark while a strobe is in its dark part.
    pub fn light_at(&self, t: f64) -> Light {
        flash(self.light, self.head, t)
    }
}

/// VIS-04: a kind of bad input, skipped and logged once per kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fault {
    /// Not JSON, or not an object with a `type`.
    Unreadable,
    /// A field of the wrong type, or a missing one.
    WrongType,
    /// An output entry for a fixture or cell the scene does not have.
    UnknownId,
}

/// What [`Scene::apply`] did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Applied {
    pub changed: bool,
    pub faults: Vec<Fault>,
}

/// The stage and one body per patched, unparked fixture, in number order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    pub deck: Deck,
    pub bodies: Vec<Body>,
    /// VIS-15: the profiles the daemon has answered, by key, and the keys already asked.
    #[serde(skip)]
    profiles: BTreeMap<String, Profile>,
    #[serde(skip)]
    asked: BTreeSet<String>,
    /// VIS-21: the last frame of each DMX line, as the daemon sent it.
    #[serde(skip)]
    lines: BTreeMap<u16, Vec<u8>>,
    /// VIS-38: the show's `plan_grid`, when the daemon has sent one.
    #[serde(skip)]
    grid: Option<f32>,
    /// VIS-46: the GDTF file of each profile (`None`: the kind's body), the keys already asked,
    /// the paths not yet handed out, and each file's parse by key (an error is a note).
    #[serde(skip)]
    gdtf_paths: BTreeMap<String, Option<String>>,
    #[serde(skip)]
    gdtf_asked: BTreeSet<String>,
    #[serde(skip)]
    gdtf_handed: BTreeSet<String>,
    #[serde(skip)]
    gdtf_files: BTreeMap<String, Result<Arc<[u8]>, String>>,
    #[serde(skip)]
    gdtf_bodies: BTreeMap<(String, Option<String>), Result<Arc<Fixture3d>, String>>,
    /// VIS-98: what each profile and mode's GDTF wheels name: (channel, from byte, picture file).
    /// VIS-20: and the strobe ranges named by a number only.
    #[serde(skip)]
    gdtf_gobos: BTreeMap<(String, Option<String>), gdtf::Gobos>,
    /// VIS-98: the QLC+ file of each profile, read as a profile (an error is a note), and the keys
    /// handed out to be read.
    #[serde(skip)]
    qlc_files: BTreeMap<String, Result<Arc<Profile>, String>>,
    #[serde(skip)]
    qlc_handed: BTreeSet<String>,
    /// VIS-98: every gobo picture read by name (the QLC+ set's, a GDTF file's as `gdtf:<profile>:<file>`),
    /// and the QLC+ names handed out to be read.
    #[serde(skip)]
    pictures: BTreeMap<String, Result<Arc<Picture>, String>>,
    #[serde(skip)]
    pictures_handed: BTreeSet<String>,
    /// VIS-98: a profile or a file came in since [`Scene::art_is_new`] was last asked.
    #[serde(skip)]
    art_new: bool,
}

impl Scene {
    pub fn new(deck: Deck) -> Scene {
        Scene {
            deck,
            bodies: Vec::new(),
            profiles: BTreeMap::new(),
            asked: BTreeSet::new(),
            lines: BTreeMap::new(),
            grid: None,
            gdtf_paths: BTreeMap::new(),
            gdtf_asked: BTreeSet::new(),
            gdtf_handed: BTreeSet::new(),
            gdtf_files: BTreeMap::new(),
            gdtf_bodies: BTreeMap::new(),
            gdtf_gobos: BTreeMap::new(),
            qlc_files: BTreeMap::new(),
            qlc_handed: BTreeSet::new(),
            pictures: BTreeMap::new(),
            pictures_handed: BTreeSet::new(),
            art_new: false,
        }
    }

    /// VIS-38: the grid a move snaps to: the show's `plan_grid`, else [`OWN_GRID`].
    pub fn grid(&self) -> f32 {
        self.grid.unwrap_or(OWN_GRID)
    }

    /// VIS-38: draws a move before it is made: each body at its new place, its cells with it.
    /// It counts as placed, so [`Scene::set_stage`] leaves it be. Unknown ids are skipped.
    pub fn preview(&mut self, places: &[(u32, [f32; 3])]) {
        for &(id, at) in places {
            let Some(b) = self.bodies.iter_mut().find(|b| b.id == id) else {
                continue;
            };
            let ([x, y, z], [bx, by, bz]) = (at, b.at);
            let d = [x - bx, y - by, z - bz];
            b.at = at;
            b.placed = true;
            for c in &mut b.cells {
                let [cx, cy, cz] = c.at;
                c.at = [cx + d[0], cy + d[1], cz + d[2]];
            }
        }
    }

    /// VIS-50: draws a turn before it is made: each body turned about its place, its cells laid
    /// along the new left-to-right axis as `build` does. Unknown ids are skipped.
    pub fn preview_turns(&mut self, turns: &[(u32, [f32; 3])]) {
        for &(id, [rot, tilt, roll]) in turns {
            let Some(b) = self.bodies.iter_mut().find(|b| b.id == id) else {
                continue;
            };
            let pitch = match (b.cells.first(), b.cells.get(1)) {
                (Some(p), Some(q)) => {
                    let d = |a: f32, b: f32| (a - b).powi(2);
                    (d(p.at[0], q.at[0]) + d(p.at[1], q.at[1]) + d(p.at[2], q.at[2])).sqrt()
                }
                _ => DEFAULT_PITCH,
            };
            (b.rot, b.tilt, b.roll, b.placed) = (rot, tilt, roll, true);
            let axis = orient(rot, tilt, roll, [1.0, 0.0, 0.0]);
            let n = b.cells.len() as f32;
            for (k, c) in b.cells.iter_mut().enumerate() {
                let off = (k as f32 - (n - 1.0) / 2.0) * pitch;
                c.at = [
                    b.at[0] + off * axis[0],
                    b.at[1] + off * axis[1],
                    b.at[2] + off * axis[2],
                ];
            }
        }
    }

    /// VIS-30: a new deck (the stage's): the unplaced row moves to where `build` would put it.
    pub fn set_deck(&mut self, deck: Deck) {
        self.set_row(deck, None);
    }

    /// VIS-30: the stage's deck, and the unplaced row 1 m in front of the deepest Room's back
    /// wall when it has a Room (so it is inside), else as [`Scene::set_deck`].
    pub fn set_stage(&mut self, stage: &Stage) {
        self.set_row(stage.deck(), stage.room_back().map(|y| y - 1.0));
    }

    /// Moves the unplaced row to `row_y`, or by default 1 m behind the deepest placed fixture or deck.
    fn set_row(&mut self, deck: Deck, row_y: Option<f32>) {
        self.deck = deck;
        let deepest =
            (self.bodies.iter().filter(|b| b.placed)).fold(deck.depth, |m, b| m.max(b.at[1]));
        let row_y = row_y.unwrap_or(deepest + 1.0);
        for b in self.bodies.iter_mut().filter(|b| !b.placed) {
            let d = [0.0, row_y - b.at[1], -deck.height - b.at[2]];
            b.at = [b.at[0], b.at[1] + d[1], b.at[2] + d[2]];
            for c in &mut b.cells {
                c.at = [c.at[0], c.at[1] + d[1], c.at[2] + d[2]];
            }
        }
    }

    /// VIS-15: a `patch.profile` query (IPC-37) for each profile a body uses that was not asked yet.
    pub fn queries(&mut self) -> Vec<String> {
        let keys: BTreeSet<&String> = (self.bodies.iter())
            .map(|b| &b.profile)
            .filter(|k| !k.is_empty())
            .collect();
        let new: Vec<String> = keys
            .into_iter()
            .filter(|k| !self.asked.contains(*k))
            .cloned()
            .collect();
        self.asked.extend(new.iter().cloned());
        let files: Vec<String> = (self.bodies.iter())
            .map(|b| b.profile.clone())
            .filter(|k| !k.is_empty() && self.gdtf_asked.insert(k.clone()))
            .collect();
        let ask = |cmd: &str, k: &String| {
            serde_json::json!({"v": 1, "cmd": cmd, "profile": k}).to_string()
        };
        let mut out: Vec<String> = new.iter().map(|k| ask("patch.profile", k)).collect();
        out.extend(files.iter().map(|k| ask("library.gdtf", k)));
        out
    }

    /// VIS-46: the (profile, path) pairs of GDTF files to read, each handed out once.
    pub fn gdtf_wanted(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (k, p) in &self.gdtf_paths {
            if let (Some(p), true) = (p, self.gdtf_handed.insert(k.clone())) {
                out.push((k.clone(), p.clone()));
            }
        }
        out
    }

    /// VIS-46: the bytes of a profile's GDTF file, or why they could not be read.
    pub fn set_gdtf(&mut self, profile: &str, bytes: Result<Vec<u8>, String>) {
        self.gdtf_files
            .insert(profile.to_string(), bytes.map(Arc::from));
        self.drop_gdtf(profile);
        self.art_changed();
    }

    /// VIS-46: the GDTF body of body `id`, for its profile and mode, once the file is read.
    pub fn fixture3d(&self, id: u32) -> Option<&Fixture3d> {
        self.gdtf_body(self.body(id)?)
            .and_then(|r| r.as_ref().ok())
            .map(|a| &**a)
    }

    /// The parse of a body's GDTF; `None` until the file's bytes are in. Parsed lazily, once per
    /// profile and mode (a `RefCell`-free cache: see [`Scene::parse_gdtf`]).
    fn gdtf_body(&self, b: &Body) -> Option<&Result<Arc<Fixture3d>, String>> {
        self.gdtf_bodies.get(&(b.profile.clone(), b.mode.clone()))
    }

    /// Parses the files read for the bodies' modes into the cache.
    fn parse_gdtf(&mut self) {
        let keys: BTreeSet<(String, Option<String>)> = (self.bodies.iter())
            .map(|b| (b.profile.clone(), b.mode.clone()))
            .collect();
        for key in keys {
            if self.gdtf_bodies.contains_key(&key) {
                continue;
            }
            if let Some(Ok(bytes)) = self.gdtf_files.get(&key.0).cloned() {
                let body = gdtf::read(&bytes, key.1.as_deref()).map(Arc::new);
                self.read_gobos(&key, &bytes);
                self.gdtf_bodies.insert(key, body);
            }
        }
    }

    /// VIS-46: one line for each profile whose GDTF file could not be read.
    pub fn notes(&self) -> Vec<String> {
        let mut bad: BTreeMap<&String, &String> = BTreeMap::new();
        for ((k, _), r) in &self.gdtf_bodies {
            if let Err(e) = r {
                bad.insert(k, e);
            }
        }
        for (k, r) in &self.gdtf_files {
            if let Err(e) = r {
                bad.insert(k, e);
            }
        }
        let mut out: Vec<String> = (bad.iter())
            .map(|(k, e)| format!("GDTF of {k} unreadable ({e}): drawn by kind"))
            .collect();
        out.extend(self.art_notes());
        out
    }

    /// VIS-16: the head state of body `id` on `line`; `None` until its profile is in.
    pub fn decode(&self, id: u32, line: &[u8]) -> Option<Decoded> {
        let b = self.body(id)?;
        let mode = self.profiles.get(&b.profile)?.mode(b.mode.as_deref())?;
        let rest = self.fixture3d(id).and_then(|f| Some(f.beam()?.beam_angle));
        Some(head::decode_at(mode, b.address, line, rest))
    }

    /// VIS-21: the DMX of `line` (a short frame reads 0 past its end): decodes every body on it.
    /// True when the frame differs from the last one and a body is on the line.
    pub fn set_line(&mut self, line: u16, dmx: &[u8]) -> bool {
        let dmx = dmx.get(..512).unwrap_or(dmx);
        let same = self.lines.get(&line).is_some_and(|l| l == dmx);
        self.lines.insert(line, dmx.to_vec());
        self.redecode(Some(line));
        !same && self.bodies.iter().any(|b| b.universe == line)
    }

    /// VIS-22: replaces the bodies and profiles with the patch, places and profiles of a CMDMX show
    /// (read only), as a snapshot and its profile answers would; the line frames held stay. A show
    /// that does not parse is refused with a message and changes nothing.
    pub fn load_show(&mut self, json: &str) -> Result<(), String> {
        let (show, _) = cmdmx_core::show::Show::from_json(json).map_err(|e| e.to_string())?;
        let fixtures: Vec<Value> = (show.patch.fixtures.iter())
            .filter(|f| !f.is_zone())
            .map(|f| {
                let mode = show
                    .profiles
                    .get(&f.profile)
                    .and_then(|p| p.mode(f.mode.as_deref()));
                serde_json::json!({
                    "id": f.id, "number": f.number, "name": f.name, "parked": f.parked, "profile": f.profile,
                    "mode": f.mode, "universe": f.universe, "address": f.address, "place": f.place,
                    "kind": mode.map_or(cmdmx_core::profile::FixtureKind::Other, |m| m.kind()), "cells": mode.map_or(0, |m| m.cells.len()),
                })
            })
            .collect();
        self.apply(&serde_json::json!({"type": "snapshot", "fixtures": fixtures}).to_string());
        for (key, profile) in &show.profiles {
            let answer = serde_json::json!({"type": "patch.profile", "profile_key": key, "profile": profile});
            self.apply(&answer.to_string());
        }
        Ok(())
    }

    /// VIS-45: the patch, places and profiles of an MVR (another program's, or CMDMX's export), as
    /// `load_show` takes a show's. Returns one line for each fixture left out because it clashes
    /// (an overlapping address, a number taken). VIS-46: the GDTF files in the MVR give the bodies.
    /// A file that is no MVR is an error and nothing changes.
    pub fn load_mvr(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        use cmdmx_core::mvr::{self, Request};
        let mvr = mvr::read(bytes).map_err(|e| e.to_string())?;
        let mut req = Request::default();
        let sources = mvr::sources(&mvr, &req, |_, _| None);
        let mut engine = cmdmx_core::engine::Engine::new(cmdmx_core::engine::Settings::default());
        let plan = (engine.import_mvr(&mvr, &sources, &req, true)).map_err(|e| e.to_string())?;
        let mut left_out = Vec::new();
        for f in plan.fixtures.iter().filter(|f| f.clash.is_some()) {
            left_out.push(format!(
                "{}: {}",
                f.name,
                f.clash.clone().unwrap_or_default()
            ));
            req.skip.insert(f.uuid.clone());
        }
        engine
            .import_mvr(&mvr, &sources, &req, false)
            .map_err(|e| e.to_string())?;
        let meta = cmdmx_core::show::Meta {
            name: String::new(),
            created: String::new(),
            modified: String::new(),
            app_version: String::new(),
        };
        self.load_show(&engine.to_show(meta).to_json())?;
        for (spec, source) in &sources {
            if let (Ok(source), Some(file)) = (source, mvr.files.get(spec)) {
                self.set_gdtf(&source.key, Ok(file.clone()));
            }
        }
        Ok(left_out)
    }

    /// Decodes the bodies on `only` (all when `None`) from the lines held, where their profile is in.
    fn redecode(&mut self, only: Option<u16>) {
        self.parse_gdtf();
        let found: Vec<(usize, Decoded)> = (self.bodies.iter().enumerate())
            .filter(|(_, b)| only.is_none_or(|l| b.universe == l))
            .filter_map(|(i, b)| Some((i, self.decode(b.id, self.lines.get(&b.universe)?)?)))
            .collect();
        for (i, d) in found {
            let Some(b) = self.bodies.get_mut(i) else {
                continue;
            };
            b.head = Some(d.head);
            b.light = lit(&d.head);
            for (c, h) in b.cells.iter_mut().zip(d.cells) {
                c.head = Some(h);
                c.light = lit(&h);
            }
        }
    }

    /// One text message from the daemon: a `snapshot` replaces the scene whole, a `fixtures`
    /// delta replaces the bodies (keeping each id's light), an `output` delta sets light states.
    /// Other types are ignored. Bad input is skipped and reported in `faults`.
    pub fn apply(&mut self, text: &str) -> Applied {
        let mut out = Applied::default();
        let msg = match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(m)) => m,
            _ => return unreadable(out),
        };
        let Some(Value::String(kind)) = msg.get("type") else {
            return unreadable(out);
        };
        match kind.as_str() {
            "snapshot" | "fixtures" => {
                let list = msg
                    .get("fixtures")
                    .and_then(|v| Vec::<Wire>::deserialize(v).ok());
                let Some(list) = list else {
                    out.faults.push(Fault::WrongType);
                    return out;
                };
                let old = if kind == "snapshot" {
                    Vec::new()
                } else {
                    std::mem::take(&mut self.bodies)
                };
                if kind == "snapshot" {
                    self.asked.clear();
                    self.gdtf_asked.clear();
                    self.profiles.clear();
                    self.qlc_files.clear();
                    self.qlc_handed.clear();
                    self.grid = (msg.get("plan_settings"))
                        .and_then(|p| p.get("plan_grid")?.as_f64())
                        .map(|g| g as f32)
                        .filter(|g| *g > 0.0);
                }
                self.bodies = build(&self.deck, list, &old);
                // A changed profile or mode is asked again; a fixture that only moved is not.
                for b in &self.bodies {
                    let same = |o: &Body| o.profile == b.profile && o.mode == b.mode;
                    if old.iter().any(|o| o.id == b.id && !same(o)) {
                        self.asked.remove(&b.profile);
                        self.gdtf_asked.remove(&b.profile);
                    }
                }
                out.changed = true;
                self.art_changed();
                if let (true, Some(v)) = (kind == "snapshot", msg.get("output")) {
                    self.set_output(v, &mut out);
                }
            }
            "plan_settings" => {
                match (msg.get("plan_grid").and_then(Value::as_f64)).filter(|g| *g > 0.0) {
                    Some(g) => {
                        out.changed = self.grid != Some(g as f32);
                        self.grid = Some(g as f32);
                    }
                    None => out.faults.push(Fault::WrongType),
                }
            }
            "output" => match msg.get("fixtures") {
                Some(v) => self.set_output(v, &mut out),
                None => out.faults.push(Fault::WrongType),
            },
            "output_dmx" => {
                let line =
                    (msg.get("line").and_then(Value::as_u64)).and_then(|l| u16::try_from(l).ok());
                let dmx = msg
                    .get("channels")
                    .and_then(|v| Vec::<u8>::deserialize(v).ok());
                match (line, dmx) {
                    (Some(l), Some(d)) => out.changed = self.set_line(l, &d),
                    _ => out.faults.push(Fault::WrongType),
                }
            }
            "patch.profile" => {
                let key = msg.get("profile_key").and_then(Value::as_str);
                let profile = msg
                    .get("profile")
                    .and_then(|v| Profile::deserialize(v).ok());
                match (key, profile) {
                    (Some(k), Some(p)) => {
                        self.profiles.insert(k.to_string(), p);
                        self.qlc_files.remove(k);
                        self.qlc_handed.remove(k);
                        self.art_changed();
                        out.changed = true;
                    }
                    _ => out.faults.push(Fault::WrongType),
                }
            }
            "library.gdtf" => {
                let key = msg.get("profile").and_then(Value::as_str);
                let path = match msg.get("path") {
                    Some(Value::String(p)) => Some(Some(p.clone())),
                    Some(Value::Null) => Some(None),
                    _ => None,
                };
                match (key, path) {
                    (Some(k), Some(p)) => {
                        // Each answer counts: what was read before goes, a path is read anew.
                        self.gdtf_handed.remove(k);
                        self.gdtf_files.remove(k);
                        self.drop_gdtf(k);
                        self.gdtf_paths.insert(k.to_string(), p);
                        self.art_changed();
                        out.changed = true;
                    }
                    _ => out.faults.push(Fault::WrongType),
                }
            }
            _ => {}
        }
        out
    }

    /// IPC-58 entries: each good one applies, each bad one is skipped with its fault.
    fn set_output(&mut self, entries: &Value, out: &mut Applied) {
        let Value::Array(entries) = entries else {
            out.faults.push(Fault::WrongType);
            return;
        };
        for e in entries {
            match self.set_light(e) {
                Ok(changed) => out.changed |= changed,
                Err(f) => out.faults.push(f),
            }
        }
    }

    /// Whether the entry changed anything: a decoded body or cell takes its light from the DMX.
    fn set_light(&mut self, entry: &Value) -> Result<bool, Fault> {
        let e = Entry::deserialize(entry).map_err(|_| Fault::WrongType)?;
        let (id, cell) = match &e.id {
            Value::Number(n) => (n.as_u64().ok_or(Fault::WrongType)?, None),
            Value::String(s) => {
                let (id, n) = s.split_once('.').ok_or(Fault::WrongType)?;
                let n = n.parse::<u32>().map_err(|_| Fault::WrongType)?;
                (id.parse().map_err(|_| Fault::WrongType)?, Some(n))
            }
            _ => return Err(Fault::WrongType),
        };
        let light = Light {
            i: e.i,
            rgb: e.rgb.unwrap_or(WARM_WHITE),
        };
        let body =
            (self.bodies.iter_mut().find(|b| u64::from(b.id) == id)).ok_or(Fault::UnknownId)?;
        let (slot, decoded) = match cell {
            None => (&mut body.light, body.head.is_some()),
            Some(n) => {
                let k = n.checked_sub(1).ok_or(Fault::UnknownId)?;
                let c = body.cells.get_mut(k as usize).ok_or(Fault::UnknownId)?;
                (&mut c.light, c.head.is_some())
            }
        };
        let changed = !decoded && *slot != light;
        if changed {
            *slot = light;
        }
        Ok(changed)
    }

    pub fn body(&self, id: u32) -> Option<&Body> {
        self.bodies.iter().find(|b| b.id == id)
    }
}

fn lit(h: &Head) -> Light {
    Light { i: h.i, rgb: h.rgb }
}

fn unreadable(mut out: Applied) -> Applied {
    out.faults.push(Fault::Unreadable);
    out
}

#[derive(Deserialize)]
struct Wire {
    id: u32,
    number: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    cells: u32,
    #[serde(default)]
    parked: bool,
    #[serde(default)]
    profile: String,
    mode: Option<String>,
    #[serde(default)]
    universe: u16,
    #[serde(default)]
    address: u16,
    place: Option<WirePlace>,
}

#[derive(Deserialize)]
struct WirePlace {
    x: f32,
    y: f32,
    z: f32,
    #[serde(default)]
    rot: f32,
    #[serde(default)]
    tilt: f32,
    #[serde(default)]
    roll: f32,
    cell_pitch: Option<f32>,
}

#[derive(Deserialize)]
struct Entry {
    id: Value,
    i: f32,
    rgb: Option<[f32; 3]>,
}

/// One body per unparked fixture in number order (VIS-05, 06, 08); ids in `old` keep their light.
fn build(deck: &Deck, mut list: Vec<Wire>, old: &[Body]) -> Vec<Body> {
    list.retain(|f| !f.parked);
    list.sort_by_key(|f| f.number);
    let deepest =
        (list.iter().filter_map(|f| f.place.as_ref())).fold(deck.depth, |m, p| m.max(p.y));
    let unplaced = list.iter().filter(|f| f.place.is_none()).count();
    let mut row = 0;
    let mut bodies = Vec::with_capacity(list.len());
    for f in list {
        let (at, rot, tilt, roll, pitch) = match &f.place {
            Some(p) => (
                [p.x, p.y, p.z],
                p.rot,
                p.tilt,
                p.roll,
                p.cell_pitch.unwrap_or(DEFAULT_PITCH),
            ),
            None => {
                let x = (row as f32 - (unplaced as f32 - 1.0) / 2.0) * ROW_SPACING;
                row += 1;
                (
                    [x, deepest + 1.0, -deck.height],
                    0.0,
                    0.0,
                    0.0,
                    DEFAULT_PITCH,
                )
            }
        };
        let before = old.iter().find(|b| b.id == f.id);
        let axis = orient(rot, tilt, roll, [1.0, 0.0, 0.0]);
        let cells = (0..f.cells as usize)
            .map(|k| {
                // PLN-27, as cmdmx-core's `Place::cell_xy`.
                let off = (k as f32 - (f.cells as f32 - 1.0) / 2.0) * pitch;
                Cell {
                    at: [
                        at[0] + off * axis[0],
                        at[1] + off * axis[1],
                        at[2] + off * axis[2],
                    ],
                    light: (before.and_then(|b| b.cells.get(k))).map_or(Light::DARK, |c| c.light),
                    head: None,
                }
            })
            .collect();
        bodies.push(Body {
            id: f.id,
            number: f.number,
            name: f.name,
            kind: match f.kind.as_str() {
                "mover" => Kind::Mover,
                "wash" => Kind::Wash,
                "bar" => Kind::Bar,
                "dimmer" => Kind::Dimmer,
                _ => Kind::Other,
            },
            placed: f.place.is_some(),
            at,
            rot,
            tilt,
            roll,
            profile: f.profile,
            mode: f.mode,
            universe: f.universe,
            address: f.address,
            light: before.map_or(Light::DARK, |b| b.light),
            head: None,
            cells,
        });
    }
    bodies
}
