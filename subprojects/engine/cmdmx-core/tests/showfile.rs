//! SHW-01..08: the show file (`specs/modules/showfile.md`).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeMap;

use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use cmdmx_core::colour::ColourModel;
use cmdmx_core::engine::{Engine, Keep, Settings};
use cmdmx_core::output::NodeKind;
use cmdmx_core::patch::{Fixture, PatchAdd};
use cmdmx_core::playback::{
    FaderMode, GroupMaster, GroupMode, ListAction, Master, Playback, Priority,
};
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::show::{Meta, Show, SCHEMA_VERSION};
use serde_json::{json, Value as Json};

const FIXTURE_SHOW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/shows/church-demo.cmdmx.json"
);
const SHOWTEC: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/qlcplus/Showtec-LED-Par-56.expected.json"
);

fn meta() -> Meta {
    Meta {
        name: "Church demo".into(),
        created: "2026-10-18T09:00:00Z".into(),
        modified: "2026-10-18T09:00:00Z".into(),
        app_version: "0.1.0".into(),
    }
}

/// The church rig of `common::church()`, plus a Showtec LED Par 56 (QLC+ profile) at 2.1,
/// groups 1 (all, patch order) and 4 (spots, reversed), playback 1 (washes at full, wash 101
/// Pan at half) and playback 2 at High priority in fader mode 2, colour model RGB and 10 faders
/// per page, plus the default output nodes of universe 2 (OUT-25) next to those of a new engine.
/// `tests/fixtures/shows/church-demo.cmdmx.json` is exactly this rig written out.
fn rig() -> Engine {
    let mut e = common::church();
    let showtec = Profile::from_json(&std::fs::read_to_string(SHOWTEC).unwrap()).unwrap();
    e.add_profile("Showtec/LED Par 56", showtec).unwrap();
    e.patch(Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        ignore_masters: false,
        frozen_cells: Default::default(),
        place: None,
        uuid: None,
        id: 401,
        number: 401,
        name: "Organ par".into(),
        handle: None,
        profile: "Showtec/LED Par 56".into(),
        mode: Some("6 Channel".into()),
        universe: 2,
        address: 1,
    })
    .unwrap();
    let all: Vec<u32> = e.fixtures().map(|f| f.id).collect();
    common::select(&mut e, &all);
    e.record_group(1).unwrap();
    e.clear_selection();
    common::select(&mut e, &[306, 305, 304, 303, 302, 301]);
    e.record_group(4).unwrap();
    e.clear_selection();
    let mut washes: BTreeMap<Item, BTreeMap<String, cmdmx_core::value::Stored>> = (101..=104)
        .map(|id| {
            (
                Item::fixture(id),
                BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
            )
        })
        .collect();
    washes
        .get_mut(&Item::fixture(101))
        .unwrap()
        .insert("Pan".into(), 0.5.into());
    e.add_playback(Playback::new(1, 1, 1, washes));
    e.add_playback(Playback {
        priority: Priority::High,
        fader_mode: FaderMode::Mode2,
        ..Playback::new(
            2,
            1,
            2,
            BTreeMap::from([(
                Item::fixture(301),
                BTreeMap::from([("Dimmer".to_string(), 0.8.into())]),
            )]),
        )
    });
    e.set_colour_model(ColourModel::Rgb);
    // OUT-27: what migrating the schema 5 file gives, so every older file migrates to this one.
    e.output_add(2, true, NodeKind::default_artnet(2)).unwrap();
    e.output_add(2, true, NodeKind::default_sacn(2)).unwrap();
    e
}

fn rig_with_settings() -> Engine {
    // Settings travel with the show: load the rig's show with 10 faders per page.
    let mut show = rig().to_show(meta());
    show.settings.faders_per_page = 10;
    let (e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    e
}

/// Top-level keys of the written file, in order (lines with exactly two spaces of indent).
fn top_level_keys(json: &str) -> Vec<String> {
    json.lines()
        .filter(|l| l.starts_with("  \"") && !l.starts_with("   "))
        .map(|l| l.trim_start().split('"').nth(1).unwrap().to_string())
        .collect()
}

fn as_json(show: &Show) -> Json {
    serde_json::from_str(&show.to_json()).unwrap()
}

fn load(json: &Json) -> (Engine, Vec<String>) {
    let (show, migrations) = Show::from_json(&json.to_string()).unwrap();
    assert!(migrations.is_empty());
    Engine::from_show(&show)
}

// ---- SHW-01 ------------------------------------------------------------------

#[test]
fn shw_01_top_level_keys_in_order() {
    let json = rig().to_show(meta()).to_json();
    assert_eq!(
        top_level_keys(&json),
        [
            "schema_version",
            "meta",
            "settings",
            "profiles",
            "patch",
            "groups",
            "palettes",
            "pages",
            "playbacks",
            "output"
        ]
    );
    let v: Json = serde_json::from_str(&json).unwrap();
    assert_eq!(v["schema_version"], json!(SCHEMA_VERSION));
    assert_eq!(SCHEMA_VERSION, 36); // OUT-13, PRG-52, FX-29, CUE-58, SHW-26
    assert_eq!(
        v["meta"],
        json!({"name": "Church demo", "created": "2026-10-18T09:00:00Z",
               "modified": "2026-10-18T09:00:00Z", "app_version": "0.1.0"})
    );
}

#[test]
fn shw_01_settings_hold_engine_settings_and_colour_model() {
    let v = as_json(&rig_with_settings().to_show(meta()));
    let s = &v["settings"];
    assert_eq!(s["faders_per_page"], json!(10));
    assert_eq!(s["handles_per_page"], json!(40));
    assert_eq!(s["colour_model"], json!("Rgb"));
    for key in [
        "ltp_trigger_level",
        "wheel_step_normal",
        "wheel_step_fine",
        "wheel_step_coarse",
    ] {
        assert!(s[key].is_number(), "settings.{key} missing");
    }
}

#[test]
fn shw_01_patch_groups_and_playbacks_shape() {
    let v = as_json(&rig().to_show(meta()));
    let par = v["patch"]["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == json!(401))
        .unwrap();
    assert_eq!(
        *par,
        json!({"id": 401, "number": 401, "name": "Organ par", "profile": "Showtec/LED Par 56",
               "mode": "6 Channel", "universe": 2, "address": 1,
               "handle": {"page": 1, "slot": 25}})
    );
    assert_eq!(
        v["groups"][1],
        json!({"id": 4, "items": ["306", "305", "304", "303", "302", "301"]})
    );
    assert_eq!(v["playbacks"]["playbacks"][1]["priority"], json!("High"));
    assert_eq!(v["playbacks"]["playbacks"][1]["fader_mode"], json!(2));
    assert_eq!(
        v["playbacks"]["playbacks"][0]["cues"][0]["values"]["101"]["Pan"],
        json!(0.5)
    );
}

// ---- SHW-02 ------------------------------------------------------------------

#[test]
fn shw_02_writing_twice_is_byte_identical() {
    let show = rig().to_show(meta());
    let a = show.to_json();
    assert_eq!(a, show.to_json());
    assert_eq!(a, rig().to_show(meta()).to_json());
    assert!(a.ends_with("}\n"));
    assert!(
        a.contains("\n  \"meta\": {\n    \"name\""),
        "two-space indents"
    );
}

#[test]
fn shw_02_load_then_write_changes_nothing() {
    let a = rig().to_show(meta()).to_json();
    let (show, _) = Show::from_json(&a).unwrap();
    assert_eq!(show.to_json(), a);
}

#[test]
fn shw_02_collections_sorted_by_id() {
    let mut e = rig();
    // Patched, grouped and added out of order.
    e.patch(Fixture {
        parked: false,
        behaviour: Default::default(),
        swap_pan_tilt: false,
        ignore_masters: false,
        frozen_cells: Default::default(),
        place: None,
        uuid: None,
        id: 50,
        number: 50,
        name: String::new(),
        handle: None,
        profile: "dimmer".into(),
        mode: None,
        universe: 3,
        address: 1,
    })
    .unwrap();
    common::select(&mut e, &[50]);
    e.record_group(2).unwrap();
    e.add_playback(Playback::new(0, 1, 3, BTreeMap::new()));
    let v = as_json(&e.to_show(meta()));
    let ids = |key: &str, list: &Json| -> Vec<u64> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|x| x[key].as_u64().unwrap())
            .collect()
    };
    let fixtures = ids("id", &v["patch"]["fixtures"]);
    let mut sorted = fixtures.clone();
    sorted.sort();
    assert_eq!(fixtures, sorted);
    assert_eq!(ids("id", &v["groups"]), [1, 2, 4]);
    assert_eq!(ids("id", &v["playbacks"]["playbacks"]), [0, 1, 2]);
}

