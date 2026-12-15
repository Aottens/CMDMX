//! VIS-63..65 (V3f): the sidebar's entries, the inspector's sections and rows, and the labels
//! that say what a number is. Pure: the window draws these and sends what the fields type.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::panel::{fmt, panel, Row};
use crate::{gobo, head};
use crate::{Body, Item, Kind, Scene, Shutter, Stage, Tool, ViewLayout, ADDABLE, ROW_SPACING};

/// VIS-63: what an entry of the sidebar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// VIS-86: a tool of the first group.
    Tool(Tool),
    /// VIS-86: **F**, framing the deck in the current view; a button, not a tool.
    Frame,
    /// VIS-87: **Add** opens its list (`ADD_LIST`).
    AddList,
    /// VIS-87: a kind of Add's list; picking it starts placing it.
    Add(&'static str),
    Import,
    /// VIS-67: one, two or four views.
    Layout(ViewLayout),
    Numbers,
    House,
    Haze,
    Quality,
    Inspector,
}

/// VIS-63: one entry: an icon of the icon font, its name, its key and its action.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub icon: char,
    pub name: &'static str,
    pub key: Option<&'static str>,
    pub action: Action,
    /// Entries of one group stand together; a line runs between groups.
    pub group: u8,
}

impl Entry {
    /// The name, with the key in brackets when there is one.
    pub fn tooltip(&self) -> String {
        match self.key {
            Some(k) => format!("{} ({k})", self.name),
            None => self.name.to_string(),
        }
    }
}

const fn e(
    icon: char,
    name: &'static str,
    key: Option<&'static str>,
    action: Action,
    group: u8,
) -> Entry {
    Entry {
        icon,
        name,
        key,
        action,
        group,
    }
}

/// VIS-63: the sidebar, top to bottom: the tools (VIS-86), Add (VIS-87), the layouts of VIS-67, ...
pub const SIDEBAR: [Entry; 14] = [
    e(
        '\u{e1c3}',
        "Select",
        Some("V"),
        Action::Tool(Tool::Select),
        0,
    ),
    e('\u{e2ea}', "Orbit", Some("O"), Action::Tool(Tool::Orbit), 0),
    e('\u{e1d7}', "Pan", Some("H"), Action::Tool(Tool::Pan), 0),
    e('\u{e1b6}', "Zoom", Some("Z"), Action::Tool(Tool::Zoom), 0),
    e('\u{e257}', "Frame", Some("F"), Action::Frame, 0),
    e('\u{e13d}', "Add", Some("+"), Action::AddList, 1),
    e(
        '\u{e167}',
        "One view",
        None,
        Action::Layout(ViewLayout::One),
        2,
    ),
    e(
        '\u{e098}',
        "Two views",
        None,
        Action::Layout(ViewLayout::Two),
        2,
    ),
    e(
        '\u{e0ff}',
        "Four views",
        None,
        Action::Layout(ViewLayout::Four),
        2,
    ),
    e('\u{e0ef}', "Numbers", Some("N"), Action::Numbers, 3),
    e('\u{e178}', "House light", Some("[ ]"), Action::House, 4),
    e('\u{e0f0}', "Haze", Some("{ }"), Action::Haze, 4),
    e('\u{e412}', "Beam quality", Some("B"), Action::Quality, 4),
    e('\u{e431}', "Inspector", None, Action::Inspector, 5),
];

/// VIS-87: Add's list, beside the sidebar: each kind of VIS-41 with its icon and its name, then
/// **Import model…**.
pub const ADD_LIST: [Entry; 9] = [
    e('\u{e0f5}', "Room", None, Action::Add("Room"), 0),
    e('\u{e376}', "Deck", None, Action::Add("Deck"), 0),
    e('\u{e061}', "Box", None, Action::Add("Box"), 0),
    e('\u{e8ab}', "Stairs", None, Action::Add("Stairs"), 0),
    e('\u{e4ae}', "Screen", None, Action::Add("Screen"), 0),
    e('\u{e0e9}', "LED wall", None, Action::Add("LED wall"), 0),
    e('\u{e582}', "Truss", None, Action::Add("Truss"), 0),
    e('\u{e525}', "Pipe", None, Action::Add("Pipe"), 0),
    e('\u{e22f}', "Import model…", None, Action::Import, 0),
];

/// VIS-63: seconds of hovering before a tooltip shows.
pub const TOOLTIP_DELAY: f32 = 0.5;

/// VIS-65: N toggles the numbers, unless a field is being typed in.
pub fn numbers_key(key: char, typing: bool) -> bool {
    key == 'n' && !typing
}

