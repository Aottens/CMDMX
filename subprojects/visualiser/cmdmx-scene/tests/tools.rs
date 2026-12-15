//! The tools, Add's list, placing with a ghost and the hint line. `specs/modules/visualiser.md`
//! VIS-86..89 (V3i). The window only draws these, sets the pointer and sends the part.
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use cmdmx_scene::{
    drag_zoom, drop_line, hint, mesh_bounds, model_at, place, placing, spot, tool_key, Action, Nav,
    Part, Placing, Pointer, Spot, Stage, Tool, ToolKey, Tools, ViewType, ADDABLE, ADD_LIST,
    PLACE_RANGE, SIDEBAR,
};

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

/// A deck 9 × 6 × 0.6 m (top at z 0, x −4.5 … 4.5, y 0 … 6) named "Deck 2", and a 1 m box without a name on it
/// (x 1.5 … 2.5, y 1 … 2, z 0 … 1).
fn stage() -> Stage {
    let mut s = Stage::new();
    let deck = part(
        1,
        "Deck 2",
        r#""kind":"Deck","at":{"x":0,"y":0,"z":-0.6},"width":9,"depth":6,"height":0.6"#,
    );
    let block = part(
        2,
        "",
        r#""kind":"Box","at":{"x":2,"y":1,"z":0},"width":1,"depth":1,"height":1"#,
    );
    s.add(deck, None).unwrap();
    s.add(block, None).unwrap();
    s
}

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

fn on(s: &Option<Spot>) -> Option<&str> {
    s.as_ref().and_then(|s| s.on.as_deref())
}

// ---- VIS-86: the tools ---------------------------------------------------------------------

#[test]
fn vis_86_each_key_picks_its_tool() {
    assert_eq!(tool_key('v'), Some(ToolKey::Tool(Tool::Select)));
    assert_eq!(tool_key('o'), Some(ToolKey::Tool(Tool::Orbit)));
    assert_eq!(tool_key('h'), Some(ToolKey::Tool(Tool::Pan)));
    assert_eq!(tool_key('z'), Some(ToolKey::Tool(Tool::Zoom)));
    assert_eq!(tool_key('f'), Some(ToolKey::Frame), "a button, not a tool");
    assert_eq!(tool_key('+'), Some(ToolKey::Add));
    assert_eq!(tool_key('='), Some(ToolKey::Add), "+ unshifted");
    for k in ['a', 'b', 'n', 'p', ' '] {
        assert_eq!(tool_key(k), None, "{k:?} keeps what it does");
    }
}

#[test]
fn vis_86_select_is_on_at_start_and_esc_picks_it_again() {
    let mut t = Tools::default();
    assert_eq!(t.tool(), Tool::Select);
    for tool in [
        Tool::Orbit,
        Tool::Pan,
        Tool::Zoom,
        Tool::Place(Placing::Kind("Deck")),
    ] {
        t.pick(tool);
        assert_eq!(t.tool(), tool);
        t.escape();
        assert_eq!(t.tool(), Tool::Select, "Esc after {tool:?}");
    }
}

#[test]
fn vis_86_space_lends_pan_and_gives_the_tool_back() {
    let mut t = Tools::default();
    t.space(true);
    assert_eq!(t.tool(), Tool::Pan, "held in Select");
    t.space(false);
    assert_eq!(t.tool(), Tool::Select);
    let deck = Tool::Place(Placing::Kind("Deck"));
    t.pick(deck);
    t.space(true);
    t.space(true);
    assert_eq!(t.tool(), Tool::Pan, "held while placing, the key repeating");
    t.space(false);
    assert_eq!(t.tool(), deck, "placing again");
}

