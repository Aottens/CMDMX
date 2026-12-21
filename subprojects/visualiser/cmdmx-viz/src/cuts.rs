//! VIS-105..107: the tubes that cut the beams, on their way to the shaders. Per beam cone the tubes
//! of trusses and pipes that meet it are picked (`cmdmx-scene`'s `shadow.rs`) and written to one
//! buffer; `beam.wesl` darkens the rays in the haze with them, `lit.wesl` the light on the stage.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::asset::{embedded_asset, RenderAssetUsages};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use cmdmx_scene::{pick_cuts, CutList, Part, Source, Tubes, CUT_BEAMS, CUT_TUBES};
use std::collections::HashMap;

use crate::beam::BeamMaterial;
use crate::rig::{BeamCone, Emit, Pool};
use crate::view::to_bevy;
use crate::Current;

// The buffer's rows, each a vec4 (`beam.wesl` and `lit.wesl` read the same; `CUT_BEAMS` is theirs too):
//   beam i:  [lens centre, lens radius], [first tube, tubes with air > 0, tubes, 0]
//   tube j, from row 2 * CUT_BEAMS + 4 j: [across, r], [depth, start], [along, len], [air * full, floor * full, 0, 0]
// Vectors are in Bevy's axes.
const BEAM_ROWS: usize = 2 * CUT_BEAMS;
const TUBE_ROWS: usize = 4;

/// The one buffer of every beam's tubes.
#[derive(Resource)]
pub struct CutBuffer(pub Handle<ShaderBuffer>);

/// The buffer at its fixed size, without data: a buffer that changed size would be made anew, and every
/// beam's material with it.
fn empty() -> ShaderBuffer {
    let rows = BEAM_ROWS + TUBE_ROWS * CUT_TUBES;
    ShaderBuffer::with_size((rows * 16) as u64, RenderAssetUsages::default())
}

fn make(mut buffers: ResMut<Assets<ShaderBuffer>>, mut commands: Commands) {
    commands.insert_resource(CutBuffer(buffers.add(empty())));
}

/// VIS-106: what the stage's own surfaces add to `StandardMaterial`: the buffer, read by `lit.wesl`.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct CutExtension {
    #[storage(100, read_only)]
    pub cuts: Handle<ShaderBuffer>,
}

impl MaterialExtension for CutExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://cmdmx_viz/lit.wesl".into()
    }
}

/// VIS-106: the room floor and every part the visualiser draws itself.
pub type StageMaterial = ExtendedMaterial<StandardMaterial, CutExtension>;

pub struct CutPlugin;

impl Plugin for CutPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "lit.wesl");
        app.add_plugins(MaterialPlugin::<StageMaterial>::default())
            .add_systems(PreStartup, make);
    }
}