/// VIS-65: the caption at the unplaced row's left end.
pub const CAPTION: &str = "Not placed in CMDMX";

/// VIS-65: a body's label; `None` for a placed fixture while the numbers are off.
pub fn label(body: &Body, numbers: bool) -> Option<String> {
    let number = body.number.to_string();
    match (body.placed, body.name.is_empty()) {
        (false, true) => Some(number),
        (false, false) => Some(format!("{number} {}", body.name)),
        (true, _) => numbers.then_some(number),
    }
}

/// VIS-65: where the caption ends: one spacing left of the row's leftmost fixture.
pub fn caption_at(scene: &Scene) -> Option<[f32; 3]> {
    let first =
        (scene.bodies.iter().filter(|b| !b.placed)).min_by(|a, b| a.at[0].total_cmp(&b.at[0]))?;
    let [x, y, z] = first.at;
    Some([x - ROW_SPACING, y, z])
}

/// VIS-65: how far above its point a body's label hangs (metres): the row's labels in three tiers
/// left to right, so "120 Spot L" clears its neighbours 0.5 m apart; a placed number just above.
pub fn label_lift(scene: &Scene, id: u32) -> f32 {
    let Some(b) = scene.body(id) else { return 0.0 };
    if b.placed {
        return 0.3;
    }
    0.7 + 0.3 * (row_rank(scene, id).unwrap_or(0) % 3) as f32
}

/// VIS-65 (FIX-93): a body's place in the unplaced row, 0 at its left end; `None` if placed or unknown.
pub fn row_rank(scene: &Scene, id: u32) -> Option<usize> {
    let b = scene.body(id).filter(|b| !b.placed)?;
    Some(
        (scene.bodies.iter())
            .filter(|o| !o.placed && o.at[0] < b.at[0])
            .count(),
    )
}

/// How far apart the row's tiers stand on screen, in label heights: more than `DIGITS`, so a label
/// clears the tiers above and below it.
const TIER_GAP: f32 = 0.75;

/// The room kept after a name (px) on top of `NUMBER_GAP`: together wider than a space, so
/// "120 Spot L" and "203" do not read as one.
const NAME_GAP: f32 = 4.0;

/// VIS-65 (FIX-93): a row label's top (px, y down). `base` is the lowest tier's screen y at its
/// point, `own` the y at its own lift: kept when the tiers project far enough apart, else lifted.
pub fn row_top(rank: usize, base: f32, own: f32, h: f32) -> f32 {
    match rank % 3 {
        0 => own,
        tier => own.min(base - tier as f32 * TIER_GAP * h),
    }
}

/// VIS-65 (FIX-93): a row label's box with number and name, and the box of the number alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLabel {
    pub name: crate::Rect,
    pub number: crate::Rect,
}

/// VIS-65 (FIX-93): what a row label shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowShow {
    Name,
    Number,
    Hidden,
}

/// VIS-65 (FIX-93): what each of the row's labels (left to right) shows in `view`. First the numbers
/// that fit, in order, then each of those grows to its name when that fits too, so the result does
/// not depend on the camera's side and a long name costs no other fixture its number.
pub fn row_shown(
    view: &crate::Rect,
    caption: Option<crate::Rect>,
    row: &[RowLabel],
) -> Vec<RowShow> {
    let held = |r: &crate::Rect| view.holds(r.x, r.y, r.w, r.h);
    let mut out = vec![RowShow::Hidden; row.len()];
    // The box each takes: the caption, then the row's labels.
    let mut boxes = vec![caption];
    for (l, o) in row.iter().zip(&mut out) {
        let free = held(&l.number) && !boxes.iter().flatten().any(|b| overlap(b, &l.number));
        boxes.push(free.then_some(l.number));
        if free {
            *o = RowShow::Number;
        }
    }
    for (i, (l, o)) in row.iter().zip(&mut out).enumerate() {
        let room = crate::Rect {
            w: l.name.w + NAME_GAP,
            ..l.name
        };
        let free = held(&l.name)
            && (boxes.iter().enumerate())
                .all(|(k, b)| k == i + 1 || !b.is_some_and(|b| overlap(&b, &room)));
        if let (RowShow::Number, true, Some(b)) = (*o, free, boxes.get_mut(i + 1)) {
            *b = Some(l.name);
            *o = RowShow::Name;
        }
    }
    out
}

/// The room kept between two boxes sideways (px), so "101" and "102" do not read as "101102".
const NUMBER_GAP: f32 = 2.0;
/// The digits' share of a line's height, with a hair of room: lines this far apart read well.
const DIGITS: f32 = 0.6;

