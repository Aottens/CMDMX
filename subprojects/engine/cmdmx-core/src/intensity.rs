//! The rule that reads a channel's name and ranges (VIS-16, VIS-20, LIB-47, LIB-48): which channel
//! is a dimmer or a shutter. The importers use it to make the Dimmer; the visualiser's scene, to
//! read the DMX bytes of what the importers left alone.

use crate::attribute::{AttributeDef, AttributeGroup, DimRange};
use crate::profile::Slot;

/// What a name says: a dimmer word, a shutter word, a number, and whether every other word is one
/// a dimmer's (`ok_dimmer`) or a shutter's (`ok_shutter`) name may have.
pub struct Name {
    pub dimmer: bool,
    pub shutter: bool,
    pub numbered: bool,
    pub ok_dimmer: bool,
    pub ok_shutter: bool,
}

pub fn words(n: &str) -> impl Iterator<Item = &str> {
    n.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// "5ch", "8/10ch": which of the lamp's modes a channel belongs to (FIX-127).
fn mode_count(t: &str) -> bool {
    let digits = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let mut parts = t.rsplit('/');
    parts
        .next()
        .and_then(|p| p.strip_suffix("ch"))
        .is_some_and(digits)
        && parts.all(digits)
}

impl Name {
    /// `None` when the attribute is not of group I or is an emitter. In a `cell`, the part a level
    /// is of ("Group B", "Pixel 1", "Left COB") is a word a dimmer's or a shutter's name may have
    /// (FIX-114).
    pub fn of(a: &AttributeDef, cell: bool) -> Option<Name> {
        if a.group != AttributeGroup::I || a.emitter {
            return None;
        }
        let n = a.name.to_lowercase();
        let mut r = Name {
            dimmer: false,
            shutter: false,
            numbered: false,
            ok_dimmer: true,
            ok_shutter: true,
        };
        let mut prev = "";
        let mut counted = false;
        let tokens = n.split(|c: char| !c.is_alphanumeric() && c != '/');
        for t in tokens.filter(|t| !t.is_empty()) {
            if mode_count(t) {
                counted = true;
                continue;
            }
            let after_count = std::mem::take(&mut counted);
            for w in words(t) {
                let d = w.starts_with("dim")
                    || ["intensity", "brightness", "luminance", "lightness", "value"].contains(&w);
                let s = w.starts_with("shut") || w.starts_with("strob");
                let digits = w.chars().all(|c| c.is_ascii_digit());
                let common = [
                    "and", "master", "main", "total", "global", "virtual", "led", "reset", "stop",
                    "stopper",
                ]
                .contains(&w)
                    || after_count && w == "mode";
                let extra = [
                    "effect",
                    "effects",
                    "function",
                    "functions",
                    "electronic",
                    "control",
                    "mode",
                    "rate",
                    "speed",
                    "frequency",
                    "lamp",
                    "on",
                    "off",
                    "shaking",
                    "blackout",
                    "must",
                    "be",
                    "open",
                ]
                .contains(&w);
                // A part's name counts inside a cell only: outside one, "Left Dimmer" is not the fixture's.
                let part = cell
                    && ([
                        "group", "pixel", "head", "cell", "zone", "block", "spot", "left", "right",
                        "center", "centre", "cob",
                    ]
                    .contains(&w)
                        || prev == "group" && w.len() == 1);
                prev = w;
                let known = d || s || digits || common;
                r.dimmer |= d;
                r.shutter |= s;
                // "Dimmer1" is numbered too.
                r.numbered |= digits || d && w.ends_with(|c: char| c.is_ascii_digit());
                r.ok_dimmer &= known || part;
                r.ok_shutter &= known || extra || part;
            }
        }
        Some(r)
    }
}

#[derive(Debug, PartialEq)]
pub enum Range {
    Open,
    Closed,
    Strobe,
    Dim,
}

/// The numbers a slot name gives, in order.
pub fn numbers(n: &str) -> Vec<u32> {
    (n.split(|c: char| !c.is_ascii_digit()))
        .filter_map(|w| w.parse().ok())
        .collect()
}

/// Words that say a range is the strobe itself.
pub const STROBE: [&str; 7] = ["slow", "fast", "speed", "freq", "hz", "random", "puls"];

/// What a slot is, from its name; `dimmer` when its channel has a dimmer word.
// ponytail: this reads slot names; GDTF bodies (V4) bring real shutter values as the upgrade.
pub fn range(slots: &[Slot], s: &Slot, dimmer: bool) -> Range {
    let n = s.name.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    let word = |w: &str| words(&n).any(|x| x == w);
    // "Blackout Open", "Blackout 0-100%": named after the channel, not dark (FIX-127).
    let named_blackout = n.starts_with("blackout")
        && !has(&["clos"])
        && (n.starts_with("blackout open") || n.contains('%') && numbers(&n).len() == 2);
    let other = [
        "gobo", "gobos", "colour", "colours", "color", "colors", "pan", "tilt", "rainbow",
    ];
    if n.starts_with("no ") || n.starts_with("not ") || has(&["no strobe", "no function"]) {
        if has(&["clos"]) {
            Range::Closed
        } else {
            Range::Open
        }
    } else if !has(&["strob", "random"])
        && (has(&["shak"]) || words(&n).any(|x| other.contains(&x)))
    {
        // About another movement: the light stays on.
        Range::Open
    } else if has(&STROBE) {
        Range::Strobe
    } else if !named_blackout && has(&["clos", "blackout", "black-out", "black out"]) {
        Range::Closed
    } else if dimmer
        && (has(&["dim"]) || !has(&["strob"]) && has(&["intens", "%", "dark", "bright"]))
    {
        // "full" opens the lamp, but "from black to full open (dimming)" is a ramp.
        if (n.contains("full") && !word("to")) || numbers(&n) == [100] {
            Range::Open
        } else {
            Range::Dim
        }
    } else if has(&["strob", "flash", "flick"]) {
        if n.contains("open") || word("on") || word("off") {
            Range::Open
        } else {
            Range::Strobe
        }
    } else if word("off") && !word("on") && !has(&["lamp", "power"]) {
        // "Off" is the lamp's when another range says it is on, else the strobe's.
        let lit = |o: &Slot| {
            let o = o.name.to_lowercase();
            !STROBE.iter().any(|w| o.contains(w))
                && (["open", "full", "dim"].iter().any(|w| o.contains(w))
                    || words(&o).any(|x| x == "on"))
        };
        if slots.iter().any(lit) {
            Range::Closed
        } else {
            Range::Open
        }
    } else {
        Range::Open
    }
}

pub fn has_strobe(slots: &[Slot], dimmer: bool) -> bool {
    slots
        .iter()
        .any(|s| range(slots, s, dimmer) == Range::Strobe)
}

pub fn fog(slots: &[Slot]) -> bool {
    slots.iter().any(|s| s.name.to_lowercase().contains("fog"))
}

const DARK: [&str; 5] = ["dark", "black", "min", "low", "off"];
const BRIGHT: [&str; 6] = ["bright", "light", "max", "high", "full", "on"];

/// `Some(true)` when a (lowercase) range name rises, `Some(false)` when it falls, by its numbers or
/// its dark and bright words; `None` when it says neither.
fn rises(n: &str) -> Option<bool> {
    if let [a, b, ..] = numbers(n).as_slice() {
        (a != b).then_some(a < b)
    } else {
        let at = |ws: &[&str]| words(n).position(|x| ws.contains(&x));
        at(&DARK).zip(at(&BRIGHT)).map(|(d, b)| d < b)
    }
}

/// What `only_dims` reads of one range.
struct Facts {
    dark: bool,
    dim: bool,
    open: bool,
    /// `Some(true)` rises, `Some(false)` falls, by its numbers or its dark and bright words.
    up: Option<bool>,
}

/// LIB-48: the ranges run from dark at 0 up to full at the top, or there are none.
// ponytail: names only; a range this cannot place keeps the channel as it is (the safe side).
pub fn only_dims(ranges: &[Slot]) -> bool {
    if ranges.is_empty() {
        return true;
    }
    if fog(ranges) || ranges.iter().any(|s| s.r#macro.is_some()) {
        return false;
    }
    let mut rs: Vec<&Slot> = ranges.iter().collect();
    rs.sort_by_key(|s| s.from);
    let (Some(first), Some(last)) = (rs.first(), rs.last()) else {
        return false;
    };
    if first.from != 0 || last.to != 255 {
        return false;
    }
    let mut facts = Vec::new();
    for s in &rs {
        let r = range(ranges, s, true);
        let n = s.name.to_lowercase();
        // "Dimmer & Strobe" over one range says not where it strobes.
        if r == Range::Strobe || r == Range::Dim && n.contains("strob") {
            return false;
        }
        let w = |x: &str| words(&n).any(|y| y == x);
        let full_dim = n.starts_with("full dim");
        let open = r == Range::Open
            && !full_dim
            && (w("open")
                || w("full")
                || w("on")
                || numbers(&n) == [100]
                || n.starts_with("no dim"));
        let dark = r == Range::Closed
            || full_dim
            || w("off")
            || w("black")
            || n.starts_with("no function")
            || n.starts_with("no effect");
        let dim = !dark && !open && (r == Range::Dim || words(&n).any(|x| x.starts_with("dim")));
        let up = if dark || open { None } else { rises(&n) };
        facts.push(Facts {
            dark,
            dim,
            open,
            up,
        });
    }
    // The numbers of the Martin Roboscan 518 count the dimming: "Full dimming" ... "No dimming".
    let counts_dimming = first.name.to_lowercase().starts_with("full dim")
        && last.name.to_lowercase().starts_with("no dim");
    if facts.iter().any(|f| f.up == Some(false)) && !counts_dimming {
        return false;
    }
    let (Some(f0), Some(fl)) = (facts.first(), facts.last()) else {
        return false;
    };
    if facts.len() == 1 {
        return f0.dim;
    }
    let mut opened = false;
    for f in &facts {
        if opened && f.dim {
            return false;
        }
        opened |= f.open;
    }
    (f0.dark || f0.dim)
        && !facts.iter().skip(1).any(|f| f.dark)
        && facts.iter().filter(|f| f.up == Some(true)).count() <= 1
        && (fl.dim || fl.up == Some(true) || fl.open)
}

/// LIB-49, ENG-27: what a range of a split channel's partner is to the Dimmer beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Closed: the lamp is dark.
    Dark,
    /// Dimming: the Dimmer's own range.
    Dim,
    /// Open: the lamp is lit, nothing else says what it does.
    Open,
    /// A strobe, a reset, a programme, a lamp command, or a name nothing recognises: the byte
    /// itself is wanted, and the lamp cannot dim it.
    Other,
}

