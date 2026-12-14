//! FIX-60: the window's font has every sign the window writes (`specs/modules/visualiser.md` VIS-40, VIS-41, VIS-50);
//! VIS-63: the icon font has every sidebar icon; VIS-87: and every icon of Add's list; VIS-89: the hint line.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use cmdmx_scene::{turn_label, Ring, NOT_SHARED};

/// The font `main.rs` puts in place of Bevy's default, whose subset has no "—", "…", "·" or "°".
const FONT: &[u8] = include_bytes!("../fonts/AtkinsonHyperlegible-Bold.ttf");

#[test]
fn vis_40_the_window_font_has_every_sign_the_window_writes() {
    let face = ttf_parser::Face::parse(FONT, 0).expect("a font");
    // VIS-40's not-shared value, VIS-41's button, the status separator, VIS-50's turn label.
    let text = format!(
        "{NOT_SHARED} Import model… a · b {}",
        turn_label(Ring::Tilt, 22.5)
    );
    let missing: String = text
        .chars()
        .filter(|c| face.glyph_index(*c).is_none())
        .collect();
    assert_eq!(missing, "", "signs the font cannot draw");
}

#[test]
fn vis_63_the_icon_font_has_every_sidebar_icon_and_the_window_font_every_tooltip() {
    let icons = ttf_parser::Face::parse(include_bytes!("../fonts/Lucide.ttf"), 0).expect("a font");
    let face = ttf_parser::Face::parse(FONT, 0).expect("a font");
    // VIS-87: Add's list draws with the same fonts.
    for e in cmdmx_scene::SIDEBAR.iter().chain(&cmdmx_scene::ADD_LIST) {
        assert!(
            icons.glyph_index(e.icon).is_some(),
            "{}: no glyph {:?} in Lucide.ttf",
            e.name,
            e.icon
        );
        let tip = e.tooltip();
        let missing: String = tip
            .chars()
            .filter(|c| face.glyph_index(*c).is_none())
            .collect();
        assert_eq!(missing, "", "{tip}: signs the font cannot draw");
    }
    let caption = cmdmx_scene::CAPTION;
    assert!(caption.chars().all(|c| face.glyph_index(c).is_some()));
}

#[test]
fn vis_89_the_window_font_has_every_sign_of_the_hint_line() {
    use cmdmx_scene::{hint, Placing, Spot, Tool, ADDABLE};
    let face = ttf_parser::Face::parse(FONT, 0).expect("a font");
    let spot = Spot {
        at: [0.0; 3],
        on: Some("Deck 2".into()),
        ok: true,
    };
    let mut tools = vec![
        Tool::Orbit,
        Tool::Pan,
        Tool::Zoom,
        Tool::Place(Placing::Model),
    ];
    tools.extend(ADDABLE.map(|k| Tool::Place(Placing::Kind(k))));
    for t in tools {
        for ortho in [false, true] {
            let text = hint(t, ortho, Some(&spot)).expect("a hint");
            let missing: String = text
                .chars()
                .filter(|c| face.glyph_index(*c).is_none())
                .collect();
            assert_eq!(missing, "", "{text}: signs the font cannot draw");
        }
    }
}
