//! Pixel effects, part 2 (P2-10, ADR-014): the `Text` and `Image` sources (`effects.md` FX-84),
//! images in the show (FX-86) and schema 25 (`showfile.md` SHW-41). The IPC keys (FX-90) and
//! `image.import` from a file are daemon tests.
//!
//! API under test:
//! - `cmdmx_core::effect::MapSource::{Text, Image}`; `Map::text: String` (serde default empty,
//!   left out while empty) and `Map::image: Option<ImageId>` (left out while `None`).
//!   `EffectSet::Text(String)` (1..=64 characters, each with a glyph; lower case reads as upper
//!   case) and `EffectSet::Image(ImageId)` (an image of the show); else `InvalidOption`.
//! - `cmdmx_core::effect::glyph(char) -> Option<[u8; 7]>`: the built-in 5 × 7 font, a row per
//!   byte from the top, bit 4 the leftmost column; `None` for a character without a glyph.
//! - `cmdmx_core::image::{Image, ImageId, MAX_SIDE, fit}`: `Image { id, name, width: u16,
//!   height: u16, pixels: Arc<[u8]> }` (RGB, row by row from the top), serialised with `pixels` as
//!   standard base64 with padding; `MAX_SIDE = 256`; `fit(width, height, rgb, max_side) ->
//!   Option<(u16, u16, Vec<u8>)>` scales down (an average per target pixel) to at most `max_side`
//!   on the longer side, aspect kept (rounded, at least 1), never up; `None` for a zero side or
//!   `rgb.len() != width · height · 3`.
//! - `Engine::image_import(name, width: u32, height: u32, rgb: &[u8]) -> Result<ImageId, _>`
//!   (fits to `MAX_SIDE`; ids never reused), `image_rename(id, name)` (an empty name refused),
//!   `image_remove(id)` (refused while a programmer entry, a cue or a palette uses it, the message
//!   naming the first), `images() -> &[Image]` in id order. Each is an edit step (undo).
//! - `Show::images: Vec<Image>` (left out while empty); `SCHEMA_VERSION == 25`.
//!
//! The pictures (the build's reading; DECISIONS):
//! - Across the bands: `q = ((u − cu)·sin a + (v − cv)·cos a) / z + ½`, `q' = ½ + (q − ½)·0.9999`;
//!   row `floor((1 − q')·rows)` (row 0 at the back), outside the rows is the background.
//! - `Text`: the strip of the text's glyphs, 6 columns each (5 and a blank), `W = 6 · n`, a
//!   column 1/7 of the canvas wide (7 rows over its height); `p = frac(t)`; column
//!   `floor((s' − 1 + p·(1 + W/7))·7)`: the text comes in from the far side and has left by the
//!   end of the cycle. A lit pixel is the first colour, everything else the second.
//! - `Image`: the image fills the canvas; column `floor(frac(s'·repeat − t)·width)`, row as above
//!   with `height` rows; the pixel's bytes / 255 are the colour (no curve). An image that is gone
//!   shows black and warns once.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{glyph, EffectApply, EffectSet, Entry, MapSource, Shape};
use cmdmx_core::engine::Engine;
use cmdmx_core::image::{fit, Image, MAX_SIDE};
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::undo::History;
use cmdmx_core::CoreError;
use common::{church, dmx, select};
use serde_json::{json, Value as Json};

const TICK: f64 = 0.025;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

/// The church rig (one-channel pars 201–208 at 21–28) plus RGB pars 251 @41 and 252 @45.
fn rig() -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (id, address) in [(251, 41), (252, 45)] {
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "rgb".into(),
            mode: None,
            universe: 1,
            address,
        })
        .unwrap();
    }
    e
}

fn at(e: &mut Engine, id: FixtureId, x: f32, y: f32) {
    let edit = PlaceEdit {
        x: Some(x),
        y: Some(y),
        ..Default::default()
    };
    e.patch_place(&[id], &edit).unwrap();
}

