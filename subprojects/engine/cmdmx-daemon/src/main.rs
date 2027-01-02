//! cmdmx-daemon — the CMDMX engine process.
//!
//! Runs the deterministic core at 40 Hz with a demo patch and sends each line to the output
//! nodes of the show (Art-Net, sACN, ENTTEC Pro serial), each node on its own thread (OUT-11,
//! OUT-29). Node states reach the app in the snapshot and the `outputs` delta (OUT-33).
//! MIDI runs on its own thread too (VS7-02): the tick only drains its events and sends feedback.
//!
//! Usage: `cmdmx-daemon [--ticks N] [--no-artnet] [--no-sacn] [--no-serial] [--ipc-port N]
//!        [--rdm-node-port N]
//!        [--demo] [--qlcplus-dir PATH] [--profiles-dir PATH] [--show-dir PATH]`.
//! The output nodes live in the show (set over `output.*`); the `--no-*` flags only keep a
//! kind from sending this run (OUT-32).
//! `--ticks N` exits after N ticks (CI smoke test), otherwise runs until killed.
//! The app talks to the daemon over WebSocket on `--ipc-port` (default 7319);
//! `--demo` lets fader 1 breathe. The demo show (IPC-09, IPC-14) has eight dimmers on
//! faders 1..8 plus the church rig (RGBW washes, RGBW, RGB+Lime and RGB pars, front spots)
//! and its groups; the programmer travels over the same socket (IPC-10..13, IPC-18), and so do the
//! patch commands (PAT-09).
//! The fixture library (LIB-12..14) is indexed on its own thread at start-up from `--qlcplus-dir`
//! (default: the bundled `vendor/qlcplus/fixtures`) and `--profiles-dir` (default
//! `~/Library/Application Support/CMDMX/profiles`); output never waits for it.
//! The daemon always runs a show (SHW-09..15): it opens the last one from `--show-dir` (default
//! `~/Documents/CMDMX/Shows`, `state.json` beside the app support files, or inside
//! `--show-dir` when that is given), autosaves it on a saver thread and switches on `show.*`.
//! Generic MIDI control (CTL-*): mapping files in `--show-dir`/control (default beside
//! `state.json`), devices enabled over `control.*`; their commands run like the app's (CTL-06).
//! OSC (VS7-03) is the same layer over a UDP socket on its own thread (`osc_io`): off until
//! `control.osc` enables it (CTL-35), feedback goes to the senders heard and the listed clients.
//! Stream Decks (VS7-06) are devices on this layer: `deck_io` drives them over USB HID on a
//! `deck` thread (key images, brightness, reports); SIGINT and SIGTERM blank them before exit.
//! The Mac is kept awake with an IOKit power assertion held until exit (OUT-38, OUT-39).
//! Edit commands run through the undo history (UNDO-01..04, IPC-30/31); open and new empty it.

mod artnet_out;
mod assistant;
/// AST-03: the builder of the assistant's list, tested here against the real parser.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../cmdmx-mcp/list.rs"]
mod assistant_list;
mod control;
mod deck_io;
mod easy_feed;
mod images;
mod ipc;
mod library;
mod link;
mod live;
mod media;
mod midi_io;
mod migrate;
mod osc_io;
mod output;
mod power;
mod preview;
mod rdm;
mod remote;
mod sacn_out;
mod serial_out;
mod shows;
mod sound;
mod undimmed;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use cmdmx_core::engine::{Engine, Settings, ALL_GROUPS};
use cmdmx_core::patch::Fixture;
use cmdmx_core::playback::Playback;
use cmdmx_core::profile::Profile;
use cmdmx_core::programmer::Item;
use cmdmx_core::undo::{Author, History};
use cmdmx_core::CoreError;
const TICK: Duration = Duration::from_millis(25);
/// The Art-Net UDP port; real nodes answer RDM here.
const ARTNET_PORT: u16 = 6454;

fn main() {
    let cli = match parse_args(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("cmdmx-daemon: {e}");
            eprint!("{USAGE}");
            std::process::exit(2);
        }
    };
    if cli.help {
        print!("{USAGE}");
        return;
    }
    let ticks_limit = cli.ticks;
    // BRD-08: move the data folders of the old product name before anything reads them.
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let migration_warnings = migrate::run(&home, cli.show_dir_flag, cli.profiles_dir_flag);
    // SHW-10: the last show, else Demo; a refused show is reported, never written.
    let shows = Arc::new(
        shows::Shows::new(cli.show_dir.clone(), cli.state_file.clone())
            .with_trash(cli.trash_dir.clone())
            .with_media_dir(cli.media_dir.clone()),
    );
    let opened = shows.start(
        || {
            demo_engine().unwrap_or_else(|e| {
                eprintln!("cmdmx-daemon: cannot build demo engine: {e}");
                std::process::exit(2);
            })
        },
        &shows::iso_utc(SystemTime::now()),
    );
    // The first client to connect gets these right after its snapshot.
    let mut pending = migration_warnings;
    pending.extend(opened.warnings);
    for w in &pending {
        eprintln!("warning: {w}");
    }
    // OUT-38: keep the Mac awake before the first tick and any output node.
    power::keep_awake(power::hold, &mut pending);
    eprintln!("show: {}", opened.name);
    if let Err(e) = shows.remember(&opened.name) {
        eprintln!("warning: cannot remember the open show: {e}");
    }
    let mut engine = opened.engine;
    // CTL-23, 08: the mapping files and the devices; the MIDI thread runs without any of them.
    let (mut control, warnings) =
        control::Control::load(cli.control_dir.clone(), cli.state_file.clone());
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    pending.extend(warnings);
    let (midi_events, midi_in) = std::sync::mpsc::channel();
    let midi_out = match midi_io::spawn(midi_events) {
        Ok(tx) => Some(tx),
        Err(e) => {
            eprintln!("warning: MIDI is off: {e}");
            pending.push(format!("MIDI is off: {e}"));
            None
        }
    };
    let (deck_events, deck_in) = std::sync::mpsc::channel();
    let deck_out = match deck_io::spawn(deck_events) {
        Ok(tx) => Some(tx),
        Err(e) => {
            eprintln!("warning: Stream Decks are off: {e}");
            pending.push(format!("Stream Decks are off: {e}"));
            None
        }
    };
    quit_on_signals();
    let (osc_events, osc_in) = std::sync::mpsc::channel();
    let osc_out = match osc_io::spawn(osc_events) {
        Ok(tx) => Some(tx),
        Err(e) => {
            eprintln!("warning: OSC is off: {e}");
            pending.push(format!("OSC is off: {e}"));
            None
        }
    };
    // The port the OSC thread was last told to listen on (`None` = not told yet).
    let mut osc_told: Option<Option<u16>> = None;
    // OUT-29: the show's nodes, kept running; reconciled again after every drain of events.
    let mut outputs = output::Outputs::new(cli.kill, Box::new(output::spawn_node));
    outputs.reconcile(engine.nodes());
    // SHW-23: the open show's file and its stamp.
    shows.set_open(&opened.name, opened.stamp);
    let mut autosave =
        shows::Autosave::new(shows.path(&opened.name), opened.meta, opened.show, 0.0);
    let (jobs, saved) = match shows::spawn_saver(Arc::clone(&shows)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cmdmx-daemon: cannot start the saver thread: {e}");
            std::process::exit(2);
        }
    };

    // ZON-12, 13: the media helper and the workers that copy files for the library.
    let media_helper_cmd = vec![cli
        .media_helper
        .clone()
        .unwrap_or_else(|| {
            default_media_helper(
                std::env::current_exe().ok().as_deref(),
                Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app")),
            )
        })
        .to_string_lossy()
        .into_owned()];
    let mut media_helper = media::Helper::new(
        media_helper_cmd.clone(),
        std::env::temp_dir().join(format!("cmdmx-media-{}", std::process::id())),
        cli.media_dir.clone(),
    );
    let mut ndi_finder = media::NdiFinder::new(media_helper_cmd.clone());
    let (media_tx, media_done) = std::sync::mpsc::channel::<Worked>();
    // MED-02, 06: the open show's number (results of an earlier show are dropped), whether its
    // missing files were searched for, and what was handed to a worker or written already.
    let mut show_gen: u64 = 0;
    let mut resolved = false;
    let mut still_tried: std::collections::HashSet<(cmdmx_core::zone::MediaId, String)> =
        Default::default();
    let mut write_tried: std::collections::HashSet<cmdmx_core::zone::MediaId> = Default::default();
    spawn_resolve(
        &engine,
        &shows,
        &opened.name,
        &cli.media_dir,
        show_gen,
        &media_tx,
    );

    // IPC-01: a bound port that is already taken most likely means another daemon runs.
    let library: ipc::SharedLibrary = Default::default();
    // OUT-44: the RDM device list; the client threads plan `patch.rdm` from it, the worker fills it.
    let rdm_devices: rdm::SharedDevices = Default::default();
    let mut rdm: Option<rdm::Rdm> = None;
    // IPC-50: live state only, not saved and not touched by a show switch.
    let mut lock = ipc::Lock::load(shows.state_file());
    // AST-04, AST-05: live state only, off at every start; `allowed` is mirrored for the client threads.
    let assistant_allowed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut assistant_clients: u32 = 0;
    // The tick's clock; the client threads stamp taps and buttons on it (IPC-25).
    let started = Instant::now();
    // TML-16..18: the helper that plays a timeline's song, the same program with `--sound`.
    let mut sound = sound::Sound::load(
        media_helper_cmd.clone(),
        cli.media_dir.clone(),
        shows.state_file().to_path_buf(),
        started,
    );
    let (events, ipc_addr, ipc_ctx) = match ipc::spawn_server_with(
        cli.ipc_port,
        library.clone(),
        Arc::clone(&shows),
        started,
        lock.flag(),
        Arc::clone(&assistant_allowed),
        Arc::clone(&rdm_devices),
    ) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cmdmx-daemon: cannot open IPC port {}: {e}", cli.ipc_port);
            std::process::exit(2);
        }
    };
    eprintln!("ipc: listening on ws://{ipc_addr}");
    // LIB-13: index the library in the background; until it is stored, requests get "loading".
    let (qlcplus_dir, profiles_dir) = (cli.qlcplus_dir.clone(), cli.profiles_dir.clone());
    let loading = Arc::clone(&library);
    let loader = std::thread::Builder::new()
        .name("library-load".into())
        .spawn(move || {
            // A panic while reading the bundled set must not leave the library "loading" forever.
            let loaded = std::panic::catch_unwind(|| {
                library::Library::load(Some(&qlcplus_dir), &profiles_dir)
            })
            .unwrap_or_else(|_| {
                eprintln!("library: loading the QLC+ set panicked; user profiles only");
                library::Library::load(None, &profiles_dir)
            });
            let (lib, warnings) = loaded;
            for w in warnings {
                eprintln!("library: warning: {w}");
            }
            eprintln!("library: {} profiles", lib.len());
            if let Ok(mut slot) = loading.write() {
                *slot = Some(lib);
            }
        });
    if let Err(e) = loader {
        eprintln!("library: cannot start the loader thread: {e}");
    }
    let mut clients = ipc::Clients::default();
    // RMT-01: the saved login and, when it was on, the listener.
    let (mut remote, remote_warnings) = remote::Remote::load(shows.state_file().to_path_buf());
    for w in &remote_warnings {
        eprintln!("warning: {w}");
    }
    pending.extend(remote_warnings);
    // LNK-01: the same for the network listener.
    let (mut link, link_warnings) =
        link::Link::load(shows.state_file().to_path_buf(), ipc_ctx.clone());
    for w in &link_warnings {
        eprintln!("warning: {w}");
    }
    pending.extend(link_warnings);
    let (library_tx, library_warnings) = std::sync::mpsc::channel::<String>();
    let mut history = History::default();
    // IPC-31: tells one start of the daemon from another.
    let run_id: Arc<str> = uuid_v4().into();
    let mut published = ipc::Published::new(&engine, outputs.statuses(), &autosave.state());
    // IPC-31: the snapshot carries the run; no `undo` delta until something is done.
    let _ = published.undo_delta(&undo_info(&history, &run_id));
    let mut feed = live::Feed::new(&engine);
    let mut timeline_feed = live::PositionFeed::new(&engine);
    let mut timecode_feed = live::TimecodeFeed::new(sound.info());
    let mut watchers = live::Watchers::default();
    let mut previews = preview::Previews::default();

    eprintln!("cmdmx-daemon 0.1.0 — 40 Hz tick loop running.");
    let mut next = started;
    let mut tick: u64 = 0;
    let mut last_report = started;
    let mut last_printed: Vec<(u16, u8)> = Vec::new();
    let mut last_blind = false;
    let mut last_editing: Option<ipc::EditingInfo> = None;
    // PAT-54: what was reported about lamps blackout cannot darken, and whether to look again.
    let mut undimmed_reported = undimmed::Found::new();
    let mut undimmed_check = true;
    // Raised by an open or a new show, not by Save As: the same lamps keep the message on its way.
    let mut undimmed_gen: u64 = 0;

    loop {
        let now = started.elapsed().as_secs_f64();
        let wall = shows::iso_utc(SystemTime::now());
        // IPC-07: commands and new clients are drained here, never waited for.
        while let Ok(event) = events.try_recv() {
            undimmed_check = true;
            // IPC-31: whose steps these are; an untagged event is this Mac's app.
            let (author, event) = match event {
                ipc::Event::From(author, event) => (author, *event),
                event => (Author::App, event),
            };
            history.set_author(author);
            // AST-05, AST-07: an assistant's command is the app's from here on, once it is allowed;
            // its log line is printed below once the engine ran it without a refusal.
            let mut assistant_line = None;
            let event = match event {
                ipc::Event::AssistantCommand { cmd, line } => {
                    if !lock.is_on()
                        && !assistant_allowed.load(std::sync::atomic::Ordering::Relaxed)
                        && !lets_go(&engine, &cmd)
                    {
                        warn(&mut clients, ipc::NOT_ALLOWED);
                        continue;
                    }
                    assistant_line = Some(line);
                    ipc::Event::Command(cmd)
                }
                other => other,
            };
            // IPC-50: the lock first; while it is on, everything that changes something is refused.
            match &event {
                ipc::Event::Command(ipc::Command::LockSet { on, code }) => {
                    if let Err(e) =
                        set_lock(&mut lock, &mut control, &mut clients, *on, code.as_deref())
                    {
                        warn(&mut clients, e);
                    }
                    continue;
                }
                // RMT-01: the login and Off come from the app and pass the lock.
                ipc::Event::Remote(_) | ipc::Event::Link(_) | ipc::Event::LinkClient(_) => {}
                // IPC-53: the release of a held button passes.
                ipc::Event::Command(c) if lock.is_on() && lets_go(&engine, c) => {}
                ipc::Event::Command(_)
                | ipc::Event::ProfileSave { .. }
                | ipc::Event::ShowOpened(_)
                | ipc::Event::Merge { .. }
                | ipc::Event::ImportMvr { dry_run: false, .. }
                    if lock.is_on() =>
                {
                    warn(&mut clients, ipc::LOCKED);
                    continue;
                }
                _ => {}
            }
            let result = match event {
                ipc::Event::Connected(tx) => {
                    clients.add(
                        tx,
                        &ipc::snapshot_with_assistant(
                            &engine,
                            outputs.statuses(),
                            &autosave.state(),
                            &undo_info(&history, &run_id),
                            &control.snapshot(),
                            clients.messages(),
                            lock.is_on(),
                            &remote.info(),
                            &link.info(),
                            &sound.info(),
                            lock.code_saved(),
                            (
                                assistant_allowed.load(std::sync::atomic::Ordering::Relaxed),
                                assistant_clients,
                            ),
                        ),
                    );
                    for w in std::mem::take(&mut pending) {
                        clients.warning(&w);
                    }
                    Ok(())
                }
                ipc::Event::Warning(e) => {
                    warn(&mut clients, &e);
                    continue;
                }
                // AST-04
                ipc::Event::Assistant(up) => {
                    assistant_clients = if up {
                        assistant_clients.saturating_add(1)
                    } else {
                        assistant_clients.saturating_sub(1)
                    };
                    clients.broadcast(&ipc::assistant_delta(
                        assistant_allowed.load(std::sync::atomic::Ordering::Relaxed),
                        assistant_clients,
                    ));
                    continue;
                }
                // AST-05: the lock check above already refused it while locked.
                ipc::Event::Command(ipc::Command::AssistantAllow { on }) => {
                    assistant_allowed.store(on, std::sync::atomic::Ordering::Relaxed);
                    clients.broadcast(&ipc::assistant_delta(on, assistant_clients));
                    continue;
                }
                // IPC-65: the lock check above already refused it while locked.
                ipc::Event::Command(ipc::Command::LockSaveCode { code }) => {
                    match lock.save(code) {
                        Ok(()) => {}
                        Err(e) => warn(&mut clients, &e),
                    }
                    clients.broadcast(&ipc::lock_code_saved_delta(lock.code_saved()));
                    continue;
                }
                // RMT-01, 02: a refused start is a warning for the app.
                ipc::Event::Remote(req) => {
                    if let Some(w) = remote.request(req) {
                        warn(&mut clients, &w);
                    }
                    continue;
                }
                // LNK-01, 05
                ipc::Event::Link(req) => {
                    if let Some(w) = link.request(req) {
                        warn(&mut clients, &w);
                    }
                    continue;
                }
                // LNK-04: a network client logged in or went.
                ipc::Event::LinkClient(ev) => {
                    if let Some(text) = link.client(ev) {
                        clients.notice(&text);
                    }
                    continue;
                }
                // CTL-40: a refusal is a warning for every client, like a failed command.
                ipc::Event::Command(ipc::Command::Control(req)) => {
                    if let Err(e) = control.request(req) {
                        warn(&mut clients, &e);
                    }
                    continue;
                }
                // ZON-12: a 2 GB copy never holds up the tick; the worker answers on `media_done`.
                ipc::Event::Command(ipc::Command::MediaImport { paths, timeline }) => {
                    let (dir, helper, tx, show) = (
                        cli.media_dir.clone(),
                        media_helper_cmd.clone(),
                        media_tx.clone(),
                        show_gen,
                    );
                    std::thread::spawn(move || {
                        let (added, warnings) = media::import_many(&paths, &dir, &helper);
                        for w in warnings {
                            drop(tx.send(Worked::Command(author, Err(w))));
                        }
                        if !added.is_empty() {
                            drop(tx.send(Worked::Imported(author, show, added, timeline)));
                        }
                    });
                    continue;
                }
                ipc::Event::Command(ipc::Command::MediaReplace { media, path }) => {
                    if !engine.media().iter().any(|m| m.id == media) {
                        warn(&mut clients, &format!("media {media} (not in the show)"));
                        continue;
                    }
                    let (dir, helper, tx) = (
                        cli.media_dir.clone(),
                        media_helper_cmd.clone(),
                        media_tx.clone(),
                    );
                    std::thread::spawn(move || {
                        let (mut added, warnings) = media::import_many(&[path], &dir, &helper);
                        for w in warnings {
                            drop(tx.send(Worked::Command(author, Err(w))));
                        }
                        if let Some(new) = added.pop() {
                            let cmd = ipc::Command::MediaReplaced { media, new };
                            drop(tx.send(Worked::Command(author, Ok(cmd))));
                        }
                    });
                    continue;
                }
                ipc::Event::Command(ipc::Command::MediaRelink { media, path }) => {
                    match engine.media().iter().find(|m| m.id == media).cloned() {
                        Some(m) => {
                            let (dir, tx) = (cli.media_dir.clone(), media_tx.clone());
                            std::thread::spawn(move || {
                                let r = media::relink(&m, Path::new(&path), &dir)
                                    .map(|file| ipc::Command::MediaRelinked { media, file });
                                drop(tx.send(Worked::Command(author, r)));
                            });
                        }
                        None => warn(&mut clients, &format!("media {media} (not in the show)")),
                    }
                    continue;
                }
                // OUT-45: a live SET goes to the worker; a refusal is a warning. Locked: refused above.
                ipc::Event::Command(ipc::Command::Rdm { uid, set }) => {
                    match rdm_worker(&mut rdm, &cli, &rdm_devices) {
                        Ok(w) => w.set(uid, set),
                        Err(e) => warn(&mut clients, &e),
                    }
                    continue;
                }
                // OUT-44: an ask, answered to the asker once the worker is done; passes the lock.
                ipc::Event::RdmDiscover { node, reply } => {
                    let asked = rdm_targets(&engine, node, cli.rdm_node_port).and_then(
                        |(targets, warnings)| {
                            let w = rdm_worker(&mut rdm, &cli, &rdm_devices)?;
                            for m in warnings {
                                warn(&mut clients, &m);
                            }
                            w.discover(targets, node, reply);
                            Ok(())
                        },
                    );
                    if let Err(e) = asked {
                        warn(&mut clients, &e);
                    }
                    continue;
                }
                ipc::Event::ControlMapping { name, reply } => {
                    drop(reply.try_send(control.mapping_reply(&engine, &name)));
                    Ok(())
                }
                // IPC-24: to the asking client only; a full queue drops the answer (IPC-07).
                ipc::Event::CueView { id, cue, reply } => {
                    ipc::cue_view(&engine, id, cue).map(|msg| drop(reply.try_send(msg)))
                }
                // SHW-27: to the asking client only; passes the lock (it changes nothing).
                ipc::Event::MergeRead { name, show, reply } => {
                    let contents = cmdmx_core::merge::contents(&engine, &show);
                    let extra = [("name", name.into())];
                    drop(reply.try_send(ipc::merge_message(
                        "show.merge.contents",
                        &contents,
                        extra,
                    )));
                    Ok(())
                }
                // SHW-31: one undo step; the deltas and the autosave follow as for any edit.
                ipc::Event::Merge {
                    name,
                    show,
                    request,
                    dry_run,
                    reply,
                } => {
                    let plan = if dry_run {
                        engine.merge(&show, &request, true)
                    } else {
                        history.edit(&mut engine, &format!("Merge from {name}"), None, |e| {
                            e.merge(&show, &request, false)
                        })
                    };
                    plan.map(|plan| {
                        let extra = [("dry_run", dry_run.into())];
                        drop(reply.try_send(ipc::merge_message("show.merge.plan", &plan, extra)));
                        if !dry_run {
                            clients.notice(&plan.summary(&name));
                        }
                    })
                }
                // PAT-53: a dry run answers the asker with the plan; an import is one undo step, then
                // the profiles and the stage copy are written off the tick.
                ipc::Event::ImportMvr {
                    name,
                    bytes,
                    mvr,
                    sources,
                    request,
                    dry_run,
                    reply,
                } => {
                    let stage = shows::stage(&shows.path(&autosave.state().name));
                    let no_stage = !stage.exists();
                    if dry_run {
                        let plan = engine.import_mvr(&mvr, &sources, &request, true);
                        plan.map(|plan| {
                            let extra = [("stage", no_stage.into())];
                            let msg = ipc::merge_message("patch.import_mvr.plan", &plan, extra);
                            drop(reply.try_send(msg));
                        })
                    } else {
                        let plan = history.edit(&mut engine, "Import MVR", None, |e| {
                            let plan = e.import_mvr(&mvr, &sources, &request, false)?;
                            e.give_uuids(&mut uuid_v4);
                            Ok(plan)
                        });
                        plan.map(|plan| {
                            clients.notice(&format!(
                                "Imported {} fixtures from {name}",
                                plan.fixtures.len()
                            ));
                            let saves = (plan.profiles.iter())
                                .filter_map(|key| {
                                    sources.iter().find_map(|(spec, s)| match s {
                                        Ok(s) if &s.key == key => {
                                            Some((s.profile.clone(), mvr.files.get(spec)?.clone()))
                                        }
                                        _ => None,
                                    })
                                })
                                .collect();
                            let stage = no_stage.then_some((stage, bytes));
                            write_mvr_files(&library, saves, stage, &library_tx);
                        })
                    }
                }
                // IPC-54: counted by the core; an unknown palette is a warning like the delete's.
                ipc::Event::Usage { query, reply } => {
                    ipc::usage(&engine, &query, control.controls(&engine, &query))
                        .map(|msg| drop(reply.try_send(msg)))
                }
                // EZY-04: passes the lock; the answer goes to the asking client only.
                ipc::Event::EasyLeave { code, reply } => {
                    if ipc::easy_leave_ok(&engine, code.as_deref()) {
                        drop(reply.try_send(r#"{"v":1,"type":"easy.leave","ok":true}"#.into()));
                        continue;
                    }
                    Err(CoreError::InvalidEasy("Wrong code".into()))
                }
                // IPC-60: to the asking client only; an unknown fixture is a warning.
                ipc::Event::Why { fixture, reply } => {
                    ipc::why(&engine, fixture).map(|msg| drop(reply.try_send(msg)))
                }
                // IPC-59: passes the lock (it changes nothing); an unknown line is a warning.
                ipc::Event::Watch {
                    client,
                    view,
                    reply,
                } => {
                    let lines: Vec<_> = outputs.statuses().iter().map(|s| s.node.line).collect();
                    if let Err(e) = watchers.set(client, reply, view, &engine, &lines) {
                        warn(&mut clients, &e);
                    }
                    continue;
                }
                // ZON-14: passes the lock; the finder runs 10 s more.
                ipc::Event::NdiSources => {
                    ndi_finder.request(now);
                    continue;
                }
                // TML-19: passes the lock (it changes nothing); a worker makes it, the asker gets it.
                ipc::Event::Waveform { media, reply } => {
                    waveform(
                        engine.media().iter().find(|m| m.id == media).cloned(),
                        media,
                        (&cli.media_dir, &cli.cache_dir, &media_helper_cmd),
                        reply,
                    );
                    continue;
                }
                // TML-18: passes the lock; the helper runs 10 s more and lists the outputs.
                ipc::Event::TimecodeDevices => {
                    sound.request(now);
                    continue;
                }
                // TML-18: neutral, kept on this Mac; the lock refused it above. At once to every client.
                ipc::Event::Command(ipc::Command::TimecodeSet { output, offset }) => {
                    if let Err(e) = sound.set(output, offset) {
                        warn(&mut clients, &e);
                    }
                    timecode_feed.ask();
                    continue;
                }
                // ZON-15: passes the lock (it changes nothing); an unknown zone is a warning.
                ipc::Event::Preview {
                    client,
                    zone,
                    on,
                    reply,
                } => {
                    if let Err(e) = previews.set(client, reply, zone, on, &engine) {
                        warn(&mut clients, &e);
                    }
                    continue;
                }
                // IPC-64: passes the lock; a gone client stops following.
                ipc::Event::Surface { client, req } => {
                    match req {
                        ipc::SurfaceReq::Follow(queue) => control.surface_follow(client, queue),
                        ipc::SurfaceReq::Armed(f) => control.surface_armed(client, f),
                    }
                    continue;
                }
                // IPC-57: to the asking client only.
                ipc::Event::UpdateTargets { reply } => {
                    drop(reply.try_send(ipc::update_targets(&engine)));
                    Ok(())
                }
                // IPC-37: an unknown key is an error to the asking client only.
                ipc::Event::PatchProfile { key, reply } => {
                    let msg = ipc::patch_profile(&engine, &key)
                        .unwrap_or_else(|e| ipc::error(&e.to_string()));
                    drop(reply.try_send(msg));
                    Ok(())
                }
                // IPC-76: only the show's copy; the client thread does the file work.
                ipc::Event::ProfileCopy { key, reply } => {
                    drop(reply.try_send(engine.profile(&key).cloned()));
                    Ok(())
                }
                // SHW-25: rendered here, written off the tick.
                ipc::Event::ShowReport { reply } => {
                    let name = autosave.state().name;
                    let show = engine.to_show(shows::new_meta(&name, &wall));
                    let minute = shows::local_minute(SystemTime::now());
                    let html = cmdmx_core::report::render(&show, &minute);
                    let path = shows
                        .dir()
                        .join("Reports")
                        .join(format!("{name} {minute}.html"));
                    write_report(path, html, reply, &library_tx);
                    Ok(())
                }
                // SHW-49: built here, the stage and kept files are read and the MVR written off the tick.
                ipc::Event::ShowExportMvr { path, reply } => {
                    let name = autosave.state().name;
                    let show = engine.to_show(shows::new_meta(&name, &wall));
                    let stage = shows::stage(&shows.path(&name));
                    export_mvr(show, stage, path.into(), &library, reply, &library_tx);
                    Ok(())
                }
                // IPC-38: the show first (one undo step), then the library file off the tick.
                ipc::Event::ProfileSave { profile, reply } => {
                    let saved = run(
                        &mut engine,
                        &mut history,
                        ipc::Command::ProfileSave(profile.clone()),
                        now,
                    );
                    saved.map(|()| {
                        let key = format!("{}/{}", profile.manufacturer, profile.model);
                        let fixtures = engine.fixtures().filter(|f| f.profile == key).count();
                        write_library_file(&library, profile, fixtures, reply, &library_tx);
                    })
                }
                // MED-07: the show and its media files into one folder, on a worker thread.
                ipc::Event::Command(ipc::Command::Show(shows::ShowRequest::Collect { path })) => {
                    let name = autosave.state().name.clone();
                    let json = engine.to_show(shows::new_meta(&name, &wall)).to_json();
                    let files: Vec<String> = (engine.media().iter())
                        .filter(|m| !m.file.is_empty() && !engine.media_missing(m.id))
                        .map(|m| m.file.clone())
                        .collect();
                    let (dir, tx) = (cli.media_dir.clone(), media_tx.clone());
                    std::thread::spawn(move || {
                        let dest = PathBuf::from(path);
                        let free = media::free_bytes(&dest);
                        let mut progress =
                            |done, total| drop(tx.send(Worked::Collect(Ok((done, total)))));
                        let r =
                            media::collect(&json, &name, &files, &dir, &dest, free, &mut progress);
                        if let Err(e) = r {
                            drop(tx.send(Worked::Collect(Err(e))));
                        }
                    });
                    Ok(())
                }
                // SHW-21: write a copy under another name; nothing else changes.
                ipc::Event::Command(ipc::Command::Show(shows::ShowRequest::SaveCopy { name })) => {
                    if name.to_lowercase() == autosave.state().name.to_lowercase() {
                        warn(&mut clients, &format!("{name} is already open"));
                        continue;
                    }
                    let show = engine.to_show(shows::new_meta(&name, &wall));
                    let job = shows::Job {
                        path: shows.path(&name),
                        json: show.to_json(),
                        show,
                        copy: true,
                        from: None,
                        known: None,
                        stage_from: Some(shows.path(&autosave.state().name)),
                    };
                    hand_off(&shows, Some(job), &jobs, &mut autosave, &mut clients);
                    Ok(())
                }
                // SHW-22: delete a show that is not open.
                ipc::Event::Command(ipc::Command::Show(shows::ShowRequest::Delete { name })) => {
                    if name.to_lowercase() == autosave.state().name.to_lowercase() {
                        warn(
                            &mut clients,
                            &format!("{name} is open: open another show first"),
                        );
                        continue;
                    }
                    match shows.trash(&name) {
                        Ok(w) => {
                            w.iter().for_each(|w| warn(&mut clients, w));
                            clients.broadcast(&ipc::answer_show_list(&shows))
                        }
                        Err(e) => warn(&mut clients, &e),
                    }
                    Ok(())
                }
                // SHW-22: rename; the open show is moved and written by the saver.
                // ponytail: one or two renames on the tick, like `remember`.
                ipc::Event::Command(ipc::Command::Show(shows::ShowRequest::Rename {
                    name,
                    to,
                })) => {
                    if name.to_lowercase() == autosave.state().name.to_lowercase() {
                        let job = autosave.rename(shows.path(&to), &to, &engine, &wall);
                        shows.rename_open(&to);
                        hand_off(&shows, Some(job), &jobs, &mut autosave, &mut clients);
                        if let Err(e) = shows.remember(&to) {
                            warn(&mut clients, &format!("cannot remember the open show: {e}"));
                        }
                    } else {
                        match shows.rename(&name, &to) {
                            Ok(w) => {
                                w.iter().for_each(|w| warn(&mut clients, w));
                                clients.broadcast(&ipc::answer_show_list(&shows))
                            }
                            Err(e) => warn(&mut clients, &e),
                        }
                    }
                    Ok(())
                }
                // SHW-11/14/15: write the current show at once, then continue in the next one.
                event
                @ (ipc::Event::ShowOpened(_) | ipc::Event::Command(ipc::Command::Show(_))) => {
                    use shows::ShowRequest::{New, SaveAs};
                    let target = match &event {
                        ipc::Event::ShowOpened(opened) => Some(&opened.name),
                        ipc::Event::Command(ipc::Command::Show(
                            New { name, .. } | SaveAs { name },
                        )) => Some(name),
                        _ => None,
                    };
                    // SHW-23: a reload of the open show, after its file changed outside.
                    let before = match &event {
                        ipc::Event::ShowOpened(opened) => opened.before.clone(),
                        _ => None,
                    };
                    // Also keeps a New or Save As off the open show's own file.
                    if let Some(n) = target
                        .filter(|_| before.is_none())
                        .filter(|n| n.to_lowercase() == autosave.state().name.to_lowercase())
                    {
                        warn(&mut clients, &format!("{n} is already open"));
                        continue;
                    }
                    match &before {
                        // ponytail: a job still queued for the old file can race this reload
                        // (rare; nothing is lost, the loaded show is in memory and autosaves
                        // on its next change).
                        Some(b) => {
                            let show = engine.to_show(shows::new_meta(b, &wall));
                            let job = shows::Job {
                                path: shows.path(b),
                                json: show.to_json(),
                                show,
                                copy: false,
                                from: None,
                                known: None,
                                stage_from: None,
                            };
                            hand_off(&shows, Some(job), &jobs, &mut autosave, &mut clients);
                        }
                        None => hand_off(
                            &shows,
                            autosave.flush(&engine, &wall),
                            &jobs,
                            &mut autosave,
                            &mut clients,
                        ),
                    }
                    let fresh = |name: String, engine: Engine| shows::Opened {
                        meta: shows::new_meta(&name, &wall),
                        name,
                        engine,
                        show: None,
                        warnings: Vec::new(),
                        keep_output: false,
                        stamp: None,
                        before: None,
                    };
                    let save_as = matches!(
                        &event,
                        ipc::Event::Command(ipc::Command::Show(SaveAs { .. }))
                    );
                    let next = match event {
                        ipc::Event::ShowOpened(opened) => Some(*opened),
                        ipc::Event::Command(ipc::Command::Show(New { name, keep })) => {
                            let (new, warnings) = engine.new_keeping(keep);
                            Some(shows::Opened {
                                warnings,
                                ..fresh(name, new)
                            })
                        }
                        // Same engine, a new file; the placeholder never runs.
                        ipc::Event::Command(ipc::Command::Show(SaveAs { name })) => Some(fresh(
                            name,
                            std::mem::replace(&mut engine, Engine::new(Settings::default())),
                        )),
                        _ => None,
                    };
                    if let Some(next) = next {
                        // UNDO-13: open and new empty the history, save as keeps it.
                        if !save_as {
                            history.clear();
                        }
                        let mut new_engine = next.engine;
                        if next.keep_output {
                            new_engine.use_output_of(&engine); // SHW-24
                        }
                        engine = new_engine;
                        show_gen += 1;
                        if !save_as {
                            undimmed_reported.clear(); // PAT-54: the whole show reports
                            undimmed_gen += 1;
                        }
                        (resolved, still_tried, write_tried) = Default::default();
                        spawn_resolve(
                            &engine,
                            &shows,
                            &next.name,
                            &cli.media_dir,
                            show_gen,
                            &media_tx,
                        );
                        outputs.reconcile(engine.nodes());
                        shows.set_open(&next.name, next.stamp);
                        let old_path = shows.path(&autosave.state().name);
                        autosave =
                            shows::Autosave::new(shows.path(&next.name), next.meta, next.show, now);
                        // SHW-15: Save As and New write under the new name at once, so the file
                        // exists for `show.list`, `show.open` and the name check.
                        let mut job = autosave.flush(&engine, &wall);
                        if let (true, Some(j)) = (save_as, job.as_mut()) {
                            j.stage_from = Some(old_path); // SHW-48
                        }
                        hand_off(&shows, job, &jobs, &mut autosave, &mut clients);
                        // ponytail: a tiny write on the tick, once per switch.
                        if let Err(e) = shows.remember(&next.name) {
                            warn(&mut clients, &format!("cannot remember the open show: {e}"));
                        }
                        let state = autosave.state();
                        published = ipc::Published::new(&engine, outputs.statuses(), &state);
                        feed = live::Feed::new(&engine);
                        timeline_feed = live::PositionFeed::new(&engine);
                        timecode_feed = live::TimecodeFeed::new(sound.info());
                        // The snapshot below carries the labels; no `undo` delta for them.
                        let _ = published.undo_delta(&undo_info(&history, &run_id));
                        clients.broadcast(&ipc::snapshot_with_assistant(
                            &engine,
                            outputs.statuses(),
                            &state,
                            &undo_info(&history, &run_id),
                            &control.snapshot(),
                            clients.messages(),
                            lock.is_on(),
                            &remote.info(),
                            &link.info(),
                            &sound.info(),
                            lock.code_saved(),
                            (
                                assistant_allowed.load(std::sync::atomic::Ordering::Relaxed),
                                assistant_clients,
                            ),
                        ));
                        for w in &next.warnings {
                            warn(&mut clients, w);
                        }
                        if let Some(b) = &before {
                            warn(
                                &mut clients,
                                &format!(
                                    "{} was loaded from its file; the show that was running is kept as {b}",
                                    next.name
                                ),
                            );
                        }
                    }
                    Ok(())
                }
                // Turned into `Command` above, and unwrapped.
                ipc::Event::AssistantCommand { .. } | ipc::Event::From(..) => Ok(()),
                ipc::Event::Command(cmd) => {
                    let updated = match &cmd {
                        ipc::Command::PatchUpdateProfile { profile, .. } => Some(profile.clone()),
                        _ => None,
                    };
                    let result = run_client(&mut control, &mut engine, &mut history, cmd, now);
                    // PAT-54: a lamp the update did not mend is named again.
                    if let (Some(key), Ok(())) = (updated, &result) {
                        undimmed_reported.retain(|(k, _), _| *k != key);
                    }
                    result
                }
            };
            if let (Some(line), Ok(())) = (&assistant_line, &result) {
                eprintln!("{line}");
            }
            match result {
                // ponytail: every client gets it; a per-client reply if two Macs both ask.
                Err(CoreError::OnStage(sentence)) => clients.broadcast(&ipc::on_stage(&sentence)),
                Err(e) => {
                    eprintln!("warning: {e}");
                    clients.warning(&e.to_string());
                }
                Ok(()) => {}
            }
        }
        // RMT-04, 07: phones that logged in, and their commands; they run like the app's.
        while let Some(event) = remote.next_event() {
            match event {
                remote::RemoteEvent::Connected(tx, remote::Page::Patch) => {
                    let snap = remote::snapshot(&engine, &autosave.state().name, lock.is_on());
                    remote.connect(tx, &snap);
                }
                remote::RemoteEvent::Connected(tx, remote::Page::Easy) => {
                    let show = autosave.state().name;
                    let view = easy_feed::View {
                        engine: &engine,
                        outputs: outputs.statuses(),
                        show: &show,
                        locked: lock.is_on(),
                        show_gen,
                    };
                    remote.connect_easy(tx, &view);
                }
                remote::RemoteEvent::Command { cmd, reply, rev } => {
                    undimmed_check = true;
                    let result = if lock.is_on() {
                        Err(ipc::LOCKED.to_string())
                    } else if rev.is_some_and(|r| r != remote.rev(&engine, show_gen)) {
                        // RMT-20: a tap on an outdated view goes to its sender only.
                        drop(reply.try_send(ipc::warning("The view changed, tap again", &wall)));
                        continue;
                    } else {
                        history.set_author(Author::Remote);
                        run_client(&mut control, &mut engine, &mut history, cmd, now)
                            .map_err(|e| e.to_string())
                    };
                    if let Err(e) = result {
                        warn(&mut clients, &e);
                        drop(reply.try_send(ipc::warning(&e, &wall)));
                    }
                }
            }
        }
        // CTL-14: every MIDI message waiting is decoded now; commands go out coalesced (CTL-06).
        while let Ok(event) = midi_in.try_recv() {
            control.event(event, now);
        }
        while let Ok(event) = deck_in.try_recv() {
            control.deck_event(event, now);
        }
        let want = control.osc_listen();
        if osc_told != Some(want) {
            osc_told = Some(want);
            if let Some(tx) = &osc_out {
                let _ = tx.send(osc_io::OscCmd::Listen(want));
            }
        }
        while let Ok(event) = osc_in.try_recv() {
            control.osc_event(event, now);
        }
        history.set_author(Author::Surface);
        for (device, cmd) in control.commands(&engine, now) {
            // CTL-73: `key lock` locks like the app's command (IPC-65).
            if let ipc::Command::LockSet { on, code } = &cmd {
                if let Err(e) =
                    set_lock(&mut lock, &mut control, &mut clients, *on, code.as_deref())
                {
                    warn(&mut clients, &format!("{device}: {e}"));
                }
            } else if let Err(e) = run_control(&mut engine, &mut history, &device, cmd, now) {
                warn(&mut clients, &e);
            }
        }
        // OUT-44, 45: what the RDM worker finished; never waited for.
        if let Some(w) = &rdm {
            while let Ok(done) = w.done.try_recv() {
                let list = |engine: &Engine| {
                    rdm_devices
                        .read()
                        .map(|l| rdm::message(&l, engine))
                        .map_err(|_| {
                            "RDM devices are unavailable after an internal error".to_string()
                        })
                };
                match done {
                    rdm::Done::Discovered { reply } => match list(&engine) {
                        Ok(m) => drop(reply.try_send(m)),
                        Err(e) => warn(&mut clients, &e),
                    },
                    rdm::Done::Changed => match list(&engine) {
                        Ok(m) => clients.broadcast(&m),
                        Err(e) => warn(&mut clients, &e),
                    },
                    rdm::Done::Warning(m) => warn(&mut clients, &m),
                }
            }
        }
        outputs.reconcile(engine.nodes());
        // ZON-12: what the media workers finished, as an undo step like the image commands.
        while let Ok(done) = media_done.try_recv() {
            match done {
                Worked::Imported(author, show, added, timeline) => {
                    history.set_author(author);
                    undimmed_check = true;
                    // TML-15: the timeline the files were dropped on is gone, or another show is open
                    // (the same id is another timeline there): import them anyway.
                    let there = timeline.filter(|id| {
                        show == show_gen
                            && (engine.playback(*id)).is_some_and(|p| p.timeline.is_some())
                    });
                    if timeline.is_some() && there.is_none() {
                        warn(
                            &mut clients,
                            "the timeline is gone: imported without a song",
                        );
                    }
                    let cmd = ipc::Command::MediaAddedMany(added, there);
                    if let Err(e) = run(&mut engine, &mut history, cmd, now) {
                        warn(&mut clients, &e.to_string());
                    }
                }
                Worked::Command(author, Ok(cmd)) => {
                    history.set_author(author);
                    undimmed_check = true;
                    if let Err(e) = run(&mut engine, &mut history, cmd, now) {
                        warn(&mut clients, &e.to_string());
                    }
                }
                Worked::Command(_, Err(e)) | Worked::Collect(Err(e)) => warn(&mut clients, &e),
                // MED-02, 06: live state, not an undo step; a result of an earlier show is dropped.
                Worked::Still {
                    show,
                    id,
                    sha256,
                    pixels,
                } if show == show_gen => match pixels {
                    Ok((w, h, rgb)) => {
                        if let Err(e) = engine.media_still_pixels(id, &sha256, w, h, &rgb) {
                            warn(&mut clients, &e.to_string());
                        }
                    }
                    Err(e) => warn(&mut clients, &e),
                },
                Worked::Resolved(show, found) if show == show_gen => {
                    media::apply_search(&mut engine, &found);
                    resolved = true;
                }
                Worked::Collect(Ok((done, total))) => clients.broadcast(
                    &serde_json::json!({"v": 1, "type": "collect", "done": done, "total": total})
                        .to_string(),
                ),
                Worked::Undimmed(gen, entries) if gen == undimmed_gen => {
                    for (key, mode, copy) in entries {
                        if let Some(text) = engine.undimmed_notice(&key, &mode, copy.as_ref()) {
                            eprintln!("notice: {text}");
                            clients.notice(&text);
                        }
                    }
                }
                Worked::Still { .. } | Worked::Resolved(..) | Worked::Undimmed(..) => {}
            }
        }
        // PAT-54: a lamp that is new since the last look is reported by a worker, never waited for.
        if std::mem::take(&mut undimmed_check) {
            let new = undimmed::new_entries(&mut undimmed_reported, engine.undimmed());
            if !new.is_empty() {
                undimmed::spawn(library.clone(), undimmed_gen, new, &media_tx);
            }
        }
        // MED-02: decode the stills the core wants on worker threads, once per file; never on the
        // tick. They wait for the search for missing files.
        if resolved {
            for (id, file, sha256) in engine.media_stills_wanted() {
                if still_tried.insert((id, sha256.clone())) {
                    let (path, tx) = (cli.media_dir.join(file), media_tx.clone());
                    std::thread::spawn(move || {
                        let pixels = media::decode_still(&path);
                        drop(tx.send(Worked::Still {
                            show: show_gen,
                            id,
                            sha256,
                            pixels,
                        }));
                    });
                }
            }
        }
        // SHW-44: stills that only live in the show get their file (small: at most 256 px).
        let unwritten = engine.media_unwritten();
        if unwritten.iter().any(|(id, _)| !write_tried.contains(id)) {
            write_tried.extend(unwritten.iter().map(|(id, _)| *id));
            for w in media::write_stills(&mut engine, &cli.media_dir) {
                warn(&mut clients, &w);
            }
        }
        // ZON-13: the helper's frames reach the core just before the tick that uses them.
        for w in media_helper.step(&mut engine, now) {
            warn(&mut clients, &w);
        }
        ndi_finder.step(&mut engine, now);
        if cli.demo {
            // Demo motion: fader 1 breathes so the output visibly changes.
            let level = ((now * 0.5).sin() * 0.5 + 0.5) as f32;
            if let Err(e) = engine.set_fader(1, level, now) {
                eprintln!("warning: {e}");
            }
        }
        sound.before(&mut engine, now);
        engine.tick(now);
        sound.after(&engine, now);
        for w in sound.take_warnings() {
            warn(&mut clients, &w);
        }
        // CTL-21: feedback for what this frame shows; a gone MIDI thread drops it.
        for out in control.feedback(&engine) {
            if let Some(tx) = &midi_out {
                let _ = tx.send(out);
            }
        }
        // CTL-52: key images after the frame; the deck thread keeps the newest per key.
        for cmd in control.deck_out(&engine) {
            if let Some(tx) = &deck_out {
                let _ = tx.send(cmd);
            }
        }
        control.note_warning(&clients.last_warning);
        for (to, m) in control.osc_feedback(&engine, now) {
            if let Some(tx) = &osc_out {
                let bytes = cmdmx_control::osc::encode(&m);
                let _ = tx.send(osc_io::OscCmd::Send { to, bytes });
            }
        }
        // SHW-11/13: the saver does the disk work; the tick only hands over a copy.
        while let Ok(done) = saved.try_recv() {
            // SHW-21: a copy on disk is told to every client, with the new list.
            let copied = (done.copy && done.result.is_ok()).then(|| done.show.meta.name.clone());
            // SHW-22: a renamed show's file has moved only now.
            let moved = done.result.is_ok() && done.from.is_some();
            for w in done.kept.iter().chain(&done.stage) {
                warn(&mut clients, w);
            }
            match autosave.finished(done) {
                Some(output::NodeMessage::Warning(w)) => warn(&mut clients, &w),
                Some(output::NodeMessage::Notice(n)) => clients.notice(&n),
                None => {}
            }
            if moved {
                clients.broadcast(&ipc::answer_show_list(&shows));
            }
            if let Some(name) = copied {
                clients.notice(&format!("Saved a copy as {name}"));
                clients.broadcast(&ipc::answer_show_list(&shows));
            }
        }
        hand_off(
            &shows,
            autosave.poll(&engine, now, &wall),
            &jobs,
            &mut autosave,
            &mut clients,
        );
        outputs.publish(|line| engine.frame(line).map(|f| f.slots()));
        // IPC-52: a node's state change is a message like any other.
        for m in outputs.take_messages() {
            match m {
                output::NodeMessage::Warning(w) => warn(&mut clients, &w),
                output::NodeMessage::Notice(n) => clients.notice(&n),
            }
        }
        // IPC-38: library write failures, from their thread.
        while let Ok(w) = library_warnings.try_recv() {
            warn(&mut clients, &w);
        }
        for w in engine.drain_warnings() {
            eprintln!("warning @{:.3}: {}", w.at, w.message);
            clients.last_warning.clone_from(&w.message);
            clients.warning(&w.message);
        }
        for n in engine.drain_notices() {
            clients.notice(&n);
        }
        // IPC-67: Blind ends with a New or Open too (PRG-109).
        if engine.blind() != last_blind {
            last_blind = engine.blind();
            clients.broadcast(&ipc::blind_delta(last_blind));
        }
        // IPC-67: Edit ends with a New or Open too (PAL-36).
        let editing = ipc::editing_info(&engine);
        if editing != last_editing {
            last_editing = editing;
            clients.broadcast(&ipc::editing_delta(&last_editing));
        }
        // IPC-31: the undo delta goes before the others.
        if let Some(msg) = published.undo_delta(&undo_info(&history, &run_id)) {
            clients.broadcast(&msg);
        }
        clients.broadcast_all(published.diff(&engine, outputs.statuses(), &autosave.state()));
        // IPC-58, IPC-59: the output, outside the tick, at most 10 per second.
        if let Some(msg) = feed.delta(&engine, now) {
            clients.broadcast(&msg);
        }
        for msg in timeline_feed.delta(&engine, now) {
            clients.broadcast(&msg);
        }
        // TML-18: the song's output and state, at most 10 times a second.
        if let Some(msg) = timecode_feed.delta(&sound, now) {
            clients.broadcast(&msg);
        }
        watchers.send(&engine, now);
        previews.send(&engine, now);
        // RMT-06: the phones' snapshot, only on change; the app's `remote` delta (RMT-02).
        if remote.has_phones() {
            remote.publish(remote::snapshot(
                &engine,
                &autosave.state().name,
                lock.is_on(),
            ));
        }
        // RMT-21: the tablets' page, only while there are tablets.
        if remote.has_tablets() {
            let show = autosave.state().name;
            let view = easy_feed::View {
                engine: &engine,
                outputs: outputs.statuses(),
                show: &show,
                locked: lock.is_on(),
                show_gen,
            };
            remote.publish_easy(&view, now);
        }
        if let Some(msg) = remote.delta(Instant::now()) {
            clients.broadcast(&msg);
        }
        if let Some(msg) = link.delta(Instant::now()) {
            clients.broadcast(&msg);
        }
        for text in link.take_notices() {
            clients.notice(&text);
        }
        for text in control.take_messages() {
            warn(&mut clients, &text);
        }
        for text in control.take_notices() {
            clients.notice(&text);
        }
        if let Some(msg) = control.delta(now) {
            clients.broadcast(&msg);
        }

        if last_report.elapsed() >= Duration::from_secs(1) {
            // Finding 3: print only when channel 1 changed since the last print.
            let now_ch1: Vec<_> = engine
                .universes()
                .map(|(u, f)| (*u, f.channel(1).unwrap_or(0)))
                .collect();
            if now_ch1 != last_printed {
                report(&engine);
                last_printed = now_ch1;
            }
            last_report = Instant::now();
        }

        tick += 1;
        let stop = QUIT.load(std::sync::atomic::Ordering::Relaxed);
        if stop || ticks_limit.is_some_and(|limit| tick >= limit) {
            report(&engine);
            // REL-14: write pending show changes and wait for the saver to finish (max 3 s).
            hand_off(
                &shows,
                autosave.flush(&engine, &wall),
                &jobs,
                &mut autosave,
                &mut clients,
            );
            drop(jobs);
            while saved.recv_timeout(Duration::from_secs(3)).is_ok() {}
            // CTL-53: the decks are blank when the daemon is gone.
            blank_decks(deck_out.as_ref());
            let why = if stop { "signal" } else { "ticks done" };
            eprintln!("cmdmx-daemon: {tick} ticks, {why}, exiting.");
            return;
        }

        next = next_deadline(next, Instant::now(), TICK);
        let wait = next.saturating_duration_since(Instant::now());
        std::thread::sleep(wait);
    }
}

/// OUT-40: after a late tick, restart the cadence from now instead of bursting to catch up.
fn next_deadline(deadline: Instant, now: Instant, tick: Duration) -> Instant {
    if now.saturating_duration_since(deadline) > tick {
        now + tick
    } else {
        deadline + tick
    }
}

/// Set by SIGINT and SIGTERM; the tick loop sees it and quits (CTL-53).
static QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn on_signal(sig: libc::c_int) {
    QUIT.store(true, std::sync::atomic::Ordering::Relaxed);
    // A second Ctrl-C ends the daemon at once, whatever the tick is doing.
    // SAFETY: `signal` is async-signal-safe.
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
    }
}

