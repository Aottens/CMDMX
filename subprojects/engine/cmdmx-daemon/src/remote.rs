//! RMT-01..08: the remote. A listener on every interface (a phone on the Wi-Fi), a login with a
//! salted password hash, and a WebSocket per phone that gets the patch and may rename and move
//! fixtures and ask for Highlight. The password is hashed on the app's client thread and never
//! reaches the tick; the tick only drains channels and `try_send`s, so a silent phone costs
//! nothing (IPC-07). RMT-17..19, 26, 29: the same listener serves a second page, the Easy page
//! for a tablet, with its own switch, password and token; each page is a `Door`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{ErrorKind, Read};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use cmdmx_core::engine::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tungstenite::handshake::server::{ErrorResponse, Request as WsRequest, Response};
use tungstenite::http::StatusCode;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error as WsError, Message, WebSocket};

use crate::easy_feed::{EasyFeed, View};
use crate::ipc::{self, Command, PROTOCOL};

/// RMT-01: the port until the app sets another.
pub const DEFAULT_PORT: u16 = 7320;
/// IPC-07: messages a phone may have queued before it is dropped.
const QUEUE: usize = 64;
/// RMT-02: PBKDF2-HMAC-SHA256 rounds.
// ponytail: enough for a hash at rest on the owner's Mac; raise it if `state.json` ever leaves it.
const ROUNDS: u32 = 20_000;
/// RMT-05: wrong logins from one address before it is refused.
const MAX_TRIES: u32 = 5;
const LOCK_OUT: Duration = Duration::from_secs(30);
/// RMT-03: the whole HTTP head must arrive within this.
const HEAD_DEADLINE: Duration = Duration::from_secs(2);
/// A connection that has not logged in by now is closed.
pub(crate) const LOGIN_WAIT: Duration = Duration::from_secs(10);
/// RMT-02: the addresses shown in the app are looked up at most this often.
pub(crate) const ADDRESSES_EVERY: Duration = Duration::from_secs(2);
/// RMT-04: bumped by every `remote.set_login` the moment it arrives, before the (slow) hashing, so
/// the tokens and phones of the old login are dead at once and not only when the tick restarts.
/// RMT-17: one counter per page, so a new Easy password does not close the phones.
static PATCH_GENERATION: AtomicU64 = AtomicU64::new(0);
static EASY_GENERATION: AtomicU64 = AtomicU64::new(0);
/// RMT-26: Easy clients at once.
const EASY_MAX: usize = 8;
/// RMT-20: an Easy client is sent a beat this often, may answer a command with one sent within
/// the window, and is closed after this much silence.
const BEAT_EVERY: Duration = Duration::from_secs(1);
const BEAT_WINDOW: Duration = Duration::from_secs(3);
const SILENCE: Duration = Duration::from_secs(10);
/// RMT-20: one counter for the whole process, so a number of an earlier connection is never valid
/// on a new one.
static BEAT: AtomicU64 = AtomicU64::new(0);
const LATE: &str = "Too late, tap again";
/// RMT-19: the largest WebSocket message and frame; the commands are tiny and a login is not
/// needed to send one.
const MAX_MESSAGE: usize = 64 * 1024;
const WRONG: &str = "Wrong username or password";
pub(crate) const TOO_MANY: &str = "Too many tries, wait 30 s";

/// RMT-09: the phone page, style and script inline, built into the binary.
const PAGE: &str = include_str!("remote.html");
/// RMT-17, 22: the Easy page; `{{VERSION}}` is filled in when it is served (RMT-28).
const EASY_PAGE: &str = include_str!("easy_remote.html");
/// RMT-28: the home-screen icon, 180 x 180.
const EASY_ICON: &[u8] = include_bytes!("easy_icon.png");

/// RMT-17: the two pages of the remote listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Patch,
    Easy,
}

impl Page {
    fn other(self) -> Page {
        match self {
            Page::Patch => Page::Easy,
            Page::Easy => Page::Patch,
        }
    }
}

fn generation(page: Page) -> &'static AtomicU64 {
    match page {
        Page::Patch => &PATCH_GENERATION,
        Page::Easy => &EASY_GENERATION,
    }
}

/// RMT-02: a login as it is kept: username, salt and hash, never the password.
#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub username: String,
    pub salt: [u8; 16],
    pub hash: [u8; 32],
}

/// What the app asks of the remote, after hashing (`Event::Remote`). A missing `port` keeps the
/// running listener's (RMT-17).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Set {
        page: Page,
        login: Login,
        port: Option<u16>,
    },
    Off(Page),
}

/// From a phone's thread to the tick.
// ponytail: one short-lived event per phone command; box `Command` if it grows again.
#[allow(clippy::large_enum_variant)]
pub enum RemoteEvent {
    /// A phone logged in; the tick queues the snapshot first (RMT-06). An Easy client gets no
    /// patch snapshot (RMT-19).
    Connected(SyncSender<String>, Page),
    /// RMT-07: an allowed command; warnings go to `reply` as well as to the app.
    Command {
        cmd: Command,
        reply: SyncSender<String>,
        /// RMT-20: the view an Easy client tapped on; `None` for a phone.
        rev: Option<u64>,
    },
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| format!("Remote: no random bytes for the login: {e}"))?;
    Ok(bytes)
}

pub(crate) fn hash(password: &str, salt: &[u8; 16]) -> [u8; 32] {
    pbkdf2::pbkdf2_hmac_array::<sha2::Sha256, 32>(password.as_bytes(), salt, ROUNDS)
}

/// RMT-02: a new salt every time, so the same password never gives the same hash twice.
pub fn hash_login(page: Page, username: &str, password: &str) -> Result<Login, String> {
    let salt = random::<16>()?;
    generation(page).fetch_add(1, Ordering::SeqCst);
    Ok(Login {
        username: username.to_string(),
        salt,
        hash: hash(password, &salt),
    })
}

