//! VIS-103..105: the round bars of trusses and pipes, how dark the shadow of one is from a lens, and
//! which of them meet a beam. Pure; plan coordinates, metres. The shader gets the numbers of [`Shadow`].

use crate::{cut_off, Quality, Ray};

type V = [f32; 3];

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// a + k * b
fn mad(a: V, k: f32, b: V) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// `a` as a unit vector; `None` when it has no length.
fn unit(a: V) -> Option<V> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-9).then(|| a.map(|c| c / l))
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// VIS-104: a round bar from `a` to `b`, `r` thick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tube {
    pub a: V,
    pub b: V,
    pub r: f32,
}

/// VIS-104: a tube seen from a lens centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// The normal of the plane through the lens and the tube.
    pub across: V,
    /// `(p - lens) . depth` is how many times as far off as the tube `p` lies.
    pub depth: V,
    pub along: V,
    pub start: f32,
    pub len: f32,
    pub r: f32,
    /// 1, going to 0 as the tube reaches the middle of the lens.
    pub full: f32,
}

impl Shadow {
    /// `None` when the tube reaches the middle of the lens, or is flat or without length.
    pub fn new(tube: &Tube, lens_at: V) -> Option<Shadow> {
        let (w, d) = (sub(tube.a, lens_at), sub(tube.b, tube.a));
        let across = unit(cross(w, mad(w, 1.0, d)))?;
        let mut m = unit(cross(d, across))?;
        let mut dist = dot(w, m);
        if dist < 0.0 {
            m = m.map(|c| -c);
            dist = -dist;
        }
        let dd = dot(d, d);
        let x = (-dot(w, d) / dd).clamp(0.0, 1.0);
        let q = mad(w, x, d);
        let full = ((dot(q, q).sqrt() / tube.r - 1.0) * 4.0).clamp(0.0, 1.0);
        if !(full > 0.0 && dist >= 1e-4) {
            return None;
        }
        let along = unit(d)?;
        Some(Shadow {
            across,
            depth: m.map(|c| c / dist),
            along,
            start: dot(w, along),
            len: dd.sqrt(),
            r: tube.r,
            full,
        })
    }

    /// How dark the shadow is at `v` (a point less the lens centre), 0..1; `lens` is the lens diameter.
    pub fn shade(&self, v: V, lens: f32) -> f32 {
        let k = dot(v, self.depth);
        if k.is_nan() || k <= 1.0 {
            return 0.0;
        }
        let soft = (lens / 2.0 * (k - 1.0)).max(1e-4);
        let edge = |x: f32| smooth(x / (2.0 * soft) + 0.5);
        let (d, h) = (dot(v, self.across), self.r * k);
        let e = dot(v, self.along) - k * self.start;
        self.full * (edge(d + h) - edge(d - h)) * (edge(e) - edge(e - k * self.len))
    }
}

/// VIS-104: what several shades let through together.
pub fn let_through(shades: impl IntoIterator<Item = f32>) -> f32 {
    shades.into_iter().map(|s| 1.0 - s).product()
}

/// A tube with a ball around it.
#[derive(Debug, Clone, Copy)]
struct Ball {
    tube: Tube,
    mid: V,
    ball: f32,
}

#[derive(Debug, Clone)]
struct Group {
    mid: V,
    ball: f32,
    tubes: Vec<Ball>,
}

/// VIS-105: the stage's tubes in groups, each with a ball around it, so a beam skips most of a long truss.
#[derive(Debug, Clone, Default)]
pub struct Tubes(Vec<Group>);

impl Tubes {
    /// Per part: its first four tubes are one group, the rest groups of 32.
    pub(crate) fn new(parts: impl IntoIterator<Item = Vec<Tube>>) -> Tubes {
        let mut groups = Vec::new();
        for tubes in parts {
            let (first, rest) = tubes.split_at(tubes.len().min(4));
            for chunk in std::iter::once(first).chain(rest.chunks(32)) {
                let balls: Vec<Ball> = chunk
                    .iter()
                    .map(|t| {
                        let d = sub(t.b, t.a);
                        Ball {
                            tube: *t,
                            mid: mad(t.a, 0.5, d),
                            ball: dot(d, d).sqrt() / 2.0 + t.r,
                        }
                    })
                    .collect();
                if balls.is_empty() {
                    continue;
                }
                let n = balls.len() as f32;
                let sum = balls.iter().fold([0.0; 3], |s, b| mad(s, 1.0, b.mid));
                let mid = sum.map(|c| c / n);
                let ball = (balls.iter())
                    .map(|b| {
                        let o = sub(b.mid, mid);
                        dot(o, o).sqrt() + b.ball
                    })
                    .fold(0.0, f32::max);
                groups.push(Group {
                    mid,
                    ball,
                    tubes: balls,
                });
            }
        }
        Tubes(groups)
    }

