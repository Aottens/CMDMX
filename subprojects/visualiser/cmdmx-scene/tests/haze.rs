//! Haze: `specs/modules/visualiser.md` VIS-76..78 (V3g). The level, the cones' factor, the fog,
//! its steps and keys, and the stage file. The window's buttons and the look are VIS-79's run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    haze_colour, haze_density, haze_gain, haze_key, haze_step, house_key, Part, Stage, HAZE_START,
    HAZE_WALL,
};
use std::io::{Cursor, Read, Write};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn truss() -> Part {
    serde_json::from_str(
        r#"{"id":"00000000-0000-4000-8000-000000000001","name":"T","kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10}"#,
    )
    .unwrap()
}

// VIS-76: a haze level.

#[test]
fn vis_76_the_cones_factor_is_the_level_over_50() {
    assert!(close(haze_gain(0), 0.0), "0 % draws no cones");
    assert!(close(haze_gain(50), 1.0), "50 % looks as before V3g");
    assert!(close(haze_gain(100), 2.0), "100 % twice as bright");
    assert!(close(haze_gain(30), 0.6));
    assert!(close(haze_gain(250), 2.0), "above 100 is clamped");
}

#[test]
fn vis_76_the_fog_is_none_at_0_and_hides_half_of_a_wall_20_m_away_at_100() {
    assert_eq!(HAZE_WALL, 20.0);
    assert_eq!(haze_density(0), 0.0, "no fog without haze");
    // Bevy's exponential fog: what shows of a point at distance d is exp(-density * d).
    let shown = (-haze_density(100) * HAZE_WALL).exp();
    assert!(close(shown, 0.5), "half hidden at 20 m: {shown}");
    assert!(
        close(haze_density(50), haze_density(100) / 2.0),
        "the density grows with the level"
    );
    assert!(haze_density(10) < haze_density(20));
    assert!(close(haze_density(250), haze_density(100)), "clamped");
}

#[test]
fn vis_76_the_fogs_colour_is_the_house_lights_scaled_down() {
    assert_eq!(haze_colour(0), [0.0, 0.0, 0.0], "a dark room stays dark");
    let [r, g, b] = haze_colour(100);
    assert!(
        r > 0.0 && close(r, g) && close(g, b),
        "white, as the house light"
    );
    assert!(r < 1.0, "scaled down");
    let [half, _, _] = haze_colour(50);
    assert!(close(half, r / 2.0), "it follows the house level");
    assert_eq!(haze_colour(250), haze_colour(100), "clamped");
}

#[test]
fn vis_76_a_new_stage_starts_at_50() {
    assert_eq!(HAZE_START, 50);
    assert_eq!(Stage::new().haze(), 50);
}

#[test]
fn vis_76_a_level_outside_0_to_100_is_clamped_to_a_step() {
    let mut s = Stage::new();
    s.set_haze(150);
    assert_eq!(s.haze(), 100);
    s.set_haze(-20);
    assert_eq!(s.haze(), 0);
    s.set_haze(34);
    assert_eq!(s.haze(), 30, "to the nearest step");
}

#[test]
fn vis_76_the_haze_changes_nothing_but_the_haze() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    let (parts, house) = (s.parts().to_vec(), s.house());
    s.set_haze(90);
    assert_eq!(s.parts(), parts.as_slice());
    assert_eq!(s.house(), house, "the house light is unchanged");
    s.set_house(80);
    assert_eq!(s.haze(), 90, "and the house light leaves the haze");
}

// VIS-77: setting it.

#[test]
fn vis_77_a_step_each_way_stopping_at_0_and_100() {
    assert_eq!(haze_step(50, true), 60);
    assert_eq!(haze_step(50, false), 40);
    assert_eq!(haze_step(100, true), 100, "stops at 100");
    assert_eq!(haze_step(0, false), 0, "stops at 0");
}

#[test]
fn vis_77_the_brace_keys_step_unless_a_field_is_typed_in() {
    assert_eq!(haze_key('{', false), Some(false), "{{ is down");
    assert_eq!(haze_key('}', false), Some(true), "}} is up");
    assert_eq!(haze_key('{', true), None, "ignored while typing");
    assert_eq!(haze_key('}', true), None, "ignored while typing");
    assert_eq!(haze_key('[', false), None, "[ is the house light's");
    assert_eq!(
        house_key('{', false),
        None,
        "and {{ is not the house light's"
    );
}

#[test]
fn vis_77_it_is_no_undo_step() {
    let mut s = Stage::new();
    s.set_haze(70);
    assert!(!s.undo(), "the level is a view setting, not an edit");
    s.add(truss(), None).unwrap();
    s.set_haze(20);
    assert!(s.undo());
    assert_eq!(s.haze(), 20);
    assert!(s.redo());
    assert_eq!(s.haze(), 20);
}

// VIS-78: kept with the stage.

const XML: &str = "GeneralSceneDescription.xml";

fn without_haze(bytes: &[u8]) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        if f.name() == XML {
            let xml = String::from_utf8(b).unwrap();
            let start = xml.find(" haze=\"").expect("the level is in the file");
            let end = start + 7 + xml[start + 7..].find('"').unwrap() + 1;
            b = format!("{}{}", &xml[..start], &xml[end..]).into_bytes();
            assert!(!String::from_utf8(b.clone()).unwrap().contains("haze="));
        }
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(f.name(), stored).unwrap();
        w.write_all(&b).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn vis_78_the_level_comes_back_from_the_file() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_house(40);
    for level in [0, 70, 100] {
        s.set_haze(level);
        let back = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
        assert_eq!(back.haze(), level as u8);
        assert_eq!(back.house(), 40, "the house light beside it");
        assert_eq!(back.parts(), s.parts());
    }
}

#[test]
fn vis_78_a_file_without_the_level_opens_at_50() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_haze(80);
    s.set_house(60);
    let back = Stage::from_mvr(&without_haze(&s.to_mvr().unwrap())).unwrap();
    assert_eq!(back.haze(), 50);
    assert_eq!(back.house(), 60, "the rest reads as before");
    assert_eq!(back.parts(), s.parts());
}
