//! The simple design of `letting-go-simple.md`: a look that is let go stays in the ordinary merge while its fader runs
//! down by itself over its release time. Nothing is remembered but that fader. Also the measuring that counts the tick in
//! which something comes in, and the shows with fader moves and Blind.
use crate::model::{sine, Fx, Look, On, CHANS, LAMPS, PROG};
use crate::{Act, Show, NAMES, TICK};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    None,
    /// A look that is let go starts its way down from the full level, not from where its fader and fade had it.
    FromFull,
    /// A second letting go forgets the looks that were already on their way out.
    Forget,
    /// The hand taking one lamp ends what was on its way out everywhere.
    Elsewhere,
}

struct Entry {
    n: usize,
    at: f64,
    fader: f64,
    fade_in: f64,
    /// Let go: when, over how long, and how far it was in at that moment.
    fall: Option<(f64, f64, f64)>,
    /// A value of the hand that moves from an older one (Blind off with a fade): from, since, over.
    from: Option<(f64, f64, f64)>,
}

impl Entry {
    fn cover(&self, t: f64) -> f64 {
        if let Some((t0, time, k0)) = self.fall {
            return if time <= 0.0 {
                0.0
            } else {
                k0 * (1.0 - (t - t0) / time).clamp(0.0, 1.0)
            };
        }
        let rise = if self.fade_in <= 0.0 {
            1.0
        } else {
            ((t - self.at) / self.fade_in).clamp(0.0, 1.0)
        };
        rise * self.fader
    }
    fn left(&self, t: f64) -> f64 {
        match self.fall {
            Some((t0, time, _)) if time > 0.0 => (1.0 - (t - t0) / time).clamp(0.0, 1.0),
            Some(_) => 0.0,
            None => 1.0,
        }
    }
    fn gone(&self, t: f64) -> bool {
        self.fall.is_some_and(|(t0, time, _)| t >= t0 + time - 1e-9)
    }
    fn value(&self, look: &Look, t: f64) -> Option<f64> {
        let (v0, t0, time) = self.from?;
        let to = look.values.first()?.1;
        Some(v0 + (to - v0) * ((t - t0) / time).clamp(0.0, 1.0))
    }
}

/// A look in the merge: how far it is in, the age of its effect, whether it is on its way out.
struct Src<'a> {
    look: &'a Look,
    k: f64,
    age: f64,
    falling: bool,
    /// On its way out: what is left of the way, 1 to 0.
    left: f64,
    /// How far it lies over a cell's share of a bar: there a look is in at once (PRG-47, as today), so it goes from there.
    on_share: f64,
    value: Option<f64>,
}

