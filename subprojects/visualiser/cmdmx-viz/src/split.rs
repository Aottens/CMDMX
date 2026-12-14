//! VIS-67..69 (V3f): the window's views. `cmdmx_scene::Views` decides what is where; this puts a
//! camera in each rectangle, keeps each view's own camera state, draws the lines, headings and the
//! current view's border, and the faint grid of an orthographic view.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ScalingMode, Viewport};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;
use cmdmx_scene::{Deck, Rect, ViewLayout, ViewType, Views, VIEW_TYPES};

use crate::camera::{rig_camera, Orbit, ViewDeck};
use crate::ui::{Click, Hot, Inspect, ACCENT, BACK, BUTTON, DIM, SIDEBAR_WIDTH, TEXT};
use crate::view::{to_bevy, FOV_Y};
use crate::Current;

/// The most views a layout has.
pub const MAX: usize = 4;
/// How far behind its centre an orthographic camera stands, metres.
const BACKOFF: f32 = 100.0;
/// Lowest and highest visible height of an orthographic view, metres.
const HEIGHT: (f32, f32) = (0.5, 500.0);
/// VIS-68: the grid reaches this far from the origin each way, metres.
const GRID_HALF: f32 = 30.0;
const GRID: Color = Color::srgb(0.16, 0.16, 0.2);
/// The inspector's width, as `ui` lays it out.
const INSPECTOR_WIDTH: f32 = 300.0;
/// Two clicks on a heading within this many seconds are a double-click (VIS-67).
const DOUBLE: f32 = 0.4;

/// An orthographic view's camera: the point it centres on (Bevy axes) and the metres it shows
/// from bottom to top.
#[derive(Clone, Copy, Debug)]
pub struct Ortho {
    pub centre: Vec3,
    pub height: f32,
}

impl Ortho {
    /// VIS-69: pans by `pan` window pixels (x right, y down: the scene goes with the pointer) and
    /// zooms by `zoom` (a factor on the height) so the point `at` pixels from the view's centre
    /// stays under the pointer; `vh` is the view's height in pixels.
    pub fn nav(&mut self, ty: ViewType, vh: f32, pan: Vec2, zoom: f32, at: Vec2) {
        let Some((d, u)) = ty.look() else { return };
        let (d, u) = (to_bevy(d), to_bevy(u));
        let right = d.cross(u);
        let k = self.height / vh.max(1.0);
        self.centre += (u * pan.y - right * pan.x) * k;
        if zoom != 1.0 {
            let h = (self.height * zoom).clamp(HEIGHT.0, HEIGHT.1);
            let dk = k - h / vh.max(1.0);
            self.centre += right * at.x * dk - u * at.y * dk;
            self.height = h;
        }
    }
}

/// One view's own camera: both kinds are kept, the type says which is used.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub orbit: Orbit,
    pub ortho: Ortho,
}

/// A view that opens: framed on the deck and `points`.
fn fresh(t: ViewType, deck: &Deck, points: &[[f32; 3]], aspect: f32) -> State {
    let ortho = t.frame(deck, points, aspect).map_or(
        Ortho {
            centre: Vec3::ZERO,
            height: 10.0,
        },
        |f| Ortho {
            centre: to_bevy(f.centre),
            height: f.height,
        },
    );
    State {
        orbit: Orbit::front(deck),
        ortho,
    }
}

/// The placed bodies' places: what a framed view takes in besides the deck.
pub fn points(cur: &Current) -> Vec<[f32; 3]> {
    (cur.scene.iter())
        .flat_map(|s| s.bodies.iter())
        .filter(|b| b.placed)
        .map(|b| b.at)
        .collect()
}

#[derive(Resource)]
pub struct Split {
    pub views: Views,
    /// The space between the sidebar and the inspector, logical pixels.
    pub area: Rect,
    states: [State; MAX],
    /// VIS-69: the view under the pointer; frozen while the left button is held.
    input: Option<usize>,
    /// VIS-68: the view whose list of types is open.
    pub menu: Option<usize>,
    heading: Option<(usize, f32)>,
}

impl Split {
    pub fn new(deck: &Deck) -> Split {
        Split {
            views: Views::default(),
            area: Rect {
                x: SIDEBAR_WIDTH,
                y: 0.0,
                w: 1092.0,
                h: 900.0,
            },
            states: [fresh(ViewType::Perspective, deck, &[], 1.0); MAX],
            input: None,
            menu: None,
            heading: None,
        }
    }

    pub fn rect(&self, slot: usize) -> Option<Rect> {
        (self.views.rects(self.area).into_iter())
            .find(|(s, _)| *s == slot)
            .map(|(_, r)| r)
    }