    /// The tubes that meet the beam's cut-off cone between the lens and `reach` m along it, each with its
    /// strength (0..1, above 0), in no order.
    pub fn meeting(&self, ray: &Ray, reach: f32) -> Vec<(f32, Shadow)> {
        let r0 = ray.lens / 2.0;
        let tan = (cut_off(ray.field).to_radians() / 2.0).tan();
        let sec = (1.0 + tan * tan).sqrt();
        let near = |mid: V, ball: f32| {
            let w = sub(mid, ray.from);
            let al = dot(w, ray.dir);
            let off2 = dot(w, w) - al * al;
            let wide = r0 + al.max(0.0) * tan + ball * sec;
            al > -ball && al < reach + ball && off2.max(0.0).sqrt() < wide
        };
        let mut out = Vec::new();
        for g in self.0.iter().filter(|g| near(g.mid, g.ball)) {
            for b in g.tubes.iter().filter(|b| near(b.mid, b.ball)) {
                let Some(shadow) = Shadow::new(&b.tube, ray.from) else {
                    continue;
                };
                let s = strength(&b.tube, &shadow, ray, reach, [r0, tan, sec]);
                if s > 0.0 {
                    out.push((s, shadow));
                }
            }
        }
        out
    }
}

/// How strongly the tube shades the beam: how deep in it, and how dark at the beam's end. `cone` is
/// the lens radius, the cone's tangent and secant.
fn strength(t: &Tube, shadow: &Shadow, ray: &Ray, reach: f32, cone: [f32; 3]) -> f32 {
    let [r0, tan, sec] = cone;
    let (w, d) = (sub(t.a, ray.from), sub(t.b, t.a));
    let (wa, da) = (dot(w, ray.dir), dot(d, ray.dir));
    // Clip to 0 <= al <= reach.
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    if da.abs() < 1e-9 {
        if wa < 0.0 || wa > reach {
            return 0.0;
        }
    } else {
        let (x0, x1) = (-wa / da, (reach - wa) / da);
        lo = lo.max(x0.min(x1));
        hi = hi.min(x0.max(x1));
        if lo > hi {
            return 0.0;
        }
    }
    let g = r0 + t.r * sec;
    let deep = |x: f32| {
        let p = mad(w, x, d);
        let al = wa + x * da;
        let wide = g + al * tan;
        1.0 - (dot(p, p) - al * al) / (wide * wide)
    };
    let a = dot(d, d) - da * da * (1.0 + tan * tan);
    let b = dot(w, d) - wa * da - (g + wa * tan) * da * tan;
    let mut best = deep(lo).max(deep(hi));
    if a.abs() > 1e-9 {
        best = best.max(deep((-b / a).clamp(lo, hi)));
    }
    if best <= 0.0 {
        return 0.0;
    }
    let dist = 1.0 / dot(shadow.depth, shadow.depth).sqrt();
    let k = (reach / dist).max(1.001);
    best * (t.r * k / (r0 * (k - 1.0)).max(1e-4)).min(1.0) * shadow.full
}

/// VIS-106: the tubes that count on the stage, per beam.
pub const FLOOR_TUBES: usize = 64;
/// VIS-107: beams and tubes the window's list holds; `cuts.rs` makes its buffer this size.
pub const CUT_BEAMS: usize = 1024;
pub const CUT_TUBES: usize = 16384;
// VIS-105: the tubes that count in the air, per quality. Full had eight until the run of VZB-45: 36 spots
// with gobos in four views fell to 28 frames a second, under VIS-108's 30.
const AIR_FULL: usize = 4;
const AIR_FAST: usize = 4;

/// VIS-105: how many tubes count in the air of a beam.
pub fn air_tubes(q: Quality) -> usize {
    match q {
        Quality::Full => AIR_FULL,
        Quality::Fast => AIR_FAST,
    }
}

/// VIS-105, VIS-106: a picked tube, and how much of its shade counts in the air and on the stage (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub shadow: Shadow,
    pub air: f32,
    pub floor: f32,
}

