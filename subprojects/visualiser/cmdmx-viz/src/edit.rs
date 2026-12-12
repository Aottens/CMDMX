//! VIS-37..39, VIS-42 (V3b): the window's hand on the stage. A click selects (⌘ adds), a drag of
//! a selected item moves the selection on the grid (⌥ up and down, ⌘ free, ⌃ not hung on a bar),
//! Esc clears. A move is drawn on the window's own copy as it goes; on release parts go to the
//! stage (one undo step) and fixtures to CMDMX (one `patch.place_each`).
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use cmdmx_scene::{
    drag_point, pick, place_each, Drag, Item, Moves, Scene, Selection, Stage, OWN_GRID,
};

use crate::camera::SnapCam;
use crate::ui::{Over, Typing};
use crate::view::{orientation, to_bevy, to_plan};
use crate::{lock, place, server, Current, Link, Shared};

/// Pixels the pointer may move and still be a click.
const CLICK: f32 = 4.0;
/// How long a released fixture is drawn where it was put, waiting for CMDMX to say so.
const FLIGHT: Duration = Duration::from_secs(3);

/// The daemon's IPC port inside CMDMX; `None` when CMDMXVIZ runs on its own (VIS-42).
#[derive(Resource)]
pub struct Port(pub Option<u16>);

/// The left button is down: where, on what, and whether it grabs the selection.
struct Press {
    at: Vec2,
    last: Vec2,
    hit: Option<Item>,
    /// On a selected item without ⇧: a drag moves the selection, it does not orbit.
    grab: bool,
    alt: bool,
    /// A grab that cannot drag (nothing to move): it still must not orbit.
    dead: bool,
}

/// A drag under way, with the data as it was when it started (the window's copy is drawn on).
struct Active {
    drag: Drag,
    anchor: [f32; 3],
    vertical: bool,
    start: [f32; 3],
    scene: Scene,
    stage: Arc<Stage>,
    key: Option<([f32; 3], bool)>,
    moves: Moves,
}

#[derive(Resource, Default)]
pub struct Edit {
    pub selection: Selection,
    press: Option<Press>,
    drag: Option<Active>,
    /// Fixtures released and sent, drawn at their target until CMDMX shows them there.
    flight: Option<(Vec<(u32, [f32; 3])>, Instant)>,
    /// What is drawn on the window's copy now, and the generation it was drawn on.
    shown: Moves,
    applied: u64,
}

impl Edit {
    /// The camera must not orbit or pan: the press is moving the selection.
    pub fn grabbing(&self) -> bool {
        self.drag.is_some() || self.press.as_ref().is_some_and(|p| p.grab)
    }
}

pub(crate) fn ray(
    camera: &Camera,
    at: &GlobalTransform,
    cursor: Vec2,
) -> Option<([f32; 3], [f32; 3])> {
    let r = camera.viewport_to_world(at, cursor).ok()?;
    Some((to_plan(r.origin), to_plan(*r.direction)))
}

fn place_of(scene: &Scene, stage: &Stage, item: &Item) -> Option<[f32; 3]> {
    match item {
        Item::Fixture(id) => scene.body(*id).map(|b| b.at),
        Item::Part(id) => {
            (stage.parts().iter().find(|p| p.id == *id)).map(|p| [p.at.x, p.at.y, p.at.z])
        }
    }
}

/// Says `text` in the status line (and brings the scene's own places back through `pull`).
pub(crate) fn note(shared: &Mutex<Shared>, text: &str) {
    let mut s = lock(shared);
    if s.edit_note != text {
        text.clone_into(&mut s.edit_note);
        s.generation += 1;
    }
}

/// Sends a place command to CMDMX on a thread of its own; a refusal goes to the status line.
pub(crate) fn send_place(shared: Arc<Mutex<Shared>>, port: Option<u16>, cmd: String) {
    std::thread::spawn(move || {
        let sent = catch_unwind(AssertUnwindSafe(|| place::place_each(port, &cmd)));
        if let Ok(Err(text)) = sent {
            let mut s = lock(&shared);
            s.edit_note = text;
            s.generation += 1;
        }
    });
}

/// Makes `pull` take the shared data again, which undoes what was drawn.
fn touch(link: &Link) {
    lock(&link.0).generation += 1;
}

