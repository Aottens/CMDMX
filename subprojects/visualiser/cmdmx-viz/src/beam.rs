//! VIS-80, VIS-83: a beam is light in the haze. One capped cone per beam drawn by `beam.wesl`,
//! which sums the light scattered along each view ray; the cones add up in HDR. This file is the
//! material, its uniform and the cone's mesh; the numbers are `cmdmx-scene`'s.
use bevy::asset::{embedded_asset, RenderAssetUsages};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Extent3d, Face, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use cmdmx_scene::{
    falloff_knots, haze_density, haze_noise, held_field, scattering, GOBO_BLUR, HAZE_DRIFT,
    HAZE_TEXELS, HAZE_TILE, REF_LENS, SCATTER_G,
};

/// The cone's sides.
const SIDES: usize = 24;

/// What the shader gets for one beam (Bevy's world axes); `beam.wesl`'s `Beam` has the same layout.
#[derive(ShaderType, Clone, Copy, PartialEq, Debug, Default)]
pub struct BeamUniform {
    /// The lens centre, and the lens diameter.
    pub lens_at: Vec4,
    /// The unit axis, and the length where the cone is capped.
    pub axis: Vec4,
    /// Linear colour times intensity (and the dimming), and the scattering coefficient.
    pub colour: Vec4,
    /// The cut-off half angle (radians), the beam angle (degrees), the extinction and the steps.
    pub shape: Vec4,
    /// `SCATTER_G`, `REF_LENS`, one over `HAZE_TILE` and VIS-99's `GOBO_BLUR`.
    pub consts: Vec4,
    /// The falloff's knots (degrees off the axis, the light, the slope).
    pub xs: Vec4,
    pub ys: Vec4,
    pub slopes: Vec4,
    /// VIS-95: xyz the haze's drift in tiles per second (plan axes), w the unevenness.
    pub haze: Vec4,
    /// VIS-99: xyz the picture's right (Bevy's axes), w the tangent of half the field angle.
    pub gobo_x: Vec4,
    /// VIS-99: xyz the picture's top; w is 1 with a gobo, 0 without.
    pub gobo_y: Vec4,
    /// VIS-105: x is the beam's place in the cut buffer plus one (`cuts.rs`), 0 when no tube cuts it.
    pub cut: Vec4,
}

impl BeamUniform {
    /// VIS-80: a beam's shape: `from` the lens along the unit `dir` for `len` metres (where the cone
    /// is capped), its lens diameter, beam angle and field angle (degrees).
    pub fn new(from: Vec3, dir: Vec3, len: f32, lens: f32, angle: f32, field: f32) -> BeamUniform {
        let knots = falloff_knots(angle, field);
        let col = |k: usize| Vec4::from_array(knots.map(|n| n.get(k).copied().unwrap_or(0.0)));
        BeamUniform {
            lens_at: from.extend(lens),
            axis: dir.extend(len),
            shape: Vec4::new((knots[3][0]).to_radians(), angle, 0.0, 1.0),
            consts: Vec4::new(SCATTER_G, REF_LENS, 1.0 / HAZE_TILE, GOBO_BLUR),
            haze: (Vec3::from(HAZE_DRIFT) / HAZE_TILE).extend(0.0),
            xs: col(0),
            ys: col(1),
            slopes: col(2),
            ..default()
        }
    }

    /// VIS-80, VIS-83: the light of the moment: the linear colour at its intensity, the haze level's
    /// scattering and extinction, the steps, and VIS-95's unevenness of the haze.
    pub fn lit(self, colour: [f32; 3], level: u8, steps: u32, uneven: f32) -> BeamUniform {
        BeamUniform {
            haze: self.haze.with_w(uneven),
            colour: Vec3::from(colour).extend(scattering(level)),
            shape: self.shape.with_z(haze_density(level)).with_w(steps as f32),
            ..self
        }
    }

    /// VIS-99: the picture of a gobo in the beam (`None`: no gobo), for a beam of field angle `field`.
    pub fn gobo(self, axes: Option<(Vec3, Vec3)>, field: f32) -> BeamUniform {
        let (right, up) = axes.unwrap_or_default();
        let tan = (held_field(field).to_radians() / 2.0).tan();
        BeamUniform {
            gobo_x: right.extend(tan),
            gobo_y: up.extend(f32::from(u8::from(axes.is_some()))),
            ..self
        }
    }

