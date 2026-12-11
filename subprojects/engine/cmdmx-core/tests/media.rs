//! The media library, core side (MLB-01): `specs/modules/media.md` MED-01..06 and SHW-44. The
//! daemon's side (files, import, hashes, collect) is `cmdmx-daemon/src/media.rs`; the wire is
//! IPC-73 in `cmdmx-daemon/src/ipc.rs`.
//!
//! API under test (`cmdmx_core::zone` unless noted):
//! - `MediaKind { Still, Video, Source }` (serde `"Still"`, `"Video"`, `"Source"`).
//! - `Media { id, kind, name, tags: Vec<String>, file, sha256, bytes: u64, width, height,
//!   duration, fps, codec: String, ndi_name: String, thumbnail }`, `Default` (kind `Video`). The
//!   show saves `{id, kind, name}` always and each other field only when it is set (not empty,
//!   not 0), so a still has no `duration` and a source no `file`.
//! - `MediaUser { kind: UserKind, zone: Option<ZoneId>, layer: Option<usize>, playback:
//!   Option<PlaybackId>, cue: Option<CueNumber>, palette: Option<u32>, label: String }`,
//!   `UserKind { Layer, Mask, Effect }` (serde `"Layer"`, `"Mask"`, `"Effect"`).
//! - `Engine::media_add(Media) -> Result<MediaId>`: checked per kind (a still: a file, a hash and
//!   sizes over 0; a video as ZON-12; a source: an NDI name of 1..=256 characters). An entry with
//!   the same `sha256` as one in the show returns that one's id and adds nothing. Ids are unique
//!   across kinds and never reused within a show: the show saves `media_next_id` (absent while
//!   no media was ever added).
//! - `Engine::media_source_add(ndi_name, name: Option<&str>) -> Result<MediaId>`: the source of
//!   that NDI name if there is one, else a new one named `name` or the NDI name.
//! - A zone layer given `Content::Ndi { source }` adds a source entry for it if none is there.
//! - `Engine::media_users(MediaId) -> Vec<MediaUser>`: zone layers (contents: `Video`, `Ndi` by
//!   the source's NDI name, a `Generator` whose map shows the still), masks (`Mask::Image`) and
//!   pixel effect entries (`map.image`) in the programmer, cues and palettes; zones first, in zone
//!   and layer order.
//! - `Engine::media_rename`, `media_tag(MediaId, &[String])` (trimmed, empty ones dropped,
//!   duplicates once, at most 32 characters each), `media_remove(MediaId)` (refused while used,
//!   the message naming the first user's label), `media_remove_unused() -> Vec<MediaId>`,
//!   `media_replace(MediaId, Media)` (same kind only; keeps id, name and tags, takes the file
//!   facts and thumbnail; clears missing), `media_relink(MediaId, &str)`.
//! - Stills' copies, live state (not saved, not undone): `media_still_pixels(MediaId, sha256:
//!   &str, width, height, rgb) -> Result<()>` makes a copy of at most 512 on the long side (zones,
//!   masks) and one of at most 256 (pixel effects, FX-86), each with `image::fit`;
//!   `media_copies(MediaId) -> Option<(&Image, &Image)>` (512, 256); `images()` lists the 256
//!   copies of the stills that are not missing, in id order, with the still's id and name;
//!   `media_stills_wanted() -> Vec<(MediaId, String /* file */, String /* sha256 */)>`: every
//!   still with a file, not missing, with no copies or copies made from another hash.
//! - `image_import(name, w, h, rgb) -> Result<MediaId>` (FX-86, kept): a still with no file yet
//!   (`file` empty), its copies made from the pixels. `media_unwritten() -> Vec<(MediaId,
//!   Image)>`: every still with no file, with its 256 copy; `media_still_written(MediaId, file,
//!   sha256, bytes, thumbnail)`: the daemon wrote it. While a still has no file, the show saves its
//!   256 copy in `images` (as schema 27), so nothing is lost.
//! - `media_mark_missing(&[MediaId])`: the ids become missing; one warning naming every file
//!   newly missing (MED-06).
//! - `Engine::media_live(MediaId) -> bool`: a source whose NDI name the finder lists and that is
//!   not silent.
//! - SHW-44, schema 29: `migrate` 28 -> 29 gives each `media` entry `kind: "Video"`, and a video
//!   whose id an image also has gets the next free id (every zone content that plays it
//!   follows); the show's `images` load as stills with the same ids and their copies.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use cmdmx_core::effect::{EffectApply, Entry, Map, MapSource};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use cmdmx_core::undo::History;
use cmdmx_core::zone::{
    Content, LayerSet, Mask, Media, MediaKind, Rect, UserKind, VideoMode, ZoneSet,
};
use common::{church, select};
use serde_json::{json, Value as Json};

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 2.0,
        h: 2.0,
        rot: 0.0,
    }
}

