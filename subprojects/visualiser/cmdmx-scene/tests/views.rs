//! Split views: one, two or four views, each its own type, and which view takes the pointer.
//! `specs/modules/visualiser.md` VIS-67..69 (V3f). The window only draws these.
//! Plan coordinates: x to the audience's right, y from the stage front edge to the back, z up, metres.
//! Window rectangles are logical pixels, x to the right, y down.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use cmdmx_scene::{
    plane_point, Action, Deck, Drag, Item, Rect, ViewLayout, ViewType, Views, HEIGHT_STEP, SIDEBAR,
    VIEW_TYPES,
};

const EPS: f32 = 1e-4;

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < EPS)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The space between a 48 px sidebar and a 300 px inspector in a 1440 × 900 window.
fn area() -> Rect {
    Rect {
        x: 48.0,
        y: 0.0,
        w: 1092.0,
        h: 900.0,
    }
}

fn types(v: &Views) -> Vec<ViewType> {
    v.types().to_vec()
}

// ---- VIS-67: one, two or four views -----------------------------------------------------------

#[test]
fn vis_67_a_new_window_has_one_perspective_view() {
    let v = Views::default();
    assert_eq!(v.layout(), ViewLayout::One);
    assert_eq!(types(&v), [ViewType::Perspective]);
    assert_eq!(v.current(), 0);
    assert_eq!(v.solo(), None);
    assert_eq!(
        v.rects(area()),
        vec![(0, area())],
        "one view fills the space"
    );
}

#[test]
fn vis_67_the_defaults_are_3ds_maxs() {
    use ViewType::*;
    assert_eq!(ViewLayout::One.defaults(), [Perspective]);
    assert_eq!(ViewLayout::Two.defaults(), [Perspective, Front]);
    assert_eq!(ViewLayout::Four.defaults(), [Top, Front, Left, Perspective]);
    for l in [ViewLayout::One, ViewLayout::Two, ViewLayout::Four] {
        assert_eq!(l.defaults().len(), l.count());
    }
}

#[test]
fn vis_67_two_views_side_by_side_with_a_line_between() {
    let mut v = Views::default();
    v.set_layout(ViewLayout::Two);
    let r = v.rects(area());
    assert_eq!(r.len(), 2);
    let ((0, a), (1, b)) = (r[0], r[1]) else {
        panic!("slots 0 and 1 in order: {r:?}")
    };
    assert_eq!((a.x, a.y, a.h), (48.0, 0.0, 900.0), "left: {a:?}");
    assert_eq!((b.y, b.h), (0.0, 900.0), "right: {b:?}");
    assert_eq!(b.x, a.x + a.w + 1.0, "a 1 px line between");
    assert_eq!(a.w + 1.0 + b.w, 1092.0, "they fill the space");
    assert!((a.w - b.w).abs() <= 1.0, "equal halves: {a:?} {b:?}");
    assert_eq!(a.w, a.w.round(), "whole pixels");
}

#[test]
fn vis_67_four_views_in_a_square() {
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    let r = v.rects(area());
    let slots: Vec<usize> = r.iter().map(|(s, _)| *s).collect();
    assert_eq!(slots, [0, 1, 2, 3]);
    let [tl, tr, bl, br] = [r[0].1, r[1].1, r[2].1, r[3].1];
    // 0 top left, 1 top right, 2 bottom left, 3 bottom right.
    assert_eq!((tl.x, tl.y), (48.0, 0.0));
    assert_eq!(tr.x, tl.x + tl.w + 1.0);
    assert_eq!(tr.y, tl.y);
    assert_eq!(bl.x, tl.x);
    assert_eq!(bl.y, tl.y + tl.h + 1.0, "a 1 px line between the rows");
    assert_eq!((br.x, br.y), (tr.x, bl.y));
    assert_eq!(tl.w + 1.0 + tr.w, 1092.0);
    assert_eq!(tl.h + 1.0 + bl.h, 900.0);
    assert_eq!((bl.w, br.w, br.h), (tl.w, tr.w, bl.h));
    assert!((tl.h - bl.h).abs() <= 1.0);
}

#[test]
fn vis_67_a_layout_keeps_the_views_it_had_and_adds_the_rest() {
    use ViewType::*;
    let mut v = Views::default();
    // One Perspective to two: it stays on the left with its camera, Front is new.
    let kept = v.set_layout(ViewLayout::Two);
    assert_eq!(types(&v), [Perspective, Front]);
    assert_eq!(
        kept,
        [Some(0), None],
        "new slot k came from old slot kept[k]"
    );
    // Two to four: Perspective goes bottom right, Front stays Front.
    let kept = v.set_layout(ViewLayout::Four);
    assert_eq!(types(&v), [Top, Front, Left, Perspective]);
    assert_eq!(kept, [None, Some(1), None, Some(0)]);
    assert_eq!(v.current(), 3, "the current view goes with its view");
}

