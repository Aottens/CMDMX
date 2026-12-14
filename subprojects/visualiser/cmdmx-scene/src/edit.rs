//! VIS-37..39 (V3b): picking what is under the pointer, the edit selection, moving it on the
//! grid, and hanging a fixture on a bar. Pure: the window turns the pointer into a ray and a
//! drag into planes, this decides what they mean.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::handle::HEIGHT_STEP;
use crate::head::orient;
use crate::stage::{slab, unturn};
use crate::{Body, Kind, Part, Scene, Shape, Stage, DEFAULT_PITCH};
use serde::Serialize;

/// VIS-38: the grid a move snaps to when CMDMX has not sent the show's, in metres.
pub const OWN_GRID: f32 = 0.1;
/// VIS-39: how near a bar's axis, seen from above, a released fixture hangs on it, in metres.
pub const HANG_REACH: f32 = 0.3;

/// VIS-37: what a click can select.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Fixture(u32),
    Part(String),
}

impl Scene {
    /// FIX-68 (VIS-36, VIS-46): where body `index`'s lens lies at rest, or its cell `cell`'s, as
    /// `rig` draws it. A body drawn by kind hangs its lens below its place ([`Body::lens_at`]); a
    /// GDTF body hangs from its origin, so a lens it draws lies on its place or cell (a Beam
    /// geometry's offset is `Fixture3d::aim`'s).
    pub fn lens_of(&self, index: usize, cell: Option<usize>) -> Option<[f32; 3]> {
        let b = self.bodies.get(index)?;
        let at = match cell {
            None => b.at,
            Some(k) => b.cells.get(k)?.at,
        };
        Some(if self.fixture3d(b.id).is_some() {
            at
        } else {
            b.lens_at(at)
        })
    }
}

impl Body {
    /// VIS-37: the body's box in its own frame, relative to `at`, before turning, as `rig`
    /// draws it (z up; a cell lies inside a bar's box, so a click on a cell picks its fixture).
    /// A placed body hangs from its place (`-h … 0`, FIX-61); an unplaced one stands on its lens.
    pub fn extent(&self) -> ([f32; 3], [f32; 3]) {
        let (w, d, h) = self.size();
        let (lo, hi) = if self.placed { (-h, 0.0) } else { (0.0, h) };
        ([-w / 2.0, -d / 2.0, lo], [w / 2.0, d / 2.0, hi])
    }

    /// FIX-61 (VIS-18, VIS-39): how far below its place, along its rest beam, the lens lies:
    /// the body's height when placed (it hangs from its place), 0 in the unplaced row.
    pub fn hang_depth(&self) -> f32 {
        if self.placed {
            self.size().2
        } else {
            0.0
        }
    }

    /// FIX-61: where the lens lies for `at`, the body's place or one of its cells' `at`.
    pub fn lens_at(&self, at: [f32; 3]) -> [f32; 3] {
        let o = orient(
            self.rot,
            self.tilt,
            self.roll,
            [0.0, 0.0, -self.hang_depth()],
        );
        [at[0] + o[0], at[1] + o[1], at[2] + o[2]]
    }

    fn size(&self) -> (f32, f32, f32) {
        match self.kind {
            Kind::Mover => (0.37, 0.26, 0.54),
            Kind::Wash => (0.28, 0.28, 0.31),
            Kind::Dimmer => (0.24, 0.24, 0.26),
            Kind::Other => (0.25, 0.25, 0.26),
            Kind::Bar => {
                let pitch = match (self.cells.first(), self.cells.get(1)) {
                    (Some(p), Some(q)) => {
                        let d = |a: f32, b: f32| (a - b).powi(2);
                        (d(p.at[0], q.at[0]) + d(p.at[1], q.at[1]) + d(p.at[2], q.at[2]))
                            .sqrt()
                            .max(0.001)
                    }
                    _ => DEFAULT_PITCH,
                };
                let len = match self.cells.len() {
                    0 => 1.0,
                    n => n as f32 * pitch,
                };
                (len, 0.1, 0.09)
            }
        }
    }
}

/// VIS-37: the nearest fixture body (placed or in the unplaced row) or part a ray from `from`
/// along the unit `dir` meets.
pub fn pick(scene: &Scene, stage: &Stage, from: [f32; 3], dir: [f32; 3]) -> Option<Item> {
    let bodies = scene.bodies.iter().filter_map(|b| {
        let rel = [from[0] - b.at[0], from[1] - b.at[1], from[2] - b.at[2]];
        let (lo, hi) = b.extent();
        let (o, d) = (
            unturn(b.rot, b.tilt, b.roll, rel),
            unturn(b.rot, b.tilt, b.roll, dir),
        );
        Some((Item::Fixture(b.id), slab(o, d, lo, hi)?.0))
    });
    let part = (stage.pick(from, dir)).map(|(id, t)| (Item::Part(id), t));
    bodies
        .chain(part)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(item, _)| item)
}

