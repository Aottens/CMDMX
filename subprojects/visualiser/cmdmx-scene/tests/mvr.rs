//! Another program's MVR: its stage objects as Mesh parts, and the patch, places and profiles of
//! its fixtures when CMDMXVIZ runs on its own. `specs/modules/visualiser.md` VIS-44 and VIS-45 (V4).
//! The file is written here, laid out as Vectorworks writes an MVR 1.6; the GDTF files are the test
//! folders under `tests/fixtures/gdtf`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::{Cursor, Write};

use cmdmx_protocols::artnet;
use cmdmx_scene::{Deck, Network, Part, Scene, Shape, Stage};

const PAR: &str = include_str!("../../../../tests/fixtures/gdtf/rgbw-par/description.xml");
const MOVER: &str = include_str!("../../../../tests/fixtures/gdtf/viz-mover/description.xml");
const PAR_SPEC: &str = "Colourmotion Test@Test RGBW Par.gdtf";
const MOVER_SPEC: &str = "Colourmotion Test@Viz Test Mover.gdtf";
const MOVER_KEY: &str = "Colourmotion Test/Viz Test Mover";

/// The smallest bytes that pass as a `.glb`: its 12-byte header.
const GLB: &[u8] = b"glTF\x02\x00\x00\x00\x0c\x00\x00\x00";
const GLTF: &[u8] = br#"{"asset":{"version":"2.0"}}"#;

const TRUSS: &str = "B0000000-0000-4000-8000-000000000001";
const DESK: &str = "B0000000-0000-4000-8000-000000000002";
const IN_GROUP: &str = "B0000000-0000-4000-8000-000000000003";
const CHAIR_3DS: &str = "B0000000-0000-4000-8000-000000000004";
const GONE: &str = "B0000000-0000-4000-8000-000000000005";
const SCREEN: &str = "B0000000-0000-4000-8000-000000000006";
const CLAMP: &str = "B0000000-0000-4000-8000-000000000007";

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in files {
        zip.start_file(*name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn gdtf(xml: &str) -> Vec<u8> {
    zip_of(&[("description.xml", xml.as_bytes())])
}

fn fixture(
    name: &str,
    uuid: &str,
    spec: &str,
    mode: &str,
    address: &str,
    id: u32,
    at: &str,
) -> String {
    format!(
        r#"<Fixture name="{name}" uuid="{uuid}">
  <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{at}</Matrix>
  <GDTFSpec>{spec}</GDTFSpec><GDTFMode>{mode}</GDTFMode>
  <Geometries><Geometry3D fileName="fixture-body.glb"/></Geometries>
  <Addresses><Address break="0">{address}</Address></Addresses>
  <FixtureID>{id}</FixtureID>
</Fixture>"#
    )
}

/// A Vectorworks-style plot: a truss, a desk, a screen and a group's object (all glTF), a chair
/// in 3DS only, an object whose file is not in the zip, and three fixtures on line 9: a par at
/// 9.1 (6ch, Dimmer on its channel 1), a mover at 9.20, and a second par at 9.3 that overlaps the first.
fn plot_xml() -> String {
    let fixtures = [
        fixture(
            "Front 1",
            "A0000000-0000-4000-8000-000000000001",
            PAR_SPEC,
            "6ch",
            "9.1",
            11,
            "{-2000,-1000,4500}",
        ),
        fixture(
            "Mover 1",
            "A0000000-0000-4000-8000-000000000002",
            MOVER_SPEC,
            "Standard",
            "9.20",
            21,
            "{2000,1000,4500}",
        ),
        fixture(
            "Front 2",
            "A0000000-0000-4000-8000-000000000003",
            PAR_SPEC,
            "6ch",
            "9.3",
            12,
            "{0,-1000,4500}",
        ),
    ]
    .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Vectorworks" providerVersion="2025">
  <UserData/>
  <Scene>
    <Layers>
      <Layer name="Rigging" uuid="C0000000-0000-4000-8000-000000000001">
        <ChildList>
          <Truss name="Front truss" uuid="{TRUSS}">
            <Matrix>{{0,-1,0}}{{1,0,0}}{{0,0,1}}{{0,-500,4500}}</Matrix>
            <Geometries><Geometry3D fileName="truss.glb"><Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{0,0,0}}</Matrix></Geometry3D></Geometries>
            <ChildList>
              <SceneObject name="Clamp" uuid="{CLAMP}">
                <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{700,-500,4400}}</Matrix>
                <Geometries><Geometry3D fileName="truss.glb"/></Geometries>
              </SceneObject>
            </ChildList>
          </Truss>
          <SceneObject name="FOH desk" uuid="{DESK}">
            <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{1000,-12000,0}}</Matrix>
            <Geometries><Geometry3D fileName="desk.gltf"></Geometry3D></Geometries>
          </SceneObject>
          <VideoScreen name="Screen" uuid="{SCREEN}">
            <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{0,8000,2000}}</Matrix>
            <Geometries><Geometry3D fileName="truss.glb"/></Geometries>
          </VideoScreen>
          <Group name="Set" uuid="C0000000-0000-4000-8000-000000000002">
            <ChildList>
              <SceneObject name="Riser" uuid="{IN_GROUP}">
                <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{-3000,4000,0}}</Matrix>
                <Geometries><Geometry3D fileName="desk.gltf"/></Geometries>
              </SceneObject>
            </ChildList>
          </Group>
          <SceneObject name="Chair" uuid="{CHAIR_3DS}">
            <Geometries><Geometry3D fileName="chair.3ds"/></Geometries>
          </SceneObject>
          <SceneObject name="Gone" uuid="{GONE}">
            <Geometries><Geometry3D fileName="gone.glb"/></Geometries>
          </SceneObject>
        </ChildList>
      </Layer>
      <Layer name="Lighting" uuid="C0000000-0000-4000-8000-000000000003">
        <ChildList>
{fixtures}
        </ChildList>
      </Layer>
    </Layers>
  </Scene>