#[cfg(unix)]
fn quit_on_signals() {
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // SAFETY: the handler only stores into an atomic, which is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
    }
}

#[cfg(not(unix))]
fn quit_on_signals() {}

/// CTL-53: ask the deck thread to blank its decks and wait at most 1 s for the answer.
fn blank_decks(tx: Option<&Sender<deck_io::DeckCmd>>) {
    let Some(tx) = tx else { return };
    let (done, answered) = std::sync::mpsc::channel();
    if tx.send(deck_io::DeckCmd::Quit { done }).is_ok() {
        let _ = answered.recv_timeout(Duration::from_secs(1));
    }
}

/// IPC-38: write the saved profile into the user library on a thread of its own, so a slow
/// disk never holds the tick; the outcome goes to the asking client.
fn write_library_file(
    library: &ipc::SharedLibrary,
    profile: cmdmx_core::profile::Profile,
    fixtures: usize,
    reply: std::sync::mpsc::SyncSender<String>,
    warnings: &std::sync::mpsc::Sender<String>,
) {
    let lib = Arc::clone(library);
    let failed = warnings.clone();
    let spawned = std::thread::Builder::new()
        .name("profile-save".into())
        .spawn(
            move || match ipc::write_user_profile(&lib, &profile, fixtures) {
                Ok(saved) => drop(reply.try_send(saved)),
                Err(w) => drop(failed.send(w)),
            },
        );
    if let Err(e) = spawned {
        drop(warnings.send(format!(
            "Saved in the show, not in the library: cannot start the writer: {e}"
        )));
    }
}

/// PAT-53: after an import, on a thread of its own: each new profile with its kept `.gdtf` file, one
/// after the other, then the stage copy (a temp file, then renamed). A failure is one warning and
/// leaves the patch as it is.
fn write_mvr_files(
    library: &ipc::SharedLibrary,
    profiles: Vec<(cmdmx_core::profile::Profile, Vec<u8>)>,
    stage: Option<(PathBuf, Vec<u8>)>,
    warnings: &std::sync::mpsc::Sender<String>,
) {
    let lib = Arc::clone(library);
    let tx = warnings.clone();
    let work = move || {
        let saved = (|| {
            let mut guard = lib
                .write()
                .map_err(|_| "the library is unavailable".to_string())?;
            let library = guard.as_mut().ok_or("the library is loading")?;
            profiles
                .iter()
                .try_for_each(|(profile, gdtf)| library.save_gdtf(profile, gdtf))
        })();
        if let Err(e) = saved {
            drop(tx.send(format!("Patched, but not saved in the library: {e}")));
        }
        if let Some((path, bytes)) = stage {
            let tmp = path.with_extension("mvr.tmp");
            let copied = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, &path));
            if let Err(e) = copied {
                drop(std::fs::remove_file(&tmp));
                drop(tx.send(format!("Patched, but the stage was not copied: {e}")));
            }
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("mvr-files".into())
        .spawn(work)
    {
        drop(warnings.send(format!("Patched, but the files were not written: {e}")));
    }
}

/// SHW-25: write the report on a thread of its own; the path goes to the asking client.
fn write_report(
    path: std::path::PathBuf,
    html: String,
    reply: std::sync::mpsc::SyncSender<String>,
    warnings: &std::sync::mpsc::Sender<String>,
) {
    let failed = warnings.clone();
    let spawned = std::thread::Builder::new()
        .name("report".into())
        .spawn(move || {
            let written = (|| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                shows::write_atomic(&path, &html)
            })();
            match written {
                Ok(()) => drop(
                    reply.try_send(
                        serde_json::json!({"v": ipc::PROTOCOL, "type": "show.report",
                        "path": path.to_string_lossy()})
                        .to_string(),
                    ),
                ),
                Err(e) => drop(failed.send(format!("Cannot write the report: {e}"))),
            }
        });
    if let Err(e) = spawned {
        drop(warnings.send(format!("Cannot write the report: {e}")));
    }
}

/// SHW-49: on a thread of its own: the stage file and the kept GDTF files are read, the MVR is built
/// and written (temp file, then renamed); the path goes to the asking client, a failure is a warning.
fn export_mvr(
    show: cmdmx_core::show::Show,
    stage: PathBuf,
    path: PathBuf,
    library: &ipc::SharedLibrary,
    reply: std::sync::mpsc::SyncSender<String>,
    warnings: &std::sync::mpsc::Sender<String>,
) {
    const MAX: u64 = 100 * 1024 * 1024;
    let (lib, failed) = (Arc::clone(library), warnings.clone());
    let work = move || {
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let stage = match std::fs::metadata(&stage) {
                Ok(m) if m.len() > MAX => return Err("the stage file is too large".to_string()),
                Ok(_) => Some(std::fs::read(&stage).map_err(|e| format!("the stage file: {e}"))?),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(format!("the stage file: {e}")),
            };
            let kept = |key: &str, copy: &cmdmx_core::profile::Profile| {
                let file = lib.read().ok()?.as_ref()?.kept_gdtf(key, copy)?;
                std::fs::read(file).ok()
            };
            cmdmx_core::mvr::export(&show, kept, stage.as_deref()).map_err(|e| e.to_string())
        }))
        .unwrap_or_else(|_| Err("internal error".to_string()));
        let written =
            built.and_then(|bytes| shows::write_atomic(&path, bytes).map_err(|e| e.to_string()));
        match written {
            Ok(()) => drop(
                reply.try_send(
                    serde_json::json!({"v": ipc::PROTOCOL, "type": "show.export_mvr",
                    "path": path.to_string_lossy()})
                    .to_string(),
                ),
            ),
            Err(e) => drop(failed.send(format!("Cannot write the MVR: {e}"))),
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("mvr-export".into())
        .spawn(work)
    {
        drop(warnings.send(format!("Cannot write the MVR: {e}")));
    }
}

/// TML-19: the answer to the asker: the waveform, or why there is none.
fn waveform_message(
    id: cmdmx_core::zone::MediaId,
    made: Result<media::Waveform, String>,
) -> String {
    let head = serde_json::json!({"v": ipc::PROTOCOL, "type": "waveform", "media": id});
    let tail = match made {
        Ok(w) => serde_json::json!({"per_second": w.per_second, "peaks": w.peaks}),
        Err(e) => serde_json::json!({"error": e}),
    };
    let (mut m, tail) = (head, tail.as_object().cloned().unwrap_or_default());
    if let Some(o) = m.as_object_mut() {
        o.extend(tail);
    }
    m.to_string()
}

/// TML-19: made on a thread of its own, off the tick and off the client's reader; the asker gets it.
fn waveform(
    entry: Option<cmdmx_core::zone::Media>,
    id: cmdmx_core::zone::MediaId,
    (media_dir, cache_dir, helper): (&Path, &Path, &[String]),
    reply: std::sync::mpsc::SyncSender<String>,
) {
    let Some(entry) = entry else {
        let m = waveform_message(id, Err("There is no such sound in the library".into()));
        return drop(reply.try_send(m));
    };
    let (media_dir, cache_dir, helper) = (
        media_dir.to_path_buf(),
        cache_dir.to_path_buf(),
        helper.to_vec(),
    );
    let answer = reply.clone();
    let work = move || {
        let made =
            std::panic::catch_unwind(|| media::waveform(&entry, &media_dir, &cache_dir, &helper))
                .unwrap_or_else(|_| Err("internal error".into()));
        drop(answer.try_send(waveform_message(id, made)));
    };
    if let Err(e) = std::thread::Builder::new()
        .name("waveform".into())
        .spawn(work)
    {
        drop(reply.try_send(waveform_message(id, Err(e.to_string()))));
    }
}

/// IPC-53: a release of a Flash or Swop that was held when the lock came.
fn lets_go(engine: &Engine, c: &ipc::Command) -> bool {
    use ipc::Command::*;
    match c {
        PlaybackFlash { id, on: false } => engine.playback_state(*id).is_some_and(|s| s.flash),
        PlaybackSwop { id, on: false } => engine.playback_state(*id).is_some_and(|s| s.swop),
        PlaybackButton {
            id,
            button,
            on: false,
            ..
        } => engine.button_held(*id, *button),
        _ => false,
    }
}

/// OUT-44: the worker, started on the first RDM command. RDM goes over Art-Net, so `--no-artnet`
/// refuses it. Real nodes answer to port 6454; when that is busy, an ephemeral port is used.
fn rdm_worker<'a>(
    slot: &'a mut Option<rdm::Rdm>,
    cli: &Cli,
    devices: &rdm::SharedDevices,
) -> Result<&'a rdm::Rdm, String> {
    if cli.kill.artnet {
        return Err("RDM goes over Art-Net, which is off (--no-artnet)".into());
    }
    if slot.is_none() {
        let bind = |port| std::net::SocketAddrV4::new(std::net::Ipv4Addr::UNSPECIFIED, port);
        let timeout = Duration::from_secs(2);
        let own = if cli.rdm_node_port == ARTNET_PORT {
            ARTNET_PORT
        } else {
            0
        };
        let spawned = rdm::Rdm::spawn(bind(own), timeout, Arc::clone(devices)).or_else(|e| {
            if own == 0 {
                return Err(e);
            }
            eprintln!("rdm: port {own} is busy ({e}); answers come on another port");
            rdm::Rdm::spawn(bind(0), timeout, Arc::clone(devices))
        });
        *slot = Some(spawned.map_err(|e| format!("RDM is off: {e}"))?);
    }
    slot.as_ref().ok_or_else(|| "RDM is off".to_string())
}

/// OUT-44: the enabled Art-Net nodes of the show, or only `node`; each with its address at
/// `port`. A target that is not an IPv4 address is skipped, with a warning.
fn rdm_targets(
    engine: &Engine,
    node: Option<cmdmx_core::output::NodeId>,
    port: u16,
) -> Result<(Vec<rdm::Target>, Vec<String>), String> {
    use cmdmx_core::output::NodeKind;
    if let Some(id) = node {
        if !engine
            .nodes()
            .any(|n| n.id == id && matches!(n.kind, NodeKind::Artnet { .. }))
        {
            return Err(format!("RDM: no Art-Net output {id}"));
        }
    }
    let (mut targets, mut warnings) = (Vec::new(), Vec::new());
    for n in engine.nodes() {
        let NodeKind::Artnet {
            port_address,
            target,
        } = &n.kind
        else {
            continue;
        };
        if node.map_or(!n.enabled, |id| id != n.id) {
            continue;
        }
        match target.parse::<std::net::Ipv4Addr>() {
            Ok(ip) => targets.push(rdm::Target {
                node: n.id,
                universe: n.line,
                port_address: *port_address,
                addr: std::net::SocketAddrV4::new(ip, port),
            }),
            Err(_) => warnings.push(format!(
                "RDM: {} has no IPv4 target ('{target}'); skipped",
                n.label()
            )),
        }
    }
    Ok((targets, warnings))
}

/// What a worker thread of the media library hands back to the loop (MLB-01).
enum Worked {
    /// An import or relink: who asked (IPC-31), and a command to run (one undo step) or a warning.
    Command(Author, Result<ipc::Command, String>),
    /// MED-01, TML-15: the files that came in, for the show with this number and the timeline they
    /// were dropped on.
    Imported(
        Author,
        u64,
        Vec<cmdmx_core::zone::Media>,
        Option<cmdmx_core::playback::PlaybackId>,
    ),
    /// MED-02: a still's pixels (fitted to 512), for the show with this number.
    Still {
        show: u64,
        id: cmdmx_core::zone::MediaId,
        sha256: String,
        pixels: Result<(u32, u32, Vec<u8>), String>,
    },
    /// MED-06: where the files of the show with this number are.
    Resolved(u64, Vec<(cmdmx_core::zone::MediaId, media::Found)>),
    /// MED-07: `(done, total)` of a collect, or why it failed.
    Collect(Result<(usize, usize), String>),
    /// PAT-54: lamps nothing dims, with the library's copy of each profile, and `undimmed_gen`.
    Undimmed(u64, Vec<(String, String, Option<Profile>)>),
}

/// MED-06: look for the missing files of the open show on a worker thread.
fn spawn_resolve(
    engine: &Engine,
    shows: &shows::Shows,
    name: &str,
    media_dir: &Path,
    show: u64,
    tx: &Sender<Worked>,
) {
    let entries = media::search_entries(engine);
    let show_media = shows.path(name).parent().map(|d| d.join("Media"));
    let (dir, tx) = (media_dir.to_path_buf(), tx.clone());
    std::thread::spawn(move || {
        let found = media::search(&entries, show_media.as_deref(), &dir);
        drop(tx.send(Worked::Resolved(show, found)));
    });
}

fn warn(clients: &mut ipc::Clients, msg: &str) {
    eprintln!("warning: {msg}");
    clients.last_warning = msg.to_string();
    clients.warning(msg);
}

/// SHW-11/13: give a job to the saver. A saver that has stopped counts as a failed save.
/// Never waits.
fn hand_off(
    shows: &shows::Shows,
    job: Option<shows::Job>,
    jobs: &Sender<shows::Job>,
    autosave: &mut shows::Autosave,
    clients: &mut ipc::Clients,
) {
    let Some(mut job) = job else { return };
    // SHW-23: the file's stamp as it is now, not when the saver gets to the job.
    job.known = shows.known(&job.path);
    if let Err(e) = jobs.send(job) {
        let done = shows::Done {
            show: e.0.show,
            result: Err("the saver thread has stopped".into()),
            at: String::new(),
            copy: false,
            kept: None,
            stage: None,
            from: None,
        };
        match autosave.finished(done) {
            Some(output::NodeMessage::Warning(w)) => warn(clients, &w),
            Some(output::NodeMessage::Notice(n)) => clients.notice(&n),
            None => {}
        }
    }
}

