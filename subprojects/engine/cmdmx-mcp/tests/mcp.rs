//! The MCP server (AST-01..03): `specs/modules/assistant.md`. A scripted MCP session over the real
//! binary's stdin and stdout, against a test daemon: a WebSocket server in this test that sends a
//! snapshot and answers commands the way the daemon does (IPC-03..06). AST-10: a scripted scene server
//! that speaks CMDMXVIZ's contract (`visualiser.md` VIS-32..34).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::result_large_err
)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::Message;

/// The daemon's own guard (AST-06) and the builder of the lists (AST-03, AST-10).
#[path = "../../cmdmx-daemon/src/assistant.rs"]
mod guard;
#[allow(dead_code)]
#[path = "../list.rs"]
mod list;

const NOT_RUNNING: &str = "CMDMX is not running: open the app first";
const VIZ_NOT_RUNNING: &str = "CMDMXVIZ is not running: open it from CMDMX";

/// The MCP server, killed when the test ends.
struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Mcp {
    /// A server for the daemon on `port`; its scene port is one nothing listens on, so a CMDMXVIZ
    /// running on this Mac (7321) never answers a test.
    fn start(port: u16) -> Mcp {
        Mcp::start_with_scene(port, free_port())
    }

    fn start_with_scene(port: u16, scene_port: u16) -> Mcp {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cmdmx-mcp"))
            .args([
                "--ipc-port",
                &port.to_string(),
                "--scene-port",
                &scene_port.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        Mcp {
            child,
            stdin,
            lines,
            next_id: 1,
        }
    }

    fn notify(&mut self, method: &str) {
        let msg = json!({"jsonrpc": "2.0", "method": method});
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// One request; the answer with its id. Every line on stdout must be JSON-RPC (stdio transport).
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no answer to {method}"));
            let v: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("not JSON on stdout: {line:?}: {e}"));
            assert_eq!(v["jsonrpc"], "2.0", "{v}");
            if v["id"] == id {
                return v;
            }
        }
    }

    fn initialize(&mut self) -> Value {
        let r = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}
            }),
        );
        self.notify("notifications/initialized");
        r
    }

    /// A tool call: its text and whether it is an error.
    fn call(&mut self, tool: &str, args: Value) -> (String, bool) {
        let r = self.call_raw(tool, args);
        let result = &r["result"];
        assert!(result.is_object(), "{r}");
        let text = result["content"][0]["text"].as_str().unwrap().to_string();
        assert_eq!(result["content"][0]["type"], "text");
        (text, result["isError"] == true)
    }

    /// A tool call's whole JSON-RPC answer.
    fn call_raw(&mut self, tool: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": args}))
    }
}

