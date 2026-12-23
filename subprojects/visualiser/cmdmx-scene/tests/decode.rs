//! The decoder: a fixture's mode, address and line → its head state, and where it aims.
//! `specs/modules/visualiser.md` VIS-16..20 (V2).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_core::profile::{Mode, Profile};
use cmdmx_scene::{aim, decode, orient, Decoded, Kind, Shutter, WARM_WHITE};

fn mode(json: &str) -> Mode {
    Profile::from_json(json).unwrap().modes.remove(0)
}

/// A mode of one footprint with `attributes`, `extra` merged in at the mode level.
fn mode_with(footprint: u16, attributes: &str, extra: &str) -> Mode {
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(",{extra}")
    };
    mode(&format!(
        r#"{{"manufacturer":"T","model":"T","modes":[{{"name":"m","footprint":{footprint},"attributes":[{attributes}]{extra}}}]}}"#
    ))
}

/// A line of 512 bytes with `(channel, byte)` set, channels 1-based.
fn line(set: &[(u16, u8)]) -> Vec<u8> {
    let mut l = vec![0u8; 512];
    for &(c, b) in set {
        l[usize::from(c) - 1] = b;
    }
    l
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn assert_close3(got: [f32; 3], want: [f32; 3], what: &str) {
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "{what}: {got:?}, want {want:?}"
    );
}

fn at(address: u16, mode: &Mode, set: &[(u16, u8)]) -> Decoded {
    decode(mode, address, &line(set))
}

const DIMMER: &str = r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1}"#;
const RGB_2: &str =
    r#""colour":{"system":"RGB","components":[{"channel":2},{"channel":3},{"channel":4}]}"#;

// VIS-16: the head state from DMX.

#[test]
fn vis_16_an_8_bit_value_is_its_byte_over_255_at_the_fixtures_address() {
    let m = mode_with(1, DIMMER, "");
    let d = at(10, &m, &[(10, 51), (1, 255)]);
    assert!(close(d.head.i, 0.2), "{}", d.head.i);
    assert!(d.cells.is_empty());
}

#[test]
fn vis_16_a_16_bit_value_is_over_65535() {
    let m = mode_with(
        2,
        r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"fine_channel":2}"#,
        "",
    );
    let d = at(1, &m, &[(1, 0x80), (2, 0x00)]);
    assert!((d.head.i - 32768.0 / 65535.0).abs() < 1e-6, "{}", d.head.i);
    let d = at(1, &m, &[(1, 0xFF), (2, 0xFF)]);
    assert!(close(d.head.i, 1.0));
}

#[test]
fn vis_16_without_colour_attributes_the_colour_is_warm_white() {
    let d = at(1, &mode_with(1, DIMMER, ""), &[(1, 255)]);
    assert_close3(d.head.rgb, WARM_WHITE, "a dimmer");
    assert!(close(d.head.i, 1.0));
}

#[test]
fn vis_16_rgb_mixing_with_a_real_dimmer() {
    let m = mode_with(4, DIMMER, RGB_2);
    let d = at(1, &m, &[(1, 128), (2, 255), (3, 51), (4, 0)]);
    assert!(close(d.head.i, 128.0 / 255.0));
    assert_close3(d.head.rgb, [1.0, 0.2, 0.0], "rgb");
    assert_close3(
        d.head.light(0.0),
        [128.0 / 255.0, 0.2 * 128.0 / 255.0, 0.0],
        "intensity x colour",
    );
}

#[test]
fn vis_16_cmy_mixing_is_one_minus_each() {
    let m = mode_with(
        4,
        DIMMER,
        r#""colour":{"system":"CMY","components":[{"channel":2},{"channel":3},{"channel":4}]}"#,
    );
    let d = at(1, &m, &[(1, 255), (2, 255), (3, 0), (4, 51)]);
    assert_close3(d.head.rgb, [0.0, 1.0, 0.8], "cmy");
}

#[test]
fn vis_16_a_virtual_dimmer_gives_intensity_1_and_the_dimmed_colour() {
    let m = mode(
        r#"{"manufacturer":"T","model":"T","modes":[{"name":"m","footprint":3,"virtual_dimmer":true,
            "colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]}}]}"#,
    );
    let d = at(1, &m, &[(1, 128), (2, 64), (3, 0)]);
    assert!(close(d.head.i, 1.0), "{}", d.head.i);
    assert_close3(
        d.head.rgb,
        [128.0 / 255.0, 64.0 / 255.0, 0.0],
        "dimmed colour",
    );
}

#[test]
fn vis_16_an_emitter_with_cie_adds_its_rgb_equivalent_one_without_adds_nothing() {
    let m = mode_with(
        6,
        &format!(
            r#"{DIMMER},{{"name":"White","group":"C","kind":"Ltp","channel":5,"emitter":true,"cie":[0.3127,0.3290]}},
               {{"name":"Lime","group":"C","kind":"Ltp","channel":6,"emitter":true}}"#
        ),
        RGB_2,
    );
    let d = at(1, &m, &[(1, 255), (5, 51), (6, 255)]);
    assert_close3(
        d.head.rgb,
        [0.2, 0.2, 0.2],
        "white adds D65, lime without cie nothing",
    );
    let d = at(1, &m, &[(1, 255), (2, 255), (5, 255)]);
    assert_close3(d.head.rgb, [1.0, 1.0, 1.0], "clamped to 1");
}

#[test]
fn vis_16_a_colour_wheel_shows_its_slot_colour_and_open_is_warm_white() {
    let m = mode_with(
        2,
        &format!(
            r#"{DIMMER},{{"name":"Colour Wheel","group":"C","kind":"Ltp","channel":2,"slots":[
                {{"name":"Open","from":0,"to":9}},
                {{"name":"Red","from":10,"to":19,"colour":{{"r":1.0,"g":0.0,"b":0.0}}}}]}}"#
        ),
        "",
    );
    let d = at(1, &m, &[(1, 255), (2, 15)]);
    assert_close3(d.head.rgb, [1.0, 0.0, 0.0], "the red slot");
    let d = at(1, &m, &[(1, 255), (2, 5)]);
    assert_close3(d.head.rgb, WARM_WHITE, "open");
}

/// An attribute of group `group` on `channel` with an open slot (0..9) and a red one (10..255).
fn red_slots(name: &str, group: &str, channel: u16) -> String {
    format!(
        r#"{{"name":"{name}","group":"{group}","kind":"Ltp","channel":{channel},"slots":[
            {{"name":"Open","from":0,"to":9}},
            {{"name":"Red","from":10,"to":255,"colour":{{"r":1.0,"g":0.0,"b":0.0}}}}]}}"#
    )
}

const RED: [f32; 3] = [1.0, 0.0, 0.0];

#[test]
fn vis_16_a_colour_wheel_is_known_by_every_spelling() {
    // FIX-97: QLC+'s spellings, GDTF's (LIB-29) and what a channel list or the editor may hold.
    for name in [
        "Colour Wheel",
        "Colour Wheel 2",
        "Color Wheel",
        "Color Wheel 1",
        "Color wheel",
        "color",
        "Color",
        "Colour",
        "Colors",
        "Colours 1",
        "Color 2",
        "Color1",
        "Colour-wheel",
        "Colourwheel",
        "Virtual Color Wheel",
        "Left head colour wheel",
    ] {
        let m = mode_with(2, &format!("{DIMMER},{}", red_slots(name, "C", 2)), "");
        let d = at(1, &m, &[(1, 255), (2, 15)]);
        assert_close3(d.head.rgb, RED, name);
        let d = at(1, &m, &[(1, 255), (2, 5)]);
        assert_close3(d.head.rgb, WARM_WHITE, name);
    }
}

