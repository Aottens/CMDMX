//! FIX-121 (VIS-13, VIS-84): many beams in the picture at once, drawn together at a lower resolution.
//!
//! When the lit beams cover too many pixels together (`cmdmx_scene::wide_factor`), `plan` takes them out of
//! their cones and `draw` renders them all at once, one pass at 1/N of the view's size, and adds the result to
//! the picture: a pass for the depth's range per low pixel, one for the beams (`beam.wesl`'s `WIDE` variant), one
//! to add them back (`wide.wesl`). Below that nothing here runs and the cones draw as before.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::camera::visibility::VisibilitySystems;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::log::warn_once;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::*;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::texture::{GpuImage, TextureCache};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::ShaderDefVal;
use cmdmx_scene::{beams_per_ray, wide_factor, Cone};

use crate::beam::{BeamMaterial, BeamUniform, HazeNoise};
use crate::cuts::CutBuffer;
use crate::rig::BeamCone;
use crate::split::ViewCam;

/// The rays that stand for a view's cost: a grid of this many across and down.
const RAYS: (u32, u32) = (10, 6);
/// What the beams' light is kept in: HDR, as the cones' target.
const COLOUR: TextureFormat = TextureFormat::Rgba16Float;
/// The depth's range per low pixel: the farthest and the nearest.
const RANGE: TextureFormat = TextureFormat::Rg32Float;
/// The beam pass draws a cone from this many vertices (`beam.wesl`'s `wide_vertex`: 24 sides of 12).
const CONE_VERTICES: u32 = 288;

/// The beams drawn together this frame, and what the pass needs to light them; made by `plan`, read by `draw`.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Wide {
    pub beams: Vec<BeamUniform>,
    pub noise: Handle<Image>,
    pub cuts: Handle<ShaderBuffer>,
    /// VIS-107: whether the stage has tubes, so which of the two shaders draws.
    pub tubes: bool,
}

/// The factor N one view draws the beams smaller by (1: not smaller). A camera without it (a snapshot's)
/// draws them at 1.
#[derive(Component, Clone, Copy, PartialEq, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct WideFactor(pub u32);

pub struct WidePlugin;

impl Plugin for WidePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "wide.wesl");
        app.init_resource::<Wide>()
            .add_plugins((
                ExtractResourcePlugin::<Wide>::default(),
                ExtractComponentPlugin::<WideFactor>::default(),
            ))
            // Before visibility is passed on, so a hidden cone is hidden for this frame's draw.
            .add_systems(
                PostUpdate,
                plan.before(VisibilitySystems::VisibilityPropagate),
            );
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<BeamBuffer>()
            .add_systems(RenderStartup, init)
            .add_systems(Render, upload.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                draw.after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

/// A lit beam without a gobo: one that can be drawn with the others (a gobo is a sharp picture, which a low
/// resolution would blur: its cone draws it).
fn wideable<'a>(
    mats: &'a Assets<BeamMaterial>,
    material: &MeshMaterial3d<BeamMaterial>,
    visible: &Visibility,
) -> Option<&'a BeamMaterial> {
    mats.get(&material.0)
        .filter(|m| *visible != Visibility::Hidden && m.beam.gobo_y.w == 0.0)
}

fn cone_of(b: &BeamUniform) -> Cone {
    Cone {
        lens_at: b.lens_at.truncate().to_array(),
        axis: b.axis.truncate().to_array(),
        lens: b.lens_at.w,
        half: b.shape.x,
        len: b.axis.w,
    }
}

/// The eyes and directions of a grid of rays through the view.
fn view_rays(cam: &Camera, at: &Transform) -> Vec<([f32; 3], [f32; 3])> {
    let Some(rect) = cam.logical_viewport_rect() else {
        return Vec::new();
    };
    let at = GlobalTransform::from(*at);
    (0..RAYS.0 * RAYS.1)
        .filter_map(|i| {
            let (x, y) = ((i % RAYS.0) as f32 + 0.5, (i / RAYS.0) as f32 + 0.5);
            let cell = Vec2::new(x / RAYS.0 as f32, y / RAYS.1 as f32);
            let ray = cam
                .viewport_to_world(&at, rect.min + rect.size() * cell)
                .ok()?;
            Some((ray.origin.to_array(), ray.direction.to_array()))
        })
        .collect()
}

