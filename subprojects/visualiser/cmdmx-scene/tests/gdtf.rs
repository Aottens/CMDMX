//! GDTF bodies and GDTF's beam angles: `specs/modules/visualiser.md` VIS-46 and VIS-57 (V4).
//! The test file is `tests/fixtures/gdtf/viz-mover` (written for this project), zipped in memory
//! with a glTF head and a 3DS-only yoke.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::io::{Cursor, Write};

use cmdmx_scene::gdtf::{read, BeamType, Model};
use cmdmx_scene::{orient, Deck, Kind, Scene};
use serde_json::{json, Value};

const MOVER: &str = include_str!("../../../../tests/fixtures/gdtf/viz-mover/description.xml");
const HEAD_GLB: &[u8] = b"glTF test head, never parsed by cmdmx-scene";
const KEY: &str = "Colourmotion Test/Viz Test Mover";

/// A `.gdtf` archive: `description.xml` and the given extra files.
fn gdtf(xml: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("description.xml", stored).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    for (name, bytes) in extra {
        zip.start_file(*name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The test mover with its models.
fn mover(xml: &str) -> Vec<u8> {
    gdtf(
        xml,
        &[
            ("models/gltf/head.glb", HEAD_GLB),
            ("models/3ds/yoke.3ds", b"3DS test yoke"),
        ],
    )
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
}

fn assert_near(got: [f32; 3], want: [f32; 3], what: &str) {
    assert!(near(got, want), "{what}: got {got:?}, want {want:?}");
}

// ---- VIS-46: the geometry tree ------------------------------------------------------------------

#[test]
fn vis_46_a_test_gdtf_gives_its_parts_in_tree_order() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    let names: Vec<&str> = f.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Base", "Yoke", "Head", "Beam"]);
    let parents: Vec<Option<usize>> = f.parts.iter().map(|p| p.parent).collect();
    assert_eq!(parents, [None, Some(0), Some(1), Some(2)]);
    // Row-major, the offset in the last column, metres (GDTF's Position).
    assert_eq!(f.parts[1].matrix[2][3], -0.1);
    assert_eq!(f.parts[2].matrix[2][3], -0.2);
}

#[test]
fn vis_46_a_gltf_model_is_kept_and_a_3ds_model_or_a_primitive_is_a_box_of_its_size() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    // A primitive: a box of Length × Width × Height.
    assert_eq!(f.parts[0].model, Some(Model::Box([0.4, 0.3, 0.12])));
    // A 3DS file only: a box too.
    assert_eq!(f.parts[1].model, Some(Model::Box([0.36, 0.1, 0.3])));
    // A glTF model: its bytes, as the file holds them.
    assert_eq!(f.parts[2].model, Some(Model::Gltf(HEAD_GLB.to_vec())));
    // The beam names no model.
    assert_eq!(f.parts[3].model, None);
}

#[test]
fn vis_46_pan_and_tilt_turn_the_geometries_their_channels_name() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    assert_eq!(f.pan, Some(1), "the Pan channel names the Yoke");
    assert_eq!(f.tilt, Some(2), "the Tilt channel names the Head");
}

#[test]
fn vis_46_the_beam_leaves_the_beam_geometry_with_its_angle_and_radius() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    let beam = f.beam().unwrap();
    assert_eq!(beam.part, 3);
    assert_eq!(beam.beam_angle, 20.0);
    assert_eq!(beam.field_angle, 30.0);
    assert_eq!(beam.beam_type, BeamType::Spot);
    assert!(
        (beam.lens() - 0.14).abs() < 1e-6,
        "the lens is 2 × BeamRadius"
    );
    // At rest, hung at place 0/0/0: straight down from the beam geometry, 0.45 m below the point.
    let (from, dir) = f.aim(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
    assert_near(from, [0.0, 0.0, -0.45], "from");
    assert_near(dir, [0.0, 0.0, -1.0], "dir");
}

#[test]
fn vis_46_each_part_turns_about_its_own_axis() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    // Tilt 90 turns the head about its own +x (right-handed): the beam goes to +y. Pan 90 then
    // turns the yoke about its own +z: +y becomes -x.
    let (from, dir) = f.aim(0.0, 0.0, 0.0, 90.0, 90.0).unwrap();
    assert_near(dir, [-1.0, 0.0, 0.0], "dir");
    assert_near(from, [-0.15, 0.0, -0.3], "from");
    // The pose: the yoke's own matrix times its pan; base and beam follow their parents.
    let pose = f.pose(90.0, 0.0);
    assert_eq!(pose.len(), 4);
    let x_of_yoke = [pose[1][0][0], pose[1][1][0], pose[1][2][0]];
    assert_near(x_of_yoke, [0.0, 1.0, 0.0], "the yoke's x after pan 90");
    assert_near(
        [pose[3][0][3], pose[3][1][3], pose[3][2][3]],
        [0.0, 0.0, -0.45],
        "the beam stays on the pan axis",
    );
}

