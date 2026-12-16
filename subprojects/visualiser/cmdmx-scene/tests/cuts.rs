//! Beams cut by trusses: the dark rays in the haze, the pattern on the stage, the pick and its fade.
//! `specs/modules/visualiser.md` VIS-105..107 (V3l). `beam.wesl` and `lit.wesl` mirror these sums.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    air_tubes, cone_span, cut_air, cut_floor, cut_off, falloff, pick_cuts, Cone, Cut, CutList,
    Quality, Ray, Shadow, Stage, Tube, Tubes, CUT_BEAMS, CUT_TUBES, FLOOR_TUBES,
};

type V = [f32; 3];
const LENS: f32 = 0.12;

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
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|c| c / l)
}

/// Trusses along x: (y, z, length).
fn trusses(at: &[(f32, f32, f32)]) -> Tubes {
    let mut s = Stage::new();
    for (n, (y, z, l)) in at.iter().enumerate() {
        let p = format!(
            r#"{{"id":"00000000-0000-4000-8000-{n:012}","name":"","kind":"Truss","at":{{"x":0,"y":{y},"z":{z}}},"length":{l}}}"#
        );
        s.add(serde_json::from_str(&p).unwrap(), None).unwrap();
    }
    s.tubes()
}

fn ray(from: V, dir: V, field: f32) -> Ray {
    Ray {
        from,
        dir: unit(dir),
        angle: field / 1.5,
        field,
        lens: LENS,
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
    }
}

/// The stretch of a view ray inside the beam.
fn span(r: &Ray, reach: f32, eye: V, view: V) -> Option<(f32, f32)> {
    let cone = Cone {
        lens_at: r.from,
        axis: r.dir,
        lens: LENS,
        half: cut_off(r.field).to_radians() / 2.0,
        len: reach,
    };
    cone_span(&cone, eye, view, f32::INFINITY)
}

/// The mean over 1000 points of the ray of what VIS-104 lets through.
fn counted(cuts: &[Cut], w: V, view: V, (t0, t1): (f32, f32)) -> f32 {
    let at = |i: usize| mad(w, t0 + (t1 - t0) * (i as f32 + 0.5) / 1000.0, view);
    let through = |v: V| -> f32 {
        (cuts.iter())
            .map(|c| 1.0 - c.air * c.shadow.shade(v, LENS))
            .product()
    };
    (0..1000).map(|i| through(at(i))).sum::<f32>() / 1000.0
}

/// View rays from in front of the stage, from below and from the side, through the beam's middle.
fn views(r: &Ray, reach: f32) -> Vec<(V, V, (f32, f32))> {
    let mut out = Vec::new();
    for eye in [
        [0.5, -8.0, 1.7],
        [3.0, -1.0, 0.5],
        [9.0, 4.0, 4.0],
        [0.0, 3.0, -0.5],
    ] {
        for i in 1..=12 {
            for j in -3..=3 {
                let along = reach * i as f32 / 12.0;
                let mut p = mad(r.from, along, r.dir);
                p[0] += 0.06 * along * j as f32 / 3.0;
                let view = unit(sub(p, eye));
                if let Some(s) = span(r, reach, eye, view) {
                    out.push((eye, view, s));
                }
            }
        }
    }
    out
}

fn mean(q: [f32; 4]) -> f32 {
    q.iter().sum::<f32>() / 4.0
}

#[test]
fn vis_105_a_tubes_dark_ray_is_the_mean_of_its_shade_along_the_view_ray() {
    let r = ray([0.0, 6.0, 5.0], [0.0, -0.8, -1.0], 25.0);
    let cuts = pick_cuts(trusses(&[(4.6, 3.1, 6.0)]).meeting(&r, 6.4), Quality::Full);
    assert!(cuts.len() > 8);
    let (mut worst, mut darkest) = (0.0_f32, 1.0_f32);
    for (eye, view, s) in views(&r, 6.4) {
        for c in cuts.iter().filter(|c| c.air > 0.0) {
            let w = sub(eye, r.from);
            let one = [Cut { air: 1.0, ..*c }];
            let (is, want) = (
                mean(cut_air(&one, LENS, w, view, s)),
                counted(&one, w, view, s),
            );
            worst = worst.max((is - want).abs());
            darkest = darkest.min(want);
        }
    }
    assert!(worst <= 0.02, "{worst}");
    assert!(darkest < 0.8, "the rays miss the shadows: {darkest}");
}

