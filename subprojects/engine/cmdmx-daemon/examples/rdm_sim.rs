//! XTR-06 hand run: the simulated RDM node of the tests as a process, on 127.0.0.1.
//! `cargo run -p cmdmx-daemon --example rdm_sim -- [port] [port-address]` (defaults 16454 and 0);
//! start the daemon with `--rdm-node-port <port>` and an Art-Net node aimed at 127.0.0.1.
//! Its three devices: a Generic Dimmer (2 personalities), an Acme Spot 300 (3) and a mute one.

#[path = "../src/rdm/sim.rs"]
mod sim;

use cmdmx_protocols::rdm::Uid;
use sim::{SimDevice, SimNode};

fn main() {
    let mut args = std::env::args().skip(1);
    let port = args.next().and_then(|a| a.parse().ok()).unwrap_or(16454);
    let port_address = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut dimmer = SimDevice::new(Uid::new(0x4150, 0x101), "Generic", "Dimmer", 401, &[1, 2]);
    dimmer.personality = 2;
    let spot = SimDevice::new(
        Uid::new(0x4150, 0x102),
        "Acme",
        "Spot 300",
        450,
        &[16, 12, 8],
    );
    let mut mute = SimDevice::new(Uid::new(0x4150, 0x103), "Acme", "Mute", 480, &[4]);
    mute.answers = false;
    let node = SimNode::spawn(port, port_address, vec![dimmer, spot, mute]);
    eprintln!(
        "rdm_sim: listening on {} for port-address {port_address}",
        node.addr
    );
    let mut last = node.devices();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let now = node.devices();
        if now != last {
            for d in &now {
                eprintln!(
                    "rdm_sim: {} {} {}: address {}, personality {}, identify {}",
                    d.uid, d.manufacturer, d.model, d.address, d.personality, d.identify
                );
            }
            last = now;
        }
    }
}
