//! VIS-22: Art-Net and sACN packets as DMX lines. Pure: time comes in as a parameter (seconds).

use std::collections::BTreeMap;

/// E1.31's loss timeout: a source silent for longer gives its priority up (OUT-07).
const SACN_LOSS: f64 = 2.5;
/// How long a line is silent before the status line names it.
const SILENT: f64 = 5.0;

#[derive(Default)]
struct Line {
    /// When a frame was last taken.
    seen: f64,
    /// The sACN priority held and when it was last seen.
    sacn: Option<(u8, f64)>,
}

/// The lines heard so far, for the priority rule and the silence report.
pub struct Network {
    t0: f64,
    lines: BTreeMap<u16, Line>,
}

impl Network {
    pub fn new(t0: f64) -> Network {
        Network {
            t0,
            lines: BTreeMap::new(),
        }
    }

    /// A packet at time `t`: the line and its DMX (without start code) when it is ArtDmx or an
    /// sACN data packet that wins its line; anything else is `None`.
    pub fn take<'a>(&mut self, packet: &'a [u8], t: f64) -> Option<(u16, &'a [u8])> {
        if let Some((port_address, data)) = art_dmx(packet) {
            let line = port_address + 1;
            self.lines.entry(line).or_default().seen = t;
            return Some((line, data));
        }
        let (line, priority, data) = e131(packet)?;
        let l = self.lines.entry(line).or_default();
        if l.sacn
            .is_some_and(|(p, last)| priority < p && t - last <= SACN_LOSS)
        {
            return None;
        }
        l.sacn = Some((priority, t));
        l.seen = t;
        Some((line, data))
    }

    /// "line n: no data for s s" for each of `lines` silent for 5 s or more, in the order given.
    pub fn silent(&self, lines: impl IntoIterator<Item = u16>, t: f64) -> Vec<String> {
        lines
            .into_iter()
            .filter_map(|n| {
                let since = t - self.lines.get(&n).map_or(self.t0, |l| l.seen);
                (since >= SILENT).then(|| format!("line {n}: no data for {} s", since as u64))
            })
            .collect()
    }
}

/// ArtDmx (OpCode 0x5000): the 15-bit port-address and the data.
fn art_dmx(p: &[u8]) -> Option<(u16, &[u8])> {
    if p.get(..8)? != b"Art-Net\0" || p.get(8..10)? != 0x5000u16.to_le_bytes() {
        return None;
    }
    let port_address = u16::from_le_bytes([*p.get(14)?, *p.get(15)? & 0x7F]);
    let len = usize::from(u16::from_be_bytes([*p.get(16)?, *p.get(17)?]));
    Some((port_address, p.get(18..18 + len)?))
}

/// E1.31 data with start code 0: universe, priority and the slots.
fn e131(p: &[u8]) -> Option<(u16, u8, &[u8])> {
    let be32 = |at: usize| Some(u32::from_be_bytes(p.get(at..at + 4)?.try_into().ok()?));
    if p.get(4..16)? != b"ASC-E1.17\0\0\0"
        || be32(18)? != 4
        || be32(40)? != 2
        || *p.get(117)? != 2
        || *p.get(125)? != 0
    {
        return None;
    }
    let universe = u16::from_be_bytes([*p.get(113)?, *p.get(114)?]);
    let count = usize::from(u16::from_be_bytes([*p.get(123)?, *p.get(124)?]));
    let data = p.get(126..125 + count)?;
    Some((universe, *p.get(108)?, data))
}
