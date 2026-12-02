//! RDM over Art-Net 4 (ArtTodRequest 0x8000, ArtTodData 0x8100, ArtTodControl 0x8200,
//! ArtRdm 0x8300) and the ANSI E1.20 message inside it. Pure codec, no sockets.
//!
//! Art-Net header shared by all four: `0..8` ID, `8..10` OpCode (LE), `10..12` ProtVer 14 (BE).
//! ```text
//! ArtTodRequest 56 B: 12..21 zero, 21 Net, 22 Command 0, 23 AdCount 1, 24..56 Address[32]
//! ArtTodControl 24 B: 12..21 zero, 21 Net, 22 Command 1 (AtcFlush), 23 Address
//! ArtTodData        : 12 RdmVer 1, 13 Port, 14..20 zero, 20 BindIndex, 21 Net, 22 Command,
//!                     23 Address, 24..26 UidTotal (BE), 26 BlockCount, 27 UidCount, 28.. UIDs
//! ArtRdm            : 12 RdmVer 1, 13..21 zero, 21 Net, 22 Command 0, 23 Address,
//!                     24.. RDM message without its 0xCC start code
//! ```
//! RDM message: `0` 0xCC, `1` 0x01, `2` length (24 + PDL), `3..9` dest, `9..15` src,
//! `15` transaction, `16` port id / response type, `17` message count, `18..20` sub-device,
//! `20` command class, `21..23` PID, `23` PDL, `24..` data, then a BE checksum (16-bit sum of
//! every byte before it, start code included).

use crate::artnet::{ID, PROTOCOL_VERSION};
use crate::FrameError;
use std::fmt;
use std::str::FromStr;

pub const OP_TOD_REQUEST: u16 = 0x8000;
pub const OP_TOD_DATA: u16 = 0x8100;
pub const OP_TOD_CONTROL: u16 = 0x8200;
pub const OP_RDM: u16 = 0x8300;

const START_CODE: u8 = 0xCC;
const SUB_START: u8 = 0x01;
const MAX_PDL: usize = 231;
/// Art-Net allows at most 200 UIDs in one ArtTodData packet.
const MAX_UIDS: usize = 200;

pub mod pid {
    pub const DEVICE_INFO: u16 = 0x0060;
    pub const DEVICE_MODEL_DESCRIPTION: u16 = 0x0080;
    pub const MANUFACTURER_LABEL: u16 = 0x0081;
    pub const DMX_PERSONALITY: u16 = 0x00E0;
    pub const DMX_START_ADDRESS: u16 = 0x00F0;
    pub const IDENTIFY_DEVICE: u16 = 0x1000;
}

pub mod cc {
    pub const GET: u8 = 0x20;
    pub const GET_RESPONSE: u8 = 0x21;
    pub const SET: u8 = 0x30;
    pub const SET_RESPONSE: u8 = 0x31;
}

