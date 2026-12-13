//! MVR import in core (VZE-09): `specs/modules/patch.md` PAT-53. Reading an MVR's fixtures, the
//! profiles their GDTF files make, the plan, and the import as one undo step that checks every
//! fixture before it patches any. The file work (reading, the library, the stage copy) is the
//! daemon's: `cmdmx-daemon/tests/mvr.rs`.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Write};
use std::path::PathBuf;

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::library::gdtf;
use cmdmx_core::mvr::{self, Mvr, Plan, Request, Source};
use cmdmx_core::patch::{PatchAdd, Place};
use cmdmx_core::profile::Profile;
use cmdmx_core::undo::History;
use cmdmx_core::CoreError;

const PAR_SPEC: &str = "Colourmotion Test@Test RGBW Par.gdtf";
const SPOT_SPEC: &str = "Colourmotion Test@Test Spot 300.gdtf";
const PAR: &str = "Colourmotion Test/Test RGBW Par";
const SPOT: &str = "Colourmotion Test/Test Spot 300";
const FRONT_1: &str = "a1b2c3d4-0001-4000-8000-000000000001";
const FRONT_2: &str = "a1b2c3d4-0002-4000-8000-000000000002";
const SPOT_1: &str = "a1b2c3d4-0003-4000-8000-000000000003";
const SPOT_2: &str = "a1b2c3d4-0004-4000-8000-000000000004";