/// VIS-105, VIS-106: the strongest of the tubes `meeting` found, strongest first, at most `FLOOR_TUBES`. At a
/// limit a tube fades: its full weight at twice the strength of the strongest left out, none at the same.
pub fn pick(mut met: Vec<(f32, Shadow)>, q: Quality) -> Vec<Cut> {
    met.sort_by(|a, b| b.0.total_cmp(&a.0));
    let weight = |s: f32, i: usize, n: usize| {
        if i >= n {
            return 0.0;
        }
        met.get(n)
            .map_or(1.0, |out| (s / out.0.max(1e-9) - 1.0).clamp(0.0, 1.0))
    };
    (met.iter().take(FLOOR_TUBES).enumerate())
        .map(|(i, (s, shadow))| Cut {
            shadow: *shadow,
            air: weight(*s, i, air_tubes(q)),
            floor: weight(*s, i, FLOOR_TUBES),
        })
        .collect()
}

/// VIS-106: what the picked tubes let through of a lamp's light at `v`, a point less the lens centre.
pub fn cut_floor(cuts: &[Cut], v: V, lens: f32) -> f32 {
    let_through(cuts.iter().map(|c| c.floor * c.shadow.shade(v, lens)))
}

/// VIS-105: the part of a soft edge that counts in the dark stretch: its far tail is nearly no shade, so
/// the stretch ends half way out. With all of it, a quarter that only holds a tail would get the stretch's
/// mean. `beam.wesl`'s `CORE` is the same.
const CORE: f32 = 0.5;
// Four-point Gauss-Legendre on 0..1: places and weights.
#[allow(clippy::excessive_precision)]
const GAUSS: [(f32, f32); 4] = [
    (0.06943184, 0.17392742),
    (0.33000948, 0.32607258),
    (0.66999052, 0.32607258),
    (0.93056816, 0.17392742),
];

/// VIS-105: what the tubes let through in each quarter of the view ray's stretch `t0..t1`; `w` is the
/// eye less the lens centre. The twin of `beam.wesl`'s `cut_air`: [`Shadow::shade`] along the ray is made of
/// lines of `t`, so each tube's dark stretch is cut out by half lines and its mean taken by Gauss.
pub fn cut_air(cuts: &[Cut], lens: f32, w: V, ray: V, (t0, t1): (f32, f32)) -> [f32; 4] {
    let mut out = [1.0_f32; 4];
    let dt = (t1 - t0) / 4.0;
    if dt <= 0.0 {
        return out;
    }
    for c in cuts.iter().filter(|c| c.air > 0.0) {
        let s = &c.shadow;
        // Lines x0 + x1 t of the point w + t ray.
        let k = (dot(w, s.depth), dot(ray, s.depth));
        let d = (dot(w, s.across), dot(ray, s.across));
        let e = (
            dot(w, s.along) - k.0 * s.start,
            dot(ray, s.along) - k.1 * s.start,
        );
        let soft = (lens / 2.0 * (k.0 - 1.0) * CORE, lens / 2.0 * k.1 * CORE);
        let wide = (s.r * k.0 + soft.0, s.r * k.1 + soft.1);
        let halves = [
            (k.0 - 1.0, k.1),
            (wide.0 - d.0, wide.1 - d.1),
            (wide.0 + d.0, wide.1 + d.1),
            (e.0 + soft.0, e.1 + soft.1),
            (k.0 * s.len - e.0 + soft.0, k.1 * s.len - e.1 + soft.1),
        ];
        let (lo, hi) = halves.iter().fold((t0, t1), |(lo, hi), (a, b)| {
            let b = if b.abs() < 1e-9 { 1e-9 } else { *b };
            let q = -a / b;
            if b > 0.0 {
                (lo.max(q), hi)
            } else {
                (lo, hi.min(q))
            }
        });
        if hi <= lo {
            continue;
        }
        let mean: f32 = (GAUSS.iter())
            .map(|(x, wt)| wt * s.shade(mad(w, lo + (hi - lo) * x, ray), lens))
            .sum();
        for (i, o) in out.iter_mut().enumerate() {
            let a = t0 + dt * i as f32;
            let share = ((hi.min(a + dt) - lo.max(a)) / dt).clamp(0.0, 1.0);
            *o *= 1.0 - c.air * mean * share;
        }
    }
    out
}

/// VIS-107: the cuts of every beam the window has, in one list: per beam its first cut and how many.
#[derive(Debug, Clone, Default)]
pub struct CutList {
    pub beams: Vec<(usize, usize)>,
    pub cuts: Vec<Cut>,
}

impl CutList {
    /// A beam's cuts: its number in the list. `None` when it has none, or the list is full of beams or tubes.
    pub fn add(&mut self, cuts: Vec<Cut>) -> Option<usize> {
        if cuts.is_empty()
            || self.beams.len() >= CUT_BEAMS
            || self.cuts.len() + cuts.len() > CUT_TUBES
        {
            return None;
        }
        self.beams.push((self.cuts.len(), cuts.len()));
        self.cuts.extend(cuts);
        Some(self.beams.len() - 1)
    }
}