/// The closed sum takes each quarter of the ray's tubes as if their dark stretches lay anywhere in it
/// (VIS-104's product), so where several lie beside each other in one quarter it is a little too light.
#[test]
fn vis_105_all_the_tubes_of_a_beam_together_along_the_view_ray() {
    let mut off = Vec::new();
    for q in [Quality::Full, Quality::Fast] {
        for field in [8.0, 25.0] {
            let r = ray([0.0, 6.0, 5.0], [0.0, -0.8, -1.0], field);
            let met = trusses(&[(4.6, 3.1, 6.0), (3.2, 1.5, 6.0)]).meeting(&r, 6.4);
            let cuts = pick_cuts(met, q);
            for (eye, view, s) in views(&r, 6.4) {
                let w = sub(eye, r.from);
                let is = mean(cut_air(&cuts, LENS, w, view, s));
                off.push((is - counted(&cuts, w, view, s)).abs());
            }
        }
    }
    off.sort_by(f32::total_cmp);
    assert!(off[off.len() * 97 / 100] <= 0.02, "{off:?}");
    assert!(off[off.len() - 1] <= 0.06, "{off:?}");
}

#[test]
fn vis_105_the_quarters_of_the_ray_hold_the_shadow_where_it_lies() {
    let r = ray([0.0, 6.0, 5.0], [0.0, -0.8, -1.0], 25.0);
    let cuts = pick_cuts(trusses(&[(4.6, 3.1, 6.0)]).meeting(&r, 6.4), Quality::Full);
    let one = [Cut {
        air: 1.0,
        ..cuts[0]
    }];
    for (eye, view, (t0, t1)) in views(&r, 6.4) {
        let w = sub(eye, r.from);
        let dt = (t1 - t0) / 4.0;
        for (i, is) in cut_air(&one, LENS, w, view, (t0, t1)).iter().enumerate() {
            let a = t0 + dt * i as f32;
            let want = counted(&one, w, view, (a, a + dt));
            // Within its stretch the shadow is even, so a quarter is only roughly as dark.
            assert!((is - want).abs() <= 0.3, "quarter {i}: {is}, {want}");
            assert!(
                want < 0.999 || *is > 0.98,
                "quarter {i} has no shadow: {is}"
            );
        }
    }
}

/// Shadows of three level tubes with the strengths given, and the cuts picked from them.
fn picked(strengths: &[f32], q: Quality) -> Vec<Cut> {
    let t = |i: usize| Tube {
        a: [-1.0, 0.01 * i as f32, 3.0],
        b: [1.0, 0.01 * i as f32, 3.0],
        r: 0.03,
    };
    let met = (strengths.iter().enumerate())
        .map(|(i, s)| (*s, Shadow::new(&t(i + 1), [0.0, 0.0, 6.0]).unwrap()))
        .collect();
    pick_cuts(met, q)
}

#[test]
fn vis_105_the_strongest_tubes_are_picked_and_fade_at_the_limit() {
    for (q, n) in [(Quality::Full, 4), (Quality::Fast, 4)] {
        assert_eq!(air_tubes(q), n);
        // The strongest left out is 0.2: as strong, one and a half times and twice as strong.
        let mut s = vec![0.2, 0.2, 0.3, 0.4, 0.1];
        s.resize(5 + n - 3, 0.9);
        let cuts = picked(&s, q);
        assert_eq!(cuts.len(), s.len());
        let air: Vec<f32> = cuts.iter().map(|c| c.air).collect();
        // The strongest first; 0.4 is twice, 0.3 half as much again, 0.2 no more than what is left out.
        assert!(
            air[..n - 2].iter().all(|a| (a - 1.0).abs() < 1e-5),
            "{air:?}"
        );
        assert!((air[n - 2] - 0.5).abs() < 1e-4, "{air:?}");
        assert!(air[n - 1..].iter().all(|a| *a < 1e-4), "{air:?}");
        // Nothing is left out: all have their full shade. On the stage all of them count.
        assert!(picked(&vec![0.1; n], q).iter().all(|c| c.air == 1.0));
        assert!(cuts.iter().all(|c| c.floor == 1.0));
    }
    assert!(picked(&[], Quality::Full).is_empty());
}

#[test]
fn vis_105_a_tube_starts_at_no_strength_at_the_beams_rim() {
    let t = trusses(&[(0.0, 3.0, 10.0)]);
    // The truss's nearest long tube from outside the beam to the middle of it.
    let strongest = |y: f32| {
        let met = t.meeting(&ray([0.0, y, 6.0], [0.0, 0.0, -1.0], 15.0), 6.0);
        met.iter().map(|m| m.0).fold(0.0, f32::max)
    };
    let mut before = 0.0;
    for i in 0..40 {
        let s = strongest(0.8 - 0.015 * i as f32);
        assert!(s >= before - 1e-4 && s - before < 0.1, "{i}: {before} {s}");
        before = s;
    }
    assert_eq!(strongest(0.8), 0.0);
    assert!(before > 0.3, "{before}");
}

// VIS-106: the pattern on the stage.