fn overlap(a: &crate::Rect, b: &crate::Rect) -> bool {
    a.x < b.x + b.w + NUMBER_GAP
        && b.x < a.x + a.w + NUMBER_GAP
        && a.y < b.y + b.h * DIGITS
        && b.y < a.y + a.h * DIGITS
}

/// VIS-65 (FIX-91): which placed numbers show. `row` holds the boxes shown before them (the unplaced
/// row's labels and its caption), `numbers` each number's box and depth (smaller is nearer). A number
/// shows when it overlaps no box already shown, nearest first, so a hidden one hides no other; depths
/// within a centimetre are as near, and keep the given order.
pub fn numbers_shown(row: &[crate::Rect], numbers: &[(crate::Rect, f32)]) -> Vec<bool> {
    let cm = |d: f32| (d * 100.0).round();
    let mut order: Vec<usize> = (0..numbers.len()).collect();
    order.sort_by(|&i, &j| {
        let d = |k: usize| numbers.get(k).map_or(0.0, |n| cm(n.1));
        d(i).total_cmp(&d(j))
    });
    let mut shown: Vec<crate::Rect> = row.to_vec();
    let mut out = vec![false; numbers.len()];
    for i in order {
        let (Some((r, _)), Some(o)) = (numbers.get(i), out.get_mut(i)) else {
            continue;
        };
        if !shown.iter().any(|s| overlap(s, r)) {
            shown.push(*r);
            *o = true;
        }
    }
    out
}

/// VIS-64: one line of the inspector; `value` `None` is "not shared" or "not known".
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub label: String,
    pub value: Option<String>,
    pub unit: &'static str,
    /// A typed field: the name `typed()` takes.
    pub field: Option<&'static str>,
    /// A colour, rgb 0..1.
    pub swatch: Option<[f32; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: &'static str,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inspector {
    pub heading: String,
    pub sections: Vec<Section>,
}

/// A read only line; the unit only goes with a value.
fn read(label: &str, value: Option<String>, unit: &'static str) -> Line {
    Line {
        unit: if value.is_some() { unit } else { "" },
        label: label.to_string(),
        value,
        field: None,
        swatch: None,
    }
}

fn hex(rgb: [f32; 3]) -> String {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// VIS-92: a linear colour as the screen shows it (the sRGB curve).
fn on_screen(linear: [f32; 3]) -> [f32; 3] {
    linear.map(|c| {
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    })
}

fn colour(label: &str, linear: [f32; 3]) -> Line {
    let rgb = on_screen(linear);
    Line {
        swatch: Some(rgb),
        ..read(label, Some(hex(rgb)), "")
    }
}

fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6)?;
    let c = |i: usize| h.get(i..i + 2).and_then(|t| u8::from_str_radix(t, 16).ok());
    Some([c(0)?, c(2)?, c(4)?].map(|v| f32::from(v) / 255.0))
}

/// A typed line from a panel row: the field name with a capital, its unit.
fn typed_line(r: &Row) -> Line {
    let mut label = r.field.to_string();
    if let Some(c) = label.get_mut(..1) {
        c.make_ascii_uppercase();
    }
    let unit = match r.field {
        "x" | "y" | "z" | "width" | "depth" | "height" | "length" | "size" | "diameter"
        | "pitch" => "m",
        "rot" | "tilt" | "roll" => "°",
        _ => "",
    };
    Line {
        field: Some(r.field),
        swatch: (r.field == "colour")
            .then(|| r.value.as_deref().and_then(parse_hex))
            .flatten(),
        ..read(&label, r.value.clone(), unit)
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Mover => "Mover",
        Kind::Wash => "Wash",
        Kind::Bar => "Bar",
        Kind::Dimmer => "Dimmer",
        Kind::Other => "Other",
    }
}

/// VIS-64: nothing selected: the stage.
fn stage_lines(scene: Option<&Scene>, stage: &Stage, source: &str) -> Inspector {
    let mut lines = Vec::new();
    let count =
        |f: &dyn Fn(&str) -> bool| stage.parts().iter().filter(|p| f(p.shape.kind())).count();
    for kind in ADDABLE {
        let key = kind.replace(' ', "");
        let n = count(&|k| k.eq_ignore_ascii_case(&key));
        if n > 0 {
            lines.push(read(kind, Some(n.to_string()), ""));
        }
    }
    let models = count(&|k| k == "Mesh");
    if models > 0 {
        lines.push(read("Model", Some(models.to_string()), ""));
    }
    let bodies = scene.map(|s| s.bodies.as_slice()).unwrap_or_default();
    let row: Vec<String> = (bodies.iter())
        .filter(|b| !b.placed)
        .map(|b| b.number.to_string())
        .collect();
    let mut unplaced = row.len().to_string();
    if !row.is_empty() {
        let more = if row.len() > 6 { ", …" } else { "" };
        let shown: Vec<_> = row.iter().take(6).map(String::as_str).collect();
        unplaced = format!("{unplaced} ({}{more})", shown.join(", "));
    }
    lines.push(read(
        "Placed",
        Some(bodies.iter().filter(|b| b.placed).count().to_string()),
        "",
    ));
    lines.push(read(CAPTION, Some(unplaced), ""));
    lines.push(read("House light", Some(stage.house().to_string()), "%"));
    lines.push(read("Light from", Some(source.to_string()), ""));
    Inspector {
        heading: "Nothing selected".into(),
        sections: vec![Section {
            title: "Stage",
            lines,
        }],
    }
}

