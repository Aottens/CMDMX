//! Beam falloff: `specs/modules/visualiser.md` V3d, VIS-53..56.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{cut_off, falloff, pool_angles, pool_power, pool_radius, pool_reach, Kind};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

// VIS-53: two angles by kind.

#[test]
fn vis_53_each_kinds_softness_and_field_angle() {
    for (kind, soft) in [
        (Kind::Mover, 1.3),
        (Kind::Wash, 2.0),
        (Kind::Dimmer, 2.5),
        (Kind::Other, 1.5),
        (Kind::Bar, 2.0),
    ] {
        assert_eq!(kind.softness(), soft, "{kind:?}");
        let beam = kind.beam_angle();
        assert!(
            close(kind.field_angle(beam), beam * soft),
            "{kind:?}: {}",
            kind.field_angle(beam)
        );
    }
    assert!(close(Kind::Wash.field_angle(25.0), 50.0));
    assert!(close(Kind::Dimmer.field_angle(30.0), 75.0));
}

#[test]
fn vis_53_a_zoomed_mover_keeps_its_softness() {
    // VIS-19's zoom changes the beam angle; the softness stays.
    for zoom in [4.0, 15.0, 30.0, 45.0] {
        assert!(close(Kind::Mover.field_angle(zoom) / zoom, 1.3), "{zoom}°");
    }
}

#[test]
fn vis_53_the_cut_off_is_a_fifth_wider_than_the_field() {
    assert!(close(cut_off(50.0), 60.0));
    assert!(close(cut_off(19.5), 23.4));
    // A full angle of 180° or more has no cone: it is held below.
    let wide = cut_off(200.0);
    assert!(wide.is_finite() && wide < 180.0, "{wide}");
}

// VIS-54: the falloff.

/// A hard spot (mover, 1.3) and a soft wash (2.0), and a fresnel (2.5).
const BEAMS: [(f32, f32); 3] = [(15.0, 19.5), (25.0, 50.0), (30.0, 75.0)];

#[test]
fn vis_54_the_four_points_for_a_hard_and_a_soft_beam() {
    for (beam, field) in BEAMS {
        let f = |off: f32| falloff(off, beam, field);
        assert!(close(f(0.0), 1.0), "{beam}/{field}: axis {}", f(0.0));
        assert!(
            close(f(beam / 2.0), 0.5),
            "{beam}/{field}: beam {}",
            f(beam / 2.0)
        );
        assert!(
            close(f(field / 2.0), 0.1),
            "{beam}/{field}: field {}",
            f(field / 2.0)
        );
        assert_eq!(f(cut_off(field) / 2.0), 0.0, "{beam}/{field}: cut-off");
    }
}

#[test]
fn vis_54_falls_smoothly_everywhere_and_never_rises() {
    for (beam, field) in BEAMS {
        let end = cut_off(field) / 2.0;
        let mut last = falloff(0.0, beam, field);
        let steps = 2000;
        for i in 1..=steps {
            let off = end * 1.1 * i as f32 / steps as f32;
            let now = falloff(off, beam, field);
            assert!(
                (0.0..=1.0).contains(&now),
                "{beam}/{field} at {off}°: {now}"
            );
            assert!(now <= last + 1e-6, "{beam}/{field}: rises at {off}°");
            assert!(
                last - now < 0.01,
                "{beam}/{field}: jumps at {off}° ({last} to {now})"
            );
            last = now;
        }
        // Strictly between its points, so no flat step hides inside the cone.
        assert!(falloff(beam / 4.0, beam, field) > 0.5 && falloff(beam / 4.0, beam, field) < 1.0);
        let mid = (beam + field) / 4.0;
        assert!(falloff(mid, beam, field) > 0.1 && falloff(mid, beam, field) < 0.5);
    }
}

#[test]
fn vis_54_nothing_outside_the_cut_off() {
    for (beam, field) in BEAMS {
        for off in [cut_off(field) / 2.0 + 0.01, 60.0, 89.0, 180.0] {
            assert_eq!(falloff(off, beam, field), 0.0, "{beam}/{field} at {off}°");
        }
    }
}

