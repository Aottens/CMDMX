//! VIS-46, VIS-57: a fixture drawn from its GDTF file. Pure: the bytes come in, the geometry tree
//! and the beam go out. GDTF's own frame is the fixture's own frame of [`crate::orient`] (beam
//! (0,0,-1), axis +x, front +y), in metres, so nothing is converted.

use crate::{head::orient, Kind, SOFT_FRESNEL, SOFT_PC, SOFT_SPOT, SOFT_WASH};
use ::gdtf::dmx_mode::DmxMode;
use ::gdtf::fixture_type::FixtureType;
use ::gdtf::geometry::{AnyGeometry, BeamType as GdtfBeamType, Geometry};
use ::gdtf::{GdtfFile, Model3Detail, Model3Format};
use cmdmx_core::profile::Slot;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

pub type Mat = [[f32; 4]; 4];

/// What a part is drawn as.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// The bytes of a glTF (`.glb`) file.
    Gltf(Vec<u8>),
    /// A box of Length × Width × Height on the part's own x, y, z (a 3DS model or a primitive).
    Box([f32; 3]),
}

/// One geometry of the tree, in depth-first order.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub name: String,
    pub parent: Option<usize>,
    /// Row-major, the offset (metres) in the last column, relative to the parent.
    pub matrix: Mat,
    pub model: Option<Model>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamType {
    Spot,
    Pc,
    Wash,
    Fresnel,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beam {
    pub part: usize,
    pub beam_angle: f32,
    pub field_angle: f32,
    pub radius: f32,
    pub beam_type: BeamType,
}

impl Beam {
    /// VIS-57: field over beam when the field is wider, else the beam type's, else the kind's.
    pub fn softness(&self, kind: Kind) -> f32 {
        if self.field_angle > self.beam_angle && self.beam_angle > 0.0 {
            return self.field_angle / self.beam_angle;
        }
        match self.beam_type {
            BeamType::Spot => SOFT_SPOT,
            BeamType::Pc => SOFT_PC,
            BeamType::Wash => SOFT_WASH,
            BeamType::Fresnel => SOFT_FRESNEL,
            BeamType::Other => kind.softness(),
        }
    }

    /// The field angle of a beam zoomed to `beam_deg`: the softness stays.
    pub fn field_at(&self, beam_deg: f32, kind: Kind) -> f32 {
        beam_deg * self.softness(kind)
    }

    /// The lens diameter: twice BeamRadius.
    pub fn lens(&self) -> f32 {
        2.0 * self.radius
    }
}

/// A fixture's geometry from its GDTF file.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixture3d {
    pub parts: Vec<Part>,
    /// The part the Pan channel turns, about its own +z.
    pub pan: Option<usize>,
    /// The part the Tilt channel turns, about its own +x.
    pub tilt: Option<usize>,
    /// Every Beam in tree order, a reference to a Beam (or to a geometry holding one) included.
    pub beams: Vec<Beam>,
}

pub(crate) fn mul(a: &Mat, b: &Mat) -> Mat {
    let at = |m: &Mat, r: usize, c: usize| m.get(r).and_then(|v| v.get(c)).copied().unwrap_or(0.0);
    let mut o = [[0.0; 4]; 4];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| at(a, r, k) * at(b, k, c)).sum();
        }
    }
    o
}

/// A rotation of `deg` about +x (0) or +z (2), right-handed.
fn turn(axis: usize, deg: f32) -> Mat {
    let (s, c) = deg.to_radians().sin_cos();
    let mut m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (i, j) = if axis == 0 { (1, 2) } else { (0, 1) };
    for (r, k, v) in [(i, i, c), (i, j, -s), (j, i, s), (j, j, c)] {
        if let Some(x) = m.get_mut(r).and_then(|row| row.get_mut(k)) {
            *x = v;
        }
    }
    m
}