/// The merge of `model::channel`, with the cover given. Two things are said more generally, and are the same as there for looks
/// that stand: under the lowest look lies what the channel gives with nobody on it (dark, or full for a cell's share of a bar),
/// and the hand's more precise value lies over its less precise one.
///
/// `gradual`: the two on/off switches of today's merge turn with the look that goes, instead of when it is gone: an effect on a
/// whole fixture reaches a cell as far as the value that cell had of its own has gone, and an effect that moves the light
/// (relative) goes down with the last look that gives the lamp a level.
fn channel(c: usize, on: &[Src], gradual: bool) -> f64 {
    let ch = &CHANS[c];
    let speaks = |s: &&Src| s.look.values.iter().any(|v| v.0 == ch.items[0]);
    // How far a cell's own value keeps an effect on the whole fixture away.
    let own = on
        .iter()
        .filter(speaks)
        .map(|s| if s.falling && gradual { s.left } else { 1.0 })
        .fold(0.0, f64::max);
    let fx = |l: &Look| {
        let reach = if l.whole_fx(ch) { 1.0 - own } else { 1.0 };
        l.fx_on(ch).filter(|_| reach > 0.0).map(|f| (f, reach))
    };
    let (mut light, mut over, mut dip, mut any) = (0.0, 0.0_f64, 1.0_f64, false);
    let mut held = 0.0_f64;
    for p in (0..=4).rev() {
        for s in on.iter().filter(|s| s.look.prio == p) {
            if let Some((Fx::Dip(size, bpm), reach)) = fx(s.look) {
                dip = dip.min(1.0 - reach * s.k * size * (1.0 - sine(bpm, s.age)));
            }
        }
        let ranks = if p == PROG { ch.items.len() } else { 1 };
        for r in 0..ranks {
            let (mut level, mut widest, mut stands) = (0.0_f64, 0.0_f64, false);
            for s in on.iter().filter(|s| s.look.prio == p) {
                let v = if p == PROG {
                    let item = ch.items[r];
                    s.look.values.iter().find(|v| v.0 == item).map(|v| v.1)
                } else {
                    s.look.value(ch)
                };
                if let Some(v) = v {
                    let v = s.value.unwrap_or(v);
                    any |= s.k > 0.0;
                    if s.k > 0.0 {
                        held = held.max(if s.falling && gradual { s.left } else { 1.0 });
                    }
                    level = level.max(v * s.k);
                    widest = widest.max(if ch.nobody > 0.0 { s.on_share } else { s.k });
                    stands |= !s.falling && s.k > 0.0 && p != PROG;
                }
            }
            if ch.nobody > 0.0 && stands {
                widest = 1.0; // PRG-47, as today: on a cell of a bar a look that stands cuts in
            }
            light += level * dip * (1.0 - over);
            over = 1.0 - (1.0 - over) * (1.0 - widest);
        }
    }
    light += ch.nobody * dip * (1.0 - over);
    for s in on {
        if let Some((Fx::Relative(size, bpm), reach)) = fx(s.look).filter(|_| any) {
            light += held * reach * size * s.k * (sine(bpm, s.age) - 0.5);
        }
    }
    light.clamp(0.0, 1.0)
}