fn meta() -> Meta {
    Meta {
        name: "Media".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn still(name: &str, file: &str, hash: char) -> Media {
    Media {
        kind: MediaKind::Still,
        name: name.into(),
        file: file.into(),
        sha256: hash.to_string().repeat(64),
        bytes: 1000,
        width: 600,
        height: 300,
        ..Media::default()
    }
}

fn video(name: &str, file: &str, hash: char) -> Media {
    Media {
        kind: MediaKind::Video,
        name: name.into(),
        file: file.into(),
        sha256: hash.to_string().repeat(64),
        bytes: 5000,
        width: 1280,
        height: 720,
        duration: 4.0,
        fps: 25.0,
        codec: "h264".into(),
        ..Media::default()
    }
}

/// A generator layer content that shows `image`.
fn image_content(image: u32) -> Content {
    Content::Generator {
        source: MapSource::Image,
        map: Map {
            image: Some(image),
            ..Map::default()
        },
        colours: vec![
            cmdmx_core::colour::TargetColour {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            },
            cmdmx_core::colour::TargetColour {
                r: 1.0,
                g: 1.0,
                b: 1.0,
            },
        ],
        crossfade: 0.0,
    }
}

/// A pixel effect entry (FX-84 `Image`) on Dimmer showing `image`.
fn pixel_entry(image: u32) -> Entry {
    serde_json::from_value(json!({
        "shape": {"Map": "Image"}, "attributes": ["Dimmer"],
        "params": {"size": 1.0, "bpm": 60.0, "crossfade": 0.0, "mode": "Absolute"},
        "colours": [{"r": 0.0, "g": 0.0, "b": 0.0}, {"r": 1.0, "g": 1.0, "b": 1.0}],
        "map": {"image": image},
    }))
    .unwrap()
}

fn palette(number: u32, x: Entry) -> Palette {
    Palette {
        id: 100 + number,
        number,
        window: Window::Colours,
        handle: u16::try_from(number).unwrap(),
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: vec![x],
    }
}

/// 600 x 300 of one colour, RGB.
fn pixels(c: [u8; 3]) -> Vec<u8> {
    c.repeat(600 * 300)
}

// ---------- MED-01: entries ----------

#[test]
fn med_01_entries_of_three_kinds_get_ids_unique_across_kinds() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    let v = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    let n = e.media_source_add("PC (Beamer)", Some("Beamer")).unwrap();
    assert!(s != v && v != n && s != n);
    let kinds: Vec<MediaKind> = e.media().iter().map(|m| m.kind).collect();
    assert_eq!(
        kinds,
        vec![MediaKind::Still, MediaKind::Video, MediaKind::Source]
    );
    let src = e.media().iter().find(|m| m.id == n).unwrap();
    assert_eq!(
        (src.name.as_str(), src.ndi_name.as_str()),
        ("Beamer", "PC (Beamer)")
    );
    assert!(src.file.is_empty() && src.sha256.is_empty());
}

#[test]
fn med_01_each_kind_is_checked() {
    let mut e = church();
    let mut no_file = still("Logo", "", 'a');
    no_file.file.clear();
    assert!(e.media_add(no_file).is_err());
    let mut flat = still("Logo", "logo.png", 'a');
    flat.width = 0;
    assert!(e.media_add(flat).is_err());
    let mut no_length = video("Clouds", "clouds.mov", 'b');
    no_length.duration = 0.0;
    assert!(e.media_add(no_length).is_err());
    assert!(e.media_source_add("", None).is_err());
    assert!(e.media_source_add(&"x".repeat(257), None).is_err());
    assert!(e.media().is_empty());
}

#[test]
fn med_01_the_same_bytes_return_the_entry_already_there() {
    let mut e = church();
    let a = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    let again = e.media_add(still("Logo copy", "logo-2.png", 'a')).unwrap();
    assert_eq!(a, again);
    assert_eq!(e.media().len(), 1);
}

#[test]
fn med_01_ids_are_never_reused_within_a_show() {
    let mut e = church();
    let a = e.media_add(still("A", "a.png", 'a')).unwrap();
    let b = e.media_add(still("B", "b.png", 'b')).unwrap();
    e.media_remove(b).unwrap();
    let c = e.media_add(still("C", "c.png", 'c')).unwrap();
    assert!(c > b && b > a, "{a} {b} {c}");
    // and after a save and a load
    e.media_remove(c).unwrap();
    let (show, _) = Show::from_json(&e.to_show(meta()).to_json()).unwrap();
    let (mut back, _) = Engine::from_show(&show);
    let d = back.media_add(still("D", "d.png", 'd')).unwrap();
    assert!(d > c, "{d} after {c}");
}

#[test]
fn med_01_an_entry_saves_only_the_fields_of_its_kind() {
    let mut e = church();
    e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    let n = e.media_source_add("PC (Beamer)", None).unwrap();
    e.media_tag(n, &["Kerst".into()]).unwrap();
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    let s = &v["media"][0];
    assert_eq!(s["kind"], json!("Still"));
    assert_eq!(s["file"], json!("logo.png"));
    assert_eq!(s["bytes"], json!(1000));
    assert!(
        s.get("duration").is_none() && s.get("ndi_name").is_none(),
        "{s}"
    );
    assert!(s.get("tags").is_none(), "{s}");
    let src = &v["media"][1];
    assert_eq!(src["kind"], json!("Source"));
    assert_eq!(src["name"], json!("PC (Beamer)"));
    assert_eq!(src["tags"], json!(["Kerst"]));
    assert!(
        src.get("file").is_none() && src.get("sha256").is_none(),
        "{src}"
    );
}

// ---------- MED-02: stills are files, the core keeps copies ----------

#[test]
fn med_02_a_still_gets_a_512_and_a_256_copy() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    assert_eq!(
        e.media_stills_wanted(),
        vec![(s, "logo.png".to_string(), "a".repeat(64))]
    );
    assert!(e.images().is_empty(), "no copy yet");
    e.media_still_pixels(s, &"a".repeat(64), 600, 300, &pixels([255, 0, 0]))
        .unwrap();
    let (zone, fx) = e.media_copies(s).unwrap();
    assert_eq!((zone.width, zone.height), (512, 256));
    assert_eq!((fx.width, fx.height), (256, 128));
    assert_eq!(e.images().len(), 1);
    assert_eq!((e.images()[0].id, e.images()[0].name.as_str()), (s, "Logo"));
    assert!(e.media_stills_wanted().is_empty(), "made once");
}