/// IPC-04/13: every command maps 1:1 onto an engine method; refusals come back as `Err`.
fn apply(engine: &mut Engine, cmd: ipc::Command, now: f64) -> Result<(), CoreError> {
    use ipc::Command::*;
    match cmd {
        FaderSet {
            playback,
            level,
            cue: Some(cue),
        } => engine.set_cue_fader(playback, cue, level, now),
        FaderSet {
            playback, level, ..
        } => engine.set_fader(playback, level, now),
        UnfoldSet { id } => engine.set_unfold(id, now),
        GrandMasterSet { level } => engine.set_grand_master(level),
        PageSet { page } => engine.set_page(page),
        Select { fixture, cell } => engine.select_item(Item { fixture, cell }),
        SelectGroup { group } => engine.select_group(group),
        Step { forward } => engine.step_fixture(forward),
        Pattern { stages } => engine.select_pattern(stages),
        Order(tool) => engine.order(tool),
        Grid(grid) => engine.set_grid(grid),
        GridShortcut(shortcut) => engine.grid_shortcut(shortcut),
        CueOrder { list, cue, order } => engine.set_cue_order(list, cue, &order),
        All => engine.select_all(),
        Deselect => {
            engine.clear_selection();
            Ok(())
        }
        Clear => {
            engine.clear();
            Ok(())
        }
        ClearWith { groups, time } => match time {
            Some(time) => engine.clear_timed(time, groups.as_deref()),
            None => engine.clear_mask(groups.as_deref().unwrap_or_default()),
        },
        Locate { groups } => engine.locate(groups.as_deref().unwrap_or(&ALL_GROUPS)),
        Highlight { on } => engine.set_highlight(on),
        Fan { curve } => {
            match curve {
                None => engine.fan_key(),
                Some(c) => engine.set_fan(c),
            }
            Ok(())
        }
        Off {
            groups: None,
            attribute: Some(attribute),
        } => engine.off_attribute(&attribute),
        Off { groups, .. } => {
            let active = engine.active_group();
            engine.off(groups.as_deref().unwrap_or(&[active]))
        }
        RemDim => engine.rem_dim(),
        Flip => engine.flip(),
        Align(a) => engine.align(&a),
        SettingsProgrammer(change) => engine.set_programmer_settings(change),
        AttributeGroup { group } => {
            engine.set_active_group(group);
            Ok(())
        }
        Wheel {
            attribute,
            steps,
            resolution,
        } => engine.turn_wheel(&attribute, steps, resolution),
        Colour { hue, saturation } => engine.set_colour(hue, saturation),
        CtStep { step } => {
            let parsed = serde_json::from_value(serde_json::Value::String(step.clone()))
                .map_err(|_| CoreError::UnknownCtStep(step))?;
            engine.ct_step(parsed)
        }
        Gel { number } => engine.gel(number),
        // Answered in the client thread (LIB-39, IPC-47).
        ProfileEmitter { .. } | LibraryGels | LibraryGdtf { .. } => Ok(()),
        ColourModel { model } => {
            engine.set_colour_model(model);
            Ok(())
        }
        Line { tokens } => {
            let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
            engine.execute_command(&tokens)
        }
        RecordGroup { group, mode } => engine.record_group_as(group, mode),
        DeleteGroup { groups } => engine.delete_groups(&groups),
        CopyGroup { groups, to, layout } => engine.copy_groups(&groups, to, layout),
        MoveGroup {
            groups,
            to,
            layout,
            swap,
        } => engine.move_groups(&groups, to, layout, swap),
        GroupLegend { group, legend } => engine.set_group_legend(group, &legend),
        // Answered in the client thread; the tick never sees it (LIB-14).
        Library(_) => Ok(()),
        // Handled before `apply` (SHW-15); an MVR import is `Event::ImportMvr` (PAT-53).
        Show(_) | PatchImportMvr { .. } => Ok(()),
        // Handled by the control layer on the tick (CTL-40).
        Control(_)
        | LockSet { .. }
        | EasyLeave { .. }
        | LockSaveCode { .. }
        | ControlMapping { .. } => Ok(()),
        // Handled on the client thread and the tick (AST-04, AST-05).
        Hello { .. } | AssistantAllow { .. } => Ok(()),
        // RMT-01, 02: hashed and handled before the tick; they never get here.
        RemoteSetLogin { .. }
        | RemoteOff
        | RemoteSetEasy { .. }
        | RemoteEasyOff
        | LinkSet { .. }
        | LinkOff => Ok(()),
        // RMT-08: the phone's pick replaces the selection; `select_item` refuses a parked one (PAT-30).
        RemoteHighlight { id: Some(id) } => {
            if engine.blind() {
                return Err(CoreError::BlindHighlight); // PRG-106
            }
            if engine.fixture(id).is_none() {
                return Err(CoreError::UnknownFixture(id));
            }
            engine.clear_selection();
            engine.select_item(Item::fixture(id))?;
            engine.set_highlight(true)
        }
        RemoteHighlight { id: None } => engine.set_highlight(false),
        PatchAdd {
            add,
            profile,
            park_conflicting,
            auto_groups,
        } => {
            if let Some(p) = profile.filter(|_| !engine.has_profile(&add.profile)) {
                // ponytail: a refused add leaves the installed profile unused in the show.
                engine.add_profile(add.profile.clone(), p)?;
            }
            let ids = if park_conflicting {
                engine.patch_add_parking(&add)?
            } else {
                engine.patch_add(&add)?
            };
            if auto_groups {
                engine.auto_group(&add.profile, &ids);
            }
            Ok(())
        }
        PatchMove {
            ids,
            universe,
            address,
            park_conflicting: true,
        } => engine.patch_move_parking(&ids, universe, address),
        PatchMove {
            ids,
            universe,
            address,
            park_conflicting: false,
        } => engine.patch_move_range(&ids, universe, address),
        PatchPark { ids } => engine.patch_park(&ids),
        PatchUnpark { ids } => engine.patch_unpark(&ids),
        OutputAdd {
            line,
            enabled,
            name,
            kind,
        } => engine.output_add_named(line, enabled, name, kind).map(drop),
        OutputRemove { ids } => engine.output_remove(&ids),
        // OUT-34: the changed fields go over the stored node; the engine checks the whole.
        OutputEdit { id, change } => {
            let stored = engine.nodes().find(|n| n.id == id);
            let stored = stored.ok_or(CoreError::UnknownNode(id))?;
            let invalid = |e: serde_json::Error| CoreError::InvalidOutput(e.to_string());
            let serde_json::Value::Object(mut merged) =
                serde_json::to_value(stored).map_err(invalid)?
            else {
                return Err(CoreError::UnknownNode(id));
            };
            if change
                .get("kind")
                .is_some_and(|k| merged.get("kind") != Some(k))
            {
                return Err(CoreError::NodeKindChanged(id));
            }
            for (key, n) in &change {
                if let Some(n) = n.as_i64() {
                    cmdmx_core::output::check_number(key, n)?;
                }
            }
            merged.extend(change);
            merged.insert("id".into(), id.into());
            let node =
                serde_json::from_value(serde_json::Value::Object(merged)).map_err(invalid)?;
            engine.output_edit(node)
        }
        // Answered in the client thread (OUT-35).
        OutputPorts => Ok(()),
        PatchRemove { ids } => engine.patch_remove(&ids),
        PatchRenumber { ids, number } => engine.patch_renumber_range(&ids, number),
        PatchName { ids, name } => engine.patch_name_range(&ids, &name),
        PatchChangeMode { ids, mode } => engine.patch_change_mode_range(&ids, &mode),
        PatchExchange {
            ids,
            profile,
            mode,
            place,
            library,
        } => {
            if let Some(p) = library.filter(|_| !engine.has_profile(&profile)) {
                engine.add_profile(profile.clone(), p)?;
            }
            engine.patch_exchange(&ids, &profile, &mode, place)
        }
        PatchUpdateProfile { profile, library } => match library {
            Some(p) => engine.update_profile(&profile, p).map(drop),
            None => Err(CoreError::NotInLibrary(profile)),
        },
        PatchCopy { ids, number } => engine.patch_copy(&ids, number).map(drop),
        PatchSwapAddresses { ids, with } => engine.patch_swap_addresses(&ids, &with),
        PatchBehaviour {
            ids,
            attribute,
            edit,
        } => engine.patch_behaviour(&ids, &attribute, &edit),
        PatchFreeze {
            ids,
            attributes,
            frozen,
        } => engine.patch_freeze(&ids, attributes.as_deref(), frozen),
        PatchMacro { ids, r#macro } => engine.patch_macro(&ids, r#macro, now),
        PatchBehaviourReset { ids } => engine.patch_behaviour_reset(&ids),
        PatchSwapPanTilt { ids, swapped } => engine.patch_swap_pan_tilt(&ids, swapped),
        PatchIgnoreMasters { ids, on } => engine.patch_ignore_masters(&ids, on),
        PatchPlace { ids, edit } => engine.patch_place(&ids, &edit),
        PatchPlaceEach { places } => engine.patch_place_each(&places),
        PatchUnplace { ids } => engine.patch_unplace(&ids),
        PatchArrange { ids, arrangement } => engine.patch_arrange(&ids, &arrangement),
        PatchAlign { ids, edge } => engine.patch_align(&ids, edge),
        PatchDistribute { ids, axis } => engine.patch_distribute(&ids, axis),
        SettingsPlan { plan_grid } => engine.set_plan_grid(plan_grid),
        PatchHandle { id, handle } => engine.patch_handle(id, handle),
        PaletteRecord(record) => engine.record_palette(&record).map(drop),
        PaletteEdit { number } => engine.edit_palette(number),
        PaletteEditSave => engine.store_palette_edit(),
        PaletteEditCancel => {
            engine.end_palette_edit();
            Ok(())
        }
        PaletteApply { number, timing } => engine.apply_palette(number, timing),
        PaletteInclude { number } => engine.include_palette(number),
        PaletteCopy {
            numbers,
            to,
            layout,
        } => engine.copy_palettes(&numbers, to, layout).map(drop),
        PaletteMove {
            numbers,
            to,
            layout,
            swap,
        } => engine.move_palettes(&numbers, to, layout, swap),
        PaletteRenumber { number, to } => engine.renumber_palette(number, to),
        PaletteDelete { numbers } => engine.delete_palettes(&numbers),
        PaletteLegend {
            number,
            legend,
            icon,
        } => engine.set_palette_legend(number, &legend, icon.as_deref()),
        // PAL-15/27: out of range refuses the whole command, so check before changing either.
        SettingsPalette {
            time,
            overlap,
            record_by,
        } => {
            engine.set_palette_master(time, overlap)?;
            if let Some(record_by) = record_by {
                engine.set_record_by(record_by);
            }
            Ok(())
        }
        PlaybackRecord(record) => engine.record_playback(&record).map(drop),
        PlaybackFlash { id, on } => engine.set_flash(id, on, now),
        PlaybackSwop { id, on } => engine.set_swop(id, on, now),
        PlaybackLatch { id } => engine.latch_flash(id, now),
        PlaybackRelease { id } => engine.release_playback(id, now),
        PlaybackReleaseScope { scope } => engine.release_scope(scope, now),
        PlaybackChange { id, change } => engine.change_playback(id, &change),
        PlaybackLegend {
            id,
            legend,
            icon,
            halo,
        } => engine.set_playback_legend(id, &legend, icon.as_deref(), halo),
        PlaybackCopy {
            ids,
            page,
            slot,
            layout,
        } => engine.copy_playbacks(&ids, page, slot, layout).map(drop),
        PlaybackMove {
            ids,
            page,
            slot,
            layout,
            swap,
        } => engine.move_playbacks(&ids, page, slot, layout, swap),
        PlaybackDelete { ids } => engine.delete_playbacks(&ids),
        PageLegend { page, legend } => engine.set_page_legend(page, &legend),
        EasySet { sections } => engine.set_easy(sections),
        TimelineCreate { handle, name } => {
            engine.timeline_create(handle, name.as_deref()).map(drop)
        }
        TimelineSet { id, change } => engine.timeline_set(id, &change),
        TimelineTrack { id, playback, on } => engine.timeline_track(id, playback, on),
        TimelinePut { id, puts } => engine.timeline_put(id, &puts),
        TimelineRemove { id, items } => engine.timeline_remove(id, &items),
        TimelineMove { id, items, by } => engine.timeline_move(id, &items, by),
        TimelineMarkers { id, markers } => engine.timeline_markers(id, markers),
        TimelineTransport { id, action } => match action {
            ipc::Transport::Play => engine.timeline_play(id, now),
            ipc::Transport::Pause => engine.timeline_pause(id, now),
            ipc::Transport::Stop => engine.timeline_stop(id, now),
        },
        TimelineSeek { id, to } => engine.timeline_seek(id, to, now),
        TimelineMute { id, playback, on } => engine.timeline_mute(id, playback, on),
        EasyCode { code } => engine.set_easy_code(code.as_deref()),
        EasyTap {
            section,
            tile,
            button,
        } => engine.easy_tap(section, tile, button, now),
        EasyLevel {
            section,
            tile,
            level,
        } => engine.easy_level(section, tile, level, now),
        DboSet { on } => {
            engine.set_dbo(on);
            Ok(())
        }
        SettingsPlayback(change) => engine.set_playback_settings(&change),
        CuelistAction { id, action, at } => engine.cuelist(id, action, at.unwrap_or(now)),
        CuelistConnect { id } => engine.connect_list(id),
        PlaybackButton {
            id,
            button,
            on,
            at,
            cue: Some(cue),
        } => engine.press_cue_button(id, cue, button, on, at),
        PlaybackButton {
            id, button, on, at, ..
        } => engine.press_button(id, button, on, at),
        PlaybackTap { id, at } => engine.tap(id, at),
        EffectApply(a, stack) => engine.effect_apply_stacked(&a, stack).map(|_| ()),
        EffectSet(set) => engine.effect_set(set),
        ImageImport { path } => {
            // FX-86: an unreadable or large file changes nothing.
            let (name, w, h, rgb) = images::read(&path).map_err(CoreError::InvalidOption)?;
            engine.image_import(&name, w, h, &rgb).map(|_| ())
        }
        ImageRename { id, name } => engine.image_rename(id, &name),
        ImageRemove { id } => engine.image_remove(id),
        MediaImport { .. } | MediaRelink { .. } | MediaReplace { .. } => Err(
            CoreError::InvalidOption("media (copied on a worker thread, not here)".into()),
        ),
        MediaAddedMany(list, timeline) => {
            // One undo step for the whole drop; a refused entry is a warning, not the drop's end.
            // TML-15: the first sound is the song of the timeline it was dropped on, in that step.
            let (mut added, mut refused, mut song) = (0, None, None);
            for m in list {
                let sound = m.kind == cmdmx_core::zone::MediaKind::Audio;
                match engine.media_add(m) {
                    Ok(id) => {
                        added += 1;
                        song = song.or(sound.then_some(id));
                    }
                    Err(e) => refused = Some(e),
                }
            }
            if let (Some(id), Some(song)) = (timeline, song) {
                let change = cmdmx_core::timeline::TimelineChange {
                    song: Some(Some(song)),
                    ..Default::default()
                };
                if let Err(e) = engine.timeline_set(id, &change) {
                    refused = Some(e);
                }
            }
            match refused {
                Some(e) if added == 0 => Err(e),
                Some(e) => {
                    eprintln!("warning: {e}");
                    Ok(())
                }
                None => Ok(()),
            }
        }
        MediaReplaced { media, new } => engine.media_replace(media, new),
        MediaSourceAdd { ndi_name, name } => engine
            .media_source_add(&ndi_name, name.as_deref())
            .map(|_| ()),
        MediaTag { media, tags } => engine.media_tag(media, &tags),
        MediaRemoveUnused => {
            engine.media_remove_unused();
            Ok(())
        }
        MediaRelinked { media, file } => engine.media_relink(media, &file),
        MediaRename { media, name } => engine.media_rename(media, &name),
        MediaRemove { media } => engine.media_remove(media),
        ZoneCreate {
            name,
            rect,
            template,
            plane,
        } => engine
            .zone_create_on(&name, rect, template, plane)
            .map(|_| ()),
        ZoneFromSelection {
            name,
            template,
            plane,
        } => engine
            .zone_from_selection_on(&name, template, plane)
            .map(|_| ()),
        ZoneSet { zone, sets } => engine.zone_set(zone, &sets),
        ZoneRename { zone, name } => engine.zone_rename(zone, &name),
        ZoneOrder { zone, before } => engine.zone_order(zone, before),
        ZoneDelete { zone } => engine.zone_delete(zone),
        ZoneExclude { zone, items } => engine.zone_exclude(zone, &items),
        ZoneInclude { zone, items } => engine.zone_include(zone, &items),
        ZoneLayerAdd { zone, content, at } => engine.zone_layer_add(zone, content, at).map(|_| ()),
        ZoneContentAdd {
            zone,
            layer,
            content,
        } => engine.zone_content_add(zone, layer, content).map(|_| ()),
        ZoneLayerRemove { zone, layer } => engine.zone_layer_remove(zone, layer),
        ZoneLayerMove { zone, layer, to } => engine.zone_layer_move(zone, layer, to),
        ZoneLayerSet { zone, layer, set } => engine.zone_layer_set(zone, layer, set),
        EffectSelect { entry } => engine.effect_select(entry),
        EffectRemove { entry } => engine.effect_remove(entry),
        EffectStop { group } => engine.effect_stop(group),
        EffectSteps { op, group } => engine.effect_steps(&op, group).map(|_| ()),
        EffectRestart => {
            engine.effect_restart();
            Ok(())
        }
        EffectTap { at } => engine.effect_tap(at),
        EffectWheels { on } => {
            engine.set_effect_wheels(on);
            Ok(())
        }
        PlaybackBpm { id, bpm } => engine.set_bpm(id, bpm),
        ChaseSpeed { id, steps } => engine.nudge_speed(id, steps),
        ChaseDirection { id, direction } => engine.set_chase_direction(id, direction),
        ChaseXfade { id, steps } => engine.nudge_crossfade(id, steps),
        // IPC-27: merge the partial objects into the stored ones; the engine checks the whole.
        PlaybackOptions {
            id,
            mut change,
            list,
            chase,
            master,
        } => {
            let stored = engine.playback(id).ok_or(CoreError::UnknownPlayback(id))?;
            change.list = list.map(|p| p.over(stored.list.clone()));
            change.chase = chase.map(|p| p.over(stored.chase.clone()));
            if let Some(patch) = master {
                let base = stored.master.clone();
                let base = base.ok_or_else(|| CoreError::InvalidOption("master".into()))?;
                change.master = Some(patch.over(base)?);
            }
            engine.change_playback(id, &change)
        }
        CueEdit { id, cue, change } => engine.change_cue(id, cue, &change),
        CueTimes { id, cues, change } => engine.change_cues(id, &cues, &change),
        CueDelete { id, cues } => engine.delete_cues(id, &cues),
        CueRenumber { id, cue, to } => engine.renumber_cue(id, cue, to),
        CueRenumberAll { id } => engine.renumber_cues(id),
        CueCopy { id, cue, to } => engine.copy_cue(id, cue, to),
        CueBlock {
            id,
            cues,
            to,
            target,
            copy: true,
        } => engine.copy_cues(id, &cues, to, target),
        CueBlock {
            id,
            cues,
            to,
            target,
            copy: false,
        } => engine.move_cues(id, &cues, to, target),
        // Answered through `Event::CueView` (IPC-24).
        CueView { .. } => Ok(()),
        // Answered through `Event::Usage` (IPC-54).
        Usage(_)
        | Why(_)
        | OutputWatch(_)
        | ZonePreview { .. }
        | NdiSources
        | UpdateTargets
        | TimecodeSet { .. }
        | TimecodeDevices
        | TimelineWaveform { .. } => Ok(()),
        // Answered through `Event::RdmDiscover`, and handed to the worker (IPC-69).
        RdmDiscover { .. } | Rdm { .. } => Ok(()),
        // PAT-51: all or nothing, so a clash (PAT-03) patches none of them.
        PatchRdm { adds, .. } => {
            let before = engine.edit_state();
            for a in adds {
                let added = (|| {
                    if let Some(p) = a.profile.filter(|_| !engine.has_profile(&a.add.profile)) {
                        engine.add_profile(a.add.profile.clone(), p)?;
                    }
                    engine.patch_add(&a.add).map(drop)
                })();
                if let Err(e) = added {
                    engine.restore_edit_state(before);
                    return Err(e);
                }
            }
            Ok(())
        }
        SurfaceFollow { .. } | SurfaceArmed { .. } => Ok(()),
        Update {
            playbacks,
            palettes,
            update_mode,
        } => engine.update(&playbacks, &palettes, update_mode),
        // Answered through `Event::PatchProfile` (IPC-37).
        PatchProfile { .. } | ShowReport | ShowExportMvr { .. } => Ok(()),
        ProfileSave(p) => engine
            .save_profile(&format!("{}/{}", p.manufacturer, p.model), p)
            .map(drop),
        ProgrammerSet { attribute, value } => engine.set_programmer_level(&attribute, value),
        ProgrammerType { attribute, value } => engine.type_value(&attribute, value),
        CueRemove {
            id,
            cue,
            item,
            attribute,
        } => engine.remove_cue_value(id, cue, item, attribute.as_deref()),
        CueOff {
            id,
            cue,
            item,
            attribute,
            off,
        } => engine.set_cue_off(id, cue, item, attribute.as_deref(), off),
        CueRemoveEffect { id, cue, entry } => engine.remove_cue_effect(id, cue, entry),
        PlaybackInclude { id, cue, mask } => engine.include_playback(id, cue, mask.as_deref()),
        // IPC-26: no number is the lowest free one.
        MasterRecord {
            page,
            slot,
            kind,
            number,
        } => {
            let number = number.or_else(|| engine.free_master_number(kind));
            let number = number.ok_or_else(|| {
                CoreError::InvalidCommand(format!("no free {kind:?} master number left"))
            })?;
            engine.record_master(page, slot, kind, number).map(drop)
        }
        // GRM-15
        GroupMasterRecord { page, slot, group } => {
            engine.record_group_master(page, slot, group).map(drop)
        }
        // GRM-21
        MasterGroup { id, group } => engine.set_master_group(id, group),
        // IPC-67: no undo step (class Live).
        Blind { on: true, .. } => {
            engine.enter_blind();
            Ok(())
        }
        Blind {
            on: false,
            fade,
            clear,
        } => engine.leave_blind(fade, clear),
        // `run` unwraps it; PRG-108 guards it there.
        Confirmed(cmd) => apply(engine, *cmd, now),
        // Handled by `run`.
        Undo | Redo => Ok(()),
    }
}

/// UNDO-04: how a command relates to the undo history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A step in the history.
    Edit,
    /// Performance: not undoable, ends a coalescing run.
    Live,
    /// Replaces the whole show (the history is emptied elsewhere).
    Reset,
    /// Neither.
    Neutral,
}

/// UNDO-04: no wildcard, so a new command must be classed here to compile.
fn class(cmd: &ipc::Command) -> Class {
    use ipc::Command::*;
    use shows::ShowRequest::{
        Collect, Delete, List, Merge, MergeRead, New, Open, Rename, SaveAs, SaveCopy,
    };
    match cmd {
        Confirmed(cmd) => class(cmd),
        FaderSet { .. }
        | UnfoldSet { .. }
        | GrandMasterSet { .. }
        | DboSet { .. }
        | EasyTap { .. }
        | EasyLevel { .. }
        | PageSet { .. }
        | PlaybackButton { .. }
        | PlaybackFlash { .. }
        | PlaybackSwop { .. }
        | PlaybackLatch { .. }
        | PlaybackRelease { .. }
        | PlaybackReleaseScope { .. }
        | PlaybackTap { .. }
        | EffectTap { .. }
        | EffectWheels { .. }
        | PlaybackBpm { .. }
        | ChaseSpeed { .. }
        | ChaseXfade { .. }
        | CuelistAction { .. }
        | CuelistConnect { .. }
        | TimelineTransport { .. }
        | TimelineSeek { .. }
        | TimelineMute { .. }
        | AttributeGroup { .. }
        | Highlight { .. }
        | Blind { .. }
        | RemoteHighlight { .. }
        | Fan { .. }
        | ColourModel { .. }
        | Rdm { .. }
        | PatchMacro { .. } => Class::Live,
        Show(New { .. } | Open { .. }) => Class::Reset,
        Show(
            List
            | SaveAs { .. }
            | SaveCopy { .. }
            | Rename { .. }
            | Delete { .. }
            | MergeRead { .. }
            | Collect { .. }
            | Merge { .. },
        )
        | PatchImportMvr { .. }
        | CueView { .. }
        | Usage(_)
        | Why(_)
        | RdmDiscover { .. }
        | OutputWatch(_)
        | ZonePreview { .. }
        | NdiSources
        | TimecodeSet { .. }
        | TimecodeDevices
        | TimelineWaveform { .. }
        | SurfaceFollow { .. }
        | SurfaceArmed { .. }
        | UpdateTargets
        | PatchProfile { .. }
        | ShowReport
        | ShowExportMvr { .. }
        | Control(_)
        | LockSet { .. }
        | EasyLeave { .. }
        | Hello { .. }
        | AssistantAllow { .. }
        | LockSaveCode { .. }
        | RemoteSetLogin { .. }
        | RemoteOff
        | RemoteSetEasy { .. }
        | RemoteEasyOff
        | LinkSet { .. }
        | LinkOff
        | ControlMapping { .. }
        | Library(_)
        | OutputPorts
        | ProfileEmitter { .. }
        | LibraryGels
        | LibraryGdtf { .. }
        | PaletteEdit { .. }
        | PaletteEditCancel
        | Undo
        | Redo => Class::Neutral,
        Select { .. }
        | SelectGroup { .. }
        | Step { .. }
        | Pattern { .. }
        | Order(_)
        | Grid(_)
        | GridShortcut(_)
        | CueOrder { .. }
        | All
        | Deselect
        | Clear
        | ClearWith { .. }
        | Locate { .. }
        | Off { .. }
        | RemDim
        | Flip
        | Align(_)
        | SettingsProgrammer(_)
        | Wheel { .. }
        | EffectApply(..)
        | EffectSet(_)
        | ImageImport { .. }
        | ImageRename { .. }
        | ImageRemove { .. }
        | MediaImport { .. }
        | MediaSourceAdd { .. }
        | MediaTag { .. }
        | MediaRemoveUnused
        | MediaReplace { .. }
        | MediaRelink { .. }
        | MediaAddedMany(..)
        | MediaReplaced { .. }
        | MediaRelinked { .. }
        | MediaRename { .. }
        | MediaRemove { .. }
        | ZoneCreate { .. }
        | ZoneFromSelection { .. }
        | ZoneSet { .. }
        | ZoneRename { .. }
        | ZoneOrder { .. }
        | ZoneDelete { .. }
        | ZoneExclude { .. }
        | ZoneInclude { .. }
        | ZoneLayerAdd { .. }
        | ZoneContentAdd { .. }
        | ZoneLayerRemove { .. }
        | ZoneLayerMove { .. }
        | ZoneLayerSet { .. }
        | EffectSelect { .. }
        | EffectRemove { .. }
        | EffectStop { .. }
        | EffectSteps { .. }
        | EffectRestart
        | ProgrammerSet { .. }
        | ProgrammerType { .. }
        | ProfileSave(_)
        | Colour { .. }
        | CtStep { .. }
        | Gel { .. }
        | Line { .. }
        | RecordGroup { .. }
        | DeleteGroup { .. }
        | CopyGroup { .. }
        | MoveGroup { .. }
        | GroupLegend { .. }
        | OutputAdd { .. }
        | OutputEdit { .. }
        | OutputRemove { .. }
        | PatchAdd { .. }
        | PatchRdm { .. }
        | PatchMove { .. }
        | PatchPark { .. }
        | PatchUnpark { .. }
        | PatchRemove { .. }
        | PatchRenumber { .. }
        | PatchName { .. }
        | PatchChangeMode { .. }
        | PatchExchange { .. }
        | PatchUpdateProfile { .. }
        | PatchCopy { .. }
        | PatchSwapAddresses { .. }
        | PatchBehaviour { .. }
        | PatchBehaviourReset { .. }
        | PatchFreeze { .. }
        | PatchSwapPanTilt { .. }
        | PatchIgnoreMasters { .. }
        | PatchPlace { .. }
        | PatchPlaceEach { .. }
        | PatchUnplace { .. }
        | PatchArrange { .. }
        | PatchAlign { .. }
        | PatchDistribute { .. }
        | SettingsPlan { .. }
        | PatchHandle { .. }
        | PaletteRecord(_)
        | PaletteEditSave
        | PaletteApply { .. }
        | PaletteInclude { .. }
        | PaletteCopy { .. }
        | PaletteMove { .. }
        | PaletteRenumber { .. }
        | PaletteDelete { .. }
        | PaletteLegend { .. }
        | SettingsPalette { .. }
        | PlaybackRecord(_)
        | PlaybackChange { .. }
        | PlaybackLegend { .. }
        | PlaybackCopy { .. }
        | PlaybackMove { .. }
        | PlaybackDelete { .. }
        | PageLegend { .. }
        | EasySet { .. }
        | TimelineCreate { .. }
        | TimelineSet { .. }
        | TimelineTrack { .. }
        | TimelinePut { .. }
        | TimelineRemove { .. }
        | TimelineMove { .. }
        | TimelineMarkers { .. }
        | EasyCode { .. }
        | SettingsPlayback(_)
        | PlaybackOptions { .. }
        | ChaseDirection { .. }
        | CueEdit { .. }
        | CueTimes { .. }
        | CueDelete { .. }
        | CueRenumber { .. }
        | CueRenumberAll { .. }
        | CueCopy { .. }
        | CueBlock { .. }
        | CueRemove { .. }
        | CueOff { .. }
        | PlaybackInclude { .. }
        | Update { .. }
        | CueRemoveEffect { .. }
        | MasterRecord { .. }
        | GroupMasterRecord { .. }
        | MasterGroup { .. } => Class::Edit,
    }
}

/// The wire name of an attribute group (IPC-11), for labels.
fn group_name(group: &cmdmx_core::attribute::AttributeGroup) -> String {
    serde_json::to_value(group)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// "Patch move 3" for one fixture, "Patch move 6 fixtures" for a range (IPC-40).
fn range_label(verb: &str, ids: &[u32]) -> String {
    match ids {
        [id] => format!("Patch {verb} {id}"),
        [] => format!("Patch {verb}"),
        _ => format!("Patch {verb} {} fixtures", ids.len()),
    }
}

/// PAT-29, 31: `Park 301` or `Park 4 fixtures`.
fn park_label(verb: &str, ids: &[u32]) -> String {
    match ids {
        [id] => format!("{verb} {id}"),
        [] => verb.to_string(),
        _ => format!("{verb} {} fixtures", ids.len()),
    }
}

/// IPC-61: `Copy playback 3`, or `Copy 3 playbacks to 3.1` for a list.
fn list_label<T: std::fmt::Display>(
    verb: &str,
    noun: &str,
    ids: &[T],
    to: Option<String>,
) -> String {
    match (ids, to) {
        ([id], _) => format!("{verb} {noun} {id}"),
        (_, Some(to)) => format!("{verb} {} {noun}s to {to}", ids.len()),
        _ => format!("{verb} {} {noun}s", ids.len()),
    }
}

fn cell_label(c: &cmdmx_core::palette::Cell) -> String {
    format!("{:?} {}", c.window, c.handle)
}

/// UNDO-01, 05: the step's label and its coalescing key.
fn label(cmd: &ipc::Command) -> (String, Option<String>) {
    use ipc::Command::*;
    let (label, key) = match cmd {
        Line { tokens } => (tokens.join(" "), None),
        Clear | ClearWith { .. } => ("Clear".into(), None),
        Locate { .. } => ("Locate".into(), None),
        Off {
            groups: Some(groups),
            ..
        } => {
            let names: Vec<String> = groups.iter().map(group_name).collect();
            (format!("Off {}", names.join(" ")), None)
        }
        Off {
            attribute: Some(attribute),
            ..
        } => (format!("Off {attribute}"), None),
        Off { .. } => ("Off".into(), None),
        RemDim => ("Rem Dim".into(), None),
        Flip => ("Flip".into(), None),
        Align(_) => ("Align".into(), None),
        SettingsProgrammer(_) => ("Settings".into(), None),
        Select { .. }
        | SelectGroup { .. }
        | Step { .. }
        | Pattern { .. }
        | Order(_)
        | Grid(_)
        | GridShortcut(_)
        | All => ("Select".into(), Some("select".into())),
        Deselect => ("Deselect".into(), None),
        CueOrder { list, cue, .. } => (format!("Fixture order {list}/{cue}"), None),
        Wheel { attribute, .. } => (
            format!("Wheel {attribute}"),
            Some(format!("wheel:{attribute}")),
        ),
        ProgrammerSet { attribute, .. } => {
            (format!("Set {attribute}"), Some(format!("set:{attribute}")))
        }
        ProgrammerType { attribute, .. } => (format!("Set {attribute}"), None),
        EffectApply(a, _) => (
            match a {
                cmdmx_core::effect::EffectApply::Look(name) => format!("Effect {name}"),
                cmdmx_core::effect::EffectApply::Shape { shape, .. } => {
                    use cmdmx_core::effect::Shape;
                    match shape {
                        Shape::Wave(w) => format!("Effect {w:?}"),
                        Shape::Path(p) => format!("Effect {p:?}"),
                        Shape::Colour(c) => format!("Effect {c:?}"),
                        Shape::Steps => "Effect Steps".into(),
                        Shape::Map(m) => format!("Effect {m:?}"),
                    }
                }
                cmdmx_core::effect::EffectApply::Palette(n) => format!("Effect palette {n}"),
            },
            None,
        ),
        EffectSet(set) => (
            format!("Effect {}", set.name()),
            Some(format!("effect:{}", set.name())),
        ),
        ImageImport { .. } => ("Import image".into(), None),
        ImageRename { .. } => ("Rename image".into(), None),
        ImageRemove { .. } => ("Remove image".into(), None),
        MediaImport { .. } | MediaAddedMany(..) => ("Import media".into(), None),
        MediaRelink { .. } | MediaRelinked { .. } => ("Relink media".into(), None),
        MediaReplace { .. } | MediaReplaced { .. } => ("Replace media".into(), None),
        MediaSourceAdd { .. } => ("Add source".into(), None),
        MediaTag { .. } => ("Tag media".into(), None),
        MediaRemoveUnused => ("Remove unused media".into(), None),
        MediaRename { .. } => ("Rename media".into(), None),
        MediaRemove { .. } => ("Remove media".into(), None),
        ZoneCreate { name, .. } => (format!("Create zone {name}"), None),
        ZoneFromSelection { name, .. } => (format!("Create zone {name}"), None),
        ZoneSet { .. } => ("Zone set".into(), None),
        ZoneRename { .. } => ("Rename zone".into(), None),
        ZoneOrder { .. } => ("Order zone".into(), None),
        ZoneDelete { .. } => ("Delete zone".into(), None),
        ZoneExclude { .. } => ("Zone exclude".into(), None),
        ZoneInclude { .. } => ("Zone include".into(), None),
        ZoneLayerAdd { .. } => ("Add layer".into(), None),
        ZoneContentAdd { .. } => ("Add content".into(), None),
        ZoneLayerRemove { .. } => ("Remove layer".into(), None),
        ZoneLayerMove { .. } => ("Move layer".into(), None),
        ZoneLayerSet { set, .. } => {
            let name = serde_json::to_value(set)
                .ok()
                .and_then(|v| v.as_object()?.keys().next().cloned())
                .unwrap_or_default();
            (format!("Layer {name}"), None)
        }
        EffectSelect { .. } => ("Select effect".into(), None),
        EffectRemove { .. } => ("Remove effect".into(), None),
        EffectStop { .. } => ("Stop effect".into(), None),
        EffectSteps { op, .. } => {
            use cmdmx_core::effect::StepsOp as S;
            let what = match op {
                S::Add => "add".to_string(),
                S::Finish => "finish".to_string(),
                S::Update { index } => format!("update step {}", index + 1),
                S::Insert { index } => format!("insert step {}", index + 1),
                S::Remove { index } => format!("remove step {}", index + 1),
                S::Move { index, .. } => format!("move step {}", index + 1),
                S::Set { index, .. } => format!("set step {}", index + 1),
            };
            (format!("Step effect: {what}"), None)
        }
        EffectRestart => ("Restart effects".into(), None),
        ProfileSave(p) => (format!("Edit profile {}", p.model), None),
        Colour { .. } | CtStep { .. } | Gel { .. } => ("Colour".into(), Some("colour".into())),
        RecordGroup { group, .. } => (format!("Record group {group}"), None),
        DeleteGroup { groups } => (list_label("Delete", "group", groups, None), None),
        CopyGroup { groups, to, .. } => (
            list_label("Copy", "group", groups, Some(to.to_string())),
            None,
        ),
        MoveGroup { groups, to, .. } => (
            list_label("Move", "group", groups, Some(to.to_string())),
            None,
        ),
        GroupLegend { group, .. } => (format!("Legend group {group}"), None),
        OutputAdd { .. } => ("Add output".into(), None),
        OutputEdit { .. } => ("Edit output".into(), None),
        OutputRemove { .. } => ("Remove output".into(), None),
        PatchAdd { .. } => ("Patch add".into(), None),
        PatchRdm { uids, .. } => (
            format!(
                "Patch RDM {} device{}",
                uids.len(),
                if uids.len() == 1 { "" } else { "s" }
            ),
            None,
        ),
        PatchMove { ids, .. } => (range_label("move", ids), None),
        PatchPark { ids } => (park_label("Park", ids), None),
        PatchUnpark { ids } => (park_label("Unpark", ids), None),
        PatchRemove { ids } if ids.len() > 1 => (range_label("remove", ids), None),
        PatchRemove { .. } => ("Patch remove".into(), None),
        PatchRenumber { ids, .. } => (range_label("renumber", ids), None),
        PatchName { ids, .. } => (range_label("name", ids), None),
        PatchChangeMode { ids, .. } => (range_label("mode", ids), None),
        PatchExchange { ids, .. } => (park_label("Exchange", ids), None),
        PatchUpdateProfile { profile, library } => {
            let model = library.as_ref().map_or(profile.as_str(), |p| &p.model);
            (format!("Update profile {model}"), None)
        }
        PatchCopy { ids, .. } => (park_label("Copy", ids), None),
        PatchSwapAddresses { .. } => ("Swap addresses".into(), None),
        PatchBehaviour { ids, .. } => (park_label("Behaviour", ids), None),
        PatchBehaviourReset { ids } => (park_label("Reset behaviour", ids), None),
        PatchFreeze { ids, frozen, .. } => (
            park_label(if *frozen { "Freeze" } else { "Unfreeze" }, ids),
            None,
        ),
        PatchSwapPanTilt { ids, .. } => (park_label("Swap pan/tilt", ids), None),
        PatchIgnoreMasters { ids, .. } => (park_label("Ignore masters", ids), None),
        PatchPlace { ids, .. } => (park_label("Place", ids), None),
        PatchPlaceEach { places } => {
            let ids: Vec<u32> = places.iter().map(|(id, _)| *id).collect();
            (park_label("Place", &ids), None)
        }
        PatchUnplace { ids } => (park_label("Unplace", ids), None),
        PatchArrange { ids, .. } => (park_label("Arrange", ids), None),
        PatchAlign { ids, .. } => (park_label("Align", ids), None),
        PatchDistribute { ids, .. } => (park_label("Distribute", ids), None),
        SettingsPlan { .. } => ("Plan grid".into(), None),
        PatchHandle { id, .. } => (format!("Patch handle {id}"), None),
        PaletteRecord(_) => ("Record palette".into(), None),
        PaletteEditSave => ("Save palette".into(), None),
        PaletteApply { number, .. } => (format!("Apply palette {number}"), None),
        PaletteInclude { number } => (format!("Include palette {number}"), None),
        PaletteCopy { numbers, to, .. } => (
            list_label("Copy", "palette", numbers, Some(cell_label(to))),
            None,
        ),
        PaletteMove { numbers, to, .. } => (
            list_label("Move", "palette", numbers, Some(cell_label(to))),
            None,
        ),
        PaletteRenumber { number, .. } => (format!("Renumber palette {number}"), None),
        PaletteDelete { numbers } => (list_label("Delete", "palette", numbers, None), None),
        PaletteLegend { number, .. } => (format!("Palette {number} legend"), None),
        SettingsPalette { .. } => ("Palette settings".into(), None),
        PlaybackRecord(_) => ("Record playback".into(), None),
        PlaybackChange { id, .. } | PlaybackOptions { id, .. } => {
            (format!("Playback {id} options"), None)
        }
        PlaybackLegend { id, .. } => (format!("Playback {id} legend"), None),
        PlaybackCopy {
            ids, page, slot, ..
        } => (
            list_label("Copy", "playback", ids, Some(format!("{page}.{slot}"))),
            None,
        ),
        PlaybackMove {
            ids, page, slot, ..
        } => (
            list_label("Move", "playback", ids, Some(format!("{page}.{slot}"))),
            None,
        ),
        PlaybackDelete { ids } => (list_label("Delete", "playback", ids, None), None),
        PageLegend { page, .. } => (format!("Page {page} legend"), None),
        EasySet { .. } => ("Edit Easy view".into(), None),
        TimelineCreate { .. } => ("New timeline".into(), None),
        TimelineSet { .. } => ("Timeline options".into(), None),
        TimelineTrack { on: true, .. } => ("Add track".into(), None),
        TimelineTrack { .. } => ("Remove track".into(), None),
        // UNDO-05: a drag on an edge or a point is one step.
        TimelinePut { id, puts } => (
            "Edit timeline".into(),
            puts.iter()
                .map(|p| p.id)
                .collect::<Option<Vec<_>>>()
                .map(|ids| format!("timeline.put:{id}:{ids:?}")),
        ),
        TimelineRemove { .. } => ("Remove from timeline".into(), None),
        TimelineMove { id, items, .. } => (
            "Move on timeline".into(),
            Some(format!("timeline.move:{id}:{items:?}")),
        ),
        TimelineMarkers { .. } => ("Timeline markers".into(), None),
        EasyCode { .. } => ("Set Easy code".into(), None),
        SettingsPlayback(_) => ("Playback settings".into(), None),
        CueEdit { .. } => ("Edit cue".into(), None),
        CueTimes { cues, .. } if cues.len() > 1 => (format!("Edit {} cues", cues.len()), None),
        CueTimes { .. } => ("Edit cue".into(), None),
        CueDelete { cues, .. } if cues.len() > 1 => (format!("Delete {} cues", cues.len()), None),
        CueDelete { .. } => ("Delete cue".into(), None),
        CueRenumber { .. } | CueRenumberAll { .. } => ("Renumber cue".into(), None),
        CueCopy { .. } => ("Copy cue".into(), None),
        CueBlock { cues, copy, .. } => {
            let verb = if *copy { "Copy" } else { "Move" };
            match cues.len() {
                1 => (format!("{verb} cue"), None),
                n => (format!("{verb} {n} cues"), None),
            }
        }
        CueRemove { .. } => ("Remove cue value".into(), None),
        CueOff { off: true, .. } => ("Cue value off".into(), None),
        CueOff { .. } => ("Cue value on".into(), None),
        CueRemoveEffect { .. } => ("Remove cue effect".into(), None),
        PlaybackInclude { .. } => ("Include cue".into(), None),
        Update { .. } => ("Update".into(), None),
        MasterRecord { .. } | GroupMasterRecord { .. } => ("Record master".into(), None),
        MasterGroup { .. } => ("Group master".into(), None),
        _ => ("Edit".into(), None),
    };
    (label, key)
}

/// PAT-52: a random RFC 4122 version 4 uuid, lower-case; from `/dev/urandom`, else from hashing
/// a counter and the time (never a panic).
pub(crate) fn uuid_v4() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Read;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut bytes = [0u8; 16];
    let read = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes));
    if read.is_err() {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        for (i, half) in bytes.chunks_mut(8).enumerate() {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(n);
            h.write_u128(t);
            h.write_usize(i);
            for (b, v) in half.iter_mut().zip(h.finish().to_le_bytes()) {
                *b = v;
            }
        }
    }
    let mut out = String::with_capacity(36);
    for (i, b) in bytes.iter().enumerate() {
        let b = match i {
            6 => (b & 0x0f) | 0x40,
            8 => (b & 0x3f) | 0x80,
            _ => *b,
        };
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// UNDO-01, 04, 14, 15: run a command through the history by its class.
fn run(
    engine: &mut Engine,
    history: &mut History,
    cmd: ipc::Command,
    now: f64,
) -> Result<(), CoreError> {
    // IPC-67: `confirm` lets a stored change through PRG-108's guard in Blind.
    let (confirm, cmd) = match cmd {
        ipc::Command::Confirmed(c) => (true, *c),
        c => (false, c),
    };
    // PAL-36: while a palette is edited these say so and change nothing.
    if blocked_by_edit(&cmd) {
        engine.edit_refusal()?;
    }
    let save = matches!(cmd, ipc::Command::PaletteEditSave);
    let result = match (class(&cmd), &cmd) {
        (_, ipc::Command::Undo) => history.undo(engine).map(drop),
        (_, ipc::Command::Redo) => history.redo(engine).map(drop),
        (Class::Edit, _) => {
            let (mut label, key) = label(&cmd);
            if matches!(
                cmd,
                ipc::Command::Off {
                    groups: None,
                    attribute: None
                }
            ) {
                label = format!("Off {}", group_name(&engine.active_group())); // IPC-34
            }
            history.edit(engine, &label, key.as_deref(), |e| {
                e.guarded(confirm, |e| apply(e, cmd, now))?;
                e.give_uuids(&mut uuid_v4); // PAT-52: part of the same undo step
                Ok(())
            })
        }
        (Class::Live, _) => {
            history.live();
            apply(engine, cmd, now)
        }
        (Class::Reset | Class::Neutral, _) => apply(engine, cmd, now),
    };
    // PAL-37: a stored Save gives the programmer back (after the history step, which holds the
    // programmer set aside either way).
    if save && result.is_ok() {
        engine.end_palette_edit();
    }
    result
}

/// PAL-36: the commands that record, update, copy, move or delete something.
fn blocked_by_edit(cmd: &ipc::Command) -> bool {
    use ipc::Command::*;
    matches!(
        cmd,
        PaletteRecord(_)
            | PaletteCopy { .. }
            | PaletteMove { .. }
            | PaletteDelete { .. }
            | PlaybackRecord(_)
            | PlaybackCopy { .. }
            | PlaybackMove { .. }
            | PlaybackDelete { .. }
            | CueCopy { .. }
            | CueDelete { .. }
            | CueBlock { .. }
            | CueRemove { .. }
            | CueRemoveEffect { .. }
            | RecordGroup { .. }
            | CopyGroup { .. }
            | MoveGroup { .. }
            | DeleteGroup { .. }
            | MasterRecord { .. }
            | GroupMasterRecord { .. }
            | Update { .. }
            | PatchCopy { .. }
            | PatchMove { .. }
            | PatchRemove { .. }
            | OutputRemove { .. }
    )
}

/// IPC-50, CTL-73: lock or unlock; every client and every surface hears of a change.
fn set_lock(
    lock: &mut ipc::Lock,
    control: &mut control::Control,
    clients: &mut ipc::Clients,
    on: bool,
    code: Option<&str>,
) -> Result<(), &'static str> {
    if lock.set(on, code)? {
        control.set_locked(on);
        clients.broadcast(&ipc::locked_delta(on));
    }
    Ok(())
}

