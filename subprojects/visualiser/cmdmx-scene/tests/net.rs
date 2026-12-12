//! Art-Net and sACN on their own, with a CMDMX show file for the patch:
//! `specs/modules/visualiser.md` VIS-22 (V2), the scene's part.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use cmdmx_protocols::{artnet, sacn};
use cmdmx_scene::{Deck, Network, Scene};
use serde_json::{json, Value};

/// A CMDMX show of the current schema: 25 fixtures on lines 1 and 2, none placed.
const SHOW: &str = include_str!("../../../../tests/fixtures/shows/church-demo.cmdmx.json");
const CID: [u8; 16] = [7; 16];

fn art(port_address: u16, data: &[u8]) -> Vec<u8> {
    artnet::art_dmx(port_address, 1, 0, data).unwrap()
}

fn e131(universe: u16, priority: u8, data: &[u8]) -> Vec<u8> {
    sacn::data_packet(&CID, "test", priority, 1, universe, data).unwrap()
}

fn line_of(net: &mut Network, packet: &[u8], t: f64) -> Option<(u16, Vec<u8>)> {
    net.take(packet, t).map(|(l, d)| (l, d.to_vec()))
}

#[test]
fn vis_22_art_net_port_address_p_is_line_p_plus_1() {
    let mut net = Network::new(0.0);
    let (line, data) = line_of(&mut net, &art(0, &[255, 0, 7]), 0.1).unwrap();
    assert_eq!(line, 1);
    assert_eq!(&data[..3], &[255, 0, 7]);
    assert_eq!(line_of(&mut net, &art(1, &[1; 512]), 0.1).unwrap().0, 2);
    assert_eq!(
        line_of(&mut net, &art(0x7FFF, &[1; 2]), 0.1).unwrap().0,
        32768
    );
}

#[test]
fn vis_22_sacn_universe_n_is_line_n() {
    let mut net = Network::new(0.0);
    let (line, data) = line_of(&mut net, &e131(2, 100, &[9; 512]), 0.1).unwrap();
    assert_eq!(line, 2);
    assert_eq!(data, vec![9; 512], "without the start code");
    assert_eq!(
        line_of(&mut net, &e131(1, 100, &[1; 24]), 0.1).unwrap().0,
        1
    );
}

#[test]
fn vis_22_what_is_not_dmx_is_ignored() {
    let mut net = Network::new(0.0);
    let mut poll = art(0, &[0; 2]);
    poll[8..10].copy_from_slice(&0x2000u16.to_le_bytes()); // ArtPoll
    let full = art(0, &[1; 512]);
    let mut alt_start = e131(1, 100, &[1; 512]);
    alt_start[125] = 0xDD; // a start code other than 0: not dimmer data
    for (what, p) in [
        ("empty", Vec::new()),
        ("noise", vec![0x42; 600]),
        ("ArtPoll", poll),
        ("a cut ArtDmx", full[..100].to_vec()),
        ("an sACN alternate start code", alt_start),
        ("a cut sACN packet", e131(1, 100, &[1; 512])[..120].to_vec()),
    ] {
        assert!(net.take(&p, 0.1).is_none(), "{what} was taken");
    }
}

#[test]
fn vis_22_the_highest_sacn_priority_wins_and_the_latest_frame_of_a_line() {
    let mut net = Network::new(0.0);
    assert!(net.take(&e131(1, 100, &[1; 512]), 0.0).is_some());
    assert!(
        net.take(&e131(1, 50, &[2; 512]), 1.0).is_none(),
        "a lower priority while the higher one sends"
    );
    assert!(net.take(&e131(2, 50, &[2; 512]), 1.0).is_some(), "per line");
    assert!(
        net.take(&e131(1, 50, &[2; 512]), 3.6).is_some(),
        "the higher one silent for more than 2.5 s"
    );
    assert!(
        net.take(&e131(1, 150, &[3; 512]), 3.7).is_some(),
        "a higher one takes over at once"
    );
    assert!(
        net.take(&art(0, &[4; 512]), 3.8).is_some(),
        "Art-Net beside sACN: the latest frame wins"
    );
}