/// The seven lights per tick, 0 to 255.
pub fn simple(show: &Show, fault: Fault, gradual: bool) -> Vec<[f64; 7]> {
    let looks = &show.looks;
    let hands = |n: usize| looks[n].prio == PROG;
    let item = |n: usize| looks[n].values[0].0;
    let fresh = |n: usize, t: f64, fade_in: f64| Entry {
        n,
        at: t,
        fader: 1.0,
        fade_in,
        fall: None,
        from: None,
    };
    let mut on: Vec<Entry> = Vec::new();
    // PRG-105: in Blind what the hand does goes here, not to the stage.
    let mut desk: Option<Vec<usize>> = None;
    let mut out = Vec::new();
    for i in 0..show.ticks {
        let t = f64::from(i) * TICK;
        for (_, act) in show.acts.iter().filter(|a| a.0 == i) {
            let let_go = |e: &mut Entry, time: f64| {
                let k0 = if fault == Fault::FromFull {
                    1.0
                } else {
                    e.cover(t)
                };
                e.fall = Some((t, time, k0));
            };
            match *act {
                Act::Up(n) => {
                    on.retain(|e| e.n != n);
                    on.push(fresh(n, t, looks[n].fade_in));
                }
                Act::Fader(n, to) => match on.iter_mut().find(|e| e.n == n && e.fall.is_none()) {
                    Some(e) => e.fader = to,
                    None => {
                        on.push(fresh(n, t, looks[n].fade_in));
                        if let Some(e) = on.last_mut() {
                            e.fader = to;
                        }
                    }
                },
                Act::Kill(n) => on.retain(|e| e.n != n || e.fall.is_some()),
                Act::Release(n) => {
                    if fault == Fault::Forget {
                        on.retain(|e| e.fall.is_none());
                    }
                    if let Some(e) = on.iter_mut().find(|e| e.n == n && e.fall.is_none()) {
                        let_go(e, looks[n].release);
                    }
                }
                Act::Blind => {
                    desk.get_or_insert_with(|| {
                        on.iter()
                            .filter(|e| hands(e.n) && e.fall.is_none())
                            .map(|e| e.n)
                            .collect()
                    });
                }
                Act::Touch(n) if desk.is_some() => {
                    for d in desk.iter_mut() {
                        d.retain(|&j| item(j) != item(n));
                        d.push(n);
                    }
                }
                Act::Clear(_) if desk.is_some() => desk = Some(Vec::new()),
                Act::Touch(n) => {
                    // The hand has one value per item, and takes it at once.
                    on.retain(|e| !(hands(e.n) && item(e.n) == item(n)));
                    if fault == Fault::Elsewhere {
                        on.retain(|e| e.fall.is_none());
                    }
                    on.push(fresh(n, t, 0.0));
                }
                Act::Clear(time) => {
                    for e in on.iter_mut().filter(|e| hands(e.n) && e.fall.is_none()) {
                        let_go(e, time);
                    }
                }
                Act::Leave(fade) => {
                    let Some(d) = desk.take() else { continue };
                    let mut placed: Vec<usize> = Vec::new();
                    for e in on.iter_mut().filter(|e| hands(e.n) && e.fall.is_none()) {
                        if d.contains(&e.n) {
                            placed.push(e.n);
                        } else if let Some(&m) = d.iter().find(|&&m| item(m) == item(e.n)) {
                            // PRG-107: a value that differs goes from where it is to the new one over the fade.
                            let was = e.value(&looks[e.n], t).unwrap_or(looks[e.n].values[0].1);
                            *e = fresh(m, t, 0.0);
                            e.from = (fade > 0.0).then_some((was, t, fade));
                            placed.push(m);
                        } else {
                            let_go(e, fade);
                        }
                    }
                    for &m in d.iter().filter(|m| !placed.contains(m)) {
                        on.push(fresh(m, t, fade));
                    }
                }
            }
        }
        on.retain(|e| !e.gone(t));
        let stage: Vec<Src> = on
            .iter()
            .map(|e| Src {
                look: &looks[e.n],
                k: e.cover(t),
                age: t - e.at,
                falling: e.fall.is_some(),
                left: e.left(t),
                on_share: match e.fall {
                    Some((_, _, k0)) if k0 > 0.0 && !hands(e.n) => e.left(t),
                    _ => e.cover(t),
                },
                value: e.value(&looks[e.n], t),
            })
            .collect();
        let l: Vec<f64> = LAMPS
            .iter()
            .map(|lamp| {
                lamp.1
                    .iter()
                    .map(|&c| channel(c, &stage, gradual))
                    .product()
            })
            .collect();
        out.push([l[0], l[1], l[2], l[3], l[4], l[5] * l[6], l[5] * l[7]].map(|x: f64| x * 255.0));
    }
    out
}

// ---- measuring, the tick in which something comes in included

#[derive(Default, Clone, Debug)]
pub struct Tally {
    pub shows: u64,
    /// A step of more than 20 of 255 in a tick in which no cut is asked for, after the first letting go.
    pub between: u64,
    /// The same before anything is let go: the merge's own, as a look fades in.
    pub before: u64,
    pub between_at: String,
    /// The same on a lamp that the cut of that tick does not touch.
    pub elsewhere: u64,
    /// At a cut, on a lamp it touches: a step of more than 20 that ends above (or below) both where the lamp was and what
    /// the looks that stand ask for.
    pub beyond_up: u64,
    pub beyond_down: u64,
    pub worst: f64,
    pub worst_at: String,
    pub at: String,
    /// The light climbs by more than 20 (and 50) of 255 while nothing that stands gives light.
    pub back20: u64,
    pub back50: u64,
    pub back_max: f64,
    pub back_at: String,
    /// A look that is fully in, above all else, does not show its level.
    pub late: u64,
    /// Light at the end while nothing stands.
    pub stuck: u64,
    /// A tick after the hand takes a lamp, with no effect on it and nothing above the hand, the lamp is more than 20 from what the
    /// hand asks.
    pub hand_late: u64,
    pub hand_late_at: String,
}

