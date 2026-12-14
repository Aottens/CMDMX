//! MVR import (VZE-09, `specs/modules/patch.md` PAT-53): reading the fixtures of an MVR file and
//! the profiles their GDTF files make. The plan and the import are `Engine::import_mvr`
//! (`engine/mvr.rs`). Pure: the bytes come in, the file work is the daemon's.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use quick_xml::events::Event;
use quick_xml::{Reader, Writer, XmlVersion};
use serde::Serialize;

use crate::library::gdtf;
use crate::patch::Place;
use crate::profile::Profile;
use crate::show::Show;
use crate::CoreError;

/// One `Fixture` of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct MvrFixture {
    /// Lower case, as PAT-52 keeps them.
    pub uuid: String,
    pub name: String,
    /// `None` when the element is empty or not a number.
    pub fixture_id: Option<u32>,
    pub gdtf_spec: String,
    pub gdtf_mode: String,
    /// (universe, address) of the first `Address`.
    pub address: Option<(u16, u16)>,
    /// `None` in a layer named *Unplaced* (SHW-49).
    pub place: Option<Place>,
}

/// A read MVR: its fixtures and the GDTF archives they name, keyed by `GDTFSpec`.
#[derive(Debug, Clone, Default)]
pub struct Mvr {
    pub fixtures: Vec<MvrFixture>,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// What the operator chose for the import.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// Metres added to every placed fixture.
    pub offset: [f32; 3],
    /// Lower-case uuids left out.
    pub skip: BTreeSet<String>,
}

/// The profile a GDTF spec gives.
#[derive(Debug, Clone)]
pub struct Source {
    /// "Manufacturer/Model".
    pub key: String,
    pub profile: Profile,
    /// True when the profile comes from the MVR's GDTF file and no user profile holds it.
    pub new: bool,
}

/// What the import will do with one fixture.
#[derive(Debug, Serialize)]
pub struct Planned {
    pub uuid: String,
    pub name: String,
    pub number: u32,
    pub profile: Option<String>,
    pub mode: String,
    pub universe: Option<u16>,
    pub address: Option<u16>,
    pub place: Option<Place>,
    /// The first PAT-02 failure of this fixture.
    pub clash: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub fixtures: Vec<Planned>,
    /// Keys of the new profiles a planned fixture uses, in first-use order.
    pub profiles: Vec<String>,
}

fn bad(problem: impl ToString) -> CoreError {
    CoreError::ImportFailed {
        r#source: "MVR".into(),
        problem: problem.to_string(),
    }
}

/// Read the zip: `GeneralSceneDescription.xml` and the GDTF files the fixtures name.
pub fn read(bytes: &[u8]) -> Result<Mvr, CoreError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(bad)?;
    let mut xml = String::new();
    zip.by_name("GeneralSceneDescription.xml")
        .map_err(|_| bad("no GeneralSceneDescription.xml in the file"))?
        .read_to_string(&mut xml)
        .map_err(bad)?;
    let fixtures = parse(&xml)?;
    let mut files = BTreeMap::new();
    for f in &fixtures {
        let mut data = Vec::new();
        if !files.contains_key(&f.gdtf_spec)
            && zip
                .by_name(&f.gdtf_spec)
                .and_then(|mut e| e.read_to_end(&mut data).map_err(Into::into))
                .is_ok()
        {
            files.insert(f.gdtf_spec.clone(), data);
        }
    }
    Ok(Mvr { fixtures, files })
}

