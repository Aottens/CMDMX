//! Split views kept with the stage: the layout and each view's type in the stage file's CMDMXVIZ
//! user data. `specs/modules/visualiser.md` VIS-70 (V3f). A view's camera is not kept.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{Stage, ViewLayout, ViewType, Views};
use std::io::{Cursor, Read, Write};

const XML: &str = "GeneralSceneDescription.xml";

/// The stage file with its scene description changed by `f`.
fn rewrite_xml(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for k in 0..zip.len() {
        let mut file = zip.by_index(k).unwrap();
        let name = file.name().to_string();
        let mut b = Vec::new();
        file.read_to_end(&mut b).unwrap();
        if name == XML {
            b = f(&String::from_utf8(b).unwrap()).into_bytes();
        }
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(name.as_str(), stored).unwrap();
        w.write_all(&b).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// `attr="…"` taken out of the XML.
fn without(x: &str, attr: &str) -> String {
    let key = format!(" {attr}=\"");
    let start = x.find(&key).expect("the file says it");
    let end = start + key.len() + x[start + key.len()..].find('"').unwrap() + 1;
    format!("{}{}", &x[..start], &x[end..])
}

fn round_trip(s: &Stage) -> Stage {
    Stage::from_mvr(&s.to_mvr().unwrap()).unwrap()
}

#[test]
fn vis_70_a_new_stage_has_one_perspective_view() {
    let s = Stage::new();
    let (layout, types) = s.views();
    assert_eq!(
        (layout, types),
        (ViewLayout::One, &[ViewType::Perspective][..])
    );
    let back = round_trip(&s);
    let (layout, types) = back.views();
    assert_eq!(
        (layout, types.to_vec()),
        (ViewLayout::One, vec![ViewType::Perspective])
    );
}

#[test]
fn vis_70_the_layout_and_each_views_type_make_a_round_trip() {
    use ViewType::*;
    for (layout, types) in [
        (ViewLayout::Four, vec![Front, Front, Left, Top]),
        (ViewLayout::Four, vec![Top, Back, Right, Perspective]),
        (ViewLayout::Two, vec![Left, Perspective]),
        (ViewLayout::One, vec![Back]),
    ] {
        let mut s = Stage::new();
        s.set_views(layout, &types);
        let back = round_trip(&s);
        let (l, t) = back.views();
        assert_eq!(
            (l, t.to_vec()),
            (layout, types.clone()),
            "{layout:?} {types:?}"
        );
        assert_eq!(back.house(), s.house(), "the rest of the user data stays");
        assert_eq!(back.haze(), s.haze());
    }
}

#[test]
fn vis_70_views_are_a_view_setting_with_no_undo_step() {
    let mut s = Stage::new();
    s.set_views(ViewLayout::Two, &[ViewType::Perspective, ViewType::Front]);
    assert!(!s.undo(), "no undo step");
    assert_eq!(s.views().0, ViewLayout::Two);
}

#[test]
fn vis_70_a_wrong_count_of_types_changes_nothing() {
    let mut s = Stage::new();
    s.set_views(ViewLayout::Four, &[ViewType::Top]);
    let (l, t) = s.views();
    assert_eq!(
        (l, t.to_vec()),
        (ViewLayout::One, vec![ViewType::Perspective])
    );
}

#[test]
fn vis_70_a_file_without_them_opens_in_one_perspective_view() {
    let mut s = Stage::new();
    s.set_views(ViewLayout::Four, ViewLayout::Four.defaults());
    let bytes = s.to_mvr().unwrap();
    let old = rewrite_xml(&bytes, |x| without(&without(x, "layout"), "views"));
    let opened = Stage::from_mvr(&old).unwrap();
    let (l, t) = opened.views();
    assert_eq!(
        (l, t.to_vec()),
        (ViewLayout::One, vec![ViewType::Perspective])
    );
}

#[test]
fn vis_70_a_file_with_views_it_cannot_read_opens_in_one_perspective_view() {
    let mut s = Stage::new();
    s.set_views(ViewLayout::Two, &[ViewType::Top, ViewType::Front]);
    let bytes = s.to_mvr().unwrap();
    for bad in [
        |x: &str| x.replace("layout=\"two\"", "layout=\"three\""),
        |x: &str| x.replace("views=\"top front\"", "views=\"top sideways\""),
        |x: &str| x.replace("views=\"top front\"", "views=\"top\""),
    ] {
        let file = rewrite_xml(&bytes, bad);
        let st = Stage::from_mvr(&file).expect("the stage still opens");
        let (l, t) = st.views();
        assert_eq!(
            (l, t.to_vec()),
            (ViewLayout::One, vec![ViewType::Perspective])
        );
    }
}

#[test]
fn vis_70_the_window_takes_the_views_a_stage_opens_with() {
    use ViewType::*;
    let v = Views::restore(ViewLayout::Four, &[Front, Front, Left, Top]);
    assert_eq!(v.layout(), ViewLayout::Four);
    assert_eq!(v.types(), [Front, Front, Left, Top]);
    assert_eq!((v.current(), v.solo()), (0, None));
    assert_eq!(
        Views::restore(ViewLayout::Two, &[Top]).types(),
        [Perspective],
        "a wrong count is one Perspective view"
    );
}
