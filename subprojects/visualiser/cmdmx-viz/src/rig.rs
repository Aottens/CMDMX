//! VIS-10, VIS-11 and VIS-03's status text: the stage, a body per fixture, its lens, beam cone and
//! pool of light. The rig is spawned again when the scene's structure changes and only recoloured
//! when just the light does. Plan coordinates are turned into Bevy's in `view.rs` only.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::asset::io::memory::Dir;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use cmdmx_scene::{aim, Body, Deck, Kind, Light, Part, Scene, Shape, Stage, DEFAULT_PITCH};
use std::path::Path;

use crate::view::{head_tilt, mover_lens, orientation, to_bevy, yoke, PIVOT};
use crate::Current;

/// The ambient light (cd/m²): low, so pools of light show.
pub const AMBIENT: f32 = 300.0;
/// A beam cone's brightness at full intensity (additive, so overlaps add up); tuned in the run.
const BEAM_GAIN: f32 = 0.05;
/// A pool's luminous power in lumens at full intensity (Bevy counts a spot light's lumens as if it
/// shone all ways, so this is high); tuned in the run.
const POOL_LUMENS: f32 = 10_000_000.0;
/// Lights and beams while the daemon is gone.
const DIMMED: f32 = 0.3;
const DARK_LENS: Color = Color::srgb(0.02, 0.02, 0.02);

/// Everything the rebuild spawns at top level, so one query removes it.
#[derive(Component)]
pub struct Rig;
/// An emitter's place in the scene: the body's index, and the cell when it has cells.
#[derive(Component, Clone, Copy)]
pub struct Emit {
    body: usize,
    cell: Option<usize>,
}
/// A mover's yoke (the arms), turned by its body's pan; holds the body's index.
#[derive(Component)]
pub struct Yoke(usize);
/// A mover's head, turned by its body's tilt inside the yoke; holds the body's index.
#[derive(Component)]
pub struct HeadPart(usize);
#[derive(Component)]
pub struct Lens;
#[derive(Component)]
pub struct BeamCone;
#[derive(Component)]
pub struct Pool;
/// The point (Bevy axes) an unplaced fixture's number label hangs on.
#[derive(Component)]
pub struct Label(Vec3);
#[derive(Component)]
pub struct StatusBox;
#[derive(Component)]
pub struct StatusText;

/// VIS-30: the glTF models of the stage's Meshes, read by the `stage://` asset source.
#[derive(Resource)]
pub struct Models(pub Dir);

