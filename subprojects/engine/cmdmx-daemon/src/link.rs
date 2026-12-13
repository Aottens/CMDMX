//! LNK-01..05, 07, 11, 12: the network listener. A second Mac logs in with its own password and
//! is then served as an app client (`ipc::Context::serve`), so it sees and does what the loopback
//! app does. The password is hashed on the app's client thread; the tick only owns this state and
//! never waits on a socket (IPC-07). Hash, tries and addresses are RMT's (`remote.rs`).

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::Message;

use crate::ipc::{self, Context, Peer, PROTOCOL};
use crate::remote::{self, Auth, Credentials, Login};

/// LNK-01: the port until the app sets another.
pub const DEFAULT_PORT: u16 = 7322;
/// LNK-11: a 30 MB file as base64 must fit in one frame; tungstenite's default is 16 MiB.
const MAX_MESSAGE: usize = 48 * 1024 * 1024;
/// A handshake that has not finished by now is dropped.
const HANDSHAKE_WAIT: Duration = Duration::from_secs(2);
const WRONG: &str = "Wrong password";

/// What the app asks of the listener, after hashing (`Event::Link`).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Set(Login),
    Off,
}

/// LNK-04: from a network client's thread to the tick.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    Joined {
        id: u64,
        name: String,
        address: String,
    },
    Left {
        id: u64,
    },
}

/// LNK-03: whether a peer is on the local network: private, link-local or unique-local, and
/// loopback (Mac 1 itself). Only the internet is kept out, so a forwarded port opens nothing.
pub fn local_peer(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => local_peer(IpAddr::V4(v4)),
            None => {
                let first = v6.segments()[0];
                v6.is_loopback() || first & 0xffc0 == 0xfe80 || first & 0xfe00 == 0xfc00
            }
        },
    }
}

/// LNK-01: a new salt every time; unlike the phone's login this leaves the phone's clients alone
/// (LNK-02). `username` stays empty: there is only a password.
pub fn hash_login(password: &str, port: u16) -> Result<Login, String> {
    let salt = remote::random::<16>()?;
    Ok(Login {
        username: String::new(),
        salt,
        hash: remote::hash(password, &salt),
        port,
    })
}

/// LNK-03: `{"v":1,"cmd":"login","password":"…","name":"…"}` as `(password, name)`.
fn login_message(text: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("v")?.as_u64()? != PROTOCOL || v.get("cmd")?.as_str()? != "login" {
        return None;
    }
    let name = v.get("name")?.as_str()?;
    if !(1..=64).contains(&name.chars().count()) {
        return None;
    }
    Some((v.get("password")?.as_str()?.to_string(), name.to_string()))
}

fn login_reply(error: Option<&str>) -> Message {
    let v = match error {
        None => json!({"v": PROTOCOL, "type": "login", "ok": true}),
        Some(e) => json!({"v": PROTOCOL, "type": "login", "error": e}),
    };
    Message::text(v.to_string())
}

/// What the threads of one listener share.
#[derive(Clone)]
struct Shared {
    auth: Arc<Mutex<Auth>>,
    ctx: Context,
    mac1: String,
    stop: Arc<AtomicBool>,
}

