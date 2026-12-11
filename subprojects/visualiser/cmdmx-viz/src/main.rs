//! CMDMXVIZ, the 3D visualiser of CMDMX (VIS-03, 04, 10..13). A Bevy window by default; with
//! `--headless` it prints one line per event instead: `scene <json>` per change,
//! `CMDMX is not running` once per outage, `disconnected` on a drop and `status <text>` when the
//! network source's status line changes (VIS-22).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod camera;
mod net;
mod rig;
mod stagefile;
mod view;

use std::collections::HashSet;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::AssetSourceBuilder;
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;
use cmdmx_scene::{stage_for_show, Deck, Follow, Move, Scene, Stage};
use stagefile::StageFile;
use tungstenite::Message;

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn warn(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// Where the scene comes from: the daemon's IPC, or (VIS-22) a show file and the network.
pub enum Source {
    Ipc(u16),
    Net {
        show: String,
        /// VIS-31: the stage file, `--stage` or the show's name with `.mvr`.
        stage: PathBuf,
        artnet: bool,
        sacn: bool,
    },
}

/// `--ipc-port <n>`, `--deck <w>x<d>`, `--deck-height <m>`, `--headless`, `--show <file>`,
/// `--stage <file.mvr>`, `--artnet`, `--sacn`; an error names the flag.
fn args() -> Result<(Source, Deck, bool), String> {
    let (mut port, mut deck, mut height, mut headless) = (7319, None, None, false);
    let (mut show, mut stage, mut artnet, mut sacn) = (None, None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--headless" => {
                headless = true;
                continue;
            }
            "--artnet" | "--sacn" => {
                let slot = if flag == "--artnet" {
                    &mut artnet
                } else {
                    &mut sacn
                };
                *slot = Some(flag);
                continue;
            }
            _ => {}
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
            "--show" => show = Some(value?),
            "--stage" => stage = Some(value?),
            _ => return Err(format!("{flag}: unknown flag")),
        }
    }
    let deck = Deck::from_flags(deck.as_deref(), height.as_deref())?;
    let source = match show {
        Some(show) => Source::Net {
            stage: stage.map_or_else(|| stage_for_show(Path::new(&show)), PathBuf::from),
            show,
            artnet: artnet.is_some(),
            sacn: sacn.is_some(),
        },
        None => match stage.map(|_| "--stage".to_string()).or(artnet).or(sacn) {
            Some(flag) => return Err(format!("{flag}: needs --show <file>")),
            None => Source::Ipc(port),
        },
    };
    Ok((source, deck, headless))
}