/// A port nothing listens on (yet), for a test whose daemon starts after the server: as
/// `cmdmx-daemon/tests/lock.rs`, a block of 50 per process below every ephemeral range (Linux starts at
/// 32768), so another test's client port can never be the one the test daemon binds later (FIX-44).
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let base = 10_000 + (std::process::id() % 200) as u16 * 50;
    loop {
        let port = base + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

/// What a test daemon saw: each connection's Origin header and the commands it got.
#[derive(Default)]
struct Seen {
    origins: Vec<Option<String>>,
    commands: Vec<Value>,
}

fn snapshot() -> Value {
    json!({
        "pid": 1, "v": 1, "type": "snapshot", "faders_per_page": 8, "grand_master": 1.0,
        "page": {"number": 1}, "pages": [], "dbo": false, "connected": null,
        "playbacks": [{"id": 1, "kind": "CueList", "legend": "Dienst", "level": 0.0, "active": false,
                       "cues": [{"number": 1.0, "name": "Preek", "fade": 3.0}]}],
        "fixtures": [
            {"id": 201, "number": 201, "name": "Par L", "profile": "Demo/RGBW Par", "mode": "5ch",
             "universe": 1, "address": 45, "footprint": 5, "cells": 0, "parked": false,
             "attributes": {"Dimmer": "I", "Red": "C"}},
            {"id": 301, "number": 301, "name": "Front spot", "profile": "Demo/Dimmer", "mode": "1ch",
             "universe": 1, "address": 145, "footprint": 1, "cells": 0, "parked": true,
             "attributes": {"Dimmer": "I"}}
        ],
        "groups": [{"id": 3, "legend": "Pars", "fixtures": [201]}],
        "palettes": [{"id": 7, "number": 7, "legend": "Warm", "kind": "Colour"}],
        "programmer": {"selection": [], "in_programmer": []},
        "output": [{"id": 201, "i": 0.5, "rgb": [1.0, 0.5, 0.0]}, {"id": 301, "i": 0.0, "rgb": null}],
        "outputs": [], "show": {"name": "Kerk", "schema": 26},
        "undo": {"undo": null, "redo": null}, "messages": [],
        "zones": [{"id": 2, "name": "Back wall", "handle": {"page": 1, "slot": 1}, "order": 0,
                   "members": [[201, null, 0.75, 0.5]], "exclude": [], "bpm": 30.0, "fixture": 9001,
                   "layers": [{"contents": [{"kind": "Video", "media": 5}], "blend": "Over"}],
                   "status": []}],
        "media": [{"id": 5, "kind": "Video", "name": "Waves", "tags": ["blue"], "file": "waves.mp4",
                   "duration": 12.5, "thumbnail": "iVBORw0KGgo=",
                   "users": [{"kind": "Layer", "zone": 2}], "missing": true, "live": false},
                  {"id": 6, "kind": "Source", "name": "Beamer", "ndi_name": "PC (Beamer)",
                   "users": [], "missing": false, "live": true}],
        "easy": {"sections": [{"name": "Looks", "solo": true,
                               "tiles": [{"kind": "look", "playback": 1, "legend": "Welcome"}]}],
                 "has_code": true, "code": "4711"},
        "locked": false, "assistant": {"allowed": true, "connected": 1}
    })
}

/// The test daemon on `port`, or on a port the kernel picks for 0 (FIX-44: nothing can take it
/// first); the port it listens on, then what it saw. A snapshot first, then the daemon's answers to
/// a few commands.
fn test_daemon(port: u16) -> (u16, Arc<Mutex<Seen>>) {
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let keep = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = Arc::clone(&keep);
            std::thread::spawn(move || serve(stream, &seen));
        }
    });
    (port, seen)
}

fn serve(stream: TcpStream, seen: &Mutex<Seen>) {
    let mut origin = None;
    let mut ws = tungstenite::accept_hdr(stream, |req: &Request, resp: Response| {
        origin = Some(
            req.headers()
                .get("origin")
                .map(|o| o.to_str().unwrap().to_string()),
        );
        Ok(resp)
    })
    .unwrap();
    seen.lock().unwrap().origins.push(origin.flatten());
    ws.send(Message::text(snapshot().to_string())).unwrap();
    let reply = |ws: &mut tungstenite::WebSocket<TcpStream>, v: Value| {
        ws.send(Message::text(v.to_string())).unwrap();
    };
    while let Ok(msg) = ws.read() {
        let Message::Text(t) = msg else { continue };
        let cmd: Value = serde_json::from_str(&t).unwrap();
        seen.lock().unwrap().commands.push(cmd.clone());
        match cmd["cmd"].as_str().unwrap_or("") {
            "group.record" => {
                reply(
                    &mut ws,
                    json!({"v": 1, "type": "groups", "groups": [{"id": 12, "fixtures": [201]}]}),
                );
                reply(
                    &mut ws,
                    json!({"v": 1, "type": "undo", "undo": "Record group 12", "redo": null}),
                );
            }
            "grand_master.set" => reply(
                &mut ws,
                json!({"v": 1, "type": "warning",
                       "message": "The assistant may not change the show: allow it in CMDMX"}),
            ),
            // PRG-108 in Blind: a change to a live cue needs `confirm` (IPC-67's `on_stage` reply).
            "playback.record" if cmd["confirm"] != json!(true) => reply(
                &mut ws,
                json!({"v": 1, "type": "on_stage",
                       "message": "Cue 0.5 is live on playback 1: the change shows now"}),
            ),
            "playback.record" => reply(
                &mut ws,
                json!({"v": 1, "type": "playbacks", "playbacks": []}),
            ),
            "no.such" => reply(
                &mut ws,
                json!({"v": 1, "type": "error", "message": "unknown cmd \"no.such\""}),
            ),
            "patch.profile" => reply(
                &mut ws,
                json!({"v": 1, "type": "patch.profile", "profile": cmd["profile"],
                       "emitters": ["White"]}),
            ),
            _ => {}
        }
    }
}

fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ast_01_initialize_lists_the_tools_and_says_cmdmx_is_not_running_without_a_daemon() {
    let port = free_port();
    let mut mcp = Mcp::start(port);
    let init = mcp.initialize();
    let result = &init["result"];
    assert_eq!(result["serverInfo"]["name"], "cmdmx-mcp", "{init}");
    assert!(result["capabilities"]["tools"].is_object(), "{init}");
    assert!(result["protocolVersion"].is_string(), "{init}");

    let tools = mcp.request("tools/list", json!({}));
    let mut got = names(&tools["result"]["tools"]);
    got.sort();
    assert_eq!(
        got,
        [
            "command",
            "commands",
            "scene_command",
            "scene_commands",
            "scene_snapshot",
            "scene_state",
            "show_state"
        ]
    );
    for t in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert!(t["description"].as_str().is_some_and(|d| !d.is_empty()));
    }

    for (tool, args) in [
        ("show_state", json!({"section": "overview"})),
        (
            "command",
            json!({"cmd": "group.record", "args": {"group": 1}}),
        ),
    ] {
        let (text, is_error) = mcp.call(tool, args);
        assert!(is_error, "{tool}: {text}");
        assert_eq!(text, NOT_RUNNING);
    }
    // An unknown method is a JSON-RPC error, and the server stays up.
    let r = mcp.request("no/such/method", json!({}));
    assert_eq!(r["error"]["code"], -32601, "{r}");
    assert!(mcp.request("ping", json!({}))["result"].is_object());
}

#[test]
fn ast_01_it_keeps_trying_and_connects_without_an_origin_as_an_assistant() {
    let port = free_port();
    let mut mcp = Mcp::start(port);
    mcp.initialize();
    assert_eq!(
        mcp.call("show_state", json!({"section": "overview"})).0,
        NOT_RUNNING
    );
    // The daemon starts later: within a few retries the server is its client.
    let (_, seen) = test_daemon(port);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let hello = seen
            .lock()
            .unwrap()
            .commands
            .iter()
            .any(|c| c["cmd"] == "hello" && c["client"] == "assistant" && c["v"] == 1);
        if hello {
            break;
        }
        assert!(Instant::now() < deadline, "no hello from the server");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(seen.lock().unwrap().origins.iter().all(Option::is_none));
    let (text, is_error) = mcp.call("show_state", json!({"section": "overview"}));
    assert!(!is_error, "{text}");
}

#[test]
fn ast_01_a_call_in_the_first_second_waits_for_the_first_connect_while_the_daemon_runs() {
    // FIX-26: the call goes out at once, before the link thread's first connect has finished.
    for _ in 0..5 {
        let (port, _seen) = test_daemon(0);
        let mut mcp = Mcp::start(port);
        let (text, is_error) = mcp.call("show_state", json!({"section": "overview"}));
        assert_ne!(text, NOT_RUNNING);
        assert!(!is_error, "{text}");
    }
}

/// A server with its test daemon running and connected.
fn connected() -> (Mcp, Arc<Mutex<Seen>>) {
    let (port, seen) = test_daemon(0);
    let mut mcp = Mcp::start(port);
    mcp.initialize();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (text, is_error) = mcp.call("show_state", json!({"section": "overview"}));
        if !is_error {
            break;
        }
        assert_eq!(text, NOT_RUNNING);
        assert!(Instant::now() < deadline, "never connected");
        std::thread::sleep(Duration::from_millis(100));
    }
    (mcp, seen)
}

fn state(mcp: &mut Mcp, args: Value) -> Value {
    let (text, is_error) = mcp.call("show_state", args.clone());
    assert!(!is_error, "{args}: {text}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{args}: not JSON: {text}: {e}"))
}

