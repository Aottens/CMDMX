//! Easy mode, core: `specs/modules/easy.md` EZY-01..03 (the view in the show, `easy.set`, the
//! view following the show), EZY-04's code check, EZY-06..08 (what a tap does) and `showfile.md`
//! SHW-50. The wire is in the daemon (`cmdmx-daemon/tests/easy.rs`, `main.rs`).
//!
//! API these tests fix (`cmdmx_core::easy`, `Engine`):
//! - `easy::{EasyView { sections, code: Option<String> }, Section { name, solo, tiles },
//!   Tile { kind, playback: Option<PlaybackId>, max: Option<f32>, legend: Option<String> },
//!   TileKind::{Look, List, Fader, GrandMaster, Blackout, Unknown}, EasyButton::{Go, Back}}`,
//!   serde as EZY-01: kinds `look`, `list`, `fader`, `grand_master`, `blackout` (an unknown kind
//!   reads as `Unknown`, which `set_easy` refuses), `solo` left out while false, `playback`, `max`,
//!   `legend` and `code` left out while `None`; `max` is a percent 1–100. `EasyView: Default`;
//!   `EasyView::is_empty()` (no sections, no code) keeps `easy` out of the show file.
//! - `Show::easy: EasyView`; `Engine::easy() -> &EasyView`.
//! - `Engine::set_easy(Vec<Section>) -> Result<(), CoreError>` replaces the sections and keeps the
//!   code; a refusal changes nothing (EZY-02). `Engine::set_easy_code(Option<&str>)` (EZY-04).
//! - The view is part of `EditState`, so undo restores it (EZY-02, EZY-04).
//! - `Engine::easy_tap(section, tile, Option<EasyButton>, now)` and
//!   `Engine::easy_level(section, tile, level, now)` (EZY-06..08), indexes counted from 0; a tile
//!   that does not exist, or an action its kind does not take, is refused.
//! - A look counts as active while its playback is fired (`activated`) with its fader above 0, so
//!   a look fading out at fader 0 comes back on a tap.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod common;

use cmdmx_core::easy::{EasyButton, EasyView, Section, Tile, TileKind};
use cmdmx_core::engine::{Engine, Keep};
use cmdmx_core::merge::{FixtureMap, Request, Slot};
use cmdmx_core::playback::{Cue, CueNumber, Layout, ListOptions, Playback, PlaybackChange, Values};
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use common::dmx;

// ---- helpers -------------------------------------------------------------------------------

fn meta(name: &str) -> Meta {
    Meta {
        name: name.into(),
        created: "2026-12-14T09:00:00Z".into(),
        modified: "2026-12-14T09:00:00Z".into(),
        app_version: "test".into(),
    }
}

fn full(fixture: u32) -> Values {
    let mut v = Values::new();
    v.entry(Item::fixture(fixture))
        .or_default()
        .insert("Dimmer".to_string(), 1.0.into());
    v
}

fn q(n: f64) -> CueNumber {
    CueNumber::new(n).unwrap()
}

/// The church rig with memories 2, 3, 4 on 1.2..1.4 (pars 201, 202, 203 at full, DMX 21..23)
/// and cue list 1 on 1.1: Q1 par 204, Q2 par 205, Q3 par 206 (DMX 24..26).
fn rig() -> Engine {
    let mut e = common::church();
    e.add_playback(Playback {
        cues: vec![
            Cue {
                number: q(1.0),
                ..Cue::new(full(204))
            },
            Cue {
                number: q(2.0),
                ..Cue::new(full(205))
            },
            Cue {
                number: q(3.0),
                ..Cue::new(full(206))
            },
        ],
        ..Playback::new(1, 1, 1, Values::new())
    });
    for (id, fixture) in [(2, 201), (3, 202), (4, 203)] {
        e.add_playback(Playback::new(id, 1, id as u16, full(fixture)));
    }
    e
}

fn tile(kind: TileKind, playback: Option<u32>) -> Tile {
    Tile {
        kind,
        playback,
        max: None,
        legend: None,
    }
}