const OF: [&[usize]; 7] = [&[0], &[1], &[2], &[3], &[4], &[5, 6], &[5, 7]];

fn touches(s: &Show, n: usize, l: usize) -> bool {
    OF[l].iter().any(|&k| s.looks[n].touches(k))
}

/// Per tick the looks whose cut is asked for in it. A fader that moves by less than 8 % in a tick is a hand on a fader, not a cut.
fn cuts(s: &Show) -> Vec<Vec<usize>> {
    let mut cuts = vec![Vec::new(); s.ticks as usize];
    let mut fader = vec![0.0_f64; s.looks.len()];
    let mut blind = false;
    let hands: Vec<usize> = (0..s.looks.len())
        .filter(|&n| s.looks[n].prio == PROG)
        .collect();
    for &(i, act) in &s.acts {
        let Some(c) = cuts.get_mut(i as usize) else {
            continue;
        };
        match act {
            Act::Up(n) => {
                fader[n] = 1.0;
                if s.looks[n].fade_in == 0.0 || s.looks[n].fx.is_some() {
                    c.push(n);
                }
            }
            Act::Kill(n) => {
                fader[n] = 0.0;
                c.push(n);
            }
            Act::Fader(n, to) => {
                if (to - fader[n]).abs() > 0.08 {
                    c.push(n);
                }
                fader[n] = to;
            }
            Act::Touch(n) if !blind => c.push(n),
            Act::Blind => blind = true,
            Act::Leave(fade) => {
                if blind && fade == 0.0 {
                    c.extend(&hands);
                }
                blind = false;
            }
            _ => {}
        }
    }
    cuts
}

