//! What the Composer reads and makes (ZNB-03): `specs/modules/zones.md` ZON-15's previews and
//! ZON-19's templates, on the core side. The daemon's message is `cmdmx-daemon` `preview.rs`.
//!
//! API under test:
//! - `Engine::zone_preview(zone, layer: Option<usize>, side, &mut Vec<u8>) -> bool`: `side` ×
//!   `side` 8-bit RGBA, rows top first, the top row the back of the canvas (v = 1); pixel (x, y)
//!   at u = (x + ½)/side, v = 1 − (y + ½)/side. `None` is the composite (ZON-05); `Some(i)` is
//!   layer i alone over transparent black at full opacity, its mask applied (`Below` as if under
//!   white). False (and `out` untouched) for an unknown zone or layer.
//! - `Engine::zone_look(zone) -> Option<ZoneLook>`: the zone fixture's values of the last tick,
//!   decoded: `intensity` and per layer `LayerLook {opacity, content, offset, scale, rotation,
//!   tint, speed, brightness}`; `content` is the entry drawn (the one faded into past half way).
//! - `Engine::zone_create_with(name, rect: Option<Rect>, template: Option<Template>)` and
//!   `Engine::zone_from_selection_with(name, template)`; `Template::{ColourWave, Ripple, Text,
//!   Video { media: Option<MediaId> }}`. No rect: the box around every placed fixture plus
//!   0.25 m a side, else 4 × 3 m around (0, 0). A template leaves Intensity 0 in the programmer.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::MapSource;
use cmdmx_core::engine::Engine;
use cmdmx_core::gel::GelTable;
use cmdmx_core::palette::{GlobalValue, Palette, Window};
use cmdmx_core::patch::{Fixture, FixtureId, PlaceEdit};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::value::{Stored, Value};
use cmdmx_core::zone::{
    Blend, Content, LayerSet, Mask, MaskShape, Media, Rect, Template, VideoMode, ZoneSet,
};
use common::{church, select};

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

const RED: TargetColour = TargetColour {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};
const BLUE: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 1.0,
};
const BLACK: TargetColour = TargetColour {
    r: 0.0,
    g: 0.0,
    b: 0.0,
};
const GREEN: TargetColour = TargetColour {
    r: 0.0,
    g: 1.0,
    b: 0.0,
};

fn solid(c: TargetColour) -> Content {
    Content::Solid {
        colour: c,
        palette: None,
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        x,
        y,
        z: 0.0,
        w,
        h,
        rot: 0.0,
    }
}

/// The church rig plus RGB pars 251–253; `placed` of them placed at x 0, 1, 2 (y 0).
fn rig(placed: usize) -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    for (n, id) in (251..=253).enumerate() {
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
            address: 41 + 4 * u16::try_from(n).unwrap(),
        })
        .unwrap();
        if n < placed {
            let edit = PlaceEdit {
                x: Some(n as f32),
                y: Some(0.0),
                ..Default::default()
            };
            e.patch_place(&[id], &edit).unwrap();
        }
    }
    e
}

fn pixel(buf: &[u8], side: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * side + x) * 4;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

fn level(e: &Engine, f: FixtureId, name: &str) -> Option<f32> {
    match e.programmer().stored_item(Item::fixture(f), name) {
        Some(Stored::Value(Value::Level(l))) => Some(l),
        _ => None,
    }
}

fn colour_palette(e: &mut Engine, number: u32, c: TargetColour) {
    let mut global = BTreeMap::new();
    global.insert("Colour".to_string(), GlobalValue::Value(Value::Colour(c)));
    e.add_palette(Palette {
        id: number,
        number,
        window: Window::Colours,
        handle: u16::try_from(number).unwrap(),
        legend: format!("P{number}"),
        icon: None,
        global,
        shared: BTreeMap::new(),
        shared_cells: BTreeMap::new(),
        fixtures: BTreeMap::new(),
        effects: Vec::new(),
    })
    .unwrap();
}

