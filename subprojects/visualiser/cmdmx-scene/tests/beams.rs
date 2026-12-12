//! Beams at rest aim, in plan coordinates: `specs/modules/visualiser.md` VIS-10 and VIS-11.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{beam_edges, pool_half_angle, pool_radius, Deck, Kind, Scene};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn vis_10_beam_angles_per_kind() {
    assert_eq!(Kind::Mover.beam_angle(), 15.0);
    assert_eq!(Kind::Wash.beam_angle(), 25.0);
    assert_eq!(Kind::Bar.beam_angle(), 10.0, "per cell");
    assert_eq!(Kind::Dimmer.beam_angle(), 30.0);
    assert_eq!(Kind::Other.beam_angle(), 20.0);
}

#[test]
fn vis_11_a_beam_lands_on_the_deck_inside_its_outline_and_on_the_floor_outside() {
    let deck = Deck::default(); // 8 × 6, 0.6 high
    assert_eq!(deck.landing_z(0.0, 3.0), 0.0, "centre of the deck");
    assert_eq!(
        deck.landing_z(4.0, 0.0),
        0.0,
        "the front-right corner is deck"
    );
    assert_eq!(
        deck.landing_z(-4.0, 6.0),
        0.0,
        "the back-left corner is deck"
    );
    assert_eq!(deck.landing_z(4.01, 3.0), -0.6, "right of the deck");
    assert_eq!(deck.landing_z(0.0, -0.5), -0.6, "in front of the deck");
    assert_eq!(deck.landing_z(0.0, 6.5), -0.6, "behind the deck");
}

#[test]
fn vis_11_beam_length_from_the_lens_down_to_where_it_lands() {
    let deck = Deck::default();
    assert!(
        close(deck.beam_length([0.0, 3.0, 5.0]), 5.0),
        "over the deck"
    );
    assert!(
        close(deck.beam_length([0.0, -2.0, 5.0]), 5.6),
        "a front truss, over the floor"
    );
    assert_eq!(
        deck.beam_length([0.0, 7.0, -0.6]),
        0.0,
        "on the floor in the unplaced row"
    );
    assert_eq!(
        deck.beam_length([0.0, 3.0, -0.2]),
        0.0,
        "under the deck: no beam"
    );
}

// VIS-36: a beam starts as wide as its lens.

#[test]
fn vis_36_each_kinds_lens() {
    assert_eq!(Kind::Mover.lens(), 0.12);
    assert_eq!(Kind::Wash.lens(), 0.20);
    assert_eq!(Kind::Dimmer.lens(), 0.15);
    assert_eq!(Kind::Other.lens(), 0.10);
    assert_eq!(Kind::Bar.lens(), 0.04, "a bar cell without a pitch");
}

#[test]
fn vis_36_the_pools_radius_at_a_distance() {
    let tan = (7.5_f32).to_radians().tan();
    assert!(close(pool_radius(0.12, 15.0, 0.0), 0.06), "at the lens");
    assert!(close(pool_radius(0.12, 15.0, 5.0), 0.06 + 5.0 * tan));
}

#[test]
fn vis_36_the_pools_light_sits_at_the_lens_and_lights_the_pool() {
    // FIX-55: a light behind the lens lit the back of a narrow fixture's body. From the lens, the
    // light's half angle gives the pool's radius at the distance the beam ends.
    for (angle, d) in [(15.0, 0.5), (15.0, 12.0), (4.0, 6.0), (60.0, 3.0)] {
        let half = pool_half_angle(0.12, angle, d);
        assert!(
            close(d * half.tan(), pool_radius(0.12, angle, d)),
            "{angle}° at {d} m"
        );
    }
    for (angle, d) in [(0.0, 5.0), (15.0, 0.0), (180.0, 1.0)] {
        let half = pool_half_angle(0.12, angle, d);
        assert!(
            half.is_finite() && half > 0.0 && half < std::f32::consts::FRAC_PI_2,
            "{angle}° at {d} m: {half}"
        );
    }
}

#[test]
fn vis_36_a_bar_cells_lens_is_its_pitch() {
    let snap = |cells: u32, place: serde_json::Value| {
        let mut s = Scene::new(Deck::default());
        let f = serde_json::json!({"id": 1, "number": 1, "kind": "bar", "cells": cells,
                                   "parked": false, "universe": 1, "address": 1, "place": place});
        s.apply(&serde_json::json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string());
        s.body(1).unwrap().cell_lens()
    };
    let place = serde_json::json!({"x": 0, "y": 1, "z": 4, "cell_pitch": 0.25});
    assert!(close(snap(8, place.clone()), 0.25));
    assert!(
        close(snap(1, place), 0.04),
        "one cell has no pitch to measure"
    );
}

#[test]
fn vis_36_the_beams_edges_start_at_the_lens_and_end_on_the_surface() {
    // Straight down from 5 m onto a level floor: a ring of the pool's radius.
    let edges = beam_edges(
        [1.0, 2.0, 5.0],
        [0.0, 0.0, -1.0],
        0.12,
        15.0,
        5.0,
        [0.0, 0.0, 1.0],
        16,
    );
    assert_eq!(edges.len(), 16);
    for (start, end) in &edges {
        let r0 = ((start[0] - 1.0).powi(2) + (start[1] - 2.0).powi(2)).sqrt();
        assert!(close(r0, 0.06) && close(start[2], 5.0), "{start:?}");
        let r1 = ((end[0] - 1.0).powi(2) + (end[1] - 2.0).powi(2)).sqrt();
        assert!(
            close(r1, pool_radius(0.12, 15.0, 5.0)) && close(end[2], 0.0),
            "{end:?}"
        );
    }
}

#[test]
fn vis_23_fix_45_a_slanted_beams_end_lies_on_the_surface_it_hits() {
    // Down onto a 45° slope through (0, 0, 0): every edge ends on the slope, none below it.
    let n = [0.0, -(0.5_f32).sqrt(), (0.5_f32).sqrt()];
    let edges = beam_edges([0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 0.2, 30.0, 5.0, n, 24);
    for (_, end) in &edges {
        let off = end[0] * n[0] + end[1] * n[1] + end[2] * n[2];
        assert!(off.abs() < 1e-3, "{end:?} is {off} m off the slope");
    }
    // A beam that runs on into nothing ends square to itself.
    let edges = beam_edges(
        [0.0, 0.0, 5.0],
        [0.0, 0.0, 1.0],
        0.2,
        30.0,
        30.0,
        [0.0, 0.0, -1.0],
        8,
    );
    for (_, end) in &edges {
        assert!(close(end[2], 35.0), "{end:?}");
    }
}
