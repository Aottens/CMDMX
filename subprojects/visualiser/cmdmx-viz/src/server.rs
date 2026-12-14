//! VIS-32..34: the scene server, by which an assistant reads and changes the stage.
//! One JSON message per WebSocket text frame, each with `"v": 1`. On connecting a client gets the
//! scene; after that every change to the stage, whoever made it, reaches it as a delta.
//! Commands: `scene.add`, `scene.edit`, `scene.edit_each` (VIS-38: many parts, one undo step),
//! `scene.remove`, `scene.remove_each` (VIS-41: many parts, one undo step), `scene.undo`, `scene.redo`, `camera.view`, `scene.snapshot`.

use base64::Engine;
use cmdmx_scene::{Part, Shape, ViewLayout, ViewType};
use serde_json::{json, Map, Value};
use std::net::{TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::{Error, Message, WebSocket};

use crate::camera::View;
use crate::Shared;

/// Renders a view to a PNG (VIS-34); the window does the work.
pub type Render = Arc<dyn Fn(View) -> Result<Vec<u8>, String> + Send + Sync>;

const NOT_IN_CMDMX: &str = "The assistant may not change the stage: allow it in CMDMX";
const NOT_ON_ITS_OWN: &str = "The assistant may not change the stage: press A in CMDMXVIZ";

/// VIS-32: this Mac only.
pub fn listen(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port))
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A stage change happened: save it soon and redraw.
fn touch(s: &mut Shared) {
    s.file.changed(Instant::now());
    s.generation += 1;
}

/// VIS-28: ⌘Z (`back`) or ⇧⌘Z in the window: the operator's, so no guard. False when there is
/// nothing to step.
pub fn step(shared: &Mutex<Shared>, back: bool) -> bool {
    let mut s = lock(shared);
    let stage = Arc::make_mut(&mut s.stage);
    let stepped = if back { stage.undo() } else { stage.redo() };
    if stepped {
        touch(&mut s);
    }
    stepped
}

/// VIS-60: the window's `[` / `]` and − / + buttons step the house light: no guard, no undo step.
pub fn house(shared: &Mutex<Shared>, up: bool) {
    let mut s = lock(shared);
    let now = s.stage.house();
    let next = cmdmx_scene::house_step(now, up);
    if next != now {
        Arc::make_mut(&mut s.stage).set_house(i32::from(next));
        touch(&mut s);
    }
}

/// VIS-83: the window's **B** switches the beam quality: no undo step, kept with the stage.
pub fn quality(shared: &Mutex<Shared>) {
    let mut s = lock(shared);
    let next = s.stage.quality().other();
    Arc::make_mut(&mut s.stage).set_quality(next);
    touch(&mut s);
}

/// VIS-65: the window's **N** or the sidebar's Numbers: no undo step, kept with the stage.
pub fn numbers(shared: &Mutex<Shared>) {
    let mut s = lock(shared);
    let next = !s.stage.numbers();
    Arc::make_mut(&mut s.stage).set_numbers(next);
    touch(&mut s);
}

/// VIS-70: the window's layout and view types are kept with the stage: no undo step.
pub fn views(shared: &Mutex<Shared>, layout: ViewLayout, types: &[ViewType]) {
    let mut s = lock(shared);
    if s.stage.views() != (layout, types) {
        Arc::make_mut(&mut s.stage).set_views(layout, types);
        touch(&mut s);
    }
}

/// VIS-77: the window's `{` / `}` and − / + buttons step the haze, as the house light: no undo step.
pub fn haze(shared: &Mutex<Shared>, up: bool) {
    let mut s = lock(shared);
    let now = s.stage.haze();
    let next = cmdmx_scene::haze_step(now, up);
    if next != now {
        Arc::make_mut(&mut s.stage).set_haze(i32::from(next));
        touch(&mut s);
    }
}

/// VIS-38, VIS-42: the window's move of parts, in one undo step: the person at the screen, so no
/// guard. A refused list changes nothing.
pub fn edit_each(shared: &Mutex<Shared>, parts: Vec<Part>) -> Result<(), String> {
    let mut s = lock(shared);
    Arc::make_mut(&mut s.stage).edit_each(parts.into_iter().map(|p| (p, None)).collect())?;
    touch(&mut s);
    Ok(())
}

/// VIS-41: the window's button adds a part (a Mesh with its model's bytes): the person at the
/// screen, so no guard.
pub fn add(shared: &Mutex<Shared>, part: Part, model: Option<Vec<u8>>) -> Result<(), String> {
    let mut s = lock(shared);
    Arc::make_mut(&mut s.stage).add(part, model)?;
    touch(&mut s);
    Ok(())
}

/// VIS-41: the window's ⌫ removes parts in one undo step; no guard. A refused list changes nothing.
pub fn remove_each(shared: &Mutex<Shared>, ids: &[String]) -> Result<(), String> {
    let mut s = lock(shared);
    Arc::make_mut(&mut s.stage).remove_each(ids)?;
    touch(&mut s);
    Ok(())
}

