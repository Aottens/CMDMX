//! VIS-99, VIS-100 (V3k): a gobo in the beam and in its pool. The maths of the shader's gobo branch
//! (`cmdmx-viz/src/beam.wesl` mirrors it) and the pool's light texture. Pure.

use crate::{
    pool_inner, pool_radius, Picture, Quality, CUT_OFF_FACTOR, GOBO_MARGIN, MARCH_SIZE, MAX_CUT_OFF,
};

/// VIS-99: how far (a part of the picture) the shader's sample is blurred across the line, and at
/// least along it, so thin lines of a picture do not shimmer.
pub const GOBO_BLUR: f32 = 0.004;
/// VIS-99: the pieces of a near or large beam with a gobo; each is one sample of the picture.
const STEPS_FULL: u32 = 4;
const STEPS_FAST: u32 = 2;
/// How many points a piece's line is sampled at here (the GPU's anisotropic sample is the twin).
const LINE_POINTS: u32 = 64;

/// VIS-99: a beam's picture: from the lens centre along the unit `axis`, with the picture's unit
/// `right` and `up` (plan), `lens` m wide at the lens and the `field` angle (degrees) the picture's
/// edge lies at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GoboView {
    pub lens_at: [f32; 3],
    pub axis: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub lens: f32,
    pub field: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// VIS-99: `right` and `up` turned `degrees` clockwise seen from the lamp (along the beam).
pub fn turned(right: [f32; 3], up: [f32; 3], degrees: f32) -> ([f32; 3], [f32; 3]) {
    let (s, c) = degrees.to_radians().sin_cos();
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| {
        [
            a[0] * c + k * b[0] * s,
            a[1] * c + k * b[1] * s,
            a[2] * c + k * b[2] * s,
        ]
    };
    (mix(right, up, -1.0), mix(up, right, 1.0))
}

/// The field angle as the falloff holds it, so the picture ends where the light does.
pub fn held_field(field: f32) -> f32 {
    field.clamp(0.02, MAX_CUT_OFF / CUT_OFF_FACTOR)
}

/// VIS-99: where the point `p` lies in the picture: x right, y up, 1 at the field's edge across
/// the beam at the point's distance along it.
pub fn gobo_place(v: &GoboView, p: [f32; 3]) -> [f32; 2] {
    let d = [
        p[0] - v.lens_at[0],
        p[1] - v.lens_at[1],
        p[2] - v.lens_at[2],
    ];
    let r = pool_radius(v.lens, held_field(v.field), dot(d, v.axis)).max(1.0e-4);
    [dot(d, v.right) / r, dot(d, v.up) / r]
}

/// VIS-99: the light the picture lets through along the ray from `eye` (unit `ray`) between `t0`
/// and `t1`, cut in `pieces` equal ones: the mean over the pieces of the picture's mean along the
/// straight line between the piece's two end places. `beam.wesl` takes one anisotropic sample for each.
pub fn gobo_light(
    v: &GoboView,
    picture: &Picture,
    eye: [f32; 3],
    ray: [f32; 3],
    (t0, t1): (f32, f32),
    pieces: u32,
) -> f32 {
    let pieces = pieces.max(1);
    let at = |t: f32| {
        let [ex, ey, ez] = eye;
        let [rx, ry, rz] = ray;
        gobo_place(v, [ex + t * rx, ey + t * ry, ez + t * rz])
    };
    let mut sum = 0.0;
    for i in 0..pieces {
        let (a, b) = (
            at(t0 + (t1 - t0) * i as f32 / pieces as f32),
            at(t0 + (t1 - t0) * (i + 1) as f32 / pieces as f32),
        );
        let mut line = 0.0;
        for k in 0..LINE_POINTS {
            let s = (k as f32 + 0.5) / LINE_POINTS as f32;
            line += picture.light(a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s);
        }
        sum += line / LINE_POINTS as f32;
    }
    sum / pieces as f32
}

/// VIS-99: the pieces a beam with a gobo of apparent size `size` (radians) is solved in: one when
/// far, else each quality's own number.
pub fn gobo_steps(q: Quality, size: f32) -> u32 {
    match (size < MARCH_SIZE, q) {
        (true, _) => 1,
        (false, Quality::Full) => STEPS_FULL,
        (false, Quality::Fast) => STEPS_FAST,
    }
}

/// VIS-100: a pool's inner and outer angles (radians) when its light has the beam's picture: Bevy
/// lays its light texture over the outer cone, so the outer angle is the one whose edge is
/// `GOBO_MARGIN` times the field's radius at `d`; the inner one as `pool_angles`.
pub fn gobo_pool_angles(lens: f32, beam_deg: f32, field_deg: f32, d: f32) -> (f32, f32) {
    let r = pool_radius(lens, held_field(field_deg), d.max(0.0));
    let outer = (GOBO_MARGIN * r)
        .atan2(d.max(1e-3))
        .clamp(1e-3, std::f32::consts::FRAC_PI_2 - 0.01);
    (pool_inner(lens, beam_deg, d, outer), outer)
}

/// VIS-100: the range of a pool's light with a gobo, and the power that keeps its middle (at `len`)
/// as bright as a plain pool's, whose range is `len` + 1: Bevy fades a light out towards its range,
/// and the far side of a slanted pool, `far` m from the lens, would have no picture.
pub fn gobo_pool_reach(len: f32, far: f32) -> (f32, f32) {
    let lit = |range: f32| (1.0 - (len / range).powi(4)).powi(2);
    let range = (1.4 * far.clamp(len, 3.0 * len)).max(len + 1.0);
    (range, lit(len + 1.0) / lit(range).max(1e-6))
}