/// CTL-16: a client's command; the surfaces hear of a press or release that ran.
fn run_client(
    control: &mut control::Control,
    engine: &mut Engine,
    history: &mut History,
    cmd: ipc::Command,
    now: f64,
) -> Result<(), CoreError> {
    use ipc::Command::*;
    let heard = matches!(
        cmd,
        PlaybackFlash { .. } | PlaybackSwop { .. } | PlaybackButton { .. } | DboSet { .. }
    )
    .then(|| cmd.clone());
    let dbo = engine.dbo();
    run(engine, history, cmd, now)?;
    if let Some(c) = heard {
        control.client_command(&c, engine);
    } else if engine.dbo() != dbo {
        // An Easy tile, say, that switches it.
        control.client_command(&DboSet { on: !dbo }, engine);
    }
    Ok(())
}

/// CTL-06: a command from a control surface runs like one from the app; a refusal names the device.
fn run_control(
    engine: &mut Engine,
    history: &mut History,
    device: &str,
    cmd: ipc::Command,
    now: f64,
) -> Result<(), String> {
    run(engine, history, cmd, now).map_err(|e| format!("{device}: {e}"))
}

/// IPC-31
fn undo_info(history: &History, run: &Arc<str>) -> ipc::UndoInfo {
    ipc::UndoInfo {
        undo: history.undo_label().map(str::to_string),
        redo: history.redo_label().map(str::to_string),
        step: history.step(),
        last: history.last(),
        run: Arc::clone(run),
        by: history.by(),
    }
}

/// SHW-18: printed by `--help` (stdout, exit 0) and after a bad argument (stderr, exit 2).
const USAGE: &str = "\
usage: cmdmx-daemon [options]
  --ticks <n>             stop after n ticks (default: run until stopped)
  --no-artnet             do not send Art-Net this run (the show keeps its nodes)
  --no-sacn               do not send sACN this run (the show keeps its nodes)
  --no-serial             do not send serial DMX this run (the show keeps its nodes)
  --ipc-port <n>          WebSocket port on 127.0.0.1 (default 7319)
  --rdm-node-port <n>     UDP port RDM packets go to at a node (default 6454)
  --demo                  fader 1 breathes
  --qlcplus-dir <path>    QLC+ fixture files (default: bundled vendor/qlcplus/fixtures)
  --profiles-dir <path>   saved profiles (default ~/Library/Application Support/CMDMX/profiles)
  --show-dir <path>       shows folder (default ~/Documents/CMDMX/Shows)
  --media-helper <path>   the video helper (default: cmdmx-media beside the daemon, else the local app's)
  -h, --help              print this and exit
";

/// ZON-13: `cmdmx-media` beside the daemon (the app bundle); a daemon built in a checkout (`app` exists)
/// takes the local app's, also when that is built later.
fn default_media_helper(daemon: Option<&Path>, app: &Path) -> PathBuf {
    let beside = daemon.and_then(Path::parent).map(|d| d.join("cmdmx-media"));
    match beside {
        Some(b) if b.is_file() => b,
        _ if app.is_dir() => app.join(".build/CMDMX.app/Contents/MacOS/cmdmx-media"),
        Some(b) => b,
        None => PathBuf::from("cmdmx-media"),
    }
}

struct Cli {
    /// `--help`/`-h`: print USAGE and exit 0 (SHW-18).
    help: bool,
    ticks: Option<u64>,
    /// `--no-artnet`, `--no-sacn`, `--no-serial`: kinds that do not send this run (OUT-32).
    kill: output::Kill,
    /// `--ipc-port <n>`: WebSocket port on 127.0.0.1 (IPC-01).
    ipc_port: u16,
    /// `--rdm-node-port <n>`: where RDM packets go at a node (OUT-44); 6454 for real nodes.
    rdm_node_port: u16,
    /// `--demo`: fader 1 breathes (IPC-09).
    demo: bool,
    /// `--qlcplus-dir <path>`: the bundled QLC+ fixture files (LIB-13).
    qlcplus_dir: PathBuf,
    /// `--profiles-dir <path>`: the user's saved profiles (LIB-12).
    profiles_dir: PathBuf,
    /// `--show-dir <path>`: the shows folder (SHW-09).
    show_dir: PathBuf,
    /// Where a deleted show goes (SHW-22); `<show-dir>/Trash` with `--show-dir`.
    trash_dir: PathBuf,
    /// Where the last open show is remembered; `<show-dir>/state.json` with `--show-dir`.
    state_file: PathBuf,
    /// Mapping files of the control layer (CTL-23); `<show-dir>/control` with `--show-dir`.
    control_dir: PathBuf,
    /// ZON-12: the video files; `<show-dir>/Media` with `--show-dir`.
    media_dir: PathBuf,
    /// TML-19: where the waveforms are kept.
    cache_dir: PathBuf,
    /// `--media-helper <path>` (ZON-13); none: `default_media_helper`.
    media_helper: Option<PathBuf>,
    /// `--show-dir` / `--profiles-dir` were given: BRD-08 leaves those paths alone.
    show_dir_flag: bool,
    profiles_dir_flag: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Cli, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut cli = Cli {
        help: false,
        ticks: None,
        kill: output::Kill::default(),
        ipc_port: 7319,
        rdm_node_port: ARTNET_PORT,
        demo: false,
        qlcplus_dir: PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../vendor/qlcplus/fixtures"
        )),
        profiles_dir: home.join("Library/Application Support/CMDMX/profiles"),
        show_dir: home.join("Documents/CMDMX/Shows"),
        trash_dir: home.join(".Trash"),
        state_file: home.join("Library/Application Support/CMDMX/state.json"),
        control_dir: home.join("Library/Application Support/CMDMX/control"),
        media_dir: home.join("Documents/CMDMX/Media"),
        cache_dir: home.join("Library/Caches/CMDMX/waveforms"),
        media_helper: None,
        show_dir_flag: false,
        profiles_dir_flag: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                cli.help = true;
                return Ok(cli);
            }
            "--ticks" => {
                let v = args.next().unwrap_or_default();
                cli.ticks = Some(
                    v.parse()
                        .map_err(|_| format!("--ticks: '{v}' is not a whole number"))?,
                );
            }
            "--no-artnet" => cli.kill.artnet = true,
            "--no-sacn" => cli.kill.sacn = true,
            "--no-serial" => cli.kill.serial = true,
            // OUT-32: the nodes live in the show now.
            "--artnet-target" | "--sacn-unicast" | "--sacn-priority" | "--serial" => {
                return Err(format!(
                    "{arg} is gone: output is set per show on the Output screen"
                ));
            }
            "--ipc-port" => {
                let v = args.next().unwrap_or_default();
                cli.ipc_port = v
                    .parse()
                    .map_err(|_| format!("--ipc-port: '{v}' is not a port number"))?;
            }
            "--rdm-node-port" => {
                let v = args.next().unwrap_or_default();
                cli.rdm_node_port = v
                    .parse()
                    .map_err(|_| format!("--rdm-node-port: '{v}' is not a port number"))?;
            }
            "--demo" => cli.demo = true,
            "--media-helper" => {
                cli.media_helper = Some(args.next().ok_or("--media-helper: missing path")?.into());
            }
            "--qlcplus-dir" => {
                cli.qlcplus_dir = args.next().ok_or("--qlcplus-dir: missing path")?.into();
            }
            "--profiles-dir" => {
                cli.profiles_dir = args.next().ok_or("--profiles-dir: missing path")?.into();
                cli.profiles_dir_flag = true;
            }
            "--show-dir" => {
                cli.show_dir = args.next().ok_or("--show-dir: missing path")?.into();
                cli.state_file = cli.show_dir.join("state.json");
                cli.trash_dir = cli.show_dir.join("Trash");
                cli.control_dir = cli.show_dir.join("control");
                cli.media_dir = cli.show_dir.join("Media");
                cli.cache_dir = cli.show_dir.join("Caches/waveforms");
                cli.show_dir_flag = true;
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(cli)
}

fn demo_engine() -> Result<Engine, cmdmx_core::CoreError> {
    let mut engine = Engine::new(Settings::default());
    let mut dimmer = Profile::from_attributes(vec![AttributeDef::new(
        "Dimmer",
        AttributeGroup::I,
        AttributeKind::Htp,
        1,
    )]);
    dimmer.manufacturer = "Demo".into();
    dimmer.model = "Dimmer".into();
    dimmer.source = "demo".into();
    // IPC-14: every demo profile is patched under its own `<manufacturer>/<model>` key.
    let dimmer_key = format!("{}/{}", dimmer.manufacturer, dimmer.model);
    engine.add_profile(&dimmer_key, dimmer)?;
    // IPC-09: one dimmer per fader, playback n -> fixture n at address n.
    for n in 1..=u32::from(Settings::default().faders_per_page) {
        engine.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: n,
            number: 0,
            name: String::new(),
            handle: None,
            profile: dimmer_key.clone(),
            mode: None,
            universe: 1,
            address: n as u16,
        })?;
        // PBK-01: where playback n sits, on page 1 while n is up to `faders_per_page`.
        engine.add_playback(Playback::new(
            n,
            1,
            u16::try_from(n).unwrap_or(1),
            BTreeMap::from([(
                Item::fixture(n),
                BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
            )]),
        ));
    }
    // IPC-14: the church rig on universe 1, each fixture right after the previous one.
    let mut address = 9;
    for (ids, json) in [
        (101..=104, WASH),
        (201..=208, RGBW_PAR),
        (211..=216, RGBL_PAR),
        (221..=226, RGB_PAR),
        (301..=306, ""),
    ] {
        let (key, footprint) = if json.is_empty() {
            (dimmer_key.clone(), 1)
        } else {
            let profile = Profile::from_json(json)?;
            let key = format!("{}/{}", profile.manufacturer, profile.model);
            let footprint = profile.modes.first().map_or(1, |m| m.footprint);
            engine.add_profile(&key, profile)?;
            (key, footprint)
        };
        for id in ids {
            engine.patch(Fixture {
                parked: false,
                behaviour: Default::default(),
                swap_pan_tilt: false,
                ignore_masters: false,
                frozen_cells: Default::default(),
                place: None,
                uuid: None,
                id,
                number: 0,
                name: String::new(),
                handle: None,
                profile: key.clone(),
                mode: None,
                universe: 1,
                address,
            })?;
            address += footprint;
        }
    }
    // Groups 1 All, 2 Washes, 3 Pars, 4 Front spots; the demo starts with nothing selected.
    let all = || {
        (101..=104)
            .chain(201..=208)
            .chain(211..=216)
            .chain(221..=226)
            .chain(301..=306)
    };
    let groups: [Vec<u32>; 4] = [
        all().collect(),
        (101..=104).collect(),
        (201..=208).chain(211..=216).chain(221..=226).collect(),
        (301..=306).collect(),
    ];
    // PBK-04: page 2 holds the washes (playback 9) and the front spots (playback 10) at full.
    let per_page = u32::from(Settings::default().faders_per_page);
    for (slot, ids) in [(1, 101..=104), (2, 301..=306)] {
        engine.add_playback(Playback::new(
            per_page + u32::from(slot),
            2,
            slot,
            ids.map(|f| {
                (
                    Item::fixture(f),
                    BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
                )
            })
            .collect(),
        ));
    }
    for (group, members) in (1..).zip(groups) {
        for id in members {
            engine.select_fixture(id)?;
        }
        engine.record_group(group)?;
        engine.clear_selection();
    }
    // EZY-05: the page 1 looks in slot order, and the master tiles; no code.
    let mut page_1: Vec<_> = engine.playbacks().filter(|p| p.page == 1).collect();
    page_1.sort_by_key(|p| p.slot);
    let tile = |kind, playback| cmdmx_core::easy::Tile {
        kind,
        playback,
        max: None,
        legend: None,
    };
    use cmdmx_core::easy::TileKind;
    let looks = (page_1.iter())
        .map(|p| tile(TileKind::Look, Some(p.id)))
        .collect();
    engine.set_easy(vec![
        cmdmx_core::easy::Section {
            name: "Looks".into(),
            solo: true,
            tiles: looks,
        },
        cmdmx_core::easy::Section {
            name: "Master".into(),
            solo: false,
            tiles: vec![
                tile(TileKind::GrandMaster, None),
                tile(TileKind::Blackout, None),
            ],
        },
    ])?;
    engine.give_uuids(&mut uuid_v4); // PAT-52
    Ok(engine)
}

/// IPC-14: Dimmer, 16-bit Pan, Tilt, Zoom, RGB mixing and a White emitter on nine channels.
const WASH: &str = r#"{"manufacturer":"Demo","model":"Wash","source":"demo","modes":[{"name":"default","footprint":9,"colour":{"system":"RGB","components":[{"channel":6},{"channel":7},{"channel":8}]},"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},{"name":"Pan","group":"P","kind":"Ltp","channel":2,"fine_channel":3,"default":0.5},{"name":"Tilt","group":"P","kind":"Ltp","channel":4,"default":0.5},{"name":"Zoom","group":"B","kind":"Ltp","channel":5},{"name":"White","group":"C","kind":"Ltp","channel":9,"emitter":true}]}]}"#;

/// IPC-14: Dimmer, RGB mixing and a White emitter on five channels.
const RGBW_PAR: &str = r#"{"manufacturer":"Demo","model":"RGBW Par","source":"demo","modes":[{"name":"default","footprint":5,"colour":{"system":"RGB","components":[{"channel":2},{"channel":3},{"channel":4}]},"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},{"name":"White","group":"C","kind":"Ltp","channel":5,"emitter":true}]}]}"#;

/// IPC-14: RGB mixing and a Lime emitter on four channels, with a virtual dimmer.
const RGBL_PAR: &str = r#"{"manufacturer":"Demo","model":"RGB+Lime Par","source":"demo","modes":[{"name":"default","footprint":4,"virtual_dimmer":true,"colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]},"attributes":[{"name":"Lime","group":"C","kind":"Ltp","channel":4,"emitter":true}]}]}"#;

/// IPC-14: Showtec LED Par 56 "6 Channel": RGB, Mode, Speed and Strobe, with a virtual dimmer.
const RGB_PAR: &str = r#"{"manufacturer":"Showtec","model":"LED Par 56 6 Channel","source":"demo","modes":[{"name":"default","footprint":6,"virtual_dimmer":true,"colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]},"attributes":[{"name":"Mode","group":"S","kind":"Ltp","channel":4},{"name":"Speed","group":"S","kind":"Ltp","channel":5},{"name":"Strobe","group":"I","kind":"Ltp","channel":6}]}]}"#;

/// Once a second: channel 1 of each universe, so a human can see the tick runs.
fn report(engine: &Engine) {
    for (universe, frame) in engine.universes() {
        eprintln!("universe {universe}: ch1={}", frame.channel(1).unwrap_or(0));
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::expect_used
)]
mod tests {
    use super::*;
    use cmdmx_core::colour::ColourModel;
    use cmdmx_core::patch::{Handle, PatchAdd};
    use cmdmx_core::programmer::Resolution;
    use cmdmx_core::undo::History;

