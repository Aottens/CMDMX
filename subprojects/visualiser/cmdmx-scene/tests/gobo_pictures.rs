//! Where a gobo's picture comes from: the fixture's GDTF file, the QLC+ set, else a stand-in.
//! `specs/modules/visualiser.md` VIS-98 and VIS-101 (V3k). No test needs the QLC+ set itself.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::io::{Cursor, Write};

use cmdmx_scene::{inspector, Deck, GoboArt, Item, Picture, Scene, Stage};
use resvg::tiny_skia::{Color, Pixmap};
use serde_json::{json, Value};

const KEY: &str = "Acme/Spot";
const SOURCE: &str = "qlcplus:Acme/Acme-Spot.qxf";
const GDTF: &str = include_str!("../../../../tests/fixtures/gdtf/spot/description.xml");

/// A square PNG: `f` gives each pixel's red, green, blue and alpha (0..1), y down from the top.
fn png(side: u32, f: impl Fn(u32, u32) -> [f32; 4]) -> Vec<u8> {
    let mut p = Pixmap::new(side, side).unwrap();
    for (i, px) in p.pixels_mut().iter_mut().enumerate() {
        let [r, g, b, a] = f(i as u32 % side, i as u32 / side);
        *px = Color::from_rgba(r, g, b, a)
            .unwrap()
            .premultiply()
            .to_color_u8();
    }
    p.encode_png().unwrap()
}

/// White where `open`, black elsewhere.
fn mono(open: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    png(64, |x, y| {
        let v = f32::from(u8::from(open(x, y)));
        [v, v, v, 1.0]
    })
}

fn left() -> Vec<u8> {
    mono(|x, _| x < 32)
}

/// Is the picture open on its left and closed on its right?
fn is_left(p: &Picture) -> bool {
    p.light(-0.5, 0.0) > 0.9 && p.light(0.5, 0.0) < 0.1
}

// ---- reading a picture ----------------------------------------------------------------------

#[test]
fn vis_98_a_png_stands_upright_and_is_not_mirrored() {
    assert!(is_left(&Picture::read(&left()).unwrap()));
    let top = Picture::read(&mono(|_, y| y < 32)).unwrap();
    assert!(top.light(0.0, 0.5) > 0.9 && top.light(0.0, -0.5) < 0.1);
}

#[test]
fn vis_98_an_svg_is_read_and_what_it_leaves_open_lets_light_through() {
    // As the QLC+ set draws them: a black disc with white or see-through openings.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <path fill="#000" fill-rule="evenodd" d="M0 50a50 50 0 1 0 100 0a50 50 0 1 0 -100 0zM20 40v20h20v-20z"/>
        <rect x="60" y="40" width="20" height="20" fill="#fff"/></svg>"##;
    let p = Picture::read(svg.as_bytes()).unwrap();
    assert!(p.light(-0.4, 0.0) > 0.9, "see-through");
    assert!(p.light(0.4, 0.0) > 0.9, "white");
    assert!(p.light(0.0, 0.0) < 0.1 && p.light(0.0, 0.8) < 0.1, "black");
}

#[test]
fn vis_98_an_svg_cannot_read_a_file() {
    let file = std::env::temp_dir().join(format!("cmdmx-gobo-{}.png", std::process::id()));
    std::fs::write(&file, mono(|_, _| false)).unwrap();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
        <rect width="100" height="100" fill="white"/><image width="100" height="100" xlink:href="{0}" href="{0}"/></svg>"#,
        file.display()
    );
    let p = Picture::read(svg.as_bytes());
    std::fs::remove_file(&file).unwrap();
    assert!(
        p.unwrap().light(0.0, 0.0) > 0.9,
        "the black file is not drawn"
    );
}

#[test]
fn vis_98_a_coloured_picture_counts_by_its_brightness() {
    let of = |c: [f32; 4]| Picture::read(&png(64, |_, _| c)).unwrap().light(0.0, 0.0);
    let [red, green, blue] = [
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ]
    .map(of);
    assert!(
        green > red && red > blue && blue > 0.0,
        "{red} {green} {blue}"
    );
    assert!((red + green + blue - 1.0).abs() < 0.02);
}

