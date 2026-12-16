//! Beams cut by trusses and pipes: the tubes, how dark their shadows are and which meet a beam.
//! `specs/modules/visualiser.md` VIS-103, VIS-104 (V3l). Plan coordinates, metres.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{cut_off, Part, Ray, Shadow, Stage, Tube};

const DOWN: [f32; 3] = [0.0, 0.0, -1.0];
const BACK: [f32; 3] = [0.0, 1.0, 0.0];

type V = [f32; 3];

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// a + k * b
fn mad(a: V, k: f32, b: V) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}
fn sub(a: V, b: V) -> V {
    mad(a, -1.0, b)
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    let l = len(a);
    a.map(|c| c / l)
}

fn part(n: u32, fields: &str) -> Part {
    serde_json::from_str(&format!(
        r#"{{"id":"00000000-0000-4000-8000-{n:012}","name":"P{n}",{fields}}}"#
    ))
    .unwrap()
}

fn stage_of(parts: &[&str]) -> Stage {
    let mut s = Stage::new();
    for (n, p) in parts.iter().enumerate() {
        s.add(part(n as u32 + 1, p), None).unwrap();
    }
    s
}

const DECK: &str = r#""kind":"Deck","at":{"x":0,"y":0,"z":-1},"width":12,"depth":9,"height":1"#;
const TRUSS: &str = r#""kind":"Truss","at":{"x":0,"y":3,"z":3},"length":6"#;

// VIS-103: a beam goes on past a truss or a pipe.

#[test]
fn vis_103_a_beam_straight_through_a_truss_ends_on_the_deck() {
    let s = stage_of(&[DECK, TRUSS]);
    let (t, n) = s.end([0.0, 3.0, 6.0], DOWN);
    assert!((t - 6.0).abs() < 1e-4 && n == [0.0, 0.0, 1.0], "{t} {n:?}");
    // The truss is still there for a click and the assistant.
    assert!(s.hit([0.0, 3.0, 6.0], DOWN).unwrap().t < 3.0);
}

#[test]
fn vis_103_a_beam_through_a_pipe_ends_on_the_back_wall() {
    let s = stage_of(&[
        r#""kind":"Room","at":{"x":0,"y":0,"z":-1},"width":16,"depth":10,"height":8"#,
        r#""kind":"Pipe","at":{"x":0,"y":8,"z":2},"length":6"#,
    ]);
    let (t, n) = s.end([0.0, 2.0, 2.0], BACK);
    assert!((t - 8.0).abs() < 1e-3 && n[1] < -0.9, "{t} {n:?}");
}

#[test]
fn vis_103_every_other_kind_ends_a_beam_as_before() {
    // A screen in front of a truss, and the same behind one.
    let screen = r#""kind":"Screen","at":{"x":0,"y":2,"z":0},"width":4,"height":6"#;
    let (t, _) = stage_of(&[DECK, TRUSS, screen]).end([0.0, -2.0, 3.0], BACK);
    assert!((t - 4.0).abs() < 1e-3, "in front of the truss: {t}");
    let behind = r#""kind":"Screen","at":{"x":0,"y":5,"z":0},"width":4,"height":6"#;
    let (t, _) = stage_of(&[DECK, TRUSS, behind]).end([0.0, -2.0, 3.0], BACK);
    assert!((t - 7.0).abs() < 1e-3, "behind the truss: {t}");
    for kind in [
        r#""kind":"Box","at":{"x":0,"y":2,"z":0},"width":4,"depth":1,"height":6"#,
        r#""kind":"LedWall","at":{"x":0,"y":2,"z":0},"width":4,"height":6"#,
        r#""kind":"Stairs","at":{"x":0,"y":2,"z":0},"width":4,"depth":1,"height":6,"steps":1"#,
    ] {
        let s = stage_of(&[DECK, kind]);
        let (t, n) = s.end([0.0, -2.0, 3.0], BACK);
        let h = s.hit([0.0, -2.0, 3.0], BACK).unwrap();
        assert_eq!((t, n), (h.t, h.normal), "{kind}");
        assert!((t - 4.0).abs() < 1e-3, "{kind}: {t}");
    }
}

// VIS-104: the tubes, and how dark a tube's shadow is.

