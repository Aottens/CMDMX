//! The window: the sidebar's entries, the inspector's sections and rows, and numbers that say
//! what they are. `specs/modules/visualiser.md` VIS-63..65 (V3f). The window only draws these.
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::too_many_arguments
)]

use cmdmx_scene::{
    caption_at, fit, inspector, label, label_lift, numbers_key, numbers_shown, row_rank, row_shown,
    row_top, scroll, typed, Action, Deck, Inspector, Item, Line, Part, Rect, RowLabel, RowShow,
    Scene, Stage, Tool, ADDABLE, ADD_LIST, CAPTION, LINE_CHARS, NOT_SHARED, ROW_SPACING, SIDEBAR,
    TOOLTIP_DELAY,
};
use serde_json::{json, Value};
use std::io::{Cursor, Read, Write};

// ---- helpers -------------------------------------------------------------------------------

fn uuid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

fn part(n: u32, name: &str, fields: &str) -> Part {
    serde_json::from_str(&format!(
        r#"{{"id":"{}","name":"{name}",{fields}}}"#,
        uuid(n)
    ))
    .unwrap()
}

fn truss(n: u32) -> Part {
    part(
        n,
        "Front truss",
        r##""kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10,"colour":"#202020""##,
    )
}

fn deck(n: u32) -> Part {
    part(
        n,
        "",
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":2,"depth":2,"height":0.6"#,
    )
}

fn stage_of(parts: &[Part]) -> Stage {
    let mut s = Stage::new();
    for p in parts {
        s.add(p.clone(), None).unwrap();
    }
    s
}

/// A fixture `id` numbered `number`, on line 1 at `address`; `place` absent puts it in the row.
fn fixture(
    id: u32,
    number: u32,
    name: &str,
    kind: &str,
    profile: &str,
    cells: u32,
    address: u16,
    place: Option<Value>,
) -> Value {
    let mut f = json!({"id": id, "number": number, "name": name, "kind": kind, "cells": cells,
                       "parked": false, "profile": profile, "mode": "m", "universe": 1,
                       "address": address});
    if let Some(p) = place {
        f["place"] = p;
    }
    f
}

fn profile_reply(key: &str, profile: &str) -> String {
    let profile: Value = serde_json::from_str(profile).unwrap();
    json!({"v": 1, "type": "patch.profile", "profile_key": key, "profile": profile}).to_string()
}

/// Dimmer, Pan, Tilt, Zoom 10..40°, Strobe without slots.
const SPOT: &str = r#"{"manufacturer":"Acme","model":"Spot 300","modes":[{"name":"m","footprint":5,
    "pan_degrees":540,"tilt_degrees":270,"zoom_degrees":[10,40],"attributes":[
    {"name":"Dimmer","group":"I","kind":"Htp","channel":1},
    {"name":"Pan","group":"P","kind":"Ltp","channel":2},
    {"name":"Tilt","group":"P","kind":"Ltp","channel":3},
    {"name":"Zoom","group":"B","kind":"Ltp","channel":4},
    {"name":"Strobe","group":"I","kind":"Ltp","channel":5}]}]}"#;

/// Two cells, each a Dimmer.
const BAR: &str = r#"{"manufacturer":"Acme","model":"Bar 2","modes":[{"name":"m","footprint":2,
    "cells":[{"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]},
             {"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":2}]}]}]}"#;

/// A spot (101, placed), a bar with two cells (102, placed, pitch 0.3), a par (103, placed) and
/// two fixtures in the row (120 "Spot L", 121 without a name).
fn rig() -> Scene {
    let mut scene = Scene::new(Deck::default());
    let fixtures = vec![
        fixture(
            1,
            101,
            "Spot 1",
            "mover",
            "Acme/Spot",
            0,
            1,
            Some(json!({"x": -2, "y": 1, "z": 4.5, "rot": 90})),
        ),
        fixture(
            2,
            102,
            "Bar",
            "bar",
            "Acme/Bar",
            2,
            10,
            Some(json!({"x": 0, "y": 0, "z": 0.2, "cell_pitch": 0.3})),
        ),
        fixture(
            3,
            103,
            "Par",
            "wash",
            "",
            0,
            20,
            Some(json!({"x": 2, "y": 1, "z": 4.5})),
        ),
        fixture(4, 120, "Spot L", "mover", "Acme/Spot", 0, 30, None),
        fixture(5, 121, "", "dimmer", "", 0, 40, None),
    ];
    let text = json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string();
    assert!(scene.apply(&text).changed);
    for (k, p) in [("Acme/Spot", SPOT), ("Acme/Bar", BAR)] {
        assert_eq!(scene.apply(&profile_reply(k, p)).faults, vec![]);
    }
    scene
}

/// Line 1 with the spot at full (pan, tilt, zoom and strobe at 0) and the bar's cells at full
/// and half.
fn lit(scene: &mut Scene) {
    let mut dmx = vec![0u8; 512];
    dmx[0] = 255; // spot dimmer
    dmx[9] = 255; // bar cell 1
    dmx[10] = 128; // bar cell 2
    scene.set_line(1, &dmx);
}

fn section<'a>(i: &'a Inspector, title: &str) -> &'a [Line] {
    &(i.sections.iter().find(|s| s.title == title))
        .unwrap_or_else(|| panic!("no section {title} in {i:#?}"))
        .lines
}

fn titles(i: &Inspector) -> Vec<&str> {
    i.sections.iter().map(|s| s.title).collect()
}

