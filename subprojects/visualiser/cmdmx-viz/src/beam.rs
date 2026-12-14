//! VIS-80, VIS-83: a beam is light in the haze. One capped cone per beam drawn by `beam.wesl`,
//! which sums the light scattered along each view ray; the cones add up in HDR. This file is the
//! material, its uniform and the cone's mesh; the numbers are `cmdmx-scene`'s.
use bevy::asset::{embedded_asset, RenderAssetUsages};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Face, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use cmdmx_scene::{falloff_knots, haze_density, scattering, FADE_POWER, SCATTER_G};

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
    /// `SCATTER_G` and `FADE_POWER`.
    pub consts: Vec4,
    /// The falloff's knots (degrees off the axis, the light, the slope).
    pub xs: Vec4,
    pub ys: Vec4,
    pub slopes: Vec4,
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
            consts: Vec4::new(SCATTER_G, FADE_POWER, 0.0, 0.0),
            xs: col(0),
            ys: col(1),
            slopes: col(2),
            ..default()
        }
    }

    /// VIS-80, VIS-83: the light of the moment: the linear colour at its intensity, the haze level's
    /// scattering and extinction, and the steps.
    pub fn lit(self, colour: [f32; 3], level: u8, steps: u32) -> BeamUniform {
        BeamUniform {
            colour: Vec3::from(colour).extend(scattering(level)),
            shape: self.shape.with_z(haze_density(level)).with_w(steps as f32),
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
pub struct BeamMaterial {
    #[uniform(0)]
    pub beam: BeamUniform,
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
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The back faces, so each pixel is shaded once and a camera inside the cone sees it; the
        // shader clips by the depth prepass itself, so nothing is depth tested.
        descriptor.primitive.cull_mode = Some(Face::Front);
        if let Some(d) = descriptor.depth_stencil.as_mut() {
            d.depth_compare = Some(CompareFunction::Always);
            d.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

pub struct BeamPlugin;

impl Plugin for BeamPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "beam.wesl");
        app.add_plugins(MaterialPlugin::<BeamMaterial>::default());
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