fn rgb_at(e: &Engine, first: u16) -> (u8, u8, u8) {
    (dmx(e, first), dmx(e, first + 1), dmx(e, first + 2))
}

fn tick_to(e: &mut Engine, from: f64, to: f64) {
    let mut t = from;
    while t + TICK < to - 1e-9 {
        t += TICK;
        e.tick(t);
    }
    e.tick(to);
}

fn meta() -> Meta {
    Meta {
        name: "Pixel".into(),
        created: "2026-12-09T09:00:00Z".into(),
        modified: "2026-12-09T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn palette(id: u32, number: u32, window: Window) -> Palette {
    Palette {
        id,
        number,
        window,
        handle: u16::try_from(number).unwrap(),
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: Vec::new(),
    }
}

/// A `Map` entry of `source` on `attributes` from its `map` keys, black | white unless `colours`.
fn entry(source: &str, attributes: Json, map: Json, colours: Json, params: Json) -> Entry {
    let mut p = json!({"size": 1.0, "bpm": 60.0, "crossfade": 0.0, "mode": "Absolute"});
    for (k, v) in params.as_object().unwrap() {
        p[k] = v.clone();
    }
    serde_json::from_value(json!({
        "shape": {"Map": source}, "attributes": attributes, "params": p,
        "colours": colours, "map": map,
    }))
    .unwrap()
}

fn run(e: &mut Engine, ids: &[FixtureId], number: u32, x: Entry) {
    let mut p = palette(100 + number, number, Window::Colours);
    p.effects.push(x);
    e.add_palette(p).unwrap();
    select(e, ids);
    e.effect_apply(&EffectApply::Palette(number)).unwrap();
    e.tick(0.0);
}

const WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);

fn colours(list: &[(f32, f32, f32)]) -> Json {
    json!(list
        .iter()
        .map(|c| json!({"r": c.0, "g": c.1, "b": c.2}))
        .collect::<Vec<_>>())
}

/// Red | blue, 2 × 1.
fn red_blue() -> Vec<u8> {
    vec![255, 0, 0, 0, 0, 255]
}

// ---------- FX-84: Text ----------

#[test]
fn fx_84_the_font_has_letters_digits_and_signs() {
    assert_eq!(
        glyph('L'),
        Some([0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111])
    );
    assert_eq!(glyph('l'), glyph('L'), "lower case reads as upper case");
    assert_eq!(glyph(' '), Some([0; 7]));
    for c in ('A'..='Z').chain('0'..='9').chain(".,!?-+:/'()".chars()) {
        let g = glyph(c).unwrap_or_else(|| panic!("{c} has a glyph"));
        assert!(g.iter().all(|row| *row < 32), "{c}: five columns");
        assert!(g.iter().any(|row| *row != 0), "{c} draws something");
    }
    assert_eq!(glyph('€'), None);
}

/// Dimmers 201–207 in a column from the front (y 0) to the back (y 6); "L" in white on black,
/// output Dimmer, one cycle a second.
fn text_column() -> Engine {
    let mut e = rig();
    let ids: Vec<FixtureId> = (201..=207).collect();
    for (n, &id) in ids.iter().enumerate() {
        at(&mut e, id, 0.0, n as f32);
    }
    let x = entry(
        "Text",
        json!(["Dimmer"]),
        json!({"output": "Dimmer", "text": "L"}),
        colours(&[WHITE, (0.0, 0.0, 0.0)]),
        json!({}),
    );
    run(&mut e, &ids, 1, x);
    e
}

fn column(e: &Engine) -> Vec<u8> {
    (21..=27).map(|a| dmx(e, a)).collect()
}

#[test]
fn fx_84_text_scrolls_across_the_canvas_once_per_cycle() {
    let mut e = text_column();
    tick_to(&mut e, 0.0, 0.1);
    assert_eq!(column(&e), [0; 7], "not yet in");
    tick_to(&mut e, 0.1, 0.3);
    assert!(
        column(&e).iter().all(|&v| v >= 254),
        "the L's stem: {:?}",
        column(&e)
    );
    tick_to(&mut e, 0.3, 0.45);
    let c = column(&e);
    assert!(
        c[0] >= 254 && c[1..].iter().all(|&v| v <= 1),
        "its foot only: {c:?}"
    );
    tick_to(&mut e, 0.45, 0.95);
    assert_eq!(column(&e), [0; 7], "gone by the end of the cycle");
}

