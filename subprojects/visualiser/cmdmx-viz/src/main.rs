//! CMDMXVIZ, the 3D visualiser of CMDMX (VIS-03, 04, 10..13). A Bevy window by default; with
//! `--headless` it prints one line per event instead: `scene <json>` per change,
//! `CMDMX is not running` once per outage, `disconnected` on a drop and `status <text>` when the
//! network source's status line changes (VIS-22). `--mvr <file>` takes patch, places, profiles and
//! stage from an MVR instead of a show file (VIS-45).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod beam;
mod camera;
mod cuts;
mod edit;
mod gobo;
mod net;
mod pictures;
mod place;
mod rig;
mod server;
mod split;
mod stagefile;
mod tools;
mod ui;
mod view;
mod wide;

use std::collections::HashSet;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::AssetSourceBuilder;
use bevy::camera::RenderTarget;
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::light::cluster::GlobalClusterSettings;
use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use camera::View;
use cmdmx_scene::{
    haze_colour, haze_density, haze_key, house_brightness, house_key, numbers_key, quality_key,
    stage_for_show, Deck, Follow, Move, Scene, Stage, HOUSE_START,
};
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
        /// VIS-45: `show` is an MVR (also the `stage`, read and never written).
        mvr: bool,
    },
}

/// `--ipc-port <n>`, `--scene-port <n>`, `--deck <w>x<d>`, `--deck-height <m>`, `--headless`, `--show <file>`,
/// `--mvr <file>`, `--stage <file.mvr>`, `--artnet`, `--sacn`, `--qlcplus-dir <fixtures folder>` (VIS-98);
/// an error names the flag. The last of the result is the QLC+ `fixtures` folder.
fn args() -> Result<(Source, Deck, bool, u16, PathBuf), String> {
    let (mut port, mut scene_port, mut deck, mut height, mut headless) =
        (7319, 7321, None, None, false);
    let (mut show, mut mvr, mut stage, mut artnet, mut sacn) = (None, None, None, None, None);
    let mut qlcplus = None;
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
            "--scene-port" => {
                let v = value?;
                scene_port = v
                    .parse()
                    .map_err(|_| format!("--scene-port: {v:?} is not a port"))?;
            }
            "--deck" => deck = Some(value?),
            "--deck-height" => height = Some(value?),
            "--show" => show = Some(value?),
            "--mvr" => mvr = Some(value?),
            "--stage" => stage = Some(value?),
            "--qlcplus-dir" => qlcplus = Some(PathBuf::from(value?)),
            _ => return Err(format!("{flag}: unknown flag")),
        }
    }
    let deck = Deck::from_flags(deck.as_deref(), height.as_deref())?;
    let source = match (show, mvr) {
        (Some(_), Some(_)) => return Err("--mvr: not with --show".into()),
        (None, Some(_)) if stage.is_some() => return Err("--stage: not with --mvr".into()),
        (None, Some(file)) => Source::Net {
            stage: PathBuf::from(&file),
            show: file,
            artnet: artnet.is_some(),
            sacn: sacn.is_some(),
            mvr: true,
        },
        (Some(show), None) => Source::Net {
            stage: stage.map_or_else(|| stage_for_show(Path::new(&show)), PathBuf::from),
            show,
            artnet: artnet.is_some(),
            sacn: sacn.is_some(),
            mvr: false,
        },
        (None, None) => match stage.map(|_| "--stage".to_string()).or(artnet).or(sacn) {
            Some(flag) => return Err(format!("{flag}: needs --show <file> or --mvr <file>")),
            None => Source::Ipc(port),
        },
    };
    let qlcplus = qlcplus.unwrap_or_else(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        pictures::default_dir(&exe, Path::is_dir)
    });
    Ok((source, deck, headless, scene_port, qlcplus))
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
    /// VIS-45: the MVR was read: open it as the stage, read only.
    Stage(PathBuf),
    /// VIS-33: the daemon says whether the assistant may change the stage.
    Assistant(bool),
}