const DIMMER: &str = r#"{ "manufacturer": "T", "model": "Dimmer", "source": "channel-list",
  "modes": [ { "name": "1ch", "footprint": 1,
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures")
        .canonicalize()
        .expect("tests/fixtures exists at the repo root")
}

fn zip_of(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in files {
        w.start_file(*name, opts).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// The `.gdtf` archive of a GDTF test folder.
fn gdtf_archive(folder: &str) -> Vec<u8> {
    let xml = std::fs::read(
        fixtures_dir()
            .join("gdtf")
            .join(folder)
            .join("description.xml"),
    )
    .unwrap();
    zip_of(&[("description.xml", xml)])
}

/// The test plot's XML (`tests/fixtures/mvr`).
fn plot_xml() -> String {
    std::fs::read_to_string(fixtures_dir().join("mvr/GeneralSceneDescription.xml")).unwrap()
}

/// An `.mvr` of `xml` with GDTF test folders under their spec names.
fn mvr_of(xml: &str, gdtfs: &[(&str, &str)]) -> Vec<u8> {
    let mut files = vec![("GeneralSceneDescription.xml", xml.as_bytes().to_vec())];
    files.extend(
        gdtfs
            .iter()
            .map(|(name, folder)| (*name, gdtf_archive(folder))),
    );
    zip_of(&files)
}

/// The test plot with both its GDTF files.
fn plot() -> Mvr {
    mvr::read(&mvr_of(
        &plot_xml(),
        &[(PAR_SPEC, "rgbw-par"), (SPOT_SPEC, "spot")],
    ))
    .unwrap()
}

/// One fixture of the RGBW par in a Vectorworks-style file; `body` holds its elements.
fn one_fixture(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="Vectorworks" providerVersion="2025">
  <Scene><Layers><Layer name="Lighting" uuid="2B5A3C1E-0000-4000-8000-0000000000A1"><ChildList>
    <Fixture name="Only" uuid="A1B2C3D4-0009-4000-8000-000000000009">
      <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{0,0,0}}</Matrix>
      {body}
      <FixtureID>1</FixtureID>
    </Fixture>
  </ChildList></Layer></Layers></Scene>
</GeneralSceneDescription>"#
    )
}

fn par_at(address: &str, mode: &str) -> String {
    one_fixture(&format!(
        "<GDTFSpec>{PAR_SPEC}</GDTFSpec><GDTFMode>{mode}</GDTFMode>\
         <Addresses><Address break=\"0\">{address}</Address></Addresses>"
    ))
}

fn no_user(_: &str, _: &str) -> Option<Profile> {
    None
}

fn sources(m: &Mvr, request: &Request) -> BTreeMap<String, Result<Source, String>> {
    mvr::sources(m, request, no_user)
}

fn engine() -> Engine {
    let mut e = Engine::new(Settings::default());
    e.add_profile("T/Dimmer", Profile::from_json(DIMMER).unwrap())
        .unwrap();
    e
}

/// A dimmer patched at `universe`.`address`, with `uuid` when given.
fn dimmer_at(e: &mut Engine, universe: u16, address: u16, number: u32, uuid: Option<&str>) {
    e.patch_add(&PatchAdd {
        profile: "T/Dimmer".into(),
        mode: None,
        count: 1,
        universe,
        address: Some(address),
        number: Some(number),
    })
    .unwrap();
    if let Some(u) = uuid {
        e.give_uuids(&mut || u.to_string());
    }
}

fn plan_of(e: &mut Engine, m: &Mvr, request: &Request) -> Plan {
    e.import_mvr(m, &sources(m, request), request, true)
        .unwrap()
}

fn import(e: &mut Engine, m: &Mvr, request: &Request) -> Result<Plan, CoreError> {
    e.import_mvr(m, &sources(m, request), request, false)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn assert_place(p: Option<Place>, xyz: [f32; 3], turns: [f32; 3]) {
    let p = p.expect("placed");
    let got = [p.x, p.y, p.z, p.rot, p.tilt, p.roll];
    let want = [xyz[0], xyz[1], xyz[2], turns[0], turns[1], turns[2]];
    assert!(
        got.iter().zip(want).all(|(g, w)| close(*g, w)),
        "{got:?} != {want:?}"
    );
}

/// PLN-33's turns as an MVR matrix (rows: the images of the fixture's own x, y and z axes, then
/// the offset in mm), as CMDMXVIZ writes one: roll about y, then tilt about x, then rot clockwise
/// seen from above.
fn matrix(rot: f32, tilt: f32, roll: f32, at_mm: [f32; 3]) -> String {
    fn turn(axis: usize, deg: f32, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = deg.to_radians().sin_cos();
        match axis {
            0 => [x, y * c - z * s, y * s + z * c],
            1 => [x * c + z * s, y, z * c - x * s],
            _ => [x * c - y * s, x * s + y * c, z],
        }
    }
    let orient = |v| turn(2, -rot, turn(0, tilt, turn(1, -roll, v)));
    [
        orient([1.0, 0.0, 0.0]),
        orient([0.0, 1.0, 0.0]),
        orient([0.0, 0.0, 1.0]),
        at_mm,
    ]
    .iter()
    .map(|[x, y, z]| format!("{{{x},{y},{z}}}"))
    .collect()
}

#[test]
fn pat_53_reads_the_fixtures_of_a_vectorworks_style_mvr() {
    let m = plot();
    let f = &m.fixtures;
    assert_eq!(f.len(), 4);
    // The MVR's uuid, lower-case as PAT-52 keeps them.
    let uuids: Vec<_> = f.iter().map(|f| f.uuid.as_str()).collect();
    assert_eq!(uuids, [FRONT_1, FRONT_2, SPOT_1, SPOT_2]);
    let names: Vec<_> = f.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Front 1", "Front 2", "Spot 1", "Spot 2"]);
    let ids: Vec<_> = f.iter().map(|f| f.fixture_id).collect();
    assert_eq!(ids, [Some(101), Some(102), None, Some(101)]);
    assert_eq!(f[0].gdtf_spec, PAR_SPEC);
    assert_eq!(f[1].gdtf_mode, "6ch");
    // Both address forms: `u.a`, and absolute 517 is universe 2, address 5.
    let addresses: Vec<_> = f.iter().map(|f| f.address).collect();
    assert_eq!(
        addresses,
        [Some((1, 1)), Some((2, 5)), Some((1, 20)), Some((1, 30))]
    );
    // Millimetres to metres; MVR's identity is PLN-33's rest.
    assert_place(f[0].place, [-2.0, -1.0, 4.5], [0.0, 0.0, 0.0]);
    assert_place(f[1].place, [0.0, -3.0, 4.5], [90.0, 45.0, 0.0]);
    // The layer *Unplaced* (SHW-49).
    assert_eq!(f[3].place, None);
    // The GDTF files the fixtures name are in memory.
    assert!(m.files.contains_key(PAR_SPEC) && m.files.contains_key(SPOT_SPEC));
}

#[test]
fn pat_53_absolute_addresses_wrap_at_512() {
    for (written, want) in [
        ("1", (1, 1)),
        ("512", (1, 512)),
        ("513", (2, 1)),
        ("1025", (3, 1)),
        ("4.17", (4, 17)),
    ] {
        let m = mvr::read(&mvr_of(&par_at(written, "4ch"), &[(PAR_SPEC, "rgbw-par")])).unwrap();
        assert_eq!(m.fixtures[0].address, Some(want), "{written}");
    }
}

#[test]
fn pat_53_a_matrix_gives_plns_rot_tilt_and_roll() {
    for turns in [
        [0.0, 0.0, 0.0],
        [30.0, 45.0, 10.0],
        [-120.0, -60.0, 170.0],
        [180.0, 45.0, 0.0],
        [90.0, 0.0, -90.0],
    ] {
        let body = format!(
            "<GDTFSpec>{PAR_SPEC}</GDTFSpec><GDTFMode>4ch</GDTFMode>\
             <Addresses><Address break=\"0\">1.1</Address></Addresses>"
        );
        let xml = one_fixture(&body).replace(
            "{1,0,0}{0,1,0}{0,0,1}{0,0,0}",
            &matrix(turns[0], turns[1], turns[2], [1000.0, 2000.0, 3000.0]),
        );
        let m = mvr::read(&mvr_of(&xml, &[(PAR_SPEC, "rgbw-par")])).unwrap();
        assert_place(m.fixtures[0].place, [1.0, 2.0, 3.0], turns);
    }
}

#[test]
fn pat_53_a_compressed_mvr_reads_as_a_stored_one() {
    // Vectorworks deflates its archives.
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in [
        ("GeneralSceneDescription.xml", plot_xml().into_bytes()),
        (PAR_SPEC, gdtf_archive("rgbw-par")),
        (SPOT_SPEC, gdtf_archive("spot")),
    ] {
        w.start_file(name, opts).unwrap();
        w.write_all(&bytes).unwrap();
    }
    let m = mvr::read(&w.finish().unwrap().into_inner()).unwrap();
    assert_eq!(m.fixtures.len(), 4);
    assert_eq!(m.files[PAR_SPEC], gdtf_archive("rgbw-par"));
}

#[test]
fn pat_53_a_file_that_is_not_an_mvr_is_refused() {
    assert!(mvr::read(b"not a zip").is_err());
    let no_scene = zip_of(&[("readme.txt", b"hello".to_vec())]);
    assert!(mvr::read(&no_scene).is_err());
}

#[test]
fn pat_53_the_plan_numbers_addresses_and_profiles_and_changes_nothing() {
    let m = plot();
    let mut e = engine();
    let before = e.edit_state();
    let plan = plan_of(&mut e, &m, &Request::default());
    let numbers: Vec<_> = plan.fixtures.iter().map(|f| f.number).collect();
    // Spot 1 has no number, Spot 2's 101 is Front 1's: the next free ones.
    assert_eq!(numbers, [101, 102, 103, 104]);
    let at: Vec<_> = (plan.fixtures.iter())
        .map(|f| (f.universe, f.address))
        .collect();
    assert_eq!(
        at,
        [
            (Some(1), Some(1)),
            (Some(2), Some(5)),
            (Some(1), Some(20)),
            (Some(1), Some(30))
        ]
    );
    assert!(plan.fixtures.iter().all(|f| f.clash.is_none()), "{plan:?}");
    assert_eq!(plan.fixtures[0].profile.as_deref(), Some(PAR));
    assert_eq!(plan.fixtures[2].profile.as_deref(), Some(SPOT));
    assert_eq!(plan.fixtures[1].mode, "6ch");
    // The profiles the import will save in the library: both are new.
    assert_eq!(plan.profiles, [PAR, SPOT]);
    // The wire: the fields PAT-53 names.
    let wire = serde_json::to_value(&plan).unwrap();
    for key in [
        "uuid", "name", "number", "profile", "mode", "universe", "address", "place", "clash",
    ] {
        assert!(wire["fixtures"][0].get(key).is_some(), "{key} in {wire}");
    }
    assert!(wire["fixtures"][3]["place"].is_null());
    // A dry run changes nothing.
    assert!(e.edit_state() == before);
}

#[test]
fn pat_53_a_clash_is_in_the_plan_and_refuses_the_whole_import() {
    let m = plot();
    let mut e = engine();
    dimmer_at(&mut e, 1, 35, 7, None); // inside Spot 2's 30..=39
    let plan = plan_of(&mut e, &m, &Request::default());
    assert!(plan.fixtures[..3].iter().all(|f| f.clash.is_none()));
    let clash = plan.fixtures[3].clash.as_deref().expect("Spot 2 clashes");
    assert!(clash.contains('7'), "names the fixture it hits: {clash}");

    let before = e.edit_state();
    let refused = import(&mut e, &m, &Request::default()).unwrap_err();
    assert!(refused.to_string().contains('7'), "{refused}");
    // Nothing changes: not the patch, not the show's profiles.
    assert!(e.edit_state() == before);
    assert!(e.profile(PAR).is_none() && e.profile(SPOT).is_none());
    assert_eq!(e.fixtures().count(), 1);
}

#[test]
fn pat_53_a_clash_between_two_fixtures_of_the_file() {
    let xml = plot_xml().replace(">1.30<", ">1.25<"); // Spot 2 onto Spot 1's 20..=29
    let m = mvr::read(&mvr_of(
        &xml,
        &[(PAR_SPEC, "rgbw-par"), (SPOT_SPEC, "spot")],
    ))
    .unwrap();
    let mut e = engine();
    let plan = plan_of(&mut e, &m, &Request::default());
    assert!(plan.fixtures[2].clash.is_none());
    let clash = plan.fixtures[3]
        .clash
        .as_deref()
        .expect("Spot 2 hits Spot 1");
    assert!(clash.contains("103"), "{clash}");
    assert!(import(&mut e, &m, &Request::default()).is_err());
    assert_eq!(e.fixtures().count(), 0);
}

#[test]
fn pat_53_the_import_patches_and_places_with_the_offset_as_one_undo_step() {
    let m = plot();
    let mut e = engine();
    let mut h = History::default();
    let request = Request {
        offset: [1.0, 2.0, 0.5],
        skip: BTreeSet::new(),
    };
    let srcs = sources(&m, &request);
    h.edit(&mut e, "Import MVR", None, |e| {
        e.import_mvr(&m, &srcs, &request, false)
    })
    .unwrap();
    assert_eq!(h.len(), 1);

    let by_number = |e: &Engine, n: u32| e.fixtures().find(|f| f.number == n).cloned();
    let front = by_number(&e, 101).expect("Front 1 at 101");
    assert_eq!(front.name, "Front 1");
    assert_eq!(front.profile, PAR);
    assert_eq!(front.mode.as_deref(), Some("4ch"));
    assert_eq!((front.universe, front.address), (1, 1));
    assert_eq!(front.uuid.as_deref(), Some(FRONT_1));
    assert_place(front.place, [-1.0, 1.0, 5.0], [0.0, 0.0, 0.0]);
    let front2 = by_number(&e, 102).unwrap();
    assert_eq!((front2.universe, front2.address), (2, 5));
    assert_place(front2.place, [1.0, -1.0, 5.0], [90.0, 45.0, 0.0]);
    // The offset leaves an unplaced fixture unplaced.
    let spot2 = by_number(&e, 104).expect("Spot 2 at 104");
    assert_eq!(spot2.place, None);
    assert_eq!(e.fixtures().count(), 4);
    // The show's copies come from the GDTF files; a show copy never names a kept file.
    let par = e.profile(PAR).expect("the show holds the par");
    assert_eq!(par.gdtf_file, None);
    assert!(e.profile(SPOT).is_some());

    // Undo takes back the patch and the places in one step.
    h.undo(&mut e).unwrap();
    assert_eq!(e.fixtures().count(), 0);
}

#[test]
fn pat_53_skip_leaves_fixtures_and_their_profiles_out() {
    let m = plot();
    let mut e = engine();
    let request = Request {
        offset: [0.0; 3],
        skip: [FRONT_2.to_string()].into(),
    };
    import(&mut e, &m, &request).unwrap();
    let mut numbers: Vec<_> = e.fixtures().map(|f| f.number).collect();
    numbers.sort();
    // Spot 1 now takes 102, which Front 2 would have had.
    assert_eq!(numbers, [101, 102, 103]);
    assert!(e.fixtures().all(|f| f.name != "Front 2"));

    // Skipping both spots: their GDTF file is not even read, and no Spot profile is planned.
    let request = Request {
        offset: [0.0; 3],
        skip: [SPOT_1.to_string(), SPOT_2.to_string()].into(),
    };
    let srcs = sources(&m, &request);
    assert!(!srcs.contains_key(SPOT_SPEC), "{:?}", srcs.keys());
    let plan = Engine::new(Settings::default())
        .import_mvr(&m, &srcs, &request, true)
        .unwrap();
    assert_eq!(plan.profiles, [PAR]);
    assert_eq!(plan.fixtures.len(), 2);
}

#[test]
fn pat_53_a_uuid_the_show_holds_is_left_for_the_daemon_to_make() {
    let m = plot();
    let mut e = engine();
    dimmer_at(&mut e, 9, 1, 1, Some(FRONT_1));
    import(&mut e, &m, &Request::default()).unwrap();
    let front = e.fixtures().find(|f| f.name == "Front 1").unwrap();
    assert_eq!(
        front.uuid, None,
        "taken: the daemon gives a new one (PAT-52)"
    );
    let spot = e.fixtures().find(|f| f.name == "Spot 1").unwrap();
    assert_eq!(spot.uuid.as_deref(), Some(SPOT_1), "kept");
}

#[test]
fn pat_53_a_user_profile_of_the_same_make_and_model_is_used_and_not_new() {
    let m = plot();
    let par = gdtf::import(&gdtf_archive("rgbw-par"), "gdtf:x")
        .unwrap()
        .profile;
    let mut user = par.clone();
    user.source = "user".into(); // differs from the file's `gdtf:…`
    let mine = user.clone();
    let srcs = mvr::sources(&m, &Request::default(), move |make, model| {
        (make == "Colourmotion Test" && model == "Test RGBW Par").then(|| mine.clone())
    });
    let source = srcs[PAR_SPEC].as_ref().unwrap();
    assert!(!source.new);
    assert_eq!(source.key, PAR);
    assert!(srcs[SPOT_SPEC].as_ref().unwrap().new);
    let mut e = engine();
    let plan = e.import_mvr(&m, &srcs, &Request::default(), false).unwrap();
    assert_eq!(plan.profiles, [SPOT]);
    assert_eq!(e.profile(PAR).unwrap().source, "user");
}

#[test]
fn pat_53_refusals_name_the_first_failure_and_change_nothing() {
    type Case<'a> = (String, Vec<(&'a str, &'a str)>, &'a str);
    let cases: Vec<Case> = vec![
        // An unknown mode.
        (par_at("1.1", "12ch"), vec![(PAR_SPEC, "rgbw-par")], "12ch"),
        // A fixture without a GDTF file or user profile.
        (par_at("1.1", "4ch"), vec![], PAR_SPEC),
        // A GDTF file that will not parse.
        (
            par_at("1.1", "4ch"),
            vec![(PAR_SPEC, "broken-xml")],
            PAR_SPEC,
        ),
        // An address that does not fit: 6 channels from 510.
        (par_at("1.510", "6ch"), vec![(PAR_SPEC, "rgbw-par")], "510"),
        // No address at all.
        (
            one_fixture(&format!(
                "<GDTFSpec>{PAR_SPEC}</GDTFSpec><GDTFMode>4ch</GDTFMode>"
            )),
            vec![(PAR_SPEC, "rgbw-par")],
            "Only",
        ),
    ];
    for (xml, gdtfs, says) in cases {
        let m = mvr::read(&mvr_of(&xml, &gdtfs)).unwrap();
        let mut e = engine();
        let before = e.edit_state();
        let plan = plan_of(&mut e, &m, &Request::default());
        assert!(plan.fixtures[0].clash.is_some(), "{says}: {plan:?}");
        let refused = import(&mut e, &m, &Request::default()).unwrap_err();
        assert!(refused.to_string().contains(says), "{says}: {refused}");
        assert!(e.edit_state() == before, "{says}");
    }
}

// --- SHW-49: MVR export (VZE-10). `mvr::export(show, kept, stage)` builds the file in memory; the
// daemon picks the kept GDTF files, reads the stage file and writes the result.

fn meta() -> cmdmx_core::show::Meta {
    cmdmx_core::show::Meta {
        name: "Plot".into(),
        created: String::new(),
        modified: String::new(),
        app_version: String::new(),
    }
}

fn no_kept(_: &str, _: &Profile) -> Option<Vec<u8>> {
    None
}

/// The test plot imported into an engine, plus one fixture with all three turns.
fn imported_plot() -> Engine {
    let mut e = engine();
    import(&mut e, &plot(), &Request::default()).unwrap();
    let turned = one_fixture(&format!(
        "<GDTFSpec>{PAR_SPEC}</GDTFSpec><GDTFMode>4ch</GDTFMode>\
         <Addresses><Address break=\"0\">3.100</Address></Addresses>"
    ))
    .replace(
        "<Matrix>{1,0,0}{0,1,0}{0,0,1}{0,0,0}</Matrix>",
        &format!(
            "<Matrix>{}</Matrix>",
            matrix(30.0, -20.0, 15.0, [250.0, -750.0, 3200.0])
        ),
    )
    .replace("<FixtureID>1</FixtureID>", "<FixtureID>7</FixtureID>");
    let m = mvr::read(&mvr_of(&turned, &[(PAR_SPEC, "rgbw-par")])).unwrap();
    import(&mut e, &m, &Request::default()).unwrap();
    e
}

/// The names of an archive's files and the text of its scene description.
fn unzip(bytes: &[u8]) -> (BTreeMap<String, Vec<u8>>, String) {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut files = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        files.insert(f.name().to_string(), data);
    }
    let xml = String::from_utf8(files["GeneralSceneDescription.xml"].clone()).unwrap();
    (files, xml)
}