// ---- SHW-03 ------------------------------------------------------------------

#[test]
fn shw_03_engine_show_engine_round_trip() {
    let show = rig_with_settings().to_show(meta());
    let (engine, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(engine.to_show(meta()), show);
    assert_eq!(engine.settings().faders_per_page, 10);
    assert_eq!(engine.colour_model(), ColourModel::Rgb);
}

#[test]
fn shw_03_loaded_engine_outputs_the_same_frames() {
    let mut original = rig();
    let (mut loaded, _) = Engine::from_show(&original.to_show(meta()));
    let mut t = 0.0;
    for (pb, level) in [(1, 1.0), (2, 0.5), (1, 0.3), (2, 0.0)] {
        original.set_fader(pb, level, t).unwrap();
        loaded.set_fader(pb, level, t).unwrap();
        original.tick(t);
        loaded.tick(t);
        for u in [1, 2] {
            assert_eq!(
                original.frame(u).map(|f| f.slots().to_vec()),
                loaded.frame(u).map(|f| f.slots().to_vec()),
                "universe {u} after playback {pb} at {level}"
            );
        }
        t += 0.025;
    }
}

#[test]
fn shw_03_fixture_show_is_the_church_rig() {
    let file = std::fs::read_to_string(FIXTURE_SHOW).unwrap();
    assert_eq!(rig().to_show(meta()).to_json(), file);
    let (show, migrations) = Show::from_json(&file).unwrap();
    assert!(migrations.is_empty());
    let (engine, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(engine.to_show(meta()).to_json(), file);
}

// ---- SHW-04 ------------------------------------------------------------------

#[test]
fn shw_04_newer_schema_is_refused_with_a_clear_message() {
    let mut v = as_json(&rig().to_show(meta()));
    v["schema_version"] = json!(SCHEMA_VERSION + 1);
    let err = Show::from_json(&v.to_string()).unwrap_err().to_string();
    assert!(err.contains("Church demo"), "{err}");
    assert!(err.contains("newer"), "{err}");
    assert!(
        err.contains(&format!("schema {}", SCHEMA_VERSION + 1)),
        "{err}"
    );
    assert!(err.contains(&format!("up to {SCHEMA_VERSION}")), "{err}");
}

#[test]
fn shw_04_not_json_or_no_version_is_refused() {
    assert!(Show::from_json("this is not a show").is_err());
    let mut v = as_json(&rig().to_show(meta()));
    v.as_object_mut().unwrap().remove("schema_version");
    assert!(Show::from_json(&v.to_string()).is_err());
}

#[test]
fn shw_04_current_version_runs_no_migrations() {
    let (_, migrations) = Show::from_json(&rig().to_show(meta()).to_json()).unwrap();
    assert!(migrations.is_empty());
}

// ---- SHW-05 ------------------------------------------------------------------

#[test]
fn shw_05_only_used_profiles_are_saved() {
    let mut e = rig();
    e.add_profile("unused", common::wash_profile()).unwrap();
    let show = e.to_show(meta());
    let keys: Vec<&String> = show.profiles.keys().collect();
    assert_eq!(keys, ["Showtec/LED Par 56", "dimmer", "wash"]);
}

#[test]
fn shw_05_load_uses_the_embedded_profile() {
    let mut v = as_json(&rig().to_show(meta()));
    // The embedded wash differs from the rig's: Zoom moved from channel 5 to channel 4 and Tilt dropped.
    let attrs = &mut v["profiles"]["wash"]["modes"][0]["attributes"];
    let attrs = attrs.as_array_mut().unwrap();
    attrs.retain(|a| a["name"] != json!("Tilt"));
    for a in attrs.iter_mut() {
        if a["name"] == json!("Zoom") {
            a["channel"] = json!(4);
        }
    }
    let (engine, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    let mode = engine.fixture_mode(101).unwrap();
    assert!(mode.attribute("Tilt").is_none());
    assert_eq!(mode.attribute("Zoom").unwrap().channel, 4);
}

// ---- SHW-06 ------------------------------------------------------------------

#[test]
fn shw_06_ids_are_never_reused_after_a_load() {
    let mut e = Engine::new(Default::default());
    e.add_profile(
        "dimmer",
        Profile::from_attributes(vec![AttributeDef::new(
            "Dimmer",
            AttributeGroup::I,
            AttributeKind::Htp,
            1,
        )]),
    )
    .unwrap();
    let add = PatchAdd {
        profile: "dimmer".into(),
        mode: None,
        count: 3,
        universe: 1,
        address: None,
        number: None,
    };
    assert_eq!(e.patch_add(&add).unwrap(), [1, 2, 3]);
    e.patch_remove(&[3]).unwrap();
    let show = e.to_show(meta());
    assert_eq!(show.patch.next_id, 4);
    let (mut loaded, _) = Engine::from_show(&show);
    let one = PatchAdd { count: 1, ..add };
    assert_eq!(loaded.patch_add(&one).unwrap(), [4]);
}

// ---- SHW-07 ------------------------------------------------------------------
// One warning per left-out item; references to a fixture that was left out for another
// reason (its group memberships, its playback values) go with it without a warning of their own.

fn fixture_ids(e: &Engine) -> Vec<u32> {
    e.fixtures().map(|f| f.id).collect()
}

fn set_fixture(v: &mut Json, id: u32, key: &str, value: Json) {
    let f = v["patch"]["fixtures"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|f| f["id"] == json!(id))
        .unwrap();
    f[key] = value;
}

#[test]
fn shw_07_invalid_profile_leaves_out_its_fixtures() {
    let mut v = as_json(&rig().to_show(meta()));
    v["profiles"]["wash"]["modes"][0]["footprint"] = json!(0);
    let (engine, warnings) = load(&v);
    assert!(warnings.iter().any(|w| w.contains("wash")), "{warnings:?}");
    let ids = fixture_ids(&engine);
    assert!(!ids.iter().any(|id| (101..=104).contains(id)));
    assert!(
        ids.contains(&201) && ids.contains(&401),
        "the rest still loads"
    );
}

#[test]
fn shw_07_missing_profile_or_mode_leaves_out_that_fixture() {
    let mut v = as_json(&rig().to_show(meta()));
    set_fixture(&mut v, 201, "profile", json!("Nobody/Nothing"));
    set_fixture(&mut v, 401, "mode", json!("99 Channel"));
    let (engine, warnings) = load(&v);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("201")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("401")), "{warnings:?}");
    let ids = fixture_ids(&engine);
    assert!(!ids.contains(&201) && !ids.contains(&401));
    assert!(ids.contains(&202));
}

#[test]
fn shw_07_clashing_fixture_is_left_out_the_earlier_one_stays() {
    let mut v = as_json(&rig().to_show(meta()));
    // 302 onto 301's address.
    let address_301 = v["patch"]["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == json!(301))
        .unwrap()["address"]
        .clone();
    set_fixture(&mut v, 302, "address", address_301);
    let (engine, warnings) = load(&v);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("302"), "{warnings:?}");
    assert_eq!(engine.group(4), Some(vec![306, 305, 304, 303, 301]));
    let ids = fixture_ids(&engine);
    assert!(ids.contains(&301) && !ids.contains(&302));
}

#[test]
fn shw_07_dangling_group_members_and_playback_values_are_left_out() {
    let mut v = as_json(&rig().to_show(meta()));
    v["groups"][1]["items"]
        .as_array_mut()
        .unwrap()
        .push(json!("999"));
    v["playbacks"]["playbacks"][0]["cues"][0]["values"]["998"] = json!({"Dimmer": 1.0});
    let (engine, warnings) = load(&v);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("999")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("998")), "{warnings:?}");
    assert_eq!(engine.group(4), Some(vec![306, 305, 304, 303, 302, 301]));
}

