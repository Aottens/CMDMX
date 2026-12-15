//! VIS-86..89 (V3i): the window's side of the tools: the keys, the ghost while placing, the click
//! that places, the pointer and the hint line. Every decision is `cmdmx_scene`'s (`Tool`, `spot`,
//! `place`, `hint`); this draws it and sends the part.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::asset::RenderAssetUsages;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};
use cmdmx_scene::{
    drop_line, hint as hint_text, mesh_bounds, model_at, new_part, place, spot, tool_key, At, Item,
    Part, Placing, Pointer, Scene, Shape, Spot, Tool, ToolKey, OWN_GRID,
};

use crate::edit::{note, Edit};
use crate::split::{cam, Cams, Split};
use crate::ui::{Import, Over, Typing, ACCENT, BACK, DIM};
use crate::view::to_bevy;
use crate::{server, Current, Link};

/// VIS-86, VIS-87: the tool at work and Add's list.
#[derive(Resource, Default, Deref, DerefMut)]
pub struct Tools(pub cmdmx_scene::Tools);

/// VIS-88: where the part being placed would stand now; `None` when it is not placing, the pointer
/// is over the UI or no view, or its ray lands nowhere.
#[derive(Resource, Default)]
pub struct Aim(pub Option<Spot>);

/// VIS-88: the grid a place snaps to; ⌘ places freely (VIS-38).
fn grid(cur: &Current, cmd: bool) -> Option<f32> {
    (!cmd).then(|| cur.scene.as_ref().map_or(OWN_GRID, Scene::grid))
}

/// VIS-86, VIS-87: V O H Z pick a tool, **+** opens Add's list, Esc (or a right-click while
/// placing) picks Select, Space lends Pan. Not while a field is typed in or ⌘ or Ctrl is held.
pub fn keys(
    mut tools: ResMut<Tools>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    typing: Res<Typing>,
    mut events: MessageReader<KeyboardInput>,
) {
    let typing = typing.active();
    tools.space(keys.pressed(KeyCode::Space) && !typing);
    if typing {
        events.clear();
        return;
    }
    if keys.just_pressed(KeyCode::Escape)
        || (mouse.just_pressed(MouseButton::Right) && matches!(tools.tool(), Tool::Place(_)))
    {
        tools.escape();
    }
    if keys.any_pressed([
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ]) {
        events.clear();
        return;
    }
    for (code, ch) in [
        (KeyCode::KeyV, 'v'),
        (KeyCode::KeyO, 'o'),
        (KeyCode::KeyH, 'h'),
        (KeyCode::KeyZ, 'z'),
    ] {
        if let (true, Some(ToolKey::Tool(t))) = (keys.just_pressed(code), tool_key(ch)) {
            tools.pick(t);
        }
    }
    for ev in events.read() {
        if let (ButtonState::Pressed, false, Key::Character(c)) =
            (ev.state, ev.repeat, &ev.logical_key)
        {
            if c.chars().next().and_then(tool_key) == Some(ToolKey::Add) {
                tools.toggle_list();
            }
        }
    }
}

/// VIS-88: where the pointer's ray puts the part, in the view under it.
pub fn aim(
    tools: Res<Tools>,
    cur: Res<Current>,
    ui: Res<Over>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    split: Res<Split>,
    cams: Cams,
    mut aim: ResMut<Aim>,
) {
    let now = (|| {
        if !matches!(tools.tool(), Tool::Place(_)) || ui.now() {
            return None;
        }
        let slot = split.active();
        let (cam, at) = cam(&cams, slot)?;
        let (c, r) = (window.cursor_position()?, split.rect(slot)?);
        if c.x < r.x || c.y < r.y || c.x > r.x + r.w || c.y > r.y + r.h {
            return None;
        }
        let (from, dir) = split.ray(slot, cam, at, c)?;
        let cmd = keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
        spot(&cur.stage, from, dir, split.ty(slot)?, grid(&cur, cmd))
    })();
    if aim.0 != now {
        aim.0 = now;
    }
}

