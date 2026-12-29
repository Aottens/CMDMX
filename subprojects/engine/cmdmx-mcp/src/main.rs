//! The CMDMX MCP server (AST-01..03, AST-10): MCP over stdio (newline-delimited JSON-RPC 2.0) in front of the
//! daemon's WebSocket and CMDMXVIZ's scene server. No lighting logic: it reads the snapshot and passes IPC commands.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};
use tungstenite::Message;

const NOT_RUNNING: &str = "CMDMX is not running: open the app first";
const VIZ_NOT_RUNNING: &str = "CMDMXVIZ is not running: open it from CMDMX";
const SCENE_COMMANDS: &str = include_str!(concat!(env!("OUT_DIR"), "/scene_commands.json"));
const COMMANDS: &str = include_str!(concat!(env!("OUT_DIR"), "/commands.json"));
const INSTRUCTIONS: &str = "CMDMX is a lighting console. Read the show with show_state, list what you may send \
with commands, change the show with command. Changes only work while the operator allows the assistant in CMDMX: \
if a command is refused, ask the operator to allow it. The stage (CMDMXVIZ) has its own tools: scene_state, \
scene_commands, scene_command and scene_snapshot (a picture of the stage).";

/// What the link thread and the tools share.
struct Shared {
    connected: AtomicBool,
    /// The first connect attempt has ended (snapshot received or failed).
    first_done: AtomicBool,
    /// Message types that are state (snapshot keys), so deltas, not answers.
    state_types: Mutex<HashSet<String>>,
    /// Delta types that are not snapshot keys: `playback` (IPC-05), `part` and `part_removed` (VIS-32).
    deltas: &'static [&'static str],
}

struct Link {
    shared: Arc<Shared>,
    out: Sender<String>,
    inbox: Receiver<String>,
    port: u16,
    started: Instant,
}

static NULL: Value = Value::Null;

/// A key of a JSON object, `null` when absent: indexing a `Value` is not allowed here.
trait Get {
    fn g(&self, k: &str) -> &Value;
}

impl Get for Value {
    fn g(&self, k: &str) -> &Value {
        self.get(k).unwrap_or(&NULL)
    }
}

type Ws = tungstenite::WebSocket<TcpStream>;

fn connect(port: u16) -> Result<Ws, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(1)).map_err(|e| e.to_string())?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    // No Origin header: the plain client request (IPC-02).
    let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream)
        .map_err(|e| e.to_string())?;
    let hello = json!({"v": 1, "cmd": "hello", "client": "assistant"});
    ws.send(Message::text(hello.to_string()))
        .map_err(|e| e.to_string())?;
    Ok(ws)
}

fn is_timeout(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(io) if matches!(io.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

fn session(
    port: u16,
    shared: &Shared,
    out: &Receiver<String>,
    inbox: &SyncSender<String>,
) -> Result<(), String> {
    let mut ws = connect(port)?;
    while out.try_recv().is_ok() {}
    let mut first = true;
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => {
                if first {
                    first = false;
                    if let Ok(Value::Object(snap)) = serde_json::from_str::<Value>(t.as_str()) {
                        if let Ok(mut set) = shared.state_types.lock() {
                            *set = snap.keys().cloned().collect();
                            set.extend(shared.deltas.iter().map(|d| (*d).to_string()));
                        }
                    }
                    shared.connected.store(true, Ordering::SeqCst);
                    shared.first_done.store(true, Ordering::SeqCst);
                    let _ = ws
                        .get_mut()
                        .set_read_timeout(Some(Duration::from_millis(50)));
                } else if let Err(TrySendError::Disconnected(_)) =
                    inbox.try_send(t.as_str().to_string())
                {
                    return Ok(());
                }
                // A full inbox drops the message: nobody asked since, and `command` drains it first.
            }
            Ok(Message::Close(_)) => return Err("closed".into()),
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(e.to_string()),
        }
        while let Ok(m) = out.try_recv() {
            ws.send(Message::text(m)).map_err(|e| e.to_string())?;
        }
    }
}

fn start_link(port: u16, deltas: &'static [&'static str]) -> Link {
    let shared = Arc::new(Shared {
        connected: AtomicBool::new(false),
        first_done: AtomicBool::new(false),
        state_types: Mutex::new(HashSet::new()),
        deltas,
    });
    let (out, out_rx) = channel();
    // Bounded: an idle server must not grow with every tick's deltas.
    let (in_tx, inbox) = sync_channel(1024);
    let s = Arc::clone(&shared);
    std::thread::spawn(move || loop {
        let r = session(port, &s, &out_rx, &in_tx);
        s.connected.store(false, Ordering::SeqCst);
        s.first_done.store(true, Ordering::SeqCst);
        if let Err(e) = r {
            eprintln!("cmdmx-mcp: link to port {port}: {e}");
        }
        std::thread::sleep(Duration::from_secs(1));
    });
    Link {
        shared,
        out,
        inbox,
        port,
        started: Instant::now(),
    }
}