    pub fn ty(&self, slot: usize) -> Option<ViewType> {
        self.views.types().get(slot).copied()
    }

    /// VIS-69: the view that takes the pointer and the keys: the one under the pointer, else the
    /// current one.
    pub fn active(&self) -> usize {
        self.input.unwrap_or(self.views.current())
    }

    pub fn state_mut(&mut self, slot: usize) -> Option<&mut State> {
        self.states.get_mut(slot)
    }

    /// VIS-69: an orthographic view's visible height; `None` for Perspective.
    pub fn ortho_height(&self, slot: usize) -> Option<f32> {
        self.ty(slot)?.ortho().then_some(())?;
        self.states.get(slot).map(|s| s.ortho.height)
    }

    /// VIS-32: the view a `camera.view` moves: the current one if it is Perspective, else the first
    /// Perspective one that shows.
    pub fn perspective(&self) -> Option<usize> {
        let persp = |s: &usize| self.ty(*s) == Some(ViewType::Perspective);
        Some(self.views.current())
            .filter(persp)
            .or_else(|| (self.views.rects(self.area).into_iter().map(|r| r.0)).find(persp))
    }

    /// The view whose camera the lens glow and the march steps are worked out for.
    pub fn eye_slot(&self) -> usize {
        self.perspective().unwrap_or(self.views.current())
    }

    /// The window's ray through `cursor` (window logical pixels) in view `slot`, if the view shows.
    /// Bevy's viewport positions are the window's, the viewport's offset included.
    pub fn ray(
        &self,
        slot: usize,
        cam: &Camera,
        at: &GlobalTransform,
        cursor: Vec2,
    ) -> Option<([f32; 3], [f32; 3])> {
        self.rect(slot)?;
        crate::edit::ray(cam, at, cursor)
    }

    /// VIS-68, VIS-69: view `slot` starts again, framed.
    pub fn reframe(&mut self, slot: usize, deck: &Deck, points: &[[f32; 3]]) {
        let (Some(t), Some(s)) = (self.ty(slot), self.rect(slot)) else {
            return;
        };
        if let Some(state) = self.states.get_mut(slot) {
            *state = fresh(t, deck, points, s.w / s.h.max(1.0));
        }
    }

    /// VIS-68: a choice from the list.
    pub fn set_type(&mut self, slot: usize, t: ViewType, deck: &Deck, points: &[[f32; 3]]) {
        self.views.set_type(slot, t);
        self.menu = None;
        self.reframe(slot, deck, points);
    }

    /// VIS-67: a layout keeps each kept view's camera; a new view starts framed.
    pub fn set_layout(&mut self, l: ViewLayout, deck: &Deck, points: &[[f32; 3]]) {
        let from = self.views.set_layout(l);
        self.menu = None;
        let old = self.states;
        for (k, f) in from.into_iter().enumerate() {
            match f.and_then(|o| old.get(o)) {
                Some(s) => {
                    if let Some(n) = self.states.get_mut(k) {
                        *n = *s;
                    }
                }
                None => self.reframe(k, deck, points),
            }
        }
    }

    /// VIS-67, VIS-68: a click on a heading opens the list of types; a second within `DOUBLE`
    /// seconds makes the view the only one, or returns.
    pub fn heading_click(&mut self, slot: usize, now: f32) {
        if self
            .heading
            .is_some_and(|(s, t)| s == slot && now - t < DOUBLE)
        {
            self.heading = None;
            self.menu = None;
            self.views.double_click(slot);
        } else {
            self.heading = Some((slot, now));
            self.menu = if self.menu == Some(slot) {
                None
            } else {
                Some(slot)
            };
        }
    }
}

/// The camera of view `.0`.
#[derive(Component)]
pub struct ViewCam(pub usize);

pub type Cams<'w, 's> =
    Query<'w, 's, (&'static ViewCam, &'static Camera, &'static GlobalTransform)>;

/// The camera and place of view `slot`.
pub fn cam<'a>(q: &'a Cams, slot: usize) -> Option<(&'a Camera, &'a GlobalTransform)> {
    q.iter().find(|(v, ..)| v.0 == slot).map(|(_, c, g)| (c, g))
}

/// The 1 px lines between views (`.0`: 0 upright, 1 level), the lit border, a heading.
#[derive(Component)]
pub struct Line(usize);
#[derive(Component)]
pub struct Border;
#[derive(Component)]
pub struct Heading(usize, Option<ViewType>);

