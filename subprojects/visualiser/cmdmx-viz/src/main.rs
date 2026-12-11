//! CMDMXVIZ, the 3D visualiser of CMDMX (VIS-03, 04, 10..13). A Bevy window by default; with
//! `--headless` it prints one line per event instead: `scene <json>` per change,
//! `CMDMX is not running` once per outage and `disconnected` on a drop.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod camera;
mod rig;
mod view;

use std::collections::HashSet;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::Duration;

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;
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

/// `--ipc-port <n>`, `--deck <w>x<d>`, `--deck-height <m>`, `--headless`; an error names the flag.
fn args() -> Result<(u16, Deck, bool), String> {
    let (mut port, mut deck, mut height, mut headless) = (7319, None, None, false);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--headless" {
            headless = true;
            continue;
        }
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
    let deck = Deck::from_flags(deck.as_deref(), height.as_deref())?;
    Ok((port, deck, headless))
}

/// What `follow` reports.
enum Event<'a> {
    /// No daemon to connect to (once per outage).
    Down,
    /// The scene after a change.
    Scene(&'a Scene),
    /// The connection dropped.
    Disconnected,
}

/// VIS-03, 04: connects to the daemon (read only), keeps `scene` and reports to `on`; retries
/// once a second. Bad input is skipped and logged once per kind. Never returns.
fn follow(port: u16, deck: Deck, on: &mut impl FnMut(Event)) {
    let mut scene = Scene::new(deck);
    let mut seen = HashSet::new();
    let mut said_down = false;
    loop {
        match tungstenite::connect(format!("ws://127.0.0.1:{port}/")) {
            Ok((mut ws, _)) => {
                said_down = false;
                // VIS-21 (IPC-75): every line's DMX; a watch changes nothing in the show.
                let watch = r#"{"v":1,"cmd":"output.watch","view":"dmx","lines":"all"}"#;
                let watching = ws.send(Message::text(watch)).is_ok();
                while let Some(Ok(msg)) = watching.then(|| ws.read()) {
                    let Message::Text(text) = msg else { continue };
                    let applied = scene.apply(text.as_str());
                    for f in applied.faults {
                        if seen.insert(f) {
                            warn(&format!("bad input skipped: {f:?}"));
                        }
                    }
                    if applied.changed {
                        on(Event::Scene(&scene));
                    }
                    // VIS-15: queries only, never a change.
                    if (scene.queries().into_iter()).any(|q| ws.send(Message::text(q)).is_err()) {
                        break;
                    }
                }
                on(Event::Disconnected);
            }
            Err(_) if !said_down => {
                said_down = true;
                on(Event::Down);
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// What the IPC thread hands the window: the latest scene, the link state, and a counter that
/// changes with either.
#[derive(Default)]
struct Shared {
    scene: Option<Scene>,
    connected: bool,
    generation: u64,
}

#[derive(Resource)]
struct Link(Arc<Mutex<Shared>>);

/// The window's copy of [`Shared`], read once per frame.
#[derive(Resource, Default)]
pub struct Current {
    pub scene: Option<Scene>,
    pub connected: bool,
    generation: u64,
}

/// The IPC thread: `follow` into `shared`; a panic restarts it and never reaches the window.
fn spawn_ipc(port: u16, deck: Deck, shared: Arc<Mutex<Shared>>) {
    std::thread::spawn(move || loop {
        let mut on = |e: Event| {
            let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
            match e {
                Event::Down | Event::Disconnected => s.connected = false,
                Event::Scene(scene) => {
                    s.scene = Some(scene.clone());
                    s.connected = true;
                }
            }
            s.generation += 1;
        };
        if catch_unwind(AssertUnwindSafe(|| follow(port, deck, &mut on))).is_err() {
            warn("ipc thread panicked: restarting");
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

/// Once per frame: take the IPC thread's state when it changed; skip the frame when it is busy.
fn pull(link: Res<Link>, mut cur: ResMut<Current>) {
    let guard = match link.0.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    if guard.generation != cur.generation {
        cur.scene = guard.scene.clone();
        cur.connected = guard.connected;
        cur.generation = guard.generation;
    }
}

fn main() {
    let (port, deck, headless) = match args() {
        Ok(a) => a,
        Err(e) => {
            warn(&e);
            std::process::exit(2);
        }
    };
    if headless {
        follow(port, deck, &mut |e| match e {
            Event::Down => say("CMDMX is not running"),
            Event::Disconnected => say("disconnected"),
            Event::Scene(scene) => {
                if let Ok(json) = serde_json::to_string(scene) {
                    say(&format!("scene {json}"));
                }
            }
        });
        return;
    }
    let shared = Arc::new(Mutex::new(Shared::default()));
    spawn_ipc(port, deck, shared.clone());
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "CMDMXVIZ".into(),
                    resolution: (1440, 900).into(),
                    ..default()
                }),
                ..default()
            }),
            FrameTimeDiagnosticsPlugin::default(),
        ))
        .insert_resource(ClearColor(Color::srgb(0.01, 0.01, 0.015)))
        .insert_resource(GlobalAmbientLight {
            brightness: rig::AMBIENT,
            ..default()
        })
        .insert_resource(Link(shared))
        .insert_resource(camera::ViewDeck(deck))
        .init_resource::<Current>()
        .add_systems(Startup, (rig::setup, camera::setup))
        .add_systems(
            Update,
            (
                pull,
                rig::rebuild.run_if(resource_changed::<Current>),
                rig::pose.run_if(resource_changed::<Current>),
                rig::aim_beams.run_if(resource_changed::<Current>),
                rig::relight,
                rig::status,
                rig::labels,
                camera::drive,
                camera::keys,
            )
                .chain(),
        )
        .run();
}