pub fn judge(
    s: &Show,
    seed: u64,
    live: &[[f64; 7]],
    on: &[Vec<Option<On>>],
    out: &[[f64; 7]],
    tally: &mut Tally,
) {
    let cuts = cuts(s);
    let first = s
        .acts
        .iter()
        .filter(|a| matches!(a.1, Act::Release(_) | Act::Clear(_) | Act::Leave(_)))
        .map(|a| a.0)
        .min()
        .unwrap_or(i32::MAX);
    // PRG-47: a look that fades in on a cell of a bar cuts there, today too, in the tick after its fader comes up.
    let cuts_in = |i: i32| {
        s.acts
            .iter()
            .any(|a| a.0 + 1 == i && matches!(a.1, Act::Up(n) if s.looks[n].fade_in > 0.0))
    };
    let settling = |i: usize| {
        s.acts.iter().any(|a| match a.1 {
            Act::Leave(fade) => a.0 as usize <= i && i as f64 <= f64::from(a.0) + fade / TICK + 1.0,
            _ => false,
        })
    };
    // NO_BAR=1 leaves the cells of the bar with one dimmer out, to see what is theirs.
    let no_bar = std::env::var("NO_BAR").is_ok();
    let mut before = false;
    let mut flag = [false; 7]; // between, elsewhere, up, down, back20, back50, late
    let mut low = [f64::MAX; 7];
    let mut hand_late = false;
    for i in 1..out.len() {
        let t = i as f64 * TICK;
        let gone = s
            .acts
            .iter()
            .any(|a| a.0 < i as i32 && matches!(a.1, Act::Release(_) | Act::Clear(_)));
        for l in 0..7 {
            if no_bar && (l == 1 || l == 2) {
                continue;
            }
            let (was, now) = (out[i - 1][l], out[i][l]);
            let step = now - was;
            let bar_cut = (l == 1 || l == 2) && cuts_in(i as i32);
            let touched = cuts[i].iter().any(|&n| touches(s, n, l));
            let mut note = |k: usize, what: &str| {
                if !flag[k] && tally.at.len() < 700 {
                    tally.at += &format!(
                        " [{what}: seed {seed} tick {i} {}: {was:.0} to {now:.0}]",
                        NAMES[l]
                    );
                }
                flag[k] = true;
            };
            if step.abs() > 20.0 && !bar_cut {
                if !touched {
                    if cuts[i].is_empty() && (i as i32) < first {
                        before = true;
                    } else if cuts[i].is_empty() {
                        if tally.between_at.len() < 900 {
                            tally.between_at += &format!(
                                " [seed {seed} tick {i} {}: {was:.0} to {now:.0}]",
                                NAMES[l]
                            );
                        }
                        note(0, "between");
                    } else {
                        note(1, "elsewhere");
                    }
                    let counted = !(cuts[i].is_empty() && (i as i32) < first);
                    if counted && step.abs() > tally.worst {
                        tally.worst = step.abs();
                        tally.worst_at =
                            format!("seed {seed} tick {i} {}: {was:.0} to {now:.0}", NAMES[l]);
                    }
                } else if step > 0.0 && now > was.max(live[i][l]) + 20.0 {
                    note(2, "beyond, up");
                } else if step < 0.0 && now < was.min(live[i][l]) - 20.0 {
                    note(3, "beyond, down");
                }
            }
            // Light that comes back: a climb while nothing that stands gives light.
            if gone && live[i][l] < 0.5 && live[i - 1][l] < 0.5 && !touched {
                low[l] = low[l].min(was);
                let climb = now - low[l];
                if climb > tally.back_max {
                    tally.back_max = climb;
                    tally.back_at = format!(
                        "seed {seed} tick {i} {}: from {:.0} up to {now:.0}",
                        NAMES[l], low[l]
                    );
                }
                flag[4] |= climb > 20.0;
                flag[5] |= climb > 50.0;
            } else {
                low[l] = f64::MAX;
            }
            // Highest of all, fully in, a level on each channel of this light, no effect about (as `measure`).
            let full = |n: usize| {
                let look = &s.looks[n];
                on[i][n].is_some_and(|o| look.cover(&o, t) >= 1.0)
                    && OF[l].iter().all(|&k| look.touches(k))
                    && if l == 1 || l == 2 {
                        look.values.iter().any(|v| v.0 == (901, 0))
                            && look.values.iter().any(|v| v.0 == (901, l as u16))
                    } else {
                        true
                    }
                    && !look.values.is_empty()
            };
            let above = |n: usize| {
                (0..s.looks.len()).all(|m| {
                    let o = &s.looks[m];
                    m == n || !touches(s, m, l) || (o.prio < s.looks[n].prio && o.fx.is_none())
                })
            };
            let by_hand = cuts[i - 1]
                .iter()
                .any(|&n| s.looks[n].prio == PROG && touches(s, n, l));
            let plain = (0..s.looks.len())
                .all(|m| !touches(s, m, l) || (s.looks[m].fx.is_none() && s.looks[m].prio <= PROG));
            if by_hand && plain && !settling(i) && (now - live[i][l]).abs() > 20.0 {
                if !hand_late && tally.hand_late_at.len() < 300 {
                    tally.hand_late_at += &format!(
                        " [seed {seed} tick {i} {}: {now:.0}, asked {:.0}]",
                        NAMES[l], live[i][l]
                    );
                }
                hand_late = true;
            }
            let ruled = (0..s.looks.len()).any(|n| s.looks[n].fx.is_none() && full(n) && above(n));
            if ruled && !settling(i) && (now - live[i][l]).abs() > 20.0 {
                flag[6] = true;
            }
        }
    }
    let last = out.len() - 1;
    let stuck = (0..7).any(|l| live[last][l] < 0.5 && out[last][l] > 2.0);
    tally.shows += 1;
    tally.between += u64::from(flag[0]);
    tally.before += u64::from(before);
    tally.elsewhere += u64::from(flag[1]);
    tally.beyond_up += u64::from(flag[2]);
    tally.beyond_down += u64::from(flag[3]);
    tally.back20 += u64::from(flag[4]);
    tally.back50 += u64::from(flag[5]);
    tally.late += u64::from(flag[6]);
    tally.stuck += u64::from(stuck);
    tally.hand_late += u64::from(hand_late);
}

