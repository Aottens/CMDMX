//! Beams that stay beams and blue that reads: `specs/modules/visualiser.md` VIS-92..95 (V3j). One
//! linear colour for lens, beam and pool, the same light for every fixture, the lift for saturated
//! colours and the uneven haze. The look itself is VIS-96's run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::assertions_on_constants
)]

use cmdmx_scene::{
    beam_fade, haze_at, haze_noise, lift, unevenness, Deck, Kind, Light, Quality, Scene,
    HAZE_DRIFT, HAZE_TEXELS, HAZE_TILE, HAZE_WRAP, MARCH_SIZE, REF_LENS, UNEVEN, WARM_WHITE,
};
use serde_json::json;

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
/// FIX-86's deep blue, a mover's *Dark Blue* slot as CMDMX sends it.
const DEEP_BLUE: [f32; 3] = [0.0, 0.02, 0.58];

fn near(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() < eps
}

fn assert_near(got: [f32; 3], want: [f32; 3], what: &str) {
    assert!(
        got.iter().zip(want).all(|(g, w)| near(*g, w, 2e-3)),
        "{what}: got {got:?}, want {want:?}"
    );
}

fn light(i: f32, rgb: [f32; 3]) -> Light {
    Light { i, rgb }
}

// VIS-92: one colour from lens to floor (that all three take it: `cmdmx-viz/src/rig.rs`).

#[test]
fn vis_92_the_colour_as_sent_is_the_light() {
    // CMDMX's colours are linear already (ADR-005): no curve over them.
    for rgb in [WARM_WHITE, DEEP_BLUE, [0.02; 3]] {
        assert_eq!(light(1.0, rgb).beam(), rgb);
    }
}

#[test]
fn vis_92_half_intensity_is_half_the_light() {
    for rgb in [WARM_WHITE, DEEP_BLUE, WHITE] {
        let (full, half) = (light(1.0, rgb).beam(), light(0.5, rgb).beam());
        assert_near(half, full.map(|c| c / 2.0), "half");
    }
    assert_eq!(light(0.0, WARM_WHITE).beam(), [0.0; 3], "none at 0");
}

#[test]
fn vis_92_white_stays_white() {
    assert_eq!(light(1.0, WHITE).beam(), WHITE);
    let [r, g, b] = light(0.3, WHITE).beam();
    assert!(r == g && g == b, "grey light is white light");
}

// VIS-93: every fixture sends out the same light.

/// How wide a beam is at `d` metres.
fn width(lens: f32, beam: f32, d: f32) -> f32 {
    lens + 2.0 * d * (beam / 2.0).to_radians().tan()
}

#[test]
fn vis_93_twice_the_width_is_a_quarter_of_the_light() {
    let (lens, beam, d) = (0.2, 25.0, 3.0);
    let twice = (2.0 * width(lens, beam, d) - lens) / (width(lens, beam, d) - lens) * d;
    let (one, two) = (beam_fade(lens, beam, d, 0), beam_fade(lens, beam, twice, 0));
    assert!(near(two / one, 0.25, 1e-3), "{two} of {one}");
}

#[test]
fn vis_93_two_lenses_give_the_same_light_where_their_beams_are_equally_wide() {
    // A 10 cm and a 30 cm lens, both 1 m wide at 4 m.
    let beam = |lens: f32| 2.0 * ((1.0 - lens) / 8.0f32).atan().to_degrees();
    let (small, large) = (
        beam_fade(0.1, beam(0.1), 4.0, 50),
        beam_fade(0.3, beam(0.3), 4.0, 50),
    );
    assert!(near(small / large, 1.0, 1e-3), "{small} {large}");
}

#[test]
fn vis_93_it_is_measured_against_a_movers_lens() {
    assert_eq!(REF_LENS, Kind::Mover.lens());
    assert!(near(beam_fade(REF_LENS, 15.0, 0.0, 0), 1.0, 1e-6));
    // A wash's larger lens spreads the same light thinner, at the lens too.
    let wash = Kind::Wash.lens();
    let want = (REF_LENS / wash).powi(2);
    assert!(near(beam_fade(wash, 25.0, 0.0, 0), want, 1e-5));
}