#[test]
fn shw_07_saving_after_a_remove_loads_without_warnings() {
    // Playback values of a removed fixture are not written, so the saved show loads clean.
    let mut e = rig();
    e.patch_remove(&[101]).unwrap();
    let show = e.to_show(meta());
    assert!(!show.to_json().contains("\"101\""));
    let (_, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
}

// ---- SHW-08 ------------------------------------------------------------------

#[test]
fn shw_08_no_machine_specific_data() {
    let json = rig().to_show(meta()).to_json();
    assert!(!json.contains("/Users/"));
    let keys = top_level_keys(&json);
    // OUT-13 amends SHW-08: `output` is the grouped key it foresaw; `control` stays out.
    assert!(!keys.iter().any(|k| k == "control"));
}

#[test]
fn shw_03_a_group_emptied_by_removes_survives_the_round_trip() {
    let mut e = rig();
    e.patch_remove(&[301, 302, 303, 304, 305, 306]).unwrap();
    let show = e.to_show(meta());
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.to_show(meta()), show);
}

// ---- GRM-13, 14: group masters (`specs/modules/group-masters.md`) -------------

const V4_SHOW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/fixtures/shows/church-demo-v4.cmdmx.json"
);

/// The rig with a Scale master of group 4 (the spots) on 1.8 at 25 % (playback 3).
fn rig_with_group_master() -> Engine {
    let mut e = rig();
    let id = e.record_group_master(1, 8, 4).unwrap();
    assert_eq!(id, 3);
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.set_fader(id, 0.25, 0.0).unwrap();
    e
}

fn group_master_of(e: &Engine, id: u32) -> GroupMaster {
    match &e.playback(id).unwrap().master {
        Some(Master::Group(m)) => m.clone(),
        other => panic!("not a group master: {other:?}"),
    }
}

#[test]
fn grm_13_a_group_master_is_saved_with_its_level() {
    let e = rig_with_group_master();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["schema_version"], json!(SCHEMA_VERSION));
    let pb = &v["playbacks"]["playbacks"][2];
    assert_eq!(pb["kind"], json!("GroupMaster"));
    assert_eq!(
        pb["master"],
        json!({"group": 4, "mode": "Scale", "scale": 100, "enabled": true, "level": 0.25})
    );
    assert_eq!(pb["cues"], json!([]));
}

#[test]
fn grm_13_a_restart_keeps_the_masters_level_and_the_stage() {
    let mut e = rig_with_group_master();
    e.tick(0.0);
    let show = e.to_show(meta());
    let (parsed, migrations) = Show::from_json(&show.to_json()).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (mut loaded, warnings) = Engine::from_show(&parsed);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.to_show(meta()), show);
    assert_eq!(loaded.playback_state(3).map(|s| s.level), Some(0.25));
    loaded.set_fader(2, 1.0, 0.0).unwrap(); // playback levels are live state (SHW decision 3)
    loaded.tick(0.0);
    assert_eq!(loaded.frame(1), e.frame(1));
    assert_eq!(common::dmx(&loaded, 35), 51, "301: 80 % × 25 %");
}

#[test]
fn grm_13_a_schema_4_show_is_migrated() {
    let file = std::fs::read_to_string(V4_SHOW).unwrap();
    let (show, migrations) = Show::from_json(&file).unwrap();
    assert_eq!(migrations.len(), 32, "{migrations:?}");
    assert!(migrations[0].starts_with("4 -> 5"), "{migrations:?}");
    assert!(migrations[1].starts_with("5 -> 6"), "{migrations:?}"); // OUT-27
    assert!(migrations[2].starts_with("6 -> 7"), "{migrations:?}"); // PRG-52
    let (engine, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        engine.to_show(meta()).to_json(),
        std::fs::read_to_string(FIXTURE_SHOW).unwrap(),
        "4 -> 5 changes nothing but the version; 5 -> 6 adds the nodes of universes 1 and 2"
    );
}

