//! The MCP server (AST-01..03): `specs/modules/assistant.md`. A scripted MCP session over the real
//! binary's stdin and stdout, against a test daemon: a WebSocket server in this test that sends a
//! snapshot and answers commands the way the daemon does (IPC-03..06).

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

const NOT_RUNNING: &str = "CMDMX is not running: open the app first";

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
    fn start(port: u16) -> Mcp {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cmdmx-mcp"))
            .args(["--ipc-port", &port.to_string()])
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
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}));
        let result = &r["result"];
        assert!(result.is_object(), "{r}");
        let text = result["content"][0]["text"].as_str().unwrap().to_string();
        assert_eq!(result["content"][0]["type"], "text");
        (text, result["isError"] == true)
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
fn ast_01_initialize_lists_three_tools_and_says_cmdmx_is_not_running_without_a_daemon() {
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
    assert_eq!(got, ["command", "commands", "show_state"]);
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
