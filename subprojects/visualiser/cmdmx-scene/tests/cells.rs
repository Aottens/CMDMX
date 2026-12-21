//! Cells as the fixture is built: `specs/modules/visualiser.md` VIS-72..74 (V3f).
//! The lens's own plane: x the body's left-to-right axis (cell 1 of a line on the left as the
//! audience sees it at rot 0), y the body's own +y; the top as the audience sees it is -y.
//! The GDTF test file is `tests/fixtures/gdtf/viz-cells` (written for this project).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::io::{Cursor, Write};

use cmdmx_scene::gdtf::read;
use cmdmx_scene::{
    aim, lay_cells, mix, mover_lens, orient, pool_radius, CellLens, Deck, Head, Kind, Layout,
    LensShape, Light, Ray, Scene, Shutter, Source,
};
use serde_json::{json, Value};

const CELLS: &str = include_str!("../../../../tests/fixtures/gdtf/viz-cells/description.xml");
const MOVER: &str = include_str!("../../../../tests/fixtures/gdtf/viz-mover/description.xml");
const PIXEL_BAR: &str = include_str!("../../../../tests/fixtures/gdtf/pixel-bar/description.xml");
const KEY: &str = "Colourmotion Test/Viz Test Cells";
const AT: [f32; 3] = [0.0, 2.0, 4.0];

/// A `.gdtf` archive holding `description.xml` only (the test files' models are primitives).
fn gdtf(xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("description.xml", stored).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn assert_near(got: [f32; 3], want: [f32; 3], what: &str) {
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "{what}: got {got:?}, want {want:?}"
    );
}

fn plus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// One fixture of `kind` with `cells` cells, hung at [`AT`] turned by `rot`, with `place` extras.
fn scene_with(kind: &str, cells: u32, rot: f32, extra: Value) -> Scene {
    let mut place = json!({"x": AT[0], "y": AT[1], "z": AT[2], "rot": rot});
    if let (Some(p), Some(e)) = (place.as_object_mut(), extra.as_object()) {
        p.extend(e.clone());
    }
    let f = json!({"id": 1, "number": 101, "name": "", "kind": kind, "cells": cells,
                   "parked": false, "universe": 1, "address": 1, "profile": KEY,
                   "mode": "Standard", "place": place});
    let mut s = Scene::new(Deck::default());
    assert!(s
        .apply(&json!({"v": 1, "type": "snapshot", "fixtures": [f]}).to_string())
        .faults
        .is_empty());
    s
}

fn scene(kind: &str, cells: u32) -> Scene {
    scene_with(kind, cells, 0.0, json!({}))
}

/// As [`scene`], drawn from the GDTF file `xml`.
fn gdtf_scene(xml: &str, kind: &str, cells: u32) -> Scene {
    let mut s = scene(kind, cells);
    s.set_gdtf(KEY, Ok(gdtf(xml)));
    assert!(s.fixture3d(1).is_some(), "the file is read");
    s
}

fn output(s: &mut Scene, entries: Vec<Value>) {
    s.apply(&json!({"v": 1, "type": "output", "fixtures": entries}).to_string());
}

/// Every head of body 0 (its own and its cells') at this pan, tilt and zoom.
fn turn_head(s: &mut Scene, pan: f32, tilt: f32, zoom: f32) {
    let head = Head {
        i: 1.0,
        rgb: [1.0, 1.0, 1.0],
        pan,
        tilt,
        zoom,
        shutter: Shutter::Open,
        gobo: None,
    };
    let b = &mut s.bodies[0];
    b.head = Some(head);
    for c in &mut b.cells {
        c.head = Some(head);
    }
}

fn ray(s: &Scene, source: Source) -> Ray {
    s.ray(0, source)
        .unwrap_or_else(|| panic!("no ray for {source:?}"))
}

fn assert_ring(got: &LensShape, inner: f32, outer: f32) {
    match got {
        LensShape::Ring { inner: i, outer: o } => assert!(
            close(*i, inner) && close(*o, outer),
            "ring {i}..{o}, want {inner}..{outer}"
        ),
        other => panic!("{other:?} is not a ring"),
    }
}