#[test]
fn fx_84_effect_set_text_takes_a_text_the_font_can_draw() {
    let mut e = text_column();
    e.effect_set(EffectSet::Text("Hello, world!".into()))
        .unwrap();
    assert_eq!(e.effects()[0].map.as_ref().unwrap().text, "Hello, world!");
    for bad in ["", "Café", &"x".repeat(65)] {
        assert!(
            matches!(
                e.effect_set(EffectSet::Text(bad.into())),
                Err(CoreError::InvalidOption(_))
            ),
            "{bad:?}"
        );
    }
    e.effect_set(EffectSet::Text("x".repeat(64))).unwrap();
}

// ---------- FX-84: Image ----------

#[test]
fn fx_84_an_image_fills_the_canvas_and_slides_one_width_per_cycle() {
    let mut e = rig();
    let id = e.image_import("rb", 2, 1, &red_blue()).unwrap();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    let x = entry(
        "Image",
        json!(["Colour"]),
        json!({"image": id}),
        colours(&[WHITE, (0.0, 0.0, 0.0)]),
        json!({}),
    );
    run(&mut e, &[251, 252], 1, x);
    assert_eq!(rgb_at(&e, 42), (255, 0, 0));
    assert_eq!(rgb_at(&e, 46), (0, 0, 255));
    tick_to(&mut e, 0.0, 0.5);
    assert_eq!(rgb_at(&e, 42), (0, 0, 255), "half an image width on");
    assert_eq!(rgb_at(&e, 46), (255, 0, 0));
    e.effect_set(EffectSet::Image(id)).unwrap();
    assert!(matches!(
        e.effect_set(EffectSet::Image(id + 7)),
        Err(CoreError::InvalidOption(_))
    ));
}

#[test]
fn fx_84_fx_86_an_entry_whose_image_is_gone_shows_black_and_warns_once() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    e.set_programmer_value(
        251,
        "Colour",
        TargetColour {
            r: 0.0,
            g: 1.0,
            b: 0.0,
        },
    )
    .unwrap();
    let x = entry(
        "Image",
        json!(["Colour"]),
        json!({"image": 99}),
        colours(&[WHITE, (0.0, 0.0, 0.0)]),
        json!({}),
    );
    run(&mut e, &[251, 252], 1, x);
    tick_to(&mut e, 0.0, 0.5);
    assert_eq!(rgb_at(&e, 42), (0, 0, 0), "black, not the base");
    let warned: Vec<String> = (e.drain_warnings().into_iter())
        .map(|w| w.message)
        .filter(|m| m.contains("image"))
        .collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
    tick_to(&mut e, 0.5, 1.0);
    assert!(e
        .drain_warnings()
        .iter()
        .all(|w| !w.message.contains("image")));
}

// ---------- FX-86: images in the show ----------

#[test]
fn fx_86_fit_scales_down_with_the_aspect_and_never_up() {
    assert_eq!(MAX_SIDE, 256);
    let red = |w: u32, h: u32| [255u8, 0, 0].repeat((w * h) as usize);
    let (w, h, px) = fit(512, 256, &red(512, 256), 256).unwrap();
    assert_eq!((w, h), (256, 128));
    assert_eq!(px.len(), 256 * 128 * 3);
    assert!(
        px.chunks(3).all(|p| p == [255, 0, 0]),
        "an average of red is red"
    );
    assert_eq!(fit(300, 10, &red(300, 10), 256).unwrap().0, 256);
    assert_eq!(fit(300, 10, &red(300, 10), 256).unwrap().1, 9);
    assert_eq!(fit(1000, 1, &red(1000, 1), 256).unwrap().1, 1);
    let (w, h, px) = fit(100, 50, &red(100, 50), 256).unwrap();
    assert_eq!((w, h, px.len()), (100, 50, 100 * 50 * 3), "never up");
    // Two black pixels, then two white: each pair is one pixel.
    let (w, h, px) = fit(4, 1, &[0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255], 2).unwrap();
    assert_eq!((w, h), (2, 1));
    assert_eq!(px, [0, 0, 0, 255, 255, 255]);
    assert!(fit(0, 5, &[], 256).is_none());
    assert!(fit(2, 2, &[0; 11], 256).is_none());
}