#[test]
fn vis_54_a_very_wide_beam_is_gone_at_the_same_cut_off_as_its_cone() {
    // Review of #489: a field of 170° or more (a dimmer zoomed past 68°) capped the cone's cut-off
    // at 170° while the falloff was still lit there, so the cone ended on a lit, hard rim.
    for (beam, field) in [(68.0, 170.0), (80.0, 200.0), (150.0, 195.0), (170.0, 300.0)] {
        let half = cut_off(field) / 2.0;
        assert!(half <= 85.0, "{beam}/{field}: {half}");
        assert!(
            close(falloff(0.0, beam, field), 1.0),
            "{beam}/{field}: axis"
        );
        assert_eq!(
            falloff(half, beam, field),
            0.0,
            "{beam}/{field}: lit at the cut-off"
        );
        let mut last = 1.0;
        for i in 1..=200 {
            let now = falloff(half * i as f32 / 200.0, beam, field);
            assert!(now <= last + 1e-6, "{beam}/{field}: rises at step {i}");
            // Smooth where the beam is narrower than the widest field (141.7°).
            assert!(
                beam > 140.0 || last - now < 0.05,
                "{beam}/{field}: jumps at step {i}"
            );
            last = now;
        }
    }
}

// VIS-55: a cone that fades.

#[test]
fn vis_55_the_cone_widens_at_its_cut_off() {
    // A mover at 15°: field 19.5°, cut-off 23.4°; from a 0.12 m lens, 5 m on.
    let cut = cut_off(Kind::Mover.field_angle(15.0));
    assert!(close(cut, 23.4));
    let r = pool_radius(0.12, cut, 5.0);
    assert!(close(r, 0.06 + 5.0 * (11.7_f32).to_radians().tan()), "{r}");
    // Its rim is where the light is gone.
    assert_eq!(falloff(cut / 2.0, 15.0, 19.5), 0.0);
}

// VIS-56: a pool with a soft edge.

/// Bevy 0.20's spot falloff (bevy_pbr `pbr_lighting.wesl`, `spot_light`; `render/light.rs`
/// precomputes the scale and offset): a = saturate((cos φ − cos o) / (cos i − cos o)), then a².
fn bevy_spot(phi: f32, inner: f32, outer: f32) -> f32 {
    let scale = 1.0 / (inner.cos() - outer.cos()).max(1e-4);
    let a = ((phi.cos() - outer.cos()) * scale).clamp(0.0, 1.0);
    a * a
}

#[test]
fn vis_56_inner_and_outer_for_a_hard_and_a_soft_beam() {
    // A mover at 15° (hard) and a wash at 25° (soft), each ending 6 m on.
    for (lens, beam, field) in [(0.12, 15.0, 19.5), (0.20, 25.0, 50.0), (0.15, 30.0, 75.0)] {
        let d = 6.0;
        let (inner, outer) = pool_angles(lens, beam, field, d);
        // The outer angle reaches the cut-off's pool (VIS-36's radius at the cut-off).
        assert!(
            close(d * outer.tan(), pool_radius(lens, cut_off(field), d)),
            "{beam}: {outer}"
        );
        assert!(
            inner >= 0.0 && inner < outer && outer < std::f32::consts::FRAC_PI_2,
            "{beam}: {inner} {outer}"
        );
    }
    // A hard beam's edge is a narrower band than a soft beam's.
    let band = |lens, beam, field| {
        let (i, o) = pool_angles(lens, beam, field, 6.0);
        (o - i) / o
    };
    assert!(band(0.12, 15.0, 19.5) < band(0.20, 25.0, 50.0));
}

