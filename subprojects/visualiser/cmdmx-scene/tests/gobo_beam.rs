//! A gobo in the beam and in its pool: the maths the shader mirrors. `specs/modules/visualiser.md`
//! VIS-99 and VIS-100 (V3k).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{
    cut_off, gobo_light, gobo_place, gobo_pool_angles, gobo_pool_reach, gobo_steps, pool_angles,
    pool_radius, stand_in, turned, Deck, GoboView, Picture, Quality, Ray, Scene, Source,
    GOBO_MARGIN, MARCH_SIZE,
};
use serde_json::{json, Value};

type V = [f32; 3];

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// a + k b
fn mad(a: V, k: f32, b: V) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

fn near(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-3)
}

const LENS: f32 = 0.12;
const FIELD: f32 = 20.0;

/// A beam straight down from 5 m, the picture's right to +x and its top to the back.
fn view() -> GoboView {
    GoboView {
        lens_at: [0.0, 0.0, 5.0],
        axis: [0.0, 0.0, -1.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        lens: LENS,
        field: FIELD,
    }
}

/// The point `along` the beam that is at `at` in the picture (1 is the field's edge).
fn point(v: &GoboView, along: f32, at: [f32; 2]) -> V {
    let r = pool_radius(v.lens, v.field, along);
    mad(
        mad(mad(v.lens_at, along, v.axis), at[0] * r, v.right),
        at[1] * r,
        v.up,
    )
}

fn left_half() -> Picture {
    Picture::draw(|x, _| f32::from(u8::from(x < 0.0)))
}

/// The gobo's light on a ray through the picture from `a` to `b` at `along`, seen from the side.
fn seen(v: &GoboView, p: &Picture, along: f32, a: [f32; 2], b: [f32; 2], pieces: u32) -> f32 {
    let (from, to) = (point(v, along, a), point(v, along, b));
    let d = mad(to, -1.0, from);
    let len = dot(d, d).sqrt();
    let ray = d.map(|c| c / len);
    // From a point 3 m in front of it.
    gobo_light(v, p, mad(from, -3.0, ray), ray, (3.0, 3.0 + len), pieces)
}

// ---- VIS-99: shafts in the haze -------------------------------------------------------------

#[test]
fn vis_99_the_place_in_the_picture_on_the_axis_and_on_the_fields_edge() {
    let v = view();
    for along in [0.0, 1.0, 5.0] {
        let edge = LENS / 2.0 + along * (FIELD / 2.0).to_radians().tan();
        let z = 5.0 - along;
        assert!(near(&gobo_place(&v, [0.0, 0.0, z]), &[0.0, 0.0]), "{along}");
        assert!(
            near(&gobo_place(&v, [edge, 0.0, z]), &[1.0, 0.0]),
            "{along}"
        );
        assert!(
            near(&gobo_place(&v, [0.0, edge, z]), &[0.0, 1.0]),
            "{along}"
        );
        assert!(
            near(&gobo_place(&v, [-edge / 2.0, 0.0, z]), &[-0.5, 0.0]),
            "{along}"
        );
    }
}

#[test]
fn vis_99_a_half_closed_picture_gives_half_the_light_seen_from_the_side() {
    let (v, p) = (view(), left_half());
    for along in [0.5, 2.0, 5.0] {
        for pieces in [1, 2, 4] {
            let across = seen(&v, &p, along, [-0.99, 0.0], [0.99, 0.0], pieces);
            assert!((across - 0.5).abs() < 0.02, "{along} m, {pieces}: {across}");
            let open = seen(&v, &p, along, [-0.5, -0.8], [-0.5, 0.8], pieces);
            let shut = seen(&v, &p, along, [0.5, -0.8], [0.5, 0.8], pieces);
            assert!(open > 0.98 && shut < 0.02, "{open} {shut}");
        }
    }
}

#[test]
fn vis_99_a_quarter_turn_turns_the_shafts_clockwise_seen_from_the_lamp() {
    let p = left_half();
    let mut v = view();
    (v.right, v.up) = turned(v.right, v.up, 90.0);
    // Clockwise: what was on the left is at the top.
    let w = view();
    let at = |x: f32, y: f32| {
        let [x, y] = gobo_place(&v, point(&w, 3.0, [x, y]));
        p.light(x, y)
    };
    assert!(at(0.0, 0.5) > 0.9 && at(0.0, -0.5) < 0.1);
    let (a, b) = (point(&w, 3.0, [0.5, -0.8]), point(&w, 3.0, [0.5, 0.8]));
    let d = mad(b, -1.0, a);
    let len = dot(d, d).sqrt();
    let half = gobo_light(&v, &p, a, d.map(|c| c / len), (0.0, len), 4);
    assert!(
        (half - 0.5).abs() < 0.02,
        "it was shut before the turn: {half}"
    );
}

#[test]
fn vis_99_a_white_picture_equals_no_gobo() {
    let white = Picture::draw(|_, _| 1.0);
    for pieces in [1, 2, 4] {
        let l = seen(&view(), &white, 2.0, [-0.6, -0.7], [0.6, 0.7], pieces);
        assert!((l - 1.0).abs() < 0.01, "{l}");
    }
}

#[test]
fn vis_99_fewer_pieces_give_the_same_light_for_a_straight_look() {
    // The picture is averaged over each piece, so one piece is as right as four from the side.
    let v = view();
    for n in 1..=12 {
        let p = stand_in(n);
        let [one, four] = [1, 4].map(|k| seen(&v, &p, 3.0, [-0.9, 0.2], [0.8, -0.3], k));
        assert!((one - four).abs() < 0.02, "stand-in {n}: {one} {four}");
    }
}

#[test]
fn vis_99_the_pieces_of_each_quality() {
    let (near, far) = (MARCH_SIZE * 1.01, MARCH_SIZE * 0.99);
    assert_eq!(gobo_steps(Quality::Full, near), 4);
    assert_eq!(gobo_steps(Quality::Fast, near), 2);
    assert_eq!(gobo_steps(Quality::Full, far), 1);
    assert_eq!(gobo_steps(Quality::Fast, far), 1);
}

// ---- VIS-100: the pool has the same picture --------------------------------------------------

/// A 2-cell-less mover at 5 m, with pan, tilt and zoom on channels 1..3 of address 1.
fn mover(pan: u8, tilt: u8, zoom: u8, place: Value) -> Ray {
    let a = |n: &str, g: &str, c: u16| json!({"name": n, "group": g, "kind": "Ltp", "channel": c});
    let p = json!({"manufacturer": "Acme", "model": "Spot", "modes": [{"name": "m", "footprint": 3,
        "physical": {"pan_degrees": 540.0, "tilt_degrees": 270.0, "zoom_degrees": [10.0, 40.0]},
        "attributes": [a("Pan", "P", 1), a("Tilt", "P", 2), a("Zoom", "B", 3)]}]});
    let mut s = Scene::new(Deck::default());
    s.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [{"id": 1, "number": 1, "name": "", "kind": "mover", "cells": 0,
        "parked": false, "profile": "A", "mode": "m", "universe": 1, "address": 1, "place": place}]}).to_string());
    let reply = json!({"v": 1, "type": "patch.profile", "profile_key": "A", "profile": p});
    assert_eq!(s.apply(&reply.to_string()).faults, vec![]);
    let mut line = vec![0u8; 512];
    line[..3].copy_from_slice(&[pan, tilt, zoom]);
    s.set_line(1, &line);
    s.ray(0, Source::Body).unwrap()
}

