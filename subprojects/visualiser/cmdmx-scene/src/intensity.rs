//! VIS-16 / VIS-20: a fixture's dimmer and shutter by their names, as QLC+ profiles spell them.

use crate::head::{byte, find, value, Shutter};
use cmdmx_core::attribute::{AttributeDef, AttributeKind};
use cmdmx_core::intensity::{fog, has_strobe, numbers, range, split_level, words, Name, Range};
use cmdmx_core::profile::Slot;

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

/// The level of a dimmer found by rule: its strobe range, when it has one, is not dimmed.
fn level(dmx: &[u8], base: usize, a: &AttributeDef) -> f32 {
    if !has_strobe(&a.slots, true) {
        return value(dmx, base, a);
    }
    let b = byte(dmx, base, a.channel);
    let Some(s) = slot_at(a, b) else { return 1.0 };
    match range(&a.slots, s, true) {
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
        // LIB-49: a Dimmer with a range is read from the byte, with its partner's slots beside it.
        if let Some(r) = a.range {
            let slots = atts
                .iter()
                .find(|p| a.pairs_with(p))
                .map_or(&[][..], |p| &p.slots[..]);
            return Some(split_level(r, slots, byte(dmx, base, a.channel)));
        }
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
        if !(named || htp) || fog(&a.slots) {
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
        let dims = a
            .slots
            .iter()
            .any(|s| range(&a.slots, s, true) == Range::Dim);
        dims.then(|| level(dmx, base, a))
    })
}

/// FIX-114: a cell's shutter name, with the words another of its channels (one without a shutter
/// word) carries too, as a name `Name::of` may now find fine.
fn shared(a: &AttributeDef, atts: &[AttributeDef], n: Name) -> Name {
    let name = a.name.to_lowercase();
    let theirs: Vec<String> = atts
        .iter()
        .filter(|o| !std::ptr::eq(*o, a))
        .map(|o| o.name.to_lowercase())
        .filter(|o| !words(o).any(|w| w.starts_with("shut") || w.starts_with("strob")))
        .collect();
    let kept: Vec<&str> = words(&name)
        .filter(|w| !theirs.iter().any(|t| words(t).any(|x| x == *w)))
        .collect();
    let mut c = a.clone();
    c.name = kept.join(" ");
    let ok = Name::of(&c, true).is_some_and(|m| m.ok_shutter);
    Name {
        ok_shutter: ok,
        ..n
    }
}

/// VIS-20 / FIX-101 / FIX-106 / FIX-114: the shutter: "Strobe", else "Shutter", else the first
/// un-numbered shutter name (in a cell it may name its part), else one with a dimmer word and a
/// strobe range, else the only numbered one. All read their ranges by slot name; one without slots
/// is open at 0 and strobes 1 to 20 Hz above.
pub(crate) fn shutter(
    dmx: &[u8],
    base: usize,
    atts: &[AttributeDef],
    cell: bool,
) -> Option<Shutter> {
    let exact = exact_shutter(atts).map(|a| (a, false));
    let (mut plain, mut both, mut one, mut numbered) = (None, None, None, 0);
    for a in atts.iter().filter(|_| exact.is_none()) {
        let Some(mut n) = Name::of(a, cell) else {
            continue;
        };
        if cell && n.shutter && !n.ok_shutter {
            n = shared(a, atts, n);
        }
        if !(n.shutter && n.ok_shutter) {
            continue;
        }
        let strobe = n.dimmer && has_strobe(&a.slots, true);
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
    Some(match range(&a.slots, s, dimmer) {
        Range::Closed => Shutter::Closed,
        // A channel whose every range flashes by its name rests in the first (a lone one at 0).
        Range::Strobe
            if s.from == 0
                && (a.slots.len() > 1 || b == 0)
                && a.slots
                    .iter()
                    .all(|s| range(&a.slots, s, dimmer) == Range::Strobe) =>
        {
            Shutter::Open
        }
        Range::Strobe => Shutter::Strobe(1.0 + 19.0 * place(s, b)),
        Range::Dim | Range::Open => Shutter::Open,
    })
}
