//! The patch: which fixture sits where (`specs/modules/patch.md` PAT-01..07, 12..14).
//!
//! A fixture has an internal id (assigned by the engine, never reused: every reference in the
//! engine uses it) and a user number (what the operator types, changeable). It also has a name,
//! a handle (its button in the Fixtures window) and a place: profile + mode + universe + address.
//! The checks and the edits live on the engine (`patch_add`, `patch_move`, ...), because they
//! touch the programmer, the groups and the frames too.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::value::Value;
use crate::UniverseId;

pub type FixtureId = u32;

/// PAT-14: a fixture button's place in the Fixtures window. Both are 1-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handle {
    pub page: u16,
    pub slot: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub id: FixtureId,
    /// The number the operator types (PAT-12). `0` on input to `Engine::patch` means "same as
    /// the id"; a stored fixture always has its real number.
    #[serde(default)]
    pub number: u32,
    #[serde(default)]
    pub name: String,
    /// Key into the show's profile map.
    pub profile: String,
    /// Mode name within the profile; `None` is the profile's first mode.
    #[serde(default)]
    pub mode: Option<String>,
    pub universe: UniverseId,
    /// 1-based DMX start address.
    pub address: u16,
    /// `None` on input gets the first free slot (PAT-14).
    #[serde(default)]
    pub handle: Option<Handle>,
    /// PAT-29: off the output map and out of every live list; `universe` and `address` stay
    /// the remembered place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parked: bool,
    /// PAT-44: per attribute name, what the output stage does to a level.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub behaviour: BTreeMap<String, Behaviour>,
    /// PAT-48: per cell and attribute, what a cell that merges on its own holds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub frozen_cells: BTreeMap<u16, BTreeMap<String, Value>>,
    /// PAT-46: Pan's value goes to Tilt's channels and the other way round.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_pan_tilt: bool,
    /// PAT-55: the Grand Master, DBO and Rem Dim leave it as it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignore_masters: bool,
    /// PLN-01: where the fixture hangs in the rig plan; `None` is unplaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// PAT-52: the fixture's identity across renumbering and removal; made by the daemon, never by core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
}

impl Fixture {
    /// ZON-08: the fixture a zone owns: no DMX, no number, never in the patch.
    pub fn is_zone(&self) -> bool {
        self.profile == crate::zone::ZONE_PROFILE
    }
}

/// PLN-01: metres from the plan's origin (x right, y towards the back, z up) and degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rot: f32,
    /// PLN-33: degrees about the fixture's own axes, -180..=180; absent from a saved show at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tilt: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f32,
    /// PLN-27: metres between the cells of the fixture, which lie in a line through the place;
    /// absent from a saved show at 0.1.
    #[serde(default = "default_pitch", skip_serializing_if = "is_default_pitch")]
    pub cell_pitch: f32,
}

fn default_pitch() -> f32 {
    0.1
}

fn is_default_pitch(p: &f32) -> bool {
    *p == 0.1
}

impl Default for Place {
    fn default() -> Self {
        Place {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rot: 0.0,
            tilt: 0.0,
            roll: 0.0,
            cell_pitch: 0.1,
        }
    }
}

impl Place {
    /// PLN-27: where cell `index` (0-based) of `cells` lies on the plan: in a line through (x, y),
    /// `cell_pitch` apart and centred, along the fixture's left-to-right axis turned by `rot`
    /// clockwise as seen from above.
    pub fn cell_xy(&self, index: usize, cells: usize) -> (f32, f32) {
        let offset = (index as f32 - (cells.saturating_sub(1)) as f32 / 2.0) * self.cell_pitch;
        let (s, c) = self.rot.to_radians().sin_cos();
        (self.x + offset * c, self.y - offset * s)
    }
}

/// PLN-03: the fields given; `None` keeps the field (0 for an unplaced fixture).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlaceEdit {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub z: Option<f32>,
    pub rot: Option<f32>,
    /// PLN-33: wrapped into -180..=180.
    pub tilt: Option<f32>,
    pub roll: Option<f32>,
    /// PLN-27: refused unless 0.01..=2.
    pub cell_pitch: Option<f32>,
}

/// PLN-04: a shape the fixtures are laid out in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrangement {
    Line {
        spacing: Option<f32>,
    },
    Grid {
        columns: u16,
        spacing_x: f32,
        spacing_y: f32,
    },
    Circle {
        radius: f32,
    },
    /// ZON-26: the placed fixtures, in the order given, at one height or evenly from `first` to
    /// `last`; x, y and the rest stay.
    Height {
        first: f32,
        last: Option<f32>,
    },
}

/// PLN-05
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Front,
    Back,
    MiddleX,
    MiddleY,
}

/// PLN-05
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

impl Fixture {
    /// PAT-48: the value held for `name` (of cell `cell`): the cell's own, else the fixture's.
    pub fn frozen_value(&self, name: &str, cell: Option<u16>) -> Option<Value> {
        let own = cell.and_then(|c| self.frozen_cells.get(&c)?.get(name).copied());
        own.or_else(|| self.behaviour.get(name)?.frozen)
    }
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn one() -> f32 {
    1.0
}

/// PAT-44: invert, limits and offset of one attribute. All off by default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Behaviour {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invert: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub low: f32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub high: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub offset: f32,
    /// PAT-49: the first step of the output stage.
    #[serde(skip_serializing_if = "is_linear")]
    pub curve: Curve,
    /// PAT-48: the value the output holds instead of the merge's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Value>,
}

fn is_linear(c: &Curve) -> bool {
    *c == Curve::Linear
}

/// PAT-49: how a level is bent before invert, offset and limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "square")]
    Square,
    #[serde(rename = "square_root")]
    SquareRoot,
    #[serde(rename = "s_curve")]
    SCurve,
    #[serde(rename = "relay_50")]
    Relay50,
    #[serde(rename = "always_on")]
    AlwaysOn,
}

impl Curve {
    pub fn apply(self, v: f32) -> f32 {
        match self {
            Curve::Linear => v,
            Curve::Square => v * v,
            Curve::SquareRoot => v.max(0.0).sqrt(),
            Curve::SCurve => 3.0 * v * v - 2.0 * v * v * v,
            Curve::Relay50 => f32::from(v >= 0.5),
            Curve::AlwaysOn => 1.0,
        }
    }
}

impl Default for Behaviour {
    fn default() -> Self {
        Behaviour {
            invert: false,
            low: 0.0,
            high: 1.0,
            offset: 0.0,
            curve: Curve::Linear,
            frozen: None,
        }
    }
}

impl Behaviour {
    /// PAT-45, 49: curve, then invert, then offset, then the limits. Not `f32::clamp`: it panics when
    /// `low > high`, and a hand-edited show can carry that.
    pub fn apply(&self, level: f32) -> f32 {
        let level = self.curve.apply(level);
        let v = if self.invert { 1.0 - level } else { level };
        (v + self.offset).max(self.low).min(self.high)
    }
}

/// PAT-44: the fields given; `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BehaviourEdit {
    pub invert: Option<bool>,
    pub low: Option<f32>,
    pub high: Option<f32>,
    pub offset: Option<f32>,
    pub curve: Option<Curve>,
}

/// PAT-01: `count` fixtures of one profile and mode, patched back to back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchAdd {
    pub profile: String,
    pub mode: Option<String>,
    pub count: u32,
    pub universe: UniverseId,
    /// `None`: the first free run of channels big enough for all (PAT-03).
    pub address: Option<u16>,
    /// `None`: after the highest number in use (PAT-03).
    pub number: Option<u32>,
}
