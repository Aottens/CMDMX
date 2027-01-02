//! Fixture profiles (own model, ADR-006; `specs/modules/fixture-library.md` LIB-01..03, 16, 17).
//!
//! A profile is one fixture type with one or more modes; a mode is one channel layout.
//! Importers (QLC+, channel list) produce this model, so the engine never sees a foreign
//! format. A fixture is patched in one mode; everything the engine reads comes from it.
//! A mode's *logical* attributes ([`Mode::logical_attributes`]) are what the programmer sees.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::attribute::{
    hue_saturation, is_colour_wheel, AttributeDef, AttributeGroup, AttributeKind,
};
pub use crate::colour::TargetColour;
use crate::value::Value;
use crate::CoreError;

/// Name of the intensity attribute, real or virtual (LIB-04).
pub const DIMMER: &str = "Dimmer";
/// Name of the one value that drives every colour mixing channel (ADR-005).
pub const COLOUR: &str = "Colour";

/// Name of the mode of a profile built from a bare attribute list.
const DEFAULT_MODE: &str = "default";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "ProfileRepr")]
pub struct Profile {
    pub manufacturer: String,
    pub model: String,
    /// Where it came from, e.g. `qlcplus:Shehds/….qxf` or `channel-list`.
    pub source: String,
    /// LIB-44: the file name of the kept `.gdtf` next to a user profile; the show's copy has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gdtf_file: Option<String>,
    pub modes: Vec<Mode>,
}

/// What is accepted on disk: the full shape, or the legacy `{ "attributes": [...] }`
/// (every scenario file) which becomes a single mode named "default". One struct rather
/// than an untagged enum, so a typo gets serde's precise message (LIB-02).
#[derive(Deserialize)]
struct ProfileRepr {
    #[serde(default)]
    manufacturer: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    gdtf_file: Option<String>,
    modes: Option<Vec<Mode>>,
    #[serde(default)]
    attributes: Vec<AttributeDef>,
}