#[test]
fn vis_86_a_drag_does_what_its_tool_says_and_orbit_pans_in_an_orthographic_view() {
    let (persp, ortho) = (false, true);
    assert_eq!(Tool::Select.nav(persp, false), Some(Nav::Orbit), "VIS-12");
    assert_eq!(Tool::Select.nav(persp, true), Some(Nav::Pan), "⇧-drag");
    assert_eq!(Tool::Select.nav(ortho, false), Some(Nav::Pan), "VIS-69");
    assert_eq!(Tool::Orbit.nav(persp, false), Some(Nav::Orbit));
    assert_eq!(
        Tool::Orbit.nav(ortho, false),
        Some(Nav::Pan),
        "never orbits"
    );
    assert_eq!(Tool::Pan.nav(persp, false), Some(Nav::Pan));
    assert_eq!(Tool::Pan.nav(ortho, false), Some(Nav::Pan));
    assert_eq!(Tool::Zoom.nav(persp, false), Some(Nav::Zoom));
    assert_eq!(Tool::Zoom.nav(ortho, false), Some(Nav::Zoom));
    let deck = Tool::Place(Placing::Kind("Deck"));
    assert_eq!(deck.nav(persp, false), None, "placing keeps the camera");
    assert!(drag_zoom(-10.0) < 1.0, "a drag up comes closer");
    assert!(drag_zoom(10.0) > 1.0, "a drag down goes away");
    assert_eq!(drag_zoom(0.0), 1.0);
}

#[test]
fn vis_86_the_pointer_shows_the_tool() {
    assert_eq!(Tool::Select.pointer(false), Pointer::Arrow);
    assert_eq!(Tool::Pan.pointer(false), Pointer::Open);
    assert_eq!(
        Tool::Pan.pointer(true),
        Pointer::Closed,
        "closes while dragging"
    );
    let model = Tool::Place(Placing::Model);
    assert_eq!(model.pointer(false), Pointer::Cross);
    assert_eq!(
        Tool::Place(Placing::Kind("Truss")).pointer(true),
        Pointer::Cross
    );
}

#[test]
fn vis_86_the_tools_head_the_sidebar_with_their_keys() {
    let want = [
        (Action::Tool(Tool::Select), "Select (V)"),
        (Action::Tool(Tool::Orbit), "Orbit (O)"),
        (Action::Tool(Tool::Pan), "Pan (H)"),
        (Action::Tool(Tool::Zoom), "Zoom (Z)"),
        (Action::Frame, "Frame (F)"),
    ];
    for (k, (action, tip)) in want.into_iter().enumerate() {
        let e = SIDEBAR[k];
        assert_eq!(e.action, action, "entry {k}");
        assert_eq!(e.tooltip(), tip);
        assert_eq!(e.group, SIDEBAR[0].group, "one group");
    }
    assert!(
        SIDEBAR[5].group > SIDEBAR[0].group,
        "a line under the tools"
    );
}

// ---- VIS-87: one button to add -------------------------------------------------------------

#[test]
fn vis_87_add_is_one_entry_and_the_parts_leave_the_sidebar() {
    let add: Vec<_> = SIDEBAR
        .iter()
        .filter(|e| e.action == Action::AddList)
        .collect();
    assert_eq!(add.len(), 1);
    assert_eq!(add[0].tooltip(), "Add (+)");
    assert_eq!(SIDEBAR[5].action, Action::AddList, "the second group");
    assert!(
        !SIDEBAR
            .iter()
            .any(|e| matches!(e.action, Action::Add(_) | Action::Import)),
        "no part's icon in the sidebar"
    );
}

#[test]
fn vis_87_the_list_names_every_addable_kind_then_import() {
    assert_eq!(ADD_LIST.len(), ADDABLE.len() + 1);
    for (e, kind) in ADD_LIST.iter().zip(ADDABLE) {
        assert_eq!(e.action, Action::Add(kind));
        assert_eq!(e.name, kind, "an icon and its name");
        assert!(('\u{E000}'..='\u{F8FF}').contains(&e.icon), "{kind}");
    }
    let last = ADD_LIST.last().unwrap();
    assert_eq!((last.action, last.name), (Action::Import, "Import model…"));
    let mut icons: Vec<char> = ADD_LIST.iter().map(|e| e.icon).collect();
    icons.extend(SIDEBAR.iter().map(|e| e.icon));
    let n = icons.len();
    icons.sort_unstable();
    icons.dedup();
    assert_eq!(icons.len(), n, "no two entries share an icon");
}