/// VIS-33: the daemon's `snapshot` (`assistant.allowed`) or `assistant` delta (`allowed`).
pub fn assistant_allowed(text: &str) -> Option<bool> {
    let v: Value = serde_json::from_str(text).ok()?;
    match v.get("type")?.as_str()? {
        "snapshot" => v.pointer("/assistant/allowed")?.as_bool(),
        "assistant" => v.get("allowed")?.as_bool(),
        _ => None,
    }
}

/// IPC-02, as the daemon does: browsers always send an Origin header; refuse those.
#[allow(clippy::result_large_err)] // the error type is dictated by tungstenite's callback trait
fn refuse_origin(req: &Request, resp: Response) -> Result<Response, ErrorResponse> {
    if req.headers().contains_key("origin") {
        let mut refusal = ErrorResponse::new(Some("browser origins are not allowed".into()));
        *refusal.status_mut() = StatusCode::FORBIDDEN;
        return Err(refusal);
    }
    Ok(resp)
}

/// Accepts clients, one thread each; a panic in one closes it and reaches nothing else.
pub fn serve(listener: TcpListener, shared: Arc<Mutex<Shared>>, render: Render) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (shared, render) = (Arc::clone(&shared), Arc::clone(&render));
            std::thread::spawn(move || {
                if catch_unwind(AssertUnwindSafe(|| client(stream, &shared, &render))).is_err() {
                    crate::warn("scene server: client thread panicked; connection closed");
                }
            });
        }
    });
}

fn msg(kind: &str, extra: Value) -> Value {
    let mut m = json!({"v": 1, "type": kind});
    if let (Some(m), Value::Object(extra)) = (m.as_object_mut(), extra) {
        m.extend(extra);
    }
    m
}

fn text(m: &Value) -> Message {
    Message::text(m.to_string())
}

/// Sends what changed in the stage since `last` (the parts this client has seen).
fn deltas(
    ws: &mut WebSocket<TcpStream>,
    shared: &Mutex<Shared>,
    last: &mut (u64, Vec<Part>),
) -> Result<(), Error> {
    let (generation, now) = {
        let s = lock(shared);
        if s.generation == last.0 {
            return Ok(());
        }
        (s.generation, s.stage.parts().to_vec())
    };
    for p in &now {
        if !last.1.contains(p) {
            ws.send(text(&msg("part", json!({"part": p}))))?;
        }
    }
    for p in &last.1 {
        if !now.iter().any(|n| n.id == p.id) {
            ws.send(text(&msg("part_removed", json!({"id": p.id}))))?;
        }
    }
    *last = (generation, now);
    Ok(())
}

fn client(stream: TcpStream, shared: &Mutex<Shared>, render: &Render) {
    // A client that never finishes its handshake gives up its thread.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(mut ws) = tungstenite::accept_hdr(stream, refuse_origin) else {
        return;
    };
    // Short, so the loop can look for changes between messages.
    let _ = ws
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(50)));
    let mut last = {
        let s = lock(shared);
        let scene = msg(
            "scene",
            json!({"parts": s.stage.parts(), "allowed": s.allowed,
                   "file": s.file.path().map(|p| p.display().to_string())}),
        );
        if ws.send(text(&scene)).is_err() {
            return;
        }
        (s.generation, s.stage.parts().to_vec())
    };
    let mut assistant = false;
    loop {
        if deltas(&mut ws, shared, &mut last).is_err() {
            return;
        }
        match ws.read() {
            Ok(Message::Text(t)) => {
                let answer = handle(t.as_str(), &mut assistant, shared, render);
                if deltas(&mut ws, shared, &mut last).is_err() {
                    return;
                }
                if let Some(a) = answer {
                    if ws.send(text(&a)).is_err() {
                        return;
                    }
                }
            }
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
    }
}

fn error(message: impl std::fmt::Display) -> Value {
    msg("error", json!({"message": message.to_string()}))
}

fn warning(message: &str) -> Value {
    msg("warning", json!({"message": message}))
}

/// One command: its answer, `None` for `hello`.
fn handle(
    raw: &str,
    assistant: &mut bool,
    shared: &Mutex<Shared>,
    render: &Render,
) -> Option<Value> {
    let m = match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(m)) if m.get("v") == Some(&json!(1)) => m,
        _ => return Some(error("a message is a JSON object with \"v\": 1")),
    };
    let cmd = m.get("cmd").and_then(Value::as_str).unwrap_or_default();
    let reply = match cmd {
        "hello" => {
            // FIX-57: set once, kept; a later hello never unguards the connection.
            if m.get("client").and_then(Value::as_str) == Some("assistant") {
                *assistant = true;
            }
            return None;
        }
        "scene.add" | "scene.edit" | "scene.edit_each" | "scene.remove" | "scene.remove_each"
        | "scene.undo" | "scene.redo" => {
            let (allowed, inside) = {
                let s = lock(shared);
                (s.allowed, s.inside)
            };
            if *assistant && !allowed {
                return Some(warning(if inside { NOT_IN_CMDMX } else { NOT_ON_ITS_OWN }));
            }
            change(cmd, &m, shared)
        }
        "camera.view" => view_of(&m, "front").map(|v| {
            let mut s = lock(shared);
            s.view = Some(v);
            s.generation += 1;
            msg("ok", json!({}))
        }),
        "scene.snapshot" => view_of(&m, "current").and_then(|v| {
            // Not under the lock: the window needs it to answer.
            let png = render(v)?;
            Ok(msg(
                "scene.snapshot",
                json!({"png": base64::engine::general_purpose::STANDARD.encode(png)}),
            ))
        }),
        _ => Err(format!("unknown cmd {cmd:?}")),
    };
    Some(reply.unwrap_or_else(error))
}