fn assert_square(got: &LensShape, at: [f32; 2], side: f32) {
    match got {
        LensShape::Square { at: a, side: s } => assert!(
            close(a[0], at[0]) && close(a[1], at[1]) && close(*s, side),
            "square at {a:?} side {s}, want {at:?} side {side}"
        ),
        other => panic!("{other:?} is not a square"),
    }
}

fn shapes(s: &Scene) -> Vec<LensShape> {
    s.cell_lenses(0).into_iter().map(|c| c.shape).collect()
}

// ---- VIS-72: cells as the fixture is built ------------------------------------------------------

#[test]
fn vis_72_each_kind_has_its_layout() {
    assert_eq!(Kind::Bar.layout(), Layout::Line);
    assert_eq!(Kind::Mover.layout(), Layout::Rings);
    assert_eq!(Kind::Wash.layout(), Layout::Rings);
    assert_eq!(Kind::Dimmer.layout(), Layout::Grid);
    assert_eq!(Kind::Other.layout(), Layout::Grid);
}

#[test]
fn vis_72_three_rings_a_disc_and_two_rings_equally_wide() {
    // A wash's lens is 0.20 m: three rings of 1/30 m each.
    let s = scene("wash", 3);
    let got = shapes(&s);
    assert_eq!(got.len(), 3);
    let w = Kind::Wash.lens() / 2.0 / 3.0;
    assert_ring(&got[0], 0.0, w);
    assert_ring(&got[1], w, 2.0 * w);
    assert_ring(&got[2], 2.0 * w, 3.0 * w);
    assert!(
        s.cell_lenses(0).iter().all(|c| c.part.is_none()),
        "on the kind's lens"
    );
    // A mover's lens is 0.12 m; the pure layout is the same.
    let m = lay_cells(Layout::Rings, 2, Kind::Mover.lens(), 0.1);
    assert_ring(&m[0], 0.0, 0.03);
    assert_ring(&m[1], 0.03, 0.06);
    assert_eq!(shapes(&scene("mover", 2)), m);
}

#[test]
fn vis_72_a_2_by_2_grid_from_the_top_left_row_by_row() {
    // A dimmer's lens is 0.15 m: two columns of 0.075 m; the top is -y.
    let got = shapes(&scene("dimmer", 4));
    assert_eq!(got.len(), 4);
    let (s, h) = (0.075, 0.0375);
    assert_square(&got[0], [-h, -h], s);
    assert_square(&got[1], [h, -h], s);
    assert_square(&got[2], [-h, h], s);
    assert_square(&got[3], [h, h], s);
}

#[test]
fn vis_72_a_3_by_3_grid_and_a_grid_with_a_short_last_row() {
    // An other's lens is 0.10 m: ⌈√9⌉ = 3 columns.
    let got = shapes(&scene("other", 9));
    let s = 0.1 / 3.0;
    for (k, shape) in got.iter().enumerate() {
        let (col, row) = ((k % 3) as f32, (k / 3) as f32);
        assert_square(shape, [(col - 1.0) * s, (row - 1.0) * s], s);
    }
    // Five cells: ⌈√5⌉ = 3 columns, two rows; cell 4 starts the second row.
    let five = lay_cells(Layout::Grid, 5, 0.1, 0.1);
    assert_eq!(five.len(), 5);
    assert_square(&five[0], [-s, -s / 2.0], s);
    assert_square(&five[3], [-s, s / 2.0], s);
    assert_square(&five[4], [0.0, s / 2.0], s);
}

#[test]
fn vis_72_a_bar_is_unchanged() {
    let s = scene_with("bar", 4, 0.0, json!({"cell_pitch": 0.1}));
    let got = shapes(&s);
    assert_eq!(got.len(), 4);
    for (k, shape) in got.iter().enumerate() {
        match shape {
            LensShape::Slot { x, width } => {
                assert!(close(*x, -0.15 + 0.1 * k as f32), "cell {k} at {x}");
                assert!(close(*width, 0.1), "cell {k} {width} wide");
            }
            other => panic!("{other:?} is not a slot"),
        }
    }
    // Each cell its own beam from its PLN-27 place, a bar's 10°, one pitch wide.
    let b = &s.bodies[0];
    assert_eq!(s.sources(0), (0..4).map(Source::Cell).collect::<Vec<_>>());
    for k in 0..4 {
        let r = ray(&s, Source::Cell(k));
        assert_near(
            r.from,
            b.lens_at(b.cells[k].at),
            "a cell's beam starts on it",
        );
        assert_near(r.dir, [0.0, 0.0, -1.0], "dir");
        assert!(close(r.angle, 10.0) && close(r.field, 20.0) && close(r.lens, 0.1));
    }
}