</GeneralSceneDescription>"#
    )
}

fn plot() -> Vec<u8> {
    let (par, mover) = (gdtf(PAR), gdtf(MOVER));
    zip_of(&[
        ("GeneralSceneDescription.xml", plot_xml().as_bytes()),
        (PAR_SPEC, &par),
        (MOVER_SPEC, &mover),
        ("truss.glb", GLB),
        ("desk.gltf", GLTF),
        ("chair.3ds", b"3DS test chair"),
        ("fixture-body.glb", GLB),
    ])
}

fn part<'a>(s: &'a Stage, uuid: &str) -> Option<&'a Part> {
    s.parts().iter().find(|p| p.id == uuid.to_lowercase())
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

// VIS-44: other programs' stage objects.

#[test]
fn vis_44_a_truss_and_a_scene_object_become_mesh_parts_at_their_matrix() {
    let s = Stage::from_mvr(&plot()).unwrap();
    let truss = part(&s, TRUSS).expect("the truss is a part");
    assert_eq!(truss.name, "Front truss");
    assert_eq!(
        truss.shape,
        Shape::Mesh {
            file: "truss.glb".into(),
            scale: 1.0
        }
    );
    assert!(close(truss.at.x, 0.0) && close(truss.at.y, -0.5) && close(truss.at.z, 4.5));
    // Its own x axis points to -y in plan: turned 90° clockwise seen from above (PLN-33).
    assert!(close(truss.rot, 90.0), "rot {}", truss.rot);
    assert!(close(truss.tilt, 0.0) && close(truss.roll, 0.0));
    assert_eq!(s.model("truss.glb"), Some(GLB));

    let desk = part(&s, DESK).expect("the scene object is a part");
    assert_eq!(desk.name, "FOH desk");
    assert!(close(desk.at.x, 1.0) && close(desk.at.y, -12.0) && close(desk.at.z, 0.0));
    assert_eq!(s.model("desk.gltf"), Some(GLTF));

    assert!(part(&s, SCREEN).is_some(), "a VideoScreen is a part too");
    // An object under another stands at its own matrix (a parent's is not composed: DECISIONS).
    let clamp = part(&s, CLAMP).expect("an object under the truss is a part too");
    assert!(close(clamp.at.x, 0.7) && close(clamp.at.z, 4.4) && close(clamp.rot, 0.0));
    let riser = part(&s, IN_GROUP).expect("a group's content is a part");
    assert!(close(riser.at.x, -3.0) && close(riser.at.y, 4.0));
}