    /// VIS-83: the beam's apparent size from `eye` in radians: its length and far width over the
    /// distance to its middle.
    pub fn size(&self, eye: Vec3) -> f32 {
        let (len, lens) = (self.axis.w, self.lens_at.w);
        let width = lens + 2.0 * len * self.shape.x.tan();
        let middle = self.lens_at.truncate() + self.axis.truncate() * len / 2.0;
        ((len + width) / eye.distance(middle).max(0.1)).atan()
    }

    /// The cone's points: the lens ring, the cap ring, then the two centres.
    pub fn points(&self) -> Vec<[f32; 3]> {
        let (at, axis, len) = (self.lens_at.truncate(), self.axis.truncate(), self.axis.w);
        let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let e1 = axis.cross(helper).normalize_or_zero();
        let e2 = axis.cross(e1);
        let ring = |centre: Vec3, r: f32| {
            (0..SIDES).map(move |i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / SIDES as f32).sin_cos();
                (centre + (e1 * c + e2 * s) * r).to_array()
            })
        };
        let cap = at + axis * len;
        ring(at, self.lens_at.w / 2.0)
            .chain(ring(cap, self.lens_at.w / 2.0 + len * self.shape.x.tan()))
            .chain([at.to_array(), cap.to_array()])
            .collect()
    }
}

/// VIS-80: a beam's material.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
#[bind_group_data(BeamKey)]
pub struct BeamMaterial {
    #[uniform(0)]
    pub beam: BeamUniform,
    /// VIS-95: the haze's noise, one image for every beam (`None` reads as a flat fallback).
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub noise: Option<Handle<Image>>,
    /// VIS-99: the gobo's picture (`None` reads as a white one; the uniform says whether it counts).
    #[texture(3)]
    #[sampler(4)]
    pub gobo: Option<Handle<Image>>,
    /// VIS-105: the tubes that cut the beams, one buffer for all (`cuts.rs`).
    #[storage(5, read_only)]
    pub cuts: Handle<ShaderBuffer>,
    /// VIS-107: whether the stage has tubes at all; without, the shader has none of their code.
    pub tubes: bool,
}

/// VIS-107: which of the two shaders a beam gets.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BeamKey {
    pub tubes: bool,
}

impl From<&BeamMaterial> for BeamKey {
    fn from(m: &BeamMaterial) -> Self {
        Self { tubes: m.tubes }
    }
}

/// VIS-95: the handle of the haze's noise, made once.
#[derive(Resource)]
pub struct HazeNoise(pub Handle<Image>);

fn haze_image(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    let n = HAZE_TEXELS as u32;
    let mut image = Image::new(
        Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: n,
        },
        TextureDimension::D3,
        haze_noise(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    let repeat = ImageAddressMode::Repeat;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: repeat,
        address_mode_v: repeat,
        address_mode_w: repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    commands.insert_resource(HazeNoise(images.add(image)));
}

impl Material for BeamMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://cmdmx_viz/beam.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The back faces, so each pixel is shaded once and a camera inside the cone sees it; the
        // shader clips by the depth prepass itself, so nothing is depth tested.
        descriptor.primitive.cull_mode = Some(Face::Front);
        if let Some(d) = descriptor.depth_stencil.as_mut() {
            d.depth_compare = Some(CompareFunction::Always);
            d.depth_write_enabled = Some(false);
        }
        if let (true, Some(f)) = (key.bind_group_data.tubes, descriptor.fragment.as_mut()) {
            f.shader_defs.push("TUBES".into());
        }
        Ok(())
    }
}

pub struct BeamPlugin;

impl Plugin for BeamPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "beam.wesl");
        app.add_plugins(MaterialPlugin::<BeamMaterial>::default())
            .add_systems(PreStartup, haze_image);
    }
}

/// A capped cone: points written by `BeamUniform::points`, closed by both end discs so its back
/// faces hold the volume from any side. Counter-clockwise seen from outside.
pub fn mesh() -> Mesh {
    let n = SIDES as u32;
    let idx = (0..n).flat_map(|i| {
        let j = (i + 1) % n;
        [
            [i, j, n + j, i, n + j, n + i],
            [2 * n, j, i, 2 * n + 1, n + i, n + j],
        ]
        .concat()
    });
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; SIDES * 2 + 2])
    .with_inserted_indices(Indices::U32(idx.collect()))
}
