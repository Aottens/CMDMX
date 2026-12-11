//! The stage: parts by numbers, MVR, undo and where a beam meets a part.
//! `specs/modules/visualiser.md` VIS-26..29 (V3). Plan coordinates: x to the audience's right,
//! y from the stage front edge to the back, z up from the deck top, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{orient, Deck, Part, Scene, Shape, Stage, MAX_THROW};
use serde_json::Value;
use std::io::{Cursor, Read, Write};

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// A part from its JSON fields (`"kind":…` and the rest), with id `uuid(n)` and name `P<n>`.
fn part(n: u32, fields: &str) -> Part {
    serde_json::from_str(&format!(r#"{{"id":"{}","name":"P{n}",{fields}}}"#, uuid(n))).unwrap()
}

/// The smallest bytes that pass as a `.glb`: its 12-byte header.
const GLB: &[u8] = b"glTF\x02\x00\x00\x00\x0c\x00\x00\x00";
const GLTF: &[u8] = br#"{"asset":{"version":"2.0"}}"#;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn close3(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| close(*x, y))
}

fn stage_of(parts: &[Part]) -> Stage {
    let mut s = Stage::new();
    for p in parts {
        s.add(p.clone(), None).unwrap();
    }
    s
}

// VIS-26: parts by numbers.

#[test]
fn vis_26_each_kind_reads_with_its_defaults() {
    let t = part(
        1,
        r#""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10"#,
    );
    assert_eq!(
        t.shape,
        Shape::Truss {
            length: 10.0,
            size: 0.29
        }
    );
    assert_eq!((t.rot, t.tilt, t.roll), (0.0, 0.0, 0.0));
    assert_eq!(t.colour, None);
    assert_eq!(t.name, "P1");
    assert_eq!(t.id, uuid(1));
    assert!(close3([t.at.x, t.at.y, t.at.z], [0.0, 0.0, 4.5]));

    let p = part(2, r#""kind":"Pipe","at":{"x":0,"y":0,"z":3},"length":4"#);
    assert_eq!(
        p.shape,
        Shape::Pipe {
            length: 4.0,
            diameter: 0.048
        }
    );
    let m = part(
        3,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"/m/chair.glb""#,
    );
    assert_eq!(
        m.shape,
        Shape::Mesh {
            file: "/m/chair.glb".into(),
            scale: 1.0
        }
    );
    for (fields, shape) in [
        (
            r#""kind":"Room","width":20,"depth":15,"height":8"#,
            Shape::Room {
                width: 20.0,
                depth: 15.0,
                height: 8.0,
            },
        ),
        (
            r#""kind":"Deck","width":8,"depth":6,"height":0.6"#,
            Shape::Deck {
                width: 8.0,
                depth: 6.0,
                height: 0.6,
            },
        ),
        (
            r#""kind":"Box","width":1,"depth":2,"height":3"#,
            Shape::Box {
                width: 1.0,
                depth: 2.0,
                height: 3.0,
            },
        ),
        (
            r#""kind":"Stairs","width":2,"depth":3,"height":1.5,"steps":5"#,
            Shape::Stairs {
                width: 2.0,
                depth: 3.0,
                height: 1.5,
                steps: 5,
            },
        ),
        (
            r#""kind":"Screen","width":4,"height":3"#,
            Shape::Screen {
                width: 4.0,
                height: 3.0,
            },
        ),
        (
            r#""kind":"LedWall","width":5,"height":2.5"#,
            Shape::LedWall {
                width: 5.0,
                height: 2.5,
            },
        ),
    ] {
        let p = part(
            4,
            &format!(r##"{fields},"at":{{"x":1,"y":2,"z":3}},"rot":90,"colour":"#ff8000""##),
        );
        assert_eq!(p.shape, shape, "{fields}");
        assert_eq!(p.rot, 90.0);
        assert_eq!(p.colour.as_deref(), Some("#ff8000"));
    }
}

#[test]
fn vis_26_defaults_are_left_out_of_the_json() {
    let plain = [
        part(
            1,
            r#""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10"#,
        ),
        part(2, r#""kind":"Pipe","at":{"x":0,"y":0,"z":3},"length":4"#),
        part(
            3,
            r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb""#,
        ),
    ];
    for p in &plain {
        let v: Value = serde_json::to_value(p).unwrap();
        for key in ["size", "diameter", "scale", "rot", "tilt", "roll", "colour"] {
            assert!(v.get(key).is_none(), "{key} in {v}");
        }
        assert!(v.get("kind").is_some() && v.get("at").is_some(), "{v}");
    }
    let set = part(
        4,
        r##""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10,"size":0.4,"tilt":15,"colour":"#102030""##,
    );
    let v: Value = serde_json::to_value(&set).unwrap();
    assert!(close(v["size"].as_f64().unwrap() as f32, 0.4), "{v}");
    assert_eq!(v["tilt"], 15.0);
    assert_eq!(v["colour"], "#102030");
    let back: Part = serde_json::from_value(v).unwrap();
    assert_eq!(back, set);
}

#[test]
fn vis_26_the_anchors_lie_where_the_spec_says() {
    let ext = |fields: &str| {
        part(1, &format!(r#"{fields},"at":{{"x":0,"y":0,"z":0}}"#))
            .extent()
            .unwrap()
    };
    // The middle of the front bottom edge.
    for kind in ["Room", "Deck", "Box"] {
        let (lo, hi) = ext(&format!(
            r#""kind":"{kind}","width":8,"depth":6,"height":0.6"#
        ));
        assert!(close3(lo, [-4.0, 0.0, 0.0]), "{kind} {lo:?}");
        assert!(close3(hi, [4.0, 6.0, 0.6]), "{kind} {hi:?}");
    }
    let (lo, hi) = ext(r#""kind":"Stairs","width":2,"depth":3,"height":1.5,"steps":3"#);
    assert!(close3(lo, [-1.0, 0.0, 0.0]) && close3(hi, [1.0, 3.0, 1.5]));
    // Upright, facing the audience, its front at the anchor.
    for kind in ["Screen", "LedWall"] {
        let (lo, hi) = ext(&format!(r#""kind":"{kind}","width":4,"height":3"#));
        assert!(close3(lo, [-2.0, 0.0, 0.0]), "{kind} {lo:?}");
        assert!(close(hi[0], 2.0) && close(hi[2], 3.0), "{kind} {hi:?}");
        assert!(hi[1] > 0.0 && hi[1] <= 0.2, "{kind} depth {hi:?}");
    }
    // The middle of the axis, which runs along x.
    let (lo, hi) = ext(r#""kind":"Truss","length":10"#);
    assert!(close3(lo, [-5.0, -0.145, -0.145]) && close3(hi, [5.0, 0.145, 0.145]));
    let (lo, hi) = ext(r#""kind":"Pipe","length":4"#);
    assert!(close3(lo, [-2.0, -0.024, -0.024]) && close3(hi, [2.0, 0.024, 0.024]));
    // A Mesh is its model's own origin; the crate knows no size for it.
    let m = part(
        2,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb""#,
    );
    assert_eq!(m.extent(), None);
}

#[test]
fn vis_26_v1s_stage_is_a_deck_whose_top_is_at_0() {
    let deck = part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":8,"depth":6,"height":0.6"#,
    );
    let s = stage_of(&[deck]);
    let hit = s.hit([1.0, 3.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
    assert!(close3(hit.at, [1.0, 3.0, 0.0]), "{:?}", hit.at);
    assert!(
        s.hit([1.0, 6.5, 5.0], [0.0, 0.0, -1.0]).is_none(),
        "behind the deck"
    );
}

#[test]
fn vis_26_sizes_outside_0_01_to_200_m_are_refused_with_the_part_named() {
    let kinds: [(&str, &[&str]); 8] = [
        ("Room", &["width", "depth", "height"]),
        ("Deck", &["width", "depth"]),
        ("Box", &["width", "depth", "height"]),
        ("Stairs", &["width", "depth", "height"]),
        ("Screen", &["width", "height"]),
        ("LedWall", &["width", "height"]),
        ("Truss", &["length", "size"]),
        ("Pipe", &["length", "diameter"]),
    ];
    for (kind, fields) in kinds {
        for field in fields {
            for (v, ok) in [
                (0.005, false),
                (0.01, true),
                (200.0, true),
                (200.5, false),
                (-1.0, false),
            ] {
                let mut j: Value = serde_json::json!({
                    "id": uuid(1), "name": "Back wall", "kind": kind,
                    "at": {"x": 0, "y": 0, "z": 0},
                    "width": 2, "depth": 2, "height": 2, "length": 2, "steps": 3,
                });
                j[*field] = serde_json::json!(v);
                let p: Part = serde_json::from_value(j).unwrap();
                let got = p.check(None);
                assert_eq!(got.is_ok(), ok, "{kind}.{field} = {v}: {got:?}");
                if let Err(e) = got {
                    assert!(e.contains("Back wall"), "{e}");
                    assert!(e.contains(field), "{e}");
                }
            }
        }
    }
}

#[test]
fn vis_26_a_decks_height_may_be_0_but_no_less() {
    let deck = |h: &str| {
        part(
            1,
            &format!(
                r#""kind":"Deck","at":{{"x":0,"y":0,"z":0}},"width":8,"depth":6,"height":{h}"#
            ),
        )
    };
    assert!(deck("0").check(None).is_ok());
    assert!(deck("200").check(None).is_ok());
    assert!(deck("-0.01").check(None).is_err());
    assert!(deck("200.5").check(None).is_err());
    let flush = stage_of(&[deck("0")]);
    let hit = flush.hit([0.0, 3.0, 4.0], [0.0, 0.0, -1.0]).unwrap();
    assert!(close(hit.at[2], 0.0), "{:?}", hit.at);
}

#[test]
fn vis_26_steps_outside_1_to_50_are_refused() {
    for (steps, ok) in [(0, false), (1, true), (50, true), (51, false)] {
        let p = part(
            1,
            &format!(
                r#""kind":"Stairs","at":{{"x":0,"y":0,"z":0}},"width":2,"depth":3,"height":1.5,"steps":{steps}"#
            ),
        );
        let got = p.check(None);
        assert_eq!(got.is_ok(), ok, "steps {steps}: {got:?}");
        if let Err(e) = got {
            assert!(e.contains("P1") && e.contains("steps"), "{e}");
        }
    }
}

#[test]
fn vis_26_a_mesh_whose_file_is_missing_or_not_gltf_is_refused() {
    let mesh = |file: &str| {
        part(
            1,
            &format!(r#""kind":"Mesh","at":{{"x":0,"y":0,"z":0}},"file":"{file}""#),
        )
    };
    assert!(mesh("chair.glb").check(Some(GLB)).is_ok());
    assert!(mesh("Chair.GLB").check(Some(GLB)).is_ok());
    assert!(mesh("chair.gltf").check(Some(GLTF)).is_ok());
    for (file, bytes, what) in [
        ("chair.glb", None, "missing"),
        ("chair.obj", Some(GLB), "not a glTF name"),
        ("chair.glb", Some(&b"PK\x03\x04 a zip"[..]), "not glb bytes"),
        ("chair.gltf", Some(&b"not json"[..]), "not gltf json"),
        (
            "chair.gltf",
            Some(&br#"{"meshes":[]}"#[..]),
            "gltf json without asset",
        ),
    ] {
        let got = mesh(file).check(bytes);
        assert!(got.is_err(), "{what}");
        let e = got.unwrap_err();
        assert!(e.contains("P1"), "{what}: {e}");
    }
}

#[test]
fn vis_26_the_stage_refuses_a_part_and_keeps_what_it_had() {
    let mut s = Stage::new();
    let bad = part(1, r#""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":0"#);
    assert!(s.add(bad, None).is_err());
    assert!(s.parts().is_empty());
    // A Mesh needs its model the first time; after that the stage has it.
    let m = part(
        2,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb""#,
    );
    assert!(s.add(m.clone(), None).is_err(), "missing model");
    s.add(m.clone(), Some(GLB.to_vec())).unwrap();
    assert_eq!(s.model("chair.glb"), Some(GLB));
    let mut moved = m.clone();
    moved.at.x = 2.0;
    s.edit(moved.clone(), None).unwrap();
    assert_eq!(s.parts(), &[moved.clone()]);
    let mut wrong = moved.clone();
    wrong.shape = Shape::Mesh {
        file: "chair.obj".into(),
        scale: 1.0,
    };
    assert!(s.edit(wrong, Some(GLB.to_vec())).is_err());
    assert_eq!(s.parts(), &[moved]);
    assert!(
        s.edit(
            part(
                9,
                r#""kind":"Box","at":{"x":0,"y":0,"z":0},"width":1,"depth":1,"height":1"#
            ),
            None
        )
        .is_err(),
        "no such id"
    );
    assert!(s.remove(&uuid(9)).is_err(), "no such id");
}

// VIS-27: the stage file is MVR.

/// One part of every kind, with numbers off their defaults where it has them.
fn every_kind() -> Vec<Part> {
    vec![
        part(
            1,
            r#""kind":"Room","at":{"x":0,"y":-2,"z":-0.6},"width":20,"depth":15,"height":8"#,
        ),
        part(
            2,
            r##""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":10,"depth":5,"height":0.6,"colour":"#202020""##,
        ),
        part(
            3,
            r#""kind":"Box","at":{"x":1.25,"y":2,"z":0},"width":1,"depth":0.5,"height":0.75,"rot":30"#,
        ),
        part(
            4,
            r#""kind":"Stairs","at":{"x":-4,"y":-1,"z":-0.6},"width":1.2,"depth":1,"height":0.6,"steps":4"#,
        ),
        part(
            5,
            r#""kind":"Screen","at":{"x":0,"y":4.8,"z":1},"width":4,"height":2.25"#,
        ),
        part(
            6,
            r#""kind":"LedWall","at":{"x":3,"y":4.5,"z":0},"width":2,"height":3,"tilt":-5"#,
        ),
        part(
            7,
            r#""kind":"Truss","at":{"x":0,"y":0.5,"z":4.5},"length":10,"size":0.4,"roll":12.5"#,
        ),
        part(
            8,
            r#""kind":"Pipe","at":{"x":0,"y":4,"z":5},"length":6,"rot":90"#,
        ),
        part(
            9,
            r#""kind":"Mesh","at":{"x":-2,"y":3,"z":0},"file":"/models/chair.glb","scale":0.01"#,
        ),
    ]
}

fn full_stage() -> Stage {
    let mut s = Stage::new();
    for p in every_kind() {
        let model = matches!(p.shape, Shape::Mesh { .. }).then(|| GLB.to_vec());
        s.add(p, model).unwrap();
    }
    s
}

fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            (f.name().to_string(), b)
        })
        .collect()
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        w.start_file(
            *name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn entry<'a>(files: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &files
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("{name} not in the file"))
        .1
}

/// The text between `open` and `close` after the first `after` in `xml`.
fn between<'a>(xml: &'a str, after: &str, open: &str, close: &str) -> &'a str {
    let from = xml
        .find(after)
        .unwrap_or_else(|| panic!("{after} not found"));
    let rest = &xml[from..];
    let a = rest.find(open).unwrap() + open.len();
    let b = a + rest[a..].find(close).unwrap();
    &rest[a..b]
}

fn attr<'a>(tag: &'a str, name: &str) -> &'a str {
    let key = format!("{name}=\"");
    let a = tag.find(&key).unwrap() + key.len();
    &tag[a..a + tag[a..].find('"').unwrap()]
}

#[test]
fn vis_27_every_kind_comes_back_from_the_file() {
    let s = full_stage();
    let bytes = s.to_mvr().unwrap();
    let back = Stage::from_mvr(&bytes).unwrap();
    assert_eq!(back.parts(), s.parts());
    assert_eq!(back.model("/models/chair.glb"), Some(GLB));
    // And again: what CMDMXVIZ wrote reads as the same parts.
    let again = Stage::from_mvr(&back.to_mvr().unwrap()).unwrap();
    assert_eq!(again.parts(), s.parts());
}

#[test]
fn vis_27_an_empty_stage_comes_back_empty() {
    let back = Stage::from_mvr(&Stage::new().to_mvr().unwrap()).unwrap();
    assert!(back.parts().is_empty());
}

#[test]
fn vis_27_the_file_is_mvr_1_6_with_one_layer_and_a_scene_object_per_part() {
    let s = full_stage();
    let files = unzip(&s.to_mvr().unwrap());
    let xml = String::from_utf8(entry(&files, "GeneralSceneDescription.xml").to_vec()).unwrap();
    let root = between(&xml, "<GeneralSceneDescription", "", ">");
    assert_eq!(attr(root, "verMajor"), "1");
    assert_eq!(attr(root, "verMinor"), "6");
    assert_eq!(xml.matches("<Layer ").count(), 1, "{xml}");
    assert!(xml.contains(r#"name="CMDMXVIZ stage""#), "{xml}");
    assert_eq!(
        xml.matches("<SceneObject ").count(),
        s.parts().len(),
        "{xml}"
    );
    let user = between(&xml, "<UserData", ">", "</UserData>");
    assert!(user.contains(r#"provider="CMDMXVIZ""#), "{user}");
    for p in s.parts() {
        let tag = format!(r#"<SceneObject uuid="{}""#, p.id);
        let open = between(&xml, &tag, "", ">");
        assert_eq!(attr(open, "name"), p.name, "{open}");
        assert!(user.contains(&p.id), "{} not keyed in UserData", p.id);
    }
}

#[test]
fn vis_27_the_matrix_is_in_millimetres_and_the_plan_axes() {
    let s = full_stage();
    let xml = String::from_utf8(
        entry(&unzip(&s.to_mvr().unwrap()), "GeneralSceneDescription.xml").to_vec(),
    )
    .unwrap();
    for p in s.parts() {
        let m: Vec<f32> = between(
            &xml,
            &format!(r#"<SceneObject uuid="{}""#, p.id),
            "<Matrix>",
            "</Matrix>",
        )
        .replace("}{", ",")
        .trim_matches(|c| c == '{' || c == '}')
        .split(',')
        .map(|n| n.trim().parse().unwrap())
        .collect();
        assert_eq!(m.len(), 12, "{} {m:?}", p.name);
        let near =
            |a: &[f32], b: [f32; 3], tol: f32| a.iter().zip(b).all(|(x, y)| (x - y).abs() < tol);
        for (row, axis) in [
            (0, [1.0, 0.0, 0.0]),
            (1, [0.0, 1.0, 0.0]),
            (2, [0.0, 0.0, 1.0]),
        ] {
            let want = orient(p.rot, p.tilt, p.roll, axis);
            assert!(
                near(&m[row * 3..row * 3 + 3], want, 1e-4),
                "{} row {row}: {m:?}, want {want:?}",
                p.name
            );
        }
        assert!(
            near(
                &m[9..12],
                [p.at.x * 1000.0, p.at.y * 1000.0, p.at.z * 1000.0],
                0.01
            ),
            "{} {m:?}",
            p.name
        );
    }
}

/// A `.glb`'s JSON chunk, after checking its header and chunk layout.
fn glb_json(glb: &[u8]) -> Value {
    let u32_at = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&glb[0..4], b"glTF");
    assert_eq!(u32_at(4), 2, "version");
    assert_eq!(u32_at(8), glb.len(), "length");
    let json_len = u32_at(12);
    assert_eq!(&glb[16..20], b"JSON");
    assert_eq!(json_len % 4, 0);
    let bin = 20 + json_len;
    let bin_len = u32_at(bin);
    assert_eq!(&glb[bin + 4..bin + 8], b"BIN\0");
    assert_eq!(bin + 8 + bin_len, glb.len());
    let v: Value = serde_json::from_slice(&glb[20..bin]).unwrap();
    assert_eq!(v["asset"]["version"], "2.0");
    assert!(v["buffers"][0]["byteLength"].as_u64().unwrap() as usize <= bin_len);
    v
}

#[test]
fn vis_27_each_part_has_a_glb_made_from_its_numbers_in_gltfs_axes() {
    let s = full_stage();
    let files = unzip(&s.to_mvr().unwrap());
    let xml = String::from_utf8(entry(&files, "GeneralSceneDescription.xml").to_vec()).unwrap();
    for p in s.parts() {
        let geo = between(
            &xml,
            &format!(r#"<SceneObject uuid="{}""#, p.id),
            "<Geometry3D",
            ">",
        );
        let file = entry(&files, attr(geo, "fileName"));
        let Some((lo, hi)) = p.extent() else {
            assert_eq!(file, GLB, "a Mesh's model is copied in");
            continue;
        };
        let v = glb_json(file);
        // glTF is y up: the plan's (x, y, z) is glTF's (x, z, -y).
        let (want_lo, want_hi) = ([lo[0], lo[2], -hi[1]], [hi[0], hi[2], -lo[1]]);
        let (mut got_lo, mut got_hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for mesh in v["meshes"].as_array().unwrap() {
            for prim in mesh["primitives"].as_array().unwrap() {
                let acc =
                    &v["accessors"][prim["attributes"]["POSITION"].as_u64().unwrap() as usize];
                assert_eq!(acc["type"], "VEC3");
                for k in 0..3 {
                    got_lo[k] = got_lo[k].min(acc["min"][k].as_f64().unwrap() as f32);
                    got_hi[k] = got_hi[k].max(acc["max"][k].as_f64().unwrap() as f32);
                }
                let idx = &v["accessors"][prim["indices"].as_u64().unwrap() as usize];
                assert_eq!(idx["count"].as_u64().unwrap() % 3, 0, "triangles");
            }
        }
        assert!(
            close3(got_lo, want_lo) && close3(got_hi, want_hi),
            "{}: {got_lo:?}..{got_hi:?}, want {want_lo:?}..{want_hi:?}",
            p.name
        );
    }
}

#[test]
fn vis_27_a_damaged_file_gives_an_error() {
    let good = full_stage().to_mvr().unwrap();
    assert!(Stage::from_mvr(b"").is_err(), "empty");
    assert!(Stage::from_mvr(b"not a zip at all").is_err(), "not a zip");
    assert!(
        Stage::from_mvr(&good[..good.len() / 2]).is_err(),
        "cut short"
    );
    assert!(
        Stage::from_mvr(&zip_of(&[("other.xml", b"<a/>")])).is_err(),
        "no scene description"
    );
    assert!(
        Stage::from_mvr(&zip_of(&[(
            "GeneralSceneDescription.xml",
            b"<GeneralSceneDescription verMajor="
        )]))
        .is_err(),
        "broken xml"
    );

    // A file whose numbers are refused, or whose model is not in it, is not read either.
    let files = unzip(&good);
    let xml = String::from_utf8(entry(&files, "GeneralSceneDescription.xml").to_vec()).unwrap();
    let rezip = |xml: &str, drop: Option<&str>| {
        let mut kept: Vec<(&str, &[u8])> = files
            .iter()
            .filter(|(n, _)| n != "GeneralSceneDescription.xml" && Some(n.as_str()) != drop)
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        kept.push(("GeneralSceneDescription.xml", xml.as_bytes()));
        zip_of(&kept)
    };
    assert!(
        Stage::from_mvr(&rezip(&xml, None)).is_ok(),
        "the rezip itself reads"
    );
    // The truss's length, as JSON in the UserData, its quotes escaped or not.
    let bad_numbers = [r#""length":10.0"#, "&quot;length&quot;:10.0"]
        .iter()
        .find(|pat| xml.contains(*pat))
        .map(|pat| xml.replacen(pat, &pat.replace("10.0", "0.0"), 1))
        .expect("the truss's length is in the UserData");
    assert!(
        Stage::from_mvr(&rezip(&bad_numbers, None)).is_err(),
        "refused numbers"
    );
    let mesh_file = attr(
        between(
            &xml,
            &format!(r#"<SceneObject uuid="{}""#, uuid(9)),
            "<Geometry3D",
            ">",
        ),
        "fileName",
    )
    .to_string();
    assert!(
        Stage::from_mvr(&rezip(&xml, Some(&mesh_file))).is_err(),
        "the model is missing"
    );
}

// VIS-28: undo.

fn bx(n: u32, x: f32) -> Part {
    part(
        n,
        &format!(r#""kind":"Box","at":{{"x":{x},"y":0,"z":0}},"width":1,"depth":1,"height":1"#),
    )
}

#[test]
fn vis_28_add_edit_and_remove_are_one_step_each() {
    let mut s = Stage::new();
    assert!(!s.undo() && !s.redo(), "nothing to step through");
    s.add(bx(1, 0.0), None).unwrap();
    s.add(bx(2, 0.0), None).unwrap();
    s.edit(bx(1, 3.0), None).unwrap();
    s.remove(&uuid(2)).unwrap();
    assert_eq!(s.parts(), &[bx(1, 3.0)]);

    assert!(s.undo());
    assert_eq!(
        s.parts(),
        &[bx(1, 3.0), bx(2, 0.0)],
        "remove undone, in its place"
    );
    assert!(s.undo());
    assert_eq!(s.parts(), &[bx(1, 0.0), bx(2, 0.0)], "edit undone");
    assert!(s.undo());
    assert_eq!(s.parts(), &[bx(1, 0.0)]);
    assert!(s.undo());
    assert!(s.parts().is_empty());
    assert!(!s.undo());

    assert!(s.redo());
    assert!(s.redo());
    assert!(s.redo());
    assert_eq!(s.parts(), &[bx(1, 3.0), bx(2, 0.0)]);
    assert!(s.redo());
    assert_eq!(s.parts(), &[bx(1, 3.0)]);
    assert!(!s.redo());
}

#[test]
fn vis_28_a_refused_change_is_no_step_and_a_new_change_ends_redo() {
    let mut s = Stage::new();
    s.add(bx(1, 0.0), None).unwrap();
    assert!(s
        .add(
            part(
                2,
                r#""kind":"Box","at":{"x":0,"y":0,"z":0},"width":0,"depth":1,"height":1"#
            ),
            None
        )
        .is_err());
    assert!(s.remove(&uuid(7)).is_err());
    assert!(s.undo());
    assert!(s.parts().is_empty());
    assert!(!s.undo(), "the refused changes left no steps");

    s.add(bx(3, 0.0), None).unwrap();
    assert!(!s.redo(), "a new change empties redo");
    assert_eq!(s.parts(), &[bx(3, 0.0)]);
}

#[test]
fn vis_28_the_last_100_steps_are_kept() {
    let mut s = Stage::new();
    for n in 1..=101 {
        s.add(bx(n, 0.0), None).unwrap();
    }
    let mut undone = 0;
    while s.undo() {
        undone += 1;
    }
    assert_eq!(undone, 100);
    assert_eq!(s.parts(), &[bx(1, 0.0)], "the oldest step is gone");
    let mut redone = 0;
    while s.redo() {
        redone += 1;
    }
    assert_eq!(redone, 100);
    assert_eq!(s.parts().len(), 101);
}

#[test]
fn vis_28_undo_brings_a_removed_mesh_back_with_its_model() {
    let mut s = full_stage();
    s.remove(&uuid(9)).unwrap();
    assert!(s.undo());
    assert_eq!(s.parts(), full_stage().parts());
    assert_eq!(s.model("/models/chair.glb"), Some(GLB));
    assert!(Stage::from_mvr(&s.to_mvr().unwrap()).is_ok());
}

#[test]
fn vis_28_opening_a_stage_empties_the_steps() {
    let s = full_stage();
    let mut opened = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
    assert!(!opened.undo() && !opened.redo());
    assert_eq!(opened.parts(), s.parts());
}

// VIS-29: beams end on parts.

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];
const BACK: [f32; 3] = [0.0, 1.0, 0.0];

#[test]
fn vis_29_a_beam_ends_on_a_rooms_back_wall_from_the_inside() {
    let room = part(
        1,
        r#""kind":"Room","at":{"x":0,"y":-1,"z":0},"width":10,"depth":8,"height":6"#,
    );
    let s = stage_of(&[room]);
    let hit = s.hit([0.0, 2.0, 4.0], BACK).unwrap();
    assert_eq!(hit.id, uuid(1));
    assert!(close(hit.t, 5.0), "{}", hit.t);
    assert!(close3(hit.at, [0.0, 7.0, 4.0]), "{:?}", hit.at);
    assert!(close3(hit.normal, [0.0, -1.0, 0.0]), "{:?}", hit.normal);
    // A side wall and the floor, also from the inside.
    let side = s.hit([0.0, 2.0, 4.0], [1.0, 0.0, 0.0]).unwrap();
    assert!(
        close3(side.at, [5.0, 2.0, 4.0]) && close3(side.normal, [-1.0, 0.0, 0.0]),
        "{side:?}"
    );
    let floor = s.hit([1.0, 2.0, 4.0], DOWN).unwrap();
    assert!(
        close3(floor.at, [1.0, 2.0, 0.0]) && close3(floor.normal, [0.0, 0.0, 1.0]),
        "{floor:?}"
    );
    // Open towards the audience, no ceiling, and its walls do not stop light from outside.
    assert!(
        s.hit([0.0, 2.0, 4.0], [0.0, -1.0, 0.0]).is_none(),
        "out through the open front"
    );
    assert!(
        s.hit([0.0, 2.0, 4.0], [0.0, 0.0, 1.0]).is_none(),
        "up, no ceiling"
    );
    assert!(
        s.hit([0.0, 10.0, 4.0], [0.0, -1.0, 0.0]).is_none(),
        "from behind the back wall"
    );
}

#[test]
fn vis_29_a_beam_ends_on_a_screen() {
    let screen = part(
        1,
        r#""kind":"Screen","at":{"x":0,"y":5,"z":1},"width":4,"height":3"#,
    );
    let s = stage_of(&[screen]);
    let hit = s.hit([0.5, 0.0, 2.0], BACK).unwrap();
    assert!(close3(hit.at, [0.5, 5.0, 2.0]), "{:?}", hit.at);
    assert!(close(hit.t, 5.0));
    assert!(close3(hit.normal, [0.0, -1.0, 0.0]));
    assert!(s.hit([3.0, 0.0, 2.0], BACK).is_none(), "beside it");
    assert!(s.hit([0.0, 0.0, 4.5], BACK).is_none(), "over it");
}

#[test]
fn vis_29_a_beam_passes_a_truss_it_misses_and_stops_on_one_it_meets() {
    let truss = part(
        1,
        r#""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10"#,
    );
    let s = stage_of(&[truss]);
    assert!(s.hit([0.0, 1.0, 8.0], DOWN).is_none(), "past it");
    assert!(s.hit([6.0, 0.0, 8.0], DOWN).is_none(), "past its end");
    let hit = s.hit([2.0, 0.0, 8.0], DOWN).unwrap();
    assert!(close3(hit.at, [2.0, 0.0, 4.645]), "{:?}", hit.at);
    assert!(close(hit.t, 3.355));
    assert!(close3(hit.normal, [0.0, 0.0, 1.0]));
}

#[test]
fn vis_29_a_turned_part_is_met_where_it_turned_to() {
    // rot 90 turns the truss's axis from x to y.
    let truss = part(
        1,
        r#""kind":"Truss","at":{"x":0,"y":3,"z":4.5},"length":10,"rot":90"#,
    );
    let s = stage_of(&[truss]);
    let hit = s.hit([0.0, 6.0, 8.0], DOWN).unwrap();
    assert!(close3(hit.at, [0.0, 6.0, 4.645]), "{:?}", hit.at);
    assert!(s.hit([2.0, 3.0, 8.0], DOWN).is_none());
    // rot −90 turns a screen to face the audience's right (+x); its width now runs along y.
    let screen = part(
        2,
        r#""kind":"Screen","at":{"x":4,"y":3,"z":0},"width":4,"height":3,"rot":-90"#,
    );
    let s = stage_of(&[screen]);
    let hit = s.hit([8.0, 4.5, 1.0], [-1.0, 0.0, 0.0]).unwrap();
    assert!(
        close3(hit.at, [4.0, 4.5, 1.0]) && close3(hit.normal, [1.0, 0.0, 0.0]),
        "{hit:?}"
    );
    assert!(
        s.hit([8.0, 5.5, 1.0], [-1.0, 0.0, 0.0]).is_none(),
        "past its edge"
    );
}

#[test]
fn vis_29_a_beam_goes_through_a_mesh() {
    let mut s = Stage::new();
    let m = part(
        1,
        r#""kind":"Mesh","at":{"x":0,"y":3,"z":0},"file":"chair.glb","scale":5"#,
    );
    s.add(m, Some(GLB.to_vec())).unwrap();
    assert!(s.hit([0.0, 3.0, 5.0], DOWN).is_none());
    assert!(s.hit([0.0, -5.0, 0.5], BACK).is_none());
}

#[test]
fn vis_29_the_first_part_met_wins() {
    let deck = part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":8,"depth":6,"height":0.6"#,
    );
    let block = part(
        2,
        r#""kind":"Box","at":{"x":0,"y":2,"z":0},"width":1,"depth":1,"height":1"#,
    );
    let s = stage_of(&[deck, block]);
    let on_box = s.hit([0.0, 2.5, 5.0], DOWN).unwrap();
    assert_eq!(on_box.id, uuid(2));
    assert!(close(on_box.at[2], 1.0));
    let on_deck = s.hit([3.0, 3.0, 5.0], DOWN).unwrap();
    assert_eq!(on_deck.id, uuid(1));
    assert!(close(on_deck.at[2], 0.0));
    // The front of the box, met level from the audience.
    let front = s.hit([0.0, -3.0, 0.5], BACK).unwrap();
    assert!(
        close3(front.at, [0.0, 2.0, 0.5]) && close3(front.normal, [0.0, -1.0, 0.0]),
        "{front:?}"
    );
}

#[test]
fn vis_29_a_beam_leaving_the_part_it_starts_on_is_not_stopped_by_it() {
    let deck = part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":8,"depth":6,"height":0.6"#,
    );
    let s = stage_of(&[deck]);
    assert!(
        s.hit([0.0, 3.0, 0.0], [0.0, 0.0, 1.0]).is_none(),
        "a floor-standing mover on the deck aims up"
    );
}

#[test]
fn vis_29_a_pipe_is_round() {
    let pipe = part(1, r#""kind":"Pipe","at":{"x":0,"y":0,"z":3},"length":4"#);
    let s = stage_of(&[pipe]);
    let top = s.hit([0.0, 0.0, 5.0], DOWN).unwrap();
    assert!(close(top.at[2], 3.024), "{:?}", top.at);
    // Off its axis by 0.02 m, a round pipe is met lower than its square box would be.
    let off = s.hit([0.0, 0.02, 5.0], DOWN).unwrap();
    let want = 3.0 + (0.024f32.powi(2) - 0.02f32.powi(2)).sqrt();
    assert!(close(off.at[2], want), "{:?}, want z {want}", off.at);
    assert!(s.hit([0.0, 0.03, 5.0], DOWN).is_none());
}

#[test]
fn vis_29_stairs_rise_from_their_front_edge_to_the_back() {
    let stairs = part(
        1,
        r#""kind":"Stairs","at":{"x":0,"y":0,"z":0},"width":2,"depth":3,"height":1.5,"steps":3"#,
    );
    let s = stage_of(&[stairs]);
    for (y, z) in [(0.5, 0.5), (1.5, 1.0), (2.5, 1.5)] {
        let hit = s.hit([0.0, y, 4.0], DOWN).unwrap();
        assert!(close(hit.at[2], z), "y {y}: {:?}", hit.at);
    }
    // The riser of the second step, met level from the front.
    let riser = s.hit([0.0, -2.0, 0.75], BACK).unwrap();
    assert!(
        close3(riser.at, [0.0, 1.0, 0.75]) && close3(riser.normal, [0.0, -1.0, 0.0]),
        "{riser:?}"
    );
}

#[test]
fn vis_27_a_number_the_file_cannot_hold_is_refused() {
    // JSON has no infinity: 1e39 reads as an f32 infinity and would save as null, which no
    // longer reads back. So every number must be finite, and a Mesh's scale more than 0.
    for fields in [
        r#""kind":"Box","at":{"x":1e39,"y":0,"z":0},"width":1,"depth":1,"height":1"#,
        r#""kind":"Box","at":{"x":0,"y":0,"z":0},"width":1,"depth":1,"height":1,"rot":-1e39"#,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb","scale":1e39"#,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb","scale":0"#,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb","scale":-1"#,
    ] {
        let e = part(1, fields).check(Some(GLB));
        assert!(
            e.as_ref().is_err_and(|e| e.contains("P1")),
            "{fields}: {e:?}"
        );
    }
    let big = part(
        2,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"chair.glb","scale":50000"#,
    );
    assert!(
        big.check(Some(GLB)).is_ok(),
        "no upper bound the spec does not give"
    );
}

// VIS-30: with a stage, V1's deck gives way to the stage's decks.

#[test]
fn vis_30_the_stages_deck_is_its_deepest_widest_and_lowest() {
    let front = part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":8,"depth":4,"height":0.6"#,
    );
    let back = part(
        2,
        r#""kind":"Deck","at":{"x":1,"y":3,"z":-0.6},"width":10,"depth":5,"height":1.0"#,
    );
    let room = part(
        3,
        r#""kind":"Room","at":{"x":0,"y":-2,"z":-1.2},"width":20,"depth":14,"height":8"#,
    );
    let truss = part(
        4,
        r#""kind":"Truss","at":{"x":0,"y":20,"z":-9},"length":10"#,
    );
    let d = stage_of(&[front, back, room, truss]).deck();
    assert!(close(d.width, 10.0), "the widest deck: {d:?}");
    assert!(
        close(d.depth, 8.0),
        "back to the deepest deck's back edge: {d:?}"
    );
    assert!(
        close(d.height, 1.2),
        "down to the lowest room or deck, not a truss: {d:?}"
    );
    // A deck turned a quarter: its back edge is where its turned corners reach.
    let mut turned = part(
        5,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":0},"width":8,"depth":2,"height":0.5"#,
    );
    assert!(close(stage_of(&[turned.clone()]).deck().depth, 2.0));
    turned.rot = 90.0;
    let d = stage_of(&[turned]).deck();
    assert!(close(d.depth, 4.0), "{d:?}");
}

#[test]
fn vis_30_the_unplaced_row_moves_behind_the_stages_deck() {
    let mut scene = Scene::new(Deck::default());
    let f = serde_json::json!({"id": 9, "number": 1, "kind": "dimmer", "cells": 0, "parked": false,
                               "universe": 1, "address": 1});
    scene.apply(&serde_json::json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string());
    assert!(close3(scene.body(9).unwrap().at, [0.0, 7.0, -0.6]));
    scene.set_deck(Deck {
        width: 12.0,
        depth: 9.0,
        height: 1.0,
    });
    assert!(
        close3(scene.body(9).unwrap().at, [0.0, 10.0, -1.0]),
        "{:?}",
        scene.body(9).unwrap().at
    );
}

// VIS-29 with the floor: a beam that meets no part ends on the floor under the lowest deck.

#[test]
fn vis_29_a_beam_ends_on_a_part_else_on_the_floor_else_runs_out() {
    let deck = part(
        1,
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-1},"width":4,"depth":4,"height":1"#,
    );
    let s = stage_of(&[deck]);
    let (t, n) = s.end([0.0, 2.0, 5.0], DOWN);
    assert!(
        close(t, 5.0) && close3(n, [0.0, 0.0, 1.0]),
        "on the deck: {t} {n:?}"
    );
    let (t, n) = s.end([10.0, 2.0, 5.0], DOWN);
    assert!(
        close(t, 6.0) && close3(n, [0.0, 0.0, 1.0]),
        "on the floor: {t} {n:?}"
    );
    let (t, n) = s.end([0.0, 2.0, 5.0], [0.0, 0.0, 1.0]);
    assert!(
        close(t, MAX_THROW) && close3(n, [0.0, 0.0, -1.0]),
        "up, into nothing: {t} {n:?}"
    );
}

#[test]
fn vis_30_a_truss_is_drawn_with_its_chords_and_diagonals_inside_its_envelope() {
    let truss = part(
        1,
        r#""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":3,"size":0.3"#,
    );
    let (pos, idx) = truss.triangles();
    assert!(idx.len() % 3 == 0 && idx.iter().all(|&i| (i as usize) < pos.len()));
    // Four chords alone are 4 boxes of 12 triangles; the diagonals add more.
    assert!(idx.len() / 3 > 4 * 12, "{} triangles", idx.len() / 3);
    for p in &pos {
        assert!(
            p[0].abs() <= 1.5 + 1e-4 && p[1].abs() <= 0.15 + 1e-4 && p[2].abs() <= 0.15 + 1e-4,
            "{p:?} outside the truss's envelope"
        );
    }
    // A Mesh has no triangles of its own: the window draws its model.
    let mesh = part(
        2,
        r#""kind":"Mesh","at":{"x":0,"y":0,"z":0},"file":"a.glb""#,
    );
    assert!(mesh.triangles().0.is_empty());
}

#[test]
fn vis_26_a_truss_of_every_allowed_length_draws_and_saves() {
    // FIX-50: a truss shorter than size/12 (0.02 m at 0.29) panicked in its diagonals.
    for (length, size) in [
        (0.02, 0.29),
        (0.01, 0.29),
        (0.01, 200.0),
        (0.3, 200.0),
        (200.0, 0.01),
        (10.0, 0.29),
    ] {
        let p = part(
            1,
            &format!(
                r#""kind":"Truss","at":{{"x":0,"y":0,"z":4.5}},"length":{length},"size":{size}"#
            ),
        );
        let (lo, hi) = p.extent().unwrap();
        let (pos, idx) = p.triangles();
        assert!(!idx.is_empty(), "{length} at {size}: no triangles");
        for v in &pos {
            let inside = (0..3).all(|k| v[k] >= lo[k] - 1e-4 && v[k] <= hi[k] + 1e-4);
            assert!(inside, "{length} at {size}: {v:?} outside {lo:?}..{hi:?}");
        }
        let s = stage_of(&[p]);
        let back = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
        assert_eq!(back.parts(), s.parts());
    }
}