fn look(id: u32) -> Tile {
    tile(TileKind::Look, Some(id))
}

fn section(name: &str, solo: bool, tiles: Vec<Tile>) -> Section {
    Section {
        name: name.into(),
        solo,
        tiles,
    }
}

/// Looks 2 and 3, list 1, a fader on 4 capped at 60 %, the Grand Master capped at 80 %, Blackout.
fn view() -> Vec<Section> {
    vec![
        section("Looks", false, vec![look(2), look(3)]),
        section(
            "Run",
            false,
            vec![
                tile(TileKind::List, Some(1)),
                Tile {
                    max: Some(60.0),
                    ..tile(TileKind::Fader, Some(4))
                },
                Tile {
                    max: Some(80.0),
                    ..tile(TileKind::GrandMaster, None)
                },
                tile(TileKind::Blackout, None),
            ],
        ),
    ]
}

// ---- EZY-01, SHW-50: stored in the show ----------------------------------------------------

#[test]
fn shw_50_the_schema_is_32_and_an_older_show_names_the_step() {
    assert_eq!(SCHEMA_VERSION, 32);
    let mut json = rig().to_show(meta("Kerk")).to_json();
    json = json.replace("\"schema_version\": 32", "\"schema_version\": 31");
    let (show, migrations) = Show::from_json(&json).unwrap();
    assert!(show.easy.is_empty());
    assert!(
        migrations.iter().any(|m| m.starts_with("31 -> 32")),
        "{migrations:?}"
    );
}

#[test]
fn shw_50_a_newer_schema_is_refused() {
    let json = rig()
        .to_show(meta("Kerk"))
        .to_json()
        .replace("\"schema_version\": 32", "\"schema_version\": 33");
    assert!(Show::from_json(&json).is_err());
}

#[test]
fn ezy_01_no_view_leaves_easy_out_of_the_file() {
    let json = rig().to_show(meta("Kerk")).to_json();
    assert!(!json.contains("\"easy\""), "{json}");
    assert!(rig().easy().is_empty());
}

#[test]
fn ezy_01_the_view_round_trips_with_its_defaults_left_out() {
    let mut e = rig();
    let mut sections = view();
    sections[0].solo = true;
    sections[0].tiles[0].legend = Some("Preek".into());
    e.set_easy(sections.clone()).unwrap();
    e.set_easy_code(Some("4711")).unwrap();

    let show = e.to_show(meta("Kerk"));
    let json = show.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let easy = &value["easy"];
    assert_eq!(easy["code"], "4711");
    assert_eq!(easy["sections"][0]["name"], "Looks");
    assert_eq!(easy["sections"][0]["solo"], true);
    assert!(
        easy["sections"][1].get("solo").is_none(),
        "solo false is left out"
    );
    assert_eq!(easy["sections"][0]["tiles"][0]["kind"], "look");
    assert_eq!(easy["sections"][0]["tiles"][0]["playback"], 2);
    assert_eq!(easy["sections"][0]["tiles"][0]["legend"], "Preek");
    let gm = &easy["sections"][1]["tiles"][2];
    assert_eq!(gm["kind"], "grand_master");
    assert_eq!(gm["max"], 80.0);
    assert!(gm.get("playback").is_none() && gm.get("legend").is_none());
    assert_eq!(easy["sections"][1]["tiles"][3]["kind"], "blackout");

    let (back, _) = Show::from_json(&json).unwrap();
    assert_eq!(back, show);
    let (loaded, warnings) = Engine::from_show(&back);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.easy(), e.easy());
    assert_eq!(loaded.easy().sections, sections);
}

#[test]
fn ezy_01_a_tile_follows_its_playback_when_it_moves() {
    let mut e = rig();
    e.set_easy(view()).unwrap();
    e.move_playbacks(&[2], 2, 5, Layout::Retain, false).unwrap();
    assert_eq!(e.easy().sections[0].tiles[0].playback, Some(2));
}

