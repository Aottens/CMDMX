//! LIB-47..LIB-50: the channel that dims becomes the Dimmer, in the mode and in each cell; a
//! channel that dims and does more is split in two (LIB-49), a lone shutter gets a Dimmer that
//! opens it (LIB-50). One pass over a finished mode, for both importers.

use std::collections::BTreeMap;

use super::qlcplus::ImportReport;
use crate::attribute::{AttributeDef, AttributeGroup, AttributeKind, DimRange};
use crate::intensity::{dim_range, fog, only_dims, part, passes, words, Name, Part};
use crate::profile::{Mode, Slot, DIMMER};

/// What a scope knows of the mode around it.
struct Ctx<'a> {
    mode: &'a str,
    label: String,
    virt: bool,
    /// The mode or a cell mixes colour: LIB-50 leaves it alone.
    colour: bool,
    /// Some cell has a dimmer (or a dimmer's name): LIB-50 leaves the mode alone.
    cells_dim: bool,
    /// A cell's scope only: the mode's own attributes have an HTP Dimmer, so no cell splits.
    own_dimmer: bool,
}

/// A name or kind that dims: an HTP attribute of group I, or one with a dimmer word.
fn dimmerish(a: &AttributeDef) -> bool {
    a.group == AttributeGroup::I
        && (a.kind == AttributeKind::Htp || Name::of(a, true).is_some_and(|n| n.dimmer))
}

/// `skip`: 1-based channels that must not become a Dimmer though their slots do not say why, with
/// the slots a lone capability says (LIB-18 gives such a channel none); empty for just skip.
pub(super) fn settle(mode: &mut Mode, skip: &BTreeMap<u16, Vec<Slot>>, rep: &mut ImportReport) {
    let virt = mode.virtual_dimmer;
    let name = mode.name.clone();
    let atts = || (mode.attributes.iter()).chain(mode.cells.iter().flat_map(|c| &c.attributes));
    let colour = mode.has_colour() || atts().any(|a| a.emitter);
    let cells_dim = mode.cells.iter().flat_map(|c| &c.attributes).any(dimmerish);
    let cx = |label: String, own_dimmer| Ctx {
        mode: &name,
        label,
        virt,
        colour,
        cells_dim,
        own_dimmer,
    };
    scope(
        &mut mode.attributes,
        false,
        &cx(String::new(), false),
        skip,
        rep,
    );
    let own = (mode.attributes.iter()).any(|a| a.name == DIMMER && a.kind == AttributeKind::Htp);
    for (n, c) in mode.cells.iter_mut().enumerate() {
        let label = format!("cell {}: ", n + 1);
        scope(&mut c.attributes, true, &cx(label, own), skip, rep);
    }
    if virt {
        let has = |atts: &[AttributeDef]| atts.iter().any(|a| a.name == DIMMER);
        let mixes =
            |c: &Option<_>, atts: &[AttributeDef]| c.is_some() || atts.iter().any(|a| a.emitter);
        let lacks = mode
            .cells
            .iter()
            .any(|c| mixes(&c.colour, &c.attributes) && !has(&c.attributes));
        let outside = mixes(&mode.colour, &mode.attributes);
        mode.virtual_dimmer = !has(&mode.attributes) && (outside || lacks);
    }
    white_dimmer(mode);
}

/// LIB-08: a lamp with only emitters: nothing in it dims, and no colour sits on another channel.
pub(crate) fn only_emitters(mode: &Mode) -> bool {
    let atts = || (mode.attributes.iter()).chain(mode.cells.iter().flat_map(|c| &c.attributes));
    // A channel with a dimmer's name; a curve or a mode of the dimmer is none.
    let dims = |a: &AttributeDef| {
        a.group == AttributeGroup::I
            && !a.emitter
            && (a.kind == AttributeKind::Htp
                || Name::of(a, true).is_some_and(|n| n.dimmer)
                    && !words(&a.name.to_lowercase())
                        .any(|w| ["curve", "curves", "mode"].contains(&w)))
    };
    if !atts().any(|a| a.emitter) || atts().any(dims) {
        return false;
    }
    // Blue without red and green: the rest of the colour sits on a channel no Dimmer scales.
    let holds =
        |c: &str| atts().any(|a| a.emitter && words(&a.name.to_lowercase()).any(|w| w == c));
    let of_colour = ["red", "green", "blue"].iter().filter(|c| holds(c)).count();
    of_colour == 0 || of_colour == 3
}

