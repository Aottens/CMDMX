//! GDTF export (VZE-08): `specs/modules/fixture-library.md` LIB-45.
//! A profile is written as a GDTF 1.2 archive and LIB-28 must import it back to the same modes,
//! channels, attributes and slots: the Demo rig's profiles, and every profile checked into the
//! repo's test fixtures (GDTF, QLC+ and the church show).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::io::{Cursor, Read};
use std::path::PathBuf;

use ::gdtf::geometry::{AnyGeometry, Geometry};
use ::gdtf::GdtfFile;
use cmdmx_core::library::gdtf::{export, import};
use cmdmx_core::library::qlcplus;
use cmdmx_core::profile::{FixtureKind, Profile};
use serde_json::Value;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures")
        .canonicalize()
        .expect("tests/fixtures exists at the repo root")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(fixtures().join(path)).unwrap()
}

// The Demo rig's profiles, as `cmdmx-daemon/src/main.rs` (`demo_engine`, IPC-14) builds them.
const DEMO_DIMMER: &str = r#"{"manufacturer":"Demo","model":"Dimmer","source":"demo","modes":[{"name":"default","footprint":1,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]}]}"#;
const WASH: &str = r#"{"manufacturer":"Demo","model":"Wash","source":"demo","modes":[{"name":"default","footprint":9,"colour":{"system":"RGB","components":[{"channel":6},{"channel":7},{"channel":8}]},"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},{"name":"Pan","group":"P","kind":"Ltp","channel":2,"fine_channel":3,"default":0.5},{"name":"Tilt","group":"P","kind":"Ltp","channel":4,"default":0.5},{"name":"Zoom","group":"B","kind":"Ltp","channel":5},{"name":"White","group":"C","kind":"Ltp","channel":9,"emitter":true}]}]}"#;
const RGBW_PAR: &str = r#"{"manufacturer":"Demo","model":"RGBW Par","source":"demo","modes":[{"name":"default","footprint":5,"colour":{"system":"RGB","components":[{"channel":2},{"channel":3},{"channel":4}]},"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},{"name":"White","group":"C","kind":"Ltp","channel":5,"emitter":true}]}]}"#;
const RGBL_PAR: &str = r#"{"manufacturer":"Demo","model":"RGB+Lime Par","source":"demo","modes":[{"name":"default","footprint":4,"virtual_dimmer":true,"colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]},"attributes":[{"name":"Lime","group":"C","kind":"Ltp","channel":4,"emitter":true}]}]}"#;
const RGB_PAR: &str = r#"{"manufacturer":"Showtec","model":"LED Par 56 6 Channel","source":"demo","modes":[{"name":"default","footprint":6,"virtual_dimmer":true,"colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]},"attributes":[{"name":"Mode","group":"S","kind":"Ltp","channel":4},{"name":"Speed","group":"S","kind":"Ltp","channel":5},{"name":"Strobe","group":"I","kind":"Ltp","channel":6}]}]}"#;

fn demo_rig() -> Vec<Profile> {
    [DEMO_DIMMER, WASH, RGBW_PAR, RGBL_PAR, RGB_PAR]
        .iter()
        .map(|j| Profile::from_json(j).unwrap())
        .collect()
}