/// What a slot of the partner is, from its name (one copy for the importers, the engine, the
/// daemon and CMDMXVIZ).
pub fn part(slots: &[Slot], s: &Slot) -> Part {
    let n = s.name.to_lowercase();
    let word = |x: &str| words(&n).any(|y| y == x);
    let r = range(slots, s, true);
    if s.r#macro.is_some() || r == Range::Strobe {
        return Part::Other;
    }
    if r == Range::Dim {
        return Part::Dim; // "Dimmer intensity, lamp on" dims
    }
    let other = [
        "sound", "music", "audio", "auto", "program", "trigger", "macro",
    ];
    if word("lamp") || word("reset") || other.iter().any(|w| n.contains(w)) {
        return Part::Other;
    }
    let says_open = [
        "open", "opened", "full", "on", "off", "none", "nothing", "normal", "neutral", "static",
        "light",
    ]
    .iter()
    .any(|w| word(w));
    match r {
        Range::Closed => Part::Dark,
        _ if n.trim().is_empty() || says_open || n.starts_with("no ") || numbers(&n) == [100] => {
            Part::Open
        }
        _ => Part::Other,
    }
}

/// ENG-27: `byte` lies in a slot the partner passes on.
pub fn passes(slots: &[Slot], byte: u8) -> bool {
    (slots.iter()).any(|s| s.from <= byte && byte <= s.to && part(slots, s) == Part::Other)
}