#[test]
fn vis_72_the_body_keeps_its_kinds_size() {
    for kind in ["mover", "wash", "dimmer", "other"] {
        let (none, some) = (scene(kind, 0), scene(kind, 9));
        assert_eq!(
            none.bodies[0].extent(),
            some.bodies[0].extent(),
            "{kind} with cells"
        );
    }
}

// ---- VIS-73: their beams ------------------------------------------------------------------------

#[test]
fn vis_73_rings_throw_one_beam_with_the_kinds_angles() {
    let s = scene("wash", 3);
    assert_eq!(s.sources(0), vec![Source::Rings]);
    let r = ray(&s, Source::Rings);
    assert_near(r.from, s.lens_of(0, None).unwrap(), "from the whole lens");
    assert_near(r.dir, [0.0, 0.0, -1.0], "dir");
    assert!(close(r.angle, 25.0) && close(r.field, 50.0) && close(r.lens, 0.2));
    // A ring's lens is lit by its cell, facing as the beam does.
    assert_eq!(s.ray(0, Source::Cell(2)), Some(r));
}

#[test]
fn vis_73_the_ring_beams_colour_is_the_cells_light_by_share() {
    let mut s = scene("wash", 3);
    output(
        &mut s,
        vec![
            json!({"id": "1.1", "i": 1.0, "rgb": [1.0, 0.0, 0.0]}),
            json!({"id": "1.2", "i": 1.0, "rgb": [0.0, 1.0, 0.0]}),
            json!({"id": "1.3", "i": 1.0, "rgb": [0.0, 0.0, 1.0]}),
        ],
    );
    // Shares of the lens: the disc 1/9, the rings 3/9 and 5/9.
    assert_near(
        s.light(0, Source::Rings, 0.0).beam(),
        [1.0 / 9.0, 3.0 / 9.0, 5.0 / 9.0],
        "mixed",
    );
    // Each ring's lens glows in its own cell's light.
    assert_eq!(
        s.light(0, Source::Cell(1), 0.0),
        Light {
            i: 1.0,
            rgb: [0.0, 1.0, 0.0]
        }
    );
    // Every cell at full is the fixture at full.
    let white = Light {
        i: 1.0,
        rgb: [1.0, 1.0, 1.0],
    };
    let full = mix(&[white, white, white]);
    assert!(close(full.i, 1.0));
    assert_near(full.beam(), [1.0, 1.0, 1.0], "full");
    // Only the outer ring: 5/9 of the light.
    let outer = mix(&[Light::DARK, Light::DARK, white]);
    assert!(close(outer.i, 5.0 / 9.0) && outer.is_lit());
    assert_near(outer.rgb, [1.0, 1.0, 1.0], "its colour stays");
    assert!(!mix(&[Light::DARK, Light::DARK]).is_lit());
}

#[test]
fn vis_73_a_grid_cell_starts_where_it_sits_as_wide_as_the_cell() {
    for rot in [0.0, 90.0] {
        let s = scene_with("dimmer", 4, rot, json!({}));
        assert_eq!(s.sources(0), (0..4).map(Source::Cell).collect::<Vec<_>>());
        let lens = s.lens_of(0, None).unwrap();
        let h = 0.0375;
        for (k, at) in [[-h, -h], [h, -h], [-h, h], [h, h]].iter().enumerate() {
            let r = ray(&s, Source::Cell(k));
            let want = plus(lens, orient(rot, 0.0, 0.0, [at[0], at[1], 0.0]));
            assert_near(r.from, want, &format!("cell {k} at rot {rot}"));
            assert!(close(r.lens, 0.075), "as wide as the cell");
            assert!(
                close(r.angle, 30.0) && close(r.field, 75.0),
                "a dimmer's angles"
            );
        }
    }
}