/// VIS-64: what the inspector shows for `items`; `source` is where the light comes from.
pub fn inspector(scene: Option<&Scene>, stage: &Stage, items: &[Item], source: &str) -> Inspector {
    let Some(p) = panel(scene, stage, items) else {
        return stage_lines(scene, stage, source);
    };
    let place = ["x", "y", "z", "rot", "tilt", "roll"];
    let of = |fields: &dyn Fn(&str) -> bool| -> Vec<Line> {
        (p.rows.iter())
            .filter(|r| fields(r.field))
            .map(typed_line)
            .collect()
    };
    let section = |title, lines| Section { title, lines };
    let in_place = |f: &str| place.contains(&f);
    let one_fixture = match items {
        [Item::Fixture(id)] => scene.and_then(|s| s.body(*id)).map(|b| (scene, b)),
        _ => None,
    };
    let sections = if let Some((Some(scene), b)) = one_fixture {
        fixture_sections(scene, b, of(&in_place))
    } else if (items.iter()).any(|i| matches!(i, Item::Fixture(_))) {
        let mut sections = vec![section("Place", of(&in_place))];
        // VIS-101: one *Gobo* row when any fixture has a gobo channel; "—" where they differ.
        let texts: Vec<_> = (items.iter())
            .filter_map(|i| match (scene, i) {
                (Some(s), Item::Fixture(id)) => s.body(*id),
                _ => None,
            })
            .map(|b| scene.and_then(|s| gobo_text(s, b)))
            .collect();
        if texts.iter().any(Option::is_some) {
            let first = texts.first().cloned().flatten().flatten();
            let same = texts.iter().all(|t| t.as_ref() == Some(&first));
            sections.push(section(
                "Live",
                vec![read("Gobo", first.filter(|_| same), "")],
            ));
        }
        sections
    } else {
        let mut part = of(&|f| !in_place(f) && f != "colour");
        if let [Item::Part(_)] = items {
            let kind = stage
                .parts()
                .iter()
                .find(|q| matches!(items, [Item::Part(id)] if *id == q.id));
            let kind = kind.map(|q| q.shape.kind().to_string());
            part.insert(0, read("Kind", kind, ""));
        }
        vec![
            section("Part", part),
            section("Place", of(&in_place)),
            section("Look", of(&|f| f == "colour")),
        ]
    };
    Inspector {
        heading: p.title,
        sections,
    }
}

/// VIS-64 (FIX-88): the characters a line of the inspector holds, label and value together.
pub const LINE_CHARS: usize = 30;

/// VIS-64 (FIX-88): the value as it is, or cut with an ellipsis so label and value fit a line.
pub fn fit(label: &str, value: &str) -> String {
    let (l, v) = (label.chars().count(), value.chars().count());
    if l + v <= LINE_CHARS {
        return value.to_string();
    }
    let room = LINE_CHARS.saturating_sub(l + 1);
    value.chars().take(room).chain(['…']).collect()
}

/// VIS-64 (FIX-88): the inspector's scroll offset after `by`, kept within its rows.
pub fn scroll(offset: f32, by: f32, content: f32, shown: f32) -> f32 {
    (offset + by).clamp(0.0, (content - shown).max(0.0))
}

