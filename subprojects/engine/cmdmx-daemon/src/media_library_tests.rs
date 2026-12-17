//! The media library, daemon side (MLB-01): `specs/modules/media.md` MED-01, 02, 06, 07 and
//! SHW-44's files. The core side is `cmdmx-core/tests/media.rs`.
//!
//! API under test (`crate::media`):
//! - `import_many(paths: &[String], media_dir: &Path, helper: &[String]) -> (Vec<Media>,
//!   Vec<String>)`: sorted by extension (case ignored): `png`, `jpg`, `jpeg`, `heic`, `tif`,
//!   `tiff` go through `import_still`, `mov`, `mp4`, `m4v` through `import` (ZON-12); anything
//!   else, and any file that fails, gives one warning naming it; the rest import, in the order
//!   given.
//! - `import_still(src: &Path, media_dir: &Path) -> Result<Media, String>`: at most 50 MB; a
//!   still with `file` (the copy's name, as `import` names a video's), `sha256` and `bytes` of the
//!   copy, `width`, `height` and a `thumbnail`: a PNG, base64, at most 96 on the long side. A
//!   long side over 4096 is scaled down to 4096 on import, and HEIC and TIFF become JPEG and PNG
//!   (macOS `sips`), so the folder only holds PNG and JPEG.
//! - `load_stills(engine: &mut Engine, media_dir: &Path) -> Vec<String>`: decodes every still
//!   `Engine::media_stills_wanted` names and gives the core its pixels; a file that cannot be read
//!   is a warning. (The daemon's loop does the decoding on a worker thread.)
//! - `write_stills(engine: &mut Engine, media_dir: &Path) -> Vec<String>`: writes every still
//!   `Engine::media_unwritten` names as `<name>.png` (named as `import` names, the same bytes
//!   reuse the file) and calls `Engine::media_still_written`.
//! - `resolve(engine: &mut Engine, show_media: Option<&Path>, media_dir: &Path)`: for every still
//!   and video whose `media_dir/file` is not there: the file of the same hash (only files of
//!   `bytes` length are hashed) in `show_media` first, then in `media_dir`; found in `show_media`
//!   it is copied into `media_dir`; the entry is relinked to the name in `media_dir`. The rest are
//!   `media_mark_missing` (one warning).
//! - `collect(show_json: &str, show: &str, files: &[String], media_dir: &Path, dest: &Path,
//!   free_bytes: u64, progress: &mut dyn FnMut(usize, usize)) -> Result<(), String>`: writes
//!   `dest/<show>.cmdmx.json` and `dest/Media/<file>` for each file; refused, with nothing
//!   written, when the files and the show need more than `free_bytes`; `progress(done, total)`
//!   after each file.

use super::*;
use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::image::base64_decode;
use cmdmx_core::show::{Meta, Show};
use cmdmx_core::zone::MediaKind;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cmdmx-medlib-test-{name}"));
    drop(std::fs::remove_dir_all(&d));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn png_bytes(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().unwrap();
    wr.write_image_data(&rgb.repeat((w * h) as usize)).unwrap();
    wr.finish().unwrap();
    out
}

fn write_png(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
    std::fs::write(path, png_bytes(w, h, rgb)).unwrap();
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    let d = png::Decoder::new(std::io::Cursor::new(bytes));
    let r = d.read_info().unwrap();
    (r.info().width, r.info().height)
}