fn line<'a>(lines: &'a [Line], label: &str) -> &'a Line {
    (lines.iter().find(|l| l.label == label))
        .unwrap_or_else(|| panic!("no line {label} in {lines:#?}"))
}

fn labels(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|l| l.label.as_str()).collect()
}

/// The value and unit as the window shows them; "—" for a value not shared.
fn shown(l: &Line) -> String {
    let v = l.value.clone().unwrap_or_else(|| NOT_SHARED.to_string());
    match l.unit {
        "" => v,
        u => format!("{v} {u}"),
    }
}

fn close3(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

// ---- VIS-63: a sidebar of icons ------------------------------------------------------------

#[test]
fn vis_63_every_addable_kind_and_every_action_has_one_entry() {
    // VIS-87: the parts and Import model… moved to Add's list.
    for kind in ADDABLE {
        let n = ADD_LIST
            .iter()
            .filter(|e| e.action == Action::Add(kind))
            .count();
        assert_eq!(n, 1, "{kind} has one entry");
    }
    let n = ADD_LIST
        .iter()
        .filter(|e| e.action == Action::Import)
        .count();
    assert_eq!(n, 1, "Import model… has one entry");
    for action in [
        Action::Tool(Tool::Select),
        Action::Tool(Tool::Orbit),
        Action::Tool(Tool::Pan),
        Action::Tool(Tool::Zoom),
        Action::Frame,
        Action::AddList,
        Action::Numbers,
        Action::House,
        Action::Haze,
        Action::Quality,
        Action::Inspector,
    ] {
        let n = SIDEBAR.iter().filter(|e| e.action == action).count();
        assert_eq!(n, 1, "{action:?} has one entry");
    }
    assert_eq!(
        SIDEBAR.len(),
        14,
        "nothing else (the three layouts of VIS-67 included)"
    );
}

#[test]
fn vis_63_every_entry_has_a_name_and_its_own_icon_from_the_font() {
    let mut icons: Vec<char> = SIDEBAR.iter().map(|e| e.icon).collect();
    for e in SIDEBAR {
        assert!(!e.name.is_empty(), "{:?} has a name", e.action);
        assert!(
            ('\u{E000}'..='\u{F8FF}').contains(&e.icon),
            "{}: an icon font's glyph lies in the private use area, got {:?}",
            e.name,
            e.icon
        );
    }
    icons.sort_unstable();
    icons.dedup();
    assert_eq!(icons.len(), SIDEBAR.len(), "no two entries share an icon");
}

#[test]
fn vis_63_a_tooltip_gives_the_name_and_the_key_if_there_is_one() {
    let tip = |a: Action| (SIDEBAR.iter().find(|e| e.action == a)).unwrap().tooltip();
    let listed = |a: Action| (ADD_LIST.iter().find(|e| e.action == a)).unwrap().tooltip();
    assert_eq!(listed(Action::Add("Truss")), "Truss");
    assert_eq!(listed(Action::Add("LED wall")), "LED wall");
    assert_eq!(listed(Action::Import), "Import model…");
    assert_eq!(tip(Action::AddList), "Add (+)");
    assert_eq!(tip(Action::Numbers), "Numbers (N)");
    assert_eq!(tip(Action::House), "House light ([ ])");
    assert_eq!(tip(Action::Haze), "Haze ({ })");
    assert_eq!(tip(Action::Quality), "Beam quality (B)");
    assert_eq!(tip(Action::Inspector), "Inspector");
    assert_eq!(TOOLTIP_DELAY, 0.5, "after half a second");
}

#[test]
fn vis_63_the_groups_run_in_the_spec_order_with_the_inspector_last() {
    let group = |a: Action| SIDEBAR.iter().find(|e| e.action == a).unwrap().group;
    let groups: Vec<u8> = SIDEBAR.iter().map(|e| e.group).collect();
    assert!(
        groups.windows(2).all(|w| w[0] <= w[1]),
        "a group's entries stand together: {groups:?}"
    );
    // VIS-86, VIS-87: the tools first, then Add.
    assert_eq!(
        group(Action::Tool(Tool::Select)),
        group(Action::Frame),
        "the tools and Frame"
    );
    assert!(group(Action::Frame) < group(Action::AddList));
    assert!(group(Action::AddList) < group(Action::Numbers));
    assert!(group(Action::Numbers) < group(Action::House));
    assert_eq!(group(Action::House), group(Action::Haze));
    assert_eq!(group(Action::Haze), group(Action::Quality));
    assert!(group(Action::Quality) < group(Action::Inspector));
    let order: Vec<Action> = SIDEBAR.iter().map(|e| e.action).collect();
    let at = |a: Action| order.iter().position(|o| *o == a).unwrap();
    assert!(
        at(Action::House) < at(Action::Haze),
        "the haze under the house light"
    );
    assert!(
        at(Action::Haze) < at(Action::Quality),
        "the quality under the haze"
    );
    assert_eq!(
        order.last(),
        Some(&Action::Inspector),
        "Inspector at the bottom"
    );
    let adds: Vec<&str> = (ADD_LIST.iter().map(|e| &e.action))
        .filter_map(|a| match a {
            Action::Add(k) => Some(*k),
            _ => None,
        })
        .collect();
    assert_eq!(adds, ADDABLE, "the parts in VIS-41's order");
}

// ---- VIS-64: the inspector -----------------------------------------------------------------

#[test]
fn vis_64_nothing_selected_shows_the_stage() {
    let scene = rig();
    let mut stage = stage_of(&[truss(1), truss(2), deck(3)]);
    stage.set_house(40);
    let i = inspector(Some(&scene), &stage, &[], "Art-Net");
    assert_eq!(i.heading, "Nothing selected");
    assert_eq!(titles(&i), ["Stage"]);
    let s = section(&i, "Stage");
    assert_eq!(
        labels(s),
        [
            "Deck",
            "Truss",
            "Placed",
            "Not placed in CMDMX",
            "House light",
            "Light from"
        ],
        "the parts by kind in VIS-41's order, then fixtures, house light and source"
    );
    assert_eq!(shown(line(s, "Truss")), "2");
    assert_eq!(shown(line(s, "Deck")), "1");
    assert_eq!(shown(line(s, "Placed")), "3");
    assert_eq!(
        shown(line(s, "Not placed in CMDMX")),
        "2 (120, 121)",
        "with their numbers"
    );
    assert_eq!(shown(line(s, "House light")), "40 %");
    assert_eq!(shown(line(s, "Light from")), "Art-Net");
    assert!(s.iter().all(|l| l.field.is_none()), "nothing to type here");
}

#[test]
fn vis_64_nothing_selected_without_a_scene_or_parts() {
    let i = inspector(None, &Stage::new(), &[], "CMDMX");
    let s = section(&i, "Stage");
    assert_eq!(
        labels(s),
        ["Placed", "Not placed in CMDMX", "House light", "Light from"]
    );
    assert_eq!(shown(line(s, "Placed")), "0");
    assert_eq!(shown(line(s, "Not placed in CMDMX")), "0");
    assert_eq!(shown(line(s, "Light from")), "CMDMX");
}

#[test]
fn vis_64_a_long_unplaced_list_is_cut_after_six_numbers() {
    let fixtures: Vec<Value> = (1..=9)
        .map(|n| fixture(n, 100 + n, "", "dimmer", "", 0, n as u16, None))
        .collect();
    let mut scene = Scene::new(Deck::default());
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string());
    let i = inspector(Some(&scene), &Stage::new(), &[], "CMDMX");
    assert_eq!(
        shown(line(section(&i, "Stage"), "Not placed in CMDMX")),
        "9 (101, 102, 103, 104, 105, 106, …)"
    );
}

