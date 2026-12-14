//! The house light: `specs/modules/visualiser.md` VIS-59..61 (V3e). The level, its steps and keys,
//! and the stage file. The window's buttons and the ambient light itself are VIS-62's run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    house_brightness, house_key, house_step, Deck, Part, Stage, HOUSE_FULL, HOUSE_START, HOUSE_STEP,
};
use std::io::{Cursor, Read, Write};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn truss() -> Part {
    serde_json::from_str(
        r#"{"id":"00000000-0000-4000-8000-000000000001","name":"T","kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10}"#,
    )
    .unwrap()
}

// VIS-59: a house light level.

#[test]
fn vis_59_brightness_is_the_level_times_3000() {
    assert_eq!(HOUSE_FULL, 3000.0);
    assert!(
        close(house_brightness(0), 0.0),
        "at 0 % only the lamps light"
    );
    assert!(
        close(house_brightness(10), 300.0),
        "10 % is the old fixed 300 cd/m²"
    );
    assert!(close(house_brightness(30), 900.0));
    assert!(close(house_brightness(100), 3000.0));
    assert!(close(house_brightness(250), 3000.0), "above 100 is clamped");
}

#[test]
fn vis_59_a_new_stage_starts_at_30() {
    assert_eq!(HOUSE_START, 30);
    assert_eq!(HOUSE_STEP, 10);
    assert_eq!(Stage::new().house(), 30);
    let deck = Deck {
        width: 10.0,
        depth: 5.0,
        height: 0.6,
    };
    assert_eq!(
        Stage::v1(&deck).house(),
        30,
        "V1's deck, without a stage file"
    );
}

#[test]
fn vis_59_a_level_outside_0_to_100_is_clamped_to_a_step() {
    let mut s = Stage::new();
    s.set_house(150);
    assert_eq!(s.house(), 100);
    s.set_house(-20);
    assert_eq!(s.house(), 0);
    s.set_house(34);
    assert_eq!(s.house(), 30, "to the nearest step");
    s.set_house(35);
    assert_eq!(s.house(), 40, "a half rounds up");
}

#[test]
fn vis_59_the_level_changes_nothing_but_the_level() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    let parts = s.parts().to_vec();
    s.set_house(80);
    assert_eq!(s.parts(), parts.as_slice());
}

// VIS-60: setting it.

#[test]
fn vis_60_a_step_each_way_stopping_at_0_and_100() {
    assert_eq!(house_step(30, true), 40);
    assert_eq!(house_step(30, false), 20);
    assert_eq!(house_step(100, true), 100, "stops at 100");
    assert_eq!(house_step(0, false), 0, "stops at 0");
    assert_eq!(house_step(90, true), 100);
    assert_eq!(house_step(10, false), 0);
}

#[test]
fn vis_60_the_bracket_keys_step_unless_a_field_is_typed_in() {
    assert_eq!(house_key('[', false), Some(false), "[ is down");
    assert_eq!(house_key(']', false), Some(true), "] is up");
    assert_eq!(house_key('[', true), None, "ignored while typing");
    assert_eq!(house_key(']', true), None, "ignored while typing");
    assert_eq!(house_key('a', false), None, "another key");
}

#[test]
fn vis_60_it_is_no_undo_step() {
    let mut s = Stage::new();
    s.set_house(70);
    assert!(!s.undo(), "the level is a view setting, not an edit");
    // And an undo or redo of an edit leaves the level where it is.
    s.add(truss(), None).unwrap();
    s.set_house(50);
    assert!(s.undo());
    assert_eq!(s.house(), 50);
    assert!(s.redo());
    assert_eq!(s.house(), 50);
}

// VIS-61: kept with the stage.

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

fn zip_of(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(name.as_str(), stored).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

const XML: &str = "GeneralSceneDescription.xml";

/// The stage file with its scene description changed by `f`.
fn with_xml(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let files = unzip(bytes)
        .into_iter()
        .map(|(n, b)| {
            if n == XML {
                let xml = f(&String::from_utf8(b).unwrap());
                (n, xml.into_bytes())
            } else {
                (n, b)
            }
        })
        .collect::<Vec<_>>();
    zip_of(&files)
}

fn xml_of(bytes: &[u8]) -> String {
    let files = unzip(bytes);
    let (_, b) = files.iter().find(|(n, _)| n == XML).unwrap();
    String::from_utf8(b.clone()).unwrap()
}

#[test]
fn vis_61_the_level_comes_back_from_the_file() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_house(50);
    let bytes = s.to_mvr().unwrap();
    let xml = xml_of(&bytes);
    assert!(
        xml.contains(r#"<Data provider="CMDMXVIZ" ver="1" house="50" haze="50" quality="full" layout="one" views="perspective">"#),
        "in CMDMXVIZ's own user data: {xml}"
    );
    let back = Stage::from_mvr(&bytes).unwrap();
    assert_eq!(back.house(), 50);
    assert_eq!(back.parts(), s.parts());
    for level in [0, 100] {
        s.set_house(level);
        assert_eq!(
            Stage::from_mvr(&s.to_mvr().unwrap()).unwrap().house(),
            level as u8
        );
    }
}

#[test]
fn vis_61_a_file_without_the_level_opens_at_30() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_house(80);
    let bytes = s.to_mvr().unwrap();
    let without = with_xml(&bytes, |x| x.replace(r#" house="80""#, ""));
    assert!(!xml_of(&without).contains("house="), "the level is gone");
    let back = Stage::from_mvr(&without).unwrap();
    assert_eq!(back.house(), 30);
    assert_eq!(back.parts(), s.parts(), "the rest reads as before");
}

#[test]
fn vis_61_a_level_the_file_cannot_hold_is_clamped_or_ignored() {
    let bytes = Stage::new().to_mvr().unwrap();
    let high = with_xml(&bytes, |x| x.replace(r#"house="30""#, r#"house="400""#));
    assert_eq!(Stage::from_mvr(&high).unwrap().house(), 100, "clamped");
    let junk = with_xml(&bytes, |x| x.replace(r#"house="30""#, r#"house="bright""#));
    assert_eq!(
        Stage::from_mvr(&junk).unwrap().house(),
        30,
        "not a number: as if missing, the stage still opens"
    );
}