impl From<ProfileRepr> for Profile {
    fn from(repr: ProfileRepr) -> Self {
        let mut profile = match repr.modes {
            Some(modes) => Profile {
                manufacturer: repr.manufacturer,
                model: repr.model,
                source: repr.source,
                gdtf_file: repr.gdtf_file,
                modes,
            },
            None => Profile::from_attributes(repr.attributes),
        };
        profile.mark_passes();
        profile
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    /// DMX channels this mode occupies.
    pub footprint: u16,
    #[serde(default)]
    pub attributes: Vec<AttributeDef>,
    /// Colour mixing channels of the whole fixture (LIB-04..06 use them later).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ColourMixing>,
    /// True when the mode mixes colour but has no dimmer channel (LIB-04).
    #[serde(default, skip_serializing_if = "crate::attribute::is_false")]
    pub virtual_dimmer: bool,
    /// LIB-36: the frame writer fills RGB's remainder with the emitters (ENG-21).
    #[serde(default, skip_serializing_if = "crate::attribute::is_false")]
    pub automix: bool,
    /// Heads of a multi-head mode (LIB-07).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<Cell>,
    /// Physical ranges (LIB-16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan_degrees: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt_degrees: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom_degrees: Option<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ColourMixing>,
    #[serde(default)]
    pub attributes: Vec<AttributeDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColourMixing {
    pub system: ColourSystem,
    /// Red/green/blue or cyan/magenta/yellow, in that order.
    pub components: [Component; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourSystem {
    #[serde(rename = "RGB")]
    Rgb,
    #[serde(rename = "CMY")]
    Cmy,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// 1-based DMX channel offset within the mode's footprint.
    pub channel: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine_channel: Option<u16>,
    /// CIE 1931 xy chromaticity of the emitter behind this channel, if known (LIB-32).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cie: Option<[f32; 2]>,
}

impl Component {
    /// Coarse and optional fine DMX bytes of a 0.0..=1.0 component value.
    pub(crate) fn to_dmx(self, value: f32) -> (u8, Option<u8>) {
        crate::attribute::split_dmx(value, self.fine_channel.is_some())
    }
}

/// An attribute as the programmer, wheels and merge see it: a profile attribute, the
/// virtual Dimmer, or Colour standing for all of a mode's mixing channels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalAttribute<'a> {
    pub name: &'a str,
    pub group: AttributeGroup,
    pub kind: AttributeKind,
    pub emitter: bool,
    pub sixteen_bit: bool,
    /// What it outputs until a source proposes something; its variant is the value kind.
    pub default: Value,
}

impl<'a> LogicalAttribute<'a> {
    fn from_def(a: &'a AttributeDef) -> Self {
        LogicalAttribute {
            name: &a.name,
            group: a.group,
            kind: a.kind,
            emitter: a.emitter,
            sixteen_bit: a.fine_channel.is_some(),
            default: if a.colour {
                Value::Colour(TargetColour::WHITE)
            } else {
                Value::Level(a.default)
            },
        }
    }

    pub fn is_colour(&self) -> bool {
        matches!(self.default, Value::Colour(_))
    }
}

/// A named DMX value range of an attribute (a wheel slot or a macro).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    /// Raw DMX range, inclusive.
    pub from: u8,
    pub to: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<TargetColour>,
    /// LIB-43: the slot is a lamp macro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#macro: Option<Macro>,
    /// LIB-43: seconds the value must be held for the fixture to act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<f32>,
    /// LIB-46: the gobo's picture, a path inside the QLC+ set's `gobos` folder; made by the
    /// QLC+ importer only, never written.
    #[serde(skip)]
    pub picture: Option<String>,
    /// ENG-27: the partner of a split Dimmer passes its own byte on this slot (a strobe, a reset).
    /// Set when a profile enters the engine (`Profile::mark_passes`), never read from a file.
    #[serde(skip)]
    pub passes: bool,
}

/// LIB-46: equality ignores `picture`, so a fresh import equals the show's copy (PAT-42, LIB-44).
/// Every field is named, so a new one is a compile error here.
impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        let Slot {
            name,
            from,
            to,
            colour,
            r#macro,
            hold,
            picture: _,
            passes: _,
        } = self;
        *name == other.name
            && *from == other.from
            && *to == other.to
            && *colour == other.colour
            && *r#macro == other.r#macro
            && *hold == other.hold
    }
}

/// LIB-43, PAT-50: what a macro slot does to a lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Macro {
    LampOn,
    LampOff,
    Reset,
}

impl Macro {
    pub fn label(self) -> &'static str {
        match self {
            Macro::LampOn => "Lamp on",
            Macro::LampOff => "Lamp off",
            Macro::Reset => "Reset",
        }
    }
}

/// LIB-43: the largest number of seconds a slot name gives, plus one; else 5.
/// A number counts when a unit word starting with `s` (sec, seconds, s) follows it.
pub fn hold_of(name: &str) -> f32 {
    let chars: Vec<char> = name.chars().collect();
    let mut best: Option<f32> = None;
    let mut i = 0;
    while i < chars.len() {
        if !chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
            continue;
        }
        let start = i;
        while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
            while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
        }
        let number: String = chars.get(start..i).unwrap_or_default().iter().collect();
        let mut j = i;
        while chars.get(j) == Some(&' ') {
            j += 1;
        }
        // ponytail: the unit is the whole letter run after the number: s, sec, secs, second(s).
        let unit: String = chars
            .get(j..)
            .unwrap_or_default()
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect::<String>()
            .to_ascii_lowercase();
        if ["s", "sec", "secs", "second", "seconds"].contains(&unit.as_str()) {
            if let Ok(n) = number.parse::<f32>() {
                best = Some(best.map_or(n, |b: f32| b.max(n)));
            }
        }
    }
    best.map_or(5.0, |b| b + 1.0)
}

impl Profile {
    /// A single-mode profile from a bare attribute list (the scenario shape).
    pub fn from_attributes(attributes: Vec<AttributeDef>) -> Profile {
        let footprint = attributes
            .iter()
            .map(|a| a.fine_channel.unwrap_or(0).max(a.channel))
            .max()
            .unwrap_or(0);
        Profile {
            manufacturer: String::new(),
            model: String::new(),
            source: String::new(),
            gdtf_file: None,
            modes: vec![Mode {
                name: DEFAULT_MODE.into(),
                footprint,
                attributes,
                colour: None,
                virtual_dimmer: false,
                automix: false,
                cells: Vec::new(),
                pan_degrees: None,
                tilt_degrees: None,
                zoom_degrees: None,
            }],
        }
    }

