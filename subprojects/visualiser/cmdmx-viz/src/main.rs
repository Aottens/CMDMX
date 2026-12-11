//! CMDMXVIZ, the 3D visualiser of CMDMX. Headless until the window comes (VZB-03): it prints
//! `scene <json>` per change, `CMDMX is not running` once per outage and `disconnected` on a drop.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::HashSet;
use std::io::Write;
use std::time::Duration;

use cmdmx_scene::{Deck, Scene};
use tungstenite::Message;

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn warn(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// `--ipc-port <n>`, `--deck <w>x<d>`, `--deck-height <m>`; an error names the flag.
fn args() -> Result<(u16, Deck), String> {
    let (mut port, mut deck, mut height) = (7319, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(format!("{flag}: a value is missing"));
        match flag.as_str() {
            "--ipc-port" => {
                let v = value?;
                port = v
                    .parse()
                    .map_err(|_| format!("--ipc-port: {v:?} is not a port"))?;
            }
            "--deck" => deck = Some(value?),
            "--deck-height" => height = Some(value?),
            _ => return Err(format!("{flag}: unknown flag")),
        }
    }
    Ok((port, Deck::from_flags(deck.as_deref(), height.as_deref())?))
}

fn main() {
    let (port, deck) = match args() {
        Ok(a) => a,
        Err(e) => {
            warn(&e);
            std::process::exit(2);
        }
    };
    let mut scene = Scene::new(deck);
    let mut seen = HashSet::new();
    let mut said_down = false;
    loop {
        match tungstenite::connect(format!("ws://127.0.0.1:{port}/")) {
            Ok((mut ws, _)) => {
                said_down = false;
                while let Ok(msg) = ws.read() {
                    let Message::Text(text) = msg else { continue };
                    let applied = scene.apply(text.as_str());
                    for f in applied.faults {
                        if seen.insert(f) {
                            warn(&format!("bad input skipped: {f:?}"));
                        }
                    }
                    if applied.changed {
                        if let Ok(json) = serde_json::to_string(&scene) {
                            say(&format!("scene {json}"));
                        }
                    }
                }
                say("disconnected");
            }
            Err(_) if !said_down => {
                said_down = true;
                say("CMDMX is not running");
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