fn meta() -> Meta {
    Meta {
        name: "Kerk".into(),
        created: "2026-12-10T09:00:00Z".into(),
        modified: "2026-12-10T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

fn fake_helper() -> Vec<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-media.py");
    vec![
        script.to_string_lossy().into_owned(),
        "--fake".into(),
        "ok".into(),
    ]
}

// ---------- MED-01: import ----------

#[test]
fn med_01_import_still_copies_the_file_and_describes_it() {
    let dir = tmp("still");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("Logo.png"), 600, 300, [255, 0, 0]);
    let m = import_still(&src.join("Logo.png"), &media).unwrap();
    assert_eq!(m.kind, MediaKind::Still);
    assert_eq!((m.name.as_str(), m.file.as_str()), ("Logo", "Logo.png"));
    assert_eq!((m.width, m.height), (600, 300));
    let copy = std::fs::read(media.join("Logo.png")).unwrap();
    assert_eq!(m.bytes, copy.len() as u64);
    assert_eq!(m.sha256.len(), 64);
    let thumb = base64_decode(&m.thumbnail).unwrap();
    assert_eq!(png_size(&thumb), (96, 48));
}

#[test]
fn med_01_import_many_sorts_by_extension_and_names_what_it_refuses() {
    let dir = tmp("many");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("a.PNG"), 4, 2, [0, 255, 0]);
    std::fs::write(src.join("notes.txt"), b"hello").unwrap();
    std::fs::write(src.join("clip.mov"), b"abc").unwrap();
    std::fs::write(src.join("broken.png"), b"not a png").unwrap();
    let paths: Vec<String> = ["a.PNG", "notes.txt", "clip.mov", "broken.png"]
        .iter()
        .map(|f| src.join(f).to_string_lossy().into_owned())
        .collect();
    let (added, warnings) = import_many(&paths, &media, &fake_helper());
    let kinds: Vec<MediaKind> = added.iter().map(|m| m.kind).collect();
    assert_eq!(kinds, vec![MediaKind::Still, MediaKind::Video]);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("notes.txt"), "{warnings:?}");
    assert!(warnings[1].contains("broken.png"), "{warnings:?}");
}

#[test]
fn med_01_a_still_over_50_mb_is_refused() {
    let dir = tmp("big");
    let src = dir.join("huge.png");
    let f = std::fs::File::create(&src).unwrap();
    f.set_len(50 * 1024 * 1024 + 1).unwrap();
    let err = import_still(&src, &dir.join("Media")).unwrap_err();
    assert!(err.contains("50 MB"), "{err}");
}

#[cfg(target_os = "macos")]
#[test]
fn med_01_a_large_still_is_scaled_to_4096_and_a_tiff_becomes_a_png() {
    let dir = tmp("scale");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("wide.png"), 5000, 10, [9, 9, 9]);
    let m = import_still(&src.join("wide.png"), &media).unwrap();
    assert_eq!(m.width, 4096);
    assert_eq!(
        png_size(&std::fs::read(media.join(&m.file)).unwrap()).0,
        4096
    );
    let ok = std::process::Command::new("sips")
        .args(["-s", "format", "tiff"])
        .arg(src.join("wide.png"))
        .arg("--out")
        .arg(src.join("pic.tiff"))
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok);
    let t = import_still(&src.join("pic.tiff"), &media).unwrap();
    assert!(t.file.ends_with(".png"), "{}", t.file);
    assert_eq!(t.width, 4096);
}

// ---------- MED-02: the core gets its copies ----------

#[test]
fn med_02_load_stills_gives_the_core_its_copies() {
    let dir = tmp("load");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("Logo.png"), 600, 300, [255, 0, 0]);
    let mut e = Engine::new(Settings::default());
    let id = e
        .media_add(import_still(&src.join("Logo.png"), &media).unwrap())
        .unwrap();
    let warned = load_stills(&mut e, &media);
    assert!(warned.is_empty(), "{warned:?}");
    let (zone, fx) = e.media_copies(id).unwrap();
    assert_eq!((zone.width, fx.width), (512, 256));
    assert_eq!(zone.at(0, 0), Some([255, 0, 0]));
    assert!(e.media_stills_wanted().is_empty());
}

// ---------- SHW-44: images out of the show into the folder ----------

