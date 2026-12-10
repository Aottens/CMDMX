//! Zones with video (ZNB-04): `specs/modules/zones.md` ZON-07 `Video`, ZON-12 (the media library,
//! core side) and ZON-13 (frames as input, core side). The daemon's side (import, relink, the helper
//! and its restarts) is `cmdmx-daemon/src/media.rs`. The allocation check is in
//! `tests/zones_alloc.rs`.
//!
//! API under test (`cmdmx_core::zone` unless noted):
//! - `FRAME_MAX_SIDE = 256`.
//! - `Frame<'a> { width: u32, height: u32, rgba: &'a [u8] }`: 8-bit RGBA, row 0 the top of the
//!   picture, which is the back of the zone (v = 1), as the image mask has it (ZON-06).
//! - `video_position(mode, t, duration, fps) -> f64`: where a video stands, in seconds, when its
//!   layer's video clock reads `t` seconds (ZON-07, 13).
//! - `VideoWant { zone: ZoneId, layer: usize, media: MediaId, position: f64, max_side: u32 }`.
//! - `Engine::zone_videos() -> impl Iterator<Item = VideoWant>`: every `Video` layer whose media
//!   is not missing, in zone order and bottom first, at the last tick's position.
//! - `Engine::zone_video_frame(ZoneId, layer, Frame) -> Result<(), CoreError>`: the newest frame
//!   of a layer; a frame with a side of 0 or over 256, pixels that do not match the size, or a
//!   layer that is not `Video` is refused and the layer keeps its last frame.
//! - `Engine::media_add(Media) -> Result<MediaId>` (the id given is ignored; a name of 1..=64
//!   characters, a file name, sizes over 0, a duration and fps over 0, all finite),
//!   `media_rename(MediaId, &str)`, `media_remove(MediaId)` (refused while a layer uses it, naming
//!   the zone), `media_relink(MediaId, file: &str)` (the file is found again), `media_set_missing
//!   (MediaId, bool)` (missing: its layers compose transparent; the first time, one warning naming
//!   the file), `media_missing(MediaId) -> bool`, `zone_status(ZoneId) -> Vec<String>` (ZON-15's
//!   `status`).
//!
//! The build's reading where the spec leaves it open (DECISIONS 2026-12-10, ZNB-04):
//! - A video's clock is in seconds: Δt · the layer's speed each tick (the first tick: Δt 0); the
//!   zone's BPM moves generators, not videos.
//! - `Loop`: t mod d; `Once`: t held between 0 and the last frame (d − 1/fps); `Bounce`: forward
//!   then back, period 2d, never past the last frame; `Hold`: 0, the first frame. A negative speed
//!   runs `Loop` backwards (mod is Euclidean).
//! - Sampling is bilinear between pixel centres ((i + ½)/w), clamped at the edges; a point the
//!   layer's transform puts outside 0..=1 is transparent. Colours are 8-bit / 255, as FX-86's
//!   images; alpha is the frame's alpha / 255 times the layer's opacity and mask.
//! - Every frame the core asks for has a long side of at most 256 (`max_side`).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::engine::Engine;
use cmdmx_core::zone::{
    video_position, Content, Frame, LayerSet, Media, Rect, VideoMode, VideoWant, ZoneSet,
    FRAME_MAX_SIDE,
};
use common::church;

const TICK: f64 = 0.025;

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
        h: 1.0,
        rot: 0.0,
    }
}

fn media(name: &str, file: &str) -> Media {
    Media {
        id: 0,
        name: name.into(),
        file: file.into(),
        sha256: format!("{file:0>64}"), // one hash per file: the same hash is the same entry
        width: 1920,
        height: 1080,
        duration: 10.0,
        fps: 25.0,
        thumbnail: String::new(),
        ..Media::default()
    }
}

fn video(media: u32, mode: VideoMode) -> Content {
    Content::Video { media, mode }
}

/// A zone over nothing (its composite still shows) with one video layer of `mode`.
fn zone_with_video(mode: VideoMode) -> (Engine, u32, u32) {
    let mut e = church();
    let m = e.media_add(media("Clouds", "clouds.mov")).unwrap();
    let z = e.zone_create("Z", rect()).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_add(z, video(m, mode), None).unwrap();
    (e, z, m)
}

