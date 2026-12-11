//! Which stage file the stage belongs to: `specs/modules/visualiser.md` VIS-31 (V3), the pure part.
//! The file I/O (open, the save, an unreadable file kept) is tested in `cmdmx-viz/src/stagefile.rs`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{stage_for_show, unreadable_name, Deck, Follow, Move, Shape, Stage};
use serde_json::json;
use std::path::{Path, PathBuf};

fn snapshot(name: &str) -> String {
    json!({"v": 1, "type": "snapshot", "faders_per_page": 8, "fixtures": [],
           "show": {"name": name, "saved_at": null, "autosave_ok": true}})
    .to_string()
}

fn show_delta(name: &str, saved_at: &str) -> String {
    json!({"v": 1, "type": "show", "name": name, "saved_at": saved_at, "autosave_ok": true})
        .to_string()
}

fn show_list(dir: &str) -> String {
    json!({"v": 1, "type": "show.list", "shows": [{"name": "Kerk", "modified": "x"}],
           "dir": dir, "media_dir": "/m"})
    .to_string()
}

fn open(p: &str) -> Option<Move> {
    Some(Move::Open(PathBuf::from(p)))
}

#[test]
fn vis_31_the_names() {
    assert_eq!(
        stage_for_show(Path::new("/shows/Kerk.cmdmx.json")),
        PathBuf::from("/shows/Kerk.mvr"),
        "--show: .mvr in place of .cmdmx.json"
    );
    assert_eq!(
        stage_for_show(Path::new("/tmp/a.json")),
        PathBuf::from("/tmp/a.mvr"),
        "another extension is replaced too"
    );
    assert_eq!(
        unreadable_name(Path::new("/shows/Kerk.mvr"), 1),
        PathBuf::from("/shows/Kerk (unreadable).mvr")
    );
    assert_eq!(
        unreadable_name(Path::new("/shows/Kerk.mvr"), 2),
        PathBuf::from("/shows/Kerk (unreadable 2).mvr"),
        "a second unreadable file does not take the first one's place"
    );
}

#[test]
fn vis_31_it_opens_once_the_folder_and_the_name_are_known() {
    let mut f = Follow::default();
    assert_eq!(f.apply(&snapshot("Kerk")), None, "no folder yet");
    assert_eq!(f.apply(&show_list("/shows")), open("/shows/Kerk.mvr"));
    // The other order.
    let mut f = Follow::default();
    assert_eq!(f.apply(&show_list("/shows")), None, "no show yet");
    assert_eq!(f.apply(&snapshot("Kerk")), open("/shows/Kerk.mvr"));
    // Asked again (a reconnect): the same file is not read again.
    assert_eq!(f.apply(&show_list("/shows")), None);
    assert_eq!(f.apply(&snapshot("Kerk")), None);
    // Other messages change nothing.
    let out = json!({"v": 1, "type": "output", "fixtures": []}).to_string();
    assert_eq!(f.apply(&out), None);
    assert_eq!(f.apply("not json"), None);
}

#[test]
fn vis_31_a_snapshot_of_another_show_switches_the_stage() {
    let mut f = Follow::default();
    f.apply(&show_list("/shows"));
    assert_eq!(f.apply(&snapshot("Kerk")), open("/shows/Kerk.mvr"));
    assert_eq!(f.apply(&snapshot("Demo")), open("/shows/Demo.mvr"));
    assert_eq!(
        f.apply(&snapshot("Kerk")),
        open("/shows/Kerk.mvr"),
        "and back"
    );
}

#[test]
fn vis_31_a_rename_points_at_the_new_name_without_reading() {
    let mut f = Follow::default();
    f.apply(&show_list("/shows"));
    f.apply(&snapshot("Kerk"));
    assert_eq!(
        f.apply(&show_delta("Kerk", "2026-12-11T10:00:00Z")),
        None,
        "an autosave is no rename"
    );
    assert_eq!(
        f.apply(&show_delta("Kerk 2026", "2026-12-11T10:00:05Z")),
        Some(Move::Rename(PathBuf::from("/shows/Kerk 2026.mvr")))
    );
    assert_eq!(
        f.apply(&snapshot("Kerk 2026")),
        None,
        "already pointing there"
    );
}

#[test]
fn vis_31_without_a_file_the_stage_is_v1s_deck() {
    let deck = Deck::from_flags(Some("10x5"), Some("0.4")).unwrap();
    let s = Stage::v1(&deck);
    assert_eq!(s.parts().len(), 1);
    let p = &s.parts()[0];
    assert_eq!(
        p.shape,
        Shape::Deck {
            width: 10.0,
            depth: 5.0,
            height: 0.4
        }
    );
    assert_eq!((p.at.x, p.at.y, p.at.z), (0.0, 0.0, -0.4));
    assert!(!p.id.is_empty());
    assert_eq!(s.deck(), deck, "V1's rules see the same deck");
    let mut s = s;
    assert!(!s.undo(), "V1's deck is no undo step");
}