#[test]
fn med_02_copies_are_remade_only_when_the_file_changes() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    e.media_still_pixels(s, &"a".repeat(64), 600, 300, &pixels([255, 0, 0]))
        .unwrap();
    e.media_rename(s, "Logo 2").unwrap();
    e.media_relink(s, "logo-moved.png").unwrap();
    assert!(e.media_stills_wanted().is_empty(), "same hash: same copies");
    e.media_replace(s, still("Other", "other.png", 'c'))
        .unwrap();
    assert_eq!(
        e.media_stills_wanted()[0].0,
        s,
        "a new hash wants new copies"
    );
}

#[test]
fn med_02_copies_are_refused_for_a_non_still_and_bad_pixels() {
    let mut e = church();
    let v = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    assert!(e
        .media_still_pixels(v, &"b".repeat(64), 600, 300, &pixels([0; 3]))
        .is_err());
    assert!(e
        .media_still_pixels(s, &"a".repeat(64), 600, 300, &[0; 3])
        .is_err());
    assert!(e.media_copies(s).is_none());
}

#[test]
fn med_02_an_imported_image_is_a_still_without_a_file_until_written() {
    let mut e = church();
    let s = e
        .image_import("Waves", 2, 1, &[255, 0, 0, 0, 0, 255])
        .unwrap();
    let m = e.media().iter().find(|m| m.id == s).unwrap();
    assert_eq!((m.kind, m.file.as_str()), (MediaKind::Still, ""));
    assert_eq!(e.images()[0].id, s);
    assert_eq!(e.media_unwritten().len(), 1);
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert_eq!(
        v["images"][0]["id"],
        json!(s),
        "the pixels are kept until written"
    );
    e.media_still_written(s, "Waves.png", &"d".repeat(64), 77, "")
        .unwrap();
    assert!(e.media_unwritten().is_empty());
    let m = e.media().iter().find(|m| m.id == s).unwrap();
    assert_eq!((m.file.as_str(), m.bytes), ("Waves.png", 77));
    assert_eq!(e.images()[0].id, s, "the copies stay");
    let v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert!(v.get("images").is_none(), "{v}");
}

