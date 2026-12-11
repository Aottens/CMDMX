//! VIS-12: the orbit camera, **F** (front view) and **P** (frame rate). Small enough to write here:
//! Bevy's own pan-orbit controller needs picking, which V1 leaves out.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::gestures::PinchGesture;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::view::Tonemapping;
use bevy::window::PrimaryWindow;
use cmdmx_scene::Deck;

use crate::view::{front_view, FOV_Y};

/// Radians of orbit per pixel of drag.
const ORBIT_SPEED: f32 = 0.005;
/// Zoom per scroll line (a factor on the distance).
const LINE_ZOOM: f32 = 0.9;
/// Highest and lowest elevation: never over the pole, so the view never flips.
const MAX_PITCH: f32 = 1.5;
const DISTANCE: (f32, f32) = (1.0, 200.0);

#[derive(Resource)]
pub struct ViewDeck(pub Deck);

/// The camera as a point and a spherical offset from it.
#[derive(Resource)]
pub struct Orbit {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    dist: f32,
}

impl Orbit {
    fn front(deck: &Deck) -> Orbit {
        let (eye, target) = front_view(deck);
        let d = eye - target;
        let dist = d.length().max(DISTANCE.0);
        Orbit {
            target,
            yaw: d.x.atan2(d.z),
            pitch: (d.y / dist).asin(),
            dist,
        }
    }

    fn eye(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        self.target + self.dist * Vec3::new(cp * sy, sp, cp * cy)
    }

    fn zoom(&mut self, factor: f32) {
        self.dist = (self.dist * factor).clamp(DISTANCE.0, DISTANCE.1);
    }
}

#[derive(Component)]
pub struct FpsText;

pub fn setup(mut commands: Commands, deck: Res<ViewDeck>) {
    let orbit = Orbit::front(&deck.0);
    commands.spawn((
        Camera3d::default(),
        // The default tonemapper needs LUT textures (more features); this one needs none.
        Tonemapping::AcesFitted,
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_Y,
            ..default()
        }),
        Transform::from_translation(orbit.eye()).looking_at(orbit.target, Vec3::Y),
    ));
    commands.insert_resource(orbit);
    commands.spawn((
        FpsText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.6, 0.9, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            right: px(8),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// Orbit (drag), pan (⇧-drag, trackpad scroll), zoom (wheel, pinch) and **F**.
pub fn drive(
    mut orbit: ResMut<Orbit>,
    deck: Res<ViewDeck>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut last: Local<Option<Vec2>>,
    mut wheel: MessageReader<MouseWheel>,
    mut pinch: MessageReader<PinchGesture>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        *orbit = Orbit::front(&deck.0);
    }
    // World metres per screen pixel at the target's distance.
    let per_px = 2.0 * orbit.dist * (FOV_Y / 2.0).tan() / window.height().max(1.0);
    let (right, up) = (camera.right(), camera.up());
    let mut pan = Vec2::ZERO;
    // The pointer's move in the window since the last frame (not raw device motion, so a tablet or
    // remote input drives it too).
    let cursor = window.cursor_position();
    let delta = match (*last, cursor) {
        (Some(a), Some(b)) => b - a,
        _ => Vec2::ZERO,
    };
    *last = cursor;
    if mouse.pressed(MouseButton::Left) {
        if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            pan += delta;
        } else {
            orbit.yaw -= delta.x * ORBIT_SPEED;
            orbit.pitch = (orbit.pitch + delta.y * ORBIT_SPEED).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }
    for w in wheel.read() {
        match w.unit {
            // A real mouse wheel zooms, a trackpad's two-finger drag pans.
            MouseScrollUnit::Line => orbit.zoom(LINE_ZOOM.powf(w.y)),
            MouseScrollUnit::Pixel => pan += Vec2::new(w.x, w.y),
        }
    }
    for p in pinch.read() {
        orbit.zoom((-p.0).exp());
    }
    orbit.target += pan_target(pan, *right, *up, per_px);
    camera.translation = orbit.eye();
    camera.look_at(orbit.target, Vec3::Y);
}

/// How far the target moves for a pan of `px` window pixels (x right, y down, as the cursor
/// moves): the scene goes with the pointer, so the target goes the other way.
fn pan_target(px: Vec2, right: Vec3, up: Vec3, per_px: f32) -> Vec3 {
    (up * px.y - right * px.x) * per_px
}

/// **P** shows or hides the frame rate; it is smoothed by the diagnostics plugin.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    diagnostics: Res<DiagnosticsStore>,
    mut fps: Single<(&mut Text, &mut Visibility), With<FpsText>>,
) {
    let (text, vis) = &mut *fps;
    if keys.just_pressed(KeyCode::KeyP) {
        **vis = match **vis {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
    if **vis != Visibility::Hidden {
        if let Some(v) = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
        {
            text.0 = format!("{v:.0} fps");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vis_12_shift_drag_moves_the_scene_with_the_pointer() {
        let cam = Transform::from_xyz(0.0, 2.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y);
        let (right, up) = (*cam.right(), *cam.up());
        // Drag down and to the right; the old target, seen from the moved camera, must follow.
        let moved = pan_target(Vec2::new(10.0, 10.0), right, up, 0.01);
        let seen = Vec3::ZERO - (cam.translation + moved);
        assert!(
            seen.dot(up) < 0.0,
            "a drag down moves the scene down: {seen:?}"
        );
        assert!(
            seen.dot(right) > 0.0,
            "a drag right moves the scene right: {seen:?}"
        );
    }
}