    /// ENG-27: flag the slots the partner of a split Dimmer passes on, so the tick need not read names.
    pub fn mark_passes(&mut self) {
        let lists = self.modes.iter_mut().flat_map(|m| {
            std::iter::once(&mut m.attributes).chain(m.cells.iter_mut().map(|c| &mut c.attributes))
        });
        for atts in lists {
            let partners: Vec<usize> = (atts.iter())
                .filter_map(|d| atts.iter().position(|p| d.pairs_with(p)))
                .collect();
            for i in partners {
                let Some(p) = atts.get_mut(i) else { continue };
                let flags: Vec<bool> = (p.slots.iter())
                    .map(|s| crate::intensity::part(&p.slots, s) == crate::intensity::Part::Other)
                    .collect();
                for (s, f) in p.slots.iter_mut().zip(flags) {
                    s.passes = f;
                }
            }
        }
    }

    /// Parse and validate (LIB-02). Malformed JSON is `InvalidProfile` with mode "".
    pub fn from_json(json: &str) -> Result<Profile, CoreError> {
        let profile: Profile =
            serde_json::from_str(json).map_err(|e| CoreError::InvalidProfile {
                mode: String::new(),
                problem: e.to_string(),
            })?;
        profile.validate()?;
        Ok(profile)
    }

    /// Pretty JSON, keys in declaration order, so the output is stable (LIB-01).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The named mode, or the first one when `name` is `None`.
    pub fn mode(&self, name: Option<&str>) -> Option<&Mode> {
        match name {
            None => self.modes.first(),
            Some(n) => self.modes.iter().find(|m| m.name == n),
        }
    }

    /// LIB-02 / LIB-17: every mode must be internally consistent.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.modes.is_empty() {
            return Err(CoreError::InvalidProfile {
                mode: String::new(),
                problem: "profile has no modes".into(),
            });
        }
        for mode in &self.modes {
            mode.check().map_err(|problem| CoreError::InvalidProfile {
                mode: mode.name.clone(),
                problem,
            })?;
        }
        Ok(())
    }

    /// LIB-25: [`Profile::validate`] plus slot order and overlap, for profiles that are
    /// edited. Loading existing profiles stays on `validate`.
    pub fn validate_for_save(&self) -> Result<(), CoreError> {
        self.validate()?;
        for mode in &self.modes {
            let slots = check_slots(&mode.attributes).and_then(|()| {
                mode.cells
                    .iter()
                    .try_for_each(|c| check_slots(&c.attributes))
            });
            slots.map_err(|problem| CoreError::InvalidProfile {
                mode: mode.name.clone(),
                problem,
            })?;
        }
        Ok(())
    }
}

/// LIB-25: slots of one attribute run low to high and do not overlap (touching is fine).
fn check_slots(attributes: &[AttributeDef]) -> Result<(), String> {
    for a in attributes {
        let name = &a.name;
        if let Some(s) = a.slots.iter().find(|s| s.from > s.to) {
            return Err(format!(
                "{name}: slot '{}' runs from {} to {}",
                s.name, s.from, s.to
            ));
        }
        let mut sorted: Vec<&Slot> = a.slots.iter().collect();
        sorted.sort_by_key(|s| s.from);
        let overlap = sorted.windows(2).find_map(|w| match w {
            [a, b] if b.from <= a.to => Some((a, b)),
            _ => None,
        });
        if let Some((a, b)) = overlap {
            return Err(format!(
                "{name}: slots '{}' and '{}' overlap",
                a.name, b.name
            ));
        }
    }
    Ok(())
}

impl Cell {
    pub fn attribute(&self, name: &str) -> Option<&AttributeDef> {
        self.attributes.iter().find(|a| a.name == name)
    }
}

