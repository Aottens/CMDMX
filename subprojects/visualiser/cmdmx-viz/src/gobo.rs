//! VIS-99, VIS-100: a fixture's gobo in its beams and pools. The images of the pictures (the twelve
//! stand-ins and the ones the scene read), and the system that gives each beam and pool its
//! fixture's gobo every frame. The maths is `cmdmx-scene`'s (`gobo_beam.rs`).
#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::SpotLightTexture;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use cmdmx_scene::{stand_in, turned, GoboArt, Picture, Scene, GOBO_TEXELS, STAND_INS};
use std::collections::HashMap;
use std::sync::Arc;

use crate::beam::BeamMaterial;
use crate::rig::{Emit, Pool};
use crate::view::to_bevy;
use crate::Current;

/// VIS-98: the images of the gobo pictures: the stand-ins, made once, and the scene's read pictures,
/// made when first asked for and again when the scene holds another picture of that name.
#[derive(Resource, Default)]
pub struct Gobos {
    stand: Vec<Handle<Image>>,
    named: HashMap<String, (Arc<Picture>, Handle<Image>)>,
}

/// A picture as an image: `GOBO_TEXELS` squared, one channel, its whole mip chain after level 0
/// (as `Picture::bytes` lays it out), clamped at the edge (the picture's border is black).
fn image(p: &Picture) -> Image {
    let size = Extent3d {
        width: GOBO_TEXELS as u32,
        height: GOBO_TEXELS as u32,
        depth_or_array_layers: 1,
    };
    let mut i = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    i.data = Some(p.bytes().to_vec());
    i.texture_descriptor.mip_level_count = GOBO_TEXELS.ilog2() + 1;
    let (clamp, linear) = (ImageAddressMode::ClampToEdge, ImageFilterMode::Linear);
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: clamp,
        address_mode_v: clamp,
        mag_filter: linear,
        min_filter: linear,
        mipmap_filter: linear,
        anisotropy_clamp: 8,
        ..default()
    });
    i
}

impl Gobos {
    pub fn new(images: &mut Assets<Image>) -> Gobos {
        let stand = (1..=STAND_INS.len() as u32)
            .map(|n| images.add(image(&stand_in(n))))
            .collect();
        Gobos {
            stand,
            named: HashMap::new(),
        }
    }

    /// VIS-98: the image of `art`; a read picture is made, or made again when the scene's is another.
    // ponytail: an entry stays after the scene drops its picture; a few small images, prune if they grow.
    pub fn handle(
        &mut self,
        images: &mut Assets<Image>,
        scene: &Scene,
        art: GoboArt,
    ) -> Option<Handle<Image>> {
        match art {
            GoboArt::StandIn(n) => {
                let i = usize::try_from(n.max(1) - 1).unwrap_or(0) % self.stand.len().max(1);
                self.stand.get(i).cloned()
            }
            GoboArt::Picture(name) => {
                let pic = scene.picture(name)?;
                if let Some((have, h)) = self.named.get(name) {
                    if Arc::ptr_eq(have, pic) {
                        return Some(h.clone());
                    }
                }
                let h = images.add(image(pic));
                self.named
                    .insert(name.to_string(), (pic.clone(), h.clone()));
                Some(h)
            }
        }
    }
}

/// VIS-98: the stand-ins' images, once.
pub fn setup(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    commands.insert_resource(Gobos::new(&mut images));
}

