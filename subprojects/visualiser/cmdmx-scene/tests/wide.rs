//! FIX-121: many beams in the picture at once, drawn together at a lower resolution so VIS-13's frame rate holds
//! (VIS-84: "the resolution the beams are drawn at"). The pure part: how much the beams cost, how far the
//! resolution goes down, and the places a beam is sampled at there. The look is the run's.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    beam_fade, beams_per_ray, fade_pieces, wide_factor, Cone, WIDE_BUDGET, WIDE_MOST, WIDE_STEPS,
};

/// A cell 5 m up that shines along +y: a 10 cm lens, 30° half angle, 20 m long.
fn cell(x: f32) -> Cone {
    Cone {
        lens_at: [x, 0.0, 5.0],
        axis: [0.0, 1.0, 0.0],
        lens: 0.1,
        half: 30f32.to_radians(),
        len: 20.0,
    }
}

#[test]
fn vis_13_a_ray_costs_every_beam_it_passes_through() {
    let cells: Vec<Cone> = (0..10).map(|i| cell(i as f32 * 0.1)).collect();
    // From 12 m in front, straight into the ten; the same place looking away; a ray across two of them only.
    let into = ([0.5, 12.0, 5.0], [0.0, -1.0, 0.0]);
    let up = ([0.5, 30.0, 5.0], [0.0, 1.0, 0.0]);
    assert_eq!(beams_per_ray(&cells, &[into]), 10.0);
    assert_eq!(beams_per_ray(&cells, &[up]), 0.0);
    assert_eq!(beams_per_ray(&cells, &[into, up]), 5.0, "the mean");
    assert_eq!(beams_per_ray(&[], &[into]), 0.0);
    assert_eq!(beams_per_ray(&cells, &[]), 0.0, "no rays, no cost");
}

#[test]
fn vis_13_few_beams_keep_the_views_own_resolution() {
    // A fan of movers from the front fills a few pictures' worth: drawn as before.
    let view = 2184.0 * 1604.0;
    for (pixels, views) in [(0.0, 1), (2.0 * view, 1), (0.5 * view, 4), (0.0, 0)] {
        assert_eq!(wide_factor(pixels, views), 1, "{pixels} in {views} views");
    }
    assert_eq!(wide_factor(f32::NAN, 1), 1, "never nonsense");
}

#[test]
fn vis_13_deep_beams_go_down_to_the_budget_or_the_limit() {
    let view = 2184.0 * 1604.0;
    // The owner's two cameras, 64 and 57 beams deep on average, take the limit: measured at 60 fps there.
    for deep in [64.0, 57.0] {
        assert_eq!(wide_factor(deep * view, 1), WIDE_MOST, "{deep} deep");
    }
    // The front of the same rig, 12 deep: no coarser than the budget asks.
    let n = wide_factor(12.0 * view, 1);
    let cost = |n: u32| 12.0 * view / (n * n) as f32;
    assert!(cost(n) <= WIDE_BUDGET && cost(n - 1) > WIDE_BUDGET, "{n}");
    // Deeper never draws finer, and never coarser than the limit the look allows.
    let all: Vec<u32> = (0..400)
        .map(|deep| wide_factor(deep as f32 * view, 1))
        .collect();
    assert!(all.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(all.last(), Some(&WIDE_MOST));
}

#[test]
fn vis_13_views_share_the_budget() {
    let one = wide_factor(4.0e7, 1);
    let four = wide_factor(4.0e7, 4);
    assert!(four > one, "{four} and {one}");
    assert!(4.0 * 4.0e7 / (four * four) as f32 <= WIDE_BUDGET);
}

/// The light along a stretch whose width goes from `w0` to `w1` over `len` metres, by `fade_pieces`.
fn pieces(lens: f32, deg: f32, d0: f32, d1: f32) -> f32 {
    let width = |d: f32| lens + 2.0 * d * (deg.to_radians() / 2.0).tan();
    fade_pieces(width(d0), width(d1), WIDE_STEPS)
        .iter()
        .map(|&(at, weight)| weight * beam_fade(lens, deg, d0 + at * (d1 - d0), 70))
        .sum::<f32>()
        * (d1 - d0)
}

#[test]
fn vis_13_pieces_of_equal_fade_add_up_to_the_beams_light() {
    // From the lens itself out, from halfway, and towards the lens: each the same as ten thousand even steps.
    for (d0, d1) in [(0.0, 15.0), (0.0, 1.0), (5.0, 12.0), (12.0, 0.2)] {
        let n = 10_000;
        let fine = (0..n)
            .map(|i| beam_fade(0.1, 40.0, d0 + (i as f32 + 0.5) / n as f32 * (d1 - d0), 70))
            .sum::<f32>()
            / n as f32
            * (d1 - d0);
        let got = pieces(0.1, 40.0, d0, d1);
        assert!(
            (got / fine - 1.0).abs() < 0.01,
            "{d0}..{d1}: {got} and {fine}"
        );
    }
}

#[test]
fn vis_13_a_stretch_of_one_width_has_even_pieces_and_fewer_of_them() {
    let same = fade_pieces(2.0, 2.0, WIDE_STEPS);
    assert_eq!(
        same.len(),
        4,
        "four give the same where the width hardly changes"
    );
    for (i, (at, weight)) in same.iter().enumerate() {
        assert!((at - (i as f32 + 0.5) / 4.0).abs() < 1e-6);
        assert!((weight - 0.25).abs() < 1e-6);
    }
    assert_eq!(fade_pieces(0.1, 8.0, WIDE_STEPS).len(), WIDE_STEPS as usize);
}