/// VIS-46: a GDTF file's bytes; one over 100 MB is refused.
fn read_gdtf(path: &str) -> Result<Vec<u8>, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > 100_000_000 {
        return Err("larger than 100 MB".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// VIS-03, 04: connects to the daemon (read only), keeps `scene` and reports to `on`; retries
/// once a second. Bad input is skipped and logged once per kind. Never returns.
fn follow(port: u16, deck: Deck, qlcplus: &Path, on: &mut (impl FnMut(Event) + ?Sized)) {
    let mut scene = Scene::new(deck);
    let (mut seen, mut logged) = (HashSet::new(), HashSet::new());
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
                    if let Some(a) = server::assistant_allowed(text.as_str()) {
                        on(Event::Assistant(a));
                    }
                    let applied = scene.apply(text.as_str());
                    for f in applied.faults {
                        if seen.insert(f) {
                            warn(&format!("bad input skipped: {f:?}"));
                        }
                    }
                    // VIS-46: the GDTF files the daemon named, read once.
                    let files = scene.gdtf_wanted();
                    let changed = applied.changed || !files.is_empty();
                    for (key, path) in files {
                        scene.set_gdtf(&key, read_gdtf(&path));
                    }
                    // VIS-98: the QLC+ files and gobo pictures, read here, before the window sees the scene.
                    if changed {
                        pictures::fill(&mut scene, qlcplus, &mut logged);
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
    /// VIS-33: the assistant may change the stage; `inside` is set when CMDMX decides that.
    allowed: bool,
    inside: bool,
    /// VIS-32: a `camera.view` the window has yet to apply.
    view: Option<View>,
    /// VIS-34: pictures asked for, to render in the window and answer on the channel.
    snaps: Vec<(View, Answer)>,
    /// VIS-32: what is wrong with the scene server (it is off), said in the status line.
    server_note: String,
    /// VIS-38, VIS-42: what went wrong with a move, said in the status line until the next press.
    edit_note: String,
}

type Answer = SyncSender<Result<Vec<u8>, String>>;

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
    pub server_note: String,
    pub edit_note: String,
    pub allowed: bool,
    pub inside: bool,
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
                Event::Stage(p) => {
                    let note = s.file.open_read_only(Arc::make_mut(&mut s.stage), p, &s.v1);
                    s.stage_note = note;
                }
                Event::Down | Event::Disconnected => {
                    s.connected = false;
                    s.allowed = false;
                }
                Event::Assistant(a) => s.allowed = a,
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

/// VIS-31 / FIX-54: writes a change still waiting for its save when the world is cleared. It is a
/// `Drop` because winit's `applicationWillTerminate` clears the world and exits: `run()` never returns.
#[derive(Resource)]
struct QuitSave(Arc<Mutex<Shared>>);

impl Drop for QuitSave {
    fn drop(&mut self) {
        let mut s = lock(&self.0);
        let s = &mut *s;
        if !s.file.pending() {
            return;
        }
        let saved = catch_unwind(AssertUnwindSafe(|| s.file.save(&s.stage)))
            .unwrap_or_else(|_| Err("stage save panicked".to_string()));
        if let Err(e) = saved {
            warn(&e);
        }
    }
}

/// Once per frame: take the IPC thread's state when it changed; skip the frame when it is busy.
fn pull(
    link: Res<Link>,
    mut cur: ResMut<Current>,
    mut pending: ResMut<camera::PendingView>,
    mut snaps: ResMut<Snaps>,
) {
    let mut guard = match link.0.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    // Taken whatever the generation: each is done once.
    if let Some(v) = guard.view.take() {
        pending.0 = Some(v);
    }
    snaps.asked.append(&mut guard.snaps);
    if guard.generation != cur.generation {
        cur.scene = guard.scene.clone();
        // VIS-30: the unplaced row stands inside the stage's Room, else behind its deepest deck.
        if let Some(scene) = &mut cur.scene {
            scene.set_stage(&guard.stage);
        }
        cur.stage = guard.stage.clone();
        cur.stage_note.clone_from(&guard.stage_note);
        cur.connected = guard.connected;
        cur.status.clone_from(&guard.status);
        cur.server_note.clone_from(&guard.server_note);
        cur.edit_note.clone_from(&guard.edit_note);
        (cur.allowed, cur.inside) = (guard.allowed, guard.inside);
        cur.generation = guard.generation;
    }
}

/// BRD-26 / FIX-53: winit names the application menu's About, Hide and Quit after the process, so
/// this runs before winit starts.
#[cfg(target_os = "macos")]
fn name_the_process() {
    use objc2_foundation::{ns_string, NSProcessInfo};
    // SAFETY: a plain setter with a valid NSString, called first in main before winit starts.
    unsafe { NSProcessInfo::processInfo().setProcessName(ns_string!("CMDMXVIZ")) };
}

#[cfg(not(target_os = "macos"))]
fn name_the_process() {}

fn main() {
    name_the_process();
    let (source, deck, headless, scene_port, qlcplus) = match args() {
        Ok(a) => a,
        Err(e) => {
            warn(&e);
            std::process::exit(2);
        }
    };
    let inside_cmdmx = matches!(source, Source::Ipc(_));
    // VIS-64: "Light from".
    let light_from = match &source {
        Source::Ipc(_) => "CMDMX".to_string(),
        Source::Net { artnet, sacn, .. } => match (artnet, sacn) {
            (true, true) => "Art-Net, sACN",
            (true, false) => "Art-Net",
            (false, true) => "sACN",
            (false, false) => "file",
        }
        .to_string(),
    };
    let ipc_port = match &source {
        Source::Ipc(p) => Some(*p),
        Source::Net { .. } => None,
    };
    let run = move |on: &mut dyn FnMut(Event)| match &source {
        Source::Ipc(port) => follow(*port, deck, &qlcplus, on),
        Source::Net {
            show,
            stage,
            artnet,
            sacn,
            mvr,
        } => {
            if !mvr {
                on(Event::Show(Move::Open(stage.clone())));
            }
            net::follow(show, *mvr, *artnet, *sacn, deck, &qlcplus, on)
        }
    };
    if headless {
        run(&mut |e| match e {
            Event::Down => say("CMDMX is not running"),
            Event::Disconnected => say("disconnected"),
            Event::Status(text) => say(&format!("status {text}")),
            Event::Show(_) | Event::Stage(_) | Event::Assistant(_) => {}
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
        inside: inside_cmdmx,
        ..Shared::default()
    }));
    spawn_source(shared.clone(), run);
    spawn_saver(shared.clone());
    // VIS-32: the scene server; without it (its port is taken) the window runs on and says so.
    match server::listen(scene_port) {
        Ok(listener) => server::serve(listener, shared.clone(), render(shared.clone())),
        Err(e) => {
            let why = match e.kind() {
                std::io::ErrorKind::AddrInUse => "is in use".to_string(),
                _ => e.to_string(),
            };
            lock(&shared).server_note = format!("Scene server off: port {scene_port} {why}");
        }
    }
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
            beam::BeamPlugin,
            cuts::CutPlugin,
            wide::WidePlugin,
        ))
        .insert_resource(ClearColor(Color::srgb(0.01, 0.01, 0.015)))
        .insert_resource(GlobalAmbientLight {
            brightness: house_brightness(HOUSE_START),
            ..default()
        })
        .insert_resource(QuitSave(shared.clone()))
        .insert_resource(Link(shared))
        .insert_resource(ui::LightFrom(light_from))
        .init_resource::<ui::Inspect>()
        .insert_resource(camera::ViewDeck(deck))
        .insert_resource(edit::Port(ipc_port))
        .init_resource::<edit::Edit>()
        .init_resource::<ui::Over>()
        .init_resource::<ui::InspectorScroll>()
        .init_resource::<ui::Typing>()
        .init_resource::<ui::Import>()
        .init_resource::<tools::Tools>()
        .init_resource::<tools::Aim>()
        .init_resource::<Current>()
        .init_resource::<camera::PendingView>()
        .init_resource::<Snaps>()
        .add_systems(PreStartup, gobo::setup)
        .add_systems(
            Update,
            gobo::dress.after(rig::aim_beams).before(rig::relight),
        )
        .add_systems(
            Update,
            cuts::cut
                .after(rig::aim_beams)
                .before(rig::relight)
                .run_if(resource_changed::<Current>),
        )
        .add_systems(
            Startup,
            (
                rig::setup,
                camera::setup,
                split::setup,
                banner,
                edit::gizmos_on_top,
                ui::setup,
                edit::readout_setup,
                tools::setup,
                light_lists,
            ),
        )
        .add_systems(
            Update,
            (
                pull,
                ui::over,
                ui::scroll,
                edit::run,
                rig::rebuild.run_if(resource_changed::<Current>),
                rig::pose.run_if(resource_changed::<Current>),
                rig::aim_beams.run_if(resource_changed::<Current>),
                rig::relight,
                rig::status,
                rig::labels,
                edit::outline,
                edit::readout,
                operator,
                camera::drive,
                camera::keys,
                snapshot,
                ui::click,
                ui::remove,
                ui::typing_keys,
                ui::sync,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                split::place.after(pull).before(ui::over),
                split::restore.after(split::place).before(ui::over),
                split::apply.after(camera::drive),
                split::chrome,
                split::menu,
                split::grids,
            ),
        )
        .add_systems(
            Update,
            (
                (tools::keys, tools::aim, tools::commit)
                    .chain()
                    .after(ui::scroll)
                    .before(edit::run),
                (tools::ghost, tools::pointer, tools::hint).after(tools::aim),
            ),
        )
        .add_systems(
            Update,
            (ui::sidebar, house_light.run_if(resource_changed::<Current>)).after(pull),
        )
        .add_plugins(fog);
    // FIX-60: Bevy's default font is a subset without "—", "…", "·" and "°"; every text without a font of its own
    // takes the font at the default id, so one font with them goes there (SIL OFL 1.1, `fonts/OFL.txt`).
    let font = Font::from_bytes(include_bytes!("../fonts/AtkinsonHyperlegible-Bold.ttf").to_vec());
    // VIS-63: the sidebar's icons come from a font of their own (ISC, `fonts/Lucide-LICENSE.txt`).
    let icons = Font::from_bytes(include_bytes!("../fonts/Lucide.ttf").to_vec());
    let icons = app.world_mut().resource_mut::<Assets<Font>>().add(icons);
    app.insert_resource(ui::IconFont(icons));
    if let Err(e) = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), font)
    {
        eprintln!("cmdmx-viz: the window's font: {e:?}");
    }
    app.run();
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// VIS-34: a picture by way of the window: puts the request in `shared` and waits for the answer.
fn render(shared: Arc<Mutex<Shared>>) -> server::Render {
    Arc::new(move |view| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        lock(&shared).snaps.push((view, tx));
        rx.recv_timeout(Duration::from_secs(4))
            .map_err(|_| "the window did not render the picture".to_string())?
    })
}

