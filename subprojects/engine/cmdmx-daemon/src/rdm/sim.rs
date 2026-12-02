//! OUT-44, OUT-45: a simulated RDM-enabled Art-Net node on 127.0.0.1, for the tests and the XTR-06
//! hand run (`cargo run -p cmdmx-daemon --example rdm_sim`). It answers ArtTodRequest with its
//! devices' UIDs and ArtRdm GETs and SETs as ANSI E1.20 devices would, to the sender's address.
//! There is no RDM-enabled node on the desk (P1-45 question 7), so this stands in for one.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    dead_code
)]

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use cmdmx_protocols::rdm::{self, cc, pid, response, DeviceInfo, Packet, RdmMessage, Uid};

const OP_TOD_REQUEST: u16 = 0x8000;
const OP_TOD_CONTROL: u16 = 0x8200;
/// E1.20 NACK reasons.
const NR_UNKNOWN_PID: [u8; 2] = [0x00, 0x00];
const NR_DATA_OUT_OF_RANGE: [u8; 2] = [0x00, 0x06];

#[derive(Debug, Clone, PartialEq)]
pub struct SimDevice {
    pub uid: Uid,
    pub manufacturer: String,
    pub model: String,
    pub address: u16,
    /// The current personality, from 1.
    pub personality: u8,
    /// The footprint of each personality.
    pub footprints: Vec<u16>,
    pub identify: bool,
    /// False: listed in the ToD but silent to every RDM request.
    pub answers: bool,
}

impl SimDevice {
    pub fn new(
        uid: Uid,
        manufacturer: &str,
        model: &str,
        address: u16,
        footprints: &[u16],
    ) -> Self {
        SimDevice {
            uid,
            manufacturer: manufacturer.into(),
            model: model.into(),
            address,
            personality: 1,
            footprints: footprints.to_vec(),
            identify: false,
            answers: true,
        }
    }

    fn info(&self) -> DeviceInfo {
        DeviceInfo {
            model_id: 1,
            category: 0x0101,
            software: 1,
            footprint: self.footprints[usize::from(self.personality) - 1],
            personality: self.personality,
            personalities: self.footprints.len() as u8,
            start_address: self.address,
            sub_devices: 0,
            sensors: 0,
        }
    }

    /// The answer to one request: (response type, data).
    fn answer(&mut self, req: &RdmMessage) -> (u8, Vec<u8>) {
        let ack = |data: Vec<u8>| (response::ACK, data);
        let nack = |reason: [u8; 2]| (response::NACK_REASON, reason.to_vec());
        match (req.command_class, req.pid) {
            (cc::GET, pid::DEVICE_INFO) => ack(self.info().to_bytes().to_vec()),
            (cc::GET, pid::MANUFACTURER_LABEL) => ack(self.manufacturer.as_bytes().to_vec()),
            (cc::GET, pid::DEVICE_MODEL_DESCRIPTION) => ack(self.model.as_bytes().to_vec()),
            (cc::SET, pid::IDENTIFY_DEVICE) => match req.data.as_slice() {
                [b @ (0 | 1)] => {
                    self.identify = *b == 1;
                    ack(Vec::new())
                }
                _ => nack(NR_DATA_OUT_OF_RANGE),
            },
            (cc::SET, pid::DMX_START_ADDRESS) => match req.data.as_slice() {
                [hi, lo] if (1..=512).contains(&u16::from_be_bytes([*hi, *lo])) => {
                    self.address = u16::from_be_bytes([*hi, *lo]);
                    ack(Vec::new())
                }
                _ => nack(NR_DATA_OUT_OF_RANGE),
            },
            (cc::SET, pid::DMX_PERSONALITY) => match req.data.as_slice() {
                [n] if *n >= 1 && usize::from(*n) <= self.footprints.len() => {
                    self.personality = *n;
                    ack(Vec::new())
                }
                _ => nack(NR_DATA_OUT_OF_RANGE),
            },
            _ => nack(NR_UNKNOWN_PID),
        }
    }
}

pub struct SimNode {
    /// Where the node listens: send ArtTodRequest and ArtRdm here.
    pub addr: SocketAddrV4,
    pub port_address: u16,
    devices: Arc<Mutex<Vec<SimDevice>>>,
    seen: Arc<Mutex<Vec<u16>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SimNode {
    /// Listen on 127.0.0.1 at `port` (0: any free port) for `port_address`.
    pub fn spawn(port: u16, port_address: u16, devices: Vec<SimDevice>) -> SimNode {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let addr = match socket.local_addr().unwrap() {
            SocketAddr::V4(a) => a,
            SocketAddr::V6(_) => panic!("bound to IPv4"),
        };
        let devices = Arc::new(Mutex::new(devices));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (d, s, halt) = (devices.clone(), seen.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while !halt.load(Ordering::Relaxed) {
                let Ok((n, from)) = socket.recv_from(&mut buf) else {
                    continue;
                };
                let packet = &buf[..n];
                if let Some(answer) = handle(packet, port_address, &d, &s) {
                    let _ = socket.send_to(&answer, from);
                }
            }
        });
        SimNode {
            addr,
            port_address,
            devices,
            seen,
            stop,
            thread: Some(thread),
        }
    }

    pub fn devices(&self) -> Vec<SimDevice> {
        self.devices.lock().unwrap().clone()
    }

    pub fn set_answers(&self, uid: Uid, answers: bool) {
        for d in self.devices.lock().unwrap().iter_mut() {
            if d.uid == uid {
                d.answers = answers;
            }
        }
    }

    /// The OpCode of every Art-Net packet received, in order.
    pub fn seen(&self) -> Vec<u16> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for SimNode {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn handle(
    packet: &[u8],
    port_address: u16,
    devices: &Mutex<Vec<SimDevice>>,
    seen: &Mutex<Vec<u16>>,
) -> Option<Vec<u8>> {
    if packet.len() < 24 || &packet[..8] != b"Art-Net\0" {
        return None;
    }
    let op = u16::from_le_bytes([packet[8], packet[9]]);
    seen.lock().unwrap().push(op);
    let net = u16::from(packet[21]) << 8;
    match op {
        OP_TOD_REQUEST if packet.len() > 24 && net | u16::from(packet[24]) == port_address => {
            let uids: Vec<Uid> = devices.lock().unwrap().iter().map(|d| d.uid).collect();
            rdm::art_tod_data(port_address, uids.len() as u16, 0, &uids).ok()
        }
        OP_TOD_CONTROL => None,
        _ => match rdm::parse(packet) {
            Ok(Packet::Rdm {
                port_address: pa,
                message,
            }) if pa == port_address => {
                let mut devices = devices.lock().unwrap();
                let device = devices
                    .iter_mut()
                    .find(|d| d.uid == message.dest && d.answers)?;
                let (kind, data) = device.answer(&message);
                rdm::art_rdm(port_address, &message.reply(kind, data)).ok()
            }
            _ => None,
        },
    }
}
