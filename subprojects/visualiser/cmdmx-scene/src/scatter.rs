//! VIS-80, VIS-83: the maths of the beam shader (`cmdmx-viz/src/beam.wesl` mirrors it) and the beam
//! quality. Pure: the shader gets these constants through its uniform, never as literals.

use crate::haze_density;

/// VIS-80: the scattering coefficient at haze 100 % (per metre; a brightness scale in HDR). Tuned in the run.
pub const SCATTER: f32 = 7.5;
/// VIS-80: Henyey-Greenstein's g; above 0 the light goes mostly onwards.
pub const SCATTER_G: f32 = 0.6;
/// VIS-93: a mover's lens (m): the width every fade is measured against, so every fixture sends out the same light.
pub const REF_LENS: f32 = 0.12;
/// VIS-83, VIS-84: the steps *Full* marches a near or large beam in; 4, not 4 to 8: FIX-87's run
/// (2026-12-14) found 8 cost one view its 60 fps and four views their 30 on the M4 Air.
pub const MARCH_STEPS: u32 = 4;
/// VIS-83: the apparent size (radians) below which *Full* solves a beam in one step.
pub const MARCH_SIZE: f32 = 0.15;

/// VIS-95: how uneven *Full* makes the haze up close: 0.35 is up to 35 % thicker or thinner in a patch.
pub const UNEVEN: f32 = 0.35;
/// VIS-95: the metres after which the haze noise repeats.
pub const HAZE_TILE: f32 = 12.0;
/// VIS-95: the noise texture's texels along each side.
pub const HAZE_TEXELS: usize = 64;
/// VIS-95: the seconds after which Bevy's wrapped clock starts again.
pub const HAZE_WRAP: f32 = 3600.0;
/// VIS-95: how the patches drift (m/s, plan axes): slowly, mostly sideways. Whole tiles per
/// `HAZE_WRAP`, so the clock's wrap does not make the haze jump.
pub const HAZE_DRIFT: [f32; 3] = [
    12.0 * HAZE_TILE / HAZE_WRAP,
    6.0 * HAZE_TILE / HAZE_WRAP,
    HAZE_TILE / HAZE_WRAP,
];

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

/// VIS-80: how much of its light a beam keeps at distance `d` from the lens: `(REF_LENS / width)^2`
/// (VIS-93: the light spread over the beam's width there) times the air's extinction (VIS-76). 1 at a
/// mover's lens.
pub fn beam_fade(lens: f32, beam_deg: f32, d: f32, level: u8) -> f32 {
    let d = d.max(0.0);
    let width = lens + 2.0 * d * (beam_deg.clamp(0.5, 170.0).to_radians() / 2.0).tan();
    (REF_LENS / width).powi(2) * (-haze_density(level) * d).exp()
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

/// VIS-83, VIS-84: the steps a beam of apparent size `size` (radians from the eye) is solved in:
/// one when *Fast* or far, else `MARCH_STEPS`.
pub fn march_steps(q: Quality, size: f32) -> u32 {
    if q == Quality::Fast || size < MARCH_SIZE {
        return 1;
    }
    MARCH_STEPS
}

/// VIS-95: gradient noise on a lattice of `cells` per tile that repeats after the tile, at `p` in
/// tile units. The gradients come from a small integer hash: the same on every start.
fn perlin(cells: i64, p: [f32; 3]) -> f32 {
    const GRADS: [[f32; 3]; 12] = [
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [1.0, -1.0, 0.0],
        [-1.0, -1.0, 0.0],
        [1.0, 0.0, 1.0],
        [-1.0, 0.0, 1.0],
        [1.0, 0.0, -1.0],
        [-1.0, 0.0, -1.0],
        [0.0, 1.0, 1.0],
        [0.0, -1.0, 1.0],
        [0.0, 1.0, -1.0],
        [0.0, -1.0, -1.0],
    ];
    let q = p.map(|c| c * cells as f32);
    let base = q.map(|c| c.floor());
    let f =
        [0, 1, 2].map(|k| q.get(k).copied().unwrap_or(0.0) - base.get(k).copied().unwrap_or(0.0));
    let fade = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let mut sum = 0.0;
    for corner in 0..8_i64 {
        let off = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let cell = [0, 1, 2].map(|k| {
            (base.get(k).copied().unwrap_or(0.0) as i64 + off.get(k).copied().unwrap_or(0))
                .rem_euclid(cells) as u64
        });
        let mut h = cell.iter().fold(cells as u64, |h, &c| {
            (h ^ c).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29)
        });
        h ^= h >> 32;
        let g = GRADS.get((h % 12) as usize).copied().unwrap_or([0.0; 3]);
        let mut dot = 0.0;
        let mut w = 1.0;
        for k in 0..3 {
            let (fk, ok) = (
                f.get(k).copied().unwrap_or(0.0),
                off.get(k).copied().unwrap_or(0),
            );
            dot += g.get(k).copied().unwrap_or(0.0) * (fk - ok as f32);
            let t = fade.get(k).copied().unwrap_or(0.0);
            w *= if ok == 1 { t } else { 1.0 - t };
        }
        sum += w * dot;
    }
    sum
}

