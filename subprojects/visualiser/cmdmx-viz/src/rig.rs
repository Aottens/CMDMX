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
use bevy::render::storage::ShaderBuffer;
use cmdmx_scene::gdtf::Model;
use cmdmx_scene::{
    beam_edges, cut_off, gobo_pool_angles, gobo_steps, march_steps, pool_angles, pool_power,
    pool_reach, unevenness, Body, Deck, Fixture3d, Kind, LensShape, Light, Part, Scene, Shape,
    Source, Stage, DEFAULT_PITCH,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::beam::{self, BeamMaterial, BeamUniform};
use crate::cuts::{CutBuffer, CutExtension, StageMaterial};
use crate::view::{head_tilt, orientation, part, to_bevy, yoke, PIVOT};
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
/// An emitter's place in the scene: the body's index and which of its lights it carries.
#[derive(Component, Clone, Copy)]
pub struct Emit {
    pub(crate) body: usize,
    pub(crate) source: Source,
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
pub struct PoolPower(pub(crate) f32);
/// VIS-65: the label of body `body`, hung on `at` (Bevy axes); its text follows `label()`. An unplaced
/// body's has a `rank` in the row, `low` is the point of the row's lowest tier, and a second label
/// with `number` set holds the number alone (FIX-93), so both boxes are always laid out.
#[derive(Component)]
pub struct Label {
    body: u32,
    at: Vec3,
    low: Vec3,
    rank: Option<usize>,
    number: bool,
}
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
    noise: Res<beam::HazeNoise>,
    cuts: Res<CutBuffer>,
    mut stage_materials: ResMut<Assets<StageMaterial>>,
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
        (&mut materials, &mut stage_materials, &cuts.0),
        &models.0,
        &assets,
        &current.stage,
    );
    for (i, b) in scene.bodies.iter().enumerate() {
        spawn_body(
            &mut commands,
            &mut meshes,
            (
                &mut materials,
                &mut beams,
                &noise.0,
                (&cuts.0, current.stage.has_tubes()),
            ),
            &look,
            (&models.0, &assets),
            scene,
            i,
            b,
            (
                cmdmx_scene::label_lift(scene, b.id),
                cmdmx_scene::row_rank(scene, b.id),
            ),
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
    (plain, materials, cuts): (
        &mut Assets<StandardMaterial>,
        &mut Assets<StageMaterial>,
        &Handle<ShaderBuffer>,
    ),
    models: &Dir,
    assets: &AssetServer,
    stage: &Stage,
) {
    // VIS-106: what the visualiser draws itself loses the light the tubes keep away; without tubes it
    // keeps Bevy's own material (VIS-107).
    let mut lit = |mut e: EntityCommands, base: StandardMaterial| {
        if stage.has_tubes() {
            let extension = CutExtension { cuts: cuts.clone() };
            e.insert(MeshMaterial3d(
                materials.add(StageMaterial { base, extension }),
            ));
        } else {
            e.insert(MeshMaterial3d(plain.add(base)));
        }
    };
    let grey = |g: f32| StandardMaterial {
        base_color: Color::srgb(g, g, g),
        perceptual_roughness: 1.0,
        ..default()
    };
    let deck: Deck = stage.deck();
    // 5 mm lower, so it does not z-fight a room's floor or a deck's bottom.
    let floor = commands.spawn((
        Rig,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        Transform::from_translation(to_bevy([0.0, deck.depth / 2.0, -deck.height - 0.005])),
    ));
    lit(floor, grey(0.3));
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
        lit(commands.spawn((Rig, Mesh3d(meshes.add(mesh)), at)), base);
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

/// VIS-72: a cell's lens as a flat mesh in the lens plane and where it lies in it (Bevy axes: the
/// plan's own (x, y) is (x, -z)).
fn lens_mesh(shape: LensShape) -> (Mesh, Vec3) {
    match shape {
        LensShape::Slot { x, width } => (
            Cuboid::new((width * 0.8).max(0.02), 0.01, 0.06).into(),
            Vec3::new(x, 0.0, 0.0),
        ),
        LensShape::Square { at, side } => (
            Cuboid::new(side * 0.9, 0.01, side * 0.9).into(),
            Vec3::new(at[0], 0.0, -at[1]),
        ),
        LensShape::Disc { radius }
        | LensShape::Ring {
            inner: 0.0,
            outer: radius,
        } => (Cylinder::new(radius, 0.01).into(), Vec3::ZERO),
        LensShape::Ring { inner, outer } => (
            Mesh::from(Extrusion::new(Annulus::new(inner, outer), 0.01))
                .rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Vec3::ZERO,
        ),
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
    (materials, beam_materials, noise, (cuts, tubes)): (
        &mut Assets<StandardMaterial>,
        &mut Assets<BeamMaterial>,
        &Handle<Image>,
        (&Handle<ShaderBuffer>, bool),
    ),
    look: &Look,
    (models, assets): (&Dir, &AssetServer),
    scene: &Scene,
    index: usize,
    b: &Body,
    (lift, rank): (f32, Option<usize>),
) {
    let gdtf = scene.fixture3d(b.id);
    let root = Transform {
        translation: to_bevy(b.at),
        rotation: orientation(b.rot, b.tilt, b.roll),
        ..default()
    };
    // VIS-72..74: each lens as (its emitter, the GDTF part it lies on, its mesh, where in the part).
    let draws: Vec<(Emit, Option<usize>, Mesh, Vec3)> = if b.cells.is_empty() {
        let emit = Emit {
            body: index,
            source: Source::Body,
        };
        match gdtf.and_then(|f| f.beam()) {
            Some(g) => vec![(
                emit,
                Some(g.part),
                Cylinder::new(g.lens() / 2.0, 0.01).into(),
                Vec3::ZERO,
            )],
            None => {
                let lens = match b.kind {
                    Kind::Bar => Cuboid::new(0.9, 0.01, 0.06).into(),
                    k => Cylinder::new(k.lens() / 2.0, 0.01).into(),
                };
                vec![(emit, None, lens, Vec3::ZERO)]
            }
        }
    } else {
        (scene.cell_lenses(index).into_iter().enumerate())
            .map(|(k, c)| {
                let (mesh, at) = lens_mesh(c.shape);
                let emit = Emit {
                    body: index,
                    source: Source::Cell(k),
                };
                (emit, c.part, mesh, at)
            })
            .collect()
    };
    let beams: Vec<Emit> = (scene.sources(index).into_iter())
        .map(|source| Emit {
            body: index,
            source,
        })
        .collect();
    // VIS-36 (FIX-123): a bar's cells keep their cones; its pools are one.
    let pools: Vec<Emit> = (scene.pools(index).into_iter())
        .map(|source| Emit {
            body: index,
            source,
        })
        .collect();
    let mut root = commands.spawn((Rig, root, Visibility::default()));
    root.with_children(|c| {
        if let Some(f) = gdtf {
            // VIS-46: the file's parts, each posed by `pose`; the lens disc sits on the beam part.
            let pose = f.pose(0.0, 0.0);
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
                    for (emit, _, mesh, at) in draws.iter().filter(|d| d.1 == Some(i)) {
                        g.spawn(lens_of(*emit, meshes.add(mesh.clone()), materials))
                            .insert(Transform::from_translation(*at));
                    }
                });
            }
            // No beam in the file: the lenses as the kind has them.
            for (emit, _, mesh, at) in draws.iter().filter(|d| d.1.is_none()) {
                c.spawn(lens_of(*emit, meshes.add(mesh.clone()), materials))
                    .insert(Transform::from_translation(*at));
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
            for (emit, _, lens, at) in draws {
                lenses.push((
                    Lens,
                    emit,
                    Mesh3d(meshes.add(lens)),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: DARK_LENS,
                        unlit: true,
                        ..default()
                    })),
                    Transform::from_translation(at),
                ));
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
            MeshMaterial3d(beam_materials.add(BeamMaterial {
                noise: Some(noise.clone()),
                cuts: cuts.clone(),
                tubes,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    for emit in pools {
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
    // VIS-65: every body has a label; `labels` fills its text and hides it when there is none. An
    // unplaced body has a second one for its number alone (FIX-93).
    for number in [false, true]
        .into_iter()
        .take(if rank.is_some() { 2 } else { 1 })
    {
        commands.spawn((
            Rig,
            Label {
                body: b.id,
                at: to_bevy(b.at) + Vec3::Y * lift,
                low: to_bevy(b.at) + Vec3::Y * 0.7,
                rank,
                number,
            },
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
}

/// Where an emitter's beam starts (plan), where it points (plan, unit), its length, the normal of
/// the surface it ends on, its full angle and its lens diameter.
pub(crate) struct Beam {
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
    scene.light(e.body, e.source, t)
}

pub(crate) fn beam_of(scene: &Scene, stage: &Stage, e: &Emit) -> Option<Beam> {
    let r = scene.ray(e.body, e.source)?;
    let (len, normal) = stage.end(r.from, r.dir);
    Some(Beam {
        from: r.from,
        dir: r.dir,
        len,
        normal,
        angle: r.angle,
        field: r.field,
        lens: r.lens,
    })
}

/// VIS-80: how far along its axis a beam reaches: the farthest the cut-off's edge rays go.
pub(crate) fn reach(b: &Beam) -> f32 {
    beam_edges(b.from, b.dir, b.lens, cut_off(b.field), b.len, b.normal, 8)
        .iter()
        .map(|(_, end)| (Vec3::from(*end) - Vec3::from(b.from)).dot(Vec3::from(b.dir)))
        .fold(b.len, f32::max)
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
    time: Res<Time>,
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
            let reach = reach(&b);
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
                    gobo_x: m.beam.gobo_x,
                    gobo_y: m.beam.gobo_y,
                    cut: m.beam.cut,
                    shape: u.shape.with_z(m.beam.shape.z).with_w(m.beam.shape.w),
                    ..u
                };
            }
            shape.key = Some(key);
            shape.len = b.len;
        }
    }
    let now = time.elapsed_secs_f64();
    for (e, mut t, mut s, mut power) in &mut pools {
        let Some(b) = beam_of(scene, &current.stage, e) else {
            continue;
        };
        // The light sits at the lens (nothing behind it is lit); its cone gives the pool's width
        // where the beam ends. Its turn is `gobo::dress`'s (every frame, the gobo turns).
        t.translation = to_bevy(b.from);
        // VIS-56, FIX-98: the range reaches the far side of a slanted pool and the nearest place
        // keeps its brightness. VIS-100: with a gobo the light texture lies as the beam's picture.
        let ends = beam_edges(b.from, b.dir, b.lens, b.field, b.len, b.normal, 8)
            .into_iter()
            .map(|(_, end)| Vec3::from(end).distance(Vec3::from(b.from)));
        let (near, far) = ends.fold((b.len, b.len), |(n, f), d| (n.min(d), f.max(d)));
        let (range, more) = pool_reach(near, b.len, far);
        let (inner, outer) = if scene.gobo(e.body, now).is_some() {
            gobo_pool_angles(b.lens, b.angle, b.field, b.len)
        } else {
            pool_angles(b.lens, b.angle, b.field, b.len)
        };
        s.range = range;
        s.outer_angle = outer;
        s.inner_angle = inner;
        power.set_if_neq(PoolPower(pool_power(b.angle) * more));
    }
}

/// VIS-09, 11, 23: lens, cone and pool follow the light state (strobing by the clock), in place;
/// dimmed after a drop. Runs every frame; a material or light is written only when it differs.
pub fn relight(
    current: Res<Current>,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
    split: Res<crate::split::Split>,
    cams: crate::split::Cams,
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
    let mut paint = |m: &Handle<StandardMaterial>, color: Color| {
        if materials.get(m).is_some_and(|m| m.base_color != color) {
            if let Some(mut m) = materials.get_mut(m) {
                m.base_color = color;
            }
        }
    };
    // VIS-69: the first Perspective view's eye, else the current view's.
    let eye = crate::split::cam(&cams, split.eye_slot()).map(|(_, g)| g.translation());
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
            let k = cmdmx_scene::lens_glow(1.0, facing) * dim;
            let [r, g, b] = l.beam().map(|c| c * k);
            Color::linear_rgb(r, g, b)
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
        let size = now.size(eye.unwrap_or(Vec3::ZERO));
        // VIS-99: a beam with a gobo is solved in its own pieces.
        let steps = if now.gobo_y.w > 0.0 {
            gobo_steps(current.stage.quality(), size)
        } else {
            march_steps(current.stage.quality(), size)
        };
        // VIS-92..94: the linear light, lifted, over the fixture's beams.
        let c = l.beam();
        let k = cmdmx_scene::lift(c) * scene.share(e.body) * dim;
        let uneven = unevenness(current.stage.quality(), now.size(eye.unwrap_or(Vec3::ZERO)));
        let want = now.lit(c.map(|c| c * k), haze, steps, uneven);
        if want != now {
            if let Some(mut m) = beams.get_mut(&m.0) {
                m.beam = want;
            }
        }
        v.set_if_neq(shown(haze > 0 && l.is_lit() && shape.len > 0.0));
    }
    for (e, mut s, mut v, power) in &mut pools {
        let l = light_of(scene, e, t);
        let c = l.beam();
        let [r, g, b] = c;
        let k = cmdmx_scene::lift(c) * scene.pool_share(e.body, e.source) * dim;
        let (color, intensity) = (Color::linear_rgb(r, g, b), POOL_LUMENS * power.0 * k);
        if s.color != color {
            s.color = color;
        }
        if s.intensity != intensity {
            s.intensity = intensity;
        }
        v.set_if_neq(shown(l.is_lit()));
    }
}

fn shown(on: bool) -> Visibility {
    if on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// VIS-65, VIS-69: the labels say what `label()` says and follow their 3D point; one shows only when
/// all of it fits in the current view (FIX-90), so none is hidden by the sidebar or runs into the next
/// view. It is hidden when there is no text or the point is behind the camera; so is the caption.
/// The unplaced row's labels keep their tiers apart on screen and give way to the caption and each
/// other: a name falls back to its number, then to nothing (FIX-93, `row_shown`). A placed number
/// that would overlap a nearer one, or what the row shows, is hidden too (FIX-91).
pub fn labels(
    current: Res<Current>,
    split: Res<crate::split::Split>,
    cams: crate::split::Cams,
    mut labels: Query<
        (
            Entity,
            &Label,
            &mut Text,
            &mut Node,
            &mut Visibility,
            &ComputedNode,
        ),
        Without<Caption>,
    >,
    mut captions: Query<(&Caption, &mut Node, &mut Visibility, &ComputedNode), Without<Label>>,
) {
    // VIS-69: the labels follow the current view.
    let slot = split.views.current();
    let (Some((camera, transform)), Some(r)) = (crate::split::cam(&cams, slot), split.rect(slot))
    else {
        return;
    };
    let numbers = current.stage.numbers();
    // The box's size once laid out; zero size: the text is not laid out yet, so stay hidden.
    let size_of = |cn: &ComputedNode| {
        let size = cn.size() * cn.inverse_scale_factor();
        (size.x > 0.0 && size.y > 0.0).then_some(size)
    };
    // Bevy's viewport positions are the window's, the viewport's offset included.
    let project = |at: Vec3| camera.world_to_viewport_with_depth(transform, at).ok();
    // Puts a box at its point: the box and its depth when all of it fits in the view.
    // `right`: the box ends at the point (the caption) instead of starting there.
    let put = |at: Vec3, node: &mut Node, cn: &ComputedNode, right: bool| {
        let (p, size) = (project(at)?, size_of(cn)?);
        node.left = px(p.x);
        node.top = px(p.y);
        let (x, y, w, h) = (if right { p.x - size.x } else { p.x }, p.y, size.x, size.y);
        (r.holds(x, y, w, h)).then_some((cmdmx_scene::Rect { x, y, w, h }, p.z))
    };
    // The caption always shows when it fits; the row's labels wait for `row_shown`, the placed
    // numbers for `numbers_shown`.
    let (mut caption, mut near, mut waiting) = (None, Vec::new(), Vec::new());
    for (c, mut node, mut v, cn) in &mut captions {
        let fits = put(c.0, &mut node, cn, true);
        v.set_if_neq(shown(fits.is_some()));
        caption = caption.or(fits.map(|f| f.0));
    }
    // The row: (rank, body, number alone, entity, box); a box at its own tier's place.
    let mut tiers = Vec::new();
    for (e, l, mut text, mut node, mut v, cn) in &mut labels {
        let body = current.scene.as_ref().and_then(|s| s.body(l.body));
        let said = match (body, l.number) {
            (Some(b), true) => Some(b.number.to_string()),
            (Some(b), false) => cmdmx_scene::label(b, numbers),
            _ => None,
        };
        if text.0 != said.as_deref().unwrap_or_default() {
            text.0 = said.clone().unwrap_or_default();
        }
        if let Some(rank) = l.rank {
            match said.and_then(|_| Some((project(l.at)?, project(l.low)?, size_of(cn)?))) {
                Some((p, low, s)) => {
                    let top = cmdmx_scene::row_top(rank, low.y, p.y, s.y);
                    node.left = px(p.x);
                    node.top = px(top);
                    let b = cmdmx_scene::Rect {
                        x: p.x,
                        y: top,
                        w: s.x,
                        h: s.y,
                    };
                    tiers.push((rank, l.body, l.number, e, b));
                }
                None => {
                    v.set_if_neq(Visibility::Hidden);
                }
            }
            continue;
        }
        let fits = said.and_then(|_| put(l.at, &mut node, cn, false));
        if fits.is_some() && body.is_some_and(|b| b.placed) {
            near.extend(fits);
            waiting.push(e);
        } else {
            v.set_if_neq(shown(fits.is_some()));
        }
    }
    // A fixture needs both boxes laid out; its name and its number pair up by body.
    tiers.sort_by_key(|t| (t.0, t.1, t.2));
    let mut row = Vec::new();
    let mut entities = Vec::new();
    for pair in tiers.chunk_by(|a, b| a.1 == b.1) {
        if let [(.., name, name_box), (.., num, num_box)] = pair {
            row.push(cmdmx_scene::RowLabel {
                name: *name_box,
                number: *num_box,
            });
            entities.push((*name, *num));
            continue;
        }
        for t in pair {
            if let Ok((_, _, _, _, mut v, _)) = labels.get_mut(t.3) {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
    let mut taken: Vec<cmdmx_scene::Rect> = caption.into_iter().collect();
    let shows = cmdmx_scene::row_shown(&r, caption, &row);
    for ((name, num), (show, l)) in entities.into_iter().zip(shows.into_iter().zip(&row)) {
        use cmdmx_scene::RowShow::{Hidden, Name, Number};
        for (e, on) in [(name, show == Name), (num, show == Number)] {
            if let Ok((_, _, _, _, mut v, _)) = labels.get_mut(e) {
                v.set_if_neq(shown(on));
            }
        }
        match show {
            Name => taken.push(l.name),
            Number => taken.push(l.number),
            Hidden => {}
        }
    }
    for (e, on) in (waiting.into_iter()).zip(cmdmx_scene::numbers_shown(&taken, &near)) {
        if let Ok((_, _, _, _, mut v, _)) = labels.get_mut(e) {
            v.set_if_neq(shown(on));
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn body() -> Body {
        Body {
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
        }
    }

    #[test]
    fn vis_06_a_renumber_rebuilds_the_unplaced_label() {
        let mut a = Scene::new(Deck::default());
        a.bodies.push(body());
        let mut b = a.clone();
        b.bodies[0].number = 12;
        assert!(!same_structure(&a, &b), "a new number needs a new label");
        b.bodies[0].number = 3;
        b.bodies[0].light.i = 1.0;
        assert!(same_structure(&a, &b), "only the light changed");
    }

    /// VIS-92..94: what `relight` writes for one lit fixture: the lens's colour, the beam's, the
    /// pool's (linear, its intensity included).
    fn relit(rgb: [f32; 3], i: f32) -> [[f32; 3]; 3] {
        use bevy::ecs::system::RunSystemOnce;
        let mut s = Scene::new(Deck::default());
        s.bodies.push(Body {
            placed: true,
            at: [0.0, 2.0, 4.0],
            light: Light { i, rgb },
            ..body()
        });
        let mut w = World::new();
        w.insert_resource(Current {
            scene: Some(s),
            connected: true,
            ..default()
        });
        w.init_resource::<Time>();
        w.insert_resource(crate::split::Split::new(&Deck::default()));
        let mut lenses = Assets::<StandardMaterial>::default();
        let mut beams = Assets::<BeamMaterial>::default();
        let (lens, beam) = (
            lenses.add(StandardMaterial::default()),
            beams.add(BeamMaterial::default()),
        );
        w.insert_resource(lenses);
        w.insert_resource(beams);
        let emit = Emit {
            body: 0,
            source: Source::Body,
        };
        w.spawn((Lens, emit, MeshMaterial3d(lens.clone())));
        let shape = BeamShape {
            key: None,
            len: 4.0,
        };
        let cone = MeshMaterial3d(beam.clone());
        w.spawn((BeamCone, emit, cone, shape, Visibility::Hidden));
        let pool = (
            Pool,
            emit,
            SpotLight::default(),
            PoolPower(1.0),
            Visibility::Hidden,
        );
        let pool = w.spawn(pool).id();
        w.run_system_once(relight).unwrap();
        let lens = w.resource::<Assets<StandardMaterial>>().get(&lens).unwrap();
        let beam = w.resource::<Assets<BeamMaterial>>().get(&beam).unwrap();
        let spot = w.get::<SpotLight>(pool).unwrap();
        let rgb = |c: Color| c.to_linear().to_vec3();
        [
            rgb(lens.base_color).to_array(),
            beam.beam.colour.truncate().to_array(),
            (rgb(spot.color) * spot.intensity / POOL_LUMENS).to_array(),
        ]
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    /// VIS-92 amended (FIX-123): a bar's one pool carries the light of its four cells' pools together.
    #[test]
    fn vis_92_fix_123_a_bars_pool_has_its_cells_light_together() {
        use bevy::ecs::system::RunSystemOnce;
        let light = Light {
            i: 1.0,
            rgb: [0.2, 0.4, 1.0],
        };
        let cell = |x: f32| cmdmx_scene::Cell {
            at: [x, 2.0, 4.0],
            light,
            head: None,
        };
        let mut s = Scene::new(Deck::default());
        s.bodies.push(Body {
            kind: Kind::Bar,
            placed: true,
            at: [0.0, 2.0, 4.0],
            light,
            cells: vec![cell(-0.15), cell(-0.05), cell(0.05), cell(0.15)],
            ..body()
        });
        assert_eq!(s.pools(0), vec![Source::Bar]);
        let mut w = World::new();
        w.insert_resource(Current {
            scene: Some(s),
            connected: true,
            ..default()
        });
        w.init_resource::<Time>();
        w.insert_resource(crate::split::Split::new(&Deck::default()));
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Assets<BeamMaterial>>();
        let pool = |w: &mut World, source| {
            let emit = Emit { body: 0, source };
            let p = (
                Pool,
                emit,
                SpotLight::default(),
                PoolPower(1.0),
                Visibility::Hidden,
            );
            w.spawn(p).id()
        };
        let (bar, one) = (pool(&mut w, Source::Bar), pool(&mut w, Source::Cell(0)));
        w.run_system_once(relight).unwrap();
        let (bar, one) = (
            w.get::<SpotLight>(bar).unwrap(),
            w.get::<SpotLight>(one).unwrap(),
        );
        assert_eq!(bar.color, one.color, "the cells' colour");
        assert!(
            (bar.intensity / one.intensity - 4.0).abs() < 1e-3,
            "{} against {}",
            bar.intensity,
            one.intensity
        );
    }

    #[test]
    fn vis_92_lens_beam_and_pool_have_one_colour() {
        // Warm white and FIX-86's deep blue, each over its largest channel.
        for rgb in [cmdmx_scene::WARM_WHITE, [0.0, 0.02, 0.58]] {
            let want = Light { i: 1.0, rgb }.beam();
            let hue = |c: [f32; 3]| c.map(|v| v / c.iter().fold(0.0, |a: f32, &b| a.max(b)));
            for (what, got) in ["lens", "beam", "pool"].iter().zip(relit(rgb, 1.0)) {
                assert!(near(hue(got), hue(want)), "{what}: {got:?}, want {want:?}");
            }
        }
    }

    #[test]
    fn vis_92_half_intensity_is_half_the_light_in_lens_beam_and_pool() {
        let (full, half) = (
            relit(cmdmx_scene::WARM_WHITE, 1.0),
            relit(cmdmx_scene::WARM_WHITE, 0.5),
        );
        for (f, h) in full.into_iter().zip(half) {
            assert!(near(f.map(|c| c / 2.0), h), "{f:?} {h:?}");
        }
        let white = relit([1.0; 3], 1.0);
        assert!(near(white[1], [1.0; 3]) && near(white[2], [1.0; 3]));
    }

    #[test]
    fn vis_94_the_beam_and_its_pool_are_lifted_and_the_lens_is_not() {
        let blue = [0.0, 0.02, 0.58];
        let linear = Light { i: 1.0, rgb: blue }.beam();
        let k = cmdmx_scene::lift(linear);
        let [lens, beam, pool] = relit(blue, 1.0);
        assert!(near(beam, linear.map(|c| c * k)), "{beam:?}");
        assert!(near(pool, linear.map(|c| c * k)), "{pool:?}");
        assert!(near(
            lens,
            linear.map(|c| c * cmdmx_scene::lens_glow(1.0, 1.0))
        ));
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