/// RMT-18: the Easy token is derived from the stored hash, so it survives a restart without being
/// saved and dies with the password (every `remote.set_easy` makes a new salt). The hash itself
/// never leaves the daemon.
fn easy_token(hash: &[u8; 32]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"cmdmx-easy-token-v1");
    digest.update(hash);
    hex(digest.finalize().as_slice())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let mut out = [0u8; N];
    if text.len() != 2 * N || !text.is_ascii() {
        return None;
    }
    for (slot, pair) in out.iter_mut().zip(text.as_bytes().chunks(2)) {
        *slot = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

/// Equal without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// RMT-04, 05: what the phone threads of one listener share. A new login makes a new one, so the
/// old tokens die with it. Only phone threads lock it, never the tick.
pub(crate) struct Auth {
    username: String,
    salt: [u8; 16],
    hash: [u8; 32],
    tokens: HashSet<String>,
    /// RMT-18: the Easy page's one token, derived from the hash.
    fixed: Option<String>,
    /// Wrong tries per address, and until when it is refused.
    tries: HashMap<IpAddr, (u32, Option<Instant>)>,
}

impl Auth {
    pub(crate) fn new(login: &Login) -> Auth {
        Auth {
            username: login.username.clone(),
            salt: login.salt,
            hash: login.hash,
            tokens: HashSet::new(),
            fixed: None,
            tries: HashMap::new(),
        }
    }

    /// The token for a right login, else the text to answer with.
    pub(crate) fn login(
        &mut self,
        ip: IpAddr,
        who: &Credentials,
        now: Instant,
    ) -> Result<String, &'static str> {
        let entry = self.tries.entry(ip).or_default();
        match entry.1 {
            Some(until) if now < until => return Err(TOO_MANY),
            Some(_) => *entry = (0, None),
            None => {}
        }
        let token = match who {
            Credentials::Password { username, password } => {
                let right =
                    *username == self.username && same(&hash(password, &self.salt), &self.hash);
                match (&self.fixed, right) {
                    (Some(fixed), true) => Some(fixed.clone()),
                    (None, true) => random::<16>().ok().map(|t| hex(&t)),
                    (_, false) => None,
                }
            }
            Credentials::Token(token) => match &self.fixed {
                Some(fixed) => same(fixed.as_bytes(), token.as_bytes()).then(|| token.clone()),
                None => self.tokens.contains(token).then(|| token.clone()),
            },
        };
        let entry = self.tries.entry(ip).or_default();
        let Some(token) = token else {
            entry.0 += 1;
            if entry.0 >= MAX_TRIES {
                entry.1 = Some(now + LOCK_OUT);
            }
            return Err(WRONG);
        };
        self.tries.remove(&ip);
        self.tokens.insert(token.clone());
        Ok(token)
    }
}

pub(crate) enum Credentials {
    Password { username: String, password: String },
    Token(String),
}

/// RMT-04, 18: the first message of a client and the page it is for, `None` when it is anything
/// else. No `page` is the patch login; `"easy"` is `{password}` or `{token}`; any other `page`,
/// of any type, is not a login.
fn credentials(text: &str) -> Option<(Page, Credentials)> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("v")?.as_u64()? != PROTOCOL || v.get("cmd")?.as_str()? != "login" {
        return None;
    }
    let page = match v.get("page") {
        None => Page::Patch,
        Some(Value::String(p)) if p == "easy" => Page::Easy,
        Some(_) => return None,
    };
    let text = |key: &str| v.get(key)?.as_str().map(String::from);
    let who = match (text("token"), page) {
        (Some(token), _) => Credentials::Token(token),
        (None, Page::Patch) => Credentials::Password {
            username: text("username")?,
            password: text("password")?,
        },
        (None, Page::Easy) => Credentials::Password {
            username: String::new(),
            password: text("password")?,
        },
    };
    Some((page, who))
}

/// RMT-03: whether a WebSocket upgrade may go ahead: exactly `/ws`, and an `Origin` that is the
/// page's own (`http://<Host>`), with `Host` on this listener's port and a name that is an
/// address literal, `localhost` or `*.local` (so a rebound DNS name does not pass).
fn origin_allowed(path: &str, host: Option<&str>, origin: Option<&str>, port: u16) -> bool {
    let (Some(host), Some(origin)) = (host, origin) else {
        return false;
    };
    let Some((name, host_port)) = host.rsplit_once(':') else {
        return false;
    };
    let literal = name.trim_start_matches('[').trim_end_matches(']');
    path == "/ws"
        && host_port == port.to_string()
        && origin == format!("http://{host}")
        && (literal.parse::<IpAddr>().is_ok()
            || name.eq_ignore_ascii_case("localhost")
            || name.to_ascii_lowercase().ends_with(".local"))
}

#[allow(clippy::result_large_err)] // the error type is dictated by tungstenite's callback trait
fn check_origin(port: u16, req: &WsRequest, resp: Response) -> Result<Response, ErrorResponse> {
    let header = |name: &str| req.headers().get(name).and_then(|v| v.to_str().ok());
    if origin_allowed(req.uri().path(), header("host"), header("origin"), port) {
        return Ok(resp);
    }
    let mut refusal = ErrorResponse::new(Some("not allowed".into()));
    *refusal.status_mut() = StatusCode::FORBIDDEN;
    Err(refusal)
}

/// RMT-17: one page that is on: its logins, tokens and tries, its clients, and whether it is
/// still open. A new login makes a new door, so the old tokens die with it.
struct Door {
    page: Page,
    auth: Mutex<Auth>,
    open: AtomicBool,
    clients: AtomicUsize,
    /// This page's generation counter when the door was made.
    generation: u64,
}

impl Door {
    fn new(page: Page, login: &Login) -> Door {
        let mut auth = Auth::new(login);
        if page == Page::Easy {
            auth.fixed = Some(easy_token(&login.hash));
        }
        Door {
            page,
            auth: Mutex::new(auth),
            open: AtomicBool::new(true),
            clients: AtomicUsize::new(0),
            generation: generation(page).load(Ordering::SeqCst),
        }
    }

