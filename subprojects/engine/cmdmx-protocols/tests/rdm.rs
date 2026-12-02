//! OUT-44, OUT-45: the RDM-over-Art-Net codec (Art-Net 4 ArtTodRequest, ArtTodControl, ArtTodData,
//! ArtRdm; ANSI E1.20 messages). Golden bytes are written out from the two specifications.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::expect_used,
    clippy::panic
)]

use cmdmx_protocols::rdm::{
    self, cc, pid, response, DeviceInfo, Packet, RdmError, RdmMessage, Uid,
};
use cmdmx_protocols::FrameError;

const DEVICE: Uid = Uid::new(0x4150, 0x0000_002A);
const CONSOLE: Uid = Uid::new(0x7FF0, 0x0000_0001);

#[test]
fn out_44_uid_reads_and_writes_as_manufacturer_colon_device() {
    assert_eq!(DEVICE.to_string(), "4150:0000002A");
    assert_eq!("4150:0000002A".parse::<Uid>(), Ok(DEVICE));
    assert_eq!("4150:0000002a".parse::<Uid>(), Ok(DEVICE));
    for bad in [
        "",
        "4150",
        "4150-0000002A",
        "4150:2A:00",
        "XYZW:0000002A",
        "41500:0000002A",
    ] {
        assert!(bad.parse::<Uid>().is_err(), "{bad:?}");
    }
    assert_eq!(DEVICE.to_bytes(), [0x41, 0x50, 0x00, 0x00, 0x00, 0x2A]);
    assert_eq!(Uid::from_bytes(&[0x41, 0x50, 0, 0, 0, 0x2A]), Some(DEVICE));
    assert_eq!(Uid::from_bytes(&[0x41, 0x50, 0]), None);
}

#[test]
fn out_44_tod_control_flush_is_byte_exact() {
    // Port-address 0x0123: Net 1, SubUni 0x23.
    let p = rdm::art_tod_control_flush(0x0123).unwrap();
    assert_eq!(p.len(), 24);
    assert_eq!(&p[0..8], b"Art-Net\0");
    assert_eq!(&p[8..10], &[0x00, 0x82], "OpCode 0x8200 little-endian");
    assert_eq!(&p[10..12], &[0x00, 0x0E], "ProtVer 14");
    assert!(p[12..21].iter().all(|&b| b == 0), "fillers and spares");
    assert_eq!(p[21], 0x01, "Net");
    assert_eq!(p[22], 0x01, "AtcFlush");
    assert_eq!(p[23], 0x23, "Address");
}

#[test]
fn out_44_tod_request_is_byte_exact() {
    let p = rdm::art_tod_request(0x0123).unwrap();
    assert_eq!(p.len(), 24 + 32, "the full 32-entry address array");
    assert_eq!(&p[0..8], b"Art-Net\0");
    assert_eq!(&p[8..10], &[0x00, 0x80], "OpCode 0x8000");
    assert_eq!(&p[10..12], &[0x00, 0x0E]);
    assert!(p[12..21].iter().all(|&b| b == 0));
    assert_eq!(p[21], 0x01, "Net");
    assert_eq!(p[22], 0x00, "TodFull");
    assert_eq!(p[23], 1, "AdCount");
    assert_eq!(p[24], 0x23, "Address[0]");
    assert!(p[25..].iter().all(|&b| b == 0));
}

#[test]
fn out_44_port_address_above_15_bits_is_refused() {
    assert_eq!(
        rdm::art_tod_request(0x8000),
        Err(FrameError::UniverseOutOfRange(0x8000))
    );
    assert_eq!(
        rdm::art_tod_control_flush(0x8000),
        Err(FrameError::UniverseOutOfRange(0x8000))
    );
    let get = RdmMessage::get(DEVICE, CONSOLE, 0, pid::DEVICE_INFO);
    assert_eq!(
        rdm::art_rdm(0x8000, &get),
        Err(FrameError::UniverseOutOfRange(0x8000))
    );
}