#[test]
fn vis_64_one_mover_shows_fixture_patch_place_optics_and_live() {
    let mut scene = rig();
    lit(&mut scene);
    let i = inspector(Some(&scene), &Stage::new(), &[Item::Fixture(1)], "CMDMX");
    assert_eq!(i.heading, "101 Spot 1", "its number and name");
    assert_eq!(titles(&i), ["Fixture", "Patch", "Place", "Optics", "Live"]);

    let f = section(&i, "Fixture");
    assert_eq!(labels(f), ["Make", "Model", "Mode", "Kind", "Cells"]);
    assert_eq!(shown(line(f, "Make")), "Acme");
    assert_eq!(shown(line(f, "Model")), "Spot 300");
    assert_eq!(shown(line(f, "Mode")), "m");
    assert_eq!(shown(line(f, "Kind")), "Mover");
    assert_eq!(
        shown(line(f, "Cells")),
        "—",
        "FIX-88: no cells is nothing to count"
    );

    let p = section(&i, "Patch");
    assert_eq!(shown(line(p, "Address")), "1.001", "universe.address");
    assert_eq!(shown(line(p, "Channels")), "5", "the mode's footprint");

    let pl = section(&i, "Place");
    assert_eq!(
        labels(pl),
        ["X", "Y", "Z", "Rot", "Tilt", "Roll"],
        "no pitch without cells"
    );
    assert_eq!(shown(line(pl, "X")), "-2 m");
    assert_eq!(shown(line(pl, "Z")), "4.5 m");
    assert_eq!(shown(line(pl, "Rot")), "90 °");
    let fields: Vec<_> = pl.iter().map(|l| l.field).collect();
    assert_eq!(
        fields,
        [
            Some("x"),
            Some("y"),
            Some("z"),
            Some("rot"),
            Some("tilt"),
            Some("roll")
        ],
        "each takes a typed number, as VIS-40's fields"
    );

    let o = section(&i, "Optics");
    assert_eq!(shown(line(o, "Beam")), "15 °", "the kind's beam angle");
    assert_eq!(
        shown(line(o, "Field")),
        "19.5 °",
        "15 × the mover's softness 1.3"
    );
    assert_eq!(shown(line(o, "From")), "kind", "no GDTF file");
    assert!(o.iter().all(|l| l.field.is_none()), "read only");

    let l = section(&i, "Live");
    assert_eq!(
        labels(l),
        ["Intensity", "Colour", "Pan", "Tilt", "Zoom", "Strobe"]
    );
    assert_eq!(shown(line(l, "Intensity")), "100 %");
    let colour = line(l, "Colour");
    assert_eq!(shown(colour), "#ffb87a", "warm white as hex");
    assert!(
        close3(colour.swatch.unwrap(), [1.0, 0.72, 0.48]),
        "and as a swatch"
    );
    assert_eq!(shown(line(l, "Pan")), "-270 °", "pan byte 0 of 540°");
    assert_eq!(shown(line(l, "Tilt")), "-135 °", "tilt byte 0 of 270°");
    assert_eq!(shown(line(l, "Zoom")), "10 °", "zoom 0 is the first angle");
    assert_eq!(shown(line(l, "Strobe")), "open");
    assert!(l.iter().all(|l| l.field.is_none()), "read only");
}