#[test]
fn vis_93_a_wide_beam_is_dimmer_than_a_narrow_one() {
    let (wide, narrow) = (
        beam_fade(REF_LENS, 25.0, 5.0, 0),
        beam_fade(REF_LENS, 15.0, 5.0, 0),
    );
    let want = (width(REF_LENS, 15.0, 5.0) / width(REF_LENS, 25.0, 5.0)).powi(2);
    assert!(near(wide / narrow, want, 1e-3), "{}", wide / narrow);
    assert!(wide < 0.5 * narrow, "25° against 15° at 5 m");
    let zoomed = [40.0, 25.0, 15.0, 8.0].map(|a| beam_fade(REF_LENS, a, 5.0, 50));
    assert!(
        zoomed.windows(2).all(|w| w[0] < w[1]),
        "zooming in makes it brighter: {zoomed:?}"
    );
}

/// One fixture of `kind` with `cells` cells.
fn scene(kind: &str, cells: u32) -> Scene {
    let f = json!({"id": 1, "number": 1, "name": "", "kind": kind, "cells": cells,
                   "parked": false, "universe": 1, "address": 1, "profile": "a/b",
                   "mode": "Standard", "place": {"x": 0.0, "y": 2.0, "z": 4.0, "rot": 0.0}});
    let mut s = Scene::new(Deck::default());
    let m = json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string();
    assert!(s.apply(&m).faults.is_empty());
    s
}

#[test]
fn vis_93_eight_cells_together_give_one_fixtures_light() {
    let s = scene("bar", 8);
    let sources = s.sources(0);
    assert_eq!(sources.len(), 8);
    // A beam's light across its width is its fade times its area; that is the same for all.
    let of = |s: &Scene, k: usize, d: f32| {
        let r = s.ray(0, s.sources(0)[k]).unwrap();
        s.share(0) * beam_fade(r.lens, r.angle, d, 0) * width(r.lens, r.angle, d).powi(2)
    };
    let bar: f32 = (0..8).map(|k| of(&s, k, 3.0)).sum();
    let mover = of(&scene("mover", 0), 0, 3.0);
    assert!(near(bar / mover, 1.0, 1e-3), "{bar} {mover}");
}

#[test]
fn vis_93_one_beam_keeps_all_the_light() {
    assert_eq!(scene("wash", 0).share(0), 1.0, "no cells");
    assert_eq!(scene("wash", 3).share(0), 1.0, "rings throw one beam");
    assert_eq!(scene("wash", 0).share(7), 1.0, "no such body");
}

// VIS-94: saturated colours read as bright as the eye sees them.

#[test]
fn vis_94_the_lift_for_white_green_red_and_a_deep_blue() {
    for (rgb, want) in [
        (WHITE, 1.0),
        ([0.0, 1.0, 0.0], 1.1),
        ([1.0, 0.0, 0.0], 1.7),
        (DEEP_BLUE, 2.3),
    ] {
        let got = lift(light(1.0, rgb).beam());
        assert!(near(got, want, 0.05), "{rgb:?}: {got}, want {want}");
    }
    assert!(near(lift(WHITE), 1.0, 1e-5), "white exactly 1");
}

#[test]
fn vis_94_the_same_lift_at_half_intensity() {
    for rgb in [WARM_WHITE, DEEP_BLUE, [1.0, 0.0, 0.0]] {
        let (full, half) = (light(1.0, rgb).beam(), light(0.5, rgb).beam());
        assert!(near(lift(full), lift(half), 1e-4));
    }
}

#[test]
fn vis_94_no_lift_for_black() {
    assert_eq!(lift([0.0; 3]), 1.0);
}

// VIS-95: haze that is not even.

/// Every point of a 16 x 20 x 4.5 m room, half a metre apart.
fn room() -> impl Iterator<Item = [f32; 3]> {
    let line = |from: f32, n: usize| (0..n).map(move |k| from + k as f32 * 0.5);
    line(-8.0, 33)
        .flat_map(move |x| line(-10.0, 41).flat_map(move |y| line(0.0, 10).map(move |z| [x, y, z])))
}

fn moved(p: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| p[k] + HAZE_DRIFT[k] * t)
}