#[test]
fn vis_98_a_picture_is_black_outside_its_circle() {
    for p in [mono(|_, _| true), png(64, |_, _| [0.0; 4])] {
        let p = Picture::read(&p).unwrap();
        assert!(p.light(0.0, 0.0) > 0.9 && p.light(0.95, 0.0) > 0.9);
        for k in 0..72 {
            let (s, c) = (k as f32 * 5.0).to_radians().sin_cos();
            assert_eq!(p.light(1.03 * c, 1.03 * s), 0.0);
        }
    }
}

#[test]
fn vis_98_a_gobo_drawn_with_a_margin_still_fills_the_circle() {
    // A disc over 84 % of the picture with a hole near its rim.
    let p = png(200, |x, y| {
        let (x, y) = (x as f32 - 99.5, y as f32 - 99.5);
        let hole = (x - 74.0).hypot(y) < 6.0;
        let v = f32::from(u8::from(hole));
        [v, v, v, f32::from(u8::from(x.hypot(y) < 84.0))]
    });
    let p = Picture::read(&p).unwrap();
    assert!(p.light(0.9, 0.0) > 0.9, "{}", p.light(0.9, 0.0));
    assert!(p.light(-0.97, 0.0) < 0.1, "no bright rim");
}

#[test]
fn vis_98_a_broken_or_huge_picture_is_an_error() {
    let mut huge = left();
    huge[16..24].copy_from_slice(&[0, 1, 0, 0, 0, 1, 0, 0]); // the header says 65536 × 65536
    let cut = left()[..60].to_vec();
    for bad in [
        b"not a picture".to_vec(),
        b"<svg".to_vec(),
        Vec::new(),
        huge,
        cut,
    ] {
        assert!(Picture::read(&bad).is_err());
    }
}

// ---- the QLC+ set ---------------------------------------------------------------------------

/// The QLC+ file of the spot: *Star* has a picture and a name that says nothing.
const QXF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
 <Manufacturer>Acme</Manufacturer><Model>Spot</Model><Type>Moving Head</Type>
 <Channel Name="Dimmer" Preset="IntensityMasterDimmer"/>
 <Channel Name="Gobo Wheel">
  <Group Byte="0">Gobo</Group>
  <Capability Min="0" Max="9" Preset="GoboMacro" Res1="Others/open.svg">Open</Capability>
  <Capability Min="10" Max="19" Preset="GoboMacro" Res1="Acme/one.png">Gobo 1</Capability>
  <Capability Min="20" Max="29" Preset="GoboMacro" Res1="Acme/two.png">Gobo 2</Capability>
  <Capability Min="30" Max="39" Preset="GoboMacro" Res1="Acme/star.svg">Star</Capability>
  <Capability Min="40" Max="255" Preset="GoboMacro">Gobo 4</Capability>
 </Channel>
 <Mode Name="Standard"><Channel Number="0">Dimmer</Channel><Channel Number="1">Gobo Wheel</Channel></Mode>
</FixtureDefinition>"#;

/// The same fixture as a show holds it: no pictures; *Gobo 2* ends at 28 in this copy.
fn profile(source: &str) -> Value {
    let slot = |n: &str, a: u8, b: u8| json!({"name": n, "from": a, "to": b});
    json!({"manufacturer": "Acme", "model": "Spot", "source": source, "modes": [{"name": "Standard", "footprint": 2, "attributes": [
        {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1},
        {"name": "Gobo Wheel", "group": "G", "kind": "Ltp", "channel": 2, "slots": [
            slot("Open", 0, 9), slot("Gobo 1", 10, 19), slot("Gobo 2", 20, 28), slot("Star", 30, 39), slot("Gobo 4", 40, 255)]}]}]})
}

/// Two spots of this profile, at 1 and 11, with their gobo channels on `v`.
fn rig(profile: Value, mode: &str, gobo_channel: usize, v: u8) -> Scene {
    let mut s = Scene::new(Deck::default());
    let one = |id: u32| {
        json!({"id": id, "number": id, "name": "", "kind": "mover", "cells": 0, "parked": false, "profile": KEY,
               "mode": mode, "universe": 1, "address": id * 10 - 9, "place": {"x": id, "y": 1, "z": 4}})
    };
    s.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [one(1), one(2)]}).to_string());
    let reply = json!({"v": 1, "type": "patch.profile", "profile_key": KEY, "profile": profile});
    assert_eq!(s.apply(&reply.to_string()).faults, vec![]);
    set(&mut s, gobo_channel, v);
    s
}