#[test]
fn ast_02_show_state_answers_one_section_at_a_time_from_the_snapshot() {
    let (mut mcp, _seen) = connected();

    let overview = state(&mut mcp, json!({"section": "overview"}));
    let text = overview.to_string();
    assert!(text.contains("Kerk"), "{text}");
    assert!(text.contains("\"locked\":false"), "{text}");
    assert!(text.contains("\"allowed\":true"), "{text}");
    // Counts, not the whole patch.
    assert!(!text.contains("Front spot"), "{text}");

    let patch = state(&mut mcp, json!({"section": "patch"})).to_string();
    assert!(
        patch.contains("Front spot") && patch.contains("Par L"),
        "{patch}"
    );
    assert!(patch.contains("\"parked\":true"), "{patch}");
    assert!(!patch.contains("Warm"), "{patch}");

    let fixture = state(&mut mcp, json!({"section": "fixture", "number": 201})).to_string();
    assert!(
        fixture.contains("Par L") && fixture.contains("Red"),
        "{fixture}"
    );
    assert!(
        fixture.contains("White"),
        "the profile's emitters: {fixture}"
    );
    assert!(!fixture.contains("Front spot"), "{fixture}");

    for (section, has, lacks) in [
        ("groups", "Pars", "Warm"),
        ("palettes", "Warm", "Pars"),
        ("cuelists", "Preek", "Warm"),
        ("playbacks", "Dienst", "Warm"),
    ] {
        let s = state(&mut mcp, json!({"section": section})).to_string();
        assert!(s.contains(has), "{section}: {s}");
        assert!(!s.contains(lacks), "{section}: {s}");
    }
    state(&mut mcp, json!({"section": "effects"}));
    state(&mut mcp, json!({"section": "programmer"}));

    let output = state(
        &mut mcp,
        json!({"section": "output", "from": 200, "to": 299}),
    )
    .to_string();
    assert!(output.contains("201") && output.contains("0.5"), "{output}");
    assert!(!output.contains("301"), "{output}");

    let (text, is_error) = mcp.call("show_state", json!({"section": "no such"}));
    assert!(is_error, "{text}");
    let (text, is_error) = mcp.call("show_state", json!({"section": "fixture", "number": 999}));
    assert!(is_error, "{text}");
}

#[test]
fn ast_02_the_patch_section_gives_each_fixture_id() {
    // FIX-56: patch.place and patch.place_each take ids (PLN-03), so the patch section must give them.
    let (mut mcp, _seen) = connected();
    let patch = state(&mut mcp, json!({"section": "patch"}));
    let ids: Vec<_> = patch
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["name"].clone(), f["id"].clone()))
        .collect();
    assert!(ids.contains(&(json!("Par L"), json!(201))), "{patch}");
    assert!(ids.contains(&(json!("Front spot"), json!(301))), "{patch}");
}

#[test]
fn ast_02_zones_answers_the_zones_with_their_members_and_layers() {
    let (mut mcp, _seen) = connected();
    let zones = state(&mut mcp, json!({"section": "zones"}));
    assert_eq!(zones, snapshot()["zones"]);
}

#[test]
fn ast_02_media_answers_every_entry_without_its_picture() {
    let (mut mcp, _seen) = connected();
    let media = state(&mut mcp, json!({"section": "media"}));
    let mut want = snapshot()["media"].clone();
    want[0].as_object_mut().unwrap().remove("thumbnail");
    assert_eq!(media, want);
}

#[test]
fn ast_02_easy_answers_the_view_and_whether_there_is_a_code_never_the_code() {
    let (mut mcp, _seen) = connected();
    let easy = state(&mut mcp, json!({"section": "easy"}));
    // The daemon never sends the code (EZY-02); were it to, the server would not pass it on.
    assert_eq!(
        easy,
        json!({"sections": snapshot()["easy"]["sections"], "has_code": true})
    );
}

#[test]
fn ast_02_the_tool_and_the_unknown_section_answer_name_zones_media_and_easy() {
    let (mut mcp, _seen) = connected();
    let tools = mcp.request("tools/list", json!({}));
    let tool = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "show_state")
        .unwrap()
        .clone();
    let description = tool["description"].as_str().unwrap().to_string();
    let (unknown, is_error) = mcp.call("show_state", json!({"section": "no such"}));
    assert!(is_error, "{unknown}");
    for section in ["zones", "media", "easy"] {
        assert!(description.contains(section), "{section}: {description}");
        assert!(unknown.contains(section), "{section}: {unknown}");
    }
}

