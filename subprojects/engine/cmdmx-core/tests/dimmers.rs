//! Every lamp has a dimmer the masters reach (DIM-01): `specs/modules/fixture-library.md` LIB-47,
//! LIB-48. Channel names and ranges are copied from files of the QLC+ set, named at each test.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::io::{Cursor, Read, Write};

use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind, DimRange};
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::library::channel_list::{build, ChannelList, ChannelType};
use cmdmx_core::library::gdtf;
use cmdmx_core::library::qlcplus::{import, Import};
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::profile::{Mode, Profile};
use cmdmx_core::value::Value;

use AttributeKind::{Htp, Ltp};

/// A channel of a test file: its name, its preset ("" for none), its group and its ranges.
struct Ch(
    &'static str,
    &'static str,
    &'static str,
    &'static [(u8, u8, &'static str)],
);

/// A channel of group Intensity without a preset.
fn i(name: &'static str, ranges: &'static [(u8, u8, &'static str)]) -> Ch {
    Ch(name, "", "Intensity", ranges)
}

/// A channel with a preset and nothing else.
fn p(name: &'static str, preset: &'static str) -> Ch {
    Ch(name, preset, "", &[])
}

const R: Ch = Ch("Red", "IntensityRed", "", &[]);
const G: Ch = Ch("Green", "IntensityGreen", "", &[]);
const B: Ch = Ch("Blue", "IntensityBlue", "", &[]);

/// A file with one mode "M" of these channels; `heads` hold 0-based channel numbers.
fn file(channels: &[Ch], heads: &[&[u16]]) -> Import {
    let defs: String = (channels.iter())
        .map(|Ch(name, preset, group, ranges)| {
            let name = name.replace('&', "&amp;");
            let preset = match *preset {
                "" => String::new(),
                p => format!(r#" Preset="{p}""#),
            };
            let group = match *group {
                "" => String::new(),
                g => format!(r#"<Group Byte="0">{g}</Group>"#),
            };
            let caps: String = (ranges.iter())
                .map(|(a, b, t)| {
                    let t = t
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    format!(r#"<Capability Min="{a}" Max="{b}">{t}</Capability>"#)
                })
                .collect();
            format!(r#"<Channel Name="{name}"{preset}>{group}{caps}</Channel>"#)
        })
        .collect();
    let used: String = (channels.iter().enumerate())
        .map(|(n, c)| {
            format!(
                r#"<Channel Number="{n}">{}</Channel>"#,
                c.0.replace('&', "&amp;")
            )
        })
        .collect();
    let heads: String = (heads.iter())
        .map(|h| {
            let h: String = h
                .iter()
                .map(|n| format!("<Channel>{n}</Channel>"))
                .collect();
            format!("<Head>{h}</Head>")
        })
        .collect();
    let xml = format!(
        r#"<FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
        <Manufacturer>T</Manufacturer><Model>Lamp</Model><Type>Other</Type>
        {defs}<Mode Name="M">{used}{heads}</Mode></FixtureDefinition>"#
    );
    import(&xml, "test.qxf").unwrap_or_else(|e| panic!("import failed: {e}"))
}

fn mode(i: &Import) -> &Mode {
    &i.profile.modes[0]
}

/// The name and kind of every attribute of group I, in channel order.
fn levels(atts: &[AttributeDef]) -> Vec<(&str, AttributeKind)> {
    (atts.iter())
        .filter(|a| a.group == AttributeGroup::I)
        .map(|a| (a.name.as_str(), a.kind))
        .collect()
}

fn became(i: &Import, channel: u16) -> &str {
    let line = i.report.channels.iter().find(|l| l.channel == channel);
    &line.unwrap().became
}

/// The fixture on address 1 as number 1.
fn rig(profile: &Profile) -> (Engine, u32) {
    let mut e = Engine::new(Settings::default());
    e.add_profile("K", profile.clone()).unwrap();
    let ids = e
        .patch_add(&PatchAdd {
            profile: "K".into(),
            mode: Some("M".into()),
            count: 1,
            universe: 1,
            address: Some(1),
            number: Some(1),
        })
        .unwrap();
    (e, ids[0])
}

fn out(e: &Engine, channel: u16) -> u8 {
    e.frame(1).and_then(|f| f.channel(channel)).unwrap()
}

// ---- LIB-47: which channel dims -------------------------------------------------------------

#[test]
fn lib_47_a_dimmer_by_its_name_is_the_dimmer_without_a_preset() {
    // Varytec LED PAR 64 Floor, JB Systems Lounge Laser, Cameo Strobe 3x3.5W, Expolite TourLED
    // MC180, UKing Mini Double Sided, Showtec Infinity XPLO 15.
    for name in [
        "Dimmer",
        "Master Dimmer",
        "Dimmer LED",
        "Brightness",
        "Intensity",
        "Total dimming",
        "Dimmer intensity",
    ] {
        let f = file(&[i(name, &[]), p("Pan", "PositionPan")], &[]);
        assert_eq!(levels(&mode(&f).attributes), [("Dimmer", Htp)], "{name}");
        assert_eq!(became(&f, 1), "attribute Dimmer (I, Htp)", "{name}");
    }
}

#[test]
fn lib_47_hsv_value_and_lightness_presets_dim() {
    // Blizzard Hotbox RGBW (Value), CLF Juno (Lightness): presets without a mapping of their own.
    for preset in ["IntensityValue", "IntensityLightness"] {
        let f = file(&[p("Level", "PositionPan"), p("Value", preset)], &[]);
        assert_eq!(levels(&mode(&f).attributes), [("Dimmer", Htp)], "{preset}");
        assert_eq!(
            f.report.warnings,
            Vec::<String>::new(),
            "{preset} is mapped now"
        );
    }
}

#[test]
fn lib_47_what_is_not_the_lamps_dimmer_stays_a_plain_channel() {
    // A part's, a curve, a speed, a strobe, and the fog of the Martin JEM ZR44.
    let fog: &[(u8, u8, &str)] = &[
        (0, 12, "No fog"),
        (
            13,
            255,
            "Fog at variable density, (13=minimum, 255=maximum)",
        ),
    ];
    for c in [
        i("Background Dimmer", &[]),
        i("Dimmer Curve", &[]),
        i("Dimmer Speed", &[]),
        i("Strobe Rate", &[]),
        i("Block 1 Dimmer", &[]),
        i("Intensity", fog),
        i("Intensity", &[(0, 255, "Fog output 0-100%")]),
        Ch("Dimmer", "", "Maintenance", &[]),
    ] {
        let name = c.0;
        let f = file(&[c], &[]);
        let a = &mode(&f).attributes[0];
        assert_eq!((a.name.as_str(), a.kind), (name, Ltp));
        assert!(
            became(&f, 1).starts_with("kept as a plain channel"),
            "{name}"
        );
    }
}

#[test]
fn lib_47_the_exact_dimmer_goes_first_and_then_the_first_by_name() {
    let f = file(&[i("Master Dimmer", &[]), i("Dimmer", &[])], &[]);
    assert_eq!(
        levels(&mode(&f).attributes),
        [("Master Dimmer", Ltp), ("Dimmer", Htp)]
    );
    // Event Lighting StrobeX, "3 Channel".
    let f = file(&[i("Master Dimmer", &[]), i("Intensity", &[])], &[]);
    assert_eq!(
        levels(&mode(&f).attributes),
        [("Dimmer", Htp), ("Intensity", Ltp)]
    );
}

#[test]
fn lib_47_a_mode_with_a_real_dimmer_is_left_alone() {
    // Blizzard Stimul-Eye, "12 Channel Mode"; Nicols Moover Spot 120.
    let f = file(
        &[
            p("Dimmer", "IntensityMasterDimmer"),
            i("LED 7 Intensity", &[]),
            i("Intensity", &[]),
        ],
        &[],
    );
    assert_eq!(
        levels(&mode(&f).attributes),
        [
            ("Dimmer", Htp),
            ("LED 7 Intensity", Ltp),
            ("Intensity", Ltp)
        ]
    );
}

#[test]
fn lib_47_one_numbered_dimmer_is_the_dimmer() {
    // Involight SBL 2000 has a "Master dimmer 1" and no second.
    let f = file(&[i("Master dimmer 1", &[]), R, G, B], &[]);
    assert_eq!(levels(&mode(&f).attributes), [("Dimmer", Htp)]);
}

#[test]
fn lib_47_a_dimmer_per_side_is_a_numbered_dimmer() {
    // MARQ Gesture Beam Wash 102, 7 channels.
    let sides = || [i("A Master Dimmer", &[]), i("B Master Dimmer", &[])];
    let f = file(&sides(), &[]);
    let want = [("A Master Dimmer", Htp), ("B Master Dimmer", Htp)];
    assert_eq!(levels(&mode(&f).attributes), want);
    let (mut e, id) = rig(&f.profile);
    for (name, _) in want {
        e.set_programmer_value(id, name, Value::Level(1.0)).unwrap();
    }
    e.tick(0.0);
    assert_eq!((out(&e, 1), out(&e, 2)), (255, 255));
    e.set_dbo(true);
    e.tick(0.025);
    assert_eq!((out(&e, 1), out(&e, 2)), (0, 0));
    // In 15 channels the virtual Dimmer dims the colours; the sides stay as they are.
    let [a, b] = sides();
    let f = file(&[a, b, R, G, B], &[]);
    assert!(mode(&f).virtual_dimmer);
    assert!(levels(&mode(&f).attributes).iter().all(|(_, k)| *k == Ltp));
    // Showtec LED Pixel Track Pro: a run from A on.
    let f = file(
        &[
            i("Dimmer - A", &[]),
            i("Dimmer - B", &[]),
            i("Dimmer - C", &[]),
        ],
        &[],
    );
    assert!(levels(&mode(&f).attributes).iter().all(|(_, k)| *k == Htp));
}

#[test]
fn lib_47_letters_that_do_not_run_from_a_are_no_sides() {
    for names in [
        ["G Dim", "B Dim"], // Shehds Big Bee Eyes: green and blue
        ["A Dimmer", "C Dimmer"],
        ["A Master Dimmer", "B Moon Dimmer"],
    ] {
        let f = file(&names.map(|n| i(n, &[])), &[]);
        assert!(
            levels(&mode(&f).attributes).iter().all(|(_, k)| *k == Ltp),
            "{names:?}"
        );
    }
}

#[test]
fn lib_47_a_cells_dimmer_may_name_its_part() {
    // Event Lighting StrobeX, "10 Channel": a master and a dimmer per block.
    let f = file(
        &[
            i("Master Dimmer", &[]),
            i("Block 1 Dimmer", &[]),
            i("Block 2 Dimmer", &[]),
        ],
        &[&[1], &[2]],
    );
    let m = mode(&f);
    assert_eq!(levels(&m.attributes), [("Dimmer", Htp)]);
    for c in &m.cells {
        assert_eq!(levels(&c.attributes), [("Dimmer", Htp)]);
    }
    assert_eq!(became(&f, 2), "cell 1: attribute Dimmer (I, Htp)");
}

#[test]
fn lib_47_a_channel_list_keeps_what_the_user_asked_for() {
    let list = ChannelList {
        manufacturer: "T".into(),
        model: "List".into(),
        mode: "M".into(),
        channels: vec![ChannelType::Other {
            name: "Master Dimmer".into(),
            group: AttributeGroup::I,
            default: 0.5,
        }],
    };
    let a = &build(&list).unwrap().modes[0].attributes[0];
    assert_eq!(
        (a.name.as_str(), a.kind, a.default),
        ("Master Dimmer", Ltp, 0.5)
    );
}

/// The `.gdtf` of a profile with one plain channel of this name, its XML changed by `edit`.
fn gdtf_of(name: &str, edit: impl Fn(String) -> String) -> Mode {
    let plain = AttributeDef::new(name, AttributeGroup::I, Ltp, 1);
    let mut profile = Profile::from_attributes(vec![plain]);
    (profile.manufacturer, profile.model) = ("T".into(), "Lamp".into());
    let bytes = gdtf::export(&profile).unwrap();
    let mut xml = String::new();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (zip.by_name("description.xml").unwrap())
        .read_to_string(&mut xml)
        .unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("description.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    w.write_all(edit(xml).as_bytes()).unwrap();
    let bytes = w.finish().unwrap().into_inner();
    let mut back = gdtf::import(&bytes, "t.gdtf").unwrap();
    back.profile.modes.remove(0)
}

#[test]
fn lib_47_a_gdtf_files_own_dimmer_attribute_is_read_the_same_way() {
    let m = gdtf_of("Master Dimmer", |xml| xml);
    assert_eq!(levels(&m.attributes), [("Dimmer", Htp)]);
    let m = gdtf_of("Background Dimmer", |xml| xml);
    assert_eq!(levels(&m.attributes), [("Background Dimmer", Ltp)]);
    // One that runs down has LIB-48's range.
    let m = gdtf_of("Master Dimmer", |xml| {
        let up = r#"PhysicalFrom="0" PhysicalTo="1""#;
        let down = r#"PhysicalFrom="1" PhysicalTo="0""#;
        let turned = xml.replace(up, down);
        assert_ne!(turned, xml, "the export writes {up}");
        turned
    });
    assert_eq!(levels(&m.attributes), [("Dimmer", Htp)]);
    let (dark, from, to) = (255, 255, 0);
    assert_eq!(m.attributes[0].range, Some(DimRange { dark, from, to }));
}

#[test]
fn lib_47_the_mode_a_name_belongs_to_is_no_number_and_no_unknown_word() {
    // Chauvet Shocker 90 IRC, "5 Channel mode" (FIX-127).
    const S90: Ranges = &[(0, 5, "No function"), (6, 255, "0-100%")];
    let f = file(&[i("Dimmer (5ch mode)", S90)], &[]);
    assert_eq!(levels(&mode(&f).attributes), [("Dimmer", Htp)]);
    // The number that is not the mode's still counts: two dimmers, neither of them the lamp's.
    let f = file(&[i("Dimmer 1 5ch", &[]), i("Dimmer 2 5ch", &[])], &[]);
    assert_eq!(
        levels(&mode(&f).attributes),
        [("Dimmer 1 5ch", Htp), ("Dimmer 2 5ch", Htp)]
    );
}

#[test]
fn lib_47_a_name_fix_127_leaves_alone_is_no_dimmer() {
    const R4: Ranges = &[
        (0, 7, "Off"),
        (8, 190, "Master Dimmer"),
        (191, 247, "Strobing: Slow-Fast"),
        (248, 255, "Full On"),
    ];
    const PROGRAMS: Ranges = &[
        (0, 0, "No function"),
        (1, 255, "1 - 100% (Auto programs channel must be active)"),
    ];
    for c in [
        // A part's: the rest of the lamp would stay lit, and PAT-54 would no longer say so.
        i("Moon Flower Dimmer / Strobe", R4), // ADJ Fusion FX Bar 5
        i("Par Dimmer or No Function", PROGRAMS), // Chauvet FXpar 3
        i("Quad-LED Dimmer", PROGRAMS),       // Chauvet FXpar 9
        i("A Master Dimmer", &[]),            // one side, without its B
        i("B Dim", &[]),                      // Shehds Big Bee Eyes: blue
        i("Dimmer (Lens 1)", &[]),            // ADJ Sweeper Beam
        // A curve, whatever mode it belongs to.
        i("Dimmer Mode", &[]),
        i("5ch Dimmer Mode", &[]),
        // lightmaXX Mini PAR Quad: the name says nothing of light.
        i(
            "2ch Macro 1",
            &[(0, 240, "Intensity"), (241, 255, "Strobe")],
        ),
        // Showtec Explorer 575: its partner would be a "Strobe" that puts the lamp out.
        i(
            "Lamp ON OFF, Reset & dimmer",
            &[
                (0, 29, "No function"),
                (30, 39, "Lamp on after 3 seconds, reset"),
                (40, 59, "No function"),
                (60, 69, "Lamp off after 3 seconds"),
                (70, 128, "No function"),
                (129, 255, "Dimmer"),
            ],
        ),
    ] {
        let name = c.0;
        let f = file(&[c], &[]);
        assert_eq!(levels(&mode(&f).attributes), [(name, Ltp)], "{name}");
        assert!(mode(&f).undimmed(), "{name}: PAT-54 still names it");
    }
}

// ---- LIB-48: a channel that only dims is the Dimmer -----------------------------------------

type Ranges = &'static [(u8, u8, &'static str)];

#[test]
fn lib_48_ranges_from_dark_at_0_to_full_at_the_top_are_a_dimmer() {
    let rising: &[(&str, Ranges)] = &[
        (
            "Chauvet SlimPAR 38",
            &[(0, 255, "Intensity 0% - 100% (RGB/Macro modes)")],
        ),
        ("Blizzard Stimul-Eye", &[(0, 255, "0% <--> 100%")]),
        (
            "MARQ Gesture",
            &[(
                0,
                255,
                "Master dimmer, all colors, A & B sides, dark (000) to bright (255)",
            )],
        ),
        (
            "Varytec Par 64 Floor",
            &[(0, 0, "Off"), (1, 255, "Master dimmer")],
        ),
        ("ADJ Mega Bar", &[(0, 0, "Off"), (1, 255, "0% -> 100%")]),
        ("Ayra TDC", &[(0, 0, "Black out"), (1, 255, "Dimmer")]),
        (
            "Equinox Photon",
            &[(0, 1, "No function"), (2, 255, "Master dimmer (0 - 100%)")],
        ),
        (
            "Chauvet 4Bar Tri",
            &[(0, 9, "No function"), (10, 255, "1-100%")],
        ),
        (
            "Martin Robocolor",
            &[
                (0, 10, "Light off"),
                (11, 237, "Dimmer intensity"),
                (238, 255, "Light ON"),
            ],
        ),
        (
            "Blizzard Puck",
            &[(0, 15, "Off"), (16, 255, "On, Dim -> Bright")],
        ),
        (
            "PR 5000 Spot",
            &[(0, 3, "Black"), (4, 255, "Dimmer (0 - 100%)")],
        ),
        (
            "PR XR 230",
            &[(0, 3, "Closed"), (4, 255, "From dark to bright")],
        ),
        (
            "Studio Due Shark",
            &[
                (0, 3, "Closed"),
                (4, 223, "Mechanical Dimmer"),
                (224, 254, "Electronic Lamp"),
                (255, 255, "Open"),
            ],
        ),
        (
            "JB Lounge Laser",
            &[(0, 4, "Blackout"), (5, 255, "Level from low to high")],
        ),
        (
            "Martin Atomic 3000",
            &[(0, 5, "Blackout"), (6, 255, "Flash intensity")],
        ),
        (
            "Pro-Lights Sunblast",
            &[(0, 5, "Blackout"), (6, 255, "Min to Max")],
        ),
        (
            "Clay Paky Stormy",
            &[(0, 5, "Light Off"), (6, 255, "Min < Max")],
        ),
        (
            "DTS XR7",
            &[(0, 8, "Black-out"), (9, 255, "Proportional dimmer")],
        ),
        (
            "ADJ SP1500",
            &[
                (0, 15, "Blackout"),
                (16, 127, "Dimmer #1"),
                (128, 255, "Dimmer #2"),
            ],
        ),
        (
            "ADJ MB DMX II",
            &[(0, 127, "Lamp Off"), (128, 255, "Lamp On")],
        ),
        // The numbers count the dimming, not the light: 0 is dark.
        (
            "Martin Roboscan 518",
            &[
                (0, 14, "Full dimming"),
                (15, 239, "Dimmer 100 -> 0"),
                (240, 255, "No dimming"),
            ],
        ),
    ];
    for (lamp, ranges) in rising {
        let f = file(&[i("Dimmer", ranges)], &[]);
        let a = &mode(&f).attributes[0];
        assert_eq!((a.name.as_str(), a.kind), ("Dimmer", Htp), "{lamp}");
        let slots = if ranges.len() > 1 { ranges.len() } else { 0 };
        assert_eq!(a.slots.len(), slots, "{lamp} keeps its slots");
    }
}

#[test]
fn lib_48_any_other_channel_stays_as_it_is() {
    let other: &[(&str, Ranges)] = &[
        (
            "Futurelight DJ-Color200 goes up and down",
            &[
                (0, 0, "Blackout"),
                (1, 128, "Spot intensity 0 to 100"),
                (129, 186, "Spot intensity 100 to 0"),
                (187, 194, "Blackout"),
                (195, 255, "Wash intensity 0 to 100"),
            ],
        ),
        (
            "two ramps",
            &[(0, 127, "Spot 0-100%"), (128, 255, "Wash 0-100%")],
        ),
        (
            "Chauvet Mega Strobe III is full at 0",
            &[(0, 255, "Low <-> high (0 for Blinder effect)")],
        ),
        (
            "beamZ MHL108 says not where it strobes",
            &[(0, 10, "Close"), (11, 255, "Dimmer & Strobe")],
        ),
    ];
    for (what, ranges) in other {
        let f = file(&[i("Dimmer", ranges), R, G, B], &[]);
        let m = mode(&f);
        let a = &m.attributes[0];
        assert_eq!((a.name.as_str(), a.kind), ("Dimmer", Ltp), "{what}");
        // Nothing changes: a channel of this exact name never had a virtual one beside it.
        assert!(!m.virtual_dimmer, "{what}");
    }
}

#[test]
fn lib_48_the_dimmer_takes_its_fine_byte() {
    // PR Lighting XR 230 (a preset on the fine byte only) and Pro-Lights Sunblast (none).
    for fine in [
        p("Dimmer Fine", "IntensityDimmerFine"),
        i("Dimmer Fine", &[]),
        i("Dimmer (fine)", &[]),
    ] {
        let name = fine.0;
        let f = file(&[i("Dimmer", &[]), fine, p("Pan", "PositionPan")], &[]);
        let m = mode(&f);
        assert_eq!(levels(&m.attributes), [("Dimmer", Htp)], "{name}");
        assert_eq!(m.attributes[0].fine_channel, Some(2), "{name}");
        assert_eq!(became(&f, 2), "fine channel of Dimmer", "{name}");
        assert_eq!(f.report.warnings, Vec::<String>::new(), "{name}");
    }
    let f = file(
        &[i("Master Dimmer", &[]), i("Master Dimmer Fine", &[])],
        &[],
    );
    assert_eq!(mode(&f).attributes[0].fine_channel, Some(2));
}

#[test]
fn lib_48_a_fine_byte_goes_to_the_dimmer_it_names() {
    // Clay Paky Tambora Flash: "Master Dimmer fine" sat on "Layer 1 Dimmer".
    let f = file(
        &[
            p("Layer 1 Dimmer", "IntensityDimmer"),
            p("Master Dimmer", "IntensityMasterDimmer"),
            p("Master Dimmer fine", "IntensityMasterDimmerFine"),
        ],
        &[],
    );
    let m = mode(&f);
    assert_eq!(
        levels(&m.attributes),
        [("Layer 1 Dimmer", Htp), ("Dimmer", Htp)]
    );
    assert_eq!(m.attribute("Dimmer").unwrap().fine_channel, Some(3));
    assert_eq!(m.attributes[0].fine_channel, None);
}

#[test]
fn lib_48_a_master_beside_the_parts_dimmers_is_the_dimmer() {
    // beamZ BT430: the two presets clashed, so both kept their channel names.
    let f = file(
        &[
            p("Master Dimmer", "IntensityMasterDimmer"),
            p("Dimmer Warm White - Ring 1", "IntensityDimmer"),
            p("Dimmer Warm White - Ring 2", "IntensityDimmer"),
        ],
        &[],
    );
    assert_eq!(
        levels(&mode(&f).attributes),
        [
            ("Dimmer", Htp),
            ("Dimmer Warm White - Ring 1", Htp),
            ("Dimmer Warm White - Ring 2", Htp)
        ]
    );
}

#[test]
fn lib_48_several_numbered_dimmers_keep_their_names_and_are_htp() {
    for names in [["Dimmer 1", "Dimmer 2"], ["Dimmer1", "Dimmer2"]] {
        let f = file(&[i(names[0], &[]), i(names[1], &[])], &[]);
        let want = [(names[0], Htp), (names[1], Htp)];
        assert_eq!(levels(&mode(&f).attributes), want);
        let line = format!("attribute {} (I, Htp)", names[0]);
        assert_eq!(became(&f, 1), line);
        // A virtual dimmer already dims such a mode.
        let f = file(&[i(names[0], &[]), i(names[1], &[]), R, G, B], &[]);
        assert!(mode(&f).virtual_dimmer);
        assert_eq!(levels(&mode(&f).attributes), want.map(|(n, _)| (n, Ltp)));
    }
}

#[test]
fn lib_48_a_real_dimmer_takes_the_virtual_ones_place() {
    let f = file(&[R, G, B, i("Dimmer", &[])], &[]);
    assert!(!mode(&f).virtual_dimmer);
    let f = file(
        &[
            R,
            G,
            B,
            i("Master Dimmer", &[(0, 5, "Off"), (6, 255, "Dimmer")]),
        ],
        &[],
    );
    assert!(!mode(&f).virtual_dimmer);
    // A channel that cannot be read leaves it.
    let f = file(
        &[R, G, B, i("Master Dimmer", &[(0, 255, "Dimmer & Strobe")])],
        &[],
    );
    assert!(mode(&f).virtual_dimmer);
    // Eurolite LED KLS-2500: every head mixes colour and has its own dimmer.
    let spot = |r, g, b, d| {
        [
            p(r, "IntensityRed"),
            p(g, "IntensityGreen"),
            p(b, "IntensityBlue"),
            i(d, &[]),
        ]
    };
    let both: Vec<Ch> = spot("R1", "G1", "B1", "Dimmer (Spot 1)")
        .into_iter()
        .chain(spot("R2", "G2", "B2", "Dimmer (Spot 2)"))
        .collect();
    let f = file(&both, &[&[0, 1, 2, 3], &[4, 5, 6, 7]]);
    assert!(!mode(&f).virtual_dimmer);
}

#[test]
fn lib_48_the_virtual_dimmer_stays_while_a_part_that_mixes_colour_has_no_other() {
    // Chauvet GigBar IRC: pars without a dimmer, and a strobe with one in a head of its own.
    let f = file(
        &[R, G, B, i("Strobe Dimmer", &[(0, 255, "0-100%")])],
        &[&[0, 1, 2], &[3]],
    );
    let m = mode(&f);
    assert!(m.virtual_dimmer);
    assert_eq!(levels(&m.cells[1].attributes), [("Dimmer", Htp)]);
    let (mut e, _) = rig(&f.profile);
    e.execute_command(&["1", "@", "100", "Enter"]).unwrap();
    e.tick(0.0);
    assert_eq!([1, 2, 3, 4].map(|c| out(&e, c)), [255; 4]);
    e.set_grand_master(0.5).unwrap();
    e.tick(0.1);
    assert_eq!([1, 2, 3, 4].map(|c| out(&e, c)), [128; 4]);
    e.set_dbo(true);
    e.tick(0.2);
    assert_eq!([1, 2, 3, 4].map(|c| out(&e, c)), [0; 4]);
}

#[test]
fn lib_48_the_masters_dbo_and_the_keypad_reach_it() {
    // Chauvet SlimPAR 38: RGB, and a dimmer on 7 that stayed at 255 under DBO (FIX-112).
    let slimpar = file(
        &[
            R,
            G,
            B,
            i("Macro", &[]),
            Ch("Strobe", "", "Shutter", &[]),
            i("Mode", &[]),
            i(
                "Dimmer",
                &[(0, 255, "Intensity 0% - 100% (RGB/Macro modes)")],
            ),
        ],
        &[],
    );
    let (mut e, id) = rig(&slimpar.profile);
    e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
        .unwrap();
    e.tick(0.0);
    assert_eq!((out(&e, 1), out(&e, 7)), (255, 255), "open white at full");
    e.set_grand_master(0.5).unwrap();
    e.tick(0.1);
    assert_eq!((out(&e, 1), out(&e, 7)), (255, 128), "only the dimmer dims");
    e.set_dbo(true);
    e.tick(0.2);
    assert_eq!(out(&e, 7), 0);
    e.set_dbo(false);
    e.set_grand_master(1.0).unwrap();
    e.execute_command(&["1", "@", "50", "Enter"]).unwrap();
    e.tick(0.3);
    assert_eq!(out(&e, 7), 128);
}

#[test]
fn lib_48_a_channel_that_only_dims_but_runs_down_is_a_dimmer_with_a_range() {
    let down: &[(&str, Ranges, [u8; 3])] = &[
        (
            "JB iRock 5C",
            &[(0, 255, "Dimmer (Bright to dark)")],
            [255, 255, 0],
        ),
        ("by its numbers", &[(0, 255, "100-0%")], [255, 255, 0]),
        (
            "between its ends",
            &[(0, 7, "Closed"), (8, 247, "100-0%"), (248, 255, "Open")],
            [0, 247, 8],
        ),
    ];
    for (what, ranges, [dark, from, to]) in down {
        let (dark, from, to) = (*dark, *from, *to);
        let f = file(&[i("Dimmer", ranges), R, G, B], &[]);
        let m = mode(&f);
        assert_eq!(levels(&m.attributes), [("Dimmer", Htp)], "{what}");
        assert_eq!(
            m.attributes[0].range,
            Some(DimRange { dark, from, to }),
            "{what}"
        );
        assert!(!m.virtual_dimmer, "{what}");
        assert_eq!(
            became(&f, 1),
            "attribute Dimmer (I, Htp), runs down",
            "{what}"
        );
        let (mut e, id) = rig(&f.profile);
        e.tick(0.0);
        assert_eq!(out(&e, 1), dark, "{what}: dark at rest");
        e.set_programmer_value(id, "Dimmer", Value::Level(1.0))
            .unwrap();
        e.tick(0.1);
        assert_eq!(out(&e, 1), to, "{what}: full");
        e.set_dbo(true);
        e.tick(0.2);
        assert_eq!(out(&e, 1), dark, "{what}: DBO");
    }
}

// ---- LIB-49: a channel that dims and does more is split -------------------------------------

/// The Dimmer's range, and the name and the default byte of its partner.
fn split(atts: &[AttributeDef]) -> Option<([u8; 3], &str, u8)> {
    let d = atts.iter().find(|a| a.range.is_some())?;
    let r = d.range?;
    assert_eq!(
        (d.name.as_str(), d.group, d.kind, d.slots.len()),
        ("Dimmer", AttributeGroup::I, Htp, 0)
    );
    let p = atts
        .iter()
        .find(|a| a.channel == d.channel && a.name != d.name)?;
    assert_eq!(
        (p.group, p.kind, p.range),
        (AttributeGroup::I, Ltp, None),
        "{}",
        p.name
    );
    let default = (p.default * 255.0).round() as u8;
    Some(([r.dark, r.from, r.to], &p.name, default))
}

#[test]
fn lib_49_a_channel_that_dims_and_strobes_becomes_a_dimmer_and_a_strobe() {
    let cases: &[(&str, &str, Ranges, [u8; 3], u8)] = &[
        (
            "Chauvet MiN Wash, falling",
            "Dimmer/Strobe",
            &[
                (0, 7, "Closed"),
                (8, 134, "100-0%"),
                (135, 239, "Strobe (slow → fast)"),
                (240, 255, "Open"),
            ],
            [0, 134, 8],
            0,
        ),
        (
            "ADJ Jellydome, rising",
            "Dimmer/Strobe",
            &[
                (0, 7, "Closed"),
                (8, 199, "0 to 100 %"),
                (200, 247, "Strobe fast to slow"),
                (248, 255, "Open"),
            ],
            [0, 8, 199],
            0,
        ),
        (
            "Venue Tetra 6, no dark range and full by a number",
            "Dimmer/Strobe",
            &[
                (0, 127, "Master Dimmer"),
                (128, 227, "Strobe (128=Slow/227=Max speed, 23Hz)"),
                (228, 255, "Master Dimmer at 100%, Strobe off"),
            ],
            [0, 0, 127],
            0,
        ),
        (
            "Proel PLLEDSP, the dimming at the top",
            "Dimmer / Strobe",
            &[
                (0, 0, "OFF"),
                (1, 127, "Strobe effect (slow to fast)"),
                (128, 255, "Dimmer effect"),
            ],
            [0, 128, 255],
            0,
        ),
        (
            "no dark range and a default in the strobe: it rests at its dimmest",
            "Dimmer/Strobe",
            &[(0, 127, "Strobe"), (128, 255, "Dimmer")],
            [128, 128, 255],
            128,
        ),
        (
            "Audibax Iowa 70: nothing below the dimming is dark",
            "Dimming / Strobe",
            &[
                (0, 7, "No Effect"),
                (8, 134, "Dimming"),
                (135, 239, "Strobe from slow to fast"),
                (240, 255, "Light on"),
            ],
            [0, 8, 134],
            0,
        ),
        (
            "Electroconcept PAR 56, the exact name",
            "Dimmer",
            &[
                (0, 126, "Intensity"),
                (127, 249, "Strobe"),
                (250, 255, "Light ON"),
            ],
            [0, 0, 126],
            0,
        ),
        (
            "Proel Dreamlight 250, open below its dimming",
            "Dimmer",
            &[
                (0, 5, "Close"),
                (6, 59, "Open"),
                (60, 255, "Dimmer (0 to 100%)"),
            ],
            [0, 60, 255],
            0,
        ),
        (
            "a programme at the top",
            "Dimmer",
            &[
                (0, 9, "Off"),
                (10, 250, "Dimmer 0-100%"),
                (251, 255, "Music mode"),
            ],
            [0, 10, 250],
            0,
        ),
        (
            "Martin MX-1",
            "Dimmer, strobe, reset",
            &[
                (0, 4, "Light off"),
                (5, 154, "Dimmer intensity"),
                (155, 169, "Dimmer full open"),
                (170, 229, "Strobe speed fast to slow"),
                (230, 239, "Stand-alone, music trigger"),
                (240, 249, "Stand-alone, auto trigger"),
                (250, 255, "Reset"),
            ],
            [0, 5, 154],
            0,
        ),
        (
            "AVE Cobra Wash 200, its mode in the name (FIX-127)",
            "Dimmer-Strobe 5ch",
            &[
                (0, 7, "None"),
                (8, 134, "RGB Dimmer"),
                (135, 239, "Strobe"),
                (240, 255, "None"),
            ],
            [0, 8, 134],
            0,
        ),
        (
            "Griven Gobostorm Plus MK2, every range named after the blackout (FIX-127)",
            "Blackout Dimmer Strobo",
            &[
                (0, 5, "Blackout Closed"),
                (6, 127, "Blackout 0-100%"),
                (128, 159, "Blackout Open"),
                (160, 239, "Strobe 0-100%"),
                (240, 255, "Strobe Open"),
            ],
            [0, 6, 127],
            0,
        ),
        (
            "DTS XR7 Spot, both its modes in the name (FIX-127)",
            "Shutter (8/10ch)",
            &[
                (0, 9, "Black out"),
                (10, 85, "Dimmer"),
                (86, 95, "Strobo random speed"),
                (96, 105, "Strobo speed 1 min"),
                (156, 165, "Pulse open speed 1 min"),
                (236, 245, "Colour/gobo/pan/tilt in black out"),
                (246, 255, "Open"),
            ],
            [0, 10, 85],
            0,
        ),
    ];
    for (lamp, name, ranges, want, default) in cases {
        let f = file(&[i(name, ranges), p("Pan", "PositionPan")], &[]);
        let m = mode(&f);
        assert_eq!(
            split(&m.attributes),
            Some((*want, "Strobe", *default)),
            "{lamp}"
        );
        assert_eq!(
            levels(&m.attributes),
            [("Dimmer", Htp), ("Strobe", Ltp)],
            "{lamp}"
        );
        assert_eq!(m.attributes[1].slots.len(), ranges.len(), "{lamp}: slots");
        assert!(!m.undimmed(), "{lamp}");
        let line = became(&f, 1);
        assert_eq!(
            line, "attribute Dimmer (I, Htp) and attribute Strobe (I, Ltp) on one channel",
            "{lamp}"
        );
    }
}

#[test]
fn lib_49_a_shutter_that_dims_is_split_under_its_own_name() {
    // Pro-Lights Fury FY250W, PR Lighting Pilot 150, Martin EFX 700.
    let shutter = i(
        "Shutter",
        &[
            (0, 7, "Closed"),
            (8, 132, "Dimmer 75% - 0"),
            (133, 134, "Closed"),
            (135, 239, "Strobe Slow > Fast"),
            (240, 255, "Open"),
        ],
    );
    let f = file(&[shutter], &[]);
    let got = split(&mode(&f).attributes);
    assert_eq!(got, Some(([0, 132, 8], "Shutter", 0)));
    let f = file(
        &[i(
            "Strobe",
            &[
                (0, 21, "Black-out"),
                (22, 110, "Open gradually from black to full open (dimming)"),
                (111, 135, "Open"),
                (
                    136,
                    247,
                    "Strobe adjust from slow to fast (1-7 flashes/sec)",
                ),
                (248, 255, "Open"),
            ],
        )],
        &[],
    );
    let got = split(&mode(&f).attributes);
    assert_eq!(got, Some(([0, 22, 110], "Strobe", 0)));
    let f = file(
        &[i(
            "Strobe",
            &[
                (0, 4, "Blackout"),
                (5, 122, "Dimmer intensity, lamp on"),
                (123, 129, "Shutter open"),
                (130, 189, "Strobe fast to slow"),
                (190, 199, "Shutter closed"),
                (240, 249, "RESET (5sec)"),
                (250, 255, "Lamp OFF (5sec)"),
            ],
        )],
        &[],
    );
    let got = split(&mode(&f).attributes);
    assert_eq!(got, Some(([0, 5, 122], "Strobe", 0)));
}

#[test]
fn lib_49_a_shutter_by_any_of_its_names_that_dims_is_split() {
    // Robe Spot 160 XT, Starway Axis 250: named as LIB-50's shutters are.
    const ROBE: Ranges = &[
        (0, 0, "Shutter closed"),
        (1, 63, "Light intensity from 0 to 100%"),
        (64, 95, "Shutter open"),
        (
            96,
            127,
            "Strobe effect from slow to fast (max. 8 flashes/s)",
        ),
        (128, 139, "Reset, shutter closed"),
        (140, 159, "Shutter closed"),
        (160, 255, "Shutter open"),
    ];
    let f = file(&[i("Shutter, Strobe, Reset", ROBE)], &[]);
    let got = split(&mode(&f).attributes);
    assert_eq!(got, Some(([0, 1, 63], "Strobe", 0)));
    // The exact name goes first; one with a word nothing knows is not read.
    let f = file(&[i("Shutter, Strobe", ROBE), i("Shutter", ROBE)], &[]);
    assert_eq!(split(&mode(&f).attributes).unwrap().1, "Shutter");
    let f = file(&[i("Shutter 2", ROBE), i("Laser Shutter", ROBE)], &[]);
    assert!(split(&mode(&f).attributes).is_none());
}

#[test]
fn lib_49_the_name_strobe_goes_to_the_channel_that_has_it() {
    const R4: Ranges = &[
        (0, 7, "Closed"),
        (8, 134, "Dimmer"),
        (135, 239, "Strobe"),
        (240, 255, "Open"),
    ];
    let strobe = || Ch("Strobe", "", "Shutter", &[]);
    let f = file(&[i("Dimmer/Strobe", R4), strobe()], &[]);
    let got = split(&mode(&f).attributes).unwrap().1;
    assert_eq!(got, "Dimmer/Strobe");
    let f = file(&[i("Dimmer", R4), strobe()], &[]);
    let got = split(&mode(&f).attributes).unwrap().1;
    assert_eq!(got, "Strobe 2", "two Dimmers in one mode cannot be");
}

#[test]
fn lib_49_the_split_dimmer_takes_the_virtual_ones_place() {
    const R4: Ranges = &[
        (0, 7, "Closed"),
        (8, 134, "100-0%"),
        (135, 239, "Strobe"),
        (240, 255, "Open"),
    ];
    // Varytec Easy Move XS Wash: RGB and one channel that dims and strobes.
    let f = file(&[R, G, B, i("Dimmer/Strobe", R4)], &[]);
    assert!(!mode(&f).virtual_dimmer);
    assert!(split(&mode(&f).attributes).is_some());
    // Venue Tetra Bar: every head has its own.
    let head = |r, g, b, d| {
        [
            p(r, "IntensityRed"),
            p(g, "IntensityGreen"),
            p(b, "IntensityBlue"),
            i(d, R4),
        ]
    };
    let both: Vec<Ch> = (head("R1", "G1", "B1", "Dimmer/Strobe 1").into_iter())
        .chain(head("R2", "G2", "B2", "Dimmer/Strobe 2"))
        .collect();
    let f = file(&both, &[&[0, 1, 2, 3], &[4, 5, 6, 7]]);
    let m = mode(&f);
    assert!(!m.virtual_dimmer);
    for c in &m.cells {
        assert_eq!(split(&c.attributes), Some(([0, 134, 8], "Strobe", 0)));
    }
}

#[test]
fn lib_49_what_cannot_be_split_stays_as_it_is() {
    const R4: Ranges = &[
        (0, 7, "Closed"),
        (8, 134, "Dimmer"),
        (135, 239, "Strobe"),
        (240, 255, "Open"),
    ];
    // Two numbered ones (Contest Tri4U) are not in this spec; a part's is not the lamp's.
    for names in [
        vec!["Dimmer & Strobe #1", "Dimmer & Strobe #2"],
        vec!["Green Laser Dimmer/Strobe"],
    ] {
        let f = file(&names.iter().map(|n| i(n, R4)).collect::<Vec<_>>(), &[]);
        assert!(split(&mode(&f).attributes).is_none(), "{names:?}");
    }
    // A mode with a Dimmer keeps its shutter, in the mode and in a head: two dimmers on one lamp
    // would dim it twice.
    let dimmer = || p("Dimmer", "IntensityMasterDimmer");
    let f = file(&[dimmer(), i("Shutter", R4)], &[]);
    assert!(split(&mode(&f).attributes).is_none());
    let f = file(&[dimmer(), i("Shutter", R4), R], &[&[1, 2], &[]]);
    assert!(split(&mode(&f).cells[0].attributes).is_none());
    // Equinox Fusion 50 Mkii dims in two ranges: which one is the dimmer is not said.
    let f = file(
        &[i(
            "Master Dimmer / Strobe",
            &[
                (0, 134, "Master Dimmer (0 - 90%)"),
                (135, 239, "Strobe"),
                (240, 255, "Master Dimmer (90-100%)"),
            ],
        )],
        &[],
    );
    assert!(split(&mode(&f).attributes).is_none());
    // Futurelight DJ-Color200: a spot and a wash on one channel; one range would lose the other.
    let f = file(
        &[i(
            "Dimmer",
            &[
                (0, 0, "Blackout"),
                (1, 128, "Spot intensity 0 to 100"),
                (129, 186, "Spot intensity 100 to 0"),
                (187, 194, "Blackout"),
                (195, 255, "Wash intensity 0 to 100"),
            ],
        )],
        &[],
    );
    assert!(split(&mode(&f).attributes).is_none());
    assert!(mode(&f).undimmed());
}

#[test]
fn lib_49_a_range_round_trips_through_json_and_an_older_profile_has_none() {
    let f = file(
        &[i(
            "Dimmer/Strobe",
            &[(0, 127, "Strobe"), (128, 255, "Dimmer")],
        )],
        &[],
    );
    let json = f.profile.to_json();
    assert!(
        json.replace(char::is_whitespace, "")
            .contains(r#""range":{"dark":128,"from":128,"to":255}"#),
        "{json}"
    );
    assert_eq!(Profile::from_json(&json).unwrap(), f.profile);
    let f = file(&[i("Dimmer", &[])], &[]);
    assert!(!f.profile.to_json().contains("range"));
}

// ---- LIB-50: a lamp with only a shutter -----------------------------------------------------

/// The lamp, its channel and ranges; the Dimmer's range, the partner's name and default byte.
type Shut = (
    &'static str,
    &'static str,
    Ranges,
    [u8; 3],
    &'static str,
    u8,
);

#[test]
fn lib_50_a_lamp_with_only_a_shutter_gets_a_dimmer_that_opens_it() {
    let cases: &[Shut] = &[
        (
            "Eurolite TS-250",
            "Shutter, strobe",
            &[
                (0, 14, "Closed"),
                (15, 29, "Open"),
                (30, 250, "Strobe slow to fast"),
                (251, 255, "Shutter open"),
            ],
            [0, 15, 15],
            "Strobe",
            0,
        ),
        (
            "GLP PocketScan, open at the top",
            "Shutter",
            &[
                (0, 15, "Closed"),
                (16, 239, "Shutter speed, slow to fast"),
                (240, 255, "Shutter open"),
            ],
            [0, 240, 240],
            "Shutter",
            0,
        ),
        (
            "Chauvet Intimidator Spot LED 260, off and on",
            "Strobe",
            &[
                (0, 3, "Off"),
                (4, 7, "On"),
                (8, 215, "Strobe, slow to fast"),
                (216, 255, "On"),
            ],
            [0, 4, 4],
            "Strobe",
            0,
        ),
        // The first closed range puts the lamp out after a minute: blackout must not.
        (
            "GLP Junior Scan 1",
            "Shutter",
            &[
                (0, 8, "Shutter closed, Lamp off after 1min"),
                (9, 15, "Shutter closed"),
                (16, 239, "Strobe, slow -> fast"),
                (240, 255, "Shutter open"),
            ],
            [9, 240, 240],
            "Shutter",
            240,
        ),
        (
            "Clay Paky Mini Scan, a dimmer by its name only",
            "Dimmer / Stopper / Strobe",
            &[
                (0, 127, "Close"),
                (128, 139, "Open"),
                (140, 243, "Strobe Slow to Fast"),
                (244, 255, "Open"),
            ],
            [0, 128, 128],
            "Strobe",
            0,
        ),
        (
            "Briteq BT-575S, 8 Channel (FIX-127)",
            "Shutter shaking",
            &[
                (0, 7, "Blackout"),
                (8, 15, "open"),
                (16, 131, "slow to fast shutter"),
                (132, 185, "slow to fast shaking gobo 1"),
                (186, 239, "slow to fast shaking gobo 2"),
                (240, 247, "music sense on"),
                (248, 255, "open"),
            ],
            [0, 8, 8],
            "Strobe",
            0,
        ),
        (
            "Showtec Phantom 95 LED Spot, 9 Channels (FIX-127)",
            "Shutter/Strobe (Dimmer Must be Open)",
            &[
                (0, 3, "Closed"),
                (4, 7, "Open"),
                (
                    8,
                    76,
                    "Strobe effect, from slow to fast (0-10 flashes/sec.)",
                ),
                (77, 145, "Pulse effect, from slow to fast"),
                (146, 215, "Random"),
                (216, 255, "Open"),
            ],
            [0, 4, 4],
            "Strobe",
            0,
        ),
    ];
    for (lamp, name, ranges, want, partner, default) in cases {
        let f = file(&[p("Pan", "PositionPan"), i(name, ranges)], &[]);
        let m = mode(&f);
        assert_eq!(
            split(&m.attributes),
            Some((*want, *partner, *default)),
            "{lamp}"
        );
        assert!(
            became(&f, 2).ends_with("on one channel: opens and closes, does not dim"),
            "{lamp}: {}",
            became(&f, 2)
        );
    }
}

#[test]
fn lib_50_no_dimmer_for_a_shutter_that_cannot_close_or_a_mode_that_dims_otherwise() {
    const R3: Ranges = &[(0, 7, "Closed"), (8, 15, "Open"), (16, 255, "Strobe")];
    const NO_STROBE: Ranges = &[(0, 9, "No strobe"), (10, 255, "Strobe slow to fast")];
    for (what, ranges) in [
        ("no strobe", NO_STROBE),
        (
            "Involight AX470 never says it opens",
            &[(0, 9, "Blackout"), (10, 255, "Strobe slow to fast")],
        ),
        (
            "ADJ DJ Spot 300",
            &[
                (0, 130, "Shutter open"),
                (131, 253, "Strobe"),
                (254, 255, "Shutter open"),
            ],
        ),
        (
            "only a range that is the blackout itself is dark",
            &[(0, 9, "Blackout Open"), (10, 255, "Strobe slow to fast")],
        ),
        ("no ranges", &[]),
    ] {
        let f = file(&[i("Shutter", ranges)], &[]);
        assert_eq!(levels(&mode(&f).attributes), [("Shutter", Ltp)], "{what}");
    }
    let f = file(&[i("Shutter", R3), R, G, B], &[]);
    assert!(
        mode(&f).virtual_dimmer,
        "colour mixing keeps the virtual one"
    );
    assert!(split(&mode(&f).attributes).is_none());
    let f = file(
        &[i("Shutter", R3), i("Dimmer 1", &[]), i("Dimmer 2", &[])],
        &[],
    );
    assert!(split(&mode(&f).attributes).is_none(), "dimmers by number");
    let f = file(&[i("Shutter", R3), i("Background Dimmer", &[])], &[]);
    assert!(split(&mode(&f).attributes).is_none(), "a part's dimmer");
}