#[test]
fn vis_56_half_at_the_beam_angle_where_bevy_can_else_inner_0() {
    // Hard enough beams (softness up to about 1.5): exactly half at the beam angle.
    for (lens, beam, field, d) in [
        (0.12, 15.0, 19.5, 6.0),
        (0.10, 20.0, 30.0, 6.0),
        (0.12, 40.0, 52.0, 10.0),
        (0.12, 15.0, 19.5, 0.5),
    ] {
        let (inner, outer) = pool_angles(lens, beam, field, d);
        // The beam angle's edge on the surface, seen from the lens centre (the spot's place).
        let phi = pool_radius(lens, beam, d).atan2(d);
        let at = bevy_spot(phi, inner, outer);
        assert!((at - 0.5).abs() < 0.01, "{beam}/{field} at {d} m: {at}");
        assert!(close(bevy_spot(0.0, inner, outer), 1.0));
        assert_eq!(bevy_spot(outer + 0.001, inner, outer), 0.0);
    }
    // Softer beams: Bevy's falloff from the axis to the cut-off cannot fall to a half by the beam
    // angle, so the inner angle is 0, the softest pool it can draw, and the pool is brighter there.
    for (lens, beam, field, d) in [(0.20, 25.0, 50.0, 6.0), (0.15, 30.0, 75.0, 4.0)] {
        let (inner, outer) = pool_angles(lens, beam, field, d);
        assert_eq!(inner, 0.0, "{beam}/{field}");
        let phi = pool_radius(lens, beam, d).atan2(d);
        let at = bevy_spot(phi, inner, outer);
        assert!(at > 0.5 && at < 0.85, "{beam}/{field} at {d} m: {at}");
    }
}

#[test]
fn vis_56_the_power_spreads_with_the_beam() {
    assert!(close(pool_power(25.0), 1.0), "25° keeps today's power");
    let quarter = pool_power(50.0);
    assert!((quarter - 0.25).abs() < 0.01, "50°: {quarter}");
    let four = pool_power(12.5);
    assert!((four - 4.0).abs() < 0.05, "12.5°: {four}");
    // The solid angle of a 25° cone over its own.
    let omega = |a: f32| 1.0 - (a.to_radians() / 2.0).cos();
    assert!(close(pool_power(40.0), omega(25.0) / omega(40.0)));
    // A zoom out dims the pool.
    assert!(pool_power(10.0) > pool_power(20.0) && pool_power(20.0) > pool_power(60.0));
}

#[test]
fn vis_56_a_slanted_pool_is_lit_to_its_far_side() {
    // Bevy's falloff to a light's range, without the 1 / d².
    let lit = |d: f32, range: f32| (1.0 - (d / range).powi(4)).max(0.0).powi(2);
    // A wash at 45°, a spot at 60°, a beam almost level whose far edge never lands.
    for (near, len, far) in [
        (4.5_f32, 6.1_f32, 12.8_f32),
        (5.9, 8.1, 14.3),
        (4.0, 6.0, 400.0),
    ] {
        let (range, power) = pool_reach(near, len, far);
        let (was, is) = (lit(near, len + 1.0), lit(near, range) * power);
        assert!((was - is).abs() < 1e-3, "the near side: {was} {is}");
        // The fade to the range no longer eats the far side.
        let far = far.min(2.5 * len);
        assert!(lit(far, range) > 0.5 * lit(near, range), "{len} {far}");
        // An almost level beam: the range stops at 4.2 times the distance to the middle.
        assert!(range <= 4.2 * len + 1e-3, "{range}");
    }
}

#[test]
fn vis_56_a_pool_straight_down_keeps_its_middle_and_lights_its_rim() {
    let lit = |d: f32, range: f32| (1.0 - (d / range).powi(4)).max(0.0).powi(2);
    for (len, edge) in [(0.2, 0.21), (5.0, 5.1), (12.0, 12.6)] {
        // Every edge ray is longer than the middle one: the middle is the nearest place.
        let (range, power) = pool_reach(edge, len, edge);
        assert!(range >= len + 1.0, "{range}");
        assert!((lit(len, range) * power - lit(len, len + 1.0)).abs() < 1e-3);
        // FIX-104: the fade to the range takes little from the rim (at 12 m it left 0.18).
        let rim = |r: f32| lit(edge, r) / lit(len, r);
        assert!(rim(range) >= rim(len + 1.0) - 1e-6, "{len}");
        if len >= 5.0 {
            assert!(rim(range) > 0.85, "{len} {}", rim(range));
        }
    }
    // Nothing in the way and no length: still a number.
    let (range, power) = pool_reach(0.0, 0.0, 0.0);
    assert!(range.is_finite() && power.is_finite() && range > 0.0);
}