fn sorted(e: &Engine) -> Vec<cmdmx_core::patch::Fixture> {
    let mut f: Vec<_> = e.fixtures().cloned().collect();
    f.sort_by_key(|f| f.number);
    f
}

#[test]
fn shw_49_export_then_import_gives_the_same_patch_and_places() {
    let e = imported_plot();
    let bytes = mvr::export(&e.to_show(meta()), no_kept, None).unwrap();
    let m = mvr::read(&bytes).unwrap();
    assert_eq!(m.fixtures.len(), 5);
    // FixtureID is the number, Addresses `universe.address`, GDTFMode the mode.
    let front2 = m.fixtures.iter().find(|f| f.uuid == FRONT_2).unwrap();
    assert_eq!(front2.fixture_id, Some(102));
    assert_eq!(front2.address, Some((2, 5)));
    assert_eq!(front2.gdtf_mode, "6ch");
    // Every spec it names is in the file.
    assert!(m
        .fixtures
        .iter()
        .all(|f| m.files.contains_key(&f.gdtf_spec)));
    let (_, xml) = unzip(&bytes);
    assert!(
        xml.contains("verMajor=\"1\"") && xml.contains("verMinor=\"6\""),
        "MVR 1.6"
    );
    assert!(xml.contains("name=\"Unplaced\""), "Spot 2 sits in Unplaced");

    let mut back = engine();
    import(&mut back, &m, &Request::default()).unwrap();
    let (a, b) = (sorted(&e), sorted(&back));
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert_eq!(
            (a.number, &a.name, &a.profile, &a.mode, a.universe, a.address, &a.uuid),
            (b.number, &b.name, &b.profile, &b.mode, b.universe, b.address, &b.uuid)
        );
        match (a.place, b.place) {
            (None, None) => {}
            (Some(p), q) => assert_place(q, [p.x, p.y, p.z], [p.rot, p.tilt, p.roll]),
            (None, q) => panic!("{} came back placed at {q:?}", a.name),
        }
    }
    // The generated GDTF gives the show's modes back.
    assert_eq!(
        back.profile(PAR).unwrap().modes,
        e.profile(PAR).unwrap().modes
    );
}

