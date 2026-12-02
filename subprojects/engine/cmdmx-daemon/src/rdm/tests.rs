//! OUT-44, OUT-45: the RDM worker against the simulated node on 127.0.0.1 (OUT-43: no real DMX).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use cmdmx_core::engine::{Engine, Settings};
use cmdmx_core::output::NodeId;
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::profile::Profile;
use cmdmx_core::UniverseId;
use cmdmx_protocols::rdm::Uid;

use super::sim::{SimDevice, SimNode};
use super::{message, Device, Done, Rdm, Set, Target};

const SPOT: Uid = Uid::new(0x4150, 0x0000_002A);
const WASH: Uid = Uid::new(0x4150, 0x0000_002B);
const PAR: Uid = Uid::new(0x0001, 0x0000_0007);

fn spot() -> SimDevice {
    let mut d = SimDevice::new(SPOT, "Acme", "Spot 300", 17, &[16, 12, 8]);
    d.personality = 2;
    d
}

/// Labels as devices send them: padded with spaces and NULs.
fn wash() -> SimDevice {
    SimDevice::new(WASH, "Acme  ", "Wash 7\0\0", 101, &[6])
}

fn worker(timeout_ms: u64) -> Rdm {
    Rdm::spawn(
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
        Duration::from_millis(timeout_ms),
        Default::default(),
    )
    .unwrap()
}

fn target(node: NodeId, universe: UniverseId, sim: &SimNode) -> Target {
    Target {
        node,
        universe,
        port_address: sim.port_address,
        addr: sim.addr,
    }
}

fn wait(rdm: &Rdm) -> Done {
    rdm.done.recv_timeout(Duration::from_secs(10)).unwrap()
}

fn discover(rdm: &Rdm, targets: Vec<Target>, node: Option<NodeId>) {
    let (reply, _answers) = sync_channel(4);
    rdm.discover(targets, node, reply);
    match wait(rdm) {
        Done::Discovered { .. } => {}
        other => panic!("expected Discovered, got {other:?}"),
    }
}

fn devices(rdm: &Rdm) -> Vec<Device> {
    rdm.devices.read().unwrap().clone()
}

fn find(rdm: &Rdm, uid: Uid) -> Device {
    devices(rdm).into_iter().find(|d| d.uid == uid).unwrap()
}

#[test]
fn out_44_discover_lists_every_device_with_labels_footprint_and_personality() {
    let node = SimNode::spawn(0, 0, vec![spot(), wash()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &node)], None);
    assert_eq!(devices(&rdm).len(), 2);
    let s = find(&rdm, SPOT);
    assert_eq!((s.node, s.universe), (1, 1));
    assert_eq!(
        (s.manufacturer.as_str(), s.model.as_str()),
        ("Acme", "Spot 300")
    );
    assert_eq!(s.address, Some(17));
    assert_eq!(s.footprint, Some(12), "the current personality's footprint");
    assert_eq!((s.personality, s.personalities), (Some(2), Some(3)));
    assert!(!s.identify);
    let w = find(&rdm, WASH);
    assert_eq!(
        (w.manufacturer.as_str(), w.model.as_str()),
        ("Acme", "Wash 7")
    );
    assert_eq!((w.address, w.footprint), (Some(101), Some(6)));
    let seen = node.seen();
    assert_eq!(
        &seen[..2],
        &[0x8200, 0x8000],
        "ArtTodControl flush, then ArtTodRequest"
    );
}

#[test]
fn out_44_discover_does_not_block_the_caller() {
    let silent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = match silent.local_addr().unwrap() {
        std::net::SocketAddr::V4(a) => a,
        other => panic!("{other}"),
    };
    let rdm = worker(2000);
    let (reply, _answers) = sync_channel(4);
    let started = Instant::now();
    rdm.discover(
        vec![Target {
            node: 1,
            universe: 1,
            port_address: 0,
            addr,
        }],
        None,
        reply,
    );
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "the tick only hands the request over"
    );
    assert!(matches!(wait(&rdm), Done::Discovered { .. }));
    assert!(devices(&rdm).is_empty());
    assert!(
        started.elapsed() >= Duration::from_millis(1900),
        "waited the 2 s"
    );
}

#[test]
fn out_44_a_silent_device_is_listed_with_what_is_known() {
    let mut mute = spot();
    mute.answers = false;
    let node = SimNode::spawn(0, 0, vec![mute]);
    let rdm = worker(400);
    let started = Instant::now();
    discover(&rdm, vec![target(1, 1, &node)], None);
    // One timeout for DEVICE_INFO; the labels are not asked of a device that is not there.
    assert!(
        started.elapsed() < Duration::from_millis(1100),
        "{:?}",
        started.elapsed()
    );
    let s = find(&rdm, SPOT);
    assert_eq!((s.node, s.universe), (1, 1));
    assert_eq!((s.manufacturer.as_str(), s.model.as_str()), ("", ""));
    assert_eq!((s.address, s.footprint), (None, None));
    assert_eq!((s.personality, s.personalities), (None, None));
}

#[test]
fn out_44_discovering_one_node_keeps_the_others_devices() {
    let one = SimNode::spawn(0, 0, vec![spot()]);
    let two = SimNode::spawn(0, 1, vec![wash()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &one), target(2, 2, &two)], None);
    assert_eq!(devices(&rdm).len(), 2);
    assert_eq!(find(&rdm, WASH).node, 2);
    assert_eq!(find(&rdm, WASH).universe, 2);
    discover(&rdm, vec![target(2, 2, &two)], Some(2));
    assert_eq!(devices(&rdm).len(), 2, "node 1's spot stays listed");
    // A full discover replaces the list: a device that left is gone.
    drop(two);
    discover(&rdm, vec![target(1, 1, &one)], None);
    assert_eq!(devices(&rdm).len(), 1);
    assert_eq!(devices(&rdm)[0].uid, SPOT);
}

