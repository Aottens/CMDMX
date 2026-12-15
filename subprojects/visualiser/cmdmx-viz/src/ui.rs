//! VIS-63, VIS-64 (V3f): the sidebar of icons and the inspector of the selection's numbers (click a
//! field, type, Return sends, Esc cancels); VIS-86, VIS-87: the tools and Add's list in the sidebar,
//! ⌫ removing parts. Every decision is `cmdmx_scene`'s (`SIDEBAR`, `ADD_LIST`, `inspector`, `typed`);
//! this draws it and keeps the 3D window from seeing a click that is meant for the UI.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use cmdmx_scene::{
    handle, inspector, placing, typed, Action, Inspector, Item, Quality, Tool, ADD_LIST, CAPTION,
    NOT_SHARED, SIDEBAR, TOOLTIP_DELAY, TURN_STEPS,
};

use crate::camera::ViewDeck;
use crate::edit::{self, note, Edit, Port};
use crate::split::{points, Split};
use crate::tools::Tools;
use crate::{server, Current, Link};

pub const SIDEBAR_WIDTH: f32 = 48.0;
const INSPECTOR_WIDTH: f32 = 300.0;
/// VIS-64: the inspector is worked out this often (seconds); typing shows at once.
const INSPECTOR_EVERY: f32 = 0.1;
pub(crate) const ACCENT: Color = Color::srgb(1.0, 0.6, 0.15);
const LIT: Color = Color::srgba(0.3, 0.3, 0.36, 0.9);
pub(crate) const TEXT: Color = Color::srgb(0.85, 0.85, 0.88);
pub(crate) const DIM: Color = Color::srgb(0.55, 0.55, 0.6);
pub(crate) const BACK: Color = Color::srgba(0.05, 0.05, 0.07, 0.88);
pub(crate) const BUTTON: Color = Color::srgba(0.18, 0.18, 0.22, 0.9);
const EDITING: Color = Color::srgb(0.25, 0.2, 0.08);

/// What a click on a node does.
#[derive(Component, Clone, Copy)]
pub enum Click {
    /// VIS-63: entry `.0` of `SIDEBAR`.
    Side(usize),
    Field(&'static str),
    /// VIS-50: the turn step, degrees.
    Step(f32),
    /// VIS-87: row `.0` of `ADD_LIST`.
    List(usize),
    /// VIS-68: the heading of view `.0`.
    Heading(usize),
    /// VIS-68: the list's choice of type `.1` for view `.0`.
    Type(usize, cmdmx_scene::ViewType),
}

/// VIS-63: the icon font.
#[derive(Resource)]
pub struct IconFont(pub Handle<Font>);

/// VIS-64: where the light comes from, said in the inspector.
#[derive(Resource)]
pub struct LightFrom(pub String);

/// VIS-63: the inspector shows (not saved; it starts shown).
#[derive(Resource)]
pub struct Inspect(pub bool);

impl Default for Inspect {
    fn default() -> Self {
        Inspect(true)
    }
}

/// The sidebar's entry `.0`: the node, its icon text, the small value text under the icon.
#[derive(Component)]
pub struct Side(usize);
#[derive(Component)]
pub struct Icon(usize);
#[derive(Component)]
pub struct Value(usize);
/// VIS-87: Add's list, and a row of it.
#[derive(Component)]
pub struct ListRoot;
#[derive(Component)]
pub struct Row;
/// VIS-63: the tooltip, and the text in it.
#[derive(Component)]
pub struct Tip;
#[derive(Component)]
pub struct TipText;

/// A node that belongs to the UI: a press that starts on it never reaches the 3D window.
#[derive(Component)]
pub struct Hot;

/// Whether the pointer is over the UI now, and whether the left press under way started there.
#[derive(Resource, Default)]
pub struct Over {
    now: bool,
    pub pressed: bool,
}

impl Over {
    /// Whether the pointer is over the UI now.
    pub fn now(&self) -> bool {
        self.now
    }
}

/// VIS-64 (FIX-88): the inspector's root node.
#[derive(Component)]
pub struct InspectorRoot;

/// VIS-64 (FIX-88): the inspector's scroll offset (logical px), kept across its rebuilds and reset
/// when the heading changes (another selection).
#[derive(Resource, Default)]
pub struct InspectorScroll {
    heading: String,
    y: f32,
}

/// Logical pixels one wheel line scrolls the inspector.
const SCROLL_LINE: f32 = 20.0;

/// VIS-64 (FIX-88): the wheel scrolls the inspector while the pointer is over it.
pub fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    mut at: ResMut<InspectorScroll>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut root: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<InspectorRoot>>,
) {
    let by: f32 = wheel
        .read()
        .map(|w| {
            -w.y * match w.unit {
                MouseScrollUnit::Line => SCROLL_LINE,
                MouseScrollUnit::Pixel => 1.0,
            }
        })
        .sum();
    let (Some(cursor), Ok((node, t, mut pos))) =
        (window.physical_cursor_position(), root.single_mut())
    else {
        return;
    };
    if !node.contains_point(*t, cursor) {
        return;
    }
    if by == 0.0 {
        return;
    }
    let k = node.inverse_scale_factor();
    at.y = cmdmx_scene::scroll(at.y, by, node.content_size().y * k, node.size().y * k);
    pos.y = at.y;
}

