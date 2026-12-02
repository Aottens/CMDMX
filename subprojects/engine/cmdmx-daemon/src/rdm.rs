//! OUT-44, OUT-45: RDM over Art-Net. One worker thread owns one UDP socket and does the blocking
//! I/O (discovery, GET/SET); the tick only hands requests over and drains `done`.

use std::io;
use std::net::{SocketAddr, SocketAddrV4, UdpSocket};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use cmdmx_core::engine::Engine;
use cmdmx_core::output::NodeId;
use cmdmx_core::patch::PatchAdd;
use cmdmx_core::profile::Profile;
use cmdmx_core::UniverseId;
use cmdmx_protocols::rdm::{self, cc, pid, response, DeviceInfo, Packet, RdmMessage, Uid};

use crate::library::Library;

#[cfg(test)]
mod patch_tests;
#[cfg(test)]
pub mod sim;
#[cfg(test)]
mod tests;

/// E1.20 prototype range: this controller's source UID.
const ME: Uid = Uid::new(0x7FF0, 0x0000_0001);
/// How long one socket read blocks, so deadlines are honoured.
const POLL: Duration = Duration::from_millis(20);

/// Where to send: one enabled Art-Net node's port address.
pub struct Target {
    pub node: NodeId,
    pub universe: UniverseId,
    pub port_address: u16,
    pub addr: SocketAddrV4,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub uid: Uid,
    pub node: NodeId,
    pub universe: UniverseId,
    pub port_address: u16,
    /// Where it answered: later ArtRdm goes here.
    pub from: SocketAddrV4,
    pub manufacturer: String,
    pub model: String,
    pub address: Option<u16>,
    pub footprint: Option<u16>,
    pub personality: Option<u8>,
    pub personalities: Option<u8>,
    pub identify: bool,
}

impl Device {
    /// `"<manufacturer> <model> (<uid>)"`, or the uid alone when it has no labels.
    fn name(&self) -> String {
        match format!("{} {}", self.manufacturer, self.model).trim() {
            "" => self.uid.to_string(),
            n => format!("{n} ({})", self.uid),
        }
    }
}

pub type SharedDevices = Arc<RwLock<Vec<Device>>>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Set {
    Identify(bool),
    Address(u16),
    Personality(u8),
}

#[derive(Debug)]
pub enum Done {
    Discovered { reply: SyncSender<String> },
    Changed,
    Warning(String),
}

enum Request {
    Discover {
        targets: Vec<Target>,
        node: Option<NodeId>,
        reply: SyncSender<String>,
    },
    Set(Uid, Set),
}

pub struct Rdm {
    tx: Sender<Request>,
    pub done: Receiver<Done>,
    #[cfg(test)]
    pub devices: SharedDevices,
    #[cfg(test)]
    local: SocketAddr,
}

impl Rdm {
    pub fn spawn(bind: SocketAddrV4, timeout: Duration, devices: SharedDevices) -> io::Result<Rdm> {
        let socket = UdpSocket::bind(bind)?;
        socket.set_broadcast(true)?;
        socket.set_read_timeout(Some(POLL))?;
        #[cfg(test)]
        let local = socket.local_addr()?;
        let (tx, rx) = channel();
        let (done_tx, done) = channel();
        let mut worker = Worker {
            socket,
            timeout,
            transaction: 0,
            warned: false,
            devices: devices.clone(),
            done: done_tx,
        };
        std::thread::Builder::new()
            .name("rdm".into())
            .spawn(move || {
                while let Ok(req) = rx.recv() {
                    if catch_unwind(AssertUnwindSafe(|| worker.handle(req))).is_err() {
                        eprintln!("rdm: worker panicked; request dropped");
                    }
                }
            })?;
        Ok(Rdm {
            tx,
            done,
            #[cfg(test)]
            devices,
            #[cfg(test)]
            local,
        })
    }

