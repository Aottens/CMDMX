//! VIS-48..51 (V3c): the handle on the edit selection: three arrows to move along one axis, three
//! rings to turn, the turn step and the height step. Pure, like `edit`: the window turns the pointer
//! into a ray, this decides what it grips and what a drag means.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::edit::{pick, Item, Moves};
use crate::head::orient;
use crate::{Scene, Stage};
use serde::Serialize;

/// VIS-51: the step a height (⌥ drag, z arrow) snaps to, in metres.
pub const HEIGHT_STEP: f32 = 0.05;
/// VIS-50: the turn steps to choose from, degrees.
pub const TURN_STEPS: [f32; 4] = [15.0, 22.5, 45.0, 90.0];
/// VIS-50: the step at first.
pub const TURN_STEP: f32 = 45.0;
/// VIS-48: a ring's radius as a fraction of the handle's size.
pub const RING: f32 = 0.6;
/// VIS-48: how near, as a fraction of the size, a ray must pass a grip.
pub const REACH: f32 = 0.06;
/// VIS-48: a ring seen this near its edge (the cosine between the ray and its axis) is not a grip; its angle would jump.
pub const EDGE: f32 = 0.2;

const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// VIS-50: the field a ring turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    Rot,
    Tilt,
    Roll,
}

/// VIS-48: what of the handle a ray can take hold of: an arrow (plan axis) or a ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Arrow(usize),
    Ring(Ring),
}

/// VIS-48: what a click finds: the handle's grip, else what `pick` finds.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Grip(Grip),
    Item(Item),
}

/// VIS-48: the handle: where it stands, the axes its rings turn about, what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    pub centre: [f32; 3],
    /// The unit axes a growing rot, tilt and roll turn about (right-handed), of the first item.
    pub rings: [[f32; 3]; 3],
    pub items: Vec<Item>,
    /// The first item's (rot, tilt, roll).
    pub angles: [f32; 3],
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn zip3(a: [f32; 3], b: [f32; 3], f: fn(f32, f32) -> f32) -> [f32; 3] {
    let ([a0, a1, a2], [b0, b1, b2]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2)]
}
fn norm(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

/// VIS-48: the handle for the items of `items` that may move here (parts always, fixtures only
/// when `fixtures`, inside CMDMX, VIS-42) and still exist; `None` when none is left.
pub fn handle(
    scene: Option<&Scene>,
    stage: &Stage,
    items: &[Item],
    fixtures: bool,
) -> Option<Handle> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut kept, mut angles) = (Vec::new(), None);
    for item in items {
        let (at, a, ext) = match item {
            Item::Fixture(id) if fixtures => {
                let Some(b) = scene.and_then(|s| s.body(*id)) else {
                    continue;
                };
                (b.at, [b.rot, b.tilt, b.roll], Some(b.extent()))
            }
            Item::Part(id) => {
                let Some(p) = stage.parts().iter().find(|p| p.id == *id) else {
                    continue;
                };
                (
                    [p.at.x, p.at.y, p.at.z],
                    [p.rot, p.tilt, p.roll],
                    p.extent(),
                )
            }
            Item::Fixture(_) => continue,
        };
        let corners = match ext {
            Some((l, h)) => (0..8)
                .map(|m| {
                    let pick = |k: usize, a: f32, b: f32| if m >> k & 1 == 0 { a } else { b };
                    let c = [
                        pick(0, l[0], h[0]),
                        pick(1, l[1], h[1]),
                        pick(2, l[2], h[2]),
                    ];
                    add(orient(a[0], a[1], a[2], c), at)
                })
                .collect(),
            None => vec![at],
        };
        for c in corners {
            lo = zip3(lo, c, f32::min);
            hi = zip3(hi, c, f32::max);
        }
        angles.get_or_insert(a);
        kept.push(item.clone());
    }
    let [rot, tilt, roll] = angles?;
    Some(Handle {
        centre: scale(add(lo, hi), 0.5),
        rings: [
            [0.0, 0.0, -1.0],
            orient(rot, 0.0, 0.0, [1.0, 0.0, 0.0]),
            orient(rot, tilt, 0.0, [0.0, -1.0, 0.0]),
        ],
        items: kept,
        angles: [rot, tilt, roll],
    })
}

