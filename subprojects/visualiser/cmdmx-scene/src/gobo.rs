//! VIS-97, VIS-98 (the stand-ins): which gobo is in and what it does, and the twelve pictures we
//! draw ourselves. Pure; time comes in as a parameter.

use crate::head::{byte, level};
use cmdmx_core::attribute::{AttributeDef, AttributeGroup};
use cmdmx_core::profile::{Mode, Slot};
use serde::Serialize;
use std::f32::consts::{PI, TAU};

// VIS-97: the words a slot's name is read by; a word is one edit here.
const SHAKE_WORDS: [&str; 3] = ["shake", "shaking", "bounce"];
const STOP_WORDS: [&str; 4] = ["stop", "no rotation", "no spin", "rotation off"];
const RUN_WORDS: [&str; 7] = [
    "rotate",
    "rotation",
    "spin",
    "scroll",
    "cw",
    "ccw",
    "clockwise",
];
const BACK_WORDS: [&str; 7] = [
    "ccw", "counter", "anti", "reverse", "backward", "opposite", "negative",
];
const OPEN_WORDS: [&str; 3] = ["open", "no gobo", "no function"];
/// VIS-97: words that mean open only as a whole word ("nonet" is not "none").
const OPEN_WHOLE_WORDS: [&str; 2] = ["none", "empty"];

/// VIS-97: a turn or a running wheel, degrees a second, slow to fast over a slot's range.
pub const TURN_SLOW: f32 = 5.0;
pub const TURN_FAST: f32 = 180.0;
/// VIS-97: a shake, times a second, and how far it swings to each side (degrees).
pub const SHAKE_SLOW: f32 = 1.0;
pub const SHAKE_FAST: f32 = 5.0;
pub const SHAKE_DEGREES: f64 = 5.0;

/// VIS-98: a picture's side in texels, and how much smaller the gobo's circle is than the picture.
pub const GOBO_TEXELS: usize = 256;
pub const GOBO_MARGIN: f32 = 1.2;

/// VIS-98: the names of the stand-ins, in the order of `stand_in`.
pub const STAND_INS: [&str; 12] = [
    "dots",
    "large dots",
    "ring",
    "bars",
    "triangle",
    "star",
    "cross",
    "rays",
    "spiral",
    "leaves",
    "squares",
    "tunnel",
];

/// VIS-97: what a slot does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotDoes {
    Open,
    Gobo { number: Option<u32>, shake: bool },
    Run { back: bool },
}

fn leading_number(s: &str) -> Option<u32> {
    let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    d.parse().ok()
}

fn first_number(s: &str) -> Option<u32> {
    leading_number(s.get(s.find(|c: char| c.is_ascii_digit())?..)?)
}

/// The number that follows `word`, with only spaces or punctuation between.
fn number_after(s: &str, word: &str) -> Option<u32> {
    let mut from = 0;
    while let Some(p) = s.get(from..)?.find(word) {
        from += p + word.len();
        let rest = s
            .get(from..)?
            .trim_start_matches(|c: char| !c.is_alphanumeric());
        if let Some(n) = leading_number(rest) {
            return Some(n);
        }
    }
    None
}

/// VIS-97: what the slot called `name` does; `picture` is whether the profile gives it one.
pub fn slot_does(name: &str, picture: bool) -> SlotDoes {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let shake = has(&SHAKE_WORDS);
    let own = number_after(&n, "gobo");
    if let (true, Some(number)) = (shake, own.or_else(|| first_number(&n))) {
        return SlotDoes::Gobo {
            number: Some(number),
            shake,
        };
    }
    if own.is_some() {
        return SlotDoes::Gobo {
            number: own,
            shake: false,
        };
    }
    if has(&STOP_WORDS) {
        SlotDoes::Open
    } else if has(&RUN_WORDS) {
        SlotDoes::Run {
            back: has(&BACK_WORDS),
        }
    } else if has(&OPEN_WORDS)
        || n.split(|c: char| !c.is_alphanumeric())
            .any(|w| OPEN_WHOLE_WORDS.contains(&w))
        || !picture
    {
        SlotDoes::Open
    } else {
        SlotDoes::Gobo {
            number: None,
            shake,
        }
    }
}

/// VIS-97: one gobo that is in: where, and how it moves. Turns are degrees a second (below 0
/// backwards), `index` degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Gobo {
    /// The gobo channel, 1-based.
    pub channel: u16,
    /// The slot the channel stands in.
    pub slot: usize,
    pub shake: f32,
    pub turn: f32,
    pub run: f32,
    pub index: f32,
}