// ---------- MED-03: sources ----------

#[test]
fn med_03_a_source_is_kept_by_name_once() {
    let mut e = church();
    let a = e.media_source_add("PC (Beamer)", None).unwrap();
    let b = e.media_source_add("PC (Beamer)", Some("Other")).unwrap();
    assert_eq!(a, b);
    assert_eq!(e.media().len(), 1);
    assert_eq!(e.media()[0].name, "PC (Beamer)");
}

#[test]
fn med_03_picking_an_ndi_source_for_a_layer_adds_it() {
    let mut e = church();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_layer_add(
        z,
        Content::Ndi {
            source: "PC (Beamer)".into(),
        },
        None,
    )
    .unwrap();
    let src: Vec<&Media> = e
        .media()
        .iter()
        .filter(|m| m.kind == MediaKind::Source)
        .collect();
    assert_eq!(src.len(), 1);
    assert_eq!(src[0].ndi_name, "PC (Beamer)");
}

#[test]
fn med_03_a_source_is_live_while_its_sender_sends() {
    let mut e = church();
    let n = e.media_source_add("PC (Beamer)", None).unwrap();
    assert!(!e.media_live(n), "not found yet");
    e.ndi_set(true, vec!["PC (Beamer)".into()]);
    assert!(e.media_live(n));
    e.ndi_set_silent("PC (Beamer)", true);
    assert!(!e.media_live(n), "silent is off");
    e.ndi_set_silent("PC (Beamer)", false);
    e.ndi_set(true, vec![]);
    assert!(!e.media_live(n), "gone is off");
}

// ---------- MED-04: used by ----------

