//! VIS-72..74 (V3f): a fixture's cells as it is built: where each lies on the lens, which beam it
//! throws and in which light it glows. Pure; the viewer draws what this says.

use crate::gdtf::Beam;
use crate::head::{aim, head_turn, mover_lens, orient};
use crate::{Kind, Light, Scene};

/// How a kind lays its cells on the lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Line,
    Rings,
    Grid,
}

impl Kind {
    /// VIS-72: a bar's cells stand in a line, a mover's and wash's are rings, the rest a grid.
    pub fn layout(&self) -> Layout {
        match self {
            Kind::Bar => Layout::Line,
            Kind::Mover | Kind::Wash => Layout::Rings,
            Kind::Dimmer | Kind::Other => Layout::Grid,
        }
    }
}

/// A cell's part of the lens, in the lens's own plane (x the body's +x, y its +y; the top as the
/// audience sees it is -y). Metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LensShape {
    Slot { x: f32, width: f32 },
    Ring { inner: f32, outer: f32 },
    Square { at: [f32; 2], side: f32 },
    Disc { radius: f32 },
}

/// A cell's lens: the GDTF part it lies on (`None`: the kind's lens, drawn on its place).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellLens {
    pub part: Option<usize>,
    pub shape: LensShape,
}

/// Which light a beam or lens carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Body,
    Cell(usize),
    Rings,
    /// VIS-36, VIS-92 (FIX-123): a bar's one pool, its cells' light mixed.
    Bar,
}

/// A beam before it meets a surface (plan coordinates, `dir` unit, angles in degrees, `lens` m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub from: [f32; 3],
    pub dir: [f32; 3],
    pub angle: f32,
    pub field: f32,
    pub lens: f32,
    /// VIS-100: the beam's own frame (unit, plan): the picture's right and top. It turns with the
    /// head; `dir x up = right`.
    pub right: [f32; 3],
    pub up: [f32; 3],
}

/// VIS-72: `n` cells on a lens `lens` wide; `pitch` is a line's cell width.
pub fn lay_cells(layout: Layout, n: usize, lens: f32, pitch: f32) -> Vec<LensShape> {
    let nf = n as f32;
    match layout {
        Layout::Line => (0..n)
            .map(|k| LensShape::Slot {
                x: (k as f32 - (nf - 1.0) / 2.0) * pitch,
                width: pitch,
            })
            .collect(),
        Layout::Rings => {
            let w = lens / 2.0 / nf;
            (0..n)
                .map(|k| LensShape::Ring {
                    inner: k as f32 * w,
                    outer: (k + 1) as f32 * w,
                })
                .collect()
        }
        Layout::Grid => {
            let cols = (nf.sqrt().ceil() as usize).max(1);
            let rows = n.div_ceil(cols);
            let side = lens / cols as f32;
            (0..n)
                .map(|k| LensShape::Square {
                    at: [
                        ((k % cols) as f32 - (cols as f32 - 1.0) / 2.0) * side,
                        ((k / cols) as f32 - (rows as f32 - 1.0) / 2.0) * side,
                    ],
                    side,
                })
                .collect()
        }
    }
}

/// VIS-73: the light of rings as one: cell `k` of `n` holds `(2k+1)/n²` of the lens.
pub fn mix(lights: &[Light]) -> Light {
    let n2 = (lights.len() * lights.len()) as f32;
    let (mut i, mut c) = (0.0, [0.0; 3]);
    for (k, l) in lights.iter().enumerate() {
        let s = (2 * k + 1) as f32 / n2 * l.i;
        i += s;
        for (a, b) in c.iter_mut().zip(l.rgb) {
            *a += s * b;
        }
    }
    if i > 0.0 {
        Light {
            i,
            rgb: c.map(|v| v / i),
        }
    } else {
        Light::DARK
    }
}

fn along(o: [f32; 3], d: [f32; 3], t: f32) -> [f32; 3] {
    [o[0] + t * d[0], o[1] + t * d[1], o[2] + t * d[2]]
}

impl Scene {
    fn beams_of(&self, index: usize) -> &[Beam] {
        let f = self.bodies.get(index).and_then(|b| self.fixture3d(b.id));
        f.map_or(&[], |f| &f.beams)
    }