#[test]
fn vis_46_the_body_hangs_as_its_place_says() {
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    for (rot, tilt, roll) in [(90.0, 0.0, 0.0), (30.0, 45.0, 0.0), (0.0, 180.0, 10.0)] {
        let (from, dir) = f.aim(rot, tilt, roll, 90.0, 90.0).unwrap();
        assert_near(dir, orient(rot, tilt, roll, [-1.0, 0.0, 0.0]), "dir");
        assert_near(from, orient(rot, tilt, roll, [-0.15, 0.0, -0.3]), "from");
    }
}

/// The plan angle (degrees, counter-clockwise from above) of a beam direction.
fn heading(d: [f32; 3]) -> f32 {
    d[1].atan2(d[0]).to_degrees()
}

/// The turn from `a` to `b` in degrees, in -180..180.
fn turn(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

#[test]
fn vis_46_a_movers_pan_sense_follows_its_own_axis() {
    // As written: the yoke's z points up, so pan 0 → 90 turns the beam counter-clockwise from above.
    let f = read(&mover(MOVER), Some("Standard")).unwrap();
    let at = |pan| heading(f.aim(0.0, 0.0, 0.0, pan, 90.0).unwrap().1);
    assert!((turn(at(0.0), at(90.0)) - 90.0).abs() < 1e-3);
    // A yoke turned over (its own z down) pans the other way.
    let flipped = MOVER.replace(
        r#"<Axis Name="Yoke" Model="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.1}{0,0,0,1}">"#,
        r#"<Axis Name="Yoke" Model="Yoke" Position="{1,0,0,0}{0,-1,0,0}{0,0,-1,-0.1}{0,0,0,1}">"#,
    );
    assert_ne!(flipped, MOVER);
    let g = read(&mover(&flipped), Some("Standard")).unwrap();
    let at = |pan| heading(g.aim(0.0, 0.0, 0.0, pan, 90.0).unwrap().1);
    assert!((turn(at(0.0), at(90.0)) + 90.0).abs() < 1e-3);
}

#[test]
fn vis_46_without_a_mode_name_the_first_mode_counts() {
    let f = read(&mover(MOVER), None).unwrap();
    assert_eq!((f.pan, f.tilt), (Some(1), Some(2)));
    let g = read(&mover(MOVER), Some("No such mode")).unwrap();
    assert_eq!((g.pan, g.tilt), (Some(1), Some(2)));
}

#[test]
fn vis_46_a_broken_file_is_an_error() {
    assert!(!read(b"not a zip", None).unwrap_err().is_empty());
    let no_xml = gdtf("", &[]);
    assert!(read(&no_xml, None).is_err());
    let bad = mover(&MOVER.replace("<Geometries>", "<Geometries><Broken"));
    assert!(read(&bad, None).is_err());
}

// ---- VIS-46: inside CMDMX (IPC-76) --------------------------------------------------------------

fn snapshot() -> String {
    snapshot_with(0)
}

/// The test mover patched once, with `cells` cells, hung at 4 m.
fn snapshot_with(cells: u32) -> String {
    json!({"v": 1, "type": "snapshot", "faders_per_page": 8, "output": [], "fixtures": [
        {"id": 1, "number": 101, "name": "", "kind": "mover", "cells": cells, "parked": false,
         "universe": 1, "address": 1, "profile": KEY, "mode": "Standard",
         "place": {"x": 0.0, "y": 0.0, "z": 4.0}},
    ]})
    .to_string()
}

/// A scene with the test mover's profile answered, as CMDMX imported it (LIB-28).
fn scene() -> Scene {
    scene_with(0)
}

fn scene_with(cells: u32) -> Scene {
    let mut s = Scene::new(Deck::default());
    assert!(s.apply(&snapshot_with(cells)).faults.is_empty());
    let import = cmdmx_core::library::gdtf::import(&mover(MOVER), "gdtf:viz-mover.gdtf").unwrap();
    let answer = json!({"type": "patch.profile", "profile_key": KEY, "profile": import.profile});
    assert!(s.apply(&answer.to_string()).faults.is_empty());
    s
}

fn gdtf_answer(path: Option<&str>) -> String {
    json!({"v": 1, "type": "library.gdtf", "profile": KEY, "path": path}).to_string()
}

#[test]
fn vis_46_the_scene_asks_for_each_profiles_gdtf_file_once() {
    let mut s = Scene::new(Deck::default());
    s.apply(&snapshot());
    let asked: Vec<Value> = (s.queries().iter())
        .map(|q| serde_json::from_str(q).unwrap())
        .collect();
    assert!(
        asked
            .iter()
            .any(|q| q["cmd"] == "library.gdtf" && q["profile"] == KEY && q["v"] == 1),
        "{asked:?}"
    );
    assert!(
        asked.iter().any(|q| q["cmd"] == "patch.profile"),
        "{asked:?}"
    );
    assert_eq!(s.queries(), Vec::<String>::new(), "each asked once");
}

#[test]
fn vis_46_a_kept_file_is_read_once_and_draws_the_body() {
    let mut s = scene();
    assert!(
        s.fixture3d(1).is_none(),
        "the kind's body until the file is in"
    );
    assert!(
        s.apply(&gdtf_answer(Some("/lib/Viz Test Mover.gdtf")))
            .changed
    );
    assert_eq!(
        s.gdtf_wanted(),
        vec![(KEY.to_string(), "/lib/Viz Test Mover.gdtf".to_string())]
    );
    assert_eq!(s.gdtf_wanted(), Vec::<(String, String)>::new(), "read once");
    s.set_gdtf(KEY, Ok(mover(MOVER)));
    let f = s.fixture3d(1).unwrap();
    assert_eq!(f.pan, Some(1));
    assert!(s.notes().is_empty());
}

#[test]
fn vis_46_null_keeps_the_kinds_body() {
    let mut s = scene();
    s.apply(&gdtf_answer(None));
    assert_eq!(s.gdtf_wanted(), Vec::<(String, String)>::new());
    assert!(s.fixture3d(1).is_none());
    assert!(s.notes().is_empty());
}

#[test]
fn vis_46_an_unreadable_file_keeps_the_kinds_body_and_says_so_once() {
    let mut s = scene();
    s.apply(&gdtf_answer(Some("/lib/x.gdtf")));
    s.gdtf_wanted();
    s.set_gdtf(KEY, Ok(b"not a zip".to_vec()));
    assert!(s.fixture3d(1).is_none());
    let notes = s.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(KEY), "{notes:?}");
    // A file that could not be read off the disk is the same.
    let mut t = scene();
    t.apply(&gdtf_answer(Some("/lib/x.gdtf")));
    t.gdtf_wanted();
    t.set_gdtf(KEY, Err("No such file".into()));
    assert!(t.fixture3d(1).is_none());
    assert_eq!(t.notes().len(), 1);
}