fn set(s: &mut Scene, gobo_channel: usize, v: u8) {
    let mut line = vec![0u8; 512];
    (line[gobo_channel - 1], line[gobo_channel + 9]) = (v, v);
    s.set_line(1, &line);
}

/// What is drawn for the first spot: a stand-in's number, or the picture's name.
fn art(s: &Scene) -> Option<String> {
    s.gobo(0, 0.0).map(|g| match g.art {
        GoboArt::StandIn(n) => format!("stand-in {n}"),
        GoboArt::Picture(name) => name.to_string(),
    })
}

fn row(s: &Scene) -> String {
    let i = inspector(Some(s), &Stage::new(), &[Item::Fixture(1)], "CMDMX");
    let live = i.sections.iter().find(|s| s.title == "Live").unwrap();
    let l = live.lines.iter().find(|l| l.label == "Gobo").unwrap();
    l.value.clone().unwrap()
}

/// A rig on `v` with the QLC+ file read and every picture it asks for answered by `file`.
fn with_set(v: u8, file: impl Fn(&str) -> Result<Vec<u8>, String>) -> Scene {
    let mut s = rig(profile(SOURCE), "Standard", 2, v);
    s.qlcplus_wanted();
    s.set_qlcplus(KEY, Ok(QXF.into()));
    for name in s.pictures_wanted() {
        s.set_picture(&name, file(&name));
    }
    s
}

#[test]
fn vis_98_the_qlc_set_gives_an_old_shows_slots_their_pictures() {
    let mut s = rig(profile(SOURCE), "Standard", 2, 10);
    assert_eq!(
        art(&s),
        None,
        "no gobo until its picture is there, not a stand-in first"
    );
    assert_eq!(
        s.qlcplus_wanted(),
        [(KEY.to_string(), "Acme/Acme-Spot.qxf".to_string())]
    );
    assert_eq!(s.qlcplus_wanted(), [], "read once");
    s.set_qlcplus(KEY, Ok(QXF.into()));
    assert_eq!(art(&s), None, "still reading the picture");
    assert_eq!(row(&s), "Gobo 1");
    let wanted = s.pictures_wanted();
    assert_eq!(
        wanted,
        ["Acme/one.png", "Acme/star.svg"],
        "once for two fixtures, not the open slot's, not the one that does not match"
    );
    assert_eq!(s.pictures_wanted(), Vec::<String>::new());
    s.set_picture("Acme/one.png", Ok(left()));
    assert_eq!(art(&s).as_deref(), Some("Acme/one.png"));
    assert!(is_left(s.picture("Acme/one.png").unwrap()));
    assert_eq!(row(&s), "Gobo 1");
    assert!(s.notes().is_empty());
}

#[test]
fn vis_98_a_range_that_does_not_match_is_a_stand_in() {
    let s = with_set(25, |_| Ok(left()));
    assert_eq!(art(&s).as_deref(), Some("stand-in 2"));
    assert_eq!(row(&s), "Gobo 2 (stand-in)");
}

#[test]
fn vis_98_a_slot_the_set_has_no_picture_for_is_a_stand_in() {
    let s = with_set(200, |_| Ok(left()));
    assert_eq!(art(&s).as_deref(), Some("stand-in 4"));
    assert_eq!(art(&with_set(0, |_| Ok(left()))), None, "open");
}

#[test]
fn vis_97_a_slot_whose_name_says_nothing_is_a_gobo_by_its_picture() {
    let s = with_set(30, |_| Ok(left()));
    assert_eq!(art(&s).as_deref(), Some("Acme/star.svg"));
    assert_eq!(row(&s), "Star");
}

#[test]
fn vis_98_an_unreadable_picture_is_a_stand_in_and_one_line_in_the_log() {
    let bad = |name: &str| match name {
        "Acme/one.png" => Ok(b"broken".to_vec()),
        _ => Err("No such file".to_string()),
    };
    let mut s = with_set(10, bad);
    assert_eq!(art(&s).as_deref(), Some("stand-in 1"));
    assert_eq!(row(&s), "Gobo 1 (stand-in)");
    set(&mut s, 2, 30);
    assert_eq!(
        art(&s).as_deref(),
        Some("stand-in 3"),
        "by its place on the wheel"
    );
    let notes = s.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("Acme/one.png")));
    assert!(notes
        .iter()
        .any(|n| n.contains("Acme/star.svg") && n.contains("No such file")));
}