#[test]
fn out_44_get_device_info_message_is_byte_exact() {
    let get = RdmMessage::get(DEVICE, CONSOLE, 0, pid::DEVICE_INFO);
    let bytes = get.encode();
    #[rustfmt::skip]
    let golden = [
        0xCC, 0x01, 0x18,                   // start code, sub-start, length 24
        0x41, 0x50, 0x00, 0x00, 0x00, 0x2A, // destination
        0x7F, 0xF0, 0x00, 0x00, 0x00, 0x01, // source
        0x00, 0x01, 0x00,                   // transaction, port 1, message count
        0x00, 0x00,                         // root device
        0x20, 0x00, 0x60, 0x00,             // GET, DEVICE_INFO, no data
        0x03, 0x91,                         // checksum of everything before it
    ];
    assert_eq!(bytes, golden);
    assert_eq!(RdmMessage::decode(&bytes), Ok(get));
}

#[test]
fn out_44_art_rdm_carries_the_message_without_its_start_code() {
    let get = RdmMessage::get(DEVICE, CONSOLE, 7, pid::MANUFACTURER_LABEL);
    let p = rdm::art_rdm(0x0005, &get).unwrap();
    assert_eq!(&p[0..8], b"Art-Net\0");
    assert_eq!(&p[8..10], &[0x00, 0x83], "OpCode 0x8300");
    assert_eq!(&p[10..12], &[0x00, 0x0E]);
    assert_eq!(p[12], 0x01, "RdmVer");
    assert!(p[13..21].iter().all(|&b| b == 0), "filler, spares, fifo");
    assert_eq!(p[21], 0x00, "Net");
    assert_eq!(p[22], 0x00, "ArProcess");
    assert_eq!(p[23], 0x05, "Address");
    assert_eq!(&p[24..], &get.encode()[1..]);
    match rdm::parse(&p) {
        Ok(Packet::Rdm {
            port_address,
            message,
        }) => {
            assert_eq!(port_address, 5);
            assert_eq!(message, get);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn out_44_tod_data_parses_its_uids() {
    let other = Uid::new(0x0001, 0xDEAD_BEEF);
    let p = rdm::art_tod_data(0x0123, 2, 0, &[DEVICE, other]).unwrap();
    assert_eq!(&p[8..10], &[0x00, 0x81], "OpCode 0x8100");
    assert_eq!(p[12], 0x01, "RdmVer");
    assert_eq!(p[21], 0x01, "Net");
    assert_eq!(p[22], 0x00, "TodFull");
    assert_eq!(p[23], 0x23, "Address");
    assert_eq!(&p[24..26], &[0x00, 0x02], "UidTotal");
    assert_eq!(p[26], 0, "BlockCount");
    assert_eq!(p[27], 2, "UidCount");
    assert_eq!(&p[28..34], &DEVICE.to_bytes());
    assert_eq!(p.len(), 28 + 12);
    match rdm::parse(&p) {
        Ok(Packet::TodData(tod)) => {
            assert_eq!(tod.port_address, 0x0123);
            assert_eq!(tod.uid_total, 2);
            assert_eq!(tod.block_count, 0);
            assert_eq!(tod.uids, vec![DEVICE, other]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn out_44_device_info_round_trips() {
    let info = DeviceInfo {
        model_id: 0x0102,
        category: 0x0101,
        software: 0x0000_0003,
        footprint: 12,
        personality: 2,
        personalities: 3,
        start_address: 17,
        sub_devices: 0,
        sensors: 0,
    };
    let bytes = info.to_bytes();
    #[rustfmt::skip]
    let golden: [u8; 19] = [
        0x01, 0x00, 0x01, 0x02, 0x01, 0x01, 0x00, 0x00, 0x00, 0x03,
        0x00, 0x0C, 0x02, 0x03, 0x00, 0x11, 0x00, 0x00, 0x00,
    ];
    assert_eq!(bytes, golden);
    assert_eq!(DeviceInfo::parse(&bytes), Ok(info));
    assert!(DeviceInfo::parse(&bytes[..18]).is_err());
}

#[test]
fn out_44_a_reply_swaps_the_uids_and_answers_the_class() {
    let get = RdmMessage::get(DEVICE, CONSOLE, 9, pid::DEVICE_MODEL_DESCRIPTION);
    let ack = get.reply(response::ACK, b"Spot 300\0\0".to_vec());
    assert_eq!(ack.dest, CONSOLE);
    assert_eq!(ack.src, DEVICE);
    assert_eq!(ack.transaction, 9);
    assert_eq!(ack.command_class, cc::GET_RESPONSE);
    assert_eq!(ack.port_or_response, response::ACK);
    assert_eq!(ack.pid, pid::DEVICE_MODEL_DESCRIPTION);
    assert_eq!(rdm::label(&ack.data), "Spot 300", "NULs and spaces trimmed");
    let set = RdmMessage::set(DEVICE, CONSOLE, 1, pid::DMX_START_ADDRESS, vec![0x00, 0x65]);
    assert_eq!(set.command_class, cc::SET);
    assert_eq!(
        set.reply(response::NACK_REASON, vec![0, 6]).command_class,
        cc::SET_RESPONSE
    );
}

#[test]
fn out_45_set_messages_carry_their_data() {
    let set = RdmMessage::set(DEVICE, CONSOLE, 3, pid::IDENTIFY_DEVICE, vec![1]);
    let bytes = set.encode();
    assert_eq!(bytes[2], 25, "length 24 + 1");
    assert_eq!(bytes[20], 0x30, "SET");
    assert_eq!(&bytes[21..23], &[0x10, 0x00], "IDENTIFY_DEVICE");
    assert_eq!(bytes[23], 1, "PDL");
    assert_eq!(bytes[24], 1);
    assert_eq!(bytes.len(), 27);
    assert_eq!(RdmMessage::decode(&bytes), Ok(set));
    assert_eq!(pid::DMX_START_ADDRESS, 0x00F0);
    assert_eq!(pid::DMX_PERSONALITY, 0x00E0);
}

#[test]
fn out_44_a_bad_checksum_is_an_error() {
    let mut bytes = RdmMessage::get(DEVICE, CONSOLE, 0, pid::DEVICE_INFO).encode();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xFF;
    assert_eq!(RdmMessage::decode(&bytes), Err(RdmError::Checksum));
}

#[test]
fn out_44_other_art_net_packets_are_named_not_parsed() {
    let dmx = cmdmx_protocols::artnet::art_dmx(0, 1, 0, &[0; 512]).unwrap();
    assert!(matches!(rdm::parse(&dmx), Ok(Packet::Other(0x5000))));
    assert!(rdm::parse(b"not art-net at all").is_err());
}

/// Show-proof: every cut-short or bent packet is an error value, never a panic.
#[test]
fn out_44_malformed_packets_never_panic() {
    let get = RdmMessage::get(DEVICE, CONSOLE, 0, pid::DEVICE_INFO);
    let packets = [
        rdm::art_tod_data(0, 2, 0, &[DEVICE, CONSOLE]).unwrap(),
        rdm::art_rdm(0, &get).unwrap(),
        rdm::art_rdm(
            0,
            &get.reply(response::ACK, DeviceInfo::default().to_bytes().to_vec()),
        )
        .unwrap(),
    ];
    for p in &packets {
        for n in 0..p.len() {
            let _ = rdm::parse(&p[..n]);
            let _ = RdmMessage::decode(&p[..n]);
            let _ = DeviceInfo::parse(&p[..n]);
            let mut bent = p.clone();
            bent[n] = bent[n].wrapping_add(0x55);
            let _ = rdm::parse(&bent);
        }
    }
    // A UID count larger than the packet holds.
    let mut lying = rdm::art_tod_data(0, 1, 0, &[DEVICE]).unwrap();
    lying[27] = 200;
    assert!(rdm::parse(&lying).is_err());
    // A message length pointing past the end.
    let mut long = get.encode();
    long[2] = 200;
    assert!(RdmMessage::decode(&long).is_err());
}