#[test]
fn ast_03_command_passes_one_ipc_command_and_answers_what_the_daemon_said() {
    let (mut mcp, seen) = connected();

    let (text, is_error) = mcp.call(
        "command",
        json!({"cmd": "group.record", "args": {"group": 12}}),
    );
    assert!(!is_error, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["result"], "ok", "{text}");
    let changed = answer["changed"].to_string();
    assert!(
        changed.contains("groups") && changed.contains("undo"),
        "{text}"
    );
    let sent = seen
        .lock()
        .unwrap()
        .commands
        .iter()
        .find(|c| c["cmd"] == "group.record")
        .cloned()
        .unwrap();
    assert_eq!(sent, json!({"v": 1, "cmd": "group.record", "group": 12}));

    // A refusal comes back as the daemon's warning text.
    let (text, is_error) = mcp.call(
        "command",
        json!({"cmd": "grand_master.set", "args": {"level": 0.5}}),
    );
    assert!(is_error, "{text}");
    assert!(
        text.contains("The assistant may not change the show: allow it in CMDMX"),
        "{text}"
    );

    // An unknown command: the daemon's error.
    let (text, is_error) = mcp.call("command", json!({"cmd": "no.such"}));
    assert!(is_error, "{text}");
    assert!(text.contains("unknown cmd"), "{text}");

    // `undo` is a command like any other, without args.
    let (text, _) = mcp.call("command", json!({"cmd": "undo"}));
    assert!(!text.is_empty());
    assert!(seen
        .lock()
        .unwrap()
        .commands
        .contains(&json!({"v": 1, "cmd": "undo"})));
}

/// FIX-138: an `on_stage` refusal (PRG-108) is a refusal, never `ok`, and says how to do it.
#[test]
fn ast_03_an_on_stage_refusal_is_not_ok_and_says_to_confirm_or_leave_blind() {
    let (mut mcp, _seen) = connected();

    let (text, is_error) = mcp.call(
        "command",
        json!({"cmd": "playback.record", "args": {"id": 1, "cue": 0.5, "mode": "Merge"}}),
    );
    assert!(is_error, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_ne!(answer["result"], "ok", "{text}");
    let message = answer["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("Cue 0.5 is live on playback 1: the change shows now"),
        "{text}"
    );
    assert!(
        message.contains("confirm") && message.contains("Blind"),
        "{text}"
    );

    // Sent again with `confirm: true` it is done.
    let (text, is_error) = mcp.call(
        "command",
        json!({"cmd": "playback.record",
               "args": {"id": 1, "cue": 0.5, "mode": "Merge", "confirm": true}}),
    );
    assert!(!is_error, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["result"], "ok", "{text}");
}

#[test]
fn ast_03_commands_lists_what_an_assistant_may_send_from_the_contract() {
    let (mut mcp, _seen) = connected();
    let (text, is_error) = mcp.call("commands", json!({}));
    assert!(!is_error, "{text}");
    let list: Value = serde_json::from_str(&text).unwrap();
    let list = list.as_array().unwrap();
    let find = |name: &str| list.iter().find(|c| c["cmd"] == name);
    for name in [
        "group.record",
        "palette.record",
        "cuelist.go",
        "programmer.select",
        "undo",
        "redo",
        "show.save_copy",
        "show.list",
        "why",
    ] {
        let c = find(name).unwrap_or_else(|| panic!("{name} missing"));
        assert!(
            c["does"].as_str().is_some_and(|d| !d.is_empty()),
            "{name} has no line: {c}"
        );
    }
    assert!(find("group.record").unwrap()["args"]
        .to_string()
        .contains("group"));
    for name in [
        "show.open",
        "show.new",
        "show.save_as",
        "output.add",
        "output.watch",
        "rdm.identify",
        "remote.off",
        "lock.set",
        "assistant.allow",
        "hello",
    ] {
        assert!(find(name).is_none(), "{name} listed");
    }
    // Only commands the daemon knows: no reply types or file names.
    for c in list {
        let name = c["cmd"].as_str().unwrap();
        assert!(!name.ends_with(".md") && !name.ends_with(".json"), "{name}");
        assert!(
            !["library.saved", "show.merge.plan"].contains(&name),
            "{name}"
        );
    }
}

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The names a list tool answers, each with its line.
fn listed(mcp: &mut Mcp, tool: &str) -> Vec<String> {
    let (text, is_error) = mcp.call(tool, json!({}));
    assert!(!is_error, "{text}");
    let list: Value = serde_json::from_str(&text).unwrap();
    let mut names: Vec<String> = Vec::new();
    for c in list.as_array().unwrap() {
        let name = c["cmd"].as_str().unwrap().to_string();
        assert!(c["does"].as_str().is_some_and(|d| !d.is_empty()), "{c}");
        assert!(!names.contains(&name), "{name} twice");
        names.push(name);
    }
    names
}

#[test]
fn ast_03_the_list_holds_every_command_the_assistant_may_send_and_no_other() {
    let (mut mcp, _seen) = connected();
    let listed = listed(&mut mcp, "commands");
    let known = list::known(&repo());
    for name in &listed {
        assert!(known.contains(name), "{name} is no command");
    }
    for name in &known {
        // `hello` is how a client says who it is; `cmdmx-mcp` sends it itself (AST-04).
        let may = name != "hello" && guard::assistant_refusal(name).is_none();
        assert_eq!(
            listed.contains(name),
            may,
            "{name}: a command the assistant may send needs `{name} {{args}}` in specs/modules/ipc.md \
             (Command shapes) or in a spec it names"
        );
    }
    for name in [
        "playback.options",
        "playback.times",
        "cue.move",
        "timeline.set",
        "timeline.pause",
        "control.binding",
    ] {
        assert!(listed.iter().any(|n| n == name), "{name} missing");
    }
}

#[test]
fn ast_03_releasing_one_playback_is_listed_beside_releasing_all() {
    let (mut mcp, _seen) = connected();
    let (text, _) = mcp.call("commands", json!({}));
    let list: Value = serde_json::from_str(&text).unwrap();
    let release = list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["cmd"] == "playback.release");
    let args = release.unwrap()["args"].as_str().unwrap();
    assert!(args.contains("id") && args.contains("scope"), "{args}");
}