pub fn setup(mut commands: Commands, deck: Res<ViewDeck>) {
    let split = Split::new(&deck.0);
    for slot in 0..MAX {
        let at = (split.states.get(slot)).map_or(Transform::IDENTITY, |s| s.orbit.pose());
        commands.spawn((
            ViewCam(slot),
            rig_camera(at),
            Camera {
                order: slot as isize,
                is_active: slot == 0,
                ..default()
            },
            RenderLayers::layer(0),
        ));
    }
    // The UI lays out in the default UI camera's viewport: one over the whole window. HDR as the
    // views, so it draws on the texture they drew on (a plain one is its own, never cleared), and
    // no tonemapping of its own: the views have tonemapped already.
    commands.spawn((
        Camera2d,
        Camera {
            order: 100,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        bevy::camera::Hdr,
        // FIX-87: as the views (no MSAA), or it draws to a texture of its own.
        Msaa::Off,
        bevy::render::view::Tonemapping::None,
        IsDefaultUiCamera,
    ));
    let abs = || Node {
        position_type: PositionType::Absolute,
        display: Display::None,
        ..default()
    };
    for k in 0..2 {
        commands.spawn((Line(k), abs(), BackgroundColor(DIM)));
    }
    commands.spawn((
        Border,
        Node {
            border: UiRect::all(px(2)),
            ..abs()
        },
        BorderColor::all(ACCENT),
    ));
    for slot in 0..MAX {
        commands
            .spawn((
                Hot,
                Click::Heading(slot),
                Heading(slot, None),
                Node {
                    padding: UiRect::axes(px(6), px(2)),
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..abs()
                },
                BackgroundColor(BACK),
            ))
            .with_children(|h| {
                h.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
                // The chevron after the name: the fonts have no "▾", so it is a turned corner.
                h.spawn((
                    Node {
                        width: px(6),
                        height: px(6),
                        border: UiRect {
                            right: px(1),
                            bottom: px(1),
                            ..default()
                        },
                        margin: UiRect::bottom(px(3)),
                        ..default()
                    },
                    BorderColor::all(TEXT),
                    UiTransform::from_rotation(Rot2::degrees(45.0)),
                ));
            });
    }
    commands.insert_resource(split);
}

/// First after `pull`: the space the views fill, the view under the pointer (frozen while the left
/// button is held, so a drag stays in its view) and a press making a view current.
pub fn place(
    mut split: ResMut<Split>,
    inspect: Res<Inspect>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let w = window.width() - SIDEBAR_WIDTH - if inspect.0 { INSPECTOR_WIDTH } else { 0.0 };
    let area = Rect {
        x: SIDEBAR_WIDTH,
        y: 0.0,
        w: w.max(8.0),
        h: window.height().max(8.0),
    };
    if split.area != area {
        split.area = area;
    }
    if mouse.just_pressed(MouseButton::Left) || !mouse.pressed(MouseButton::Left) {
        let at = window
            .cursor_position()
            .and_then(|c| split.views.at(area, [c.x, c.y]));
        if split.input != at {
            split.input = at;
        }
        if let Some(s) = at.filter(|_| mouse.just_pressed(MouseButton::Left)) {
            split.views.click(s);
        }
    }
}

/// VIS-70: when a stage arrives (a file, a new show) the window takes its views and frames each.
/// Only on a new generation: the window's own change reaches the stage before the next pull, so
/// the stage already agrees then.
pub fn restore(
    mut split: ResMut<Split>,
    cur: Res<Current>,
    deck: Res<ViewDeck>,
    mut seen: Local<Option<u64>>,
) {
    if *seen == Some(cur.generation) {
        return;
    }
    *seen = Some(cur.generation);
    let (layout, types) = cur.stage.views();
    if (split.views.layout(), split.views.types()) == (layout, types) {
        return;
    }
    split.views = Views::restore(layout, types);
    split.menu = None;
    let pts = points(&cur);
    for slot in 0..MAX {
        split.reframe(slot, &deck.0, &pts);
    }
}

/// After the camera is driven: each visible view's viewport, pose, projection and layers; the
/// others' cameras off. Each is written only when it differs.
pub fn apply(
    split: Res<Split>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut cams: Query<(
        &ViewCam,
        &mut Camera,
        &mut Transform,
        &mut Projection,
        &mut RenderLayers,
    )>,
) {
    let rects = split.views.rects(split.area);
    let (scale, whole) = (window.scale_factor(), window.physical_size());
    for (v, mut cam, mut at, mut proj, mut layers) in &mut cams {
        let slot = v.0;
        let (Some(ty), Some((_, r)), Some(s)) = (
            split.ty(slot),
            rects.iter().find(|(k, _)| *k == slot),
            split.states.get(slot),
        ) else {
            if cam.is_active {
                cam.is_active = false;
            }
            continue;
        };
        if !cam.is_active {
            cam.is_active = true;
        }
        // Every view draws on one texture and a clear wipes all of it: only the first view shown
        // clears, the others draw over what it left.
        let clear = if rects.first().is_some_and(|(k, _)| *k == slot) {
            ClearColorConfig::Default
        } else {
            ClearColorConfig::None
        };
        if !matches!(
            (&cam.clear_color, &clear),
            (ClearColorConfig::Default, ClearColorConfig::Default)
                | (ClearColorConfig::None, ClearColorConfig::None)
        ) {
            cam.clear_color = clear;
        }
        // Whole physical pixels, edge to edge, so neighbours neither overlap nor leave a gap.
        let from = (Vec2::new(r.x, r.y) * scale).round().as_uvec2().min(whole);
        let to = (Vec2::new(r.x + r.w, r.y + r.h) * scale)
            .round()
            .as_uvec2()
            .min(whole);
        let size = to.saturating_sub(from).max(UVec2::ONE);
        let same = (cam.viewport.as_ref())
            .is_some_and(|v| v.physical_position == from && v.physical_size == size);
        if !same {
            cam.viewport = Some(Viewport {
                physical_position: from,
                physical_size: size,
                ..default()
            });
        }
        let (pose, want, lit) = match ty.look() {
            None => (s.orbit.pose(), None, RenderLayers::layer(0)),
            Some((d, u)) => (
                Transform::from_translation(s.ortho.centre - to_bevy(d) * BACKOFF)
                    .looking_at(s.ortho.centre, to_bevy(u)),
                Some(s.ortho.height),
                RenderLayers::from_layers(&[0, 1 + slot]),
            ),
        };
        if *at != pose {
            *at = pose;
        }
        let right = match (&*proj, want) {
            (Projection::Perspective(_), None) => true,
            (Projection::Orthographic(o), Some(h)) => {
                matches!(o.scaling_mode, ScalingMode::FixedVertical { viewport_height } if viewport_height == h)
            }
            _ => false,
        };
        if !right {
            *proj = match want {
                None => Projection::Perspective(PerspectiveProjection {
                    fov: FOV_Y,
                    ..default()
                }),
                Some(h) => Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::FixedVertical { viewport_height: h },
                    ..OrthographicProjection::default_3d()
                }),
            };
        }
        if *layers != lit {
            *layers = lit;
        }
    }
}