#[test]
fn vis_87_a_pick_from_the_list_starts_placing_that_kind() {
    for kind in ADDABLE {
        assert_eq!(
            placing(Action::Add(kind)),
            Some(Tool::Place(Placing::Kind(kind)))
        );
    }
    assert_eq!(placing(Action::Import), None, "the file dialog first");
    assert_eq!(placing(Action::Numbers), None);
    let mut t = Tools::default();
    t.toggle_list();
    assert!(t.list_open(), "+ opens it");
    t.pick(placing(Action::Add("Box")).unwrap());
    assert_eq!(t.tool(), Tool::Place(Placing::Kind("Box")));
    assert!(t.list_open(), "open until the button is let go, for a drag");
    t.close_list();
    assert!(!t.list_open());
    t.toggle_list();
    t.escape();
    assert!(!t.list_open(), "Esc closes it");
    t.toggle_list();
    t.toggle_list();
    assert!(!t.list_open(), "+ again closes it");
}

// ---- VIS-88: placing with a ghost ----------------------------------------------------------

#[test]
fn vis_88_on_a_deck_on_a_box_and_on_the_floor() {
    let s = stage();
    let down = [0.0, 0.6, -0.8];
    let on_deck = spot(&s, [0.0, -4.0, 8.0], down, ViewType::Perspective, None);
    assert!(
        near(on_deck.as_ref().unwrap().at, [0.0, 2.0, 0.0]),
        "{on_deck:?}"
    );
    assert_eq!(on(&on_deck), Some("Deck 2"));
    assert!(on_deck.unwrap().ok);
    let on_box = spot(&s, [2.0, 1.5, 5.0], DOWN, ViewType::Perspective, None);
    assert!(
        near(on_box.as_ref().unwrap().at, [2.0, 1.5, 1.0]),
        "{on_box:?}"
    );
    assert_eq!(on(&on_box), Some("Box"), "no name: its kind");
    let floor = spot(&s, [0.0, -14.0, 7.4], down, ViewType::Perspective, None);
    assert!(
        near(floor.as_ref().unwrap().at, [0.0, -8.0, -0.6]),
        "{floor:?}"
    );
    assert_eq!(on(&floor), None, "the floor plane under the deck");
}

#[test]
fn vis_88_a_rooms_floor_is_the_floor_and_outside_everything_the_floor_plane() {
    let mut s = Stage::new();
    let room = part(
        1,
        "Hall",
        r#""kind":"Room","at":{"x":0,"y":-5,"z":-1},"width":20,"depth":15,"height":6"#,
    );
    s.add(room, None).unwrap();
    let in_room = spot(&s, [1.0, 2.0, 5.0], DOWN, ViewType::Perspective, None);
    assert!(
        near(in_room.as_ref().unwrap().at, [1.0, 2.0, -1.0]),
        "{in_room:?}"
    );
    assert_eq!(on(&in_room), None, "a Room's floor is the floor");
    let empty = Stage::new();
    let plane = spot(&empty, [3.0, 3.0, 5.0], DOWN, ViewType::Perspective, None);
    assert!(
        near(plane.as_ref().unwrap().at, [3.0, 3.0, 0.0]),
        "{plane:?}"
    );
    assert_eq!(on(&plane), None);
    let up = spot(
        &empty,
        [3.0, 3.0, 5.0],
        [0.0, 0.0, 1.0],
        ViewType::Perspective,
        None,
    );
    assert_eq!(
        up, None,
        "a ray that never comes down puts nothing anywhere"
    );
}

#[test]
fn vis_88_the_spot_snaps_as_a_move_does_and_cmd_places_freely() {
    let s = stage();
    let from = [1.23, 2.37, 5.0];
    let snapped = spot(&s, from, DOWN, ViewType::Perspective, Some(0.5)).unwrap();
    assert!(near(snapped.at, [1.0, 2.5, 0.0]), "{snapped:?}");
    let free = spot(&s, from, DOWN, ViewType::Perspective, None).unwrap();
    assert!(near(free.at, [1.23, 2.37, 0.0]), "⌘: {free:?}");
    // The surface is found under the snapped spot: snapped off the deck is the floor, and
    // snapped onto it from the floor is the deck.
    let off = spot(&s, [4.4, 2.6, 5.0], DOWN, ViewType::Perspective, Some(5.0)).unwrap();
    assert!(near(off.at, [5.0, 5.0, -0.6]), "{off:?}");
    assert_eq!(off.on, None);
    let onto = spot(&s, [4.7, 3.0, 5.0], DOWN, ViewType::Perspective, Some(2.0)).unwrap();
    assert!(near(onto.at, [4.0, 4.0, 0.0]), "{onto:?}");
    assert_eq!(onto.on.as_deref(), Some("Deck 2"));
}