    #[cfg(test)]
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Hand a discovery over; returns at once.
    pub fn discover(&self, targets: Vec<Target>, node: Option<NodeId>, reply: SyncSender<String>) {
        let _ = self.tx.send(Request::Discover {
            targets,
            node,
            reply,
        });
    }

    /// Hand a SET over; returns at once.
    pub fn set(&self, uid: Uid, set: Set) {
        let _ = self.tx.send(Request::Set(uid, set));
    }
}

/// The answer to one RDM request.
enum Reply {
    Ack(Vec<u8>),
    Nack,
    Silent,
}

struct Worker {
    socket: UdpSocket,
    timeout: Duration,
    transaction: u8,
    /// Logged one malformed packet / socket error already.
    warned: bool,
    devices: SharedDevices,
    done: Sender<Done>,
}

impl Worker {
    fn handle(&mut self, req: Request) {
        match req {
            Request::Discover {
                targets,
                node,
                reply,
            } => {
                let found = self.discover(&targets);
                if let Ok(mut list) = self.devices.write() {
                    if let Some(n) = node {
                        list.retain(|d| d.node != n);
                    } else {
                        list.clear();
                    }
                    list.extend(found);
                }
                let _ = self.done.send(Done::Discovered { reply });
            }
            Request::Set(uid, set) => {
                let done = self.apply(uid, set);
                let _ = self.done.send(done);
            }
        }
    }

    fn log_once(&mut self, what: &str) {
        if !self.warned {
            self.warned = true;
            eprintln!("rdm: {what}");
        }
    }