#[test]
fn vis_46_the_files_beam_angle_is_the_rest_angle_without_zoom() {
    let mut s = scene();
    s.set_line(1, &[128, 0, 128, 0, 255]);
    assert_eq!(
        s.body(1).unwrap().head.unwrap().zoom,
        Kind::Mover.beam_angle()
    );
    s.apply(&gdtf_answer(Some("/lib/x.gdtf")));
    s.gdtf_wanted();
    s.set_gdtf(KEY, Ok(mover(MOVER)));
    assert_eq!(s.body(1).unwrap().head.unwrap().zoom, 20.0);
}

#[test]
fn vis_46_a_gdtf_bodys_beams_start_at_the_lenses_drawn() {
    // FIX-68: a GDTF body hangs from its origin, so where it has no Beam geometry, or has cells,
    // its lenses are drawn on its place or its cells; the beams start there, not a kind body's
    // height below. A kind body's lens stays its height below (FIX-61).
    let no_beam = MOVER.replace(
        r#"<Beam Name="Beam" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.15}{0,0,0,1}" LampType="Discharge" BeamAngle="20" FieldAngle="30" BeamRadius="0.07" BeamType="Spot"/>"#,
        r#"<Geometry Name="Beam" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.15}{0,0,0,1}"/>"#,
    );
    assert_ne!(no_beam, MOVER);
    let with = |cells, xml: &str| {
        let mut s = scene_with(cells);
        let by_kind = s.bodies[0].lens_at(s.bodies[0].at);
        assert_eq!(
            s.lens_of(0, None),
            Some(by_kind),
            "drawn by kind until the file is in"
        );
        assert!(
            by_kind[2] < 4.0 - 0.5,
            "a kind mover's lens hangs its height below"
        );
        s.set_gdtf(KEY, Ok(mover(xml)));
        assert!(s.fixture3d(1).is_some());
        s
    };
    // A Beam geometry: the beam leaves it, `Fixture3d::aim`'s offset from the place.
    let s = with(0, MOVER);
    assert!(s.fixture3d(1).unwrap().beam().is_some());
    assert_eq!(s.lens_of(0, None), Some(s.bodies[0].at));
    // No Beam geometry: the lens on the place.
    let s = with(0, &no_beam);
    assert!(s.fixture3d(1).unwrap().beam().is_none());
    assert_eq!(s.lens_of(0, None), Some(s.bodies[0].at));
    // Cells: each lens on its cell.
    let s = with(3, MOVER);
    let b = &s.bodies[0];
    assert_eq!(b.cells.len(), 3);
    for (k, c) in b.cells.iter().enumerate() {
        assert_eq!(s.lens_of(0, Some(k)), Some(c.at), "cell {k}");
    }
    assert_eq!(s.lens_of(0, Some(3)), None);
    assert_eq!(s.lens_of(1, None), None);
}