pub mod response {
    pub const ACK: u8 = 0;
    pub const ACK_TIMER: u8 = 1;
    pub const NACK_REASON: u8 = 2;
    pub const ACK_OVERFLOW: u8 = 3;
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RdmError {
    #[error("packet too short")]
    TooShort,
    #[error("not an Art-Net packet")]
    NotArtNet,
    #[error("RDM message does not start with 0xCC 0x01")]
    BadStart,
    #[error("RDM message length does not fit the packet or its PDL")]
    BadLength,
    #[error("RDM checksum mismatch")]
    Checksum,
    #[error("malformed UID, expected MMMM:DDDDDDDD")]
    BadUid,
}

fn byte(b: &[u8], i: usize) -> Result<u8, RdmError> {
    b.get(i).copied().ok_or(RdmError::TooShort)
}

fn be16(b: &[u8], i: usize) -> Result<u16, RdmError> {
    Ok(u16::from_be_bytes([byte(b, i)?, byte(b, i + 1)?]))
}

fn be32(b: &[u8], i: usize) -> Result<u32, RdmError> {
    Ok(u32::from(be16(b, i)?) << 16 | u32::from(be16(b, i + 2)?))
}

fn uid_at(b: &[u8], i: usize) -> Result<Uid, RdmError> {
    b.get(i..)
        .and_then(Uid::from_bytes)
        .ok_or(RdmError::TooShort)
}

fn sum(b: &[u8]) -> u16 {
    b.iter().fold(0u16, |s, &x| s.wrapping_add(u16::from(x)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Uid {
    pub manufacturer: u16,
    pub device: u32,
}

impl Uid {
    pub const fn new(manufacturer: u16, device: u32) -> Self {
        Self {
            manufacturer,
            device,
        }
    }

    pub fn to_bytes(self) -> [u8; 6] {
        let [m0, m1] = self.manufacturer.to_be_bytes();
        let [d0, d1, d2, d3] = self.device.to_be_bytes();
        [m0, m1, d0, d1, d2, d3]
    }

    pub fn from_bytes(b: &[u8]) -> Option<Uid> {
        let &[m0, m1, d0, d1, d2, d3, ..] = b else {
            return None;
        };
        Some(Uid::new(
            u16::from_be_bytes([m0, m1]),
            u32::from_be_bytes([d0, d1, d2, d3]),
        ))
    }
}

impl fmt::Display for Uid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}:{:08X}", self.manufacturer, self.device)
    }
}

impl FromStr for Uid {
    type Err = RdmError;

    fn from_str(s: &str) -> Result<Self, RdmError> {
        let (m, d) = s.split_once(':').ok_or(RdmError::BadUid)?;
        let hex = |t: &str, n: usize| {
            (t.len() == n && t.bytes().all(|c| c.is_ascii_hexdigit()))
                .then(|| u32::from_str_radix(t, 16).ok())
                .flatten()
                .ok_or(RdmError::BadUid)
        };
        let m = u16::try_from(hex(m, 4)?).map_err(|_| RdmError::BadUid)?;
        Ok(Uid::new(m, hex(d, 8)?))
    }
}

/// One RDM message (E1.20), request or response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdmMessage {
    pub dest: Uid,
    pub src: Uid,
    pub transaction: u8,
    /// Port id in a request, response type in a response.
    pub port_or_response: u8,
    pub message_count: u8,
    pub sub_device: u16,
    pub command_class: u8,
    pub pid: u16,
    pub data: Vec<u8>,
}

impl RdmMessage {
    fn request(class: u8, dest: Uid, src: Uid, transaction: u8, pid: u16, data: Vec<u8>) -> Self {
        Self {
            dest,
            src,
            transaction,
            port_or_response: 1,
            message_count: 0,
            sub_device: 0,
            command_class: class,
            pid,
            data,
        }
    }

    pub fn get(dest: Uid, src: Uid, transaction: u8, pid: u16) -> Self {
        Self::request(cc::GET, dest, src, transaction, pid, Vec::new())
    }

    pub fn set(dest: Uid, src: Uid, transaction: u8, pid: u16, data: Vec<u8>) -> Self {
        Self::request(cc::SET, dest, src, transaction, pid, data)
    }

    /// The answer to this request: UIDs swapped, class + 1, same transaction, PID and sub-device.
    pub fn reply(&self, response_type: u8, data: Vec<u8>) -> Self {
        Self {
            dest: self.src,
            src: self.dest,
            port_or_response: response_type,
            command_class: self.command_class.wrapping_add(1),
            data,
            ..self.clone()
        }
    }