/// FIX-121: the factor for a view: what its beams cost (the beams a ray meets, over its pixels), as `views`
/// views share the budget.
fn view_factor(cam: &Camera, at: &Transform, cones: &[Cone], views: usize) -> u32 {
    let Some(size) = cam.physical_viewport_size() else {
        return 1;
    };
    let per_ray = beams_per_ray(cones, &view_rays(cam, at));
    wide_factor(per_ray * size.x as f32 * size.y as f32, views)
}

/// FIX-121 (VIS-13): decides each frame whether the beams are drawn together: gives each active view its factor,
/// and when one is above 1 takes every lit cone without a gobo into `Wide` and hides it. `rig::relight` shows
/// the lit cones again every frame, so what is hidden here never has to be undone.
pub fn plan(
    mut wide: ResMut<Wide>,
    noise: Res<HazeNoise>,
    cuts: Res<CutBuffer>,
    mats: Res<Assets<BeamMaterial>>,
    mut cones: Query<(&MeshMaterial3d<BeamMaterial>, &mut Visibility), With<BeamCone>>,
    cams: Query<(Entity, &Camera, &Transform, Option<&WideFactor>), With<ViewCam>>,
    mut commands: Commands,
) {
    // Only when there is something to clear, so a stage of few beams extracts nothing.
    if !wide.beams.is_empty() {
        wide.beams.clear();
    }
    let lit: Vec<Cone> = cones
        .iter()
        .filter_map(|(m, v)| wideable(&mats, m, v))
        .map(|m| cone_of(&m.beam))
        .collect();
    let views = cams.iter().filter(|c| c.1.is_active).count();
    let mut together = false;
    for (view, cam, at, kept) in cams.iter().filter(|c| c.1.is_active) {
        let n = view_factor(cam, at, &lit, views);
        together |= n > 1;
        if kept.map(|k| k.0) != Some(n) {
            commands.entity(view).insert(WideFactor(n));
        }
    }
    if !together {
        return;
    }
    wide.noise = noise.0.clone();
    wide.cuts = cuts.0.clone();
    for (material, mut visible) in &mut cones {
        let Some(m) = wideable(&mats, material, &visible) else {
            continue;
        };
        wide.tubes = m.tubes;
        wide.beams.push(m.beam);
        *visible = Visibility::Hidden;
    }
}

/// The beams on the GPU, one buffer for all.
#[derive(Resource, Default)]
struct BeamBuffer(StorageBuffer<Vec<BeamUniform>>);

fn upload(
    wide: Res<Wide>,
    mut buffer: ResMut<BeamBuffer>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if wide.beams.is_empty() {
        return;
    }
    buffer.0.get_mut().clone_from(&wide.beams);
    buffer.0.write_buffer(&device, &queue);
}

/// The pipelines and what they bind, made once.
#[derive(Resource)]
struct Pipes {
    depth_layout: BindGroupLayoutDescriptor,
    beams_layout: BindGroupLayoutDescriptor,
    up_layout: BindGroupLayoutDescriptor,
    depth: CachedRenderPipelineId,
    /// The beam pass without and with the tubes' code (VIS-107).
    beams: CachedRenderPipelineId,
    beams_tubes: CachedRenderPipelineId,
    up: CachedRenderPipelineId,
    /// The haze's: linear and repeating.
    haze: Sampler,
}

fn plain() -> BindGroupLayoutEntryBuilder {
    texture_2d(TextureSampleType::Float { filterable: false })
}

fn target(format: TextureFormat, blend: Option<BlendState>) -> Option<ColorTargetState> {
    Some(ColorTargetState {
        format,
        blend,
        write_mask: ColorWrites::ALL,
    })
}

/// Added to what is there, as the cones' `Add`.
fn add() -> Option<BlendState> {
    let one = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    Some(BlendState {
        color: one,
        alpha: one,
    })
}

