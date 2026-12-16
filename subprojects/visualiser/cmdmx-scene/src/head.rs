//! VIS-16..20: a fixture's mode, address and DMX line → its head state, and where it aims.
//! Plan coordinates as the crate root: x to the audience's right, y front to back, z up.

use crate::gobo::{self, Gobo};
use crate::intensity;
use crate::{Kind, WARM_WHITE};
use cmdmx_core::attribute::{AttributeDef, AttributeGroup};
use cmdmx_core::colour::rgb_equivalent;
use cmdmx_core::profile::{ColourMixing, ColourSystem, FixtureKind, Mode};
use serde::Serialize;

/// VIS-20: the shutter at one moment's setting.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Shutter {
    Open,
    Closed,
    /// Flashes per second.
    Strobe(f32),
}

impl Shutter {
    /// Whether the light shows at time `t` (seconds); a strobe is lit the first third of a period.
    pub fn lit(&self, t: f64) -> bool {
        match *self {
            Shutter::Open => true,
            Shutter::Closed => false,
            Shutter::Strobe(hz) => (t * f64::from(hz)).fract() < 1.0 / 3.0,
        }
    }
}

/// VIS-16: one head's state. Pan and tilt in degrees, `zoom` the full beam angle in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Head {
    pub i: f32,
    pub rgb: [f32; 3],
    pub pan: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub shutter: Shutter,
    /// VIS-97: the gobo in the light; every cell has the fixture's own.
    pub gobo: Option<Gobo>,
}

