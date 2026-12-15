//! VIS-12: the orbit camera, **F** (front view) and **P** (frame rate). Small enough to write here:
//! Bevy's own pan-orbit controller needs picking, which V1 leaves out.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::gestures::PinchGesture;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::Tonemapping;
use bevy::window::PrimaryWindow;
use cmdmx_scene::{drag_zoom, Deck, Nav, Quality};

use crate::split::Split;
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

/// VIS-32: a named camera position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Where the camera is now (a snapshot only; as a move it does nothing).
    Current,
    Front,
    Top,
    Side,
    Home,
}

impl View {
    pub fn parse(name: &str) -> Option<View> {
        Some(match name {
            "current" => View::Current,
            "front" => View::Front,
            "top" => View::Top,
            "side" => View::Side,
            "home" => View::Home,
            _ => return None,
        })
    }
}

/// A `camera.view` the window has yet to apply.
#[derive(Resource, Default)]
pub struct PendingView(pub Option<View>);

/// The camera a snapshot renders with, apart from the window's.
#[derive(Component)]
pub struct SnapCam;

/// The camera as a point and a spherical offset from it.
#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    dist: f32,
}

impl Orbit {
    pub fn front(deck: &Deck) -> Orbit {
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

    /// VIS-32: the camera of a named view; `None` for `Current`.
    pub fn of(view: View, deck: &Deck) -> Option<Orbit> {
        let mut o = Orbit::front(deck);
        match view {
            View::Current => return None,
            View::Front | View::Home => {}
            View::Top => {
                o.yaw = 0.0;
                o.pitch = MAX_PITCH;
            }
            View::Side => {
                o.yaw = std::f32::consts::FRAC_PI_2;
                o.pitch = 0.2;
            }
        }
        Some(o)
    }

    pub fn pose(&self) -> Transform {
        Transform::from_translation(self.eye()).looking_at(self.target, Vec3::Y)
    }

    pub fn eye(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        self.target + self.dist * Vec3::new(cp * sy, sp, cp * cy)
    }

    pub fn zoom(&mut self, factor: f32) {
        self.dist = (self.dist * factor).clamp(DISTANCE.0, DISTANCE.1);
    }
}

#[derive(Component)]
pub struct FpsText;

/// VIS-82: the tonemapper; keeps saturated colours. AgX is the alternative compared in the run: swap here.
const TONEMAP: Tonemapping = Tonemapping::TonyMcMapface;

/// The window's camera, and a snapshot's: one look.
pub fn rig_camera(at: Transform) -> impl Bundle {
    (
        Camera3d::default(),
        // FIX-87, VIS-71: FXAA, not 4x MSAA; MSAA cost each view a full-size multisampled target
        // and depth copy, ~15 ms with four views.
        (Msaa::Off, bevy::anti_alias::fxaa::Fxaa::default()),
        // VIS-81: HDR so a lens can shine past white, and the bloom that spreads it.
        bevy::camera::Hdr,
        Bloom {
            intensity: cmdmx_scene::BLOOM,
            ..Bloom::NATURAL
        },
        TONEMAP,
        // VIS-80: the beam shader clips each ray by what is in front of it, so it reads the depth.
        bevy::core_pipeline::prepass::DepthPrepass,
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_Y,
            ..default()
        }),
        at,
        // VIS-76: the haze; density 0 is no fog, the colour is set by `haze_fog`.
        DistanceFog {
            color: Color::BLACK,
            directional_light_color: Color::NONE,
            falloff: FogFalloff::Exponential { density: 0.0 },
            ..default()
        },
    )
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        FpsText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.6, 0.9, 0.6)),
        Node {
            // Bottom left, right of the sidebar (VIS-63).
            position_type: PositionType::Absolute,
            bottom: px(8),
            left: px(crate::ui::SIDEBAR_WIDTH + 8.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// VIS-12, VIS-69: in the view under the pointer: orbit (drag), pan (⇧-drag, trackpad scroll), zoom
/// (wheel, pinch) and **F**. An orthographic view never orbits: a drag on nothing pans, and a zoom
/// keeps the point under the pointer.
pub fn drive(
    mut split: ResMut<Split>,
    deck: Res<ViewDeck>,
    cur: Res<crate::Current>,
    mut pending: ResMut<PendingView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    edit: Res<crate::edit::Edit>,
    ui: Res<crate::ui::Over>,
    typing: Res<crate::ui::Typing>,
    tools: Res<crate::tools::Tools>,
    mut last: Local<Option<Vec2>>,
    mut wheel: MessageReader<MouseWheel>,
    mut pinch: MessageReader<PinchGesture>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let slot = split.active();
    if keys.just_pressed(KeyCode::KeyF) && !typing.active() {
        split.reframe(slot, &deck.0, &crate::split::points(&cur));
    }
    // VIS-32: a `camera.view`, once, in the first Perspective view.
    if let Some(o) = pending.0.take().and_then(|v| Orbit::of(v, &deck.0)) {
        if let Some(s) = split.perspective().and_then(|s| split.state_mut(s)) {
            s.orbit = o;
        }
    }
    // The pointer's move in the window since the last frame (not raw device motion, so a tablet or
    // remote input drives it too).
    let cursor = window.cursor_position();
    let delta = match (*last, cursor) {
        (Some(a), Some(b)) => b - a,
        _ => Vec2::ZERO,
    };
    *last = cursor;
    // VIS-64 (FIX-88): the wheel over the sidebar or inspector is theirs, not the view's.
    if ui.now() {
        wheel.clear();
        pinch.clear();
    }
    let (Some(rect), Some(ty)) = (split.rect(slot), split.ty(slot)) else {
        wheel.clear();
        pinch.clear();
        return;
    };
    let mut pan = Vec2::ZERO;
    let mut zoom = 1.0;
    let mut turn = Vec2::ZERO;
    // VIS-38: a drag that moves the selection does not move the camera.
    if mouse.pressed(MouseButton::Left) && !edit.grabbing() && !ui.pressed {
        // VIS-86: what the tool at work does with a drag.
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        match tools.tool().nav(ty.ortho(), shift) {
            Some(Nav::Orbit) => turn = delta,
            Some(Nav::Pan) => pan += delta,
            Some(Nav::Zoom) => zoom *= drag_zoom(delta.y),
            None => {}
        }
    }
    for w in wheel.read() {
        match w.unit {
            // A real mouse wheel zooms, a trackpad's two-finger drag pans.
            MouseScrollUnit::Line => zoom *= LINE_ZOOM.powf(w.y),
            MouseScrollUnit::Pixel => pan += Vec2::new(w.x, w.y),
        }
    }
    for p in pinch.read() {
        zoom *= (-p.0).exp();
    }
    let Some(s) = split.state_mut(slot) else {
        return;
    };
    if ty.ortho() {
        let from_centre = cursor.map_or(Vec2::ZERO, |c| {
            c - Vec2::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
        });
        s.ortho.nav(ty, rect.h, pan, zoom, from_centre);
        return;
    }
    let orbit = &mut s.orbit;
    // World metres per screen pixel at the target's distance.
    let per_px = 2.0 * orbit.dist * (FOV_Y / 2.0).tan() / rect.h.max(1.0);
    let at = orbit.pose();
    orbit.yaw -= turn.x * ORBIT_SPEED;
    orbit.pitch = (orbit.pitch + turn.y * ORBIT_SPEED).clamp(-MAX_PITCH, MAX_PITCH);
    orbit.zoom(zoom);
    orbit.target += pan_target(pan, *at.right(), *at.up(), per_px);
}

/// How far the target moves for a pan of `px` window pixels (x right, y down, as the cursor
/// moves): the scene goes with the pointer, so the target goes the other way.
fn pan_target(px: Vec2, right: Vec3, up: Vec3, per_px: f32) -> Vec3 {
    (up * px.y - right * px.x) * per_px
}

/// **P** shows or hides the frame rate; it is smoothed by the diagnostics plugin.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    typing: Res<crate::ui::Typing>,
    cur: Res<crate::Current>,
    diagnostics: Res<DiagnosticsStore>,
    mut fps: Single<(&mut Text, &mut Visibility), With<FpsText>>,
) {
    let (text, vis) = &mut *fps;
    if keys.just_pressed(KeyCode::KeyP) && !typing.active() {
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
            // VIS-83: the beam quality beside the frame rate.
            let q = match cur.stage.quality() {
                Quality::Full => "Full",
                Quality::Fast => "Fast",
            };
            text.0 = format!("{v:.0} fps · {q}");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn vis_32_the_views_by_name() {
        for (name, view) in [
            ("current", View::Current),
            ("front", View::Front),
            ("top", View::Top),
            ("side", View::Side),
            ("home", View::Home),
        ] {
            assert_eq!(View::parse(name), Some(view));
        }
        assert_eq!(View::parse("sideways"), None);
    }

    #[test]
    fn vis_32_each_view_has_its_own_camera() {
        let deck = Deck::default();
        let eye = |v: View| Orbit::of(v, &deck).map(|o| o.eye());
        assert_eq!(
            eye(View::Current),
            None,
            "current keeps the camera where it is"
        );
        let (front, top, side, home) = (
            eye(View::Front).unwrap(),
            eye(View::Top).unwrap(),
            eye(View::Side).unwrap(),
            eye(View::Home).unwrap(),
        );
        assert_eq!(home, Orbit::front(&deck).eye(), "home is the start view");
        assert!(front.z > 0.0, "front: from the audience: {front:?}");
        assert!(top.y > 10.0, "top: high above the stage: {top:?}");
        assert!(side.x > 5.0, "side: from the audience's right: {side:?}");
        assert!(front != top && top != side && side != front);
    }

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
