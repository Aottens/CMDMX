//! The rule that reads a channel's name and ranges (VIS-16, VIS-20, LIB-47, LIB-48): which channel
//! is a dimmer or a shutter. The importers use it to make the Dimmer; the visualiser's scene, to
//! read the DMX bytes of what the importers left alone.

use crate::attribute::{AttributeDef, AttributeGroup};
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

impl Name {
    /// `None` when the attribute is not of group I or is an emitter. In a `cell`, the part a level
    /// is of ("Group B", "Pixel 1", "Left COB") is a word a dimmer's name may have.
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
        for w in words(&n) {
            let d = w.starts_with("dim")
                || ["intensity", "brightness", "luminance", "lightness", "value"].contains(&w);
            let s = w.starts_with("shut") || w.starts_with("strob");
            let digits = w.chars().all(|c| c.is_ascii_digit());
            let common = [
                "and", "master", "main", "total", "global", "virtual", "led", "reset", "stop",
                "stopper",
            ]
            .contains(&w);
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
            r.ok_shutter &= known || extra;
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
    } else if has(&["clos", "blackout", "black-out", "black out"]) {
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
        let up = if dark || open {
            None
        } else if let [a, b, ..] = numbers(&n).as_slice() {
            (a != b).then_some(a < b)
        } else {
            let at = |ws: &[&str]| words(&n).position(|x| ws.contains(&x));
            at(&DARK).zip(at(&BRIGHT)).map(|(d, b)| d < b)
        };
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