fn near_c(a: TargetColour, b: TargetColour) -> bool {
    (a.r - b.r).abs() < 1e-3 && (a.g - b.g).abs() < 1e-3 && (a.b - b.b).abs() < 1e-3
}

// ---- ZON-15 previews ---------------------------------------------------------------------------

#[test]
fn zon_15_a_preview_is_side_by_side_rgba_with_the_back_on_top() {
    let mut e = rig(3);
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    // Moved half a canvas to the back and cut by a hard rectangle: the back half only.
    e.zone_layer_set(z, 0, LayerSet::Offset([0.0, 0.5]))
        .unwrap();
    e.zone_layer_set(
        z,
        0,
        LayerSet::Mask(Mask::Shape {
            shape: MaskShape::Rect,
            softness: 0.0,
            invert: false,
        }),
    )
    .unwrap();
    e.tick(0.0);
    let mut buf = Vec::new();
    assert!(e.zone_preview(z, None, 64, &mut buf));
    assert_eq!(buf.len(), 64 * 64 * 4);
    assert_eq!(
        pixel(&buf, 64, 10, 5),
        [255, 0, 0, 255],
        "the top row is the back"
    );
    assert_eq!(
        pixel(&buf, 64, 10, 60),
        [0, 0, 0, 0],
        "the front is transparent"
    );
}

#[test]
fn zon_15_a_layer_preview_is_the_layer_alone_at_full_opacity() {
    let mut e = rig(3);
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_add(z, solid(BLUE), None).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Opacity(0.5)).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Mask(Mask::Below { invert: false }))
        .unwrap();
    e.tick(0.0);
    let mut top = Vec::new();
    assert!(e.zone_preview(z, Some(1), 8, &mut top));
    assert_eq!(top.len(), 8 * 8 * 4);
    assert_eq!(pixel(&top, 8, 3, 3), [0, 0, 255, 255]);
    let mut bottom = Vec::new();
    assert!(e.zone_preview(z, Some(0), 8, &mut bottom));
    assert_eq!(pixel(&bottom, 8, 3, 3), [255, 0, 0, 255]);
    let mut all = Vec::new();
    assert!(e.zone_preview(z, None, 8, &mut all));
    // Over: red + 0.5 (blue − red) under a Below mask of brightness 1.
    assert_eq!(pixel(&all, 8, 3, 3), [128, 0, 128, 255]);
}

#[test]
fn zon_15_a_layer_preview_ignores_the_layers_blend() {
    // Found in the ZNB-03 hand check: a Multiply layer drawn alone over black was black.
    let mut e = rig(3);
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_layer_add(z, solid(BLUE), None).unwrap();
    e.zone_layer_set(z, 1, LayerSet::Blend(Blend::Multiply))
        .unwrap();
    e.tick(0.0);
    let mut top = Vec::new();
    assert!(e.zone_preview(z, Some(1), 8, &mut top));
    assert_eq!(pixel(&top, 8, 3, 3), [0, 0, 255, 255], "the layer alone");
    let mut all = Vec::new();
    assert!(e.zone_preview(z, None, 8, &mut all));
    assert_eq!(pixel(&all, 8, 3, 3), [0, 0, 0, 255], "red times blue");
}

#[test]
fn zon_15_an_unknown_zone_or_layer_has_no_preview() {
    let mut e = rig(3);
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.tick(0.0);
    let mut buf = vec![7];
    assert!(!e.zone_preview(z + 9, None, 64, &mut buf));
    assert!(!e.zone_preview(z, Some(0), 64, &mut buf));
    assert_eq!(buf, vec![7], "untouched");
    assert!(
        e.zone_preview(z, None, 4, &mut buf),
        "no layers: transparent"
    );
    assert_eq!(buf, vec![0; 4 * 4 * 4]);
}