/// Puts a node on `r`, or hides it.
fn put(node: &mut Node, r: Option<Rect>) {
    let (display, [l, t, w, h]) = match r {
        Some(r) => (Display::Flex, [px(r.x), px(r.y), px(r.w), px(r.h)]),
        None => (
            Display::None,
            [node.left, node.top, node.width, node.height],
        ),
    };
    let now = (node.display, node.left, node.top, node.width, node.height);
    if now != (display, l, t, w, h) {
        (node.display, node.left, node.top, node.width, node.height) = (display, l, t, w, h);
    }
}

/// The lines between the views, the current view's border and the headings follow the rectangles.
pub fn chrome(
    split: Res<Split>,
    mut lines: Query<(&Line, &mut Node), (Without<Border>, Without<Heading>)>,
    mut border: Single<&mut Node, (With<Border>, Without<Line>, Without<Heading>)>,
    mut headings: Query<(&mut Heading, &mut Node, &Children), (Without<Line>, Without<Border>)>,
    mut texts: Query<&mut Text>,
) {
    let rects = split.views.rects(split.area);
    let a = split.area;
    let first = rects.first().map(|r| r.1);
    let many = rects.len() > 1;
    for (Line(k), mut n) in &mut lines {
        let r = match (k, first) {
            (0, Some(f)) if many => Some(Rect {
                x: f.x + f.w,
                y: a.y,
                w: 1.0,
                h: a.h,
            }),
            (1, Some(f)) if rects.len() == MAX => Some(Rect {
                x: a.x,
                y: f.y + f.h,
                w: a.w,
                h: 1.0,
            }),
            _ => None,
        };
        put(&mut n, r);
    }
    let current = split.views.current();
    let now = rects.iter().find(|r| r.0 == current).map(|r| r.1);
    put(&mut border, now.filter(|_| many));
    for (mut h, mut n, kids) in &mut headings {
        let r = rects.iter().find(|r| r.0 == h.0).map(|r| r.1);
        let (display, l, t) = match r {
            Some(r) => (Display::Flex, px(r.x + 6.0), px(r.y + 6.0)),
            None => (Display::None, n.left, n.top),
        };
        if (n.display, n.left, n.top) != (display, l, t) {
            (n.display, n.left, n.top) = (display, l, t);
        }
        let ty = split.ty(h.0).filter(|_| r.is_some());
        if ty.is_some() && h.1 != ty {
            h.1 = ty;
            for k in kids {
                if let (Some(t), Ok(mut text)) = (ty, texts.get_mut(*k)) {
                    t.name().clone_into(&mut text.0);
                }
            }
        }
    }
}