/// Bevy 0.20's spot light texture (`pbr_lighting.wesl`): the place in the picture (u right, v down,
/// 0..1) for a light at `at` looking along `dir` with its own right and up.
fn bevy_uv(at: V, dir: V, right: V, up: V, outer: f32, p: V) -> [f32; 2] {
    let d = mad(p, -1.0, at);
    let local = [dot(d, right), dot(d, up), -dot(d, dir)];
    let k = local[2] * outer.tan();
    [local[0] / k * -0.5 + 0.5, local[1] / k * 0.5 + 0.5]
}

#[test]
fn vis_100_beam_and_pool_give_a_point_of_the_picture_the_same_place() {
    let place = json!({"x": 1.0, "y": 2.0, "z": 5.0, "rot": 20.0});
    for zoom in [0, 255] {
        let r = mover(90, 100, zoom, place.clone());
        for angle in [0.0, 130.0] {
            let (right, up) = turned(r.right, r.up, angle);
            let v = GoboView {
                lens_at: r.from,
                axis: r.dir,
                right,
                up,
                lens: r.lens,
                field: r.field,
            };
            let len = 6.0;
            let (inner, outer) = gobo_pool_angles(r.lens, r.angle, r.field, len);
            assert!(inner < outer);
            for at in [[0.0, 0.0], [0.7, 0.0], [0.0, 0.7], [-0.4, 0.6], [1.0, 0.0]] {
                let p = point(&v, len, at);
                assert!(near(&gobo_place(&v, p), &at), "the beam, {at:?}");
                let uv = bevy_uv(r.from, r.dir, right, up, outer, p);
                let pool = [
                    (2.0 * uv[0] - 1.0) * GOBO_MARGIN,
                    (1.0 - 2.0 * uv[1]) * GOBO_MARGIN,
                ];
                assert!(
                    near(&pool, &at),
                    "zoom {zoom}, {angle}: {pool:?}, want {at:?}"
                );
            }
        }
    }
}