    /// Wire bytes with start code and checksum; data beyond 231 bytes is dropped.
    pub fn encode(&self) -> Vec<u8> {
        let data: Vec<u8> = self.data.iter().copied().take(MAX_PDL).collect();
        let mut b = vec![START_CODE, SUB_START, 24 + data.len() as u8];
        b.extend_from_slice(&self.dest.to_bytes());
        b.extend_from_slice(&self.src.to_bytes());
        b.extend_from_slice(&[self.transaction, self.port_or_response, self.message_count]);
        b.extend_from_slice(&self.sub_device.to_be_bytes());
        b.push(self.command_class);
        b.extend_from_slice(&self.pid.to_be_bytes());
        b.push(data.len() as u8);
        b.extend_from_slice(&data);
        b.extend_from_slice(&sum(&b).to_be_bytes());
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, RdmError> {
        if byte(b, 0)? != START_CODE || byte(b, 1)? != SUB_START {
            return Err(RdmError::BadStart);
        }
        let len = usize::from(byte(b, 2)?);
        let pdl = usize::from(byte(b, 23)?);
        if pdl > MAX_PDL || len != 24 + pdl {
            return Err(RdmError::BadLength);
        }
        let body = b.get(..len).ok_or(RdmError::BadLength)?;
        if be16(b, len)? != sum(body) {
            return Err(RdmError::Checksum);
        }
        Ok(Self {
            dest: uid_at(b, 3)?,
            src: uid_at(b, 9)?,
            transaction: byte(b, 15)?,
            port_or_response: byte(b, 16)?,
            message_count: byte(b, 17)?,
            sub_device: be16(b, 18)?,
            command_class: byte(b, 20)?,
            pid: be16(b, 21)?,
            data: b.get(24..len).ok_or(RdmError::BadLength)?.to_vec(),
        })
    }
}

/// The 19-byte DEVICE_INFO parameter data (protocol version 0x0100 is written, not stored).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub model_id: u16,
    pub category: u16,
    pub software: u32,
    pub footprint: u16,
    pub personality: u8,
    pub personalities: u8,
    pub start_address: u16,
    pub sub_devices: u16,
    pub sensors: u8,
}

impl DeviceInfo {
    pub fn to_bytes(&self) -> [u8; 19] {
        let mut v = vec![0x01, 0x00];
        v.extend_from_slice(&self.model_id.to_be_bytes());
        v.extend_from_slice(&self.category.to_be_bytes());
        v.extend_from_slice(&self.software.to_be_bytes());
        v.extend_from_slice(&self.footprint.to_be_bytes());
        v.extend_from_slice(&[self.personality, self.personalities]);
        v.extend_from_slice(&self.start_address.to_be_bytes());
        v.extend_from_slice(&self.sub_devices.to_be_bytes());
        v.push(self.sensors);
        let mut b = [0u8; 19];
        for (dst, src) in b.iter_mut().zip(v) {
            *dst = src;
        }
        b
    }

    pub fn parse(b: &[u8]) -> Result<Self, RdmError> {
        Ok(Self {
            model_id: be16(b, 2)?,
            category: be16(b, 4)?,
            software: be32(b, 6)?,
            footprint: be16(b, 10)?,
            personality: byte(b, 12)?,
            personalities: byte(b, 13)?,
            start_address: be16(b, 14)?,
            sub_devices: be16(b, 16)?,
            sensors: byte(b, 18)?,
        })
    }
}