#[test]
fn vis_16_what_is_not_a_colour_wheel_does_not_colour_the_beam() {
    // FIX-97: coloured slots alone do not make a wheel.
    for (name, group) in [
        ("Color Macro", "C"),
        ("Colour Macros", "C"),
        ("Colours Macros-CMY and Colour Wheel", "C"),
        ("Color Temperature", "C"),
        ("Color Presets", "C"),
        ("Color Wheel Speed", "S"),
        ("Gobo Wheel", "G"),
        ("Color / Gobo Wheel", "G"),
    ] {
        let m = mode_with(2, &format!("{DIMMER},{}", red_slots(name, group, 2)), "");
        let d = at(1, &m, &[(1, 255), (2, 15)]);
        assert_close3(d.head.rgb, WARM_WHITE, name);
    }
    // Colour mixing goes before a wheel (RGB_2 is on 2..4).
    let m = mode_with(
        5,
        &format!("{DIMMER},{}", red_slots("Color Wheel", "C", 5)),
        RGB_2,
    );
    let d = at(1, &m, &[(1, 255), (4, 255), (5, 15)]);
    assert_close3(d.head.rgb, [0.0, 0.0, 1.0], "the mixed blue");
}

#[test]
fn vis_16_the_wheel_with_colours_goes_before_its_fine_and_rotation_channels() {
    let m = mode_with(
        4,
        &format!(
            r#"{DIMMER},{{"name":"Color Wheel Rotation","group":"C","kind":"Ltp","channel":2}},
               {{"name":"Color Wheel Fine","group":"C","kind":"Ltp","channel":3}},{}"#,
            red_slots("Color Wheel", "C", 4)
        ),
        "",
    );
    let d = at(1, &m, &[(1, 255), (4, 15)]);
    assert_close3(d.head.rgb, RED, "the wheel itself");
}