#[test]
fn vis_44_a_3ds_geometry_or_a_missing_file_is_skipped_and_counted() {
    let s = Stage::from_mvr(&plot()).unwrap();
    assert!(part(&s, CHAIR_3DS).is_none(), "3DS is not read");
    assert!(part(&s, GONE).is_none(), "the file is not in the zip");
    assert_eq!(s.skipped(), 2);
    assert_eq!(s.parts().len(), 5, "truss, clamp, desk, screen, riser");
}

#[test]
fn vis_44_fixtures_are_never_stage_parts() {
    let s = Stage::from_mvr(&plot()).unwrap();
    assert!(
        s.parts()
            .iter()
            .all(|p| !["Front 1", "Front 2", "Mover 1"].contains(&p.name.as_str())),
        "{:?}",
        s.parts().iter().map(|p| &p.name).collect::<Vec<_>>()
    );
}

#[test]
fn vis_44_the_objects_are_kept_when_cmdmxviz_saves() {
    let s = Stage::from_mvr(&plot()).unwrap();
    let again = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
    assert_eq!(again.parts(), s.parts(), "the same parts back, once each");
    assert_eq!(again.model("truss.glb"), Some(GLB));
    assert_eq!(again.model("desk.gltf"), Some(GLTF));
    assert_eq!(
        again.skipped(),
        0,
        "the skipped ones are gone from the saved file"
    );
}

#[test]
fn vis_44_an_object_another_program_adds_to_cmdmxvizs_file_joins_its_parts() {
    // CMDMXVIZ's own file, then another program adds a scene object to it.
    let mut own = Stage::new();
    let deck: Part = serde_json::from_str(
        r#"{"id":"00000000-0000-4000-8000-000000000001","name":"Deck","kind":"Deck","at":{"x":0,"y":0,"z":-1},"width":10,"depth":5,"height":1}"#,
    )
    .unwrap();
    own.add(deck.clone(), None).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(own.to_mvr().unwrap())).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut b).unwrap();
        files.push((f.name().to_string(), b));
    }
    let xml = String::from_utf8(files[0].1.clone()).unwrap();
    assert!(files[0].0.ends_with("GeneralSceneDescription.xml"));
    let added = format!(
        r#"<SceneObject uuid="{DESK}" name="FOH desk"><Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{0,-12000,0}}</Matrix><Geometries><Geometry3D fileName="desk.gltf"/></Geometries></SceneObject>
</ChildList>"#
    );
    files[0].1 = xml.replacen("</ChildList>", &added, 1).into_bytes();
    files.push(("desk.gltf".into(), GLTF.to_vec()));
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let s = Stage::from_mvr(&zip_of(&refs)).unwrap();
    assert_eq!(s.parts().len(), 2, "{:?}", s.parts());
    assert_eq!(s.parts()[0], deck, "its own part stays numbers");
    assert!(part(&s, DESK).is_some());
}

// VIS-45: on its own from an MVR.

#[test]
fn vis_45_a_test_mvrs_fixtures_reach_the_head_state_from_an_art_dmx_packet() {
    let mut scene = Scene::new(Deck::default());
    let skipped = scene.load_mvr(&plot()).unwrap();
    let front = (scene.bodies.iter())
        .find(|b| b.name == "Front 1")
        .expect("Front 1 is patched")
        .clone();
    assert_eq!((front.universe, front.address), (9, 1));
    assert_eq!(front.number, 11, "its FixtureID");
    assert!(front.placed);
    assert!(close(front.at[0], -2.0) && close(front.at[1], -1.0) && close(front.at[2], 4.5));
    assert!(scene.bodies.iter().any(|b| b.name == "Mover 1"));

    // Front 2 overlaps Front 1: it is left out and named, the rest still loads.
    assert!(scene.bodies.iter().all(|b| b.name != "Front 2"));
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(
        skipped[0].contains("Front 2") || skipped[0].contains("12"),
        "{skipped:?}"
    );

    // Line 9 is Art-Net port-address 8.
    let mut net = Network::new(0.0);
    let packet = artnet::art_dmx(8, 1, 0, &[255; 512]).unwrap();
    let (line, data) = net.take(&packet, 0.1).unwrap();
    assert_eq!(line, 9);
    assert!(scene.set_line(line, data));
    let head = scene
        .bodies
        .iter()
        .find(|b| b.name == "Front 1")
        .unwrap()
        .head
        .unwrap();
    assert_eq!(head.i, 1.0);
}