#[test]
fn med_04_users_are_layers_masks_and_pixel_effects() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    e.media_still_pixels(s, &"a".repeat(64), 600, 300, &pixels([255; 3]))
        .unwrap();
    let v = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
    e.zone_layer_add(z, image_content(s), None).unwrap();
    e.zone_layer_add(
        z,
        Content::Video {
            media: v,
            mode: VideoMode::Loop,
        },
        None,
    )
    .unwrap();
    e.zone_layer_set(
        z,
        1,
        LayerSet::Mask(Mask::Image {
            image: s,
            invert: false,
        }),
    )
    .unwrap();
    e.add_palette(palette(7, pixel_entry(s))).unwrap();

    let users = e.media_users(s);
    let kinds: Vec<UserKind> = users.iter().map(|u| u.kind).collect();
    assert_eq!(
        kinds,
        vec![UserKind::Layer, UserKind::Mask, UserKind::Effect]
    );
    assert_eq!((users[0].zone, users[0].layer), (Some(z), Some(0)));
    assert_eq!((users[1].zone, users[1].layer), (Some(z), Some(1)));
    assert_eq!(users[2].palette, Some(7));
    assert!(users.iter().all(|u| !u.label.is_empty()), "{users:?}");
    assert!(users[0].label.contains("Stage"), "{:?}", users[0].label);

    let users = e.media_users(v);
    assert_eq!(users.len(), 1);
    assert_eq!((users[0].kind, users[0].layer), (UserKind::Layer, Some(1)));

    let n = e.media_source_add("PC (Beamer)", None).unwrap();
    assert!(e.media_users(n).is_empty());
    e.zone_layer_add(
        z,
        Content::Ndi {
            source: "PC (Beamer)".into(),
        },
        None,
    )
    .unwrap();
    assert_eq!(e.media_users(n)[0].layer, Some(2));
}

#[test]
fn med_04_a_pixel_effect_in_the_programmer_and_a_cue_is_a_user() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    e.media_still_pixels(s, &"a".repeat(64), 600, 300, &pixels([255; 3]))
        .unwrap();
    e.add_palette(palette(7, pixel_entry(s))).unwrap();
    select(&mut e, &[201, 202]);
    e.effect_apply(&EffectApply::Palette(7)).unwrap();
    let users = e.media_users(s);
    assert!(
        users.iter().any(|u| u.kind == UserKind::Effect
            && u.palette.is_none()
            && u.cue.is_none()
            && u.label.contains("programmer")),
        "{users:?}"
    );
    e.record_playback(&cmdmx_core::playback::PlaybackRecord::at(1, 1))
        .unwrap();
    let users = e.media_users(s);
    assert!(
        users
            .iter()
            .any(|u| u.kind == UserKind::Effect && u.cue.is_some() && u.playback.is_some()),
        "{users:?}"
    );
}

// ---------- MED-05: managing ----------

#[test]
fn med_05_rename_and_tags() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    e.media_rename(s, "Kerk logo").unwrap();
    assert!(e.media_rename(s, " ").is_err());
    e.media_tag(
        s,
        &[
            " Kerst ".into(),
            "".into(),
            "Achterwand".into(),
            "Kerst".into(),
        ],
    )
    .unwrap();
    let m = &e.media()[0];
    assert_eq!(m.name, "Kerk logo");
    assert_eq!(m.tags, vec!["Kerst".to_string(), "Achterwand".to_string()]);
    assert!(e.media_tag(s, &["x".repeat(33)]).is_err());
    assert!(e.media_tag(999, &[]).is_err());
}

#[test]
fn med_05_remove_is_refused_while_used_naming_the_first_user() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_layer_add(z, image_content(s), None).unwrap();
    let err = e.media_remove(s).unwrap_err().to_string();
    assert!(err.contains("Stage"), "{err}");
    assert_eq!(e.media().len(), 1);
}

#[test]
fn med_05_remove_unused_removes_every_entry_without_users() {
    let mut e = church();
    let used = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    let a = e.media_add(still("A", "a.png", 'a')).unwrap();
    let n = e.media_source_add("PC (Beamer)", None).unwrap();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_layer_add(
        z,
        Content::Video {
            media: used,
            mode: VideoMode::Loop,
        },
        None,
    )
    .unwrap();
    let mut gone = e.media_remove_unused();
    gone.sort_unstable();
    assert_eq!(gone, vec![a, n]);
    assert_eq!(e.media().len(), 1);
    assert_eq!(e.media()[0].id, used);
}

