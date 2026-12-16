//! LIB-47, LIB-48: the channel that dims becomes the Dimmer, in the mode and in each cell. One
//! pass over a finished mode, for both importers.

use std::collections::BTreeSet;

use super::qlcplus::ImportReport;
use crate::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use crate::intensity::{fog, only_dims, words, Name};
use crate::profile::{Mode, DIMMER};

/// `skip`: 1-based channels that must not become a Dimmer though their slots do not say why.
pub(super) fn settle(mode: &mut Mode, skip: &BTreeSet<u16>, rep: &mut ImportReport) {
    let virt = mode.virtual_dimmer;
    let name = mode.name.clone();
    let mut go = |atts: &mut Vec<AttributeDef>, cell: bool, label: &str| {
        scope(atts, cell, (&name, label, virt), skip, rep);
    };
    go(&mut mode.attributes, false, "");
    for (n, c) in mode.cells.iter_mut().enumerate() {
        go(&mut c.attributes, true, &format!("cell {}: ", n + 1));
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
}

fn scope(
    atts: &mut Vec<AttributeDef>,
    cell: bool,
    (mode, label, virt): (&str, &str, bool),
    skip: &BTreeSet<u16>,
    rep: &mut ImportReport,
) {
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
        (a.kind == AttributeKind::Htp || only_dims(&a.slots)) && !skip.contains(&a.channel)
    };
    let exact = |a: &AttributeDef| a.group == AttributeGroup::I && !a.emitter && a.name == DIMMER;
    let numbered: Vec<usize> = (atts.iter().enumerate())
        .filter(|(_, a)| named(a) == Some(true))
        .map(|(k, _)| k)
        .collect();
    let pick = (atts.iter().position(exact))
        .or_else(|| atts.iter().position(|a| named(a) == Some(false)))
        .or(match numbered.as_slice() {
            [k] => Some(*k),
            _ => None,
        });
    let Some(k) = pick else {
        // Several numbered dimmers keep their names, unless a virtual dimmer already dims the mode.
        if virt {
            return;
        }
        for k in numbered {
            if let Some(a) = atts.get_mut(k).filter(|a| dims(a)) {
                a.kind = AttributeKind::Htp;
                let line = format!("{label}attribute {} (I, Htp)", a.name);
                settled(rep, mode, label, a.channel, line);
            }
        }
        return;
    };
    if (atts.iter().enumerate()).any(|(i, a)| i != k && a.name == DIMMER) {
        return;
    }
    let Some(a) = atts.get_mut(k).filter(|a| dims(a)) else {
        return;
    };
    let old: Vec<String> = words(&a.name.to_lowercase()).map(Into::into).collect();
    (a.name, a.kind) = (DIMMER.into(), AttributeKind::Htp);
    let channel = a.channel;
    let has_fine = a.fine_channel.is_some();
    settled(
        rep,
        mode,
        label,
        channel,
        format!("{label}attribute Dimmer (I, Htp)"),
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