#[test]
fn shw_49_a_kept_gdtf_is_written_as_it_is_and_the_rest_is_made() {
    let e = imported_plot();
    let kept = gdtf_archive("rgbw-par");
    let bytes = mvr::export(
        &e.to_show(meta()),
        |key, copy| (key == PAR && copy == e.profile(PAR).unwrap()).then(|| kept.clone()),
        None,
    )
    .unwrap();
    let m = mvr::read(&bytes).unwrap();
    let spec_of = |uuid: &str| {
        m.fixtures
            .iter()
            .find(|f| f.uuid == uuid)
            .unwrap()
            .gdtf_spec
            .clone()
    };
    assert_eq!(
        m.files[&spec_of(FRONT_1)],
        kept,
        "the kept file, byte for byte"
    );
    let spot = gdtf::import(&m.files[&spec_of(SPOT_1)], "gdtf:spot")
        .unwrap()
        .profile;
    assert_eq!(
        spot.modes,
        e.profile(SPOT).unwrap().modes,
        "made from the show's copy"
    );
    // One file per profile.
    assert_eq!(m.files.len(), 2);
}

#[test]
fn shw_49_a_qlcplus_profiles_generated_gdtf_imports_back() {
    let qxf =
        std::fs::read_to_string(fixtures_dir().join("qlcplus/Showtec-LED-Par-56.qxf")).unwrap();
    let profile = cmdmx_core::library::qlcplus::import(&qxf, "qlcplus")
        .unwrap()
        .profile;
    let key = format!("{}/{}", profile.manufacturer, profile.model);
    let mut e = engine();
    e.add_profile(&key, profile.clone()).unwrap();
    e.patch_add(&PatchAdd {
        profile: key.clone(),
        mode: None,
        count: 2,
        universe: 1,
        address: Some(10),
        number: Some(1),
    })
    .unwrap();
    e.give_uuids(&mut {
        let mut n = 0;
        move || {
            n += 1;
            format!("00000000-0000-4000-8000-{n:012}")
        }
    });
    let m = mvr::read(&mvr::export(&e.to_show(meta()), no_kept, None).unwrap()).unwrap();
    assert_eq!(m.fixtures.len(), 2);
    assert!(m.fixtures.iter().all(|f| f.place.is_none()), "unplaced");
    let spec = &m.fixtures[0].gdtf_spec;
    let back = gdtf::import(&m.files[spec], "gdtf:back").unwrap().profile;
    assert_eq!(back.modes, e.profile(&key).unwrap().modes);
}