#[test]
fn vis_67_a_changed_view_is_kept_too() {
    use ViewType::*;
    let mut v = Views::default();
    v.set_type(0, Top);
    let kept = v.set_layout(ViewLayout::Two);
    assert_eq!(
        types(&v),
        [Top, Front],
        "Top takes the first free place, not Perspective's default"
    );
    assert_eq!(kept, [Some(0), None]);
    v.set_type(1, Back);
    v.set_layout(ViewLayout::Four);
    assert_eq!(types(&v), [Top, Back, Left, Perspective]);
}

#[test]
fn vis_67_fewer_views_keep_the_current_one_first() {
    use ViewType::*;
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.click(1); // Front
    let kept = v.set_layout(ViewLayout::One);
    assert_eq!(types(&v), [Front], "the current view stays");
    assert_eq!(kept, [Some(1)]);
    assert_eq!(v.current(), 0);
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.click(0); // Top
    let kept = v.set_layout(ViewLayout::Two);
    assert_eq!(
        types(&v),
        [Top, Front],
        "Top first, then the next one in order that fits"
    );
    assert_eq!(kept, [Some(0), Some(1)]);
}

#[test]
fn vis_67_a_double_click_on_a_heading_makes_it_the_only_view_and_again_returns() {
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.double_click(2);
    assert_eq!(v.solo(), Some(2));
    assert_eq!(v.current(), 2, "the double-clicked view is current");
    assert_eq!(
        v.rects(area()),
        vec![(2, area())],
        "it alone fills the space"
    );
    assert_eq!(v.layout(), ViewLayout::Four, "the layout stays");
    v.double_click(2);
    assert_eq!(v.solo(), None);
    assert_eq!(v.rects(area()).len(), 4, "back to the four");
}

#[test]
fn vis_67_a_layout_from_the_sidebar_ends_the_only_view() {
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.double_click(3);
    v.set_layout(ViewLayout::Four);
    assert_eq!(v.solo(), None);
    assert_eq!(v.rects(area()).len(), 4);
}

#[test]
fn vis_67_the_sidebar_has_the_three_layouts() {
    for l in [ViewLayout::One, ViewLayout::Two, ViewLayout::Four] {
        let e: Vec<_> = SIDEBAR
            .iter()
            .filter(|e| e.action == Action::Layout(l))
            .collect();
        assert_eq!(e.len(), 1, "{l:?} has one entry");
    }
    let group = |a: Action| SIDEBAR.iter().find(|e| e.action == a).unwrap().group;
    assert!(group(Action::AddList) < group(Action::Layout(ViewLayout::One)));
    assert_eq!(
        group(Action::Layout(ViewLayout::One)),
        group(Action::Layout(ViewLayout::Four))
    );
    assert!(group(Action::Layout(ViewLayout::Four)) < group(Action::Numbers));
}

// ---- VIS-68: each view its own type ----------------------------------------------------------

#[test]
fn vis_68_the_six_types_and_their_headings() {
    use ViewType::*;
    assert_eq!(VIEW_TYPES, [Perspective, Top, Front, Back, Left, Right]);
    let names: Vec<&str> = VIEW_TYPES.iter().map(|t| t.name()).collect();
    assert_eq!(
        names,
        ["Perspective", "Top", "Front", "Back", "Left", "Right"]
    );
    assert_eq!(Perspective.heading(), "Perspective ▾");
    assert_eq!(Left.heading(), "Left ▾");
    assert!(!Perspective.ortho());
    assert!(VIEW_TYPES[1..].iter().all(|t| t.ortho()));
}

#[test]
fn vis_68_a_choice_changes_that_view_only_and_a_type_may_show_twice() {
    use ViewType::*;
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.set_type(0, Front);
    assert_eq!(types(&v), [Front, Front, Left, Perspective]);
    v.set_type(9, Back);
    assert_eq!(
        types(&v),
        [Front, Front, Left, Perspective],
        "no view 9: nothing"
    );
}

