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
    axis_point, drag_point, grab, handle, move_label, place_each, plane_point, ring_angle, target,
    turn_each, turn_label, Drag, Grip, Handle, Item, Moves, Ring, Scene, Selection, Stage, Target,
    Turning, ViewType, OWN_GRID, RING, TURN_STEP,
};

use crate::split::{cam, Cams, Split};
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
    /// VIS-69: the normal of the plane an orthographic view's drag moves on.
    normal: Option<[f32; 3]>,
    start: [f32; 3],
    scene: Scene,
    stage: Arc<Stage>,
    key: Option<([f32; 3], bool)>,
    moves: Moves,
    /// VIS-49, VIS-50: a grip of the handle is held (then `drag` is only the arrow's).
    held: Option<Held>,
}

/// VIS-48: the grip held, with the handle's centre as it was at the press.
struct Held {
    grip: Grip,
    centre: [f32; 3],
    /// An arrow: where along its axis the pointer was at the press.
    s0: f32,
    /// A ring: the turn and the ring's axis.
    turn: Option<(Turning, [f32; 3])>,
    /// Follows the pointer only once it has moved more than `CLICK` (VIS-48).
    live: bool,
    label: String,
}

impl Active {
    /// What letting go now does.
    fn release(&self, free: bool) -> Moves {
        match self.held.as_ref().and_then(|h| h.turn.as_ref()) {
            Some((t, _)) => t.release(&self.scene, &self.stage),
            None => self.drag.release(&self.scene, &self.stage, free),
        }
    }
}

#[derive(Resource)]
pub struct Edit {
    pub selection: Selection,
    press: Option<Press>,
    drag: Option<Active>,
    /// Fixtures released and sent, drawn at their target until CMDMX shows them there.
    flight: Option<(Moves, Instant)>,
    /// What is drawn on the window's copy now, and the generation it was drawn on.
    shown: Moves,
    applied: u64,
    /// VIS-50: the step a ring turns in, degrees; not saved.
    pub turn_step: f32,
}

impl Default for Edit {
    fn default() -> Self {
        Edit {
            selection: Selection::default(),
            press: None,
            drag: None,
            flight: None,
            shown: Moves::default(),
            applied: 0,
            turn_step: TURN_STEP,
        }
    }
}

impl Edit {
    /// The camera must not orbit or pan: the press is moving the selection.
    pub fn grabbing(&self) -> bool {
        self.drag.is_some() || self.press.as_ref().is_some_and(|p| p.grab)
    }

    /// VIS-49, VIS-50: the readout of the grip being dragged.
    fn label(&self) -> Option<&str> {
        let h = self.drag.as_ref()?.held.as_ref().filter(|h| h.live)?;
        Some(&h.label)
    }
}

/// VIS-48: the handle of the selection and its size in metres: the same on screen at any zoom. An
/// orthographic view (`ortho`: its height in metres) sizes it by that, its eye being far off.
fn handle_now(
    c: &Current,
    sel: &Selection,
    port: Option<u16>,
    eye: Vec3,
    ortho: Option<f32>,
) -> Option<(Handle, f32)> {
    let h = handle(c.scene.as_ref(), &c.stage, sel.items(), port.is_some())?;
    let size = match ortho {
        Some(height) => height * 0.08,
        None => (to_bevy(h.centre) - eye).length() * 0.15,
    };
    Some((h, size))
}