/// LIB-08: such a lamp gets a virtual Dimmer, and its white emitters (without one: all) are what
/// the Dimmer, Locate and Highlight light.
pub(super) fn white_dimmer(mode: &mut Mode) {
    if mode.has_colour() || mode.virtual_dimmer || !only_emitters(mode) {
        return;
    }
    let atts = || (mode.attributes.iter()).chain(mode.cells.iter().flat_map(|c| &c.attributes));
    let white = |a: &AttributeDef| words(&a.name.to_lowercase()).any(|w| w == "white");
    let any = atts().any(|a| a.emitter && white(a));
    mode.virtual_dimmer = true;
    let cells = mode.cells.iter_mut().flat_map(|c| &mut c.attributes);
    for a in (mode.attributes.iter_mut())
        .chain(cells)
        .filter(|a| a.emitter)
    {
        let level = if !any || white(a) { 1.0 } else { 0.0 };
        // A value above 0 of the file stays.
        let or = |v: Option<f32>| v.filter(|v| *v > 0.0).or(Some(level));
        if a.default <= 0.0 {
            a.default = level;
        }
        (a.locate, a.highlight) = (or(a.locate), or(a.highlight));
    }
}

/// LIB-48: the slots of a channel that dims but runs down and has nothing else but dark and open:
/// its range, `from` above `to`. A channel `skip` keeps with no slots of its own is not read.
fn runs_down(a: &AttributeDef, skip: &BTreeMap<u16, Vec<Slot>>) -> Option<DimRange> {
    let slots = match skip.get(&a.channel) {
        Some(v) if v.is_empty() => return None,
        Some(v) => v,
        None => &a.slots,
    };
    let r = dim_range(slots).filter(|r| r.from > r.to)?;
    (slots.iter().all(|s| part(slots, s) != Part::Other)).then_some(r)
}