#[test]
fn ezy_01_a_tile_whose_playback_the_file_lacks_is_left_out_with_a_warning() {
    let mut e = rig();
    e.set_easy(view()).unwrap();
    let mut show = e.to_show(meta("Kerk"));
    show.playbacks.playbacks.retain(|p| p.id != 3);
    let (loaded, warnings) = Engine::from_show(&show);
    assert_eq!(loaded.easy().sections[0].tiles, vec![look(2)]);
    assert!(!warnings.is_empty());
}

// ---- EZY-02: one command builds it ---------------------------------------------------------

/// A refusal leaves view and code as they were.
fn refused(e: &mut Engine, sections: Vec<Section>) {
    let before = e.easy().clone();
    assert!(e.set_easy(sections).is_err());
    assert_eq!(*e.easy(), before);
}

fn with_view() -> Engine {
    let mut e = rig();
    e.set_easy(view()).unwrap();
    e.set_easy_code(Some("12")).unwrap();
    e
}

#[test]
fn ezy_02_set_replaces_the_sections_and_keeps_the_code() {
    let mut e = with_view();
    e.set_easy(vec![section("Only", false, vec![look(4)])])
        .unwrap();
    assert_eq!(e.easy().sections.len(), 1);
    assert_eq!(e.easy().code.as_deref(), Some("12"));
}

#[test]
fn ezy_02_an_empty_list_removes_the_view() {
    let mut e = rig();
    e.set_easy(view()).unwrap();
    e.set_easy(vec![]).unwrap();
    assert!(e.easy().is_empty());
    assert!(!e.to_show(meta("Kerk")).to_json().contains("\"easy\""));
}

#[test]
fn ezy_02_more_than_8_sections_is_refused() {
    let mut e = with_view();
    refused(
        &mut e,
        (0..9)
            .map(|i| section(&format!("S{i}"), false, vec![]))
            .collect(),
    );
    e.set_easy(
        (0..8)
            .map(|i| section(&format!("S{i}"), false, vec![]))
            .collect(),
    )
    .unwrap();
}

#[test]
fn ezy_02_more_than_24_tiles_in_a_section_or_48_in_all_is_refused() {
    let mut e = with_view();
    refused(&mut e, vec![section("A", false, vec![look(2); 25])]);
    refused(
        &mut e,
        vec![
            section("A", false, vec![look(2); 24]),
            section("B", false, vec![look(3); 24]),
            section("C", false, vec![look(4)]),
        ],
    );
    e.set_easy(vec![
        section("A", false, vec![look(2); 24]),
        section("B", false, vec![look(3); 24]),
    ])
    .unwrap();
}

#[test]
fn ezy_02_a_section_name_of_0_or_33_characters_is_refused() {
    let mut e = with_view();
    refused(&mut e, vec![section("", false, vec![])]);
    refused(&mut e, vec![section(&"é".repeat(33), false, vec![])]);
    e.set_easy(vec![section(&"é".repeat(32), false, vec![])])
        .unwrap();
}

#[test]
fn ezy_02_a_legend_over_24_characters_is_refused() {
    let mut e = with_view();
    let long = |n: usize| Tile {
        legend: Some("ë".repeat(n)),
        ..look(2)
    };
    refused(&mut e, vec![section("A", false, vec![long(25)])]);
    e.set_easy(vec![section("A", false, vec![long(24)])])
        .unwrap();
}