/// VIS-37: what is selected, in the order it was added.
#[derive(Debug, Clone, Default)]
pub struct Selection(Vec<Item>);

impl Selection {
    /// A click: without `toggle` it selects only what it hit (nothing hit clears); with `toggle`
    /// (⌘) it adds or removes what it hit (nothing hit keeps).
    pub fn click(&mut self, hit: Option<Item>, toggle: bool) {
        match (hit, toggle) {
            (Some(i), false) => self.0 = vec![i],
            (Some(i), true) => match self.0.iter().position(|s| *s == i) {
                Some(k) => {
                    self.0.remove(k);
                }
                None => self.0.push(i),
            },
            (None, false) => self.0.clear(),
            (None, true) => {}
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn items(&self) -> &[Item] {
        &self.0
    }

    pub fn contains(&self, item: &Item) -> bool {
        self.0.contains(item)
    }
}

/// VIS-38: what a drag asks for once released.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moves {
    /// The fixtures' new places, for one `patch.place_each` ([`place_each`]).
    pub places: Vec<(u32, [f32; 3])>,
    /// The parts, moved, for one `Stage::edit_each`.
    pub parts: Vec<Part>,
    /// VIS-50: the fixtures' new (rot, tilt, roll) after a ring turn ([`crate::turn_each`]).
    pub turns: Vec<(u32, [f32; 3])>,
}

/// VIS-38: a drag of the selection. `anchor` is where the grabbed item stands; the window
/// feeds the pointer's point on the plane through it (or on the vertical line for ⌥).
#[derive(Debug, Clone)]
pub struct Drag {
    items: Vec<Item>,
    anchor: [f32; 3],
    mode: Mode,
    moved: [f32; 3],
}

#[derive(Debug, Clone, Copy)]
enum Mode {
    Level,
    Vertical,
    /// VIS-49: along one plan axis (an arrow).
    Along(usize),
    /// VIS-69: in an orthographic view's plane, on these plan axes; it may hang on a bar.
    Plane([bool; 3]),
}

impl Drag {
    pub fn new(items: Vec<Item>, anchor: [f32; 3], vertical: bool) -> Drag {
        Drag {
            items,
            anchor,
            mode: if vertical {
                Mode::Vertical
            } else {
                Mode::Level
            },
            moved: [0.0; 3],
        }
    }

    /// VIS-69: a drag on the plan axes `axes` (an orthographic view's plane).
    pub fn on(items: Vec<Item>, anchor: [f32; 3], axes: [bool; 3]) -> Drag {
        Drag {
            mode: Mode::Plane(axes),
            ..Drag::new(items, anchor, false)
        }
    }

    /// VIS-49: a drag along plan axis `axis` (an arrow's); it never hangs a lamp on a bar.
    pub fn along(items: Vec<Item>, anchor: [f32; 3], axis: usize) -> Drag {
        Drag {
            mode: Mode::Along(axis),
            ..Drag::new(items, anchor, false)
        }
    }

    /// The move for a raw move `raw` of the grabbed point: x and y (z stays), vertical z only, or
    /// along one axis. With a `grid` the grabbed item lands on it, z on [`HEIGHT_STEP`] (VIS-51);
    /// `None` (⌘) moves freely.
    pub fn to(&mut self, raw: [f32; 3], grid: Option<f32>) -> [f32; 3] {
        let grid = grid.filter(|g| *g > 0.0);
        let snap =
            |k: usize, v: f32, a: f32| match grid.map(|g| if k == 2 { HEIGHT_STEP } else { g }) {
                Some(g) => ((a + v) / g).round() * g - a,
                None => v,
            };
        let ([rx, ry, rz], [ax, ay, az]) = (raw, self.anchor);
        self.moved = match self.mode {
            Mode::Vertical => [0.0, 0.0, snap(2, rz, az)],
            Mode::Level => [snap(0, rx, ax), snap(1, ry, ay), 0.0],
            Mode::Plane(m) => {
                let on = |k: usize| m.get(k).copied().unwrap_or(false);
                [
                    if on(0) { snap(0, rx, ax) } else { 0.0 },
                    if on(1) { snap(1, ry, ay) } else { 0.0 },
                    if on(2) { snap(2, rz, az) } else { 0.0 },
                ]
            }
            Mode::Along(k) => [
                if k == 0 { snap(0, rx, ax) } else { 0.0 },
                if k == 1 { snap(1, ry, ay) } else { 0.0 },
                if k == 2 { snap(2, rz, az) } else { 0.0 },
            ],
        };
        self.moved
    }

    pub fn moved(&self) -> [f32; 3] {
        self.moved
    }