#[test]
fn vis_16_a_wheel_lights_only_a_fixture_without_any_intensity() {
    let wheel = red_slots("Color", "C", 1);
    let i = |m: &Mode| at(1, m, &[(1, 15)]).head.i;
    assert_eq!(i(&mode_with(1, &wheel, "")), 1.0, "colour only");
    let with = |name: &str| {
        mode_with(
            2,
            &format!(r#"{wheel},{{"name":"{name}","group":"I","kind":"Htp","channel":2}}"#),
            "",
        )
    };
    for shutter in ["Shutter", "Strobe", "Shutter, strobe"] {
        assert_eq!(i(&with(shutter)), 1.0, "{shutter} is no intensity");
    }
    // A dimmer the decoder does not read must not leave the lamp burning at full.
    for dimmer in ["Master dimmer", "Dimmer/Strobe", "LED Intensity"] {
        assert_eq!(i(&with(dimmer)), 0.0, "{dimmer}");
    }
}

// FIX-101: a dimmer and a shutter under another name than "Dimmer", "Strobe" and "Shutter".

/// A group I channel with slots `(name, from, to)`.
fn i_channel(name: &str, kind: &str, ch: u16, slots: &[(&str, u8, u8)]) -> String {
    let slots: Vec<String> = (slots.iter())
        .map(|(n, from, to)| format!(r#"{{"name":"{n}","from":{from},"to":{to}}}"#))
        .collect();
    format!(
        r#"{{"name":"{name}","group":"I","kind":"{kind}","channel":{ch},"slots":[{}]}}"#,
        slots.join(",")
    )
}

#[test]
fn vis_16_a_dimmer_is_known_by_its_name_when_none_is_called_dimmer() {
    for name in [
        "Master Dimmer",
        "Master dimmer",
        "Master dimmer 2",
        "Dimmer Intensity",
        "Intensity",
        "Brightness",
        "Luminance",
        "Lightness",
        "Value",
        "Value (dimmer)",
        "Total dimming",
        "Global Dimmer",
        "Virtual Dimmer",
        "LED Dimmer",
        "Dimmer/Strobe",
        "Dimmer, strobe, reset",
        "Dimmer / Stopper / Strobe",
    ] {
        let m = mode_with(1, &i_channel(name, "Ltp", 1, &[]), "");
        for (b, i) in [(0, 0.0), (51, 0.2), (255, 1.0)] {
            let d = at(1, &m, &[(1, b)]);
            assert!(close(d.head.i, i), "{name} at {b}: {}", d.head.i);
            assert_eq!(d.head.shutter, Shutter::Open, "{name} at {b}");
        }
    }
}

#[test]
fn vis_16_what_is_not_the_fixtures_dimmer_does_not_light_it() {
    for name in [
        "Dimmer Fine",
        "Dimmer Curves",
        "Dimmer Mode",
        "Dimmer Speed",
        "Dimmer Fade",
        "Dimmer effect",
        "Master Dimmer/Speed/Sensitivity",
        "Color Preset Dimmer",
        "Background Dimmer",
        "Derby Dimmer",
        "Pixel 1 Red Intensity",
        "Hue",
        "Haze Output",
    ] {
        let m = mode_with(1, &i_channel(name, "Ltp", 1, &[]), "");
        assert_eq!(at(1, &m, &[(1, 255)]).head.i, 0.0, "{name}");
    }
    let m = mode_with(
        1,
        r#"{"name":"Master Dimmer","group":"S","kind":"Ltp","channel":1}"#,
        "",
    );
    assert_eq!(at(1, &m, &[(1, 255)]).head.i, 0.0, "not in group I");
    let fog = [("No fog", 0, 12), ("Fog at variable density", 13, 255)];
    let m = mode_with(1, &i_channel("Intensity", "Ltp", 1, &fog), "");
    assert_eq!(at(1, &m, &[(1, 255)]).head.i, 0.0, "a fog machine");
}

#[test]
fn vis_16_the_dimmer_then_the_whole_fixtures_then_the_brightest_part() {
    let mode_of = |channels: &[(&str, &str)]| {
        let c: Vec<_> = (channels.iter().zip(1..))
            .map(|((name, kind), ch)| i_channel(name, kind, ch, &[]))
            .collect();
        mode_with(channels.len() as u16, &c.join(","), "")
    };
    let i = |m: &Mode| at(1, m, &[(1, 51), (2, 102)]).head.i;
    // "Dimmer" itself, wherever it stands.
    assert!(close(
        i(&mode_of(&[("Master Dimmer", "Ltp"), ("Dimmer", "Htp")])),
        0.4
    ));
    // The whole fixture's goes before a part's.
    assert!(close(
        i(&mode_of(&[("Master Dimmer", "Htp"), ("Dimmer 1", "Htp")])),
        0.2
    ));
    assert!(close(
        i(&mode_of(&[
            ("Background Dimmer", "Htp"),
            ("Intensity", "Ltp")
        ])),
        0.4
    ));
    // Only parts: a channel that is HTP is a dimmer whatever its name; the brightest counts.
    for names in [
        ["Dimmer 1", "Dimmer 2"],
        ["Channel 1", "Channel 2"],
        ["Spot: Dimmer", "Wash: Dimmer"],
    ] {
        let m = mode_of(&names.map(|n| (n, "Htp")));
        assert!(close(i(&m), 0.4), "{names:?}");
        assert!(
            close(at(1, &m, &[(1, 255)]).head.i, 1.0),
            "{names:?}, the first"
        );
    }
}

#[test]
fn vis_16_a_dimmer_with_a_strobe_range_dims_in_its_own_range() {
    let check = |name: &str, slots: &[(&str, u8, u8)], want: &[(u8, f32)]| {
        let m = mode_with(1, &i_channel(name, "Ltp", 1, slots), "");
        for &(b, i) in want {
            let d = at(1, &m, &[(1, b)]);
            assert!(close(d.head.i, i), "{slots:?} at {b}: {}", d.head.i);
        }
        m
    };
    let up = [
        ("Closed", 0, 7),
        ("Dimmer 0 to 100%", 8, 108),
        ("Strobe slow to fast", 109, 239),
        ("Open", 240, 255),
    ];
    let want = [
        (0, 0.0),
        (8, 0.0),
        (58, 0.5),
        (108, 1.0),
        (150, 1.0),
        (255, 1.0),
    ];
    let m = check("Dimmer/Strobe", &up, &want);
    let shutter = |b| at(1, &m, &[(1, b)]).head.shutter;
    assert_eq!(shutter(0), Shutter::Closed);
    assert_eq!(shutter(58), Shutter::Open);
    assert!(close(hz(shutter(109)), 1.0) && close(hz(shutter(239)), 20.0));
    assert_eq!(shutter(255), Shutter::Open);
    // Full at the start of its range.
    for down in ["100 to 0 %", "100-0%", "Dimmer (100% - 0%)", "100% -> 0%"] {
        let down = [
            ("Closed", 0, 7),
            (down, 8, 108),
            ("Strobe speed (slow -> fast)", 109, 239),
            ("Open", 240, 255),
        ];
        check(
            "Dimmer/strobe",
            &down,
            &[(0, 0.0), (8, 1.0), (58, 0.5), (108, 0.0), (255, 1.0)],
        );
    }
    let off = [
        ("off", 0, 9),
        ("dimming", 10, 110),
        ("strobe flash", 111, 240),
        ("Master dimmer 100%", 241, 255),
    ];
    check(
        "Shutter / Dimmer",
        &off,
        &[(5, 0.0), (60, 0.5), (200, 1.0), (241, 1.0)],
    );
    // One range for both, as the BeamZ MHL108 has it: it dims, it does not flash at full.
    let one = [("Close", 0, 10), ("Dimmer & Strobe", 11, 255)];
    let m = check("Dimmer & Strobe", &one, &[(0, 0.0), (255, 1.0)]);
    assert_eq!(at(1, &m, &[(1, 255)]).head.shutter, Shutter::Open);
    // No strobe among the ranges: the whole channel dims.
    let plain = [("No function", 0, 9), ("Master dimmer (0 - 100%)", 10, 255)];
    check("Master Dimmer", &plain, &[(0, 0.0), (51, 0.2), (255, 1.0)]);
    let flash = [("Blackout", 0, 5), ("Flash intensity", 6, 255)];
    check("Intensity", &flash, &[(0, 0.0), (51, 0.2), (255, 1.0)]);
}

#[test]
fn vis_16_a_virtual_dimmer_stays_at_intensity_1_beside_another_dimmer() {
    let m = mode_with(
        4,
        &i_channel("Master Dimmer", "Ltp", 1, &[]),
        &format!(r#"{RGB_2},"virtual_dimmer":true"#),
    );
    assert_eq!(at(1, &m, &[(2, 255)]).head.i, 1.0);
}

#[test]
fn vis_16_a_cells_dimmer_and_shutter_are_known_by_name_too() {
    let slots = [
        ("Blackout", 0, 9),
        ("Dimmer 0-100%", 10, 110),
        ("Strobe slow to fast", 111, 255),
    ];
    let cells = format!(
        r#""cells":[{{"attributes":[{}]}},{{"attributes":[{}]}}]"#,
        i_channel("Dimmer/Strobe 1", "Ltp", 2, &slots),
        i_channel("LED 2 Intensity", "Ltp", 3, &[])
    );
    let m = mode_with(3, &i_channel("Master Dimmer", "Ltp", 1, &[]), &cells);
    let d = at(1, &m, &[(1, 255), (2, 60), (3, 51)]);
    assert!(close(d.cells[0].i, 0.5) && close(d.cells[1].i, 0.2));
    let d = at(1, &m, &[(1, 51), (2, 0), (3, 255)]);
    assert_eq!(d.cells[0].shutter, Shutter::Closed);
    assert_eq!(d.cells[1].shutter, Shutter::Open);
    assert!(close(d.cells[1].i, 0.2), "under the fixture's master");
}

/// Two cells under a "Dimmer" on channel 1, each with one group I channel (2 and 3).
fn two_cells(first: &str, second: &str) -> Mode {
    let cells = format!(
        r#""cells":[{{"attributes":[{}]}},{{"attributes":[{}]}}]"#,
        i_channel(first, "Ltp", 2, &[]),
        i_channel(second, "Ltp", 3, &[])
    );
    mode_with(3, DIMMER, &cells)
}

#[test]
fn vis_16_a_cells_level_may_name_the_part_it_is_of() {
    // FIX-110: the names of the QLC+ set's cells.
    for (first, second) in [
        ("Group A Value", "Group B Value"),
        ("Pixel 1 Global Intensity", "Pixel 2 Global Intensity"),
        ("Block 1 Dimmer", "Block 2 Dimmer"),
        ("LED 1 Intensity", "LED 7 (Center) Intensity"),
        (
            "Dimmer intensity (Left COB LED)",
            "Dimmer intensity (Right COB LED)",
        ),
        ("Head 1 Dimmer", "Head 2 Dimmer"),
    ] {
        let m = two_cells(first, second);
        let d = at(1, &m, &[(1, 255), (2, 0), (3, 51)]);
        assert_eq!(d.cells[0].i, 0.0, "{first} at 0 is dark");
        assert!(close(d.cells[1].i, 0.2), "{second}: {}", d.cells[1].i);
        assert_eq!(d.head.i, 1.0, "{first}: the fixture's own stays");
        let d = at(1, &m, &[(1, 51), (2, 255), (3, 255)]);
        assert!(close(d.cells[0].i, 0.2), "{first} under the master");
    }
}

#[test]
fn vis_16_what_is_not_a_cells_level_leaves_it_under_the_fixtures_dimmer() {
    // FIX-110: one colour of a cell (Eurolite PIX-16, Talent BL252A), or another setting.
    for name in [
        "Pixel 1 Red Intensity",
        "R1/R2/R3/R4 Dimmer",
        "B1/B5/B9/B13 Dimmer",
        "Group A Hue",
        "Group A Dimmer Curve",
        "Pixel 1 Dimmer Speed",
    ] {
        let d = at(1, &two_cells(name, name), &[(1, 255)]);
        assert_eq!((d.cells[0].i, d.cells[1].i), (1.0, 1.0), "{name}");
    }
}

#[test]
fn vis_16_a_parts_level_is_not_the_fixtures_outside_a_cell() {
    // FIX-110: a part's name counts inside a cell only.
    for name in [
        "Group A Value",
        "Pixel 1 Global Intensity",
        "Block 1 Dimmer",
        "Head 1 Dimmer",
        "Left Dimmer",
        "Background Dimmer",
    ] {
        let m = mode_with(1, &i_channel(name, "Ltp", 1, &[]), "");
        assert_eq!(at(1, &m, &[(1, 255)]).head.i, 0.0, "{name}");
    }
}

#[test]
fn vis_16_cells_take_their_own_wheel_else_the_fixtures() {
    let cell = |dimmer: u16, atts: &str| {
        format!(
            r#"{{"attributes":[{{"name":"Dimmer","group":"I","kind":"Htp","channel":{dimmer}}}{atts}]}}"#
        )
    };
    let m = mode_with(
        4,
        &red_slots("Color Wheel", "C", 1),
        &format!(
            r#""cells":[{},{}]"#,
            cell(2, ""),
            cell(
                4,
                &format!(",{}", red_slots("Right head colour wheel", "C", 3))
            )
        ),
    );
    let rgb =
        |set: &[(u16, u8)]| -> Vec<_> { at(1, &m, set).cells.iter().map(|c| c.rgb).collect() };
    let d = rgb(&[(1, 15), (2, 255)]);
    assert_close3(d[0], RED, "the fixture's wheel");
    assert_close3(d[1], WARM_WHITE, "its own wheel, open");
    let d = rgb(&[(2, 255), (3, 15)]);
    assert_close3(d[0], WARM_WHITE, "the fixture's wheel, open");
    assert_close3(d[1], RED, "its own wheel");
}

#[test]
fn vis_16_a_qlcplus_file_with_a_color_wheel_colours_the_beam() {
    let xml = r##"<FixtureDefinition><Manufacturer>T</Manufacturer><Model>Spot</Model><Type>Moving Head</Type>
        <Channel Name="Dimmer" Preset="IntensityMasterDimmer"/>
        <Channel Name="Color Wheel 1"><Group Byte="0">Colour</Group>
            <Capability Min="0" Max="9">Open</Capability>
            <Capability Min="10" Max="255" Preset="ColorMacro" Res1="#ff0000">Red</Capability></Channel>
        <Mode Name="m"><Channel Number="0">Dimmer</Channel><Channel Number="1">Color Wheel 1</Channel></Mode>
        </FixtureDefinition>"##;
    let m = cmdmx_core::library::qlcplus::import(xml, "test:t")
        .unwrap()
        .profile
        .modes
        .remove(0);
    let d = at(1, &m, &[(1, 255), (2, 15)]);
    assert_close3(d.head.rgb, RED, "red");
}

#[test]
fn vis_16_cells_decode_per_cell_under_the_fixtures_dimmer() {
    // A master Dimmer on 1; cell 1 RGB on 2..4 without a dimmer; cell 2 RGB on 5..7 with its own Dimmer on 8.
    let m = mode(&format!(
        r#"{{"manufacturer":"T","model":"T","modes":[{{"name":"m","footprint":8,"attributes":[{DIMMER}],"cells":[
            {{"colour":{{"system":"RGB","components":[{{"channel":2}},{{"channel":3}},{{"channel":4}}]}}}},
            {{"colour":{{"system":"RGB","components":[{{"channel":5}},{{"channel":6}},{{"channel":7}}]}},
              "attributes":[{{"name":"Dimmer","group":"I","kind":"Htp","channel":8}}]}}]}}]}}"#
    ));
    let d = at(1, &m, &[(1, 128), (2, 255), (7, 255), (8, 51)]);
    assert_eq!(d.cells.len(), 2);
    assert!(close(d.cells[0].i, 128.0 / 255.0), "{}", d.cells[0].i);
    assert_close3(d.cells[0].rgb, [1.0, 0.0, 0.0], "cell 1");
    assert!(close(d.cells[1].i, 0.2 * 128.0 / 255.0), "{}", d.cells[1].i);
    assert_close3(d.cells[1].rgb, [0.0, 0.0, 1.0], "cell 2");
}