impl Gobo {
    /// Degrees clockwise as seen from the lamp, 0..360, at time `t`. In f64 and wrapped before
    /// the f32, so it stays exact after a day.
    pub fn angle(&self, t: f64) -> f32 {
        let swing = SHAKE_DEGREES * (f64::from(TAU) * (f64::from(self.shake) * t).fract()).sin();
        (f64::from(self.index) + f64::from(self.turn) * t + swing).rem_euclid(360.0) as f32
    }
}

/// The wheel's slots that are a still gobo: the ones its running wheel brings by.
pub(crate) fn still_gobos(slots: &[Slot]) -> impl Iterator<Item = usize> + '_ {
    (slots.iter().enumerate())
        .filter(|(_, s)| {
            let d = slot_does(&s.name, s.picture.is_some());
            matches!(d, SlotDoes::Gobo { shake: false, .. })
        })
        .map(|(i, _)| i)
}

/// VIS-97: the slot whose gobo is in the light at `t`: the one it stands in, or for a running
/// wheel the one that has come by (n gobos, 360/n degrees apart, the first at t = 0).
pub fn gobo_slot(slots: &[Slot], g: &Gobo, t: f64) -> Option<usize> {
    if g.run == 0.0 {
        return Some(g.slot);
    }
    let n = still_gobos(slots).count();
    let passed = (f64::from(g.run) * t * n as f64 / 360.0).floor();
    let k = (passed as i64).rem_euclid(i64::try_from(n).ok()?.max(1));
    still_gobos(slots).nth(usize::try_from(k).ok()?)
}

/// VIS-97: the gobo's number: the one in the name, else its place among the wheel's still gobos.
pub fn gobo_number(slots: &[Slot], i: usize) -> u32 {
    let Some(s) = slots.get(i) else { return 1 };
    if let SlotDoes::Gobo {
        number: Some(n), ..
    } = slot_does(&s.name, s.picture.is_some())
    {
        return n;
    }
    still_gobos(slots).take_while(|&k| k < i).count() as u32 + 1
}

/// A turner: an index or rotation word after "gobo" ("Gobo Wheel 1 Rotation"; not "Rotation Gobo"),
/// capitals ignored, and no gobo picture among its slots. Gives whether it is the index, and its number.
fn turner(a: &AttributeDef) -> Option<(bool, Option<u32>)> {
    let n = a.name.to_lowercase();
    let after = n.get(n.find("gobo")?..)?;
    let turns = after.contains("rotation") || after.contains("rotate");
    let pictures = a.slots.iter().any(|s| s.picture.is_some());
    if pictures || n.contains("fine") || !(turns || after.contains("index")) {
        return None;
    }
    Some((!turns, first_number(&n)))
}

fn gobo_group(a: &AttributeDef) -> bool {
    a.group == AttributeGroup::G && a.name.to_lowercase().contains("gobo")
}

/// VIS-97: the mode's gobo channels, its cells' too: the group G attributes with *gobo* in
/// their name that are not turners.
pub(crate) fn wheels(mode: &Mode) -> Vec<&AttributeDef> {
    all(mode)
        .filter(|a| gobo_group(a) && turner(a).is_none())
        .collect()
}

fn all(mode: &Mode) -> impl Iterator<Item = &AttributeDef> {
    mode.attributes
        .iter()
        .chain(mode.cells.iter().flat_map(|c| &c.attributes))
}

/// How far `b` is over `s`'s range, 0..1 (0 for a range of one value), reversed by "fast … slow".
fn along(s: &Slot, b: u8) -> f32 {
    let span = s.to.saturating_sub(s.from);
    let k = if span == 0 {
        0.0
    } else {
        f32::from(b.saturating_sub(s.from)) / f32::from(span)
    };
    let n = s.name.to_lowercase();
    match (n.find("fast"), n.find("slow")) {
        (Some(f), Some(l)) if f < l => 1.0 - k,
        _ => k,
    }
}

fn speed(slow: f32, fast: f32, k: f32) -> f32 {
    slow + (fast - slow) * k
}

fn slot_at(a: &AttributeDef, b: u8) -> Option<(usize, &Slot)> {
    a.slots
        .iter()
        .enumerate()
        .find(|(_, s)| (s.from..=s.to).contains(&b))
}