fn tick_to(e: &mut Engine, to: f64) {
    tick_from(e, 0.0, to);
}

fn tick_from(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t <= to + 1e-9 {
        e.tick(t);
        t += TICK;
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

fn near_c(a: TargetColour, (r, g, b): (f32, f32, f32)) -> bool {
    near(a.r, r) && near(a.g, g) && near(a.b, b)
}

fn rgba(px: &[[u8; 4]]) -> Vec<u8> {
    px.iter().flatten().copied().collect()
}

fn frame(w: u32, h: u32, px: &[u8]) -> Frame<'_> {
    Frame {
        width: w,
        height: h,
        rgba: px,
    }
}

fn wants(e: &Engine) -> Vec<VideoWant> {
    e.zone_videos().collect()
}

// ---- ZON-07 Video: frames on the canvas ------------------------------------------------------

#[test]
fn zon_07_a_video_layer_samples_its_frame_bilinearly() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    // Left red, right blue: the pixel centres are at u = ¼ and ¾.
    let px = rgba(&[[255, 0, 0, 255], [0, 0, 255, 255]]);
    e.zone_video_frame(z, 0, frame(2, 1, &px)).unwrap();
    e.tick(TICK);
    let at = |e: &Engine, u, v| e.zone_composite(z, u, v).unwrap();
    assert!(near_c(at(&e, 0.25, 0.5).0, (1.0, 0.0, 0.0)));
    assert!(near_c(at(&e, 0.75, 0.5).0, (0.0, 0.0, 1.0)));
    assert!(near_c(at(&e, 0.5, 0.5).0, (0.5, 0.0, 0.5)));
    // Clamped at the edges.
    assert!(near_c(at(&e, 0.0, 0.5).0, (1.0, 0.0, 0.0)));
    assert!(near_c(at(&e, 1.0, 0.5).0, (0.0, 0.0, 1.0)));
    assert!(near(at(&e, 0.5, 0.5).1, 1.0));
    // Row 0 is the back (v = 1).
    let px = rgba(&[[255, 255, 255, 255], [0, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 2, &px)).unwrap();
    e.tick(2.0 * TICK);
    assert!(near_c(at(&e, 0.5, 0.75).0, (1.0, 1.0, 1.0)));
    assert!(near_c(at(&e, 0.5, 0.25).0, (0.0, 0.0, 0.0)));
}

#[test]
fn zon_07_a_frame_carries_its_alpha_and_the_layer_its_opacity() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let px = rgba(&[[0, 255, 0, 102]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
    e.tick(TICK);
    let (c, a) = e.zone_composite(z, 0.5, 0.5).unwrap();
    assert!(near(a, 0.4 * 0.5), "alpha {a}");
    assert!(near(c.g, 0.2), "{c:?}");
}

#[test]
fn zon_07_outside_the_picture_a_video_is_transparent() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let px = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Scale(0.5)).unwrap();
    e.tick(TICK);
    assert!(near(e.zone_composite(z, 0.5, 0.5).unwrap().1, 1.0));
    assert_eq!(e.zone_composite(z, 0.05, 0.5).unwrap().1, 0.0);
}

#[test]
fn zon_07_a_video_without_a_frame_yet_is_transparent() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    tick_to(&mut e, 1.0);
    assert_eq!(e.zone_composite(z, 0.5, 0.5).unwrap().1, 0.0);
}

#[test]
fn zon_07_the_modes_place_the_video() {
    let (d, fps) = (10.0, 25.0_f32);
    let last = d - 1.0 / f64::from(fps);
    let at = |m, t| video_position(m, t, d, fps);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(at(VideoMode::Loop, 3.0), 3.0));
    assert!(close(at(VideoMode::Loop, 13.0), 3.0));
    assert!(close(at(VideoMode::Loop, -1.0), 9.0), "backwards wraps");
    assert!(close(at(VideoMode::Once, 3.0), 3.0));
    assert!(
        close(at(VideoMode::Once, 25.0), last),
        "Once ends on its last frame"
    );
    assert!(close(at(VideoMode::Once, -2.0), 0.0));
    assert!(close(at(VideoMode::Bounce, 3.0), 3.0));
    assert!(close(at(VideoMode::Bounce, 13.0), 7.0), "on its way back");
    assert!(close(at(VideoMode::Bounce, 23.0), 3.0), "forward again");
    assert!(at(VideoMode::Bounce, 10.0) <= last);
    assert!(
        close(at(VideoMode::Hold, 7.0), 0.0),
        "Hold shows the first frame"
    );
    assert!(close(video_position(VideoMode::Loop, 3.0, 0.0, fps), 0.0));
}

