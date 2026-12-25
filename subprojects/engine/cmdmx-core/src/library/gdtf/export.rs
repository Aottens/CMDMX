//! GDTF exporter (`specs/modules/fixture-library.md` LIB-45): LIB-28..32 read backwards.
//!
//! A profile becomes a GDTF 1.2 archive holding one `description.xml`, written as text. An
//! attribute gets an Annex A name when [`known_role`] gives its name, group, kind and emitter flag
//! back, otherwise a custom attribute `CustomN` whose `Pretty` is the profile's name and whose
//! feature group [`classify`](super::classify) turns back into the group (E and FX cannot be
//! told apart from B and S there). Pure: no clock, no randomness, so the same profile gives the
//! same bytes.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use quick_xml::escape::escape;
use zip::write::SimpleFileOptions;

use super::{known_role, EMITTERS, NUMBERED};
use crate::attribute::{AttributeDef, AttributeGroup, AttributeKind, DimRange};
use crate::colour::TargetColour;
use crate::library::qlcplus::{comp_name, Role};
use crate::profile::{ColourMixing, ColourSystem, FixtureKind, Macro, Mode, Profile, Slot, DIMMER};
use crate::CoreError;

const M: &str = "{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}";
/// Beam angle (degrees) of a mode without a zoom range.
const BEAM_ANGLE: f64 = 25.0;

fn esc(s: &str) -> String {
    escape(s).into_owned()
}

/// A GDTF `Name` (Annex C characters, no `.`, which separates node paths).
fn sane(s: &str) -> String {
    let ok = |c: char| matches!(c, ' ' | '"' | '#' | '%' | '\''..='+' | '-' | '/' | '0'..='>' | '@'..='Z' | '_'..='z');
    s.chars().map(|c| if ok(c) { c } else { '_' }).collect()
}

/// What the whole fixture type declares: attributes, emitters, wheels.
#[derive(Default)]
struct Defs {
    /// GDTF attribute name to (pretty, feature).
    attributes: BTreeMap<String, (String, &'static str)>,
    custom: Vec<(String, AttributeGroup)>,
    emitters: Vec<[f32; 2]>,
    wheels: Vec<String>,
}

impl Defs {
    fn attribute(&mut self, name: &str, pretty: &str, feature: &'static str) {
        let e = (pretty.to_string(), feature);
        self.attributes.entry(name.into()).or_insert(e);
    }

    /// The name of the emitter with this colour.
    fn emitter(&mut self, cie: [f32; 2]) -> String {
        let i = self.emitters.iter().position(|c| *c == cie);
        let i = i.unwrap_or_else(|| {
            self.emitters.push(cie);
            self.emitters.len() - 1
        });
        format!("Emitter{}", i + 1)
    }
}

fn feature(g: AttributeGroup) -> &'static str {
    use AttributeGroup::{Fx, B, C, E, G, I, P, S};
    match g {
        I => "Dimmer.Dimmer",
        P => "Position.PanTilt",
        C => "Color.Color",
        G => "Gobo.Gobo",
        B | E => "Beam.Beam",
        S | Fx => "Control.Control",
    }
}

/// The Annex A attribute that comes back as exactly this profile attribute, if there is one.
fn mapped(a: &AttributeDef) -> Option<String> {
    let mut cands = vec![if a.name == "Pan/Tilt Speed" {
        "PanTiltSpeed".to_string()
    } else {
        a.name.clone()
    }];
    if a.emitter {
        let by_name = EMITTERS.iter().find(|(_, p)| *p == a.name);
        cands.extend(by_name.map(|(n, _)| (*n).to_string()));
        // A lone red, green or blue is an emitter named after its component.
        let rgb = ["Red", "Green", "Blue"].iter().position(|n| *n == a.name);
        let rgb = rgb.and_then(|i| ["ColorAdd_R", "ColorAdd_G", "ColorAdd_B"].get(i));
        cands.extend(rgb.map(|n| (*n).to_string()));
    }
    for (prefix, suffix, base, _) in NUMBERED {
        let n = match a.name.strip_prefix(base) {
            Some("") => Some(1),
            Some(rest) => (rest.strip_prefix(' ')).and_then(|d| d.parse::<u32>().ok()),
            None => None,
        };
        cands.extend(n.map(|n| format!("{prefix}{n}{suffix}")));
    }
    cands.into_iter().find(|c| match known_role(c) {
        Some(Role::Attr {
            name,
            group,
            kind,
            emitter,
        }) => name == a.name && group == a.group && kind == a.kind && emitter == a.emitter,
        Some(Role::Comp(i)) => {
            a.emitter
                && a.group == AttributeGroup::C
                && a.kind == AttributeKind::Ltp
                && a.name == comp_name(i)
        }
        _ => false,
    })
}