#[test]
fn vis_95_the_average_over_the_room_stays_1() {
    let noise = haze_noise();
    assert_eq!(noise.len(), HAZE_TEXELS.pow(3));
    let all = noise.iter().map(|&n| f64::from(n)).sum::<f64>() / noise.len() as f64;
    assert!((all / 127.5 - 1.0).abs() < 0.005, "over the tile: {all}");
    for t in [0.0, 100.0, 1800.0] {
        let n = room().count() as f32;
        let mean = room().map(|p| haze_at(&noise, p, t, 0.35)).sum::<f32>() / n;
        assert!(near(mean, 1.0, 0.03), "at {t} s: {mean}");
    }
}

#[test]
fn vis_95_soft_patches_within_the_amount() {
    let noise = haze_noise();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in room() {
        let h = haze_at(&noise, p, 0.0, 0.35);
        (lo, hi) = (lo.min(h), hi.max(h));
        let beside = haze_at(&noise, [p[0] + 0.05, p[1], p[2]], 0.0, 0.35);
        assert!((h - beside).abs() < 0.06, "soft: {h} beside {beside}");
    }
    assert!(lo >= 0.649 && hi <= 1.351, "within the amount: {lo} {hi}");
    assert!(lo < 0.8 && hi > 1.2, "and uneven: {lo} {hi}");
}

#[test]
fn vis_95_patches_of_about_a_metre_and_a_half() {
    // Half a metre on the haze is much the same, a metre and a half on it is another patch.
    let noise = haze_noise();
    let off = |d: f32| {
        let pairs = room().map(|p| {
            let at = |x: f32| haze_at(&noise, [x, p[1], p[2]], 0.0, 1.0) - 1.0;
            (at(p[0]) * at(p[0] + d), at(p[0]).powi(2))
        });
        let (ab, aa) = pairs.fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        ab / aa
    };
    let (half, patch) = (off(0.4), off(1.5));
    assert!(half > 0.5, "0.4 m on: {half}");
    assert!(patch < 0.2, "1.5 m on: {patch}");
    assert!(HAZE_TILE >= 10.0, "no repeat within a deck's width");
}

#[test]
fn vis_95_the_same_value_at_the_same_place_and_time() {
    let (a, b) = (haze_noise(), haze_noise());
    assert_eq!(a, b, "the same noise on every start");
    for p in room().step_by(97) {
        assert_eq!(haze_at(&a, p, 12.5, 0.35), haze_at(&b, p, 12.5, 0.35));
    }
}

#[test]
fn vis_95_it_drifts_slowly_with_the_time_passed_in() {
    let noise = haze_noise();
    let speed = HAZE_DRIFT.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!((0.02..=0.2).contains(&speed), "{speed} m/s");
    for p in room().step_by(97) {
        let (now, later) = (
            haze_at(&noise, p, 0.0, 0.35),
            haze_at(&noise, moved(p, 60.0), 60.0, 0.35),
        );
        assert!(
            near(now, later, 0.01),
            "the patch moved along: {now} {later}"
        );
        // The window's clock starts again every `HAZE_WRAP` seconds; the haze does not jump.
        let wrapped = haze_at(&noise, p, HAZE_WRAP, 0.35);
        assert!(near(now, wrapped, 0.01), "{now} {wrapped}");
    }
}

#[test]
fn vis_95_it_fades_in_with_a_beams_size() {
    let full = |s: f32| unevenness(Quality::Full, s);
    assert_eq!(full(0.0), 0.0);
    assert_eq!(full(MARCH_SIZE), 0.0, "none where the march starts");
    assert!(near(full(1.5), UNEVEN, 1e-6), "all of it up close");
    let sizes: Vec<f32> = (0..=300).map(|k| full(k as f32 / 200.0)).collect();
    for w in sizes.windows(2) {
        assert!(w[1] >= w[0] && w[1] - w[0] < 0.03, "no jump: {w:?}");
    }
}

#[test]
fn vis_95_none_in_fast() {
    for size in [0.0, 0.2, 1.0, 3.0] {
        assert_eq!(unevenness(Quality::Fast, size), 0.0);
    }
}

#[test]
fn vis_95_none_at_0() {
    let noise = haze_noise();
    for p in room().step_by(31) {
        assert_eq!(haze_at(&noise, p, 5.0, 0.0), 1.0);
    }
}