#[test]
fn vis_45_the_mvrs_gdtf_files_give_the_bodies() {
    // VIS-46: on its own, the GDTF file comes from the MVR.
    let mut scene = Scene::new(Deck::default());
    scene.load_mvr(&plot()).unwrap();
    let mover = scene
        .bodies
        .iter()
        .find(|b| b.name == "Mover 1")
        .unwrap()
        .clone();
    assert_eq!(mover.profile, MOVER_KEY);
    assert!(
        scene.fixture3d(mover.id).is_some(),
        "drawn from its GDTF file"
    );
}

#[test]
fn vis_45_a_file_that_is_not_an_mvr_is_refused_and_changes_nothing() {
    let mut scene = Scene::new(Deck::default());
    scene.load_mvr(&plot()).unwrap();
    let before = scene.bodies.len();
    for bad in [b"not a zip".to_vec(), zip_of(&[("other.xml", b"<x/>")])] {
        assert!(scene.load_mvr(&bad).is_err());
        assert_eq!(scene.bodies.len(), before);
    }
}

#[test]
fn vis_45_an_mvr_read_again_keeps_the_lines() {
    let mut scene = Scene::new(Deck::default());
    scene.load_mvr(&plot()).unwrap();
    let mut line = vec![0u8; 512];
    line[0] = 128;
    scene.set_line(9, &line);
    let moved = plot_xml().replace("{-2000,-1000,4500}", "{-2000,-1000,5000}");
    let (par, mover) = (gdtf(PAR), gdtf(MOVER));
    let bytes = zip_of(&[
        ("GeneralSceneDescription.xml", moved.as_bytes()),
        (PAR_SPEC, &par),
        (MOVER_SPEC, &mover),
    ]);
    scene.load_mvr(&bytes).unwrap();
    let b = scene.bodies.iter().find(|b| b.name == "Front 1").unwrap();
    assert!(close(b.at[2], 5.0), "the new place");
    assert!(
        (b.head.unwrap().i - 128.0 / 255.0).abs() < 1e-3,
        "decoded from the frame held"
    );
}

#[test]
fn vis_44_an_object_after_cmdmxvizs_own_mesh_leaves_its_model_alone() {
    let mut own = Stage::new();
    let chair: Part = serde_json::from_str(
        r#"{"id":"00000000-0000-4000-8000-000000000001","name":"Chair","kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"/m/chair.glb"}"#,
    )
    .unwrap();
    own.add(chair, Some(GLB.to_vec())).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(own.to_mvr().unwrap())).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut b).unwrap();
        files.push((f.name().to_string(), b));
    }
    // Another program's truss, its geometry a .gltf, after CMDMXVIZ's own scene object.
    let xml = String::from_utf8(files[0].1.clone()).unwrap();
    let added = format!(
        r#"<Truss uuid="{TRUSS}" name="T"><Geometries><Geometry3D fileName="desk.gltf"/></Geometries></Truss>
</ChildList>"#
    );
    files[0].1 = xml.replacen("</ChildList>", &added, 1).into_bytes();
    files.push(("desk.gltf".into(), GLTF.to_vec()));
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let s = Stage::from_mvr(&zip_of(&refs)).unwrap();
    assert_eq!(
        s.model("/m/chair.glb"),
        Some(GLB),
        "the chair keeps its own model"
    );
    assert!(part(&s, TRUSS).is_some());
}