/// The distance of `p` to the segment of the tube.
fn off(t: &Tube, p: V) -> f32 {
    let (d, w) = (sub(t.b, t.a), sub(p, t.a));
    len(mad(w, -(dot(w, d) / dot(d, d)).clamp(0.0, 1.0), d))
}

#[test]
fn vis_104_a_truss_is_its_four_long_tubes_and_its_diagonals_as_drawn() {
    let p = part(
        1,
        r#""kind":"Truss","at":{"x":1,"y":2,"z":4},"rot":30,"tilt":20,"roll":10,"length":3,"size":0.3"#,
    );
    let tubes = p.tubes();
    // Four long tubes and a zig-zag of ten bays on each of the four faces.
    assert_eq!(tubes.len(), 4 + 4 * 10);
    assert_eq!(
        tubes.iter().filter(|t| len(sub(t.b, t.a)) > 2.99).count(),
        4
    );
    // Every drawn point lies on a tube, and every tube has drawn points along it.
    let at = |v: V| {
        let q = cmdmx_scene::orient(p.rot, p.tilt, p.roll, v);
        [p.at.x + q[0], p.at.y + q[1], p.at.z + q[2]]
    };
    let drawn: Vec<V> = p.triangles().0.into_iter().map(at).collect();
    for v in &drawn {
        assert!(
            tubes.iter().any(|t| off(t, *v) < 1.5 * t.r),
            "{v:?} is on no tube"
        );
    }
    for t in &tubes {
        for end in [t.a, t.b] {
            assert!(
                drawn.iter().any(|v| len(sub(*v, end)) < 1.5 * t.r),
                "{t:?} is not drawn"
            );
        }
    }
    // As wide as the drawn square bar looks from its sides and its corners, on average.
    let chord = tubes.iter().map(|t| t.r).fold(0.0, f32::max);
    assert!((0.025..0.0354).contains(&chord), "{chord}");
}

#[test]
fn vis_104_a_pipe_is_one_tube_and_the_other_kinds_have_none() {
    let p = part(
        1,
        r#""kind":"Pipe","at":{"x":0,"y":1,"z":4},"rot":90,"length":4,"diameter":0.1"#,
    );
    let t = p.tubes();
    assert_eq!(t.len(), 1);
    assert!((t[0].r - 0.05).abs() < 1e-6);
    let mut ends = [t[0].a, t[0].b];
    ends.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert!(len(sub(ends[0], [0.0, -1.0, 4.0])) < 1e-4, "{ends:?}");
    assert!(len(sub(ends[1], [0.0, 3.0, 4.0])) < 1e-4, "{ends:?}");
    assert!(part(2, DECK).tubes().is_empty());
    // FIX-50's shortest truss: its long tubes only.
    let short = r#""kind":"Truss","at":{"x":0,"y":0,"z":4},"length":0.01"#;
    assert_eq!(part(3, short).tubes().len(), 4);
}

/// The share of 400 points of a lens (round, `lens` wide, facing along `axis`) from which the tube
/// hides `p`.
fn counted(t: &Tube, lens_at: V, axis: V, lens: f32, p: V) -> f32 {
    let e1 = unit(cross(axis, [0.3, 0.5, 0.8]));
    let e2 = cross(axis, e1);
    let hidden = (0..400)
        .filter(|i| {
            let r = lens / 2.0 * ((*i as f32 + 0.5) / 400.0).sqrt();
            let (s, c) = (*i as f32 * 2.399_963).sin_cos();
            let q = mad(mad(lens_at, r * c, e1), r * s, e2);
            // The line of sight from q to p against the tube: the nearest the two lines come.
            let (d1, d2, w) = (sub(p, q), sub(t.b, t.a), sub(q, t.a));
            let n = cross(d1, d2);
            let k = dot(cross(d2, w), n) / dot(n, n);
            let x = dot(mad(w, k, d1), d2) / dot(d2, d2);
            (dot(w, n) / len(n)).abs() < t.r && (0.0..=1.0).contains(&k) && (0.0..=1.0).contains(&x)
        })
        .count();
    hidden as f32 / 400.0
}