#[test]
fn vis_68_each_orthographic_type_looks_along_its_plan_axis() {
    use ViewType::*;
    assert_eq!(Perspective.look(), None);
    let up = [0.0, 0.0, 1.0];
    // (type, the direction it looks in, its up): Front from the audience, as VIS-12.
    for (t, dir, u) in [
        (Front, [0.0, 1.0, 0.0], up),
        (Back, [0.0, -1.0, 0.0], up),
        (Left, [1.0, 0.0, 0.0], up),
        (Right, [-1.0, 0.0, 0.0], up),
        (Top, [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ] {
        let (d, w) = t.look().unwrap();
        assert!(close(d, dir), "{t:?} looks along {d:?}, want {dir:?}");
        assert!(close(w, u), "{t:?} has up {w:?}, want {u:?}");
    }
}

#[test]
fn vis_68_the_grid_lies_on_the_views_plane_through_the_origin_one_metre_apart() {
    assert!(ViewType::Perspective.grid(5.0).is_empty(), "no grid");
    for t in &VIEW_TYPES[1..] {
        let (dir, _) = t.look().unwrap();
        let lines = t.grid(5.0);
        assert_eq!(lines.len(), 22, "{t:?}: 11 lines each way, -5 … 5 m");
        for (a, b) in &lines {
            assert!(
                dot(*a, dir).abs() < EPS && dot(*b, dir).abs() < EPS,
                "{t:?}: {a:?}–{b:?} off the plane through the origin"
            );
            for p in [a, b] {
                assert!(
                    p.iter().all(|c| (c - c.round()).abs() < EPS),
                    "whole metres: {p:?}"
                );
            }
        }
    }
}

#[test]
fn vis_68_an_orthographic_view_shows_the_deck_whole() {
    for deck in [
        Deck::default(),
        Deck::from_flags(Some("10x5"), Some("0.6")).unwrap(),
    ] {
        for t in &VIEW_TYPES[1..] {
            for aspect in [546.0 / 449.0, 1092.0 / 900.0, 0.5] {
                let f = t.frame(&deck, &[], aspect).unwrap();
                let (dir, up) = t.look().unwrap();
                // Screen right: the look direction × up.
                let right = [
                    dir[1] * up[2] - dir[2] * up[1],
                    dir[2] * up[0] - dir[0] * up[2],
                    dir[0] * up[1] - dir[1] * up[0],
                ];
                let (w, d, h) = (deck.width / 2.0, deck.depth, deck.height);
                for x in [-w, w] {
                    for y in [0.0, d] {
                        for z in [-h, 0.0] {
                            let rel = [x - f.centre[0], y - f.centre[1], z - f.centre[2]];
                            let (sx, sy) = (dot(rel, right), dot(rel, up));
                            assert!(
                                sy.abs() <= f.height / 2.0 && sx.abs() <= f.height * aspect / 2.0,
                                "{t:?} at {aspect}: corner {:?} out of {f:?}",
                                [x, y, z]
                            );
                        }
                    }
                }
                assert!(
                    f.height < 3.0 * deck.width.max(deck.depth),
                    "{t:?}: the deck is not lost in the view: {f:?}"
                );
            }
        }
    }
    assert!(ViewType::Perspective
        .frame(&Deck::default(), &[], 1.0)
        .is_none());
}

#[test]
fn vis_68_the_frame_takes_the_rig_above_the_deck_too() {
    let deck = Deck::default();
    let lamp = [3.5, 2.0, 4.5];
    let f = ViewType::Front.frame(&deck, &[lamp], 1.2).unwrap();
    assert!(
        (lamp[2] - f.centre[2]).abs() <= f.height / 2.0,
        "a lamp 4.5 m up is in the Front view: {f:?}"
    );
}

// ---- VIS-69: working in a view ---------------------------------------------------------------

#[test]
fn vis_69_the_view_under_a_point() {
    let mut v = Views::default();
    assert_eq!(v.at(area(), [600.0, 450.0]), Some(0));
    assert_eq!(v.at(area(), [20.0, 450.0]), None, "the sidebar");
    assert_eq!(v.at(area(), [1300.0, 450.0]), None, "the inspector");
    v.set_layout(ViewLayout::Four);
    let r = v.rects(area());
    let mid = |s: usize| {
        let q = r[s].1;
        [q.x + q.w / 2.0, q.y + q.h / 2.0]
    };
    for s in 0..4 {
        assert_eq!(v.at(area(), mid(s)), Some(s), "the middle of view {s}");
    }
    let line = r[0].1.x + r[0].1.w + 0.5;
    assert_eq!(
        v.at(area(), [line, 100.0]),
        None,
        "the line between the views"
    );
    v.double_click(1);
    assert_eq!(
        v.at(area(), mid(0)),
        Some(1),
        "the only view takes all of it"
    );
}

#[test]
fn vis_69_a_label_shows_only_when_all_of_it_fits_in_its_view() {
    // FIX-90: only the anchor was tested, so a label ran over the sidebar or into the next view.
    // `holds(left, top, width, height)`, logical pixels, y down.
    let r = Rect {
        x: 100.0,
        y: 0.0,
        w: 400.0,
        h: 300.0,
    };
    assert!(r.holds(110.0, 10.0, 50.0, 17.0), "inside");
    assert!(r.holds(100.0, 0.0, 400.0, 300.0), "the view exactly");
    assert!(
        !r.holds(480.0, 10.0, 50.0, 17.0),
        "runs past the right edge"
    );
    assert!(!r.holds(90.0, 10.0, 50.0, 17.0), "starts over the sidebar");
    assert!(!r.holds(110.0, 290.0, 50.0, 17.0), "runs past the bottom");
    assert!(!r.holds(110.0, -5.0, 50.0, 17.0), "starts above the top");
}

#[test]
fn vis_65_the_caption_ends_at_its_point_and_must_fit_to_the_left() {
    // FIX-90: the caption is right-aligned on its point, so its box lies left of it.
    let r = Rect {
        x: 100.0,
        y: 0.0,
        w: 400.0,
        h: 300.0,
    };
    let caption = |end: f32| r.holds(end - 140.0, 50.0, 140.0, 17.0);
    assert!(caption(300.0));
    assert!(!caption(200.0), "its start would lie over the sidebar");
}

#[test]
fn vis_69_the_last_view_clicked_is_the_current_one() {
    let mut v = Views::default();
    v.set_layout(ViewLayout::Four);
    v.click(2);
    assert_eq!(v.current(), 2);
    v.click(7);
    assert_eq!(v.current(), 2, "no view 7: the current one stays");
}

#[test]
fn vis_69_a_drag_moves_in_the_views_plane() {
    use ViewType::*;
    assert_eq!(Perspective.drag_axes(), None, "as VIS-38");
    assert_eq!(Top.drag_axes(), Some([true, true, false]));
    assert_eq!(Front.drag_axes(), Some([true, false, true]));
    assert_eq!(Back.drag_axes(), Some([true, false, true]));
    assert_eq!(Left.drag_axes(), Some([false, true, true]));
    assert_eq!(Right.drag_axes(), Some([false, true, true]));
}

#[test]
fn vis_69_a_plane_drag_moves_only_its_axes_on_the_steps() {
    let anchor = [1.0, 2.0, 4.0];
    let raw = [0.234, 0.567, 0.333];
    // Front: sideways on the grid, height on VIS-51's step.
    let mut d = Drag::on(vec![Item::Fixture(1)], anchor, [true, false, true]);
    let m = d.to(raw, Some(0.1));
    assert!((m[0] - 0.2).abs() < EPS, "x on the 0.1 m grid: {m:?}");
    assert_eq!(m[1], 0.0, "depth stays");
    let z = anchor[2] + m[2];
    assert!(
        ((z / HEIGHT_STEP) - (z / HEIGHT_STEP).round()).abs() < 1e-3,
        "height on the step: {m:?}"
    );
    // ⌘: free.
    let mut d = Drag::on(vec![Item::Fixture(1)], anchor, [false, true, true]);
    let m = d.to(raw, None);
    assert!(
        close(m, [0.0, 0.567, 0.333]),
        "Left: depth and height: {m:?}"
    );
}

#[test]
fn vis_69_an_orthographic_ray_meets_the_drag_plane_through_the_item() {
    let anchor = [1.0, 2.0, 4.0];
    // Front: a ray along +y from the audience at (3, -50, 5) meets the plane y = 2 at (3, 2, 5).
    let (dir, _) = ViewType::Front.look().unwrap();
    let p = plane_point([3.0, -50.0, 5.0], dir, anchor, dir).unwrap();
    assert!(close(p, [3.0, 2.0, 5.0]), "{p:?}");
    // Left: along +x.
    let (dir, _) = ViewType::Left.look().unwrap();
    let p = plane_point([-50.0, 0.5, 3.0], dir, anchor, dir).unwrap();
    assert!(close(p, [1.0, 0.5, 3.0]), "{p:?}");
    // A ray along the plane never meets it; one pointing away neither.
    assert!(plane_point([0.0; 3], [1.0, 0.0, 0.0], anchor, [0.0, 1.0, 0.0]).is_none());
    assert!(plane_point([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], anchor, [0.0, 1.0, 0.0]).is_none());
}