#[test]
fn vis_16_a_footprint_past_the_end_of_the_line_reads_zero_and_never_panics() {
    let m = mode_with(4, DIMMER, RGB_2);
    let d = decode(&m, 511, &line(&[(511, 255), (512, 255)]));
    assert!(close(d.head.i, 1.0));
    assert_close3(d.head.rgb, [1.0, 0.0, 0.0], "past 512 is 0");
    let d = decode(&m, 1, &[]);
    assert!(close(d.head.i, 0.0), "an empty line is dark");
}

// VIS-17: pan and tilt.

#[test]
fn vis_17_pan_and_tilt_from_the_modes_ranges_16_bit() {
    let m = mode_with(
        3,
        r#"{"name":"Pan","group":"P","kind":"Ltp","channel":1,"fine_channel":2},
           {"name":"Tilt","group":"P","kind":"Ltp","channel":3}"#,
        r#""pan_degrees":540,"tilt_degrees":180"#,
    );
    let d = at(1, &m, &[(1, 0xFF), (2, 0xFF), (3, 0)]);
    assert!(close(d.head.pan, 270.0), "{}", d.head.pan);
    assert!(close(d.head.tilt, -90.0), "{}", d.head.tilt);
    let d = at(1, &m, &[(1, 0x80), (2, 0x00), (3, 255)]);
    assert!(
        (d.head.pan - (32768.0 / 65535.0 - 0.5) * 540.0).abs() < 1e-3,
        "{}",
        d.head.pan
    );
    assert!(close(d.head.tilt, 90.0));
}

#[test]
fn vis_17_without_ranges_pan_is_540_and_tilt_270() {
    let m = mode_with(
        2,
        r#"{"name":"Pan","group":"P","kind":"Ltp","channel":1},
           {"name":"Tilt","group":"P","kind":"Ltp","channel":2}"#,
        "",
    );
    let d = at(1, &m, &[(1, 0), (2, 255)]);
    assert!(close(d.head.pan, -270.0), "{}", d.head.pan);
    assert!(close(d.head.tilt, 135.0), "{}", d.head.tilt);
    let d = at(1, &mode_with(1, DIMMER, ""), &[(1, 255)]);
    assert_eq!((d.head.pan, d.head.tilt), (0.0, 0.0), "no Pan, no Tilt: 0");
}

#[test]
fn vis_17_at_pan_0_tilt_0_the_head_points_along_the_rest_aim() {
    assert_close3(aim(0.0, 0.0, 0.0, 0.0, 0.0), [0.0, 0.0, -1.0], "hung");
    assert_close3(
        aim(30.0, 45.0, 10.0, 0.0, 0.0),
        orient(30.0, 45.0, 10.0, [0.0, 0.0, -1.0]),
        "any orientation",
    );
}

#[test]
fn vis_17_a_hung_mover_at_pan_0_tilt_90_aims_at_the_back_of_the_stage() {
    assert_close3(aim(0.0, 0.0, 0.0, 0.0, 90.0), [0.0, 1.0, 0.0], "back");
}

#[test]
fn vis_17_a_hung_mover_at_pan_90_tilt_90_aims_at_the_audiences_right() {
    assert_close3(aim(0.0, 0.0, 0.0, 90.0, 90.0), [1.0, 0.0, 0.0], "right");
}

#[test]
fn vis_17_a_mover_standing_on_the_floor_points_up_and_tilts_to_its_front() {
    // Standing: the place's tilt is 180, so its front faces the audience.
    assert_close3(aim(0.0, 180.0, 0.0, 0.0, 0.0), [0.0, 0.0, 1.0], "up");
    assert_close3(
        aim(0.0, 180.0, 0.0, 0.0, 90.0),
        [0.0, -1.0, 0.0],
        "to the audience",
    );
    assert_close3(aim(0.0, 180.0, 0.0, 90.0, 90.0), [1.0, 0.0, 0.0], "panned");
}

// VIS-18: orientation (PLN-33's examples).

const S: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[test]
fn vis_18_rot_0_tilt_45_aims_down_and_to_the_back() {
    assert_close3(
        aim(0.0, 45.0, 0.0, 0.0, 0.0),
        [0.0, S, -S],
        "front-truss par",
    );
}

#[test]
fn vis_18_rot_180_tilt_45_aims_down_and_to_the_audience() {
    assert_close3(
        aim(180.0, 45.0, 0.0, 0.0, 0.0),
        [0.0, -S, -S],
        "back-truss par",
    );
}

#[test]
fn vis_18_tilt_180_points_straight_up() {
    assert_close3(aim(0.0, 180.0, 0.0, 0.0, 0.0), [0.0, 0.0, 1.0], "standing");
}

#[test]
fn vis_18_roll_90_points_to_the_audiences_right_and_stands_the_cells_upright() {
    assert_close3(aim(0.0, 0.0, 90.0, 0.0, 0.0), [1.0, 0.0, 0.0], "roll 90");
    let axis = orient(0.0, 0.0, 90.0, [1.0, 0.0, 0.0]);
    assert!(
        close(axis[2].abs(), 1.0),
        "the cell axis is vertical: {axis:?}"
    );
}

#[test]
fn vis_18_rot_turns_clockwise_seen_from_above_as_vis_08() {
    assert_close3(
        orient(90.0, 0.0, 0.0, [1.0, 0.0, 0.0]),
        [0.0, -1.0, 0.0],
        "rot 90",
    );
}

// VIS-19: zoom.

const ZOOM: &str = r#"{"name":"Zoom","group":"B","kind":"Ltp","channel":2}"#;