/// Load the group-master rig with playback 3 (the master) edited by `f`.
fn load_edited(f: impl FnOnce(&mut Json)) -> (Engine, Vec<String>) {
    let mut v = as_json(&rig_with_group_master().to_show(meta()));
    f(&mut v["playbacks"]["playbacks"][2]);
    load(&v)
}

#[test]
fn grm_14_a_master_of_a_missing_group_is_kept_and_masters_nothing() {
    let (mut e, warnings) = load_edited(|pb| pb["master"]["group"] = json!(9));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("group 9"), "{warnings:?}");
    assert_eq!(group_master_of(&e, 3).group, 9);
    e.set_fader(2, 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(common::dmx(&e, 35), 204);
}

#[test]
fn grm_14_options_out_of_range_get_their_default() {
    for (edit, expect) in [
        (json!({"scale": 300}), (GroupMode::Scale, 100, 0.25)),
        (json!({"level": 1.5}), (GroupMode::Scale, 100, 1.0)),
        (
            json!({"mode": "Htp", "level": -0.5}),
            (GroupMode::Htp, 100, 0.0),
        ),
        (json!({"mode": "Bogus"}), (GroupMode::Scale, 100, 0.25)),
    ] {
        let (e, warnings) = load_edited(|pb| {
            for (k, v) in edit.as_object().unwrap() {
                pb["master"][k] = v.clone();
            }
        });
        assert_eq!(warnings.len(), 1, "{edit}: {warnings:?}");
        let m = group_master_of(&e, 3);
        assert_eq!((m.mode, m.scale, m.level), expect, "{edit}");
        assert_eq!(
            e.playback_state(3).map(|s| s.level),
            Some(expect.2),
            "{edit}"
        );
    }
}

#[test]
fn grm_14_a_group_master_with_cues_loads_without_them() {
    let (e, warnings) = load_edited(|pb| {
        pb["cues"] = json!([{"delay": 0.0, "fade_in": 0.0, "fade_out": 0.0, "overlap": 100.0,
            "number": 1, "legend": "", "link": {"type": "Wait"}, "track": "Track",
            "group_times": {}, "values": {"301": {"Dimmer": 1.0}}}]);
    });
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(e.playback(3).unwrap().cues.is_empty());
}

// ---- CUE-58: schema 11 ----------------------------------------------------------------------

/// The fixture show as schema 10 with cue fields set by `edit` on its first cue, and its
/// settings at `cue_fade_in` 2, `cue_fade_out` `out`.
fn schema_10(out: Json, edit: impl FnOnce(&mut Json)) -> Json {
    let mut v: Json =
        serde_json::from_str(&std::fs::read_to_string(FIXTURE_SHOW).unwrap()).unwrap();
    v["schema_version"] = json!(10);
    v["settings"]["cue_fade_in"] = json!(2.0);
    v["settings"]["cue_fade_out"] = out;
    edit(&mut v["playbacks"]["playbacks"][0]["cues"][0]);
    v
}

fn first_cue_of(v: &Json) -> (Show, cmdmx_core::playback::Cue) {
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 26, "{migrations:?}");
    assert!(migrations[0].starts_with("10 -> 11"), "{migrations:?}");
    let (e, _) = Engine::from_show(&show);
    let cue = e.playbacks().next().unwrap().cues[0].clone();
    (show, cue)
}

#[test]
fn cue_58_a_fade_out_equal_to_its_fade_in_becomes_as_in() {
    let (_, cue) = first_cue_of(&schema_10(json!(2.0), |c| {
        c["fade_in"] = json!(3.0);
        c["fade_out"] = json!(3.0);
    }));
    assert_eq!(
        (cue.fade_in, cue.fade_out, cue.delay_out),
        (3.0, None, None)
    );
}

#[test]
fn cue_58_any_other_fade_out_stays_the_number_it_was() {
    let (_, cue) = first_cue_of(&schema_10(json!(0.0), |c| {
        c["fade_in"] = json!(3.0);
        c["fade_out"] = json!(0.0);
    }));
    assert_eq!(cue.fade_out, Some(0.0), "still snaps down");
    assert_eq!(cue.delay_out, None, "a falling HTP waited `delay`: As In");
    let (_, cue) = first_cue_of(&schema_10(json!(0.0), |c| {
        c["fade_in"] = json!(1.0);
        c["fade_out"] = json!(4.0);
    }));
    assert_eq!(cue.fade_out, Some(4.0));
}

#[test]
fn cue_58_a_missing_fade_out_was_a_zero() {
    let (_, cue) = first_cue_of(&schema_10(json!(0.0), |c| {
        c["fade_in"] = json!(3.0);
        c.as_object_mut().unwrap().remove("fade_out");
    }));
    assert_eq!(cue.fade_out, Some(0.0));
    let (_, cue) = first_cue_of(&schema_10(json!(0.0), |c| {
        let c = c.as_object_mut().unwrap();
        c.remove("fade_in");
        c.remove("fade_out");
    }));
    assert_eq!(cue.fade_out, None, "both were 0");
}

#[test]
fn cue_58_the_settings_migrate_the_same() {
    let (show, _) = first_cue_of(&schema_10(json!(2.0), |_| {}));
    let s = as_json(&show);
    assert!(s["settings"].get("cue_fade_out").is_none(), "equal: As In");
    let (e, _) = Engine::from_show(&show);
    assert_eq!(e.settings().cue_fade_out, None);
    assert_eq!(e.settings().cue_delay_out, None);
    let (show, _) = first_cue_of(&schema_10(json!(0.0), |_| {}));
    let (e, _) = Engine::from_show(&show);
    assert_eq!(e.settings().cue_fade_out, Some(0.0), "differs: stays");
    assert_eq!(e.settings().cue_delay_out, None);
}

#[test]
fn cue_58_older_shows_step_through_to_11() {
    let (_, migrations) = Show::from_json(&std::fs::read_to_string(V4_SHOW).unwrap()).unwrap();
    assert!(
        migrations.iter().any(|m| m.starts_with("10 -> 11")),
        "{migrations:?}"
    );
}

/// `schema_10`, with playback 1 holding par 201 at 80 %, then at 20 % with delay 1, fade in 2.
fn two_cues(fade_out: f32) -> String {
    let mut v = schema_10(json!(0.0), |_| {});
    let cue = |number: u32, level: f32, delay: f32, fade_in: f32, fade_out: f32| {
        json!({"number": number, "delay": delay, "fade_in": fade_in, "fade_out": fade_out,
               "overlap": 100.0, "legend": "", "link": {"type": "Wait"}, "track": "Track",
               "group_times": {}, "values": {"201": {"Dimmer": level}}})
    };
    v["playbacks"]["playbacks"][0]["cues"] =
        json!([cue(1, 0.8, 0.0, 0.0, 0.0), cue(2, 0.2, 1.0, 2.0, fade_out)]);
    v.to_string()
}

