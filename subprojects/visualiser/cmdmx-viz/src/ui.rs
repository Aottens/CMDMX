//! VIS-40, VIS-41 (V3b): the panel of the selection's numbers (click a field, type, Return sends,
//! Esc cancels), the row of buttons that add a part or import a model, and ⌫ removing parts.
//! Every decision is `cmdmx_scene`'s (`panel`, `typed`, `new_part`, `landing`); this draws it and
//! keeps the 3D window from seeing a click that is meant for the panel.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use bevy::input::keyboard::KeyboardInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use cmdmx_scene::{
    handle, landing, new_part, panel, typed, Item, Panel, ADDABLE, NOT_SHARED, TURN_STEPS,
};

use crate::camera::SnapCam;
use crate::edit::{self, note, Edit, Port};
use crate::view::to_plan;
use crate::{server, Current, Link};

const PANEL_WIDTH: f32 = 260.0;
const IMPORT: &str = "Import model…";
const TEXT: Color = Color::srgb(0.85, 0.85, 0.88);
const DIM: Color = Color::srgb(0.55, 0.55, 0.6);
const BACK: Color = Color::srgba(0.05, 0.05, 0.07, 0.88);
const BUTTON: Color = Color::srgba(0.18, 0.18, 0.22, 0.9);
const EDITING: Color = Color::srgb(0.25, 0.2, 0.08);