    /// Turned off or replaced, or a newer login has been set for this page: its tokens and
    /// clients are dead.
    fn closed(&self) -> bool {
        !self.open.load(Ordering::Relaxed)
            || generation(self.page).load(Ordering::SeqCst) != self.generation
    }

    fn login(&self, ip: IpAddr, who: &Credentials) -> Result<String, &'static str> {
        match self.auth.lock() {
            Ok(mut auth) => auth.login(ip, who, Instant::now()),
            Err(_) => Err(WRONG),
        }
    }
}

/// The doors of the pages that are on. They live in `Remote` and outlive a listener restart.
#[derive(Default)]
struct Doors {
    patch: Option<Arc<Door>>,
    easy: Option<Arc<Door>>,
}

impl Doors {
    fn slot_ref(&self, page: Page) -> &Option<Arc<Door>> {
        match page {
            Page::Patch => &self.patch,
            Page::Easy => &self.easy,
        }
    }

    fn slot(&mut self, page: Page) -> &mut Option<Arc<Door>> {
        match page {
            Page::Patch => &mut self.patch,
            Page::Easy => &mut self.easy,
        }
    }
}

/// The door of a page that is on, cloned out under a short read lock.
fn door(doors: &RwLock<Doors>, page: Page) -> Option<Arc<Door>> {
    doors.read().ok()?.slot_ref(page).clone()
}

/// An event from a client's thread, with the door it came through: the tick drops it when that
/// door was closed meanwhile (a tap that raced `remote.easy_off`).
type Tagged = (Arc<Door>, RemoteEvent);

/// What the threads of one listener share.
#[derive(Clone)]
struct Shared {
    doors: Arc<RwLock<Doors>>,
    events: Sender<Tagged>,
    stop: Arc<AtomicBool>,
    port: u16,
}

impl Shared {
    /// A client thread clones the door out under a short read lock and never holds the lock while
    /// it hashes or does I/O, so the tick, which takes the write lock to swap a door, never waits
    /// for a password hash.
    fn door(&self, page: Page) -> Option<Arc<Door>> {
        door(&self.doors, page)
    }
}

/// Counts a client of a door while its thread lives, however it ends.
struct Counted(Arc<Door>);

impl Counted {
    /// RMT-26: `None` when an Easy page already has its 8; checked and taken in one step.
    fn new(door: &Arc<Door>) -> Option<Counted> {
        let max = if door.page == Page::Easy {
            EASY_MAX
        } else {
            usize::MAX
        };
        let mut n = door.clients.load(Ordering::Relaxed);
        loop {
            if n >= max {
                return None;
            }
            match door
                .clients
                .compare_exchange_weak(n, n + 1, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => break,
                Err(now) => n = now,
            }
        }
        Some(Counted(Arc::clone(door)))
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.clients.fetch_sub(1, Ordering::Relaxed);
    }
}

/// RMT-03: the request head, peeked (so a WebSocket handshake can still read it) until its blank
/// line; `None` when it is too long, too slow or not coming.
fn peek_head(stream: &TcpStream) -> Option<Vec<u8>> {
    let started = Instant::now();
    let mut buf = [0u8; 8192];
    while started.elapsed() < HEAD_DEADLINE {
        match stream.peek(&mut buf) {
            Ok(0) => return None,
            Ok(n) => {
                let seen = buf.get(..n)?;
                if let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                    return seen.get(..end + 4).map(<[u8]>::to_vec);
                }
                if n == buf.len() {
                    return None;
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return None,
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

/// RMT-28: every answer is `no-store`, so a page is never older than the engine.
fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) {
    use std::io::Write;
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body));
}

/// RMT-03, 17, 29: one connection from a local address (a public one is dropped unread): the
/// patch page on `GET /` and the Easy page on `GET /easy` (and its icon) while each is on, a 404
/// elsewhere, a WebSocket on an upgrade.
#[allow(clippy::result_large_err)] // the handshake callback's error type is tungstenite's
fn serve_connection(mut stream: TcpStream, ip: IpAddr, shared: &Shared) {
    if !crate::link::local_peer(ip) {
        return;
    }
    // The listener is non-blocking, and on macOS an accepted socket inherits that.
    if stream.set_nonblocking(false).is_err()
        || stream
            .set_read_timeout(Some(Duration::from_millis(50)))
            .is_err()
        || stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .is_err()
    {
        return;
    }
    let Some(head) = peek_head(&stream) else {
        return;
    };
    let text = String::from_utf8_lossy(&head);
    let mut lines = text.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (request.next(), request.next());
    let upgrade = lines.any(|l| {
        l.split_once(':').is_some_and(|(k, v)| {
            k.eq_ignore_ascii_case("upgrade") && v.trim().eq_ignore_ascii_case("websocket")
        })
    });
    if upgrade {
        let port = shared.port;
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        if let Ok(ws) = tungstenite::accept_hdr_with_config(
            stream,
            |r: &WsRequest, resp: Response| check_origin(port, r, resp),
            Some(config),
        ) {
            serve_phone(ws, ip, shared);
        }
        return;
    }
    // Take the head off the socket, so closing it does not reset the answer away.
    let mut taken = vec![0u8; head.len()];
    if stream.read_exact(&mut taken).is_err() {
        return;
    }
    match (method, path) {
        (Some("GET"), Some("/")) if shared.door(Page::Patch).is_some() => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            PAGE.as_bytes(),
        ),
        (Some("GET"), Some("/easy")) if shared.door(Page::Easy).is_some() => {
            let page = EASY_PAGE.replace("{{VERSION}}", env!("CARGO_PKG_VERSION"));
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                page.as_bytes(),
            )
        }
        (Some("GET"), Some("/easy/icon.png")) if shared.door(Page::Easy).is_some() => {
            respond(&mut stream, "200 OK", "image/png", EASY_ICON)
        }
        _ => respond(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not found",
        ),
    }
}

