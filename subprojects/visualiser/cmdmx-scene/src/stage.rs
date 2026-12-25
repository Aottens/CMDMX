//! VIS-26..29 (V3): the stage as parts by numbers, its MVR file, undo and where a beam meets a part.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::gdtf::{mul, Mat};
use crate::head::{orient, rotate};
use crate::{Deck, Quality, Tube, Tubes, ViewLayout, ViewType};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::io::{Cursor, Read, Write};

/// A beam leaving a surface it starts on is not stopped by it.
const EPS: f32 = 1e-4;
/// VIS-28: how many steps undo keeps.
const UNDO: usize = 100;
const LAYER: &str = "6c3e8d1a-0b5f-4c2e-9a47-5d1f2b8e7c90";
const XML: &str = "GeneralSceneDescription.xml";

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct At {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

fn truss_size() -> f32 {
    0.29
}
fn pipe_diameter() -> f32 {
    0.048
}
fn one() -> f32 {
    1.0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_truss_size(v: &f32) -> bool {
    *v == truss_size()
}
fn is_pipe_diameter(v: &f32) -> bool {
    *v == pipe_diameter()
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// VIS-26: what a part is, with its numbers in metres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Shape {
    Room {
        width: f32,
        depth: f32,
        height: f32,
    },
    Deck {
        width: f32,
        depth: f32,
        height: f32,
    },
    Box {
        width: f32,
        depth: f32,
        height: f32,
    },
    Stairs {
        width: f32,
        depth: f32,
        height: f32,
        steps: u32,
    },
    Screen {
        width: f32,
        height: f32,
    },
    LedWall {
        width: f32,
        height: f32,
    },
    Truss {
        length: f32,
        #[serde(default = "truss_size", skip_serializing_if = "is_truss_size")]
        size: f32,
    },
    Pipe {
        length: f32,
        #[serde(default = "pipe_diameter", skip_serializing_if = "is_pipe_diameter")]
        diameter: f32,
    },
    Mesh {
        file: String,
        #[serde(default = "one", skip_serializing_if = "is_one")]
        scale: f32,
    },
}

impl Shape {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Shape::Room { .. } => "Room",
            Shape::Deck { .. } => "Deck",
            Shape::Box { .. } => "Box",
            Shape::Stairs { .. } => "Stairs",
            Shape::Screen { .. } => "Screen",
            Shape::LedWall { .. } => "LedWall",
            Shape::Truss { .. } => "Truss",
            Shape::Pipe { .. } => "Pipe",
            Shape::Mesh { .. } => "Mesh",
        }
    }

    /// The sizes `check` bounds: field, value, least allowed (all at most 200 m).
    fn sizes(&self) -> Vec<(&'static str, f32, f32)> {
        match self {
            Shape::Room {
                width,
                depth,
                height,
            }
            | Shape::Box {
                width,
                depth,
                height,
            }
            | Shape::Stairs {
                width,
                depth,
                height,
                ..
            } => vec![
                ("width", *width, 0.01),
                ("depth", *depth, 0.01),
                ("height", *height, 0.01),
            ],
            // A deck flush with the floor has no height.
            Shape::Deck {
                width,
                depth,
                height,
            } => vec![
                ("width", *width, 0.01),
                ("depth", *depth, 0.01),
                ("height", *height, 0.0),
            ],
            Shape::Screen { width, height } | Shape::LedWall { width, height } => {
                vec![("width", *width, 0.01), ("height", *height, 0.01)]
            }
            Shape::Truss { length, size } => vec![("length", *length, 0.01), ("size", *size, 0.01)],
            Shape::Pipe { length, diameter } => {
                vec![("length", *length, 0.01), ("diameter", *diameter, 0.01)]
            }
            Shape::Mesh { .. } => Vec::new(),
        }
    }
}

/// VIS-26: one part: where it stands, how it is turned (PLN-33's order) and what it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub at: At,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rot: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tilt: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(flatten)]
    pub shape: Shape,
}

/// VIS-29: where a beam meets a part.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: String,
    /// The distance along the (unit) direction.
    pub t: f32,
    pub at: [f32; 3],
    /// The unit surface normal, facing the beam.
    pub normal: [f32; 3],
}

impl Part {
    /// VIS-26: refuses numbers outside 0.01 … 200 m (a Deck's height 0 … 200), steps outside
    /// 1 … 50, NaN, and a Mesh without a readable glTF `model`; the message names the part.
    pub fn check(&self, model: Option<&[u8]>) -> Result<(), String> {
        let kind = self.shape.kind();
        let who = match self.name.is_empty() {
            true => kind.to_string(),
            false => format!("{kind} {:?}", self.name),
        };
        let own = [
            ("at.x", self.at.x),
            ("at.y", self.at.y),
            ("at.z", self.at.z),
            ("rot", self.rot),
            ("tilt", self.tilt),
            ("roll", self.roll),
        ];
        if let Some((f, _)) = own.iter().find(|(_, v)| !v.is_finite()) {
            return Err(format!("{who}: {f} is not a number"));
        }
        for (f, v, lo) in self.shape.sizes() {
            if !(lo..=200.0).contains(&v) {
                return Err(format!("{who}: {f} {v} is outside {lo} … 200 m"));
            }
        }
        match &self.shape {
            Shape::Stairs { steps, .. } if !(1..=50).contains(steps) => {
                Err(format!("{who}: steps {steps} is outside 1 … 50"))
            }
            Shape::Mesh { file, scale } => {
                if !(scale.is_finite() && *scale > 0.0) {
                    return Err(format!("{who}: scale {scale} must be more than 0"));
                }
                let lower = file.to_ascii_lowercase();
                let m = model.ok_or_else(|| format!("{who}: model {file:?} is missing"))?;
                let ok = if lower.ends_with(".glb") {
                    m.starts_with(b"glTF")
                } else if lower.ends_with(".gltf") {
                    serde_json::from_slice::<Value>(m).is_ok_and(|v| v.get("asset").is_some())
                } else {
                    return Err(format!("{who}: file {file:?} is not a .glb or .gltf"));
                };
                ok.then_some(())
                    .ok_or_else(|| format!("{who}: file {file:?} is not a glTF model"))
            }
            _ => Ok(()),
        }
    }