#[test]
fn ast_06_the_list_offers_nothing_the_guard_refuses() {
    let (mut mcp, _seen) = connected();
    let listed = listed(&mut mcp, "commands");
    for name in &listed {
        assert_eq!(guard::assistant_refusal(name), None, "{name}");
    }
    for name in [
        "easy.code",
        "timecode.set",
        "timecode.devices",
        "link.set",
        "show.merge",
    ] {
        assert!(!listed.iter().any(|n| n == name), "{name} listed");
    }
}

// AST-10: the stage tools on CMDMXVIZ's scene server.

/// A tiny PNG's base64, as the scene server would send it (VIS-34).
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAwS2OUAAAAABJRU5ErkJggg==";

/// The scripted scene server on a port the kernel picks: the scene snapshot first (VIS-32), then
/// answers to a few commands. The port and what it saw.
fn scene_server() -> (u16, Arc<Mutex<Seen>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let keep = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = Arc::clone(&keep);
            std::thread::spawn(move || serve_scene(stream, &seen));
        }
    });
    (port, seen)
}

fn serve_scene(stream: TcpStream, seen: &Mutex<Seen>) {
    let mut origin = None;
    let mut ws = tungstenite::accept_hdr(stream, |req: &Request, resp: Response| {
        origin = Some(
            req.headers()
                .get("origin")
                .map(|o| o.to_str().unwrap().to_string()),
        );
        Ok(resp)
    })
    .unwrap();
    seen.lock().unwrap().origins.push(origin.flatten());
    let scene = json!({"v": 1, "type": "scene", "allowed": true, "file": "/tmp/Kerk.mvr",
        "parts": [{"id": "deck-1", "kind": "Deck", "name": "Podium",
                   "width": 10.0, "depth": 5.0, "height": 0.6, "at": {"x": 0, "y": 0, "z": -0.6}}]});
    ws.send(Message::text(scene.to_string())).unwrap();
    let reply = |ws: &mut tungstenite::WebSocket<TcpStream>, v: Value| {
        ws.send(Message::text(v.to_string())).unwrap();
    };
    while let Ok(msg) = ws.read() {
        let Message::Text(t) = msg else { continue };
        let cmd: Value = serde_json::from_str(&t).unwrap();
        seen.lock().unwrap().commands.push(cmd.clone());
        match cmd["cmd"].as_str().unwrap_or("") {
            "scene.add" => {
                let mut part = cmd["part"].clone();
                part["id"] = json!("truss-7");
                reply(&mut ws, json!({"v": 1, "type": "part", "part": part}));
                reply(&mut ws, json!({"v": 1, "type": "ok", "id": "truss-7"}));
            }
            "scene.remove" => reply(
                &mut ws,
                json!({"v": 1, "type": "warning",
                       "message": "The assistant may not change the stage: allow it in CMDMX"}),
            ),
            "scene.snapshot" => reply(
                &mut ws,
                json!({"v": 1, "type": "scene.snapshot", "png": PNG}),
            ),
            "no.such" => reply(
                &mut ws,
                json!({"v": 1, "type": "error", "message": "unknown cmd \"no.such\""}),
            ),
            _ => {}
        }
    }
}