#[test]
fn med_05_replace_keeps_the_id_and_every_user_follows() {
    let mut e = church();
    let v = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    e.media_tag(v, &["Kerst".into()]).unwrap();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_layer_add(
        z,
        Content::Video {
            media: v,
            mode: VideoMode::Loop,
        },
        None,
    )
    .unwrap();
    e.media_set_missing(v, true);
    let mut new = video("Sea", "sea.mov", 'e');
    new.duration = 8.0;
    e.media_replace(v, new).unwrap();
    let m = &e.media()[0];
    assert_eq!(
        (m.id, m.name.as_str(), m.file.as_str()),
        (v, "Clouds", "sea.mov")
    );
    assert_eq!(m.tags, vec!["Kerst".to_string()]);
    assert_eq!((m.sha256.clone(), m.duration), ("e".repeat(64), 8.0));
    assert!(!e.media_missing(v));
    assert_eq!(e.media_users(v).len(), 1);
    assert!(
        e.media_replace(v, still("Logo", "logo.png", 'a')).is_err(),
        "a still cannot replace a video"
    );
}

#[test]
fn med_05_every_change_is_an_undo_step_and_undo_brings_a_removed_entry_back() {
    let mut e = church();
    let mut h = History::default();
    let s = h
        .edit(&mut e, "Import", None, |e| {
            e.media_add(still("Logo", "logo.png", 'a'))
        })
        .unwrap();
    h.edit(&mut e, "Tag", None, |e| e.media_tag(s, &["Kerst".into()]))
        .unwrap();
    h.edit(&mut e, "Remove", None, |e| e.media_remove(s))
        .unwrap();
    assert!(e.media().is_empty());
    h.undo(&mut e).unwrap();
    assert_eq!(e.media()[0].file, "logo.png", "back on the same file");
    assert_eq!(e.media()[0].tags, vec!["Kerst".to_string()]);
    h.undo(&mut e).unwrap();
    assert!(e.media()[0].tags.is_empty());
    h.edit(&mut e, "Remove unused", None, |e| {
        e.media_remove_unused();
        Ok(())
    })
    .unwrap();
    assert!(e.media().is_empty());
    h.undo(&mut e).unwrap();
    assert_eq!(e.media().len(), 1, "one step");
}

// ---------- MED-06: missing files ----------

#[test]
fn med_06_missing_files_warn_once_naming_the_files_and_users_draw_nothing() {
    let mut e = church();
    let s = e.media_add(still("Logo", "logo.png", 'a')).unwrap();
    e.media_still_pixels(s, &"a".repeat(64), 600, 300, &pixels([255; 3]))
        .unwrap();
    let v = e.media_add(video("Clouds", "clouds.mov", 'b')).unwrap();
    e.drain_warnings();
    e.media_mark_missing(&[s, v]);
    let warned: Vec<String> = e.drain_warnings().into_iter().map(|w| w.message).collect();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("logo.png") && warned[0].contains("clouds.mov"),
        "{warned:?}"
    );
    assert!(e.media_missing(s) && e.media_missing(v));
    assert!(e.images().is_empty(), "a missing still draws nothing");
    assert!(e.media_stills_wanted().is_empty());
    e.media_mark_missing(&[s]);
    assert!(e.drain_warnings().is_empty(), "once");
    e.media_relink(s, "logo.png").unwrap();
    assert!(!e.media_missing(s));
    assert_eq!(e.images().len(), 1);
}

// ---------- SHW-44: schema 28 ----------

/// A schema-27 show: image 1 (2 x 1, red | blue) used by a palette's pixel effect and a zone
/// mask, and video 1 played by the zone's layer.
fn schema_27() -> String {
    let mut e = church();
    let img = e
        .image_import("Waves", 2, 1, &[255, 0, 0, 0, 0, 255])
        .unwrap();
    assert_eq!(img, 1);
    e.add_palette(palette(7, pixel_entry(1))).unwrap();
    let z = e.zone_create("Stage", rect()).unwrap();
    e.zone_layer_add(z, image_content(1), None).unwrap();
    e.zone_layer_set(
        z,
        0,
        LayerSet::Mask(Mask::Image {
            image: 1,
            invert: false,
        }),
    )
    .unwrap();
    // Now make it what schema 27 wrote: no still entries, a video with id 1 and no kind.
    let mut v: Json = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    v["schema_version"] = json!(27);
    let show = v.as_object_mut().unwrap();
    show.remove("media_next_id");
    show.insert(
        "media".into(),
        json!([{
            "id": 1, "name": "Clouds", "file": "clouds.mov", "sha256": "b".repeat(64),
            "width": 1280, "height": 720, "duration": 4.0, "fps": 25.0
        }]),
    );
    v["zones"][0]["layers"][0]["contents"] = json!([{"kind": "Video", "media": 1, "mode": "Loop"}]);
    assert_eq!(v["images"][0]["id"], json!(1));
    v.to_string()
}