impl Fixture3d {
    /// Each part's matrix in the fixture's own frame: world(parent) × matrix × its pan or tilt.
    pub fn pose(&self, pan: f32, tilt: f32) -> Vec<Mat> {
        let mut world: Vec<Mat> = Vec::with_capacity(self.parts.len());
        for (i, p) in self.parts.iter().enumerate() {
            let own = if self.pan == Some(i) {
                mul(&p.matrix, &turn(2, pan))
            } else if self.tilt == Some(i) {
                mul(&p.matrix, &turn(0, tilt))
            } else {
                p.matrix
            };
            let m = match p.parent.and_then(|q| world.get(q)) {
                Some(up) => mul(up, &own),
                None => own,
            };
            world.push(m);
        }
        world
    }

    /// The first Beam.
    pub fn beam(&self) -> Option<&Beam> {
        self.beams.first()
    }

    /// Where the first beam leaves (offset from the body point) and its unit direction, in the plan.
    pub fn aim(
        &self,
        rot: f32,
        tilt: f32,
        roll: f32,
        pan: f32,
        head_tilt: f32,
    ) -> Option<([f32; 3], [f32; 3])> {
        self.aim_part(self.beam()?.part, rot, tilt, roll, pan, head_tilt)
    }

    /// As [`Fixture3d::aim`] for any part.
    pub fn aim_part(
        &self,
        part: usize,
        rot: f32,
        tilt: f32,
        roll: f32,
        pan: f32,
        head_tilt: f32,
    ) -> Option<([f32; 3], [f32; 3])> {
        let [o, d, ..] = self.axes_part(part, rot, tilt, roll, pan, head_tilt)?;
        Some((o, d))
    }

    /// A part's frame in the plan: [offset, beam direction (-z), unit x, unit y].
    pub fn axes_part(
        &self,
        part: usize,
        rot: f32,
        tilt: f32,
        roll: f32,
        pan: f32,
        head_tilt: f32,
    ) -> Option<[[f32; 3]; 4]> {
        let m = *self.pose(pan, head_tilt).get(part)?;
        let at = |r: usize, c: usize| m.get(r).and_then(|v| v.get(c)).copied().unwrap_or(0.0);
        let col = |c: usize| [at(0, c), at(1, c), at(2, c)];
        let unit = |[x, y, z]: [f32; 3], s: f32| {
            let len = (x * x + y * y + z * z).sqrt().max(1e-6);
            [s * x / len, s * y / len, s * z / len]
        };
        let o = |v| orient(rot, tilt, roll, v);
        Some([
            o(col(3)),
            o(unit(col(2), -1.0)),
            o(unit(col(0), 1.0)),
            o(unit(col(1), 1.0)),
        ])
    }
}

/// `{a,b,c,d}{e,f,g,h}{...}{...}` (what `Matrix` serialises to) as a matrix.
fn parse_matrix(s: &str) -> Option<Mat> {
    let mut m = [[0.0; 4]; 4];
    let rows = s.split('}').filter(|r| !r.trim().is_empty());
    for (row, text) in m.iter_mut().zip(rows) {
        for (v, n) in row
            .iter_mut()
            .zip(text.trim().trim_start_matches('{').split(','))
        {
            *v = n.trim().parse().ok()?;
        }
    }
    Some(m)
}

/// The `@Position` of a geometry, whatever its kind.
fn position(g: &Geometry) -> Option<Mat> {
    let v = serde_json::to_value(g).ok()?;
    parse_matrix(v.as_object()?.values().next()?.get("@Position")?.as_str()?)
}

struct Reader<'a> {
    ft: &'a ::gdtf::fixture_type::FixtureType,
    files: ::gdtf::ResourceMap,
    parts: Vec<Part>,
    beams: Vec<Beam>,
    depth: usize,
}

