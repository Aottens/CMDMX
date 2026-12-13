//! Plan coordinates to Bevy's axes, and the front view (VIS-10, VIS-12). The only place that knows
//! both: plan is x right as the audience sees it, y from the front edge to the back, z up; Bevy is
//! x right, y up, z toward the audience.

use bevy::math::{Mat4, Quat, Vec3, Vec4};
use bevy::transform::components::Transform;
use cmdmx_scene::Deck;

/// The camera's vertical field of view.
pub const FOV_Y: f32 = std::f32::consts::FRAC_PI_4;

/// Plan (x, y, z) to Bevy (x, z, -y).
pub fn to_bevy(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], p[2], -p[1])
}

/// VIS-37: Bevy (x, y, z) back to plan (x, -z, y).
pub fn to_plan(v: Vec3) -> [f32; 3] {
    [v.x, -v.z, v.y]
}

/// A body turned by plan `rot` (degrees, PLN-01): about Bevy's Y, so `turn(rot) * Vec3::X` is its
/// left-to-right axis, plan (cos rot, -sin rot, 0).
pub fn turn(rot_degrees: f32) -> Quat {
    Quat::from_rotation_y(-rot_degrees.to_radians())
}

/// VIS-23: a body as `cmdmx_scene::orient` hangs it: roll about its beam-facing z, then tilt about x,
/// then `rot` clockwise from above; `rot` alone is [`turn`].
pub fn orientation(rot: f32, tilt: f32, roll: f32) -> Quat {
    turn(rot) * Quat::from_rotation_x(tilt.to_radians()) * Quat::from_rotation_z(roll.to_radians())
}

/// VIS-23: the yoke turned by `pan` degrees about the body's beam axis, as `cmdmx_scene::aim`.
pub fn yoke(pan: f32) -> Quat {
    turn(pan)
}

/// VIS-23: the head turned by `tilt` degrees about the yoke's arms (its x axis).
pub fn head_tilt(tilt: f32) -> Quat {
    Quat::from_rotation_x(tilt.to_radians())
}

/// VIS-46: a GDTF part's own-frame matrix (row-major, offset in the last column) in the body's
/// Bevy frame: `C M C^-1`, with `C` the plan to Bevy map of [`to_bevy`].
pub fn part(m: [[f32; 4]; 4]) -> Transform {
    let c = Mat4::from_cols(
        Vec4::new(1.0, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 0.0, -1.0, 0.0),
        Vec4::new(0.0, 1.0, 0.0, 0.0),
        Vec4::W,
    );
    Transform::from_matrix(c * Mat4::from_cols_array_2d(&m).transpose() * c.inverse())
}

/// How far a mover's tilt pivot sits above its hanging point (and its lens below the pivot), in metres.
pub const PIVOT: f32 = 0.26;

/// VIS-23: where a mover's lens is, in plan: the head turns about the pivot, so the lens sits
/// PIVOT along the aim from a point PIVOT above the body's point.
pub fn mover_lens(at: [f32; 3], rot: f32, tilt: f32, roll: f32, pan: f32, head: f32) -> [f32; 3] {
    let up = cmdmx_scene::orient(rot, tilt, roll, [0.0, 0.0, PIVOT]);
    let d = cmdmx_scene::aim(rot, tilt, roll, pan, head);
    let [x, y, z] = at;
    [
        x + up[0] + PIVOT * d[0],
        y + up[1] + PIVOT * d[1],
        z + up[2] + PIVOT * d[2],
    ]
}

/// VIS-12: (eye, target) of the front view: from the audience on the room floor, 12 m from the
/// front edge, 1.7 m up, looking at the deck's centre.
pub fn front_view(deck: &Deck) -> (Vec3, Vec3) {
    (
        to_bevy([0.0, -12.0, 1.7 - deck.height]),
        to_bevy([0.0, deck.depth / 2.0, 0.0]),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, deprecated)]