/// Draws `m` on the window's copy only.
// ponytail: `rig::rebuild` respawns the rig whenever a place changes, so a snapped drag respawns
// at grid steps but a ⌘ free drag every frame it moves; upgrade: move the roots' transforms instead.
fn show(c: &mut Current, m: &Moves) {
    if let Some(s) = &mut c.scene {
        s.preview(&m.places);
    }
    if !m.parts.is_empty() {
        let parts = m.parts.iter().map(|p| (p.clone(), None)).collect();
        // A refused move is drawn as it was; the release is refused the same way.
        let _ = Arc::make_mut(&mut c.stage).edit_each(parts);
    }
}

/// VIS-38: the drag a press turns into once the pointer is away: `None` when there is nothing to
/// move (VIS-42: on its own, fixtures stay, with the note).
fn start(
    p: &Press,
    sel: &Selection,
    c: &Current,
    link: &Link,
    port: Option<u16>,
    ray: ([f32; 3], [f32; 3]),
) -> Option<Active> {
    let mut items = sel.items().to_vec();
    if port.is_none() && items.iter().any(|i| matches!(i, Item::Fixture(_))) {
        items.retain(|i| matches!(i, Item::Part(_)));
        note(&link.0, place::STANDALONE);
    }
    let scene = (c.scene.clone()).unwrap_or_else(|| Scene::new(c.stage.deck()));
    let grabbed = (p.hit.as_ref().filter(|h| items.contains(h))).or(items.first())?;
    let anchor = place_of(&scene, &c.stage, grabbed)?;
    let start = drag_point(ray.0, ray.1, anchor, p.alt)?;
    Some(Active {
        drag: Drag::new(items, anchor, p.alt),
        anchor,
        vertical: p.alt,
        start,
        scene,
        stage: c.stage.clone(),
        key: None,
        moves: Moves::default(),
    })
}