/// The darkest place across (y) a level pipe's shadow at height `z`, and the light there.
fn darkest(cuts: &[Cut], from: V, z: f32) -> (f32, f32) {
    (-400..400)
        .map(|i| 0.005 * i as f32)
        .map(|y| (y, cut_floor(cuts, sub([0.0, y, z], from), LENS)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

#[test]
fn vis_106_the_shadow_lies_in_line_with_lens_and_tube() {
    let s: Stage = {
        let mut s = Stage::new();
        let p = r#"{"id":"00000000-0000-4000-8000-000000000001","name":"","kind":"Pipe","at":{"x":0,"y":0.3,"z":3},"length":6}"#;
        s.add(serde_json::from_str(p).unwrap(), None).unwrap();
        s
    };
    let from = [0.0, 0.0, 6.0];
    let cuts = pick_cuts(
        s.tubes().meeting(&ray(from, [0.0, 0.1, -1.0], 25.0), 6.1),
        Quality::Fast,
    );
    assert_eq!(cuts.len(), 1);
    // The line from the lens past the pipe: 0.3 m out 3 m down, so 0.6 m on the deck and 0.4 m at 2 m.
    for (z, want) in [(0.0, 0.6), (2.0, 0.4)] {
        let (y, light) = darkest(&cuts, from, z);
        assert!((y - want).abs() < 0.015, "at {z} m: {y}");
        assert!(light < 0.6, "at {z} m: {light}");
    }
    // Over the pipe nothing is darker.
    assert_eq!(darkest(&cuts, from, 3.5).1, 1.0);
}

#[test]
fn vis_106_a_point_lit_by_two_lamps_loses_only_one() {
    let t = trusses(&[(1.0, 3.0, 6.0)]);
    let p = [0.0, 2.0, 0.0];
    let light = |from: V| {
        let r = ray(from, sub(p, from), 25.0);
        let cuts = pick_cuts(t.meeting(&r, 8.0), Quality::Full);
        cut_floor(&cuts, sub(p, from), LENS)
    };
    // Past the truss's long tube (y 0.88, z 2.88), and straight down from the other side.
    let past = light([0.0, 2.0 - 1.12 / 2.88 * 6.0, 6.0]);
    assert!(past < 0.6, "{past}");
    assert_eq!(light([0.0, 3.0, 6.0]), 1.0);
}

#[test]
fn vis_106_more_than_64_tubes_keep_the_strongest() {
    assert_eq!(FLOOR_TUBES, 64);
    let s: Vec<f32> = (0..100).map(|i| 0.01 * (1 + i % 100) as f32).collect();
    let cuts = picked(&s, Quality::Full);
    assert_eq!(cuts.len(), 64);
    // The strongest left out is 0.36: 0.72 and up have their full shade, 0.54 half of it.
    assert!(cuts[..28].iter().all(|c| c.floor > 0.999));
    assert!((cuts[46].floor - 0.5).abs() < 1e-3, "{}", cuts[46].floor);
    assert!(
        (cuts[63].floor - 0.01 / 0.36).abs() < 1e-3,
        "{}",
        cuts[63].floor
    );
}

// VIS-107: no jumps, and no cost without trusses.

/// A head that turns about its pivot: the lens 0.2 m from it, as a mover's.
fn swept(field: f32, at: &[(f32, f32, f32)], q: Quality) -> (usize, f32, f32) {
    let tubes = trusses(at);
    let deck: Vec<V> = (0..40)
        .flat_map(|i| [-0.9, -0.5, -0.2, 0.0, 0.1, 0.4].map(|x| [x, 0.1 * i as f32 - 1.0, 0.0]))
        .collect();
    let eye = [3.5, -0.5, 1.5];
    let views: Vec<V> = (0..7)
        .flat_map(|i| (0..8).flat_map(move |j| (0..4).map(move |k| (i, j, k))))
        .map(|(i, j, k)| {
            [
                -0.6 + 0.2 * i as f32,
                0.4 + 0.7 * j as f32,
                0.2 + 1.1 * k as f32,
            ]
        })
        .map(|p| unit(sub(p, eye)))
        .collect();
    // Far enough off for more tubes in the narrow beam than either limit.
    let (pivot, first) = ([0.0, 8.9, 7.2], 32.0);
    let (mut most, mut full) = (0, 0.0_f32);
    let mut steps: Vec<Vec<f32>> = Vec::new();
    for s in 0..=200 {
        let a = (first + 0.1 * s as f32).to_radians();
        let dir = [0.0, -a.sin(), -a.cos()];
        let r = ray(mad(pivot, 0.2, dir), dir, field);
        let reach = r.from[2] / a.cos() * 1.4;
        let met = tubes.meeting(&r, reach);
        most = most.max(met.len());
        let cuts = pick_cuts(met, q);
        let lit = |p: V| {
            let v = sub(p, r.from);
            let along = dot(v, r.dir);
            if along <= 0.0 {
                return 0.0;
            }
            let side = (dot(v, v) - along * along).max(0.0).sqrt();
            let half = (cut_off(field).to_radians() / 2.0).tan();
            falloff(
                side / (LENS / 2.0 + along * half) * cut_off(field) / 2.0,
                r.angle,
                field,
            )
        };
        // On the deck, of full light 1; along the view rays the light of each quarter.
        let mut now: Vec<f32> = (deck.iter())
            .map(|p| lit(*p) * cut_floor(&cuts, sub(*p, r.from), LENS))
            .collect();
        for view in &views {
            // The deck hides what lies under it.
            let far = if view[2] < 0.0 {
                -eye[2] / view[2]
            } else {
                f32::INFINITY
            };
            let inside = span(&r, reach, eye, *view)
                .map(|(a, b)| (a, b.min(far)))
                .filter(|(a, b)| b > a);
            let Some((t0, t1)) = inside else {
                now.push(0.0);
                continue;
            };
            let dt = (t1 - t0) / 40.0;
            let mut light = [0.0_f32; 4];
            for i in 0..40 {
                let p = mad(eye, t0 + dt * (i as f32 + 0.5), *view);
                light[i / 10] += lit(p) * dt;
            }
            let sum: f32 = light.iter().sum();
            full = full.max(sum);
            let through = cut_air(&cuts, LENS, sub(eye, r.from), *view, (t0, t1));
            now.push(match q {
                Quality::Full => light.iter().zip(through).map(|(l, t)| l * t).sum(),
                Quality::Fast => sum * mean(through),
            });
        }
        steps.push(now);
    }
    let (mut on_deck, mut in_air) = (0.0_f32, 0.0_f32);
    for w in steps.windows(2) {
        for (i, (a, b)) in w[0].iter().zip(&w[1]).enumerate() {
            if i < deck.len() {
                on_deck = on_deck.max((a - b).abs());
            } else {
                in_air = in_air.max((a - b).abs() / full);
            }
        }
    }
    (most, on_deck, in_air)
}

#[test]
fn vis_107_a_head_that_sweeps_past_trusses_changes_the_light_evenly() {
    for at in [
        &[(5.0, 2.8, 3.0)][..],
        &[(5.0, 2.8, 3.0), (5.9, 3.4, 3.0)][..],
    ] {
        for field in [8.0, 25.0] {
            for q in [Quality::Full, Quality::Fast] {
                let (most, deck, air) = swept(field, at, q);
                assert!(most > air_tubes(Quality::Full), "{most} tubes");
                assert!(deck <= 0.05, "{deck} on the deck");
                assert!(air <= 0.05, "{air} in the air");
            }
        }
    }
}

#[test]
fn vis_107_without_trusses_there_are_no_tubes() {
    let mut s = Stage::new();
    let p = r#"{"id":"00000000-0000-4000-8000-000000000001","name":"","kind":"Deck","at":{"x":0,"y":0,"z":-1},"width":8,"depth":6,"height":1}"#;
    s.add(serde_json::from_str(p).unwrap(), None).unwrap();
    let r = ray([0.0, 3.0, 5.0], [0.0, 0.0, -1.0], 25.0);
    let cuts = pick_cuts(s.tubes().meeting(&r, 5.0), Quality::Full);
    assert!(cuts.is_empty());
    let w = [0.0, -11.0, -3.0];
    assert_eq!(
        cut_air(&cuts, LENS, w, [0.0, 1.0, 0.0], (10.0, 12.0)),
        [1.0; 4]
    );
    assert_eq!(cut_floor(&cuts, [0.0, 0.0, -5.0], LENS), 1.0);
    let mut list = CutList::default();
    assert_eq!(list.add(cuts), None);
    assert!(list.beams.is_empty() && list.cuts.is_empty());
}

#[test]
fn vis_107_when_the_list_is_full_the_last_beams_go_uncut() {
    // Full of tubes: a beam goes in whole or not at all.
    let cuts = picked(&[0.5; 60], Quality::Full);
    let mut list = CutList::default();
    let fits = CUT_TUBES / 60;
    assert!(fits < CUT_BEAMS);
    for i in 0..fits + 5 {
        let want = (i < fits).then_some(i);
        assert_eq!(list.add(cuts.clone()), want, "beam {i}");
    }
    assert_eq!(list.cuts.len(), fits * 60);
    assert_eq!(list.beams[fits - 1], ((fits - 1) * 60, 60));
    // Full of beams.
    let mut list = CutList::default();
    let one = picked(&[0.5], Quality::Full);
    for i in 0..CUT_BEAMS + 5 {
        let want = (i < CUT_BEAMS).then_some(i);
        assert_eq!(list.add(one.clone()), want, "beam {i}");
    }
}