/// RMT-28: an Easy login's answer also names the engine's version.
fn login_reply(token: Result<&str, &str>, page: Page) -> Message {
    let v = match token {
        Ok(t) if page == Page::Easy => {
            json!({"v": PROTOCOL, "type": "login", "token": t, "version": env!("CARGO_PKG_VERSION")})
        }
        Ok(t) => json!({"v": PROTOCOL, "type": "login", "token": t}),
        Err(e) => json!({"v": PROTOCOL, "type": "login", "error": e}),
    };
    Message::text(v.to_string())
}

/// RMT-07: `remote.highlight` is the phone's own; everything else goes through the app's parser.
fn parse_phone_command(text: &str) -> Result<Command, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("bad JSON: {e}"))?;
    if v.get("cmd").and_then(Value::as_str) != Some("remote.highlight") {
        return ipc::parse_command(text);
    }
    let id = match v.get("id") {
        Some(Value::Null) => None,
        Some(n) => Some(
            n.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("missing or invalid \"id\"")?,
        ),
        None => return Err("missing or invalid \"id\"".into()),
    };
    Ok(Command::RemoteHighlight { id })
}

pub(crate) fn is_idle(e: &WsError) -> bool {
    matches!(e, WsError::Io(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// RMT-19: whether a page's client may send this command; the Easy page is an allow-list.
fn allowed(page: Page, cmd: &Command) -> bool {
    match page {
        Page::Patch => matches!(
            cmd,
            Command::PatchMove { .. }
                | Command::PatchName { .. }
                | Command::PatchPark { .. }
                | Command::PatchUnpark { .. }
                | Command::RemoteHighlight { .. }
        ),
        Page::Easy => matches!(cmd, Command::EasyTap { .. } | Command::EasyLevel { .. }),
    }
}

/// RMT-19: an Easy client's message: `None` for a right `beat` answer, else the command.
fn easy_command(text: &str) -> Result<Option<Command>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("bad JSON: {e}"))?;
    if v.get("cmd").and_then(Value::as_str) != Some("beat") {
        return parse_phone_command(text).map(Some);
    }
    match (v.get("v").and_then(Value::as_u64), v.get("n")) {
        (Some(PROTOCOL), Some(n)) if n.is_u64() => Ok(None),
        (Some(PROTOCOL), _) => Err("missing or invalid \"n\"".into()),
        _ => Err(format!(
            "missing or unsupported \"v\" (this engine speaks v{PROTOCOL})"
        )),
    }
}

/// RMT-20: an Easy command's `rev`, when its `beat` is one sent on this connection within the
/// window; `None` for a phone. The error or warning to answer with otherwise.
fn stamp(page: Page, text: &str, beats: &VecDeque<(u64, Instant)>) -> Result<Option<u64>, String> {
    if page == Page::Patch {
        return Ok(None);
    }
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let (Some(beat), Some(rev)) = (
        v.get("beat").and_then(Value::as_u64),
        v.get("rev").and_then(Value::as_u64),
    ) else {
        return Err(ipc::error("missing or invalid \"beat\" or \"rev\""));
    };
    if beats
        .iter()
        .any(|&(n, at)| n == beat && at.elapsed() <= BEAT_WINDOW)
    {
        return Ok(Some(rev));
    }
    Err(ipc::warning(
        LATE,
        &crate::shows::iso_utc(SystemTime::now()),
    ))
}

/// RMT-04, 05, 07, 18, 19, 26: the login, then the commands and the queues, in the shape of
/// `serve_client`.
fn serve_phone(mut ws: WebSocket<TcpStream>, ip: IpAddr, shared: &Shared) {
    let tcp = ws.get_mut();
    if tcp
        .set_read_timeout(Some(Duration::from_millis(20)))
        .is_err()
        || tcp.set_write_timeout(Some(Duration::from_secs(2))).is_err()
    {
        return;
    }
    let started = Instant::now();
    let (door, token) = loop {
        if shared.stop.load(Ordering::Relaxed) || started.elapsed() > LOGIN_WAIT {
            return;
        }
        match ws.read() {
            Ok(Message::Text(text)) => {
                let Some((page, who)) = credentials(text.as_str()) else {
                    return;
                };
                // RMT-18: a page that is off answers as a wrong login.
                let answer = match shared.door(page) {
                    Some(door) if !door.closed() => door.login(ip, &who).map(|t| (door, t)),
                    _ => Err(WRONG),
                };
                match answer {
                    Ok(found) => break found,
                    Err(e) => {
                        let _ = ws.send(login_reply(Err(e), page));
                        return;
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(e) if is_idle(&e) => {}
            Err(_) => return,
        }
    };
    let page = door.page;
    // RMT-26: a ninth Easy client is told so; that is no wrong try.
    let Some(_counted) = Counted::new(&door) else {
        let _ = ws.send(login_reply(Err("Too many devices"), page));
        return;
    };
    let (tx, out) = sync_channel::<String>(QUEUE);
    let (reply, replies) = sync_channel::<String>(QUEUE);
    if ws.send(login_reply(Ok(&token), page)).is_err()
        || shared
            .events
            .send((Arc::clone(&door), RemoteEvent::Connected(tx, page)))
            .is_err()
    {
        return;
    }
    // RMT-20: the beats sent lately, when the first goes out, and the last answer.
    let mut beats: VecDeque<(u64, Instant)> = VecDeque::new();
    let (mut next_beat, mut heard) = (Instant::now(), Instant::now());
    loop {
        if shared.stop.load(Ordering::Relaxed) || door.closed() {
            return;
        }
        if page == Page::Easy {
            if heard.elapsed() >= SILENCE {
                return;
            }
            if next_beat <= Instant::now() {
                let n = BEAT.fetch_add(1, Ordering::Relaxed) + 1;
                beats.retain(|(_, at)| at.elapsed() <= BEAT_WINDOW);
                beats.push_back((n, Instant::now()));
                next_beat = Instant::now() + BEAT_EVERY;
                let beat = json!({"v": PROTOCOL, "type": "beat", "n": n}).to_string();
                if ws.send(Message::text(beat)).is_err() {
                    return;
                }
            }
        }
        match ws.read() {
            Ok(Message::Text(text)) => {
                let text = text.as_str();
                let parsed = match page {
                    Page::Patch => parse_phone_command(text).map(Some),
                    Page::Easy => easy_command(text),
                };
                let answer = match parsed {
                    Ok(Some(cmd)) if allowed(page, &cmd) => match stamp(page, text, &beats) {
                        Ok(rev) => {
                            let event = RemoteEvent::Command {
                                cmd,
                                reply: reply.clone(),
                                rev,
                            };
                            if shared.events.send((Arc::clone(&door), event)).is_err() {
                                return;
                            }
                            None
                        }
                        Err(e) => Some(e),
                    },
                    // A right beat answer.
                    Ok(None) => {
                        heard = Instant::now();
                        None
                    }
                    Ok(Some(_)) => {
                        let name = serde_json::from_str::<Value>(text)
                            .ok()
                            .and_then(|v| v.get("cmd")?.as_str().map(String::from));
                        Some(ipc::error(&format!(
                            "not allowed on the remote: {}",
                            name.unwrap_or_default()
                        )))
                    }
                    Err(e) => Some(ipc::error(&e)),
                };
                if let Some(e) = answer {
                    if ws.send(Message::text(e)).is_err() {
                        return;
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(e) if is_idle(&e) => {}
            Err(_) => return,
        }
        loop {
            match out.try_recv() {
                Ok(msg) => {
                    if ws.send(Message::text(msg)).is_err() {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                // The tick dropped this phone (queue full, listener off).
                Err(TryRecvError::Disconnected) => return,
            }
        }
        while let Ok(msg) = replies.try_recv() {
            if ws.send(Message::text(msg)).is_err() {
                return;
            }
        }
    }
}

/// A running listener: what its threads share (the flag that stops it and its clients) and the
/// accept thread.
struct Listener {
    shared: Shared,
    thread: Option<JoinHandle<()>>,
}

fn listen(
    port: u16,
    doors: Arc<RwLock<Doors>>,
    events: Sender<Tagged>,
) -> Result<Listener, String> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|e| {
        if e.kind() == ErrorKind::AddrInUse {
            format!("Remote: port {port} is in use")
        } else {
            format!("Remote: cannot listen on port {port}: {e}")
        }
    })?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Remote: cannot listen on port {port}: {e}"))?;
    let shared = Shared {
        doors,
        events,
        stop: Arc::new(AtomicBool::new(false)),
        port,
    };
    let accept = shared.clone();
    let thread = std::thread::Builder::new()
        .name("remote-listener".into())
        .spawn(move || {
            while !accept.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        let shared = accept.clone();
                        // A failed spawn only loses this one connection.
                        let _ = std::thread::Builder::new()
                            .name("remote-client".into())
                            .spawn(move || {
                                // A panic closes only this phone.
                                if catch_unwind(AssertUnwindSafe(|| {
                                    serve_connection(stream, peer.ip(), &shared);
                                }))
                                .is_err()
                                {
                                    eprintln!("remote: client thread panicked; connection closed");
                                }
                            });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        })
        .map_err(|e| format!("Remote: cannot start the listener thread: {e}"))?;
    Ok(Listener {
        shared,
        thread: Some(thread),
    })
}

/// RMT-02: the Mac's IPv4 addresses that are up, loopback left out.
#[cfg(unix)]
pub(crate) fn local_addresses() -> Vec<String> {
    let mut found = Vec::new();
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `getifaddrs` fills `head` with a list that is only read here, each `ifa_addr` is
    // checked for null and for AF_INET before it is read as a `sockaddr_in`, and the list is
    // always handed back to `freeifaddrs`.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return found;
        }
        let mut at = head;
        while !at.is_null() {
            let ifa = &*at;
            let up = ifa.ifa_flags & (libc::IFF_UP as libc::c_uint) != 0;
            if up
                && !ifa.ifa_addr.is_null()
                && i32::from((*ifa.ifa_addr).sa_family) == libc::AF_INET
            {
                let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                if !ip.is_loopback() {
                    found.push(ip.to_string());
                }
            }
            at = ifa.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    found
}

#[cfg(not(unix))]
pub(crate) fn local_addresses() -> Vec<String> {
    Vec::new()
}

/// RMT-06: what a phone sees: the show, the lock, the highlighted fixture and the patch in number
/// order; `parked` as PAT-34 has it.
pub fn snapshot(engine: &Engine, show: &str, locked: bool) -> String {
    let mut fixtures: Vec<_> = engine.fixtures().collect();
    fixtures.sort_by_key(|f| (f.number, f.id));
    let fixtures: Vec<Value> = fixtures
        .into_iter()
        .map(|f| {
            let mode = engine.fixture_mode(f.id);
            json!({
                "id": f.id,
                "number": f.number,
                "name": f.name,
                "profile": f.profile,
                "mode": mode.map_or("", |m| m.name.as_str()),
                "universe": f.universe,
                "address": f.address,
                "footprint": mode.map_or(0, |m| m.footprint),
                "parked": f.parked,
            })
        })
        .collect();
    // Highlight counts as the phone's when exactly one whole fixture is selected.
    let highlight = match engine.programmer().items() {
        [one] if one.cell.is_none() && engine.highlight() => Some(one.fixture),
        _ => None,
    };
    json!({"v": PROTOCOL, "type": "snapshot", "show": show, "locked": locked,
        "highlight": highlight, "fixtures": fixtures})
    .to_string()
}

/// The tick's side of the remote: the saved logins, the doors, the running listener, the
/// clients' queues.
pub struct Remote {
    state_file: PathBuf,
    /// The patch page's login and the Easy page's, as saved; a page is on when it has a door.
    login: Option<Login>,
    easy: Option<Login>,
    /// The saved port, for when no listener runs.
    port: Option<u16>,
    doors: Arc<RwLock<Doors>>,
    listener: Option<Listener>,
    events_tx: Sender<Tagged>,
    events: Receiver<Tagged>,
    phones: Vec<SyncSender<String>>,
    /// RMT-21: Easy clients' queues; a gone tablet is dropped at the next message sent on it.
    tablets: Vec<SyncSender<String>>,
    feed: EasyFeed,
    addresses: Vec<String>,
    addresses_at: Option<Instant>,
    sent_info: Option<Value>,
    sent_snapshot: String,
    /// A login or off came in: the app hears about it even when nothing in `info` changed.
    forced: bool,
}

impl Remote {
    /// RMT-01, 17: read the `remote` key of `state.json` and, when a page was on, start the
    /// listener. The strings are warnings; a failed start leaves the saved `on` as it was.
    pub fn load(state_file: PathBuf) -> (Remote, Vec<String>) {
        let (events_tx, events) = channel();
        let mut remote = Remote {
            state_file,
            login: None,
            easy: None,
            port: None,
            doors: Arc::default(),
            listener: None,
            events_tx,
            events,
            phones: Vec::new(),
            tablets: Vec::new(),
            feed: EasyFeed::default(),
            addresses: Vec::new(),
            addresses_at: None,
            sent_info: None,
            sent_snapshot: String::new(),
            forced: false,
        };
        let saved: Option<Value> = std::fs::read_to_string(&remote.state_file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("remote").cloned());
        let mut warnings = Vec::new();
        if let Some(saved) = saved {
            let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(String::from);
            remote.login = (|| {
                Some(Login {
                    username: text(&saved, "username")?,
                    salt: unhex(&text(&saved, "salt")?)?,
                    hash: unhex(&text(&saved, "hash")?)?,
                })
            })();
            let easy = saved.get("easy").cloned().unwrap_or_default();
            remote.easy = (|| {
                Some(Login {
                    username: String::new(),
                    salt: unhex(&text(&easy, "salt")?)?,
                    hash: unhex(&text(&easy, "hash")?)?,
                })
            })();
            remote.port = saved
                .get("port")
                .and_then(Value::as_u64)
                .and_then(|p| u16::try_from(p).ok());
            let on = |v: &Value| v.get("on") == Some(&json!(true));
            for (page, was_on) in [(Page::Patch, on(&saved)), (Page::Easy, on(&easy))] {
                let login = match page {
                    Page::Patch => &remote.login,
                    Page::Easy => &remote.easy,
                };
                if let (true, Some(login)) = (was_on, login) {
                    let door = Arc::new(Door::new(page, login));
                    remote.swap(page, Some(door));
                }
            }
            if remote.door(Page::Patch).is_some() || remote.door(Page::Easy).is_some() {
                if let Err(w) = remote.bind(remote.port.unwrap_or(DEFAULT_PORT)) {
                    warnings.push(w);
                    remote.swap(Page::Patch, None);
                    remote.swap(Page::Easy, None);
                }
            }
        }
        remote.refresh(Instant::now());
        remote.sent_info = Some(remote.info());
        (remote, warnings)
    }

    fn door(&self, page: Page) -> Option<Arc<Door>> {
        door(&self.doors, page)
    }

    /// Put `door` in `page`'s place: the old one is closed, and with it that page's clients.
    fn swap(&mut self, page: Page, door: Option<Arc<Door>>) {
        if let Ok(mut doors) = self.doors.write() {
            if let Some(old) = std::mem::replace(doors.slot(page), door) {
                old.open.store(false, Ordering::Relaxed);
            }
        }
        match page {
            Page::Patch => self.phones.clear(),
            Page::Easy => self.tablets.clear(),
        }
    }

    /// Listen on `port`; only when that works is the old listener (and every client) closed.
    fn bind(&mut self, port: u16) -> Result<(), String> {
        let new = listen(port, Arc::clone(&self.doors), self.events_tx.clone())?;
        self.stop();
        self.listener = Some(new);
        Ok(())
    }

    /// Close the port and every client. The accept loop notices within 25 ms; waiting for it
    /// keeps the port free for a restart on the same number.
    // ponytail: the tick waits up to 25 ms, once per operator action.
    fn stop(&mut self) {
        if let Some(mut l) = self.listener.take() {
            l.shared.stop.store(true, Ordering::Relaxed);
            if let Some(t) = l.thread.take() {
                let _ = t.join();
            }
        }
        self.phones.clear();
        self.tablets.clear();
    }

    /// The running listener's port, else the saved one, else the default.
    fn port(&self) -> u16 {
        (self.listener.as_ref().map(|l| l.shared.port))
            .or(self.port)
            .unwrap_or(DEFAULT_PORT)
    }

    /// RMT-02, 17: `on` and the login of the patch page; the Easy page's `on`, salt and hash under
    /// `easy`. What was never set is left out.
    fn save(&self) -> Result<(), String> {
        if self.login.is_none() && self.easy.is_none() {
            return Ok(());
        }
        let mut value = serde_json::Map::new();
        value.insert("on".into(), json!(self.door(Page::Patch).is_some()));
        value.insert("port".into(), json!(self.port()));
        if let Some(l) = &self.login {
            value.insert("username".into(), json!(l.username));
            value.insert("salt".into(), json!(hex(&l.salt)));
            value.insert("hash".into(), json!(hex(&l.hash)));
        }
        if let Some(l) = &self.easy {
            value.insert(
                "easy".into(),
                json!({"on": self.door(Page::Easy).is_some(), "salt": hex(&l.salt),
                    "hash": hex(&l.hash)}),
            );
        }
        crate::shows::update_state(&self.state_file, "remote", Value::Object(value))
            .map_err(|e| format!("Remote: cannot save the login: {e}"))
    }

    /// RMT-01, 17: a new login replaces its page's door (closing its clients, not the other
    /// page's); a new port closes all. Off closes the door, and the port when no page is on.
    /// The warning, if any, is for the app.
    pub fn request(&mut self, req: Request) -> Option<String> {
        self.forced = true;
        self.addresses_at = None;
        let result = match req {
            Request::Set { page, login, port } => self.set(page, login, port),
            Request::Off(page) => {
                self.swap(page, None);
                if self.door(page.other()).is_none() {
                    self.stop();
                }
                Ok(())
            }
        };
        result.err().or(self.save().err())
    }

    fn set(&mut self, page: Page, login: Login, port: Option<u16>) -> Result<(), String> {
        let target = port
            .or(self.listener.as_ref().map(|l| l.shared.port))
            .unwrap_or(DEFAULT_PORT);
        self.swap(page, Some(Arc::new(Door::new(page, &login))));
        match page {
            Page::Patch => self.login = Some(login),
            Page::Easy => self.easy = Some(login),
        }
        if self
            .listener
            .as_ref()
            .is_some_and(|l| l.shared.port == target)
        {
            return Ok(());
        }
        let bound = self.bind(target);
        if bound.is_err() {
            // This page is off; the other keeps the old listener and its port, else none runs.
            self.swap(page, None);
            if self.door(page.other()).is_none() {
                self.stop();
                self.port = Some(target);
            }
        } else {
            self.port = Some(target);
        }
        bound
    }

    /// The next event of a client whose door is still open.
    pub fn next_event(&mut self) -> Option<RemoteEvent> {
        loop {
            let (door, event) = self.events.try_recv().ok()?;
            if !door.closed() {
                return Some(event);
            }
        }
    }

    /// RMT-06: the snapshot goes first; a phone that cannot take even that is not kept.
    pub fn connect(&mut self, tx: SyncSender<String>, snapshot: &str) {
        if tx.try_send(snapshot.to_string()).is_ok() {
            self.phones.push(tx);
        }
    }

    /// RMT-21: a tablet gets the page first. The page is rendered afresh only when no tablet is
    /// being served, since the others still need what changed since the last message.
    pub fn connect_easy(&mut self, tx: SyncSender<String>, view: &View) {
        let first = self.tablets.is_empty();
        if tx.try_send(self.feed.joined(view, first)).is_ok() {
            self.tablets.push(tx);
        }
    }

    /// RMT-20: the number of the Easy view now.
    pub fn rev(&mut self, engine: &Engine, show_gen: u64) -> u64 {
        self.feed.rev(engine, show_gen)
    }

    pub fn has_tablets(&self) -> bool {
        !self.tablets.is_empty()
    }

    /// RMT-21: what changed to every tablet; a full queue drops the tablet (IPC-07).
    pub fn publish_easy(&mut self, view: &View, now: f64) {
        if let Some(msg) = self.feed.update(view, now) {
            self.tablets.retain(|tx| tx.try_send(msg.clone()).is_ok());
        }
    }

    pub fn has_phones(&self) -> bool {
        !self.phones.is_empty()
    }

    /// RMT-06: to every phone when it differs from the last one sent; a full queue drops the phone.
    // ponytail: the whole snapshot is rebuilt per tick while phones are connected; diff the
    // fixtures if it ever shows in a profile.
    pub fn publish(&mut self, snapshot: String) {
        if snapshot != self.sent_snapshot {
            self.phones
                .retain(|tx| tx.try_send(snapshot.clone()).is_ok());
            self.sent_snapshot = snapshot;
        }
    }

    fn refresh(&mut self, now: Instant) {
        if self.listener.is_none() {
            self.addresses.clear();
        } else if self
            .addresses_at
            .is_none_or(|at| now.duration_since(at) >= ADDRESSES_EVERY)
        {
            self.addresses = local_addresses();
            self.addresses_at = Some(now);
        }
    }

    /// RMT-02, 17: exactly these keys; never the salt, the hash, the token or the password.
    /// `on`, `username` and `clients` are the patch page's; `easy` is the Easy page's.
    pub fn info(&self) -> Value {
        let clients = |page| {
            self.door(page)
                .map_or(0, |d| d.clients.load(Ordering::Relaxed))
        };
        json!({
            "on": self.door(Page::Patch).is_some(),
            "username": self.login.as_ref().map(|l| l.username.as_str()),
            "port": self.port(),
            "addresses": self.addresses,
            "clients": clients(Page::Patch),
            "easy": {"on": self.door(Page::Easy).is_some(), "clients": clients(Page::Easy)},
        })
    }

    /// RMT-02: the `remote` delta, once per change.
    pub fn delta(&mut self, now: Instant) -> Option<String> {
        self.refresh(now);
        let info = self.info();
        if !std::mem::take(&mut self.forced) && self.sent_info.as_ref() == Some(&info) {
            return None;
        }
        let msg = json!({"v": PROTOCOL, "type": "remote", "remote": info}).to_string();
        self.sent_info = Some(info);
        Some(msg)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn rmt_03_origin_is_the_pages_own_on_this_port_and_a_local_name() {
        let ok = |path, host, origin| origin_allowed(path, host, origin, 7320);
        let (host, origin) = (Some("192.168.1.5:7320"), Some("http://192.168.1.5:7320"));
        assert!(ok("/ws", host, origin));
        assert!(ok(
            "/ws",
            Some("localhost:7320"),
            Some("http://localhost:7320")
        ));
        assert!(ok(
            "/ws",
            Some("mac.local:7320"),
            Some("http://mac.local:7320")
        ));
        assert!(ok("/ws", Some("[::1]:7320"), Some("http://[::1]:7320")));
        assert!(!ok("/", host, origin), "only /ws");
        assert!(!ok("/ws", host, None), "no Origin");
        assert!(!ok("/ws", host, Some("http://evil.example")));
        assert!(!ok(
            "/ws",
            Some("evil.example:7320"),
            Some("http://evil.example:7320")
        ));
        assert!(!ok(
            "/ws",
            Some("192.168.1.5:80"),
            Some("http://192.168.1.5:80")
        ));
        assert!(!ok("/ws", Some("192.168.1.5"), Some("http://192.168.1.5")));
    }

    #[test]
    fn rmt_02_hash_verifies_and_salts_differ() {
        let a = hash_login(Page::Patch, "aernout", "kerst2026").unwrap();
        let b = hash_login(Page::Patch, "aernout", "kerst2026").unwrap();
        assert_ne!(a.salt, b.salt);
        assert_ne!(a.hash, b.hash);
        assert!(same(&hash("kerst2026", &a.salt), &a.hash));
        assert!(!same(&hash("kerst2027", &a.salt), &a.hash));
        assert_eq!(unhex::<16>(&hex(&a.salt)), Some(a.salt));
    }

    #[test]
    fn rmt_05_five_wrong_tries_lock_an_address_out_and_a_right_one_resets() {
        let mut auth = Auth::new(&hash_login(Page::Patch, "u", "p").unwrap());
        let ip: IpAddr = "10.0.0.2".parse().unwrap();
        let wrong = Credentials::Password {
            username: "u".into(),
            password: "x".into(),
        };
        let right = Credentials::Password {
            username: "u".into(),
            password: "p".into(),
        };
        let now = Instant::now();
        for _ in 0..4 {
            assert_eq!(auth.login(ip, &wrong, now), Err(WRONG));
        }
        let token = auth.login(ip, &right, now).unwrap();
        assert_eq!(
            auth.login(ip, &Credentials::Token(token), now).map(|_| ()),
            Ok(())
        );
        for _ in 0..5 {
            assert_eq!(auth.login(ip, &wrong, now), Err(WRONG));
        }
        assert_eq!(auth.login(ip, &right, now), Err(TOO_MANY));
        assert!(auth.login(ip, &right, now + LOCK_OUT).is_ok());
    }

    /// FIX-116: a tablet whose login is handled after it has gone again leaves the one being
    /// served with the values it was sent, so a level that moved in between still reaches it.
    #[test]
    fn rmt_21_a_tablet_that_left_again_never_costs_the_others_a_change() {
        use cmdmx_core::easy::{Section, Tile, TileKind};
        use cmdmx_core::engine::Settings;
        let mut e = Engine::new(Settings::default());
        e.set_easy(vec![Section {
            name: "Master".into(),
            solo: false,
            tiles: vec![Tile {
                kind: TileKind::GrandMaster,
                playback: None,
                max: None,
                legend: None,
            }],
        }])
        .unwrap();
        fn view(engine: &Engine) -> View<'_> {
            View {
                engine,
                outputs: &[],
                show: "Sunday",
                locked: false,
                show_gen: 0,
            }
        }
        let file = format!("cmdmx-fix116-{}.json", std::process::id());
        let (mut remote, _) = Remote::load(std::env::temp_dir().join(file));
        let login = hash_login(Page::Easy, "", "zondag2026").unwrap();
        let door = Arc::new(Door::new(Page::Easy, &login));
        remote.swap(Page::Easy, Some(door.clone()));

        door.clients.store(1, Ordering::Relaxed);
        let (tx, stays) = sync_channel(8);
        remote.connect_easy(tx, &view(&e));
        assert!(stays.try_recv().unwrap().contains("easy_page"));

        // The second one's thread has ended, so it is out of the count and its queue is dead.
        e.set_grand_master(0.3).unwrap();
        let (tx, gone) = sync_channel(8);
        drop(gone);
        remote.connect_easy(tx, &view(&e));

        remote.publish_easy(&view(&e), 1.0);
        let msg: Value = serde_json::from_str(&stays.try_recv().expect("the change")).unwrap();
        assert_eq!(msg["tiles"][0]["level"], json!(0.3));
    }

    /// RMT-29: a peer outside the local network gets nothing on any path, not even an answer; the
    /// same request from a local address is served.
    #[test]
    fn rmt_29_only_local_addresses_are_served() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let dir = std::env::temp_dir().join(format!("cmdmx-rmt29-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mut remote, _) = Remote::load(dir.join("state.json"));
        for (page, username) in [(Page::Patch, "aernout"), (Page::Easy, "")] {
            let login = hash_login(page, username, "zondag2026").unwrap();
            let port = Some(port);
            assert_eq!(remote.request(Request::Set { page, login, port }), None);
        }
        let shared = remote.listener.as_ref().unwrap().shared.clone();
        let ask = |ip: &str, path: &str| {
            use std::io::Write;
            let pair = TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = TcpStream::connect(pair.local_addr().unwrap()).unwrap();
            let (server, _) = pair.accept().unwrap();
            let upgrade = if path == "/ws" {
                format!(
                    "Origin: http://127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
                     Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n"
                )
            } else {
                String::new()
            };
            write!(
                client,
                "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{upgrade}\r\n"
            )
            .unwrap();
            let (shared, ip) = (shared.clone(), ip.parse().unwrap());
            let served = std::thread::spawn(move || serve_connection(server, ip, &shared));
            let mut head = [0u8; 12];
            let got = client.read(&mut head).unwrap_or(0);
            drop(client);
            served.join().unwrap();
            String::from_utf8_lossy(&head[..got]).into_owned()
        };
        for path in ["/", "/easy", "/ws"] {
            for public in ["203.0.113.7", "8.8.8.8", "2001:4860:4860::8888"] {
                assert_eq!(ask(public, path), "", "{public} on {path}");
            }
            let want = if path == "/ws" { "101" } else { "200" };
            for local in ["192.168.1.20", "10.0.0.9", "169.254.3.4"] {
                assert_eq!(
                    ask(local, path),
                    format!("HTTP/1.1 {want}"),
                    "{local} on {path}"
                );
            }
        }
    }
}