#[test]
fn zon_15_the_look_is_the_zone_fixtures_values_of_the_last_tick() {
    let mut e = rig(3);
    let z = e.zone_create("Stage", rect(1.0, 0.0, 4.0, 2.0)).unwrap();
    e.zone_layer_add(z, solid(RED), None).unwrap();
    e.zone_content_add(z, 0, solid(BLUE)).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(0.8)]).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Scale(2.0)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Tint(GREEN)).unwrap();
    e.zone_layer_set(z, 0, LayerSet::Content(solid(BLUE)))
        .unwrap();
    e.tick(0.0);
    let look = e.zone_look(z).unwrap();
    assert!((look.intensity - 0.8).abs() < 1e-3);
    assert_eq!(look.layers.len(), 1);
    let l = look.layers[0];
    assert!((l.opacity - 0.5).abs() < 1e-3);
    assert!((l.scale - 2.0).abs() < 1e-2);
    assert!(near_c(l.tint, GREEN));
    assert_eq!(l.content, 1);
    assert!((l.speed - 1.0).abs() < 1e-2);
    assert!(e.zone_look(z + 9).is_none());
}

// ---- ZON-19 templates --------------------------------------------------------------------------

fn generator(e: &Engine, z: u32, layer: usize) -> (MapSource, Vec<TargetColour>, String) {
    match &e.zone(z).unwrap().layers[layer].contents[0] {
        Content::Generator {
            source,
            colours,
            map,
            ..
        } => (*source, colours.clone(), map.text.clone()),
        other => panic!("not a generator: {other:?}"),
    }
}

#[test]
fn zon_19_colour_wave_is_a_linear_layer_through_two_palettes_at_10_bpm() {
    let mut e = rig(3);
    colour_palette(&mut e, 4, BLUE);
    colour_palette(&mut e, 2, GREEN);
    let z = e
        .zone_create_with("Wave", None, Some(Template::ColourWave))
        .unwrap();
    let zone = e.zone(z).unwrap();
    assert_eq!(zone.layers.len(), 1);
    assert_eq!(zone.bpm, 10.0);
    let (source, colours, _) = generator(&e, z, 0);
    assert_eq!(source, MapSource::Linear);
    assert_eq!(colours, vec![GREEN, BLUE], "by palette number");
}

#[test]
fn zon_19_without_palettes_the_colours_are_lee_105_and_119() {
    let mut e = rig(3);
    let z = e
        .zone_create_with("Ripple", None, Some(Template::Ripple))
        .unwrap();
    let (source, colours, _) = generator(&e, z, 0);
    assert_eq!(source, MapSource::Radial);
    let lee = GelTable::lee();
    assert_eq!(
        colours,
        vec![lee.colour(105).unwrap(), lee.colour(119).unwrap()]
    );
}

#[test]
fn zon_19_text_is_the_zone_name_over_a_solid() {
    let mut e = rig(3);
    colour_palette(&mut e, 1, BLUE);
    let z = e
        .zone_create_with("Hello", None, Some(Template::Text))
        .unwrap();
    let zone = e.zone(z).unwrap();
    assert_eq!(zone.layers.len(), 2);
    assert_eq!(zone.layers[0].contents[0], solid(BLUE));
    assert_eq!(zone.layers[1].blend, Blend::Max);
    let (source, colours, text) = generator(&e, z, 1);
    assert_eq!(source, MapSource::Text);
    assert_eq!(text, "Hello");
    assert_eq!(colours, vec![TargetColour::WHITE, BLACK]);
}

fn video(e: &mut Engine, name: &str) -> u32 {
    e.media_add(Media {
        id: 0,
        name: name.into(),
        file: format!("{name}.mov"),
        sha256: "00".into(),
        width: 64,
        height: 36,
        duration: 4.0,
        fps: 25.0,
        thumbnail: String::new(),
        ..Media::default()
    })
    .unwrap()
}