#[test]
fn shw_44_write_stills_moves_an_images_pixels_into_the_media_folder() {
    let dir = tmp("write");
    let media = dir.join("Media");
    let mut e = Engine::new(Settings::default());
    let id = e
        .image_import("Waves", 2, 1, &[255, 0, 0, 0, 0, 255])
        .unwrap();
    let warned = write_stills(&mut e, &media);
    assert!(warned.is_empty(), "{warned:?}");
    let m = e.media().iter().find(|m| m.id == id).unwrap().clone();
    assert_eq!(m.file, "Waves.png");
    let bytes = std::fs::read(media.join("Waves.png")).unwrap();
    assert_eq!(png_size(&bytes), (2, 1));
    assert_eq!(m.bytes, bytes.len() as u64);
    assert!(!m.thumbnail.is_empty());
    assert!(e.media_unwritten().is_empty());
    let v: serde_json::Value = serde_json::from_str(&e.to_show(meta()).to_json()).unwrap();
    assert!(v.get("images").is_none(), "{v}");
    // A second still of the same name but other pixels gets its own file.
    e.image_import("Waves", 1, 1, &[0, 255, 0]).unwrap();
    write_stills(&mut e, &media);
    assert!(media.join("Waves-2.png").is_file());
}

// ---------- MED-06: missing files ----------

#[test]
fn med_06_a_missing_file_is_found_by_its_hash_show_folder_first() {
    let dir = tmp("resolve");
    let (src, media, show_media) = (dir.join("in"), dir.join("Media"), dir.join("Show/Media"));
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(&show_media).unwrap();
    write_png(&src.join("Logo.png"), 8, 8, [1, 2, 3]);
    write_png(&src.join("Sea.png"), 8, 8, [4, 5, 6]);
    let mut e = Engine::new(Settings::default());
    let logo = e
        .media_add(import_still(&src.join("Logo.png"), &media).unwrap())
        .unwrap();
    let sea = e
        .media_add(import_still(&src.join("Sea.png"), &media).unwrap())
        .unwrap();
    // Logo now lives only in the show's folder, under another name; Sea was renamed in the
    // media folder.
    std::fs::rename(media.join("Logo.png"), show_media.join("logo kopie.png")).unwrap();
    std::fs::rename(media.join("Sea.png"), media.join("zee.png")).unwrap();
    resolve(&mut e, Some(&show_media), &media);
    let file = |id| e.media().iter().find(|m| m.id == id).unwrap().file.clone();
    assert!(
        media.join(file(logo)).is_file(),
        "copied into the media folder"
    );
    assert_eq!(file(sea), "zee.png");
    assert!(!e.media_missing(logo) && !e.media_missing(sea));
    assert!(e.drain_warnings().is_empty(), "silently");
}

#[test]
fn med_06_a_file_not_found_anywhere_is_missing_with_one_warning() {
    let dir = tmp("gone");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("A.png"), 8, 8, [1, 2, 3]);
    write_png(&src.join("B.png"), 8, 8, [4, 5, 6]);
    let mut e = Engine::new(Settings::default());
    let a = e
        .media_add(import_still(&src.join("A.png"), &media).unwrap())
        .unwrap();
    let b = e
        .media_add(import_still(&src.join("B.png"), &media).unwrap())
        .unwrap();
    std::fs::remove_dir_all(&media).unwrap();
    e.drain_warnings();
    resolve(&mut e, None, &media);
    assert!(e.media_missing(a) && e.media_missing(b));
    let warned = e.drain_warnings();
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].message.contains("A.png") && warned[0].message.contains("B.png"));
}

// ---------- MED-07: collect media ----------