/// Every profile in the repo's fixtures: the GDTF and QLC+ expectations, the lamp spot as LIB-28
/// imports it, and the church show's embedded profiles.
fn repo_profiles() -> Vec<(String, Profile)> {
    let mut out = Vec::new();
    for file in [
        "gdtf/rgbw-par/expected.json",
        "gdtf/spot/expected.json",
        "gdtf/pixel-bar/expected.json",
        "gdtf/Generic@RGBW8@test.expected.json",
        "qlcplus/Pro-Lights-LumiPar-7QPro.expected.json",
        "qlcplus/Shehds-LED-Beam+Wash-19x15W-RGBW-Zoom.expected.json",
        "qlcplus/Showtec-LED-Par-56.expected.json",
    ] {
        out.push((file.to_string(), Profile::from_json(&read(file)).unwrap()));
    }
    let xml = read("gdtf/lamp-spot/description.xml");
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    w.start_file("description.xml", opts).unwrap();
    std::io::Write::write_all(&mut w, xml.as_bytes()).unwrap();
    let bytes = w.finish().unwrap().into_inner();
    out.push((
        "gdtf/lamp-spot".into(),
        import(&bytes, "lamp-spot").unwrap().profile,
    ));
    let show: Value = serde_json::from_str(&read("shows/church-demo.cmdmx.json")).unwrap();
    for (key, p) in show["profiles"].as_object().unwrap() {
        let p: Profile = serde_json::from_value(p.clone()).unwrap();
        out.push((format!("church-demo {key}"), p));
    }
    out
}