#[test]
fn vis_104_the_shade_is_the_share_of_the_lens_the_tube_hides() {
    let lens_at = [0.5, 1.0, 6.0];
    // (the tube's radius, how far under the lens, how far off its axis, its slope)
    for (what, r, under, slope) in [
        ("thin and near", 0.0266, 0.4, 0.0),
        ("thin and far", 0.0266, 3.5, 0.0),
        ("a diagonal", 0.0133, 2.0, 0.7),
        ("thicker than the lens", 0.15, 1.5, 0.0),
    ] {
        let mid = [0.52, 1.03, 6.0 - under];
        let d = unit([0.9, 0.3, slope]);
        let tube = Tube {
            a: mad(mid, -0.6, d),
            b: mad(mid, 0.6, d),
            r,
        };
        let s = Shadow::new(&tube, lens_at).unwrap();
        let mut most = 0.0_f32;
        // Points across the shadow, at two distances behind the tube.
        for behind in [0.5, 2.0] {
            for i in -20..=20 {
                for j in -4..=4 {
                    let p = [
                        0.5 + 0.1 * j as f32,
                        1.0 + 0.03 * i as f32,
                        6.0 - under - 0.45 - behind,
                    ];
                    let (is, want) = (
                        s.shade(sub(p, lens_at), 0.12),
                        counted(&tube, lens_at, DOWN, 0.12, p),
                    );
                    assert!((is - want).abs() <= 0.1, "{what} at {p:?}: {is}, {want}");
                    most = most.max(want);
                }
            }
        }
        assert!(most > 0.05, "{what}: the points miss the shadow ({most})");
    }
}

/// A level tube along x, `under` m under a lens at (0, 0, 5).
fn level(under: f32, r: f32) -> (Shadow, V) {
    let lens_at = [0.0, 0.0, 5.0];
    let z = 5.0 - under;
    let t = Tube {
        a: [-1.0, 0.0, z],
        b: [1.0, 0.0, z],
        r,
    };
    (Shadow::new(&t, lens_at).unwrap(), lens_at)
}

#[test]
fn vis_104_nothing_in_front_of_the_tube_is_shaded() {
    let (s, lens_at) = level(2.0, 0.03);
    for z in [4.9, 4.0, 3.1, 3.03] {
        assert_eq!(s.shade(sub([0.0, 0.0, z], lens_at), 0.12), 0.0, "{z}");
    }
    assert!(s.shade(sub([0.0, 0.0, 2.9], lens_at), 0.12) > 0.9, "behind");
    assert_eq!(s.shade([0.0, 0.0, 1.0], 0.12), 0.0, "behind the lens");
}

#[test]
fn vis_104_the_shadow_ends_softly_at_the_tubes_end() {
    let (s, lens_at) = level(2.0, 0.03);
    // 4 m down everything is twice as far off: the shadow's end lies 2 m out, as soft as its sides.
    let at = |x: f32| s.shade(sub([x, 0.0, 1.0], lens_at), 0.12);
    let full = at(0.0);
    assert!(full > 0.4, "{full}");
    assert_eq!(at(2.1), 0.0, "past its end");
    assert_eq!(at(-2.1), 0.0, "past its other end");
    assert!((at(2.0) - full / 2.0).abs() < 0.01, "half at the end");
    assert!(at(1.97) > at(2.0) && at(2.0) > at(2.03) && at(2.03) > 0.0);
}

#[test]
fn vis_104_what_two_tubes_let_through_multiplies() {
    let (s, lens_at) = level(2.0, 0.03);
    let p = sub([0.0, 0.05, 1.0], lens_at);
    let one = s.shade(p, 0.12);
    assert!((0.1..0.9).contains(&one));
    let two = cmdmx_scene::let_through([&s, &s].into_iter().map(|s| s.shade(p, 0.12)));
    assert!((two - (1.0 - one) * (1.0 - one)).abs() < 1e-6);
    // Two that each let half through let a quarter through: a shade of 0.75.
    assert!((1.0 - cmdmx_scene::let_through([0.5, 0.5]) - 0.75).abs() < 1e-6);
    assert_eq!(cmdmx_scene::let_through([]), 1.0);
}