    /// The release: fixtures at their place plus the move, hung on a bar near it (VIS-39)
    /// unless `free` (⌃); parts with `at` moved. Nothing when the move is zero; an item that is
    /// no longer there is skipped.
    pub fn release(&self, scene: &Scene, stage: &Stage, free: bool) -> Moves {
        let mut moves = Moves::default();
        let [mx, my, mz] = self.moved;
        let free = free || matches!(self.mode, Mode::Along(_));
        if self.moved.iter().all(|c| c.abs() < 1e-6) {
            return moves;
        }
        for item in &self.items {
            match item {
                Item::Fixture(id) => {
                    let Some(b) = scene.body(*id) else { continue };
                    let at = [b.at[0] + mx, b.at[1] + my, b.at[2] + mz];
                    let at = if free {
                        at
                    } else {
                        hang(stage, at).unwrap_or(at)
                    };
                    moves.places.push((*id, at));
                }
                Item::Part(id) => {
                    let Some(p) = stage.parts().iter().find(|p| p.id == *id) else {
                        continue;
                    };
                    let mut p = p.clone();
                    (p.at.x, p.at.y, p.at.z) = (p.at.x + mx, p.at.y + my, p.at.z + mz);
                    moves.parts.push(p);
                }
            }
        }
        moves
    }
}

/// VIS-39: where a fixture released at `at` hangs: under the nearest Truss or Pipe whose axis is
/// within [`HANG_REACH`] of it seen from above, at the axis point nearest to it, it hangs from the
/// bar's bottom. `None` when no bar is near.
// ponytail: the bottom is half the size below the axis, right for a level bar; a tilted one
// should take the lowest point of its section.
pub fn hang(stage: &Stage, at: [f32; 3]) -> Option<[f32; 3]> {
    (stage.parts().iter())
        .filter_map(|p| {
            let (length, half) = match p.shape {
                Shape::Truss { length, size } => (length, size / 2.0),
                Shape::Pipe { length, diameter } => (length, diameter / 2.0),
                _ => return None,
            };
            let a = orient(p.rot, p.tilt, p.roll, [1.0, 0.0, 0.0]);
            let flat = a[0] * a[0] + a[1] * a[1];
            if flat.sqrt() < 1e-6 {
                return None;
            }
            let s = (((at[0] - p.at.x) * a[0] + (at[1] - p.at.y) * a[1]) / flat)
                .clamp(-length / 2.0, length / 2.0);
            let q = [p.at.x + s * a[0], p.at.y + s * a[1], p.at.z + s * a[2]];
            let near = ((q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2)).sqrt();
            (near <= HANG_REACH).then_some((near, [q[0], q[1], q[2] - half]))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

/// VIS-38: where the pointer's ray (from `from` along `dir`) meets the plane a drag moves on:
/// level at the anchor's height or, `vertical` (⌥), the upright plane through the anchor that
/// faces the ray. `None` when it never does.
pub fn drag_point(
    from: [f32; 3],
    dir: [f32; 3],
    anchor: [f32; 3],
    vertical: bool,
) -> Option<[f32; 3]> {
    let t = if vertical {
        let flat = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if flat < 1e-6 {
            return None;
        }
        let n = [dir[0] / flat, dir[1] / flat];
        ((anchor[0] - from[0]) * n[0] + (anchor[1] - from[1]) * n[1]) / flat
    } else {
        if dir[2].abs() < 1e-9 {
            return None;
        }
        (anchor[2] - from[2]) / dir[2]
    };
    let ([a, b, c], [x, y, z]) = (from, dir);
    (t > 0.0).then_some([a + t * x, b + t * y, c + t * z])
}

/// VIS-69: where the pointer's ray (from `from` along `dir`) meets the plane through `anchor` with
/// `normal`. `None` when it runs along the plane or the plane lies behind.
pub fn plane_point(
    from: [f32; 3],
    dir: [f32; 3],
    anchor: [f32; 3],
    normal: [f32; 3],
) -> Option<[f32; 3]> {
    let d = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let den = d(dir, normal);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = d(
        [
            anchor[0] - from[0],
            anchor[1] - from[1],
            anchor[2] - from[2],
        ],
        normal,
    ) / den;
    (t > 0.0).then_some([
        from[0] + t * dir[0],
        from[1] + t * dir[1],
        from[2] + t * dir[2],
    ])
}

/// VIS-38: the daemon's `patch.place_each` for these places; `None` when there are none.
pub fn place_each(places: &[(u32, [f32; 3])]) -> Option<String> {
    #[derive(Serialize)]
    struct Place {
        id: u32,
        x: f32,
        y: f32,
        z: f32,
    }
    #[derive(Serialize)]
    struct Cmd {
        v: u8,
        cmd: &'static str,
        places: Vec<Place>,
    }
    (!places.is_empty()).then_some(())?;
    let places = (places.iter())
        .map(|&(id, [x, y, z])| Place { id, x, y, z })
        .collect();
    serde_json::to_string(&Cmd {
        v: 1,
        cmd: "patch.place_each",
        places,
    })
    .ok()
}
