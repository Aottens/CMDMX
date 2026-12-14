//! The beam look: `specs/modules/visualiser.md` VIS-80 and VIS-83 (V3h). The maths the beam shader
//! mirrors (the ray's stretch inside a cone, the phase, the fade along the beam, the scattering at a
//! level) and the beam quality. The look itself is VIS-85's run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::assertions_on_constants
)]

use cmdmx_scene::{
    beam_fade, cone_span, haze_density, march_steps, phase, quality_key, scattering, Cone, Part,
    Quality, Stage, FADE_POWER, MARCH_STEPS, SCATTER, SCATTER_G,
};
use std::io::{Cursor, Read, Write};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn span_close(got: Option<(f32, f32)>, want: (f32, f32)) -> bool {
    got.is_some_and(|(a, b)| close(a, want.0) && close(b, want.1))
}

/// A beam hanging 5 m up, pointing straight down: a 20 cm lens, a 20° cut-off (10° half angle).
fn down(len: f32) -> Cone {
    Cone {
        lens_at: [0.0, 0.0, 5.0],
        axis: [0.0, 0.0, -1.0],
        lens: 0.2,
        half: 10f32.to_radians(),
        len,
    }
}

fn unit([x, y, z]: [f32; 3]) -> [f32; 3] {
    let l = (x * x + y * y + z * z).sqrt();
    [x / l, y / l, z / l]
}

// VIS-80: the ray's stretch inside a cone.

#[test]
fn vis_80_a_ray_through_the_cone_enters_and_leaves_at_its_sides() {
    // Across the beam 2.5 m below the lens, where its radius is 0.1 + 2.5 tan 10°.
    let r = 0.1 + 2.5 * 10f32.to_radians().tan();
    let got = cone_span(
        &down(5.0),
        [-10.0, 0.0, 2.5],
        [1.0, 0.0, 0.0],
        f32::INFINITY,
    );
    assert!(span_close(got, (10.0 - r, 10.0 + r)), "{got:?}");
}

#[test]
fn vis_80_a_ray_that_misses_the_cone_has_no_stretch() {
    let c = down(5.0);
    let inf = f32::INFINITY;
    assert_eq!(
        cone_span(&c, [-10.0, 3.0, 2.5], [1.0, 0.0, 0.0], inf),
        None,
        "beside it"
    );
    assert_eq!(
        cone_span(&c, [-10.0, 0.0, 7.0], [1.0, 0.0, 0.0], inf),
        None,
        "above the lens, through the cone's mirror image behind its apex"
    );
    assert_eq!(
        cone_span(&c, [-10.0, 0.0, -1.0], [1.0, 0.0, 0.0], inf),
        None,
        "below where the cone ends"
    );
    assert_eq!(
        cone_span(&c, [10.0, 0.0, 2.5], [1.0, 0.0, 0.0], inf),
        None,
        "the cone is behind the eye"
    );
}

#[test]
fn vis_80_a_ray_from_inside_the_cone_starts_at_the_eye() {
    let c = down(5.0);
    let inf = f32::INFINITY;
    // Standing in the beam 1 m above the floor.
    let up = cone_span(&c, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], inf);
    assert!(
        span_close(up, (0.0, 4.0)),
        "looking up, to the lens: {up:?}"
    );
    let floor = cone_span(&c, [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], inf);
    assert!(
        span_close(floor, (0.0, 1.0)),
        "looking down, to the cone's end: {floor:?}"
    );
    let near = cone_span(&c, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], 0.5);
    assert!(
        span_close(near, (0.0, 0.5)),
        "up to what is in front: {near:?}"
    );
}

#[test]
fn vis_80_a_ray_is_cut_off_by_what_is_in_front() {
    // A cone longer than the 5 m to the deck: the deck at z 0 cuts it, by its depth along the ray.
    let c = down(6.0);
    let (eye, ray) = ([-6.0, 0.0, 3.0], unit([2.0, 0.0, -1.0]));
    let s5 = 5f32.sqrt();
    let enter = (6.0 - (0.1 + 2.0 * 10f32.to_radians().tan())) / (2.0 + 10f32.to_radians().tan());
    let leave = (6.0 + (0.1 + 2.0 * 10f32.to_radians().tan())) / (2.0 - 10f32.to_radians().tan());
    let open = cone_span(&c, eye, ray, f32::INFINITY);
    assert!(
        span_close(open, (enter * s5, leave * s5)),
        "without the deck: {open:?}"
    );
    let deck = 3.0 * s5;
    let cut = cone_span(&c, eye, ray, deck);
    assert!(
        span_close(cut, (enter * s5, deck)),
        "the deck ends it: {cut:?}"
    );
    assert_eq!(
        cone_span(&c, eye, ray, enter * s5 - 0.1),
        None,
        "something in front hides all of it"
    );
}