#[test]
fn ezy_02_an_unknown_kind_is_refused() {
    let tile: Tile = serde_json::from_str(r#"{"kind":"macro","playback":2}"#).unwrap();
    assert_eq!(tile.kind, TileKind::Unknown);
    let mut e = with_view();
    refused(&mut e, vec![section("A", false, vec![tile])]);
}

#[test]
fn ezy_02_a_playback_that_does_not_exist_is_refused() {
    let mut e = with_view();
    refused(&mut e, vec![section("A", false, vec![look(99)])]);
    refused(
        &mut e,
        vec![section("A", false, vec![tile(TileKind::Look, None)])],
    );
    refused(
        &mut e,
        vec![section("A", false, vec![tile(TileKind::Fader, Some(99))])],
    );
}

#[test]
fn ezy_02_list_on_a_playback_that_is_no_cue_list_or_chase_is_refused() {
    let mut e = with_view();
    refused(
        &mut e,
        vec![section("A", false, vec![tile(TileKind::List, Some(2))])],
    );
}

#[test]
fn ezy_02_max_outside_1_to_100_is_refused() {
    let mut e = with_view();
    for bad in [0.0, 0.5, 100.5, -1.0, f32::NAN] {
        let t = Tile {
            max: Some(bad),
            ..tile(TileKind::GrandMaster, None)
        };
        refused(&mut e, vec![section("A", false, vec![t])]);
    }
    for good in [1.0, 100.0] {
        let t = Tile {
            max: Some(good),
            ..tile(TileKind::Fader, Some(4))
        };
        e.set_easy(vec![section("A", false, vec![t])]).unwrap();
    }
}

#[test]
fn ezy_02_undo_brings_the_view_back() {
    let mut e = rig();
    let before = e.edit_state();
    e.set_easy(view()).unwrap();
    e.restore_edit_state(before);
    assert!(e.easy().is_empty());
}

// ---- EZY-03: the view follows the show -----------------------------------------------------

#[test]
fn ezy_03_deleting_a_playback_takes_its_tiles_and_keeps_the_empty_section() {
    let mut e = rig();
    e.set_easy(vec![
        section("Two", false, vec![look(2), look(3), look(2)]),
        section("Only two", false, vec![look(2)]),
    ])
    .unwrap();
    let before = e.edit_state();
    e.delete_playbacks(&[2]).unwrap();
    assert_eq!(e.easy().sections.len(), 2);
    assert_eq!(e.easy().sections[0].tiles, vec![look(3)]);
    assert!(e.easy().sections[1].tiles.is_empty());
    // The same undo step brings playback and tiles back.
    e.restore_edit_state(before);
    assert_eq!(e.easy().sections[0].tiles.len(), 3);
}

#[test]
fn ezy_03_a_merge_does_not_bring_the_other_shows_view() {
    let mut other = rig();
    other.set_easy(view()).unwrap();
    other.set_easy_code(Some("9")).unwrap();
    let other = other.to_show(meta("Other"));
    let mut e = common::church();
    e.merge(
        &other,
        &Request {
            map: FixtureMap::new(),
            groups: vec![],
            palettes: vec![],
            playbacks: vec![Slot { page: 1, slot: 2 }],
        },
        false,
    )
    .unwrap();
    assert!(e.playbacks().count() > 0);
    assert!(e.easy().is_empty());
}

#[test]
fn ezy_03_a_new_show_starts_without_a_view() {
    let mut e = rig();
    e.set_easy(view()).unwrap();
    e.set_easy_code(Some("9")).unwrap();
    for keep in [Keep::Nothing, Keep::Patch, Keep::Looks] {
        let (new, _) = e.new_keeping(keep);
        assert!(new.easy().is_empty(), "{keep:?}");
    }
}

// ---- EZY-04: the code ----------------------------------------------------------------------

#[test]
fn ezy_04_the_code_is_1_to_8_ascii_digits() {
    let mut e = rig();
    for bad in ["", "a", "12a4", "123456789", "١٢٣", " 12"] {
        let err = e.set_easy_code(Some(bad)).unwrap_err();
        assert_eq!(err.to_string(), "The Easy code is 1 to 8 digits", "{bad:?}");
        assert_eq!(e.easy().code, None);
    }
    e.set_easy_code(Some("12345678")).unwrap();
    assert_eq!(e.easy().code.as_deref(), Some("12345678"));
    e.set_easy_code(None).unwrap();
    assert_eq!(e.easy().code, None);
}

#[test]
fn ezy_04_undo_of_a_code_restores_the_one_before() {
    let mut e = rig();
    e.set_easy_code(Some("1")).unwrap();
    let before = e.edit_state();
    e.set_easy_code(Some("2")).unwrap();
    e.restore_edit_state(before);
    assert_eq!(e.easy().code.as_deref(), Some("1"));
}

#[test]
fn ezy_04_a_code_alone_is_kept_in_the_file() {
    let mut e = rig();
    e.set_easy_code(Some("4711")).unwrap();
    let (show, _) = Show::from_json(&e.to_show(meta("Kerk")).to_json()).unwrap();
    assert_eq!(show.easy.code.as_deref(), Some("4711"));
    assert!(show.easy.sections.is_empty());
    let _ = EasyView::default();
}

fn level(e: &Engine, id: u32) -> f32 {
    e.playback_state(id).map_or(0.0, |s| s.level)
}

// ---- EZY-06..08: what a tile does (EZB-02) --------------------------------------------------

/// The rig with `sections`, ticked once at 0.
fn tapped(sections: Vec<Section>) -> Engine {
    let mut e = rig();
    e.set_easy(sections).unwrap();
    e.tick(0.0);
    e
}

fn tap(e: &mut Engine, section: usize, tile: usize, button: Option<EasyButton>, now: f64) {
    e.easy_tap(section, tile, button, now).unwrap();
    e.tick(now);
}

fn current(e: &Engine) -> Option<f64> {
    e.list_live(1).unwrap().current.map(CueNumber::as_f64)
}

#[test]
fn ezy_06_a_tap_turns_a_look_on_then_off() {
    let mut e = tapped(view());
    tap(&mut e, 0, 0, None, 0.025);
    assert_eq!(level(&e, 2), 1.0);
    assert_eq!(dmx(&e, 21), 255);
    tap(&mut e, 0, 0, None, 0.05);
    assert_eq!(level(&e, 2), 0.0);
    e.tick(0.075);
    assert_eq!(dmx(&e, 21), 0);
}

#[test]
fn ezy_06_without_solo_looks_add_up() {
    let mut e = tapped(view());
    tap(&mut e, 0, 0, None, 0.025);
    tap(&mut e, 0, 1, None, 0.05);
    assert_eq!((level(&e, 2), level(&e, 3)), (1.0, 1.0));
}

#[test]
fn ezy_06_in_a_solo_section_a_look_turned_on_turns_the_others_off() {
    let mut e = tapped(vec![
        section("Solo", true, vec![look(2), look(3)]),
        section("Other", false, vec![look(4)]),
    ]);
    tap(&mut e, 1, 0, None, 0.025);
    tap(&mut e, 0, 0, None, 0.05);
    tap(&mut e, 0, 1, None, 0.075);
    assert_eq!(level(&e, 2), 0.0);
    assert_eq!(level(&e, 3), 1.0);
    // Another section is not touched.
    assert_eq!(level(&e, 4), 1.0);
    e.tick(0.1);
    assert_eq!((dmx(&e, 21), dmx(&e, 22)), (0, 255));
    // Turning the one look off leaves the others off.
    tap(&mut e, 0, 1, None, 0.125);
    assert_eq!((level(&e, 2), level(&e, 3)), (0.0, 0.0));
}

#[test]
fn ezy_06_a_fader_moved_elsewhere_then_tapped_goes_to_0() {
    let mut e = tapped(view());
    e.set_fader(2, 0.5, 0.025).unwrap();
    e.tick(0.025);
    tap(&mut e, 0, 0, None, 0.05);
    assert_eq!(level(&e, 2), 0.0);
}

fn fire_first_cue(e: &mut Engine, on: bool) {
    let list = ListOptions {
        fire_first_cue: on,
        ..e.playback(1).unwrap().list.clone()
    };
    e.change_playback(
        1,
        &PlaybackChange {
            list: Some(list),
            ..PlaybackChange::default()
        },
    )
    .unwrap();
}

#[test]
fn ezy_07_go_at_fader_0_on_a_list_that_is_off_runs_q1_and_raises_the_fader() {
    for on in [true, false] {
        let mut e = rig();
        fire_first_cue(&mut e, on);
        e.set_easy(view()).unwrap();
        e.tick(0.0);
        assert_eq!(level(&e, 1), 0.0);
        tap(&mut e, 1, 0, Some(EasyButton::Go), 0.025);
        for i in 2..10 {
            e.tick(f64::from(i) * 0.025);
        }
        assert_eq!(current(&e), Some(1.0), "fire_first_cue {on}");
        assert_eq!(level(&e, 1), 1.0, "fire_first_cue {on}");
        assert_eq!((dmx(&e, 24), dmx(&e, 25)), (255, 0), "fire_first_cue {on}");
        // CUE-68: the Go guard (0.5 s) holds for Easy too.
        tap(&mut e, 1, 0, Some(EasyButton::Go), 1.0);
        e.tick(1.025);
        assert_eq!(current(&e), Some(2.0), "fire_first_cue {on}");
    }
}

#[test]
fn ezy_07_back_steps_back() {
    let mut e = tapped(view());
    tap(&mut e, 1, 0, Some(EasyButton::Go), 0.025);
    // CUE-68: past the Go guard.
    tap(&mut e, 1, 0, Some(EasyButton::Go), 1.0);
    e.tick(1.025);
    assert_eq!(current(&e), Some(2.0));
    tap(&mut e, 1, 0, Some(EasyButton::Back), 2.0);
    e.tick(2.025);
    assert_eq!(current(&e), Some(1.0));
}

#[test]
fn ezy_07_a_fader_between_0_and_full_stays_as_it_is() {
    let mut e = tapped(view());
    e.set_fader(1, 0.4, 0.025).unwrap();
    e.tick(0.025);
    tap(&mut e, 1, 0, Some(EasyButton::Go), 0.05);
    assert_eq!(level(&e, 1), 0.4);
}

#[test]
fn ezy_07_a_list_tile_needs_a_button() {
    let mut e = tapped(view());
    assert!(e.easy_tap(1, 0, None, 0.025).is_err());
}

#[test]
fn ezy_08_a_fader_tile_is_capped_and_a_higher_level_set_elsewhere_stays() {
    let mut e = tapped(view());
    e.easy_level(1, 1, 0.9, 0.025).unwrap();
    assert_eq!(level(&e, 4), 0.6);
    e.easy_level(1, 1, 0.3, 0.05).unwrap();
    assert_eq!(level(&e, 4), 0.3);
    e.set_fader(4, 0.9, 0.075).unwrap();
    e.tick(0.075);
    assert_eq!(level(&e, 4), 0.9);
}

#[test]
fn ezy_08_the_grand_master_tile_is_capped() {
    let mut e = tapped(view());
    e.easy_level(1, 2, 1.0, 0.025).unwrap();
    assert!((e.grand_master() - 0.8).abs() < 1e-6);
    e.easy_level(1, 2, 0.5, 0.05).unwrap();
    assert_eq!(e.grand_master(), 0.5);
}

#[test]
fn ezy_08_blackout_toggles_dbo() {
    let mut e = tapped(view());
    tap(&mut e, 1, 3, None, 0.025);
    assert!(e.dbo());
    tap(&mut e, 1, 3, None, 0.05);
    assert!(!e.dbo());
}

#[test]
fn ezy_08_only_what_a_tile_takes_and_only_tiles_that_exist() {
    let mut e = tapped(view());
    assert!(
        e.easy_level(0, 0, 0.5, 0.025).is_err(),
        "a look has no level"
    );
    assert!(
        e.easy_tap(1, 1, None, 0.025).is_err(),
        "a fader is not tapped"
    );
    assert!(
        e.easy_tap(1, 2, None, 0.025).is_err(),
        "nor the Grand Master"
    );
    assert!(e.easy_level(1, 1, 1.5, 0.025).is_err());
    assert!(e.easy_level(1, 1, f32::NAN, 0.025).is_err());
    assert!(e.easy_tap(2, 0, None, 0.025).is_err());
    assert!(e.easy_tap(0, 2, None, 0.025).is_err());
    assert!(e.easy_level(1, 9, 0.5, 0.025).is_err());
    assert_eq!((level(&e, 2), level(&e, 4)), (0.0, 0.0));
}