#[derive(Resource)]
pub struct Look {
    metal: Handle<StandardMaterial>,
    cone: Handle<Mesh>,
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Look {
        metal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.3, 0.32),
            perceptual_roughness: 0.6,
            ..default()
        }),
        // Apex up, base down, 1 m tall with a 1 m base radius: scaled per beam.
        cone: meshes.add(Cone::new(1.0, 1.0)),
    });
    commands
        .spawn((
            StatusBox,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_child((
            StatusText,
            Text::new("CMDMX is not running"),
            TextFont {
                font_size: FontSize::Px(36.0),
                ..default()
            },
            TextColor(Color::srgb(0.8, 0.8, 0.8)),
        ));
}

/// VIS-03: "CMDMX is not running" big in the middle without a scene, small at the top over a
/// dimmed last scene after a drop; gone while connected. VIS-22: the network source's status
/// (a silent line) small at the top.
pub fn status(
    current: Res<Current>,
    mut boxed: Single<(&mut Visibility, &mut Node), With<StatusBox>>,
    mut text: Single<(&mut Text, &mut TextFont), With<StatusText>>,
) {
    let (vis, node) = &mut *boxed;
    let (text, font) = &mut *text;
    let (visible, big) = (
        !current.connected || !current.status.is_empty() || !current.stage_note.is_empty(),
        !current.connected && current.scene.is_none(),
    );
    // VIS-31: the stage file's note joins the network status.
    let said: std::borrow::Cow<str> =
        match (current.connected, &current.status, &current.stage_note) {
            (false, ..) => "CMDMX is not running".into(),
            (_, s, n) if n.is_empty() => s.as_str().into(),
            (_, s, n) if s.is_empty() => n.as_str().into(),
            (_, s, n) => format!("{s} · {n}").into(),
        };
    if text.0 != *said {
        said.as_ref().clone_into(&mut text.0);
    }
    **vis = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    node.align_items = if big {
        AlignItems::Center
    } else {
        AlignItems::Start
    };
    node.padding.top = if big { Val::ZERO } else { px(12) };
    font.font_size = FontSize::Px(if big { 36.0 } else { 16.0 });
}

/// Same stage, same bodies at the same places: only the light may differ.
fn same_structure(a: &Scene, b: &Scene) -> bool {
    a.deck == b.deck
        && a.bodies.len() == b.bodies.len()
        && a.bodies.iter().zip(&b.bodies).all(|(x, y)| {
            (
                x.id, x.number, x.kind, x.placed, x.at, x.rot, x.tilt, x.roll,
            ) == (
                y.id, y.number, y.kind, y.placed, y.at, y.rot, y.tilt, y.roll,
            ) && x.cells.len() == y.cells.len()
                && x.cells.iter().zip(&y.cells).all(|(c, d)| c.at == d.at)
        })
}

pub fn rebuild(
    mut commands: Commands,
    current: Res<Current>,
    look: Res<Look>,
    models: Res<Models>,
    assets: Res<AssetServer>,
    mut view: ResMut<crate::camera::ViewDeck>,
    mut built: Local<Option<(Scene, Vec<Part>)>>,
    old: Query<Entity, With<Rig>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(scene) = &current.scene else { return };
    let parts = current.stage.parts();
    if built
        .as_ref()
        .is_some_and(|b| b.1 == parts && same_structure(&b.0, scene))
    {
        return;
    }
    let deck = current.stage.deck();
    if view.0 != deck {
        view.0 = deck;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    spawn_stage(
        &mut commands,
        &mut meshes,
        &mut materials,
        &models.0,
        &assets,
        &current.stage,
    );
    for (i, b) in scene.bodies.iter().enumerate() {
        spawn_body(&mut commands, &mut meshes, &mut materials, &look, i, b);
    }
    *built = Some((scene.clone(), parts.to_vec()));
}

/// VIS-30: a part's colour, `#rrggbb`; anything else is ignored.
fn parse_colour(c: &str) -> Option<Color> {
    let h = c.strip_prefix('#').filter(|h| h.len() == 6)?;
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// VIS-30: the room floor (40 x 40 m, grey) just under the stage, and each of its parts.
fn spawn_stage(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &Dir,
    assets: &AssetServer,
    stage: &Stage,
) {
    let grey = |g: f32| StandardMaterial {
        base_color: Color::srgb(g, g, g),
        perceptual_roughness: 1.0,
        ..default()
    };
    let deck: Deck = stage.deck();
    // 5 mm lower, so it does not z-fight a room's floor or a deck's bottom.
    commands.spawn((
        Rig,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(grey(0.3))),
        Transform::from_translation(to_bevy([0.0, deck.depth / 2.0, -deck.height - 0.005])),
    ));
    for part in stage.parts() {
        let mut at = Transform {
            translation: to_bevy([part.at.x, part.at.y, part.at.z]),
            rotation: orientation(part.rot, part.tilt, part.roll),
            ..default()
        };
        if let Shape::Mesh { file, scale } = &part.shape {
            // A missing model is skipped; a bad one is only logged by Bevy.
            let Some(bytes) = stage.model(file) else {
                continue;
            };
            models.insert_asset(Path::new(file), bytes.to_vec());
            at.scale = Vec3::splat(*scale);
            let path = GltfAssetLabel::Scene(0).from_asset(format!("stage://{file}"));
            commands.spawn((Rig, WorldAssetRoot(assets.load(path)), at));
            continue;
        }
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
        let base = match part.shape {
            Shape::Screen { .. } => grey(1.0),
            Shape::LedWall { .. } => grey(0.02),
            Shape::Truss { .. } | Shape::Pipe { .. } => StandardMaterial {
                base_color: Color::srgb(0.3, 0.3, 0.32),
                metallic: 0.8,
                perceptual_roughness: 0.4,
                ..default()
            },
            Shape::Room { .. } => grey(0.5),
            Shape::Deck { .. } => grey(0.35),
            Shape::Box { .. } => grey(0.42),
            _ => grey(0.28),
        };
        let base = StandardMaterial {
            base_color: part
                .colour
                .as_deref()
                .and_then(parse_colour)
                .unwrap_or(base.base_color),
            ..base
        };
        commands.spawn((
            Rig,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(base)),
            at,
        ));
    }
}

/// Distance between a bar's cells, or the default pitch.
fn pitch(b: &Body) -> f32 {
    match (b.cells.first(), b.cells.get(1)) {
        (Some(p), Some(q)) => Vec3::from(p.at).distance(Vec3::from(q.at)).max(0.001),
        _ => DEFAULT_PITCH,
    }
}

/// The body's shape above its lens plane: (mesh, centre) pairs, to scale in metres.
fn shape(b: &Body) -> Vec<(Mesh, Vec3)> {
    let at = |x, y, z| Vec3::new(x, y, z);
    match b.kind {
        // The base, on the truss side; the yoke and the head are spawned apart, they turn.
        Kind::Mover => vec![(Cuboid::new(0.36, 0.1, 0.22).into(), at(0.0, 0.49, 0.0))],
        Kind::Wash => vec![(Cylinder::new(0.14, 0.3).into(), at(0.0, 0.16, 0.0))],
        Kind::Bar => {
            let len = if b.cells.is_empty() {
                1.0
            } else {
                b.cells.len() as f32 * pitch(b)
            };
            vec![(Cuboid::new(len, 0.08, 0.1).into(), at(0.0, 0.05, 0.0))]
        }
        Kind::Dimmer => vec![(Cylinder::new(0.12, 0.25).into(), at(0.0, 0.135, 0.0))],
        Kind::Other => vec![(Cuboid::new(0.25, 0.25, 0.25).into(), at(0.0, 0.135, 0.0))],
    }
}

fn spawn_body(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    look: &Look,
    index: usize,
    b: &Body,
) {
    let root = Transform {
        translation: to_bevy(b.at),
        rotation: orientation(b.rot, b.tilt, b.roll),
        ..default()
    };
    // (where the lens sits along the body's axis, the plan point it shines from, its lens)
    let p = pitch(b);
    let n = b.cells.len() as f32;
    let emitters: Vec<(Emit, f32, [f32; 3], Mesh)> = if b.cells.is_empty() {
        let lens = match b.kind {
            Kind::Bar => Cuboid::new(0.9, 0.01, 0.06).into(),
            Kind::Wash => Cylinder::new(0.12, 0.01).into(),
            Kind::Other => Cylinder::new(0.08, 0.01).into(),
            _ => Cylinder::new(0.1, 0.01).into(),
        };
        vec![(
            Emit {
                body: index,
                cell: None,
            },
            0.0,
            b.at,
            lens,
        )]
    } else {
        (b.cells.iter().enumerate())
            .map(|(k, c)| {
                // PLN-27: along the body's own axis, as the scene lays the cells out.
                let dx = (k as f32 - (n - 1.0) / 2.0) * p;
                let lens = Cuboid::new((p * 0.8).max(0.02), 0.01, 0.06).into();
                (
                    Emit {
                        body: index,
                        cell: Some(k),
                    },
                    dx,
                    c.at,
                    lens,
                )
            })
            .collect()
    };
    let beam = |g: f32| StandardMaterial {
        base_color: Color::linear_rgb(g, g, g),
        unlit: true,
        ..default()
    };
    let mut beams = Vec::new();
    let mut root = commands.spawn((Rig, root, Visibility::default()));
    root.with_children(|c| {
        for (m, at) in shape(b) {
            c.spawn((
                Mesh3d(meshes.add(m)),
                MeshMaterial3d(look.metal.clone()),
                Transform::from_translation(at),
            ));
        }
        let mut lenses = Vec::new();
        for (emit, dx, _, lens) in emitters {
            lenses.push((
                Lens,
                emit,
                Mesh3d(meshes.add(lens)),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: DARK_LENS,
                    unlit: true,
                    ..default()
                })),
                Transform::from_translation(Vec3::new(dx, 0.0, 0.0)),
            ));
            beams.push(emit);
        }
        if b.kind != Kind::Mover {
            for l in lenses {
                c.spawn(l);
            }
            return;
        }
        // A mover: the arms turn with pan about the beam axis (local Y); the head, with its lens,
        // turns with tilt about the arms' pivot (local X at their height).
        let pivot = PIVOT;
        let arm = |x| (Cuboid::new(0.03, 0.36, 0.08), Vec3::new(x, pivot, 0.0));
        c.spawn((Yoke(index), Transform::default(), Visibility::default()))
            .with_children(|y| {
                for (m, at) in [arm(-0.17), arm(0.17)] {
                    y.spawn((
                        Mesh3d(meshes.add(m)),
                        MeshMaterial3d(look.metal.clone()),
                        Transform::from_translation(at),
                    ));
                }
                y.spawn((
                    HeadPart(index),
                    Transform::from_xyz(0.0, pivot, 0.0),
                    Visibility::default(),
                ))
                .with_children(|h| {
                    h.spawn((
                        Mesh3d(meshes.add(Cylinder::new(0.13, 0.3))),
                        MeshMaterial3d(look.metal.clone()),
                        Transform::from_xyz(0.0, 0.16 - pivot, 0.0),
                    ));
                    for (lens, emit, mesh, mat, t) in lenses {
                        h.spawn((
                            lens,
                            emit,
                            mesh,
                            mat,
                            t.with_translation(t.translation - Vec3::Y * pivot),
                        ));
                    }
                });
            });
    });
    // Beams and pools are top level: `aim_beams` sets their world place and size.
    for emit in beams {
        commands.spawn((
            Rig,
            BeamCone,
            emit,
            NotShadowCaster,
            Mesh3d(look.cone.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                alpha_mode: AlphaMode::Add,
                double_sided: true,
                cull_mode: None,
                ..beam(0.0)
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Rig,
            Pool,
            emit,
            SpotLight {
                intensity: 0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    if !b.placed {
        commands.spawn((
            Rig,
            Label(to_bevy(b.at) + Vec3::Y * 0.7),
            Text::new(b.number.to_string()),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::srgb(0.85, 0.85, 0.85)),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Visibility::Hidden,
        ));
    }
}

fn light_of(scene: &Scene, e: &Emit, t: f64) -> Light {
    let body = scene.bodies.get(e.body);
    match e.cell {
        None => body.map(|b| b.light_at(t)),
        Some(k) => body.and_then(|b| b.cells.get(k)).map(|c| c.light_at(t)),
    }
    .unwrap_or(Light::DARK)
}

/// Where an emitter's beam starts (plan), where it points (plan, unit), its length and full angle.
fn beam_of(scene: &Scene, e: &Emit) -> Option<([f32; 3], [f32; 3], f32, f32)> {
    let b = scene.bodies.get(e.body)?;
    let (from, head, kind) = match e.cell {
        None => (b.at, b.head, b.kind),
        // The cells of any body shine as a bar's do.
        Some(k) => {
            let c = b.cells.get(k)?;
            (c.at, c.head, Kind::Bar)
        }
    };
    let (pan, tilt, zoom) = head.map_or((0.0, 0.0, kind.beam_angle()), |h| (h.pan, h.tilt, h.zoom));
    let dir = aim(b.rot, b.tilt, b.roll, pan, tilt);
    // A mover's lens turns with its head, away from the body's point.
    let from = match (e.cell, kind) {
        (None, Kind::Mover) => mover_lens(from, b.rot, b.tilt, b.roll, pan, tilt),
        _ => from,
    };
    Some((from, dir, scene.deck.throw(from, dir), zoom))
}

/// VIS-23: the yoke turns with pan, the head with tilt (0 without a head); no smoothing.
pub fn pose(
    current: Res<Current>,
    mut yokes: Query<(&Yoke, &mut Transform), Without<HeadPart>>,
    mut heads: Query<(&HeadPart, &mut Transform), Without<Yoke>>,
) {
    let Some(scene) = &current.scene else { return };
    let head = |i: usize| scene.bodies.get(i).and_then(|b| b.head);
    for (Yoke(i), mut t) in &mut yokes {
        t.rotation = yoke(head(*i).map_or(0.0, |h| h.pan));
    }
    for (HeadPart(i), mut t) in &mut heads {
        t.rotation = head_tilt(head(*i).map_or(0.0, |h| h.tilt));
    }
}

/// VIS-23: cones and pools follow their emitter's aim and zoom and land on the deck or the
/// floor; a beam of length 0 gets scale 0, which `relight` hides.
pub fn aim_beams(
    current: Res<Current>,
    mut cones: Query<(&Emit, &mut Transform), (With<BeamCone>, Without<Pool>)>,
    mut pools: Query<(&Emit, &mut Transform, &mut SpotLight), (With<Pool>, Without<BeamCone>)>,
) {
    let Some(scene) = &current.scene else { return };
    for (e, mut t) in &mut cones {
        let Some((from, dir, len, angle)) = beam_of(scene, e) else {
            continue;
        };
        let d = to_bevy(dir);
        let r = len * (angle.to_radians() / 2.0).tan();
        t.translation = to_bevy(from) + d * (len / 2.0);
        t.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, d);
        t.scale = if len > 0.0 {
            Vec3::new(r, len, r)
        } else {
            Vec3::ZERO
        };
    }
    for (e, mut t, mut s) in &mut pools {
        let Some((from, dir, len, angle)) = beam_of(scene, e) else {
            continue;
        };
        let d = to_bevy(dir);
        let up = if d.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
        *t = Transform::from_translation(to_bevy(from)).looking_to(d, up);
        let half = angle.to_radians() / 2.0;
        s.range = len + 1.0;
        s.outer_angle = half;
        s.inner_angle = half * 0.8;
    }
}

/// VIS-09, 11, 23: lens, cone and pool follow the light state (strobing by the clock), in place;
/// dimmed after a drop. Runs every frame; a material or light is written only when it differs.
pub fn relight(
    current: Res<Current>,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lenses: Query<(&Emit, &MeshMaterial3d<StandardMaterial>), With<Lens>>,
    mut cones: Query<
        (
            &Emit,
            &MeshMaterial3d<StandardMaterial>,
            &Transform,
            &mut Visibility,
        ),
        (With<BeamCone>, Without<Pool>),
    >,
    mut pools: Query<(&Emit, &mut SpotLight, &mut Visibility), (With<Pool>, Without<BeamCone>)>,
) {
    let Some(scene) = &current.scene else { return };
    let t = time.elapsed_secs_f64();
    let dim = if current.connected { 1.0 } else { DIMMED };
    let shown = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let mut paint = |m: &Handle<StandardMaterial>, color: Color| {
        if materials.get(m).is_some_and(|m| m.base_color != color) {
            if let Some(mut m) = materials.get_mut(m) {
                m.base_color = color;
            }
        }
    };
    for (e, m) in &lenses {
        let l = light_of(scene, e, t);
        paint(
            &m.0,
            if l.is_lit() {
                let [r, g, b] = l.beam().map(|c| c * dim);
                Color::srgb(r, g, b)
            } else {
                DARK_LENS
            },
        );
    }
    for (e, m, tf, mut v) in &mut cones {
        let l = light_of(scene, e, t);
        let [r, g, b] = l.beam().map(|c| c * dim * BEAM_GAIN);
        paint(&m.0, Color::linear_rgb(r, g, b));
        v.set_if_neq(shown(l.is_lit() && tf.scale.y > 0.0));
    }
    for (e, mut s, mut v) in &mut pools {
        let l = light_of(scene, e, t);
        let [r, g, b] = l.rgb;
        let (color, intensity) = (Color::srgb(r, g, b), POOL_LUMENS * l.i * dim);
        if s.color != color {
            s.color = color;
        }
        if s.intensity != intensity {
            s.intensity = intensity;
        }
        v.set_if_neq(shown(l.is_lit()));
    }
}

/// Unplaced fixtures' number labels follow their 3D point, hidden when it is behind the camera.
pub fn labels(
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut labels: Query<(&Label, &mut Node, &mut Visibility)>,
) {
    let (camera, transform) = *camera;
    for (l, mut node, mut v) in &mut labels {
        match camera.world_to_viewport(transform, l.0) {
            Ok(p) => {
                node.left = px(p.x);
                node.top = px(p.y);
                v.set_if_neq(Visibility::Inherited);
            }
            Err(_) => {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn vis_06_a_renumber_rebuilds_the_unplaced_label() {
        let body = Body {
            id: 7,
            number: 3,
            kind: Kind::Dimmer,
            placed: false,
            at: [0.0, 7.0, -0.6],
            rot: 0.0,
            tilt: 0.0,
            roll: 0.0,
            profile: String::new(),
            mode: None,
            universe: 0,
            address: 0,
            light: Light::DARK,
            head: None,
            cells: Vec::new(),
        };
        let mut a = Scene::new(Deck::default());
        a.bodies.push(body);
        let mut b = a.clone();
        b.bodies[0].number = 12;
        assert!(!same_structure(&a, &b), "a new number needs a new label");
        b.bodies[0].number = 3;
        b.bodies[0].light.i = 1.0;
        assert!(same_structure(&a, &b), "only the light changed");
    }
}
