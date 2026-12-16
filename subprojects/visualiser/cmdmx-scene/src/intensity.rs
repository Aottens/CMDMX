//! VIS-16 / VIS-20: a fixture's dimmer and shutter by their names, as QLC+ profiles spell them.

use crate::head::{byte, find, value, Shutter};
use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use cmdmx_core::profile::Slot;

/// What a name says: a dimmer word, a shutter word, a number, and whether every other word is one
/// a dimmer's (`ok_dimmer`) or a shutter's (`ok_shutter`) name may have.
struct Name {
    dimmer: bool,
    shutter: bool,
    numbered: bool,
    ok_dimmer: bool,
    ok_shutter: bool,
}

fn words(n: &str) -> impl Iterator<Item = &str> {
    n.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

impl Name {
    /// `None` when the attribute is not of group I or is an emitter. In a `cell`, the part a level
    /// is of ("Group B", "Pixel 1", "Left COB") is a word a dimmer's name may have.
    fn of(a: &AttributeDef, cell: bool) -> Option<Name> {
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
            r.numbered |= digits;
            r.ok_dimmer &= known || part;
            r.ok_shutter &= known || extra;
        }
        Some(r)
    }
}

#[derive(PartialEq)]
enum Range {
    Open,
    Closed,
    Strobe,
    Dim,
}

/// The numbers a slot name gives, in order.
fn numbers(n: &str) -> Vec<u32> {
    (n.split(|c: char| !c.is_ascii_digit()))
        .filter_map(|w| w.parse().ok())
        .collect()
}

/// Words that say a range is the strobe itself.
const STROBE: [&str; 7] = ["slow", "fast", "speed", "freq", "hz", "random", "puls"];

/// What a slot is, from its name; `dimmer` when its channel has a dimmer word.
// ponytail: this reads slot names; GDTF bodies (V4) bring real shutter values as the upgrade.
fn range(a: &AttributeDef, s: &Slot, dimmer: bool) -> Range {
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
        if a.slots.iter().any(lit) {
            Range::Closed
        } else {
            Range::Open
        }
    } else {
        Range::Open
    }
}

/// 0 at the start of the slot's range, 1 at its end.
fn place(s: &Slot, b: u8) -> f32 {
    let span = f32::from(s.to - s.from);
    if span == 0.0 {
        0.0
    } else {
        f32::from(b.saturating_sub(s.from)) / span
    }
}

fn slot_at(a: &AttributeDef, b: u8) -> Option<&Slot> {
    a.slots.iter().find(|s| (s.from..=s.to).contains(&b))
}

fn has_strobe(a: &AttributeDef, dimmer: bool) -> bool {
    a.slots.iter().any(|s| range(a, s, dimmer) == Range::Strobe)
}

/// The level of a dimmer found by rule: its strobe range, when it has one, is not dimmed.
fn level(dmx: &[u8], base: usize, a: &AttributeDef) -> f32 {
    if !has_strobe(a, true) {
        return value(dmx, base, a);
    }
    let b = byte(dmx, base, a.channel);
    let Some(s) = slot_at(a, b) else { return 1.0 };
    match range(a, s, true) {
        Range::Closed => 0.0,
        Range::Dim => {
            let n = numbers(&s.name.to_lowercase());
            let k = place(s, b);
            if n.first() > n.last() {
                1.0 - k
            } else {
                k
            }
        }
        Range::Strobe | Range::Open => 1.0,
    }
}

fn fog(a: &AttributeDef) -> bool {
    a.slots
        .iter()
        .any(|s| s.name.to_lowercase().contains("fog"))
}

/// The channel named exactly "Strobe", else "Shutter".
fn exact_shutter(atts: &[AttributeDef]) -> Option<&AttributeDef> {
    find(atts, "Strobe").or_else(|| find(atts, "Shutter"))
}

/// VIS-16 / FIX-101 / FIX-107 / FIX-110: the intensity of the fixture, or of a `cell`: "Dimmer",
/// else the first un-numbered dimmer name, else the brightest of its HTP channels and numbered
/// dimmer names, else the exact "Strobe" or "Shutter" when it has a dimming range. A virtual
/// dimmer has none.
pub(crate) fn dimmer(
    dmx: &[u8],
    base: usize,
    atts: &[AttributeDef],
    virtual_dimmer: bool,
    cell: bool,
) -> Option<f32> {
    if let Some(a) = find(atts, "Dimmer") {
        return Some(value(dmx, base, a));
    }
    if virtual_dimmer {
        return None;
    }
    let mut best: Option<f32> = None;
    for a in atts {
        let Some(n) = Name::of(a, cell) else { continue };
        let named = n.dimmer && n.ok_dimmer;
        // An HTP channel is a dimmer whatever its name, unless the name is a shutter's.
        let htp = a.kind == AttributeKind::Htp && (n.dimmer || !n.shutter);
        if !(named || htp) || fog(a) {
            continue;
        }
        if named && !n.numbered {
            return Some(level(dmx, base, a));
        }
        let l = level(dmx, base, a);
        best = Some(best.map_or(l, |b| b.max(l)));
    }
    best.or_else(|| {
        let a = exact_shutter(atts)?;
        let dims = a.slots.iter().any(|s| range(a, s, true) == Range::Dim);
        dims.then(|| level(dmx, base, a))
    })
}

/// VIS-20 / FIX-101 / FIX-106: the shutter: "Strobe", else "Shutter", else the first un-numbered
/// shutter name, else one with a dimmer word and a strobe range, else the only numbered one. All
/// read their ranges by slot name; one without slots is open at 0 and strobes 1 to 20 Hz above.
pub(crate) fn shutter(dmx: &[u8], base: usize, atts: &[AttributeDef]) -> Option<Shutter> {
    let exact = exact_shutter(atts).map(|a| (a, false));
    let (mut plain, mut both, mut one, mut numbered) = (None, None, None, 0);
    for a in atts.iter().filter(|_| exact.is_none()) {
        let Some(n) = Name::of(a, false) else {
            continue;
        };
        if !(n.shutter && n.ok_shutter) {
            continue;
        }
        let strobe = n.dimmer && has_strobe(a, true);
        if !n.numbered {
            if !n.dimmer {
                plain.get_or_insert((a, false));
            } else if strobe {
                both.get_or_insert((a, true));
            }
        } else if !n.dimmer || strobe {
            numbered += 1;
            one = Some((a, n.dimmer));
        }
    }
    let (a, dimmer) = exact
        .or(plain)
        .or(both)
        .or(if numbered == 1 { one } else { None })?;
    let b = byte(dmx, base, a.channel);
    if a.slots.is_empty() {
        return Some(if b == 0 {
            Shutter::Open
        } else {
            Shutter::Strobe(1.0 + 19.0 * (f32::from(b - 1) / 254.0))
        });
    }
    let Some(s) = slot_at(a, b) else {
        return Some(Shutter::Open);
    };
    Some(match range(a, s, dimmer) {
        Range::Closed => Shutter::Closed,
        // A channel whose every range flashes by its name rests in the first (a lone one at 0).
        Range::Strobe
            if s.from == 0
                && (a.slots.len() > 1 || b == 0)
                && a.slots.iter().all(|s| range(a, s, dimmer) == Range::Strobe) =>
        {
            Shutter::Open
        }
        Range::Strobe => Shutter::Strobe(1.0 + 19.0 * place(s, b)),
        Range::Dim | Range::Open => Shutter::Open,
    })
}