#[test]
fn out_44_garbage_on_the_socket_is_ignored() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(2000);
    let noise = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut short_tod = cmdmx_protocols::rdm::art_tod_data(0, 1, 0, &[PAR]).unwrap();
    short_tod.truncate(30);
    for junk in [b"hello".to_vec(), b"Art-Net\0\x00\x83".to_vec(), short_tod] {
        noise.send_to(&junk, rdm.local_addr()).unwrap();
    }
    discover(&rdm, vec![target(1, 1, &node)], None);
    assert_eq!(devices(&rdm).len(), 1, "the half ToD's PAR is not listed");
    assert!(rdm.done.try_recv().is_err(), "no warning per bad packet");
}

#[test]
fn out_45_an_address_ack_updates_the_list_and_the_device() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &node)], None);
    rdm.set(SPOT, Set::Address(201));
    assert!(matches!(wait(&rdm), Done::Changed));
    assert_eq!(find(&rdm, SPOT).address, Some(201));
    assert_eq!(node.devices()[0].address, 201);
}

#[test]
fn out_45_a_personality_ack_reads_the_new_footprint() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &node)], None);
    rdm.set(SPOT, Set::Personality(3));
    assert!(matches!(wait(&rdm), Done::Changed));
    let s = find(&rdm, SPOT);
    assert_eq!((s.personality, s.footprint), (Some(3), Some(8)));
    assert_eq!(node.devices()[0].personality, 3);
}

#[test]
fn out_45_identify_on_and_off() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &node)], None);
    rdm.set(SPOT, Set::Identify(true));
    assert!(matches!(wait(&rdm), Done::Changed));
    assert!(find(&rdm, SPOT).identify);
    assert!(node.devices()[0].identify);
    rdm.set(SPOT, Set::Identify(false));
    assert!(matches!(wait(&rdm), Done::Changed));
    assert!(!find(&rdm, SPOT).identify);
}

#[test]
fn out_45_a_nack_is_a_warning_naming_the_device() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(2000);
    discover(&rdm, vec![target(1, 1, &node)], None);
    rdm.set(SPOT, Set::Personality(9));
    match wait(&rdm) {
        Done::Warning(w) => {
            assert!(w.contains("Spot 300"), "{w}");
            assert!(w.contains("4150:0000002A"), "{w}");
            assert!(w.contains("refused"), "{w}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(find(&rdm, SPOT).personality, Some(2), "unchanged");
}

#[test]
fn out_45_no_answer_is_a_warning_naming_the_device() {
    let node = SimNode::spawn(0, 0, vec![spot()]);
    let rdm = worker(300);
    discover(&rdm, vec![target(1, 1, &node)], None);
    node.set_answers(SPOT, false);
    rdm.set(SPOT, Set::Identify(true));
    match wait(&rdm) {
        Done::Warning(w) => {
            assert!(w.contains("Spot 300"), "{w}");
            assert!(w.contains("4150:0000002A"), "{w}");
            assert!(w.contains("did not answer"), "{w}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!find(&rdm, SPOT).identify);
}

#[test]
fn out_45_an_unknown_uid_is_a_warning() {
    let rdm = worker(300);
    rdm.set(PAR, Set::Identify(true));
    match wait(&rdm) {
        Done::Warning(w) => assert!(w.contains("0001:00000007"), "{w}"),
        other => panic!("{other:?}"),
    }
}

/// The answer to the asker (OUT-44's example): every field, `patched` the fixture number at the
/// device's universe and address, else null; a parked fixture does not count.
#[test]
fn out_44_the_rdm_message_carries_the_wire_fields() {
    let mut engine = Engine::new(Settings::default());
    let twelve = r#"{"manufacturer":"Acme","model":"Spot 300","source":"channel-list","modes":[{"name":"12ch","footprint":12,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]}]}"#;
    engine
        .add_profile("Acme/Spot 300", Profile::from_json(twelve).unwrap())
        .unwrap();
    engine
        .patch_add(&PatchAdd {
            profile: "Acme/Spot 300".into(),
            mode: None,
            count: 1,
            universe: 1,
            address: Some(17),
            number: Some(201),
        })
        .unwrap();
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 6454);
    let seen = Device {
        uid: SPOT,
        node: 1,
        universe: 1,
        port_address: 0,
        from: addr,
        manufacturer: "Acme".into(),
        model: "Spot 300".into(),
        address: Some(17),
        footprint: Some(12),
        personality: Some(2),
        personalities: Some(3),
        identify: false,
    };
    let mute = Device {
        uid: WASH,
        manufacturer: String::new(),
        model: String::new(),
        address: None,
        footprint: None,
        personality: None,
        personalities: None,
        ..seen.clone()
    };
    let v: serde_json::Value = serde_json::from_str(&message(&[seen, mute], &engine)).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"v":1,"type":"rdm","devices":[
            {"uid":"4150:0000002A","node":1,"universe":1,"manufacturer":"Acme","model":"Spot 300",
             "address":17,"footprint":12,"personality":2,"personalities":3,"identify":false,"patched":201},
            {"uid":"4150:0000002B","node":1,"universe":1,"manufacturer":"","model":"",
             "address":null,"footprint":null,"personality":null,"personalities":null,"identify":false,
             "patched":null}
        ]})
    );
}