/// LNK-03: one connection: local peers only, no browser origin, then the login, then the app's loop.
fn serve_connection(stream: TcpStream, peer: SocketAddr, shared: &Shared) {
    if !local_peer(peer.ip()) {
        return;
    }
    // The listener is non-blocking, and on macOS an accepted socket inherits that.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(HANDSHAKE_WAIT)).is_err()
        || stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .is_err()
    {
        return;
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let Ok(mut ws) = tungstenite::accept_hdr_with_config(stream, ipc::refuse_origin, Some(config))
    else {
        return;
    };
    if ws
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(20)))
        .is_err()
    {
        return;
    }
    let started = Instant::now();
    let name = loop {
        if shared.stop.load(Ordering::Relaxed) || started.elapsed() > remote::LOGIN_WAIT {
            return;
        }
        match ws.read() {
            Ok(Message::Text(text)) => {
                let Some((password, name)) = login_message(text.as_str()) else {
                    return;
                };
                let who = Credentials::Password {
                    username: String::new(),
                    password,
                };
                let answer = match shared.auth.lock() {
                    Ok(mut auth) => auth.login(peer.ip(), &who, Instant::now()),
                    Err(_) => Err(WRONG),
                };
                match answer {
                    Ok(_) => break name,
                    Err(e) => {
                        let text = if e == remote::TOO_MANY { e } else { WRONG };
                        let _ = ws.send(login_reply(Some(text)));
                        return;
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(e) if remote::is_idle(&e) => {}
            Err(_) => return,
        }
    };
    if ws.send(login_reply(None)).is_err() {
        return;
    }
    let peer = Peer::Network {
        mac1: shared.mac1.clone(),
        name,
        address: peer.ip().to_string(),
        stop: Arc::clone(&shared.stop),
    };
    shared.ctx.serve(ws, &peer);
}

/// LNK-06: the `_cmdmx._tcp` advert through the system's own `dns_sd` (libSystem). The record
/// stays registered while the ref lives; no callback, so nothing needs processing. Dropping it
/// withdraws the advert. Elsewhere it is a no-op.
struct Advert(#[cfg(target_os = "macos")] *mut std::ffi::c_void);

// SAFETY: the ref is only used to deallocate it, and `DNSServiceRefDeallocate` may run on any thread.
#[cfg(target_os = "macos")]
unsafe impl Send for Advert {}

#[cfg(target_os = "macos")]
extern "C" {
    fn DNSServiceRegister(
        sd_ref: *mut *mut std::ffi::c_void,
        flags: u32,
        interface_index: u32,
        name: *const std::ffi::c_char,
        regtype: *const std::ffi::c_char,
        domain: *const std::ffi::c_char,
        host: *const std::ffi::c_char,
        port: u16,
        txt_len: u16,
        txt: *const std::ffi::c_void,
        callback: Option<extern "C" fn()>,
        context: *mut std::ffi::c_void,
    ) -> i32;
    fn DNSServiceRefDeallocate(sd_ref: *mut std::ffi::c_void);
}

impl Advert {
    #[cfg(target_os = "macos")]
    fn register(port: u16) -> Result<Advert, String> {
        // TXT `v=1` is PROTOCOL as one length-prefixed string.
        let txt = format!("v={PROTOCOL}");
        let mut record = vec![u8::try_from(txt.len()).unwrap_or(0)];
        record.extend_from_slice(txt.as_bytes());
        let mut sd: *mut std::ffi::c_void = std::ptr::null_mut();
        // SAFETY: every pointer is valid for the call or NULL (system name, domain, host); the
        // TXT bytes are copied by the call; `sd` is only used when it returns 0.
        let err = unsafe {
            DNSServiceRegister(
                &mut sd,
                0,
                0,
                std::ptr::null(),
                c"_cmdmx._tcp".as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                port.to_be(),
                u16::try_from(record.len()).unwrap_or(0),
                record.as_ptr().cast(),
                None,
                std::ptr::null_mut(),
            )
        };
        if err == 0 && !sd.is_null() {
            Ok(Advert(sd))
        } else {
            Err(format!(
                "Link: Bonjour advert failed (error {err}); reachable by address"
            ))
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn register(_port: u16) -> Result<Advert, String> {
        Ok(Advert())
    }
}

#[cfg(target_os = "macos")]
impl Drop for Advert {
    fn drop(&mut self) {
        // SAFETY: the ref came from a successful `DNSServiceRegister` and is freed once, here.
        unsafe { DNSServiceRefDeallocate(self.0) }
    }
}

/// A running listener: the flag that stops it and its clients, the accept thread, the advert.
struct Listener {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _advert: Option<Advert>,
}

// ponytail: IPv4 only, as the phone's listener; add an IPv6 socket when a network needs it.
/// The listener and, when the Bonjour advert failed, its warning (the listener stays on).
fn listen(
    port: u16,
    login: &Login,
    ctx: &Context,
    mac1: &str,
) -> Result<(Listener, Option<String>), String> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|e| {
        if e.kind() == ErrorKind::AddrInUse {
            format!("Link: port {port} is in use")
        } else {
            format!("Link: cannot listen on port {port}: {e}")
        }
    })?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Link: cannot listen on port {port}: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let shared = Shared {
        auth: Arc::new(Mutex::new(Auth::new(login))),
        ctx: ctx.clone(),
        mac1: mac1.to_string(),
        stop: Arc::clone(&stop),
    };
    let thread = std::thread::Builder::new()
        .name("link-listener".into())
        .spawn(move || {
            while !shared.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        let shared = shared.clone();
                        // A failed spawn only loses this one connection.
                        let _ = std::thread::Builder::new()
                            .name("link-client".into())
                            .spawn(move || {
                                // A panic closes only this client.
                                if catch_unwind(AssertUnwindSafe(|| {
                                    serve_connection(stream, peer, &shared);
                                }))
                                .is_err()
                                {
                                    eprintln!("link: client thread panicked; connection closed");
                                }
                            });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        })
        .map_err(|e| format!("Link: cannot start the listener thread: {e}"))?;
    let (advert, warning) = match Advert::register(port) {
        Ok(a) => (Some(a), None),
        Err(w) => (None, Some(w)),
    };
    Ok((
        Listener {
            stop,
            thread: Some(thread),
            _advert: advert,
        },
        warning,
    ))
}

/// LNK-04: Mac 1's name for the refusals and the app: `scutil` on macOS, else the hostname.
fn computer_name() -> String {
    let run = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    run("scutil", &["--get", "ComputerName"])
        .or_else(|| run("hostname", &[]))
        .unwrap_or_else(|| "this Mac".into())
}

/// The tick's side of the network listener: the saved login, the running listener, who is on it.
pub struct Link {
    state_file: PathBuf,
    ctx: Context,
    name: String,
    login: Option<Login>,
    listener: Option<Listener>,
    /// Logged-in network clients: id, name, address.
    clients: Vec<(u64, String, String)>,
    addresses: Vec<String>,
    addresses_at: Option<Instant>,
    sent_info: Option<Value>,
    /// LNK-04: notices waiting until the delta has gone out, so a client sees the list first.
    notices: Vec<String>,
    /// A set or off came in: the app hears about it even when nothing in `info` changed.
    forced: bool,
}

impl Link {
    /// LNK-01: read the `link` key of `state.json` and, when it was on, start the listener.
    /// The strings are warnings; a failed start leaves the saved `on` as it was.
    pub fn load(state_file: PathBuf, ctx: Context) -> (Link, Vec<String>) {
        let mut link = Link {
            state_file,
            ctx,
            name: computer_name(),
            login: None,
            listener: None,
            clients: Vec::new(),
            addresses: Vec::new(),
            addresses_at: None,
            sent_info: None,
            notices: Vec::new(),
            forced: false,
        };
        let saved: Option<Value> = std::fs::read_to_string(&link.state_file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("link").cloned());
        let mut warnings = Vec::new();
        if let Some(saved) = saved {
            let text = |key: &str| saved.get(key).and_then(Value::as_str);
            link.login = (|| {
                Some(Login {
                    username: String::new(),
                    salt: remote::unhex(text("salt")?)?,
                    hash: remote::unhex(text("hash")?)?,
                    port: u16::try_from(saved.get("port")?.as_u64()?).ok()?,
                })
            })();
            if saved.get("on") == Some(&json!(true)) {
                match link.start() {
                    Ok(w) => warnings.extend(w),
                    Err(w) => warnings.push(w),
                }
            }
        }
        link.refresh(Instant::now());
        link.sent_info = Some(link.info());
        (link, warnings)
    }

    /// `Ok` carries the advert's warning, if any; the listener is on either way.
    fn start(&mut self) -> Result<Option<String>, String> {
        self.stop();
        let login = self.login.as_ref().ok_or("Link: no password is set")?;
        let (listener, warning) = listen(login.port, login, &self.ctx, &self.name)?;
        self.listener = Some(listener);
        Ok(warning)
    }

    /// Close the port and every network client; the accept loop notices within 25 ms, and waiting
    /// keeps the port free for a restart on the same number.
    // ponytail: the tick waits up to 25 ms, once per operator action.
    fn stop(&mut self) {
        if let Some(mut l) = self.listener.take() {
            l.stop.store(true, Ordering::Relaxed);
            if let Some(t) = l.thread.take() {
                let _ = t.join();
            }
        }
    }

    fn save(&self, on: bool) -> Result<(), String> {
        let Some(l) = &self.login else { return Ok(()) };
        let value = json!({"on": on, "salt": remote::hex(&l.salt), "hash": remote::hex(&l.hash),
            "port": l.port});
        crate::shows::update_state(&self.state_file, "link", value)
            .map_err(|e| format!("Link: cannot save the password: {e}"))
    }

    /// LNK-01: a new password restarts the listener (and so closes the clients); off stops it.
    /// The warning, if any, is for the app.
    pub fn request(&mut self, req: Request) -> Option<String> {
        self.forced = true;
        self.addresses_at = None;
        let started = match req {
            Request::Set(login) => {
                self.login = Some(login);
                self.start()
            }
            Request::Off => {
                self.stop();
                Ok(None)
            }
        };
        let saved = self.save(started.is_ok() && self.listener.is_some());
        match started {
            Ok(w) => w.or(saved.err()),
            Err(e) => Some(e),
        }
    }

    /// LNK-04: a client logged in or went. "Left" is the notice to send at once; "connected"
    /// waits in `take_notices` until the delta with the new list has gone out.
    pub fn client(&mut self, event: ClientEvent) -> Option<String> {
        match event {
            ClientEvent::Joined { id, name, address } => {
                self.notices.push(format!("{name} connected"));
                self.clients.push((id, name, address));
                None
            }
            ClientEvent::Left { id } => {
                let at = self.clients.iter().position(|c| c.0 == id)?;
                Some(format!("{} left", self.clients.remove(at).1))
            }
        }
    }

    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    fn refresh(&mut self, now: Instant) {
        if self.listener.is_none() {
            self.addresses.clear();
        } else if self
            .addresses_at
            .is_none_or(|at| now.duration_since(at) >= remote::ADDRESSES_EVERY)
        {
            self.addresses = remote::local_addresses();
            self.addresses_at = Some(now);
        }
    }

    /// LNK-04: exactly these five keys; never the password, its salt or its hash.
    pub fn info(&self) -> Value {
        let clients: Vec<Value> = (self.clients.iter())
            .map(|(_, name, address)| json!({"name": name, "address": address}))
            .collect();
        json!({
            "on": self.listener.is_some(),
            "port": self.login.as_ref().map_or(DEFAULT_PORT, |l| l.port),
            "name": self.name,
            "addresses": self.addresses,
            "clients": clients,
        })
    }

    /// LNK-04: the `link` delta, once per change.
    pub fn delta(&mut self, now: Instant) -> Option<String> {
        self.refresh(now);
        let info = self.info();
        if !std::mem::take(&mut self.forced) && self.sent_info.as_ref() == Some(&info) {
            return None;
        }
        let msg = json!({"v": PROTOCOL, "type": "link", "link": info}).to_string();
        self.sent_info = Some(info);
        Some(msg)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn lnk_03_only_local_addresses_are_served() {
        let ok = |a: &str| local_peer(a.parse::<IpAddr>().unwrap());
        for local in [
            "10.0.0.2",
            "10.255.255.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.31",
            "169.254.12.3",
            "127.0.0.1",
            "fe80::1",
            "fd12:3456::1",
            "fc00::1",
            "::1",
            "::ffff:192.168.1.31",
        ] {
            assert!(ok(local), "{local}");
        }
        for public in [
            "8.8.8.8",
            "172.32.0.1",
            "172.15.255.255",
            "192.169.0.1",
            "100.64.0.1",
            "1.1.1.1",
            "2001:db8::1",
            "2a00:1450::1",
            "::ffff:8.8.8.8",
            "0.0.0.0",
            "255.255.255.255",
        ] {
            assert!(!ok(public), "{public}");
        }
    }
}