/// The fixtures of every layer, in file order.
// ponytail: the matrices of parent objects (groups, trusses) are not composed into a fixture's
// matrix; a fixture hung under a transformed group lands at its local position.
fn parse(xml: &str) -> Result<Vec<MvrFixture>, CoreError> {
    let mut reader = Reader::from_str(xml);
    let (mut out, mut path): (Vec<MvrFixture>, Vec<String>) = (Vec::new(), Vec::new());
    let (mut unplaced, mut current, mut brk) = (false, None::<Raw>, String::new());
    loop {
        match reader.read_event().map_err(bad)? {
            Event::Start(e) => {
                let name = e.name().as_ref().to_string();
                let attr = |key: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == key)
                        .and_then(|a| {
                            a.normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        })
                        .unwrap_or_default()
                };
                match name.as_str() {
                    "Layer" => unplaced = attr("name") == "Unplaced",
                    "Fixture" => {
                        current = Some(Raw {
                            uuid: attr("uuid").to_lowercase(),
                            name: attr("name"),
                            ..Raw::default()
                        })
                    }
                    "Address" => brk = attr("break"),
                    _ => {}
                }
                path.push(name);
            }
            Event::Text(t) => {
                if let (Some(f), Some(tag)) = (current.as_mut(), path.last()) {
                    f.text(tag, t.xml_content(XmlVersion::Implicit1_0).trim(), &brk);
                }
            }
            Event::End(_) => {
                if path.pop().as_deref() == Some("Fixture") {
                    out.extend(current.take().map(|f| f.finish(unplaced)));
                }
            }
            Event::Eof => return Ok(out),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Raw {
    uuid: String,
    name: String,
    id: String,
    spec: String,
    mode: String,
    matrix: String,
    /// (break, text) of each `Address`.
    addresses: Vec<(String, String)>,
}

impl Raw {
    fn text(&mut self, tag: &str, text: &str, brk: &str) {
        match tag {
            "FixtureID" => self.id.push_str(text),
            "GDTFSpec" => self.spec.push_str(text),
            "GDTFMode" => self.mode.push_str(text),
            "Matrix" => self.matrix.push_str(text),
            "Address" => self.addresses.push((brk.to_string(), text.to_string())),
            _ => {}
        }
    }

    fn finish(self, unplaced: bool) -> MvrFixture {
        let address = (self.addresses.iter().find(|(b, _)| b == "0"))
            .or(self.addresses.first())
            .and_then(|(_, a)| address(a));
        MvrFixture {
            uuid: self.uuid,
            name: self.name,
            fixture_id: self.id.parse().ok(),
            gdtf_spec: self.spec,
            gdtf_mode: self.mode,
            address,
            place: (!unplaced).then(|| place(&self.matrix)),
        }
    }
}

/// `u.a` as it stands, or an absolute number n as universe (n-1)/512+1, address (n-1)%512+1.
fn address(text: &str) -> Option<(u16, u16)> {
    match text.split_once('.') {
        Some((u, a)) => Some((u.trim().parse().ok()?, a.trim().parse().ok()?)),
        None => {
            let n: u32 = text.parse::<u32>().ok()?.checked_sub(1)?;
            Some((
                u16::try_from(n / 512 + 1).ok()?,
                u16::try_from(n % 512 + 1).ok()?,
            ))
        }
    }
}

/// `{u}{v}{w}{o}`: the images of the fixture's own x, y and z axes, then the offset in mm. PLN-33's
/// turns are R = Rz(-rot)·Rx(tilt)·Ry(-roll), so v = (cos t sin rot, cos t cos rot, sin t),
/// u.z = sin roll cos t and w.z = cos roll cos t. Missing or unreadable: identity at the origin.
/// Public because the visualiser places other programs' stage objects with it (VIS-44).
pub fn place(matrix: &str) -> Place {
    let rows: Vec<[f32; 3]> = matrix
        .split('}')
        .filter_map(|r| {
            let mut n = r
                .trim_start_matches('{')
                .split(',')
                .map(|n| n.trim().parse());
            Some([n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?])
        })
        .collect();
    let [u, v, w, o] = match rows[..] {
        [u, v, w, o] => [u, v, w, o],
        _ => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]],
    };
    let tilt = v[2].clamp(-1.0, 1.0).asin();
    let (rot, roll) = if tilt.cos().abs() < 1e-4 {
        // Gimbal: roll and rot turn about the same axis; roll 0, rot from u.
        ((-u[1]).atan2(u[0]), 0.0)
    } else {
        (v[0].atan2(v[1]), u[2].atan2(w[2]))
    };
    Place {
        x: o[0] / 1000.0,
        y: o[1] / 1000.0,
        z: o[2] / 1000.0,
        rot: wrap(rot.to_degrees()),
        tilt: tilt.to_degrees(),
        roll: wrap(roll.to_degrees()),
        ..Place::default()
    }
}

/// -180 and 180 are one turn; float noise should not flip a half turn to the other side.
fn wrap(deg: f32) -> f32 {
    if deg < -179.999 {
        deg + 360.0
    } else {
        deg
    }
}