#[test]
fn cue_58_a_show_keeps_its_output_on_load() {
    let (show, _) = Show::from_json(&two_cues(0.0)).unwrap();
    let (mut e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    assert_eq!(common::dmx(&e, 21), 204);
    e.cuelist(Some(1), ListAction::Go, 1.0).unwrap();
    e.tick(1.0);
    assert_eq!(common::dmx(&e, 21), 204, "the delay of 1 s");
    e.tick(2.0);
    assert_eq!(common::dmx(&e, 21), 51, "a fade out of 0: at once");

    let (show, _) = Show::from_json(&two_cues(2.0)).unwrap();
    assert_eq!(show.playbacks.playbacks[0].cues[1].fade_out, None);
    let (mut e, _) = Engine::from_show(&show);
    e.set_fader(1, 1.0, 0.0).unwrap();
    e.tick(0.0);
    e.cuelist(Some(1), ListAction::Go, 1.0).unwrap();
    e.tick(1.0);
    e.tick(3.0);
    assert!(common::dmx(&e, 21).abs_diff(128) <= 1, "2 s as it was");
}

#[test]
fn cue_58_as_in_and_empty_are_absent_in_the_file() {
    let mut e = rig();
    e.add_playback(Playback::new(9, 2, 1, BTreeMap::new()));
    e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange::default())
        .unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["schema_version"], json!(SCHEMA_VERSION));
    for pb in v["playbacks"]["playbacks"].as_array().unwrap() {
        for cue in pb["cues"].as_array().unwrap() {
            for key in ["fade_out", "delay_out", "dormant"] {
                assert!(cue.get(key).is_none(), "{key} in {cue}");
            }
        }
    }
    for key in ["cue_fade_out", "cue_delay_out"] {
        assert!(v["settings"].get(key).is_none(), "{key}");
    }
}

#[test]
fn cue_58_times_and_dormant_survive_save_and_load() {
    let mut v = as_json(&rig().to_show(meta()));
    let cue = &mut v["playbacks"]["playbacks"][0]["cues"][0];
    cue["fade_out"] = json!(0.0);
    cue["delay_out"] = json!(2.5);
    cue["dormant"] = json!({"101": {"Pan": 0.25}});
    v["settings"]["cue_fade_out"] = json!(1.5);
    v["settings"]["cue_delay_out"] = json!(0.5);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert!(migrations.is_empty(), "{migrations:?}");
    let (e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    let saved = as_json(&e.to_show(meta()));
    let cue = &saved["playbacks"]["playbacks"][0]["cues"][0];
    assert_eq!(cue["fade_out"], json!(0.0));
    assert_eq!(cue["delay_out"], json!(2.5));
    assert_eq!(cue["dormant"], json!({"101": {"Pan": 0.25}}));
    assert_eq!(saved["settings"]["cue_fade_out"], json!(1.5));
    assert_eq!(saved["settings"]["cue_delay_out"], json!(0.5));
}

#[test]
fn cue_58_out_times_out_of_range_load_as_as_in_with_one_warning_each() {
    let mut v = as_json(&rig().to_show(meta()));
    let cue = &mut v["playbacks"]["playbacks"][0]["cues"][0];
    cue["fade_out"] = json!(601.0);
    cue["delay_out"] = json!(-1.0);
    let (show, _) = Show::from_json(&v.to_string()).unwrap();
    let (e, warnings) = Engine::from_show(&show);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("fade out 601"), "{warnings:?}");
    assert!(warnings[1].contains("delay out -1"), "{warnings:?}");
    let cue = &e.playback(1).unwrap().cues[0];
    assert_eq!((cue.fade_out, cue.delay_out), (None, None));
}

#[test]
fn cue_58_schema_15_is_refused() {
    let mut v = as_json(&rig().to_show(meta()));
    v["schema_version"] = json!(37);
    assert!(Show::from_json(&v.to_string()).is_err());
}

// ---- SHW-19 ------------------------------------------------------------------

#[test]
fn shw_19_a_new_show_keeps_the_patch_and_empties_the_rest() {
    use cmdmx_core::palette::{Cell, Record, Window};
    let mut old = rig_with_settings();
    old.patch_park(&[401]).unwrap();
    common::select(&mut old, &[101]);
    old.set_programmer_value(101, "Pan", 0.5).unwrap();
    old.record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    old.set_page_legend(2, "Band").unwrap();
    old.set_page(2).unwrap();

    let (new, warnings) = old.new_keeping(Keep::Patch);
    assert!(warnings.is_empty(), "{warnings:?}");

    let was = old.to_show(meta());
    let blank = Engine::new(Default::default()).to_show(meta());
    let is = new.to_show(meta());
    assert_eq!(
        is.patch, was.patch,
        "fixtures with numbers, modes and parked"
    );
    assert!(is.patch.fixtures.iter().any(|f| f.id == 401 && f.parked));
    assert_eq!(is.profiles, was.profiles);
    assert_eq!(is.output, was.output);
    assert_eq!(is.settings, was.settings);
    assert_eq!(is.settings.faders_per_page, 10);
    assert!(is.groups.is_empty());
    assert_eq!(is.palettes, blank.palettes);
    assert_eq!(is.pages, blank.pages);
    assert_eq!(is.playbacks, blank.playbacks);
    assert_eq!(new.page(), 1);
    assert!(new.programmer_view().selection.is_empty());
    assert!(new.programmer_view().contents.is_empty());
    // The old show is not changed by making the new one.
    assert_eq!(old.page(), 2);
    assert!(!old.to_show(meta()).playbacks.playbacks.is_empty());
}

// ---- SHW-20 ------------------------------------------------------------------