#[test]
fn vis_64_a_fixture_not_yet_decoded_shows_dashes_for_what_is_not_known() {
    let i = inspector(Some(&rig()), &Stage::new(), &[Item::Fixture(3)], "CMDMX");
    assert_eq!(i.heading, "103 Par");
    let f = section(&i, "Fixture");
    assert_eq!(shown(line(f, "Make")), "—", "no profile answer for the par");
    assert_eq!(shown(line(f, "Kind")), "Wash");
    assert_eq!(shown(line(section(&i, "Patch"), "Channels")), "—");
    assert_eq!(shown(line(section(&i, "Patch"), "Address")), "1.020");
    let l = section(&i, "Live");
    assert_eq!(shown(line(l, "Intensity")), "0 %", "dark");
    assert_eq!(shown(line(l, "Pan")), "—", "no head decoded");
    assert_eq!(shown(line(l, "Strobe")), "—");
}

/// A dimmer only: no cells, no pan, no tilt.
const PAR: &str = r#"{"manufacturer":"Acme","model":"Par 64","modes":[{"name":"m","footprint":1,
    "attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]}]}"#;

#[test]
fn vis_64_a_par_shows_dashes_for_the_cells_pan_and_tilt_it_does_not_have() {
    // FIX-88: "Cells 0" and "Pan 0 °" read as values; a par has neither.
    let mut scene = Scene::new(Deck::default());
    let place = Some(json!({"x": 2, "y": 1, "z": 4.5}));
    let fixtures = vec![fixture(3, 103, "Par", "wash", "Acme/Par", 0, 20, place)];
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string());
    assert_eq!(scene.apply(&profile_reply("Acme/Par", PAR)).faults, vec![]);
    let mut dmx = vec![0u8; 512];
    dmx[19] = 255;
    scene.set_line(1, &dmx);
    let i = inspector(Some(&scene), &Stage::new(), &[Item::Fixture(3)], "CMDMX");
    assert_eq!(shown(line(section(&i, "Fixture"), "Cells")), "—");
    let l = section(&i, "Live");
    assert_eq!(shown(line(l, "Intensity")), "100 %", "decoded");
    assert_eq!(shown(line(l, "Pan")), "—", "no Pan in its mode");
    assert_eq!(shown(line(l, "Tilt")), "—", "no Tilt in its mode");
}

#[test]
fn vis_64_a_long_value_is_cut_with_an_ellipsis_beside_its_label() {
    // FIX-88: a long model name wrapped beside its label.
    assert_eq!(fit("Model", "Spot 300"), "Spot 300", "short: as it is");
    let long = "MegaPointe Ultra Long Edition 2000";
    let cut = fit("Model", long);
    assert!(cut.ends_with('…'), "{cut}");
    assert!(long.starts_with(cut.trim_end_matches('…')), "{cut}");
    assert_eq!(
        "Model".chars().count() + cut.chars().count(),
        LINE_CHARS,
        "it fills the line"
    );
    let label = "x".repeat(LINE_CHARS + 5);
    assert_eq!(fit(&label, long), "…", "no room: the ellipsis alone");
}

#[test]
fn vis_64_the_inspector_scrolls_within_its_rows() {
    // FIX-88: a long list ran off the window. `scroll(offset, by, content, shown)`.
    assert_eq!(scroll(0.0, 40.0, 1000.0, 600.0), 40.0, "down the list");
    assert_eq!(
        scroll(380.0, 40.0, 1000.0, 600.0),
        400.0,
        "stops at its end"
    );
    assert_eq!(scroll(20.0, -40.0, 1000.0, 600.0), 0.0, "stops at its top");
    assert_eq!(scroll(0.0, 40.0, 500.0, 600.0), 0.0, "all of it fits");
    assert_eq!(
        scroll(400.0, 0.0, 700.0, 600.0),
        100.0,
        "a shorter list pulls the offset back"
    );
}

#[test]
fn vis_64_a_fixture_with_cells_shows_pitch_and_a_swatch_per_cell() {
    let mut scene = rig();
    lit(&mut scene);
    let i = inspector(Some(&scene), &Stage::new(), &[Item::Fixture(2)], "CMDMX");
    assert_eq!(i.heading, "102 Bar");
    assert_eq!(shown(line(section(&i, "Fixture"), "Cells")), "2");
    assert_eq!(shown(line(section(&i, "Fixture"), "Kind")), "Bar");
    let pl = section(&i, "Place");
    assert_eq!(labels(pl), ["X", "Y", "Z", "Rot", "Tilt", "Roll", "Pitch"]);
    let pitch = line(pl, "Pitch");
    assert_eq!(shown(pitch), "0.3 m");
    assert_eq!(pitch.field, Some("pitch"), "typed as PLN-27's cell pitch");
    let l = section(&i, "Live");
    let one = line(l, "Cell 1");
    let two = line(l, "Cell 2");
    assert_eq!(shown(one), "#ffb87a", "cell 1 at full in warm white");
    assert!(close3(one.swatch.unwrap(), [1.0, 0.72, 0.48]));
    assert!(two.swatch.is_some(), "a swatch per cell");
    assert_eq!(
        labels(l).last(),
        Some(&"Cell 2"),
        "the cells after the head's values"
    );
}