/// A server with both a test daemon and the scene server connected.
fn with_stage() -> (Mcp, Arc<Mutex<Seen>>) {
    let (port, _daemon) = test_daemon(0);
    let (scene_port, seen) = scene_server();
    let mut mcp = Mcp::start_with_scene(port, scene_port);
    mcp.initialize();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (text, is_error) = mcp.call("scene_state", json!({}));
        if !is_error {
            break;
        }
        assert_eq!(text, VIZ_NOT_RUNNING);
        assert!(
            Instant::now() < deadline,
            "never connected to the scene server"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    (mcp, seen)
}

#[test]
fn ast_10_the_tool_list_holds_the_four_stage_tools() {
    let mut mcp = Mcp::start(free_port());
    mcp.initialize();
    let tools = mcp.request("tools/list", json!({}));
    let list = tools["result"]["tools"].as_array().unwrap();
    for name in [
        "scene_state",
        "scene_command",
        "scene_commands",
        "scene_snapshot",
    ] {
        let t = list
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("{name} missing: {tools}"));
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert!(t["description"].as_str().is_some_and(|d| !d.is_empty()));
    }
    let command = list.iter().find(|t| t["name"] == "scene_command").unwrap();
    assert_eq!(
        command["inputSchema"]["required"],
        json!(["cmd"]),
        "{command}"
    );
}

#[test]
fn ast_10_it_says_hello_as_an_assistant_without_an_origin_and_reads_the_parts() {
    let (mut mcp, seen) = with_stage();
    let s = seen.lock().unwrap();
    assert!(s
        .commands
        .iter()
        .any(|c| c == &json!({"v": 1, "cmd": "hello", "client": "assistant"})));
    assert!(s.origins.iter().all(Option::is_none));
    drop(s);
    let (text, is_error) = mcp.call("scene_state", json!({}));
    assert!(!is_error, "{text}");
    let state: Value = serde_json::from_str(&text).unwrap();
    let parts = state["parts"]
        .as_array()
        .unwrap_or_else(|| panic!("{text}"));
    assert_eq!(parts.len(), 1, "{text}");
    assert_eq!(parts[0]["kind"], "Deck", "{text}");
    assert_eq!(parts[0]["name"], "Podium", "{text}");
}

#[test]
fn ast_10_scene_command_passes_one_command_and_answers_as_command_does() {
    let (mut mcp, seen) = with_stage();
    let part = json!({"kind": "Truss", "name": "Front truss", "length": 10.0,
                      "at": {"x": 0, "y": -1, "z": 4.5}});
    let (text, is_error) = mcp.call(
        "scene_command",
        json!({"cmd": "scene.add", "args": {"part": part}}),
    );
    assert!(!is_error, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["result"], "ok", "{text}");
    assert!(answer["changed"].to_string().contains("part"), "{text}");
    assert!(text.contains("truss-7"), "the new id: {text}");
    let sent = seen
        .lock()
        .unwrap()
        .commands
        .iter()
        .find(|c| c["cmd"] == "scene.add")
        .cloned()
        .unwrap();
    assert_eq!(sent, json!({"v": 1, "cmd": "scene.add", "part": part}));

    // The guard is the scene server's: its warning comes back as is.
    let (text, is_error) = mcp.call(
        "scene_command",
        json!({"cmd": "scene.remove", "args": {"id": "deck-1"}}),
    );
    assert!(is_error, "{text}");
    assert!(
        text.contains("The assistant may not change the stage: allow it in CMDMX"),
        "{text}"
    );

    let (text, is_error) = mcp.call("scene_command", json!({"cmd": "no.such"}));
    assert!(is_error, "{text}");
    assert!(text.contains("unknown cmd"), "{text}");

    // `scene.undo` without args.
    mcp.call("scene_command", json!({"cmd": "scene.undo"}));
    assert!(seen
        .lock()
        .unwrap()
        .commands
        .contains(&json!({"v": 1, "cmd": "scene.undo"})));
}