#[test]
fn vis_98_without_the_qlc_file_every_gobo_is_a_stand_in() {
    for answer in [Err("No such file".to_string()), Ok("<broken".to_string())] {
        let mut s = rig(profile(SOURCE), "Standard", 2, 10);
        s.qlcplus_wanted();
        s.set_qlcplus(KEY, answer);
        assert_eq!(art(&s).as_deref(), Some("stand-in 1"));
        assert_eq!(s.pictures_wanted(), Vec::<String>::new());
        assert_eq!(s.notes().len(), 1);
    }
}

#[test]
fn vis_98_a_profile_from_elsewhere_asks_for_no_qlc_file() {
    for source in [
        "channel-list",
        "",
        "gdtf:a.gdtf",
        "qlcplus:../../secret.qxf",
        "qlcplus:/etc/x.qxf",
        "qlcplus:",
    ] {
        let mut s = rig(profile(source), "Standard", 2, 10);
        assert_eq!(s.qlcplus_wanted(), [], "{source}");
        assert_eq!(art(&s).as_deref(), Some("stand-in 1"), "{source}");
    }
}

#[test]
fn vis_98_a_new_snapshot_keeps_the_pictures_that_were_read() {
    let mut s = with_set(10, |_| Ok(left()));

    let one = json!({"id": 1, "number": 1, "name": "", "kind": "mover", "cells": 0, "parked": false, "profile": KEY,
        "mode": "Standard", "universe": 1, "address": 1, "place": {"x": 1, "y": 1, "z": 4}});
    s.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [one]}).to_string());
    let reply =
        json!({"v": 1, "type": "patch.profile", "profile_key": KEY, "profile": profile(SOURCE)});
    s.apply(&reply.to_string());
    assert_eq!(
        s.qlcplus_wanted().len(),
        1,
        "the profile is asked for again"
    );
    s.set_qlcplus(KEY, Ok(QXF.into()));
    set(&mut s, 2, 10);
    assert_eq!(s.pictures_wanted(), Vec::<String>::new());
    assert_eq!(art(&s).as_deref(), Some("Acme/one.png"));
}

// ---- the fixture's GDTF file ----------------------------------------------------------------