/// PLN-19: what the rig plan draws a fixture as, derived from its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FixtureKind {
    Mover,
    Bar,
    Wash,
    Dimmer,
    Other,
}

impl Mode {
    /// PLN-19, FIX-111: mover (Pan and Tilt), bar (two or more cells), wash (mixes colour (RGB,
    /// CMY, emitters, hue and saturation) or has a colour wheel), dimmer (intensity only), else other.
    pub fn kind(&self) -> FixtureKind {
        let all = || {
            (self.logical_attributes())
                .chain((1..=self.cells.len()).flat_map(|n| self.cell_attributes(n as u16)))
        };
        let has = |name: &str| all().any(|a| a.name == name);
        if has("Pan") && has("Tilt") {
            FixtureKind::Mover
        } else if self.cells.len() >= 2 {
            FixtureKind::Bar
        } else if self.has_colour()
            || all().any(|a| a.emitter || is_colour_wheel(a.name, a.group, a.emitter))
            || hue_saturation(
                self.attributes
                    .iter()
                    .chain(self.cells.iter().flat_map(|c| &c.attributes)),
            )
            .is_some()
        {
            FixtureKind::Wash
        } else if all().next().is_some() && all().all(|a| a.group == AttributeGroup::I) {
            FixtureKind::Dimmer
        } else {
            FixtureKind::Other
        }
    }

    pub fn attribute(&self, name: &str) -> Option<&AttributeDef> {
        self.attributes.iter().find(|a| a.name == name)
    }

    /// True when Dimmer is a virtual attribute: no dimmer channel, colour is scaled instead (LIB-04).
    pub fn has_virtual_dimmer(&self) -> bool {
        self.virtual_dimmer && self.attribute(DIMMER).is_none()
    }

    /// ENG-34: no virtual dimmer and no HTP intensity, here or in a cell.
    pub fn lacks_dimmer(&self) -> bool {
        let mut all = (self.attributes.iter()).chain(self.cells.iter().flat_map(|c| &c.attributes));
        !self.has_virtual_dimmer()
            && all.all(|a| a.group != AttributeGroup::I || a.kind != AttributeKind::Htp)
    }

    /// PAT-54: has intensity and no dimmer, and its light is not all colour and LEDs, which the
    /// masters reach (ENG-34): blackout cannot darken it.
    pub fn undimmed(&self) -> bool {
        let mut all = (self.attributes.iter()).chain(self.cells.iter().flat_map(|c| &c.attributes));
        all.any(|a| a.group == AttributeGroup::I)
            && self.lacks_dimmer()
            && !self.has_colour()
            && !crate::library::only_emitters(self)
    }

    /// The mode or any cell mixes colour (ADR-005).
    pub fn has_colour(&self) -> bool {
        self.colour.is_some() || self.cells.iter().any(|c| c.colour.is_some())
    }