// ---- ZON-13 frames as input ------------------------------------------------------------------

#[test]
fn zon_13_a_video_position_follows_the_layer_clock_in_seconds() {
    let (mut e, z, m) = zone_with_video(VideoMode::Loop);
    e.zone_set(z, &[ZoneSet::Bpm(120.0)]).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Speed(2.0)).unwrap();
    tick_to(&mut e, 1.0);
    let w = wants(&e);
    assert_eq!(w.len(), 1);
    assert_eq!((w[0].zone, w[0].layer, w[0].media), (z, 0, m));
    assert!((w[0].position - 2.0).abs() < 1e-6, "{}", w[0].position);
    assert!(w[0].max_side <= FRAME_MAX_SIDE && w[0].max_side > 0);
    tick_from(&mut e, 1.0, 6.0);
    assert!(
        (wants(&e)[0].position - 2.0).abs() < 1e-6,
        "12 s loops to 2 s"
    );
    // ZON-09: the new entry is picked through the programmer, so it plays from the next tick.
    e.zone_layer_set(z, 0, LayerSet::Content(video(m, VideoMode::Hold)))
        .unwrap();
    e.tick(6.05);
    assert_eq!(wants(&e)[0].position, 0.0);
}

#[test]
fn zon_13_the_videos_wanted_are_every_video_layer_in_order() {
    let (mut e, z, m) = zone_with_video(VideoMode::Loop);
    let n = e.media_add(media("Fire", "fire.mp4")).unwrap();
    e.zone_layer_add(
        z,
        Content::Solid {
            colour: TargetColour::WHITE,
            palette: None,
        },
        None,
    )
    .unwrap();
    e.zone_layer_add(z, video(n, VideoMode::Once), None)
        .unwrap();
    e.tick(0.0);
    let got: Vec<_> = wants(&e).iter().map(|w| (w.layer, w.media)).collect();
    assert_eq!(got, vec![(0, m), (2, n)]);
    e.zone_layer_remove(z, 0).unwrap();
    e.zone_layer_remove(z, 1).unwrap();
    assert!(wants(&e).is_empty(), "none left: the helper can stop");
}

#[test]
fn zon_13_the_last_frame_holds_until_a_new_one_comes() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let px = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    tick_to(&mut e, 5.0);
    assert!(near_c(
        e.zone_composite(z, 0.5, 0.5).unwrap().0,
        (1.0, 0.0, 0.0)
    ));
    let px = rgba(&[[0, 0, 255, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.tick(5.0 + TICK);
    assert!(near_c(
        e.zone_composite(z, 0.5, 0.5).unwrap().0,
        (0.0, 0.0, 1.0)
    ));
}

#[test]
fn zon_13_a_malformed_frame_is_refused_and_the_last_one_holds() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let good = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &good)).unwrap();
    let big = vec![0u8; 257 * 4];
    for bad in [
        frame(0, 1, &[]),
        frame(1, 0, &[]),
        frame(257, 1, &big),
        frame(2, 1, &good),
        frame(1, 1, &good[..3]),
    ] {
        assert!(e.zone_video_frame(z, 0, bad).is_err());
    }
    assert!(
        e.zone_video_frame(z, 1, frame(1, 1, &good)).is_err(),
        "no layer 1"
    );
    assert!(
        e.zone_video_frame(z + 1, 0, frame(1, 1, &good)).is_err(),
        "no zone"
    );
    e.tick(TICK);
    assert!(near_c(
        e.zone_composite(z, 0.5, 0.5).unwrap().0,
        (1.0, 0.0, 0.0)
    ));
    // A full-size frame is fine.
    let full = vec![255u8; 256 * 144 * 4];
    e.zone_video_frame(z, 0, frame(256, 144, &full)).unwrap();
}