#[test]
fn shw_20_next_weeks_show_keeps_patch_groups_and_palettes_and_empties_the_rest() {
    use cmdmx_core::palette::{Cell, Record, Window};
    use cmdmx_core::programmer::GridShortcut;
    let mut old = rig_with_settings();
    old.patch_park(&[401]).unwrap();
    // A group with a grid and a legend, next to the rig's groups 1 and 4.
    common::select(&mut old, &[101, 102, 103, 104]);
    old.grid_shortcut(GridShortcut::OutsideIn).unwrap();
    old.record_group(7).unwrap();
    old.set_group_legend(7, "Washes").unwrap();
    old.clear_selection();
    common::select(&mut old, &[101]);
    old.set_programmer_value(101, "Pan", 0.5).unwrap();
    old.record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    old.set_page_legend(2, "Band").unwrap();
    old.set_page(2).unwrap();

    let (new, warnings) = old.new_keeping(Keep::Looks);
    assert!(warnings.is_empty(), "{warnings:?}");

    let was = old.to_show(meta());
    let blank = Engine::new(Default::default()).to_show(meta());
    let is = new.to_show(meta());
    // What `keep: "patch"` keeps (SHW-19).
    assert_eq!(is.patch, was.patch);
    assert_eq!(is.profiles, was.profiles);
    assert_eq!(is.output, was.output);
    assert_eq!(is.settings, was.settings);
    // And the looks: groups with grids and legends, palettes (effect palettes are palettes) with
    // their numbers, legends and next id.
    assert_eq!(is.groups, was.groups);
    assert!(is
        .groups
        .iter()
        .any(|g| g.id == 7 && g.grid.is_some() && g.legend == "Washes"));
    assert_eq!(is.palettes, was.palettes);
    assert!(!is.palettes.palettes.is_empty());
    // What changes each week starts empty.
    assert_eq!(is.pages, blank.pages);
    assert_eq!(is.playbacks, blank.playbacks);
    assert_eq!(new.page(), 1);
    assert!(new.programmer_view().selection.is_empty());
    assert!(new.programmer_view().contents.is_empty());
    // The old show is not changed by making the new one.
    assert_eq!(old.page(), 2);
    assert!(!old.to_show(meta()).playbacks.playbacks.is_empty());
}

#[test]
fn shw_20_keep_nothing_is_an_empty_show() {
    let (new, warnings) = rig_with_settings().new_keeping(Keep::Nothing);
    assert!(warnings.is_empty(), "{warnings:?}");
    let is = new.to_show(meta());
    assert!(is.patch.fixtures.is_empty());
    assert!(is.groups.is_empty());
    assert!(is.palettes.palettes.is_empty());
    assert!(is.playbacks.playbacks.is_empty());
}

// ---- SHW-24 ------------------------------------------------------------------

#[test]
fn shw_24_a_new_show_takes_the_running_output_with_every_keep() {
    let mut old = rig_with_settings();
    old.output_add_named(3, true, "Kerk".into(), NodeKind::default_artnet(3))
        .unwrap();
    let was = old.to_show(meta()).output;
    for keep in [Keep::Nothing, Keep::Patch, Keep::Looks] {
        let (new, warnings) = old.new_keeping(keep);
        assert!(warnings.is_empty(), "{keep:?}: {warnings:?}");
        assert_eq!(new.to_show(meta()).output, was, "{keep:?}");
    }
}

#[test]
fn shw_24_an_opened_show_can_take_the_running_output() {
    let mut running = Engine::new(Default::default());
    running
        .output_add_named(2, false, "Eurolite".into(), NodeKind::default_artnet(2))
        .unwrap();
    let mut opened = rig_with_settings();
    let before = opened.to_show(meta());
    assert_ne!(before.output, running.to_show(meta()).output);
    opened.use_output_of(&running);
    let is = opened.to_show(meta());
    assert_eq!(is.output, running.to_show(meta()).output);
    assert_eq!(is.patch, before.patch);
    assert_eq!(is.playbacks, before.playbacks);
    // A node added afterwards gets an id the running output never used (OUT-13).
    let id = opened
        .output_add(4, true, NodeKind::default_artnet(4))
        .unwrap();
    assert!(running.nodes().all(|n| n.id != id));
}

// ---- SHW-25 ------------------------------------------------------------------

/// The cells of each `<tr>` with `<td>` cells in the table that follows `<h2>{name}</h2>`, as
/// written (escaped). Header rows (`<th>`) are left out.
fn report_table(html: &str, name: &str) -> Vec<Vec<String>> {
    let start = html
        .find(&format!("<h2>{name}</h2>"))
        .unwrap_or_else(|| panic!("no <h2>{name}</h2>"));
    let rest = &html[start..];
    let table = &rest[..rest.find("</table>").expect("table end")];
    table
        .split("<tr")
        .skip(1)
        .map(|row| {
            row.split("<td")
                .skip(1)
                .map(|cell| {
                    let open = cell.find('>').unwrap() + 1;
                    cell[open..cell.find("</td>").unwrap()].to_string()
                })
                .collect::<Vec<_>>()
        })
        .filter(|cells| !cells.is_empty())
        .collect()
}

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|c| c.to_string()).collect()
}

/// The rig plus: fixture 301 numbered 31, the organ par parked, group 4's legend, a Position
/// palette on 101, a cue list on 2/5 and a chase on 2/6.
fn report_rig() -> Engine {
    use cmdmx_core::palette::{Cell, Record, Window};
    use cmdmx_core::playback::{Cue, CueNumber, Kind};
    let mut e = rig();
    e.patch_renumber(301, 31).unwrap();
    e.patch_park(&[401]).unwrap();
    e.set_group_legend(4, "Spots <back>").unwrap();
    common::select(&mut e, &[101]);
    e.set_programmer_value(101, "Pan", 0.5).unwrap();
    e.record_palette(&Record::at(Cell::new(Window::Positions, 1)))
        .unwrap();
    e.clear_selection();
    let values = || {
        BTreeMap::from([(
            Item::fixture(101),
            BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
        )])
    };
    let cue = |number: f64, legend: &str, fade_in: f32, fade_out: Option<f32>, delay: f32| Cue {
        number: CueNumber::new(number).unwrap(),
        legend: legend.into(),
        fade_in,
        fade_out,
        delay,
        ..Cue::new(values())
    };
    e.add_playback(Playback {
        legend: "Dienst & zegen".into(),
        cues: vec![
            cue(1.0, "Intro", 2.0, Some(4.0), 0.0),
            cue(2.5, "Preek", 3.0, None, 1.0),
        ],
        ..Playback::new(3, 2, 5, values())
    });
    e.add_playback(Playback {
        kind: Kind::Chase,
        cues: vec![cue(1.0, "", 0.5, None, 0.0), cue(2.0, "", 0.5, None, 0.0)],
        ..Playback::new(4, 2, 6, values())
    });
    e
}

#[test]
fn shw_25_the_report_holds_four_tables_in_order_under_a_title() {
    let mut m = meta();
    m.name = "Kerk <proef>".into();
    let html = cmdmx_core::report::render(&report_rig().to_show(m), "2026-11-14 1430");
    assert!(html.starts_with("<!DOCTYPE html>"), "{html}");
    assert!(
        html.contains("<title>Kerk &lt;proef&gt; — 2026-11-14 1430</title>"),
        "{html}"
    );
    assert!(html.contains("<h1>Kerk &lt;proef&gt; — 2026-11-14 1430</h1>"));
    let at = |name: &str| html.find(&format!("<h2>{name}</h2>")).unwrap();
    assert!(at("Fixtures") < at("Groups"));
    assert!(at("Groups") < at("Palettes"));
    assert!(at("Palettes") < at("Playbacks"));
}