/// VIS-97: degrees a second a *Gobo Rotation* turns the gobo.
fn rotation(dmx: &[u8], base: usize, a: &AttributeDef) -> f32 {
    let b = byte(dmx, base, a.channel);
    if a.slots.is_empty() {
        // No slots: still at the middle byte, faster to either side.
        return match b {
            129..=255 => speed(TURN_SLOW, TURN_FAST, f32::from(b - 129) / 126.0),
            0..=126 => -speed(TURN_SLOW, TURN_FAST, f32::from(126 - b) / 126.0),
            _ => 0.0,
        };
    }
    match slot_at(a, b) {
        Some((_, s)) => match slot_does(&s.name, false) {
            SlotDoes::Run { back } => {
                let v = speed(TURN_SLOW, TURN_FAST, along(s, b));
                if back {
                    -v
                } else {
                    v
                }
            }
            _ => 0.0,
        },
        None => 0.0,
    }
}

/// VIS-97: the gobo in the light of a fixture at `base` on `dmx`: of the wheels with a gobo in,
/// the first turning one, else the first.
pub(crate) fn read(mode: &Mode, dmx: &[u8], base: usize) -> Option<Gobo> {
    let turners: Vec<_> = all(mode).filter_map(|a| Some((a, turner(a)?))).collect();
    let mut found: Vec<(Gobo, bool)> = Vec::new();
    for w in wheels(mode) {
        let lower = w.name.to_lowercase();
        let number = first_number(&lower).unwrap_or(1);
        let b = byte(dmx, base, w.channel);
        let Some((slot, s)) = slot_at(w, b) else {
            continue;
        };
        let k = along(s, b);
        let (shake, run) = match slot_does(&s.name, s.picture.is_some()) {
            SlotDoes::Open => continue,
            SlotDoes::Gobo { shake, .. } => (
                if shake {
                    speed(SHAKE_SLOW, SHAKE_FAST, k)
                } else {
                    0.0
                },
                0.0,
            ),
            SlotDoes::Run { back } => {
                if still_gobos(&w.slots).next().is_none() {
                    continue;
                }
                let v = speed(TURN_SLOW, TURN_FAST, k);
                (0.0, if back { -v } else { v })
            }
        };
        // A turner with no number turns every wheel; one with a number only its own.
        let mine = |is_index: bool| {
            (turners.iter()).find(|(_, (i, n))| *i == is_index && n.is_none_or(|n| n == number))
        };
        let index = mine(true).map_or(0.0, |(a, _)| {
            level(dmx, base, a.channel, a.fine_channel) * 360.0
        });
        let turn = mine(false).map_or(0.0, |(a, _)| rotation(dmx, base, a));
        let turning = lower.contains("rotating")
            || w.slots
                .iter()
                .any(|s| s.name.to_lowercase().contains("rotating"))
            || turners.iter().any(|(_, (_, n))| *n == Some(number));
        let gobo = Gobo {
            channel: w.channel,
            slot,
            shake,
            turn,
            run,
            index,
        };
        found.push((gobo, turning));
    }
    let pick = found.iter().find(|(_, t)| *t).or_else(|| found.first());
    pick.map(|(g, _)| *g)
}

/// VIS-98: a square grey picture, `GOBO_TEXELS` a side, white lets light through; its whole mip
/// chain follows level 0 in the same bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    data: Vec<u8>,
}

