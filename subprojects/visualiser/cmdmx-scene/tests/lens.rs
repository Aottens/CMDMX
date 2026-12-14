//! Lenses that glow: `specs/modules/visualiser.md` VIS-81 (V3h). The lens's brightness as a factor
//! on its light's colour (linear, HDR: past 1 is past white). The bloom and the look are the run's.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::lens_glow;

/// On the lens's axis, looking into it (the cosine of the angle off the axis).
const AXIS: f32 = 1.0;
/// 90° off the axis, seen from the side.
const SIDE: f32 = 0.0;

#[test]
fn vis_81_a_lens_at_full_facing_the_camera_shines_past_white() {
    assert!(lens_glow(1.0, AXIS) > 1.0, "{}", lens_glow(1.0, AXIS));
}

#[test]
fn vis_81_a_lens_at_10_percent_only_glows() {
    let g = lens_glow(0.1, AXIS);
    assert!(g > 0.0 && g <= 1.0, "lit but not past white: {g}");
    assert!(
        (g - 0.1 * lens_glow(1.0, AXIS)).abs() < 1e-5,
        "grows with intensity"
    );
}

#[test]
fn vis_81_a_lens_seen_from_the_side_shines_least() {
    let (axis, half, side) = (
        lens_glow(1.0, AXIS),
        lens_glow(1.0, 0.5),
        lens_glow(1.0, SIDE),
    );
    assert!(side > 0.0, "still lit from the side: {side}");
    assert!(side <= 1.0, "no bloom from the side: {side}");
    assert!(side < half && half < axis, "{side} < {half} < {axis}");
    assert_eq!(
        lens_glow(1.0, -1.0),
        side,
        "from behind no more than the side"
    );
    assert_eq!(lens_glow(1.0, 2.0), axis, "facing is a cosine, clamped");
}

#[test]
fn vis_81_an_unlit_lens_is_dark() {
    assert_eq!(lens_glow(0.0, AXIS), 0.0);
    assert_eq!(lens_glow(0.0, SIDE), 0.0);
    assert_eq!(lens_glow(-0.5, AXIS), 0.0, "below 0 is unlit");
}