// VIS-80: forward scattering.

#[test]
fn vis_80_the_phase_is_henyey_greenstein_with_g() {
    let g = SCATTER_G;
    assert!(g > 0.0 && g < 1.0, "forward scattering: {g}");
    let hg = |c: f32| (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
    for c in [1.0, 0.5, 0.0, -1.0] {
        assert!(close(phase(c, g), hg(c)), "cos {c}");
    }
    for c in [1.0, 0.0, -1.0] {
        assert!(close(phase(c, 0.0), 1.0), "without g, the same every way");
    }
}

#[test]
fn vis_80_a_beam_is_brightest_looking_towards_its_lens() {
    let g = SCATTER_G;
    let (towards, side, away) = (phase(1.0, g), phase(0.0, g), phase(-1.0, g));
    assert!(towards > 1.0, "towards the lens: {towards}");
    assert!(side < 1.0, "from the side: {side}");
    assert!(towards > side && side > away);
}

#[test]
fn vis_80_the_phase_spreads_the_light_and_adds_none() {
    // Its mean over the sphere is 1 (half the integral over cos from -1 to 1).
    let n = 4000;
    let mean = (0..n)
        .map(|k| phase(-1.0 + (k as f32 + 0.5) * 2.0 / n as f32, SCATTER_G))
        .sum::<f32>()
        / n as f32;
    assert!((mean - 1.0).abs() < 0.01, "{mean}");
}

// VIS-80: the fade along the beam.

#[test]
fn vis_80_the_fade_is_1_at_the_lens_and_falls_at_5_and_10_m() {
    let (lens, beam) = (0.15, 15.0);
    assert!(close(beam_fade(lens, beam, 0.0, 0), 1.0), "at the lens");
    assert!(
        close(beam_fade(lens, beam, 0.0, 100), 1.0),
        "at the lens, in thick haze"
    );
    let width = |d: f32| lens + 2.0 * d * 7.5f32.to_radians().tan();
    for d in [5.0, 10.0] {
        let want = (lens / width(d)).powf(FADE_POWER);
        assert!(close(beam_fade(lens, beam, d, 0), want), "{d} m");
    }
    let (five, ten) = (
        beam_fade(lens, beam, 5.0, 0),
        beam_fade(lens, beam, 10.0, 0),
    );
    assert!(ten < five && five < 1.0 && ten > 0.0);
}

#[test]
fn vis_80_the_fade_is_a_tempered_inverse_square() {
    assert!(
        FADE_POWER > 0.0 && FADE_POWER < 2.0,
        "softer than the light's own: {FADE_POWER}"
    );
    let (lens, beam) = (0.15, 15.0);
    let width = 0.15 + 20.0 * 7.5f32.to_radians().tan();
    assert!(beam_fade(lens, beam, 10.0, 0) > (lens / width).powi(2));
    assert!(
        beam_fade(lens, 40.0, 5.0, 0) < beam_fade(lens, beam, 5.0, 0),
        "a wider beam spreads its light thinner"
    );
}

#[test]
fn vis_80_the_haze_takes_light_out_along_the_beam() {
    let (lens, beam) = (0.15, 15.0);
    let clear = beam_fade(lens, beam, 10.0, 0);
    let thick = beam_fade(lens, beam, 10.0, 100);
    assert!(
        close(thick, clear * (-haze_density(100) * 10.0).exp()),
        "the air's extinction (VIS-76): {thick} {clear}"
    );
    assert!(beam_fade(lens, beam, 10.0, 50) > thick);
}

// VIS-80: the scattering at a level.

#[test]
fn vis_80_the_scattering_grows_with_the_haze_and_is_none_without() {
    assert_eq!(scattering(0), 0.0, "no beam at 0 %, only pools and lenses");
    assert!(SCATTER > 0.0);
    assert!(close(scattering(100), SCATTER));
    assert!(close(scattering(50), SCATTER / 2.0));
    assert!(scattering(30) < scattering(40));
    assert!(close(scattering(250), SCATTER), "above 100 is clamped");
}

// VIS-83: the beam quality.

#[test]
fn vis_83_a_new_stage_starts_at_full() {
    assert_eq!(Quality::default(), Quality::Full);
    assert_eq!(Stage::new().quality(), Quality::Full);
}

#[test]
fn vis_83_the_switch_goes_between_full_and_fast() {
    assert_eq!(Quality::Full.other(), Quality::Fast);
    assert_eq!(Quality::Fast.other(), Quality::Full);
    let mut s = Stage::new();
    s.set_quality(Quality::Fast);
    assert_eq!(s.quality(), Quality::Fast);
    s.set_quality(s.quality().other());
    assert_eq!(s.quality(), Quality::Full);
}

#[test]
fn vis_83_b_switches_unless_a_field_is_typed_in() {
    assert!(quality_key('b', false));
    assert!(quality_key('B', false));
    assert!(!quality_key('b', true), "ignored while typing");
    assert!(!quality_key('B', true), "ignored while typing");
    assert!(!quality_key('p', false), "P is the frame rate");
    assert!(!quality_key('{', false), "and braces the haze");
}

#[test]
fn vis_83_it_is_no_undo_step_and_changes_nothing_else() {
    let mut s = Stage::new();
    s.set_quality(Quality::Fast);
    assert!(!s.undo(), "a view setting, not an edit");
    s.add(truss(), None).unwrap();
    let (parts, haze, house) = (s.parts().to_vec(), s.haze(), s.house());
    s.set_quality(Quality::Full);
    assert_eq!(s.parts(), parts.as_slice());
    assert_eq!((s.haze(), s.house()), (haze, house));
    s.set_haze(90);
    assert_eq!(s.quality(), Quality::Full, "the haze leaves the quality");
}

#[test]
fn vis_84_full_marches_a_large_beam_in_four_jittered_steps() {
    // FIX-87's run (2026-12-14, M4 Air, *Kerk* all lit, haze 50 %): 8 steps cost one view its 60 fps
    // and four views their 30; 4 keep both. More than one, so *Full* still marches (VIS-80).
    assert_eq!(MARCH_STEPS, 4);
    for size in [0.15, 0.5, 1.0, 3.0] {
        assert_eq!(march_steps(Quality::Full, size), 4, "size {size}");
    }
}

#[test]
fn vis_83_fast_solves_every_beam_in_one_step() {
    for size in [0.0, 0.01, 0.1, 0.5, 1.0, 3.0] {
        assert_eq!(march_steps(Quality::Fast, size), 1, "size {size}");
    }
}

#[test]
fn vis_83_full_marches_near_and_large_beams_and_solves_far_and_small_ones_in_one() {
    assert_eq!(
        march_steps(Quality::Full, 0.0),
        1,
        "a beam too small to see"
    );
    assert_eq!(march_steps(Quality::Full, 0.01), 1, "far and small");
    assert_eq!(
        march_steps(Quality::Full, 3.0),
        MARCH_STEPS,
        "filling the view"
    );
    let mut last = 0;
    for k in 0..=300 {
        let n = march_steps(Quality::Full, k as f32 / 100.0);
        assert!(n == 1 || n == MARCH_STEPS, "{n}");
        assert!(n >= last, "more steps as a beam grows: {n} after {last}");
        last = n;
    }
}

// VIS-83: kept with the stage.

const XML: &str = "GeneralSceneDescription.xml";

fn truss() -> Part {
    serde_json::from_str(
        r#"{"id":"00000000-0000-4000-8000-000000000001","name":"T","kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10}"#,
    )
    .unwrap()
}

fn without_quality(bytes: &[u8]) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        if f.name() == XML {
            let xml = String::from_utf8(b).unwrap();
            let start = xml.find(" quality=\"").expect("the quality is in the file");
            let end = start + 10 + xml[start + 10..].find('"').unwrap() + 1;
            b = format!("{}{}", &xml[..start], &xml[end..]).into_bytes();
            assert!(!String::from_utf8(b.clone()).unwrap().contains("quality="));
        }
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(f.name(), stored).unwrap();
        w.write_all(&b).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn vis_83_the_quality_comes_back_from_the_file() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_haze(70);
    s.set_house(40);
    for q in [Quality::Fast, Quality::Full] {
        s.set_quality(q);
        let back = Stage::from_mvr(&s.to_mvr().unwrap()).unwrap();
        assert_eq!(back.quality(), q);
        assert_eq!((back.haze(), back.house()), (70, 40), "beside the haze");
        assert_eq!(back.parts(), s.parts());
    }
}

#[test]
fn vis_83_a_file_without_the_quality_opens_at_full() {
    let mut s = Stage::new();
    s.add(truss(), None).unwrap();
    s.set_quality(Quality::Fast);
    s.set_haze(80);
    let back = Stage::from_mvr(&without_quality(&s.to_mvr().unwrap())).unwrap();
    assert_eq!(back.quality(), Quality::Full);
    assert_eq!(back.haze(), 80, "the rest reads as before");
    assert_eq!(back.parts(), s.parts());
}