#[test]
fn vis_100_the_pool_holds_the_gobos_circle_and_keeps_its_edge() {
    for (lens, beam, field) in [(0.12, 8.0, 10.4), (0.12, 25.0, 32.5), (0.2, 60.0, 120.0)] {
        for d in [0.5, 3.0, 12.0] {
            let (inner, outer) = gobo_pool_angles(lens, beam, field, d);
            let circle = pool_radius(lens, field, d);
            assert!((d * outer.tan() / circle - GOBO_MARGIN).abs() < 1e-3);
            assert!((0.0..outer).contains(&inner));
            // Bevy's falloff is still a half at the beam angle's pool, as without a gobo.
            let phi = pool_radius(lens, beam, d).atan2(d);
            let a = ((phi.cos() - outer.cos()) / (inner.cos() - outer.cos())).clamp(0.0, 1.0);
            if inner > 0.0 {
                assert!((a * a - 0.5).abs() < 0.01, "{}", a * a);
            }
        }
    }
    // For a spot's field it is close to the pool without a gobo.
    let (_, plain) = pool_angles(0.12, 15.0, 19.5, 5.0);
    let (_, gobo) = gobo_pool_angles(0.12, 15.0, 19.5, 5.0);
    assert!(
        (plain - gobo).abs() < 0.01,
        "{plain} {gobo}, cut-off {}",
        cut_off(19.5)
    );
}

#[test]
fn vis_100_the_picture_is_not_mirrored_seen_from_the_lamp() {
    // Looking along the beam, right is to the right of up: dir × up = right.
    let mut rays = Vec::new();
    for place in [
        json!({"x": 0.0, "y": 0.0, "z": 5.0}),
        json!({"x": 0.0, "y": 0.0, "z": 0.0, "rot": 130.0, "tilt": 180.0}),
        json!({"x": 0.0, "y": 0.0, "z": 5.0, "rot": 30.0, "tilt": 40.0, "roll": 25.0}),
    ] {
        for (pan, tilt) in [(128, 128), (30, 60), (200, 250), (128, 10)] {
            rays.push(mover(pan, tilt, 0, place.clone()));
        }
    }
    for r in rays {
        assert!(near(&cross(r.dir, r.up), &r.right), "{r:?}");
        assert!((dot(r.up, r.up) - 1.0).abs() < 1e-3 && dot(r.up, r.dir).abs() < 1e-3);
        let (right, up) = turned(r.right, r.up, 70.0);
        assert!(near(&cross(r.dir, up), &right), "nor after a turn");
    }
}

#[test]
fn vis_100_the_picture_stands_upright_on_a_lamp_at_rest() {
    // A hanging mover straight down: the picture's top to the back of the stage.
    let r = mover(128, 128, 0, json!({"x": 0.0, "y": 0.0, "z": 5.0}));
    assert!(
        near(&r.dir, &[0.0, 0.0, -1.0]) || r.dir[2] < -0.999,
        "{r:?}"
    );
    assert!(r.up[1] > 0.99 && r.right[0] > 0.99, "{r:?}");
}

#[test]
fn vis_100_the_picture_turns_with_the_head_and_does_not_flip_through_straight_down() {
    let place = json!({"x": 0.0, "y": 0.0, "z": 5.0});
    let mut last: Option<Ray> = None;
    for tilt in 110..146 {
        let r = mover(128, tilt, 0, place.clone());
        if let Some(l) = last {
            assert!(
                dot(l.right, r.right) > 0.99 && dot(l.up, r.up) > 0.99,
                "{tilt}"
            );
        }
        last = Some(r);
    }
    // A quarter pan turns it with the yoke.
    let (a, b) = (mover(128, 128, 0, place.clone()), mover(171, 128, 0, place));
    assert!(dot(a.up, b.up).abs() < 0.05, "{:?} {:?}", a.up, b.up);
}

#[test]
fn vis_100_the_far_side_of_a_slanted_pool_keeps_its_light() {
    // Bevy's falloff to a light's range, without the 1 / d².
    let lit = |d: f32, range: f32| (1.0 - (d / range).powi(4)).max(0.0).powi(2);
    for (len, far) in [(5.0, 5.1), (6.5, 7.8), (6.0, 9.0), (6.0, 400.0)] {
        let (range, power) = gobo_pool_reach(len, far);
        // As bright in the middle as without a gobo.
        assert!((lit(len, range) * power - lit(len, len + 1.0)).abs() < 1e-3);
        assert!(
            range >= len + 1.0 && range < 5.0 * len,
            "{len} {far} {range}"
        );
        if far < 2.0 * len {
            assert!(lit(far, range) > 0.5 * lit(len, range), "{len} {far}");
        }
    }
}