    /// The attributes the programmer sees, in order: the virtual Dimmer, Colour, the
    /// mode's own attributes, then cell attribute names not already present (LIB-04, LIB-07).
    pub fn logical_attributes(&self) -> impl Iterator<Item = LogicalAttribute<'_>> {
        let (virtual_dimmer, colour) = (self.has_virtual_dimmer(), self.has_colour());
        let dimmer = virtual_dimmer.then_some(LogicalAttribute {
            name: DIMMER,
            group: AttributeGroup::I,
            kind: AttributeKind::Htp,
            emitter: false,
            sixteen_bit: false,
            default: Value::Level(0.0),
        });
        let colour_attr = colour.then_some(LogicalAttribute {
            name: COLOUR,
            group: AttributeGroup::C,
            kind: AttributeKind::Ltp,
            emitter: false,
            sixteen_bit: false,
            default: Value::Colour(TargetColour::WHITE),
        });
        let taken =
            move |name: &str| (virtual_dimmer && name == DIMMER) || (colour && name == COLOUR);
        let own = self
            .attributes
            .iter()
            .filter(move |a| !taken(&a.name))
            .map(LogicalAttribute::from_def);
        let cells = self
            .cells
            .iter()
            .enumerate()
            .flat_map(|(ci, c)| {
                c.attributes
                    .iter()
                    .enumerate()
                    .map(move |(ai, a)| (ci, ai, a))
            })
            .filter(move |&(ci, ai, a)| {
                let same = |x: &AttributeDef| x.name == a.name;
                !taken(&a.name)
                    && !self.attributes.iter().any(same)
                    && !self
                        .cells
                        .iter()
                        .take(ci)
                        .any(|c| c.attributes.iter().any(same))
                    && !self
                        .cells
                        .get(ci)
                        .is_some_and(|c| c.attributes.iter().take(ai).any(same))
            })
            .map(|(_, _, a)| LogicalAttribute::from_def(a));
        dimmer
            .into_iter()
            .chain(colour_attr)
            .chain(own)
            .chain(cells)
    }

    pub fn logical(&self, name: &str) -> Option<LogicalAttribute<'_>> {
        self.logical_attributes().find(|l| l.name == name)
    }

    /// PRG-47: cell `cell` (1-based) when the mode has it.
    pub fn cell(&self, cell: u16) -> Option<&Cell> {
        self.cells.get(usize::from(cell).checked_sub(1)?)
    }

    /// PRG-47: the cell has no Dimmer channel, so its Dimmer is virtual: it scales the cell's
    /// colour and emitters and is full until a cell value proposes otherwise.
    pub fn virtual_cell_dimmer(&self, cell: u16) -> bool {
        self.cell(cell)
            .is_some_and(|c| c.attribute(DIMMER).is_none())
    }

    /// PRG-47: what a cell item has: the (virtual) Dimmer, Colour when the cell mixes colour, and
    /// the cell's own attributes. Nothing for a cell the mode lacks; never a mode attribute.
    pub fn cell_attributes(&self, cell: u16) -> impl Iterator<Item = LogicalAttribute<'_>> {
        let c = self.cell(cell);
        let dimmer = self.virtual_cell_dimmer(cell).then_some(LogicalAttribute {
            name: DIMMER,
            group: AttributeGroup::I,
            kind: AttributeKind::Htp,
            emitter: false,
            sixteen_bit: false,
            default: Value::Level(1.0),
        });
        let colour = c.filter(|c| c.colour.is_some()).map(|_| LogicalAttribute {
            name: COLOUR,
            group: AttributeGroup::C,
            kind: AttributeKind::Ltp,
            emitter: false,
            sixteen_bit: false,
            default: Value::Colour(TargetColour::WHITE),
        });
        let own = c.into_iter().flat_map(|c| &c.attributes);
        dimmer
            .into_iter()
            .chain(colour)
            .chain(own.map(LogicalAttribute::from_def))
    }

    /// PRG-47: the attributes of a selection item: the fixture's, or its cell's.
    pub fn item_attributes(&self, cell: Option<u16>) -> Vec<LogicalAttribute<'_>> {
        match cell {
            None => self.logical_attributes().collect(),
            Some(c) => self.cell_attributes(c).collect(),
        }
    }

    pub fn item_logical(&self, cell: Option<u16>, name: &str) -> Option<LogicalAttribute<'_>> {
        match cell {
            None => self.logical(name),
            Some(c) => self.cell_attributes(c).find(|l| l.name == name),
        }
    }

    /// Extra emitters (LIB-17): found by flag, never by name, in profile order.
    pub fn emitters(&self) -> impl Iterator<Item = &AttributeDef> {
        self.attributes.iter().filter(|a| a.emitter)
    }

    /// The first problem found, naming the offending attribute or channel.
    fn check(&self) -> Result<(), String> {
        let mut claimed: BTreeSet<u16> = BTreeSet::new();
        let mut claim = |what: &str, channel: u16| {
            if channel == 0 || channel > self.footprint {
                Err(format!(
                    "{what}: channel {channel} is outside the footprint 1..={}",
                    self.footprint
                ))
            } else if !claimed.insert(channel) {
                Err(format!("{what}: channel {channel} is already used"))
            } else {
                Ok(())
            }
        };
        check_attributes(&self.attributes, &mut claim)?;
        let rgb =
            |c: &Option<ColourMixing>| c.as_ref().is_some_and(|c| c.system == ColourSystem::Rgb);
        if self.automix && !(rgb(&self.colour) || self.cells.iter().any(|c| rgb(&c.colour))) {
            return Err("automix needs an RGB colour system on the mode or its cells".into());
        }
        if let Some(colour) = &self.colour {
            check_colour(colour, &mut claim)?;
        }
        for cell in &self.cells {
            if let Some(colour) = &cell.colour {
                check_colour(colour, &mut claim)?;
            }
            check_attributes(&cell.attributes, &mut claim)?;
        }
        Ok(())
    }
}

