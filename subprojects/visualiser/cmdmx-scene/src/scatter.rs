//! VIS-80, VIS-83: the maths of the beam shader (`cmdmx-viz/src/beam.wesl` mirrors it) and the beam
//! quality. Pure: the shader gets these constants through its uniform, never as literals.

use crate::haze_density;

/// VIS-80: the scattering coefficient at haze 100 % (per metre; a brightness scale in HDR). Tuned in the run.
pub const SCATTER: f32 = 2.5;
/// VIS-80: Henyey-Greenstein's g; above 0 the light goes mostly onwards.
pub const SCATTER_G: f32 = 0.6;
/// VIS-80: the fade along a beam is `(lens / width)^FADE_POWER`, a tempered inverse square.
pub const FADE_POWER: f32 = 1.5;
/// VIS-83: the fewest and most steps of a marched beam.
/// 4 to 8, not 8 to 24: at 16 *Full* fell to 30 fps with six large beams on a Retina window,
/// and 9 steps looked the same as 16 (VIS-84 run, 2026-12-14).
pub const MARCH_MIN: u32 = 4;
pub const MARCH_MAX: u32 = 8;
/// VIS-83: the apparent size (radians) below which *Full* solves a beam in one step.
pub const MARCH_SIZE: f32 = 0.15;

/// VIS-80: a beam's cut-off cone: the lens centre, the unit axis, the lens diameter, the cut-off
/// half angle (radians) and the axial length from the lens where it is capped. Its virtual apex sits
/// `lens / 2 / tan(half)` behind the lens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cone {
    pub lens_at: [f32; 3],
    pub axis: [f32; 3],
    pub lens: f32,
    pub half: f32,
    pub len: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// VIS-80: the distances `(t0, t1)` along the unit `ray` from `eye` where it is inside the capped
/// cone, clipped to `[0, far]` (`far` is what is in front; infinite for nothing). `None` when
/// nothing is left. The infinite cone around the apex is a quadratic; the caps are a slab in
/// the axial distance, which also drops the mirror cone behind the apex.
pub fn cone_span(cone: &Cone, eye: [f32; 3], ray: [f32; 3], far: f32) -> Option<(f32, f32)> {
    let k = cone.half.tan();
    let a0 = cone.lens / 2.0 / k;
    let apex = [
        cone.lens_at[0] - cone.axis[0] * a0,
        cone.lens_at[1] - cone.axis[1] * a0,
        cone.lens_at[2] - cone.axis[2] * a0,
    ];
    let w = [eye[0] - apex[0], eye[1] - apex[1], eye[2] - apex[2]];
    let (s0, c) = (dot(w, cone.axis), dot(ray, cone.axis));
    let q = 1.0 + k * k;
    // |w + t ray|^2 - q (s0 + t c)^2 <= 0, as a t^2 + 2 b t + e <= 0.
    let a = 1.0 - q * c * c;
    let b = dot(w, ray) - q * s0 * c;
    let e = dot(w, w) - q * s0 * s0;
    // The slab: a0 <= s0 + t c <= a0 + len.
    let (lo, hi) = if c.abs() < 1e-7 {
        if (a0..=a0 + cone.len).contains(&s0) {
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            return None;
        }
    } else {
        let (p, r) = ((a0 - s0) / c, (a0 + cone.len - s0) / c);
        (p.min(r), p.max(r))
    };
    // Where the quadratic holds: at most two intervals (a < 0: outside the roots). An empty
    // second one is `(1, 0)`.
    let none = (1.0, 0.0);
    let disc = b * b - a * e;
    let sets = if a.abs() < 1e-7 {
        if b.abs() < 1e-9 {
            return None;
        }
        let t = -e / (2.0 * b);
        if b > 0.0 {
            [(f32::NEG_INFINITY, t), none]
        } else {
            [(t, f32::INFINITY), none]
        }
    } else if a > 0.0 && disc < 0.0 {
        return None;
    } else {
        // A ray steeper than the cone always has real roots (a ray down the axis grazes the
        // apex: disc 0, maybe -1e-6 in floats).
        let root = disc.max(0.0).sqrt();
        let (r1, r2) = ((-b - root) / a, (-b + root) / a);
        let (r1, r2) = (r1.min(r2), r1.max(r2));
        if a > 0.0 {
            [(r1, r2), none]
        } else {
            [(f32::NEG_INFINITY, r1), (r2, f32::INFINITY)]
        }
    };
    sets.iter().find_map(|&(s, t)| {
        let (t0, t1) = (s.max(lo).max(0.0), t.min(hi).min(far));
        (t1 > t0).then_some((t0, t1))
    })
}

/// VIS-80: Henyey-Greenstein times 4 pi (its mean over the sphere is 1). `cos` is between the
/// light's travel direction and the direction from the point to the eye: 1 looking at the lens.
pub fn phase(cos: f32, g: f32) -> f32 {
    (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).powf(1.5)
}

/// VIS-80: how much of its light a beam keeps at distance `d` from the lens: the lens width over
/// the beam's width there to `FADE_POWER`, and the air's extinction (VIS-76). 1 at the lens.
pub fn beam_fade(lens: f32, beam_deg: f32, d: f32, level: u8) -> f32 {
    let d = d.max(0.0);
    let width = lens + 2.0 * d * (beam_deg.clamp(0.5, 170.0).to_radians() / 2.0).tan();
    (lens / width).powf(FADE_POWER) * (-haze_density(level) * d).exp()
}

/// VIS-80: the scattering coefficient at a haze level; none at 0 %.
pub fn scattering(level: u8) -> f32 {
    SCATTER * f32::from(level.min(100)) / 100.0
}

/// VIS-83: *Full* marches near and large beams and solves far and small ones in one step; *Fast*
/// solves every beam in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    #[default]
    Full,
    Fast,
}

impl Quality {
    pub fn other(self) -> Quality {
        match self {
            Quality::Full => Quality::Fast,
            Quality::Fast => Quality::Full,
        }
    }
}

/// VIS-83: **B** switches the quality, unless a field is typed in.
pub fn quality_key(key: char, typing: bool) -> bool {
    matches!(key, 'b' | 'B') && !typing
}

/// VIS-83: the steps a beam of apparent size `size` (radians from the eye) is solved in.
pub fn march_steps(q: Quality, size: f32) -> u32 {
    if q == Quality::Fast || size < MARCH_SIZE {
        return 1;
    }
    ((MARCH_MAX as f32 * size).round() as u32).clamp(MARCH_MIN, MARCH_MAX)
}