#[test]
fn zon_13_a_frame_for_a_layer_that_is_no_video_is_refused() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.zone_layer_add(
        z,
        Content::Solid {
            colour: TargetColour::WHITE,
            palette: None,
        },
        None,
    )
    .unwrap();
    let px = rgba(&[[255, 0, 0, 255]]);
    assert!(e.zone_video_frame(z, 1, frame(1, 1, &px)).is_err());
}

#[test]
fn zon_13_a_layer_that_changes_its_video_drops_the_old_frame() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    let n = e.media_add(media("Fire", "fire.mp4")).unwrap();
    e.tick(0.0);
    let px = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.tick(TICK);
    e.zone_layer_set(z, 0, LayerSet::Content(video(n, VideoMode::Loop)))
        .unwrap();
    e.tick(2.0 * TICK);
    assert_eq!(e.zone_composite(z, 0.5, 0.5).unwrap().1, 0.0);
}

#[test]
fn zon_13_a_frame_survives_a_change_that_keeps_the_video() {
    let (mut e, z, _) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let px = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
    e.zone_create("Other", rect()).unwrap();
    e.tick(TICK);
    assert!(near(e.zone_composite(z, 0.5, 0.5).unwrap().1, 0.5));
}

// ---- ZON-12 the media library, core side -----------------------------------------------------

#[test]
fn zon_12_media_are_added_renamed_and_kept_in_the_show() {
    let mut e = church();
    let a = e.media_add(media("Clouds", "clouds.mov")).unwrap();
    let b = e.media_add(media("Fire", "fire.mp4")).unwrap();
    assert_ne!(a, b);
    assert_eq!(e.media().len(), 2);
    e.media_rename(a, "Sky").unwrap();
    assert_eq!(e.media()[0].name, "Sky");
    assert!(e.media_rename(a, "  ").is_err());
    assert!(e.media_rename(99, "X").is_err());
    let mut bad = media("Bad", "bad.mov");
    bad.duration = 0.0;
    assert!(e.media_add(bad).is_err());
    let mut bad = media("Bad", "bad.mov");
    bad.fps = f32::NAN;
    assert!(e.media_add(bad).is_err());
    assert!(e.media_add(media("", "x.mov")).is_err());
}

#[test]
fn zon_12_a_medium_in_use_is_not_removed_and_the_message_names_the_zone() {
    let (mut e, z, m) = zone_with_video(VideoMode::Loop);
    let err = e.media_remove(m).unwrap_err().to_string();
    assert!(err.contains("Z"), "{err}");
    e.zone_layer_remove(z, 0).unwrap();
    e.media_remove(m).unwrap();
    assert!(e.media().is_empty());
    assert!(e.media_remove(m).is_err());
}

#[test]
fn zon_12_a_missing_file_makes_its_layers_transparent_and_warns_once() {
    let (mut e, z, m) = zone_with_video(VideoMode::Loop);
    e.tick(0.0);
    let px = rgba(&[[255, 0, 0, 255]]);
    e.zone_video_frame(z, 0, frame(1, 1, &px)).unwrap();
    e.tick(TICK);
    drop(e.drain_warnings());
    e.media_set_missing(m, true);
    e.media_set_missing(m, true);
    assert!(e.media_missing(m));
    e.tick(2.0 * TICK);
    let warned: Vec<_> = e.drain_warnings().into_iter().map(|w| w.message).collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].contains("clouds.mov"), "{warned:?}");
    assert_eq!(e.zone_composite(z, 0.5, 0.5).unwrap().1, 0.0);
    assert!(wants(&e).is_empty(), "no stream for a missing file");
    let status = e.zone_status(z);
    assert_eq!(status.len(), 1);
    assert!(status[0].contains("clouds.mov"), "{status:?}");
    // Found again.
    e.media_relink(m, "clouds-2.mov").unwrap();
    assert!(!e.media_missing(m));
    assert_eq!(e.media()[0].file, "clouds-2.mov");
    assert!(e.zone_status(z).is_empty());
    assert_eq!(wants(&e).len(), 1);
}

#[test]
fn zon_12_a_show_with_a_video_saves_and_loads() {
    let (e, _, m) = zone_with_video(VideoMode::Bounce);
    let show = e.to_show(cmdmx_core::show::Meta {
        name: "V".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    });
    let (back, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back.media(), e.media());
    assert_eq!(back.media()[0].id, m);
    assert!(!back.media_missing(m), "the daemon checks the files");
}