/// A device label: at most 32 bytes, lossy UTF-8, NULs and surrounding whitespace trimmed.
pub fn label(b: &[u8]) -> String {
    let n = b.len().min(32);
    String::from_utf8_lossy(b.get(..n).unwrap_or_default())
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

/// Header of every packet here: ID, OpCode, ProtVer.
fn header(op: u16) -> Vec<u8> {
    let mut p = ID.to_vec();
    p.extend_from_slice(&op.to_le_bytes());
    p.extend_from_slice(&PROTOCOL_VERSION.to_be_bytes());
    p
}

/// Pad to byte 21, then Net and Command; the caller appends Address.
fn tail(p: &mut Vec<u8>, port_address: u16, command: u8) -> Result<(), FrameError> {
    if port_address > 0x7FFF {
        return Err(FrameError::UniverseOutOfRange(port_address));
    }
    p.resize(21, 0);
    p.extend_from_slice(&[(port_address >> 8) as u8, command]);
    Ok(())
}

pub fn art_tod_request(port_address: u16) -> Result<Vec<u8>, FrameError> {
    let mut p = header(OP_TOD_REQUEST);
    tail(&mut p, port_address, 0x00)?;
    p.extend_from_slice(&[1, port_address as u8]); // AdCount, Address[0]
    p.resize(56, 0);
    Ok(p)
}

/// ArtTodControl with AtcFlush: clear the node's TOD and run full discovery again.
pub fn art_tod_control_flush(port_address: u16) -> Result<Vec<u8>, FrameError> {
    let mut p = header(OP_TOD_CONTROL);
    tail(&mut p, port_address, 0x01)?;
    p.push(port_address as u8);
    Ok(p)
}

/// ArtTodData as a node sends it (used by the simulated node in tests).
pub fn art_tod_data(
    port_address: u16,
    uid_total: u16,
    block_count: u8,
    uids: &[Uid],
) -> Result<Vec<u8>, FrameError> {
    let mut p = header(OP_TOD_DATA);
    p.extend_from_slice(&[1, 1]); // RdmVer, Port
    p.resize(20, 0);
    p.push(1); // BindIndex
    tail(&mut p, port_address, 0x00)?;
    p.push(port_address as u8);
    p.extend_from_slice(&uid_total.to_be_bytes());
    let uids = uids.get(..uids.len().min(MAX_UIDS)).unwrap_or_default();
    p.extend_from_slice(&[block_count, uids.len() as u8]);
    p.extend(uids.iter().flat_map(|u| u.to_bytes()));
    Ok(p)
}

pub fn art_rdm(port_address: u16, msg: &RdmMessage) -> Result<Vec<u8>, FrameError> {
    let mut p = header(OP_RDM);
    p.push(1); // RdmVer
    tail(&mut p, port_address, 0x00)?;
    p.push(port_address as u8);
    p.extend(msg.encode().iter().skip(1));
    Ok(p)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodData {
    pub port_address: u16,
    pub uid_total: u16,
    pub block_count: u8,
    pub uids: Vec<Uid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    TodData(TodData),
    Rdm {
        port_address: u16,
        message: RdmMessage,
    },
    Other(u16),
}

pub fn parse(b: &[u8]) -> Result<Packet, RdmError> {
    if b.get(..8) != Some(ID.as_slice()) {
        return Err(if b.len() < 8 {
            RdmError::TooShort
        } else {
            RdmError::NotArtNet
        });
    }
    let op = u16::from_le_bytes([byte(b, 8)?, byte(b, 9)?]);
    if op != OP_TOD_DATA && op != OP_RDM {
        return Ok(Packet::Other(op));
    }
    let port_address = u16::from(byte(b, 21)? & 0x7F) << 8 | u16::from(byte(b, 23)?);
    if op == OP_RDM {
        let rest = b.get(24..).ok_or(RdmError::TooShort)?;
        let message = if rest.first() == Some(&START_CODE) {
            RdmMessage::decode(rest)?
        } else {
            let mut m = vec![START_CODE];
            m.extend_from_slice(rest);
            RdmMessage::decode(&m)?
        };
        return Ok(Packet::Rdm {
            port_address,
            message,
        });
    }
    let count = usize::from(byte(b, 27)?);
    let raw = b.get(28..28 + count * 6).ok_or(RdmError::TooShort)?;
    let uids = (0..count)
        .filter_map(|i| Uid::from_bytes(raw.get(i * 6..)?))
        .collect();
    Ok(Packet::TodData(TodData {
        port_address,
        uid_total: be16(b, 24)?,
        block_count: byte(b, 26)?,
        uids,
    }))
}
