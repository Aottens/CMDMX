//! FIX-60: the window's font has every sign the window writes (`specs/modules/visualiser.md` VIS-40, VIS-41, VIS-50).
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