#[test]
fn vis_64_the_pitch_is_one_patch_place_of_cell_pitch() {
    let scene = rig();
    let t = typed(
        Some(&scene),
        &Stage::new(),
        &[Item::Fixture(2)],
        "pitch",
        "0.25",
    )
    .unwrap();
    let cmd: Value = serde_json::from_str(t.place.as_deref().unwrap()).unwrap();
    assert_eq!(
        cmd,
        json!({"v": 1, "cmd": "patch.place", "ids": [2], "cell_pitch": 0.25})
    );
    let bad = typed(
        Some(&scene),
        &Stage::new(),
        &[Item::Fixture(2)],
        "pitch",
        "wide",
    );
    assert!(
        bad.unwrap_err().contains("not a number"),
        "a refusal names why"
    );
}

#[test]
fn vis_64_an_unplaced_fixture_says_so_in_place() {
    let i = inspector(Some(&rig()), &Stage::new(), &[Item::Fixture(4)], "CMDMX");
    assert_eq!(i.heading, "120 Spot L");
    let pl = section(&i, "Place");
    assert_eq!(labels(pl), [CAPTION]);
    assert_eq!(CAPTION, "Not placed in CMDMX");
    assert!(pl.iter().all(|l| l.field.is_none()), "nothing to type");
    let i = inspector(Some(&rig()), &Stage::new(), &[Item::Fixture(5)], "CMDMX");
    assert_eq!(i.heading, "121", "no name: the number alone");
}

#[test]
fn vis_64_one_part_shows_part_place_and_look() {
    let stage = stage_of(&[truss(1)]);
    let i = inspector(None, &stage, &[Item::Part(uuid(1))], "CMDMX");
    assert_eq!(i.heading, "Front truss", "its name");
    assert_eq!(titles(&i), ["Part", "Place", "Look"]);
    let p = section(&i, "Part");
    assert_eq!(labels(p), ["Kind", "Name", "Length", "Size"]);
    assert_eq!(shown(line(p, "Kind")), "Truss");
    assert_eq!(line(p, "Kind").field, None, "the kind is read only");
    assert_eq!(shown(line(p, "Length")), "10 m");
    assert_eq!(line(p, "Length").field, Some("length"));
    assert_eq!(line(p, "Name").field, Some("name"));
    let pl = section(&i, "Place");
    assert_eq!(shown(line(pl, "Z")), "4.5 m");
    assert_eq!(shown(line(pl, "Tilt")), "0 °");
    let look = section(&i, "Look");
    let c = line(look, "Colour");
    assert_eq!(shown(c), "#202020");
    assert_eq!(c.field, Some("colour"));
    assert!(close3(c.swatch.unwrap(), [32.0 / 255.0; 3]));
    let i = inspector(None, &stage_of(&[deck(3)]), &[Item::Part(uuid(3))], "CMDMX");
    assert_eq!(i.heading, "Deck", "no name: its kind");
    let c = line(section(&i, "Look"), "Colour");
    assert_eq!(c.swatch, None, "no colour of its own, no swatch");
}

#[test]
fn vis_64_a_mixed_selection_shows_what_it_shares_and_dashes() {
    let scene = rig();
    let stage = stage_of(&[truss(1)]);
    let items = [
        Item::Fixture(1),
        Item::Fixture(2),
        Item::Fixture(3),
        Item::Part(uuid(1)),
    ];
    let i = inspector(Some(&scene), &stage, &items, "CMDMX");
    assert_eq!(i.heading, "3 fixtures, 1 part");
    assert_eq!(titles(&i), ["Place"], "a mix shares the place only");
    let pl = section(&i, "Place");
    assert_eq!(shown(line(pl, "X")), "—", "they differ");
    assert_eq!(shown(line(pl, "Roll")), "0 °", "all 0");
    assert_eq!(line(pl, "X").field, Some("x"), "still typed");
    let i = inspector(Some(&scene), &stage, &items[..2], "CMDMX");
    assert_eq!(i.heading, "2 fixtures");
    let two = stage_of(&[truss(1), truss(2)]);
    let i = inspector(
        None,
        &two,
        &[Item::Part(uuid(1)), Item::Part(uuid(2))],
        "CMDMX",
    );
    assert_eq!(i.heading, "2 parts");
    assert_eq!(titles(&i), ["Part", "Place", "Look"]);
    assert_eq!(shown(line(section(&i, "Part"), "Length")), "10 m", "shared");
}

#[test]
fn vis_64_a_selection_that_is_gone_shows_the_stage() {
    let i = inspector(Some(&rig()), &Stage::new(), &[Item::Fixture(99)], "CMDMX");
    assert_eq!(i.heading, "Nothing selected");
}

// ---- VIS-65: numbers that say what they are ------------------------------------------------

#[test]
fn vis_65_the_caption_stands_at_the_rows_left_end() {
    let scene = rig();
    let row: Vec<_> = scene.bodies.iter().filter(|b| !b.placed).collect();
    let first = row
        .iter()
        .min_by(|a, b| a.at[0].total_cmp(&b.at[0]))
        .unwrap();
    let at = caption_at(&scene).expect("a row, so a caption");
    assert!(
        (at[0] - (first.at[0] - ROW_SPACING)).abs() < 1e-4,
        "one spacing left of the leftmost: {at:?}"
    );
    assert_eq!(at[1], first.at[1], "in the row");
    assert_eq!(at[2], first.at[2]);
}