#[test]
fn shw_44_schema_28() {
    assert_eq!(SCHEMA_VERSION, 31);
    let json = church().to_show(meta()).to_json();
    let v: Json = serde_json::from_str(&json).unwrap();
    assert_eq!(v["schema_version"], json!(31));
    assert!(v.get("media").is_none() && v.get("images").is_none());
    assert!(v.get("media_next_id").is_none());
}

#[test]
fn shw_44_images_become_stills_with_the_same_ids_and_videos_move_aside() {
    let (show, lines) = Show::from_json(&schema_27()).unwrap();
    assert!(lines.iter().any(|l| l.starts_with("28 -> 29")), "{lines:?}");
    let (e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let still = e.media().iter().find(|m| m.id == 1).unwrap();
    assert_eq!(
        (still.kind, still.name.as_str()),
        (MediaKind::Still, "Waves")
    );
    assert_eq!((still.width, still.height), (2, 1));
    assert!(still.file.is_empty(), "the daemon writes it");
    let video = e
        .media()
        .iter()
        .find(|m| m.kind == MediaKind::Video)
        .unwrap();
    assert_eq!(video.name, "Clouds");
    assert_ne!(video.id, 1, "image 1 keeps id 1");
    let layer = &e.zones()[0].layers[0];
    assert_eq!(
        layer.contents,
        vec![Content::Video {
            media: video.id,
            mode: VideoMode::Loop
        }],
        "the layer follows the video"
    );
    assert_eq!(
        e.images()[0].id,
        1,
        "the pixel effect and the mask keep image 1"
    );
    assert_eq!(e.media_unwritten().len(), 1);
    let kinds: Vec<UserKind> = e.media_users(1).iter().map(|u| u.kind).collect();
    assert_eq!(kinds, vec![UserKind::Mask, UserKind::Effect]);
}

#[test]
fn shw_44_a_written_show_has_no_images_and_round_trips() {
    let (show, _) = Show::from_json(&schema_27()).unwrap();
    let (mut e, _) = Engine::from_show(&show);
    e.media_still_written(1, "Waves.png", &"d".repeat(64), 90, "")
        .unwrap();
    let json = e.to_show(meta()).to_json();
    let v: Json = serde_json::from_str(&json).unwrap();
    assert!(v.get("images").is_none());
    assert_eq!(v["media"][0]["kind"], json!("Still"));
    let (back, lines) = Show::from_json(&json).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(back.to_json(), json, "a round trip keeps the bytes");
    let (loaded, _) = Engine::from_show(&back);
    assert_eq!(loaded.media(), e.media());
    assert_eq!(
        loaded.media_stills_wanted(),
        vec![(1, "Waves.png".to_string(), "d".repeat(64))],
        "a loaded still asks for its copies"
    );
}

#[test]
fn shw_44_an_unwritten_still_round_trips_with_its_pixels() {
    let mut e = church();
    let s = e
        .image_import("Waves", 2, 1, &[255, 0, 0, 0, 0, 255])
        .unwrap();
    let json = e.to_show(meta()).to_json();
    let (back, lines) = Show::from_json(&json).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    let (loaded, _) = Engine::from_show(&back);
    assert_eq!(loaded.media(), e.media());
    assert_eq!(loaded.images()[0].pixels, e.images()[0].pixels);
    assert_eq!(loaded.media_unwritten()[0].0, s);
    assert_eq!(back.to_json(), json);
}