fn view_of(m: &Map<String, Value>, default: &str) -> Result<View, String> {
    let name = m.get("view").and_then(Value::as_str).unwrap_or(default);
    View::parse(name).ok_or_else(|| format!("unknown view {name:?}"))
}

/// A Mesh's `file` is a path on this Mac: its bytes are the model.
fn model_of(part: &Part) -> Option<Vec<u8>> {
    match &part.shape {
        Shape::Mesh { file, .. } => std::fs::read(file).ok(),
        _ => None,
    }
}

/// The part `current` with the fields `given` laid over it; the rest of the part stays.
fn merged(current: Part, given: &Map<String, Value>) -> Result<Part, String> {
    let mut part = serde_json::to_value(current).map_err(|e| e.to_string())?;
    if let Some(fields) = part.as_object_mut() {
        for (k, v) in given
            .iter()
            .filter(|(k, _)| !["v", "cmd", "id"].contains(&k.as_str()))
        {
            fields.insert(k.clone(), v.clone());
        }
    }
    serde_json::from_value(part).map_err(|e| e.to_string())
}

/// The commands that change the stage; the answer is `ok` or a `warning`.
fn change(cmd: &str, m: &Map<String, Value>, shared: &Mutex<Shared>) -> Result<Value, String> {
    let id_of = || {
        let id = m.get("id").and_then(Value::as_str);
        id.map(str::to_string).ok_or("id is missing".to_string())
    };
    let mut added = None;
    match cmd {
        "scene.add" => {
            let mut part = m.get("part").cloned().ok_or("part is missing")?;
            let fields = part.as_object_mut().ok_or("part must be an object")?;
            if !fields.contains_key("id") {
                fields.insert("id".into(), json!(uuid::Uuid::new_v4().to_string()));
            }
            let part: Part = serde_json::from_value(part).map_err(|e| e.to_string())?;
            let model = model_of(&part);
            let mut s = lock(shared);
            Arc::make_mut(&mut s.stage).add(part.clone(), model)?;
            touch(&mut s);
            added = Some(part.id);
        }
        "scene.edit" => {
            let id = id_of()?;
            let current = lock(shared)
                .stage
                .parts()
                .iter()
                .find(|p| p.id == id)
                .cloned();
            let part = merged(current.ok_or(format!("no part {id} on the stage"))?, m)?;
            let model = model_of(&part);
            let mut s = lock(shared);
            Arc::make_mut(&mut s.stage).edit(part, model)?;
            touch(&mut s);
        }
        "scene.edit_each" => {
            let entries = (m.get("parts").and_then(Value::as_array)).ok_or("parts is missing")?;
            let held = lock(shared).stage.parts().to_vec();
            let mut each = Vec::new();
            for entry in entries {
                let given = entry.as_object().ok_or("each part must be an object")?;
                let id = (given.get("id").and_then(Value::as_str)).ok_or("id is missing")?;
                let current = held.iter().find(|p| p.id == id).cloned();
                let part = merged(current.ok_or(format!("no part {id} on the stage"))?, given)?;
                let model = model_of(&part);
                each.push((part, model));
            }
            let mut s = lock(shared);
            Arc::make_mut(&mut s.stage).edit_each(each)?;
            touch(&mut s);
        }
        "scene.remove_each" => {
            let ids = (m.get("ids").and_then(Value::as_array)).ok_or("ids is missing")?;
            let ids: Vec<String> = (ids.iter())
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .ok_or("each id must be a string")
                })
                .collect::<Result<_, _>>()?;
            let mut s = lock(shared);
            Arc::make_mut(&mut s.stage).remove_each(&ids)?;
            touch(&mut s);
        }
        "scene.remove" => {
            let id = id_of()?;
            let mut s = lock(shared);
            Arc::make_mut(&mut s.stage).remove(&id)?;
            touch(&mut s);
        }
        _ => {
            let back = cmd == "scene.undo";
            if !step(shared, back) {
                let what = if back { "undo" } else { "redo" };
                return Ok(warning(&format!("Nothing to {what}")));
            }
        }
    }
    Ok(msg("ok", added.map_or(json!({}), |id| json!({"id": id}))))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use crate::camera::View;
    use crate::stagefile::SAVE_AFTER;
    use crate::Shared;
    use base64::Engine;
    use cmdmx_scene::{Deck, Stage};
    use serde_json::{json, Value};
    use std::net::TcpStream;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tungstenite::client::IntoClientRequest;
    use tungstenite::{Message, WebSocket};

    type Ws = WebSocket<TcpStream>;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really a picture";
    const NOT_IN_CMDMX: &str = "The assistant may not change the stage: allow it in CMDMX";
    const NOT_ON_ITS_OWN: &str = "The assistant may not change the stage: press A in CMDMXVIZ";

    struct Server {
        port: u16,
        shared: Arc<Mutex<Shared>>,
        /// The views the test renderer was asked for.
        asked: Arc<Mutex<Vec<View>>>,
    }

    fn start_with(allowed: bool, inside: bool, picture: Result<Vec<u8>, String>) -> Server {
        let shared = Arc::new(Mutex::new(Shared {
            stage: Arc::new(Stage::v1(&Deck::default())),
            allowed,
            inside,
            ..Shared::default()
        }));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        let listener = listen(0).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            Arc::clone(&shared),
            Arc::new(move |v: View| {
                log.lock().unwrap().push(v);
                picture.clone()
            }),
        );
        Server {
            port,
            shared,
            asked,
        }
    }

    fn start(allowed: bool, inside: bool) -> Server {
        start_with(allowed, inside, Ok(PNG.to_vec()))
    }

    fn send(ws: &mut Ws, mut v: Value) {
        v["v"] = json!(1);
        ws.send(Message::text(v.to_string())).unwrap();
    }

    /// The next JSON message, `None` when none comes within the read timeout.
    fn read(ws: &mut Ws) -> Option<Value> {
        loop {
            match ws.read() {
                Ok(Message::Text(t)) => return Some(serde_json::from_str(t.as_str()).unwrap()),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    /// Connects (as an assistant when `assistant`) and returns the socket and the scene snapshot.
    fn connect(port: u16, assistant: bool) -> (Ws, Value) {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
        let scene = read(&mut ws).expect("the scene on connecting");
        if assistant {
            send(&mut ws, json!({"cmd": "hello", "client": "assistant"}));
        }
        (ws, scene)
    }

    /// Reads until an answer (`ok`, `warning`, `error` or `scene.snapshot`): the deltas before
    /// it, and the answer.
    fn answer(ws: &mut Ws) -> (Vec<Value>, Value) {
        let mut deltas = Vec::new();
        loop {
            let m = read(ws).expect("an answer");
            assert_eq!(m["v"], 1, "every message carries v 1: {m}");
            match m["type"].as_str().unwrap() {
                "ok" | "warning" | "error" | "scene.snapshot" => return (deltas, m),
                _ => deltas.push(m),
            }
        }
    }

    fn ask(ws: &mut Ws, cmd: Value) -> (Vec<Value>, Value) {
        send(ws, cmd);
        answer(ws)
    }

    /// Nothing more arrives in a short while.
    fn quiet(ws: &mut Ws) -> Option<Value> {
        ws.get_mut()
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        read(ws)
    }

    fn truss() -> Value {
        json!({"kind": "Truss", "name": "Front truss", "at": {"x": 0, "y": 0.5, "z": 4.5},
               "length": 10, "colour": "#ff0000"})
    }

    fn parts(s: &Server) -> Vec<Value> {
        let g = s.shared.lock().unwrap();
        g.stage
            .parts()
            .iter()
            .map(|p| serde_json::to_value(p).unwrap())
            .collect()
    }

    /// Adds the front truss as an allowed assistant; its id.
    fn add_truss(ws: &mut Ws) -> String {
        let (_, ok) = ask(ws, json!({"cmd": "scene.add", "part": truss()}));
        assert_eq!(ok["type"], "ok", "{ok}");
        ok["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn vis_32_a_client_gets_the_scene_on_connecting() {
        let s = start(false, true);
        let dir = std::env::temp_dir().join(format!("cmdmxviz-{}-server", std::process::id()));
        let path = dir.join("Kerk.mvr");
        {
            let mut g = s.shared.lock().unwrap();
            let g = &mut *g;
            g.file
                .open(Arc::make_mut(&mut g.stage), Some(path), &Deck::default());
        }
        let (_ws, scene) = connect(s.port, true);
        assert_eq!(scene["v"], 1);
        assert_eq!(scene["type"], "scene");
        assert_eq!(scene["allowed"], false);
        assert!(
            scene["file"].as_str().unwrap().ends_with("Kerk.mvr"),
            "{scene}"
        );
        let parts = scene["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 1, "V1's deck");
        assert_eq!(parts[0]["kind"], "Deck");
        assert!(parts[0]["id"].is_string());
    }

    #[test]
    fn vis_32_a_connection_with_an_origin_is_refused() {
        let s = start(true, true);
        let mut req = format!("ws://127.0.0.1:{}/", s.port)
            .into_client_request()
            .unwrap();
        req.headers_mut()
            .insert("Origin", "http://example.com".parse().unwrap());
        let stream = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        assert!(tungstenite::client(req, stream).is_err());
    }

    #[test]
    fn vis_32_a_port_in_use_is_an_error() {
        let first = listen(0).unwrap();
        let port = first.local_addr().unwrap().port();
        assert!(listen(port).is_err());
    }

    #[test]
    fn vis_32_add_answers_the_new_id_and_a_second_client_sees_the_delta() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let generation = s.shared.lock().unwrap().generation;
        let (deltas, ok) = ask(&mut a, json!({"cmd": "scene.add", "part": truss()}));
        assert_eq!(ok["type"], "ok", "{ok}");
        let id = ok["id"].as_str().unwrap();
        assert_eq!(id.len(), 36, "a uuid the visualiser makes: {id}");
        assert!(
            deltas
                .iter()
                .any(|d| d["type"] == "part" && d["part"]["id"] == id),
            "the asker sees the delta too: {deltas:?}"
        );
        let seen = read(&mut b).unwrap();
        assert_eq!(seen["v"], 1);
        assert_eq!(seen["type"], "part");
        assert_eq!(seen["part"]["id"], id);
        assert_eq!(seen["part"]["kind"], "Truss");
        assert_eq!(seen["part"]["length"], 10.0);
        assert_eq!(parts(&s).len(), 2);
        let g = s.shared.lock().unwrap();
        assert!(g.generation > generation, "the window redraws");
        assert!(
            g.file.due(Instant::now() + SAVE_AFTER),
            "the change is saved a few seconds later"
        );
    }

    #[test]
    fn vis_32_a_refused_part_changes_nothing() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let mut bad = truss();
        bad["length"] = json!(0);
        let (_, err) = ask(&mut a, json!({"cmd": "scene.add", "part": bad}));
        assert_eq!(err["type"], "error", "{err}");
        assert!(err["message"].as_str().unwrap().contains("length"), "{err}");
        let (_, err) = ask(
            &mut a,
            json!({"cmd": "scene.add", "part": {"kind": "Blimp"}}),
        );
        assert_eq!(err["type"], "error", "{err}");
        assert_eq!(parts(&s).len(), 1);
    }

    #[test]
    fn vis_32_edit_changes_only_the_fields_given() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let id = add_truss(&mut a);
        let _ = read(&mut b);
        let (_, ok) = ask(
            &mut a,
            json!({"cmd": "scene.edit", "id": id, "at": {"x": 1, "y": 0.5, "z": 5}}),
        );
        assert_eq!(ok["type"], "ok", "{ok}");
        let p = parts(&s).into_iter().find(|p| p["id"] == id).unwrap();
        assert_eq!(p["at"]["z"], 5.0);
        assert_eq!(p["length"], 10.0, "kept");
        assert_eq!(p["colour"], "#ff0000", "kept");
        assert_eq!(p["name"], "Front truss", "kept");
        let seen = read(&mut b).unwrap();
        assert_eq!(seen["type"], "part");
        assert_eq!(seen["part"]["at"]["z"], 5.0);

        let (_, err) = ask(&mut a, json!({"cmd": "scene.edit", "id": id, "length": 0}));
        assert_eq!(err["type"], "error", "{err}");
        let (_, err) = ask(
            &mut a,
            json!({"cmd": "scene.edit", "id": "no-such", "length": 2}),
        );
        assert_eq!(err["type"], "error", "{err}");
        let p = parts(&s).into_iter().find(|p| p["id"] == id).unwrap();
        assert_eq!(p["length"], 10.0, "a refused edit changes nothing");
    }

    #[test]
    fn vis_32_remove_sends_part_removed() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let id = add_truss(&mut a);
        let _ = read(&mut b);
        let (_, ok) = ask(&mut a, json!({"cmd": "scene.remove", "id": id}));
        assert_eq!(ok["type"], "ok", "{ok}");
        let seen = read(&mut b).unwrap();
        assert_eq!(seen, json!({"v": 1, "type": "part_removed", "id": id}));
        assert_eq!(parts(&s).len(), 1);
        let (_, err) = ask(&mut a, json!({"cmd": "scene.remove", "id": id}));
        assert_eq!(err["type"], "error", "{err}");
    }

    #[test]
    fn vis_32_undo_and_redo_step_through_the_changes() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let id = add_truss(&mut a);
        let _ = read(&mut b);
        let (_, ok) = ask(&mut a, json!({"cmd": "scene.undo"}));
        assert_eq!(ok["type"], "ok", "{ok}");
        assert_eq!(parts(&s).len(), 1);
        assert_eq!(
            read(&mut b).unwrap(),
            json!({"v": 1, "type": "part_removed", "id": id})
        );
        let (_, ok) = ask(&mut a, json!({"cmd": "scene.redo"}));
        assert_eq!(ok["type"], "ok", "{ok}");
        assert_eq!(parts(&s).len(), 2);
        let seen = read(&mut b).unwrap();
        assert_eq!(
            (seen["type"].as_str(), &seen["part"]["id"]),
            (Some("part"), &json!(id))
        );
        let (_, more) = ask(&mut a, json!({"cmd": "scene.redo"}));
        assert_eq!(more["type"], "warning", "nothing to redo: {more}");
        assert!(
            s.shared
                .lock()
                .unwrap()
                .file
                .due(Instant::now() + SAVE_AFTER),
            "undo is saved like any change"
        );
    }

    #[test]
    fn vis_32_camera_view_moves_the_windows_camera() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (_, ok) = ask(&mut a, json!({"cmd": "camera.view", "view": "top"}));
        assert_eq!(ok["type"], "ok", "{ok}");
        assert_eq!(s.shared.lock().unwrap().view, Some(View::Top));
        let (_, err) = ask(&mut a, json!({"cmd": "camera.view", "view": "sideways"}));
        assert_eq!(err["type"], "error", "{err}");
        assert_eq!(s.shared.lock().unwrap().view, Some(View::Top));
    }

    #[test]
    fn vis_32_a_message_without_v_1_or_an_unknown_cmd_is_an_error() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        a.send(Message::text(r#"{"cmd":"scene.undo"}"#)).unwrap();
        let (_, err) = answer(&mut a);
        assert_eq!(err["type"], "error", "{err}");
        a.send(Message::text("not json")).unwrap();
        let (_, err) = answer(&mut a);
        assert_eq!(err["type"], "error", "{err}");
        let (_, err) = ask(&mut a, json!({"cmd": "no.such"}));
        assert_eq!(err["type"], "error", "{err}");
        assert!(
            err["message"].as_str().unwrap().contains("no.such"),
            "{err}"
        );
    }

    #[test]
    fn vis_33_inside_cmdmx_a_change_waits_for_the_daemons_allow() {
        let s = start(false, true);
        let (mut a, _) = connect(s.port, true);
        for cmd in [
            json!({"cmd": "scene.add", "part": truss()}),
            json!({"cmd": "scene.undo"}),
            json!({"cmd": "scene.remove", "id": "5d0c7a1e-3b2f-4c68-9e14-7a8b6f2d0c35"}),
        ] {
            let (_, w) = ask(&mut a, cmd);
            assert_eq!(
                w,
                json!({"v": 1, "type": "warning", "message": NOT_IN_CMDMX})
            );
        }
        assert_eq!(parts(&s).len(), 1, "nothing changed");
        // Reading, the camera and the picture are always allowed.
        let (_, ok) = ask(&mut a, json!({"cmd": "camera.view", "view": "front"}));
        assert_eq!(ok["type"], "ok", "{ok}");
        let (_, pic) = ask(&mut a, json!({"cmd": "scene.snapshot"}));
        assert_eq!(pic["type"], "scene.snapshot", "{pic}");
        s.shared.lock().unwrap().allowed = true;
        add_truss(&mut a);
        assert_eq!(parts(&s).len(), 2);
    }

    #[test]
    fn vis_33_on_its_own_the_refusal_says_press_a() {
        let s = start(false, false);
        let (mut a, _) = connect(s.port, true);
        let (_, w) = ask(&mut a, json!({"cmd": "scene.add", "part": truss()}));
        assert_eq!(
            w,
            json!({"v": 1, "type": "warning", "message": NOT_ON_ITS_OWN})
        );
        s.shared.lock().unwrap().allowed = true;
        add_truss(&mut a);
    }

    #[test]
    fn vis_33_a_second_hello_does_not_unguard_an_assistant() {
        let s = start(false, true);
        let (mut a, _) = connect(s.port, true);
        for hello in [
            json!({"cmd": "hello", "client": "app"}),
            json!({"cmd": "hello"}),
        ] {
            send(&mut a, hello);
            let (_, w) = ask(&mut a, json!({"cmd": "scene.add", "part": truss()}));
            assert_eq!(
                w,
                json!({"v": 1, "type": "warning", "message": NOT_IN_CMDMX})
            );
        }
        assert_eq!(parts(&s).len(), 1, "nothing changed");
    }

    #[test]
    fn vis_33_a_client_that_is_no_assistant_is_not_guarded() {
        let s = start(false, true);
        let (mut b, _) = connect(s.port, false);
        add_truss(&mut b);
        assert_eq!(parts(&s).len(), 2);
    }

    #[test]
    fn vis_33_the_daemons_assistant_state_sets_allowed() {
        let snap = r#"{"v":1,"type":"snapshot","assistant":{"allowed":true,"connected":1}}"#;
        assert_eq!(assistant_allowed(snap), Some(true));
        let delta = r#"{"v":1,"type":"assistant","allowed":false,"connected":0}"#;
        assert_eq!(assistant_allowed(delta), Some(false));
        assert_eq!(assistant_allowed(r#"{"v":1,"type":"programmer"}"#), None);
        assert_eq!(assistant_allowed("not json"), None);
    }

    #[test]
    fn vis_28_cmd_z_and_shift_cmd_z_step_the_stage() {
        let s = start(false, true);
        let (mut b, _) = connect(s.port, false);
        let id = add_truss(&mut b);
        // The window's keys are the operator's: no guard.
        assert!(step(&s.shared, true), "⌘Z");
        assert_eq!(parts(&s).len(), 1);
        assert_eq!(
            read(&mut b).unwrap(),
            json!({"v": 1, "type": "part_removed", "id": id}),
            "a client sees the window's undo"
        );
        assert!(step(&s.shared, false), "⇧⌘Z");
        assert_eq!(parts(&s).len(), 2);
        assert!(!step(&s.shared, false), "nothing to redo");
        assert!(step(&s.shared, true));
        assert!(!step(&s.shared, true), "nothing to undo");
        assert!(s
            .shared
            .lock()
            .unwrap()
            .file
            .due(Instant::now() + SAVE_AFTER));
    }

    #[test]
    fn vis_34_the_picture_goes_only_to_the_asker() {
        let s = start(false, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, true);
        let (_, pic) = ask(&mut a, json!({"cmd": "scene.snapshot"}));
        assert_eq!(
            pic,
            json!({"v": 1, "type": "scene.snapshot",
                   "png": base64::engine::general_purpose::STANDARD.encode(PNG)})
        );
        let (_, _) = ask(&mut a, json!({"cmd": "scene.snapshot", "view": "top"}));
        assert_eq!(*s.asked.lock().unwrap(), vec![View::Current, View::Top]);
        assert_eq!(quiet(&mut b), None, "the other client gets nothing");
        let (_, err) = ask(&mut a, json!({"cmd": "scene.snapshot", "view": "sideways"}));
        assert_eq!(err["type"], "error", "{err}");
    }

    #[test]
    fn vis_34_a_picture_that_cannot_be_made_is_an_error() {
        let s = start_with(true, true, Err("no window to render".into()));
        let (mut a, _) = connect(s.port, true);
        let (_, err) = ask(&mut a, json!({"cmd": "scene.snapshot", "view": "front"}));
        assert_eq!(err["type"], "error", "{err}");
        assert!(
            err["message"]
                .as_str()
                .unwrap()
                .contains("no window to render"),
            "{err}"
        );
    }

    // VIS-38: `scene.edit_each`, many parts in one undo step.

    #[test]
    fn vis_38_edit_each_moves_many_parts_in_one_undo_step() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let one = add_truss(&mut a);
        let two = add_truss(&mut a);
        while read(&mut b).is_some_and(|m| m["type"] == "part") {}
        let (deltas, ok) = ask(
            &mut a,
            json!({"cmd": "scene.edit_each", "parts": [
                {"id": one, "at": {"x": 1, "y": 0.5, "z": 4.5}},
                {"id": two, "at": {"x": 2, "y": 0.5, "z": 6}, "colour": "#00ff00"}]}),
        );
        assert_eq!(ok["type"], "ok", "{ok}");
        assert_eq!(
            deltas.iter().filter(|d| d["type"] == "part").count(),
            2,
            "{deltas:?}"
        );
        let now = parts(&s);
        let of = |id: &str| now.iter().find(|p| p["id"] == id).unwrap().clone();
        assert_eq!(of(&one)["at"]["x"], 1.0);
        assert_eq!(of(&one)["length"], 10.0, "the fields not given stay");
        assert_eq!(of(&two)["at"]["z"], 6.0);
        assert_eq!(of(&two)["colour"], "#00ff00");
        assert_eq!(
            read(&mut b).unwrap()["type"],
            "part",
            "another client sees it"
        );
        let (_, ok) = ask(&mut a, json!({"cmd": "scene.undo"}));
        assert_eq!(ok["type"], "ok");
        let back = parts(&s);
        let of = |id: &str| back.iter().find(|p| p["id"] == id).unwrap().clone();
        assert_eq!(of(&one)["at"]["x"], 0.0, "one undo takes both back");
        assert_eq!(of(&two)["at"]["z"], 4.5);
    }

    #[test]
    fn vis_38_edit_each_refuses_the_whole_list() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let one = add_truss(&mut a);
        let before = parts(&s);
        let (_, refused) = ask(
            &mut a,
            json!({"cmd": "scene.edit_each", "parts": [
                {"id": one, "at": {"x": 1, "y": 0.5, "z": 4.5}},
                {"id": one, "length": 0}]}),
        );
        assert_eq!(refused["type"], "error", "{refused}");
        let (_, unknown) = ask(
            &mut a,
            json!({"cmd": "scene.edit_each", "parts": [{"id": "no-such-part", "at": {"x": 1, "y": 0, "z": 0}}]}),
        );
        assert_eq!(unknown["type"], "error", "{unknown}");
        let (_, missing) = ask(&mut a, json!({"cmd": "scene.edit_each"}));
        assert_eq!(missing["type"], "error", "{missing}");
        assert_eq!(parts(&s), before, "nothing changed");
    }

    #[test]
    fn vis_38_edit_each_follows_the_assistants_guard() {
        let s = start(false, true);
        let id = s.shared.lock().unwrap().stage.parts()[0].id.clone();
        let (mut a, _) = connect(s.port, true);
        let (_, refused) = ask(
            &mut a,
            json!({"cmd": "scene.edit_each", "parts": [{"id": id, "at": {"x": 1, "y": 0, "z": -0.6}}]}),
        );
        assert_eq!(refused["type"], "warning");
        assert_eq!(refused["message"], NOT_IN_CMDMX);
    }

    // VIS-42: the person at the screen always edits the stage.

    #[test]
    fn vis_42_the_window_moves_parts_while_the_assistant_may_not() {
        let s = start(false, true);
        let mut deck = s.shared.lock().unwrap().stage.parts()[0].clone();
        let generation = s.shared.lock().unwrap().generation;
        deck.at.x = 2.0;
        edit_each(&s.shared, vec![deck]).unwrap();
        {
            let g = s.shared.lock().unwrap();
            assert_eq!(g.stage.parts()[0].at.x, 2.0);
            assert!(g.generation > generation, "the window redraws");
            assert!(g.file.pending(), "and the stage is saved soon");
        }
        assert!(step(&s.shared, true), "⌘Z takes the move back");
        assert_eq!(s.shared.lock().unwrap().stage.parts()[0].at.x, 0.0);
    }

    // VIS-41: `scene.remove_each`, many parts in one undo step; the window's buttons and ⌫.

    #[test]
    fn vis_41_remove_each_removes_many_parts_in_one_undo_step() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let (mut b, _) = connect(s.port, false);
        let one = add_truss(&mut a);
        let two = add_truss(&mut a);
        while read(&mut b).is_some_and(|m| m["type"] == "part") {}
        let before = parts(&s);
        let (deltas, ok) = ask(
            &mut a,
            json!({"cmd": "scene.remove_each", "ids": [one, two]}),
        );
        assert_eq!(ok["type"], "ok", "{ok}");
        let removed: Vec<_> = (deltas.iter())
            .filter(|d| d["type"] == "part_removed")
            .map(|d| d["id"].clone())
            .collect();
        assert_eq!(removed, [json!(one), json!(two)], "{deltas:?}");
        assert_eq!(parts(&s).len(), before.len() - 2);
        assert_eq!(
            read(&mut b).unwrap()["type"],
            "part_removed",
            "another client sees it"
        );
        let (_, ok) = ask(&mut a, json!({"cmd": "scene.undo"}));
        assert_eq!(ok["type"], "ok");
        assert_eq!(parts(&s), before, "one undo brings both back");
    }

    #[test]
    fn vis_41_remove_each_refuses_the_whole_list() {
        let s = start(true, true);
        let (mut a, _) = connect(s.port, true);
        let one = add_truss(&mut a);
        let before = parts(&s);
        for bad in [
            json!({"cmd": "scene.remove_each", "ids": [one, "no-such-part"]}),
            json!({"cmd": "scene.remove_each", "ids": []}),
            json!({"cmd": "scene.remove_each"}),
            json!({"cmd": "scene.remove_each", "ids": [7]}),
        ] {
            let (_, refused) = ask(&mut a, bad.clone());
            assert_eq!(refused["type"], "error", "{bad}: {refused}");
        }
        assert_eq!(parts(&s), before, "nothing changed");
    }

    #[test]
    fn vis_41_remove_each_follows_the_assistants_guard() {
        let s = start(false, true);
        let id = s.shared.lock().unwrap().stage.parts()[0].id.clone();
        let (mut a, _) = connect(s.port, true);
        let (_, refused) = ask(&mut a, json!({"cmd": "scene.remove_each", "ids": [id]}));
        assert_eq!(refused["type"], "warning");
        assert_eq!(refused["message"], NOT_IN_CMDMX);
        assert_eq!(s.shared.lock().unwrap().stage.parts().len(), 1);
    }

    #[test]
    fn vis_41_the_window_adds_and_removes_parts_while_the_assistant_may_not() {
        let s = start(false, true);
        let generation = s.shared.lock().unwrap().generation;
        let part = cmdmx_scene::new_part(
            "Truss",
            "00000000-0000-4000-8000-000000000041".into(),
            [0.0; 3],
        )
        .unwrap();
        add(&s.shared, part.clone(), None).unwrap();
        {
            let g = s.shared.lock().unwrap();
            assert_eq!(g.stage.parts().len(), 2);
            assert!(g.generation > generation, "the window redraws");
            assert!(g.file.pending(), "and the stage is saved soon");
        }
        let deck = s.shared.lock().unwrap().stage.parts()[0].id.clone();
        remove_each(&s.shared, &[deck, part.id.clone()]).unwrap();
        assert!(s.shared.lock().unwrap().stage.parts().is_empty());
        assert!(remove_each(&s.shared, &["no-such-part".into()]).is_err());
        assert!(step(&s.shared, true), "⌘Z: one step");
        assert_eq!(s.shared.lock().unwrap().stage.parts().len(), 2);
    }
}