#[test]
fn zon_19_video_plays_the_first_video_or_the_one_named() {
    let mut e = rig(3);
    assert!(
        e.zone_create_with("V", None, Some(Template::Video { media: None }))
            .is_err(),
        "an empty library is refused"
    );
    assert!(e.zones().is_empty(), "and makes no zone");
    let a = video(&mut e, "a");
    let b = video(&mut e, "b");
    let z = e
        .zone_create_with("V", None, Some(Template::Video { media: None }))
        .unwrap();
    assert_eq!(
        e.zone(z).unwrap().layers[0].contents[0],
        Content::Video {
            media: a,
            mode: VideoMode::Loop
        }
    );
    let y = e
        .zone_create_with("W", None, Some(Template::Video { media: Some(b) }))
        .unwrap();
    assert_eq!(
        e.zone(y).unwrap().layers[0].contents[0],
        Content::Video {
            media: b,
            mode: VideoMode::Loop
        }
    );
    assert!(e
        .zone_create_with("X", None, Some(Template::Video { media: Some(99) }))
        .is_err());
}

#[test]
fn zon_19_a_template_leaves_intensity_0_in_the_programmer() {
    let mut e = rig(3);
    let z = e
        .zone_create_with("Wave", None, Some(Template::ColourWave))
        .unwrap();
    let f = e.zone(z).unwrap().fixture;
    assert_eq!(level(&e, f, "Intensity"), Some(0.0));
    let y = e.zone_create_with("Empty", None, None).unwrap();
    let g = e.zone(y).unwrap().fixture;
    assert_eq!(
        level(&e, g, "Intensity"),
        None,
        "an empty zone is left alone"
    );
}

#[test]
fn zon_19_no_rect_is_the_box_around_every_placed_fixture() {
    let mut e = rig(3);
    let z = e.zone_create_with("All", None, None).unwrap();
    assert_eq!(e.zone(z).unwrap().rect, rect(1.0, 0.0, 2.5, 0.5));
    let mut none = rig(0);
    let y = none.zone_create_with("All", None, None).unwrap();
    assert_eq!(none.zone(y).unwrap().rect, rect(0.0, 0.0, 4.0, 3.0));
    let given = rect(5.0, 5.0, 1.0, 1.0);
    let x = e.zone_create_with("Given", Some(given), None).unwrap();
    assert_eq!(e.zone(x).unwrap().rect, given);
}

#[test]
fn zon_19_a_template_from_the_selection() {
    let mut e = rig(3);
    select(&mut e, &[251, 252]);
    let z = e
        .zone_from_selection_with("Front", Some(Template::Ripple))
        .unwrap();
    assert_eq!(e.zone(z).unwrap().rect, rect(0.5, 0.0, 1.5, 0.5));
    assert_eq!(e.zone(z).unwrap().layers.len(), 1);
}

// ---- ZNB-05: Ambilight (ZON-19) -----------------------------------------------------------------

#[test]
fn zon_19_ambilight_is_one_ndi_layer_with_colour_output_on_the_first_source() {
    let mut e = rig(3);
    let none = e.zone_create_with("A", None, Some(Template::Ambilight { source: None }));
    assert!(
        none.unwrap_err()
            .to_string()
            .contains("No NDI source found"),
        "no source known is refused"
    );
    assert!(e.zones().is_empty(), "and makes no zone");
    e.ndi_set(true, vec!["STUDIO (Screen)".into(), "STUDIO (Cam)".into()]);
    let z = e
        .zone_create_with("A", None, Some(Template::Ambilight { source: None }))
        .unwrap();
    let zone = e.zone(z).unwrap();
    assert_eq!(zone.layers.len(), 1);
    assert_eq!(
        zone.layers[0].contents,
        vec![Content::Ndi {
            source: "STUDIO (Screen)".into()
        }]
    );
    assert_eq!(zone.output, Some(cmdmx_core::effect::MapOutput::Colour));
    let f = zone.fixture;
    assert_eq!(level(&e, f, "Intensity"), Some(0.0), "Intensity 0");
    let y = e
        .zone_create_with(
            "B",
            None,
            Some(Template::Ambilight {
                source: Some("STUDIO (Cam)".into()),
            }),
        )
        .unwrap();
    assert_eq!(
        e.zone(y).unwrap().layers[0].contents,
        vec![Content::Ndi {
            source: "STUDIO (Cam)".into()
        }],
        "a source named is taken even when it is not in the list"
    );
}