    fn args(s: &str) -> impl Iterator<Item = String> + '_ {
        s.split_whitespace().map(String::from)
    }

    #[test]
    fn out_32_config_flags_are_gone_with_a_pointer_to_the_output_screen() {
        for (flag, value) in [
            ("--artnet-target", " 192.168.1.20"),
            ("--sacn-unicast", " 10.0.0.5"),
            ("--sacn-priority", " 150"),
            ("--serial", " /dev/cu.usbserial-X"),
            ("--serial", ""),
        ] {
            let e = parse_args(args(&format!("{flag}{value}"))).err().unwrap();
            assert_eq!(
                e,
                format!("{flag} is gone: output is set per show on the Output screen")
            );
        }
        for flag in [
            "--artnet-target",
            "--sacn-unicast",
            "--sacn-priority",
            "--serial",
        ] {
            assert!(!USAGE.contains(flag), "{flag} is still in the usage");
        }
    }

    #[test]
    fn out_32_no_flags_are_kill_switches_for_this_run() {
        let cli = parse_args(args("")).unwrap();
        assert_eq!(cli.kill, output::Kill::default(), "everything sends");
        assert_eq!(cli.ticks, None);
        let cli = parse_args(args("--no-sacn --ticks 5")).unwrap();
        assert_eq!(
            cli.kill,
            output::Kill {
                artnet: false,
                sacn: true,
                serial: false
            }
        );
        assert_eq!(cli.ticks, Some(5));
        let cli = parse_args(args("--no-artnet --no-serial")).unwrap();
        assert!(cli.kill.artnet && cli.kill.serial && !cli.kill.sacn);
        for flag in ["--no-artnet", "--no-sacn", "--no-serial"] {
            let line = USAGE
                .lines()
                .find(|l| l.trim_start().starts_with(flag))
                .unwrap();
            assert!(line.contains("this run"), "{line}");
        }
    }

    #[test]
    fn ipc_01_ipc_port_flag() {
        assert_eq!(parse_args(args("")).unwrap().ipc_port, 7319);
        assert_eq!(parse_args(args("--ipc-port 9001")).unwrap().ipc_port, 9001);
        assert!(parse_args(args("--ipc-port nope")).is_err());
        assert!(parse_args(args("--ipc-port")).is_err());
    }

    #[test]
    fn ipc_09_breathing_demo_only_with_demo_flag() {
        assert!(!parse_args(args("")).unwrap().demo);
        assert!(parse_args(args("--demo")).unwrap().demo);
    }

    fn church() -> Vec<u32> {
        (101..=104)
            .chain(201..=208)
            .chain(211..=216)
            .chain(221..=226)
            .chain(301..=306)
            .collect()
    }

    #[test]
    fn shw_09_shows_folder_and_state_file() {
        let cli = parse_args(args("")).unwrap();
        assert!(cli.show_dir.ends_with("Documents/CMDMX/Shows"));
        assert!(cli
            .state_file
            .ends_with("Library/Application Support/CMDMX/state.json"));
        let cli = parse_args(args("--show-dir /tmp/shows")).unwrap();
        assert_eq!(cli.show_dir, PathBuf::from("/tmp/shows"));
        assert_eq!(cli.state_file, PathBuf::from("/tmp/shows/state.json"));
        assert!(parse_args(args("--show-dir")).is_err());
    }

    #[test]
    fn zon_12_the_media_folder_and_helper_flags() {
        let cli = parse_args(args("")).unwrap();
        assert!(cli.media_dir.ends_with("Documents/CMDMX/Media"));
        assert_eq!(cli.media_helper, None);
        let cli = parse_args(args("--show-dir /tmp/shows --media-helper /x/cmdmx-media")).unwrap();
        assert_eq!(cli.media_dir, PathBuf::from("/tmp/shows/Media"));
        assert_eq!(cli.media_helper, Some(PathBuf::from("/x/cmdmx-media")));
        assert!(parse_args(args("--media-helper")).is_err());
    }

    /// FIX-230: beside the daemon (the app bundle); a daemon built in a checkout takes the local app's.
    #[test]
    fn zon_13_the_media_helper_is_beside_the_daemon_or_in_the_local_app() {
        let dir = std::env::temp_dir().join(format!("cmdmx-helper-{}", std::process::id()));
        let (bundle, target, app) = (dir.join("bundle"), dir.join("target"), dir.join("app"));
        for d in [&bundle, &target, &app] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(bundle.join("cmdmx-media"), "").unwrap();
        let daemon = |d: &PathBuf| d.join("cmdmx-daemon");
        let local = app.join(".build/CMDMX.app/Contents/MacOS/cmdmx-media");
        // The bundle's own helper wins, a checkout on this Mac or not.
        let beside = bundle.join("cmdmx-media");
        assert_eq!(default_media_helper(Some(&daemon(&bundle)), &app), beside);
        // `cargo run`: the local app's helper, also when the app is built after the daemon starts.
        assert_eq!(default_media_helper(Some(&daemon(&target)), &app), local);
        // No checkout (a broken bundle on another Mac): the warning names the place beside the daemon.
        let gone = dir.join("no-checkout");
        let missing = target.join("cmdmx-media");
        assert_eq!(default_media_helper(Some(&daemon(&target)), &gone), missing);
        assert_eq!(
            default_media_helper(None, &gone),
            PathBuf::from("cmdmx-media")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shw_22_the_trash_follows_the_shows_folder() {
        let cli = parse_args(args("")).unwrap();
        assert!(cli.trash_dir.ends_with(".Trash"), "{:?}", cli.trash_dir);
        let cli = parse_args(args("--show-dir /tmp/shows")).unwrap();
        assert_eq!(cli.trash_dir, PathBuf::from("/tmp/shows/Trash"));
    }

    /// Every flag `parse_args` knows, `--help` included.
    const FLAGS: [&str; 13] = [
        "--help",
        "--ticks",
        "--no-artnet",
        "--no-sacn",
        "--no-serial",
        "--ipc-port",
        "--rdm-node-port",
        "--demo",
        "--qlcplus-dir",
        "--profiles-dir",
        "--show-dir",
        "--media-helper",
        "-h",
    ];

    #[test]
    fn shw_18_help_flag_asks_for_usage() {
        assert!(!parse_args(args("")).unwrap().help);
        assert!(parse_args(args("--help")).unwrap().help);
        assert!(parse_args(args("-h")).unwrap().help);
        assert!(parse_args(args("--show-dir /tmp/x --help")).unwrap().help);
    }

    #[test]
    fn shw_18_usage_names_every_flag_one_per_line() {
        // A flag's line starts with it (`-h, --help` shares one line).
        for flag in FLAGS {
            let lines = USAGE
                .lines()
                .filter(|l| {
                    l.split_whitespace()
                        .take(2)
                        .any(|w| w.trim_end_matches(',') == flag)
                })
                .count();
            assert_eq!(lines, 1, "{flag} must start exactly one usage line");
        }
    }

    #[test]
    fn shw_18_unknown_argument_is_an_error() {
        let e = parse_args(args("--bogus")).err().unwrap();
        assert_eq!(e, "unknown argument '--bogus'");
        assert!(parse_args(args("--ticks 1 -x")).is_err());
        assert!(parse_args(args("Kerk")).is_err());
        assert!(parse_args(args("--show-dir /tmp/x --helpme")).is_err());
    }

    #[test]
    fn shw_18_ticks_value_must_be_a_whole_number() {
        assert_eq!(parse_args(args("--ticks 5")).unwrap().ticks, Some(5));
        assert!(parse_args(args("--ticks nope")).is_err());
        assert!(parse_args(args("--ticks -1")).is_err());
        assert!(parse_args(args("--ticks")).is_err());
    }

    #[test]
    fn shw_03_demo_show_round_trips() {
        let meta = cmdmx_core::show::Meta {
            name: "Demo".into(),
            created: "2026-10-18T09:00:00Z".into(),
            modified: "2026-10-18T09:00:00Z".into(),
            app_version: "0.1.0".into(),
        };
        let show = demo_engine().unwrap().to_show(meta.clone());
        let (engine, warnings) = Engine::from_show(&show);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(engine.to_show(meta), show);
        let (reread, migrations) = cmdmx_core::show::Show::from_json(&show.to_json()).unwrap();
        assert!(migrations.is_empty());
        assert_eq!(reread, show);
    }

    #[test]
    fn ipc_14_demo_show_patches_the_church_rig_and_groups() {
        let engine = demo_engine().unwrap();
        let ids: Vec<u32> = engine.fixtures().map(|f| f.id).collect();
        let expected: Vec<u32> = (1..=8).chain(church()).collect();
        assert_eq!(ids, expected);
        let fixture = |id: u32| engine.fixtures().find(|f| f.id == id).unwrap();
        let addresses: Vec<u16> = [101, 104, 201, 208, 211, 216, 221, 226, 301, 306]
            .iter()
            .map(|&id| fixture(id).address)
            .collect();
        assert_eq!(addresses, [9, 36, 45, 80, 85, 105, 109, 139, 145, 150]);
        // VS2-47: each profile under its own manufacturer/model key (buttons show the model).
        for (id, profile) in [
            (1, "Demo/Dimmer"),
            (101, "Demo/Wash"),
            (201, "Demo/RGBW Par"),
            (211, "Demo/RGB+Lime Par"),
            (221, "Showtec/LED Par 56 6 Channel"),
            (301, "Demo/Dimmer"),
        ] {
            assert_eq!(fixture(id).profile, profile, "fixture {id}");
        }
        assert_eq!(engine.group(1), Some(church()));
        assert_eq!(engine.group(2), Some(vec![101, 102, 103, 104]));
        let pars: Vec<u32> = (201..=208).chain(211..=216).chain(221..=226).collect();
        assert_eq!(engine.group(3), Some(pars.clone()));
        assert_eq!(engine.group(4), Some(vec![301, 302, 303, 304, 305, 306]));
        assert!(engine.programmer().selection().is_empty());
        assert!(engine.programmer().is_empty());
    }

    #[test]
    fn ipc_14_demo_profile_save_reaches_its_fixtures() {
        let mut e = demo_engine().unwrap();
        // The key is what profile.save installs under (IPC-38), so an edited copy lands on it.
        for f in e.fixtures() {
            let p = e.profile(&f.profile).unwrap();
            assert_eq!(
                f.profile,
                format!("{}/{}", p.manufacturer, p.model),
                "fixture {}",
                f.id
            );
        }
        let key = e.fixture(201).unwrap().profile.clone();
        let mut p = e.profile(&key).unwrap().clone();
        for m in &mut p.modes {
            for a in &mut m.attributes {
                if a.name == "White" {
                    a.default = 0.5;
                }
            }
        }
        let save = serde_json::json!({"v":1,"cmd":"profile.save","profile":p}).to_string();
        let mut h = History::default();
        undo_run(&mut e, &mut h, &save).unwrap();
        for id in 201..=208 {
            let f = e.fixture(id).unwrap();
            let white = e.profile(&f.profile).unwrap().modes[0]
                .attributes
                .iter()
                .find(|a| a.name == "White")
                .unwrap()
                .default;
            assert_eq!(white, 0.5, "fixture {id}");
        }
    }

    #[test]
    fn ipc_14_demo_pars_mix_colour_on_every_colour_system() {
        let mut engine = demo_engine().unwrap();
        engine
            .execute_command(&["201", "And", "211", "And", "221", "@", "100", "Enter"])
            .unwrap();
        engine.set_active_group(cmdmx_core::attribute::AttributeGroup::C);
        // White and Lime are emitters with their own wheels (LIB-17, PRG-34).
        assert_eq!(
            engine.wheel_layout(),
            ["Hue", "Saturation", "White", "Lime"]
        );
        // Blue: full saturation (red), then hue to 240°.
        engine
            .turn_wheel("Saturation", 255, Resolution::Normal)
            .unwrap();
        engine.turn_wheel("Hue", 170, Resolution::Normal).unwrap();
        engine.tick(0.0);
        let frame = engine.frame(1).unwrap();
        let slots = |from: u16, to: u16| -> Vec<u8> {
            (from..=to).map(|a| frame.channel(a).unwrap()).collect()
        };
        assert_eq!(
            slots(45, 49),
            [255, 0, 0, 255, 0],
            "RGBW par: Dimmer R G B W"
        );
        assert_eq!(
            slots(85, 88),
            [0, 0, 255, 0],
            "RGB+Lime par, virtual dimmer"
        );
        assert_eq!(
            slots(109, 114),
            [0, 0, 255, 0, 0, 0],
            "Showtec RGB par, virtual dimmer"
        );
    }

    #[test]
    fn ipc_14_demo_wash_is_rgbw_and_starts_white() {
        let mut engine = demo_engine().unwrap();
        engine
            .execute_command(&["101", "@", "100", "Enter"])
            .unwrap();
        engine.tick(0.0);
        let frame = engine.frame(1).unwrap();
        // Dimmer 9, Pan 10/11 (centre), Tilt 12 (centre), Zoom 13, R G B 14–16, White 17.
        let slots: Vec<u8> = (9..=17).map(|a| frame.channel(a).unwrap()).collect();
        assert_eq!(slots, [255, 0x80, 0, 0x80, 0, 255, 255, 255, 0]);
    }

    #[test]
    fn ipc_14_demo_wash_pan_and_tilt_start_at_the_centre() {
        // FXB-08: a Circle after Clear runs around the centre, not (0, 0).
        let mut engine = demo_engine().unwrap();
        engine.tick(0.0);
        let frame = engine.frame(1).unwrap();
        // Pan 10/11 (16-bit) and Tilt 12 of the wash at address 9.
        let slots: Vec<u8> = (10..=12).map(|a| frame.channel(a).unwrap()).collect();
        assert_eq!(slots, [0x80, 0x00, 0x80]);
    }

    #[test]
    fn ipc_18_colour_model_command_reaches_the_engine() {
        let mut engine = demo_engine().unwrap();
        apply(
            &mut engine,
            ipc::Command::ColourModel {
                model: ColourModel::Rgb,
            },
            0.0,
        )
        .unwrap();
        assert_eq!(engine.colour_model(), ColourModel::Rgb);
    }

    #[test]
    fn ipc_14_demo_wash_has_dimmer_16_bit_pan_tilt_zoom() {
        let mut engine = demo_engine().unwrap();
        engine.execute_command(&["101", "Enter"]).unwrap();
        engine.set_active_group(cmdmx_core::attribute::AttributeGroup::P);
        assert_eq!(
            engine.wheel_layout(),
            vec!["Pan".to_string(), "Tilt".to_string()]
        );
        engine.set_programmer_value(101, "Pan", 1.0).unwrap();
        engine.tick(0.0);
        let frame = engine.frame(1).unwrap();
        // Pan coarse + fine at offsets 2 and 3 of the wash at address 9.
        assert_eq!(
            (frame.channel(10), frame.channel(11)),
            (Some(255), Some(255))
        );
    }

    fn add(
        profile: &str,
        mode: &str,
        count: u32,
        address: Option<u16>,
        number: Option<u32>,
    ) -> PatchAdd {
        PatchAdd {
            profile: profile.into(),
            mode: Some(mode.into()),
            count,
            universe: 1,
            address,
            number,
        }
    }

    /// PAT-01's example from a library profile (the client thread attached it, PAT-09).
    #[test]
    fn pat_09_patch_add_installs_a_library_profile_and_patches() {
        let mut engine = demo_engine().unwrap();
        let profile = Profile::from_json(RGB_PAR).unwrap();
        let cmd = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Showtec/LED Par 56", "default", 6, Some(201), Some(1221)),
            profile: Some(profile),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        let placed: Vec<(u32, u16)> = engine
            .fixtures()
            .filter(|f| f.profile == "Showtec/LED Par 56")
            .map(|f| (f.number, f.address))
            .collect();
        assert_eq!(
            placed,
            [
                (1221, 201),
                (1222, 207),
                (1223, 213),
                (1224, 219),
                (1225, 225),
                (1226, 231)
            ]
        );
        // A second add reuses the show's copy; no profile needed. PAT-03: first free run.
        let cmd = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Showtec/LED Par 56", "default", 1, None, None),
            profile: None,
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!(engine.fixture_by_number(1227).unwrap().address, 151);
    }

    #[test]
    fn pat_09_patch_add_keeps_the_shows_copy_of_a_known_profile() {
        let mut engine = demo_engine().unwrap();
        // A different profile under the demo's "Demo/RGBW Par" key must not replace the show's copy.
        let cmd = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Demo/RGBW Par", "default", 1, None, Some(2001)),
            profile: Some(Profile::from_json(RGB_PAR).unwrap()),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!(engine.fixture(201).unwrap().address, 45);
        let new = engine.fixture_by_number(2001).unwrap();
        assert_eq!(
            new.address, 151,
            "first free run after the spots, RGBW footprint"
        );
        let next = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Demo/RGBW Par", "default", 1, None, None),
            profile: None,
        };
        apply(&mut engine, next, 0.0).unwrap();
        assert_eq!(
            engine.fixture_by_number(2002).unwrap().address,
            156,
            "5 channels on"
        );
    }

    #[test]
    fn pat_09_refusals_are_errors_and_change_nothing() {
        let mut engine = demo_engine().unwrap();
        let before: Vec<_> = engine.fixtures().cloned().collect();
        let unknown = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Nope/Nope", "default", 1, None, None),
            profile: None,
        };
        assert_eq!(
            apply(&mut engine, unknown, 0.0),
            Err(CoreError::UnknownProfile("Nope/Nope".into()))
        );
        // PAT-02: 2 RGBW pars at 140 would overlap 226 at 140.
        let clash = ipc::Command::PatchAdd {
            park_conflicting: false,
            auto_groups: false,
            add: add("Demo/RGBW Par", "default", 2, Some(140), Some(900)),
            profile: None,
        };
        assert!(matches!(
            apply(&mut engine, clash, 0.0),
            Err(CoreError::PatchOverlap { .. })
        ));
        let after: Vec<_> = engine.fixtures().cloned().collect();
        assert_eq!(before, after);
    }

    #[test]
    fn pat_09_edit_commands_reach_the_engine() {
        let mut engine = demo_engine().unwrap();
        let mut run = |cmd| apply(&mut engine, cmd, 0.0).unwrap();
        run(ipc::Command::PatchMove {
            park_conflicting: false,
            ids: vec![301],
            universe: 2,
            address: 1,
        });
        run(ipc::Command::PatchRenumber {
            ids: vec![302],
            number: 1302,
        });
        run(ipc::Command::PatchName {
            ids: vec![303],
            name: "Pulpit".into(),
        });
        run(ipc::Command::PatchHandle {
            id: 304,
            handle: Handle { page: 3, slot: 7 },
        });
        run(ipc::Command::PatchRemove {
            ids: vec![305, 306],
        });
        let f = |id| engine.fixture(id).cloned();
        assert_eq!(f(301).map(|f| (f.universe, f.address)), Some((2, 1)));
        assert_eq!(f(302).map(|f| f.number), Some(1302));
        assert_eq!(f(303).map(|f| f.name), Some("Pulpit".to_string()));
        assert_eq!(
            f(304).and_then(|f| f.handle),
            Some(Handle { page: 3, slot: 7 })
        );
        assert!(f(305).is_none() && f(306).is_none());
        assert_eq!(engine.group(4), Some(vec![301, 302, 303, 304]));
    }

    #[test]
    fn ipc_40_range_commands_reach_the_engine() {
        let mut engine = demo_engine().unwrap();
        // 301..306 are one-channel dimmers.
        let cmd = ipc::Command::PatchMove {
            park_conflicting: false,
            ids: vec![303, 301, 302],
            universe: 2,
            address: 101,
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        let at = |id| engine.fixture(id).map(|f| (f.universe, f.address));
        assert_eq!(at(301), Some((2, 101)));
        assert_eq!(at(302), Some((2, 102)));
        assert_eq!(at(303), Some((2, 103)));
        let cmd = ipc::Command::PatchName {
            ids: vec![301, 302, 303],
            name: "Par 1".into(),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!(
            engine.fixture(303).map(|f| f.name.clone()),
            Some("Par 3".into())
        );
        // PAT-19: a refused range changes nothing.
        let before: Vec<_> = engine.fixtures().cloned().collect();
        let cmd = ipc::Command::PatchRenumber {
            ids: vec![301, 301],
            number: 900,
        };
        assert_eq!(
            apply(&mut engine, cmd, 0.0),
            Err(CoreError::RepeatedFixture(301))
        );
        let after: Vec<_> = engine.fixtures().cloned().collect();
        assert_eq!(before, after);
    }

    /// PAT-29, 31 (PRK-01): park and unpark are edit commands, one undo step each.
    #[test]
    fn pat_29_31_park_and_unpark_are_one_undo_step_each() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"patch.park","ids":[201,202,203,204]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Park 4 fixtures"));
        assert!((201..=204).all(|id| e.fixture(id).unwrap().parked));
        let parked = e.edit_state();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        assert!(!e.fixture(201).unwrap().parked);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"redo"}"#).unwrap();
        assert_eq!(e.edit_state(), parked);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"patch.unpark","ids":[202]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Unpark 202"));
        assert!(!e.fixture(202).unwrap().parked);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert!(e.fixture(202).unwrap().parked);
    }

    /// PAT-32 (PRK-01): a move that parks what it overlaps is one undo step for both.
    #[test]
    fn pat_32_park_conflicting_move_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let (universe, address) = {
            let f = e.fixture(202).unwrap();
            (f.universe, f.address)
        };
        let before = e.edit_state();
        let json = format!(
            r#"{{"v":1,"cmd":"patch.move","id":301,"universe":{universe},"address":{address},"park_conflicting":true}}"#
        );
        undo_run(&mut e, &mut h, &json).unwrap();
        assert!(e.fixture(202).unwrap().parked);
        assert_eq!(e.fixture(301).unwrap().address, address);
        assert_eq!(h.undo_label(), Some("Patch move 301"));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        // Without the flag the clash still refuses.
        let json = format!(
            r#"{{"v":1,"cmd":"patch.move","id":301,"universe":{universe},"address":{address}}}"#
        );
        assert!(matches!(
            undo_run(&mut e, &mut h, &json),
            Err(CoreError::PatchOverlap { .. })
        ));
    }

    /// PAT-30 (PRK-01): the phone cannot pick a parked fixture (RMT-08).
    #[test]
    fn pat_30_remote_highlight_refuses_a_parked_fixture() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"patch.park","ids":[202]}"#).unwrap();
        assert_eq!(
            run(
                &mut e,
                &mut h,
                ipc::Command::RemoteHighlight { id: Some(202) },
                0.0
            ),
            Err(CoreError::Parked(202))
        );
    }

    #[test]
    fn pat_19_range_undo_labels_carry_the_count() {
        use ipc::Command::*;
        let six = || vec![1, 2, 3, 4, 5, 6];
        let cases = [
            (
                PatchMove {
                    park_conflicting: false,
                    ids: six(),
                    universe: 2,
                    address: 1,
                },
                "Patch move 6 fixtures",
            ),
            (
                PatchRenumber {
                    ids: six(),
                    number: 1,
                },
                "Patch renumber 6 fixtures",
            ),
            (
                PatchName {
                    ids: six(),
                    name: "Par 1".into(),
                },
                "Patch name 6 fixtures",
            ),
            (
                PatchChangeMode {
                    ids: six(),
                    mode: "Big".into(),
                },
                "Patch mode 6 fixtures",
            ),
            (PatchRemove { ids: six() }, "Patch remove 6 fixtures"),
            (
                PatchMove {
                    park_conflicting: false,
                    ids: vec![301],
                    universe: 2,
                    address: 1,
                },
                "Patch move 301",
            ),
            (PatchRemove { ids: vec![301] }, "Patch remove"),
            (PatchPark { ids: six() }, "Park 6 fixtures"),
            (PatchPark { ids: vec![301] }, "Park 301"),
            (PatchUnpark { ids: six() }, "Unpark 6 fixtures"),
            (PatchUnpark { ids: vec![301] }, "Unpark 301"),
        ];
        for (cmd, want) in cases {
            assert_eq!(label(&cmd).0, want);
        }
    }

    #[test]
    fn ipc_69_flip_is_an_edit_with_its_undo_label() {
        assert_eq!(
            class(&ipc::Command::Flip),
            Class::Edit,
            "so IPC-50 refuses it"
        );
        assert_eq!(label(&ipc::Command::Flip).0, "Flip");
    }

    #[test]
    fn prg_115_align_is_an_edit_with_its_undo_label() {
        use cmdmx_core::programmer::{Align, AlignSource};
        let cmd = ipc::Command::Align(Align::new(AlignSource::Fixture(101)));
        assert_eq!(class(&cmd), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(label(&cmd).0, "Align");
    }

    #[test]
    fn prg_111_align_reaches_the_engine_and_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        e.set_programmer_value(101, "Dimmer", 0.5).unwrap();
        for id in [102, 103] {
            let select = format!(r#"{{"v":1,"cmd":"programmer.select","fixture":{id}}}"#);
            json_run(&mut e, &mut h, &select).unwrap();
        }
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.align","source":{"fixture":101}}"#,
        )
        .unwrap();
        for id in [102, 103] {
            assert_eq!(
                e.programmer().value(id, "Dimmer"),
                Some(cmdmx_core::value::Value::Level(0.5))
            );
        }
        assert_eq!(h.undo_label(), Some("Align"));
        let refusal = json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.align","source":{"group":999}}"#,
        )
        .unwrap_err();
        assert_eq!(refusal.to_string(), "Align: group 999 is empty");
    }

    #[test]
    fn ipc_69_flip_reaches_the_engine_and_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":101}"#,
        )
        .unwrap();
        e.drain_warnings();
        // The demo wash has no pan and tilt range: it is named and left.
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.flip"}"#).unwrap();
        let w: Vec<String> = e.drain_warnings().into_iter().map(|w| w.message).collect();
        assert_eq!(w, vec!["No pan and tilt range: 1 fixture".to_string()]);
        assert_eq!(h.undo_label(), Some("Select"));
    }

    #[test]
    fn ipc_62_exchange_is_an_edit_with_its_undo_label() {
        let cmd = |ids: Vec<u32>| ipc::Command::PatchExchange {
            ids,
            profile: "rgbw".into(),
            mode: "default".into(),
            place: None,
            library: None,
        };
        assert_eq!(class(&cmd(vec![1])), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(
            label(&cmd(vec![1, 2, 3, 4, 5, 6, 7])).0,
            "Exchange 7 fixtures"
        );
        assert_eq!(label(&cmd(vec![301])).0, "Exchange 301");
    }

    #[test]
    fn ipc_62_exchange_installs_a_library_profile_and_keeps_the_shows_copy() {
        let mut engine = demo_engine().unwrap();
        let cmd = ipc::Command::PatchExchange {
            ids: vec![201],
            profile: "Showtec/LED Par 56".into(),
            mode: "default".into(),
            place: Some((3, 1)),
            library: Some(Profile::from_json(RGB_PAR).unwrap()),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        let f = engine.fixture(201).unwrap();
        assert_eq!(f.profile, "Showtec/LED Par 56");
        assert_eq!(f.mode.as_deref(), Some("default"));
        let unknown = ipc::Command::PatchExchange {
            ids: vec![201],
            profile: "Nope".into(),
            mode: "default".into(),
            place: None,
            library: None,
        };
        assert!(matches!(
            apply(&mut engine, unknown, 0.0),
            Err(CoreError::UnknownProfile(p)) if p == "Nope"
        ));
    }

    #[test]
    fn ipc_62_copy_and_swap_are_edits_with_their_undo_labels() {
        let copy = |ids: Vec<u32>| ipc::Command::PatchCopy { ids, number: None };
        assert_eq!(class(&copy(vec![1])), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(label(&copy(vec![1, 2, 3, 4])).0, "Copy 4 fixtures");
        assert_eq!(label(&copy(vec![301])).0, "Copy 301");
        let swap = ipc::Command::PatchSwapAddresses {
            ids: vec![1],
            with: vec![2],
        };
        assert_eq!(class(&swap), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(label(&swap).0, "Swap addresses");
    }

    #[test]
    fn ipc_62_copy_and_swap_reach_the_engine() {
        let mut engine = demo_engine().unwrap();
        let count = engine.fixtures().count();
        let ids: Vec<u32> = engine.fixtures().take(2).map(|f| f.id).collect();
        let (first, second) = (ids[0], ids[1]);
        let place = |e: &cmdmx_core::engine::Engine, id| {
            let f = e.fixture(id).unwrap();
            (f.universe, f.address)
        };
        let (a, b) = (place(&engine, first), place(&engine, second));
        let cmd = ipc::Command::PatchSwapAddresses {
            ids: vec![first],
            with: vec![second],
        };
        // Equal footprints or not, the outcome is what the core says; the demo's first two match.
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!((place(&engine, first), place(&engine, second)), (b, a));
        let cmd = ipc::Command::PatchCopy {
            ids: vec![first],
            number: Some(9001),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!(engine.fixtures().count(), count + 1);
        assert!(engine.fixture_by_number(9001).unwrap().parked);
    }

    #[test]
    fn ipc_62_behaviour_commands_are_edits_with_their_undo_labels() {
        use cmdmx_core::patch::BehaviourEdit;
        let set = |ids: Vec<u32>| ipc::Command::PatchBehaviour {
            ids,
            attribute: "Pan".into(),
            edit: BehaviourEdit::default(),
        };
        let reset = |ids: Vec<u32>| ipc::Command::PatchBehaviourReset { ids };
        let swap = |ids: Vec<u32>| ipc::Command::PatchSwapPanTilt { ids, swapped: true };
        assert_eq!(class(&set(vec![1])), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(class(&reset(vec![1])), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(class(&swap(vec![1])), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(label(&set(vec![1, 2, 3, 4])).0, "Behaviour 4 fixtures");
        assert_eq!(label(&set(vec![301])).0, "Behaviour 301");
        assert_eq!(label(&reset(vec![1, 2])).0, "Reset behaviour 2 fixtures");
        assert_eq!(label(&swap(vec![301])).0, "Swap pan/tilt 301");
    }

    #[test]
    fn ipc_69_patch_freeze_is_an_edit_with_its_undo_label() {
        let freeze = |ids: Vec<u32>, frozen| ipc::Command::PatchFreeze {
            ids,
            attributes: None,
            frozen,
        };
        assert_eq!(
            class(&freeze(vec![1], true)),
            Class::Edit,
            "so IPC-50 refuses it"
        );
        assert_eq!(label(&freeze(vec![301], true)).0, "Freeze 301");
        assert_eq!(label(&freeze(vec![1, 2], false)).0, "Unfreeze 2 fixtures");
    }

    /// IPC-69: `rdm.discover` is an ask (it changes nothing, so it is never refused by the lock and
    /// never reaches `run`); the sets are live (no undo step, IPC-50 refuses them while locked);
    /// `patch.rdm` is an edit.
    #[test]
    fn ipc_69_rdm_classes() {
        use cmdmx_protocols::rdm::Uid;
        let uid = Uid::new(0x4150, 0x2A);
        assert_eq!(
            class(&ipc::Command::RdmDiscover { node: None }),
            Class::Neutral
        );
        for set in [
            rdm::Set::Identify(true),
            rdm::Set::Address(1),
            rdm::Set::Personality(2),
        ] {
            assert_eq!(class(&ipc::Command::Rdm { uid, set }), Class::Live);
        }
        let patch = ipc::Command::PatchRdm {
            uids: vec![uid, Uid::new(0x4150, 0x2B)],
            profile: None,
            mode: None,
            adds: Vec::new(),
        };
        assert_eq!(class(&patch), Class::Edit, "so IPC-50 refuses it");
        assert_eq!(label(&patch).0, "Patch RDM 2 devices");
        let one = ipc::Command::PatchRdm {
            uids: vec![uid],
            profile: None,
            mode: None,
            adds: Vec::new(),
        };
        assert_eq!(label(&one).0, "Patch RDM 1 device");
    }

    /// PAT-51: the planned adds go in as one undo step; a clash (PAT-03) refuses all of them.
    #[test]
    fn pat_51_patch_rdm_is_one_undo_step_and_a_clash_patches_nothing() {
        use cmdmx_core::patch::PatchAdd;
        use cmdmx_protocols::rdm::Uid;
        let add = |universe: u16, address: u16| rdm::RdmAdd {
            add: PatchAdd {
                profile: "Generic/Dimmer".into(),
                mode: Some("1 channel".into()),
                count: 1,
                universe,
                address: Some(address),
                number: None,
            },
            profile: Some(Profile::from_json(GENERIC_DIMMER).unwrap()),
        };
        let cmd = |adds: Vec<rdm::RdmAdd>| ipc::Command::PatchRdm {
            uids: (0..adds.len() as u32).map(|i| Uid::new(1, i)).collect(),
            profile: None,
            mode: None,
            adds,
        };
        let mut engine = demo_engine().unwrap();
        let mut history = History::default();
        let before = engine.fixtures().count();
        run(
            &mut engine,
            &mut history,
            cmd(vec![add(4, 1), add(4, 2)]),
            0.0,
        )
        .unwrap();
        assert_eq!(engine.fixtures().count(), before + 2);
        assert_eq!(history.len(), 1, "one step for all");
        assert_eq!(history.undo_label(), Some("Patch RDM 2 devices"));
        // The second one lands on the first fixture added above: nothing of this command stays.
        let err = run(
            &mut engine,
            &mut history,
            cmd(vec![add(4, 10), add(4, 2)]),
            0.0,
        );
        assert!(err.is_err());
        assert_eq!(
            engine.fixtures().count(),
            before + 2,
            "address 10 not patched"
        );
        assert_eq!(history.len(), 1);
        history.undo(&mut engine).unwrap();
        assert_eq!(engine.fixtures().count(), before);
    }

    const GENERIC_DIMMER: &str = r#"{"manufacturer":"Generic","model":"Dimmer","source":"builtin","modes":[{"name":"1 channel","footprint":1,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1,"default":0.0}]}]}"#;

    /// IPC-70: the demo engine plus list 50 on 5.1 with Q1 and Q2 on dimmer 1.
    fn unfold_demo() -> Engine {
        use cmdmx_core::playback::{CueNumber, Playback};
        let mut engine = demo_engine().unwrap();
        let values = BTreeMap::from([(
            cmdmx_core::programmer::Item::fixture(1),
            BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
        )]);
        let mut list = Playback::new(50, 5, 1, values);
        let mut second = list.cues[0].clone();
        second.number = CueNumber::new(2.0).unwrap();
        list.cues.push(second);
        engine.add_playback(list);
        engine
    }

    #[test]
    fn ipc_70_unfold_and_cue_faders_are_live_and_reach_the_engine() {
        use cmdmx_core::playback::{CueNumber, HandleButton};
        let q2 = CueNumber::new(2.0);
        for cmd in [
            ipc::Command::UnfoldSet { id: Some(50) },
            ipc::Command::UnfoldSet { id: None },
            ipc::Command::FaderSet {
                playback: 50,
                level: 1.0,
                cue: q2,
            },
            ipc::Command::PlaybackButton {
                id: 50,
                button: HandleButton::Upper,
                on: true,
                at: 0.0,
                cue: q2,
            },
        ] {
            assert_eq!(class(&cmd), Class::Live, "{cmd:?}: not undoable (CUE-70)");
        }
        let mut engine = unfold_demo();
        let mut history = History::default();
        let steps = history.len();
        let fader = ipc::Command::FaderSet {
            playback: 50,
            level: 1.0,
            cue: q2,
        };
        assert!(
            run(&mut engine, &mut history, fader.clone(), 0.0).is_err(),
            "refused while list 50 is not unfolded"
        );
        run(
            &mut engine,
            &mut history,
            ipc::Command::UnfoldSet { id: Some(50) },
            0.0,
        )
        .unwrap();
        assert_eq!(engine.unfold().map(|u| u.playback), Some(50));
        run(&mut engine, &mut history, fader, 0.0).unwrap();
        engine.tick(0.0);
        assert!(engine
            .cue_state(50, CueNumber::new(2.0).unwrap())
            .is_some_and(|s| s.is_active()));
        assert_eq!(engine.playback_state(50).map_or(0.0, |s| s.level), 0.0);
        let button = ipc::Command::PlaybackButton {
            id: 50,
            button: HandleButton::Lower,
            on: true,
            at: 0.0,
            cue: CueNumber::new(1.0),
        };
        run(&mut engine, &mut history, button, 0.0).unwrap();
        assert!(engine
            .cue_state(50, CueNumber::new(1.0).unwrap())
            .is_some_and(|s| s.flash));
        run(
            &mut engine,
            &mut history,
            ipc::Command::UnfoldSet { id: None },
            0.1,
        )
        .unwrap();
        assert_eq!(engine.unfold(), None);
        assert_eq!(history.len(), steps, "no history step");
        assert!(run(
            &mut engine,
            &mut history,
            ipc::Command::UnfoldSet { id: Some(1) },
            0.1
        )
        .is_err_and(|e| e.to_string().contains("Unfold needs a cue list or chase")));
    }

    #[test]
    fn ipc_69_patch_macro_is_live_and_reaches_the_engine() {
        use cmdmx_core::profile::Macro;
        let cmd = |ids: Vec<u32>| ipc::Command::PatchMacro {
            ids,
            r#macro: Macro::LampOff,
        };
        assert_eq!(
            class(&cmd(vec![1])),
            Class::Live,
            "no undo step; IPC-50 refuses every command while locked"
        );
        let mut engine = demo_engine().unwrap();
        let mut history = History::default();
        let id = engine.fixtures().next().unwrap().id;
        let steps = history.len();
        run(&mut engine, &mut history, cmd(vec![id]), 0.0).unwrap();
        assert_eq!(history.len(), steps, "not a history step");
        let warnings: Vec<String> = (engine.drain_warnings().into_iter())
            .map(|w| w.message)
            .collect();
        assert!(
            warnings.iter().any(|w| w.starts_with("No Lamp off: ")),
            "the demo's fixtures have no lamp: {warnings:?}"
        );
    }

    #[test]
    fn ipc_69_patch_freeze_reaches_the_engine() {
        let mut engine = demo_engine().unwrap();
        let id = engine.fixtures().next().unwrap().id;
        let cmd = ipc::Command::PatchFreeze {
            ids: vec![id],
            attributes: None,
            frozen: true,
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        let f = engine.fixture(id).unwrap();
        assert!(f.behaviour.values().any(|b| b.frozen.is_some()), "{f:?}");
    }

    #[test]
    fn ipc_62_behaviour_commands_reach_the_engine() {
        use cmdmx_core::patch::BehaviourEdit;
        let mut engine = demo_engine().unwrap();
        let id = (engine.fixtures())
            .find(|f| {
                engine.profile(&f.profile).is_some_and(|p| {
                    (p.modes.iter())
                        .any(|m| m.logical("Pan").is_some() && m.logical("Tilt").is_some())
                })
            })
            .unwrap()
            .id;
        let cmd = ipc::Command::PatchBehaviour {
            ids: vec![id],
            attribute: "Pan".into(),
            edit: BehaviourEdit {
                invert: Some(true),
                ..Default::default()
            },
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert!(engine.fixture(id).unwrap().behaviour["Pan"].invert);
        let cmd = ipc::Command::PatchSwapPanTilt {
            ids: vec![id],
            swapped: true,
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert!(engine.fixture(id).unwrap().swap_pan_tilt);
        let cmd = ipc::Command::PatchBehaviourReset { ids: vec![id] };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert!(engine.fixture(id).unwrap().behaviour.is_empty());
        assert!(engine.fixture(id).unwrap().swap_pan_tilt);
    }

    #[test]
    fn pat_55_ignore_masters_is_an_edit_the_engine_gets() {
        let mut engine = demo_engine().unwrap();
        let id = engine.fixtures().next().unwrap().id;
        let cmd = |on| ipc::Command::PatchIgnoreMasters { ids: vec![id], on };
        assert_eq!(class(&cmd(true)), Class::Edit);
        apply(&mut engine, cmd(true), 0.0).unwrap();
        assert!(engine.fixture(id).unwrap().ignore_masters);
        apply(&mut engine, cmd(false), 0.0).unwrap();
        assert!(!engine.fixture(id).unwrap().ignore_masters);
    }

    #[test]
    fn pat_09_change_mode_reaches_the_engine() {
        let mut engine = demo_engine().unwrap();
        let cmd = ipc::Command::PatchChangeMode {
            ids: vec![201],
            mode: "Nope".into(),
        };
        assert!(matches!(
            apply(&mut engine, cmd, 0.0),
            Err(CoreError::UnknownMode { .. })
        ));
        let cmd = ipc::Command::PatchChangeMode {
            ids: vec![201],
            mode: "default".into(),
        };
        apply(&mut engine, cmd, 0.0).unwrap();
        assert_eq!(
            engine.fixture(201).unwrap().mode.as_deref(),
            Some("default")
        );
    }

    #[test]
    fn ipc_23_colour_command_reaches_the_engine() {
        let mut engine = demo_engine().unwrap();
        engine.execute_command(&["201", "Enter"]).unwrap();
        apply(
            &mut engine,
            ipc::Command::Colour {
                hue: 2.0 / 3.0,
                saturation: 1.0,
            },
            0.0,
        )
        .unwrap();
        let c = engine.programmer_view().colour.unwrap();
        assert_eq!((c.r, c.g, c.b), (0.0, 0.0, 1.0));
    }

    #[test]
    fn ipc_09_demo_show_has_one_dimmer_per_fader() {
        let engine = demo_engine().unwrap();
        let ids: Vec<_> = engine.playback_states().map(|(id, _)| *id).collect();
        let n = u32::from(engine.settings().faders_per_page);
        // PBK-04: plus two on page 2.
        assert_eq!(ids, (1..=n).chain([n + 1, n + 2]).collect::<Vec<_>>());
    }

    #[test]
    fn pbk_04_demo_page_2_has_the_washes_and_the_front_spots() {
        let mut engine = demo_engine().unwrap();
        engine.set_page(2).unwrap();
        let slots = engine.page_slots();
        assert_eq!(slots.first(), Some(&Some(9)));
        assert_eq!(slots.get(1), Some(&Some(10)));
        assert!(slots.iter().skip(2).all(Option::is_none));
        engine.set_fader(9, 1.0, 0.0).unwrap();
        engine.set_fader(10, 1.0, 0.0).unwrap();
        engine.tick(0.0);
        let ch = |a| engine.frame(1).and_then(|f| f.channel(a)).unwrap();
        // Wash 101's Dimmer is channel 9; front spot 301 is channel 145 (IPC-14 layout).
        assert_eq!(ch(9), 255);
        assert_eq!(ch(145), 255);
        assert_eq!(ch(1), 0, "the page-1 dimmers stay out");
    }

    #[test]
    fn pal_27_palette_commands_reach_the_engine() {
        use cmdmx_core::palette::{Cell, Record, RecordBy, Timing, Window};
        let mut engine = demo_engine().unwrap();
        let run = |engine: &mut Engine, cmd| apply(engine, cmd, 0.0);
        engine.execute_command(&["201", "Enter"]).unwrap();
        run(
            &mut engine,
            ipc::Command::Colour {
                hue: 0.0,
                saturation: 1.0,
            },
        )
        .unwrap();
        run(
            &mut engine,
            ipc::Command::PaletteRecord(Record::at(Cell::new(Window::Colours, 1))),
        )
        .unwrap();
        assert!(engine.palette(1).is_some());
        run(
            &mut engine,
            ipc::Command::PaletteLegend {
                number: 1,
                legend: "Red".into(),
                icon: Some("colour.drop".into()),
            },
        )
        .unwrap();
        assert_eq!(engine.palette(1).unwrap().legend, "Red");
        run(
            &mut engine,
            ipc::Command::PaletteCopy {
                numbers: vec![1],
                to: Cell::new(Window::Colours, 2),
                layout: Default::default(),
            },
        )
        .unwrap();
        run(
            &mut engine,
            ipc::Command::PaletteMove {
                numbers: vec![2],
                to: Cell::new(Window::Positions, 1),
                layout: Default::default(),
                swap: false,
            },
        )
        .unwrap();
        run(
            &mut engine,
            ipc::Command::PaletteRenumber { number: 2, to: 20 },
        )
        .unwrap();
        assert_eq!(engine.palette(20).unwrap().window, Window::Positions);
        engine.clear();
        engine.clear();
        run(
            &mut engine,
            ipc::Command::PaletteApply {
                number: 1,
                timing: Timing::default(),
            },
        )
        .unwrap();
        assert!(
            engine.programmer().in_programmer(221),
            "quick palette reaches every colour fixture"
        );
        engine.clear();
        engine.execute_command(&["202", "Enter"]).unwrap();
        run(&mut engine, ipc::Command::PaletteInclude { number: 1 }).unwrap();
        assert!(matches!(
            engine.programmer().stored(202, "Colour"),
            Some(cmdmx_core::value::Stored::Value(_))
        ));
        run(
            &mut engine,
            ipc::Command::PaletteDelete { numbers: vec![20] },
        )
        .unwrap();
        assert!(engine.palette(20).is_none());
        run(
            &mut engine,
            ipc::Command::SettingsPalette {
                time: Some(2.0),
                overlap: Some(50.0),
                record_by: Some(RecordBy::Channel),
            },
        )
        .unwrap();
        let s = engine.settings();
        assert_eq!(
            (s.palette_time, s.palette_overlap, s.record_by),
            (2.0, 50.0, RecordBy::Channel)
        );
    }

    #[test]
    fn pal_27_refusals_change_nothing() {
        use cmdmx_core::palette::{Timing, Window};
        let mut engine = demo_engine().unwrap();
        let before = engine.to_show(cmdmx_core::show::Meta {
            name: "Demo".into(),
            created: String::new(),
            modified: String::new(),
            app_version: String::new(),
        });
        for cmd in [
            ipc::Command::PaletteApply {
                number: 99,
                timing: Timing::default(),
            },
            ipc::Command::PaletteDelete { numbers: vec![99] },
            ipc::Command::PaletteRecord(cmdmx_core::palette::Record::at(
                cmdmx_core::palette::Cell::new(Window::Colours, 1),
            )),
            ipc::Command::SettingsPalette {
                time: Some(700.0),
                overlap: None,
                record_by: None,
            },
        ] {
            assert!(apply(&mut engine, cmd.clone(), 0.0).is_err(), "{cmd:?}");
        }
        let after = engine.to_show(before.meta.clone());
        assert_eq!(before, after);
    }

    #[test]
    fn pbk_36_playback_commands_reach_the_engine() {
        use cmdmx_core::playback::{FaderMode, PlaybackChange, PlaybackRecord};
        let mut engine = demo_engine().unwrap();
        let run = |engine: &mut Engine, cmd| apply(engine, cmd, 0.0).unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        run(
            &mut engine,
            ipc::Command::PlaybackRecord(PlaybackRecord::at(3, 1)),
        );
        let id = engine
            .playbacks()
            .find(|p| (p.page, p.slot) == (3, 1))
            .unwrap()
            .id;
        run(
            &mut engine,
            ipc::Command::PlaybackChange {
                id,
                change: PlaybackChange {
                    fader_mode: Some(FaderMode::Mode1),
                    fade_out: Some(Some(2.0)),
                    ..PlaybackChange::default()
                },
            },
        );
        assert_eq!(engine.playback(id).unwrap().fader_mode, FaderMode::Mode1);
        assert_eq!(engine.playback(id).unwrap().cues[0].fade_out, Some(2.0));
        run(
            &mut engine,
            ipc::Command::PlaybackLegend {
                id,
                legend: "Pulpit".into(),
                icon: None,
                halo: None,
            },
        );
        assert_eq!(engine.playback(id).unwrap().legend, "Pulpit");
        run(
            &mut engine,
            ipc::Command::PlaybackCopy {
                ids: vec![id],
                page: 3,
                slot: 2,
                layout: Default::default(),
            },
        );
        run(
            &mut engine,
            ipc::Command::PlaybackMove {
                ids: vec![id],
                page: 3,
                slot: 3,
                layout: Default::default(),
                swap: false,
            },
        );
        assert_eq!(engine.playback(id).unwrap().slot, 3);
        run(&mut engine, ipc::Command::PlaybackFlash { id, on: true });
        assert!(engine.playback_state(id).unwrap().flash);
        run(&mut engine, ipc::Command::PlaybackFlash { id, on: false });
        run(&mut engine, ipc::Command::PlaybackSwop { id, on: true });
        assert!(engine.playback_state(id).unwrap().swop);
        run(&mut engine, ipc::Command::PlaybackSwop { id, on: false });
        run(&mut engine, ipc::Command::PlaybackLatch { id });
        assert!(engine.playback_state(id).unwrap().latched);
        engine.tick(0.0);
        run(&mut engine, ipc::Command::PlaybackRelease { id });
        engine.tick(0.025);
        assert!(!engine.playback_state(id).unwrap().is_active());
        run(
            &mut engine,
            ipc::Command::PageLegend {
                page: 3,
                legend: "Service".into(),
            },
        );
        assert_eq!(engine.page_legend(3), Some("Service"));
        run(&mut engine, ipc::Command::DboSet { on: true });
        assert!(engine.dbo());
        run(
            &mut engine,
            ipc::Command::SettingsPlayback(cmdmx_core::engine::PlaybackSettingsChange {
                fade_in: Some(1.5),
                ..Default::default()
            }),
        );
        assert_eq!(engine.settings().cue_fade_in, 1.5);
        run(&mut engine, ipc::Command::PlaybackDelete { ids: vec![id] });
        assert!(engine.playback(id).is_none());
    }

    #[test]
    fn pbk_36_refusals_change_nothing() {
        use cmdmx_core::playback::{PlaybackChange, PlaybackRecord};
        let mut engine = demo_engine().unwrap();
        let before = engine.to_show(cmdmx_core::show::Meta {
            name: "Demo".into(),
            created: String::new(),
            modified: String::new(),
            app_version: String::new(),
        });
        for cmd in [
            ipc::Command::PlaybackRecord(PlaybackRecord::at(1, 1)),
            ipc::Command::PlaybackRecord(PlaybackRecord::at(3, 1)),
            ipc::Command::PlaybackCopy {
                ids: vec![1],
                page: 1,
                slot: 2,
                layout: Default::default(),
            },
            ipc::Command::PlaybackDelete { ids: vec![99] },
            ipc::Command::PlaybackFlash { id: 99, on: true },
            ipc::Command::PlaybackChange {
                id: 1,
                change: PlaybackChange {
                    fade_in: Some(700.0),
                    ..PlaybackChange::default()
                },
            },
            ipc::Command::PageLegend {
                page: 11,
                legend: "x".into(),
            },
        ] {
            assert!(apply(&mut engine, cmd.clone(), 0.0).is_err(), "{cmd:?}");
        }
        assert_eq!(engine.to_show(before.meta.clone()), before);
    }

    /// VS3-05: one parsed JSON command applied to the engine.
    fn send(engine: &mut Engine, json: &str) -> Result<(), CoreError> {
        apply(engine, ipc::parse_command(json).unwrap(), 0.0)
    }

    fn at(engine: &Engine, page: u16, slot: u16) -> u32 {
        engine
            .playbacks()
            .find(|p| (p.page, p.slot) == (page, slot))
            .unwrap()
            .id
    }

    fn numbers(engine: &Engine, id: u32) -> Vec<f64> {
        let p = engine.playback(id).unwrap();
        p.cues.iter().map(|c| c.number.as_f64()).collect()
    }

    #[test]
    fn cue_41_record_and_cue_commands_reach_the_engine() {
        use cmdmx_core::playback::{Link, Track};
        let mut engine = demo_engine().unwrap();
        let ok = |engine: &mut Engine, json: &str| send(engine, json).unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        ok(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1}"#,
        );
        let id = at(&engine, 3, 1);
        ok(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        );
        ok(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Insert"}"#,
        );
        ok(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"cue":5}"#,
        );
        assert_eq!(numbers(&engine, id), vec![1.0, 2.0, 3.0, 5.0]);
        ok(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"cue":2,"mode":"Merge",
                "update_mode":"CueOnly"}"#,
        );
        let s = format!(r#""id":{id},"cue":2"#);
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.legend",{s},"legend":"Welcome"}}"#),
        );
        ok(
            &mut engine,
            &format!(
                r#"{{"v":1,"cmd":"cue.times",{s},"fade_in":3,"link":{{"type":"After","offset":1}},
                    "group_times":{{"P":{{"delay":1,"fade":5}}}}}}"#
            ),
        );
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.track",{s},"track":"Block"}}"#),
        );
        let q2 = engine.playback(id).unwrap().cues[1].clone();
        assert_eq!(q2.legend, "Welcome");
        assert_eq!(q2.fade_in, 3.0);
        assert_eq!(q2.link, Link::After { offset: 1.0 });
        assert_eq!(q2.track, Track::Block);
        assert_eq!(q2.group_times.len(), 1);
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.copy",{s},"to":7}}"#),
        );
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.renumber","id":{id},"cue":7,"to":8}}"#),
        );
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.delete","id":{id},"cue":8}}"#),
        );
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.renumber_all","id":{id}}}"#),
        );
        assert_eq!(numbers(&engine, id), vec![1.0, 2.0, 3.0, 4.0]);
        ok(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.remove","id":{id},"cue":1,"fixture":201}}"#),
        );
        assert!(engine.playback(id).unwrap().cues[0].values.is_empty());
    }

    #[test]
    fn cue_41_running_commands_reach_the_engine() {
        let mut engine = demo_engine().unwrap();
        // CUE-68: every command here arrives at time 0, so the Go guard is off.
        send(
            &mut engine,
            r#"{"v":1,"cmd":"settings.playback","go_guard":0}"#,
        )
        .unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        )
        .unwrap();
        let id = at(&engine, 3, 1);
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cuelist.connect","id":{id}}}"#),
        )
        .unwrap();
        assert_eq!(engine.connected(), Some(id));
        send(&mut engine, r#"{"v":1,"cmd":"cuelist.go"}"#).unwrap();
        engine.tick(0.0);
        let cur = |e: &Engine| e.list_live(id).unwrap().current.map(|c| c.as_f64());
        assert_eq!(cur(&engine), Some(1.0));
        send(&mut engine, r#"{"v":1,"cmd":"cuelist.next","cue":3}"#).unwrap();
        assert_eq!(
            engine.list_live(id).unwrap().next.map(|c| c.as_f64()),
            Some(3.0)
        );
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.button","id":{id},"button":"upper","on":true}}"#),
        )
        .unwrap();
        engine.tick(0.025);
        assert_eq!(
            cur(&engine),
            Some(3.0),
            "the upper button is Go on a cue list"
        );
        send(&mut engine, r#"{"v":1,"cmd":"cuelist.back"}"#).unwrap();
        engine.tick(0.05);
        assert_eq!(cur(&engine), Some(2.0));
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cuelist.goto","id":{id},"cue":1}}"#),
        )
        .unwrap();
        engine.tick(0.075);
        assert_eq!(cur(&engine), Some(1.0));
        send(&mut engine, r#"{"v":1,"cmd":"playback.release"}"#).unwrap();
        engine.tick(0.1);
        assert!(!engine.playback_state(id).unwrap().is_active());
        assert!(send(&mut engine, r#"{"v":1,"cmd":"cuelist.goto","cue":9}"#).is_err());
    }

    #[test]
    fn cue_68_a_go_is_guarded_by_its_receive_time_not_the_tick() {
        let mut engine = demo_engine().unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        for _ in 0..3 {
            send(
                &mut engine,
                r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
            )
            .unwrap();
        }
        let id = at(&engine, 3, 1);
        let go =
            || ipc::parse_command(&format!(r#"{{"v":1,"cmd":"cuelist.go","id":{id}}}"#)).unwrap();
        // Both arrive before the same tick at 9.0: received 0.3 s apart, so the second is too soon.
        apply(&mut engine, ipc::stamp(go(), 8.5), 9.0).unwrap();
        let err = apply(&mut engine, ipc::stamp(go(), 8.8), 9.0).unwrap_err();
        assert_eq!(
            err.to_string(),
            CoreError::ListRefused("Go ignored: 0.3 s after the last Go (guard 0.5 s)".into())
                .to_string()
        );
        send(
            &mut engine,
            r#"{"v":1,"cmd":"settings.playback","go_guard":0}"#,
        )
        .unwrap();
        assert_eq!(engine.settings().go_guard, 0.0);
        apply(&mut engine, ipc::stamp(go(), 8.8), 9.0).unwrap();
    }

    #[test]
    fn cue_79_move_in_dark_options_and_mid_reach_the_engine() {
        use cmdmx_core::playback::{Mid, MoveInDark};
        let mut engine = demo_engine().unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        )
        .unwrap();
        let id = at(&engine, 3, 1);
        send(
            &mut engine,
            &format!(
                r#"{{"v":1,"cmd":"playback.options","id":{id},"list":{{"move_in_dark":"Late","mid_delay":2.5}}}}"#
            ),
        )
        .unwrap();
        let p = engine.playback(id).unwrap();
        assert_eq!(p.list.move_in_dark, MoveInDark::Late);
        assert_eq!((p.list.mid_delay, p.list.mid_fade), (2.5, 2.0));
        assert!(
            send(
                &mut engine,
                &format!(
                    r#"{{"v":1,"cmd":"playback.options","id":{id},"list":{{"mid_fade":61}}}}"#
                )
            )
            .is_err(),
            "0–60 s (CUE-75)"
        );
        assert_eq!(engine.playback(id).unwrap().list.mid_fade, 2.0);
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"cue.times","id":{id},"cue":2,"mid":"Never"}}"#),
        )
        .unwrap();
        let mids: Vec<Mid> = (engine.playback(id).unwrap().cues.iter())
            .map(|c| c.mid)
            .collect();
        assert_eq!(mids, vec![Mid::List, Mid::Never]);
    }

    #[test]
    fn cue_41_options_masters_tempo_and_settings_reach_the_engine() {
        use cmdmx_core::playback::{
            Direction, HandleButtons, Kind, ListFader, LoopAction, Master, UpdateMode,
        };
        let mut engine = demo_engine().unwrap();
        engine
            .execute_command(&["201", "@", "100", "Enter"])
            .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        )
        .unwrap();
        let id = at(&engine, 3, 1);
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.options","id":{id},"list":{{"loop":"Loop"}}}}"#),
        )
        .unwrap();
        let p = engine.playback(id).unwrap();
        assert_eq!(p.list.looping, LoopAction::Loop);
        assert!(p.list.tracking, "fields left out keep their value (IPC-27)");
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.options","id":{id},"kind":"Chase","chase":{{"bpm":90,"direction":"Bounce"}}}}"#),
        )
        .unwrap();
        let p = engine.playback(id).unwrap();
        assert_eq!(p.kind, Kind::Chase);
        assert_eq!(p.chase.bpm, 90.0);
        assert_eq!(p.chase.direction, Direction::Bounce);
        assert_eq!(p.chase.crossfade, 0.0);
        assert!(send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.options","id":{id},"chase":{{"bpm":900}}}}"#)
        )
        .is_err());
        assert_eq!(engine.playback(id).unwrap().chase.bpm, 90.0);
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.bpm","id":{id},"bpm":100}}"#),
        )
        .unwrap();
        assert_eq!(engine.playback(id).unwrap().chase.bpm, 100.0);

        // IPC-26: no number → the lowest free one.
        send(
            &mut engine,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":4,"kind":"Bpm"}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":5,"kind":"Bpm"}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":6,"kind":"Rate","number":3}"#,
        )
        .unwrap();
        let number = |e: &Engine, slot| {
            e.playback(at(e, 3, slot))
                .unwrap()
                .master
                .as_ref()
                .unwrap()
                .number()
        };
        assert_eq!(
            (number(&engine, 4), number(&engine, 5), number(&engine, 6)),
            (1, 2, 3)
        );
        let m = at(&engine, 3, 4);
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"playback.options","id":{m},"master":{{"multiplier":2}}}}"#),
        )
        .unwrap();
        let Some(Master::Bpm(b)) = engine.playback(m).unwrap().master.clone() else {
            panic!()
        };
        assert_eq!((b.multiplier, b.bpm), (2.0, 120.0));

        // IPC-25: taps carry their receive time.
        for t in [0.0, 0.4] {
            let tap =
                ipc::parse_command(&format!(r#"{{"v":1,"cmd":"playback.tap","id":{m}}}"#)).unwrap();
            apply(&mut engine, ipc::stamp(tap, t), 9.0).unwrap();
        }
        let Some(Master::Bpm(b)) = engine.playback(m).unwrap().master.clone() else {
            panic!()
        };
        assert_eq!(b.bpm, 150.0, "0.4 s apart");

        send(
            &mut engine,
            r#"{"v":1,"cmd":"settings.playback","auto_connect":false,"cue_list_fader":"KillAtZero",
                "update_mode":"Both","handle_buttons":"Titan"}"#,
        )
        .unwrap();
        let s = engine.settings();
        assert!(!s.auto_connect);
        assert_eq!(s.cue_list_fader, ListFader::KillAtZero);
        assert_eq!(s.update_mode, UpdateMode::Both);
        assert_eq!(s.handle_buttons, HandleButtons::Titan);
    }

    #[test]
    fn grm_15_group_master_commands_reach_the_engine() {
        use cmdmx_core::playback::{GroupMode, Kind, Master, MasterKind};
        let mut engine = demo_engine().unwrap();
        let group = |e: &Engine, id| match e.playback(id).unwrap().master.clone() {
            Some(Master::Group(m)) => m,
            other => panic!("{other:?}"),
        };

        // GRM-01: the demo's group 4 holds the front spots; several masters per group.
        send(
            &mut engine,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":8,"kind":"Group","group":4}"#,
        )
        .unwrap();
        send(
            &mut engine,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":7,"kind":"Group","group":4}"#,
        )
        .unwrap();
        let id = at(&engine, 3, 8);
        assert_eq!(engine.playback(id).unwrap().kind, Kind::GroupMaster);
        let m = group(&engine, id);
        assert_eq!(
            (m.group, m.mode, m.scale, m.enabled),
            (4, GroupMode::Scale, 100, true)
        );

        // IPC-27: each field optional, the rest kept.
        let options = |e: &mut Engine, master: &str| {
            send(
                e,
                &format!(r#"{{"v":1,"cmd":"playback.options","id":{id},"master":{master}}}"#),
            )
        };
        options(&mut engine, r#"{"mode":"Limit"}"#).unwrap();
        options(&mut engine, r#"{"scale":200}"#).unwrap();
        let m = group(&engine, id);
        assert_eq!((m.mode, m.scale, m.enabled), (GroupMode::Limit, 200, true));

        // GRM-05, 13: an enabled master's fader is its saved level.
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"fader.set","playback":{id},"level":0.4}}"#),
        )
        .unwrap();
        assert_eq!(group(&engine, id).level, 0.4);

        // GRM-11: disabled, the fader no longer moves the saved level.
        options(&mut engine, r#"{"enabled":false}"#).unwrap();
        send(
            &mut engine,
            &format!(r#"{{"v":1,"cmd":"fader.set","playback":{id},"level":0.9}}"#),
        )
        .unwrap();
        let m = group(&engine, id);
        assert_eq!((m.enabled, m.level, m.mode), (false, 0.4, GroupMode::Limit));

        // GRM-19, IPC-29: refused, nothing changes.
        let bpm = engine.record_master(3, 6, MasterKind::Bpm, 1).unwrap();
        let meta = cmdmx_core::show::Meta {
            name: "Demo".into(),
            created: String::new(),
            modified: String::new(),
            app_version: String::new(),
        };
        let before = engine.to_show(meta.clone());
        for bad in [
            r#"{"v":1,"cmd":"master.record","page":3,"slot":5,"kind":"Group","group":99}"#,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":8,"kind":"Group","group":4}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":1,"kind":"Group","group":4}"#,
        ] {
            assert!(send(&mut engine, bad).is_err(), "{bad}");
        }
        for bad in [r#"{"scale":300}"#, r#"{"multiplier":2}"#, r#"{"number":2}"#] {
            assert!(options(&mut engine, bad).is_err(), "{bad}");
        }
        for bad in [
            r#"{"mode":"Htp"}"#,
            r#"{"scale":200}"#,
            r#"{"enabled":false}"#,
        ] {
            let r = send(
                &mut engine,
                &format!(r#"{{"v":1,"cmd":"playback.options","id":{bpm},"master":{bad}}}"#),
            );
            assert!(r.is_err(), "{bad} on a BPM master");
        }
        assert_eq!(engine.to_show(meta), before);
    }

    // ---- undo (VS5-02: UNDO-04, 13..15, IPC-30/31) ----------------------------

    /// UNDO-04: one sample per command name; `class` is the table under test.
    const CLASSES: &[(&str, Class)] = &[
        // IPC-72, UNDO-04: every zone command is an undo step (ZNB-01).
        (
            r#"{"v":1,"cmd":"zone.create","name":"Z","rect":{"x":0,"y":0,"w":1,"h":1,"rot":0}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.from_selection","name":"Z"}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"zone.set","zone":1,"bpm":60}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"zone.rename","zone":1,"name":"Y"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.order","zone":1,"before":null}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"zone.delete","zone":1}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"zone.exclude","zone":1,"fixtures":[101]}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.include","zone":1,"fixtures":[101]}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.layer_add","zone":1,"content":{"kind":"Ndi","source":"PC"}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.content_add","zone":1,"layer":0,"content":{"kind":"Ndi","source":"PC"}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.layer_remove","zone":1,"layer":0}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.layer_move","zone":1,"layer":0,"to":1}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"zone.layer_set","zone":1,"layer":0,"param":"opacity","value":0.5}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"effect.set","param":"size","value":0.5}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"effect.select","entry":1}"#, Class::Edit),
        (r#"{"v":1,"cmd":"effect.remove","entry":1}"#, Class::Edit),
        (r#"{"v":1,"cmd":"effect.steps","op":"add"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"effect.stop"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"effect.restart"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"effect.tap"}"#, Class::Live),
        (r#"{"v":1,"cmd":"effect.wheels","on":true}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"fader.set","playback":2,"level":0.5}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"grand_master.set","level":0.5}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"dbo.set","on":true}"#, Class::Live),
        (r#"{"v":1,"cmd":"page.set","page":2}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"playback.button","id":2,"button":"upper","on":true}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"playback.flash","id":3,"on":true}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"playback.swop","id":3,"on":false}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"playback.latch","id":3}"#, Class::Live),
        (r#"{"v":1,"cmd":"playback.release","id":3}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"playback.release","scope":"all"}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"playback.tap","id":3}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"playback.bpm","id":3,"bpm":128}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[1,2],"fade_in":1}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"cuelist.go"}"#, Class::Live),
        (r#"{"v":1,"cmd":"cuelist.back"}"#, Class::Live),
        (r#"{"v":1,"cmd":"cuelist.stop","id":2}"#, Class::Live),
        (r#"{"v":1,"cmd":"cuelist.goto","cue":2.5}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"cuelist.next","id":2,"cue":3}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"cuelist.connect","id":2}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"programmer.attribute_group","group":"P"}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"programmer.colour_model","model":"Rgb"}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"show.new","name":"Kerst"}"#, Class::Reset),
        (r#"{"v":1,"cmd":"show.open","name":"Kerk"}"#, Class::Reset),
        (r#"{"v":1,"cmd":"show.list"}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"show.report"}"#, Class::Neutral),
        // SHW-49: neutral, as the report.
        (
            r#"{"v":1,"cmd":"show.export_mvr","path":"/tmp/a.mvr"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"show.merge.read","name":"Kerk"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"show.merge","name":"Kerk"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"remote.set_login","username":"a","password":"b"}"#,
            Class::Neutral,
        ),
        (r#"{"v":1,"cmd":"remote.off"}"#, Class::Neutral),
        // RMT-17
        (
            r#"{"v":1,"cmd":"remote.set_easy","password":"zondag2026"}"#,
            Class::Neutral,
        ),
        (r#"{"v":1,"cmd":"remote.easy_off"}"#, Class::Neutral),
        // LNK-05
        (
            r#"{"v":1,"cmd":"link.set","password":"kerst2026"}"#,
            Class::Neutral,
        ),
        (r#"{"v":1,"cmd":"link.off"}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"timecode.set","offset":0}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"timecode.devices"}"#, Class::Neutral),
        (
            r#"{"v":1,"cmd":"timeline.waveform","media":1}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"output.add","line":2,"kind":"sacn"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"output.edit","id":1,"enabled":false}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"output.remove","ids":[1]}"#, Class::Edit),
        (r#"{"v":1,"cmd":"output.ports"}"#, Class::Neutral),
        (
            r#"{"v":1,"cmd":"show.save_as","name":"Kerk 2"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"show.save_copy","name":"Kerk 2"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"show.rename","name":"Kerk","to":"Kerk 2"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"show.delete","name":"Kerk"}"#,
            Class::Neutral,
        ),
        (r#"{"v":1,"cmd":"cue.view","id":2,"cue":2}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"usage","palette":12}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"usage","fixtures":[1,2]}"#, Class::Neutral),
        (r#"{"v":1,"cmd":"why","fixture":1}"#, Class::Neutral),
        (
            r#"{"v":1,"cmd":"output.watch","view":"grid"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"surface.follow","on":true}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"surface.armed","function":null}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"usage","fixtures":[1],"detail":true}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"patch.profile","profile":"Showtec/Phantom 25 LED Spot"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"profile.save","profile":{"manufacturer":"A","model":"B","modes":[{"name":"m","footprint":1}]}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.set","attribute":"Pan","value":0.5}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.type","attribute":"Pan","value":50}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"library.search","query":"par"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"library.manufacturers","query":"par"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"library.models","manufacturer":"Showtec"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"programmer.select","fixture":201}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.select_group","group":3}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.step","direction":-1}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.pattern","stages":2}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.order","op":"Reverse"}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"programmer.grid","wings":2}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":1,"order":{"1":0}}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"programmer.all"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"programmer.clear"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"programmer.deselect"}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"programmer.clear","groups":["C"],"time":3.0}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"programmer.locate"}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"programmer.highlight","on":true}"#,
            Class::Live,
        ),
        (r#"{"v":1,"cmd":"programmer.fan"}"#, Class::Live),
        (
            r#"{"v":1,"cmd":"programmer.off","groups":["C"]}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.off","attribute":"Hue"}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"programmer.rem_dim"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"programmer.flip"}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"settings.programmer","clear_ltp":"Freeze"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":-3}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.colour","hue":0.66,"saturation":1.0}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"programmer.ct_step","step":"cto_half"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"profile.emitter","name":"White"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"programmer.gel","range":"Lee","number":201}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"library.gels","range":"Lee"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"programmer.command","tokens":["201","Enter"]}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"group.record","group":3}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"master.group","id":1,"group":3}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"group.delete","group":3}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"group.copy","group":3,"to":4}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"group.move","group":3,"to":4}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"group.legend","group":3,"legend":"Pars"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":2,"universe":1}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.move","id":3,"universe":2,"address":101}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"patch.remove","ids":[3,4]}"#, Class::Edit),
        (r#"{"v":1,"cmd":"patch.park","ids":[3,4]}"#, Class::Edit),
        (r#"{"v":1,"cmd":"patch.unpark","ids":[3,4]}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"patch.renumber","id":3,"number":1201}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.name","id":3,"name":"Front left"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.change_mode","id":3,"mode":"Big"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.handle","id":3,"page":2,"slot":5}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"palette.record","window":"Colours","handle":4}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"palette.apply","number":3}"#, Class::Edit),
        (r#"{"v":1,"cmd":"palette.include","number":3}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"palette.copy","number":3,"to":{"window":"Colours","handle":5}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"palette.move","number":3,"to":{"window":"Colours","handle":5}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"palette.renumber","number":3,"to":30}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"palette.delete","number":3}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"palette.legend","number":3,"legend":"Warm","icon":"colour.drop"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"settings.palette","time":2.0}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"settings.plan","plan_grid":1.0}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.place","ids":[1],"x":1.0}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.place_each","places":[{"id":1,"x":1.0,"y":2.0}]}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"patch.unplace","ids":[1]}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"patch.arrange","ids":[1],"shape":"line"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.align","ids":[1],"edge":"left"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.distribute","ids":[1],"axis":"x"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"settings.playback","record_by":"Mixed"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.options","id":3,"release_mask":null,"release_time":null,"group":null}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.times","id":3,"delay":1.0,"fade_in":3.0,"fade_out":4.0,"overlap":50}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.legend","id":3,"legend":"x","icon":null,"halo":null}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.copy","id":3,"to":{"page":2,"slot":4}}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"playback.move","id":3,"to":{"page":2,"slot":4}}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"playback.delete","id":3}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"page.legend","page":2,"legend":"Service"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.times","id":2,"cue":2,"fade_in":3}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.legend","id":2,"cue":2,"legend":"Welcome"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.track","id":2,"cue":2,"track":"CueOnly"}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"cue.delete","id":2,"cue":2}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"cue.renumber","id":2,"cue":2,"to":2.5}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"cue.renumber_all","id":2}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"cue.copy","id":2,"cue":2,"to":7}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.move","id":2,"cues":[2,3],"to":"end"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":201}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.remove_effect","id":2,"cue":2,"entry":7}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"fixture":201,"off":true}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"playback.include","id":2}"#, Class::Edit),
        (r#"{"v":1,"cmd":"update"}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"patch.exchange","ids":[1],"profile":"p","mode":"m"}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"patch.copy","ids":[1]}"#, Class::Edit),
        (
            r#"{"v":1,"cmd":"patch.behaviour","ids":[1],"attribute":"Pan","invert":true}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.behaviour_reset","ids":[1]}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.swap_pan_tilt","ids":[1],"swapped":true}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.update_profile","profile":"A/B"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"patch.swap_addresses","ids":[1],"with":[2]}"#,
            Class::Edit,
        ),
        (r#"{"v":1,"cmd":"update.targets"}"#, Class::Neutral),
        (
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Bpm"}"#,
            Class::Edit,
        ),
        (
            r#"{"v":1,"cmd":"control.mapping","name":"nano"}"#,
            Class::Neutral,
        ),
        // EZY-02, EZY-04.
        (r#"{"v":1,"cmd":"easy.set","sections":[]}"#, Class::Edit),
        (r#"{"v":1,"cmd":"easy.code","code":"1"}"#, Class::Edit),
        (r#"{"v":1,"cmd":"easy.code","code":null}"#, Class::Edit),
        (r#"{"v":1,"cmd":"easy.leave","code":"1"}"#, Class::Neutral),
        // EZY-06..08.
        (
            r#"{"v":1,"cmd":"easy.tap","section":0,"tile":2}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"easy.tap","section":0,"tile":2,"button":"go"}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"easy.level","section":0,"tile":3,"level":0.6}"#,
            Class::Live,
        ),
        (
            r#"{"v":1,"cmd":"lock.set","on":true,"code":"1"}"#,
            Class::Neutral,
        ),
        (
            r#"{"v":1,"cmd":"lock.save_code","code":null}"#,
            Class::Neutral,
        ),
    ];

    #[test]
    fn undo_04_every_command_has_its_class() {
        for (json, expected) in CLASSES {
            let cmd = ipc::parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
            assert_eq!(class(&cmd), *expected, "{json}");
        }
    }

    /// UNDO-04: a command name `parse_command` knows but this table does not fails here.
    #[test]
    fn undo_04_a_command_without_a_class_fails() {
        let src = include_str!("ipc.rs");
        let body = src
            .split("pub fn parse_command")
            .nth(1)
            .and_then(|s| s.split("\n}\n").next())
            .unwrap();
        let known: Vec<&str> = CLASSES
            .iter()
            .filter_map(|(j, _)| j.split("\"cmd\":\"").nth(1)?.split('"').next())
            .chain(["undo", "redo"])
            .collect();
        for part in body.split("Some(\"").skip(1) {
            let name = part.split('"').next().unwrap();
            if name.contains('.') && !name.starts_with("library.")
                || name == "undo"
                || name == "redo"
            {
                assert!(known.contains(&name), "{name} has no class (UNDO-04)");
            }
        }
        // `Some("playback.options" | "playback.times")`: the names after the first.
        for arm in body.split("Some(\"").skip(1) {
            let arm = arm.split(')').next().unwrap();
            for name in arm.split(" | \"").skip(1) {
                let name = name.trim_end_matches('"');
                assert!(known.contains(&name), "{name} has no class (UNDO-04)");
            }
        }
    }

    fn undo_run(engine: &mut Engine, history: &mut History, json: &str) -> Result<(), CoreError> {
        run(engine, history, ipc::parse_command(json).unwrap(), 0.0)
    }

    const SELECT_101: &str =
        r#"{"v":1,"cmd":"programmer.command","tokens":["101","@","50","Enter"]}"#;

    #[test]
    fn undo_01_ipc_30_an_edit_is_undone_and_redone() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        let after = e.edit_state();
        assert_eq!(h.undo_label(), Some("101 @ 50 Enter"));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        assert_eq!(
            (h.undo_label(), h.redo_label()),
            (None, Some("101 @ 50 Enter"))
        );
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"redo"}"#).unwrap();
        assert_eq!(e.edit_state(), after);
    }

    #[test]
    fn ipc_72_undo_01_a_zone_change_is_undone_and_redone() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"zone.create","name":"Stage","rect":{"x":0,"y":0,"w":4,"h":2,"rot":0}}"#,
        )
        .unwrap();
        let z = e.zones()[0].id;
        assert_eq!(h.undo_label(), Some("Create zone Stage"));
        let json = format!(r#"{{"v":1,"cmd":"zone.rename","zone":{z},"name":"Back"}}"#);
        undo_run(&mut e, &mut h, &json).unwrap();
        assert_eq!(h.undo_label(), Some("Rename zone"));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.zones()[0].name, "Stage");
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        assert!(e.zones().is_empty());
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"redo"}"#).unwrap();
        assert_eq!(e.zones().len(), 1);
    }

    #[test]
    fn ipc_30_refused_undo_and_redo_are_errors() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let undo = undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap_err();
        assert_eq!(undo.to_string(), "Nothing to undo");
        let redo = undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"redo"}"#).unwrap_err();
        assert_eq!(redo.to_string(), "Nothing to redo");
    }

    #[test]
    fn ipc_78_timeline_edits_are_steps_and_transport_is_live() {
        let line = |s: &str| ipc::parse_command(s).unwrap();
        for (cmd, edit) in [
            (r#"{"v":1,"cmd":"timeline.create"}"#, true),
            (r#"{"v":1,"cmd":"timeline.set","id":1,"length":9000}"#, true),
            (
                r#"{"v":1,"cmd":"timeline.track","id":1,"playback":1,"on":true}"#,
                true,
            ),
            (r#"{"v":1,"cmd":"timeline.put","id":1,"items":[]}"#, true),
            (
                r#"{"v":1,"cmd":"timeline.remove","id":1,"items":[1]}"#,
                true,
            ),
            (
                r#"{"v":1,"cmd":"timeline.move","id":1,"items":[1],"by":5}"#,
                true,
            ),
            (
                r#"{"v":1,"cmd":"timeline.markers","id":1,"markers":[]}"#,
                true,
            ),
            (r#"{"v":1,"cmd":"timeline.play","id":1}"#, false),
            (r#"{"v":1,"cmd":"timeline.pause","id":1}"#, false),
            (r#"{"v":1,"cmd":"timeline.stop","id":1}"#, false),
            (r#"{"v":1,"cmd":"timeline.seek","id":1,"to":0}"#, false),
            (
                r#"{"v":1,"cmd":"timeline.mute","id":1,"playback":1,"on":true}"#,
                false,
            ),
        ] {
            let class = class(&line(cmd));
            assert_eq!(class, if edit { Class::Edit } else { Class::Live }, "{cmd}");
        }
    }

    #[test]
    fn undo_05_a_timeline_drag_coalesces_and_nothing_else_does() {
        let key = |s: &str| label(&ipc::parse_command(s).unwrap()).1;
        let mv = r#"{"v":1,"cmd":"timeline.move","id":1,"items":[2,3],"by":5}"#;
        assert!(key(mv).is_some());
        assert_eq!(
            key(mv),
            key(r#"{"v":1,"cmd":"timeline.move","id":1,"items":[2,3],"by":9}"#)
        );
        assert_ne!(
            key(mv),
            key(r#"{"v":1,"cmd":"timeline.move","id":1,"items":[2],"by":5}"#)
        );
        let drag = |ids: &str| {
            key(&format!(
                r#"{{"v":1,"cmd":"timeline.put","id":1,"items":[{{"playback":1,{ids}"start":0,"points":[[0,0.0],[9,1.0]]}}]}}"#
            ))
        };
        assert!(drag(r#""id":4,"#).is_some());
        assert_eq!(drag(""), None);
        assert_eq!(
            key(r#"{"v":1,"cmd":"timeline.set","id":1,"length":9000}"#),
            None
        );
    }

    #[test]
    fn undo_01_refused_or_unchanged_commands_add_no_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        assert!(undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"playback.delete","id":99}"#).is_err());
        assert!(h.is_empty());
    }

    #[test]
    fn pln_34_deselect_empties_the_selection_and_keeps_the_values() {
        for precedence in [
            "SelectionThenProgrammer",
            "SelectionWithProgrammer",
            "ProgrammerThenSelection",
        ] {
            let mut e = demo_engine().unwrap();
            let mut h = History::default();
            let settings = format!(
                r#"{{"v":1,"cmd":"settings.programmer","clear_precedence":"{precedence}"}}"#
            );
            undo_run(&mut e, &mut h, &settings).unwrap();
            undo_run(&mut e, &mut h, SELECT_101).unwrap();
            let level = |e: &Engine| e.programmer().value(101, "Dimmer");
            let before = level(&e);
            assert!(before.is_some());
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.deselect"}"#).unwrap();
            assert!(e.programmer().selection().is_empty());
            assert_eq!(level(&e), before, "{precedence}");
        }
    }

    #[test]
    fn pln_34_deselect_is_an_undo_step_of_its_own_and_none_with_nothing_selected() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        for id in [101, 102] {
            let tap = format!(r#"{{"v":1,"cmd":"programmer.select","fixture":{id}}}"#);
            undo_run(&mut e, &mut h, &tap).unwrap();
        }
        let selected = e.programmer().selection();
        assert_eq!(selected.len(), 2);
        for _ in 0..2 {
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.deselect"}"#).unwrap();
            assert_eq!((h.undo_label(), h.len()), (Some("Deselect"), 2));
        }
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.programmer().selection(), selected);
    }

    #[test]
    fn undo_04_live_commands_are_not_in_the_history() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"fader.set","playback":1,"level":0.5}"#,
        )
        .unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.attribute_group","group":"P"}"#,
        )
        .unwrap();
        assert!(h.is_empty());
    }

    #[test]
    fn undo_05_wheel_turns_coalesce_until_another_command() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        let wheel = r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":3}"#;
        undo_run(&mut e, &mut h, wheel).unwrap();
        undo_run(&mut e, &mut h, wheel).unwrap();
        assert_eq!((h.len(), h.undo_label()), (2, Some("Wheel Pan")));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"fader.set","playback":1,"level":0.5}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, wheel).unwrap();
        assert_eq!(h.len(), 3, "a live command ends the run");
    }

    #[test]
    fn undo_01_labels_name_the_command() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        assert_eq!(h.undo_label(), Some("Clear"));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":101}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Select"));
        let id = e.playbacks().next().unwrap().id;
        let delete = format!(r#"{{"v":1,"cmd":"playback.delete","id":{id}}}"#);
        undo_run(&mut e, &mut h, &delete).unwrap();
        assert_eq!(
            h.undo_label(),
            Some(format!("Delete playback {id}").as_str())
        );
    }

    // ---- GRP-02: PRG-91, 93 -----------------------------------------------------------------

    /// A show with group 50 holding fixture 101, and an empty history.
    fn group_engine() -> (Engine, History) {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":101}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"group.record","group":50}"#).unwrap();
        (e, h)
    }

    const GROUP_ACTIONS: [(&str, &str); 4] = [
        (
            r#"{"v":1,"cmd":"group.delete","group":50}"#,
            "Delete group 50",
        ),
        (
            r#"{"v":1,"cmd":"group.copy","group":50,"to":51}"#,
            "Copy group 50",
        ),
        (
            r#"{"v":1,"cmd":"group.move","group":50,"to":52}"#,
            "Move group 50",
        ),
        (
            r#"{"v":1,"cmd":"group.legend","group":50,"legend":"Pars"}"#,
            "Legend group 50",
        ),
    ];

    /// IPC-49, PRG-96: through `run`, as the tick does for a tap, a line and a surface (CTL Group).
    #[test]
    fn ipc_49_a_group_select_leaves_a_notice_and_undo_none() {
        let (mut e, mut h) = group_engine();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"group.legend","group":50,"legend":"Pars"}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        e.drain_notices();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select_group","group":50}"#,
        )
        .unwrap();
        assert_eq!(e.drain_notices(), ["Group 50 Pars"]);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.command","tokens":["Group","50","Enter"]}"#,
        )
        .unwrap();
        assert_eq!(e.drain_notices(), ["Group 50 Pars"]);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.drain_notices(), Vec::<String>::new());
        assert_eq!(
            undo_run(
                &mut e,
                &mut h,
                r#"{"v":1,"cmd":"programmer.select_group","group":77}"#,
            )
            .map_err(|err| err.to_string()),
            Err("Group 77 is empty".to_string())
        );
    }

    #[test]
    fn prg_91_each_group_action_is_one_labelled_undo_step() {
        for (json, label) in GROUP_ACTIONS {
            let (mut e, mut h) = group_engine();
            let before = (e.groups(), e.group_legend(50).map(String::from));
            undo_run(&mut e, &mut h, json).unwrap();
            assert_eq!(h.undo_label(), Some(label), "{json}");
            assert_ne!(
                (e.groups(), e.group_legend(50).map(String::from)),
                before,
                "{json}"
            );
            h.undo(&mut e).unwrap();
            assert_eq!(
                (e.groups(), e.group_legend(50).map(String::from)),
                before,
                "{json}"
            );
            assert_eq!(h.undo_label(), Some("Record group 50"), "one step: {json}");
        }
    }

    #[test]
    fn prg_97_record_over_a_group_is_refused_or_one_undo_step() {
        let (mut e, mut h) = group_engine();
        let err =
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"group.record","group":50}"#).unwrap_err();
        assert_eq!(err.to_string(), "Group 50 is used: Replace or Merge");
        assert_eq!(
            h.undo_label(),
            Some("Record group 50"),
            "a refusal adds no step"
        );
        let before = e.groups();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":102}"#,
        )
        .unwrap();
        for mode in ["Replace", "Merge"] {
            let json = format!(r#"{{"v":1,"cmd":"group.record","group":50,"mode":"{mode}"}}"#);
            undo_run(&mut e, &mut h, &json).unwrap();
            assert_ne!(e.groups(), before, "{mode}");
            assert_eq!(h.undo_label(), Some("Record group 50"), "{mode}");
            h.undo(&mut e).unwrap();
            assert_eq!(e.groups(), before, "{mode}");
        }
    }

    #[test]
    fn grm_21_changing_the_group_is_one_undo_step_and_refused_adds_none() {
        let (mut e, mut h) = group_engine();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"group.record","group":51}"#).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"master.record","page":9,"slot":8,"kind":"Group","group":50}"#,
        )
        .unwrap();
        let id = (e.playbacks().find(|p| p.page == 9 && p.slot == 8))
            .unwrap()
            .id;
        let group = |e: &Engine| match &e.playback(id).unwrap().master {
            Some(cmdmx_core::playback::Master::Group(m)) => m.group,
            other => panic!("not a group master: {other:?}"),
        };
        let refused = format!(r#"{{"v":1,"cmd":"master.group","id":{id},"group":99}}"#);
        assert!(undo_run(&mut e, &mut h, &refused).is_err());
        assert_eq!(h.undo_label(), Some("Record master"));
        let change = format!(r#"{{"v":1,"cmd":"master.group","id":{id},"group":51}}"#);
        undo_run(&mut e, &mut h, &change).unwrap();
        assert_eq!(group(&e), 51);
        assert_eq!(h.undo_label(), Some("Group master"));
        h.undo(&mut e).unwrap();
        assert_eq!(group(&e), 50);
        assert_eq!(h.undo_label(), Some("Record master"));
    }

    #[test]
    fn prg_91_prg_93_a_refused_action_gives_the_warning_and_no_step() {
        for (json, warning) in [
            (
                r#"{"v":1,"cmd":"group.delete","group":7}"#,
                "Group 7 is empty",
            ),
            (
                r#"{"v":1,"cmd":"group.copy","group":7,"to":8}"#,
                "Group 7 is empty",
            ),
            (
                r#"{"v":1,"cmd":"group.move","group":7,"to":8}"#,
                "Group 7 is empty",
            ),
            (
                r#"{"v":1,"cmd":"group.copy","group":50,"to":50}"#,
                "Group 50 cannot go onto itself",
            ),
            (
                r#"{"v":1,"cmd":"group.legend","group":7,"legend":"x"}"#,
                "Group 7 is empty",
            ),
        ] {
            let (mut e, mut h) = group_engine();
            let err = undo_run(&mut e, &mut h, json).unwrap_err();
            assert_eq!(err.to_string(), warning, "{json}");
            assert_eq!(h.undo_label(), Some("Record group 50"), "{json}");
        }
        // PRG-90: over 32 characters.
        let (mut e, mut h) = group_engine();
        let long = format!(
            r#"{{"v":1,"cmd":"group.legend","group":50,"legend":"{}"}}"#,
            "x".repeat(33)
        );
        assert!(undo_run(&mut e, &mut h, &long).is_err());
        assert_eq!(h.undo_label(), Some("Record group 50"));
    }

    #[test]
    fn prg_93_the_groups_delta_goes_out_after_each_action_and_after_undo() {
        let show = shows::ShowState {
            name: "t".into(),
            saved_at: None,
            autosave_ok: true,
        };
        for (json, _) in GROUP_ACTIONS {
            let (mut e, mut h) = group_engine();
            let mut published = ipc::Published::new(&e, &[], &show);
            let groups_delta = |published: &mut ipc::Published, e: &Engine| {
                published
                    .diff(e, &[], &show)
                    .iter()
                    .map(|m| serde_json::from_str::<serde_json::Value>(m).unwrap())
                    .find(|m| m["type"] == "groups")
                    .map(|m| m["groups"].clone())
            };
            let before = groups_delta(&mut published, &e);
            assert_eq!(before, None, "nothing changed yet: {json}");

            undo_run(&mut e, &mut h, json).unwrap();
            let after = groups_delta(&mut published, &e).unwrap_or_else(|| panic!("{json}"));
            let has = |g: &serde_json::Value, id: u64| {
                g.as_array()
                    .unwrap()
                    .iter()
                    .find(|x| x["id"] == id)
                    .cloned()
            };
            match json {
                j if j.contains("delete") => assert_eq!(has(&after, 50), None),
                j if j.contains("copy") => {
                    assert!(has(&after, 50).is_some() && has(&after, 51).is_some())
                }
                j if j.contains("move") => {
                    assert!(has(&after, 50).is_none() && has(&after, 52).is_some())
                }
                _ => assert_eq!(has(&after, 50).unwrap()["legend"], "Pars"),
            }

            h.undo(&mut e).unwrap();
            let undone = groups_delta(&mut published, &e).unwrap_or_else(|| panic!("undo {json}"));
            let g50 = has(&undone, 50).unwrap_or_else(|| panic!("undo {json}"));
            assert_eq!(g50["fixtures"], serde_json::json!([101]), "{json}");
            assert!(g50.get("legend").is_none(), "{json}");
            assert!(
                has(&undone, 51).is_none() && has(&undone, 52).is_none(),
                "{json}"
            );
        }
    }

    // ---- PTC-06: PAT-43 ----------------------------------------------------------------------

    const ADD_AUTO: &str = r#"{"v":1,"cmd":"patch.add","profile":"T/Spot","mode":"Std","count":2,"universe":1,"address":1,"number":1,"auto_groups":true}"#;

    #[test]
    fn pat_43_the_add_and_its_groups_are_one_undo_step() {
        let (mut e, _) = update_rig();
        let mut h = History::default();
        undo_run(&mut e, &mut h, ADD_AUTO).unwrap();
        assert_eq!(h.len(), 1);
        let g = |e: &Engine, id| e.group_legend(id).map(str::to_string);
        assert_eq!(g(&e, 1).as_deref(), Some("All Spot"));
        assert_eq!(g(&e, 2).as_deref(), Some("2 Spot"));
        h.undo(&mut e).unwrap();
        assert!(e.groups().is_empty());
        assert_eq!(e.fixtures().count(), 0);
    }

    #[test]
    fn pat_43_without_the_flag_there_are_no_groups() {
        let (mut e, _) = update_rig();
        let mut h = History::default();
        let plain = ADD_AUTO.replace(r#","auto_groups":true"#, "");
        undo_run(&mut e, &mut h, &plain).unwrap();
        assert_eq!(e.fixtures().count(), 2);
        assert!(e.groups().is_empty());
    }

    #[test]
    fn pat_43_a_refused_add_makes_no_group_and_no_step() {
        let (mut e, _) = update_rig();
        let mut h = History::default();
        undo_run(&mut e, &mut h, ADD_AUTO).unwrap();
        assert!(undo_run(&mut e, &mut h, ADD_AUTO).is_err(), "number in use");
        assert_eq!(h.len(), 1);
        assert_eq!(e.groups().len(), 2);
        assert_eq!(e.group(1).map(|g| g.len()), Some(2));
    }

    #[test]
    fn pat_43_a_parking_add_makes_the_groups_too() {
        let (mut e, _) = update_rig();
        let mut h = History::default();
        undo_run(&mut e, &mut h, ADD_AUTO).unwrap();
        let parking = ADD_AUTO.replace(r#""number":1"#, r#""number":11"#).replace(
            r#""auto_groups":true"#,
            r#""auto_groups":true,"park_conflicting":true"#,
        );
        undo_run(&mut e, &mut h, &parking).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(e.group(1).map(|g| g.len()), Some(4), "the parked ones stay");
        assert_eq!(e.group_legend(3), Some("2 Spot"));
    }

    // ---- PTC-05: PAT-42 ----------------------------------------------------------------------

    /// A show holding `T/Spot` (Dimmer, Pan), and what the library holds with Pan's default moved.
    fn update_rig() -> (Engine, Profile) {
        let json = |default: f64| {
            format!(
                r#"{{"manufacturer":"T","model":"Spot","source":"user","modes":[{{"name":"Std",
                "footprint":2,"attributes":[{{"name":"Dimmer","group":"I","kind":"Htp","channel":1}},
                {{"name":"Pan","group":"P","kind":"Ltp","channel":2,"default":{default}}}]}}]}}"#
            )
        };
        let mut e = Engine::new(Settings::default());
        e.add_profile("T/Spot", Profile::from_json(&json(0.0)).unwrap())
            .unwrap();
        (e, Profile::from_json(&json(0.5)).unwrap())
    }

    #[test]
    fn pat_42_update_is_one_undo_step_named_after_the_model() {
        let (mut e, newer) = update_rig();
        let mut h = History::default();
        let cmd = || ipc::Command::PatchUpdateProfile {
            profile: "T/Spot".into(),
            library: Some(newer.clone()),
        };
        run(&mut e, &mut h, cmd(), 0.0).unwrap();
        assert_eq!((h.len(), h.undo_label()), (1, Some("Update profile Spot")));
        assert_eq!(e.profile("T/Spot"), Some(&newer));
        run(&mut e, &mut h, cmd(), 0.0).unwrap();
        assert_eq!(h.len(), 1, "an identical copy adds no step");
    }

    #[test]
    fn pat_42_a_key_the_library_lacks_refuses_and_names_the_library() {
        let (mut e, _) = update_rig();
        let before = e.profile("T/Spot").cloned();
        let mut h = History::default();
        let cmd = ipc::Command::PatchUpdateProfile {
            profile: "T/Spot".into(),
            library: None,
        };
        let err = run(&mut e, &mut h, cmd, 0.0).unwrap_err().to_string();
        assert!(err.contains("T/Spot") && err.contains("library"), "{err}");
        assert_eq!((e.profile("T/Spot").cloned(), h.len()), (before, 0));
    }

    // ---- VS2-24: IPC-38, IPC-39 ------------------------------------------------------------

    const SAVE_SPOT: &str = r#"{"v":1,"cmd":"profile.save","profile":{"manufacturer":"Showtec",
        "model":"Phantom 25 LED Spot","source":"user","modes":[{"name":"11 Channel","footprint":11,
        "attributes":[{"name":"Pan","group":"P","kind":"Ltp","channel":1,"default":0.5}]}]}}"#;

    #[test]
    fn ipc_38_profile_save_is_one_undo_step_named_after_the_model() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SAVE_SPOT).unwrap();
        assert_eq!(
            (h.len(), h.undo_label()),
            (1, Some("Edit profile Phantom 25 LED Spot"))
        );
        assert!(e.has_profile("Showtec/Phantom 25 LED Spot"));
        undo_run(&mut e, &mut h, SAVE_SPOT).unwrap();
        assert_eq!(h.len(), 1, "an unchanged save is no step (UNDO-01)");
        let other = SAVE_SPOT.replace(r#""default":0.5"#, r#""default":0.25"#);
        undo_run(&mut e, &mut h, &other).unwrap();
        assert_eq!(h.len(), 2, "two different saves are two steps");
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert!(!e.has_profile("Showtec/Phantom 25 LED Spot"));
    }

    #[test]
    fn ipc_38_a_refused_save_adds_no_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let bad = SAVE_SPOT.replace(r#""default":0.5"#, r#""default":2.0"#);
        assert!(undo_run(&mut e, &mut h, &bad).is_err());
        assert!(h.is_empty());
    }

    #[test]
    fn ipc_39_programmer_set_coalesces_per_attribute_like_a_wheel() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        let set =
            |v: f32| format!(r#"{{"v":1,"cmd":"programmer.set","attribute":"Pan","value":{v}}}"#);
        undo_run(&mut e, &mut h, &set(0.2)).unwrap();
        undo_run(&mut e, &mut h, &set(0.4)).unwrap();
        assert_eq!((h.len(), h.undo_label()), (2, Some("Set Pan")));
        assert_eq!(
            e.programmer().value(101, "Pan"),
            Some(cmdmx_core::value::Value::Level(0.4))
        );
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(
            e.programmer().value(101, "Pan"),
            None,
            "one undo takes the run back"
        );
        assert!(undo_run(&mut e, &mut h, &set(1.5)).is_err());
    }

    #[test]
    fn ipc_63_programmer_type_is_one_edit_each_and_refuses_as_a_warning() {
        use cmdmx_core::value::Value::Level;
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        let typed =
            |v: &str| format!(r#"{{"v":1,"cmd":"programmer.type","attribute":"Pan","value":{v}}}"#);
        undo_run(&mut e, &mut h, &typed("50")).unwrap();
        undo_run(&mut e, &mut h, &typed("25")).unwrap();
        // Coalesced with nothing: each typed value is its own step.
        assert_eq!((h.len(), h.undo_label()), (3, Some("Set Pan")));
        assert_eq!(e.programmer().value(101, "Pan"), Some(Level(0.25)));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.programmer().value(101, "Pan"), Some(Level(0.5)));
        // A refusal parses, then the engine refuses it with PRG-104's warning; no step is added.
        assert!(ipc::parse_command(&typed("150")).is_ok());
        let steps = h.len();
        let err = undo_run(&mut e, &mut h, &typed("150")).unwrap_err();
        assert_eq!(err.to_string(), "Pan takes 0–100 %");
        assert_eq!(h.len(), steps);
        assert_eq!(e.programmer().value(101, "Pan"), Some(Level(0.5)));
        for bad in [
            r#"{"v":1,"cmd":"programmer.type","value":50}"#,
            r#"{"v":1,"cmd":"programmer.type","attribute":"Pan"}"#,
            r#"{"v":1,"cmd":"programmer.type","attribute":"Pan","value":"50"}"#,
        ] {
            assert!(ipc::parse_command(bad).is_err(), "{bad}");
        }
        let cmd = ipc::parse_command(&typed("3")).unwrap();
        assert_eq!(
            class(&cmd),
            Class::Edit,
            "so IPC-50 refuses it while locked"
        );
        assert_eq!(label(&cmd).1, None, "coalesced with nothing");
    }

    // ---- VS6-02: OUT-34 ----------------------------------------------------------------

    fn node(e: &Engine, id: u32) -> Option<cmdmx_core::output::Node> {
        e.nodes().find(|n| n.id == id).cloned()
    }

    #[test]
    fn out_34_output_commands_reach_the_engine_through_the_history() {
        use cmdmx_core::output::NodeKind;
        let mut e = Engine::new(Settings::default());
        let mut h = History::default();
        let before = e.edit_state();
        let first: Vec<u32> = e.nodes().map(|n| n.id).collect();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"output.add","line":2,"kind":"sacn","priority":120}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Add output"));
        let added = e
            .nodes()
            .map(|n| n.id)
            .find(|id| !first.contains(id))
            .unwrap();
        assert_eq!(
            node(&e, added).unwrap().kind,
            NodeKind::Sacn {
                universe: 2,
                priority: 120,
                unicast: None
            }
        );

        // Partial: only the named fields change.
        let edit = format!(r#"{{"v":1,"cmd":"output.edit","id":{added},"unicast":"10.0.0.5"}}"#);
        undo_run(&mut e, &mut h, &edit).unwrap();
        assert_eq!(h.undo_label(), Some("Edit output"));
        let edited = node(&e, added).unwrap();
        assert_eq!(
            edited.kind,
            NodeKind::Sacn {
                universe: 2,
                priority: 120,
                unicast: Some("10.0.0.5".into())
            }
        );
        assert_eq!((edited.line, edited.enabled), (2, true));

        let remove = format!(r#"{{"v":1,"cmd":"output.remove","ids":[{added}]}}"#);
        undo_run(&mut e, &mut h, &remove).unwrap();
        assert_eq!(h.undo_label(), Some("Remove output"));
        assert_eq!(node(&e, added), None);

        for _ in 0..3 {
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        }
        assert_eq!(e.edit_state(), before, "all three undone");
    }

    #[test]
    fn out_34_refused_output_edits_change_nothing() {
        let mut e = Engine::new(Settings::default());
        let mut h = History::default();
        let artnet = e
            .nodes()
            .find(|n| matches!(n.kind, cmdmx_core::output::NodeKind::Artnet { .. }))
            .unwrap()
            .id;
        let before = e.edit_state();
        for bad in [
            format!(r#"{{"v":1,"cmd":"output.edit","id":{artnet},"kind":"sacn"}}"#),
            format!(r#"{{"v":1,"cmd":"output.edit","id":{artnet},"port_address":40000}}"#),
            format!(r#"{{"v":1,"cmd":"output.edit","id":{artnet},"target":"nope"}}"#),
            format!(r#"{{"v":1,"cmd":"output.edit","id":{artnet},"line":"two"}}"#),
            r#"{"v":1,"cmd":"output.edit","id":999,"enabled":false}"#.to_string(),
            r#"{"v":1,"cmd":"output.remove","ids":[999]}"#.to_string(),
            // OUT-28: line 1 already goes out on Art-Net 0:0:0 at broadcast.
            r#"{"v":1,"cmd":"output.add","line":1,"kind":"artnet"}"#.to_string(),
        ] {
            assert!(undo_run(&mut e, &mut h, &bad).is_err(), "{bad}");
        }
        assert_eq!(e.edit_state(), before);
        assert!(h.is_empty());
    }

    #[test]
    fn out_42_output_add_and_edit_take_a_name() {
        let mut e = Engine::new(Settings::default());
        let mut h = History::default();
        let first: Vec<u32> = e.nodes().map(|n| n.id).collect();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"output.add","line":2,"kind":"sacn","name":"Kerk Eurolite"}"#,
        )
        .unwrap();
        let added = e
            .nodes()
            .map(|n| n.id)
            .find(|id| !first.contains(id))
            .unwrap();
        assert_eq!(node(&e, added).unwrap().name, "Kerk Eurolite");

        let rename = format!(r#"{{"v":1,"cmd":"output.edit","id":{added},"name":"Balkon"}}"#);
        undo_run(&mut e, &mut h, &rename).unwrap();
        assert_eq!(h.undo_label(), Some("Edit output"));
        let renamed = node(&e, added).unwrap();
        assert_eq!((renamed.name.as_str(), renamed.line), ("Balkon", 2));

        let before = e.edit_state();
        let long = "x".repeat(33);
        for bad in [
            format!(r#"{{"v":1,"cmd":"output.edit","id":{added},"name":"{long}"}}"#),
            format!(r#"{{"v":1,"cmd":"output.edit","id":{added},"name":5}}"#),
            format!(r#"{{"v":1,"cmd":"output.add","line":3,"kind":"sacn","name":"{long}"}}"#),
        ] {
            assert!(undo_run(&mut e, &mut h, &bad).is_err(), "{bad}");
        }
        assert_eq!(e.edit_state(), before, "refused, nothing changed");

        let clear = format!(r#"{{"v":1,"cmd":"output.edit","id":{added},"name":""}}"#);
        undo_run(&mut e, &mut h, &clear).unwrap();
        assert_eq!(node(&e, added).unwrap().name, "");
    }

    #[test]
    fn out_28_priority_300_refused_with_range_text() {
        use cmdmx_core::output::NodeKind;
        let mut e = Engine::new(Settings::default());
        let mut h = History::default();
        let id_of = |e: &Engine, artnet: bool| {
            e.nodes()
                .find(|n| matches!(n.kind, NodeKind::Artnet { .. }) == artnet)
                .unwrap()
                .id
        };
        let (artnet, sacn) = (id_of(&e, true), id_of(&e, false));
        let before = e.edit_state();
        for (id, field, text) in [
            (
                sacn,
                r#""priority":300"#,
                "sACN priority 300 is out of range (0 to 200)",
            ),
            (
                sacn,
                r#""priority":-1"#,
                "sACN priority -1 is out of range (0 to 200)",
            ),
            (
                sacn,
                r#""universe":70000"#,
                "sACN universe 70000 is out of range (1 to 63999)",
            ),
            (
                artnet,
                r#""port_address":70000"#,
                "Art-Net port-address 70000 is out of range (0 to 32767)",
            ),
            (
                artnet,
                r#""port_address":-1"#,
                "Art-Net port-address -1 is out of range (0 to 32767)",
            ),
            (
                artnet,
                r#""line":70000"#,
                "universe 70000 is out of range (1 to 65535)",
            ),
            (
                artnet,
                r#""line":-1"#,
                "universe -1 does not exist (universes start at 1)",
            ),
        ] {
            let edit = format!(r#"{{"v":1,"cmd":"output.edit","id":{id},{field}}}"#);
            let refusal = undo_run(&mut e, &mut h, &edit).unwrap_err();
            assert_eq!(refusal.to_string(), text, "{edit}");
        }
        assert_eq!(e.edit_state(), before);
        assert!(h.is_empty());
    }

    // ---- VS2-05: IPC-32..34 ------------------------------------------------------------

    fn json_run(engine: &mut Engine, history: &mut History, json: &str) -> Result<(), CoreError> {
        undo_run(engine, history, json)
    }

    #[test]
    fn ipc_42_select_with_a_cell_selects_the_cell_item() {
        let mut e = demo_engine().unwrap();
        let cells = r#"{ "manufacturer": "T", "model": "Cells", "source": "channel-list", "modes": [ {
          "name": "6ch", "footprint": 6, "attributes": [],
          "cells": [
            { "colour": { "system": "RGB", "components": [ { "channel": 1 }, { "channel": 2 }, { "channel": 3 } ] } },
            { "colour": { "system": "RGB", "components": [ { "channel": 4 }, { "channel": 5 }, { "channel": 6 } ] } } ] } ] }"#;
        e.add_profile(
            "cells",
            cmdmx_core::profile::Profile::from_json(cells).unwrap(),
        )
        .unwrap();
        e.patch(cmdmx_core::patch::Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 999,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "cells".into(),
            mode: None,
            universe: 9,
            address: 1,
        })
        .unwrap();
        let mut h = History::default();
        let sel = r#"{"v":1,"cmd":"programmer.select","fixture":999,"cell":2}"#;
        json_run(&mut e, &mut h, sel).unwrap();
        let whole = r#"{"v":1,"cmd":"programmer.select","fixture":101}"#;
        json_run(&mut e, &mut h, whole).unwrap();
        assert_eq!(
            e.programmer().items(),
            &[Item::cell(999, 2), Item::fixture(101)]
        );
    }

    #[test]
    fn ipc_32_locate_off_rem_dim_and_clear_reach_the_engine() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let sel = r#"{"v":1,"cmd":"programmer.select","fixture":101}"#;
        json_run(&mut e, &mut h, sel).unwrap();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.locate","groups":["P"]}"#,
        )
        .unwrap();
        assert!(e
            .located()
            .get(&Item::fixture(101))
            .is_some_and(|a| a.contains_key("Pan")));
        assert!(!e
            .located()
            .get(&Item::fixture(101))
            .is_some_and(|a| a.contains_key("Dimmer")));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.off","attribute":"Pan"}"#,
        )
        .unwrap();
        assert!(!e
            .located()
            .get(&Item::fixture(101))
            .is_some_and(|a| a.contains_key("Pan")));
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.locate"}"#).unwrap();
        assert!(e
            .located()
            .get(&Item::fixture(101))
            .is_some_and(|a| a.contains_key("Dimmer")));
        // No field: Off of the active group.
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.attribute_group","group":"I"}"#,
        )
        .unwrap();
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.off"}"#).unwrap();
        assert!(!e
            .located()
            .get(&Item::fixture(101))
            .is_some_and(|a| a.contains_key("Dimmer")));
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.rem_dim"}"#).unwrap();
        assert!(e.programmer().in_programmer(102));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.clear","time":2.0}"#,
        )
        .unwrap();
        assert!(e.programmer().is_empty() && e.located().is_empty());
        assert_eq!(e.programmer().selection(), &[101]);
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.highlight","on":true}"#,
        )
        .unwrap();
        assert!(e.highlight());
    }

    #[test]
    fn ipc_32_bad_fields_are_errors() {
        for json in [
            r#"{"v":1,"cmd":"programmer.off","groups":["C"],"attribute":"Hue"}"#,
            r#"{"v":1,"cmd":"programmer.off","groups":"C"}"#,
            r#"{"v":1,"cmd":"programmer.highlight"}"#,
            r#"{"v":1,"cmd":"programmer.clear","time":"3"}"#,
            r#"{"v":1,"cmd":"programmer.locate","groups":["Q"]}"#,
            r#"{"v":1,"cmd":"settings.programmer","clear_ltp":"Melt"}"#,
            r#"{"v":1,"cmd":"settings.programmer","clear_precedence":"Never"}"#,
        ] {
            assert!(ipc::parse_command(json).is_err(), "{json}");
        }
    }

    #[test]
    fn ipc_43_programmer_fan_toggles_sets_and_turns_off_as_a_live_command() {
        use cmdmx_core::programmer::FanCurve;
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":101}"#,
        )
        .unwrap();
        let n = h.len();
        let toggle = r#"{"v":1,"cmd":"programmer.fan"}"#;
        assert!(matches!(
            class(&ipc::parse_command(toggle).unwrap()),
            Class::Live
        ));
        json_run(&mut e, &mut h, toggle).unwrap();
        assert_eq!(e.fan(), Some(FanCurve::Line));
        json_run(&mut e, &mut h, toggle).unwrap();
        assert_eq!(e.fan(), None);
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.fan","curve":"Wings"}"#,
        )
        .unwrap();
        assert_eq!(e.fan(), Some(FanCurve::Wings));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.fan","curve":null}"#,
        )
        .unwrap();
        assert_eq!(e.fan(), None);
        assert_eq!(e.fan_curve(), FanCurve::Wings);
        json_run(&mut e, &mut h, toggle).unwrap();
        assert_eq!(e.fan(), Some(FanCurve::Wings));
        assert_eq!(h.len(), n, "Fan is live, never in the history");
    }

    #[test]
    fn ipc_43_an_unknown_curve_is_an_error() {
        for json in [
            r#"{"v":1,"cmd":"programmer.fan","curve":"Sideways"}"#,
            r#"{"v":1,"cmd":"programmer.fan","curve":3}"#,
        ] {
            assert!(ipc::parse_command(json).is_err(), "{json}");
        }
    }

    #[test]
    fn ipc_32_settings_programmer_is_all_or_nothing() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.settings().clone();
        assert!(json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"settings.programmer","clear_ltp":"Freeze","lowlight_level":2.0}"#,
        )
        .is_err());
        assert_eq!(e.settings(), &before);
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"settings.programmer","clear_precedence":"SelectionWithProgrammer","clear_ltp":"Freeze","lowlight_level":0.5}"#,
        )
        .unwrap();
        assert_eq!(
            e.settings().clear_ltp,
            cmdmx_core::programmer::ClearLtp::Freeze
        );
        assert_eq!(e.settings().lowlight_level, 0.5);
        // PRG-103.
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"settings.programmer","channel_levels":"SingleDigit"}"#,
        )
        .unwrap();
        assert_eq!(
            e.settings().channel_levels,
            cmdmx_core::programmer::ChannelLevels::SingleDigit
        );
        assert!(ipc::parse_command(
            r#"{"v":1,"cmd":"settings.programmer","channel_levels":"ThreeDigit"}"#
        )
        .is_err());
    }

    #[test]
    fn ipc_34_labels_and_highlight_stays_out_of_the_history() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":201}"#,
        )
        .unwrap();
        let n = h.len();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.highlight","on":true}"#,
        )
        .unwrap();
        assert_eq!(h.len(), n);
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.locate"}"#).unwrap();
        assert_eq!(h.undo_label(), Some("Locate"));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.off","groups":["C"]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Off C"));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.off","attribute":"Dimmer"}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Off Dimmer"));
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.rem_dim"}"#).unwrap();
        assert_eq!(h.undo_label(), Some("Rem Dim"));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.clear","time":1.0}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Clear"));
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"settings.programmer","lowlight_level":0.3}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Settings"));
        h.undo(&mut e).unwrap();
        assert_eq!(e.settings().lowlight_level, 0.25);
    }

    // ---- VS2-46: IPC-46, LIB-39 --------------------------------------------------------

    /// One RGBW par at 1, auto-mixing its White (D65, twice the RGB white).
    const AUTO_RGBW: &str = r#"{"manufacturer":"Demo","model":"Auto RGBW","source":"demo","modes":[{"name":"default","footprint":5,"automix":true,"colour":{"system":"RGB","components":[{"channel":2},{"channel":3},{"channel":4}]},"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},{"name":"White","group":"C","kind":"Ltp","channel":5,"emitter":true,"cie":[0.3127,0.329],"output":2.0}]}]}"#;

    fn auto_engine(json: &str) -> Engine {
        let mut e = Engine::new(Settings::default());
        e.add_profile("auto", Profile::from_json(json).unwrap())
            .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 1,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "auto".into(),
            mode: None,
            universe: 1,
            address: 1,
        })
        .unwrap();
        e
    }

    const SELECT_1: &str = r#"{"v":1,"cmd":"programmer.command","tokens":["1","@","100","Enter"]}"#;
    const GROUP_C: &str = r#"{"v":1,"cmd":"programmer.attribute_group","group":"C"}"#;

    fn view(e: &Engine) -> serde_json::Value {
        serde_json::to_value(e.programmer_view()).unwrap()
    }

    fn wheel(e: &Engine, name: &str) -> serde_json::Value {
        view(e)["wheels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["attribute"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no {name} wheel"))
    }

    #[test]
    fn ipc_46_kelvin_model_and_reading_rounded_to_10() {
        let mut e = auto_engine(AUTO_RGBW);
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_1).unwrap();
        undo_run(&mut e, &mut h, GROUP_C).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.colour_model","model":"Kelvin"}"#,
        )
        .unwrap();
        assert_eq!(e.colour_model(), ColourModel::Kelvin);
        let v = view(&e);
        assert_eq!(v["colour_model"], "Kelvin");
        let k = v["colour"]["kelvin"].as_f64().expect("kelvin is a number");
        assert!((1800.0..=10000.0).contains(&k), "{k}");
        assert_eq!(k % 10.0, 0.0, "rounded to 10 K: {k}");
        let kw = wheel(&e, "Kelvin")["value"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&kw), "wheel value is 0..1: {kw}");
    }

    #[test]
    fn ipc_46_ct_step_moves_the_targets_and_refuses_as_a_warning() {
        let mut e = auto_engine(AUTO_RGBW);
        let mut h = History::default();
        let step = |s: &str| format!(r#"{{"v":1,"cmd":"programmer.ct_step","step":"{s}"}}"#);
        // No targets: an engine refusal (warning), not a parse error.
        assert!(ipc::parse_command(&step("cto_half")).is_ok());
        assert!(undo_run(&mut e, &mut h, &step("cto_half")).is_err());
        undo_run(&mut e, &mut h, SELECT_1).unwrap();
        let before = view(&e)["colour"]["kelvin"].as_f64().unwrap();
        undo_run(&mut e, &mut h, &step("cto_half")).unwrap();
        let after = view(&e)["colour"]["kelvin"].as_f64().unwrap();
        assert!(after < before - 500.0, "½ CTO warms: {before} -> {after}");
        for s in [
            "cto_full",
            "cto_quarter",
            "cto_eighth",
            "ctb_full",
            "ctb_half",
            "ctb_quarter",
            "ctb_eighth",
        ] {
            undo_run(&mut e, &mut h, &step(s)).unwrap();
        }
        // Another step name is a warning too (IPC-46), so it parses and the run refuses it.
        assert!(ipc::parse_command(&step("cto_double")).is_ok());
        assert!(undo_run(&mut e, &mut h, &step("cto_double")).is_err());
        assert!(ipc::parse_command(r#"{"v":1,"cmd":"programmer.ct_step"}"#).is_err());
    }

    #[test]
    fn ipc_46_ct_step_on_targets_without_colour_warns() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_101).unwrap();
        // 101 is a wash with Colour; dimmer 301 has none.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.command","tokens":["301","@","100","Enter"]}"#,
        )
        .unwrap();
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.ct_step","step":"ctb_full"}"#
        )
        .is_err());
    }

    #[test]
    fn ipc_46_auto_marks_auto_mixed_emitter_wheels_only() {
        let mut e = auto_engine(AUTO_RGBW);
        let mut h = History::default();
        undo_run(&mut e, &mut h, SELECT_1).unwrap();
        undo_run(&mut e, &mut h, GROUP_C).unwrap();
        assert_eq!(wheel(&e, "White")["auto"], true);
        let direct = auto_engine(&AUTO_RGBW.replace(r#""automix":true,"#, ""));
        let mut e = direct;
        undo_run(&mut e, &mut h, SELECT_1).unwrap();
        undo_run(&mut e, &mut h, GROUP_C).unwrap();
        assert!(
            wheel(&e, "White").get("auto").is_none(),
            "absent when nothing auto-mixes it"
        );
    }

    #[test]
    fn ipc_46_profile_json_carries_automix_and_output() {
        let e = auto_engine(AUTO_RGBW);
        let v: serde_json::Value =
            serde_json::from_str(&ipc::patch_profile(&e, "auto").unwrap()).unwrap();
        let mode = &v["profile"]["modes"][0];
        assert_eq!(mode["automix"], true);
        let white = &mode["attributes"][1];
        assert_eq!(white["output"], 2.0);
        assert_eq!(white["cie"], serde_json::json!([0.3127, 0.329]));
    }

    #[test]
    fn lib_39_profile_emitter_answers_defaults_and_status_from_the_engine() {
        assert!(matches!(
            ipc::parse_command(r#"{"v":1,"cmd":"profile.emitter","name":"Warm White"}"#),
            Ok(ipc::Command::ProfileEmitter { name, cie: None }) if name == "Warm White"
        ));
        assert!(matches!(
            ipc::parse_command(r#"{"v":1,"cmd":"profile.emitter","name":"W","cie":[0.3,0.3]}"#),
            Ok(ipc::Command::ProfileEmitter { cie: Some(_), .. })
        ));
        assert!(ipc::parse_command(r#"{"v":1,"cmd":"profile.emitter"}"#).is_err());
        assert!(
            ipc::parse_command(r#"{"v":1,"cmd":"profile.emitter","name":"W","cie":[0.3]}"#)
                .is_err(),
            "both or neither"
        );
        let reply = |name: &str, cie: Option<[f32; 2]>| -> serde_json::Value {
            serde_json::from_str(&ipc::profile_emitter(name, cie)).unwrap()
        };
        let ww = reply("warm white", None);
        assert_eq!(ww["type"], "profile.emitter");
        assert_eq!(ww["name"], "warm white");
        assert_eq!(ww["cie"], serde_json::Value::Null);
        let d = ww["default_cie"].as_array().expect("LIB-37 default");
        assert!((d[0].as_f64().unwrap() - 0.4366).abs() < 1e-4);
        assert!((d[1].as_f64().unwrap() - 0.4042).abs() < 1e-4);
        assert_eq!(ww["status"], "no_colour");
        let uv = reply("UV", None);
        assert_eq!(uv["default_cie"], serde_json::Value::Null);
        assert_eq!(reply("White", Some([0.3127, 0.329]))["status"], "auto");
        assert_eq!(
            reply("Deep Violet", Some([0.17, 0.005]))["status"],
            "outside_gamut"
        );
    }

    // ---- VS2-49: IPC-47 ----------------------------------------------------------------

    /// Two LEE rows (tungsten x, y), enough for the wire; the shipped table waits for VS2-50.
    const GELS: &str = r#"[
      { "number": 201, "name": "Full C.T. Blue", "x": 0.330, "y": 0.339 },
      { "number": 106, "name": "Primary Red", "x": 0.693, "y": 0.305 }
    ]"#;

    fn gel_engine() -> Engine {
        let mut e = auto_engine(AUTO_RGBW);
        e.set_gels(cmdmx_core::gel::GelTable::from_json(GELS).unwrap());
        e
    }

    fn gel(range: &str, number: &str) -> String {
        format!(r#"{{"v":1,"cmd":"programmer.gel","range":"{range}","number":{number}}}"#)
    }

    #[test]
    fn ipc_47_programmer_gel_sets_the_colour_and_the_reading() {
        let mut e = gel_engine();
        let mut h = History::default();
        assert!(matches!(
            ipc::parse_command(&gel("Lee", "201")),
            Ok(ipc::Command::Gel { number: 201 })
        ));
        // No targets: an engine refusal (warning), not a parse error.
        assert!(undo_run(&mut e, &mut h, &gel("Lee", "201")).is_err());
        undo_run(&mut e, &mut h, SELECT_1).unwrap();
        undo_run(&mut e, &mut h, &gel("Lee", "106")).unwrap();
        let c = &view(&e)["colour"];
        assert!((c["r"].as_f64().unwrap() - 1.0).abs() < 0.01, "{c}");
        assert!((c["g"].as_f64().unwrap() - 0.029).abs() < 0.01, "{c}");
        assert_eq!(
            c["gel"],
            serde_json::json!({"range": "Lee", "number": 106, "name": "Primary Red"})
        );
        // A number not in the table: PRG-68's warning, nothing changes.
        let err = undo_run(&mut e, &mut h, &gel("Lee", "999")).unwrap_err();
        assert_eq!(err.to_string(), "LEE 999 is not in the gel table");
        assert_eq!(view(&e)["colour"]["gel"]["number"], 106);
        // After one Hue step it reads none (PRG-69): `gel` is null, not absent.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.colour","hue":0.5,"saturation":1.0}"#,
        )
        .unwrap();
        assert_eq!(view(&e)["colour"]["gel"], serde_json::Value::Null);
    }

    #[test]
    fn ipc_47_programmer_gel_refuses_other_ranges_and_bad_numbers() {
        for bad in [
            gel("Rosco", "201"),
            gel("lee", "201"),
            gel("Lee", "-1"),
            gel("Lee", "20.5"),
            gel("Lee", r#""201""#),
            r#"{"v":1,"cmd":"programmer.gel","number":201}"#.to_string(),
            r#"{"v":1,"cmd":"programmer.gel","range":"Lee"}"#.to_string(),
        ] {
            assert!(ipc::parse_command(&bad).is_err(), "{bad}");
        }
        assert!(ipc::parse_command(&gel("Lee", "0")).is_ok());
    }

    #[test]
    fn ipc_47_library_gels_answers_the_table_sorted_with_its_colours() {
        assert!(matches!(
            ipc::parse_command(r#"{"v":1,"cmd":"library.gels","range":"Lee"}"#),
            Ok(ipc::Command::LibraryGels)
        ));
        assert!(ipc::parse_command(r#"{"v":1,"cmd":"library.gels","range":"Gam"}"#).is_err());
        assert!(ipc::parse_command(r#"{"v":1,"cmd":"library.gels"}"#).is_err());
        let table = cmdmx_core::gel::GelTable::from_json(GELS).unwrap();
        let v: serde_json::Value = serde_json::from_str(&ipc::library_gels(&table)).unwrap();
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "library.gels");
        assert_eq!(v["range"], "Lee");
        let gels = v["gels"].as_array().unwrap();
        let numbers: Vec<u64> = gels.iter().map(|g| g["number"].as_u64().unwrap()).collect();
        assert_eq!(numbers, [106, 201], "sorted by number");
        let full_ctb = &gels[1];
        assert_eq!(full_ctb["name"], "Full C.T. Blue");
        // PRG-67: LEE 201 → (1.0, 0.920, 0.837), as the colour object carries it.
        for (k, want) in [("r", 1.0), ("g", 0.920), ("b", 0.837)] {
            let got = full_ctb[k].as_f64().unwrap();
            assert!((got - want).abs() < 0.005, "{k}: {got}");
        }
        // The shipped table is empty until VS2-50; the reply is still well formed.
        let empty: serde_json::Value =
            serde_json::from_str(&ipc::library_gels(&cmdmx_core::gel::GelTable::default()))
                .unwrap();
        assert_eq!(empty["gels"], serde_json::json!([]));
    }

    #[test]
    fn ipc_47_lee_token_on_the_command_line() {
        let mut e = gel_engine();
        let mut h = History::default();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.command","tokens":["1","Lee","201","Enter"]}"#,
        )
        .unwrap();
        assert_eq!(view(&e)["colour"]["gel"]["number"], 201);
    }

    // ---- FXB-04: effects over IPC (FX-33, FX-34) ----------------------------------------

    const WASHES: &str = r#"{"v":1,"cmd":"programmer.select_group","group":2}"#;

    #[test]
    fn fx_60_size_master_commands_reach_the_engine() {
        use cmdmx_core::effect::SizeSource;
        use cmdmx_core::playback::{Kind, Master};
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        send(
            &mut e,
            r#"{"v":1,"cmd":"master.record","page":3,"slot":7,"kind":"Size"}"#,
        )
        .unwrap();
        let id = at(&e, 3, 7);
        assert_eq!(e.playback(id).unwrap().kind, Kind::SizeMaster);
        send(
            &mut e,
            &format!(
                r#"{{"v":1,"cmd":"playback.options","id":{id},"master":{{"size_scale":200}}}}"#
            ),
        )
        .unwrap();
        let Some(Master::Size(m)) = e.playback(id).unwrap().master.clone() else {
            panic!("not a size master")
        };
        assert_eq!((m.number, m.size_scale), (1, 200));
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"size_source","value":{"Size":1}}"#,
        )
        .unwrap();
        assert_eq!(e.effects()[0].params.size_source, SizeSource::Size(1));
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"size_source","value":{"Size":5}}"#,
        )
        .is_err());
    }

    #[test]
    fn fx_33_engine_state_carries_the_programmer_effects() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        assert_eq!(view(&e)["effects"], serde_json::json!([]));
        assert_eq!(view(&e)["effect_wheels"], false);
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Dimmer chase"}"#,
        )
        .unwrap();
        let fx = &view(&e)["effects"];
        assert_eq!(fx.as_array().map(Vec::len), Some(1), "{fx}");
        let entry = &fx[0];
        assert!(entry["id"].as_u64().is_some());
        assert_eq!(entry["look"], "Dimmer chase");
        assert_eq!(entry["shape"], serde_json::json!({"Wave": "Square"}));
        assert_eq!(entry["attributes"], serde_json::json!(["Dimmer"]));
        assert_eq!(entry["members"], serde_json::json!([101, 102, 103, 104]));
        assert_eq!(
            entry["positions"],
            serde_json::json!([0.0, 0.25, 0.5, 0.75]),
            "k/N per member (FX-07)"
        );
        assert_eq!(entry["params"]["size"], 1.0);
        assert_eq!(entry["params"]["bpm"], 120.0);
        assert_eq!(entry["params"]["spread"], 360.0);
        assert_eq!(entry["palette"], serde_json::Value::Null);
        assert_eq!(entry["current"], true);
        assert!(entry.get("theta").is_none() && entry.get("clock").is_none());

        // A second entry: only the current one says so.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        let fx = &view(&e)["effects"];
        assert_eq!(fx.as_array().map(Vec::len), Some(2));
        assert_eq!(
            (fx[0]["current"].clone(), fx[1]["current"].clone()),
            (false.into(), true.into())
        );
        assert_eq!(fx[1]["attributes"], serde_json::json!(["Pan", "Tilt"]));
        assert_eq!(fx[1]["members"], serde_json::json!([101, 102, 103, 104]));
    }

    #[test]
    fn fx_33_a_delta_follows_every_change_and_the_clock_is_never_sent() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        let show = shows::ShowState {
            name: "Kerk".into(),
            saved_at: None,
            autosave_ok: true,
        };
        let mut published = ipc::Published::new(&e, &[], &show);
        e.tick(0.0);
        let _ = published.diff(&e, &[], &show);
        // Running effects change no state the app is sent: no delta from ticks alone.
        for n in 1..=40 {
            e.tick(f64::from(n) * 0.025);
            assert!(published.diff(&e, &[], &show).is_empty(), "tick {n}");
        }
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"size","value":0.4}"#,
        )
        .unwrap();
        let out = published.diff(&e, &[], &show);
        let delta: Vec<serde_json::Value> = out
            .iter()
            .map(|m| serde_json::from_str(m).unwrap())
            .filter(|m: &serde_json::Value| m["type"] == "programmer")
            .collect();
        assert_eq!(delta.len(), 1, "{out:?}");
        let size = delta[0]["effects"][0]["params"]["size"].as_f64().unwrap();
        assert!((size - 0.4).abs() < 1e-6, "{size}");
    }

    #[test]
    fn fx_33_wheels_show_the_effect_wheels_of_the_current_entry() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.wheels","on":true}"#).unwrap();
        assert_eq!(view(&e)["effect_wheels"], true);
        let names: Vec<String> = view(&e)["wheels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["attribute"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "Size",
                "Speed",
                "Spread",
                "Phase",
                "Beats",
                "Wings",
                "Size →",
                "Speed →"
            ]
        );
        // Each wheel's value is its parameter as a fraction of the FX-06 range.
        let value = |e: &Engine, name: &str| wheel(e, name)["value"].as_f64().unwrap();
        assert!((value(&e, "Size") - 0.2).abs() < 1e-6);
        assert!((value(&e, "Speed") - 20.0 / 600.0).abs() < 1e-6);
        assert!((value(&e, "Spread") - 0.0).abs() < 1e-6);
        assert!(
            (value(&e, "Beats") - 2.0 / 6.0).abs() < 1e-6,
            "beats 1 is the third of seven"
        );
        assert_eq!(wheel(&e, "Size")["touched"], true);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.wheel","attribute":"Size","steps":10}"#,
        )
        .unwrap();
        assert!((value(&e, "Size") - 0.3).abs() < 1e-5);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.wheels","on":false}"#,
        )
        .unwrap();
        assert_eq!(view(&e)["effect_wheels"], false);
        assert!(view(&e)["wheels"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["attribute"] != "Size"));
    }

    #[test]
    fn fx_34_effect_commands_reach_the_engine() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        // The three apply forms.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"},"attribute":"Zoom"}"#,
        )
        .unwrap();
        assert_eq!(e.effects().len(), 2);
        let circle = e.effects()[0].id;
        let zoom = e.effects()[1].id;
        assert_eq!(e.current_effect(), Some(zoom));
        // set, with every value type.
        for (param, value) in [
            ("size", "0.25"),
            ("bpm", "90"),
            ("beats", "2"),
            ("spread", "180"),
            ("direction", r#""Bounce""#),
            ("mode", r#""Absolute""#),
            ("speed_source", r#"{"Bpm":1}"#),
            ("wings", "2"),
        ] {
            let json = format!(r#"{{"v":1,"cmd":"effect.set","param":"{param}","value":{value}}}"#);
            undo_run(&mut e, &mut h, &json).unwrap_or_else(|err| panic!("{json}: {err}"));
        }
        let p = e.effects()[1].params;
        assert_eq!(
            (p.size, p.bpm, p.beats, p.spread, p.wings),
            (0.25, 90.0, cmdmx_core::effect::Beats::Count(2.0), 180.0, 2)
        );
        assert_eq!(p.direction, cmdmx_core::effect::Direction::Bounce);
        assert_eq!(p.speed_source, cmdmx_core::effect::SpeedSource::Bpm(1));
        // select, restart, tap, stop.
        undo_run(
            &mut e,
            &mut h,
            &format!(r#"{{"v":1,"cmd":"effect.select","entry":{circle}}}"#),
        )
        .unwrap();
        assert_eq!(e.current_effect(), Some(circle));
        e.tick(0.0);
        e.tick(1.0);
        assert!(e.effect_theta(circle).unwrap() > 0.0);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.restart"}"#).unwrap();
        assert_eq!(e.effect_theta(circle), Some(0.0));
        for t in [10.0, 10.5, 11.0] {
            let tap = ipc::parse_command(r#"{"v":1,"cmd":"effect.tap"}"#).unwrap();
            run(&mut e, &mut h, ipc::stamp(tap, t), t).unwrap();
        }
        assert!(
            (e.effects()[0].params.bpm - 120.0).abs() < 0.05,
            "taps 0.5 s apart"
        );
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.stop","group":"B"}"#).unwrap();
        assert_eq!(e.effects().len(), 1, "only the Zoom (B) entry stops");
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.stop"}"#).unwrap();
        assert!(e.effects().is_empty());
    }

    #[test]
    fn fx_34_refusals_are_errors_that_change_nothing() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        // Nothing selected, no current entry, unknown look, out of range.
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#
        )
        .is_err());
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"size","value":0.5}"#
        )
        .is_err());
        assert!(undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.select","entry":7}"#).is_err());
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":201}"#,
        )
        .unwrap();
        assert!(
            undo_run(
                &mut e,
                &mut h,
                r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#
            )
            .is_err(),
            "a par has no Pan/Tilt"
        );
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Nope"}"#
        )
        .is_err());
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","palette":99}"#
        )
        .is_err());
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Breathe"}"#,
        )
        .unwrap();
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"size","value":1.5}"#
        )
        .is_err());
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"beats","value":3}"#
        )
        .is_err());
        assert_eq!(e.effects()[0].params.size, 0.5);
        assert!(h.len() >= 2);
    }

    #[test]
    fn fx_34_bad_effect_commands_do_not_parse() {
        for bad in [
            r#"{"v":1,"cmd":"effect.apply"}"#,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle","palette":1}"#,
            r#"{"v":1,"cmd":"effect.apply","shape":"Sine"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"colour","value":1}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size","value":"big"}"#,
            r#"{"v":1,"cmd":"effect.select"}"#,
            r#"{"v":1,"cmd":"effect.stop","group":"Q"}"#,
            r#"{"v":1,"cmd":"effect.wheels"}"#,
        ] {
            assert!(ipc::parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fx_34_effect_set_coalesces_per_parameter_and_undo_takes_the_run_back() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Effect Circle"));
        let n = h.len();
        let set = |v: f32| format!(r#"{{"v":1,"cmd":"effect.set","param":"size","value":{v}}}"#);
        undo_run(&mut e, &mut h, &set(0.3)).unwrap();
        undo_run(&mut e, &mut h, &set(0.4)).unwrap();
        assert_eq!((h.len(), h.undo_label()), (n + 1, Some("Effect size")));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert!(
            (e.effects()[0].params.size - 0.2).abs() < 1e-6,
            "back to the look's size"
        );
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert!(e.effects().is_empty(), "the apply is one step");
        // Tap and the wheels switch are live: never in the history.
        let n = h.len();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.wheels","on":true}"#).unwrap();
        assert_eq!(h.len(), n);
    }

    // ---- FXL-01: a round in seconds, and the Speed wheel at rest (FX-101, FX-104) ----------

    #[test]
    fn fx_104_a_round_set_over_ipc_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        let circle = r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#;
        undo_run(&mut e, &mut h, circle).unwrap();
        let round = |e: &Engine| view(e)["effects"][0]["round_s"].clone();
        assert_eq!(round(&e), serde_json::json!(3.0), "20 BPM");
        let n = h.len();
        let set = |v: f64| format!(r#"{{"v":1,"cmd":"effect.set","param":"round_s","value":{v}}}"#);
        undo_run(&mut e, &mut h, &set(10.0)).unwrap();
        undo_run(&mut e, &mut h, &set(20.0)).unwrap();
        assert_eq!(round(&e), serde_json::json!(20.0));
        assert_eq!((h.len(), h.undo_label()), (n + 1, Some("Effect round_s")));
        assert!(undo_run(&mut e, &mut h, &set(0.01)).is_err());
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(round(&e), serde_json::json!(3.0));
        undo_run(&mut e, &mut h, &set(0.0)).unwrap();
        assert_eq!(round(&e), serde_json::Value::Null, "stopped");
    }

    // ---- DIP-02: Adds light or Dips light (FX-111) -----------------------------------------

    #[test]
    fn fx_111_the_switch_over_ipc_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        for json in [
            WASHES,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"}}"#,
            r#"{"v":1,"cmd":"effect.set","param":"mode","value":"Relative"}"#,
        ] {
            undo_run(&mut e, &mut h, json).unwrap();
        }
        let light = |e: &Engine| view(e)["effects"][0]["light"].clone();
        assert_eq!(light(&e), serde_json::json!("Other"));
        let n = h.len();
        let set =
            |v: &str| format!(r#"{{"v":1,"cmd":"effect.set","param":"light","value":"{v}"}}"#);
        undo_run(&mut e, &mut h, &set("Dips")).unwrap();
        assert_eq!(light(&e), serde_json::json!("Dips"));
        assert_eq!((h.len(), h.undo_label()), (n + 1, Some("Effect light")));
        for bad in ["Other", "Dim"] {
            assert!((ipc::parse_command(&set(bad)).map_err(drop))
                .and_then(|c| run(&mut e, &mut h, c, 0.0).map_err(drop))
                .is_err());
        }
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        let entry = view(&e)["effects"][0].clone();
        assert_eq!(entry["light"], serde_json::json!("Other"));
        assert_eq!(entry["params"]["mode"], serde_json::json!("Relative"));
        assert_eq!(entry["blend"], serde_json::json!("Over"));
        // A circle cannot dip.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        let entries = view(&e)["effects"].clone();
        assert!(entries.as_array().unwrap().last().unwrap()["light"].is_null());
        assert!(undo_run(&mut e, &mut h, &set("Dips")).is_err());
    }

    #[test]
    fn fx_101_a_resting_speed_wheel_says_so_and_leaves_no_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        for json in [
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
            r#"{"v":1,"cmd":"effect.wheels","on":true}"#,
        ] {
            undo_run(&mut e, &mut h, json).unwrap();
        }
        assert!(wheel(&e, "Speed").get("follows").is_none());
        // On a page the demo leaves empty.
        e.record_master(9, 1, cmdmx_core::playback::MasterKind::Bpm, 1)
            .unwrap();
        let follow = r#"{"v":1,"cmd":"effect.set","param":"speed_source","value":{"Bpm":1}}"#;
        undo_run(&mut e, &mut h, follow).unwrap();
        assert_eq!(wheel(&e, "Speed")["follows"], 1);
        assert!(wheel(&e, "Size").get("follows").is_none());
        let n = h.len();
        let turn = r#"{"v":1,"cmd":"programmer.wheel","attribute":"Speed","steps":4}"#;
        undo_run(&mut e, &mut h, turn).unwrap();
        assert_eq!(h.len(), n, "nothing to undo");
        assert_eq!(e.effects()[0].params.bpm, 20.0);
    }

    // ---- FXB-05: what the Shapes workspace reads (FX-33 amended, FX-37, 38, 42) ----------

    const PARS: &str = r#"{"v":1,"cmd":"programmer.select_group","group":3}"#;

    fn looks(e: &Engine) -> Vec<u64> {
        view(e)["runnable_looks"]
            .as_array()
            .unwrap_or_else(|| panic!("no runnable_looks: {}", view(e)))
            .iter()
            .map(|l| l.as_u64().unwrap())
            .collect()
    }

    #[test]
    fn fx_37_runnable_looks_follow_the_targets() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        assert!(looks(&e).is_empty(), "no targets, nothing runs");
        undo_run(&mut e, &mut h, WASHES).unwrap();
        // Catalogue ids (FX-32): 1 Dimmer chase, 6 Circle, 10 Rainbow, 14 Zoom pulse.
        let washes = looks(&e);
        for id in [1, 6, 10, 14] {
            assert!(washes.contains(&id), "washes run look {id}: {washes:?}");
        }
        assert!(washes.windows(2).all(|w| w[0] < w[1]), "in catalogue order");
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(&mut e, &mut h, PARS).unwrap();
        let pars = looks(&e);
        assert!(pars.contains(&10), "pars have Colour: {pars:?}");
        assert!(
            !pars.contains(&6) && !pars.contains(&14),
            "no Pan/Tilt, no Zoom: {pars:?}"
        );
    }

    #[test]
    fn fx_38_colour_mix_entries_carry_their_colours() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, PARS).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Colour chase"}"#,
        )
        .unwrap();
        let colours = &view(&e)["effects"][0]["colours"];
        let list = colours.as_array().unwrap_or_else(|| panic!("{colours}"));
        assert_eq!(list.len(), 2, "base and its complement (FX-30)");
        assert!(list
            .iter()
            .all(|c| c["r"].is_number() && c["g"].is_number() && c["b"].is_number()));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.set","param":"colours","value":[{"r":1,"g":0,"b":0},{"r":0,"g":0,"b":1},{"r":0,"g":1,"b":0}]}"#,
        )
        .unwrap();
        assert_eq!(
            view(&e)["effects"][0]["colours"].as_array().map(Vec::len),
            Some(3)
        );
        // Other shapes carry an empty list.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Dimmer chase"}"#,
        )
        .unwrap();
        assert_eq!(view(&e)["effects"][1]["colours"], serde_json::json!([]));
    }

    #[test]
    fn fx_42_hue_shift_on_a_white_base_says_so() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, PARS).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Colour":"HueShift"}}"#,
        )
        .unwrap();
        assert_eq!(
            view(&e)["effects"][0]["white_base"],
            true,
            "open white base"
        );
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.colour","hue":0.66,"saturation":1.0}"#,
        )
        .unwrap();
        assert_eq!(
            view(&e)["effects"][0]["white_base"],
            false,
            "a blue base shifts"
        );
        // Only Hue shift asks.
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Rainbow"}"#,
        )
        .unwrap();
        let fx = view(&e)["effects"].clone();
        let rainbow = fx
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["look"] == "Rainbow")
            .cloned()
            .unwrap();
        assert_eq!(rainbow["white_base"], false);
    }

    #[test]
    fn fx_42_a_colour_effect_on_a_dark_base_says_so() {
        let dark = |e: &Engine, look: &str| {
            view(e)["effects"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["look"] == look)
                .unwrap_or_else(|| panic!("no {look}: {}", view(e)))["dark"]
                .clone()
        };
        let set_dimmer = r#"{"v":1,"cmd":"programmer.set","attribute":"Dimmer","value":1}"#;
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, PARS).unwrap();
        let rainbow = r#"{"v":1,"cmd":"effect.apply","look":"Rainbow"}"#;
        undo_run(&mut e, &mut h, rainbow).unwrap();
        assert_eq!(dark(&e, "Rainbow"), true, "pars at 0 after Clear");
        undo_run(&mut e, &mut h, set_dimmer).unwrap();
        assert_eq!(dark(&e, "Rainbow"), false, "@100 lights it");
        // An intensity effect is the intensity: never dark.
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(&mut e, &mut h, PARS).unwrap();
        let chase = r#"{"v":1,"cmd":"effect.apply","look":"Dimmer chase"}"#;
        undo_run(&mut e, &mut h, chase).unwrap();
        assert_eq!(dark(&e, "Dimmer chase"), false);
        // A virtual dimmer counts as the intensity (RGB+Lime par 211).
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.select","fixture":211}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, rainbow).unwrap();
        assert_eq!(dark(&e, "Rainbow"), true, "virtual dimmer at 0");
        undo_run(&mut e, &mut h, set_dimmer).unwrap();
        assert_eq!(dark(&e, "Rainbow"), false, "virtual dimmer at 100");
    }

    #[test]
    fn fx_17_an_attribute_group_pick_switches_the_effect_wheels_off() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        undo_run(&mut e, &mut h, PARS).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Dimmer chase"}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.wheels","on":true}"#).unwrap();
        assert_eq!(view(&e)["effect_wheels"], true);
        assert_eq!(wheel(&e, "Size")["attribute"], "Size");
        undo_run(&mut e, &mut h, GROUP_C).unwrap();
        assert_eq!(view(&e)["effect_wheels"], false, "C takes the wheels back");
        assert_eq!(view(&e)["active_group"], "C");
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"effect.wheels","on":true}"#).unwrap();
        assert_eq!(view(&e)["effect_wheels"], true, "and FX brings them back");
    }

    #[test]
    fn fx_39_effect_palettes_show_their_entries_in_the_pool() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let show = shows::ShowState {
            name: "Kerk".into(),
            saved_at: None,
            autosave_ok: true,
        };
        let palettes = |e: &Engine| -> serde_json::Value {
            let s = ipc::snapshot(
                e,
                &[],
                &show,
                &ipc::UndoInfo::default(),
                &serde_json::Value::Null,
                &[],
                false,
                &serde_json::Value::Null,
                false,
            );
            serde_json::from_str::<serde_json::Value>(&s).unwrap()["palettes"].clone()
        };
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.colour","hue":0.0,"saturation":1.0}"#,
        )
        .unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.record","window":"Colours","handle":1}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        undo_run(&mut e, &mut h, WASHES).unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#,
        )
        .unwrap();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.record","window":"Positions","handle":1}"#,
        )
        .unwrap();
        let list = palettes(&e);
        let by_window = |w: &str| {
            list.as_array()
                .unwrap()
                .iter()
                .find(|p| p["window"] == w)
                .cloned()
                .unwrap_or_else(|| panic!("{list}"))
        };
        assert!(
            by_window("Colours").get("effects").is_none(),
            "no entries, no key"
        );
        assert_eq!(
            by_window("Positions")["effects"],
            serde_json::json!([{"look": "Circle", "shape": {"Path": "Circle"}}])
        );
    }

    // ---- SEL-04: IPC-48 ----------------------------------------------------------------

    #[test]
    fn ipc_48_order_and_grid_run_as_selection_edits() {
        use cmdmx_core::programmer::{Grid, Item};
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        for n in 1..=4 {
            json_run(
                &mut e,
                &mut h,
                &format!(r#"{{"v":1,"cmd":"programmer.select","fixture":{n}}}"#),
            )
            .unwrap();
        }
        for (json, kind) in [
            (
                r#"{"v":1,"cmd":"programmer.order","op":"Reverse"}"#,
                "order",
            ),
            (r#"{"v":1,"cmd":"programmer.grid","wings":2}"#, "grid"),
            (
                r#"{"v":1,"cmd":"programmer.grid","shortcut":"OddEven"}"#,
                "shortcut",
            ),
            (
                r#"{"v":1,"cmd":"cue.order","list":1,"cue":1,"order":{"1":0}}"#,
                "cue",
            ),
        ] {
            assert!(
                matches!(class(&ipc::parse_command(json).unwrap()), Class::Edit),
                "{kind} is an edit step"
            );
        }
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.order","op":"Reverse"}"#,
        )
        .unwrap();
        let fixtures =
            |e: &Engine| -> Vec<u32> { e.programmer().items().iter().map(|i| i.fixture).collect() };
        assert_eq!(fixtures(&e), [4, 3, 2, 1]);

        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"OutsideIn"}"#,
        )
        .unwrap();
        assert_eq!(
            e.programmer().grid(),
            Some(Grid {
                wings: 2,
                ..Grid::default()
            })
        );
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.grid","groups":3}"#,
        )
        .unwrap();
        assert_eq!(e.programmer().positions(), [0, 1, 2, 0]);
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.grid"}"#).unwrap();
        assert_eq!(e.programmer().grid(), None, "{{}} turns the grid off");

        // Refusals change nothing.
        for refused in [
            r#"{"v":1,"cmd":"programmer.grid","wings":9}"#,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"NIn","n":6,"m":2}"#,
        ] {
            assert!(json_run(&mut e, &mut h, refused).is_err(), "{refused}");
            assert_eq!(e.programmer().grid(), None, "{refused}");
        }
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"programmer.clear"}"#).unwrap();
        e.select_item(Item::fixture(1)).unwrap();
        assert!(json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"programmer.order","op":"Sort"}"#
        )
        .is_err());
    }

    /// A three-cue list on 3.1 (Q1, Q2, Q3) and an empty history; its id.
    fn three_cues() -> (Engine, History, u32) {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        json_run(&mut e, &mut h, SELECT_101).unwrap();
        for record in [
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1}"#,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
            r#"{"v":1,"cmd":"playback.record","page":3,"slot":1,"mode":"Append"}"#,
        ] {
            json_run(&mut e, &mut h, record).unwrap();
        }
        let id = (e.playbacks())
            .find(|p| p.page == 3 && p.slot == 1)
            .unwrap()
            .id;
        (e, History::default(), id)
    }

    fn fades(e: &Engine, id: u32) -> Vec<(f32, Option<f32>)> {
        (e.playbacks().find(|p| p.id == id).unwrap().cues.iter())
            .map(|c| (c.fade_in, c.fade_out))
            .collect()
    }

    #[test]
    fn ipc_56_every_field_goes_to_every_named_cue_as_one_undo_step() {
        let (mut e, mut h, id) = three_cues();
        let before = e.edit_state();
        json_run(
            &mut e,
            &mut h,
            &format!(
                r#"{{"v":1,"cmd":"cue.times","id":{id},"cues":[1,3],"fade_in":4,"fade_out":6}}"#
            ),
        )
        .unwrap();
        assert_eq!(
            fades(&e, id),
            vec![(4.0, Some(6.0)), (0.0, None), (4.0, Some(6.0))]
        );
        assert_eq!(h.len(), 1, "one undo step");
        assert_eq!(h.undo_label(), Some("Edit 2 cues"));

        // null sets As In on every named cue (IPC-55).
        json_run(
            &mut e,
            &mut h,
            &format!(r#"{{"v":1,"cmd":"cue.times","id":{id},"cues":[1,3],"fade_out":null}}"#),
        )
        .unwrap();
        assert_eq!(fades(&e, id), vec![(4.0, None), (0.0, None), (4.0, None)]);

        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
    }

    #[test]
    fn ipc_56_one_unknown_cue_or_bad_value_refuses_it_all() {
        let (mut e, mut h, id) = three_cues();
        let before = e.edit_state();
        for refused in [
            // The unknown cue comes last: the cues before it must not have changed.
            format!(r#"{{"v":1,"cmd":"cue.times","id":{id},"cues":[1,2,9],"fade_in":4}}"#),
            format!(r#"{{"v":1,"cmd":"cue.times","id":{id},"cues":[1,2],"fade_in":601}}"#),
            format!(
                r#"{{"v":1,"cmd":"cue.times","id":{id},"cues":[1,2],"fade_in":4,"overlap":101}}"#
            ),
            r#"{"v":1,"cmd":"cue.times","id":99,"cues":[1],"fade_in":4}"#.to_string(),
        ] {
            assert!(json_run(&mut e, &mut h, &refused).is_err(), "{refused}");
            assert_eq!(e.edit_state(), before, "{refused}");
        }
        assert!(h.is_empty(), "a refused command adds no step");
    }

    #[test]
    fn ipc_48_cue_order_is_an_undoable_edit() {
        use cmdmx_core::programmer::Item;
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let order = |e: &Engine| {
            (e.playbacks().find(|p| p.id == 1).unwrap().cues)
                .first()
                .unwrap()
                .order
                .clone()
        };
        let cue = e.playbacks().find(|p| p.id == 1).unwrap().cues[0].number;
        assert_eq!(cue.as_f64(), 1.0);
        let before = order(&e);
        let n = h.len();
        json_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":1,"order":{"1":3}}"#,
        )
        .unwrap();
        assert_eq!(h.len(), n + 1, "an edit step");
        assert!(order(&e).contains_key(&Item::fixture(1)));
        assert_ne!(order(&e), before);
        json_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(order(&e), before);

        // An item not in the cue or a negative position is refused and changes nothing.
        for refused in [
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":1,"order":{"5":0}}"#,
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":1,"order":{"1":-1}}"#,
            r#"{"v":1,"cmd":"cue.order","list":99,"cue":1,"order":{"1":0}}"#,
        ] {
            assert!(json_run(&mut e, &mut h, refused).is_err(), "{refused}");
            assert_eq!(order(&e), before, "{refused}");
        }
    }

    #[test]
    fn out_40_a_tick_within_one_tick_of_its_deadline_keeps_the_grid() {
        let deadline = Instant::now();
        // On time, a little late and exactly one TICK late: the old deadline + TICK.
        for now in [deadline, deadline + TICK / 2, deadline + TICK] {
            assert_eq!(next_deadline(deadline, now, TICK), deadline + TICK);
        }
    }

    #[test]
    fn out_40_a_tick_more_than_one_tick_late_does_not_catch_up() {
        let deadline = Instant::now();
        let just_too_late = deadline + TICK + Duration::from_millis(1);
        assert_eq!(
            next_deadline(deadline, just_too_late, TICK),
            just_too_late + TICK
        );
        let stalled = deadline + Duration::from_secs(3);
        assert_eq!(next_deadline(deadline, stalled, TICK), stalled + TICK);
    }

    #[test]
    fn out_40_a_wake_before_the_deadline_is_not_late() {
        let now = Instant::now();
        let deadline = now + TICK;
        assert_eq!(next_deadline(deadline, now, TICK), deadline + TICK);
    }

    // ---- IDEA-35 batch D: working on many at once (MUL-01: PBK-50, 51, IPC-61) -------------

    /// PBK-50, IPC-61: a list form is one undo step, labelled with the range; the single form
    /// keeps its label.
    #[test]
    fn ipc_61_playback_lists_are_one_undo_step_with_a_range_label() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.copy","ids":[1,2,4],"to":{"page":3,"slot":1}}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Copy 3 playbacks to 3.1"));
        assert_eq!(e.playbacks().count(), 13);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.move","ids":[9,10],"to":{"page":3,"slot":5},"layout":"bunch"}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Move 2 playbacks to 3.5"));
        assert_eq!(e.playback(10).map(|p| (p.page, p.slot)), Some((3, 6)));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.delete","ids":[1,2]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Delete 2 playbacks"));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.copy","id":3,"to":{"page":4,"slot":1}}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Copy playback 3"));
    }

    /// PBK-50, 51: a refused list changes nothing and leaves no undo step; swap works over IPC.
    #[test]
    fn ipc_61_a_refused_list_changes_nothing() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        let err = undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.move","ids":[1,2],"to":{"page":2,"slot":1}}"#,
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "Handle 2.1 is used");
        assert_eq!(e.edit_state(), before);
        assert_eq!(h.len(), 0);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"playback.move","id":1,"to":{"page":2,"slot":1},"swap":true}"#,
        )
        .unwrap();
        assert_eq!(e.playback(1).map(|p| (p.page, p.slot)), Some((2, 1)));
        assert_eq!(e.playback(9).map(|p| (p.page, p.slot)), Some((1, 1)));
        assert_eq!(h.len(), 1);
    }

    // ---- MUL-02: PAL-34, PRG-98, CUE-63 over IPC-61 --------------------------------------------

    /// PRG-98, CUE-63, PAL-34: a list is one undo step with a range label; a refusal leaves none.
    #[test]
    fn ipc_61_group_cue_and_palette_lists_are_one_undo_step() {
        use cmdmx_core::palette::{Cell, Record, Window};
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"group.copy","groups":[1,2,4],"to":10}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Copy 3 groups to 10"));
        assert!(e.group_items(13).is_some());
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"group.move","groups":[10,11],"to":20}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Move 2 groups to 20"));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"group.delete","groups":[20,21]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Delete 2 groups"));
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"group.delete","group":13}"#).unwrap();
        assert_eq!(h.undo_label(), Some("Delete group 13"));
        for _ in 0..4 {
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        }
        assert_eq!(e.edit_state(), before);

        for (handle, fixture) in [(1, 1), (2, 2), (3, 3)] {
            e.select_fixture(fixture).unwrap();
            e.set_programmer_value(fixture, "Dimmer", 0.5).unwrap();
            e.record_palette(&Record {
                mask: Some(vec![AttributeGroup::I]),
                ..Record::at(Cell::new(Window::Colours, handle))
            })
            .unwrap();
            e.clear_selection();
            e.clear();
        }
        let mut h = History::default();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.copy","numbers":[1,2],"to":{"window":"Positions","handle":7}}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Copy 2 palettes to Positions 7"));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.move","numbers":[1,2],"to":{"window":"Beams","handle":1}}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Move 2 palettes to Beams 1"));
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.delete","numbers":[1,2,3]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Delete 3 palettes"));
        let steps = h.len();
        assert!(undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"palette.delete","numbers":[3,99]}"#
        )
        .is_err());
        assert_eq!(h.len(), steps, "a refusal leaves no step");
    }

    /// CUE-63: several cues out in one step, labelled with the count.
    #[test]
    fn cue_63_delete_several_cues_is_one_undo_step() {
        use cmdmx_core::playback::{Cue, CueNumber};
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let mut pb = e.playback(1).unwrap().clone();
        let first = pb.cues[0].clone();
        pb.cues = (1..=5)
            .map(|n| Cue {
                number: CueNumber::new(f64::from(n)).unwrap(),
                ..first.clone()
            })
            .collect();
        e.add_playback(pb);
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.delete","id":1,"cues":[2,3,4]}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Delete 3 cues"));
        assert_eq!(e.playback(1).unwrap().cues.len(), 2);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.delete","id":1,"cue":2}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Delete cue"));
    }

    /// CUE-69: a block of cues moves or copies in one undo step; a block in the way leaves none.
    #[test]
    fn cue_69_move_and_copy_a_block_is_one_undo_step() {
        use cmdmx_core::playback::{Cue, CueNumber};
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let mut pb = e.playback(1).unwrap().clone();
        let first = pb.cues[0].clone();
        pb.cues = (1..=5)
            .map(|n| Cue {
                number: CueNumber::new(f64::from(n)).unwrap(),
                ..first.clone()
            })
            .collect();
        e.add_playback(pb);
        let numbers = |e: &Engine| -> Vec<f64> {
            (e.playback(1).unwrap().cues.iter())
                .map(|c| c.number.as_f64())
                .collect()
        };
        let before = e.edit_state();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.move","id":1,"cues":[2,3,4],"to":"end"}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Move 3 cues"));
        assert_eq!(numbers(&e), [1.0, 5.0, 6.0, 7.0, 8.0]);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.edit_state(), before);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.copy","id":1,"cues":[1,2],"to":10}"#,
        )
        .unwrap();
        assert_eq!(h.undo_label(), Some("Copy 2 cues"));
        assert_eq!(numbers(&e), [1.0, 2.0, 3.0, 4.0, 5.0, 10.0, 11.0]);
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        let steps = h.len();
        let refused = undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.move","id":1,"cues":[1,2],"to":4}"#,
        );
        assert!(refused.is_err(), "Q5 is in the way");
        let refused = undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.copy","id":1,"cues":[1],"to":"end","target":999}"#,
        );
        assert!(refused.is_err(), "an unknown target");
        assert_eq!(h.len(), steps, "a refusal leaves no step");
        assert_eq!(e.edit_state(), before);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"cue.copy","id":1,"cue":2,"to":7}"#,
        )
        .unwrap();
        assert_eq!(
            numbers(&e),
            [1.0, 2.0, 3.0, 4.0, 5.0, 7.0],
            "CUE-08's one-cue copy stays"
        );
    }

    // ---- IPC-71 The plan's commands (PLN-03..05) -----------------------------------------

    #[test]
    fn ipc_71_plan_commands_have_their_undo_labels() {
        let label_of = |json: &str| label(&ipc::parse_command(json).unwrap()).0;
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"patch.place","ids":[201],"x":1}"#),
            "Place 201"
        );
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"patch.place","ids":[201,202,203,204],"z":4}"#),
            "Place 4 fixtures"
        );
        assert_eq!(
            label_of(
                r#"{"v":1,"cmd":"patch.place_each","places":[{"id":201,"x":1,"y":2},{"id":202,"x":2,"y":2}]}"#
            ),
            "Place 2 fixtures"
        );
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"patch.unplace","ids":[201]}"#),
            "Unplace 201"
        );
        assert_eq!(
            label_of(
                r#"{"v":1,"cmd":"patch.arrange","ids":[201,202,203,204],"shape":"circle","radius":2}"#
            ),
            "Arrange 4 fixtures"
        );
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"patch.align","ids":[201,202,203],"edge":"left"}"#),
            "Align 3 fixtures"
        );
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"patch.distribute","ids":[201,202,203],"axis":"x"}"#),
            "Distribute 3 fixtures"
        );
        assert_eq!(
            label_of(r#"{"v":1,"cmd":"settings.plan","plan_grid":1}"#),
            "Plan grid"
        );
    }

    #[test]
    fn ipc_71_each_plan_command_is_one_undo_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        for json in [
            r#"{"v":1,"cmd":"patch.arrange","ids":[201,202,203,204],"shape":"circle","radius":2}"#,
            r#"{"v":1,"cmd":"patch.place","ids":[201,202],"z":4}"#,
            r#"{"v":1,"cmd":"patch.place_each","places":[{"id":203,"x":1,"y":2},{"id":204,"x":3,"y":2}]}"#,
            r#"{"v":1,"cmd":"patch.align","ids":[201,202,203,204],"edge":"back"}"#,
            r#"{"v":1,"cmd":"patch.distribute","ids":[201,202,203,204],"axis":"x"}"#,
            r#"{"v":1,"cmd":"patch.unplace","ids":[204]}"#,
            r#"{"v":1,"cmd":"settings.plan","plan_grid":2}"#,
        ] {
            let step = e.edit_state();
            undo_run(&mut e, &mut h, json).unwrap_or_else(|err| panic!("{json}: {err}"));
            assert_ne!(e.edit_state(), step, "{json} changed something");
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
            assert_eq!(e.edit_state(), step, "{json} is one step");
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"redo"}"#).unwrap();
        }
        assert!(e.fixture(201).unwrap().place.is_some());
        assert_eq!(e.settings().plan_grid, 2.0);
        for _ in 0..7 {
            undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        }
        assert_eq!(e.edit_state(), before);
    }

    #[test]
    fn ipc_71_a_refused_plan_command_changes_nothing_and_adds_no_step() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before = e.edit_state();
        for json in [
            // 201–208 from 0 m, 100 m apart, reach 700 m (PLN-04).
            r#"{"v":1,"cmd":"patch.arrange","ids":[201,202,203,204,205,206,207,208],"shape":"line","spacing":100}"#,
            r#"{"v":1,"cmd":"patch.place","ids":[201,202],"y":-501}"#,
            r#"{"v":1,"cmd":"patch.align","ids":[201,202],"edge":"left"}"#,
            r#"{"v":1,"cmd":"settings.plan","plan_grid":0.01}"#,
        ] {
            assert!(undo_run(&mut e, &mut h, json).is_err(), "{json}");
        }
        assert!(h.is_empty());
        assert_eq!(e.edit_state(), before);
    }

    // ---- PAT-52 a uuid per fixture, made by the daemon ------------------------------------

    /// RFC 4122 version 4, lower-case: 8-4-4-4-12 hex, version nibble 4, variant 8..b.
    fn is_v4(u: &str) -> bool {
        let b = u.as_bytes();
        b.len() == 36
            && u.char_indices().all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_digit() || ('a'..='f').contains(&c),
            })
            && b[14] == b'4'
            && matches!(b[19], b'8' | b'9' | b'a' | b'b')
    }

    #[test]
    fn pat_52_uuid_v4_is_lower_case_rfc_4122_version_4_and_random() {
        let a = uuid_v4();
        let b = uuid_v4();
        assert!(is_v4(&a), "{a}");
        assert!(is_v4(&b), "{b}");
        assert_ne!(a, b);
    }

    #[test]
    fn pat_52_the_demo_show_has_a_distinct_uuid_per_fixture() {
        let e = demo_engine().unwrap();
        let uuids: std::collections::BTreeSet<_> =
            e.fixtures().map(|f| f.uuid.clone().unwrap()).collect();
        assert!(uuids.iter().all(|u| is_v4(u)), "{uuids:?}");
        assert_eq!(uuids.len(), e.fixtures().count(), "distinct");
    }

    #[test]
    fn pat_52_patch_add_and_copy_through_the_daemon_give_new_uuids() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let before: Vec<_> = e.fixtures().map(|f| f.id).collect();
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"patch.add","profile":"Demo/Dimmer","mode":"default","count":2,"universe":3,"address":1,"number":900}"#,
        )
        .unwrap();
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"patch.copy","ids":[201]}"#).unwrap();
        let new: Vec<_> = e.fixtures().filter(|f| !before.contains(&f.id)).collect();
        assert_eq!(new.len(), 3, "two added, one copy");
        let original = e.fixture(201).unwrap().uuid.clone().unwrap();
        let mut seen = std::collections::BTreeSet::from([original]);
        for f in new {
            let u = f
                .uuid
                .clone()
                .unwrap_or_else(|| panic!("{} has no uuid", f.id));
            assert!(is_v4(&u), "{u}");
            assert!(seen.insert(u), "a copy gets its own uuid");
        }
    }

    #[test]
    fn pat_52_renumber_keeps_the_uuid_and_undo_of_a_removal_brings_it_back() {
        let mut e = demo_engine().unwrap();
        let mut h = History::default();
        let uuid = e.fixture(201).unwrap().uuid.clone();
        assert!(uuid.is_some());
        let number = e.fixture(201).unwrap().number;
        let renumber = format!(
            r#"{{"v":1,"cmd":"patch.renumber","id":201,"number":{}}}"#,
            number + 5000
        );
        undo_run(&mut e, &mut h, &renumber).unwrap();
        assert_eq!(e.fixture(201).unwrap().uuid, uuid);
        undo_run(
            &mut e,
            &mut h,
            r#"{"v":1,"cmd":"patch.remove","ids":[201]}"#,
        )
        .unwrap();
        assert!(e.fixture(201).is_none());
        undo_run(&mut e, &mut h, r#"{"v":1,"cmd":"undo"}"#).unwrap();
        assert_eq!(e.fixture(201).unwrap().uuid, uuid);
    }
}