    /// VIS-26: the part's box in its own frame, relative to `at`, before turning; `None` for a Mesh.
    pub fn extent(&self) -> Option<([f32; 3], [f32; 3])> {
        let up = |w: f32, d: f32, h: f32| Some(([-w / 2.0, 0.0, 0.0], [w / 2.0, d, h]));
        let bar =
            |l: f32, s: f32| Some(([-l / 2.0, -s / 2.0, -s / 2.0], [l / 2.0, s / 2.0, s / 2.0]));
        match self.shape {
            Shape::Room {
                width,
                depth,
                height,
            }
            | Shape::Deck {
                width,
                depth,
                height,
            }
            | Shape::Box {
                width,
                depth,
                height,
            }
            | Shape::Stairs {
                width,
                depth,
                height,
                ..
            } => up(width, depth, height),
            Shape::Screen { width, height } => up(width, 0.02, height),
            Shape::LedWall { width, height } => up(width, 0.1, height),
            Shape::Truss { length, size } => bar(length, size),
            Shape::Pipe { length, diameter } => bar(length, diameter),
            Shape::Mesh { .. } => None,
        }
    }

    /// A vector of the plan's frame in the part's own frame (the turns of `orient`, undone).
    fn unturn(&self, v: [f32; 3]) -> [f32; 3] {
        unturn(self.rot, self.tilt, self.roll, v)
    }

    /// The corners of the part's box, turned, relative to `at`; none for a Mesh.
    pub(crate) fn corners(&self) -> Vec<[f32; 3]> {
        let Some((lo, hi)) = self.extent() else {
            return Vec::new();
        };
        (0..8)
            .map(|i| {
                let c = |k: usize, a: f32, b: f32| if i >> k & 1 == 0 { a } else { b };
                let own = [c(0, lo[0], hi[0]), c(1, lo[1], hi[1]), c(2, lo[2], hi[2])];
                orient(self.rot, self.tilt, self.roll, own)
            })
            .collect()
    }