#[test]
fn vis_22_a_silent_line_is_named() {
    let mut net = Network::new(0.0);
    net.take(&art(0, &[1; 512]), 1.0).unwrap();
    assert_eq!(net.silent([1, 2], 4.0), Vec::<String>::new());
    assert_eq!(net.silent([1, 2], 5.5), vec!["line 2: no data for 5 s"]);
    assert_eq!(
        net.silent([1, 2], 7.0),
        vec!["line 1: no data for 6 s", "line 2: no data for 7 s"]
    );
    net.take(&art(1, &[1; 512]), 7.1).unwrap();
    assert_eq!(net.silent([1, 2], 7.2), vec!["line 1: no data for 6 s"]);
}

fn show_with(edit: impl Fn(&mut Value)) -> String {
    let mut show: Value = serde_json::from_str(SHOW).unwrap();
    edit(&mut show);
    show.to_string()
}

fn fixture(show: &mut Value, id: u64) -> &mut Value {
    (show["patch"]["fixtures"].as_array_mut().unwrap().iter_mut())
        .find(|f| f["id"] == id)
        .unwrap()
}

#[test]
fn vis_22_the_show_file_gives_the_patch_the_places_and_the_profiles() {
    let show: Value = serde_json::from_str(SHOW).unwrap();
    let unparked = (show["patch"]["fixtures"].as_array().unwrap().iter())
        .filter(|f| f["parked"] != true)
        .count();
    let text = show_with(|s| {
        fixture(s, 101)["place"] = json!({"x": 1.0, "y": 2.0, "z": 4.0, "rot": 90.0, "tilt": 45.0});
    });
    let mut scene = Scene::new(Deck::default());
    scene.load_show(&text).unwrap();
    assert_eq!(scene.bodies.len(), unparked);
    let b = scene.body(101).unwrap();
    assert!(b.placed);
    assert_eq!((b.at, b.rot, b.tilt), ([1.0, 2.0, 4.0], 90.0, 45.0));

    // 101 is a `wash` at line 1, address 1: Dimmer, Pan; 401 a virtual-dimmer RGB par at line 2, address 1.
    let mut line = vec![0u8; 512];
    line[0] = 255;
    line[1] = 255;
    assert!(scene.set_line(1, &line));
    let head = scene.body(101).unwrap().head.unwrap();
    assert_eq!(head.i, 1.0);
    assert!(head.pan > 0.0, "panned: {}", head.pan);
    assert!(scene.set_line(2, &[255, 0, 0]));
    assert_eq!(scene.body(401).unwrap().head.unwrap().rgb, [1.0, 0.0, 0.0]);
}

#[test]
fn vis_22_a_show_read_again_keeps_the_lines() {
    let mut scene = Scene::new(Deck::default());
    scene.load_show(SHOW).unwrap();
    scene.set_line(1, &[128]);
    let moved =
        show_with(|s| fixture(s, 101)["place"] = json!({"x": 0.0, "y": 1.0, "z": 5.0, "rot": 0.0}));
    scene.load_show(&moved).unwrap();
    let b = scene.body(101).unwrap();
    assert!(b.placed, "the new place");
    assert!(
        (b.head.unwrap().i - 128.0 / 255.0).abs() < 1e-3,
        "decoded from the frame held"
    );
}

#[test]
fn vis_22_a_bad_show_is_refused_with_a_message_and_changes_nothing() {
    let mut scene = Scene::new(Deck::default());
    scene.load_show(SHOW).unwrap();
    let before = scene.bodies.len();
    for bad in ["not json", r#"{"schema_version": 999}"#, "{}"] {
        let err = scene.load_show(bad).unwrap_err();
        assert!(!err.is_empty(), "{bad}");
        assert_eq!(scene.bodies.len(), before, "{bad} changed the scene");
    }
}

#[test]
fn vis_40_a_show_file_gives_each_fixture_its_name() {
    let mut scene = Scene::new(Deck::default());
    scene
        .load_show(&show_with(|s| fixture(s, 101)["name"] = json!("Front L")))
        .unwrap();
    assert_eq!(scene.body(101).unwrap().name, "Front L");
}