#[test]
fn fx_86_import_rename_and_remove() {
    let mut e = rig();
    let a = e.image_import("Logo", 512, 2, &[9u8; 512 * 2 * 3]).unwrap();
    let b = e.image_import("Waves", 2, 1, &red_blue()).unwrap();
    assert_ne!(a, b);
    let shown: Vec<(u32, &str, u16, u16)> = (e.images().iter())
        .map(|i| (i.id, i.name.as_str(), i.width, i.height))
        .collect();
    assert_eq!(shown, [(a, "Logo", 256, 1), (b, "Waves", 2, 1)]);
    assert!(e.image_import("Bad", 2, 2, &[0; 3]).is_err());
    e.image_rename(b, "Sea").unwrap();
    assert_eq!(e.images()[1].name, "Sea");
    assert!(e.image_rename(b, "").is_err());
    assert!(e.image_rename(77, "x").is_err());
    e.image_remove(a).unwrap();
    assert_eq!(e.images().len(), 1);
    assert!(e.image_remove(a).is_err(), "gone");
    // Ids are never reused.
    let c = e.image_import("Again", 2, 1, &red_blue()).unwrap();
    assert!(c > b, "{c} after {b}");
}

#[test]
fn fx_86_an_image_in_use_cannot_be_removed() {
    let mut e = rig();
    let id = e.image_import("rb", 2, 1, &red_blue()).unwrap();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    let x = entry(
        "Image",
        json!(["Colour"]),
        json!({"image": id}),
        colours(&[WHITE, (0.0, 0.0, 0.0)]),
        json!({}),
    );
    run(&mut e, &[251, 252], 1, x);
    let named = |e: &mut Engine| match e.image_remove(id) {
        Err(err) => err.to_string(),
        Ok(()) => panic!("removed while in use"),
    };
    let m = named(&mut e);
    assert!(m.contains("palette 1") || m.contains("programmer"), "{m}");
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    e.clear();
    e.delete_palette(1).unwrap();
    let m = named(&mut e);
    assert!(m.contains("cue"), "{m}");
    assert_eq!(e.images().len(), 1, "nothing changed");
}

#[test]
fn fx_86_images_are_part_of_undo() {
    let mut e = rig();
    let mut h = History::default();
    let id = h
        .edit(&mut e, "Import image", None, |e| {
            e.image_import("rb", 2, 1, &red_blue())
        })
        .unwrap();
    h.edit(&mut e, "Rename image", None, |e| e.image_rename(id, "Two"))
        .unwrap();
    h.undo(&mut e).unwrap();
    assert_eq!(e.images()[0].name, "rb");
    h.undo(&mut e).unwrap();
    assert!(e.images().is_empty());
    h.redo(&mut e).unwrap();
    assert_eq!(e.images()[0].id, id);
}

#[test]
fn fx_86_an_image_serialises_its_pixels_as_base64() {
    let mut e = rig();
    e.image_import("rb", 2, 1, &red_blue()).unwrap();
    let v = serde_json::to_value(&e.images()[0]).unwrap();
    assert_eq!(v["pixels"], json!("/wAAAAD/"));
    assert_eq!(
        (v["width"].clone(), v["height"].clone()),
        (json!(2), json!(1))
    );
    let back: Image = serde_json::from_value(v).unwrap();
    assert_eq!(back, e.images()[0]);
}

// ---------- SHW-41: schema 25 ----------