#[test]
fn med_07_collect_writes_the_show_and_its_files_into_one_folder() {
    let dir = tmp("collect");
    let (media, dest) = (dir.join("Media"), dir.join("Out"));
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("a.png"), b"aaaa").unwrap();
    std::fs::write(media.join("b.mov"), b"bbbbbbbb").unwrap();
    let mut seen = Vec::new();
    collect(
        "{\"schema_version\": 28}\n",
        "Kerk",
        &["a.png".into(), "b.mov".into()],
        &media,
        &dest,
        1 << 30,
        &mut |done, total| seen.push((done, total)),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(dest.join("Kerk.cmdmx.json")).unwrap(),
        "{\"schema_version\": 28}\n"
    );
    assert_eq!(std::fs::read(dest.join("Media/a.png")).unwrap(), b"aaaa");
    assert_eq!(
        std::fs::read(dest.join("Media/b.mov")).unwrap(),
        b"bbbbbbbb"
    );
    assert_eq!(seen.last(), Some(&(2, 2)));
}

#[test]
fn med_07_collect_without_room_writes_nothing() {
    let dir = tmp("noroom");
    let (media, dest) = (dir.join("Media"), dir.join("Out"));
    std::fs::create_dir_all(&media).unwrap();
    std::fs::write(media.join("b.mov"), vec![0u8; 1000]).unwrap();
    let err = collect(
        "{}\n",
        "Kerk",
        &["b.mov".into()],
        &media,
        &dest,
        100,
        &mut |_, _| {},
    )
    .unwrap_err();
    assert!(err.to_lowercase().contains("room"), "{err}");
    assert!(!dest.exists() || std::fs::read_dir(&dest).unwrap().next().is_none());
}

#[test]
fn med_07_a_collected_show_finds_its_files_in_its_own_folder() {
    let dir = tmp("collected");
    let (src, media, dest) = (dir.join("in"), dir.join("Media"), dir.join("Out"));
    std::fs::create_dir_all(&src).unwrap();
    write_png(&src.join("Logo.png"), 8, 8, [1, 2, 3]);
    let mut e = Engine::new(Settings::default());
    let id = e
        .media_add(import_still(&src.join("Logo.png"), &media).unwrap())
        .unwrap();
    let json = e.to_show(meta()).to_json();
    collect(
        &json,
        "Kerk",
        &["Logo.png".into()],
        &media,
        &dest,
        1 << 30,
        &mut |_, _| {},
    )
    .unwrap();
    // On another Mac: an empty media folder.
    let other = dir.join("Other Media");
    let (show, _) =
        Show::from_json(&std::fs::read_to_string(dest.join("Kerk.cmdmx.json")).unwrap()).unwrap();
    let (mut loaded, _) = Engine::from_show(&show);
    resolve(&mut loaded, Some(&dest.join("Media")), &other);
    assert!(!loaded.media_missing(id));
    assert!(other.join("Logo.png").is_file());
}

// ---------- TML-15: sound files ----------
//
// API: `import_sound(src, media_dir, helper) -> Result<Media, String>`: WAV, AIFF, MP3, M4A and
// FLAC (`wav`, `aif`, `aiff`, `mp3`, `m4a`, `flac`, case ignored), at most 500 MB
// (`MAX_SOUND_BYTES`), read by the helper's `--probe-sound <path>` (one JSON line `{"duration":
// seconds, "codec": …}`); `import_many` sends these files through it.

fn sound_helper(facts: &str) -> Vec<String> {
    let mut h = fake_helper();
    if let Some(mode) = h.last_mut() {
        *mode = facts.into();
    }
    h
}

#[test]
fn med_01_a_sound_is_copied_and_described() {
    let dir = tmp("sound");
    let (src, media) = (dir.join("in"), dir.join("Media"));
    std::fs::create_dir_all(&src).unwrap();
    for (i, name) in ["a.wav", "b.AIF", "c.aiff", "d.mp3", "e.M4A", "f.flac"]
        .iter()
        .enumerate()
    {
        std::fs::write(src.join(name), vec![i as u8; 10 + i]).unwrap();
    }
    let paths: Vec<String> = ["a.wav", "b.AIF", "c.aiff", "d.mp3", "e.M4A", "f.flac"]
        .iter()
        .map(|f| src.join(f).to_string_lossy().into_owned())
        .collect();
    let (added, warnings) = import_many(&paths, &media, &fake_helper());
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(added.len(), 6);
    assert!(added.iter().all(|m| m.kind == MediaKind::Audio));
    let a = &added[0];
    assert_eq!((a.name.as_str(), a.file.as_str()), ("a", "a.wav"));
    assert_eq!((a.duration, a.codec.as_str(), a.bytes), (12.5, "lpcm", 10));
    assert_eq!((a.width, a.height, a.fps), (0, 0, 0.0));
    assert_eq!(a.sha256.len(), 64);
    assert_eq!(added[4].file, "e.M4A");
    assert!(media.join("e.M4A").is_file());
    let mut e = Engine::new(Settings::default());
    for m in added {
        e.media_add(m).unwrap();
    }
}