/// VIS-99, VIS-100: every beam and pool gets its fixture's gobo of the moment: the beam's material
/// its picture and turn, the pool its light texture and the same turn, size and angles. Written only
/// where it differs. Runs every frame: a gobo turns with the clock.
pub fn dress(
    current: Res<Current>,
    time: Res<Time>,
    mut gobos: ResMut<Gobos>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BeamMaterial>>,
    cones: Query<(&Emit, &MeshMaterial3d<BeamMaterial>), Without<Pool>>,
    mut pools: Query<(Entity, &Emit, &mut Transform, Option<&SpotLightTexture>), With<Pool>>,
    mut commands: Commands,
) {
    let Some(scene) = &current.scene else { return };
    let t = time.elapsed_secs_f64();
    // The picture's right and top as Bevy has them, turned by the gobo's own angle.
    let mut look = |e: &Emit| {
        let now = scene.gobo(e.body, t)?;
        let r = scene.ray(e.body, e.source)?;
        let (right, up) = turned(r.right, r.up, now.angle);
        let h = gobos.handle(&mut images, scene, now.art)?;
        Some((h, (to_bevy(right), to_bevy(up))))
    };
    for (e, m) in &cones {
        let (want, axes) = match look(e) {
            Some((h, a)) => (Some(h), Some(a)),
            None => (None, None),
        };
        let Some(mat) = materials.get(&m.0) else {
            continue;
        };
        let Some(r) = scene.ray(e.body, e.source) else {
            continue;
        };
        let u = mat.beam.gobo(axes, r.field);
        if mat.gobo != want || mat.beam != u {
            if let Some(mut mat) = materials.get_mut(&m.0) {
                mat.gobo = want;
                mat.beam = u;
            }
        }
    }
    for (id, e, mut tf, tex) in &mut pools {
        let Some(r) = scene.ray(e.body, e.source) else {
            continue;
        };
        let (want, (right, up)) = match look(e) {
            Some((h, a)) => (Some(h), a),
            None => (None, (to_bevy(r.right), to_bevy(r.up))),
        };
        // Seen along the beam (local -Z), +X is the picture's right and +Y its top.
        let q = Quat::from_mat3(&Mat3::from_cols(right, up, -to_bevy(r.dir)));
        if tf.rotation != q {
            tf.rotation = q;
        }
        if tex.map(|t| &t.image) != want.as_ref() {
            match want {
                Some(image) => commands.entity(id).insert(SpotLightTexture { image }),
                None => commands.entity(id).remove::<SpotLightTexture>(),
            };
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::beam;
    use crate::rig::{aim_beams, relight, BeamCone, BeamShape, PoolPower};
    use bevy::ecs::system::RunSystemOnce;
    use cmdmx_scene::{gobo_pool_angles, gobo_steps, Deck, Source};
    use serde_json::json;

    /// A mover at 4 m with a gobo wheel on channel 4 (open to 5, gobo 1 from 6); `wheel` is its byte.
    fn scene(wheel: u8) -> Scene {
        let a = |n: &str, c: u16| json!({"name": n, "group": "P", "kind": "Ltp", "channel": c});
        let slots =
            json!([{"name": "Open", "from": 0, "to": 5}, {"name": "Gobo 1", "from": 6, "to": 255}]);
        let mut gobo = a("Gobo", 4);
        gobo["group"] = json!("G");
        gobo["slots"] = slots;
        let p = json!({"manufacturer": "Acme", "model": "Spot", "modes": [{"name": "m", "footprint": 4,
            "attributes": [a("Pan", 1), a("Tilt", 2), a("Zoom", 3), gobo]}]});
        let mut s = Scene::new(Deck::default());
        s.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [{"id": 1, "number": 1, "name": "", "kind": "mover",
            "cells": 0, "parked": false, "profile": "A", "mode": "m", "universe": 1, "address": 1,
            "place": {"x": 0.0, "y": 2.0, "z": 4.0, "rot": 20.0}}]}).to_string());
        let reply = json!({"v": 1, "type": "patch.profile", "profile_key": "A", "profile": p});
        s.apply(&reply.to_string());
        s.set_line(1, &[100, 90, 128, wheel]);
        s
    }

    struct Rig {
        w: World,
        cones: Vec<(Entity, Handle<BeamMaterial>)>,
        pool: Entity,
    }

    /// Two cones and a pool of the fixture, the systems' resources.
    fn rig(wheel: u8) -> Rig {
        let mut w = World::new();
        w.insert_resource(Current {
            scene: Some(scene(wheel)),
            connected: true,
            ..default()
        });
        w.init_resource::<Time>();
        w.insert_resource(crate::split::Split::new(&Deck::default()));
        let mut images = Assets::<Image>::default();
        w.insert_resource(Gobos::new(&mut images));
        w.insert_resource(images);
        w.insert_resource(Assets::<StandardMaterial>::default());
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<BeamMaterial>::default();
        let emit = Emit {
            body: 0,
            source: Source::Body,
        };
        let mut cones = Vec::new();
        for _ in 0..2 {
            let m = mats.add(BeamMaterial::default());
            let shape = BeamShape::default();
            let mesh = Mesh3d(meshes.add(beam::mesh()));
            let id = w
                .spawn((
                    BeamCone,
                    emit,
                    shape,
                    mesh,
                    MeshMaterial3d(m.clone()),
                    Visibility::Hidden,
                ))
                .id();
            cones.push((id, m));
        }
        w.insert_resource(meshes);
        w.insert_resource(mats);
        let pool = w
            .spawn((
                Pool,
                emit,
                SpotLight::default(),
                PoolPower(1.0),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        let mut r = Rig { w, cones, pool };
        r.run();
        r
    }

    impl Rig {
        fn run(&mut self) {
            self.w.run_system_once(aim_beams).unwrap();
            self.w.run_system_once(dress).unwrap();
            self.w.run_system_once(relight).unwrap();
        }
        fn beam(&self, k: usize) -> (BeamMaterial, Option<Handle<Image>>) {
            let m = self
                .w
                .resource::<Assets<BeamMaterial>>()
                .get(&self.cones[k].1);
            let m = m.unwrap();
            (m.clone(), m.gobo.clone())
        }
        fn scene(&mut self, wheel: u8) {
            self.w.resource_mut::<Current>().scene = Some(scene(wheel));
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn vis_99_every_beam_of_the_fixture_has_its_gobo() {
        let r = rig(10);
        let (a, b) = (r.beam(0), r.beam(1));
        assert!(a.1.is_some() && a.1 == b.1, "one picture for both beams");
        assert!(a.0.beam.gobo_y.w > 0.0 && a.0.beam.gobo_x == b.0.beam.gobo_x);
        assert!(a.0.beam.gobo_x.w > 0.0, "the field's tangent");
        let right = a.0.beam.gobo_x.truncate();
        assert!(
            (right.length() - 1.0).abs() < 1e-4
                && right.dot(a.0.beam.gobo_y.truncate()).abs() < 1e-4
        );
        // The pieces are the gobo's own.
        let stage = r.w.resource::<Current>().stage.quality();
        let size = a.0.beam.size(Vec3::ZERO);
        assert_eq!(a.0.beam.shape.w as u32, gobo_steps(stage, size));
    }

    #[test]
    fn vis_99_a_beam_without_a_gobo_has_no_gobo_in_its_uniform() {
        let r = rig(0);
        let (m, h) = r.beam(0);
        assert!(h.is_none() && m.beam.gobo_y.w == 0.0, "{:?}", m.beam.gobo_y);
        let size = m.beam.size(Vec3::ZERO);
        let q = r.w.resource::<Current>().stage.quality();
        assert_eq!(m.beam.shape.w as u32, cmdmx_scene::march_steps(q, size));
        // And the gobo goes again when the wheel goes back to open.
        let mut r = rig(10);
        r.scene(0);
        r.run();
        let (m, h) = r.beam(1);
        assert!(h.is_none() && m.beam.gobo_y.w == 0.0);
    }

    #[test]
    fn vis_100_the_pool_gets_the_beams_picture_turn_and_size() {
        let r = rig(10);
        let (m, handle) = r.beam(0);
        let tex = r.w.get::<SpotLightTexture>(r.pool).unwrap();
        assert_eq!(Some(&tex.image), handle.as_ref(), "the same image");
        let tf = r.w.get::<Transform>(r.pool).unwrap();
        assert!(near(tf.rotation * Vec3::X, m.beam.gobo_x.truncate()));
        assert!(near(tf.rotation * Vec3::Y, m.beam.gobo_y.truncate()));
        let cur = r.w.resource::<Current>();
        let scene = cur.scene.as_ref().unwrap();
        let ray = scene.ray(0, Source::Body).unwrap();
        let (len, _) = cur.stage.end(ray.from, ray.dir);
        let (_, outer) = gobo_pool_angles(ray.lens, ray.angle, ray.field, len);
        let spot = r.w.get::<SpotLight>(r.pool).unwrap();
        assert!(
            (spot.outer_angle - outer).abs() < 1e-5,
            "{} {outer}",
            spot.outer_angle
        );
    }

    #[test]
    fn vis_100_the_pools_texture_goes_when_the_gobo_goes() {
        let mut r = rig(10);
        assert!(r.w.get::<SpotLightTexture>(r.pool).is_some());
        r.scene(0);
        r.run();
        assert!(r.w.get::<SpotLightTexture>(r.pool).is_none());
        // And the pool is the plain one again.
        let cur = r.w.resource::<Current>();
        let ray = cur.scene.as_ref().unwrap().ray(0, Source::Body).unwrap();
        let (len, _) = cur.stage.end(ray.from, ray.dir);
        let (_, outer) = cmdmx_scene::pool_angles(ray.lens, ray.angle, ray.field, len);
        let spot = r.w.get::<SpotLight>(r.pool).unwrap();
        assert!((spot.outer_angle - outer).abs() < 1e-5);
    }

    /// FIX-98: a slanted pool reaches its far side and is as bright, gobo or none.
    #[test]
    fn vis_56_a_slanted_pool_is_the_same_with_and_without_a_gobo() {
        let light = |wheel: u8| {
            let r = rig(wheel);
            let cur = r.w.resource::<Current>();
            let ray = cur.scene.as_ref().unwrap().ray(0, Source::Body).unwrap();
            let (len, normal) = cur.stage.end(ray.from, ray.dir);
            let edges =
                cmdmx_scene::beam_edges(ray.from, ray.dir, ray.lens, ray.field, len, normal, 8);
            let far = edges
                .iter()
                .map(|(_, end)| Vec3::from(*end).distance(Vec3::from(ray.from)))
                .fold(len, f32::max);
            assert!(far > len + 0.5, "a slanted pool: {len} {far}");
            let spot = r.w.get::<SpotLight>(r.pool).unwrap();
            assert!(spot.range > 1.2 * far, "{} {far}", spot.range);
            (spot.range, r.w.get::<PoolPower>(r.pool).unwrap().0)
        };
        assert_eq!(light(0), light(10));
    }
}