/// The beam pass's pipeline: `WIDE`, with the tubes' code when `tubes`. Two colour targets, the light by the
/// nearest surface and by the farthest.
fn beams_pipeline(
    cache: &PipelineCache,
    layout: &BindGroupLayoutDescriptor,
    shader: &Handle<Shader>,
    tubes: bool,
) -> CachedRenderPipelineId {
    let mut defs: Vec<ShaderDefVal> = vec!["WIDE".into()];
    if tubes {
        defs.push("TUBES".into());
    }
    cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("wide beams".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            shader_defs: defs.clone(),
            entry_point: Some("wide_vertex".into()),
            buffers: vec![],
            ..default()
        },
        fragment: Some(FragmentState {
            shader: shader.clone(),
            shader_defs: defs,
            entry_point: Some("wide_fragment".into()),
            targets: vec![target(COLOUR, add()), target(COLOUR, add())],
            ..default()
        }),
        primitive: PrimitiveState {
            cull_mode: Some(Face::Front),
            ..default()
        },
        ..default()
    })
}

/// A full-screen pass of `wide.wesl`'s `entry`.
fn screen_pipeline(
    cache: &PipelineCache,
    full: &FullscreenShader,
    label: &'static str,
    layout: &BindGroupLayoutDescriptor,
    shader: &Handle<Shader>,
    defs: Vec<ShaderDefVal>,
    entry: &'static str,
    out: Option<ColorTargetState>,
) -> CachedRenderPipelineId {
    cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some(label.into()),
        layout: vec![layout.clone()],
        vertex: full.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: shader.clone(),
            shader_defs: defs,
            entry_point: Some(entry.into()),
            targets: vec![out],
            ..default()
        }),
        ..default()
    })
}

/// Queues both beam pipelines, so neither has to compile when first needed (a stage gets its first truss while
/// it plays).
fn init(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    full: Res<FullscreenShader>,
    assets: Res<AssetServer>,
) {
    let beam: Handle<Shader> = assets.load("embedded://cmdmx_viz/beam.wesl");
    let wide: Handle<Shader> = load_embedded_asset!(assets.as_ref(), "wide.wesl");
    let view = || uniform_buffer::<ViewUniform>(true);
    let depth_layout = BindGroupLayoutDescriptor::new(
        "wide depth",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, view()),
                (1, texture_depth_2d()),
                (6, uniform_buffer::<Vec4>(false)),
            ),
        ),
    );
    let beams_layout = BindGroupLayoutDescriptor::new(
        "wide beams",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                view(),
                uniform_buffer::<GlobalsUniform>(false),
                plain(),
                storage_buffer_read_only::<Vec<BeamUniform>>(false),
                storage_buffer_read_only::<Vec<Vec4>>(false),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let up_layout = BindGroupLayoutDescriptor::new(
        "wide up",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, view()),
                (1, texture_depth_2d()),
                (2, plain()),
                (3, plain()),
                (4, plain()),
                (6, uniform_buffer::<Vec4>(false)),
            ),
        ),
    );
    let depth = screen_pipeline(
        &cache,
        &full,
        "wide depth",
        &depth_layout,
        &wide,
        vec!["DEPTH".into()],
        "range",
        target(RANGE, None),
    );
    let up = screen_pipeline(
        &cache,
        &full,
        "wide up",
        &up_layout,
        &wide,
        vec![],
        "up",
        target(COLOUR, add()),
    );
    let repeat = AddressMode::Repeat;
    commands.insert_resource(Pipes {
        beams: beams_pipeline(&cache, &beams_layout, &beam, false),
        beams_tubes: beams_pipeline(&cache, &beams_layout, &beam, true),
        haze: device.create_sampler(&SamplerDescriptor {
            address_mode_u: repeat,
            address_mode_v: repeat,
            address_mode_w: repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        depth_layout,
        beams_layout,
        up_layout,
        depth,
        up,
    });
}

/// The three pipelines of this frame, or none: while one compiles, nothing is drawn (the cones are hidden for
/// it), and one that failed must be said, or the beams just go.
fn pipelines<'a>(
    pipes: &Pipes,
    cache: &'a PipelineCache,
    tubes: bool,
) -> Option<[&'a RenderPipeline; 3]> {
    let beams = if tubes {
        pipes.beams_tubes
    } else {
        pipes.beams
    };
    let ids = [pipes.depth, beams, pipes.up];
    let got = ids.map(|id| cache.get_render_pipeline(id));
    if let [Some(a), Some(b), Some(c)] = got {
        return Some([a, b, c]);
    }
    for id in ids {
        if let CachedPipelineState::Err(e) = cache.get_render_pipeline_state(id) {
            warn_once!("FIX-121: the beams cannot be drawn together, their pipeline failed: {e}");
        }
    }
    None
}