#[test]
fn vis_73_a_movers_cells_turn_with_the_head() {
    let mut s = scene("mover", 3);
    turn_head(&mut s, 90.0, 45.0, 30.0);
    assert_eq!(s.sources(0), vec![Source::Rings]);
    let r = ray(&s, Source::Rings);
    assert_near(r.dir, aim(0.0, 0.0, 0.0, 90.0, 45.0), "dir");
    // The head hangs below its place (FIX-61) and its lens turns about the pivot.
    let hung = s.lens_of(0, None).unwrap();
    assert_near(
        r.from,
        mover_lens(hung, 0.0, 0.0, 0.0, 90.0, 45.0),
        "the lens on the head",
    );
    assert!(close(r.angle, 30.0), "the zoom");
    assert!(close(r.field, Kind::Mover.field_angle(30.0)));
    assert!(close(r.lens, Kind::Mover.lens()));
}

#[test]
fn vis_73_a_body_without_cells_throws_one_beam_as_before() {
    let s = scene("wash", 0);
    assert_eq!(s.sources(0), vec![Source::Body]);
    assert!(s.cell_lenses(0).is_empty());
    let r = ray(&s, Source::Body);
    assert_near(r.from, s.lens_of(0, None).unwrap(), "from");
    assert!(close(r.angle, 25.0) && close(r.field, 50.0) && close(r.lens, 0.2));
    let mut m = scene("mover", 0);
    turn_head(&mut m, -30.0, 60.0, 15.0);
    let r = ray(&m, Source::Body);
    assert_near(r.dir, aim(0.0, 0.0, 0.0, -30.0, 60.0), "dir");
    let hung = m.lens_of(0, None).unwrap();
    assert_near(r.from, mover_lens(hung, 0.0, 0.0, 0.0, -30.0, 60.0), "from");
    assert_eq!(s.ray(0, Source::Cell(0)), None, "no such cell");
    assert_eq!(s.ray(1, Source::Body), None, "no such body");
}

// ---- VIS-74: cells from the GDTF file -----------------------------------------------------------