    /// VIS-72..74: how many cell beams a body throws: its cells, or 0 for one beam (none, or the rings).
    fn cell_beams(&self, index: usize) -> usize {
        let Some(b) = self.bodies.get(index) else {
            return 0;
        };
        let n = b.cells.len();
        if self.beams_of(index).len() == n || b.kind.layout() != Layout::Rings {
            n
        } else {
            0
        }
    }

    /// VIS-72..74: the lights a body throws: one, one per cell, or one for its rings.
    pub fn sources(&self, index: usize) -> Vec<Source> {
        let Some(b) = self.bodies.get(index) else {
            return Vec::new();
        };
        match self.cell_beams(index) {
            0 if b.cells.is_empty() => vec![Source::Body],
            0 => vec![Source::Rings],
            n => (0..n).map(Source::Cell).collect(),
        }
    }

    /// VIS-36 (FIX-123): the pools a body throws: a bar with several cells one, else its `sources`.
    pub fn pools(&self, index: usize) -> Vec<Source> {
        match self.bodies.get(index) {
            Some(b) if b.kind == Kind::Bar && self.cell_beams(index) > 1 => vec![Source::Bar],
            _ => self.sources(index),
        }
    }

    /// VIS-92 (FIX-123): a pool's part of its fixture's light: a bar's one pool has all of it.
    pub fn pool_share(&self, index: usize, source: Source) -> f32 {
        if source == Source::Bar {
            1.0
        } else {
            self.share(index)
        }
    }

    /// VIS-93: each beam's part of its fixture's light: one over the beams the body throws.
    pub fn share(&self, index: usize) -> f32 {
        1.0 / self.cell_beams(index).max(1) as f32
    }

    /// VIS-72, VIS-74: each cell's lens; empty without cells.
    pub fn cell_lenses(&self, index: usize) -> Vec<CellLens> {
        let Some(b) = self.bodies.get(index) else {
            return Vec::new();
        };
        let (n, beams) = (b.cells.len(), self.beams_of(index));
        if n == 0 {
            return Vec::new();
        }
        if beams.len() == n {
            return (beams.iter())
                .map(|g| CellLens {
                    part: Some(g.part),
                    shape: LensShape::Disc { radius: g.radius },
                })
                .collect();
        }
        let (part, lens) = beams
            .first()
            .map_or((None, b.kind.lens()), |g| (Some(g.part), g.lens()));
        lay_cells(b.kind.layout(), n, lens, b.cell_lens())
            .into_iter()
            .map(|shape| CellLens { part, shape })
            .collect()
    }