#[test]
fn ast_10_scene_commands_lists_the_scene_servers_commands_from_the_contract() {
    let (mut mcp, _seen) = with_stage();
    let (text, is_error) = mcp.call("scene_commands", json!({}));
    assert!(!is_error, "{text}");
    let list: Value = serde_json::from_str(&text).unwrap();
    let list = list.as_array().unwrap();
    let find = |name: &str| list.iter().find(|c| c["cmd"] == name);
    for name in [
        "scene.add",
        "scene.edit",
        "scene.remove",
        "scene.undo",
        "scene.redo",
        "camera.view",
        "scene.snapshot",
    ] {
        let c = find(name).unwrap_or_else(|| panic!("{name} missing: {text}"));
        assert!(
            c["does"].as_str().is_some_and(|d| !d.is_empty()),
            "{name} has no line: {c}"
        );
    }
    assert!(find("scene.add").unwrap()["args"]
        .to_string()
        .contains("part"));
    assert!(find("camera.view").unwrap()["args"]
        .to_string()
        .contains("view"));
    // Only the scene server's commands: none of the daemon's.
    for c in list {
        let name = c["cmd"].as_str().unwrap();
        assert!(
            name.starts_with("scene.") || name.starts_with("camera."),
            "{name}"
        );
    }
}

#[test]
fn ast_10_scene_commands_holds_exactly_the_scene_servers_commands() {
    let (mut mcp, _seen) = with_stage();
    let mut listed = listed(&mut mcp, "scene_commands");
    let server = repo().join("subprojects/visualiser/cmdmx-viz/src/server.rs");
    let source = std::fs::read_to_string(server).unwrap();
    let (code, _tests) = source.split_once("#[cfg(test)]").unwrap();
    let mut takes: Vec<String> = code
        .split('"')
        .filter(|w| w.starts_with("scene.") || w.starts_with("camera."))
        .map(str::to_string)
        .collect();
    takes.sort();
    takes.dedup();
    listed.sort();
    assert_eq!(listed, takes);
}

#[test]
fn ast_10_scene_snapshot_gives_the_picture_as_an_image() {
    let (mut mcp, seen) = with_stage();
    let r = mcp.call_raw("scene_snapshot", json!({"view": "front"}));
    let result = &r["result"];
    assert_ne!(result["isError"], true, "{r}");
    let image = result["content"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["type"] == "image")
        .unwrap_or_else(|| panic!("no image: {r}"));
    assert_eq!(image["mimeType"], "image/png", "{r}");
    assert_eq!(image["data"], PNG, "{r}");
    assert!(seen
        .lock()
        .unwrap()
        .commands
        .contains(&json!({"v": 1, "cmd": "scene.snapshot", "view": "front"})));
}

#[test]
fn ast_10_without_cmdmxviz_the_stage_tools_say_so_and_the_show_tools_work() {
    let (port, _daemon) = test_daemon(0);
    let mut mcp = Mcp::start(port);
    mcp.initialize();
    let deadline = Instant::now() + Duration::from_secs(5);
    while mcp.call("show_state", json!({"section": "overview"})).1 {
        assert!(Instant::now() < deadline, "never connected to the daemon");
        std::thread::sleep(Duration::from_millis(100));
    }
    for (tool, args) in [
        ("scene_state", json!({})),
        ("scene_command", json!({"cmd": "scene.undo"})),
        ("scene_commands", json!({})),
        ("scene_snapshot", json!({"view": "top"})),
    ] {
        let (text, is_error) = mcp.call(tool, args);
        assert!(is_error, "{tool}: {text}");
        assert_eq!(text, VIZ_NOT_RUNNING, "{tool}");
    }
    let (text, is_error) = mcp.call("show_state", json!({"section": "patch"}));
    assert!(!is_error, "{text}");
    assert!(text.contains("Par L"), "{text}");
    assert!(mcp.request("ping", json!({}))["result"].is_object());
}

#[test]
fn ast_10_it_keeps_trying_and_connects_when_cmdmxviz_starts_later() {
    let scene_port = free_port();
    let mut mcp = Mcp::start_with_scene(free_port(), scene_port);
    mcp.initialize();
    assert_eq!(mcp.call("scene_state", json!({})).0, VIZ_NOT_RUNNING);
    let listener = TcpListener::bind(("127.0.0.1", scene_port)).unwrap();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let keep = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = Arc::clone(&keep);
            std::thread::spawn(move || serve_scene(stream, &seen));
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (text, is_error) = mcp.call("scene_state", json!({}));
        if !is_error {
            assert!(text.contains("Podium"), "{text}");
            break;
        }
        assert!(Instant::now() < deadline, "never connected: {text}");
        std::thread::sleep(Duration::from_millis(100));
    }
}