#[test]
fn tml_15_a_sound_that_is_no_sound_is_one_warning_and_no_copy() {
    let dir = tmp("no-sound");
    let media = dir.join("Media");
    let path = dir.join("x.mp3");
    std::fs::write(&path, b"abc").unwrap();
    let paths = [path.to_string_lossy().into_owned()];
    for facts in [
        "sound:lpcm:0",
        "sound:lpcm:-3",
        "sound:lpcm:NaN",
        "sound:lpcm:\"x\"",
        "sound:lpcm:null",
    ] {
        let (added, warnings) = import_many(&paths, &media, &sound_helper(facts));
        assert!(added.is_empty(), "{facts}");
        assert_eq!(warnings.len(), 1, "{facts}");
        assert!(warnings[0].contains("x.mp3"), "{warnings:?}");
    }
    let gone = [dir.join("gone.wav").to_string_lossy().into_owned()];
    assert_eq!(import_many(&gone, &media, &fake_helper()).1.len(), 1);
    assert!(!media.join("x.mp3").exists(), "nothing copied");
}

#[test]
fn tml_15_a_sound_is_at_most_500_mb() {
    let dir = tmp("big-sound");
    let path = dir.join("big.wav");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(500 * 1024 * 1024 + 1).unwrap(); // sparse: takes no room
    drop(file);
    let e = import_sound(&path, &dir.join("Media"), &fake_helper()).unwrap_err();
    assert!(e.contains("500 MB"), "{e}");
}

#[test]
fn med_06_a_missing_sound_is_found_by_its_hash_or_named() {
    let dir = tmp("sound-missing");
    let media = dir.join("Media");
    std::fs::write(dir.join("song.wav"), b"sound").unwrap();
    let m = import_sound(&dir.join("song.wav"), &media, &fake_helper()).unwrap();
    let mut e = Engine::new(Settings::default());
    let id = e.media_add(m).unwrap();
    std::fs::rename(media.join("song.wav"), media.join("moved.wav")).unwrap();
    resolve(&mut e, None, &media);
    assert_eq!(e.media()[0].file, "moved.wav");
    std::fs::remove_file(media.join("moved.wav")).unwrap();
    resolve(&mut e, None, &media);
    assert!(e.media_missing(id));
    let warned = e.drain_warnings();
    assert_eq!(warned.len(), 1);
    assert!(warned[0].message.contains("moved.wav"));
}

// ---------- TML-19: the waveform ----------
//
// API: `waveform(media: &Media, media_dir: &Path, cache_dir: &Path, helper: &[String]) ->
// Result<Waveform, String>` with `Waveform { per_second: f64, peaks: String }`, the peaks as base64 of
// one byte each (0..=255, the loudest sample of any channel in that piece). Made by the helper's
// `--waveform <path>` (one JSON line `{"per_second", "peaks"}`) and kept as
// `cache_dir/<sha256>.json`; calls wait for each other, so a file is never read twice. The fake
// writes a line to the file `wave=<path>` names, each time it is run so.

fn counted(dir: &Path, facts: &str) -> (Vec<String>, PathBuf) {
    let runs = dir.join("runs");
    (
        sound_helper(&format!("wave={};{facts}", runs.display())),
        runs,
    )
}