pub fn print(name: &str, s: &Tally) {
    println!(
        "{name:26} between {:4} (and {:3} before) | comes in: elsewhere {:4}, beyond up {:4}, down {:4} | worst {:3.0} ({}) | back >20 {:4}, >50 {:4}, most {:3.0} ({}) | late {:4} | stuck {} | hand late {:4}",
        s.between, s.before, s.elsewhere, s.beyond_up, s.beyond_down, s.worst, s.worst_at, s.back20, s.back50, s.back_max, s.back_at, s.late, s.stuck, s.hand_late
    );
    if std::env::var("WHERE").is_ok() {
        println!("{:26} between:{}", "", s.between_at);
        println!("{:26} other:{}", "", s.at);
        println!("{:26} hand late:{}", "", s.hand_late_at);
    }
}

// ---- the shows, with a hand on a fader and Blind with a fade

pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    pub fn of<X: Copy>(&mut self, all: &[X]) -> X {
        all[self.below(all.len())]
    }
}

/// One or two looks get a hand on their fader between coming up and being let go: down to 75, 50, 25 or 0 % in one tick (a
/// cut), or over one second or one and a half, and sometimes back up.
pub fn faders(s: &mut Show, seed: u64) {
    let mut x = Rng(seed * 32_452_843 + 5);
    let count = s.looks.iter().filter(|l| l.prio != PROG).count();
    let mut used = Vec::new();
    for _ in 0..1 + x.below(2) {
        let n = x.below(count);
        let (to, d) = (x.of(&[0.75, 0.5, 0.25, 0.0]), x.of(&[1, 40, 60]));
        let (again, wait, d2) = (x.below(2) == 0, x.below(20) as i32, x.of(&[40, 60]));
        let start = x.below(20) as i32;
        let tick_of =
            |want: fn(&Act, usize) -> bool| s.acts.iter().find(|a| want(&a.1, n)).map(|a| a.0);
        let up = tick_of(|a, n| matches!(a, Act::Up(m) if *m == n));
        let release = tick_of(|a, n| matches!(a, Act::Release(m) if *m == n));
        let killed = tick_of(|a, n| matches!(a, Act::Kill(m) if *m == n)).is_some();
        let (Some(up), Some(release)) = (up, release) else {
            continue;
        };
        if killed || used.contains(&n) || up + 2 + start + d >= release {
            continue;
        }
        used.push(n);
        let start = up + 2 + start;
        for j in 1..=d {
            let f = 1.0 + (to - 1.0) * f64::from(j) / f64::from(d);
            let act = if f <= 1e-9 {
                Act::Kill(n)
            } else {
                Act::Fader(n, f)
            };
            s.acts.push((start + j, act));
        }
        let back = start + d + 2 + wait;
        if to > 0.0 && again && back + d2 < release {
            for j in 1..=d2 {
                let f = to + (1.0 - to) * f64::from(j) / f64::from(d2);
                s.acts.push((back + j, Act::Fader(n, f)));
            }
        }
    }
    s.acts.sort_by_key(|a| a.0);
}

/// Blind for a while, left without a fade or with one.
pub fn blind(s: &mut Show, seed: u64) {
    let mut x = Rng(seed * 15_485_863 + 11);
    let on = 10 + x.below(90) as i32;
    let off = on + 10 + x.below(90) as i32;
    let fade = x.of(&[0.0, 0.0, 1.5, 3.0]);
    s.acts.push((on, Act::Blind));
    s.acts.push((off, Act::Leave(fade)));
    s.acts.sort_by_key(|a| a.0);
}