/// One entry per distinct GDTF spec of the fixtures not skipped. `user(manufacturer, model)` gives
/// the user profile of that make and model, which wins over the file's.
pub fn sources(
    mvr: &Mvr,
    request: &Request,
    user: impl Fn(&str, &str) -> Option<Profile>,
) -> BTreeMap<String, Result<Source, String>> {
    let specs: BTreeSet<&str> = (mvr.fixtures.iter())
        .filter(|f| !request.skip.contains(&f.uuid))
        .map(|f| f.gdtf_spec.as_str())
        .collect();
    let source = |spec: &str| match mvr.files.get(spec) {
        Some(bytes) => {
            let p = gdtf::import(bytes, &format!("gdtf:{spec}"))
                .map_err(|e| format!("{spec}: {e}"))?
                .profile;
            let key = format!("{}/{}", p.manufacturer, p.model);
            Ok(match user(&p.manufacturer, &p.model) {
                Some(mine) => Source {
                    key,
                    profile: mine,
                    new: false,
                },
                None => Source {
                    key,
                    profile: p,
                    new: true,
                },
            })
        }
        None => {
            // `Manufacturer@Model[@…].gdtf`
            let stem = spec.strip_suffix(".gdtf").unwrap_or(spec);
            let mut parts = stem.split('@');
            let found = parts.next().zip(parts.next()).and_then(|(make, model)| {
                Some(Source {
                    key: format!("{make}/{model}"),
                    profile: user(make, model)?,
                    new: false,
                })
            });
            found.ok_or_else(|| format!("{spec}: no GDTF file in the MVR and no user profile"))
        }
    };
    specs
        .into_iter()
        .map(|s| (s.to_string(), source(s)))
        .collect()
}

fn fail(problem: impl ToString) -> CoreError {
    CoreError::ExportFailed {
        model: "MVR".into(),
        problem: problem.to_string(),
    }
}

/// `{x,y,z}`.
fn vec3(v: [f64; 3]) -> String {
    format!("{{{},{},{}}}", v[0], v[1], v[2])
}

/// `place`'s `Matrix`, the inverse of `place()`: R = Rz(-rot)·Rx(tilt)·Ry(-roll), its columns are the
/// images of the fixture's axes, then the offset in mm. No place: identity at the origin.
fn matrix(place: Option<&Place>) -> String {
    let p = place.copied().unwrap_or_default();
    let (sr, cr) = f64::from(p.rot).to_radians().sin_cos();
    let (st, ct) = f64::from(p.tilt).to_radians().sin_cos();
    let (sl, cl) = f64::from(p.roll).to_radians().sin_cos();
    let turn = |[x, y, z]: [f64; 3]| {
        let (x, z) = (x * cl - z * sl, x * sl + z * cl);
        let (y, z) = (y * ct - z * st, y * st + z * ct);
        [x * cr + y * sr, -x * sr + y * cr, z]
    };
    let o = [p.x, p.y, p.z].map(|m| f64::from(m) * 1000.0);
    [
        turn([1.0, 0.0, 0.0]),
        turn([0.0, 1.0, 0.0]),
        turn([0.0, 0.0, 1.0]),
        o,
    ]
    .map(vec3)
    .concat()
}

fn esc(text: &str) -> String {
    quick_xml::escape::escape(text).into_owned()
}

/// The stage's `AUXData` children and `Layers` children, each without any `Fixture` element.
fn stage_parts(xml: &str) -> Result<(String, String), CoreError> {
    let mut reader = Reader::from_str(xml);
    let mut out = [Writer::new(Vec::new()), Writer::new(Vec::new())];
    let (mut path, mut skip) = (Vec::<String>::new(), 0usize);
    let target = |path: &[String]| match path {
        [g, s, k, _, ..] if g == "GeneralSceneDescription" && s == "Scene" => match k.as_str() {
            "AUXData" => Some(0),
            "Layers" => Some(1),
            _ => None,
        },
        _ => None,
    };
    loop {
        let ev = reader.read_event().map_err(fail)?;
        let to = match &ev {
            Event::Eof => break,
            _ if skip > 0 => {
                match &ev {
                    Event::Start(_) => skip += 1,
                    Event::End(_) => skip -= 1,
                    _ => {}
                }
                None
            }
            Event::Start(e) => {
                let name = e.name().as_ref().to_string();
                let t = target(&path);
                if name == "Fixture" && t == Some(1) {
                    skip = 1;
                    None
                } else {
                    path.push(name);
                    target(&path)
                }
            }
            Event::Empty(e) => {
                let t = target(&path);
                let mut deeper = path.clone();
                deeper.push(e.name().as_ref().to_string());
                let is_fixture = e.name().as_ref() == "Fixture" && t == Some(1);
                (!is_fixture).then(|| target(&deeper)).flatten()
            }
            Event::End(_) => {
                let t = target(&path);
                path.pop();
                t
            }
            Event::Decl(_) | Event::DocType(_) | Event::PI(_) => None,
            _ => target(&path),
        };
        if let Some(i) = to {
            if let Some(w) = out.get_mut(i) {
                w.write_event(ev).map_err(fail)?;
            }
        }
    }
    let [aux, layers] = out.map(|w| String::from_utf8_lossy(&w.into_inner()).into_owned());
    Ok((aux, layers))
}