#[test]
fn vis_65_no_row_no_caption() {
    let mut scene = Scene::new(Deck::default());
    let f = fixture(
        1,
        101,
        "",
        "wash",
        "",
        0,
        1,
        Some(json!({"x": 0, "y": 0, "z": 4})),
    );
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string());
    assert_eq!(caption_at(&scene), None);
    assert_eq!(caption_at(&Scene::new(Deck::default())), None);
}

#[test]
fn vis_65_labels_with_numbers_on_and_off() {
    let scene = rig();
    let body = |id: u32| scene.body(id).unwrap();
    for numbers in [false, true] {
        assert_eq!(
            label(body(4), numbers).as_deref(),
            Some("120 Spot L"),
            "the row's label reads number and name"
        );
        assert_eq!(label(body(5), numbers).as_deref(), Some("121"), "no name");
    }
    assert_eq!(
        label(body(1), false),
        None,
        "Numbers off: a placed fixture has none"
    );
    assert_eq!(
        label(body(1), true).as_deref(),
        Some("101"),
        "Numbers on: the number over every placed fixture"
    );
}

#[test]
fn vis_65_n_toggles_numbers_unless_typing() {
    assert!(numbers_key('n', false));
    assert!(!numbers_key('n', true), "ignored while typing in a field");
    assert!(!numbers_key('m', false));
}

#[test]
fn vis_65_numbers_start_off_and_are_kept_with_the_stage() {
    let mut s = stage_of(&[truss(1)]);
    assert!(!s.numbers(), "off at first");
    let parts = s.parts().to_vec();
    s.set_numbers(true);
    assert!(s.numbers());
    assert_eq!(
        s.parts(),
        parts.as_slice(),
        "a view setting changes nothing else"
    );
    let back = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
    assert!(back.numbers(), "a round trip keeps it on");
    assert_eq!(back.parts(), s.parts());
    s.set_numbers(false);
    assert!(!Stage::from_mvr(&s.to_mvr().unwrap()).unwrap().numbers());
}

#[test]
fn vis_65_a_file_without_numbers_opens_with_them_off() {
    let mut s = stage_of(&[truss(1)]);
    s.set_numbers(true);
    let bytes = s.to_mvr().unwrap();
    let without = rewrite_xml(&bytes, |x| {
        let start = x.find(" numbers=").expect("the file says it");
        let end = start + 1 + x[start + 1..].find('"').unwrap();
        let end = end + 1 + x[end + 1..].find('"').unwrap() + 1;
        format!("{}{}", &x[..start], &x[end..])
    });
    assert!(!Stage::from_mvr(&without).unwrap().numbers());
    assert_eq!(Stage::from_mvr(&without).unwrap().parts(), s.parts());
}

const XML: &str = "GeneralSceneDescription.xml";