/// Once per frame, after `pull`: press, click, drag, release; and the drawing of a move on the
/// window's copy, which `pull` overwrites whenever the daemon's data moves on.
pub fn run(
    mut edit: ResMut<Edit>,
    mut cur: ResMut<Current>,
    link: Res<Link>,
    port: Res<Port>,
    ui: Res<Over>,
    typing: Res<Typing>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), (With<Camera3d>, Without<SnapCam>)>,
) {
    // Only a real change wakes the systems that watch `Current`.
    let mut changed = false;
    let c = cur.bypass_change_detection();
    let Edit {
        selection,
        press,
        drag,
        flight,
        shown,
        applied,
    } = &mut *edit;
    let held = |k: [KeyCode; 2]| keys.any_pressed(k);
    let shift = held([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = held([KeyCode::AltLeft, KeyCode::AltRight]);
    let cmd = held([KeyCode::SuperLeft, KeyCode::SuperRight]);
    let ctrl = held([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let cursor = window.cursor_position();
    let (cam, cam_at) = *camera;
    let cursor_ray = cursor.and_then(|at| ray(cam, cam_at, at));

    if keys.just_pressed(KeyCode::Escape) && !typing.active() {
        selection.clear();
    }

    // Press: what is under it.
    if mouse.just_pressed(MouseButton::Left) && !ui.pressed {
        if !c.edit_note.is_empty() {
            c.edit_note.clear();
            note(&link.0, "");
            changed = true;
        }
        if let Some(at) = cursor {
            let empty;
            let scene = match &c.scene {
                Some(s) => s,
                None => {
                    empty = Scene::new(c.stage.deck());
                    &empty
                }
            };
            let hit = cursor_ray.and_then(|(o, d)| pick(scene, &c.stage, o, d));
            let grab = !shift && hit.as_ref().is_some_and(|h| selection.contains(h));
            *press = Some(Press {
                at,
                last: at,
                hit,
                grab,
                alt,
                dead: false,
            });
        }
    }

    // Moved far enough: a grab becomes a drag.
    if let (Some(p), Some(at)) = (press.as_mut(), cursor) {
        p.last = at;
        if p.grab && !p.dead && drag.is_none() && at.distance(p.at) > CLICK {
            *drag = cursor_ray.and_then(|r| start(p, selection, c, &link, port.0, r));
            p.dead = drag.is_none();
        }
    }

    // A drag follows the pointer on its plane; what it would do on release is drawn.
    if let (Some(a), Some((o, d))) = (drag.as_mut(), cursor_ray) {
        if let Some(pt) = drag_point(o, d, a.anchor, a.vertical) {
            let raw = (Vec3::from(pt) - Vec3::from(a.start)).to_array();
            // Standalone, the scene from a show file never has the daemon's grid: OWN_GRID.
            let grid = (!cmd).then(|| c.scene.as_ref().map_or(OWN_GRID, Scene::grid));
            let moved = a.drag.to(raw, grid);
            if a.key != Some((moved, ctrl)) {
                a.key = Some((moved, ctrl));
                a.moves = a.drag.release(&a.scene, &a.stage, ctrl);
            }
        }
    }

    // Release: a click, or the move.
    if !mouse.pressed(MouseButton::Left) {
        if let Some(p) = press.take() {
            match drag.take() {
                Some(a) => {
                    let moves = a.drag.release(&a.scene, &a.stage, ctrl);
                    if !moves.parts.is_empty() {
                        if let Err(text) = server::edit_each(&link.0, moves.parts) {
                            note(&link.0, &text);
                        }
                    }
                    if let Some(cmd) = place_each(&moves.places) {
                        *flight = Some((moves.places, Instant::now()));
                        send_place(link.0.clone(), port.0, cmd);
                    }
                }
                None if p.at.distance(cursor.unwrap_or(p.last)) <= CLICK => {
                    selection.click(p.hit, cmd);
                }
                None => {}
            }
        }
    }

    // New data from the daemon: see whether the fixtures are where they were put.
    let fresh = c.generation != *applied;
    if fresh {
        if let (Some((to, _)), Some(scene)) = (flight.as_mut(), &c.scene) {
            let near =
                |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
            to.retain(|&(id, at)| !scene.body(id).is_some_and(|b| near(b.at, at)));
        }
        if !c.edit_note.is_empty() {
            *flight = None;
        }
    }
    if flight
        .as_ref()
        .is_some_and(|(to, since)| to.is_empty() || since.elapsed() > FLIGHT)
    {
        *flight = None;
    }

    let want = match drag {
        Some(a) => a.moves.clone(),
        None => Moves {
            places: flight.as_ref().map(|f| f.0.clone()).unwrap_or_default(),
            parts: Vec::new(),
        },
    };
    let dirty = want != *shown;
    // Something drawn is gone from what is wanted: take the daemon's data again to undo it.
    if dirty
        && (shown
            .places
            .iter()
            .any(|(id, _)| !want.places.iter().any(|(i, _)| i == id))
            || shown
                .parts
                .iter()
                .any(|p| !want.parts.iter().any(|q| q.id == p.id)))
    {
        touch(&link);
    }
    if dirty || fresh {
        *shown = want;
        show(c, shown);
        *applied = c.generation;
        changed = !shown.places.is_empty() || !shown.parts.is_empty() || changed || dirty;
    }
    if changed {
        cur.set_changed();
    }
}

/// An outline round everything selected.
const OUTLINE: Color = Color::srgb(1.0, 0.6, 0.1);

pub fn gizmos_on_top(mut store: ResMut<GizmoConfigStore>) {
    if let Some((config, _)) = store.get_config_mut::<DefaultGizmoConfigGroup>() {
        // The selection shows through a truss or a wall.
        config.depth_bias = -1.0;
    }
}

/// VIS-37: a wire box round each selected item, turned as it hangs.
// ponytail: a Mesh gets none (its box would need the glTF read in the window); add if a model is hard to see selected.
pub fn outline(edit: Res<Edit>, cur: Res<Current>, mut gizmos: Gizmos) {
    for item in edit.selection.items() {
        let found = match item {
            Item::Fixture(id) => (cur.scene.as_ref())
                .and_then(|s| s.body(*id))
                .map(|b| (b.at, (b.rot, b.tilt, b.roll), Some(b.extent()))),
            Item::Part(id) => (cur.stage.parts().iter().find(|p| p.id == *id)).map(|p| {
                (
                    [p.at.x, p.at.y, p.at.z],
                    (p.rot, p.tilt, p.roll),
                    p.extent(),
                )
            }),
        };
        let Some((at, (rot, tilt, roll), Some((lo, hi)))) = found else {
            continue;
        };
        let q = orientation(rot, tilt, roll);
        let mid = ((Vec3::from(lo) + Vec3::from(hi)) / 2.0).to_array();
        gizmos.cube(
            Transform {
                translation: to_bevy(at) + q * to_bevy(mid),
                rotation: q,
                // Plan (dx, dy, dz) is Bevy (dx, dz, dy).
                scale: Vec3::new(hi[0] - lo[0], hi[2] - lo[2], hi[1] - lo[1]),
            },
            OUTLINE,
        );
    }
}