#[test]
fn vis_19_zoom_runs_linearly_from_the_first_to_the_second_angle() {
    let m = mode_with(2, &format!("{DIMMER},{ZOOM}"), r#""zoom_degrees":[8,55]"#);
    assert!(close(at(1, &m, &[(2, 0)]).head.zoom, 8.0));
    assert!(close(at(1, &m, &[(2, 255)]).head.zoom, 55.0));
    let half = at(1, &m, &[(2, 51)]).head.zoom;
    assert!(close(half, 8.0 + 47.0 * 0.2), "{half}");
}

#[test]
fn vis_19_the_profiles_order_says_which_way() {
    let m = mode_with(2, &format!("{DIMMER},{ZOOM}"), r#""zoom_degrees":[55,8]"#);
    assert!(close(at(1, &m, &[(2, 0)]).head.zoom, 55.0));
    assert!(close(at(1, &m, &[(2, 255)]).head.zoom, 8.0));
}

#[test]
fn vis_19_without_zoom_degrees_or_without_zoom_the_kinds_angle() {
    let no_degrees = mode_with(2, &format!("{DIMMER},{ZOOM}"), "");
    assert!(close(
        at(1, &no_degrees, &[(2, 255)]).head.zoom,
        Kind::Other.beam_angle()
    ));
    let no_zoom = mode_with(4, DIMMER, &format!(r#"{RGB_2},"zoom_degrees":[8,55]"#));
    assert!(close(
        at(1, &no_zoom, &[]).head.zoom,
        Kind::Wash.beam_angle()
    ));
    let mover = mode_with(
        3,
        r#"{"name":"Pan","group":"P","kind":"Ltp","channel":1},
           {"name":"Tilt","group":"P","kind":"Ltp","channel":2},
           {"name":"Zoom","group":"B","kind":"Ltp","channel":3}"#,
        "",
    );
    assert!(close(
        at(1, &mover, &[]).head.zoom,
        Kind::Mover.beam_angle()
    ));
}

// VIS-20: shutter and strobe.

fn strobe_mode() -> Mode {
    mode_with(
        2,
        &format!(
            r#"{DIMMER},{{"name":"Strobe","group":"I","kind":"Ltp","channel":2,"slots":[
                {{"name":"Shutter closed","from":0,"to":9}},
                {{"name":"Shutter open","from":10,"to":19}},
                {{"name":"Strobe slow to fast","from":20,"to":210}},
                {{"name":"Pulse","from":211,"to":229}},
                {{"name":"Random strobe","from":230,"to":249}},
                {{"name":"Blackout","from":250,"to":255}}]}}"#
        ),
        "",
    )
}

fn hz(s: Shutter) -> f32 {
    match s {
        Shutter::Strobe(hz) => hz,
        other => panic!("not a strobe: {other:?}"),
    }
}

#[test]
fn vis_20_an_open_slot_shines_at_any_time() {
    let d = at(1, &strobe_mode(), &[(1, 255), (2, 15)]);
    assert_eq!(d.head.shutter, Shutter::Open);
    for t in [0.0, 0.1, 0.37, 12.5] {
        assert!(d.head.shutter.lit(t));
        assert_close3(d.head.light(t), WARM_WHITE, "open");
    }
}

#[test]
fn vis_20_closed_and_blackout_are_dark() {
    for b in [5, 252] {
        let d = at(1, &strobe_mode(), &[(1, 255), (2, b)]);
        assert_eq!(d.head.shutter, Shutter::Closed, "byte {b}");
        assert!(!d.head.shutter.lit(0.0));
        assert_close3(d.head.light(0.0), [0.0; 3], "closed");
    }
}

#[test]
fn vis_20_a_strobe_slot_runs_from_1_hz_at_its_start_to_20_hz_at_its_end() {
    let m = strobe_mode();
    assert!(close(hz(at(1, &m, &[(2, 20)]).head.shutter), 1.0));
    assert!(close(hz(at(1, &m, &[(2, 210)]).head.shutter), 20.0));
    assert!(close(hz(at(1, &m, &[(2, 211)]).head.shutter), 1.0), "pulse");
    assert!(
        close(hz(at(1, &m, &[(2, 249)]).head.shutter), 20.0),
        "random"
    );
}

#[test]
fn vis_20_at_5_hz_a_third_of_each_period_is_lit() {
    let d = at(1, &strobe_mode(), &[(1, 255), (2, 60)]);
    assert!(close(hz(d.head.shutter), 5.0));
    for (t, lit) in [
        (0.0, true),
        (0.05, true),
        (0.07, false),
        (0.1, false),
        (0.19, false),
        (0.21, true),
        (1.0 + 0.03, true),
        (1.0 + 0.15, false),
    ] {
        assert_eq!(d.head.shutter.lit(t), lit, "t = {t}");
    }
    assert_close3(d.head.light(0.1), [0.0; 3], "dark between flashes");
}

#[test]
fn vis_20_without_slots_0_is_open_and_the_rest_flashes_from_1_to_20_hz() {
    let m = mode_with(
        2,
        &format!(r#"{DIMMER},{{"name":"Strobe","group":"I","kind":"Ltp","channel":2}}"#),
        "",
    );
    assert_eq!(at(1, &m, &[(2, 0)]).head.shutter, Shutter::Open);
    assert!(close(hz(at(1, &m, &[(2, 1)]).head.shutter), 1.0));
    assert!(close(hz(at(1, &m, &[(2, 255)]).head.shutter), 20.0));
    assert_eq!(
        at(1, &mode_with(1, DIMMER, ""), &[]).head.shutter,
        Shutter::Open,
        "no Strobe at all"
    );
}

#[test]
fn vis_20_shutter_counts_as_strobe_when_the_mode_has_no_strobe() {
    let shutter = r#"{"name":"Shutter","group":"I","kind":"Ltp","channel":2}"#;
    let m = mode_with(2, &format!("{DIMMER},{shutter}"), "");
    assert_eq!(at(1, &m, &[(2, 0)]).head.shutter, Shutter::Open);
    assert!(close(hz(at(1, &m, &[(2, 255)]).head.shutter), 20.0));

    // With both, Strobe is read and Shutter left alone.
    let both = mode_with(
        3,
        &format!(r#"{DIMMER},{shutter},{{"name":"Strobe","group":"I","kind":"Ltp","channel":3}}"#),
        "",
    );
    assert_eq!(
        at(1, &both, &[(2, 255), (3, 0)]).head.shutter,
        Shutter::Open
    );
    assert!(close(
        hz(at(1, &both, &[(2, 0), (3, 255)]).head.shutter),
        20.0
    ));
}

/// The shutter of a lamp at full whose only shutter is `name` with `slots`, at byte `b`.
fn shutter_at(name: &str, slots: &[(&str, u8, u8)], b: u8) -> Shutter {
    let m = mode_with(
        2,
        &format!("{DIMMER},{}", i_channel(name, "Ltp", 2, slots)),
        "",
    );
    at(1, &m, &[(1, 255), (2, b)]).head.shutter
}

#[test]
fn vis_20_a_shutter_is_known_by_its_name_when_none_is_called_strobe_or_shutter() {
    // FIX-101.
    let slots = [
        ("Shutter closed", 0, 31),
        ("Shutter open", 32, 63),
        ("Strobe effect slow to fast", 64, 95),
        ("No function (shutter open)", 96, 127),
        ("Slow open - fast close", 128, 159),
        ("Random strobe", 160, 191),
        ("Open", 192, 255),
    ];
    for name in [
        "Shutter, strobe",
        "Shutter/Strobe",
        "Shutter & Strobe",
        "Shuter/Strobe",
        "Shutter, strobe, reset, lamp",
        "Shutter, Strobe, Reset, Lamp On/Off",
        "Strobe / Virtual Shutter",
        "Electronic Shutter Effect",
        "Master - Shutter/Strobe",
        "Strobing",
        "Strobe effect",
        "Strobe functions",
        "Strobe Rate",
        "LED Strobe",
        "Stop / Strobe",
        "Stroboscope",
        "Shutter/Strobe 1",
        // FIX-127.
        "Shutter / Shaking",
        "Shutter/Strobe (Dimmer Must be Open)",
        "Strobe/Blackout",
        "Strobe 3CH Mode 1",
        "Strobe_8ch",
    ] {
        let s = |b| shutter_at(name, &slots, b);
        assert_eq!(s(0), Shutter::Closed, "{name}");
        for b in [40, 100, 255] {
            assert_eq!(s(b), Shutter::Open, "{name} at {b}");
        }
        assert!(close(hz(s(64)), 1.0) && close(hz(s(95)), 20.0), "{name}");
        assert!(matches!(s(130), Shutter::Strobe(_)), "{name}, a pulse");
        assert!(matches!(s(170), Shutter::Strobe(_)), "{name}, random");
    }
    // Without slots as VIS-20: 0 is open, the rest flashes.
    assert_eq!(shutter_at("Strobe speed", &[], 0), Shutter::Open);
    assert!(close(hz(shutter_at("Strobe speed", &[], 255)), 20.0));
}

#[test]
fn vis_20_at_rest_such_a_shutter_is_open_or_closed_as_its_range_says() {
    let fast = ("Slow -> fast", 10, 255);
    for rest in [
        "No strobe",
        "No function",
        "No strobing",
        "Strobe open",
        "Strobe off",
        "Full brightness, no strobe effect",
        "Slow~fast/No function",
        "Off",
        "Lamp off",
    ] {
        let s = shutter_at("Strobing", &[(rest, 0, 9), fast], 5);
        assert_eq!(s, Shutter::Open, "{rest}");
    }
    for rest in ["Strobe closed", "Blackout", "Black-out", "Close"] {
        let s = shutter_at("Strobing", &[(rest, 0, 9), fast], 5);
        assert_eq!(s, Shutter::Closed, "{rest}");
    }
    // Every range flashes by its name: at rest is the first.
    let all = [
        ("Strobe effect", 0, 9),
        ("Strobe, speed increasing", 10, 255),
    ];
    assert_eq!(shutter_at("Stroboscope", &all, 5), Shutter::Open);
    assert!(close(hz(shutter_at("Stroboscope", &all, 255)), 20.0));
    // "Off" is dark where another range says the lamp is on.
    for (off, on) in [
        ("Off", "Open"),
        ("LED off", "LED on"),
        ("Light Off", "Light On"),
    ] {
        let slots = [
            (off, 0, 9),
            ("Strobe slow to fast", 10, 200),
            (on, 201, 255),
        ];
        assert_eq!(
            shutter_at("Shutter/Strobe", &slots, 5),
            Shutter::Closed,
            "{off}"
        );
        assert_eq!(
            shutter_at("Shutter/Strobe", &slots, 230),
            Shutter::Open,
            "{on}"
        );
    }
}

#[test]
fn vis_20_the_shutter_of_a_part_does_not_close_the_lamp() {
    let closed = [("Blackout", 0, 9), ("Strobe slow to fast", 10, 255)];
    for name in [
        "Laser Strobe",
        "Derby Strobe",
        "Background Strobe",
        "Aura strobe/shutter effect",
        "Strobe Duration",
        "Strobe Program",
        "Iris",
    ] {
        assert_eq!(shutter_at(name, &closed, 5), Shutter::Open, "{name}");
        assert_eq!(shutter_at(name, &closed, 99), Shutter::Open, "{name}");
    }
    let mode_of = |one: &str, two: &str| {
        let (a, b) = (
            i_channel(one, "Ltp", 2, &closed),
            i_channel(two, "Ltp", 3, &closed),
        );
        mode_with(3, &format!("{DIMMER},{a},{b}"), "")
    };
    // Two numbered ones are two heads' own; "Strobe" itself goes before any other name.
    let two = mode_of("Shutter 1", "Shutter 2");
    assert_eq!(at(1, &two, &[(1, 255)]).head.shutter, Shutter::Open);
    let both = mode_of("Shutter, strobe", "Strobe");
    assert!(matches!(
        at(1, &both, &[(1, 255), (3, 99)]).head.shutter,
        Shutter::Strobe(_)
    ));
    // A dimmer's strobe range gives way to a shutter of its own.
    let combined = mode_of("Dimmer/Strobe", "Shutter, strobe");
    assert_eq!(
        at(1, &combined, &[(1, 255), (2, 99)]).head.shutter,
        Shutter::Closed
    );
}

/// One cell under a "Dimmer" on channel 1: its group I channels from 2 on, then its others (S).
fn one_cell(shutters: &[&str], others: &[&str]) -> Mode {
    let closed = [("Blackout", 0, 9), ("Strobe slow to fast", 10, 255)];
    let mut atts: Vec<String> = (shutters.iter().zip(2..))
        .map(|(n, ch)| i_channel(n, "Ltp", ch, &closed))
        .collect();
    let next = 2 + shutters.len() as u16;
    atts.extend(
        (others.iter().zip(next..))
            .map(|(n, ch)| format!(r#"{{"name":"{n}","group":"S","kind":"Ltp","channel":{ch}}}"#)),
    );
    let cells = format!(r#""cells":[{{"attributes":[{}]}}]"#, atts.join(","));
    mode_with(next + others.len() as u16, DIMMER, &cells)
}

#[test]
fn vis_20_a_cells_shutter_may_name_the_part_it_is_of() {
    // FIX-114: the QLC+ set's cells (StrobeX, Contest Evora, Cameo Multi FX Bar, MAC Aura XIP,
    // i-Pix BB4, Robe Tetra, Eurolite Twin Scan Bar): the part's own words, or words its other
    // channels carry too.
    for (name, others) in [
        ("Block 4 Strobe", &[][..]),
        ("Left head Shutter and Strobe", &[][..]),
        ("Strobe cell 1", &[][..]),
        ("Derby 2 Strobe", &["Derby 2 Rotate"][..]),
        (
            "Aura Strobe / Shutter",
            &["Aura CTC", "Aura Color Wheel"][..],
        ),
        (
            "Background - Shutter/Strobe",
            &["Background - Virtual colour wheel", "White"][..],
        ),
        (
            "Strobe effects [Scanner 1]",
            &["Scanner color wheel [Scanner 1]"][..],
        ),
    ] {
        let m = one_cell(&[name], others);
        let d = at(1, &m, &[(1, 255), (2, 5)]);
        assert_eq!(d.cells[0].shutter, Shutter::Closed, "{name} at 5");
        assert_eq!(d.head.shutter, Shutter::Open, "{name}: not the fixture's");
        let d = at(1, &m, &[(1, 255), (2, 99)]);
        assert!(matches!(d.cells[0].shutter, Shutter::Strobe(_)), "{name}");
    }
}

#[test]
fn vis_20_a_strobe_of_one_colour_or_a_program_is_no_cells_shutter() {
    // FIX-114: Event Lighting StrobeX RGB, Cameo Multi FX Bar's lasers, Chauvet Swarm 4 FX.
    for (shutters, others) in [
        (
            &[
                "Strobe Rate for Red 4",
                "Strobe Rate for Green 4",
                "Strobe Rate for Blue 4",
            ][..],
            &[][..],
        ),
        (
            &["Laser Red Strobe", "Laser Green Strobe"][..],
            &["Laser Rotation"][..],
        ),
        (&["Strobe Program"][..], &["Strobe Program Speed"][..]),
    ] {
        let m = one_cell(shutters, others);
        let all: Vec<(u16, u8)> = (2..2 + shutters.len() as u16).map(|c| (c, 5)).collect();
        let d = at(1, &m, &[&[(1, 255)][..], &all].concat());
        assert_eq!(d.cells[0].shutter, Shutter::Open, "{shutters:?}");
    }
    // The cell's own rate beside its program is its shutter.
    let m = one_cell(
        &["Strobe Program", "Strobe Rate"],
        &["Strobe Program Speed"],
    );
    let rate = at(1, &m, &[(1, 255), (2, 5), (3, 99)]).cells[0].shutter;
    assert!(matches!(rate, Shutter::Strobe(_)), "{rate:?}");
    let rate = at(1, &m, &[(1, 255), (2, 99), (3, 5)]).cells[0].shutter;
    assert_eq!(rate, Shutter::Closed);
}

#[test]
fn vis_20_strobe_and_shutter_themselves_read_their_ranges_as_any_other_shutter() {
    // FIX-106: the names as the QLC+ set and GDTF files have them.
    for name in ["Strobe", "Shutter"] {
        let s = |slots: &[(&str, u8, u8)], b| shutter_at(name, slots, b);
        let fast = ("Strobe slow to fast", 10, 255);
        for rest in [
            "No strobe",
            "Strobe open",
            "Strobe off",
            "Strobe off (open)",
            "Strobe effect off",
            "Open (no strobe)",
            "No strobe (open)",
            "Full brightness, no strobe effect",
            "Off",
        ] {
            assert_eq!(s(&[(rest, 0, 9), fast], 5), Shutter::Open, "{name}: {rest}");
        }
        for dark in [
            "Closed",
            "Shutter closed",
            "Blackout",
            "Black-out",
            "No function (shutter close)",
        ] {
            assert_eq!(
                s(&[(dark, 0, 9), fast], 5),
                Shutter::Closed,
                "{name}: {dark}"
            );
        }
        for flash in [
            "Strobe",
            "Slow to fast",
            "1 - 20 Hz",
            "Speed",
            "Random open and close",
            "Random effect from slow to fast with synchronised colours",
            "Slow open - fast close",
            "Fast close, slow open",
            "Pulse closed speed 1 min",
            "Shutter1Strobe 2",
            "Shutter1StrobePulseClose 4",
            "Shutter1StrobePulseOpen 3",
        ] {
            let got = s(&[("Open", 0, 9), (flash, 10, 255)], 255);
            assert!(close(hz(got), 20.0), "{name}: {flash}: {got:?}");
        }
        // "Off" is the strobe's where "on" is the strobe itself, the lamp's where "on" is light.
        let own = [("Off", 0, 0), ("On (Slow-Fast)", 1, 255)];
        assert_eq!(s(&own, 0), Shutter::Open, "{name}");
        assert!(close(hz(s(&own, 255)), 20.0), "{name}");
        let lamp = [("LED off", 0, 31), ("LED on", 32, 63), ("Strobe", 64, 255)];
        assert_eq!(s(&lamp, 5), Shutter::Closed, "{name}");
        assert_eq!(s(&lamp, 40), Shutter::Open, "{name}");
    }
}

#[test]
fn vis_20_a_range_about_another_movement_or_the_lamp_leaves_the_light_on() {
    // FIX-106: each was open before the exact names were read by the rule.
    for open in [
        "Open, slow gobo change",
        "Cycle color - slow to fast",
        "Zone effects+rainbow effects speed control, slow--> fast",
        "Pan / Tilt in black-out",
        "Colours / Gobo in black-out",
        "Shaking slow to fast",
        "Shutter OFF or ON depending on the firmware (see manual)",
        "Fade on/off",
        "Power Off",
        "Lamp OFF (5sec)",
    ] {
        let slots = [("Open", 0, 9), ("Strobe", 10, 99), (open, 100, 255)];
        for name in ["Strobe", "Shutter", "Shutter/Strobe"] {
            assert_eq!(
                shutter_at(name, &slots, 200),
                Shutter::Open,
                "{name}: {open}"
            );
        }
    }
}

#[test]
fn vis_20_one_strobe_range_over_the_whole_channel_flashes_above_0() {
    // FIX-106: a GDTF channel with one named set; as a channel without slots.
    for name in ["Strobe", "Shutter", "Strobe effect"] {
        let s = |b| shutter_at(name, &[("Strobe", 0, 255)], b);
        assert_eq!(s(0), Shutter::Open, "{name}");
        assert!(close(hz(s(255)), 20.0), "{name}");
    }
}

#[test]
fn vis_16_a_shutter_that_dims_is_the_dimmer_of_a_lamp_without_another() {
    // FIX-107: exactly "Shutter" or "Strobe", the ranges as the QLC+ set has them.
    let check = |slots: &[(&str, u8, u8)], want: &[(u8, f32)]| {
        for name in ["Shutter", "Strobe"] {
            let m = mode_with(1, &i_channel(name, "Ltp", 1, slots), "");
            for &(b, i) in want {
                let d = at(1, &m, &[(1, b)]);
                assert!(close(d.head.i, i), "{name} {slots:?} at {b}: {}", d.head.i);
            }
        }
    };
    let control = |dim| {
        [
            ("Shutter closed", 0, 39),
            (dim, 40, 140),
            ("Strobe slow to fast", 141, 243),
            ("Shutter open", 244, 255),
        ]
    };
    for up in [
        "Dimmer",
        "Dimmer control",
        "Dimmer intensity, lamp on",
        "Dimmer [0% > 100%]",
        "Dimmer 0>100%",
        "Open gradually from black to full open (dimming)",
    ] {
        check(
            &control(up),
            &[
                (0, 0.0),
                (40, 0.0),
                (90, 0.5),
                (140, 1.0),
                (200, 1.0),
                (255, 1.0),
            ],
        );
    }
    check(
        &control("Dimmer (100%-1%)"),
        &[(0, 0.0), (40, 1.0), (90, 0.5), (140, 0.0), (255, 1.0)],
    );
    // It still closes and flashes.
    let m = mode_with(1, &i_channel("Shutter", "Ltp", 1, &control("Dimmer")), "");
    assert_eq!(at(1, &m, &[(1, 5)]).head.shutter, Shutter::Closed);
    assert_eq!(at(1, &m, &[(1, 90)]).head.shutter, Shutter::Open);
    assert!(close(hz(at(1, &m, &[(1, 243)]).head.shutter), 20.0));
}

#[test]
fn vis_16_a_shutter_is_no_dimmer_beside_one_or_without_a_dimming_range() {
    // FIX-107. The last two are the owner's open questions on VIS-16: as they were.
    let slots = [
        ("Closed", 0, 9),
        ("Dimmer 0-100%", 10, 110),
        ("Strobe slow to fast", 111, 255),
    ];
    let shutter = i_channel("Shutter", "Ltp", 2, &slots);
    for (name, kind) in [("Dimmer", "Htp"), ("Master Dimmer", "Ltp"), ("Ch1", "Htp")] {
        let m = mode_with(
            2,
            &format!("{shutter},{}", i_channel(name, kind, 1, &[])),
            "",
        );
        let d = at(1, &m, &[(1, 51), (2, 60)]);
        assert!(close(d.head.i, 0.2), "{name}: {}", d.head.i);
    }
    let only = [("No function", 0, 10), ("Strobe 0% to 100 %", 11, 255)];
    for name in ["Shutter", "Strobe"] {
        let m = mode_with(1, &i_channel(name, "Ltp", 1, &only), "");
        for b in [0, 99, 255] {
            assert_eq!(at(1, &m, &[(1, b)]).head.i, 0.0, "{name}: only a shutter");
        }
    }
    let m = mode_with(
        4,
        &i_channel("Shutter", "Ltp", 1, &slots),
        &format!(r#"{RGB_2},"virtual_dimmer":true"#),
    );
    assert_eq!(
        at(1, &m, &[(1, 60), (2, 255)]).head.i,
        1.0,
        "a virtual dimmer"
    );
}

#[test]
fn vis_16_hue_and_saturation_colour_the_beam() {
    // FIX-108: the names as the QLC+ set and GDTF files have them; the level is the dimmer's.
    for (hue, sat, group) in [
        ("Hue", "Saturation", "I"),
        ("Hue (coarse)", "Saturation", "I"),
        ("Hue (colour variations)", "Colour Saturation", "I"),
        ("Color Hue", "Color saturation", "I"),
        ("Group A Hue", "Group A Saturation", "I"),
        ("HSB_Hue", "HSB_Saturation", "C"),
    ] {
        let a = |name: &str, ch: u16| {
            format!(r#"{{"name":"{name}","group":"{group}","kind":"Ltp","channel":{ch}}}"#)
        };
        // A fine channel the importer left on its own is not the hue.
        let m = mode_with(
            4,
            &[
                a("Hue fine", 4),
                a(sat, 2),
                a(hue, 1),
                i_channel("Value", "Ltp", 3, &[]),
            ]
            .join(","),
            "",
        );
        for (h, s, rgb) in [
            (0, 0, [1.0, 1.0, 1.0]),
            (0, 255, [1.0, 0.0, 0.0]),
            (85, 255, [0.0, 1.0, 0.0]),
            (170, 255, [0.0, 0.0, 1.0]),
            (170, 51, [0.8, 0.8, 1.0]),
            (255, 255, [1.0, 0.0, 0.0]),
        ] {
            let d = at(1, &m, &[(1, h), (2, s), (3, 51), (4, 99)]);
            assert_close3(d.head.rgb, rgb, &format!("{hue} {h}, {s}"));
            assert!(close(d.head.i, 0.2), "{hue}: {}", d.head.i);
        }
    }
    let fine = r#"{"name":"Hue","group":"I","kind":"Ltp","channel":2,"fine_channel":3},
                  {"name":"Saturation","group":"I","kind":"Ltp","channel":4}"#;
    let m = mode_with(4, &format!("{DIMMER},{fine}"), "");
    let d = at(1, &m, &[(1, 255), (2, 0x2A), (3, 0xAB), (4, 255)]);
    assert_close3(d.head.rgb, [1.0, 1.0, 0.0], "16 bit, a sixth is yellow");
    let bare = mode_with(4, fine, "");
    assert_eq!(at(1, &bare, &[]).head.i, 1.0, "colour but no intensity");
}

#[test]
fn vis_16_rgb_goes_before_hue_and_saturation_and_a_hue_alone_is_no_colour() {
    // FIX-108: ETC's "Plus 7" modes have both; a Hue without a Saturation shifts a white's tint.
    let hs = r#"{"name":"Hue","group":"I","kind":"Ltp","channel":5},
                {"name":"Saturation","group":"I","kind":"Ltp","channel":6}"#;
    let both = mode_with(6, &format!("{DIMMER},{hs}"), RGB_2);
    let d = at(1, &both, &[(1, 255), (3, 255), (6, 255)]);
    assert_close3(d.head.rgb, [0.0, 1.0, 0.0], "RGB");
    for alone in ["Hue", "Saturation"] {
        let m = mode_with(
            2,
            &format!("{DIMMER},{}", i_channel(alone, "Ltp", 2, &[])),
            "",
        );
        assert_close3(at(1, &m, &[(2, 255)]).head.rgb, WARM_WHITE, alone);
    }
}

#[test]
fn vis_16_cells_take_their_own_hue_and_saturation_else_the_fixtures() {
    // FIX-108.
    let hs = |ch: u16| {
        format!(
            r#"{{"name":"Hue","group":"I","kind":"Ltp","channel":{ch}}},
               {{"name":"Saturation","group":"I","kind":"Ltp","channel":{}}}"#,
            ch + 1
        )
    };
    let m = mode_with(
        5,
        &format!("{DIMMER},{}", hs(2)),
        &format!(
            r#""cells":[{{"attributes":[{}]}},{{"attributes":[]}}]"#,
            hs(4)
        ),
    );
    let d = at(1, &m, &[(1, 255), (2, 85), (3, 255), (4, 170), (5, 255)]);
    assert_close3(d.cells[0].rgb, [0.0, 0.0, 1.0], "its own");
    assert_close3(d.cells[1].rgb, [0.0, 1.0, 0.0], "the fixture's");
}

// VIS-16: a split channel (LIB-49, LIB-50), read back through its range.

/// Chauvet MiN Wash: closed, dims from 134 down to 8, strobes, open.
const WASH: &str = r#"
    {"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{"dark":0,"from":134,"to":8}},
    {"name":"Strobe","group":"I","kind":"Ltp","channel":1,"slots":[
        {"name":"Closed","from":0,"to":7},{"name":"100-0%","from":8,"to":134},
        {"name":"Strobe","from":135,"to":239},{"name":"Open","from":240,"to":255}]}"#;

#[test]
fn vis_16_a_split_channel_is_read_back_through_its_range() {
    let m = mode_with(1, WASH, "");
    for (byte, i, shutter) in [
        (0, 0.0, Shutter::Closed),
        (7, 0.0, Shutter::Closed),
        (134, 0.0, Shutter::Open),
        (71, 0.5, Shutter::Open),
        (8, 1.0, Shutter::Open),
        (135, 1.0, Shutter::Strobe(1.0)),
        (239, 1.0, Shutter::Strobe(20.0)),
        (255, 1.0, Shutter::Open),
    ] {
        let d = at(1, &m, &[(1, byte)]);
        assert!(close(d.head.i, i), "{byte}: {}", d.head.i);
        assert_eq!(d.head.shutter, shutter, "{byte}");
    }
}

#[test]
fn vis_16_a_split_channel_without_a_dark_range_is_dark_at_its_dim_end() {
    let m = mode_with(
        1,
        r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{"dark":128,"from":128,"to":255}},
           {"name":"Strobe","group":"I","kind":"Ltp","channel":1,"slots":[
               {"name":"Strobe","from":0,"to":127},{"name":"Dimmer","from":128,"to":255}]}"#,
        "",
    );
    for (byte, i) in [(128, 0.0), (192, 64.0 / 127.0), (255, 1.0), (60, 1.0)] {
        let d = at(1, &m, &[(1, byte)]);
        assert!(close(d.head.i, i), "{byte}: {}", d.head.i);
    }
}

#[test]
fn vis_16_an_opened_shutter_is_full_outside_its_dark_range() {
    let m = mode_with(
        1,
        r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{"dark":0,"from":15,"to":15}},
           {"name":"Shutter","group":"I","kind":"Ltp","channel":1,"slots":[
               {"name":"Closed","from":0,"to":14},{"name":"Open","from":15,"to":99},
               {"name":"Strobe","from":100,"to":255}]}"#,
        "",
    );
    for (byte, i) in [(0, 0.0), (14, 0.0), (15, 1.0), (80, 1.0), (200, 1.0)] {
        let d = at(1, &m, &[(1, byte)]);
        assert!(close(d.head.i, i), "{byte}: {}", d.head.i);
    }
}

#[test]
fn vis_16_a_dimmer_that_runs_down_is_read_the_other_way() {
    // LIB-48: the JB Systems iRock 5C, alone on its channel.
    let m = mode_with(
        1,
        r#"{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"range":{"dark":255,"from":255,"to":0}}"#,
        "",
    );
    for (byte, i) in [(255, 0.0), (0, 1.0), (102, 0.6)] {
        let d = at(1, &m, &[(1, byte)]);
        assert!(close(d.head.i, i), "{byte}: {}", d.head.i);
    }
}

#[test]
fn vis_16_the_decoder_reads_back_what_the_engine_made_of_a_split_channel() {
    use cmdmx_core::engine::{Engine, Settings};
    let json = format!(
        r#"{{"manufacturer":"T","model":"T","modes":[{{"name":"m","footprint":1,"attributes":[{WASH}]}}]}}"#
    );
    let mut e = Engine::new(Settings::default());
    e.add_profile("wash", Profile::from_json(&json).unwrap())
        .unwrap();
    let f = r#"{"id":1,"name":"","profile":"wash","universe":1,"address":1}"#;
    e.patch(serde_json::from_str(f).unwrap()).unwrap();
    let m = mode(&json);
    let mut now = 0.0;
    for (strobe, level, want) in [
        (255.0, 0.0, 0.0),
        (255.0, 0.25, 0.25),
        (255.0, 1.0, 1.0),
        (200.0, 0.25, 1.0),
        (200.0, 0.0, 0.0),
    ] {
        e.set_programmer_value(1, "Strobe", strobe / 255.0).unwrap();
        e.set_programmer_value(1, "Dimmer", level).unwrap();
        now += 0.1;
        e.tick(now);
        let d = decode(&m, 1, e.frame(1).unwrap().slots());
        // One step of the 127 the lamp has.
        assert!(
            (d.head.i - want).abs() < 0.005,
            "{strobe} {level}: {}",
            d.head.i
        );
    }
}