/// LIB-49: the range of a channel with exactly one dimming slot, read from the slots: `from` is
/// the dim end (the slot's high end when its name runs down); `dark` the first byte of the first
/// dark slot, else the slot just below a rising dimming slot that says nothing happens there,
/// else `from`.
pub fn dim_range(slots: &[Slot]) -> Option<DimRange> {
    let mut dims = slots.iter().filter(|s| part(slots, s) == Part::Dim);
    let d = dims.next()?;
    if dims.next().is_some() {
        return None;
    }
    let up = rises(&d.name.to_lowercase()).unwrap_or(true);
    let (from, to) = if up { (d.from, d.to) } else { (d.to, d.from) };
    let nothing = |s: &Slot| {
        let n = s.name.to_lowercase();
        n.starts_with("no function")
            || n.starts_with("no effect")
            || words(&n).any(|w| ["nothing", "none", "off", "black"].contains(&w))
    };
    let dark = (slots.iter().filter(|s| part(slots, s) == Part::Dark))
        .map(|s| s.from)
        .min()
        .or_else(|| {
            let below = slots.iter().find(|s| s.to.checked_add(1) == Some(d.from));
            below.filter(|s| up && nothing(s)).map(|s| s.from)
        })
        .unwrap_or(from);
    Some(DimRange { dark, from, to })
}