#[test]
fn vis_74_beam_references_count_in_tree_order() {
    let f = read(&gdtf(CELLS), Some("Standard")).unwrap();
    assert_eq!(f.beams.len(), 3);
    let names: Vec<&str> = (f.beams.iter())
        .map(|b| f.parts[b.part].name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Cell1", "Cell2", "Cell3"],
        "a reference to a Beam is that beam"
    );
    for (k, b) in f.beams.iter().enumerate() {
        assert_eq!(
            (b.beam_angle, b.field_angle, b.radius),
            (12.0, 20.0, 0.03),
            "beam {k}"
        );
        let (from, dir) = f.aim_part(b.part, 0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        assert_near(from, [-0.1 + 0.1 * k as f32, 0.0, -0.45], "from");
        assert_near(dir, [0.0, 0.0, -1.0], "dir");
    }
    assert_eq!(f.beam(), f.beams.first(), "the first Beam");
    // A reference to a geometry holding a Beam counts that Beam, once per reference.
    let bar = read(&gdtf(PIXEL_BAR), None).unwrap();
    assert_eq!(bar.beams.len(), 4);
    for (k, b) in bar.beams.iter().enumerate() {
        let p = &bar.parts[b.part];
        assert_eq!(p.name, "PixelBeam");
        assert_eq!(bar.parts[p.parent.unwrap()].name, format!("Pixel{}", k + 1));
        assert_eq!(b.beam_angle, 60.0);
    }
    // One Beam and no references: as before.
    let mover = read(&gdtf(MOVER), Some("Standard")).unwrap();
    assert_eq!(mover.beams.len(), 1);
    assert_eq!(mover.beam().unwrap().part, 3);
}

#[test]
fn vis_74_as_many_beams_as_cells_each_cell_shines_from_its_beam() {
    let s = gdtf_scene(CELLS, "wash", 3);
    let f = s.fixture3d(1).unwrap().clone();
    assert_eq!(s.sources(0), (0..3).map(Source::Cell).collect::<Vec<_>>());
    let lenses = s.cell_lenses(0);
    assert_eq!(lenses.len(), 3);
    for (k, c) in lenses.iter().enumerate() {
        assert_eq!(
            *c,
            CellLens {
                part: Some(f.beams[k].part),
                shape: LensShape::Disc { radius: 0.03 }
            },
            "cell {k}'s lens disc on its beam"
        );
        let r = ray(&s, Source::Cell(k));
        assert_near(
            r.from,
            plus(AT, [-0.1 + 0.1 * k as f32, 0.0, -0.45]),
            "from its beam",
        );
        assert_near(r.dir, [0.0, 0.0, -1.0], "dir");
        assert!(close(r.angle, 12.0) && close(r.field, 20.0) && close(r.lens, 0.06));
    }
}

#[test]
fn vis_74_cells_on_gdtf_beams_turn_with_the_head_and_zoom() {
    let mut s = gdtf_scene(CELLS, "mover", 3);
    turn_head(&mut s, 90.0, 0.0, 24.0);
    let f = s.fixture3d(1).unwrap().clone();
    for (k, b) in f.beams.iter().enumerate() {
        let (off, dir) = f.aim_part(b.part, 0.0, 0.0, 0.0, 90.0, 0.0).unwrap();
        let r = ray(&s, Source::Cell(k));
        assert_near(r.from, plus(AT, off), &format!("cell {k} from"));
        assert_near(r.dir, dir, "dir");
        // Zoomed to twice the file's rest angle: each beam twice its own, the softness kept.
        assert!(close(r.angle, 24.0) && close(r.field, 40.0), "{r:?}");
    }
    // Pan 90 turns the head about the yoke's z: cell 1 (x -0.1) goes to y -0.1.
    assert_near(
        ray(&s, Source::Cell(0)).from,
        plus(AT, [0.0, -0.1, -0.45]),
        "cell 1",
    );
}

#[test]
fn vis_74_another_count_lays_the_kinds_layout_on_the_first_beam() {
    // Two cells, three beams: the first Beam is the lens, a wash's rings on it.
    let s = gdtf_scene(CELLS, "wash", 2);
    let f = s.fixture3d(1).unwrap().clone();
    let first = f.beams[0].part;
    assert_eq!(s.sources(0), vec![Source::Rings]);
    let lenses = s.cell_lenses(0);
    assert!(lenses.iter().all(|c| c.part == Some(first)), "{lenses:?}");
    assert_ring(&lenses[0].shape, 0.0, 0.015);
    assert_ring(&lenses[1].shape, 0.015, 0.03);
    let r = ray(&s, Source::Rings);
    assert_near(r.from, plus(AT, [-0.1, 0.0, -0.45]), "from the first Beam");
    assert!(close(r.angle, 12.0) && close(r.field, 20.0) && close(r.lens, 0.06));
    // Four cells on a dimmer: a 2 × 2 grid on the first Beam's 0.06 m lens.
    let s = gdtf_scene(CELLS, "dimmer", 4);
    let lenses = s.cell_lenses(0);
    assert_eq!(lenses.len(), 4);
    assert_square(&lenses[0].shape, [-0.015, -0.015], 0.03);
    let r = ray(&s, Source::Cell(0));
    assert_near(r.from, plus(AT, [-0.115, -0.015, -0.45]), "grid cell 1");
    assert!(close(r.lens, 0.03) && close(r.angle, 12.0));
    // The one-Beam mover with three cells: rings on its Beam.
    let mut m = scene("mover", 3);
    m.set_gdtf(KEY, Ok(gdtf(MOVER)));
    let mf = m.fixture3d(1).unwrap().clone();
    assert_eq!(m.sources(0), vec![Source::Rings]);
    assert!(m.cell_lenses(0).iter().all(|c| c.part == Some(3)));
    let r = ray(&m, Source::Rings);
    let (off, _) = mf.aim(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
    assert_near(r.from, plus(AT, off), "from its Beam");
    assert!(close(r.angle, 20.0) && close(r.lens, 0.14));
}

// ---- VIS-36, VIS-92 amended (FIX-123): a bar's cells throw one pool ------------------------------

fn mid(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ]
}

#[test]
fn vis_36_fix_123_a_bars_cells_throw_one_pool_from_its_middle() {
    for rot in [0.0, 90.0] {
        let mut s = scene_with("bar", 4, rot, json!({"cell_pitch": 0.1}));
        for (pan, tilt) in [(0.0, 0.0), (0.0, 30.0)] {
            turn_head(&mut s, pan, tilt, 10.0);
            // The cells keep their beams; the pools are one.
            assert_eq!(s.sources(0), (0..4).map(Source::Cell).collect::<Vec<_>>());
            assert_eq!(s.pools(0), vec![Source::Bar]);
            let (first, last, bar) = (
                ray(&s, Source::Cell(0)),
                ray(&s, Source::Cell(3)),
                ray(&s, Source::Bar),
            );
            assert_near(
                bar.from,
                mid(first.from, last.from),
                "from the bar's middle",
            );
            assert_near(bar.dir, first.dir, "along the cells' beams");
            assert!(
                close(bar.angle, first.angle) && close(bar.field, first.field),
                "{bar:?}"
            );
            // From the first cell's outer edge to the last's: 3 pitches between them plus one cell.
            assert!(close(bar.lens, 0.4), "{} wide", bar.lens);
            assert_near(bar.right, first.right, "right");
            assert_near(bar.up, first.up, "up");
        }
    }
}

#[test]
fn vis_36_fix_123_the_bar_pool_reaches_as_far_as_its_cells_pools() {
    let s = scene_with("bar", 10, 0.0, json!({"cell_pitch": 0.09}));
    let (first, bar) = (ray(&s, Source::Cell(0)), ray(&s, Source::Bar));
    let from_middle = |p: [f32; 3]| {
        let d = [p[0] - bar.from[0], p[1] - bar.from[1], p[2] - bar.from[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    for d in [1.0, 4.0, 8.0] {
        let cells = from_middle(first.from) + pool_radius(first.lens, first.angle, d);
        let got = pool_radius(bar.lens, bar.angle, d);
        assert!(
            close(got, cells),
            "at {d} m: {got}, the cells' pools reach {cells}"
        );
    }
}

#[test]
fn vis_36_fix_123_a_one_cell_bar_and_lamps_that_are_not_bars_keep_their_pools() {
    for (kind, cells) in [
        ("bar", 1),
        ("bar", 0),
        ("mover", 0),
        ("wash", 0),
        ("wash", 3),
        ("dimmer", 4),
        ("other", 0),
    ] {
        let s = scene(kind, cells);
        assert_eq!(s.pools(0), s.sources(0), "{kind} with {cells} cells");
        assert_eq!(s.ray(0, Source::Bar), None, "{kind} with {cells} cells");
        for source in s.sources(0) {
            assert_eq!(s.pool_share(0, source), s.share(0), "{kind} {source:?}");
        }
    }
    assert!(scene("bar", 3).pools(7).is_empty(), "no such body");
}

#[test]
fn vis_92_fix_123_the_bar_pool_is_its_cells_light_mixed() {
    let mut s = scene("bar", 4);
    let rgb = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 1.0, 0.0],
    ];
    let i = [1.0, 0.5, 1.0, 0.0];
    output(
        &mut s,
        (0..4)
            .map(|k| json!({"id": format!("1.{}", k + 1), "i": i[k], "rgb": rgb[k]}))
            .collect(),
    );
    // The mean of the cells' colours times their intensity; the dark cell counts as dark.
    let bar = s.light(0, Source::Bar, 0.0);
    assert_near(bar.beam(), [0.25, 0.125, 0.25], "mixed");
    // As much light as the cells' pools together: the whole fixture's share, not one cell's.
    assert!(close(s.share(0), 0.25) && close(s.pool_share(0, Source::Cell(0)), 0.25));
    assert!(close(s.pool_share(0, Source::Bar), 1.0));
    let cells = (0..4).fold([0.0; 3], |a, k| {
        plus(
            a,
            s.light(0, Source::Cell(k), 0.0)
                .beam()
                .map(|c| c * s.share(0)),
        )
    });
    assert_near(
        bar.beam().map(|c| c * s.pool_share(0, Source::Bar)),
        cells,
        "together",
    );
    // Four alike give their colour; four dark give no light.
    let all = |s: &mut Scene, i: f32| {
        output(
            s,
            (1..=4)
                .map(|k| json!({"id": format!("1.{k}"), "i": i, "rgb": [0.2, 0.4, 1.0]}))
                .collect(),
        )
    };
    all(&mut s, 0.8);
    let bar = s.light(0, Source::Bar, 0.0);
    assert!(close(bar.i, 0.8), "{bar:?}");
    assert_near(bar.rgb, [0.2, 0.4, 1.0], "their colour");
    all(&mut s, 0.0);
    assert!(!s.light(0, Source::Bar, 0.0).is_lit());
    // Not a bar: no mixed light.
    assert_eq!(scene("wash", 0).light(0, Source::Bar, 0.0), Light::DARK);
}