/// A stage file as CMDMXVIZ or another program writes one: a layer with a truss and a model.
fn stage_xml(fixtures: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="CMDMXVIZ" providerVersion="1">
  <Scene>
    <AUXData><Class name="Rigging" uuid="11111111-0000-4000-8000-0000000000C1"/></AUXData>
    <Layers>
      <Layer name="Stage" uuid="11111111-0000-4000-8000-0000000000A1">
        <ChildList>
          <Truss name="Truss &amp; front" uuid="11111111-0000-4000-8000-000000000001">
            <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{0,-3000,4500}}</Matrix>
            <Geometries><Geometry3D fileName="models/truss.glb"/></Geometries>
          </Truss>
          {fixtures}
        </ChildList>
      </Layer>
    </Layers>
  </Scene>
</GeneralSceneDescription>"#
    )
}

#[test]
fn shw_49_the_stage_layers_and_resources_are_copied_without_their_fixtures() {
    let e = imported_plot();
    let foreign = r#"<Fixture name="Stray" uuid="99999999-0000-4000-8000-000000000009">
            <GDTFSpec>Other@Lamp.gdtf</GDTFSpec><GDTFMode>1ch</GDTFMode>
            <Addresses><Address break="0">9.1</Address></Addresses><FixtureID>900</FixtureID>
          </Fixture>"#;
    let model = b"glTF-binary-model".to_vec();
    let stage = zip_of(&[
        (
            "GeneralSceneDescription.xml",
            stage_xml(foreign).into_bytes(),
        ),
        ("models/truss.glb", model.clone()),
    ]);
    let bytes = mvr::export(&e.to_show(meta()), no_kept, Some(&stage)).unwrap();
    let (files, xml) = unzip(&bytes);
    assert_eq!(files["models/truss.glb"], model, "the resource as it is");
    assert!(xml.contains("<Layer name=\"Stage\""), "{xml}");
    assert!(xml.contains("Truss &amp; front"), "{xml}");
    assert!(xml.contains("models/truss.glb"));
    assert!(xml.contains("name=\"Rigging\""), "the stage's classes");
    assert!(
        !xml.contains("Stray"),
        "the stage's own fixtures are left out"
    );
    assert_eq!(mvr::read(&bytes).unwrap().fixtures.len(), 5);
}