/// What a click on a node does.
#[derive(Component, Clone, Copy)]
pub enum Click {
    Add(&'static str),
    Import,
    Field(&'static str),
    /// VIS-50: the turn step, degrees.
    Step(f32),
    /// VIS-60: the house light one step up (`true`) or down.
    House(bool),
    /// VIS-77: the haze one step up (`true`) or down.
    Haze(bool),
}

/// VIS-60: the text showing the house light level.
#[derive(Component)]
pub struct HouseLabel;

/// VIS-77: the text showing the haze level.
#[derive(Component)]
pub struct HazeLabel;

/// A node that belongs to the UI: a press that starts on it never reaches the 3D window.
#[derive(Component)]
pub struct Hot;

#[derive(Component)]
struct PanelRoot;

/// Whether the pointer is over the UI now, and whether the left press under way started there.
#[derive(Resource, Default)]
pub struct Over {
    now: bool,
    pub pressed: bool,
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

/// The import dialog runs on a thread of its own and answers the id of the part it added.
#[derive(Resource)]
pub struct Import {
    tx: Sender<String>,
    rx: Mutex<Receiver<String>>,
    busy: Arc<AtomicBool>,
}

impl Default for Import {
    fn default() -> Self {
        let (tx, rx) = channel();
        Import {
            tx,
            rx: Mutex::new(rx),
            busy: Arc::default(),
        }
    }
}

pub fn setup(mut commands: Commands) {
    commands
        .spawn((
            Hot,
            Node {
                position_type: PositionType::Absolute,
                top: px(34),
                left: px(8),
                column_gap: px(4),
                ..default()
            },
        ))
        .with_children(|row| {
            for label in ADDABLE.into_iter().chain([IMPORT]) {
                let click = if label == IMPORT {
                    Click::Import
                } else {
                    Click::Add(label)
                };
                row.spawn((
                    click,
                    Node {
                        padding: UiRect::axes(px(8), px(4)),
                        ..default()
                    },
                    BackgroundColor(BUTTON),
                ))
                .with_child(text(label, 14.0, TEXT));
            }
            for haze in [false, true] {
                for (label, up) in [("-", false), ("+", true)] {
                    let click = if haze {
                        Click::Haze(up)
                    } else {
                        Click::House(up)
                    };
                    let node = (
                        click,
                        Node {
                            padding: UiRect::axes(px(8), px(4)),
                            ..default()
                        },
                        BackgroundColor(BUTTON),
                    );
                    if up {
                        let shown = (
                            text(if haze { "Haze 50 %" } else { "House 30 %" }, 14.0, TEXT),
                            Node {
                                padding: UiRect::axes(px(4), px(4)),
                                ..default()
                            },
                        );
                        if haze {
                            row.spawn((HazeLabel, shown));
                        } else {
                            row.spawn((HouseLabel, shown));
                        }
                    }
                    row.spawn(node).with_child(text(label, 14.0, TEXT));
                }
            }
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

/// The node under the physical point `at`.
fn under(
    nodes: &Query<(&ComputedNode, &UiGlobalTransform, &Click)>,
    at: Option<Vec2>,
) -> Option<Click> {
    let at = at?;
    (nodes.iter())
        .find(|(n, t, _)| n.contains_point(**t, at))
        .map(|(_, _, c)| *c)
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
    import: Res<Import>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), (With<Camera3d>, Without<SnapCam>)>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform, &Click)>,
) {
    if let Ok(rx) = import.rx.try_lock() {
        while let Ok(id) = rx.try_recv() {
            edit.selection.click(Some(Item::Part(id)), false);
        }
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let hit = under(&nodes, window.physical_cursor_position());
    typing.field = None;
    // Where the middle of the view lands.
    let (cam, at) = *camera;
    let point = || {
        let r = cam
            .viewport_to_world(at, window.size() / 2.0)
            .ok()
            .map(|r| (to_plan(r.origin), to_plan(*r.direction)))?;
        Some(landing(&cur.stage, r.0, r.1))
    };
    match hit {
        Some(Click::Field(f)) => {
            let shown = panel(cur.scene.as_ref(), &cur.stage, edit.selection.items())
                .and_then(|p| p.rows.into_iter().find(|r| r.field == f))
                .and_then(|r| r.value);
            *typing = Typing {
                field: Some(f),
                text: shown.unwrap_or_default(),
            };
        }
        Some(Click::Step(s)) => edit.turn_step = s,
        Some(Click::House(up)) => server::house(&link.0, up),
        Some(Click::Haze(up)) => server::haze(&link.0, up),
        Some(Click::Add(label)) => {
            let id = uuid::Uuid::new_v4().to_string();
            let part = point().and_then(|p| new_part(label, id.clone(), p));
            match part.map(|p| server::add(&link.0, p, None)) {
                Some(Ok(())) => edit.selection.click(Some(Item::Part(id)), false),
                Some(Err(e)) => note(&link.0, &e),
                None => note(&link.0, &format!("Cannot add a {label} here")),
            }
        }
        Some(Click::Import) => {
            let at = point().unwrap_or_default();
            if !import.busy.swap(true, Ordering::SeqCst) {
                let (shared, tx, busy) = (link.0.clone(), import.tx.clone(), import.busy.clone());
                std::thread::spawn(move || {
                    let done = catch_unwind(AssertUnwindSafe(|| import_model(&shared, &tx, at)));
                    busy.store(false, Ordering::SeqCst);
                    if done.is_err() {
                        note(&shared, "Import failed");
                    }
                });
            }
        }
        None => {}
    }
}

/// VIS-41: asks for a glTF file, adds it as a Mesh standing at `at` and answers its id.
#[cfg(target_os = "macos")]
fn import_model(shared: &Mutex<crate::Shared>, tx: &Sender<String>, at: [f32; 3]) {
    use cmdmx_scene::{Part, Shape};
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
    let id = uuid::Uuid::new_v4().to_string();
    let name = path
        .file_stem()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let part = Part {
        id: id.clone(),
        name,
        at: cmdmx_scene::At {
            x: at[0],
            y: at[1],
            z: at[2],
        },
        rot: 0.0,
        tilt: 0.0,
        roll: 0.0,
        colour: None,
        shape: Shape::Mesh {
            file: path.to_string_lossy().into_owned(),
            scale: 1.0,
        },
    };
    match server::add(shared, part, Some(bytes)) {
        Ok(()) => {
            let _ = tx.send(id);
        }
        Err(e) => note(shared, &e),
    }
}

#[cfg(not(target_os = "macos"))]
fn import_model(shared: &Mutex<crate::Shared>, _: &Sender<String>, _: [f32; 3]) {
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

/// VIS-60: the label follows the level.
pub fn house_label(cur: Res<Current>, mut label: Single<&mut Text, With<HouseLabel>>) {
    let want = format!("House {} %", cur.stage.house());
    if label.0 != want {
        label.0 = want;
    }
}

/// VIS-77: the label follows the level.
pub fn haze_label(cur: Res<Current>, mut label: Single<&mut Text, With<HazeLabel>>) {
    let want = format!("Haze {} %", cur.stage.haze());
    if label.0 != want {
        label.0 = want;
    }
}

/// The panel follows the selection and the data; it is built again whenever what it shows changes.
pub fn sync(
    mut commands: Commands,
    edit: Res<Edit>,
    cur: Res<Current>,
    port: Res<Port>,
    mut typing: ResMut<Typing>,
    mut shown: Local<Option<(Entity, Panel, Option<(&'static str, String)>, Option<f32>)>>,
) {
    let want = panel(cur.scene.as_ref(), &cur.stage, edit.selection.items());
    // VIS-50: the turn step is shown while the selection has a handle.
    let step = handle(
        cur.scene.as_ref(),
        &cur.stage,
        edit.selection.items(),
        port.0.is_some(),
    )
    .map(|_| edit.turn_step);
    let editing = typing.field.map(|f| (f, typing.text.clone()));
    if want.is_none() {
        typing.field = None;
    }
    let same = match (&*shown, &want) {
        (Some((_, p, e, s)), Some(w)) => p == w && *e == editing && *s == step,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    if let Some((e, ..)) = shown.take() {
        commands.entity(e).despawn();
    }
    let Some(p) = want else { return };
    let root = commands
        .spawn((
            PanelRoot,
            Hot,
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                right: px(0),
                height: percent(100),
                width: px(PANEL_WIDTH),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            },
            BackgroundColor(BACK),
        ))
        .with_children(|root| {
            root.spawn(text(p.title.clone(), 18.0, TEXT));
            for r in &p.rows {
                let mine = editing.as_ref().filter(|(f, _)| *f == r.field);
                let value = match (mine, &r.value) {
                    (Some((_, t)), _) => format!("{t}|"),
                    (None, Some(v)) => v.clone(),
                    (None, None) => NOT_SHARED.to_string(),
                };
                root.spawn((
                    Click::Field(r.field),
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(px(4), px(2)),
                        ..default()
                    },
                    BackgroundColor(if mine.is_some() { EDITING } else { Color::NONE }),
                ))
                .with_children(|line| {
                    line.spawn(text(r.field, 14.0, DIM));
                    line.spawn(text(value, 14.0, TEXT));
                });
            }
            if let Some(now) = step {
                root.spawn(Node {
                    column_gap: px(4),
                    padding: UiRect::axes(px(4), px(2)),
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
                        .with_child(text(format!("{s}"), 14.0, TEXT));
                    }
                });
            }
        })
        .id();
    *shown = Some((root, p, editing, step));
}