    /// Next packet before `deadline`, parsed; foreign and malformed ones are skipped.
    fn recv(&mut self, deadline: Instant) -> Option<(SocketAddrV4, Packet)> {
        let mut buf = [0u8; 1500];
        while Instant::now() < deadline {
            match self.socket.recv_from(&mut buf) {
                Ok((n, SocketAddr::V4(from))) => {
                    match rdm::parse(buf.get(..n).unwrap_or_default()) {
                        Ok(p) => return Some((from, p)),
                        Err(_) => {
                            self.log_once(&format!("ignoring a malformed packet from {from}"))
                        }
                    }
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => {
                    self.log_once(&format!("socket error: {e}"));
                    std::thread::sleep(POLL);
                }
            }
        }
        None
    }

    fn send(&mut self, packet: Result<Vec<u8>, impl std::fmt::Debug>, to: SocketAddrV4) {
        match packet {
            Ok(p) => {
                if let Err(e) = self.socket.send_to(&p, to) {
                    self.log_once(&format!("send to {to} failed: {e}"));
                }
            }
            Err(e) => self.log_once(&format!("cannot build a packet: {e:?}")),
        }
    }

    /// Send one request and wait up to `timeout` for its answer.
    fn ask(
        &mut self,
        to: SocketAddrV4,
        pa: u16,
        uid: Uid,
        class: u8,
        p: u16,
        data: Vec<u8>,
    ) -> Reply {
        self.transaction = self.transaction.wrapping_add(1);
        let t = self.transaction;
        let msg = match class {
            cc::SET => RdmMessage::set(uid, ME, t, p, data),
            _ => RdmMessage::get(uid, ME, t, p),
        };
        self.send(rdm::art_rdm(pa, &msg), to);
        let deadline = Instant::now() + self.timeout;
        while let Some((_, packet)) = self.recv(deadline) {
            if let Packet::Rdm { message: m, .. } = packet {
                if m.src == uid
                    && m.dest == ME
                    && m.transaction == t
                    && m.command_class == class.wrapping_add(1)
                {
                    return if m.port_or_response == response::ACK {
                        Reply::Ack(m.data)
                    } else {
                        Reply::Nack
                    };
                }
            }
        }
        Reply::Silent
    }

    fn info(&mut self, d: &Device) -> Option<DeviceInfo> {
        match self.ask(
            d.from,
            d.port_address,
            d.uid,
            cc::GET,
            pid::DEVICE_INFO,
            Vec::new(),
        ) {
            Reply::Ack(data) => DeviceInfo::parse(&data).ok(),
            _ => None,
        }
    }

    fn text(&mut self, d: &Device, p: u16) -> String {
        match self.ask(d.from, d.port_address, d.uid, cc::GET, p, Vec::new()) {
            Reply::Ack(data) => rdm::label(&data),
            _ => String::new(),
        }
    }

    fn discover(&mut self, targets: &[Target]) -> Vec<Device> {
        for t in targets {
            self.send(rdm::art_tod_control_flush(t.port_address), t.addr);
            self.send(rdm::art_tod_request(t.port_address), t.addr);
        }
        // Per target: the UIDs so far, the total it announced, where it answered from.
        let mut tods: Vec<(Vec<Uid>, u16, Option<SocketAddrV4>)> =
            targets.iter().map(|_| (Vec::new(), 0, None)).collect();
        let deadline = Instant::now() + self.timeout;
        while let Some((from, packet)) = self.recv(deadline) {
            let Packet::TodData(tod) = packet else {
                continue;
            };
            let slot = targets
                .iter()
                .zip(tods.iter_mut())
                .find(|(t, _)| t.port_address == tod.port_address);
            if let Some((_, (uids, total, src))) = slot {
                for u in tod.uids {
                    if !uids.contains(&u) {
                        uids.push(u);
                    }
                }
                *total = tod.uid_total;
                *src = Some(from);
            }
            if tods
                .iter()
                .all(|(u, total, src)| src.is_some() && u.len() >= usize::from(*total))
            {
                break;
            }
        }
        let mut found = Vec::new();
        for (t, (uids, _, src)) in targets.iter().zip(tods) {
            let Some(from) = src else { continue };
            for uid in uids {
                let mut d = Device {
                    uid,
                    node: t.node,
                    universe: t.universe,
                    port_address: t.port_address,
                    from,
                    manufacturer: String::new(),
                    model: String::new(),
                    address: None,
                    footprint: None,
                    personality: None,
                    personalities: None,
                    identify: false,
                };
                if let Some(i) = self.info(&d) {
                    d.address = Some(i.start_address);
                    d.footprint = Some(i.footprint);
                    d.personality = Some(i.personality);
                    d.personalities = Some(i.personalities);
                    d.manufacturer = self.text(&d, pid::MANUFACTURER_LABEL);
                    d.model = self.text(&d, pid::DEVICE_MODEL_DESCRIPTION);
                }
                found.push(d);
            }
        }
        found
    }

    fn apply(&mut self, uid: Uid, set: Set) -> Done {
        let device = self
            .devices
            .read()
            .ok()
            .and_then(|l| l.iter().find(|d| d.uid == uid).cloned());
        let Some(d) = device else {
            return Done::Warning(format!("RDM: no device {uid}; discover first"));
        };
        let (p, data, what) = match set {
            Set::Identify(on) => (
                pid::IDENTIFY_DEVICE,
                vec![u8::from(on)],
                format!("identify {on}"),
            ),
            Set::Address(a) => (
                pid::DMX_START_ADDRESS,
                a.to_be_bytes().to_vec(),
                format!("the address {a}"),
            ),
            Set::Personality(n) => (
                pid::DMX_PERSONALITY,
                vec![n],
                format!("the personality {n}"),
            ),
        };
        let name = d.name();
        match self.ask(d.from, d.port_address, uid, cc::SET, p, data) {
            Reply::Silent => Done::Warning(format!(
                "RDM: {name} did not answer within {}",
                show(self.timeout)
            )),
            Reply::Nack => Done::Warning(format!("RDM: {name} refused {what}")),
            Reply::Ack(_) => {
                let fresh = match set {
                    Set::Personality(_) => self.info(&d),
                    _ => None,
                };
                if let Ok(mut list) = self.devices.write() {
                    if let Some(m) = list.iter_mut().find(|m| m.uid == uid) {
                        match set {
                            Set::Identify(on) => m.identify = on,
                            Set::Address(a) => m.address = Some(a),
                            Set::Personality(n) => {
                                m.personality = Some(n);
                                if let Some(i) = fresh {
                                    m.footprint = Some(i.footprint);
                                    m.personalities = Some(i.personalities);
                                }
                            }
                        }
                    }
                }
                Done::Changed
            }
        }
    }
}

/// PAT-51: one planned add, with the library's profile for the tick to install.
#[derive(Debug, Clone, PartialEq)]
pub struct RdmAdd {
    pub add: PatchAdd,
    pub profile: Option<Profile>,
}

/// PAT-51: the adds for `uids`, at each device's own universe and address. The profile is the given
/// key or the one library type its labels name; the mode is the given name or the one mode whose
/// channels equal its footprint. Anything not single is refused, naming the device.
pub fn plan_patch(
    uids: &[Uid],
    profile: Option<&str>,
    mode: Option<&str>,
    devices: &[Device],
    library: &Library,
) -> Result<Vec<RdmAdd>, String> {
    uids.iter()
        .map(|uid| {
            let d = devices
                .iter()
                .find(|d| d.uid == *uid)
                .ok_or_else(|| format!("RDM: no device {uid}; discover first"))?;
            let name = d.name();
            let address = d
                .address
                .ok_or_else(|| format!("RDM: {name} gave no start address"))?;
            let entry = match profile {
                Some(key) => {
                    let (m, model) = key
                        .split_once('/')
                        .ok_or_else(|| format!("RDM: '{key}' is not <manufacturer>/<model>"))?;
                    library.entry(m, model)?
                }
                None => match library.rdm_matches(&d.manufacturer, &d.model).as_slice() {
                    [one] => *one,
                    [] => return Err(format!("RDM: {name} is not in the library; pick a profile")),
                    _ => {
                        return Err(format!(
                            "RDM: {name} matches several library types; pick a profile"
                        ))
                    }
                },
            };
            let mode = match mode {
                Some(m) => m.to_string(),
                None => {
                    let fits: Vec<_> = entry
                        .modes
                        .iter()
                        .filter(|m| Some(m.channels) == d.footprint)
                        .collect();
                    match fits.as_slice() {
                        [one] => one.name.clone(),
                        _ => {
                            return Err(format!(
                                "RDM: {name} does not fit exactly one mode of {} {}; pick a mode",
                                entry.manufacturer, entry.model
                            ))
                        }
                    }
                }
            };
            Ok(RdmAdd {
                add: PatchAdd {
                    profile: format!("{}/{}", entry.manufacturer, entry.model),
                    mode: Some(mode),
                    count: 1,
                    universe: d.universe,
                    address: Some(address),
                    number: None,
                },
                profile: library.profile(&entry.manufacturer, &entry.model).ok(),
            })
        })
        .collect()
}

fn show(t: Duration) -> String {
    if t.subsec_millis() == 0 {
        format!("{} s", t.as_secs())
    } else {
        format!("{} ms", t.as_millis())
    }
}

/// The IPC message with the device list: `patched` is the number of the unparked fixture at the
/// device's universe and address. `from` and `port_address` stay off the wire.
pub fn message(devices: &[Device], engine: &Engine) -> String {
    let list: Vec<_> = devices
        .iter()
        .map(|d| {
            let patched = engine
                .fixtures()
                .find(|f| !f.parked && f.universe == d.universe && Some(f.address) == d.address)
                .map(|f| f.number);
            serde_json::json!({
                "uid": d.uid.to_string(),
                "node": d.node,
                "universe": d.universe,
                "manufacturer": d.manufacturer,
                "model": d.model,
                "address": d.address,
                "footprint": d.footprint,
                "personality": d.personality,
                "personalities": d.personalities,
                "identify": d.identify,
                "patched": patched,
            })
        })
        .collect();
    serde_json::json!({"v": crate::ipc::PROTOCOL, "type": "rdm", "devices": list}).to_string()
}