/// VIS-95: the haze's noise as the shader reads it: `HAZE_TEXELS` cubed bytes, x fastest, then y,
/// then z; two octaves (8 and 16 cells per tile) of repeating gradient noise, centred and spread
/// so that 127.5 is "as thick as average" and the mean over the tile is that.
pub fn haze_noise() -> Vec<u8> {
    let n = HAZE_TEXELS;
    let raw: Vec<f32> = (0..n * n * n)
        .map(|i| {
            let p = [i % n, (i / n) % n, i / (n * n)].map(|c| (c as f32 + 0.5) / n as f32);
            perlin(8, p) + 0.5 * perlin(16, p)
        })
        .collect();
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let m = mean(&raw);
    let sd = (raw.iter().map(|v| (v - m).powi(2)).sum::<f32>() / raw.len() as f32).sqrt();
    let mut v: Vec<f32> = raw
        .iter()
        .map(|r| ((r - m) / (2.2 * sd)).clamp(-1.0, 1.0))
        .collect();
    let m = mean(&v);
    v.iter_mut().for_each(|x| *x = (*x - m).clamp(-1.0, 1.0));
    v.iter()
        .map(|x| (127.5 + 127.5 * x).round() as u8)
        .collect()
}

/// VIS-95: how thick the haze is at `p` (m) at time `t` (s) against the average: `1 + amount * (2 n - 1)`,
/// `n` the repeating trilinear sample of the noise where the drift has brought it, as the GPU's
/// linear sampler reads it (texel centres at half texels). `beam.wesl` mirrors it.
pub fn haze_at(noise: &[u8], p: [f32; 3], t: f32, amount: f32) -> f32 {
    let n = HAZE_TEXELS as i64;
    let at = [0, 1, 2].map(|k| {
        let moved =
            p.get(k).copied().unwrap_or(0.0) - HAZE_DRIFT.get(k).copied().unwrap_or(0.0) * t;
        moved / HAZE_TILE * n as f32 - 0.5
    });
    let base = at.map(f32::floor);
    let mut sum = 0.0;
    for corner in 0..8_i64 {
        let off = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let mut w = 1.0;
        let mut idx = [0_i64; 3];
        for k in 0..3 {
            let (a, b) = (
                at.get(k).copied().unwrap_or(0.0),
                base.get(k).copied().unwrap_or(0.0),
            );
            let o = off.get(k).copied().unwrap_or(0);
            w *= if o == 1 { a - b } else { 1.0 - (a - b) };
            if let Some(i) = idx.get_mut(k) {
                *i = (b as i64 + o).rem_euclid(n);
            }
        }
        let texel = idx[0] + n * (idx[1] + n * idx[2]);
        let byte = noise.get(texel as usize).copied().unwrap_or(128);
        sum += w * f32::from(byte) / 255.0;
    }
    1.0 + amount * (2.0 * sum - 1.0)
}

/// VIS-95: the unevenness of the haze a beam of apparent size `size` gets: none in *Fast* and up to
/// `MARCH_SIZE`, where it is solved in one step, then eased in to `UNEVEN` at twice that.
pub fn unevenness(q: Quality, size: f32) -> f32 {
    if q == Quality::Fast {
        return 0.0;
    }
    let t = ((size - MARCH_SIZE) / MARCH_SIZE).clamp(0.0, 1.0);
    UNEVEN * t * t * (3.0 - 2.0 * t)
}
