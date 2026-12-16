//! Every lamp has a dimmer the masters reach (DIM-01): `specs/modules/fixture-library.md` LIB-47,
//! LIB-48. Channel names and ranges are copied from files of the QLC+ set, named at each test.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::io::{Cursor, Read, Write};

use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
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
        .map(|(n, c)| format!(r#"<Channel Number="{n}">{}</Channel>"#, c.0))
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
    // One that runs down is not LIB-48's (DIM-03).
    let m = gdtf_of("Master Dimmer", |xml| {
        let up = r#"PhysicalFrom="0" PhysicalTo="1""#;
        let down = r#"PhysicalFrom="1" PhysicalTo="0""#;
        let turned = xml.replace(up, down);
        assert_ne!(turned, xml, "the export writes {up}");
        turned
    });
    assert_eq!(levels(&m.attributes), [("Master Dimmer", Ltp)]);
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
            "JB iRock 5C runs down",
            &[(0, 255, "Dimmer (Bright to dark)")],
        ),
        ("down by its numbers", &[(0, 255, "100-0%")]),
        (
            "down between its ends",
            &[(0, 7, "Closed"), (8, 247, "100-0%"), (248, 255, "Open")],
        ),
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
            "Proel Dreamlight opens first",
            &[
                (0, 5, "Close"),
                (6, 59, "Open"),
                (60, 255, "Dimmer (0 to 100%)"),
            ],
        ),
        (
            "Chauvet Mega Strobe III is full at 0",
            &[(0, 255, "Low <-> high (0 for Blinder effect)")],
        ),
        (
            "Contest irLED64 strobes",
            &[
                (0, 189, "Dimmer"),
                (190, 250, "Strobe (slow>fast)"),
                (251, 255, "Full"),
            ],
        ),
        (
            "a programme at the top",
            &[
                (0, 9, "Off"),
                (10, 250, "Dimmer 0-100%"),
                (251, 255, "Music mode"),
            ],
        ),
        (
            "not up to the top",
            &[(0, 9, "Off"), (10, 200, "Dimmer 0-100%")],
        ),
        ("open at 0", &[(0, 9, "Open"), (10, 255, "Dimmer")]),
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
        // Until DIM-03 nothing changes: a channel of this exact name never had a virtual one beside it.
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
    // A channel that is not LIB-48's leaves it (DIM-03).
    let f = file(&[R, G, B, i("Master Dimmer", &[(0, 255, "100-0%")])], &[]);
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