/// VIS-33: the banner shown while the assistant may change the stage.
#[derive(Component)]
struct Banner;

fn banner(mut commands: Commands) {
    commands.spawn((
        Banner,
        Text::new("Assistant may change the stage"),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.75, 0.3)),
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(ui::SIDEBAR_WIDTH + 8.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// **A** lets the assistant change the stage (on its own only: inside CMDMX the daemon decides);
/// ⌘Z and ⇧⌘Z undo and redo; the banner follows `allowed`.
fn operator(
    keys: Res<ButtonInput<KeyCode>>,
    link: Res<Link>,
    cur: Res<Current>,
    typing: Res<ui::Typing>,
    mut banner: Single<&mut Visibility, With<Banner>>,
) {
    if keys.just_pressed(KeyCode::KeyA) && !cur.inside && !typing.active() {
        let mut s = lock(&link.0);
        s.allowed = !s.allowed;
        s.generation += 1;
    }
    // VIS-65: **N** shows the numbers over the placed fixtures.
    if keys.just_pressed(KeyCode::KeyN) && numbers_key('n', typing.active()) {
        server::numbers(&link.0);
    }
    // VIS-83: **B** switches the beam quality.
    if keys.just_pressed(KeyCode::KeyB) && quality_key('b', typing.active()) {
        server::quality(&link.0);
    }
    let held = |k: [KeyCode; 2]| keys.any_pressed(k);
    // VIS-77: `{` and `}` are ⇧`[` and ⇧`]`: with Shift the haze, without it the house light.
    let shifted = held([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for (code, plain, brace) in [
        (KeyCode::BracketLeft, '[', '{'),
        (KeyCode::BracketRight, ']', '}'),
    ] {
        if !keys.just_pressed(code) {
            continue;
        }
        if shifted {
            if let Some(up) = haze_key(brace, typing.active()) {
                server::haze(&link.0, up);
            }
        } else if let Some(up) = house_key(plain, typing.active()) {
            server::house(&link.0, up);
        }
    }
    let command = held([KeyCode::SuperLeft, KeyCode::SuperRight])
        || held([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if command && keys.just_pressed(KeyCode::KeyZ) && !typing.active() {
        let shift = held([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        server::step(&link.0, !shift);
    }
    let want = if cur.allowed {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **banner != want {
        **banner = want;
    }
}

/// FIX-119: the slices a view's light lists start with. The test show of 62 fixtures (206 cells and beams) asked for
/// 8192; twice that. Costs 12 bytes a slice: 192 KiB a view.
const Z_SLICE_LIST_START: usize = 16384;
/// FIX-119: the indices a view's light lists start with. The test show asked for 262144; twice that. Costs 4 bytes
/// an index: 2 MiB a view.
const INDEX_LIST_START: usize = 524_288;

/// VIS-34, FIX-119: Bevy grows a view's light lists while it draws, which may corrupt a few frames, and a snapshot's
/// camera is new each time. So every view starts with lists a large rig fits in.
fn light_lists(mut settings: ResMut<GlobalClusterSettings>) {
    if let Some(gpu) = settings.gpu_clustering.as_mut() {
        gpu.initial_z_slice_list_capacity = Z_SLICE_LIST_START;
        gpu.initial_index_list_capacity = INDEX_LIST_START;
    }
}

/// VIS-60: the ambient light follows the stage's house level.
fn house_light(cur: Res<Current>, mut ambient: ResMut<GlobalAmbientLight>) {
    let want = house_brightness(cur.stage.house());
    if ambient.brightness != want {
        ambient.brightness = want;
    }
}

/// VIS-68, FIX-103: the fog runs after `split::apply`, so a view that changes type has its own fog in that frame.
fn fog(app: &mut App) {
    app.add_systems(Update, haze_fog.after(split::apply));
}

/// VIS-76: the fog follows the stage's haze and house level (every camera, a snapshot's too).
fn haze_fog(cur: Res<Current>, mut fogs: Query<(&mut DistanceFog, &Projection)>) {
    let haze = haze_density(cur.stage.haze());
    let [r, g, b] = haze_colour(cur.stage.house());
    let colour = Color::linear_rgb(r, g, b);
    for (mut f, proj) in &mut fogs {
        // VIS-68: an orthographic camera stands 100 m back; fog would grey the picture out.
        let density = if matches!(proj, Projection::Orthographic(_)) {
            0.0
        } else {
            haze
        };
        let same = matches!(f.falloff, FogFalloff::Exponential { density: d } if d == density);
        if !same || f.color != colour {
            f.falloff = FogFalloff::Exponential { density };
            f.color = colour;
        }
    }
}

/// The size of a snapshot.
const SNAP: (u32, u32) = (1280, 720);
/// Frames a snapshot's camera renders before it is captured: shaders and models are ready.
const SNAP_WAIT: u8 = 5;

#[derive(Resource, Default)]
struct Snaps {
    asked: Vec<(View, Answer)>,
    live: Vec<(Entity, Handle<Image>, u8, Answer)>,
}

fn png(image: &Image) -> Result<Vec<u8>, String> {
    let rgb = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    rgb.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// VIS-34: each asked picture gets a camera of its own that renders to an image; a few frames
/// later it is captured, encoded and answered, and the camera goes.
fn snapshot(
    mut commands: Commands,
    mut snaps: ResMut<Snaps>,
    mut images: ResMut<Assets<Image>>,
    deck: Res<camera::ViewDeck>,
    split: Res<split::Split>,
    main: Query<(
        &split::ViewCam,
        &Transform,
        &Projection,
        &bevy::camera::visibility::RenderLayers,
    )>,
) {
    let snaps = &mut *snaps;
    for (view, tx) in snaps.asked.drain(..) {
        // VIS-34, VIS-69: `current` is the current view, as it looks, orthographic included.
        let current = main.iter().find(|m| m.0 .0 == split.views.current());
        let orbit = camera::Orbit::of(view, &deck.0);
        let at = orbit.map_or(current.map_or(Transform::IDENTITY, |m| *m.1), |o| o.pose());
        let target = Image::new_target_texture(SNAP.0, SNAP.1, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(target);
        let mut cam = commands.spawn((
            camera::SnapCam,
            camera::rig_camera(at),
            RenderTarget::Image(handle.clone().into()),
        ));
        if let (None, Some(m)) = (orbit, current) {
            cam.insert((m.2.clone(), m.3.clone()));
        }
        let cam = cam.id();
        snaps.live.push((cam, handle, SNAP_WAIT, tx));
    }
    let mut waiting = Vec::new();
    for (cam, handle, wait, tx) in snaps.live.drain(..) {
        if wait > 0 {
            waiting.push((cam, handle, wait - 1, tx));
            continue;
        }
        commands.spawn(Screenshot::image(handle)).observe(
            move |captured: On<ScreenshotCaptured>, mut commands: Commands| {
                let _ = tx.send(png(&captured.image));
                commands.entity(cam).despawn();
            },
        );
    }
    snaps.live = waiting;
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use cmdmx_scene::ViewType;

    fn truss() -> cmdmx_scene::Part {
        serde_json::from_str(
            r#"{"id":"00000000-0000-4000-8000-000000000054","name":"T","kind":"Truss","at":{"x":0,"y":0,"z":4.5},"length":10}"#,
        )
        .unwrap()
    }

    /// FIX-119: Bevy starts each view's light lists small and grows them while it draws, and a snapshot's camera is
    /// new each time. The 62 fixtures of the test show asked for 8192 and 262144; twice that is the start.
    #[test]
    fn vis_34_a_views_light_lists_start_large_enough_for_a_large_rig() {
        use bevy::light::cluster::{GlobalClusterGpuSettings, GlobalClusterSettings};
        let started = |gpu_clustering| {
            let mut app = App::new();
            app.insert_resource(GlobalClusterSettings {
                supports_storage_buffers: true,
                clustered_decals_are_usable: true,
                gpu_clustering,
                max_uniform_buffer_clusterable_objects: 204,
                view_cluster_bindings_max_indices: 16384,
            });
            app.add_systems(Startup, light_lists);
            app.update();
            let s = app.world().resource::<GlobalClusterSettings>();
            s.gpu_clustering.map(|g| {
                (
                    g.initial_z_slice_list_capacity,
                    g.initial_index_list_capacity,
                )
            })
        };
        let bevys = GlobalClusterGpuSettings {
            initial_z_slice_list_capacity: 1024,
            initial_index_list_capacity: 65536,
        };
        let (z, index) = started(Some(bevys)).unwrap();
        assert!(z >= 2 * 8192, "{z}");
        assert!(index >= 2 * 262_144, "{index}");
        assert_eq!(
            started(None),
            None,
            "clustering on the CPU has no lists to start"
        );
    }

    /// FIX-103: without an order of their own, which of two systems runs first hangs on how they were added: try both ways.
    #[test]
    fn vis_68_a_view_has_its_own_fog_in_the_frame_it_changes_type() {
        use bevy::camera::visibility::RenderLayers;
        let deck = Deck::default();
        for fog_first in [true, false] {
            let mut app = App::new();
            if fog_first {
                app.add_plugins(fog).add_systems(Update, split::apply);
            } else {
                app.add_systems(Update, split::apply).add_plugins(fog);
            }
            app.init_resource::<Current>()
                .insert_resource(split::Split::new(&deck));
            let haze = haze_density(app.world().resource::<Current>().stage.haze());
            assert!(haze > 0.0, "a new stage has haze");
            app.world_mut()
                .spawn((Window::default(), bevy::window::PrimaryWindow));
            let view = app
                .world_mut()
                .spawn((
                    split::ViewCam(0),
                    camera::rig_camera(Transform::IDENTITY),
                    RenderLayers::layer(0),
                ))
                .id();
            for (ty, want) in [
                (ViewType::Perspective, haze),
                (ViewType::Front, 0.0),
                (ViewType::Perspective, haze),
            ] {
                (app.world_mut().resource_mut::<split::Split>()).set_type(0, ty, &deck, &[]);
                app.update();
                let of = app.world().entity(view);
                let ortho = matches!(of.get::<Projection>(), Some(Projection::Orthographic(_)));
                assert_eq!(ortho, ty.ortho(), "{ty:?}: the view itself");
                let density = match of.get::<DistanceFog>().unwrap().falloff {
                    FogFalloff::Exponential { density } => density,
                    _ => f32::NAN,
                };
                assert_eq!(density, want, "{ty:?}, fog first: {fog_first}");
            }
        }
    }

    /// FIX-53: winit names the application menu's About, Hide and Quit after the process.
    #[cfg(target_os = "macos")]
    #[test]
    fn brd_26_the_application_menu_says_cmdmxviz() {
        name_the_process();
        let name = objc2_foundation::NSProcessInfo::processInfo().processName();
        assert_eq!(name.to_string(), "CMDMXVIZ");
    }

    #[test]
    fn vis_31_a_change_still_due_is_written_on_quit() {
        let dir = std::env::temp_dir().join(format!("cmdmxviz-{}-quit", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Kerk.mvr");
        let shared = Arc::new(Mutex::new(Shared::default()));
        {
            let mut g = shared.lock().unwrap();
            let s = &mut *g;
            s.file.open(
                Arc::make_mut(&mut s.stage),
                Some(path.clone()),
                &Deck::default(),
            );
        }
        // Nothing changed: quitting writes nothing.
        drop(QuitSave(Arc::clone(&shared)));
        assert!(!path.exists());
        {
            let mut g = shared.lock().unwrap();
            Arc::make_mut(&mut g.stage).add(truss(), None).unwrap();
            g.file.changed(Instant::now());
        }
        // ⌘Q, or CMDMX quitting (UI-101), well within the few seconds before the save is due:
        // winit clears Bevy's world, so the resource is dropped.
        drop(QuitSave(Arc::clone(&shared)));
        let saved = Stage::from_mvr(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.parts().len(), 2, "the change is on disk");
        assert!(
            !shared
                .lock()
                .unwrap()
                .file
                .due(Instant::now() + stagefile::SAVE_AFTER),
            "and no longer due"
        );
    }
}