#[test]
fn vis_88_a_truss_hangs_at_its_height_with_a_line_down_to_its_mark() {
    let s = stage();
    let floor = spot(&s, [0.0, -8.0, 5.0], DOWN, ViewType::Perspective, None).unwrap();
    let truss = place("Truss", &floor, uuid(9)).unwrap();
    assert_eq!(
        (truss.at.x, truss.at.y, truss.at.z),
        (0.0, -8.0, 4.0),
        "VIS-41: hung at 4 m"
    );
    assert_eq!(
        drop_line(&truss, &floor),
        Some(([0.0, -8.0, 4.0], [0.0, -8.0, -0.6]))
    );
    let pipe = place("Pipe", &floor, uuid(10)).unwrap();
    assert!(drop_line(&pipe, &floor).is_some());
    let deck = place("Deck", &floor, uuid(11)).unwrap();
    assert_eq!(drop_line(&deck, &floor), None, "a deck stands on its mark");
    assert_eq!(
        (deck.at.x, deck.at.y, deck.at.z),
        (0.0, -9.0, -0.6),
        "its base's middle on the spot (VIS-26's anchor is its front edge)"
    );
}

#[test]
fn vis_88_in_an_orthographic_view_the_pointer_gives_the_views_two_axes() {
    let s = stage();
    let top = spot(&s, [1.0, 4.0, 100.0], DOWN, ViewType::Top, None);
    assert!(
        near(top.as_ref().unwrap().at, [1.0, 4.0, 0.0]),
        "Top: {top:?}"
    );
    let ahead = [0.0, 1.0, 0.0];
    // Front at the box's height: it stands on the first part the view meets, at its middle.
    let front = spot(&s, [2.2, -100.0, 0.5], ahead, ViewType::Front, None);
    assert!(
        near(front.as_ref().unwrap().at, [2.2, 1.5, 1.0]),
        "{front:?}"
    );
    assert_eq!(on(&front), Some("Box"));
    // Over the deck where the view meets nothing: the deck's middle, on the deck.
    let mid = spot(&s, [-2.8, -100.0, 1.0], ahead, ViewType::Front, Some(0.5));
    assert!(near(mid.as_ref().unwrap().at, [-3.0, 3.0, 0.0]), "{mid:?}");
    assert_eq!(on(&mid), Some("Deck 2"));
    // Beside the deck: the floor at the deck's middle.
    let beside = spot(&s, [8.0, -100.0, 1.0], ahead, ViewType::Front, None);
    assert!(
        near(beside.as_ref().unwrap().at, [8.0, 3.0, -0.6]),
        "{beside:?}"
    );
    assert_eq!(on(&beside), None);
    // Left looks along +x: the pointer gives y and z.
    let left = spot(
        &s,
        [-100.0, 3.0, 1.0],
        [1.0, 0.0, 0.0],
        ViewType::Left,
        None,
    );
    assert!(near(left.as_ref().unwrap().at, [0.0, 3.0, 0.0]), "{left:?}");
}