/// A mode as JSON with what GDTF does not carry left out (LIB-28 never reads Locate, the auto-mix
/// output or the auto-mix switch), and attributes in channel order, as LIB-28 lists them.
fn comparable(p: &Profile) -> Value {
    fn strip(attrs: &mut Value) {
        let list = attrs.as_array_mut().unwrap();
        for a in list.iter_mut() {
            let o = a.as_object_mut().unwrap();
            o.remove("locate");
            o.remove("output");
            // LIB-30 reads a slot's colour from a colour wheel only.
            let wheel = o["name"].as_str().unwrap().starts_with("Colour Wheel");
            if let (false, Some(slots)) = (wheel, o.get_mut("slots").and_then(Value::as_array_mut))
            {
                for s in slots {
                    s.as_object_mut().unwrap().remove("colour");
                }
            }
        }
        list.sort_by_key(|a| a["channel"].as_u64());
    }
    let mut modes = serde_json::to_value(&p.modes).unwrap();
    for m in modes.as_array_mut().unwrap() {
        let o = m.as_object_mut().unwrap();
        o.remove("automix");
        // A physical range rides on its channel's function (LIB-30): without the channel there is
        // nothing in GDTF to carry it.
        let has = |n: &str| {
            o["attributes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["name"] == n)
        };
        let (pan, tilt, zoom) = (has("Pan"), has("Tilt"), has("Zoom"));
        for (key, kept) in [
            ("pan_degrees", pan),
            ("tilt_degrees", tilt),
            ("zoom_degrees", zoom),
        ] {
            if !kept {
                o.remove(key);
            }
        }
        strip(&mut m["attributes"]);
        if let Some(cells) = m.get_mut("cells").and_then(Value::as_array_mut) {
            for c in cells {
                strip(&mut c["attributes"]);
            }
        }
    }
    serde_json::json!({
        "manufacturer": p.manufacturer,
        "model": p.model,
        "modes": modes,
    })
}

/// Equal JSON, numbers within half a DMX step and a little (8-bit defaults, CIE conversion).
fn assert_close(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(e)) => {
            let (a, e) = (a.as_f64().unwrap(), e.as_f64().unwrap());
            assert!((a - e).abs() < 5e-3, "{path}: {a} != {e}");
        }
        (Value::Array(a), Value::Array(e)) => {
            assert_eq!(a.len(), e.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(e).enumerate() {
                assert_close(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(e)) => {
            let keys = |o: &serde_json::Map<String, Value>| o.keys().cloned().collect::<Vec<_>>();
            assert_eq!(keys(a), keys(e), "{path}: keys");
            for (k, v) in a {
                assert_close(v, &e[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}

fn round_trip(name: &str, p: &Profile) {
    let bytes = export(p).unwrap_or_else(|e| panic!("{name}: export failed: {e}"));
    let back = import(&bytes, "export.gdtf")
        .unwrap_or_else(|e| panic!("{name}: import of the export failed: {e}"))
        .profile;
    let (a, e) = (comparable(&back), comparable(p));
    let result = std::panic::catch_unwind(|| assert_close(&a, &e, "profile"));
    assert!(
        result.is_ok(),
        "{name}: round trip differs\nback\n{}\nexpected\n{}",
        back.to_json(),
        p.to_json()
    );
}

/// The archive's `description.xml`, parsed by the `gdtf` crate.
fn parsed(p: &Profile) -> GdtfFile {
    GdtfFile::new(Cursor::new(export(p).unwrap())).unwrap()
}

fn all<'a>(g: &'a Geometry, out: &mut Vec<&'a Geometry>) {
    out.push(g);
    for c in g.children() {
        all(c, out);
    }
}

fn geometries(f: &GdtfFile) -> Vec<&Geometry> {
    let mut out = Vec::new();
    for g in &f.description.fixture_types[0].geometries {
        all(g, &mut out);
    }
    out
}

fn name_of(g: &Geometry) -> String {
    match g {
        Geometry::Generic(x) => x.name.as_deref().unwrap_or_default().to_string(),
        Geometry::Axis(x) => x.name.as_deref().unwrap_or_default().to_string(),
        Geometry::Beam(x) => x.name.as_deref().unwrap_or_default().to_string(),
        _ => String::new(),
    }
}

fn beams(f: &GdtfFile) -> Vec<f64> {
    geometries(f)
        .into_iter()
        .filter_map(|g| match g {
            Geometry::Beam(b) => Some(b.beam_angle),
            _ => None,
        })
        .collect()
}

// ---- the file --------------------------------------------------------------------------------

#[test]
fn lib_45_export_is_a_gdtf_1_2_archive_with_manufacturer_and_model() {
    let wash = Profile::from_json(WASH).unwrap();
    let bytes = export(&wash).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("description.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains(r#"DataVersion="1.2""#), "{xml}");
    let f = parsed(&wash);
    let ft = &f.description.fixture_types[0];
    assert_eq!(ft.manufacturer, "Demo");
    assert_eq!(ft.long_name, "Wash");
    assert_eq!(ft.dmx_modes.len(), 1);
}

#[test]
fn lib_45_export_is_pure_and_repeatable() {
    // No time and no randomness: the same profile gives the same bytes.
    let wash = Profile::from_json(WASH).unwrap();
    assert_eq!(export(&wash).unwrap(), export(&wash).unwrap());
}

// ---- the round trip --------------------------------------------------------------------------

#[test]
fn lib_45_demo_rig_profiles_round_trip() {
    for p in demo_rig() {
        round_trip(&p.model.clone(), &p);
    }
}

#[test]
fn lib_45_repo_fixture_profiles_round_trip() {
    for (name, p) in repo_profiles() {
        round_trip(&name, &p);
    }
}

#[test]
fn lib_45_every_mode_and_its_slots_and_macros_come_back() {
    // The QLC+ Showtec par has several modes; the lamp spot has lamp and reset macro slots.
    let profiles = repo_profiles();
    let multi = profiles
        .iter()
        .find(|(_, p)| p.modes.len() > 1)
        .expect("a fixture profile with several modes");
    round_trip(&multi.0, &multi.1);
    let lamp = &profiles
        .iter()
        .find(|(n, _)| n == "gdtf/lamp-spot")
        .unwrap()
        .1;
    let macros = (lamp.modes.iter())
        .flat_map(|m| &m.attributes)
        .flat_map(|a| &a.slots)
        .filter(|s| s.r#macro.is_some())
        .count();
    assert!(macros >= 2, "the lamp spot carries macro slots");
    round_trip("lamp-spot", lamp);
}

#[test]
fn lib_45_a_qlcplus_import_round_trips_too() {
    // A profile LIB-04..08 made from a QLC+ file, not only one written by hand.
    let xml = read("qlcplus/Shehds-LED-Beam+Wash-19x15W-RGBW-Zoom.qxf");
    let p = qlcplus::import(&xml, "shehds").unwrap().profile;
    round_trip("Shehds (QLC+)", &p);
}

// ---- geometry --------------------------------------------------------------------------------

#[test]
fn lib_45_a_mover_has_a_base_a_yoke_and_a_head_with_pan_and_tilt() {
    let wash = Profile::from_json(WASH).unwrap();
    assert_eq!(wash.modes[0].kind(), FixtureKind::Mover);
    let f = parsed(&wash);
    let ft = &f.description.fixture_types[0];
    assert_eq!(ft.geometries.len(), 1, "one root: the base");
    let root = &ft.geometries[0];
    let mut below = Vec::new();
    all(root, &mut below);
    let axis = |name: &str| {
        below
            .iter()
            .find(|g| matches!(g, Geometry::Axis(_)) && name_of(g) == name)
            .unwrap_or_else(|| panic!("an axis {name}"))
    };
    let yoke = axis("Yoke");
    let mut in_yoke = Vec::new();
    all(yoke, &mut in_yoke);
    assert!(
        in_yoke
            .iter()
            .any(|g| matches!(g, Geometry::Axis(_)) && name_of(g) == "Head"),
        "the head hangs in the yoke"
    );
    axis("Head");
    let on = |attribute: &str| {
        let c = (ft.dmx_modes[0].dmx_channels.iter())
            .find(|c| c.logical_channels[0].attribute.first().map(|a| &**a) == Some(attribute))
            .unwrap_or_else(|| panic!("a {attribute} channel"));
        String::from(&*c.geometry)
    };
    assert_eq!(on("Pan"), "Yoke");
    assert_eq!(on("Tilt"), "Head");
    assert_eq!(beams(&f).len(), 1, "one beam, in the head");
}

#[test]
fn lib_45_anything_else_is_one_body_with_one_beam() {
    let par = Profile::from_json(RGBW_PAR).unwrap();
    let f = parsed(&par);
    let ft = &f.description.fixture_types[0];
    assert_eq!(ft.geometries.len(), 1, "one body");
    assert!(
        !geometries(&f)
            .iter()
            .any(|g| matches!(g, Geometry::Axis(_))),
        "no axis on a par"
    );
    assert_eq!(beams(&f).len(), 1);
}

#[test]
fn lib_45_a_beam_per_cell() {
    let bar = Profile::from_json(&read("gdtf/pixel-bar/expected.json")).unwrap();
    let cells = bar.modes.iter().map(|m| m.cells.len()).max().unwrap();
    assert!(cells >= 2, "the pixel bar has cells");
    assert_eq!(beams(&parsed(&bar)).len(), cells);
}

#[test]
fn lib_45_beam_angle_comes_from_zoom_degrees() {
    let mut wash = Profile::from_json(WASH).unwrap();
    wash.modes[0].zoom_degrees = Some([12.0, 38.0]);
    let angles = beams(&parsed(&wash));
    assert_eq!(angles.len(), 1);
    assert!(
        (12.0..=38.0).contains(&angles[0]),
        "beam angle {} within the zoom range",
        angles[0]
    );
    round_trip("wash with a zoom range", &wash);
}

#[test]
fn lib_45_names_with_xml_characters_stay_valid() {
    let mut par = Profile::from_json(RGBW_PAR).unwrap();
    par.model = r#"Par "64" <short> & co"#.into();
    par.manufacturer = "A & B".into();
    round_trip("xml characters", &par);
}

/// A control channel with ordinary and macro slots interleaved, and a lamp channel of macros only.
fn maintenance() -> Profile {
    use cmdmx_core::profile::{hold_of, Macro, Slot};
    let slot = |name: &str, from: u8, to: u8, m: Option<Macro>| Slot {
        name: name.into(),
        from,
        to,
        colour: None,
        r#macro: m,
        hold: m.map(|_| hold_of(name)),
        picture: None,
        passes: false,
    };
    let mut p = Profile::from_json(RGBW_PAR).unwrap();
    let mut control = p.modes[0].attributes[0].clone();
    control.name = "Control".into();
    control.group = cmdmx_core::attribute::AttributeGroup::S;
    control.kind = cmdmx_core::attribute::AttributeKind::Ltp;
    control.channel = 6;
    control.slots = vec![
        slot("No function", 0, 9, None),
        slot("Lamp on (3 sec)", 10, 19, Some(Macro::LampOn)),
        slot("Reset (5 sec)", 20, 29, Some(Macro::Reset)),
        slot("Lamp off", 30, 39, Some(Macro::LampOff)),
        slot("No function 2", 40, 255, None),
    ];
    let mut lamp = control.clone();
    lamp.name = "Lamp".into();
    lamp.channel = 7;
    lamp.slots = vec![
        slot("Lamp on", 0, 127, Some(Macro::LampOn)),
        slot("Lamp off", 128, 255, Some(Macro::LampOff)),
    ];
    p.modes[0].attributes.extend([control, lamp]);
    p.modes[0].footprint = 7;
    p
}

#[test]
fn lib_45_every_channel_set_lies_in_its_function_and_functions_do_not_share_a_start() {
    let p = maintenance();
    round_trip("maintenance channels", &p);
    let f = parsed(&p);
    for c in &f.description.fixture_types[0].dmx_modes[0].dmx_channels {
        let funcs = &c.logical_channels[0].channel_functions;
        let starts: Vec<u8> = funcs.iter().map(|f| f.dmx_from.to_u8()).collect();
        assert_eq!(
            starts.first(),
            Some(&0),
            "{:?}: the first function starts at 0",
            c.geometry
        );
        assert!(
            starts.windows(2).all(|w| w[0] < w[1]),
            "function starts rise: {starts:?}"
        );
        for (i, func) in funcs.iter().enumerate() {
            let end = starts.get(i + 1).map_or(256, |s| u16::from(*s));
            for s in &func.channel_sets {
                let from = u16::from(s.dmx_from.to_u8());
                assert!(
                    u16::from(starts[i]) <= from && from < end,
                    "set {:?} at {from} outside its function {}..{end}",
                    s.name,
                    starts[i]
                );
            }
        }
    }
}

// ---- LIB-51: a split channel (LIB-49, LIB-50) -----------------------------------------------

/// A one-channel mode: a Dimmer with this `range` and its partner with these slots.
fn pair(range: [u8; 3], partner: &str, default: u8, slots: &[(&str, u8, u8)]) -> String {
    let slots: Vec<String> = (slots.iter())
        .map(|(n, a, b)| format!(r#"{{"name":"{n}","from":{a},"to":{b}}}"#))
        .collect();
    let [dark, from, to] = range;
    format!(
        r#"{{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{{"dark":{dark},"from":{from},"to":{to}}}}},
           {{"name":"{partner}","group":"I","kind":"Ltp","channel":1,"default":{},"slots":[{}]}}"#,
        f32::from(default) / 255.0,
        slots.join(",")
    )
}

fn lamp(footprint: u16, attributes: &str, extra: &str) -> Profile {
    Profile::from_json(&format!(
        r#"{{"manufacturer":"T","model":"Lamp","modes":[{{"name":"M","footprint":{footprint},"attributes":[{attributes}]{extra}}}]}}"#
    ))
    .unwrap()
}

const MIN_WASH: [(&str, u8, u8); 4] = [
    ("Closed", 0, 7),
    ("100-0%", 8, 134),
    ("Strobe (slow to fast)", 135, 239),
    ("Open", 240, 255),
];

#[test]
fn lib_51_a_split_channel_round_trips() {
    let falling = pair([0, 134, 8], "Strobe", 0, &MIN_WASH);
    let rising = pair(
        [0, 8, 199],
        "Shutter",
        255,
        &[
            ("Closed", 0, 7),
            ("0 to 100 %", 8, 199),
            ("Strobe fast to slow", 200, 247),
            ("Open", 248, 255),
        ],
    );
    let no_dark = pair(
        [128, 128, 255],
        "Strobe",
        128,
        &[("Strobe", 0, 127), ("Dimmer", 128, 255)],
    );
    let from_0 = pair(
        [0, 0, 189],
        "Strobe",
        0,
        &[("Dimmer", 0, 189), ("Strobe", 190, 250), ("Full", 251, 255)],
    );
    let shutter = pair(
        [0, 15, 15],
        "Shutter",
        0,
        &[
            ("Closed", 0, 14),
            ("Open", 15, 29),
            ("Strobe", 30, 250),
            ("Open", 251, 255),
        ],
    );
    for (what, attributes) in [
        ("falling", &falling),
        ("rising, its own name and default", &rising),
        ("no dark range", &no_dark),
        ("dims from 0", &from_0),
        ("only a shutter", &shutter),
        (
            "runs down alone",
            &r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{"dark":255,"from":255,"to":0}}"#.into(),
        ),
    ] {
        round_trip(what, &lamp(1, attributes, ""));
    }
    // Beside a Strobe of its own, with a reset, and one per cell.
    let mut busy = lamp(
        2,
        &format!(
            r#"{},{{"name":"Strobe","group":"I","kind":"Ltp","channel":2}}"#,
            pair([0, 134, 8], "Dimmer/Strobe", 0, &MIN_WASH)
        ),
        "",
    );
    let reset = cmdmx_core::profile::Slot {
        name: "Reset".into(),
        from: 250,
        to: 255,
        colour: None,
        r#macro: Some(cmdmx_core::profile::Macro::Reset),
        hold: Some(cmdmx_core::profile::hold_of("Reset")),
        ..busy.modes[0].attributes[1].slots[3].clone()
    };
    let slots = &mut busy.modes[0].attributes[1].slots;
    slots[3].to = 249;
    slots.push(reset);
    round_trip("beside a strobe, with a reset", &busy);
    let cell = |first: u16| {
        format!(
            r#"{{"colour":{{"system":"RGB","components":[{{"channel":{}}},{{"channel":{}}},{{"channel":{}}}]}},"attributes":[{}]}}"#,
            first + 1,
            first + 2,
            first + 3,
            falling.replace(r#""channel":1"#, &format!(r#""channel":{first}"#))
        )
    };
    let cells = format!(r#","cells":[{},{}]"#, cell(1), cell(5));
    round_trip("in cells", &lamp(8, "", &cells));
}

#[test]
fn lib_51_a_split_channel_is_one_dmx_channel_with_two_logical_ones() {
    let f = parsed(&lamp(1, &pair([0, 134, 8], "Strobe", 0, &MIN_WASH), ""));
    let channels = &f.description.fixture_types[0].dmx_modes[0].dmx_channels;
    assert_eq!(channels.len(), 1, "one byte, one DMX channel");
    let functions: Vec<(String, Vec<(String, u8)>)> = (channels[0].logical_channels.iter())
        .map(|lc| {
            let of =
                |n: &::gdtf::values::Node| n.first().map(|n| n.to_string()).unwrap_or_default();
            let fs = (lc.channel_functions.iter())
                .map(|f| (of(&f.attribute), f.dmx_from.to_u8()))
                .collect();
            (of(&lc.attribute), fs)
        })
        .collect();
    let want = |a: &str, fs: &[(&str, u8)]| {
        let fs = fs.iter().map(|(n, b)| ((*n).to_string(), *b)).collect();
        (a.to_string(), fs)
    };
    // Each says NoFeature over the other's range.
    assert_eq!(
        functions,
        [
            want(
                "Dimmer",
                &[("NoFeature", 0), ("Dimmer", 8), ("NoFeature", 135)]
            ),
            want(
                "Shutter1",
                &[("Shutter1", 0), ("NoFeature", 8), ("Shutter1", 135)]
            ),
        ]
    );
    let dims = &channels[0].logical_channels[0].channel_functions[1];
    assert!(
        dims.physical_from > dims.physical_to,
        "it runs down: {} to {}",
        dims.physical_from,
        dims.physical_to
    );
}