impl Reader<'_> {
    fn model(&mut self, g: &Geometry) -> Option<Model> {
        let name = match g {
            Geometry::Reference(r) => {
                let to = r.geometry.as_deref()?;
                self.ft.nested_geometry(to)?.model_name()?.to_string()
            }
            _ => g.model_name()?.to_string(),
        };
        let m = self.ft.model(&name)?;
        if let Some(f) = &m.file {
            let mut bytes = Vec::new();
            let read = self
                .files
                .read_model_mesh(f, Model3Format::Gltf, Model3Detail::Default)
                .ok()
                .and_then(|mut r| r.read_to_end(&mut bytes).ok());
            if read.is_some() {
                return Some(Model::Gltf(bytes));
            }
        }
        Some(Model::Box([
            m.length as f32,
            m.width as f32,
            m.height as f32,
        ]))
    }

    fn walk(&mut self, g: &Geometry, parent: Option<usize>) -> Result<(), String> {
        let name = g.name().map(|n| n.to_string()).unwrap_or_default();
        let matrix = position(g).ok_or_else(|| format!("geometry {name}: no readable Position"))?;
        // VIS-74: a reference stands for its target, placed at the reference's own Position.
        let target = match g {
            Geometry::Reference(r) => {
                (r.geometry.as_deref()).and_then(|t| self.ft.nested_geometry(t))
            }
            _ => None,
        };
        let src = target.unwrap_or(g);
        if self.depth > 64 {
            return Err(format!("geometry {name}: references go too deep"));
        }
        let model = self.model(g);
        let at = self.parts.len();
        self.parts.push(Part {
            name,
            parent,
            matrix,
            model,
        });
        if let Geometry::Beam(b) = src {
            self.beams.push(Beam {
                part: at,
                beam_angle: b.beam_angle as f32,
                field_angle: b.field_angle as f32,
                radius: b.beam_radius as f32,
                beam_type: match b.beam_type {
                    GdtfBeamType::Spot => BeamType::Spot,
                    GdtfBeamType::Pc => BeamType::Pc,
                    GdtfBeamType::Wash => BeamType::Wash,
                    GdtfBeamType::Fresnel => BeamType::Fresnel,
                    _ => BeamType::Other,
                },
            });
        }
        self.depth += 1;
        for c in src.children() {
            self.walk(c, Some(at))?;
        }
        self.depth -= 1;
        Ok(())
    }
}

/// VIS-46: the geometry of the first fixture type of a `.gdtf` archive, for the named DMX mode
/// (else the first). A parser that panics is an error too.
pub fn read(bytes: &[u8], mode: Option<&str>) -> Result<Fixture3d, String> {
    std::panic::catch_unwind(|| read_inner(bytes, mode))
        .unwrap_or_else(|_| Err("the GDTF parser failed".into()))
}

fn read_inner(bytes: &[u8], mode: Option<&str>) -> Result<Fixture3d, String> {
    let file = GdtfFile::new(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?;
    let GdtfFile {
        description,
        resources,
    } = file;
    let ft = (description.fixture_types.first()).ok_or("the file has no fixture type")?;
    let dmx = dmx_mode(ft, mode);
    let root = dmx
        .and_then(|d| ft.root_geometry(d.geometry.as_deref()?))
        .or(ft.geometries.first())
        .ok_or("the file has no geometry")?;
    let mut r = Reader {
        ft,
        files: resources,
        parts: Vec::new(),
        beams: Vec::new(),
        depth: 0,
    };
    r.walk(root, None)?;
    let named = |attribute: &str| {
        let channel = dmx?.dmx_channels.iter().find(|c| {
            (c.logical_channels.iter())
                .any(|l| l.attribute.first().map(|a| &**a) == Some(attribute))
        })?;
        r.parts.iter().position(|p| p.name == *channel.geometry)
    };
    Ok(Fixture3d {
        pan: named("Pan"),
        tilt: named("Tilt"),
        parts: std::mem::take(&mut r.parts),
        beams: std::mem::take(&mut r.beams),
    })
}

/// The named DMX mode, else the first.
fn dmx_mode<'a>(ft: &'a FixtureType, mode: Option<&str>) -> Option<&'a DmxMode> {
    mode.and_then(|m| ft.dmx_modes.iter().find(|d| d.name.as_deref() == Some(m)))
        .or(ft.dmx_modes.first())
}

/// The most a gobo picture in a GDTF file may be, in bytes.
const MAX_MEDIA: u64 = 20 * 1024 * 1024;

/// VIS-98: the gobo pictures a GDTF file's wheels name. VIS-20: it also holds the strobe ranges
/// whose sets are named by a number only.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gobos {
    /// For each channel set on a wheel slot with a picture: the DMX channel (1-based, its first
    /// byte), the set's `from` byte (as the engine's slot has it), and the picture's name.
    pub sets: Vec<(u16, u8, String)>,
    /// VIS-20: per DMX channel (1-based, first byte), one slot for each strobe function whose
    /// named sets hold no letter, named as the function's attribute.
    pub strobes: Vec<(u16, Slot)>,
    /// Each named picture's bytes, read once, or why they could not be.
    pub media: BTreeMap<String, Result<Vec<u8>, String>>,
}