/// One colour target, cleared first.
fn cleared(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(default()),
            store: StoreOp::Store,
        },
    })
}

/// FIX-121: the three passes of a view: the depth's range per low pixel, every beam into a target of 1/N the
/// view's size (the light by the nearest surface and by the farthest), and the light added to the picture.
fn draw(
    view: ViewQuery<(
        &ExtractedCamera,
        &ViewTarget,
        &ViewUniformOffset,
        &ViewPrepassTextures,
        Option<&WideFactor>,
    )>,
    wide: Res<Wide>,
    pipes: Res<Pipes>,
    cache: Res<PipelineCache>,
    beams: Res<BeamBuffer>,
    views: Res<ViewUniforms>,
    globals: Res<GlobalsBuffer>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    images: Res<RenderAssets<GpuImage>>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    if wide.beams.is_empty() {
        return;
    }
    let (camera, target, offset, prepass, factor) = view.into_inner();
    let Some(size) = camera.physical_viewport_size else {
        return;
    };
    let (Some(depth), Some([depth_pipe, beams_pipe, up_pipe])) = (
        prepass.depth_only_view(),
        pipelines(&pipes, &cache, wide.tubes),
    ) else {
        return;
    };
    let (Some(v), Some(g), Some(b), Some(cuts), Some(noise)) = (
        views.uniforms.binding(),
        globals.buffer.binding(),
        beams.0.binding(),
        buffers.get(&wide.cuts),
        images.get(&wide.noise),
    ) else {
        return;
    };
    let n = factor.map_or(1, |f| f.0).max(1);
    let mut n_uniform = UniformBuffer::from(Vec4::splat(n as f32));
    n_uniform.write_buffer(&device, &queue);
    let Some(n_binding) = n_uniform.binding() else {
        return;
    };
    let low = Extent3d {
        width: size.x.div_ceil(n),
        height: size.y.div_ceil(n),
        depth_or_array_layers: 1,
    };
    let mut texture = |label, format| {
        textures.get(
            &device,
            TextureDescriptor {
                label: Some(label),
                size: low,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    };
    let (range, near, far) = (
        texture("wide range", RANGE),
        texture("wide near", COLOUR),
        texture("wide far", COLOUR),
    );
    {
        let layout = cache.get_bind_group_layout(&pipes.depth_layout);
        let entries =
            BindGroupEntries::with_indices(((0, v.clone()), (1, depth), (6, n_binding.clone())));
        let group = device.create_bind_group("wide depth", &layout, &entries);
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("wide depth"),
            color_attachments: &[cleared(&range.default_view)],
            ..default()
        });
        pass.set_render_pipeline(depth_pipe);
        pass.set_bind_group(0, &group, &[offset.offset]);
        pass.draw(0..3, 0..1);
    }
    {
        let layout = cache.get_bind_group_layout(&pipes.beams_layout);
        let entries = BindGroupEntries::sequential((
            v.clone(),
            g,
            &range.default_view,
            b,
            cuts.buffer.as_entire_binding(),
            &noise.texture_view,
            &pipes.haze,
        ));
        let group = device.create_bind_group("wide beams", &layout, &entries);
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("wide beams"),
            color_attachments: &[cleared(&near.default_view), cleared(&far.default_view)],
            ..default()
        });
        pass.set_viewport(
            0.0,
            0.0,
            size.x as f32 / n as f32,
            size.y as f32 / n as f32,
            0.0,
            1.0,
        );
        pass.set_render_pipeline(beams_pipe);
        pass.set_bind_group(0, &group, &[offset.offset]);
        pass.draw(0..CONE_VERTICES, 0..wide.beams.len() as u32);
    }
    let layout = cache.get_bind_group_layout(&pipes.up_layout);
    let entries = BindGroupEntries::with_indices((
        (0, v),
        (1, depth),
        (2, &range.default_view),
        (3, &near.default_view),
        (4, &far.default_view),
        (6, n_binding),
    ));
    let group = device.create_bind_group("wide up", &layout, &entries);
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("wide up"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        ..default()
    });
    if let Some(viewport) = &camera.viewport {
        pass.set_camera_viewport(viewport);
    }
    pass.set_render_pipeline(up_pipe);
    pass.set_bind_group(0, &group, &[offset.offset]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used, deprecated)]