impl Link {
    fn connected(&self) -> bool {
        // A call in the first seconds waits for the first connect attempt (1 s timeout + snapshot).
        while !self.shared.first_done.load(Ordering::SeqCst)
            && self.started.elapsed() < Duration::from_secs(2)
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.shared.connected.load(Ordering::SeqCst)
    }

    fn drain(&self) {
        while self.inbox.try_recv().is_ok() {}
    }

    fn send(&self, cmd: &str, args: &Value) {
        let mut m = Map::new();
        m.insert("v".into(), json!(1));
        m.insert("cmd".into(), json!(cmd));
        if let Value::Object(a) = args {
            for (k, v) in a {
                m.insert(k.clone(), v.clone());
            }
        }
        let _ = self.out.send(Value::Object(m).to_string());
    }

    /// A fresh snapshot: a short second connection says hello, reads the first message and closes.
    fn snapshot(&self) -> Result<Value, String> {
        let mut ws = connect(self.port)?;
        let v: Value = match ws.read().map_err(|e| e.to_string())? {
            Message::Text(t) => serde_json::from_str(t.as_str()).map_err(|e| e.to_string())?,
            _ => return Err("no snapshot".into()),
        };
        let _ = ws.close(None);
        Ok(v)
    }

    /// The next message of `kind` within `wait`.
    fn wait_for(&self, kind: &str, wait: Duration) -> Option<Value> {
        let end = Instant::now() + wait;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let text = self.inbox.recv_timeout(left).ok()?;
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if v.g("type").as_str() == Some(kind) {
                    return Some(v);
                }
            }
        }
    }
}

fn ok_text(v: Value) -> (String, bool) {
    (v.to_string(), false)
}

fn err_text(s: &str) -> (String, bool) {
    (s.to_string(), true)
}

fn command(link: &Link, args: &Value) -> (String, bool) {
    let Some(cmd) = args.g("cmd").as_str() else {
        return err_text("command needs a cmd");
    };
    link.drain();
    link.send(cmd, args.g("args"));
    // ponytail: IPC has no request ids, so we listen for a fixed 250 ms; a warning from another client
    // inside the window may be attributed to this command. Upgrade when IPC gets ids.
    let end = Instant::now() + Duration::from_millis(250);
    let state = link
        .shared
        .state_types
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let (mut result, mut message) = ("ok", None);
    let mut changed: Vec<String> = Vec::new();
    let mut replies = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let Ok(text) = link.inbox.recv_timeout(left) else {
            break;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let kind = v.g("type").as_str().unwrap_or("").to_string();
        match kind.as_str() {
            "warning" | "error" => {
                result = if kind == "warning" {
                    "warning"
                } else {
                    "error"
                };
                message = v.g("message").as_str().map(str::to_string);
            }
            // PRG-108: Blind refused a change to a live cue; nothing changed without `confirm: true`.
            "on_stage" => {
                result = "warning";
                let s = v
                    .g("message")
                    .as_str()
                    .unwrap_or("A live cue was not changed");
                message = Some(format!(
                    "{}. Nothing changed: send the command again with \"confirm\": true in its args, or leave Blind.",
                    s.trim_end_matches('.')
                ));
            }
            "output" | "output_grid" | "output_dmx" => {}
            _ if state.contains(&kind) => {
                if !changed.contains(&kind) {
                    changed.push(kind);
                }
            }
            _ => replies.push(v),
        }
    }
    let mut a = json!({"result": result, "changed": changed, "replies": replies});
    if let Some(m) = message {
        if let Some(o) = a.as_object_mut() {
            o.insert("message".into(), json!(m));
        }
    }
    (a.to_string(), result != "ok")
}