/// VIS-88: the left button let go over a view (or Return: the middle of the current view) while
/// placing: one `server::add`, selected; back to Select unless ⇧ is held.
pub fn commit(
    mut tools: ResMut<Tools>,
    aim: Res<Aim>,
    import: Res<Import>,
    link: Res<Link>,
    mut edit: ResMut<Edit>,
    cur: Res<Current>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    typing: Res<Typing>,
    split: Res<Split>,
    cams: Cams,
) {
    let Tool::Place(what) = tools.tool() else {
        return;
    };
    let held = |k: [KeyCode; 2]| keys.any_pressed(k);
    let shift = held([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let at = if mouse.just_released(MouseButton::Left) {
        aim.0.clone()
    } else if !typing.active() && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        (|| {
            let slot = split.views.current();
            let ((cam, at), r) = (cam(&cams, slot)?, split.rect(slot)?);
            let centre = Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
            let (from, dir) = split.ray(slot, cam, at, centre)?;
            let cmd = held([KeyCode::SuperLeft, KeyCode::SuperRight]);
            spot(&cur.stage, from, dir, split.ty(slot)?, grid(&cur, cmd))
        })()
    } else {
        None
    };
    let Some(at) = at else { return };
    let id = uuid::Uuid::new_v4().to_string();
    let made = match what {
        Placing::Kind(label) => place(label, &at, id.clone()).map(|p| (p, None)),
        Placing::Model => import.pending.as_ref().filter(|_| at.ok).map(|m| {
            let o = (mesh_bounds(&m.bytes, 1.0)).map_or(at.at, |b| model_at(at.at, b));
            let part = Part {
                id: id.clone(),
                name: m.name.clone(),
                at: At {
                    x: o[0],
                    y: o[1],
                    z: o[2],
                },
                rot: 0.0,
                tilt: 0.0,
                roll: 0.0,
                colour: None,
                shape: Shape::Mesh {
                    file: m.file.clone(),
                    scale: 1.0,
                },
            };
            (part, Some(m.bytes.clone()))
        }),
    };
    let Some((part, bytes)) = made else { return };
    match server::add(&link.0, part, bytes) {
        Ok(()) => {
            edit.selection.click(Some(Item::Part(id)), false);
            tools.placed(shift);
        }
        Err(e) => note(&link.0, &e),
    }
}

/// VIS-88: the ghost of the part being placed.
#[derive(Component)]
pub struct Ghost;
/// VIS-89: the hint line's bar, and its text.
#[derive(Component)]
pub struct HintBar;
#[derive(Component)]
pub struct HintText;

const GHOST_ALPHA: f32 = 0.35;
const RED: Color = Color::srgb(0.9, 0.15, 0.1);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Ghost,
        NotShadowCaster,
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: ACCENT.with_alpha(GHOST_ALPHA),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
    ));
    commands
        .spawn((
            HintBar,
            Node {
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_child((
            HintText,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(DIM),
            Node {
                padding: UiRect::axes(px(10), px(4)),
                ..default()
            },
            BackgroundColor(BACK),
        ));
}

/// A part's own triangles as a mesh, as `rig::rebuild` builds them.
fn part_mesh(part: &Part) -> Mesh {
    let (pos, idx) = part.triangles();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        pos.into_iter().map(to_bevy).collect::<Vec<_>>(),
    )
    .with_inserted_indices(Indices::U32(idx))
    .with_duplicated_vertices();
    mesh.compute_flat_normals();
    mesh
}

/// VIS-88: the ghost at the spot, translucent in the accent colour, red where nothing can be placed;
/// a bar's line down to its mark.
pub fn ghost(
    tools: Res<Tools>,
    aim: Res<Aim>,
    import: Res<Import>,
    mut gizmos: Gizmos,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ghost: Single<
        (
            &mut Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        With<Ghost>,
    >,
    mut shown: Local<Option<(Placing, String)>>,
    mut bounds: Local<Option<([f32; 3], [f32; 3])>>,
    mut red: Local<Option<bool>>,
) {
    let (mesh, mat, tf, vis) = &mut *ghost;
    let (Tool::Place(what), Some(spot)) = (tools.tool(), aim.0.as_ref()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let key = (
        what,
        (import.pending.as_ref()).map_or(String::new(), |m| m.file.clone()),
    );
    let fresh = shown.as_ref() != Some(&key);
    let colour = if spot.ok { ACCENT } else { RED };
    match what {
        Placing::Kind(label) => {
            let Some(part) = new_part(label, "ghost".into(), spot.at) else {
                vis.set_if_neq(Visibility::Hidden);
                return;
            };
            if fresh {
                mesh.0 = meshes.add(part_mesh(&part));
            }
            tf.translation = to_bevy([part.at.x, part.at.y, part.at.z]);
            tf.scale = Vec3::ONE;
            if let Some((a, b)) = drop_line(&part, spot) {
                gizmos.line(to_bevy(a), to_bevy(b), colour);
                let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                gizmos.circle(Isometry3d::new(to_bevy(b), flat), 0.15, colour);
            }
        }
        Placing::Model => {
            // The model's bounds, as a box.
            if fresh {
                *bounds = (import.pending.as_ref()).and_then(|m| mesh_bounds(&m.bytes, 1.0));
                mesh.0 = meshes.add(Cuboid::default());
            }
            let Some((lo, hi)) = *bounds else {
                vis.set_if_neq(Visibility::Hidden);
                return;
            };
            let mut mid = model_at(spot.at, (lo, hi));
            let mut size = [0.0; 3];
            for ((m, s), (l, h)) in mid.iter_mut().zip(&mut size).zip(lo.iter().zip(&hi)) {
                *m += (l + h) / 2.0;
                *s = h - l;
            }
            tf.translation = to_bevy(mid);
            tf.scale = to_bevy(size).abs().max(Vec3::splat(0.01));
        }
    }
    if fresh {
        *shown = Some(key);
    }
    if *red != Some(!spot.ok) {
        *red = Some(!spot.ok);
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color = colour.with_alpha(GHOST_ALPHA);
        }
    }
    vis.set_if_neq(Visibility::Inherited);
}

/// VIS-86: the pointer the tool shows; the arrow over the UI.
pub fn pointer(
    tools: Res<Tools>,
    ui: Res<Over>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let want = if ui.now() {
        Pointer::Arrow
    } else {
        tools.tool().pointer(mouse.pressed(MouseButton::Left))
    };
    let icon = CursorIcon::from(match want {
        Pointer::Arrow => SystemCursorIcon::Default,
        Pointer::Open => SystemCursorIcon::Grab,
        Pointer::Closed => SystemCursorIcon::Grabbing,
        Pointer::Cross => SystemCursorIcon::Crosshair,
    });
    let (entity, now) = *window;
    if now != Some(&icon) {
        commands.entity(entity).insert(icon);
    }
}

/// VIS-89: the hint under the current view; nothing for Select.
pub fn hint(
    tools: Res<Tools>,
    aim: Res<Aim>,
    split: Res<Split>,
    mut bar: Single<(&mut Node, &mut Visibility), With<HintBar>>,
    mut text: Single<&mut Text, With<HintText>>,
) {
    let slot = split.views.current();
    let line = (split.ty(slot).zip(split.rect(slot)))
        .and_then(|(ty, r)| hint_text(tools.tool(), ty.ortho(), aim.0.as_ref()).map(|t| (t, r)));
    let (node, vis) = &mut *bar;
    let Some((line, r)) = line else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    // A strip along the view's bottom edge, clear of the frame rate at the left.
    let (left, top, width) = (px(r.x), px(r.y + r.h - 34.0), px(r.w));
    if (node.left, node.top, node.width) != (left, top, width) {
        (node.left, node.top, node.width) = (left, top, width);
    }
    if text.0 != line {
        text.0 = line;
    }
    vis.set_if_neq(Visibility::Inherited);
}