// ---- VIS-57: GDTF's angles ----------------------------------------------------------------------

/// The test mover with other beam values.
fn beam(angle: &str, field: &str, kind: &str) -> cmdmx_scene::gdtf::Beam {
    let xml = MOVER.replace(
        r#"BeamAngle="20" FieldAngle="30" BeamRadius="0.07" BeamType="Spot""#,
        &format!(r#"BeamAngle="{angle}" FieldAngle="{field}" BeamRadius="0.07" BeamType="{kind}""#),
    );
    assert_ne!(xml, MOVER);
    read(&mover(&xml), None).unwrap().beam().cloned().unwrap()
}

#[test]
fn vis_57_a_files_two_angles_give_its_softness() {
    let b = beam("10", "15", "Spot");
    assert!((b.softness(Kind::Wash) - 1.5).abs() < 1e-6);
    assert!((b.field_at(10.0, Kind::Wash) - 15.0).abs() < 1e-4);
}

#[test]
fn vis_57_equal_angles_take_the_softness_from_the_beam_type() {
    for (kind, want) in [("Spot", 1.3), ("PC", 1.8), ("Wash", 2.0), ("Fresnel", 2.5)] {
        let b = beam("25", "25", kind);
        assert!((b.softness(Kind::Other) - want).abs() < 1e-6, "{kind}");
    }
    // Any other beam type: the kind's (VIS-53).
    for kind in ["None", "Rectangle", "Glow"] {
        let b = beam("25", "25", kind);
        assert_eq!(b.softness(Kind::Mover), Kind::Mover.softness(), "{kind}");
        assert_eq!(b.softness(Kind::Dimmer), Kind::Dimmer.softness(), "{kind}");
    }
    // A field narrower than the beam counts as missing too.
    let b = beam("30", "20", "Fresnel");
    assert!((b.softness(Kind::Other) - 2.5).abs() < 1e-6);
}

#[test]
fn vis_57_zoom_keeps_the_softness() {
    let b = beam("10", "20", "Spot");
    assert!((b.field_at(30.0, Kind::Mover) - 60.0).abs() < 1e-4);
    let c = beam("25", "25", "PC");
    assert!((c.field_at(40.0, Kind::Mover) - 72.0).abs() < 1e-4);
}

#[test]
fn vis_46_each_answer_counts_a_later_null_drops_the_file_and_a_path_reads_it_again() {
    // After a re-import (a new snapshot asks again), IPC-76 may answer null (no longer a match).
    let mut s = scene();
    s.apply(&gdtf_answer(Some("/lib/x.gdtf")));
    s.gdtf_wanted();
    s.set_gdtf(KEY, Ok(mover(MOVER)));
    assert!(s.fixture3d(1).is_some());
    s.apply(&gdtf_answer(None));
    assert!(s.fixture3d(1).is_none(), "null keeps the kind's body");
    // A path again: read anew, not from what was held.
    s.apply(&gdtf_answer(Some("/lib/x.gdtf")));
    assert_eq!(s.gdtf_wanted().len(), 1, "read again");
    s.set_gdtf(KEY, Err("gone".into()));
    assert!(s.fixture3d(1).is_none());
    assert_eq!(s.notes().len(), 1);
    s.apply(&gdtf_answer(None));
    assert!(s.notes().is_empty(), "an old error goes with its file");
}

// ---- VIS-20: the strobe ranges a GDTF file names by a number only (FIX-113) ---------------------

/// The test mover with a shutter on channel 20 as the beamZ Fuze 75 Spot's file has it.
fn strobing_mover() -> Vec<u8> {
    let function = |attribute: &str, from: u8, sets: &[(&str, u8)]| {
        let sets: String = (sets.iter())
            .map(|(n, from)| format!(r#"<ChannelSet Name="{n}" DMXFrom="{from}/1"/>"#))
            .collect();
        format!(
            r#"<ChannelFunction Name="{attribute} {from}" Attribute="{attribute}" DMXFrom="{from}/1" Default="{from}/1">{sets}</ChannelFunction>"#
        )
    };
    let functions = [
        function(
            "Shutter1",
            0,
            &[("Shutter CLOSED", 0), ("Shutter OPEN", 32)],
        ),
        function(
            "Shutter1Strobe",
            64,
            &[("001", 64), ("", 65), ("050", 80), ("", 81), ("100", 95)],
        ),
        function("Shutter1", 96, &[("Shutter OPEN", 96)]),
        function(
            "Shutter1StrobePulseOpen",
            128,
            &[("100", 128), ("001", 140)],
        ),
        function("Shutter1", 160, &[("5", 160)]),
        function("Shutter1StrobeEffect", 180, &[("Open", 180), ("2", 190)]),
        function(
            "Shutter1StrobeRandom",
            200,
            &[("1 - 50", 200), ("100", 220)],
        ),
        function("Shutter1", 230, &[("Shutter CLOSED", 230)]),
        // Two functions from one value on (GDTF's mode masters): the names stay.
        function("Shutter1", 240, &[("Shutter CLOSED", 240)]),
        function("Shutter1StrobePulse", 240, &[("7", 250)]),
    ]
    .concat();
    let channel = format!(
        r#"<DMXChannel DMXBreak="1" Offset="20" InitialFunction="Beam_Shutter1.Shutter1.Shutter1 0" Highlight="None" Geometry="Beam"><LogicalChannel Attribute="Shutter1" Snap="No" Master="None" MibFade="0" DMXChangeTimeLimit="0">{functions}</LogicalChannel></DMXChannel></DMXChannels>"#
    );
    let xml = MOVER.replace("</DMXChannels>", &channel);
    assert_ne!(xml, MOVER);
    mover(&xml)
}

#[test]
fn vis_20_a_strobe_range_named_by_a_number_flashes_as_its_gdtf_function_says() {
    use cmdmx_scene::Shutter;
    let file = strobing_mover();
    let import = cmdmx_core::library::gdtf::import(&file, "gdtf:viz-mover.gdtf").unwrap();
    let answer = json!({"type": "patch.profile", "profile_key": KEY, "profile": import.profile});
    let shutter = |s: &mut Scene, v: u8| {
        let mut line = vec![0u8; 512];
        line[19] = v;
        s.set_line(1, &line);
        s.bodies[0].head.unwrap().shutter
    };
    for file_first in [false, true] {
        let mut s = Scene::new(Deck::default());
        s.apply(&snapshot());
        let give = |s: &mut Scene| {
            s.apply(&gdtf_answer(Some("/lib/Viz Test Mover.gdtf")));
            s.set_gdtf(KEY, Ok(file.clone()));
        };
        if file_first {
            give(&mut s);
        }
        s.apply(&answer.to_string());
        if !file_first {
            assert_eq!(shutter(&mut s, 80), Shutter::Open, "the profile alone");
            give(&mut s);
            // A second answer changes nothing.
            give(&mut s);
        }
        for (v, want) in [
            (0, Shutter::Closed),
            (40, Shutter::Open),
            // One range from 1 to 20 Hz, not one per number.
            (64, Shutter::Strobe(1.0)),
            (95, Shutter::Strobe(20.0)),
            (96, Shutter::Open),
            (127, Shutter::Open),
            (128, Shutter::Strobe(1.0)),
            (159, Shutter::Strobe(20.0)),
            // A number in a shutter's own function says nothing, and a name goes before the function.
            (160, Shutter::Open),
            (180, Shutter::Open),
            (200, Shutter::Strobe(1.0)),
            (229, Shutter::Strobe(20.0)),
            // A range above a strobe keeps its own name.
            (230, Shutter::Closed),
            (240, Shutter::Closed),
        ] {
            assert_eq!(shutter(&mut s, v), want, "{v}, file first: {file_first}");
        }
        let Shutter::Strobe(hz) = shutter(&mut s, 80) else {
            panic!("80 does not flash");
        };
        assert!((hz - 10.8).abs() < 0.1, "halfway: {hz}");
    }
}