#[test]
fn shw_49_an_imported_plot_exports_each_fixture_once() {
    // PAT-53 made the plot the stage file: its fixtures are in the stage and in the patch.
    let stage = mvr_of(&plot_xml(), &[(PAR_SPEC, "rgbw-par"), (SPOT_SPEC, "spot")]);
    let mut e = engine();
    import(&mut e, &mvr::read(&stage).unwrap(), &Request::default()).unwrap();
    let bytes = mvr::export(&e.to_show(meta()), no_kept, Some(&stage)).unwrap();
    let m = mvr::read(&bytes).unwrap();
    let uuids: BTreeSet<_> = m.fixtures.iter().map(|f| f.uuid.clone()).collect();
    assert_eq!(m.fixtures.len(), 4);
    assert_eq!(uuids.len(), 4);
    let (_, xml) = unzip(&bytes);
    assert!(
        xml.contains("name=\"Lighting\""),
        "the plot's layer stays, empty"
    );
}

#[test]
fn shw_49_a_stage_file_that_is_not_an_mvr_is_refused() {
    let e = imported_plot();
    let err = mvr::export(&e.to_show(meta()), no_kept, Some(b"not a zip")).unwrap_err();
    assert!(err.to_string().to_lowercase().contains("stage"), "{err}");
}