#[test]
fn vis_88_a_red_spot_places_nothing() {
    let s = stage();
    // Just under the horizon: the floor plane kilometres away.
    let dir = [0.0, 0.999_999, -0.0005];
    let far = spot(&s, [0.0, -14.0, 1.7], dir, ViewType::Perspective, None).unwrap();
    assert!(far.at[1] > PLACE_RANGE, "{far:?}");
    assert!(!far.ok, "beyond PLN-01's range: the ghost is red");
    assert_eq!(place("Deck", &far, uuid(9)), None, "a click places nothing");
    let side = spot(
        &s,
        [600.0, -100.0, 1.0],
        [0.0, 1.0, 0.0],
        ViewType::Front,
        None,
    )
    .unwrap();
    assert!(!side.ok, "{side:?}");
    let fine = spot(&s, [0.0, 2.0, 5.0], DOWN, ViewType::Perspective, None).unwrap();
    assert!(fine.ok);
    assert_eq!(place("Blimp", &fine, uuid(9)), None, "an unknown kind");
}

#[test]
fn vis_88_a_click_is_one_command_and_one_undo_step() {
    let mut s = stage();
    let at = spot(&s, [-3.0, 2.0, 5.0], DOWN, ViewType::Perspective, Some(0.5)).unwrap();
    let deck = place("Deck", &at, uuid(9)).unwrap();
    deck.check(None).unwrap();
    s.add(deck, None).unwrap();
    assert_eq!(s.parts().len(), 3);
    assert!(s.undo());
    assert_eq!(s.parts().len(), 2, "one undo step takes it away");
}

#[test]
fn vis_88_a_click_goes_back_to_select_and_shift_click_keeps_placing() {
    let truss = Tool::Place(Placing::Kind("Truss"));
    let mut t = Tools::default();
    t.pick(truss);
    t.placed(true);
    assert_eq!(t.tool(), truss, "⇧-click: the next one");
    t.placed(false);
    assert_eq!(t.tool(), Tool::Select, "a click: back to Select");
}

// ---- VIS-89: the hint ----------------------------------------------------------------------

#[test]
fn vis_89_a_hint_for_every_tool_but_select() {
    assert_eq!(hint(Tool::Select, false, None), None, "a clean screen");
    assert_eq!(
        hint(Tool::Orbit, false, None).as_deref(),
        Some("Drag to orbit · Esc for Select")
    );
    assert_eq!(
        hint(Tool::Orbit, true, None).as_deref(),
        Some("Drag to pan · Esc for Select"),
        "Orbit pans in an orthographic view"
    );
    assert_eq!(
        hint(Tool::Pan, false, None).as_deref(),
        Some("Drag to pan · Esc for Select")
    );
    assert_eq!(
        hint(Tool::Zoom, false, None).as_deref(),
        Some("Drag up to zoom in · Esc for Select")
    );
}

#[test]
fn vis_89_placing_names_the_part_and_the_surface_under_it() {
    let deck = Tool::Place(Placing::Kind("Deck"));
    let click = "Click to place a Deck · Shift-click to place more · Esc to stop";
    assert_eq!(
        hint(deck, false, None).as_deref(),
        Some(click),
        "no spot yet"
    );
    let s = stage();
    let on_deck = spot(&s, [0.0, 2.0, 5.0], DOWN, ViewType::Perspective, None);
    assert_eq!(
        hint(deck, false, on_deck.as_ref()),
        Some(format!("{click} · On Deck 2"))
    );
    let floor = spot(&s, [0.0, -8.0, 5.0], DOWN, ViewType::Perspective, None);
    assert_eq!(
        hint(deck, true, floor.as_ref()),
        Some(format!("{click} · On the floor"))
    );
    let led = hint(Tool::Place(Placing::Kind("LED wall")), false, None).unwrap();
    assert!(led.starts_with("Click to place an LED wall · "), "{led}");
    let stairs = hint(Tool::Place(Placing::Kind("Stairs")), false, None).unwrap();
    assert!(stairs.starts_with("Click to place Stairs · "), "{stairs}");
    let model = hint(Tool::Place(Placing::Model), false, None).unwrap();
    assert!(model.starts_with("Click to place the model · "), "{model}");
}

// ---- FIX-92: a model stands on the middle of its base ------------------------------------------

/// A glTF whose one mesh spans `lo` … `hi` (glTF axes, y up), with `rest` (its scenes and nodes).
fn gltf(lo: [f32; 3], hi: [f32; 3], rest: &str) -> Vec<u8> {
    format!(
        r#"{{"asset":{{"version":"2.0"}},"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
        "accessors":[{{"componentType":5126,"count":3,"type":"VEC3","min":{lo:?},"max":{hi:?}}}]{rest}}}"#
    )
    .into_bytes()
}

