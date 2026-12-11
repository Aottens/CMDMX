//! Beams at rest aim, in plan coordinates: `specs/modules/visualiser.md` VIS-10 and VIS-11.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_scene::{Deck, Kind};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn vis_10_beam_angles_per_kind() {
    assert_eq!(Kind::Mover.beam_angle(), 15.0);
    assert_eq!(Kind::Wash.beam_angle(), 25.0);
    assert_eq!(Kind::Bar.beam_angle(), 10.0, "per cell");
    assert_eq!(Kind::Dimmer.beam_angle(), 30.0);
    assert_eq!(Kind::Other.beam_angle(), 20.0);
}

#[test]
fn vis_11_a_beam_lands_on_the_deck_inside_its_outline_and_on_the_floor_outside() {
    let deck = Deck::default(); // 8 × 6, 0.6 high
    assert_eq!(deck.landing_z(0.0, 3.0), 0.0, "centre of the deck");
    assert_eq!(
        deck.landing_z(4.0, 0.0),
        0.0,
        "the front-right corner is deck"
    );
    assert_eq!(
        deck.landing_z(-4.0, 6.0),
        0.0,
        "the back-left corner is deck"
    );
    assert_eq!(deck.landing_z(4.01, 3.0), -0.6, "right of the deck");
    assert_eq!(deck.landing_z(0.0, -0.5), -0.6, "in front of the deck");
    assert_eq!(deck.landing_z(0.0, 6.5), -0.6, "behind the deck");
}

#[test]
fn vis_11_beam_length_from_the_lens_down_to_where_it_lands() {
    let deck = Deck::default();
    assert!(
        close(deck.beam_length([0.0, 3.0, 5.0]), 5.0),
        "over the deck"
    );
    assert!(
        close(deck.beam_length([0.0, -2.0, 5.0]), 5.6),
        "a front truss, over the floor"
    );
    assert_eq!(
        deck.beam_length([0.0, 7.0, -0.6]),
        0.0,
        "on the floor in the unplaced row"
    );
    assert_eq!(
        deck.beam_length([0.0, 3.0, -0.2]),
        0.0,
        "under the deck: no beam"
    );
}