fn pick(v: &Value, keys: &[&str]) -> Value {
    let mut m = Map::new();
    for k in keys {
        if let Some(x) = v.get(*k) {
            m.insert((*k).to_string(), x.clone());
        }
    }
    Value::Object(m)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn len(v: &Value) -> usize {
    list(v).len()
}

fn show_state(link: &Link, args: &Value) -> (String, bool) {
    let snap = match link.snapshot() {
        Ok(s) => s,
        Err(e) => return err_text(&format!("cannot read the show: {e}")),
    };
    let section = args.g("section").as_str().unwrap_or("");
    let s = |k: &str| snap.g(k).clone();
    match section {
        "overview" => ok_text(json!({
            "show": s("show"),
            "counts": {"fixtures": len(snap.g("fixtures")), "groups": len(snap.g("groups")),
                       "palettes": len(snap.g("palettes")), "playbacks": len(snap.g("playbacks"))},
            "pages": s("pages"), "page": s("page"), "grand_master": s("grand_master"),
            "locked": s("locked"), "assistant": s("assistant"),
        })),
        "patch" => {
            let keys = ["id", "number", "name", "profile", "mode", "universe", "address", "place", "cells", "parked"];
            ok_text(Value::Array(list(snap.g("fixtures")).iter().map(|f| pick(f, &keys)).collect()))
        }
        "fixture" => {
            let Some(n) = args.g("number").as_u64() else {
                return err_text("fixture needs a number");
            };
            let Some(f) = list(snap.g("fixtures")).iter().find(|f| f.g("number").as_u64() == Some(n)) else {
                return err_text(&format!("no fixture {n}"));
            };
            link.drain();
            link.send("patch.profile", &json!({"profile": f.g("profile")}));
            let profile = link.wait_for("patch.profile", Duration::from_secs(1));
            ok_text(json!({"fixture": f, "profile": profile}))
        }
        "groups" | "palettes" | "playbacks" | "zones" | "media" => {
            let mut v = s(section);
            let drop = match section {
                "playbacks" => Some("cues"),
                // AST-02: media is answered as data, never as a picture.
                "media" => Some("thumbnail"),
                _ => None,
            };
            if let (Some(key), Some(a)) = (drop, v.as_array_mut()) {
                for o in a.iter_mut().filter_map(Value::as_object_mut) {
                    o.remove(key);
                }
            }
            ok_text(v)
        }
        "easy" => ok_text(pick(snap.g("easy"), &["sections", "has_code"])),
        "cuelists" => ok_text(Value::Array(
            list(snap.g("playbacks")).iter().filter(|p| len(p.g("cues")) > 0).cloned().collect(),
        )),
        "effects" => ok_text(json!({
            "looks": snap.g("effect_catalogue").g("looks"), "programmer": snap.g("programmer").g("effects"),
        })),
        "programmer" => ok_text(s("programmer")),
        "output" => {
            let from = args.g("from").as_u64().unwrap_or(0);
            let to = args.g("to").as_u64().unwrap_or(u64::MAX);
            let fixture_of = |e: &Value| match e.g("id") {
                Value::Number(n) => n.as_u64(),
                Value::String(s) => s.split('.').next().and_then(|p| p.parse().ok()),
                _ => None,
            };
            ok_text(Value::Array(
                list(snap.g("output")).iter().filter(|e| fixture_of(e).is_some_and(|i| (from..=to).contains(&i))).cloned().collect(),
            ))
        }
        _ => err_text("unknown section: use overview, patch, fixture, groups, palettes, cuelists, playbacks, effects, programmer, output, zones, media or easy"),
    }
}

/// A tool's MCP content and whether it is an error.
fn tool(links: &Links, name: &str, args: &Value) -> (Value, bool) {
    let text = |(t, e): (String, bool)| (json!([{"type": "text", "text": t}]), e);
    let (link, running) = if name.starts_with("scene_") {
        (&links.scene, VIZ_NOT_RUNNING)
    } else {
        (&links.daemon, NOT_RUNNING)
    };
    if !link.connected() {
        return text(err_text(running));
    }
    match name {
        "show_state" => text(show_state(link, args)),
        "command" | "scene_command" => text(command(link, args)),
        "commands" => text((COMMANDS.to_string(), false)),
        "scene_commands" => text((SCENE_COMMANDS.to_string(), false)),
        "scene_state" => text(match link.snapshot() {
            Ok(s) => ok_text(s),
            Err(e) => err_text(&format!("cannot read the stage: {e}")),
        }),
        "scene_snapshot" => scene_snapshot(link, args),
        _ => text(err_text(&format!("unknown tool {name}"))),
    }
}

/// VIS-34: the picture arrives as one `scene.snapshot` message, answered as MCP image content.
fn scene_snapshot(link: &Link, args: &Value) -> (Value, bool) {
    let view = args.g("view").as_str().unwrap_or("current");
    link.drain();
    link.send("scene.snapshot", &json!({"view": view}));
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let Ok(text) = link.inbox.recv_timeout(left) else {
            return (
                json!([{"type": "text", "text": "no picture from CMDMXVIZ"}]),
                true,
            );
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        match v.g("type").as_str() {
            Some("scene.snapshot") => {
                let png = v.g("png").clone();
                return (
                    json!([{"type": "image", "data": png, "mimeType": "image/png"}]),
                    false,
                );
            }
            Some("warning" | "error") => {
                let m = v
                    .g("message")
                    .as_str()
                    .unwrap_or("CMDMXVIZ refused the snapshot");
                return (json!([{"type": "text", "text": m}]), true);
            }
            _ => {}
        }
    }
}

fn tools() -> Value {
    json!([
        {"name": "show_state",
         "description": "Read the show, one section at a time: overview, patch, fixture {number}, groups, palettes, \
    cuelists, playbacks, effects, programmer, output {from, to} (fixture numbers), zones, media, easy.",
         "inputSchema": {"type": "object", "required": ["section"], "properties": {
             "section": {"type": "string"}, "number": {"type": "integer"},
             "from": {"type": "integer"}, "to": {"type": "integer"}}}},
        {"name": "command",
         "description": "Send one IPC command to CMDMX (see the commands tool) and get its answer: ok, warning or \
    error, and what changed. Changes only work while the operator allows the assistant.",
         "inputSchema": {"type": "object", "required": ["cmd"], "properties": {
             "cmd": {"type": "string"}, "args": {"type": "object"}}}},
        {"name": "scene_state",
         "description": "Read the stage in CMDMXVIZ: its parts (decks, truss, ...), whether the assistant may change \
    it, and the loaded file.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "scene_command",
         "description": "Send one scene command to CMDMXVIZ (see scene_commands) and get its answer: ok, warning or \
    error, and what changed. Changes only work while the operator allows the assistant.",
         "inputSchema": {"type": "object", "required": ["cmd"], "properties": {
             "cmd": {"type": "string"}, "args": {"type": "object"}}}},
        {"name": "scene_commands",
         "description": "List every scene command an assistant may send, with its arguments and what it does.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "scene_snapshot",
         "description": "A picture of the stage as CMDMXVIZ renders it, from view front, top, side, home or current.",
         "inputSchema": {"type": "object", "properties": {"view": {"type": "string"}}}},
        {"name": "commands",
         "description": "List every command an assistant may send, with its arguments and what it does.",
         "inputSchema": {"type": "object", "properties": {}}},
    ])
}

/// One JSON-RPC message in, the answer out (none for notifications).
fn handle(links: &Links, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.g("method").as_str().unwrap_or("");
    let reply = |r: Result<Value, (i64, &str)>| {
        let id = id.clone()?;
        Some(match r {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, m)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}})
            }
        })
    };
    match method {
        "initialize" => reply(Ok(json!({
            "protocolVersion": msg.g("params").g("protocolVersion").as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "cmdmx-mcp", "version": env!("CARGO_PKG_VERSION")},
            "instructions": INSTRUCTIONS,
        }))),
        "ping" => reply(Ok(json!({}))),
        "tools/list" => reply(Ok(json!({"tools": tools()}))),
        "tools/call" => {
            let p = msg.g("params");
            let (content, is_error) =
                tool(links, p.g("name").as_str().unwrap_or(""), p.g("arguments"));
            reply(Ok(json!({"content": content, "isError": is_error})))
        }
        _ if method.starts_with("notifications/") || id.is_none() => None,
        _ => reply(Err((-32601, "method not found"))),
    }
}

/// The two links: the daemon (IPC) and CMDMXVIZ's scene server.
struct Links {
    daemon: Link,
    scene: Link,
}

fn main() {
    let mut port = 7319u16;
    let mut scene_port = 7321u16;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--ipc-port" | "--scene-port" => match args.next().and_then(|p| p.parse().ok()) {
                Some(p) if a == "--ipc-port" => port = p,
                Some(p) => scene_port = p,
                None => {
                    eprintln!("cmdmx-mcp: {a} needs a port number");
                    std::process::exit(2);
                }
            },
            _ => {
                println!("cmdmx-mcp [--ipc-port <n>] [--scene-port <n>]\nMCP server (stdio) for CMDMX; the daemon listens on 127.0.0.1:<n> (default 7319), CMDMXVIZ's scene server on 127.0.0.1:<n> (default 7321).");
                return;
            }
        }
    }
    let links = Links {
        daemon: start_link(port, &["playback"]),
        scene: start_link(scene_port, &["part", "part_removed"]),
    };
    let mut stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&links, &msg),
            Err(_) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}}),
            ),
        };
        if let Some(a) = answer {
            if writeln!(stdout, "{a}")
                .and_then(|()| stdout.flush())
                .is_err()
            {
                return;
            }
        }
    }
}