/// The list of the six types under the heading whose list is open.
#[derive(Component)]
pub struct Menu;

pub fn menu(mut commands: Commands, split: Res<Split>, mut open: Local<Option<(usize, Entity)>>) {
    if open.map(|o| o.0) == split.menu {
        return;
    }
    if let Some((_, e)) = open.take() {
        commands.entity(e).despawn();
    }
    let Some((slot, r)) = split.menu.and_then(|s| Some((s, split.rect(s)?))) else {
        return;
    };
    let now = split.ty(slot);
    let id = commands
        .spawn((
            Menu,
            Hot,
            Node {
                position_type: PositionType::Absolute,
                left: px(r.x + 6.0),
                top: px(r.y + 30.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(BACK),
            GlobalZIndex(5),
        ))
        .with_children(|m| {
            for t in VIEW_TYPES {
                m.spawn((
                    Click::Type(slot, t),
                    Node {
                        padding: UiRect::axes(px(10), px(3)),
                        ..default()
                    },
                    BackgroundColor(if Some(t) == now { BUTTON } else { Color::NONE }),
                ))
                .with_child((
                    Text::new(t.name()),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(if Some(t) == now { ACCENT } else { TEXT }),
                ));
            }
        })
        .id();
    *open = Some((slot, id));
}

/// VIS-68: the faint grid of each orthographic view, a line list on the layer only that view's
/// camera sees; built again when the view's type changes.
pub fn grids(
    mut commands: Commands,
    split: Res<Split>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<[Option<(Entity, ViewType)>; MAX]>,
    mut material: Local<Option<Handle<StandardMaterial>>>,
) {
    for (slot, have) in shown.iter_mut().enumerate() {
        let want = split.ty(slot).filter(|t| t.ortho());
        if have.map(|h| h.1) == want {
            continue;
        }
        if let Some((e, _)) = have.take() {
            commands.entity(e).despawn();
        }
        let Some(t) = want else { continue };
        let lines: Vec<[f32; 3]> = (t.grid(GRID_HALF).into_iter())
            .flat_map(|(a, b)| [to_bevy(a).to_array(), to_bevy(b).to_array()])
            .collect();
        let mut mesh = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; lines.len()]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, lines);
        let mat = material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: GRID,
                    unlit: true,
                    ..default()
                })
            })
            .clone();
        let id = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat),
                // The Top view's plane is the deck's top: 1 cm toward the camera so the lines do
                // not fight it (a line list takes no depth bias).
                Transform::from_translation(
                    t.look().map_or(Vec3::ZERO, |(d, _)| -to_bevy(d) * 0.01),
                ),
                RenderLayers::layer(1 + slot),
                bevy::light::NotShadowCaster,
            ))
            .id();
        *have = Some((id, t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vis_69_a_zoom_keeps_the_point_under_the_pointer() {
        let mut o = Ortho {
            centre: Vec3::new(1.0, 2.0, 3.0),
            height: 10.0,
        };
        let (vh, at) = (500.0, Vec2::new(120.0, -80.0));
        // Front looks along plan +y, up z: Bevy right is +x, up is +y.
        let under = |o: &Ortho| o.centre + Vec3::new(at.x, -at.y, 0.0) * (o.height / vh);
        let before = under(&o);
        o.nav(ViewType::Front, vh, Vec2::ZERO, 0.5, at);
        assert!((under(&o) - before).length() < 1e-4, "{:?}", under(&o));
        assert_eq!(o.height, 5.0);
    }

    #[test]
    fn vis_69_a_pan_moves_the_scene_with_the_pointer() {
        let mut o = Ortho {
            centre: Vec3::ZERO,
            height: 10.0,
        };
        // 50 px right and 50 px down on a 100 px high view: 5 m; the centre goes left and up.
        o.nav(
            ViewType::Front,
            100.0,
            Vec2::new(50.0, 50.0),
            1.0,
            Vec2::ZERO,
        );
        assert!(
            (o.centre - Vec3::new(-5.0, 5.0, 0.0)).length() < 1e-4,
            "{:?}",
            o.centre
        );
    }
}