/// SHW-49: the show as an MVR 1.6 file. `kept(key, show_copy)` gives the kept GDTF file when the
/// caller has one that matches the show's copy; otherwise the file is made (LIB-45). `stage` is the
/// show's stage file: its layers (without their fixtures) and resources are carried over.
pub fn export(
    show: &Show,
    kept: impl Fn(&str, &Profile) -> Option<Vec<u8>>,
    stage: Option<&[u8]>,
) -> Result<Vec<u8>, CoreError> {
    let mut fixtures: Vec<_> = (show.patch.fixtures.iter())
        .filter(|f| !f.is_zone())
        .collect();
    fixtures.sort_by_key(|f| f.number);
    let part = |s: &str| s.replace(['/', '\\'], "_");
    let mut gdtfs = BTreeMap::<String, Vec<u8>>::new();
    let (mut placed, mut unplaced) = (String::new(), String::new());
    for f in fixtures {
        let profile = (show.profiles.get(&f.profile))
            .ok_or_else(|| fail(format!("fixture {} has no profile {}", f.number, f.profile)))?;
        let file = format!(
            "{}@{}.gdtf",
            part(&profile.manufacturer),
            part(&profile.model)
        );
        if !gdtfs.contains_key(&file) {
            let bytes = match kept(&f.profile, profile) {
                Some(b) => b,
                None => gdtf::export(profile)?,
            };
            gdtfs.insert(file.clone(), bytes);
        }
        let mode = (f.mode.as_deref())
            .or(profile.modes.first().map(|m| m.name.as_str()))
            .unwrap_or_default();
        let uuid =
            (f.uuid.clone()).unwrap_or_else(|| format!("00000000-0000-4000-8000-{:012}", f.number));
        let xml = format!(
            "<Fixture name=\"{}\" uuid=\"{}\"><Matrix>{}</Matrix><GDTFSpec>{}</GDTFSpec>\
             <GDTFMode>{}</GDTFMode><Addresses><Address break=\"0\">{}.{}</Address></Addresses>\
             <FixtureID>{}</FixtureID></Fixture>",
            esc(&f.name),
            esc(&uuid),
            matrix(f.place.as_ref()),
            esc(&file),
            esc(mode),
            f.universe,
            f.address,
            f.number
        );
        if f.place.is_some() {
            placed.push_str(&xml);
        } else {
            unplaced.push_str(&xml);
        }
    }

    let (mut aux, mut layers, mut extras) = (String::new(), String::new(), Vec::new());
    if let Some(bytes) = stage {
        let not_mvr =
            |e: &dyn std::fmt::Display| fail(format!("the stage file is not an MVR: {e}"));
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| not_mvr(&e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| not_mvr(&e))?;
            let name = entry.name().to_string();
            if entry.is_dir() {
                continue;
            }
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| not_mvr(&e))?;
            if name == "GeneralSceneDescription.xml" {
                let xml = String::from_utf8(data).map_err(|e| not_mvr(&e))?;
                (aux, layers) = stage_parts(&xml).map_err(|e| not_mvr(&e))?;
            } else if !gdtfs.contains_key(&name) {
                extras.push((name, data));
            }
        }
    }
    let layer = |name: &str, n: u8, body: &str| {
        if body.is_empty() {
            String::new()
        } else {
            format!(
                "<Layer name=\"{name}\" uuid=\"00000000-0000-4000-8000-00000000c0{n:02}\">\
                 <ChildList>{body}</ChildList></Layer>"
            )
        }
    };
    let aux = if aux.is_empty() {
        aux
    } else {
        format!("<AUXData>{aux}</AUXData>")
    };
    let scene = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GeneralSceneDescription verMajor=\"1\" \
         verMinor=\"6\" provider=\"CMDMX\" providerVersion=\"{}\"><Scene>{aux}<Layers>{layers}{}{}\
         </Layers></Scene></GeneralSceneDescription>",
        env!("CARGO_PKG_VERSION"),
        layer("CMDMX", 1, &placed),
        layer("Unplaced", 2, &unplaced)
    );

    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let files = std::iter::once((
        "GeneralSceneDescription.xml".to_string(),
        scene.into_bytes(),
    ))
    .chain(gdtfs)
    .chain(extras);
    for (name, data) in files {
        w.start_file(name, opts).map_err(fail)?;
        w.write_all(&data).map_err(fail)?;
    }
    Ok(w.finish().map_err(fail)?.into_inner())
}