    /// VIS-29: the first surface the ray meets, in the part's own frame: its distance and normal.
    fn hit_local(&self, o: [f32; 3], d: [f32; 3]) -> Option<(f32, [f32; 3])> {
        match &self.shape {
            Shape::Mesh { .. } => None,
            Shape::Room { .. } => {
                let (lo, hi) = self.extent()?;
                room_hit(o, d, lo, hi)
            }
            Shape::Stairs {
                width,
                depth,
                height,
                steps,
            } => {
                let n = *steps as f32;
                (0..*steps)
                    .filter_map(|k| {
                        let k = k as f32;
                        let lo = [-width / 2.0, k * depth / n, 0.0];
                        slab(o, d, lo, [width / 2.0, *depth, (k + 1.0) * height / n])
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            }
            Shape::Pipe { length, diameter } => pipe_hit(o, d, *length, diameter / 2.0),
            // ponytail: a truss is its outer square envelope; light really passes between the chords.
            _ => {
                let (lo, hi) = self.extent()?;
                slab(o, d, lo, hi)
            }
        }
    }
}

/// `v` of the plan's frame in the frame of something turned by `rot`, `tilt` and `roll` (the
/// turns of `orient`, undone).
pub(crate) fn unturn(rot: f32, tilt: f32, roll: f32, v: [f32; 3]) -> [f32; 3] {
    rotate(1, roll, rotate(0, -tilt, rotate(2, rot, v)))
}

/// VIS-37: a Mesh's box in its own frame, from the glTF's `POSITION` accessors (`min` and `max`),
/// y up turned to the plan's z up, times `scale`. The meshes sit where Scene(0)'s nodes put them
/// (without scenes, as stored). `None` when the model cannot be read.
pub fn mesh_bounds(model: &[u8], scale: f32) -> Option<([f32; 3], [f32; 3])> {
    let json: Value = if model.starts_with(b"glTF") {
        let len = u32::from_le_bytes(model.get(12..16)?.try_into().ok()?) as usize;
        serde_json::from_slice(model.get(20..20usize.checked_add(len)?)?).ok()?
    } else {
        serde_json::from_slice(model).ok()?
    };
    let accessors = json.get("accessors")?.as_array()?;
    let meshes = json.get("meshes")?.as_array()?;
    let one: Mat = std::array::from_fn(|r| std::array::from_fn(|c| f32::from(u8::from(r == c))));
    // Every mesh with the matrix that carries it, each node at most once.
    let mut uses: Vec<(&Value, Mat)> = Vec::new();
    match json.pointer("/scenes/0/nodes").and_then(Value::as_array) {
        None => uses.extend(meshes.iter().map(|m| (m, one))),
        Some(roots) => {
            let nodes = json.get("nodes").and_then(Value::as_array);
            let index = |v: &Value| usize::try_from(v.as_u64()?).ok();
            let mut stack: Vec<(usize, Mat)> =
                roots.iter().filter_map(index).map(|i| (i, one)).collect();
            let mut seen = std::collections::HashSet::new();
            while let Some((i, parent)) = stack.pop() {
                let Some(node) = nodes.and_then(|n| n.get(i)) else {
                    continue;
                };
                if !seen.insert(i) {
                    continue;
                }
                let world = mul(&parent, &node_matrix(node));
                if let Some(m) = node.get("mesh").and_then(index).and_then(|m| meshes.get(m)) {
                    uses.push((m, world));
                }
                let kids = node.get("children").and_then(Value::as_array);
                stack.extend(
                    kids.into_iter()
                        .flatten()
                        .filter_map(index)
                        .map(|k| (k, world)),
                );
            }
        }
    }
    let (mut lo, mut hi, mut any) = ([f32::MAX; 3], [f32::MIN; 3], false);
    for (prim, world) in uses
        .into_iter()
        .filter_map(|(m, w)| Some((m.get("primitives")?.as_array()?, w)))
        .flat_map(|(ps, w)| ps.iter().map(move |p| (p, w)))
    {
        let Some(a) = (prim.pointer("/attributes/POSITION").and_then(Value::as_u64))
            .and_then(|i| accessors.get(usize::try_from(i).ok()?))
        else {
            continue;
        };
        let (Some(min), Some(max)) = (floats::<3>(a.get("min")), floats::<3>(a.get("max"))) else {
            continue;
        };
        any = true;
        for corner in 0..8 {
            let [x, y, z] = std::array::from_fn(|k| {
                if corner >> k & 1 == 0 {
                    min.get(k)
                } else {
                    max.get(k)
                }
                .copied()
                .unwrap_or(0.0)
            });
            let p = apply(&world, [x, y, z]);
            for ((l, h), v) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
                (*l, *h) = (l.min(v), h.max(v));
            }
        }
    }
    let ([x0, y0, z0], [x1, y1, z1]) = (lo, hi);
    // glTF (x, y, z) is the plan's (x, -z, y).
    any.then(|| {
        (
            [x0, -z1, y0].map(|v| v * scale),
            [x1, -z0, y1].map(|v| v * scale),
        )
    })
}

/// `v` as exactly `N` numbers.
fn floats<const N: usize>(v: Option<&Value>) -> Option<[f32; N]> {
    let a = v?.as_array()?;
    (a.len() == N).then_some(())?;
    let mut o = [0.0; N];
    for (o, x) in o.iter_mut().zip(a) {
        *o = x.as_f64()? as f32;
    }
    Some(o)
}

/// A glTF node's own matrix, row-major: its column-major `matrix`, else translation, rotation
/// (quaternion x, y, z, w) and scale.
fn node_matrix(node: &Value) -> Mat {
    if let Some(m) = floats::<16>(node.get("matrix")) {
        return std::array::from_fn(|r| {
            std::array::from_fn(|c| m.get(c * 4 + r).copied().unwrap_or(0.0))
        });
    }
    let [tx, ty, tz] = floats(node.get("translation")).unwrap_or([0.0; 3]);
    let [x, y, z, w] = floats(node.get("rotation")).unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let [sx, sy, sz] = floats(node.get("scale")).unwrap_or([1.0; 3]);
    [
        [
            (1.0 - 2.0 * (y * y + z * z)) * sx,
            2.0 * (x * y - z * w) * sy,
            2.0 * (x * z + y * w) * sz,
            tx,
        ],
        [
            2.0 * (x * y + z * w) * sx,
            (1.0 - 2.0 * (x * x + z * z)) * sy,
            2.0 * (y * z - x * w) * sz,
            ty,
        ],
        [
            2.0 * (x * z - y * w) * sx,
            2.0 * (y * z + x * w) * sy,
            (1.0 - 2.0 * (x * x + y * y)) * sz,
            tz,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// The point `p` through `m`.
fn apply(m: &Mat, [x, y, z]: [f32; 3]) -> [f32; 3] {
    let [r0, r1, r2, _] = *m;
    [r0, r1, r2].map(|[a, b, c, d]| a * x + b * y + c * z + d)
}

/// A solid box met from outside: the distance to the entry face and its normal.
pub(crate) fn slab(
    o: [f32; 3],
    d: [f32; 3],
    lo: [f32; 3],
    hi: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let (mut t0, mut t1, mut normal) = (f32::NEG_INFINITY, f32::INFINITY, [0.0; 3]);
    for (k, (((o, d), lo), hi)) in o.into_iter().zip(d).zip(lo).zip(hi).enumerate() {
        if d.abs() < 1e-9 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        if a > t0 {
            t0 = a;
            normal = std::array::from_fn(|i| if i == k { -d.signum() } else { 0.0 });
        }
        t1 = t1.min(b);
    }
    (t0 <= t1 && t0 > EPS).then_some((t0, normal))
}

/// A cylinder of radius `r` along x, `|x| <= l/2`, met from outside; its end caps are ignored.
// ponytail: no end caps; a beam along the pipe's axis passes through it.
fn pipe_hit(o: [f32; 3], d: [f32; 3], l: f32, r: f32) -> Option<(f32, [f32; 3])> {
    let ([ox, oy, oz], [dx, dy, dz]) = (o, d);
    let a = dy * dy + dz * dz;
    let b = 2.0 * (oy * dy + oz * dz);
    let disc = b * b - 4.0 * a * (oy * oy + oz * oz - r * r);
    if a < 1e-12 || disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / (2.0 * a);
    ((t > EPS) && (ox + t * dx).abs() <= l / 2.0)
        .then_some((t, [0.0, (oy + t * dy) / r, (oz + t * dz) / r]))
}

/// A room's floor, back wall and side walls, each met only from the inside; no ceiling, open front.
fn room_hit(o: [f32; 3], d: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> Option<(f32, [f32; 3])> {
    // axis, where the surface lies, and the sign of the direction that leaves the room through it.
    let [w, depth, _] = hi;
    let walls = [(2, 0.0, -1.0), (1, depth, 1.0), (0, w, 1.0), (0, -w, -1.0)];
    let at = |v: [f32; 3], k: usize| v.get(k).copied().unwrap_or(0.0);
    (walls.into_iter())
        .filter_map(|(k, pos, out)| {
            let dk = at(d, k);
            let t = (pos - at(o, k)) / dk;
            let inside = |p: f32, lo: f32, hi: f32| p >= lo - EPS && p <= hi + EPS;
            let on = (0..3).all(|j| inside(at(o, j) + t * at(d, j), at(lo, j), at(hi, j)));
            (dk * out > 0.0 && t > EPS && on)
                .then(|| (t, std::array::from_fn(|i| if i == k { -out } else { 0.0 })))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Triangles in the plan's frame, wound counter-clockwise seen from outside.
#[derive(Default)]
struct Tris {
    pos: Vec<[f32; 3]>,
    idx: Vec<u32>,
}

/// A box's corners are numbered `x | y << 1 | z << 2` (0 = lo, 1 = hi); one quad per face, outward.
const FACES: [[u32; 4]; 6] = [
    [1, 3, 7, 5],
    [0, 4, 6, 2],
    [2, 6, 7, 3],
    [0, 1, 5, 4],
    [4, 5, 7, 6],
    [0, 2, 3, 1],
];

impl Tris {
    fn base(&self) -> u32 {
        self.pos.len() as u32
    }

    fn quad(&mut self, q: [[f32; 3]; 4]) {
        let n = self.base();
        self.pos.extend(q);
        self.idx.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    fn cuboid(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        let n = self.base();
        let at = |i: u32, bit: u32, lo: f32, hi: f32| if i >> bit & 1 == 0 { lo } else { hi };
        self.pos.extend((0..8).map(|i| {
            [
                at(i, 0, lo[0], hi[0]),
                at(i, 1, lo[1], hi[1]),
                at(i, 2, lo[2], hi[2]),
            ]
        }));
        for f in FACES {
            self.idx
                .extend([f[0], f[1], f[2], f[0], f[2], f[3]].map(|i| n + i));
        }
    }

    /// A box-section strut between two points, `s` thick each way; `n` is a unit vector across it.
    fn strut(&mut self, a: [f32; 3], b: [f32; 3], s: f32, n: [f32; 3]) {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        if l < 1e-6 {
            return;
        }
        let u = u.map(|v| v / l);
        // (n x u) lies across the strut, so (u, w, n) is right-handed like the cuboid's corners.
        let w = [
            n[1] * u[2] - n[2] * u[1],
            n[2] * u[0] - n[0] * u[2],
            n[0] * u[1] - n[1] * u[0],
        ];
        let base = self.base();
        self.pos.extend((0..8u32).map(|i| {
            let e = if i & 1 == 0 { a } else { b };
            let (sw, sn) = (
                if i & 2 == 0 { -s } else { s },
                if i & 4 == 0 { -s } else { s },
            );
            {
                let ([e0, e1, e2], [w0, w1, w2], [n0, n1, n2]) = (e, w, n);
                [
                    e0 + sw * w0 + sn * n0,
                    e1 + sw * w1 + sn * n1,
                    e2 + sw * w2 + sn * n2,
                ]
            }
        }));
        for f in FACES {
            self.idx
                .extend([f[0], f[1], f[2], f[0], f[2], f[3]].map(|i| base + i));
        }
    }

    /// A 16-sided prism along x whose vertices include 0°, 90°, 180° and 270°.
    fn prism(&mut self, l: f32, r: f32) {
        let n = self.base();
        for x in [-l / 2.0, l / 2.0] {
            self.pos.extend((0..16).map(|i| {
                let (s, c) = (i as f32 * 22.5_f32.to_radians()).sin_cos();
                [x, r * c, r * s]
            }));
        }
        for i in 0..16 {
            let (a, b) = (n + i, n + (i + 1) % 16);
            self.idx.extend([a, b, b + 16, a, b + 16, a + 16]);
        }
        for i in 1..15 {
            let (a, b) = (n + i, n + i + 1);
            self.idx.extend([n + 16, a + 16, b + 16, n, b, a]);
        }
    }
}

/// VIS-27, VIS-104: a truss's diagonals in its own frame, `x0` to `x1` long: each one's end points and the
/// unit vector across it. Bays in the outer loop and the four faces in the inner one. FIX-50: a truss
/// shorter than two strut widths has no room for a diagonal, so none.
fn truss_diagonals(x0: f32, x1: f32, size: f32) -> Vec<([f32; 3], [f32; 3], [f32; 3])> {
    let (c, e) = (size / 6.0, size / 2.0);
    let (m, s) = (e - c / 2.0, c / 4.0);
    let bays = ((x1 - x0) / size).round().max(1.0);
    let l = (x1 - x0) / bays;
    if x1 - x0 < 2.0 * s {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in 0..bays as u32 {
        let (xa, o) = (x0 + k as f32 * l, if k % 2 == 0 { -m } else { m });
        for (on_y, sign) in [(true, -1.0), (true, 1.0), (false, -1.0), (false, 1.0)] {
            let pt = |x: f32, o: f32| {
                let x = x.max(x0 + s).min(x1 - s);
                if on_y {
                    [x, sign * m, o]
                } else {
                    [x, o, sign * m]
                }
            };
            let n = if on_y {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            out.push((pt(xa, o), pt(xa + l, -o), n));
        }
    }
    out
}

impl Part {
    /// VIS-104: the part's round bars in the plan's frame: a pipe is one, a truss its four long tubes and
    /// then its diagonals, every other kind none. A drawn square bar counts as a tube 1.1 times its half width.
    pub fn tubes(&self) -> Vec<Tube> {
        let turn = |v: [f32; 3]| {
            let q = orient(self.rot, self.tilt, self.roll, v);
            [self.at.x + q[0], self.at.y + q[1], self.at.z + q[2]]
        };
        let tube = |a, b, r| Tube {
            a: turn(a),
            b: turn(b),
            r,
        };
        match (&self.shape, self.extent()) {
            (Shape::Pipe { diameter, .. }, Some(([x0, ..], [x1, ..]))) => {
                vec![tube([x0, 0.0, 0.0], [x1, 0.0, 0.0], diameter / 2.0)]
            }
            (Shape::Truss { size, .. }, Some(([x0, ..], [x1, ..]))) => {
                let (c, e) = (size / 6.0, size / 2.0);
                let mut out: Vec<Tube> = [(-e, -e), (e - c, -e), (-e, e - c), (e - c, e - c)]
                    .map(|(y, z)| (y + c / 2.0, z + c / 2.0))
                    .map(|(y, z)| tube([x0, y, z], [x1, y, z], c / 2.0 * 1.1))
                    .into();
                out.extend(
                    truss_diagonals(x0, x1, *size)
                        .into_iter()
                        .map(|(a, b, _)| tube(a, b, size / 24.0 * 1.1)),
                );
                out
            }
            _ => Vec::new(),
        }
    }

    /// VIS-30: the part's triangles in its own frame (before `at` and the turn): positions and
    /// indices, wound counter-clockwise seen from outside (a Room: from inside); empty for a Mesh.
    pub fn triangles(&self) -> (Vec<[f32; 3]>, Vec<u32>) {
        let t = self.tris();
        (t.pos, t.idx)
    }

    /// VIS-27: the part's own geometry in the plan's frame; empty for a Mesh.
    fn tris(&self) -> Tris {
        let mut t = Tris::default();
        let ext = self.extent();
        match (&self.shape, ext) {
            (
                Shape::Stairs {
                    depth,
                    height,
                    steps,
                    ..
                },
                Some((lo, hi)),
            ) => {
                let n = *steps as f32;
                for k in 0..*steps {
                    let k = k as f32;
                    t.cuboid(
                        [lo[0], k * depth / n, 0.0],
                        [hi[0], *depth, (k + 1.0) * height / n],
                    );
                }
            }
            (Shape::Room { .. }, Some(([x0, y0, z0], [x1, y1, z1]))) => {
                t.quad([[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]]);
                t.quad([[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]]);
                t.quad([[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]]);
                t.quad([[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]]);
            }
            (Shape::Truss { size, .. }, Some(([x0, ..], [x1, ..]))) => {
                // Four chords, their outer faces on the envelope.
                let (c, e) = (size / 6.0, size / 2.0);
                for (y, z) in [(-e, -e), (e - c, -e), (-e, e - c), (e - c, e - c)] {
                    t.cuboid([x0, y, z], [x1, y + c, z + c]);
                }
                // Diagonals: a zig-zag on each face between the chords, a bay about `size` long.
                for (a, b, n) in truss_diagonals(x0, x1, *size) {
                    t.strut(a, b, size / 24.0, n);
                }
            }
            (Shape::Pipe { length, diameter }, _) => t.prism(*length, diameter / 2.0),
            (_, Some((lo, hi))) => t.cuboid(lo, hi),
            (_, None) => {}
        }
        t
    }

    /// VIS-27: a glTF 2.0 binary of the part, y up (the plan's (x, y, z) is (x, z, -y)).
    fn glb(&self) -> Vec<u8> {
        let t = self.tris();
        let pos: Vec<[f32; 3]> = t.pos.iter().map(|&[x, y, z]| [x, z, -y]).collect();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &pos {
            for ((l, h), v) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
                (*l, *h) = (l.min(*v), h.max(*v));
            }
        }
        let bin: Vec<u8> = (pos.iter().flatten().flat_map(|v| v.to_le_bytes()))
            .chain(t.idx.iter().flat_map(|i| i.to_le_bytes()))
            .collect();
        let (nv, ni) = (pos.len(), t.idx.len());
        let mut json = serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1, "mode": 4}]}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": nv, "type": "VEC3", "min": lo, "max": hi},
                {"bufferView": 1, "componentType": 5125, "count": ni, "type": "SCALAR"},
            ],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": nv * 12, "target": 34962},
                {"buffer": 0, "byteOffset": nv * 12, "byteLength": ni * 4, "target": 34963},
            ],
            "buffers": [{"byteLength": bin.len()}],
        })
        .to_string()
        .into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        // ponytail: the BIN chunk is floats and u32 only, so it is always a multiple of 4.
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = b"glTF".to_vec();
        for n in [2, total, json.len()] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }
}

/// VIS-59: the house light's brightness at 100 %, in cd/m².
pub const HOUSE_FULL: f32 = 3000.0;
/// VIS-59: the level of a new stage, in percent.
pub const HOUSE_START: u8 = 30;
/// VIS-60: one step of the level, in percent.
pub const HOUSE_STEP: u8 = 10;

/// VIS-59: the ambient brightness of a level (clamped to 100).
pub fn house_brightness(level: u8) -> f32 {
    f32::from(level.min(100)) * HOUSE_FULL / 100.0
}

/// VIS-60: the level one step up or down, stopping at 0 and 100.
pub fn house_step(level: u8, up: bool) -> u8 {
    if up {
        level.saturating_add(HOUSE_STEP).min(100)
    } else {
        level.saturating_sub(HOUSE_STEP)
    }
}

/// VIS-60: `]` steps up, `[` down; nothing while a field is typed in.
pub fn house_key(key: char, typing: bool) -> Option<bool> {
    match (key, typing) {
        (']', false) => Some(true),
        ('[', false) => Some(false),
        _ => None,
    }
}

/// VIS-76: the haze level of a new stage, in percent.
pub const HAZE_START: u8 = 50;
/// VIS-76: at 100 % a wall this far away (metres) is half hidden by the fog.
pub const HAZE_WALL: f32 = 20.0;
/// VIS-76: the fog's linear grey at house light 100 %.
pub const HAZE_SHADE: f32 = 0.05;

/// VIS-76: Bevy's exponential fog density of a level (what shows of a point at d is exp(-density d)).
pub fn haze_density(level: u8) -> f32 {
    std::f32::consts::LN_2 / HAZE_WALL * f32::from(level.min(100)) / 100.0
}

/// VIS-76: the fog's linear grey, the house light's level scaled down.
pub fn haze_colour(house: u8) -> [f32; 3] {
    [f32::from(house.min(100)) / 100.0 * HAZE_SHADE; 3]
}

/// VIS-77: the level one step up or down, as the house light's.
pub fn haze_step(level: u8, up: bool) -> u8 {
    house_step(level, up)
}

/// VIS-77: `}` steps up, `{` down; nothing while a field is typed in.
pub fn haze_key(key: char, typing: bool) -> Option<bool> {
    match (key, typing) {
        ('}', false) => Some(true),
        ('{', false) => Some(false),
        _ => None,
    }
}

/// The nearest step of a level, clamped to 0..=100 (a half up).
fn to_step(level: i32, fallback: u8) -> u8 {
    let step = i32::from(HOUSE_STEP);
    let l = (level.clamp(0, 100) + step / 2) / step * step;
    u8::try_from(l.min(100)).unwrap_or(fallback)
}

/// VIS-26..29: the parts, the models of the Meshes among them, and the undo steps.
#[derive(Debug, Clone, Default)]
pub struct Stage {
    /// VIS-76: the haze, a view setting (no undo step); `None` is `HAZE_START`.
    haze: Option<u8>,
    /// VIS-83: the beam quality, a view setting (no undo step); `None` is `Full`.
    quality: Option<Quality>,
    /// VIS-59: the house light, a view setting (no undo step); `None` is `HOUSE_START`.
    house: Option<u8>,
    /// VIS-65: the number over every placed fixture, a view setting (no undo step).
    numbers: bool,
    /// VIS-70: the layout and each view's type, a view setting (no undo step); `None` is one
    /// Perspective view.
    views: Option<(ViewLayout, Vec<ViewType>)>,
    parts: Vec<Part>,
    /// By the Mesh's `file`; kept for the stage's life so an undone removal has its model back.
    models: BTreeMap<String, Vec<u8>>,
    undo: VecDeque<Vec<Part>>,
    redo: Vec<Vec<Part>>,
    /// VIS-44: the other programs' objects the last `from_mvr` could not use (not saved, no undo).
    skipped: usize,
}

/// VIS-44: the MVR elements that are stage objects; `Fixture` is the patch's, never a part.
const FOREIGN: [&str; 5] = [
    "SceneObject",
    "Truss",
    "Support",
    "VideoScreen",
    "Projector",
];

/// VIS-44: an object another program wrote, as read from the XML.
#[derive(Default)]
struct Foreign {
    uuid: String,
    name: String,
    matrix: String,
    file: Option<String>,
}

impl Stage {
    /// VIS-44: how many objects of another program the file's reading left out (3DS, no file).
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    pub fn new() -> Stage {
        Stage::default()
    }

    /// VIS-59: the house light level, 0..=100 in steps of 10.
    pub fn house(&self) -> u8 {
        self.house.unwrap_or(HOUSE_START)
    }

    /// VIS-59: set the level, clamped to 0..=100 and rounded to the nearest step (a half up).
    pub fn set_house(&mut self, level: i32) {
        self.house = Some(to_step(level, HOUSE_START));
    }

    /// VIS-76: the haze level, 0..=100 in steps of 10.
    pub fn haze(&self) -> u8 {
        self.haze.unwrap_or(HAZE_START)
    }

    /// VIS-76: set the level, clamped and rounded as the house light's.
    pub fn set_haze(&mut self, level: i32) {
        self.haze = Some(to_step(level, HAZE_START));
    }

    /// VIS-65: whether the numbers show over the placed fixtures.
    pub fn numbers(&self) -> bool {
        self.numbers
    }

    pub fn set_numbers(&mut self, on: bool) {
        self.numbers = on;
    }

    /// VIS-70: the layout and the type of each view, in slot order.
    pub fn views(&self) -> (ViewLayout, &[ViewType]) {
        match &self.views {
            Some((l, t)) => (*l, t),
            None => (ViewLayout::One, ViewLayout::One.defaults()),
        }
    }

    /// VIS-70: keep the views; a count of types that is not the layout's changes nothing.
    pub fn set_views(&mut self, layout: ViewLayout, types: &[ViewType]) {
        if types.len() == layout.count() {
            self.views = Some((layout, types.to_vec()));
        }
    }

    /// VIS-83: the beam quality.
    pub fn quality(&self) -> Quality {
        self.quality.unwrap_or_default()
    }

    /// VIS-83: set the beam quality.
    pub fn set_quality(&mut self, q: Quality) {
        self.quality = Some(q);
    }

    /// VIS-31: without a stage file, V1's deck as the one part.
    pub fn v1(deck: &Deck) -> Stage {
        let part = Part {
            id: "5d0c7a1e-3b2f-4c68-9e14-7a8b6f2d0c35".into(),
            name: "Deck".into(),
            at: At {
                x: 0.0,
                y: 0.0,
                z: -deck.height,
            },
            rot: 0.0,
            tilt: 0.0,
            roll: 0.0,
            colour: None,
            shape: Shape::Deck {
                width: deck.width,
                depth: deck.depth,
                height: deck.height,
            },
        };
        Stage {
            parts: vec![part],
            ..Stage::default()
        }
    }

    /// VIS-30: what V1's rules see: the widest deck, the deepest deck's back edge, down to the
    /// lowest room or deck (0 each without one).
    pub fn deck(&self) -> Deck {
        let mut d = Deck {
            width: 0.0,
            depth: 0.0,
            height: 0.0,
        };
        for p in &self.parts {
            let (is_deck, ok) = match p.shape {
                Shape::Deck { width, .. } => {
                    d.width = d.width.max(width);
                    (true, true)
                }
                Shape::Room { .. } => (false, true),
                _ => (false, false),
            };
            for v in p.corners().into_iter().filter(|_| ok) {
                if is_deck {
                    d.depth = d.depth.max(p.at.y + v[1]);
                }
                d.height = d.height.max(-(p.at.z + v[2]));
            }
        }
        d
    }

    /// VIS-30: the back wall's y of the deepest Room; `None` without a Room.
    pub(crate) fn room_back(&self) -> Option<f32> {
        (self.parts.iter())
            .filter(|p| matches!(p.shape, Shape::Room { .. }))
            .flat_map(|p| p.corners().into_iter().map(|v| p.at.y + v[1]))
            .max_by(f32::total_cmp)
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn model(&self, file: &str) -> Option<&[u8]> {
        self.models.get(file).map(Vec::as_slice)
    }

    /// Checks `part` with the model given, or else the one held for its file.
    fn vet(&self, part: &Part, model: Option<&[u8]>) -> Result<(), String> {
        let held = match &part.shape {
            Shape::Mesh { file, .. } => self.model(file),
            _ => None,
        };
        part.check(model.or(held))
    }

    /// Holds a Mesh's model, which an undone removal needs back.
    fn keep(&mut self, part: &Part, model: Option<Vec<u8>>) {
        if let (Some(m), Shape::Mesh { file, .. }) = (model, &part.shape) {
            self.models.insert(file.clone(), m);
        }
    }

    /// VIS-28: `next` becomes the parts, the old ones one undo step; a new change ends redo.
    fn commit(&mut self, next: Vec<Part>) {
        self.undo
            .push_back(std::mem::replace(&mut self.parts, next));
        if self.undo.len() > UNDO {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    /// VIS-26: adds a part; a refused one changes nothing. `model` is a Mesh's glTF bytes.
    pub fn add(&mut self, part: Part, model: Option<Vec<u8>>) -> Result<(), String> {
        if self.parts.iter().any(|p| p.id == part.id) {
            return Err(format!("part {} is already on the stage", part.id));
        }
        self.vet(&part, model.as_deref())?;
        let mut next = self.parts.clone();
        next.push(part.clone());
        self.keep(&part, model);
        self.commit(next);
        Ok(())
    }

    /// VIS-26: replaces the part with the same id, in place.
    pub fn edit(&mut self, part: Part, model: Option<Vec<u8>>) -> Result<(), String> {
        let i = (self.parts.iter().position(|p| p.id == part.id))
            .ok_or_else(|| format!("no part {} on the stage", part.id))?;
        self.vet(&part, model.as_deref())?;
        let mut next = self.parts.clone();
        if let Some(slot) = next.get_mut(i) {
            *slot = part.clone();
        }
        self.keep(&part, model);
        self.commit(next);
        Ok(())
    }

    /// VIS-38: replaces each part by id, in place, as one undo step; one unknown id or refused
    /// part refuses the whole list and changes nothing.
    pub fn edit_each(&mut self, parts: Vec<(Part, Option<Vec<u8>>)>) -> Result<(), String> {
        let mut next = self.parts.clone();
        for (part, model) in &parts {
            let slot = (next.iter_mut().find(|p| p.id == part.id))
                .ok_or_else(|| format!("no part {} on the stage", part.id))?;
            self.vet(part, model.as_deref())?;
            *slot = part.clone();
        }
        for (part, model) in parts {
            self.keep(&part, model);
        }
        self.commit(next);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let i = (self.parts.iter().position(|p| p.id == id))
            .ok_or_else(|| format!("no part {id} on the stage"))?;
        let mut next = self.parts.clone();
        next.remove(i);
        self.commit(next);
        Ok(())
    }

    /// VIS-41: removes all of `ids` as one undo step; an empty list or an unknown id refuses the
    /// whole list and changes nothing.
    pub fn remove_each(&mut self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Err("no parts to remove".into());
        }
        if let Some(id) = ids
            .iter()
            .find(|id| !self.parts.iter().any(|p| p.id == **id))
        {
            return Err(format!("no part {id} on the stage"));
        }
        let next = (self.parts.iter())
            .filter(|p| !ids.contains(&p.id))
            .cloned()
            .collect();
        self.commit(next);
        Ok(())
    }

    /// VIS-28: steps back; false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.parts, prev));
        true
    }

    /// VIS-28: steps forward again; false when there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push_back(std::mem::replace(&mut self.parts, next));
        true
    }

    /// VIS-29: the nearest part surface a beam from `from` along the unit `dir` meets.
    pub fn hit(&self, from: [f32; 3], dir: [f32; 3]) -> Option<Hit> {
        (self.hits(from, dir))
            .map(|(_, h)| h)
            .min_by(|a, b| a.t.total_cmp(&b.t))
    }

    /// VIS-29, VIS-88: every part's first surface the ray meets.
    pub(crate) fn hits(
        &self,
        from: [f32; 3],
        dir: [f32; 3],
    ) -> impl Iterator<Item = (&Part, Hit)> + '_ {
        self.parts.iter().filter_map(move |p| {
            let rel = [from[0] - p.at.x, from[1] - p.at.y, from[2] - p.at.z];
            let (t, n) = p.hit_local(p.unturn(rel), p.unturn(dir))?;
            let hit = Hit {
                id: p.id.clone(),
                t,
                at: [
                    from[0] + t * dir[0],
                    from[1] + t * dir[1],
                    from[2] + t * dir[2],
                ],
                normal: orient(p.rot, p.tilt, p.roll, n),
            };
            Some((p, hit))
        })
    }

    /// VIS-37: the nearest part a click ray meets and its distance: a part by its surface, a Mesh
    /// by its bounds (which never stop a beam, so [`Stage::hit`] has no use for them).
    pub fn pick(&self, from: [f32; 3], dir: [f32; 3]) -> Option<(String, f32)> {
        (self.parts.iter())
            .filter_map(|p| {
                let rel = [from[0] - p.at.x, from[1] - p.at.y, from[2] - p.at.z];
                let (o, d) = (p.unturn(rel), p.unturn(dir));
                let t = match &p.shape {
                    Shape::Mesh { file, scale } => {
                        let (lo, hi) = mesh_bounds(self.model(file)?, *scale)?;
                        slab(o, d, lo, hi)?.0
                    }
                    _ => p.hit_local(o, d)?.0,
                };
                Some((p.id.clone(), t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// VIS-29, VIS-103: where a beam ends: (distance, normal facing it) on the first part but a truss or
    /// a pipe, else on the floor under the lowest deck, else [`MAX_THROW`] on.
    pub fn end(&self, from: [f32; 3], dir: [f32; 3]) -> (f32, [f32; 3]) {
        let first = (self.hits(from, dir))
            .filter(|(p, _)| !matches!(p.shape, Shape::Truss { .. } | Shape::Pipe { .. }))
            .map(|(_, h)| h)
            .min_by(|a, b| a.t.total_cmp(&b.t));
        if let Some(h) = first {
            return (h.t, h.normal);
        }
        let floor = -self.deck().height;
        if dir[2] < 0.0 {
            return (((floor - from[2]) / dir[2]).max(0.0), [0.0, 0.0, 1.0]);
        }
        (crate::MAX_THROW, dir.map(|c| -c))
    }

    /// VIS-107: whether a part on the stage cuts beams. Without one the window draws as it did before V3l.
    pub fn has_tubes(&self) -> bool {
        (self.parts.iter()).any(|p| matches!(p.shape, Shape::Truss { .. } | Shape::Pipe { .. }))
    }

    /// VIS-105: every tube of the stage, in groups a beam can skip.
    pub fn tubes(&self) -> Tubes {
        Tubes::new(self.parts.iter().map(Part::tubes))
    }

    /// VIS-27: the stage as MVR 1.6: a zip with the scene description and a geometry file per part.
    pub fn to_mvr(&self) -> Result<Vec<u8>, String> {
        let esc = |s: &str| quick_xml::escape::escape(s).into_owned();
        let (mut data, mut objects) = (String::new(), String::new());
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for p in &self.parts {
            let mut json = serde_json::to_value(p).map_err(|e| e.to_string())?;
            if let Value::Object(m) = &mut json {
                m.remove("id");
            }
            data.push_str(&format!(
                "<Part uuid=\"{}\">{}</Part>\n",
                esc(&p.id),
                esc(&json.to_string())
            ));
            let (file, bytes) = match &p.shape {
                Shape::Mesh { file, .. } => {
                    let m = (self.model(file))
                        .ok_or_else(|| format!("{}: model {file:?} is missing", p.name))?;
                    let gltf = file.to_ascii_lowercase().ends_with(".gltf");
                    let ext = if gltf { "gltf" } else { "glb" };
                    (format!("{}.{ext}", p.id), m.to_vec())
                }
                _ => (format!("{}.glb", p.id), p.glb()),
            };
            let (u, v, w) = (
                orient(p.rot, p.tilt, p.roll, [1.0, 0.0, 0.0]),
                orient(p.rot, p.tilt, p.roll, [0.0, 1.0, 0.0]),
                orient(p.rot, p.tilt, p.roll, [0.0, 0.0, 1.0]),
            );
            let o = [p.at.x * 1000.0, p.at.y * 1000.0, p.at.z * 1000.0];
            let m: String = [u, v, w, o]
                .iter()
                .map(|[x, y, z]| format!("{{{x},{y},{z}}}"))
                .collect();
            objects.push_str(&format!(
                "<SceneObject uuid=\"{}\" name=\"{}\"><Matrix>{m}</Matrix>\
                 <Geometries><Geometry3D fileName=\"{}\"/></Geometries></SceneObject>\n",
                esc(&p.id),
                esc(&p.name),
                esc(&file)
            ));
            files.push((file, bytes));
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n\
             <GeneralSceneDescription verMajor=\"1\" verMinor=\"6\" provider=\"CMDMXVIZ\" providerVersion=\"{}\">\n\
             <UserData><Data provider=\"CMDMXVIZ\" ver=\"1\" house=\"{}\" haze=\"{}\" quality=\"{}\" layout=\"{}\" views=\"{}\"{}>\n{data}</Data></UserData>\n\
             <Scene><Layers><Layer uuid=\"{LAYER}\" name=\"CMDMXVIZ stage\"><ChildList>\n{objects}</ChildList></Layer></Layers></Scene>\n\
             </GeneralSceneDescription>\n",
            env!("CARGO_PKG_VERSION"),
            self.house(),
            self.haze(),
            match self.quality() {
                Quality::Full => "full",
                Quality::Fast => "fast",
            },
            self.views().0.key(),
            self.views()
                .1
                .iter()
                .map(|t| t.key())
                .collect::<Vec<_>>()
                .join(" "),
            if self.numbers { " numbers=\"1\"" } else { "" }
        );
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        files.insert(0, (XML.to_string(), xml.into_bytes()));
        for (name, bytes) in files {
            let stored = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file(name, stored).map_err(|e| e.to_string())?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
    }

    /// VIS-27: a stage from an MVR file (with no undo steps). Anything wrong is an error and no parts.
    pub fn from_mvr(bytes: &[u8]) -> Result<Stage, String> {
        use quick_xml::events::{BytesStart, Event};
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let mut entry = |name: &str| -> Result<Vec<u8>, String> {
            let mut f = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
            let mut b = Vec::new();
            f.read_to_end(&mut b).map_err(|e| format!("{name}: {e}"))?;
            Ok(b)
        };
        let xml = String::from_utf8(entry(XML)?).map_err(|e| format!("{XML}: {e}"))?;
        let attr = |e: &BytesStart, key: &str| -> Option<String> {
            (e.attributes().flatten())
                .find(|a| a.key.as_ref() == key)
                .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
                .map(|v| v.into_owned())
        };
        let bad = |e: quick_xml::Error| format!("{XML}: {e}");
        let mut reader = quick_xml::Reader::from_str(&xml);
        let (mut depth, mut root, mut object) = (0, false, None);
        // VIS-44: inside a Fixture (its depth), and the other programs' objects open (each with its
        // depth; a nested one is read on its own).
        let (mut fixture, mut in_matrix) = (0u32, false);
        let mut open: Vec<(Foreign, i32)> = Vec::new();
        let mut foreigns: Vec<Foreign> = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        let mut geometry: BTreeMap<String, String> = BTreeMap::new();
        let (mut house, mut haze, mut quality) = (None, None, Quality::Full);
        let mut numbers = false;
        let mut views = None;
        loop {
            match reader.read_event().map_err(bad)? {
                Event::Eof => break,
                Event::Start(e) => match e.name().as_ref() {
                    "Part" => {
                        let id = attr(&e, "uuid").ok_or("a Part has no uuid")?;
                        let end = e.to_end().into_owned();
                        let raw = reader.read_text(end.name()).map_err(bad)?.into_inner();
                        let text = quick_xml::escape::unescape(&raw).map_err(|e| e.to_string())?;
                        let mut v: Value =
                            serde_json::from_str(&text).map_err(|e| e.to_string())?;
                        v.as_object_mut()
                            .ok_or("a Part is not an object")?
                            .insert("id".into(), id.into());
                        parts.push(serde_json::from_value(v).map_err(|e| e.to_string())?);
                    }
                    name => {
                        depth += 1;
                        root |= name == "GeneralSceneDescription";
                        if name == "Data" && attr(&e, "provider").as_deref() == Some("CMDMXVIZ") {
                            house = attr(&e, "house").and_then(|h| h.trim().parse::<i32>().ok());
                            haze = attr(&e, "haze").and_then(|h| h.trim().parse::<i32>().ok());
                            numbers = attr(&e, "numbers").as_deref() == Some("1");
                            // VIS-70: both must read and agree, else one Perspective view.
                            views = attr(&e, "layout")
                                .and_then(|l| ViewLayout::parse(l.trim()))
                                .zip(attr(&e, "views").and_then(|v| {
                                    v.split_whitespace()
                                        .map(ViewType::parse)
                                        .collect::<Option<Vec<_>>>()
                                }));
                            quality = match attr(&e, "quality").as_deref() {
                                Some("fast") => Quality::Fast,
                                _ => Quality::Full,
                            };
                        }
                        if name == "SceneObject" {
                            object = attr(&e, "uuid");
                        } else if let ("Geometry3D", Some(id), Some(f)) =
                            (name, &object, attr(&e, "fileName"))
                        {
                            // The object's own geometry: a later object's never overwrites it.
                            geometry.entry(id.clone()).or_insert(f);
                        }
                        if fixture > 0 {
                            fixture += 1;
                        } else if name == "Fixture" {
                            fixture = 1;
                        } else if FOREIGN.contains(&name) {
                            open.push((Foreign::start(&e, &attr), depth));
                        } else if let Some((o, at)) = open.last_mut() {
                            // Only the object's own Matrix, not a geometry's or a child's.
                            in_matrix = name == "Matrix" && depth == *at + 1;
                            // ponytail: only the first Geometry3D; Symbol references are not read
                            // (counted as skipped). Upgrade: follow the Symbol's geometry.
                            if name == "Geometry3D" && o.file.is_none() {
                                o.file = attr(&e, "fileName");
                            }
                        }
                    }
                },
                Event::Empty(e) => {
                    let name = e.name();
                    if let ("Geometry3D", Some(id), Some(f)) =
                        (name.as_ref(), &object, attr(&e, "fileName"))
                    {
                        geometry.entry(id.clone()).or_insert(f);
                    }
                    if fixture == 0 {
                        if FOREIGN.contains(&name.as_ref()) {
                            foreigns.push(Foreign::start(&e, &attr));
                        } else if let Some((o, _)) = open.last_mut() {
                            if name.as_ref() == "Geometry3D" && o.file.is_none() {
                                o.file = attr(&e, "fileName");
                            }
                        }
                    }
                }
                Event::Text(t) if in_matrix => {
                    if let Some((o, _)) = open.last_mut() {
                        o.matrix = t.xml10_content().trim().to_string();
                    }
                }
                Event::End(_) => {
                    if open.last().is_some_and(|(_, at)| *at == depth) {
                        foreigns.extend(open.pop().map(|(o, _)| o));
                    }
                    in_matrix = false;
                    fixture = fixture.saturating_sub(1);
                    depth -= 1;
                }
                _ => {}
            }
        }
        if !root || depth != 0 {
            return Err(format!("{XML} is not a scene description"));
        }
        let mut stage = Stage::new();
        if let Some(h) = house {
            stage.set_house(h);
        }
        if let Some(h) = haze {
            stage.set_haze(h);
        }
        stage.set_quality(quality);
        stage.set_numbers(numbers);
        if let Some((l, t)) = views {
            stage.set_views(l, &t);
        }
        let own: Vec<String> = parts.iter().map(|p| p.id.to_lowercase()).collect();
        for p in parts {
            let model = geometry.get(&p.id).and_then(|f| entry(f).ok());
            stage.add(p, model)?;
        }
        // VIS-44: the other programs' objects, after CMDMXVIZ's own (which are read as Parts).
        // ponytail: a parent Group's matrix is not composed (as the core's fixture reader), so a
        // transformed group's content lands at its local position; upgrade: compose the parents'
        // matrices, here and in the core's fixture reader together.
        for o in foreigns {
            let id = o.uuid.to_lowercase();
            if own.contains(&id) {
                continue;
            }
            let model = (o.file.as_deref())
                .filter(|f| {
                    let f = f.to_lowercase();
                    f.ends_with(".glb") || f.ends_with(".gltf")
                })
                .and_then(|f| Some((f, entry(f).ok()?)));
            let p = cmdmx_core::mvr::place(&o.matrix);
            let added = model.and_then(|(f, bytes)| {
                let part = Part {
                    id,
                    name: o.name,
                    at: At {
                        x: p.x,
                        y: p.y,
                        z: p.z,
                    },
                    rot: p.rot,
                    tilt: p.tilt,
                    roll: p.roll,
                    colour: None,
                    shape: Shape::Mesh {
                        file: f.to_string(),
                        scale: 1.0,
                    },
                };
                stage.add(part, Some(bytes)).ok()
            });
            stage.skipped += usize::from(added.is_none());
        }
        stage.undo.clear();
        Ok(stage)
    }
}

impl Foreign {
    fn start(
        e: &quick_xml::events::BytesStart,
        attr: &dyn Fn(&quick_xml::events::BytesStart, &str) -> Option<String>,
    ) -> Foreign {
        Foreign {
            uuid: attr(e, "uuid").unwrap_or_default(),
            name: attr(e, "name").unwrap_or_default(),
            ..Foreign::default()
        }
    }
}