mod tests {
    use super::*;
    use crate::beam::{BeamMaterial, BeamUniform, HazeNoise};
    use crate::cuts::CutBuffer;
    use crate::rig::BeamCone;
    use crate::split::ViewCam;
    use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
    use bevy::ecs::system::RunSystemOnce;

    /// A view of 2184 × 1604 pixels 12 m before `cells` lit cells that shine at it, one beam with a gobo among
    /// them and one that is dark.
    fn world(cells: usize) -> (World, Vec<Entity>, Entity, Entity) {
        let mut w = World::new();
        let mut mats = Assets::<BeamMaterial>::default();
        let mut cone = |w: &mut World, x: f32, gobo: bool, lit: bool| {
            let beam = BeamUniform::new(Vec3::new(x, 5.0, 0.0), Vec3::Z, 20.0, 0.1, 40.0, 60.0)
                .lit([1.0; 3], 70, 4, 0.35)
                .gobo(gobo.then_some((Vec3::X, Vec3::Y)), 60.0);
            let m = mats.add(BeamMaterial { beam, ..default() });
            let v = if lit {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            w.spawn((BeamCone, MeshMaterial3d(m), v)).id()
        };
        let lit = (0..cells)
            .map(|i| cone(&mut w, i as f32 * 0.1 - 4.0, false, true))
            .collect();
        let gobo = cone(&mut w, 0.0, true, true);
        let dark = cone(&mut w, 0.0, false, false);
        w.insert_resource(mats);
        w.insert_resource(HazeNoise(Handle::default()));
        w.insert_resource(CutBuffer(Handle::default()));
        w.init_resource::<Wide>();
        let at = Transform::from_xyz(0.0, 5.0, 12.0);
        w.spawn((
            ViewCam(0),
            at,
            GlobalTransform::from(at),
            Camera {
                computed: ComputedCameraValues {
                    clip_from_view: Mat4::perspective_infinite_reverse_rh(
                        0.8,
                        2184.0 / 1604.0,
                        0.1,
                    ),
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(2184, 1604),
                        scale_factor: 2.0,
                    }),
                    ..default()
                },
                ..default()
            },
        ));
        (w, lit, gobo, dark)
    }

    fn shown(w: &World, e: Entity) -> bool {
        w.get::<Visibility>(e) != Some(&Visibility::Hidden)
    }

    fn factor(w: &mut World) -> u32 {
        w.query::<&WideFactor>().single(w).map_or(1, |f| f.0)
    }

    #[test]
    fn vis_13_eighty_cells_in_the_face_are_drawn_together() {
        let (mut w, lit, gobo, dark) = world(80);
        w.run_system_once(plan).unwrap();
        assert_eq!(w.resource::<Wide>().beams.len(), 80);
        assert!(factor(&mut w) > 1, "at a lower resolution");
        assert!(
            lit.iter().all(|&e| !shown(&w, e)),
            "and not a second time by their own cones"
        );
        assert!(
            shown(&w, gobo),
            "a gobo is a sharp picture: its cone draws it as before"
        );
        assert!(!shown(&w, dark));
    }

    #[test]
    fn vis_13_a_few_beams_are_drawn_as_before() {
        let (mut w, lit, gobo, _) = world(2);
        w.run_system_once(plan).unwrap();
        assert!(w.resource::<Wide>().beams.is_empty());
        assert!(lit.iter().all(|&e| shown(&w, e)) && shown(&w, gobo));
    }

    #[test]
    fn vis_13_the_next_frame_starts_anew() {
        let (mut w, lit, _, _) = world(80);
        w.run_system_once(plan).unwrap();
        // `relight` shows every lit cone again each frame; here all but two have gone dark.
        for &e in &lit[..2] {
            *w.get_mut::<Visibility>(e).unwrap() = Visibility::Inherited;
        }
        w.run_system_once(plan).unwrap();
        assert!(w.resource::<Wide>().beams.is_empty());
        assert!(shown(&w, lit[0]) && shown(&w, lit[1]));
    }
}
