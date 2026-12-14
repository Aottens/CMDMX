//! VIS-10, VIS-11 and VIS-03's status text: the stage, a body per fixture, its lens, beam cone and
//! pool of light. The rig is spawned again when the scene's structure changes and only recoloured
//! when just the light does. Plan coordinates are turned into Bevy's in `view.rs` only.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::asset::io::memory::Dir;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use cmdmx_scene::gdtf::Model;
use cmdmx_scene::{
    aim, beam_edges, cut_off, march_steps, pool_angles, pool_power, Body, Deck, Fixture3d, Kind,
    Light, Part, Scene, Shape, Stage, DEFAULT_PITCH,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::beam::{self, BeamMaterial, BeamUniform};
use crate::view::{head_tilt, mover_lens, orientation, part, to_bevy, yoke, PIVOT};
use crate::Current;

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
/// VIS-46: a part of a GDTF body, posed by `pose`; the body's index and the part's.
#[derive(Component)]
pub struct GdtfPart {
    body: usize,
    part: usize,
}
#[derive(Component)]
pub struct Lens;
#[derive(Component)]
pub struct BeamCone;
/// VIS-36: what a cone's mesh was last written for, and the beam's length (0 hides it).
#[derive(Component, Default)]
pub struct BeamShape {
    key: Option<[f32; 13]>,
    len: f32,
}
#[derive(Component)]
pub struct Pool;
/// VIS-56: a pool's power against a 25° beam's, written by `aim_beams` for `relight`.
#[derive(Component, PartialEq)]
pub struct PoolPower(f32);
/// VIS-65: the label of body `.0`, hung on the point `.1` (Bevy axes); its text follows `label()`.
#[derive(Component)]
pub struct Label(u32, Vec3);
/// VIS-65: "Not placed in CMDMX", ending at the point (Bevy axes) left of the unplaced row.
#[derive(Component)]
pub struct Caption(Vec3);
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
}

pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Look {
        metal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.3, 0.32),
            perceptual_roughness: 0.6,
            ..default()
        }),
    });
    commands
        .spawn((
            StatusBox,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: UiRect::left(px(crate::ui::SIDEBAR_WIDTH)),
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
    // VIS-31/32/38: the stage file's note, the scene server's and a move's join the network status.
    // VIS-46: a GDTF file that could not be read, one line each.
    let files = current.scene.as_ref().map(Scene::notes).unwrap_or_default();
    let notes: Vec<&str> = [
        &current.status,
        &current.stage_note,
        &current.server_note,
        &current.edit_note,
    ]
    .into_iter()
    .chain(&files)
    .map(String::as_str)
    .filter(|n| !n.is_empty())
    .collect();
    let (visible, big) = (
        !current.connected || !notes.is_empty(),
        !current.connected && current.scene.is_none(),
    );
    let said: std::borrow::Cow<str> = if current.connected {
        notes.join(" · ").into()
    } else {
        "CMDMX is not running".into()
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
                && same_body(a.fixture3d(x.id), b.fixture3d(y.id))
        })
}

/// VIS-46: both drawn from the same GDTF body, or both from the kind's.
fn same_body(a: Option<&Fixture3d>, b: Option<&Fixture3d>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => std::ptr::eq(a, b),
        _ => false,
    }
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
    mut beams: ResMut<Assets<BeamMaterial>>,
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
        spawn_body(
            &mut commands,
            &mut meshes,
            (&mut materials, &mut beams),
            &look,
            (&models.0, &assets),
            scene.fixture3d(b.id),
            i,
            b,
            cmdmx_scene::label_lift(scene, b.id),
        );
    }
    if let Some(at) = cmdmx_scene::caption_at(scene) {
        commands.spawn((
            Rig,
            Caption(to_bevy(at) + Vec3::Y * 0.7),
            Text::new(cmdmx_scene::CAPTION),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::srgb(0.6, 0.6, 0.65)),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            // Right-aligned: it ends at its point.
            UiTransform::from_translation(Val2::new(percent(-100), px(0))),
            Visibility::Hidden,
        ));
    }
    *built = Some((scene.clone(), parts.to_vec()));
}