/// The stage file with its scene description changed by `f`.
fn rewrite_xml(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for k in 0..zip.len() {
        let mut file = zip.by_index(k).unwrap();
        let name = file.name().to_string();
        let mut b = Vec::new();
        file.read_to_end(&mut b).unwrap();
        if name == XML {
            b = f(&String::from_utf8(b).unwrap()).into_bytes();
        }
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(name.as_str(), stored).unwrap();
        w.write_all(&b).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn vis_65_the_rows_labels_stand_in_three_tiers_so_names_do_not_overlap() {
    let fixtures: Vec<Value> = (1..=7)
        .map(|n| fixture(n, 100 + n, "Spot L", "mover", "", 0, n as u16, None))
        .collect();
    let mut scene = Scene::new(Deck::default());
    let placed = fixture(
        8,
        200,
        "",
        "wash",
        "",
        0,
        9,
        Some(json!({"x": 0, "y": 0, "z": 4})),
    );
    let mut all = fixtures;
    all.push(placed);
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": all}).to_string());
    let mut row: Vec<_> = scene.bodies.iter().filter(|b| !b.placed).collect();
    row.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let lifts: Vec<f32> = row.iter().map(|b| label_lift(&scene, b.id)).collect();
    for (k, w) in lifts.windows(3).enumerate() {
        assert!(
            w[0] != w[1] && w[1] != w[2] && w[0] != w[2],
            "three neighbours on three heights at {k}: {lifts:?}"
        );
    }
    assert_eq!(lifts[0], lifts[3], "the tiers repeat");
    assert!(lifts.iter().all(|l| *l >= 0.7), "above the bodies");
    assert_eq!(
        label_lift(&scene, 8),
        0.3,
        "a placed number just above its place"
    );
}

/// A par with a virtual dimmer: red, green, blue on channels 1..3.
const VPAR: &str = r#"{"manufacturer":"Acme","model":"Par","modes":[{"name":"m","footprint":3,"virtual_dimmer":true,
    "colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]}}]}"#;

#[test]
fn vis_64_intensity_is_the_light_that_comes_out_also_with_a_virtual_dimmer() {
    // Found in the VZB-26 run: a dark virtual-dimmer par read "Intensity 100 %" with colour #000000.
    let mut scene = Scene::new(Deck::default());
    let f = fixture(
        1,
        101,
        "Par",
        "wash",
        "Acme/VPar",
        0,
        1,
        Some(json!({"x": 0, "y": 0, "z": 4})),
    );
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string());
    scene.apply(&profile_reply("Acme/VPar", VPAR));
    let intensity = |scene: &Scene| {
        let i = inspector(Some(scene), &Stage::new(), &[Item::Fixture(1)], "CMDMX");
        shown(line(section(&i, "Live"), "Intensity"))
    };
    let mut dmx = vec![0u8; 512];
    scene.set_line(1, &dmx);
    assert_eq!(intensity(&scene), "0 %", "all colour channels at 0: dark");
    dmx[0] = 255;
    dmx[1] = 128;
    scene.set_line(1, &dmx);
    assert_eq!(intensity(&scene), "100 %", "red at full");
    dmx[0] = 128;
    dmx[1] = 64;
    scene.set_line(1, &dmx);
    assert_eq!(intensity(&scene), "50 %", "the brightest channel at half");
}

// ---- FIX-91: numbers that would overlap ---------------------------------------------------------

/// A number's box, 24 × 17 px, its left top corner at (x, y).
fn num(x: f32, y: f32) -> Rect {
    Rect {
        x,
        y,
        w: 24.0,
        h: 17.0,
    }
}

#[test]
fn vis_65_of_two_numbers_that_overlap_the_nearer_lamps_shows() {
    let (a, b) = (num(100.0, 50.0), num(110.0, 55.0));
    assert_eq!(numbers_shown(&[], &[(a, 8.0), (b, 5.0)]), [false, true]);
    assert_eq!(numbers_shown(&[], &[(a, 5.0), (b, 8.0)]), [true, false]);
    // As near, give or take rounding: the first, so a pan does not make them swap.
    assert_eq!(
        numbers_shown(&[], &[(a, 5.000_01), (b, 5.0)]),
        [true, false]
    );
}

#[test]
fn vis_65_numbers_apart_both_show() {
    let a = num(100.0, 50.0);
    for b in [num(130.0, 50.0), num(70.0, 50.0), num(100.0, 70.0)] {
        assert_eq!(numbers_shown(&[], &[(a, 8.0), (b, 5.0)]), [true, true]);
    }
    assert!(numbers_shown(&[], &[]).is_empty());
}

#[test]
fn vis_65_numbers_side_by_side_do_not_read_as_one() {
    // "101" and "102" with nothing between them would read "101102".
    let (a, b) = (num(100.0, 50.0), num(125.0, 50.0));
    assert_eq!(numbers_shown(&[], &[(a, 8.0), (b, 5.0)]), [false, true]);
}

#[test]
fn vis_65_numbers_whose_digits_clear_each_other_both_show() {
    // Found in the run: a line's box is taller than its digits, so 11 px lower reads well.
    let (a, b) = (num(100.0, 50.0), num(105.0, 61.0));
    assert_eq!(numbers_shown(&[], &[(a, 8.0), (b, 5.0)]), [true, true]);
    assert_eq!(numbers_shown(&[b], &[(a, 8.0)]), [true]);
    let c = num(105.0, 59.0);
    assert_eq!(numbers_shown(&[], &[(a, 8.0), (c, 5.0)]), [false, true]);
}

#[test]
fn vis_65_in_a_chain_a_hidden_number_hides_no_other() {
    // b overlaps a and c; a and c are apart.
    let (a, b, c) = (num(100.0, 50.0), num(118.0, 50.0), num(136.0, 50.0));
    assert_eq!(
        numbers_shown(&[], &[(a, 3.0), (b, 4.0), (c, 5.0)]),
        [true, false, true]
    );
    assert_eq!(
        numbers_shown(&[], &[(a, 4.0), (b, 3.0), (c, 5.0)]),
        [false, true, false]
    );
}

#[test]
fn vis_65_a_number_gives_way_to_the_unplaced_row() {
    // The row's labels and its caption always show, so a number on one hides, also a nearer one.
    let row = [num(100.0, 50.0)];
    assert_eq!(
        numbers_shown(&row, &[(num(110.0, 55.0), 1.0), (num(200.0, 50.0), 9.0)]),
        [false, true]
    );
}

// ---- FIX-93: the unplaced row's names in a small view -------------------------------------------

/// A view of 600 × 400 px and the row's label `k` in it: its point `step` px right of the one before,
/// its three tiers `tier` px apart as the camera sees them; the name is 70 px wide, the number 24.
const VIEW: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 600.0,
    h: 400.0,
};

fn row_label(k: usize, step: f32, tier: f32) -> RowLabel {
    let (base, h) = (300.0, 17.0);
    let y = row_top(k, base, base - tier * (k % 3) as f32, h);
    let at = |w| Rect {
        x: 100.0 + step * k as f32,
        y,
        w,
        h,
    };
    RowLabel {
        name: at(70.0),
        number: at(24.0),
    }
}

fn row_of(n: usize, step: f32, tier: f32) -> Vec<RowLabel> {
    (0..n).map(|k| row_label(k, step, tier)).collect()
}

#[test]
fn vis_65_with_enough_room_the_row_keeps_its_places_and_names() {
    for (k, own) in [(0, 300.0), (1, 280.0), (2, 260.0), (3, 300.0)] {
        assert_eq!(row_top(k, 300.0, own, 17.0), own, "label {k} as projected");
    }
    let row = row_of(9, 30.0, 20.0);
    assert_eq!(row_shown(&VIEW, None, &row), [RowShow::Name; 9]);
    assert!(row_shown(&VIEW, None, &[]).is_empty());
}