/// Where the model's box stands on the stage when it is placed at `at`: its base's middle.
fn base(model: &[u8], at: [f32; 3]) -> [f32; 3] {
    let bounds = mesh_bounds(model, 1.0).unwrap();
    let (lo, hi) = bounds;
    let o = model_at(at, bounds);
    [
        o[0] + (lo[0] + hi[0]) / 2.0,
        o[1] + (lo[1] + hi[1]) / 2.0,
        o[2] + lo[2],
    ]
}

fn stands(a: [f32; 3], b: [f32; 3]) {
    assert!(
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4),
        "{a:?}, want {b:?}"
    );
}

const AT: [f32; 3] = [1.5, 2.0, 0.6];

#[test]
fn vis_88_a_model_with_its_origin_at_its_centre_stands_on_the_spot() {
    // 1 wide, 2 high, 3 deep: it sank 1 m into the deck.
    let m = gltf([-0.5, -1.0, -1.5], [0.5, 1.0, 1.5], "");
    stands(model_at(AT, mesh_bounds(&m, 1.0).unwrap()), [1.5, 2.0, 1.6]);
    stands(base(&m, AT), AT);
}

#[test]
fn vis_88_a_model_with_its_origin_at_a_corner_stands_under_the_pointer() {
    // glTF x 0 … 1, up 0 … 2, z 0 … 3: on the stage x 0 … 1, y −3 … 0, z 0 … 2.
    let m = gltf([0.0, 0.0, 0.0], [1.0, 2.0, 3.0], "");
    stands(model_at(AT, mesh_bounds(&m, 1.0).unwrap()), [1.0, 3.5, 0.6]);
    stands(base(&m, AT), AT);
}

#[test]
fn vis_88_a_model_with_its_origin_at_its_bases_middle_is_not_moved() {
    let m = gltf([-0.5, 0.0, -1.5], [0.5, 2.0, 1.5], "");
    stands(model_at(AT, mesh_bounds(&m, 1.0).unwrap()), AT);
}

#[test]
fn vis_88_a_models_nodes_count_in_its_bounds() {
    // The mesh is centred, but its node lifts it 1 m: it already stands on its base.
    let mesh = |nodes: &str| {
        gltf(
            [-0.5, -1.0, -1.5],
            [0.5, 1.0, 1.5],
            &format!(r#","scenes":[{{"nodes":[0]}}],"nodes":{nodes}"#),
        )
    };
    let lifted = mesh(r#"[{"mesh":0,"translation":[0,1,0]}]"#);
    stands(model_at(AT, mesh_bounds(&lifted, 1.0).unwrap()), AT);
    // A parent that scales by 2 and moves 4 along x, its child turned a quarter about glTF's y
    // (3 m wide, 1 m deep) : x 1 … 7, y −1 … 1, z −2 … 2.
    let turned = r#"[{"children":[1],"matrix":[2,0,0,0, 0,2,0,0, 0,0,2,0, 4,0,0,1]},
        {"mesh":0,"rotation":[0,0.70710678,0,0.70710678]}]"#;
    let (lo, hi) = mesh_bounds(&mesh(turned), 1.0).unwrap();
    stands(lo, [1.0, -1.0, -2.0]);
    stands(hi, [7.0, 1.0, 2.0]);
    // A node's own scale, with its translation and the part's scale: z (1 ± 3) × 0.5.
    let scaled = mesh(r#"[{"mesh":0,"translation":[0,1,0],"scale":[1,3,1]}]"#);
    let (lo, hi) = mesh_bounds(&scaled, 0.5).unwrap();
    stands(lo, [-0.25, -0.75, -1.0]);
    stands(hi, [0.25, 0.75, 2.0]);
    // A damaged file whose nodes hold each other ends.
    let ring = mesh(r#"[{"mesh":0,"children":[1]},{"children":[0]}]"#);
    assert!(mesh_bounds(&ring, 1.0).is_some());
}