/// The field being typed in; no other key shortcut fires meanwhile.
#[derive(Resource, Default)]
pub struct Typing {
    field: Option<&'static str>,
    text: String,
}

impl Typing {
    pub fn active(&self) -> bool {
        self.field.is_some()
    }
}

/// VIS-87: a model the import dialog read, to be placed.
pub struct Model {
    pub name: String,
    pub file: String,
    pub bytes: Vec<u8>,
}

/// The import dialog runs on a thread of its own and answers the model it read; `pending` is the
/// model being placed.
#[derive(Resource)]
pub struct Import {
    tx: Sender<Model>,
    rx: Mutex<Receiver<Model>>,
    busy: Arc<AtomicBool>,
    pub pending: Option<Model>,
}

impl Default for Import {
    fn default() -> Self {
        let (tx, rx) = channel();
        Import {
            tx,
            rx: Mutex::new(rx),
            busy: Arc::default(),
            pending: None,
        }
    }
}

pub fn setup(mut commands: Commands, font: Res<IconFont>) {
    commands
        .spawn((
            Hot,
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                height: percent(100),
                width: px(SIDEBAR_WIDTH),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BACK),
        ))
        .with_children(|bar| {
            let mut group = 0;
            for (i, e) in SIDEBAR.iter().enumerate() {
                // A line between the groups; the inspector's group sits at the bottom.
                if e.group != group {
                    bar.spawn((
                        Node {
                            width: px(32),
                            height: px(1),
                            margin: UiRect::vertical(px(4)),
                            ..default()
                        },
                        BackgroundColor(DIM),
                    ));
                    if e.action == Action::Inspector {
                        bar.spawn(Node {
                            flex_grow: 1.0,
                            ..default()
                        });
                    }
                    group = e.group;
                }
                bar.spawn((
                    Click::Side(i),
                    Side(i),
                    Node {
                        width: px(SIDEBAR_WIDTH),
                        height: px(SIDEBAR_WIDTH),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|entry| {
                    entry.spawn((
                        Icon(i),
                        Text::new(e.icon.to_string()),
                        TextFont {
                            font: font.0.clone().into(),
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(TEXT),
                    ));
                    if matches!(e.action, Action::House | Action::Haze | Action::Quality) {
                        entry.spawn((Value(i), text("", 11.0, DIM)));
                    }
                });
            }
        });
    // VIS-87: Add's list, beside the sidebar; its top follows the Add entry.
    commands
        .spawn((
            ListRoot,
            Hot,
            Node {
                position_type: PositionType::Absolute,
                left: px(SIDEBAR_WIDTH),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(BACK),
            GlobalZIndex(5),
        ))
        .with_children(|list| {
            for (i, e) in ADD_LIST.iter().enumerate() {
                list.spawn((
                    Click::List(i),
                    Row,
                    Node {
                        width: px(170),
                        height: px(32),
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        padding: UiRect::horizontal(px(12)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|row| {
                    row.spawn((
                        Text::new(e.icon.to_string()),
                        TextFont {
                            font: font.0.clone().into(),
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(TEXT),
                    ));
                    row.spawn(text(e.name, 14.0, TEXT));
                });
            }
        });
    commands
        .spawn((
            Tip,
            Node {
                position_type: PositionType::Absolute,
                left: px(SIDEBAR_WIDTH + 4.0),
                padding: UiRect::axes(px(8), px(4)),
                ..default()
            },
            BackgroundColor(BACK),
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .with_child((TipText, text("", 14.0, TEXT)));
}

/// VIS-63: the pointer over an entry lights it; after `TOOLTIP_DELAY` seconds its tooltip shows; a toggle
/// that is on draws its icon in the accent colour; the levels show under their icons.
pub fn sidebar(
    cur: Res<Current>,
    inspect: Res<Inspect>,
    split: Res<Split>,
    tools: Res<Tools>,
    time: Res<Time>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut entries: Query<
        (
            &Side,
            &ComputedNode,
            &UiGlobalTransform,
            &mut BackgroundColor,
        ),
        Without<Row>,
    >,
    mut rows: Query<
        (&ComputedNode, &UiGlobalTransform, &mut BackgroundColor),
        (With<Row>, Without<Side>),
    >,
    mut list: Single<&mut Node, (With<ListRoot>, Without<Tip>)>,
    mut icons: Query<(&Icon, &mut TextColor)>,
    mut values: Query<(&Value, &mut Text), Without<TipText>>,
    mut tip: Single<(&mut Node, &mut Visibility), (With<Tip>, Without<ListRoot>)>,
    mut tip_text: Single<&mut Text, With<TipText>>,
    mut since: Local<(Option<usize>, f32)>,
) {
    let at = window.physical_cursor_position();
    let mut hover = None;
    let mut add_y = None;
    for (Side(i), n, t, mut back) in &mut entries {
        let over = at.is_some_and(|at| n.contains_point(*t, at));
        let want = if over { LIT } else { Color::NONE };
        if back.0 != want {
            back.0 = want;
        }
        if over {
            hover = Some((*i, t.translation.y * n.inverse_scale_factor()));
        }
        if SIDEBAR.get(*i).is_some_and(|e| e.action == Action::AddList) {
            add_y = Some(t.translation.y * n.inverse_scale_factor());
        }
    }
    // VIS-87: the list shows beside the Add entry while it is open; a row lights under the pointer.
    let (display, top) = (
        if tools.list_open() {
            Display::Flex
        } else {
            Display::None
        },
        px(add_y.unwrap_or(0.0) - SIDEBAR_WIDTH / 2.0),
    );
    if list.display != display {
        list.display = display;
    }
    if list.top != top {
        list.top = top;
    }
    for (n, t, mut back) in &mut rows {
        let want = if at.is_some_and(|at| n.contains_point(*t, at)) {
            LIT
        } else {
            Color::NONE
        };
        if back.0 != want {
            back.0 = want;
        }
    }
    let now = time.elapsed_secs();
    if since.0 != hover.map(|h| h.0) {
        *since = (hover.map(|h| h.0), now);
    }
    let on = |a: Action| match a {
        Action::Numbers => cur.stage.numbers(),
        Action::Inspector => inspect.0,
        Action::Layout(l) => split.views.layout() == l,
        Action::Tool(t) => tools.tool() == t,
        Action::AddList => tools.list_open() || matches!(tools.tool(), Tool::Place(_)),
        _ => false,
    };
    for (Icon(i), mut c) in &mut icons {
        let lit = SIDEBAR.get(*i).is_some_and(|e| on(e.action));
        let want = TextColor(if lit { ACCENT } else { TEXT });
        if *c != want {
            *c = want;
        }
    }
    for (Value(i), mut t) in &mut values {
        let want = match SIDEBAR.get(*i).map(|e| e.action) {
            Some(Action::House) => format!("{} %", cur.stage.house()),
            Some(Action::Haze) => format!("{} %", cur.stage.haze()),
            Some(Action::Quality) => match cur.stage.quality() {
                Quality::Full => "Full".into(),
                Quality::Fast => "Fast".into(),
            },
            _ => String::new(),
        };
        if t.0 != want {
            t.0 = want;
        }
    }
    // VIS-87: no tooltip over Add's open list.
    let shown = hover.filter(|_| now - since.1 >= TOOLTIP_DELAY && !tools.list_open());
    let (node, vis) = &mut *tip;
    if let Some((i, y)) = shown {
        if let Some(e) = SIDEBAR.get(i) {
            if tip_text.0 != e.tooltip() {
                tip_text.0 = e.tooltip();
            }
            node.top = px(y - 14.0);
        }
    }
    vis.set_if_neq(if shown.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

fn text(s: impl Into<String>, size: f32, colour: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(colour),
    )
}

/// The node under the physical point `at`, and whether the point is in its upper half.
fn under(
    nodes: &Query<(&ComputedNode, &UiGlobalTransform, &Click)>,
    at: Option<Vec2>,
) -> Option<(Click, bool)> {
    let at = at?;
    (nodes.iter())
        .find(|(n, t, _)| n.contains_point(**t, at))
        .map(|(_, t, c)| {
            (
                *c,
                t.try_inverse()
                    .is_some_and(|i| i.transform_point2(at).y < 0.0),
            )
        })
}

/// First of the frame, after `pull`: is the pointer over the panel or the buttons, and did the
/// press start there.
pub fn over(
    mut over: ResMut<Over>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    hot: Query<(&ComputedNode, &UiGlobalTransform), With<Hot>>,
) {
    let at = window.physical_cursor_position();
    over.now = at.is_some_and(|at| hot.iter().any(|(n, t)| n.contains_point(*t, at)));
    if mouse.just_pressed(MouseButton::Left) {
        over.pressed = over.now;
    } else if !mouse.pressed(MouseButton::Left) {
        over.pressed = false;
    }
}

/// A press on a button or a field; a press anywhere else ends typing.
pub fn click(
    mut edit: ResMut<Edit>,
    mut typing: ResMut<Typing>,
    cur: Res<Current>,
    link: Res<Link>,
    source: Res<LightFrom>,
    mut inspect: ResMut<Inspect>,
    mut import: ResMut<Import>,
    mut tools: ResMut<Tools>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    deck: Res<ViewDeck>,
    mut split: ResMut<Split>,
    window: Single<&Window, With<PrimaryWindow>>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform, &Click)>,
    mut closing: Local<bool>,
) {
    let read: Option<Model> = import
        .rx
        .try_lock()
        .ok()
        .and_then(|rx| rx.try_iter().last());
    if let Some(m) = read {
        import.pending = Some(m);
        tools.pick(Tool::Place(cmdmx_scene::Placing::Model));
    }
    // VIS-87: a pick closes the list when the button is let go, so a part can be dragged out of it.
    if mouse.just_released(MouseButton::Left) && std::mem::take(&mut *closing) {
        tools.close_list();
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let hit = under(&nodes, window.physical_cursor_position());
    typing.field = None;
    // A press anywhere but on a heading or its list closes the list.
    if !matches!(hit, Some((Click::Heading(_) | Click::Type(..), _))) {
        split.menu = None;
    }
    // VIS-87: a press anywhere but on Add or its list closes Add's list.
    let on_add = |c: &Click| match c {
        Click::List(_) => true,
        Click::Side(i) => SIDEBAR.get(*i).is_some_and(|e| e.action == Action::AddList),
        _ => false,
    };
    if !hit.as_ref().is_some_and(|(c, _)| on_add(c)) {
        tools.close_list();
    }
    let Some((hit, upper)) = hit else { return };
    match hit {
        Click::Field(f) => {
            let items = edit.selection.items();
            let shown = inspector(cur.scene.as_ref(), &cur.stage, items, &source.0)
                .sections
                .into_iter()
                .flat_map(|s| s.lines)
                .find(|l| l.field == Some(f))
                .and_then(|l| l.value);
            *typing = Typing {
                field: Some(f),
                text: shown.unwrap_or_default(),
            };
        }
        Click::Step(s) => edit.turn_step = s,
        Click::Heading(slot) => split.heading_click(slot, time.elapsed_secs()),
        Click::Type(slot, t) => {
            split.set_type(slot, t, &deck.0, &points(&cur));
            server::views(&link.0, split.views.layout(), split.views.types());
        }
        Click::List(i) => match ADD_LIST.get(i).map(|e| e.action) {
            Some(Action::Import) => {
                *closing = true;
                if !import.busy.swap(true, Ordering::SeqCst) {
                    let (shared, tx, busy) =
                        (link.0.clone(), import.tx.clone(), import.busy.clone());
                    std::thread::spawn(move || {
                        let done = catch_unwind(AssertUnwindSafe(|| import_model(&shared, &tx)));
                        busy.store(false, Ordering::SeqCst);
                        if done.is_err() {
                            note(&shared, "Import failed");
                        }
                    });
                }
            }
            Some(a) => {
                if let Some(t) = placing(a) {
                    *closing = true;
                    tools.pick(t);
                }
            }
            None => {}
        },
        Click::Side(i) => match SIDEBAR.get(i).map(|e| e.action) {
            Some(Action::House) => server::house(&link.0, upper),
            Some(Action::Haze) => server::haze(&link.0, upper),
            Some(Action::Quality) => server::quality(&link.0),
            Some(Action::Numbers) => server::numbers(&link.0),
            Some(Action::Inspector) => inspect.0 = !inspect.0,
            Some(Action::Layout(l)) => {
                split.set_layout(l, &deck.0, &points(&cur));
                server::views(&link.0, split.views.layout(), split.views.types());
            }
            Some(Action::Tool(t)) => tools.pick(t),
            // VIS-86: as **F** does.
            Some(Action::Frame) => {
                let slot = split.views.current();
                split.reframe(slot, &deck.0, &points(&cur));
            }
            Some(Action::AddList) => tools.toggle_list(),
            Some(Action::Add(_) | Action::Import) | None => {}
        },
    }
}

/// VIS-41, VIS-87: asks for a glTF file, reads it and answers its name, path and bytes; the model is
/// placed with a click (VIS-88).
#[cfg(target_os = "macos")]
fn import_model(shared: &Mutex<crate::Shared>, tx: &Sender<Model>) {
    use std::path::PathBuf;
    // FIX-62: osascript cannot take the keyboard, so its own dialog opened behind the window's focus. Finder shows
    // it in front instead; hiding Finder afterwards gives the keyboard back to this window (and hides Finder's
    // windows until it is clicked again).
    let script = r#"tell application "Finder"
        activate
        try
            set p to POSIX path of (choose file of type {"glb","gltf"} with prompt "Import a glTF model")
        on error
            set p to ""
        end try
        set visible to false
    end tell
    return p"#;
    let out = std::process::Command::new("osascript")
        .args(["-e", script])
        .output();
    // Cancelled (an empty answer) does nothing.
    let Some(path) = out
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|p| !p.is_empty())
    else {
        return;
    };
    let path = PathBuf::from(path);
    let Ok(bytes) = std::fs::read(&path) else {
        return note(shared, &format!("Cannot read {}", path.display()));
    };
    let name = path
        .file_stem()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let file = path.to_string_lossy().into_owned();
    let _ = tx.send(Model { name, file, bytes });
}

#[cfg(not(target_os = "macos"))]
fn import_model(shared: &Mutex<crate::Shared>, _: &Sender<Model>) {
    note(shared, "Import needs macOS");
}

/// ⌫ (or Delete) removes the selected parts in one undo step; fixtures stay.
pub fn remove(
    keys: Res<ButtonInput<KeyCode>>,
    typing: Res<Typing>,
    mut edit: ResMut<Edit>,
    link: Res<Link>,
) {
    if typing.active() || !keys.any_just_pressed([KeyCode::Backspace, KeyCode::Delete]) {
        return;
    }
    let items = edit.selection.items().to_vec();
    let ids: Vec<String> = (items.iter())
        .filter_map(|i| match i {
            Item::Part(id) => Some(id.clone()),
            _ => None,
        })
        .collect();
    if ids.is_empty() {
        return;
    }
    match server::remove_each(&link.0, &ids) {
        Ok(()) => {
            edit.selection.clear();
            for i in items.into_iter().filter(|i| matches!(i, Item::Fixture(_))) {
                edit.selection.click(Some(i), true);
            }
        }
        Err(e) => note(&link.0, &e),
    }
}

/// Typing in the field: characters, ⌫, Return sends, Esc cancels.
pub fn typing_keys(
    mut events: MessageReader<KeyboardInput>,
    mut typing: ResMut<Typing>,
    edit: Res<Edit>,
    cur: Res<Current>,
    link: Res<Link>,
    port: Res<Port>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let command = keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
    for ev in events.read() {
        let Some(field) = typing.field.filter(|_| ev.state == ButtonState::Pressed) else {
            continue;
        };
        match ev.key_code {
            KeyCode::Escape => typing.field = None,
            KeyCode::Backspace => {
                typing.text.pop();
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let items = edit.selection.items();
                match typed(cur.scene.as_ref(), &cur.stage, items, field, &typing.text) {
                    Err(e) => note(&link.0, &e),
                    Ok(t) => {
                        if !t.parts.is_empty() {
                            if let Err(e) = server::edit_each(&link.0, t.parts) {
                                note(&link.0, &e);
                            }
                        }
                        if let Some(cmd) = t.place {
                            edit::send_place(link.0.clone(), port.0, cmd);
                        }
                    }
                }
                typing.field = None;
            }
            _ if !command => {
                let t = ev.text.as_deref().unwrap_or_default();
                typing.text.extend(t.chars().filter(|c| !c.is_control()));
            }
            _ => {}
        }
    }
}

/// What the inspector last showed: its entity, the rows, the field being typed in, the turn step.
type Shown = Option<(
    Entity,
    Inspector,
    Option<(&'static str, String)>,
    Option<f32>,
)>;

/// VIS-64: the inspector follows the selection and the data; it is worked out ten times a second at most
/// (typing shows at once) and built again whenever what it shows changes.
pub fn sync(
    mut commands: Commands,
    edit: Res<Edit>,
    cur: Res<Current>,
    port: Res<Port>,
    source: Res<LightFrom>,
    inspect: Res<Inspect>,
    time: Res<Time>,
    mut typing: ResMut<Typing>,
    mut scrolled: ResMut<InspectorScroll>,
    mut shown: Local<Shown>,
    mut last: Local<f32>,
) {
    if !inspect.0 {
        typing.field = None;
        if let Some((e, ..)) = shown.take() {
            commands.entity(e).despawn();
        }
        return;
    }
    // VIS-50: the turn step is shown while the selection has a handle.
    let step = handle(
        cur.scene.as_ref(),
        &cur.stage,
        edit.selection.items(),
        port.0.is_some(),
    )
    .map(|_| edit.turn_step);
    let editing = typing.field.map(|f| (f, typing.text.clone()));
    let due = time.elapsed_secs() - *last >= INSPECTOR_EVERY;
    let moved = shown
        .as_ref()
        .is_none_or(|(_, _, e, s)| *e != editing || *s != step);
    if !due && !moved {
        return;
    }
    *last = time.elapsed_secs();
    let want = inspector(
        cur.scene.as_ref(),
        &cur.stage,
        edit.selection.items(),
        &source.0,
    );
    // A field that is no longer in the rows ends typing.
    let has = |f| {
        want.sections
            .iter()
            .any(|s| s.lines.iter().any(|l| l.field == Some(f)))
    };
    if typing.field.is_some_and(|f| !has(f)) {
        typing.field = None;
        return;
    }
    if shown
        .as_ref()
        .is_some_and(|(_, i, e, s)| *i == want && *e == editing && *s == step)
    {
        return;
    }
    if let Some((e, ..)) = shown.take() {
        commands.entity(e).despawn();
    }
    if scrolled.heading != want.heading {
        scrolled.heading = want.heading.clone();
        scrolled.y = 0.0;
    }
    let root = commands
        .spawn((
            Hot,
            InspectorRoot,
            GlobalZIndex(5),
            ScrollPosition(Vec2::new(0.0, scrolled.y)),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                right: px(0),
                height: percent(100),
                width: px(INSPECTOR_WIDTH),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                row_gap: px(2),
                ..default()
            },
            BackgroundColor(BACK),
        ))
        .with_children(|root| {
            root.spawn((
                text(want.heading.clone(), 18.0, TEXT),
                Node {
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            for section in &want.sections {
                root.spawn((
                    text(section.title, 12.0, DIM),
                    Node {
                        margin: UiRect::top(px(10)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                // VIS-64: a swatch per cell, drawn as small chips that wrap, so many cells fit.
                let cell =
                    |l: &&cmdmx_scene::Line| l.label.starts_with("Cell ") && l.swatch.is_some();
                for l in section.lines.iter().filter(|l| !cell(l)) {
                    let mine = (editing.as_ref()).filter(|(f, _)| l.field.is_some_and(|g| g == *f));
                    // FIX-88: a value is cut to its line, but the stage's unplaced list keeps its
                    // numbers and wraps (VIS-64).
                    let whole = l.label == CAPTION;
                    let cut = |v: String| {
                        if whole {
                            v
                        } else {
                            cmdmx_scene::fit(&l.label, &v)
                        }
                    };
                    let value = match (mine, &l.value) {
                        (Some((_, t)), _) => format!("{t}|"),
                        (None, Some(v)) if l.unit.is_empty() => cut(v.clone()),
                        (None, Some(v)) => cut(format!("{v} {}", l.unit)),
                        (None, None) => NOT_SHARED.to_string(),
                    };
                    let mut line = root.spawn((
                        Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            flex_shrink: 0.0,
                            padding: UiRect::axes(px(4), px(2)),
                            ..default()
                        },
                        BackgroundColor(match (mine, l.field) {
                            (Some(_), _) => EDITING,
                            (None, Some(_)) => BUTTON,
                            (None, None) => Color::NONE,
                        }),
                    ));
                    if let Some(f) = l.field {
                        line.insert(Click::Field(f));
                    }
                    line.with_children(|line| {
                        line.spawn(text(l.label.clone(), 14.0, DIM));
                        line.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(6),
                            ..default()
                        })
                        .with_children(|v| {
                            if let Some([r, g, b]) = l.swatch {
                                v.spawn((
                                    Node {
                                        width: px(12),
                                        height: px(12),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(r, g, b)),
                                ));
                            }
                            let mut t = v.spawn(text(value, 14.0, TEXT));
                            if !whole {
                                t.insert(TextLayout::default().with_no_wrap());
                            }
                        });
                    });
                }
                let cells: Vec<_> = section.lines.iter().filter(cell).collect();
                if !cells.is_empty() {
                    root.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        flex_shrink: 0.0,
                        column_gap: px(8),
                        row_gap: px(4),
                        padding: UiRect::axes(px(4), px(2)),
                        ..default()
                    })
                    .with_children(|wrap| {
                        for l in cells {
                            let [r, g, b] = l.swatch.unwrap_or_default();
                            let n = l.label.trim_start_matches("Cell ").to_string();
                            wrap.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(3),
                                ..default()
                            })
                            .with_children(|chip| {
                                chip.spawn((
                                    Node {
                                        width: px(12),
                                        height: px(12),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(r, g, b)),
                                ));
                                chip.spawn(text(n, 12.0, DIM));
                            });
                        }
                    });
                }
                // VIS-50: the turn step goes with the place, so a fixture with many cells cannot push it off.
                if section.title == "Place" {
                    if let Some(now) = step {
                        root.spawn(Node {
                            column_gap: px(4),
                            flex_shrink: 0.0,
                            padding: UiRect::axes(px(4), px(2)),
                            margin: UiRect::top(px(10)),
                            ..default()
                        })
                        .with_children(|line| {
                            line.spawn(text("turn step", 14.0, DIM));
                            for s in TURN_STEPS {
                                line.spawn((
                                    Click::Step(s),
                                    Node {
                                        padding: UiRect::axes(px(6), px(2)),
                                        ..default()
                                    },
                                    BackgroundColor(if s == now { EDITING } else { BUTTON }),
                                ))
                                .with_child(text(
                                    format!("{s}"),
                                    14.0,
                                    TEXT,
                                ));
                            }
                        });
                    }
                }
            }
        })
        .id();
    *shown = Some((root, want, editing, step));
}