impl Head {
    /// The colour shown at time `t`: `rgb × i` while the shutter lets it through.
    pub fn light(&self, t: f64) -> [f32; 3] {
        if self.shutter.lit(t) {
            self.rgb.map(|c| c * self.i)
        } else {
            [0.0; 3]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Decoded {
    pub head: Head,
    pub cells: Vec<Head>,
}

/// The byte of 1-based channel `ch` of a footprint that starts at `base`; 0 past the line's end.
pub(crate) fn byte(dmx: &[u8], base: usize, ch: u16) -> u8 {
    let at = base.saturating_add(usize::from(ch).saturating_sub(1));
    dmx.get(at).copied().unwrap_or(0)
}

/// 0..1 of a coarse channel, with its fine channel when it has one.
pub(crate) fn level(dmx: &[u8], base: usize, ch: u16, fine: Option<u16>) -> f32 {
    let coarse = byte(dmx, base, ch);
    match fine {
        Some(f) => (u16::from(coarse) << 8 | u16::from(byte(dmx, base, f))) as f32 / 65535.0,
        None => f32::from(coarse) / 255.0,
    }
}

pub(crate) fn find<'a>(atts: &'a [AttributeDef], name: &str) -> Option<&'a AttributeDef> {
    atts.iter().find(|a| a.name == name)
}

pub(crate) fn value(dmx: &[u8], base: usize, a: &AttributeDef) -> f32 {
    level(dmx, base, a.channel, a.fine_channel)
}

/// As the daemon's `colour`: the mixing channels plus every emitter with a known CIE point.
fn mix(dmx: &[u8], base: usize, mixing: &ColourMixing, atts: &[AttributeDef]) -> [f32; 3] {
    let mut rgb = mixing
        .components
        .map(|c| level(dmx, base, c.channel, c.fine_channel));
    if mixing.system == ColourSystem::Cmy {
        rgb = rgb.map(|c| 1.0 - c);
    }
    for a in atts.iter().filter(|a| a.emitter) {
        if let Some(eq) = a.cie.and_then(rgb_equivalent) {
            let v = value(dmx, base, a);
            for (c, e) in rgb.iter_mut().zip(eq) {
                *c += v * e;
            }
        }
    }
    rgb.map(|c| c.clamp(0.0, 1.0))
}

/// VIS-16 / FIX-97: a colour wheel, whatever the spelling ("Color Wheel 1", "Colour", "Colors 2").
fn colour_wheel(a: &AttributeDef) -> bool {
    let n = a.name.to_lowercase().replace("colour", "color");
    let bare = n.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
    a.group == AttributeGroup::C
        && !a.emitter
        && !n.contains("macro")
        && ((n.contains("color") && n.contains("wheel")) || bare == "color" || bare == "colors")
}

/// VIS-16: the colour in the light of the first wheel with coloured slots (a fine or a rotation
/// channel has none), else of the first wheel.
fn wheel(dmx: &[u8], base: usize, atts: &[AttributeDef]) -> Option<[f32; 3]> {
    let wheels = || atts.iter().filter(|a| colour_wheel(a));
    let a = wheels()
        .find(|a| a.slots.iter().any(|s| s.colour.is_some()))
        .or_else(|| wheels().next())?;
    let b = byte(dmx, base, a.channel);
    let slot = a.slots.iter().find(|s| (s.from..=s.to).contains(&b));
    Some(
        slot.and_then(|s| s.colour)
            .map_or(WARM_WHITE, |c| [c.r, c.g, c.b]),
    )
}

pub(crate) fn shutter(dmx: &[u8], base: usize, a: &AttributeDef) -> Shutter {
    let b = byte(dmx, base, a.channel);
    if a.slots.is_empty() {
        let k = f32::from(b.saturating_sub(1)) / 254.0;
        return if b == 0 {
            Shutter::Open
        } else {
            Shutter::Strobe(1.0 + 19.0 * k)
        };
    }
    let Some(s) = a.slots.iter().find(|s| (s.from..=s.to).contains(&b)) else {
        return Shutter::Open;
    };
    // ponytail: this reads slot names; GDTF bodies (V4) bring real shutter values as the upgrade.
    let n = s.name.to_lowercase();
    if ["closed", "close", "blackout"]
        .iter()
        .any(|w| n.contains(w))
    {
        Shutter::Closed
    } else if ["strobe", "pulse", "random"].iter().any(|w| n.contains(w)) {
        let span = f32::from(s.to - s.from);
        let k = if span == 0.0 {
            0.0
        } else {
            f32::from(b - s.from) / span
        };
        Shutter::Strobe(1.0 + 19.0 * k)
    } else {
        Shutter::Open
    }
}

/// Pan, tilt, zoom and shutter an attribute list has; `None` for the ones it lacks. VIS-20: a
/// list without `Strobe` reads its `Shutter`, whose strobe ranges count as strobe.
fn motion(mode: &Mode, dmx: &[u8], base: usize, atts: &[AttributeDef]) -> Motion {
    let v = |n: &str| find(atts, n).map(|a| value(dmx, base, a));
    let zoom = match (v("Zoom"), mode.zoom_degrees) {
        (Some(z), Some([a, b])) => Some(a + z * (b - a)),
        _ => None,
    };
    Motion {
        pan: v("Pan").map(|p| (p - 0.5) * mode.pan_degrees.unwrap_or(540.0)),
        tilt: v("Tilt").map(|t| (t - 0.5) * mode.tilt_degrees.unwrap_or(270.0)),
        zoom,
        shutter: intensity::shutter(dmx, base, atts),
    }
}

struct Motion {
    pan: Option<f32>,
    tilt: Option<f32>,
    zoom: Option<f32>,
    shutter: Option<Shutter>,
}

/// VIS-16: the fixture at `address` (1-based) on `dmx`, a line of up to 512 bytes.
pub fn decode(mode: &Mode, address: u16, dmx: &[u8]) -> Decoded {
    decode_at(mode, address, dmx, None)
}

/// As [`decode`], with the beam angle a mode without zoom rests at (VIS-46: a GDTF beam's); `None`
/// is the kind's.
pub fn decode_at(mode: &Mode, address: u16, dmx: &[u8], rest: Option<f32>) -> Decoded {
    let base = usize::from(address).saturating_sub(1);
    let dimmer = intensity::dimmer(dmx, base, &mode.attributes, mode.virtual_dimmer);
    let wheel_rgb = wheel(dmx, base, &mode.attributes);
    let rgb = match &mode.colour {
        Some(m) => mix(dmx, base, m, &mode.attributes),
        None => wheel_rgb.unwrap_or(WARM_WHITE),
    };
    // VIS-16: "no intensity at all but colour": a dimmer by another name ("Master dimmer",
    // "Dimmer/Strobe") is an intensity we do not read, so a wheel does not light that lamp.
    let other_dimmer = || {
        mode.attributes.iter().any(|a| {
            let n = a.name.to_lowercase();
            a.group == AttributeGroup::I && ["dim", "intensity"].iter().any(|w| n.contains(w))
        })
    };
    let lit = mode.virtual_dimmer || mode.has_colour() || (wheel_rgb.is_some() && !other_dimmer());
    let m = motion(mode, dmx, base, &mode.attributes);
    let kind = match mode.kind() {
        FixtureKind::Mover => Kind::Mover,
        FixtureKind::Bar => Kind::Bar,
        FixtureKind::Wash => Kind::Wash,
        FixtureKind::Dimmer => Kind::Dimmer,
        FixtureKind::Other => Kind::Other,
    };
    let head = Head {
        i: dimmer.unwrap_or(if lit { 1.0 } else { 0.0 }),
        rgb,
        pan: m.pan.unwrap_or(0.0),
        tilt: m.tilt.unwrap_or(0.0),
        zoom: m.zoom.unwrap_or(rest.unwrap_or(kind.beam_angle())),
        shutter: m.shutter.unwrap_or(Shutter::Open),
        gobo: gobo::read(mode, dmx, base),
    };
    let cells = mode
        .cells
        .iter()
        .map(|c| {
            let own =
                intensity::dimmer(dmx, base, &c.attributes, mode.virtual_dimmer).unwrap_or(1.0);
            let cm = motion(mode, dmx, base, &c.attributes);
            Head {
                i: own * dimmer.unwrap_or(1.0),
                rgb: c.colour.as_ref().map_or_else(
                    || {
                        wheel(dmx, base, &c.attributes)
                            .or(wheel_rgb)
                            .unwrap_or(WARM_WHITE)
                    },
                    |m| mix(dmx, base, m, &c.attributes),
                ),
                pan: cm.pan.unwrap_or(head.pan),
                tilt: cm.tilt.unwrap_or(head.tilt),
                zoom: cm.zoom.unwrap_or(head.zoom),
                shutter: cm.shutter.unwrap_or(head.shutter),
                gobo: head.gobo,
            }
        })
        .collect();
    Decoded { head, cells }
}

/// `v` turned by `deg` about +x, +y or +z (a right-handed rotation).
pub(crate) fn rotate(axis: usize, deg: f32, v: [f32; 3]) -> [f32; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    let [x, y, z] = v;
    match axis {
        0 => [x, y * c - z * s, y * s + z * c],
        1 => [x * c + z * s, y, z * c - x * s],
        _ => [x * c - y * s, x * s + y * c, z],
    }
}

/// PLN-33: `v` in a fixture's own frame (beam (0,0,-1), axis +x, front +y) in the plan's frame:
/// roll about y, then tilt about x, then rot clockwise seen from above.
pub fn orient(rot: f32, tilt: f32, roll: f32, v: [f32; 3]) -> [f32; 3] {
    rotate(2, -rot, rotate(0, tilt, rotate(1, -roll, v)))
}

/// VIS-17: where a head at `pan` and `head_tilt` degrees aims, in the plan's frame.
pub fn aim(rot: f32, tilt: f32, roll: f32, pan: f32, head_tilt: f32) -> [f32; 3] {
    head_turn(rot, tilt, roll, pan, head_tilt, [0.0, 0.0, -1.0])
}

/// VIS-100: a vector of the head's own frame (beam (0,0,-1), x, y) in the plan's frame: the head's
/// tilt, then the pan, then the body's place; `aim` is this for the beam.
pub(crate) fn head_turn(
    rot: f32,
    tilt: f32,
    roll: f32,
    pan: f32,
    head_tilt: f32,
    v: [f32; 3],
) -> [f32; 3] {
    orient(rot, tilt, roll, rotate(2, -pan, rotate(0, head_tilt, v)))
}

/// How far a mover's tilt pivot sits above its lens plane (and its lens below the pivot), in metres.
pub const PIVOT: f32 = 0.26;

/// VIS-23: where a mover's lens is, in plan: the head turns about the pivot, so the lens sits
/// PIVOT along the aim from a point PIVOT above the body's point.
pub fn mover_lens(at: [f32; 3], rot: f32, tilt: f32, roll: f32, pan: f32, head: f32) -> [f32; 3] {
    let up = orient(rot, tilt, roll, [0.0, 0.0, PIVOT]);
    let d = aim(rot, tilt, roll, pan, head);
    let [x, y, z] = at;
    [
        x + up[0] + PIVOT * d[0],
        y + up[1] + PIVOT * d[1],
        z + up[2] + PIVOT * d[2],
    ]
}