/// The spot of `tests/fixtures/gdtf` with pictures for *Dots* and *Star*; only *Dots* is in the file.
fn gdtf(dots: &[u8]) -> Vec<u8> {
    let xml = GDTF
        .replacen(
            r#"<Slot Name="Dots""#,
            r#"<Slot Name="Dots" MediaFileName="dots""#,
            1,
        )
        .replacen(
            r#"<Slot Name="Star""#,
            r#"<Slot Name="Star" MediaFileName="star""#,
            1,
        );
    assert!(xml.contains("MediaFileName"));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in [
        ("description.xml", xml.as_bytes()),
        ("wheels/dots.png", dots),
    ] {
        zip.start_file(name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The profile the engine makes of that file, as it comes over the IPC.
fn gdtf_profile(source: &str) -> Value {
    let i = cmdmx_core::library::gdtf::import(&gdtf(&left()), source).unwrap();
    serde_json::from_str(&i.profile.to_json()).unwrap()
}

fn give_gdtf(s: &mut Scene, file: Vec<u8>) {
    s.apply(
        &json!({"v": 1, "type": "library.gdtf", "profile": KEY, "path": "/x/spot.gdtf"})
            .to_string(),
    );
    assert_eq!(s.gdtf_wanted().len(), 1);
    s.set_gdtf(KEY, Ok(file));
}

#[test]
fn vis_98_a_gdtf_files_wheel_gives_its_own_pictures() {
    let mut s = rig(gdtf_profile("gdtf:spot.gdtf"), "Standard", 7, 25);
    give_gdtf(&mut s, gdtf(&left()));
    let name = art(&s).unwrap();
    assert!(is_left(s.picture(&name).unwrap()), "{name}");
    assert_eq!(row(&s), "Dots");
    assert_eq!(
        s.pictures_wanted(),
        Vec::<String>::new(),
        "it is in the file, nothing to read"
    );
    // The file names a picture it does not hold: a stand-in, and a line in the log.
    set(&mut s, 7, 45);
    assert_eq!(art(&s).as_deref(), Some("stand-in 2"));
    assert_eq!(row(&s), "Star (stand-in)");
    assert_eq!(s.notes().len(), 1, "{:?}", s.notes());
    // A changed file counts at once.
    give_gdtf(&mut s, gdtf(&mono(|x, _| x >= 32)));
    set(&mut s, 7, 25);
    let name = art(&s).unwrap();
    assert!(!is_left(s.picture(&name).unwrap()));
}

#[test]
fn vis_98_the_gdtf_file_goes_before_the_qlc_set() {
    // A QLC+ file with another picture for the same channel and range, and one GDTF has none for.
    let qxf = r#"<?xml version="1.0"?><FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
 <Manufacturer>Acme</Manufacturer><Model>Spot</Model><Type>Moving Head</Type>
 <Channel Name="Gobo Wheel"><Group Byte="0">Gobo</Group>
  <Capability Min="0" Max="19" Preset="GoboMacro" Res1="Acme/plain.png">Open</Capability>
  <Capability Min="20" Max="39" Preset="GoboMacro" Res1="Acme/dots.png">Dots</Capability>
  <Capability Min="40" Max="255" Preset="GoboMacro" Res1="Acme/star.png">Star</Capability></Channel>
 <Channel Name="Dimmer" Preset="IntensityMasterDimmer"/>
 <Mode Name="Standard"><Channel Number="0">Dimmer</Channel><Channel Number="6">Gobo Wheel</Channel></Mode>
</FixtureDefinition>"#;
    for gdtf_first in [true, false] {
        let mut s = rig(gdtf_profile(SOURCE), "Standard", 7, 25);
        s.qlcplus_wanted();
        if gdtf_first {
            give_gdtf(&mut s, gdtf(&left()));
        }
        s.set_qlcplus(KEY, Ok(qxf.into()));
        for name in s.pictures_wanted() {
            s.set_picture(&name, Ok(mono(|x, _| x >= 32)));
        }
        if !gdtf_first {
            give_gdtf(&mut s, gdtf(&left()));
        }
        let name = art(&s).unwrap();
        assert!(
            is_left(s.picture(&name).unwrap()),
            "{name}, GDTF first: {gdtf_first}"
        );
    }
}

#[test]
fn vis_98_a_dmx_frame_asks_for_nothing_new() {
    let mut s = with_set(10, |_| Ok(left()));
    assert!(s.art_is_new(), "the profile and its file came in");
    assert!(!s.art_is_new());
    set(&mut s, 2, 30);
    assert!(!s.art_is_new());
}

// ---- the stand-ins stay themselves ----------------------------------------------------------

#[test]
fn vis_98_a_stand_in_has_the_slots_number_up_to_twelve_and_then_again() {
    let slots: Vec<Value> = (0..20u8)
        .map(|k| json!({"name": format!("Gobo {}", k + 1), "from": k * 10, "to": k * 10 + 9}))
        .collect();
    let mut p = profile("channel-list");
    p["modes"][0]["attributes"][1]["slots"] = json!(slots);
    for (v, want) in [(0, "stand-in 1"), (110, "stand-in 12"), (120, "stand-in 1")] {
        assert_eq!(
            art(&rig(p.clone(), "Standard", 2, v)).as_deref(),
            Some(want)
        );
    }
}

#[test]
fn vis_97_a_running_wheel_brings_the_next_picture_and_a_turn_is_the_gobos_angle() {
    let mut p = profile("channel-list");
    let a = p["modes"][0]["attributes"].as_array_mut().unwrap();
    a[1]["slots"] = json!([{"name": "Gobo 1", "from": 0, "to": 9}, {"name": "Gobo 2", "from": 10, "to": 19},
        {"name": "Rotate CW", "from": 20, "to": 20}]);
    let s = rig(p, "Standard", 2, 20);
    // 5° a second, two gobos: one every 36 s.
    let at = |t: f64| s.gobo(0, t).unwrap();
    assert_eq!(at(1.0).art, GoboArt::StandIn(1));
    assert_eq!(at(37.0).art, GoboArt::StandIn(2));
    assert_eq!(at(37.0).angle, 0.0);
    assert!(s.gobo(9, 0.0).is_none(), "no such body");
}