/// ENG-27 step 3: the byte (and fine byte) of a dimmer at `level` inside its range; the coarse
/// byte rounds, or with a fine byte is the floor and the fine byte the fraction.
pub fn dim_byte(r: DimRange, level: f32, sixteen: bool) -> (u8, Option<u8>) {
    let at = f32::from(r.from) + (f32::from(r.to) - f32::from(r.from)) * level.clamp(0.0, 1.0);
    if sixteen {
        let coarse = at.floor();
        (
            coarse as u8,
            Some(((at - coarse) * 256.0).round().min(255.0) as u8),
        )
    } else {
        (at.round() as u8, None)
    }
}

/// ENG-27: the byte of a split channel. `passes` is the partner's own byte when it lies in a slot
/// the partner passes on. Dimmer 0 is `dark`, then the partner's byte, then the dimming range.
pub fn split_bytes(r: DimRange, level: f32, passes: Option<u8>, sixteen: bool) -> (u8, Option<u8>) {
    let fine = sixteen.then_some(0);
    match passes {
        _ if level <= 0.0 => (r.dark, fine),
        Some(b) => (b, fine),
        None => dim_byte(r, level, sixteen),
    }
}

/// VIS-16: the Dimmer's level 0..=1 a channel's `byte` stands for. `slots` are the partner's (none
/// for a lone Dimmer that runs down). A byte inside the dimming range other than `dark` is its
/// place in it; a dark slot, or the slot `dark` lies in, is 0; anything else is full.
pub fn split_level(r: DimRange, slots: &[Slot], byte: u8) -> f32 {
    if byte == r.dark {
        return 0.0;
    }
    let (lo, hi) = (r.from.min(r.to), r.from.max(r.to));
    if (lo..=hi).contains(&byte) {
        return if r.from == r.to {
            1.0
        } else {
            ((f32::from(byte) - f32::from(r.from)) / (f32::from(r.to) - f32::from(r.from)))
                .clamp(0.0, 1.0)
        };
    }
    let slot = slots.iter().find(|s| s.from <= byte && byte <= s.to);
    let dark_slot = slots.iter().find(|s| s.from <= r.dark && r.dark <= s.to);
    let dark = slot.is_some_and(|s| part(slots, s) == Part::Dark || Some(s) == dark_slot);
    if dark {
        0.0
    } else {
        1.0
    }
}