#[test]
fn shw_25_fixtures_by_number_with_profile_mode_address_and_parked() {
    let show = report_rig().to_show(meta());
    let rows = report_table(&cmdmx_core::report::render(&show, "t"), "Fixtures");
    assert_eq!(rows.len(), show.patch.fixtures.len());
    // 301 is numbered 31, so it comes first; mode None is the profile's first mode.
    assert_eq!(rows[0], row(&["31", "", "dimmer", "default", "1.35", ""]));
    assert_eq!(rows[1], row(&["101", "", "wash", "default", "1.1", ""]));
    assert_eq!(
        *rows.last().unwrap(),
        row(&[
            "401",
            "Organ par",
            "Showtec/LED Par 56",
            "6 Channel",
            "2.1",
            "yes"
        ])
    );
}

#[test]
fn shw_25_groups_list_member_numbers_in_recorded_order() {
    let show = report_rig().to_show(meta());
    let rows = report_table(&cmdmx_core::report::render(&show, "t"), "Groups");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][0], "1");
    assert!(
        rows[0][2].starts_with("101, 102, 103, 104, 201"),
        "{:?}",
        rows[0]
    );
    assert_eq!(
        rows[1],
        row(&["4", "Spots &lt;back&gt;", "306, 305, 304, 303, 302, 31"])
    );
}

#[test]
fn shw_25_palettes_show_kind_fixture_count_and_groups() {
    use cmdmx_core::palette::{GlobalValue, Window};
    use cmdmx_core::show::ShowPalette;
    use cmdmx_core::value::Value;
    let mut show = report_rig().to_show(meta());
    let ShowPalette::Palette(p) = &mut show.palettes.palettes[0] else {
        panic!("not a palette")
    };
    // Pan on 101 alone, per fixture (Auto recorded it shared by type, PAL-04).
    p.shared.clear();
    p.fixtures = BTreeMap::from([(
        Item::fixture(101),
        BTreeMap::from([("Pan".to_string(), Value::Level(0.5))]),
    )]);
    let p = p.clone();
    let number = p.number;
    // A global Colour palette and a shared Beam palette beside it.
    let mut global = p.clone();
    global.number = number + 1;
    global.window = Window::Colours;
    global.legend = "Warm".into();
    global.fixtures.clear();
    global
        .global
        .insert("Colour".into(), GlobalValue::Value(Value::Level(0.5)));
    let mut shared = p;
    shared.number = number + 2;
    shared.window = Window::Beams;
    shared.fixtures.clear();
    shared.shared.insert(
        "wash".into(),
        BTreeMap::from([
            ("Zoom".to_string(), Value::Level(0.5)),
            ("Dimmer".to_string(), Value::Level(1.0)),
            ("Haze".to_string(), Value::Level(1.0)),
        ]),
    );
    show.palettes.palettes.push(ShowPalette::Palette(shared));
    show.palettes.palettes.push(ShowPalette::Palette(global));
    let rows = report_table(&cmdmx_core::report::render(&show, "t"), "Palettes");
    let n = |k: u32| k.to_string();
    assert_eq!(
        rows,
        [
            row(&[&n(number), "", "Position", "1", "P"]),
            row(&[&n(number + 1), "Warm", "Colour", "global", "C"]),
            row(&[&n(number + 2), "", "Beam", "by type", "I B FX"]),
        ]
    );
}

#[test]
fn shw_25_playbacks_by_page_and_handle_with_a_row_per_cue() {
    let show = report_rig().to_show(meta());
    let rows = report_table(&cmdmx_core::report::render(&show, "t"), "Playbacks");
    let empty = ["", "", "", ""];
    let cue = |c: [&str; 5]| row(&[&empty[..], &c[..]].concat());
    assert_eq!(
        rows,
        [
            row(&["1", "1", "", "Memory", "", "", "", "", ""]),
            row(&["1", "2", "", "Memory", "", "", "", "", ""]),
            row(&[
                "2",
                "5",
                "Dienst &amp; zegen",
                "Cue list",
                "",
                "",
                "",
                "",
                ""
            ]),
            cue(["1", "Intro", "2", "4", "0"]),
            cue(["2.5", "Preek", "3", "3", "1"]),
            row(&["2", "6", "", "Chase", "", "", "", "", ""]),
            cue(["1", "", "0.5", "0.5", "0"]),
            cue(["2", "", "0.5", "0.5", "0"]),
        ]
    );
}

#[test]
fn shw_25_the_report_stands_alone_and_prints_on_a4() {
    let html = cmdmx_core::report::render(&report_rig().to_show(meta()), "t");
    for banned in ["<script", "<link", "src=", "http:", "https:", "url("] {
        assert!(!html.contains(banned), "{banned} in the report");
    }
    assert!(html.contains("size: A4"), "{html}");
}

// ---- SHW-26: schema 15, batch I's new options (TTN-05 adds `go_guard`, TTN-06 `auto_legend`, TTN-07..09 `shape_size`, `swop_shapes`, `mask_shapes`) ---------------------

#[test]
fn shw_26_go_guard_is_left_out_at_its_default_and_saved_otherwise() {
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["schema_version"], json!(36));
    assert!(
        v["settings"].get("go_guard").is_none(),
        "0.5 is the default"
    );
    e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange {
        go_guard: Some(1.2),
        ..Default::default()
    })
    .unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["settings"]["go_guard"], json!(1.2));
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.settings().go_guard, 1.2);
}

#[test]
fn shw_26_auto_legend_is_left_out_at_its_default_and_saved_otherwise() {
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    assert!(
        v["settings"].get("auto_legend").is_none(),
        "on is the default"
    );
    e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange {
        auto_legend: Some(false),
        ..Default::default()
    })
    .unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["settings"]["auto_legend"], json!(false));
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!loaded.settings().auto_legend);
}

#[test]
fn shw_26_shape_size_is_left_out_at_its_default_and_saved_otherwise() {
    use cmdmx_core::playback::{PlaybackChange, ShapeSize};
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    let first = &v["playbacks"]["playbacks"][0];
    assert!(first.get("shape_size").is_none(), "Fader is the default");
    let change = PlaybackChange {
        shape_size: Some(ShapeSize::HtpFader),
        ..Default::default()
    };
    e.change_playback(1, &change).unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(
        v["playbacks"]["playbacks"][0]["shape_size"],
        json!("HtpFader")
    );
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.playback(1).unwrap().shape_size, ShapeSize::HtpFader);
}

#[test]
fn shw_26_mask_shapes_is_left_out_at_its_default_and_saved_otherwise() {
    use cmdmx_core::playback::PlaybackChange;
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    let first = &v["playbacks"]["playbacks"][0];
    assert!(first.get("mask_shapes").is_none(), "none is the default");
    let change = PlaybackChange {
        mask_shapes: Some(vec![AttributeGroup::P, AttributeGroup::C]),
        ..Default::default()
    };
    e.change_playback(1, &change).unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(
        v["playbacks"]["playbacks"][0]["mask_shapes"],
        json!(["P", "C"])
    );
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = loaded.playback(1).unwrap();
    assert_eq!(p.mask_shapes, vec![AttributeGroup::P, AttributeGroup::C]);
}