#[test]
fn vis_65_in_a_small_view_the_tiers_stay_apart() {
    // The tiers project 4 px apart, or (from above) on one line: three neighbours still read.
    for tier in [4.0, 0.0] {
        let row = row_of(3, 12.0, tier);
        assert!(row[0].name.y > row[1].name.y && row[1].name.y > row[2].name.y);
        assert_eq!(row[0].name.y, 300.0, "the lowest tier stays at its point");
        assert_eq!(row_shown(&VIEW, None, &row), [RowShow::Name; 3], "{tier}");
    }
}

#[test]
fn vis_65_a_name_that_overlaps_another_label_falls_back_to_its_number() {
    // Labels of one tier stand 45 px apart: too close for a 70 px name, wide enough for a number.
    use RowShow::{Name, Number};
    assert_eq!(
        row_shown(&VIEW, None, &row_of(7, 15.0, 4.0)),
        [Number, Number, Number, Number, Name, Name, Name]
    );
}

#[test]
fn vis_65_a_name_and_the_number_after_it_do_not_read_as_one() {
    // Found in the run: "120 Spot L" with "203" a space's width further read "120 Spot L 203".
    use RowShow::{Name, Number};
    let pair = |gap: f32| {
        [
            row_label(0, 0.0, 4.0),
            row_label(3, (70.0 + gap) / 3.0, 4.0),
        ]
    };
    assert_eq!(row_shown(&VIEW, None, &pair(4.0)), [Number, Name]);
    assert_eq!(row_shown(&VIEW, None, &pair(8.0)), [Name, Name]);
}

#[test]
fn vis_65_a_number_that_still_overlaps_is_hidden() {
    // One tier, 15 px apart: 24 px numbers fit only every other one.
    use RowShow::{Hidden, Name, Number};
    let row: Vec<RowLabel> = (row_of(9, 5.0, 4.0).into_iter()).step_by(3).collect();
    assert_eq!(row_shown(&VIEW, None, &row), [Number, Hidden, Name]);
    // From the side every label has the same point: one per tier is left, the leftmost of the row.
    let shown = row_shown(&VIEW, None, &row_of(9, 0.0, 4.0));
    assert_eq!(shown[..3], [Name; 3]);
    assert_eq!(shown[3..], [Hidden; 6]);
}

#[test]
fn vis_65_the_caption_always_stays_and_the_row_gives_way_to_it() {
    use RowShow::{Hidden, Name, Number};
    let row = row_of(1, 0.0, 4.0);
    let caption = |x: f32| {
        Some(Rect {
            x,
            y: 300.0,
            w: 140.0,
            h: 17.0,
        })
    };
    assert_eq!(row_shown(&VIEW, caption(-60.0), &row), [Name], "beside it");
    assert_eq!(row_shown(&VIEW, caption(130.0), &row), [Number]);
    assert_eq!(row_shown(&VIEW, caption(50.0), &row), [Hidden]);
}

#[test]
fn vis_65_a_row_label_never_runs_out_of_its_view() {
    use RowShow::{Hidden, Name, Number};
    let view = |w: f32| Rect { w, ..VIEW };
    let row = row_of(1, 0.0, 4.0);
    assert_eq!(row_shown(&view(170.0), None, &row), [Name]);
    assert_eq!(row_shown(&view(169.0), None, &row), [Number]);
    assert_eq!(row_shown(&view(123.0), None, &row), [Hidden]);
    // A label outside the view takes no room from one inside it.
    let left = Rect { x: 110.0, ..VIEW };
    let row = [row_label(0, 0.0, 4.0), row_label(3, 5.0, 4.0)];
    assert_eq!(row_shown(&left, None, &row), [Hidden, Name]);
}

#[test]
fn vis_65_the_row_is_taken_left_to_right_whatever_its_side_to_the_camera() {
    // Seen from behind, the row runs right to left on screen: the same labels win, so none swaps.
    use RowShow::{Hidden, Name};
    let row = [0.0, -15.0].map(|dx| {
        let l = row_label(0, 0.0, 4.0);
        let moved = |r: Rect| Rect { x: r.x + dx, ..r };
        RowLabel {
            name: moved(l.name),
            number: moved(l.number),
        }
    });
    assert_eq!(row_shown(&VIEW, None, &row), [Name, Hidden]);
}

#[test]
fn vis_65_a_row_label_knows_its_place_in_the_row() {
    let place = Some(json!({"x": 0, "y": 0, "z": 4}));
    let fixtures = [
        fixture(1, 103, "", "mover", "", 0, 1, None),
        fixture(2, 101, "", "mover", "", 0, 2, None),
        fixture(3, 102, "", "mover", "", 0, 3, place),
    ];
    let mut scene = Scene::new(Deck::default());
    scene.apply(&json!({"v": 1, "type": "snapshot", "fixtures": fixtures}).to_string());
    assert_eq!(
        [1, 2, 3, 9].map(|id| row_rank(&scene, id)),
        [Some(1), Some(0), None, None]
    );
}

#[test]
fn vis_92_the_colour_line_shows_the_light_as_a_screen_does() {
    let mut scene = rig();
    let sent = json!({"id": 1, "i": 1.0, "rgb": [0.0, 0.0212, 0.5776]});
    scene.apply(&json!({"v": 1, "type": "output", "fixtures": [sent]}).to_string());
    let i = inspector(Some(&scene), &Stage::new(), &[Item::Fixture(1)], "CMDMX");
    assert_eq!(shown(line(section(&i, "Live"), "Colour")), "#0028c8");
}