impl Picture {
    /// `f` gets x to the right and y up, -1..1 across the gobo's circle, and is averaged over 4×4
    /// points per texel; black outside the circle.
    pub fn draw(f: impl Fn(f32, f32) -> f32) -> Picture {
        let n = GOBO_TEXELS;
        let mut data = Vec::with_capacity(n * n * 4 / 3 + 1);
        let at = |i: usize, s: usize| {
            ((i as f32 + (s as f32 + 0.5) / 4.0) / n as f32 * 2.0 - 1.0) * GOBO_MARGIN
        };
        for row in 0..n {
            for col in 0..n {
                let mut sum = 0.0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let (x, y) = (at(col, sx), -at(row, sy));
                        if x * x + y * y <= 1.0 {
                            sum += f(x, y).clamp(0.0, 1.0);
                        }
                    }
                }
                data.push((sum / 16.0 * 255.0).round() as u8);
            }
        }
        // Each level is the 2×2 mean of the one before.
        let (mut start, mut side) = (0, n);
        while side > 1 {
            let half = side / 2;
            let mut next = Vec::with_capacity(half * half);
            for j in 0..half {
                for i in 0..half {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| {
                            let k = start + (2 * j + dy) * side + 2 * i + dx;
                            data.get(k).map_or(0, |v| u32::from(*v))
                        })
                        .sum();
                    next.push(((sum + 2) / 4) as u8);
                }
            }
            start += side * side;
            side = half;
            data.extend(next);
        }
        Picture { data }
    }

    /// 0..1 at a point of the circle's coordinates (x right, y up, -1..1), bilinear on level 0;
    /// 0 outside the picture.
    pub fn light(&self, x: f32, y: f32) -> f32 {
        let n = GOBO_TEXELS as f32;
        let (u, v) = (x / GOBO_MARGIN, y / GOBO_MARGIN);
        if u.abs() > 1.0 || v.abs() > 1.0 {
            return 0.0;
        }
        let (px, py) = ((u + 1.0) / 2.0 * n - 0.5, (1.0 - v) / 2.0 * n - 0.5);
        let (x0, y0) = (px.floor(), py.floor());
        let (fx, fy) = (px - x0, py - y0);
        let texel = |dx: f32, dy: f32| {
            let (i, j) = (x0 + dx, y0 + dy);
            if i < 0.0 || j < 0.0 || i >= n || j >= n {
                return 0.0;
            }
            let k = j as usize * GOBO_TEXELS + i as usize;
            self.data.get(k).map_or(0.0, |v| f32::from(*v) / 255.0)
        };
        let top = texel(0.0, 0.0) * (1.0 - fx) + texel(1.0, 0.0) * fx;
        let bottom = texel(0.0, 1.0) * (1.0 - fx) + texel(1.0, 1.0) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    /// Level 0, then the mips: for the renderer.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}

/// `v` as its distance to the nearest multiple of `s`, signed.
fn tile(v: f32, s: f32) -> f32 {
    v - (v / s).round() * s
}

/// A five-pointed star, point up.
fn star(x: f32, y: f32) -> bool {
    let (outer, inner, half) = (0.95_f32, 0.4_f32, PI / 5.0);
    let sector = 2.0 * half;
    let (r, a) = (x.hypot(y), y.atan2(x) - PI / 2.0 + half);
    // Fold the angle onto the half sector of one point, then which side of its edge.
    let f = (a.rem_euclid(sector) - half).abs();
    let (px, py) = (r * f.cos(), r * f.sin());
    let (qx, qy) = (inner * half.cos(), inner * half.sin());
    (qx - outer) * py - qy * (px - outer) > 0.0 && f <= half
}

/// VIS-98: the stand-in with gobo number `number`: the first is 1, they start again after twelve,
/// 0 counts as 1.
pub fn stand_in(number: u32) -> Picture {
    let pattern: [fn(f32, f32) -> f32; 12] = [
        // dots
        |x, y| f32::from(tile(x, 0.5).hypot(tile(y, 0.5)) < 0.12),
        // large dots
        |x, y| f32::from(tile(x + 0.45, 0.9).hypot(tile(y + 0.45, 0.9)) < 0.32),
        // ring
        |x, y| f32::from((0.55..0.85).contains(&x.hypot(y))),
        // bars
        |x, y| f32::from(tile(x, 0.36).abs() < 0.07 && y.abs() < 0.95),
        // triangle: apex up, base wider than the middle
        |x, y| f32::from(y > -0.55 && x.abs() < 0.8 * (0.9 - y) / 1.45),
        // star
        |x, y| f32::from(star(x, y)),
        // cross
        |x, y| f32::from((x.abs() < 0.14 && y.abs() < 0.9) || (y.abs() < 0.14 && x.abs() < 0.9)),
        // rays
        |x, y| f32::from(x.hypot(y) > 0.12 && (y.atan2(x) / (TAU / 12.0)).rem_euclid(1.0) < 0.35),
        // spiral
        |x, y| {
            let (r, a) = (x.hypot(y), y.atan2(x));
            f32::from(r < 0.95 && (r * 2.5 - a / TAU).rem_euclid(1.0) < 0.45)
        },
        // leaves: four petals on the diagonals
        |x, y| f32::from(x.hypot(y) < 0.95 * (2.0 * (y.atan2(x) - PI / 4.0)).cos().abs()),
        // squares
        |x, y| f32::from(tile(x, 0.45).abs() < 0.14 && tile(y, 0.45).abs() < 0.14),
        // tunnel: rings closer together towards the middle
        |x, y| {
            let r = x.hypot(y);
            f32::from((0.08..0.95).contains(&r) && (-r.ln() * 2.2).rem_euclid(1.0) < 0.5)
        },
    ];
    let i = usize::try_from(number.max(1) - 1).unwrap_or(0) % pattern.len();
    match pattern.get(i) {
        Some(f) => Picture::draw(f),
        None => Picture::draw(|_, _| 0.0),
    }
}