/// VIS-98: the gobo pictures (and VIS-20: the number-named strobe ranges) of the first fixture
/// type's DMX mode (as [`read`] chooses it). A parser that panics is an error too.
pub fn gobos(bytes: &[u8], mode: Option<&str>) -> Result<Gobos, String> {
    std::panic::catch_unwind(|| gobos_inner(bytes, mode))
        .unwrap_or_else(|_| Err("the GDTF parser failed".into()))
}

fn gobos_inner(bytes: &[u8], mode: Option<&str>) -> Result<Gobos, String> {
    let file = GdtfFile::new(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?;
    let GdtfFile {
        description,
        mut resources,
    } = file;
    let ft = (description.fixture_types.first()).ok_or("the file has no fixture type")?;
    let mut out = Gobos::default();
    // ponytail: a channel a geometry reference repeats (DMXBreak Overwrite) is taken once, at its own offset.
    for c in dmx_mode(ft, mode).iter().flat_map(|m| &m.dmx_channels) {
        let first = (c.offset.as_ref()).and_then(|o| u16::try_from(*o.first()?).ok());
        // The logical channel the engine's importer takes the slots from.
        let initial = (c.initial_function.as_ref()).and_then(|n| n.last());
        let lc = initial
            .and_then(|w| {
                (c.logical_channels.iter()).find(|lc| {
                    (lc.channel_functions.iter()).any(|f| f.name.as_deref() == Some(&**w))
                })
            })
            .or(c.logical_channels.first());
        let (Some(channel), Some(lc)) = (first.filter(|o| *o > 0), lc) else {
            continue;
        };
        for f in &lc.channel_functions {
            let attribute = f.attribute.first().map_or("", |n| &**n);
            let numbered = (f.channel_sets.iter())
                .filter_map(|s| s.name.as_deref())
                .all(|n| !n.chars().any(char::is_alphabetic));
            let from = coarse(f.dmx_from);
            // Another function from the same byte (a mode master): the range is not the strobe's alone.
            let alone = (lc.channel_functions.iter())
                .filter(|g| coarse(g.dmx_from) == from)
                .count()
                == 1;
            if attribute.starts_with("Shutter") && attribute.contains("Strobe") && numbered && alone
            {
                let next = (lc.channel_functions.iter())
                    .map(|g| coarse(g.dmx_from))
                    .filter(|n| *n > from)
                    .min();
                out.strobes.push((
                    channel,
                    Slot {
                        name: attribute.into(),
                        from,
                        to: next.map_or(255, |n| n - 1),
                        colour: None,
                        r#macro: None,
                        hold: None,
                        picture: None,
                        passes: false,
                    },
                ));
            }
            let Some(wheel) = f.wheel(ft) else { continue };
            for s in &f.channel_sets {
                let media = s.wheel_slot(wheel).and_then(|w| w.media_name.clone());
                if let Some(media) = media {
                    out.sets.push((channel, coarse(s.dmx_from), media));
                }
            }
        }
    }
    for (_, _, name) in &out.sets {
        if out.media.contains_key(name) {
            continue;
        }
        let mut data = Vec::new();
        let read = resources
            .read_wheel_media(name)
            .map_err(|e| e.to_string())
            .and_then(|r| {
                (r.take(MAX_MEDIA + 1).read_to_end(&mut data)).map_err(|e| e.to_string())
            });
        let result = match read {
            Ok(_) if data.len() as u64 > MAX_MEDIA => Err("the picture is over 20 MB".into()),
            Ok(_) => Ok(data),
            Err(e) => Err(e),
        };
        out.media.insert(name.clone(), result);
    }
    Ok(out)
}

/// The coarse byte of a value, as the engine's importer takes it for slot ranges.
fn coarse(v: ::gdtf::values::DmxValue) -> u8 {
    if v.bytes().get() > 8 {
        return 0;
    }
    v.to_u8()
}