/// Where the ray meets the plane through `centre` with normal `n`: its distance along the ray and
/// the point relative to `centre`; `None` when parallel or behind.
fn on_plane(
    from: [f32; 3],
    dir: [f32; 3],
    centre: [f32; 3],
    n: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let c = dot(dir, n);
    if c.abs() < 1e-6 {
        return None;
    }
    let t = dot(sub(centre, from), n) / c;
    (t > 0.0).then(|| (t, sub(add(from, scale(dir, t)), centre)))
}

/// VIS-48: the nearest grip of `h` the ray (unit `dir`) passes within [`REACH`] of; `size` is the
/// handle's size in metres (the arrows' length).
pub fn grab(h: &Handle, from: [f32; 3], dir: [f32; 3], size: f32) -> Option<Grip> {
    let reach = REACH * size;
    let arrows = AXES.iter().enumerate().filter_map(|(k, &e)| {
        let w0 = sub(from, h.centre);
        let (b, d, f) = (dot(dir, e), dot(dir, w0), dot(e, w0));
        let den = 1.0 - b * b;
        // Parallel to the arrow: any point of it is as near as another.
        let s = if den < 1e-9 {
            size / 2.0
        } else {
            (f - b * d) / den
        };
        let s = s.clamp(0.0, size);
        let t = s * b - d;
        let p = sub(add(w0, scale(dir, t)), scale(e, s));
        (t > 0.0 && norm(p) <= reach).then_some((t, Grip::Arrow(k)))
    });
    let rings = (h.rings.iter())
        .zip([Ring::Rot, Ring::Tilt, Ring::Roll])
        .filter_map(|(&n, ring)| {
            if dot(dir, n).abs() < EDGE {
                return None;
            }
            let (t, p) = on_plane(from, dir, h.centre, n)?;
            ((norm(p) - RING * size).abs() <= reach).then_some((t, Grip::Ring(ring)))
        });
    arrows
        .chain(rings)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, g)| g)
}

/// VIS-48: a grip, when the ray hits one, wins over anything `pick` finds.
pub fn target(
    scene: &Scene,
    stage: &Stage,
    handle: Option<&Handle>,
    from: [f32; 3],
    dir: [f32; 3],
    size: f32,
) -> Option<Target> {
    match handle.and_then(|h| grab(h, from, dir, size)) {
        Some(g) => Some(Target::Grip(g)),
        None => pick(scene, stage, from, dir).map(Target::Item),
    }
}

/// VIS-49: where along the plan axis `axis` through `centre` the point nearest the ray lies; `None`
/// when the ray runs (nearly) along the axis.
pub fn axis_point(from: [f32; 3], dir: [f32; 3], centre: [f32; 3], axis: usize) -> Option<f32> {
    let e = AXES.get(axis).copied()?;
    let w0 = sub(from, centre);
    let (b, d, f) = (dot(dir, e), dot(dir, w0), dot(e, w0));
    let den = 1.0 - b * b;
    (den > 1e-6).then_some((f - b * d) / den)
}