    /// VIS-72..74: the beam of `source` of body `index`, before it meets a surface.
    pub fn ray(&self, index: usize, source: Source) -> Option<Ray> {
        if source == Source::Bar {
            return self.bar_ray(index);
        }
        let b = self.bodies.get(index)?;
        let n = b.cells.len();
        let f = self.fixture3d(b.id);
        let beams = self.beams_of(index);
        let layout = b.kind.layout();
        let own = n > 0 && beams.len() == n; // each cell on its own Beam
        let k = match source {
            Source::Body if n == 0 => None,
            Source::Cell(k) if k < n => Some(k),
            Source::Rings if n > 0 && layout == Layout::Rings => None,
            _ => return None,
        };
        // Rings share the body's head; other cells have their own.
        let head = match k {
            Some(k) if own || layout != Layout::Rings => b.cells.get(k)?.head,
            _ => b.head,
        };
        let rest = beams.first().map_or(b.kind.beam_angle(), |g| g.beam_angle);
        let (pan, tilt, zoom) = head.map_or((0.0, 0.0, rest), |h| (h.pan, h.tilt, h.zoom));
        let beam = match k {
            Some(k) if own => beams.get(k),
            _ => beams.first(),
        };
        let (angle, field) = match beam {
            Some(g) => {
                let a = if rest > 0.0 {
                    zoom * g.beam_angle / rest
                } else {
                    zoom
                };
                (a, g.field_at(a, b.kind))
            }
            None => (zoom, b.kind.field_angle(zoom)),
        };
        let place = self.lens_of(index, None)?;
        let (rot, t, roll) = (b.rot, b.tilt, b.roll);
        let (origin, dir, ex, ey, right, up, full) = match (f, beam) {
            (Some(f), Some(g)) => {
                let [o, d, ex, ey] = f.axes_part(g.part, rot, t, roll, pan, tilt)?;
                (along(place, o, 1.0), d, ex, ey, ex, ey, g.lens())
            }
            _ => {
                // A kind mover's lens turns with its head; a GDTF body without a Beam keeps it
                // on its place (FIX-68).
                let o = if b.kind == Kind::Mover && f.is_none() {
                    mover_lens(place, rot, t, roll, pan, tilt)
                } else {
                    place
                };
                let (ex, ey) = (
                    orient(rot, t, roll, [1.0, 0.0, 0.0]),
                    orient(rot, t, roll, [0.0, 1.0, 0.0]),
                );
                let own = |v| head_turn(rot, t, roll, pan, tilt, v);
                let (right, up) = (own([1.0, 0.0, 0.0]), own([0.0, 1.0, 0.0]));
                (
                    o,
                    aim(rot, t, roll, pan, tilt),
                    ex,
                    ey,
                    right,
                    up,
                    b.kind.lens(),
                )
            }
        };
        let shape = k.and_then(|k| self.cell_lenses(index).get(k).map(|c| c.shape));
        let (from, lens) = match shape {
            Some(LensShape::Slot { width, .. }) if beam.is_none() => {
                (self.lens_of(index, k)?, width)
            }
            Some(LensShape::Slot { x, width }) => (along(origin, ex, x), width),
            Some(LensShape::Square { at, side }) => {
                (along(along(origin, ex, at[0]), ey, at[1]), side)
            }
            _ => (origin, full),
        };
        Some(Ray {
            from,
            dir,
            angle,
            field,
            lens,
            right,
            up,
        })
    }

    /// VIS-36 (FIX-123): a bar's pool: from the middle of its cells, along their mean aim, as wide
    /// as the row of them.
    fn bar_ray(&self, index: usize) -> Option<Ray> {
        if self.pools(index) != [Source::Bar] {
            return None;
        }
        let rays: Vec<Ray> = (0..self.cell_beams(index))
            .filter_map(|k| self.ray(index, Source::Cell(k)))
            .collect();
        let (first, last) = (rays.first()?, rays.last()?);
        let dir = rays.iter().fold([0.0; 3], |a, r| {
            [a[0] + r.dir[0], a[1] + r.dir[1], a[2] + r.dir[2]]
        });
        let len = dir.iter().map(|v| v * v).sum::<f32>().sqrt();
        let [dx, dy, dz] = [
            last.from[0] - first.from[0],
            last.from[1] - first.from[1],
            last.from[2] - first.from[2],
        ];
        let span = (dx * dx + dy * dy + dz * dz).sqrt();
        Some(Ray {
            from: along(first.from, [dx, dy, dz], 0.5),
            dir: if len > 0.0 {
                dir.map(|v| v / len)
            } else {
                first.dir
            },
            lens: span + first.lens,
            ..*first
        })
    }

    /// VIS-73: the light `source` of body `index` shows at time `t`.
    pub fn light(&self, index: usize, source: Source, t: f64) -> Light {
        let Some(b) = self.bodies.get(index) else {
            return Light::DARK;
        };
        match source {
            Source::Body => b.light_at(t),
            Source::Cell(k) => b.cells.get(k).map_or(Light::DARK, |c| c.light_at(t)),
            Source::Bar if self.pools(index) == [Source::Bar] => {
                let n = b.cells.len() as f32;
                let (i, c) =
                    (b.cells.iter().map(|c| c.light_at(t))).fold((0.0, [0.0; 3]), |(i, c), l| {
                        (
                            i + l.i,
                            [
                                c[0] + l.i * l.rgb[0],
                                c[1] + l.i * l.rgb[1],
                                c[2] + l.i * l.rgb[2],
                            ],
                        )
                    });
                if i > 0.0 {
                    Light {
                        i: i / n,
                        rgb: c.map(|v| v / i),
                    }
                } else {
                    Light::DARK
                }
            }
            Source::Bar => Light::DARK,
            Source::Rings => mix(&(b.cells.iter().map(|c| c.light_at(t))).collect::<Vec<_>>()),
        }
    }
}