/// LIB-47: the dimmers of a side: names equal but for one letter, the letters a, b, ... without a
/// gap, two or more, and a dimmer's name without the letter. Their indices; they count as numbered.
fn sides(atts: &[AttributeDef], cell: bool) -> Vec<usize> {
    // Keyed by the name without the letter, and where the letter stood.
    let mut found: BTreeMap<(String, usize), Vec<(String, usize)>> = BTreeMap::new();
    for (k, a) in atts.iter().enumerate() {
        let name = a.name.to_lowercase();
        let all: Vec<&str> = words(&name).collect();
        for (at, letter) in all.iter().enumerate() {
            if letter.len() != 1 || !letter.starts_with(|c: char| c.is_ascii_lowercase()) {
                continue;
            }
            let rest: Vec<&str> = (all.iter().enumerate())
                .filter(|(i, _)| *i != at)
                .map(|(_, w)| *w)
                .collect();
            let mut bare = a.clone();
            bare.name = rest.join(" ");
            let dimmer = Name::of(&bare, cell).is_some_and(|n| n.dimmer && n.ok_dimmer);
            if dimmer && !fog(&a.slots) {
                let key = (bare.name, at);
                found.entry(key).or_default().push((letter.to_string(), k));
            }
        }
    }
    let mut out = Vec::new();
    for mut side in found.into_values() {
        side.sort();
        let run = side
            .iter()
            .zip('a'..='z')
            .all(|((l, _), c)| l.starts_with(c));
        if side.len() > 1 && run {
            out.extend(side.iter().map(|(_, k)| *k));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn scope(
    atts: &mut Vec<AttributeDef>,
    cell: bool,
    cx: &Ctx,
    skip: &BTreeMap<u16, Vec<Slot>>,
    rep: &mut ImportReport,
) {
    let (mode, label, virt) = (cx.mode, cx.label.as_str(), cx.virt);
    if atts
        .iter()
        .any(|a| a.name == DIMMER && a.kind == AttributeKind::Htp)
    {
        return;
    }
    // The dimmer words of a name: (ok as a dimmer, numbered), none for a fog channel.
    let named = |a: &AttributeDef| {
        Name::of(a, cell)
            .filter(|n| n.dimmer && n.ok_dimmer && !fog(&a.slots))
            .map(|n| n.numbered)
    };
    let dims = |a: &AttributeDef| {
        (a.kind == AttributeKind::Htp || only_dims(&a.slots)) && !skip.contains_key(&a.channel)
    };
    let exact = |a: &AttributeDef| a.group == AttributeGroup::I && !a.emitter && a.name == DIMMER;
    let sides = sides(atts, cell);
    let numbered: Vec<usize> = (atts.iter().enumerate())
        .filter(|(k, a)| sides.contains(k) || named(a) == Some(true))
        .map(|(k, _)| k)
        .collect();
    let pick = (atts.iter().position(exact))
        .or_else(|| {
            (atts.iter().enumerate())
                .position(|(k, a)| !sides.contains(&k) && named(a) == Some(false))
        })
        .or(match numbered.as_slice() {
            [k] => Some(*k),
            _ => None,
        });
    let can_split = !(cell && cx.own_dimmer);
    let Some(k) = pick else {
        // Several numbered dimmers keep their names, unless a virtual dimmer already dims the mode.
        if !virt {
            for k in &numbered {
                if let Some(a) = atts.get_mut(*k).filter(|a| dims(a)) {
                    a.kind = AttributeKind::Htp;
                    let line = format!("{label}attribute {} (I, Htp)", a.name);
                    settled(rep, mode, label, a.channel, line);
                }
            }
        }
        // LIB-49: a shutter with a dimming range, the exact name first; LIB-50: one without.
        if numbered.is_empty() && can_split {
            let exact = |a: &AttributeDef| a.name == "Strobe" || a.name == "Shutter";
            let shutter = |a: &AttributeDef| {
                Name::of(a, false).is_some_and(|n| n.shutter && n.ok_shutter && !n.numbered)
            };
            let mut order: Vec<usize> = (atts.iter().enumerate())
                .filter(|(_, a)| shutter(a))
                .map(|(i, _)| i)
                .collect();
            order.sort_by_key(|i| !atts.get(*i).is_some_and(exact));
            if !(order.into_iter()).any(|i| split(atts, i, cx, skip, rep, false)) {
                shutter_only(atts, cell, cx, skip, rep);
            }
        }
        return;
    };
    if (atts.iter().enumerate()).any(|(i, a)| i != k && a.name == DIMMER) {
        return;
    }
    let Some(a) = atts.get(k) else {
        return;
    };
    let down = if dims(a) { None } else { runs_down(a, skip) };
    if !dims(a) && down.is_none() {
        if can_split && !split(atts, k, cx, skip, rep, false) {
            shutter_only(atts, cell, cx, skip, rep);
        }
        return;
    }
    let Some(a) = atts.get_mut(k) else {
        return;
    };
    let old: Vec<String> = words(&a.name.to_lowercase()).map(Into::into).collect();
    (a.name, a.kind) = (DIMMER.into(), AttributeKind::Htp);
    a.range = down;
    let channel = a.channel;
    let has_fine = a.fine_channel.is_some();
    let note = if down.is_some() { ", runs down" } else { "" };
    settled(
        rep,
        mode,
        label,
        channel,
        format!("{label}attribute Dimmer (I, Htp){note}"),
    );
    if has_fine {
        return;
    }
    // Its fine byte: a plain channel named like it, plus "fine".
    let fine = atts.iter().position(|f| {
        let w: Vec<String> = words(&f.name.to_lowercase()).map(Into::into).collect();
        f.group == AttributeGroup::I
            && f.kind == AttributeKind::Ltp
            && !f.emitter
            && f.fine_channel.is_none()
            && w.split_last()
                .is_some_and(|(last, rest)| last == "fine" && rest == old)
    });
    if let Some(f) = fine {
        let f = atts.remove(f);
        if let Some(a) = atts.iter_mut().find(|a| a.channel == channel) {
            a.fine_channel = Some(f.channel);
        }
        settled(
            rep,
            mode,
            label,
            f.channel,
            format!("{label}fine channel of Dimmer"),
        );
    }
}

/// LIB-49, LIB-50: channel `k` (of a mode with no other Dimmer) becomes a Dimmer with `range` and
/// the channel itself, its partner. `false`, with nothing changed, when it cannot be split.
fn split(
    atts: &mut Vec<AttributeDef>,
    k: usize,
    cx: &Ctx,
    skip: &BTreeMap<u16, Vec<Slot>>,
    rep: &mut ImportReport,
    lone_shutter: bool,
) -> bool {
    let Some(a) = atts.get(k) else {
        return false;
    };
    if skip.contains_key(&a.channel)
        || a.fine_channel.is_some()
        || fog(&a.slots)
        || (atts.iter().enumerate()).any(|(i, o)| i != k && o.name == DIMMER)
    {
        return false;
    }
    let slots = &a.slots;
    let first = |p: Part| {
        slots
            .iter()
            .filter(|s| part(slots, s) == p)
            .map(|s| s.from)
            .min()
    };
    let range = if lone_shutter {
        // LIB-50: dark and open and nothing that dims: from equal to, the first open byte.
        let (Some(dark), Some(open)) = (first(Part::Dark), first(Part::Open)) else {
            return false;
        };
        if first(Part::Dim).is_some() {
            return false;
        }
        DimRange {
            dark,
            from: open,
            to: open,
        }
    } else {
        // The dimming slot that names a strobe too does not say where it strobes.
        let strobes =
            |s: &Slot| part(slots, s) == Part::Dim && s.name.to_lowercase().contains("strob");
        match dim_range(slots) {
            Some(r) if !slots.iter().any(strobes) => r,
            _ => return false,
        }
    };
    let channel = a.channel;
    let taken = atts.iter().any(|o| o.name == "Strobe");
    let own = a.name.clone();
    let name = if own == "Shutter" || own == "Strobe" || (taken && own != DIMMER) {
        own
    } else if taken {
        "Strobe 2".to_string()
    } else {
        "Strobe".to_string()
    };
    let Some(a) = atts.get_mut(k) else {
        return false;
    };
    // A lamp nobody told to strobe dims: the default byte never lies in a strobe, a reset, ...
    if passes(&a.slots, (a.default * 255.0).round() as u8) {
        a.default = f32::from(range.from) / 255.0;
    }
    a.name = name.clone();
    let mut dimmer = AttributeDef::new(DIMMER, AttributeGroup::I, AttributeKind::Htp, channel);
    dimmer.range = Some(range);
    atts.insert(k, dimmer);
    let note = if lone_shutter {
        ": opens and closes, does not dim"
    } else {
        ""
    };
    let line = format!(
        "{}attribute Dimmer (I, Htp) and attribute {name} (I, Ltp) on one channel{note}",
        cx.label
    );
    settled(rep, cx.mode, &cx.label, channel, line);
    true
}

/// LIB-50: the first un-numbered shutter of a mode with no other dimmer and no colour mixing that
/// can close and open but not dim.
fn shutter_only(
    atts: &mut Vec<AttributeDef>,
    cell: bool,
    cx: &Ctx,
    skip: &BTreeMap<u16, Vec<Slot>>,
    rep: &mut ImportReport,
) {
    if cell || cx.colour || cx.cells_dim {
        return;
    }
    let shutter = |a: &AttributeDef| {
        Name::of(a, false)
            .is_some_and(|n| n.shutter && !n.numbered && (n.ok_shutter || n.ok_dimmer))
    };
    for k in 0..atts.len() {
        let others = (atts.iter().enumerate()).any(|(i, o)| i != k && dimmerish(o));
        if !others && atts.get(k).is_some_and(shutter) && split(atts, k, cx, skip, rep, true) {
            return;
        }
    }
}

/// The report line of a channel says what it became, and its "has no mapping" warning goes.
fn settled(rep: &mut ImportReport, mode: &str, label: &str, channel: u16, became: String) {
    let Some(l) = (rep.channels.iter_mut()).find(|l| l.mode == mode && l.channel == channel) else {
        return;
    };
    l.became = became;
    let at = format!(
        "mode '{mode}': {label}channel {channel} '{}': ",
        l.source_name
    );
    rep.warnings.retain(|w| !w.starts_with(&at));
}