/// VIS-30: a part's colour, `#rrggbb`; anything else is ignored.
fn parse_colour(c: &str) -> Option<Color> {
    let h = c.strip_prefix('#').filter(|h| h.len() == 6)?;
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// The path a model is stored under: the bytes in the name, so other bytes load anew (VIS-31, FIX-51).
fn model_path(file: &str, bytes: &[u8]) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let name = Path::new(file)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model.glb");
    PathBuf::from(format!("{:016x}-{name}", hasher.finish()))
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
            // ponytail: the memory Dir keeps every model it was given for the life of the
            // window; upgrade is removing the unused ones on a stage switch.
            let name = model_path(file, bytes);
            models.insert_asset(&name, bytes.to_vec());
            at.scale = Vec3::splat(*scale);
            let path = GltfAssetLabel::Scene(0).from_asset(format!("stage://{}", name.display()));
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

/// A dark lens (VIS-09), lit by `relight`.
fn lens_of(
    emit: Emit,
    mesh: Handle<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> impl Bundle {
    (
        Lens,
        emit,
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: DARK_LENS,
            unlit: true,
            ..default()
        })),
    )
}

fn spawn_body(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    (materials, beam_materials): (&mut Assets<StandardMaterial>, &mut Assets<BeamMaterial>),
    look: &Look,
    (models, assets): (&Dir, &AssetServer),
    gdtf: Option<&Fixture3d>,
    index: usize,
    b: &Body,
    lift: f32,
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
            k => Cylinder::new(k.lens() / 2.0, 0.01).into(),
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
    let mut beams = Vec::new();
    let mut root = commands.spawn((Rig, root, Visibility::default()));
    root.with_children(|c| {
        if let Some(f) = gdtf {
            // VIS-46: the file's parts, each posed by `pose`; the lens disc sits on the beam part.
            let pose = f.pose(0.0, 0.0);
            let beam = f.beam.as_ref().filter(|_| b.cells.is_empty());
            let mut lenses = emitters
                .into_iter()
                .map(|(emit, ..)| emit)
                .collect::<Vec<_>>();
            // Each lens gets its cone and pool, as the kind's bodies do.
            beams.extend(lenses.iter().copied());
            for (i, p) in f.parts.iter().enumerate() {
                let at = pose.get(i).map_or(Transform::default(), |m| part(*m));
                c.spawn((
                    GdtfPart {
                        body: index,
                        part: i,
                    },
                    at,
                    Visibility::default(),
                ))
                .with_children(|g| {
                    match &p.model {
                        Some(Model::Box([l, w, h])) => {
                            g.spawn((
                                Mesh3d(meshes.add(Cuboid::new(*l, *h, *w))),
                                MeshMaterial3d(look.metal.clone()),
                            ));
                        }
                        Some(Model::Gltf(bytes)) => {
                            let name = model_path(&format!("{}.glb", p.name), bytes);
                            models.insert_asset(&name, bytes.clone());
                            let path = GltfAssetLabel::Scene(0)
                                .from_asset(format!("stage://{}", name.display()));
                            g.spawn(WorldAssetRoot(assets.load(path)));
                        }
                        None => {}
                    }
                    if let Some(beam) = beam.filter(|x| x.part == i) {
                        for emit in lenses.drain(..) {
                            g.spawn(lens_of(
                                emit,
                                meshes.add(Cylinder::new(beam.lens() / 2.0, 0.01)),
                                materials,
                            ));
                        }
                    }
                });
            }
            // Cells, or no beam in the file: the lenses as the kind has them.
            for emit in lenses {
                let mesh: Mesh = match emit.cell {
                    None => Cylinder::new(b.kind.lens() / 2.0, 0.01).into(),
                    Some(_) => Cuboid::new((p * 0.8).max(0.02), 0.01, 0.06).into(),
                };
                let dx = emit.cell.map_or(0.0, |k| (k as f32 - (n - 1.0) / 2.0) * p);
                c.spawn(lens_of(emit, meshes.add(mesh), materials))
                    .insert(Transform::from_translation(Vec3::new(dx, 0.0, 0.0)));
            }
            return;
        }
        // FIX-61: the drawn body hangs below its place.
        c.spawn((
            Transform::from_xyz(0.0, -b.hang_depth(), 0.0),
            Visibility::default(),
        ))
        .with_children(|c| {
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
    });
    // Beams and pools are top level: `aim_beams` sets their world place and size.
    for emit in beams {
        commands.spawn((
            Rig,
            BeamCone,
            emit,
            NotShadowCaster,
            BeamShape::default(),
            NoFrustumCulling,
            Mesh3d(meshes.add(beam::mesh())),
            MeshMaterial3d(beam_materials.add(BeamMaterial::default())),
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            Rig,
            Pool,
            PoolPower(1.0),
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
    // VIS-65: every body has a label; `labels` fills its text and hides it when there is none.
    commands.spawn((
        Rig,
        Label(b.id, to_bevy(b.at) + Vec3::Y * lift),
        Text::new(""),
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

/// Where an emitter's beam starts (plan), where it points (plan, unit), its length, the normal of
/// the surface it ends on, its full angle and its lens diameter.
struct Beam {
    from: [f32; 3],
    dir: [f32; 3],
    len: f32,
    normal: [f32; 3],
    angle: f32,
    /// VIS-53: the field angle.
    field: f32,
    lens: f32,
}

fn light_of(scene: &Scene, e: &Emit, t: f64) -> Light {
    let body = scene.bodies.get(e.body);
    match e.cell {
        None => body.map(|b| b.light_at(t)),
        Some(k) => body.and_then(|b| b.cells.get(k)).map(|c| c.light_at(t)),
    }
    .unwrap_or(Light::DARK)
}

fn beam_of(scene: &Scene, stage: &Stage, e: &Emit) -> Option<Beam> {
    let b = scene.bodies.get(e.body)?;
    // FIX-68: the lens as drawn, below the place for a kind body, on it for a GDTF body.
    let from = scene.lens_of(e.body, e.cell)?;
    let (head, kind, lens) = match e.cell {
        None => (b.head, b.kind, b.kind.lens()),
        // The cells of any body shine as a bar's do.
        Some(k) => {
            let c = b.cells.get(k)?;
            (c.head, Kind::Bar, b.cell_lens())
        }
    };
    let gdtf = (e.cell.is_none())
        .then(|| scene.fixture3d(b.id))
        .flatten()
        .and_then(|f| Some((f, f.beam.as_ref()?)));
    let rest = gdtf.map_or(kind.beam_angle(), |(_, g)| g.beam_angle);
    let (pan, tilt, zoom) = head.map_or((0.0, 0.0, rest), |h| (h.pan, h.tilt, h.zoom));
    if let Some((f, g)) = gdtf {
        // VIS-46: the beam leaves the file's Beam geometry, with its radius and softness.
        let (off, dir) = f.aim(b.rot, b.tilt, b.roll, pan, tilt)?;
        let from = [from[0] + off[0], from[1] + off[1], from[2] + off[2]];
        let (len, normal) = stage.end(from, dir);
        return Some(Beam {
            from,
            dir,
            len,
            normal,
            angle: zoom,
            field: g.field_at(zoom, kind),
            lens: g.lens(),
        });
    }
    let dir = aim(b.rot, b.tilt, b.roll, pan, tilt);
    // A kind mover's lens turns with its head, away from the body's point; a GDTF body without a
    // Beam draws its lens fixed on its place (FIX-68).
    let from = match (e.cell, kind) {
        (None, Kind::Mover) if scene.fixture3d(b.id).is_none() => {
            mover_lens(from, b.rot, b.tilt, b.roll, pan, tilt)
        }
        _ => from,
    };
    let (len, normal) = stage.end(from, dir);
    Some(Beam {
        from,
        dir,
        len,
        normal,
        angle: zoom,
        field: kind.field_angle(zoom),
        lens,
    })
}

/// VIS-23: the yoke turns with pan, the head with tilt (0 without a head); no smoothing.
pub fn pose(
    current: Res<Current>,
    mut yokes: Query<(&Yoke, &mut Transform), (Without<HeadPart>, Without<GdtfPart>)>,
    mut heads: Query<(&HeadPart, &mut Transform), (Without<Yoke>, Without<GdtfPart>)>,
    mut parts: Query<(&GdtfPart, &mut Transform), (Without<Yoke>, Without<HeadPart>)>,
) {
    let Some(scene) = &current.scene else { return };
    let head = |i: usize| scene.bodies.get(i).and_then(|b| b.head);
    for (Yoke(i), mut t) in &mut yokes {
        t.rotation = yoke(head(*i).map_or(0.0, |h| h.pan));
    }
    for (HeadPart(i), mut t) in &mut heads {
        t.rotation = head_tilt(head(*i).map_or(0.0, |h| h.tilt));
    }
    // VIS-46: each part of a GDTF body at its pose, the pan and tilt channels' parts turned.
    for (GdtfPart { body, part: i }, mut t) in &mut parts {
        let Some(f) = scene.fixture3d(scene.bodies.get(*body).map_or(0, |b| b.id)) else {
            continue;
        };
        let h = head(*body);
        let pose = f.pose(h.map_or(0.0, |h| h.pan), h.map_or(0.0, |h| h.tilt));
        if let Some(m) = pose.get(*i) {
            let at = part(*m);
            if *t != at {
                *t = at;
            }
        }
    }
}

/// VIS-23, VIS-36: cones and pools follow their emitter's aim and zoom and end on the first part
/// or the floor. A cone's mesh is written only when its beam changed; length 0 hides it.
pub fn aim_beams(
    current: Res<Current>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
    mut cones: Query<
        (
            &Emit,
            &mut BeamShape,
            &Mesh3d,
            &MeshMaterial3d<BeamMaterial>,
        ),
        (With<BeamCone>, Without<Pool>),
    >,
    mut pools: Query<
        (&Emit, &mut Transform, &mut SpotLight, &mut PoolPower),
        (With<Pool>, Without<BeamCone>),
    >,
) {
    let Some(scene) = &current.scene else { return };
    for (e, mut shape, mesh, material) in &mut cones {
        let Some(b) = beam_of(scene, &current.stage, e) else {
            continue;
        };
        let [fx, fy, fz] = b.from;
        let [dx, dy, dz] = b.dir;
        let [nx, ny, nz] = b.normal;
        let key = [
            fx, fy, fz, dx, dy, dz, b.len, b.angle, b.field, b.lens, nx, ny, nz,
        ];
        if shape.key != Some(key) {
            // VIS-80: the cone reaches the farthest the cut-off's edge rays go, so the surface
            // (through the depth) clips it and not the cone's own end.
            let reach = beam_edges(b.from, b.dir, b.lens, cut_off(b.field), b.len, b.normal, 8)
                .iter()
                .map(|(_, end)| (Vec3::from(*end) - Vec3::from(b.from)).dot(Vec3::from(b.dir)))
                .fold(b.len, f32::max);
            let u = BeamUniform::new(
                to_bevy(b.from),
                to_bevy(b.dir),
                reach,
                b.lens,
                b.angle,
                b.field,
            );
            if let Some(mut m) = meshes.get_mut(&mesh.0) {
                m.insert_attribute(Mesh::ATTRIBUTE_POSITION, u.points());
            }
            if let Some(mut m) = beams.get_mut(&material.0) {
                // The light's own fields stay (`relight` writes them).
                m.beam = BeamUniform {
                    colour: m.beam.colour,
                    shape: u.shape.with_z(m.beam.shape.z).with_w(m.beam.shape.w),
                    ..u
                };
            }
            shape.key = Some(key);
            shape.len = b.len;
        }
    }
    for (e, mut t, mut s, mut power) in &mut pools {
        let Some(b) = beam_of(scene, &current.stage, e) else {
            continue;
        };
        let d = to_bevy(b.dir);
        let up = if d.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
        // The light sits at the lens (nothing behind it is lit); its cone gives the pool's width
        // where the beam ends.
        *t = Transform::from_translation(to_bevy(b.from)).looking_to(d, up);
        let (inner, outer) = pool_angles(b.lens, b.angle, b.field, b.len);
        s.range = b.len + 1.0;
        s.outer_angle = outer;
        s.inner_angle = inner;
        power.set_if_neq(PoolPower(pool_power(b.angle)));
    }
}

/// VIS-09, 11, 23: lens, cone and pool follow the light state (strobing by the clock), in place;
/// dimmed after a drop. Runs every frame; a material or light is written only when it differs.
pub fn relight(
    current: Res<Current>,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
    camera: Query<&GlobalTransform, (With<Camera3d>, Without<crate::camera::SnapCam>)>,
    lenses: Query<(&Emit, &MeshMaterial3d<StandardMaterial>), With<Lens>>,
    mut cones: Query<
        (
            &Emit,
            &MeshMaterial3d<BeamMaterial>,
            &BeamShape,
            &mut Visibility,
        ),
        (With<BeamCone>, Without<Pool>),
    >,
    mut pools: Query<
        (&Emit, &mut SpotLight, &mut Visibility, &PoolPower),
        (With<Pool>, Without<BeamCone>),
    >,
) {
    let Some(scene) = &current.scene else { return };
    let t = time.elapsed_secs_f64();
    let dim = if current.connected { 1.0 } else { DIMMED };
    // VIS-76: the haze is the beams' scattering; at 0 % none are drawn.
    let haze = current.stage.haze();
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
    let eye = camera.iter().next().map(|g| g.translation());
    for (e, m) in &lenses {
        let l = light_of(scene, e, t);
        // VIS-81: a lit lens shines past white in its colour, most when seen along its beam.
        let color = if l.is_lit() {
            let facing = match (eye, beam_of(scene, &current.stage, e)) {
                (Some(eye), Some(b)) => {
                    to_bevy(b.dir).dot((eye - to_bevy(b.from)).normalize_or_zero())
                }
                _ => 1.0,
            };
            let k = cmdmx_scene::lens_glow(l.i, facing) * dim;
            let c = Color::srgb(l.rgb[0], l.rgb[1], l.rgb[2]).to_linear();
            Color::linear_rgb(c.red * k, c.green * k, c.blue * k)
        } else {
            DARK_LENS
        };
        paint(&m.0, color);
    }
    for (e, m, shape, mut v) in &mut cones {
        let l = light_of(scene, e, t);
        // VIS-80, VIS-83: the light of the moment, and how many steps the eye's distance asks for.
        let Some(now) = beams.get(&m.0).map(|m| m.beam) else {
            continue;
        };
        let steps = march_steps(current.stage.quality(), now.size(eye.unwrap_or(Vec3::ZERO)));
        let want = now.lit(l.beam().map(|c| c * dim), haze, steps);
        if want != now {
            if let Some(mut m) = beams.get_mut(&m.0) {
                m.beam = want;
            }
        }
        v.set_if_neq(shown(haze > 0 && l.is_lit() && shape.len > 0.0));
    }
    for (e, mut s, mut v, power) in &mut pools {
        let l = light_of(scene, e, t);
        let [r, g, b] = l.rgb;
        let (color, intensity) = (Color::srgb(r, g, b), POOL_LUMENS * power.0 * l.i * dim);
        if s.color != color {
            s.color = color;
        }
        if s.intensity != intensity {
            s.intensity = intensity;
        }
        v.set_if_neq(shown(l.is_lit()));
    }
}

/// VIS-65: the labels say what `label()` says and follow their 3D point, hidden when there is no text or
/// the point is behind the camera; so does the caption.
pub fn labels(
    current: Res<Current>,
    camera: Single<(&Camera, &GlobalTransform), (With<Camera3d>, Without<crate::camera::SnapCam>)>,
    mut labels: Query<(&Label, &mut Text, &mut Node, &mut Visibility), Without<Caption>>,
    mut captions: Query<(&Caption, &mut Node, &mut Visibility), Without<Label>>,
) {
    let (camera, transform) = *camera;
    let numbers = current.stage.numbers();
    let put = |at: Vec3, node: &mut Node, v: &mut Visibility, on: bool| match camera
        .world_to_viewport(transform, at)
    {
        Ok(p) if on => {
            node.left = px(p.x);
            node.top = px(p.y);
            if *v != Visibility::Inherited {
                *v = Visibility::Inherited;
            }
        }
        _ => {
            if *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
        }
    };
    for (l, mut text, mut node, mut v) in &mut labels {
        let said = (current.scene.as_ref())
            .and_then(|s| s.body(l.0))
            .and_then(|b| cmdmx_scene::label(b, numbers));
        if text.0 != said.as_deref().unwrap_or_default() {
            text.0 = said.clone().unwrap_or_default();
        }
        put(l.1, &mut node, &mut v, said.is_some());
    }
    for (c, mut node, mut v) in &mut captions {
        put(c.0, &mut node, &mut v, true);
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
            name: String::new(),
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

    #[test]
    fn vis_31_a_same_named_model_of_another_show_loads_anew() {
        // FIX-51: Bevy's AssetServer keeps what it loaded under a path, so the path must change
        // with the bytes, or another show's chair.glb shows the first show's model.
        let (a, b) = (
            model_path("/m/chair.glb", b"one"),
            model_path("/m/chair.glb", b"two"),
        );
        assert_ne!(a, b, "other bytes, same name");
        assert_eq!(a, model_path("/m/chair.glb", b"one"), "the same model");
        assert_eq!(
            a.extension(),
            Some("glb".as_ref()),
            "the loader goes by the extension"
        );
        assert_eq!(
            model_path("set/chair.gltf", b"one").extension(),
            Some("gltf".as_ref())
        );
    }
}