/// One DMX channel to write.
struct Item<'a> {
    geometry: &'a str,
    attribute: String,
    coarse: Option<u16>,
    fine: Option<u16>,
    default: f32,
    highlight: Option<f32>,
    slots: &'a [Slot],
    cie: Option<[f32; 2]>,
    wheel: bool,
    physical: (f64, f64),
    /// LIB-51: the range of the Dimmer that shares this channel (this item is its partner).
    range: Option<DimRange>,
}

/// CIE xy of a target colour (linear sRGB, D65), the inverse of the importer's `target_of`.
fn xy_of(c: &TargetColour) -> Option<[f64; 2]> {
    let [r, g, b] = [c.r, c.g, c.b].map(f64::from);
    // The exact inverse of the importer's matrix, so a second import gives the colour back (SHW-49).
    let x = 0.412_395_588_967 * r + 0.357_583_430_764 * g + 0.180_492_647_382 * b;
    let y = 0.212_586_230_786 * r + 0.715_170_303_703 * g + 0.072_200_498_643 * b;
    let z = 0.019_297_215_492 * r + 0.119_183_864_581 * g + 0.950_497_125_132 * b;
    let sum = x + y + z;
    (sum > 0.0).then_some([x / sum, y / sum])
}

fn channel(defs: &mut Defs, it: &Item) -> String {
    let n: u32 = if it.fine.is_some() { 2 } else { 1 };
    let max = 256f64.powi(n as i32) - 1.0;
    let dmx = |v: f32| format!("{}/{n}", (f64::from(v).clamp(0.0, 1.0) * max).round());
    let a = &it.attribute;
    // Colour wheel: one wheel slot per coloured slot; the others link to none.
    let mut wheel_slots = String::new();
    let mut index = 0;
    let mut slots: Vec<&Slot> = it.slots.iter().collect();
    slots.sort_by_key(|s| s.from);
    let sets: Vec<(&Slot, String)> = (slots.into_iter())
        .map(|s| {
            let xy = (it.wheel && s.r#macro.is_none())
                .then(|| s.colour.as_ref().and_then(xy_of))
                .flatten();
            let link = xy.map(|[x, y]| {
                index += 1;
                wheel_slots += &format!(r#"<Slot Name="Slot{index}" Color="{x},{y},1"/>"#);
                format!(r#" WheelSlotIndex="{index}""#)
            });
            let set = format!(
                r#"<ChannelSet Name="{}" DMXFrom="{}/1"{}/>"#,
                esc(&s.name),
                s.from,
                link.unwrap_or_default()
            );
            (s, set)
        })
        .collect();
    let wheel = if index > 0 {
        defs.wheels.push(wheel_slots);
        format!(r#" Wheel="Wheel{}""#, defs.wheels.len())
    } else {
        String::new()
    };

    // A function per run of slots of one kind, in DMX order: a GDTF function runs up to the next
    // one, so its sets must lie in that range. Macro runs are `LampControl` or
    // `FixtureGlobalReset`, so that the importer sees them (LIB-43). Functions start at 0.
    let kind = |s: &Slot| match s.r#macro {
        None => a.as_str(),
        Some(Macro::LampOn | Macro::LampOff) => "LampControl",
        Some(Macro::Reset) => "FixtureGlobalReset",
    };
    // LIB-51: over the range of a Dimmer beside it, the partner's function is `NoFeature`.
    let (lo, hi) = (it.range).map_or((1, 0), |r| (r.from.min(r.to), r.from.max(r.to)));
    let mut marks: Vec<(u8, &str, String)> = (sets.iter())
        .map(|(s, set)| {
            let k = if (lo..=hi).contains(&s.from) {
                "NoFeature"
            } else {
                kind(s)
            };
            (s.from, k, set.clone())
        })
        .collect();
    if lo <= hi {
        if !marks.iter().any(|m| m.0 == lo) {
            marks.push((lo, "NoFeature", String::new()));
        }
        if hi < 255 && !marks.iter().any(|m| m.0 == hi + 1) {
            marks.push((hi + 1, a.as_str(), String::new()));
        }
        marks.sort_by_key(|m| m.0);
    }
    let mut runs: Vec<(u8, &str, String)> = Vec::new();
    for (from, k, set) in marks {
        match runs.last_mut() {
            Some((_, last, sets)) if *last == k => sets.push_str(&set),
            _ => runs.push((from, k, set)),
        }
    }
    match runs.first() {
        None => runs.push((0, a.as_str(), String::new())),
        Some((from, _, _)) if *from > 0 => runs.insert(0, (0, a.as_str(), String::new())),
        _ => {}
    }
    let emitter = (it.cie)
        .map(|c| format!(r#" Emitter="{}""#, defs.emitter(c)))
        .unwrap_or_default();
    let mut functions = String::new();
    for (i, (from, attr, sets)) in runs.iter().enumerate() {
        let attr = *attr;
        if attr != a {
            defs.attribute(attr, attr, "Control.Control");
        }
        // The first function is the initial one: it carries the default, range and emitter.
        let (default, physical, extra) = if i == 0 {
            (dmx(it.default), it.physical, emitter.as_str())
        } else {
            (format!("{from}/1"), (0.0, 1.0), "")
        };
        let wheel = if attr == a { wheel.as_str() } else { "" };
        functions += &format!(
            r#"<ChannelFunction Name="{attr} {}" Attribute="{attr}" OriginalAttribute="" DMXFrom="{from}/1" Default="{default}" PhysicalFrom="{}" PhysicalTo="{}" RealFade="0" RealAcceleration="0"{wheel}{extra}>{sets}</ChannelFunction>"#,
            i + 1,
            physical.0,
            physical.1,
        );
    }
    let initial = runs.first().map_or(a.as_str(), |r| r.1);
    // LIB-51: the Dimmer is the first logical channel, with `NoFeature` outside its range.
    let mut first = a.as_str();
    let mut dimmer = String::new();
    if let Some(r) = it.range {
        first = DIMMER;
        defs.attribute(DIMMER, DIMMER, feature(AttributeGroup::I));
        defs.attribute("NoFeature", "NoFeature", "Control.Control");
        let down = if r.from > r.to {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        let func = |name: &str, attr: &str, from: u8, p: (f64, f64)| {
            format!(
                r#"<ChannelFunction Name="{name}" Attribute="{attr}" OriginalAttribute="" DMXFrom="{from}/1" Default="{from}/1" PhysicalFrom="{}" PhysicalTo="{}" RealFade="0" RealAcceleration="0"/>"#,
                p.0, p.1
            )
        };
        if lo > 0 {
            dimmer += &func("NoFeature D1", "NoFeature", 0, (0.0, 1.0));
        }
        dimmer += &func("Dimmer D1", DIMMER, lo, down);
        if hi < 255 {
            dimmer += &func("NoFeature D2", "NoFeature", hi + 1, (0.0, 1.0));
        }
        dimmer = format!(
            r#"<LogicalChannel Attribute="{DIMMER}" Snap="No" Master="None" MibFade="0" DMXChangeTimeLimit="0">{dimmer}</LogicalChannel>"#
        );
    }
    let offset = match (it.coarse, it.fine) {
        (Some(c), Some(f)) => format!("{c},{f}"),
        (Some(c), None) => c.to_string(),
        (None, _) => "None".into(),
    };
    let highlight = it.highlight.map_or("None".into(), dmx);
    format!(
        r#"<DMXChannel DMXBreak="1" Offset="{offset}" InitialFunction="{g}_{first}.{a}.{initial} 1" Highlight="{highlight}" Geometry="{g}">{dimmer}<LogicalChannel Attribute="{a}" Snap="No" Master="None" MibFade="0" DMXChangeTimeLimit="0">{functions}</LogicalChannel></DMXChannel>"#,
        g = it.geometry
    )
}

/// The channels of one scope (a mode's loose channels, or a cell's): colour components first.
fn scope(
    defs: &mut Defs,
    mode: &Mode,
    geometry: &str,
    mover: bool,
    colour: Option<&ColourMixing>,
    attributes: &[AttributeDef],
    out: &mut String,
) {
    if let Some(c) = colour {
        let names = match c.system {
            ColourSystem::Rgb => ["ColorAdd_R", "ColorAdd_G", "ColorAdd_B"],
            ColourSystem::Cmy => ["ColorSub_C", "ColorSub_M", "ColorSub_Y"],
        };
        for (name, comp) in names.into_iter().zip(&c.components) {
            defs.attribute(name, name, feature(AttributeGroup::C));
            out.push_str(&channel(
                defs,
                &Item {
                    geometry,
                    attribute: name.into(),
                    coarse: Some(comp.channel),
                    fine: comp.fine_channel,
                    default: 0.0,
                    highlight: None,
                    slots: &[],
                    cie: comp.cie,
                    wheel: false,
                    physical: (0.0, 1.0),
                    range: None,
                },
            ));
        }
    }
    for (i, a) in attributes.iter().enumerate() {
        // LIB-51: a Dimmer with a range is written with the attribute it shares its channel with.
        let beside = |p: &(usize, &AttributeDef)| p.0 != i && p.1.channel == a.channel;
        let twin = attributes.iter().enumerate().find(beside);
        if a.range.is_some() && twin.is_some() {
            continue;
        }
        let dimmer = twin
            .map(|t| t.1)
            .filter(|d| d.name == DIMMER && d.range.is_some());
        let name = mapped(a).unwrap_or_else(|| {
            let known = defs
                .custom
                .iter()
                .position(|c| *c == (a.name.clone(), a.group));
            let i = known.unwrap_or_else(|| {
                defs.custom.push((a.name.clone(), a.group));
                defs.custom.len() - 1
            });
            format!("Custom{}", i + 1)
        });
        defs.attribute(&name, &a.name, feature(a.group));
        let half =
            |d: Option<f32>| d.map_or((0.0, 1.0), |d| (-f64::from(d) / 2.0, f64::from(d) / 2.0));
        let physical = match name.as_str() {
            "Pan" => half(mode.pan_degrees),
            "Tilt" => half(mode.tilt_degrees),
            "Zoom" => (mode.zoom_degrees).map_or((0.0, 1.0), |[a, b]| (f64::from(a), f64::from(b))),
            // LIB-51: a lone Dimmer that runs down.
            _ if a.range.is_some_and(|r| r.from > r.to) => (1.0, 0.0),
            _ => (0.0, 1.0),
        };
        let geometry = match name.as_str() {
            "Pan" if mover => "Yoke",
            "Tilt" if mover => "Head",
            _ => geometry,
        };
        out.push_str(&channel(
            defs,
            &Item {
                geometry,
                coarse: Some(a.channel),
                fine: dimmer.map_or(a.fine_channel, |d| d.fine_channel),
                default: a.default,
                highlight: a.highlight,
                slots: &a.slots,
                cie: a.cie.filter(|_| a.emitter),
                wheel: name.starts_with("Color") && a.name.starts_with("Colour Wheel"),
                attribute: name,
                physical,
                range: dimmer.and_then(|d| d.range),
            },
        ));
    }
}

/// A fixed id from the names: FNV-1a over the bytes, twice with different seeds.
fn type_id(profile: &Profile) -> String {
    let fnv = |seed: u64| {
        let bytes = (profile.manufacturer.bytes())
            .chain([0])
            .chain(profile.model.bytes());
        bytes.fold(seed, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    };
    let (a, b) = (fnv(0xcbf2_9ce4_8422_2325), fnv(0x84222325_cbf29ce4));
    format!(
        "{:08X}-{:04X}-{:04X}-{:04X}-{:012X}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xffff,
        b >> 48,
        b & 0xffff_ffff_ffff
    )
}

/// A GDTF 1.2 archive (a zip holding `description.xml`) for `profile` (LIB-45). Pure.
pub fn export(profile: &Profile) -> Result<Vec<u8>, CoreError> {
    let fail = |problem: String| CoreError::ExportFailed {
        model: profile.model.clone(),
        problem,
    };
    if profile.modes.is_empty() {
        return Err(fail("the profile has no mode".into()));
    }
    let mover = (profile.modes.iter()).any(|m| m.kind() == FixtureKind::Mover);
    let root = if mover { "Base" } else { "Body" };
    let beams = (profile.modes.iter())
        .map(|m| m.cells.len())
        .max()
        .unwrap_or(0);
    let beams = beams.max(1);
    let angle = (profile.modes.iter())
        .find_map(|m| m.zoom_degrees)
        .map(|[a, b]| f64::from(a + b) / 2.0)
        .filter(|a| *a > 0.0)
        .unwrap_or(BEAM_ANGLE);

    let mut defs = Defs::default();
    let mut modes = String::new();
    for m in &profile.modes {
        let mut channels = String::new();
        let loose = match (m.cells.is_empty(), mover) {
            (true, _) => "Beam1",
            (false, true) => "Head",
            (false, false) => root,
        };
        scope(
            &mut defs,
            m,
            loose,
            mover,
            m.colour.as_ref(),
            &m.attributes,
            &mut channels,
        );
        for (i, c) in m.cells.iter().enumerate() {
            let g = format!("Beam{}", i + 1);
            scope(
                &mut defs,
                m,
                &g,
                false,
                c.colour.as_ref(),
                &c.attributes,
                &mut channels,
            );
        }
        modes += &format!(
            r#"<DMXMode Name="{}" Geometry="{root}"><DMXChannels>{channels}</DMXChannels><Relations/><FTMacros/></DMXMode>"#,
            esc(&m.name)
        );
    }

    let beam_xml: String = (1..=beams)
        .map(|i| {
            format!(
                r#"<Beam Name="Beam{i}" Model="Body" Position="{M}" LampType="LED" BeamAngle="{angle}" FieldAngle="{}" BeamType="Wash"/>"#,
                angle + 5.0
            )
        })
        .collect();
    let geometry = if mover {
        format!(
            r#"<Geometry Name="Base" Model="Body" Position="{M}"><Axis Name="Yoke" Model="Body" Position="{M}"><Axis Name="Head" Model="Body" Position="{M}">{beam_xml}</Axis></Axis></Geometry>"#
        )
    } else {
        format!(r#"<Geometry Name="Body" Model="Body" Position="{M}">{beam_xml}</Geometry>"#)
    };

    let groups = "Dimmer.Dimmer Position.PanTilt Color.Color Gobo.Gobo Beam.Beam Control.Control";
    let groups: String = groups
        .split(' ')
        .filter_map(|f| f.split_once('.'))
        .map(|(g, f)| {
            format!(r#"<FeatureGroup Name="{g}" Pretty="{g}"><Feature Name="{f}"/></FeatureGroup>"#)
        })
        .collect();
    let attributes: String = (defs.attributes.iter())
        .map(|(n, (pretty, f))| {
            format!(
                r#"<Attribute Name="{n}" Pretty="{}" Feature="{f}" PhysicalUnit="None"/>"#,
                esc(pretty)
            )
        })
        .collect();
    let wheels: String = (defs.wheels.iter().enumerate())
        .map(|(i, s)| format!(r#"<Wheel Name="Wheel{}">{s}</Wheel>"#, i + 1))
        .collect();
    let emitters: String = (defs.emitters.iter().enumerate())
        .map(|(i, [x, y])| {
            format!(
                r#"<Emitter Name="Emitter{}" Color="{x},{y},100" DominantWaveLength="0.000000"/>"#,
                i + 1
            )
        })
        .collect();
    let name = esc(&sane(&profile.model));
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<GDTF DataVersion="1.2"><FixtureType Name="{name}" ShortName="{name}" LongName="{}" Manufacturer="{}" Description="" FixtureTypeID="{}" RefFT="" Thumbnail="" CanHaveChildren="Yes"><AttributeDefinitions><ActivationGroups/><FeatureGroups>{groups}</FeatureGroups><Attributes>{attributes}</Attributes></AttributeDefinitions><Wheels>{wheels}</Wheels><PhysicalDescriptions><Emitters>{emitters}</Emitters><Filters/><ColorSpace Mode="sRGB"/><DMXProfiles/><CRIs/></PhysicalDescriptions><Models><Model Name="Body" Length="0.2" Width="0.2" Height="0.2" PrimitiveType="Cube"/></Models><Geometries>{geometry}</Geometries><DMXModes>{modes}</DMXModes><Revisions/><FTPresets/><Protocols/></FixtureType></GDTF>"#,
        esc(&profile.model),
        esc(&profile.manufacturer),
        type_id(profile),
    );

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = (SimpleFileOptions::default())
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default());
    zip.start_file("description.xml", options)
        .map_err(|e| fail(e.to_string()))?;
    zip.write_all(xml.as_bytes())
        .map_err(|e| fail(e.to_string()))?;
    Ok(zip.finish().map_err(|e| fail(e.to_string()))?.into_inner())
}
