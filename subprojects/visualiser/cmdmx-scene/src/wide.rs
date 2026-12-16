//! FIX-121 (VIS-13, VIS-84): many beams in the picture at once are drawn together at a lower resolution.
//! The pure part, which `cmdmx-viz/src/wide.wesl` and `beam.wesl` mirror: how much the beams cost, how far the
//! resolution goes down, and the places a beam is sampled at there.

use crate::scatter::{cone_span, Cone};

/// FIX-121: the pixels of beams one frame may cost once they are drawn together: 2.5 million are about 5 ms on the
/// owner's Mac (M4), which leaves the rest of VIS-13's 16 ms to the stage, the pools of light and the bloom.
pub const WIDE_BUDGET: f32 = 2.5e6;
/// FIX-121: up to this many times the budget (10 million pixels, three beams deep over a whole view) nothing
/// changes and every cone draws itself.
pub const WIDE_FROM: f32 = 4.0;
/// FIX-121: the coarsest the beams are drawn at: one pixel in 8 each way. 8 is the coarsest that looks the
/// same as the full resolution; 12 shows blocks round the lenses.
pub const WIDE_MOST: u32 = 8;
/// FIX-121: the pieces a beam's stretch is cut in where its width changes much: 8, because 4 show faint rings
/// near a lens. No jitter: at a low resolution it turns into blotches.
pub const WIDE_STEPS: u32 = 8;
/// FIX-121: under this change of width along a stretch 4 pieces do the work of `WIDE_STEPS`.
pub const WIDE_RATIO: f32 = 2.0;

/// FIX-121: how many of `cones` a ray passes through on average, over the given `(eye, ray)`s; 0 without rays.
/// Times the view's pixels it is what the beams cost.
pub fn beams_per_ray(cones: &[Cone], rays: &[([f32; 3], [f32; 3])]) -> f32 {
    let hits: usize = rays
        .iter()
        .map(|&(eye, ray)| {
            let through = |c: &&Cone| cone_span(c, eye, ray, f32::INFINITY).is_some();
            cones.iter().filter(through).count()
        })
        .sum();
    hits as f32 / rays.len().max(1) as f32
}

/// FIX-121: the factor `N` the beams are drawn smaller by (1: not at all) when they cover `pixels` in all, in
/// `views` views that share the budget. The smallest `N` that brings the cost within it, at most `WIDE_MOST`.
pub fn wide_factor(pixels: f32, views: usize) -> u32 {
    let budget = WIDE_BUDGET / views as f32;
    // NaN stays at 1, and so does any number of pixels with no views (an infinite budget).
    if pixels.is_nan() || pixels <= WIDE_FROM * budget {
        return 1;
    }
    ((pixels / budget).sqrt().ceil() as u32).clamp(2, WIDE_MOST)
}

/// FIX-121: the Rust twin of the shader's equal-fade loop: the pieces a stretch is cut in, as `(place 0..1,
/// weight)`, for a beam whose width goes from `w0` to `w1` along it. The pieces crowd where the width is small
/// (evenly in one over the width), each weighted by its fade's mean over the stretch. 4 pieces where the width
/// changes less than `WIDE_RATIO` times, else `steps`.
pub fn fade_pieces(w0: f32, w1: f32, steps: u32) -> Vec<(f32, f32)> {
    let count = if w0.max(w1) <= WIDE_RATIO * w0.min(w1) {
        4
    } else {
        steps
    };
    (0..count)
        .map(|i| {
            let x = (i as f32 + 0.5) / count as f32;
            let at = x * w0 / ((1.0 - x) * w1 + x * w0);
            let wt = w0 + at * (w1 - w0);
            (at, wt * wt / (w0 * w1) / count as f32)
        })
        .collect()
}