/// VIS-105..107: every beam gets the tubes that cut it. Its number plus one goes in its material's
/// `cut.x` (0: none) and in the `Pool` light of the same body and source, which `lit.wesl` finds it by.
/// Written only where it differs; the buffer only when a beam is cut.
pub fn cut(
    current: Res<Current>,
    buf: Res<CutBuffer>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut materials: ResMut<Assets<BeamMaterial>>,
    cones: Query<(&Emit, &MeshMaterial3d<BeamMaterial>), With<BeamCone>>,
    mut pools: Query<(&Emit, &mut SpotLight), With<Pool>>,
    mut kept: Local<Option<(Vec<Part>, Tubes)>>,
) {
    let Some(scene) = &current.scene else { return };
    // The stage's tubes, made again only when its parts differ.
    let parts = current.stage.parts();
    if kept.as_ref().is_none_or(|k| k.0 != parts) {
        *kept = Some((parts.to_vec(), current.stage.tubes()));
    }
    let has_tubes = current.stage.has_tubes();
    let quality = current.stage.quality();
    let (mut list, mut heads) = (CutList::default(), Vec::new());
    let mut numbers: HashMap<(usize, Source), f32> = HashMap::new();
    for (e, m) in &cones {
        let (ray, reach) = (scene.ray(e.body, e.source), materials.get(&m.0));
        let number = match (ray, reach, &*kept) {
            (Some(ray), Some(mat), Some((_, tubes))) if has_tubes => {
                let met = tubes.meeting(&ray, mat.beam.axis.w);
                let n = list.add(pick_cuts(met, quality));
                if n.is_some() {
                    heads.push(to_bevy(ray.from).extend(ray.lens / 2.0).to_array());
                }
                n
            }
            _ => None,
        };
        let want = number.map_or(0.0, |n| (n + 1) as f32);
        numbers.insert((e.body, e.source), want);
        if materials.get(&m.0).is_some_and(|m| m.beam.cut.x != want) {
            if let Some(mut m) = materials.get_mut(&m.0) {
                m.beam.cut.x = want;
            }
        }
    }
    // VIS-36 (FIX-123): a bar's pool has no cone; its reach is the beam's own.
    for (e, _) in &pools {
        if numbers.contains_key(&(e.body, e.source)) {
            continue;
        }
        let n = match (scene.ray(e.body, e.source), &*kept) {
            (Some(ray), Some((_, tubes))) if has_tubes => {
                let beam = crate::rig::beam_of(scene, &current.stage, e);
                let reach = beam.map_or(0.0, |b| crate::rig::reach(&b));
                let n = list.add(pick_cuts(tubes.meeting(&ray, reach), quality));
                if n.is_some() {
                    heads.push(to_bevy(ray.from).extend(ray.lens / 2.0).to_array());
                }
                n
            }
            _ => None,
        };
        numbers.insert((e.body, e.source), n.map_or(0.0, |n| (n + 1) as f32));
    }
    for (e, mut light) in &mut pools {
        let want = numbers.get(&(e.body, e.source)).copied().unwrap_or(0.0);
        // `shadow_depth_bias` has no use without shadow maps, which we never turn on, so it carries the
        // beam's number to `lit.wesl`.
        if light.shadow_depth_bias != want {
            light.shadow_depth_bias = want;
        }
    }
    if list.beams.is_empty() {
        return;
    }
    let mut rows: Vec<[f32; 4]> = Vec::with_capacity(BEAM_ROWS + TUBE_ROWS * list.cuts.len());
    for (head, (first, n)) in heads.iter().zip(&list.beams) {
        let air = (list.cuts.get(*first..first + n))
            .map_or(0, |c| c.iter().filter(|c| c.air > 0.0).count());
        rows.push(*head);
        rows.push([*first as f32, air as f32, *n as f32, 0.0]);
    }
    rows.resize(BEAM_ROWS, [0.0; 4]);
    for c in &list.cuts {
        let s = &c.shadow;
        let row = |v: [f32; 3], w: f32| to_bevy(v).extend(w).to_array();
        rows.push(row(s.across, s.r));
        rows.push(row(s.depth, s.start));
        rows.push(row(s.along, s.len));
        rows.push([c.air * s.full, c.floor * s.full, 0.0, 0.0]);
    }
    if let Some(mut b) = buffers.get_mut(&buf.0) {
        let size = b.buffer_size();
        *b = ShaderBuffer::new(rows, RenderAssetUsages::default());
        b.resize_buffer(size);
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::beam::{self, BeamMaterial};
    use crate::rig::{aim_beams, relight, BeamCone, BeamShape, Emit, Pool, PoolPower};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::render::storage::{ShaderBuffer, ShaderBufferData};
    use cmdmx_scene::{Deck, Scene, Source, Stage, CUT_BEAMS};
    use serde_json::json;
    use std::sync::Arc;

    /// Two dimmers 6 m up, at y 3 and y 7, straight down; `truss` hangs one 2 m under the first.
    struct Rig {
        w: World,
        cones: [Handle<BeamMaterial>; 2],
        pools: [Entity; 2],
    }

    fn stage(truss: bool) -> Arc<Stage> {
        let mut s = Stage::new();
        if truss {
            let p = json!({"id": "00000000-0000-4000-8000-000000000001", "name": "", "kind": "Truss",
                "at": {"x": 0.0, "y": 3.0, "z": 4.0}, "length": 6.0});
            s.add(serde_json::from_value(p).unwrap(), None).unwrap();
        }
        Arc::new(s)
    }

    fn rig(truss: bool) -> Rig {
        let mut scene = Scene::new(Deck::default());
        let fixture = |id: u32, y: f32| {
            json!({"id": id, "number": id, "name": "", "kind": "dimmer", "cells": 0,
            "parked": false, "profile": "A", "mode": "m", "universe": 1, "address": id,
            "place": {"x": 0.0, "y": y, "z": 6.0}})
        };
        let m = json!({"v": 1, "type": "snapshot", "fixtures": [fixture(1, 3.0), fixture(2, 7.0)]});
        scene.apply(&m.to_string());
        let mut w = World::new();
        w.insert_resource(Current {
            scene: Some(scene),
            stage: stage(truss),
            connected: true,
            ..default()
        });
        w.init_resource::<Time>();
        w.insert_resource(crate::split::Split::new(&Deck::default()));
        w.insert_resource(Assets::<StandardMaterial>::default());
        let mut buffers = Assets::<ShaderBuffer>::default();
        w.insert_resource(CutBuffer(buffers.add(empty())));
        w.insert_resource(buffers);
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<BeamMaterial>::default();
        let handles = [0, 1].map(|_| mats.add(BeamMaterial::default()));
        let mesh = [0, 1].map(|_| meshes.add(beam::mesh()));
        w.insert_resource(meshes);
        w.insert_resource(mats);
        let pools = [0, 1].map(|body| {
            let emit = Emit {
                body,
                source: Source::Body,
            };
            let material = MeshMaterial3d(handles[body].clone());
            let mesh = Mesh3d(mesh[body].clone());
            w.spawn((
                BeamCone,
                emit,
                BeamShape::default(),
                mesh,
                material,
                Visibility::Hidden,
            ));
            let light = (SpotLight::default(), PoolPower(1.0), Transform::default());
            w.spawn((Pool, emit, light, Visibility::Hidden)).id()
        });
        let mut r = Rig {
            w,
            cones: handles,
            pools,
        };
        r.run();
        r
    }

    impl Rig {
        fn run(&mut self) {
            self.w.run_system_once(aim_beams).unwrap();
            self.w.run_system_once(cut).unwrap();
            self.w.run_system_once(relight).unwrap();
        }
        /// The number in each beam's uniform and in each pool's light.
        fn numbers(&self) -> [(f32, f32); 2] {
            let mats = self.w.resource::<Assets<BeamMaterial>>();
            [0, 1].map(|i| {
                let light = self.w.get::<SpotLight>(self.pools[i]).unwrap();
                (
                    mats.get(&self.cones[i]).unwrap().beam.cut.x,
                    light.shadow_depth_bias,
                )
            })
        }
        fn rows(&self) -> Vec<[f32; 4]> {
            let h = &self.w.resource::<CutBuffer>().0;
            let b = self.w.resource::<Assets<ShaderBuffer>>().get(h).unwrap();
            b.cast_slice::<[f32; 4]>().unwrap_or_default().to_vec()
        }
    }

    #[test]
    fn vis_106_a_beam_and_its_pool_get_the_same_tubes_and_another_lamp_none() {
        let r = rig(true);
        let [(beam, pool), other] = r.numbers();
        assert!(beam == 1.0 && pool == 1.0, "{beam} {pool}");
        assert_eq!(other, (0.0, 0.0), "the lamp beside the truss is not cut");
        let rows = r.rows();
        let cur = r.w.resource::<Current>();
        let ray = cur.scene.as_ref().unwrap().ray(0, Source::Body).unwrap();
        let lens = to_bevy(ray.from).extend(ray.lens / 2.0).to_array();
        assert_eq!(rows[0], lens, "the lens and its radius");
        let [first, air, floor, _] = rows[1];
        assert_eq!(first, 0.0);
        assert!((1.0..=8.0).contains(&air) && floor >= air, "{:?}", rows[1]);
        // Each tube: four rows past the beams' two each. Bevy's axes: the strongest runs along x.
        let tube = &rows[2 * CUT_BEAMS..][..4];
        assert!(tube[2][0].abs() > 0.99, "{tube:?}");
        let depth = Vec4::from(tube[1]).truncate();
        assert!(depth.y < 0.0 && depth.length() < 1.0, "{tube:?}");
        assert!(tube[3][0] > 0.0 && tube[3][1] > 0.0, "{tube:?}");
        assert_eq!(rows.len(), 2 * CUT_BEAMS + 4 * floor as usize);
    }

    #[test]
    fn vis_103_the_pool_under_a_truss_lies_where_it_lies_without_one() {
        let (a, b) = (rig(true), rig(false));
        for i in 0..2 {
            let (x, y) = (
                a.w.get::<SpotLight>(a.pools[i]).unwrap(),
                b.w.get::<SpotLight>(b.pools[i]).unwrap(),
            );
            assert_eq!((x.range, x.outer_angle), (y.range, y.outer_angle));
            let power = |r: &Rig| r.w.get::<PoolPower>(r.pools[i]).unwrap().0;
            assert_eq!(power(&a), power(&b));
        }
    }

    #[test]
    fn vis_107_without_a_truss_no_beam_is_cut_and_the_buffer_is_left_alone() {
        let mut r = rig(false);
        assert_eq!(r.numbers(), [(0.0, 0.0); 2]);
        assert!(r.rows().iter().all(|row| *row == [0.0; 4]));
        // And when the truss goes, its shadow goes.
        r.w.resource_mut::<Current>().stage = stage(true);
        r.run();
        assert_eq!(r.numbers()[0], (1.0, 1.0));
        r.w.resource_mut::<Current>().stage = stage(false);
        r.run();
        assert_eq!(r.numbers(), [(0.0, 0.0); 2]);
    }

    #[test]
    fn vis_107_only_a_stage_with_a_truss_gets_the_shadows_shaders() {
        // The shadow's code alone made 200 movers 3 to 6 ms slower, with no tube to cut them.
        use crate::beam::BeamKey;
        for truss in [false, true] {
            let tubes = stage(truss).has_tubes();
            let m = BeamMaterial { tubes, ..default() };
            assert!(BeamKey::from(&m) == BeamKey { tubes: truss });
        }
    }

    #[test]
    fn vis_107_the_buffer_keeps_its_size() {
        // A buffer that grows or shrinks would be made anew and every beam's material with it.
        let size = |r: &Rig| {
            let h = &r.w.resource::<CutBuffer>().0;
            let b = r.w.resource::<Assets<ShaderBuffer>>().get(h).unwrap();
            match b.data {
                ShaderBufferData::Initialized { buffer_size, .. } => buffer_size,
                ShaderBufferData::Uninitialized(n) => n,
            }
        };
        assert_eq!(size(&rig(true)), size(&rig(false)));
    }
}