/// VIS-101: the *Gobo* row of body `b`: outer `None` for no row (no profile or no gobo channel),
/// inner `None` for a value not known.
fn gobo_text(scene: &Scene, b: &Body) -> Option<Option<String>> {
    let mode = scene.profiles.get(&b.profile)?.mode(b.mode.as_deref())?;
    let wheels = gobo::wheels(mode);
    let gobo = b.head.and_then(|h| h.gobo);
    let drawn = gobo.and_then(|g| wheels.iter().find(|w| w.channel == g.channel));
    let a = drawn.or(wheels.first())?;
    if a.slots.is_empty() {
        return Some(Some("no slots".into()));
    }
    let line = scene.lines.get(&b.universe).filter(|_| b.head.is_some());
    let base = usize::from(b.address).saturating_sub(1);
    let slot = line.and_then(|l| {
        let v = head::byte(l, base, a.channel);
        a.slots.iter().find(|s| (s.from..=s.to).contains(&v))
    });
    let Some(slot) = slot else { return Some(None) };
    // A running wheel is a stand-in when any of its gobos is; a gobo when its own slot is.
    let stand_in = gobo.is_some_and(|g| {
        let missing = |i: usize| a.slots.get(i).is_some_and(|s| scene.stand_in(b, s));
        if g.run == 0.0 {
            missing(g.slot)
        } else {
            gobo::still_gobos(&a.slots).any(missing)
        }
    });
    let suffix = if stand_in { " (stand-in)" } else { "" };
    let name = fit(&format!("Gobo{suffix}"), &slot.name);
    Some(Some(format!("{name}{suffix}")))
}

fn fixture_sections(scene: &Scene, b: &Body, mut place: Vec<Line>) -> Vec<Section> {
    let section = |title, lines| Section { title, lines };
    let profile = scene.profiles.get(&b.profile);
    let mode = profile.and_then(|p| p.mode(b.mode.as_deref()));
    let text = |s: Option<&String>| s.cloned();
    let fixture = vec![
        read("Make", text(profile.map(|p| &p.manufacturer)), ""),
        read("Model", text(profile.map(|p| &p.model)), ""),
        read("Mode", b.mode.clone(), ""),
        read("Kind", Some(kind_name(b.kind).into()), ""),
        // VIS-64 (FIX-88): no cells is nothing to count, not "0".
        read(
            "Cells",
            (!b.cells.is_empty()).then(|| b.cells.len().to_string()),
            "",
        ),
    ];
    let patch = vec![
        read(
            "Address",
            Some(format!("{}.{:03}", b.universe, b.address)),
            "",
        ),
        read("Channels", mode.map(|m| m.footprint.to_string()), ""),
    ];
    if !b.placed {
        place = vec![read(CAPTION, Some(String::new()), "")];
    } else if !b.cells.is_empty() {
        let pitch = Row {
            field: "pitch",
            value: Some(fmt(b.cell_lens())),
        };
        place.push(typed_line(&pitch));
    }
    let (beam, field, from) = match scene.fixture3d(b.id).and_then(|f| f.beam()) {
        Some(g) => (g.beam_angle, g.field_angle, "GDTF file"),
        None => (
            b.kind.beam_angle(),
            b.kind.field_angle(b.kind.beam_angle()),
            "kind",
        ),
    };
    let optics = vec![
        read("Beam", Some(fmt(beam)), "°"),
        read("Field", Some(fmt(field)), "°"),
        read("From", Some(from.into()), ""),
    ];
    let head = |f: &dyn Fn(&crate::Head) -> f32| b.head.as_ref().map(|h| fmt(f(h)));
    // VIS-64 (FIX-88): an axis the mode does not have is nothing, not "0 °".
    let has = |name: &str| mode.is_none_or(|m| m.attributes.iter().any(|a| a.name == name));
    let strobe = b.head.map(|h| match h.shutter {
        Shutter::Open => ("open".to_string(), ""),
        Shutter::Closed => ("closed".to_string(), ""),
        Shutter::Strobe(hz) => (fmt(hz), "Hz"),
    });
    let mut live = vec![
        read(
            "Intensity",
            // The light that comes out: a virtual dimmer gives i 1 and a dimmed colour.
            Some(format!(
                "{}",
                (b.light.i * b.light.rgb.iter().fold(0.0, |m: f32, c| m.max(*c)) * 100.0).round()
            )),
            "%",
        ),
        colour("Colour", b.light.rgb),
        read("Pan", head(&|h| h.pan).filter(|_| has("Pan")), "°"),
        read("Tilt", head(&|h| h.tilt).filter(|_| has("Tilt")), "°"),
        read("Zoom", head(&|h| h.zoom), "°"),
        match strobe {
            Some((v, u)) => read("Strobe", Some(v), u),
            None => read("Strobe", None, ""),
        },
    ];
    if let Some(text) = gobo_text(scene, b) {
        live.push(read("Gobo", text, ""));
    }
    for (k, c) in b.cells.iter().enumerate() {
        live.push(colour(&format!("Cell {}", k + 1), c.light.rgb));
    }
    vec![
        section("Fixture", fixture),
        section("Patch", patch),
        section("Place", place),
        section("Optics", optics),
        section("Live", live),
    ]
}
