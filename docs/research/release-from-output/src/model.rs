//! The model: one light per lamp. Letting go remembers the light on stage and glides from there to what the rest gives live.

pub const PROG: u8 = 3; // Low 0, Normal 1, High 2, the hand 3, VeryHigh 4

/// An item of the rig: a fixture (cell 0) or one of its cells.
pub type Item = (u32, u16);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fx {
    /// size, bpm: a sine that takes light away.
    Dip(f64, f64),
    /// size, bpm: a sine that moves the light up and down.
    Relative(f64, f64),
}

/// A look, or a value of the hand.
#[derive(Clone, Debug)]
pub struct Look {
    pub prio: u8,
    pub values: Vec<(Item, f64)>,
    pub fx: Option<(Item, Fx)>,
    pub fade_in: f64,
    pub release: f64,
}

/// A look that is on: since when, and its fader.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct On {
    pub at: f64,
    pub fader: f64,
}

/// A dimmer channel (or the level of a cell without one): the items that speak for it, the most precise first.
pub struct Chan {
    pub items: &'static [Item],
    pub nobody: f64,
}

pub const CHANS: [Chan; 9] = [
    Chan {
        items: &[(201, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(901, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(901, 1)],
        nobody: 1.0,
    },
    Chan {
        items: &[(901, 2)],
        nobody: 1.0,
    },
    Chan {
        items: &[(902, 1), (902, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(902, 2), (902, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(903, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(903, 1), (903, 0)],
        nobody: 0.0,
    },
    Chan {
        items: &[(903, 2), (903, 0)],
        nobody: 0.0,
    },
];

/// A lamp: the channels whose product is its light. The bar's cells have no dimmer of their own, so they are master times cell.
pub const LAMPS: [(&str, &[usize]); 8] = [
    ("par", &[0]),
    ("bar cell 1", &[1, 2]),
    ("bar cell 2", &[1, 3]),
    ("strip cell 1", &[4]),
    ("strip cell 2", &[5]),
    ("duo master", &[6]),
    ("duo cell 1", &[7]),
    ("duo cell 2", &[8]),
];

pub fn sine(bpm: f64, age: f64) -> f64 {
    0.5 - 0.5 * (std::f64::consts::TAU * bpm / 60.0 * age).cos()
}

impl Look {
    pub fn value(&self, c: &Chan) -> Option<f64> {
        c.items
            .iter()
            .find_map(|i| self.values.iter().find(|v| v.0 == *i))
            .map(|v| v.1)
    }
    /// An effect on a whole fixture.
    pub fn whole_fx(&self, c: &Chan) -> bool {
        self.fx.is_some_and(|f| {
            c.items.len() > 1
                && f.0 == c.items[1]
                && (f.0 .0 == 903 || matches!(f.1, Fx::Relative(..)))
        })
    }
    pub fn fx_on(&self, c: &Chan) -> Option<Fx> {
        self.fx.filter(|f| c.items.contains(&f.0)).map(|f| f.1)
    }
    pub fn touches(&self, lamp: usize) -> bool {
        LAMPS[lamp]
            .1
            .iter()
            .any(|&c| self.value(&CHANS[c]).is_some() || self.fx_on(&CHANS[c]).is_some())
    }
    fn gives_level(&self, lamp: usize) -> bool {
        LAMPS[lamp]
            .1
            .iter()
            .any(|&c| self.value(&CHANS[c]).is_some())
    }
    /// How far it is in, 0 to 1: its fade times its fader.
    pub fn cover(&self, on: &On, t: f64) -> f64 {
        let p = if self.fade_in <= 0.0 {
            1.0
        } else {
            ((t - on.at) / self.fade_in).clamp(0.0, 1.0)
        };
        p * on.fader
    }
}

type Stage<'a> = Vec<(&'a Look, On)>;

/// The merge of today (ENG-28, FX-105, 106) for one channel.
fn channel(c: usize, on: &Stage, t: f64) -> f64 {
    let ch = &CHANS[c];
    // FX-106: an effect on the whole duo does not reach a cell that speaks for itself.
    let own = on
        .iter()
        .any(|(l, _)| l.values.iter().any(|v| v.0 == ch.items[0]));
    let fx = |l: &Look| l.fx_on(ch).filter(|_| !(own && l.whole_fx(ch)));
    let (mut light, mut over, mut dip, mut any) = (0.0, 0.0_f64, 1.0_f64, false);
    for p in (0..=4).rev() {
        for (l, o) in on.iter().filter(|(l, _)| l.prio == p) {
            if let Some(Fx::Dip(size, bpm)) = fx(l) {
                dip = dip.min(1.0 - l.cover(o, t) * size * (1.0 - sine(bpm, t - o.at)));
            }
        }
        let (mut level, mut widest) = (0.0_f64, 0.0_f64);
        // Of the hand only its most precise value counts.
        let rank = |l: &Look| {
            ch.items
                .iter()
                .position(|i| l.values.iter().any(|v| v.0 == *i))
        };
        let best = on
            .iter()
            .filter(|(l, _)| l.prio == PROG)
            .filter_map(|(l, _)| rank(l))
            .min();
        for (l, o) in on
            .iter()
            .filter(|(l, _)| l.prio == p && (p != PROG || rank(l) == best))
        {
            if let Some(v) = l.value(ch) {
                let k = l.cover(o, t);
                any |= k > 0.0;
                level = level.max(v * k);
                widest = widest.max(k);
            }
        }
        if ch.nobody > 0.0 && widest > 0.0 {
            widest = 1.0; // PRG-47: on a cell of a bar the highest priority cuts in
        }
        light += level * dip * (1.0 - over);
        over = 1.0 - (1.0 - over) * (1.0 - widest);
    }
    if !any {
        light = ch.nobody * dip;
    }
    for (l, o) in on {
        if let Some(Fx::Relative(size, bpm)) = fx(l).filter(|_| any) {
            light += size * l.cover(o, t) * (sine(bpm, t - o.at) - 0.5);
        }
    }
    light.clamp(0.0, 1.0)
}

pub fn live(lamp: usize, on: &Stage, t: f64) -> f64 {
    LAMPS[lamp].1.iter().map(|&c| channel(c, on, t)).product()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Time {
    /// The look let go last sets the time.
    Last,
    /// ... but a glide that runs is never made shorter.
    Longest,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    None,
    /// Glides from the level a look asks for, not from the light on stage.
    FromFull,
    /// Forgets a glide that runs when a second look is let go.
    Forget,
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub time: Time,
    /// What comes in lies over the glide, instead of being faded in by it.
    pub over: bool,
    /// A cell of a bar that is taken by itself keeps the glide of the bar under it.
    pub bar: bool,
    pub fault: Fault,
}

#[derive(Clone, Copy, Debug)]
pub struct Glide {
    pub from: f64,
    pub at: f64,
    pub time: f64,
    prio: u8,
}

impl Glide {
    fn left(&self, t: f64) -> f64 {
        if self.time <= 0.0 {
            0.0
        } else {
            (1.0 - (t - self.at) / self.time).clamp(0.0, 1.0)
        }
    }
}

pub struct Model<'a> {
    pub looks: &'a [Look],
    pub on: Vec<Option<On>>,
    /// Per lamp, and last the bar's master for the rule `bar`.
    pub glides: [Option<Glide>; 9],
    pub rules: Rules,
}

const MASTER: usize = 8;

impl<'a> Model<'a> {
    pub fn new(looks: &'a [Look], rules: Rules) -> Self {
        Model {
            looks,
            on: vec![None; looks.len()],
            glides: [None; 9],
            rules,
        }
    }

    fn stage(&self, on: &[Option<On>], keep: impl Fn(&Look, &On) -> bool) -> Stage<'a> {
        let all = self
            .looks
            .iter()
            .zip(on)
            .filter_map(|(l, o)| Some((l, (*o)?)));
        all.filter(|(l, o)| keep(l, o)).collect()
    }

    fn live(&self, lamp: usize, on: &Stage, t: f64) -> f64 {
        if lamp == MASTER {
            channel(1, on, t)
        } else {
            live(lamp, on, t)
        }
    }

    fn touches(l: &Look, lamp: usize) -> bool {
        if lamp == MASTER {
            l.value(&CHANS[1]).is_some() || l.fx_on(&CHANS[1]).is_some()
        } else {
            l.touches(lamp)
        }
    }

    pub fn out(&self, lamp: usize, on: &[Option<On>], t: f64) -> f64 {
        let all = self.stage(on, |_, _| true);
        let now = self.live(lamp, &all, t);
        let Some(g) = self.glides[lamp] else {
            return now;
        };
        let left = g.left(t);
        if left <= 0.0 {
            return now;
        }
        let glide = |to: f64| g.from * left + to * (1.0 - left);
        if !self.rules.over {
            return glide(now);
        }
        // Of a higher priority it takes the lamp; so does the hand from its own Clear. Else the higher of the two (HTP).
        let takes = |l: &Look| l.prio > g.prio || (l.prio == PROG && g.prio == PROG);
        // How far each look came in since the glide began, as far as what stands above it lets it through.
        // What was already coming in then counts only when it takes the lamp; else it comes with the rest.
        let since = |l: &Look, o: &On| {
            if o.at < g.at - 1e-9 && !takes(l) {
                return 0.0;
            }
            let had = if o.at >= g.at - 1e-9 {
                0.0
            } else {
                l.cover(o, g.at)
            };
            if had >= 1.0 {
                0.0
            } else {
                ((l.cover(o, t) - had) / (1.0 - had)).max(0.0)
            }
        };
        let through = |l: &Look| -> f64 {
            let above = all.iter().filter(|(x, _)| x.prio > l.prio && x.gives(lamp));
            above.map(|(x, o)| 1.0 - x.cover(o, t)).product()
        };
        let widest = |who: &dyn Fn(&Look) -> bool| {
            let coming = all.iter().filter(|(l, _)| l.gives(lamp) && who(l));
            coming
                .map(|(l, o)| since(l, o) * through(l))
                .fold(0.0, f64::max)
        };
        let mut to = now;
        if self.rules.bar && (lamp == 1 || lamp == 2) {
            to = self.out(MASTER, on, t) * channel(LAMPS[lamp].1[1], &all, t);
        }
        let low = widest(&|l| !takes(l));
        let mut light = glide(now);
        light = light.max(light + (to - light) * low);
        light + (to - light) * widest(&takes)
    }

    /// One moment: what comes in and what is let go, in any order.
    pub fn step(&mut self, t: f64, fire: &[(usize, On)], go: &[(usize, f64)]) {
        let before = self.on.clone();
        let mut after = before.clone();
        for &(i, _) in go {
            after[i] = None;
        }
        let last = if self.rules.bar { 9 } else { 8 };
        for lamp in 0..last {
            let going: Vec<(&Look, f64)> = go
                .iter()
                .filter(|g| before[g.0].is_some())
                .map(|g| (&self.looks[g.0], g.1))
                .filter(|(l, _)| Self::touches(l, lamp))
                .collect();
            if going.is_empty() {
                continue;
            }
            let (was, then) = (self.out(lamp, &before, t), self.out(lamp, &after, t));
            if (was - then).abs() < 1e-6 {
                continue; // it was not seen
            }
            // The one you saw sets the time: the highest priority, and there the longest.
            let mut of: Vec<(&Look, f64)> = going
                .iter()
                .copied()
                .filter(|(l, _)| l.gives(lamp))
                .collect();
            if of.is_empty() {
                of = going.clone();
            }
            let top = of.iter().map(|(l, _)| l.prio).max().unwrap_or(0);
            let mut time = of
                .iter()
                .filter(|(l, _)| l.prio == top)
                .map(|g| g.1)
                .fold(0.0, f64::max);
            let mut prio = top;
            let running = self.glides[lamp].filter(|g| g.left(t) > 0.0);
            if let Some(g) = running {
                prio = prio.max(g.prio);
                if self.rules.time == Time::Longest {
                    time = time.max(g.at + g.time - t);
                }
            }
            let from = match self.rules.fault {
                Fault::None => was,
                Fault::FromFull => going
                    .iter()
                    .flat_map(|(l, _)| l.values.iter().map(|v| v.1))
                    .fold(was, f64::max),
                Fault::Forget => live(lamp.min(7), &self.stage(&before, |_, _| true), t),
            };
            self.glides[lamp] = Some(Glide {
                from,
                at: t,
                time,
                prio,
            });
        }
        for &(i, on) in fire {
            after[i] = Some(on);
        }
        self.on = after;
    }
}

impl Look {
    fn gives(&self, lamp: usize) -> bool {
        if lamp == MASTER {
            self.value(&CHANS[1]).is_some()
        } else {
            self.gives_level(lamp)
        }
    }
}
