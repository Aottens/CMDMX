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