/// What `follow` reports.
enum Event<'a> {
    /// No daemon to connect to (once per outage).
    Down,
    /// The scene after a change.
    Scene(&'a Scene),
    /// The connection dropped.
    Disconnected,
    /// VIS-22: the network source's status line (empty when all is well), after a change.
    Status(&'a str),
    /// VIS-31: the stage file to open, or to follow a renamed show.
    Show(Move),
}

/// VIS-03, 04: connects to the daemon (read only), keeps `scene` and reports to `on`; retries
/// once a second. Bad input is skipped and logged once per kind. Never returns.
fn follow(port: u16, deck: Deck, on: &mut (impl FnMut(Event) + ?Sized)) {
    let mut scene = Scene::new(deck);
    let mut seen = HashSet::new();
    let mut said_down = false;
    let mut stage = Follow::default();
    loop {
        match tungstenite::connect(format!("ws://127.0.0.1:{port}/")) {
            Ok((mut ws, _)) => {
                said_down = false;
                // VIS-21 (IPC-75): every line's DMX; a watch changes nothing in the show.
                let watch = r#"{"v":1,"cmd":"output.watch","view":"dmx","lines":"all"}"#;
                // VIS-31: where the shows are; read only.
                let list = r#"{"v":1,"cmd":"show.list"}"#;
                let watching =
                    ws.send(Message::text(watch)).is_ok() && ws.send(Message::text(list)).is_ok();
                while let Some(Ok(msg)) = watching.then(|| ws.read()) {
                    let Message::Text(text) = msg else { continue };
                    if let Some(m) = stage.apply(text.as_str()) {
                        on(Event::Show(m));
                    }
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
    status: String,
    generation: u64,
    /// VIS-31: the stage, and what to say about its file.
    stage: Arc<Stage>,
    stage_note: String,
    file: StageFile,
    /// The flags' deck, V1's stage without a stage file.
    v1: Deck,
}

#[derive(Resource)]
struct Link(Arc<Mutex<Shared>>);

/// The window's copy of [`Shared`], read once per frame.
#[derive(Resource, Default)]
pub struct Current {
    pub scene: Option<Scene>,
    pub connected: bool,
    /// VIS-22: what the network source says is wrong, e.g. a silent line.
    pub status: String,
    /// VIS-31: the stage and a note on its file (unreadable), said in the status line.
    pub stage: Arc<Stage>,
    pub stage_note: String,
    generation: u64,
}

/// The source thread: `run` into `shared`; a panic restarts it and never reaches the window.
fn spawn_source(shared: Arc<Mutex<Shared>>, run: impl Fn(&mut dyn FnMut(Event)) + Send + 'static) {
    std::thread::spawn(move || loop {
        let mut on = |e: Event| {
            let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let s = &mut *s;
            match e {
                Event::Show(Move::Open(p)) => {
                    let note = s.file.open(Arc::make_mut(&mut s.stage), Some(p), &s.v1);
                    s.stage_note = note;
                }
                Event::Show(Move::Rename(p)) => s.file.rename(p),
                Event::Down | Event::Disconnected => s.connected = false,
                Event::Scene(scene) => {
                    s.scene = Some(scene.clone());
                    s.connected = true;
                }
                // Only the network source has a status: it is there, whatever it says.
                Event::Status(text) => {
                    text.clone_into(&mut s.status);
                    s.connected = true;
                }
            }
            s.generation += 1;
        };
        if catch_unwind(AssertUnwindSafe(|| run(&mut on))).is_err() {
            warn("source thread panicked: restarting");
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

/// VIS-31: every quarter second, writes the stage file when a change is due; an error is said in
/// the status line and logged once.
fn spawn_saver(shared: Arc<Mutex<Shared>>) {
    std::thread::spawn(move || {
        let mut said = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let s = &mut *s;
            if !s.file.due(Instant::now()) {
                continue;
            }
            let saved = catch_unwind(AssertUnwindSafe(|| s.file.save(&s.stage)))
                .unwrap_or_else(|_| Err("stage save panicked".to_string()));
            if let Err(e) = saved {
                if said != e {
                    warn(&e);
                    said.clone_from(&e);
                }
                s.stage_note = e;
                s.generation += 1;
            }
        }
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
        // VIS-30: the unplaced row stands behind the stage's deepest deck.
        if let Some(scene) = &mut cur.scene {
            scene.set_deck(guard.stage.deck());
        }
        cur.stage = guard.stage.clone();
        cur.stage_note.clone_from(&guard.stage_note);
        cur.connected = guard.connected;
        cur.status.clone_from(&guard.status);
        cur.generation = guard.generation;
    }
}

fn main() {
    let (source, deck, headless) = match args() {
        Ok(a) => a,
        Err(e) => {
            warn(&e);
            std::process::exit(2);
        }
    };
    let run = move |on: &mut dyn FnMut(Event)| match &source {
        Source::Ipc(port) => follow(*port, deck, on),
        Source::Net {
            show,
            stage,
            artnet,
            sacn,
        } => {
            on(Event::Show(Move::Open(stage.clone())));
            net::follow(show, *artnet, *sacn, deck, on)
        }
    };
    if headless {
        run(&mut |e| match e {
            Event::Down => say("CMDMX is not running"),
            Event::Disconnected => say("disconnected"),
            Event::Status(text) => say(&format!("status {text}")),
            Event::Show(_) => {}
            Event::Scene(scene) => {
                if let Ok(json) = serde_json::to_string(scene) {
                    say(&format!("scene {json}"));
                }
            }
        });
        return;
    }
    let shared = Arc::new(Mutex::new(Shared {
        stage: Arc::new(Stage::v1(&deck)),
        v1: deck,
        ..Shared::default()
    }));
    spawn_source(shared.clone(), run);
    spawn_saver(shared.clone());
    // VIS-30: the stage's glTF models, read from memory as `stage://<file>`.
    let models = Dir::default();
    let reader = models.clone();
    let mut app = App::new();
    app.register_asset_source(
        "stage",
        AssetSourceBuilder::new(move || {
            Box::new(MemoryAssetReader {
                root: reader.clone(),
            })
        }),
    );
    app.insert_resource(rig::Models(models))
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
        );
    app.run();
}