fn image_show() -> Json {
    let mut e = rig();
    let id = e.image_import("rb", 2, 1, &red_blue()).unwrap();
    at(&mut e, 251, 0.0, 0.0);
    at(&mut e, 252, 1.0, 0.0);
    let edit = PlaceEdit {
        cell_pitch: Some(0.25),
        ..Default::default()
    };
    e.patch_place(&[252], &edit).unwrap();
    let x = entry(
        "Image",
        json!(["Colour"]),
        json!({"image": id, "angle": 45.0}),
        colours(&[WHITE, (0.0, 0.0, 0.0)]),
        json!({}),
    );
    run(&mut e, &[251, 252], 1, x);
    e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    serde_json::from_str(&e.to_show(meta()).to_json()).unwrap()
}

#[test]
fn shw_41_maps_images_and_pitches_save_as_schema_25_and_round_trip() {
    assert_eq!(SCHEMA_VERSION, 36);
    let v = image_show();
    assert_eq!(v["schema_version"], json!(36));
    assert_eq!(v["images"][0]["name"], json!("rb"));
    assert_eq!(v["images"][0]["pixels"], json!("/wAAAAD/"));
    let saved = &v["playbacks"]["playbacks"][0]["cues"][0]["effects"][0];
    assert_eq!(saved["shape"], json!({"Map": "Image"}));
    assert_eq!(saved["map"]["angle"], json!(45.0));
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.fixture(252).unwrap().place.unwrap().cell_pitch, 0.25);
    assert_eq!(loaded.images().len(), 1);
    let again: Json = serde_json::from_str(&loaded.to_show(meta()).to_json()).unwrap();
    assert_eq!(again, v);
}

#[test]
fn shw_41_a_show_without_images_saves_no_images_key() {
    let e = rig();
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert!(v.get("images").is_none());
}

#[test]
fn shw_41_a_schema_24_show_loads_with_one_migration_no_images_and_pitch_0_1() {
    let mut e = rig();
    at(&mut e, 251, 0.0, 0.0);
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(24);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 12, "{migrations:?}");
    assert!(migrations[0].starts_with("24 -> 25"), "{migrations:?}");
    let (loaded, _) = Engine::from_show(&show);
    assert!(loaded.images().is_empty());
    assert_eq!(loaded.fixture(251).unwrap().place.unwrap().cell_pitch, 0.1);
}

#[test]
fn shw_41_fx_89_a_malformed_image_is_refused_at_load_for_that_image_only() {
    let good = image_show();
    for (what, spoil) in [
        ("bad base64", json!("not base64!")),
        ("too few pixels", json!("/wAA")),
    ] {
        let mut v = good.clone();
        let second = {
            let mut s = v["images"][0].clone();
            s["id"] = json!(50);
            s["name"] = json!("ok");
            s
        };
        v["images"].as_array_mut().unwrap().push(second);
        v["images"][0]["pixels"] = spoil;
        let (show, lines) = Show::from_json(&v.to_string()).unwrap();
        assert!(
            lines.iter().any(|l| l.contains("image")),
            "{what}: {lines:?}"
        );
        let (loaded, _) = Engine::from_show(&show);
        let names: Vec<&str> = loaded.images().iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["ok"], "{what}");
    }
    // Larger than 256 on a side is malformed too.
    let mut v = good.clone();
    v["images"][0]["width"] = json!(300);
    let (show, lines) = Show::from_json(&v.to_string()).unwrap();
    assert!(lines.iter().any(|l| l.contains("image")), "{lines:?}");
    assert!(Engine::from_show(&show).0.images().is_empty());
}

#[test]
fn shw_41_the_entry_keeps_text_and_image_only_when_set() {
    let x: Entry = serde_json::from_value(json!({
        "shape": {"Map": "Linear"}, "attributes": ["Colour"], "map": {}
    }))
    .unwrap();
    let v = serde_json::to_value(&x).unwrap();
    assert!(
        v["map"].get("text").is_none() && v["map"].get("image").is_none(),
        "{v}"
    );
    assert_eq!(x.shape, Shape::Map(MapSource::Linear));
}