type Claim<'a> = dyn FnMut(&str, u16) -> Result<(), String> + 'a;

fn check_colour(colour: &ColourMixing, claim: &mut Claim) -> Result<(), String> {
    for c in &colour.components {
        claim("colour component", c.channel)?;
        if let Some(fine) = c.fine_channel {
            claim("colour component fine channel", fine)?;
        }
        check_cie("colour component", c.cie)?;
    }
    Ok(())
}

/// LIB-32: a CIE xy point has x and y in 0..=1 and x + y <= 1.
fn check_cie(what: &str, cie: Option<[f32; 2]>) -> Result<(), String> {
    match cie {
        Some([x, y]) if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) || x + y > 1.0 => {
            Err(format!("{what}: cie [{x}, {y}] is not a chromaticity"))
        }
        _ => Ok(()),
    }
}

/// Channels, unit-range values and emitter rules for one attribute list (mode or cell).
fn check_attributes(attributes: &[AttributeDef], claim: &mut Claim) -> Result<(), String> {
    let mut emitters: BTreeSet<&str> = BTreeSet::new();
    let mut shared: BTreeSet<u16> = BTreeSet::new();
    for (i, a) in attributes.iter().enumerate() {
        let name = &a.name;
        // LIB-49: two attributes share a channel only as a ranged Dimmer and one partner; a range
        // without a partner is a Dimmer that runs down (LIB-48).
        if let Some(r) = a.range {
            if name != DIMMER || a.group != AttributeGroup::I || a.kind != AttributeKind::Htp {
                return Err(format!("{name}: a range is only for a Dimmer (I, HTP)"));
            }
            // (another attribute on the channel that is no partner is "already used" below)
            let alone = (attributes.iter()).all(|p| std::ptr::eq(p, a) || p.channel != a.channel);
            if r.from <= r.to && alone {
                return Err(format!(
                    "{name}: a range needs a partner attribute on its channel, or must run down"
                ));
            }
        }
        let second = (attributes.iter().take(i)).any(|b| b.pairs_with(a) || a.pairs_with(b));
        if !(second && shared.insert(a.channel)) {
            claim(name, a.channel)?;
        }
        if let Some(fine) = a.fine_channel {
            claim(&format!("{name} fine channel"), fine)?;
        }
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        if !unit(a.default)
            || a.locate.is_some_and(|v| !unit(v))
            || a.highlight.is_some_and(|v| !unit(v))
        {
            return Err(format!(
                "{name}: default, locate and highlight must be 0.0..=1.0"
            ));
        }
        check_cie(name, a.cie)?;
        if !(0.25..=4.0).contains(&a.output) || (a.output != 1.0 && !a.emitter) {
            return Err(format!(
                "{name}: output is 0.25..=4.0 and only for emitters"
            ));
        }
        if a.cie.is_some() && !a.emitter {
            return Err(format!("{name}: cie is only for emitters"));
        }
        if a.emitter {
            if a.group != AttributeGroup::C {
                return Err(format!("{name}: an emitter must be in group C"));
            }
            if !emitters.insert(name) {
                return Err(format!("{name}: two emitters share this name"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::{AttributeGroup, AttributeKind};

    #[test]
    fn footprint_counts_fine_channels() {
        let p = Profile::from_attributes(vec![
            AttributeDef {
                fine_channel: Some(2),
                ..AttributeDef::new("Pan", AttributeGroup::P, AttributeKind::Ltp, 1)
            },
            AttributeDef::new("Dimmer", AttributeGroup::I, AttributeKind::Htp, 3),
        ]);
        assert_eq!(p.modes.first().map(|m| m.footprint), Some(3));
    }
}