#[test]
fn vis_104_a_tube_that_reaches_the_middle_of_the_lens_has_no_shade() {
    let lens_at = [0.0, 0.0, 5.0];
    let shade = |dy: f32| {
        let t = Tube {
            a: [-1.0, dy, 5.0],
            b: [1.0, dy, 5.0],
            r: 0.03,
        };
        Shadow::new(&t, lens_at).map_or(0.0, |s| s.shade([0.0, dy * 40.0, -0.01], 0.12))
    };
    assert_eq!(shade(0.0), 0.0, "through the middle");
    assert_eq!(shade(0.029), 0.0, "the middle is inside it");
    assert!(shade(0.1) > 0.0, "beside the middle it has one");
    // It goes out evenly on the way in, so a moving head does not blink.
    let steps: Vec<f32> = (0..60).map(|i| shade(0.029 + 0.0005 * i as f32)).collect();
    for w in steps.windows(2) {
        assert!((w[1] - w[0]).abs() < 0.1, "{steps:?}");
    }
    // A tube that ends before the lens, pointing at its middle, keeps its shade to itself.
    let t = Tube {
        a: [0.0, 0.0, 3.0],
        b: [0.0, 0.0, 2.0],
        r: 0.03,
    };
    let s = Shadow::new(&t, lens_at).map_or(0.0, |s| s.shade([0.0, 0.0, -4.0], 0.12));
    assert!(s.is_finite() && (0.0..=1.0).contains(&s), "{s}");
}

// Which tubes meet a beam (VIS-105's list starts here).

fn ray(from: V, dir: V, field: f32) -> Ray {
    Ray {
        from,
        dir: unit(dir),
        angle: field / 1.3,
        field,
        lens: 0.12,
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
    }
}

#[test]
fn vis_105_every_tube_with_a_shadow_in_the_beam_meets_it() {
    let s = stage_of(&[
        DECK,
        TRUSS,
        r#""kind":"Truss","at":{"x":1,"y":4,"z":2},"rot":70,"tilt":15,"length":5"#,
        r#""kind":"Pipe","at":{"x":0,"y":2,"z":1.5},"length":8"#,
    ]);
    let all: Vec<Tube> = s.parts().iter().flat_map(Part::tubes).collect();
    let tubes = s.tubes();
    for (dir, field) in [
        ([0.1, 0.0, -1.0], 8.0),
        ([0.0, 0.3, -1.0], 25.0),
        ([-0.4, 0.2, -1.0], 50.0),
    ] {
        let r = ray([0.0, 3.0, 6.0], dir, field);
        let reach = 9.0;
        let met = tubes.meeting(&r, reach);
        assert!(met.iter().all(|m| m.0 > 0.0 && m.0 <= 1.0));
        let tan = (cut_off(field).to_radians() / 2.0).tan();
        let mut wanted = 0;
        for t in &all {
            let Some(shadow) = Shadow::new(t, r.from) else {
                continue;
            };
            // Whether it shades any point inside the beam, counted on a grid.
            let e1 = unit(cross(r.dir, [0.3, 0.5, 0.8]));
            let e2 = cross(r.dir, e1);
            let shades = (1..=40).any(|i| {
                let along = reach * i as f32 / 40.0;
                (0..12).any(|j| {
                    (0..48).any(|k| {
                        let w = (0.06 + along * tan) * 0.99 * j as f32 / 11.0;
                        let (sn, c) = (k as f32 * std::f32::consts::TAU / 48.0).sin_cos();
                        let v = mad(mad(r.dir.map(|x| x * along), w * c, e1), w * sn, e2);
                        shadow.shade(v, 0.12) > 0.02
                    })
                })
            });
            if shades {
                wanted += 1;
                assert!(
                    met.iter().any(|m| m.1 == shadow),
                    "{t:?} shades the beam {dir:?} {field} and is not met"
                );
            }
        }
        assert!(wanted > 3, "{wanted}");
        assert!(met.len() < all.len() / 2, "{} of {}", met.len(), all.len());
    }
}

#[test]
fn vis_105_a_tube_outside_the_beam_does_not_meet_it() {
    let s = stage_of(&[DECK, TRUSS]);
    let t = s.tubes();
    // Beside the truss, above it looking up, and a truss behind the lamp.
    assert!(t.meeting(&ray([0.0, 6.0, 6.0], DOWN, 25.0), 6.0).is_empty());
    let up = ray([0.0, 3.0, 4.0], [0.0, 0.0, 1.0], 25.0);
    assert!(t.meeting(&up, 30.0).is_empty());
    // A truss past the beam's end.
    let high = ray([0.0, 3.0, 6.0], DOWN, 25.0);
    assert!(t.meeting(&high, 2.0).is_empty() && !t.meeting(&high, 6.0).is_empty());
    assert!(stage_of(&[DECK]).tubes().meeting(&high, 6.0).is_empty());
}