/// VIS-50: where the ray meets the ring's plane (about `axis`, a unit vector), its angle in degrees
/// about `axis`, right-handed, from a fixed direction in that plane; `None` when it never does.
pub fn ring_angle(from: [f32; 3], dir: [f32; 3], centre: [f32; 3], axis: [f32; 3]) -> Option<f32> {
    let (_, p) = on_plane(from, dir, centre, axis)?;
    let helper = if axis[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = cross(helper, axis);
    let u = scale(u, 1.0 / norm(u));
    Some(dot(p, cross(axis, u)).atan2(dot(p, u)).to_degrees())
}

/// VIS-50: rot into 0 … <360, tilt and roll into -180 … 180 as the engine keeps them.
fn wrap(ring: Ring, v: f32) -> f32 {
    match ring {
        Ring::Rot => match v.rem_euclid(360.0) {
            r if r >= 360.0 => 0.0,
            r => r,
        },
        _ => {
            let w = (v + 180.0).rem_euclid(360.0) - 180.0;
            if w == -180.0 && v > 0.0 {
                180.0
            } else {
                w
            }
        }
    }
}

/// `a` with `ring`'s field turned by `d`, wrapped.
fn turned(ring: Ring, a: [f32; 3], d: f32) -> [f32; 3] {
    let [r, t, o] = a;
    match ring {
        Ring::Rot => [wrap(ring, r + d), t, o],
        Ring::Tilt => [r, wrap(ring, t + d), o],
        Ring::Roll => [r, t, wrap(ring, o + d)],
    }
}

/// VIS-50: a turn of the selection about one ring. `first` is the first item's value of the field,
/// `pointer` the ring angle at the press.
#[derive(Debug, Clone)]
pub struct Turning {
    items: Vec<Item>,
    ring: Ring,
    first: f32,
    last: f32,
    raw: f32,
    angle: f32,
}

impl Turning {
    pub fn new(items: Vec<Item>, ring: Ring, first: f32, pointer: f32) -> Turning {
        Turning {
            items,
            ring,
            first,
            last: pointer,
            raw: 0.0,
            angle: 0.0,
        }
    }

    /// The pointer now at `pointer`: its change is added (each wrapped into -180..180, so it may go
    /// round many times). With a `step` one item lands on a multiple of it and several turn by one;
    /// `None` (⌘) turns freely in whole degrees. Returns the first item's new value.
    pub fn follow(&mut self, pointer: f32, step: Option<f32>) -> f32 {
        self.raw += (pointer - self.last + 540.0).rem_euclid(360.0) - 180.0;
        self.last = pointer;
        self.angle = match step.filter(|s| *s > 0.0) {
            None => self.raw.round(),
            Some(s) if self.items.len() == 1 => {
                ((self.first + self.raw) / s).round() * s - self.first
            }
            Some(s) => (self.raw / s).round() * s,
        };
        wrap(self.ring, self.first + self.angle)
    }

    /// The angle turned, unwrapped.
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// The release: each item with the field turned and wrapped, its place kept. Nothing when the
    /// angle is 0; an item that is no longer there is skipped.
    pub fn release(&self, scene: &Scene, stage: &Stage) -> Moves {
        let mut moves = Moves::default();
        if self.angle.abs() < 1e-6 {
            return moves;
        }
        for item in &self.items {
            match item {
                Item::Fixture(id) => {
                    let Some(b) = scene.body(*id) else { continue };
                    let a = turned(self.ring, [b.rot, b.tilt, b.roll], self.angle);
                    moves.turns.push((*id, a));
                }
                Item::Part(id) => {
                    let Some(p) = stage.parts().iter().find(|p| p.id == *id) else {
                        continue;
                    };
                    let mut p = p.clone();
                    [p.rot, p.tilt, p.roll] =
                        turned(self.ring, [p.rot, p.tilt, p.roll], self.angle);
                    moves.parts.push(p);
                }
            }
        }
        moves
    }
}

/// VIS-50: the daemon's `patch.place_each` for these turns, each fixture keeping its place;
/// `None` when there are none.
pub fn turn_each(scene: &Scene, turns: &[(u32, [f32; 3])]) -> Option<String> {
    #[derive(Serialize)]
    struct Turn {
        id: u32,
        x: f32,
        y: f32,
        z: f32,
        rot: f32,
        tilt: f32,
        roll: f32,
    }
    #[derive(Serialize)]
    struct Cmd {
        v: u8,
        cmd: &'static str,
        places: Vec<Turn>,
    }
    let places: Vec<Turn> = (turns.iter())
        .filter_map(|&(id, [rot, tilt, roll])| {
            let [x, y, z] = scene.body(id)?.at;
            Some(Turn {
                id,
                x,
                y,
                z,
                rot,
                tilt,
                roll,
            })
        })
        .collect();
    (!places.is_empty()).then_some(())?;
    serde_json::to_string(&Cmd {
        v: 1,
        cmd: "patch.place_each",
        places,
    })
    .ok()
}

/// VIS-49: the readout of a move, "x +1.50 m".
pub fn move_label(axis: usize, moved: f32) -> String {
    let name = ["x", "y", "z"].get(axis).copied().unwrap_or("z");
    format!("{name} {moved:+.2} m")
}

/// VIS-50: the readout of a turn, "tilt 22.5°".
pub fn turn_label(ring: Ring, value: f32) -> String {
    let name = match ring {
        Ring::Rot => "rot",
        Ring::Tilt => "tilt",
        Ring::Roll => "roll",
    };
    let v = format!("{value:.1}");
    format!("{name} {}°", v.strip_suffix(".0").unwrap_or(&v))
}