#[test]
fn shw_26_swop_shapes_is_left_out_at_its_default_and_saved_otherwise() {
    use cmdmx_core::playback::SwopShapes;
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    assert!(
        v["settings"].get("swop_shapes").is_none(),
        "All is the default"
    );
    e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange {
        swop_shapes: Some(SwopShapes::Intensity),
        ..Default::default()
    })
    .unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["settings"]["swop_shapes"], json!("Intensity"));
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.settings().swop_shapes, SwopShapes::Intensity);
}

#[test]
fn shw_26_channel_levels_is_left_out_at_its_default_and_saved_otherwise() {
    use cmdmx_core::programmer::{ChannelLevels, ProgrammerSettingsChange};
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    assert!(
        v["settings"].get("channel_levels").is_none(),
        "TwoDigit is the default"
    );
    e.set_programmer_settings(ProgrammerSettingsChange {
        channel_levels: Some(ChannelLevels::SingleDigit),
        ..Default::default()
    })
    .unwrap();
    let v = as_json(&e.to_show(meta()));
    assert_eq!(v["settings"]["channel_levels"], json!("SingleDigit"));
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(loaded.settings().channel_levels, ChannelLevels::SingleDigit);
}

#[test]
fn shw_26_a_schema_14_show_loads_with_every_default() {
    let mut v = as_json(&rig().to_show(meta()));
    v["schema_version"] = json!(14);
    let (show, migrations) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrations.len(), 22, "{migrations:?}");
    assert!(migrations[0].starts_with("14 -> 15"), "{migrations:?}");
    let (e, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(e.settings().go_guard, 0.5);
    assert!(e.settings().auto_legend);
    assert_eq!(
        e.settings().channel_levels,
        cmdmx_core::programmer::ChannelLevels::TwoDigit
    );
    assert_eq!(
        e.settings().swop_shapes,
        cmdmx_core::playback::SwopShapes::All
    );
    assert_eq!(
        e.playback(1).unwrap().shape_size,
        cmdmx_core::playback::ShapeSize::Fader
    );
    assert!(e.playback(1).unwrap().mask_shapes.is_empty());
    assert_eq!(
        as_json(&e.to_show(meta())),
        as_json(&rig().to_show(meta())),
        "it keeps everything it had"
    );
}

#[test]
fn shw_26_a_go_guard_out_of_range_loads_at_its_default_with_a_warning() {
    let mut v = as_json(&rig().to_show(meta()));
    v["settings"]["go_guard"] = json!(5.0);
    let (show, _) = Show::from_json(&v.to_string()).unwrap();
    let (e, warnings) = Engine::from_show(&show);
    assert_eq!(e.settings().go_guard, 0.5);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("go_guard"), "{warnings:?}");
}

// ---- SHW-47 fixture uuids (PAT-52) ---------------------------------------------------------

#[test]
fn shw_47_a_uuid_is_saved_and_loaded_and_left_out_when_absent() {
    assert_eq!(SCHEMA_VERSION, 36);
    let mut e = rig();
    let v = as_json(&e.to_show(meta()));
    assert!(
        v["patch"]["fixtures"][0].get("uuid").is_none(),
        "no uuid, no key"
    );
    let mut n = 0;
    e.give_uuids(&mut || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    });
    let v = as_json(&e.to_show(meta()));
    assert_eq!(
        v["patch"]["fixtures"][0]["uuid"],
        json!("00000000-0000-4000-8000-000000000001")
    );
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    let first = v["patch"]["fixtures"][0]["id"].as_u64().unwrap() as u32;
    assert_eq!(
        loaded.fixture(first).unwrap().uuid.as_deref(),
        Some("00000000-0000-4000-8000-000000000001")
    );
}

#[test]
fn shw_47_schema_30_migrates_by_raising_the_number_and_makes_no_uuid() {
    let mut v = as_json(&rig().to_show(meta()));
    v["schema_version"] = json!(30);
    let (show, lines) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(show.schema_version, 36);
    assert!(lines.iter().any(|l| l.starts_with("30 -> 31")), "{lines:?}");
    let (loaded, warnings) = Engine::from_show(&show);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(
        loaded.fixtures().all(|f| f.uuid.is_none()),
        "core makes none"
    );
}

// ---- SHW-51 a dimmer's range (LIB-49) ------------------------------------------------------

#[test]
fn shw_51_a_range_is_saved_and_loaded_and_an_older_show_keeps_its_profile() {
    assert_eq!(SCHEMA_VERSION, 36);
    let old = r#"{ "manufacturer": "T", "model": "Scan", "source": "user", "modes": [ {
        "name": "M", "footprint": 1, "attributes": [
        { "name": "Shutter", "group": "I", "kind": "Ltp", "channel": 1, "slots": [
          { "name": "Closed", "from": 0, "to": 14 }, { "name": "Open", "from": 15, "to": 255 } ] } ] } ] }"#;
    let new = old.replace(
        r#"{ "name": "Shutter""#,
        r#"{ "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1,
             "range": { "dark": 0, "from": 15, "to": 15 } }, { "name": "Shutter""#,
    );
    let show = |profile: &str| {
        let mut e = Engine::new(Settings::default());
        e.add_profile("scan", Profile::from_json(profile).unwrap())
            .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 1,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "scan".into(),
            mode: None,
            universe: 1,
            address: 1,
        })
        .unwrap();
        e.tick(0.0);
        (as_json(&e.to_show(meta())), e.frame(1).cloned())
    };
    // The range is in the file and back.
    let (v, _) = show(&new);
    assert_eq!(
        v["profiles"]["scan"]["modes"][0]["attributes"][0]["range"],
        json!({ "dark": 0, "from": 15, "to": 15 })
    );
    let (loaded, warnings) = load(&v);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(as_json(&loaded.to_show(meta())), v);
    // An older show: only the number goes up, and the lamp sends what it sent.
    let (mut v, frame) = show(old);
    let profile = v["profiles"].clone();
    v["schema_version"] = json!(33);
    let (migrated, lines) = Show::from_json(&v.to_string()).unwrap();
    assert_eq!(migrated.schema_version, 36);
    assert!(lines.iter().any(|l| l.starts_with("33 -> 34")), "{lines:?}");
    let (mut loaded, warnings) = Engine::from_show(&migrated);
    assert!(warnings.is_empty(), "{warnings:?}");
    loaded.tick(0.0);
    assert_eq!(loaded.frame(1).cloned(), frame);
    assert_eq!(as_json(&loaded.to_show(meta()))["profiles"], profile);
}
