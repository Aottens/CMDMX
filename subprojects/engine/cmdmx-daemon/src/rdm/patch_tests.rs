//! PAT-51: patching by RDM. The plan is made off the tick, from OUT-44's device list and the
//! library: profile by the device's labels (after LIB-18's normalising), mode by its footprint.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;

use cmdmx_core::patch::PatchAdd;
use cmdmx_core::profile::Profile;
use cmdmx_protocols::rdm::Uid;

use super::{plan_patch, Device, RdmAdd};
use crate::library::Library;

const SPOT: Uid = Uid::new(0x4150, 0x0000_002A);
const WASH: Uid = Uid::new(0x4150, 0x0000_002B);

/// Three modes of distinct footprints, and a "Twin" with two modes of the same footprint.
fn library(test: &str) -> Library {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cmdmx-rdm-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut lib, _) = Library::load(None, &dir);
    let mode = |name: &str, footprint: u16| {
        format!(
            r#"{{"name":"{name}","footprint":{footprint},"attributes":[{{"name":"Dimmer","group":"I","kind":"Htp","channel":1}}]}}"#
        )
    };
    let spot = format!(
        r#"{{"manufacturer":"Acme","model":"Spot 300","source":"user","modes":[{},{},{}]}}"#,
        mode("16ch", 16),
        mode("12ch", 12),
        mode("8ch", 8)
    );
    let twin = format!(
        r#"{{"manufacturer":"Acme","model":"Twin","source":"user","modes":[{},{}]}}"#,
        mode("A", 4),
        mode("B", 4)
    );
    for json in [spot, twin] {
        lib.save_profile(&Profile::from_json(&json).unwrap())
            .unwrap();
    }
    lib
}

fn device(uid: Uid, manufacturer: &str, model: &str, address: u16, footprint: u16) -> Device {
    Device {
        uid,
        node: 1,
        universe: 2,
        port_address: 1,
        from: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 6454),
        manufacturer: manufacturer.into(),
        model: model.into(),
        address: Some(address),
        footprint: Some(footprint),
        personality: Some(2),
        personalities: Some(3),
        identify: false,
    }
}

fn add(profile: &str, mode: &str, universe: u16, address: u16) -> PatchAdd {
    PatchAdd {
        profile: profile.into(),
        mode: Some(mode.into()),
        count: 1,
        universe,
        address: Some(address),
        number: None,
    }
}

#[test]
fn pat_51_labels_pick_the_profile_and_the_footprint_the_mode() {
    let lib = library("labels");
    let devices = [
        device(SPOT, "ACME ", "spot 300", 17, 12),
        device(WASH, "Generic", "Dimmer", 101, 2),
    ];
    let plan: Vec<RdmAdd> = plan_patch(&[SPOT, WASH], None, None, &devices, &lib).unwrap();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].add, add("Acme/Spot 300", "12ch", 2, 17));
    assert_eq!(plan[0].profile.as_ref().unwrap().model, "Spot 300");
    assert_eq!(
        plan[1].add,
        add("Generic/Dimmer", "2 channel 16-bit", 2, 101)
    );
}

#[test]
fn pat_51_no_single_match_is_refused_naming_the_device() {
    let lib = library("refused");
    let nobody = device(SPOT, "Nobody", "Thing", 1, 4);
    let e = plan_patch(&[SPOT], None, None, &[nobody], &lib).unwrap_err();
    assert!(e.contains("Nobody Thing (4150:0000002A)"), "{e}");
    // Two modes of the device's footprint.
    let twin = device(SPOT, "Acme", "Twin", 1, 4);
    let e = plan_patch(&[SPOT], None, None, &[twin], &lib).unwrap_err();
    assert!(e.contains("Acme Twin (4150:0000002A)"), "{e}");
    // No mode of the device's footprint.
    let odd = device(SPOT, "Acme", "Spot 300", 1, 5);
    let e = plan_patch(&[SPOT], None, None, &[odd], &lib).unwrap_err();
    assert!(e.contains("Acme Spot 300 (4150:0000002A)"), "{e}");
    // A device that never answered: no labels, no address.
    let mut mute = device(SPOT, "", "", 1, 4);
    (mute.address, mute.footprint) = (None, None);
    let e = plan_patch(&[SPOT], None, None, &[mute], &lib).unwrap_err();
    assert!(e.contains("4150:0000002A"), "{e}");
    // Not in the list at all.
    let e = plan_patch(&[WASH], None, None, &[], &lib).unwrap_err();
    assert!(e.contains("4150:0000002B"), "{e}");
}

#[test]
fn pat_51_a_given_profile_and_mode_win_over_the_labels() {
    let lib = library("given");
    let devices = [
        device(SPOT, "Nobody", "Thing", 17, 12),
        device(WASH, "Nobody", "Else", 30, 8),
    ];
    // Profile and mode for all.
    let plan = plan_patch(
        &[SPOT, WASH],
        Some("Generic/Dimmer"),
        Some("1 channel"),
        &devices,
        &lib,
    )
    .unwrap();
    assert_eq!(plan[0].add, add("Generic/Dimmer", "1 channel", 2, 17));
    assert_eq!(plan[1].add, add("Generic/Dimmer", "1 channel", 2, 30));
    // A profile without a mode: each device's footprint picks its mode.
    let plan = plan_patch(&[SPOT, WASH], Some("Acme/Spot 300"), None, &devices, &lib).unwrap();
    assert_eq!(plan[0].add, add("Acme/Spot 300", "12ch", 2, 17));
    assert_eq!(plan[1].add, add("Acme/Spot 300", "8ch", 2, 30));
    // A profile the library does not have.
    assert!(plan_patch(&[SPOT], Some("Acme/Nothing"), None, &devices, &lib).is_err());
}