/// VIS-49, VIS-50: the drag a press on `g` starts; it follows once the pointer has moved.
fn grip_drag(
    g: Grip,
    h: &Handle,
    scene: Scene,
    stage: Arc<Stage>,
    (o, d): ([f32; 3], [f32; 3]),
) -> Option<Active> {
    let anchor = place_of(&scene, &stage, h.items.first()?)?;
    let (drag, s0, turn) = match g {
        Grip::Arrow(k) => (
            Drag::along(h.items.clone(), anchor, k),
            axis_point(o, d, h.centre, k)?,
            None,
        ),
        Grip::Ring(r) => {
            let (axis, first) = match r {
                Ring::Rot => (h.rings[0], h.angles[0]),
                Ring::Tilt => (h.rings[1], h.angles[1]),
                Ring::Roll => (h.rings[2], h.angles[2]),
            };
            let pointer = ring_angle(o, d, h.centre, axis).unwrap_or(0.0);
            // ponytail: `drag` is a dummy for a turn, `Active::release` ignores it.
            let turning = Turning::new(h.items.clone(), r, first, pointer);
            (
                Drag::new(Vec::new(), anchor, false),
                0.0,
                Some((turning, axis)),
            )
        }
    };
    Some(Active {
        drag,
        anchor,
        vertical: false,
        normal: None,
        start: anchor,
        scene,
        stage,
        key: None,
        moves: Moves::default(),
        held: Some(Held {
            grip: g,
            centre: h.centre,
            s0,
            turn,
            live: false,
            label: String::new(),
        }),
    })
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
        s.preview_turns(&m.turns);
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
    ty: Option<ViewType>,
) -> Option<Active> {
    let mut items = sel.items().to_vec();
    if port.is_none() && items.iter().any(|i| matches!(i, Item::Fixture(_))) {
        items.retain(|i| matches!(i, Item::Part(_)));
        note(&link.0, place::STANDALONE);
    }
    let scene = (c.scene.clone()).unwrap_or_else(|| Scene::new(c.stage.deck()));
    let grabbed = (p.hit.as_ref().filter(|h| items.contains(h))).or(items.first())?;
    let anchor = place_of(&scene, &c.stage, grabbed)?;
    // VIS-69: an orthographic view moves in its own plane, Perspective as VIS-38.
    let plane = ty.and_then(|t| Some((t.drag_axes()?, t.look()?.0)));
    let (drag, start, vertical, normal) = match plane {
        Some((axes, look)) => (
            Drag::on(items, anchor, axes),
            plane_point(ray.0, ray.1, anchor, look)?,
            false,
            Some(look),
        ),
        None => (
            Drag::new(items, anchor, p.alt),
            drag_point(ray.0, ray.1, anchor, p.alt)?,
            p.alt,
            None,
        ),
    };
    Some(Active {
        drag,
        anchor,
        vertical,
        normal,
        start,
        scene,
        stage: c.stage.clone(),
        key: None,
        moves: Moves::default(),
        held: None,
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
    tools: Res<crate::tools::Tools>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    split: Res<Split>,
    cams: Cams,
) {
    // VIS-86: only Select selects, grabs or holds a handle.
    let selecting = tools.tool() == cmdmx_scene::Tool::Select;
    // VIS-69: the view under the pointer (the one the press began in, while it is held).
    let slot = split.active();
    let ty = split.ty(slot);
    let Some((cam, cam_at)) = cam(&cams, slot) else {
        return;
    };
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
        turn_step,
    } = &mut *edit;
    let held = |k: [KeyCode; 2]| keys.any_pressed(k);
    let shift = held([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = held([KeyCode::AltLeft, KeyCode::AltRight]);
    let cmd = held([KeyCode::SuperLeft, KeyCode::SuperRight]);
    let ctrl = held([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let cursor = window.cursor_position();
    let cursor_ray = cursor.and_then(|at| split.ray(slot, cam, cam_at, at));
    let ortho = split.ortho_height(slot);

    if keys.just_pressed(KeyCode::Escape) && !typing.active() {
        selection.clear();
    }

    // Press: what is under it.
    if mouse.just_pressed(MouseButton::Left) && !ui.pressed && selecting {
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
            let hd = handle_now(c, selection, port.0, cam_at.translation(), ortho);
            let found = cursor_ray.and_then(|r| {
                let (h, size) = hd.as_ref().map_or((None, 0.0), |(h, s)| (Some(h), *s));
                target(scene, &c.stage, h, r.0, r.1, size)
            });
            let (mut hit, mut grab) = (None, false);
            match (found, &hd, cursor_ray) {
                (Some(Target::Grip(g)), Some((h, _)), Some(r)) => {
                    // VIS-48: a grip is held at once; the camera does not orbit.
                    *drag = grip_drag(g, h, scene.clone(), c.stage.clone(), r);
                }
                (Some(Target::Item(i)), ..) => {
                    grab = !shift && selection.contains(&i);
                    hit = Some(i);
                }
                _ => {}
            }
            *press = Some(Press {
                at,
                last: at,
                hit,
                grab,
                alt,
                dead: drag.is_some(),
            });
        }
    }

    // Moved far enough: a grab becomes a drag.
    if let (Some(p), Some(at)) = (press.as_mut(), cursor) {
        p.last = at;
        if p.grab && !p.dead && drag.is_none() && at.distance(p.at) > CLICK {
            *drag = cursor_ray.and_then(|r| start(p, selection, c, &link, port.0, r, ty));
            p.dead = drag.is_none();
        }
    }

    // A drag follows the pointer on its plane; what it would do on release is drawn.
    if let (Some(a), Some((o, d))) = (drag.as_mut(), cursor_ray) {
        let far = (cursor.zip(press.as_ref())).is_some_and(|(at, p)| at.distance(p.at) > CLICK);
        // Standalone, the scene from a show file never has the daemon's grid: OWN_GRID.
        let grid = (!cmd).then(|| c.scene.as_ref().map_or(OWN_GRID, Scene::grid));
        if let Some(h) = a.held.as_mut() {
            h.live |= far;
            match (h.grip, h.turn.as_mut()) {
                (Grip::Ring(r), Some((t, axis))) if h.live => {
                    if let Some(angle) = ring_angle(o, d, h.centre, *axis) {
                        let v = t.follow(angle, (!cmd).then_some(*turn_step));
                        a.moves = t.release(&a.scene, &a.stage);
                        h.label = turn_label(r, v);
                    }
                }
                (Grip::Arrow(k), _) if h.live => {
                    if let Some(s) = axis_point(o, d, h.centre, k) {
                        let mut raw = [0.0; 3];
                        if let Some(r) = raw.get_mut(k) {
                            *r = s - h.s0;
                        }
                        let moved = a.drag.to(raw, grid);
                        if a.key != Some((moved, false)) {
                            a.key = Some((moved, false));
                            a.moves = a.drag.release(&a.scene, &a.stage, false);
                        }
                        h.label = move_label(k, moved.get(k).copied().unwrap_or(0.0));
                    }
                }
                _ => {}
            }
        } else if let Some(pt) = match a.normal {
            Some(n) => plane_point(o, d, a.anchor, n),
            None => drag_point(o, d, a.anchor, a.vertical),
        } {
            let raw = (Vec3::from(pt) - Vec3::from(a.start)).to_array();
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
                    let moves = a.release(ctrl);
                    if !moves.parts.is_empty() {
                        if let Err(text) = server::edit_each(&link.0, moves.parts.clone()) {
                            note(&link.0, &text);
                        }
                    }
                    let cmds = [place_each(&moves.places), turn_each(&a.scene, &moves.turns)];
                    if cmds.iter().any(Option::is_some) {
                        *flight = Some((moves, Instant::now()));
                    }
                    for cmd in cmds.into_iter().flatten() {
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
            to.places
                .retain(|&(id, at)| !scene.body(id).is_some_and(|b| near(b.at, at)));
            to.turns.retain(|&(id, a)| {
                !scene
                    .body(id)
                    .is_some_and(|b| near([b.rot, b.tilt, b.roll], a))
            });
        }
        if !c.edit_note.is_empty() {
            *flight = None;
        }
    }
    if flight.as_ref().is_some_and(|(to, since)| {
        (to.places.is_empty() && to.turns.is_empty()) || since.elapsed() > FLIGHT
    }) {
        *flight = None;
    }

    let want = match drag {
        Some(a) => a.moves.clone(),
        None => Moves {
            parts: Vec::new(),
            ..flight.as_ref().map(|f| f.0.clone()).unwrap_or_default()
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
                .turns
                .iter()
                .any(|(id, _)| !want.turns.iter().any(|(i, _)| i == id))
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
        changed = !shown.places.is_empty()
            || !shown.parts.is_empty()
            || !shown.turns.is_empty()
            || changed
            || dirty;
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

const LIT: Color = Color::srgb(1.0, 0.95, 0.3);
const RED: Color = Color::srgb(0.9, 0.2, 0.2);
const GREEN: Color = Color::srgb(0.3, 0.8, 0.3);
const BLUE: Color = Color::srgb(0.3, 0.5, 0.95);

/// VIS-37: a wire box round each selected item, turned as it hangs.
// ponytail: a Mesh gets none (its box would need the glTF read in the window); add if a model is hard to see selected.
pub fn outline(
    edit: Res<Edit>,
    cur: Res<Current>,
    port: Res<Port>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    split: Res<Split>,
    cams: Cams,
    mut gizmos: Gizmos,
) {
    let slot = split.active();
    let Some((_, cam_at)) = cam(&cams, slot) else {
        return;
    };
    // VIS-48: the handle, the grip under the pointer or held in a light colour.
    let ortho = split.ortho_height(slot);
    if let Some((h, size)) = handle_now(&cur, &edit.selection, port.0, cam_at.translation(), ortho)
    {
        let held = (edit.drag.as_ref()).and_then(|a| a.held.as_ref().map(|h| h.grip));
        let hover = held.or_else(|| {
            let (o, d) = window
                .cursor_position()
                .and_then(|at| cam(&cams, slot).and_then(|(c, g)| split.ray(slot, c, g, at)))
                .filter(|_| !mouse.pressed(MouseButton::Left))?;
            grab(&h, o, d, size)
        });
        let lit = |g: Grip, c: Color| if hover == Some(g) { LIT } else { c };
        let at = to_bevy(h.centre);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|e| to_bevy(e.to_array()));
        for (k, (e, c)) in axes.into_iter().zip([RED, GREEN, BLUE]).enumerate() {
            gizmos.arrow(at, at + e * size, lit(Grip::Arrow(k), c));
        }
        let rings = [(Ring::Rot, BLUE), (Ring::Tilt, RED), (Ring::Roll, GREEN)];
        for (axis, (r, c)) in h.rings.iter().zip(rings) {
            let q = Quat::from_rotation_arc(Vec3::Z, to_bevy(*axis).normalize());
            gizmos.circle(Isometry3d::new(at, q), RING * size, lit(Grip::Ring(r), c));
        }
    }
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

/// VIS-49, VIS-50: the readout beside the pointer while a grip is dragged.
#[derive(Component)]
pub struct Readout;

pub fn readout_setup(mut commands: Commands) {
    commands.spawn((
        Readout,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(LIT),
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        Visibility::Hidden,
    ));
}

pub fn readout(
    edit: Res<Edit>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut node: Single<(&mut Text, &mut Node, &mut Visibility), With<Readout>>,
) {
    let (text, node, vis) = &mut *node;
    let (label, at) = (edit.label(), window.cursor_position());
    let (Some(label), Some(at)) = (label, at) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    text.set_if_neq(Text::new(label));
    (node.left, node.top) = (px(at.x + 16.0), px(at.y + 16.0));
    vis.set_if_neq(Visibility::Inherited);
}