fn count(runs: &Path) -> usize {
    std::fs::read_to_string(runs)
        .unwrap_or_default()
        .lines()
        .count()
}

#[test]
fn tml_19_a_waveform_is_made_once_per_file_and_kept() {
    let dir = tmp("wave");
    let (media, cache) = (dir.join("Media"), dir.join("Caches"));
    let (helper, runs) = counted(&dir, "100:AAECAw==");
    std::fs::write(dir.join("song.wav"), b"sound").unwrap();
    let m = import_sound(&dir.join("song.wav"), &media, &fake_helper()).unwrap();
    let both = std::thread::scope(|s| {
        let ask = || s.spawn(|| waveform(&m, &media, &cache, &helper).unwrap());
        let (a, b) = (ask(), ask());
        (a.join().unwrap(), b.join().unwrap())
    });
    for w in [both.0, both.1] {
        assert_eq!((w.per_second, w.peaks.as_str()), (100.0, "AAECAw=="));
    }
    assert_eq!(count(&runs), 1, "two askers, one reading");
    assert!(cache.join(format!("{}.json", m.sha256)).is_file());
    // The song itself is not needed any more.
    std::fs::remove_file(media.join(&m.file)).unwrap();
    assert!(waveform(&m, &media, &cache, &helper).is_ok());
    assert_eq!(count(&runs), 1);
}

#[test]
fn tml_19_a_broken_cache_is_made_again_and_one_that_cannot_be_written_is_no_error() {
    let dir = tmp("wave-cache");
    let (media, cache) = (dir.join("Media"), dir.join("Caches"));
    let (helper, runs) = counted(&dir, "100:AAECAw==");
    std::fs::write(dir.join("song.wav"), b"sound").unwrap();
    let m = import_sound(&dir.join("song.wav"), &media, &fake_helper()).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    for broken in [
        "{",
        "{}",
        r#"{"per_second":0,"peaks":"AA=="}"#,
        r#"{"per_second":100,"peaks":"?"}"#,
    ] {
        std::fs::write(cache.join(format!("{}.json", m.sha256)), broken).unwrap();
        let w = waveform(&m, &media, &cache, &helper).unwrap();
        assert_eq!(w.peaks, "AAECAw==", "{broken}");
    }
    assert_eq!(count(&runs), 4);
    let file = dir.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    assert!(waveform(&m, &media, &file, &helper).is_ok());
}

#[test]
fn tml_19_what_is_no_sound_or_no_name_of_ours_is_refused() {
    let dir = tmp("wave-bad");
    let (media, cache) = (dir.join("Media"), dir.join("Caches"));
    std::fs::write(dir.join("song.wav"), b"sound").unwrap();
    let m = import_sound(&dir.join("song.wav"), &media, &fake_helper()).unwrap();
    let (helper, runs) = counted(&dir, "100:AAECAw==");
    for bad in [
        Media {
            kind: MediaKind::Video,
            ..m.clone()
        },
        Media {
            file: "../song.wav".into(),
            ..m.clone()
        },
        Media {
            sha256: "../../evil".into(),
            ..m.clone()
        },
        Media {
            sha256: String::new(),
            ..m.clone()
        },
    ] {
        assert!(waveform(&bad, &media, &cache, &helper).is_err(), "{bad:?}");
    }
    assert_eq!(count(&runs), 0);
    // More than 120 000 peaks, none, no base64, a senseless rate: an error, and nothing is kept.
    let long = data_encoding::BASE64.encode(&vec![1u8; 120_001]);
    let facts = [
        format!("100:{long}"),
        "100:".into(),
        "100:??".into(),
        "-1:AA==".into(),
        "101:AA==".into(),
    ];
    for f in &facts {
        let (helper, _) = counted(&dir, f);
        assert!(waveform(&m, &media, &cache, &helper).is_err());
    }
    assert!(!cache.join(format!("{}.json", m.sha256)).exists());
}