mod tests {
    use super::*;
    use bevy::math::{Mat4, Quat, Vec3, Vec4Swizzles};
    use cmdmx_scene::Deck;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn vis_37_a_window_ray_turns_back_into_plan_axes() {
        for p in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [2.5, -3.0, 4.5],
        ] {
            let back = to_plan(to_bevy(p));
            assert!(
                back.iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-6),
                "{p:?} came back as {back:?}"
            );
        }
    }

    #[test]
    fn vis_10_plan_axes_to_bevy_axes() {
        assert!(
            close(to_bevy([1.0, 0.0, 0.0]), Vec3::X),
            "right stays right"
        );
        assert!(close(to_bevy([0.0, 0.0, 1.0]), Vec3::Y), "up is y");
        assert!(
            close(to_bevy([0.0, 1.0, 0.0]), Vec3::NEG_Z),
            "the back is away from the audience"
        );
        assert!(close(to_bevy([2.0, 3.0, 4.0]), Vec3::new(2.0, 4.0, -3.0)));
    }

    #[test]
    fn vis_10_rot_turns_a_body_as_plan_turns_its_cells() {
        // VIS-08: a body's left-to-right axis is (cos rot, -sin rot, 0) in plan.
        for rot in [0.0_f32, 90.0, 37.0, -120.0] {
            let (sin, cos) = rot.to_radians().sin_cos();
            let q: Quat = turn(rot);
            assert!(
                close(q * Vec3::X, to_bevy([cos, -sin, 0.0])),
                "rot {rot}: {:?}",
                q * Vec3::X
            );
            assert!(close(q * Vec3::Y, Vec3::Y), "rot {rot} keeps up");
        }
    }

    #[test]
    fn vis_23_the_drawn_body_hangs_as_orient_says() {
        for (rot, tilt, roll) in [(0.0, 0.0, 0.0), (90.0, 0.0, 0.0), (30.0, 45.0, -20.0)] {
            let q = orientation(rot, tilt, roll);
            for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]] {
                assert!(
                    close(
                        q * to_bevy(v),
                        to_bevy(cmdmx_scene::orient(rot, tilt, roll, v))
                    ),
                    "rot {rot} tilt {tilt} roll {roll}, {v:?}"
                );
            }
        }
        assert!(
            orientation(37.0, 0.0, 0.0).angle_between(turn(37.0)) < 1e-4,
            "rot alone is V1's turn"
        );
    }

    #[test]
    fn vis_23_the_drawn_head_points_where_aim_says() {
        // The yoke turns with pan, the head inside it with tilt; the lens looks along the head's -Y.
        for (rot, tilt, roll, pan, head) in [
            (0.0, 0.0, 0.0, 0.0, 90.0),
            (0.0, 0.0, 0.0, 90.0, 90.0),
            (45.0, 180.0, 0.0, -120.0, 60.0),
            (10.0, 30.0, 15.0, 200.0, -100.0),
        ] {
            let q = orientation(rot, tilt, roll) * yoke(pan) * head_tilt(head);
            let want = to_bevy(cmdmx_scene::aim(rot, tilt, roll, pan, head));
            assert!(
                close(q * Vec3::NEG_Y, want),
                "{rot} {tilt} {roll} pan {pan} tilt {head}: {:?}, want {want:?}",
                q * Vec3::NEG_Y
            );
        }
    }

    /// A hung test mover as `cmdmx_scene::gdtf::read` gives one: Base, Yoke (pan), Head (tilt),
    /// Beam; the head's own matrix tilted 30° so a part's rotation is not the identity.
    fn gdtf_mover() -> cmdmx_scene::gdtf::Fixture3d {
        use cmdmx_scene::gdtf::{Beam, BeamType, Fixture3d, Part};
        let at = |z: f32| {
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, z],
                [0.0, 0.0, 0.0, 1.0],
            ]
        };
        let (s, c) = 30.0_f32.to_radians().sin_cos();
        let tilted = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, c, -s, 0.0],
            [0.0, s, c, -0.2],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let part = |name: &str, parent, matrix| Part {
            name: name.into(),
            parent,
            matrix,
            model: None,
        };
        Fixture3d {
            parts: vec![
                part("Base", None, at(0.0)),
                part("Yoke", Some(0), at(-0.1)),
                part("Head", Some(1), tilted),
                part("Beam", Some(2), at(-0.15)),
            ],
            pan: Some(1),
            tilt: Some(2),
            beam: Some(Beam {
                part: 3,
                beam_angle: 20.0,
                field_angle: 30.0,
                radius: 0.07,
                beam_type: BeamType::Spot,
            }),
        }
    }

    #[test]
    fn vis_46_a_drawn_gdtf_part_sits_where_its_pose_says() {
        // Each part is drawn under the body's root at `part(pose)`; the beam part's -z (Bevy -Y)
        // is where `aim` says the beam goes, from where it says it starts.
        use bevy::transform::components::Transform;
        let f = gdtf_mover();
        let at = [1.0, 2.0, 5.0];
        for (rot, tilt, roll, pan, head) in [
            (0.0, 0.0, 0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0, 90.0, 90.0),
            (45.0, 180.0, 0.0, -120.0, 60.0),
            (10.0, 30.0, 15.0, 200.0, -100.0),
        ] {
            let root = Transform {
                translation: to_bevy(at),
                rotation: orientation(rot, tilt, roll),
                ..Transform::default()
            };
            let pose = f.pose(pan, head);
            let drawn = root * part(pose[3]);
            let (from, dir) = f.aim(rot, tilt, roll, pan, head).unwrap();
            let what = format!("{rot} {tilt} {roll} pan {pan} tilt {head}");
            assert!(
                close(drawn.translation, to_bevy(at) + to_bevy(from)),
                "{what}: drawn at {:?}, beam from {:?}",
                drawn.translation,
                to_bevy(at) + to_bevy(from)
            );
            assert!(
                close(drawn.rotation * Vec3::NEG_Y, to_bevy(dir)),
                "{what}: drawn {:?}, beam {:?}",
                drawn.rotation * Vec3::NEG_Y,
                to_bevy(dir)
            );
        }
    }

    #[test]
    fn vis_23_a_mover_beam_starts_at_its_drawn_lens() {
        // The head turns about the arms' pivot, PIVOT above the hanging point, so a tilted head
        // carries its lens away from the body's point; the beam starts where the lens is drawn.
        let at = [1.0, 2.0, 5.0];
        for (rot, tilt, roll, pan, head) in [
            (0.0, 0.0, 0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0, 0.0, 90.0),
            (45.0, 180.0, 0.0, -120.0, 60.0),
            (10.0, 30.0, 15.0, 200.0, -100.0),
        ] {
            let drawn = to_bevy(at)
                + orientation(rot, tilt, roll)
                    * (yoke(pan) * (Vec3::Y * PIVOT + head_tilt(head) * (Vec3::NEG_Y * PIVOT)));
            let want = to_bevy(mover_lens(at, rot, tilt, roll, pan, head));
            assert!(
                close(drawn, want),
                "{rot} {tilt} {roll} pan {pan} tilt {head}: drawn {drawn:?}, beam from {want:?}"
            );
        }
    }

    #[test]
    fn vis_12_front_view_from_the_audience_sees_the_whole_deck() {
        for deck in [
            Deck::default(),
            Deck::from_flags(Some("10x5"), Some("0.4")).unwrap(),
        ] {
            let (eye, target) = front_view(&deck);
            assert!(
                close(eye, to_bevy([0.0, -12.0, 1.7 - deck.height])),
                "eye 1.7 m above the room floor, 12 m from the front edge: {eye:?}"
            );
            let aspect = 1440.0 / 900.0;
            let clip = Mat4::perspective_rh(FOV_Y, aspect, 0.1, 1000.0)
                * Mat4::look_at_rh(eye, target, Vec3::Y);
            let (w, d) = (deck.width / 2.0, deck.depth);
            for corner in [[-w, 0.0, 0.0], [w, 0.0, 0.0], [-w, d, 0.0], [w, d, 0.0]] {
                let p = clip * to_bevy(corner).extend(1.0);
                let ndc = p.xyz() / p.w;
                assert!(
                    p.w > 0.0 && ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0,
                    "deck corner {corner:?} out of view: {ndc:?}"
                );
            }
        }
    }
}
