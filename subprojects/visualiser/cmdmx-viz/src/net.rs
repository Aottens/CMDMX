//! VIS-22: the network source. Reads a CMDMX show file or (VIS-45) an MVR, read only, for patch, places and profiles,
//! listens for ArtDmx and sACN, and reports the scene and the silent lines.

use std::collections::{BTreeSet, HashSet};
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

use cmdmx_protocols::{artnet, sacn};
use cmdmx_scene::{Deck, Network, Scene};
use socket2::{Domain, Protocol, Socket, Type};

use crate::{warn, Event};

/// A UDP socket on `port` that CMDMX on the same Mac may share (SO_REUSEADDR and SO_REUSEPORT).
fn bind(port: u16) -> std::io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_reuse_port(true)?;
    s.bind(&std::net::SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    Ok(s.into())
}

/// A thread that sends every datagram of a socket on `port` into `tx`; a bind error is a warning.
fn listen(what: &str, port: u16, tx: Sender<Vec<u8>>) -> Option<UdpSocket> {
    let socket = match bind(port) {
        Ok(s) => s,
        Err(e) => {
            warn(&format!("{what}: cannot listen on UDP {port}: {e}"));
            return None;
        }
    };
    let reader = socket.try_clone().ok()?;
    std::thread::spawn(move || {
        let mut buf = [0u8; 1024];
        while let Ok(n) = reader.recv(&mut buf) {
            if tx.send(buf.get(..n).unwrap_or_default().to_vec()).is_err() {
                return;
            }
        }
    });
    Some(socket)
}

/// Never returns: keeps `scene` from the show file and the frames heard, reports to `on`.
pub fn follow(
    show: &str,
    mvr: bool,
    artnet: bool,
    sacn: bool,
    deck: Deck,
    qlcplus: &Path,
    on: &mut (impl FnMut(Event) + ?Sized),
) {
    let (tx, rx) = channel();
    if artnet {
        listen("--artnet", artnet::PORT, tx.clone());
    }
    let sacn_socket = if sacn {
        listen("--sacn", sacn::PORT, tx.clone())
    } else {
        None
    };
    // Held, so `recv_timeout` waits its 100 ms even when no listener runs (FIX-46).
    let _tx = tx;
    let start = Instant::now();
    let mut net = Network::new(0.0);
    let mut scene = Scene::new(deck);
    let (mut modified, mut next_tick) = (None, start);
    let (mut joined, mut warned, mut logged) = (HashSet::new(), HashSet::new(), HashSet::new());
    let mut status = String::new();
    // The show file's last read error, said until a read succeeds.
    let mut problem: Option<String> = None;
    loop {
        if let Ok(packet) = rx.recv_timeout(Duration::from_millis(100)) {
            let t = start.elapsed().as_secs_f64();
            if let Some((line, data)) = net.take(&packet, t) {
                if scene.set_line(line, data) {
                    on(Event::Scene(&scene));
                }
            }
        }
        if Instant::now() < next_tick {
            continue;
        }
        next_tick = Instant::now() + Duration::from_secs(1);
        let m = std::fs::metadata(show).and_then(|m| m.modified()).ok();
        if modified != Some(m) {
            modified = Some(m);
            problem = match read(show, mvr, &mut scene) {
                Ok(left_out) => {
                    // VIS-98: the QLC+ files and gobo pictures, read here, before the window sees the scene.
                    crate::pictures::fill(&mut scene, qlcplus, &mut logged);
                    on(Event::Scene(&scene));
                    if mvr {
                        on(Event::Stage(PathBuf::from(show)));
                    }
                    // VIS-45: one short line: how many fixtures were left out, and the first why.
                    left_out.first().map(|first| match left_out.len() {
                        1 => format!("1 fixture skipped: {first}"),
                        n => format!("{n} fixtures skipped: {first}"),
                    })
                }
                Err(e) => {
                    if warned.insert(e.clone()) {
                        warn(&format!("{show}: {e}"));
                    }
                    Some(format!("{show}: {e}"))
                }
            };
        }
        let lines: BTreeSet<u16> = scene.bodies.iter().map(|b| b.universe).collect();
        if let Some(socket) = &sacn_socket {
            for &line in lines.iter().filter(|l| joined.insert(**l)) {
                let [a, b, c, d] = sacn::multicast_address(line);
                let group = Ipv4Addr::new(a, b, c, d);
                if let Err(e) = socket.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED) {
                    warn(&format!("--sacn: cannot join {group}: {e}"));
                }
            }
        }
        let t = start.elapsed().as_secs_f64();
        let silent = (problem.iter().cloned())
            .chain(net.silent(lines, t))
            .collect::<Vec<_>>()
            .join("; ");
        if silent != status {
            status = silent;
            on(Event::Status(&status));
        }
    }
}

/// The fixtures left out of an MVR (one line each); a show file leaves none out.
fn read(show: &str, mvr: bool, scene: &mut Scene) -> Result<Vec<String>, String> {
    if mvr {
        return scene.load_mvr(&std::fs::read(show).map_err(|e| e.to_string())?);
    }
    let text = std::fs::read_to_string(Path::new(show)).map_err(|e| e.to_string())?;
    scene.load_show(&text).map(|()| Vec::new())
}
