# Module spec: link (LNK)

Owner: `cmdmx-daemon` (the network listener, its login and the Bonjour advert) and `subprojects/app` (Settings ›
Network on Mac 1, Connect to a Mac on Mac 2). Status: **LNK-01..18 approved by owner 2026-12-13 (P2-17, IDEA-77, every recommendation accepted).**
Builds on `ipc.md` (IPC-01..08, 41, 44, 45, 50, 59, 64, 65), `remote.md` (RMT-01..05), `release.md` (REL-10..13, 18,
26, 31), `assistant.md` (AST-06, 08), `media.md` (MED-08, 09) and `showfile.md` (SHW-09, 15).

## Purpose
Operate the console from a second Mac. The CMDMX app on Mac 2 opens the session that runs on Mac 1 over the network:
the full app, every window, live. What is done on Mac 2 changes on Mac 1 at once, and the other way round. The engine,
the show and the DMX output stay on Mac 1; Mac 2 is a second screen and keyboard on the same console (owner,
2026-12-13: "Eerst bedienen en meekijken. Dus wat je op Mac 2 bedient zie je ook op Mac 1 veranderen."). Taking over
the output or the engine when Mac 1 goes is later work (IDEA-69, tracking backup); several users with programmers of
their own stay phase 3 (IDEA-34).

Titan reference (manual 19.0): a second console joins a running show from *Disk › TitanNet Sessions*, which lists the
consoles on the network, and the master console outputs DMX
(`/docs/titan-basics/multi-user-operation`); Titan Remote finds consoles itself and takes a typed IP address when
discovery fails (`/docs/remote-control/setting-up-the-remote`). Titan gives every user and remote a programmer of its
own and shares handles between consoles on the same user; the manual names no session password and no encryption.
CMDMX takes the discovery, the typed fallback and "the master outputs", and starts with one shared programmer: the
same as two consoles on one Titan user.

## Definitions
- **Mac 1:** the Mac whose daemon runs the show and sends DMX. Its app talks to its daemon on loopback (IPC-01), as
  today.
- **Mac 2:** another Mac on the same network whose CMDMX app connects to Mac 1's daemon instead of starting its own.
- **Network listener:** the daemon's third port, apart from the app's loopback port (IPC-01) and the phone remote's
  (RMT-01). It speaks the app's protocol (IPC) behind a login.
- **Network client:** a WebSocket connection on the network listener that has logged in. After its login it is an app
  client like the loopback one, with the few limits LNK-05 and LNK-12 name.
- **Remote app:** the CMDMX app on Mac 2 while it is connected to another Mac's engine.

## Acceptance criteria

### The listener on Mac 1
- **LNK-01** **Off until a password is set.** The network listener is off until `link.set {"password":"…"}` (8–64
  characters) turns it on; `link.off` turns it off and closes every network client. It listens on every IPv4 interface, port
  7322 (`link.set` takes an optional `port`, 1024–65535; 7320 is the phone's, 7321 CMDMXVIZ's); a port in use is a
  `warning` and the listener stays off. The password is stored as RMT-02 stores the phone's (PBKDF2-HMAC-SHA256, a
  16-byte salt from `/dev/urandom`) in Mac 1's `state.json` (SHW-09) as `link: {on, salt, hash, port}`, so it survives
  another show and a restart, never in the show. A restarted daemon with `on` listens again. The loopback port
  (IPC-01, 02) does not change. IPv4 only, as the phone's listener: IPv6 is later work (amended 2026-12-13, approved
  by owner, FIX-70). Tests `lnk_01_…`.
- **LNK-02** **Its own login, not the phone's.** The listener and the password are not the phone remote's (RMT-01):
  the phone's login opens the patch page (RMT-07), this one opens the whole console, so knowing one never opens the
  other, and either can be on alone. The login code (hash, tries, token) is RMT's, shared. Tests `lnk_02_…`.
- **LNK-03** **What is refused before the login.** A handshake that carries an `Origin` header is refused (as IPC-02:
  no web page can reach it; the app sends none). A connection from an address that is not on the local network is
  closed before the handshake: only private IPv4 (10/8, 172.16/12, 192.168/16), link-local (169.254/16) and loopback
  (127/8: Mac 1 itself, so the tests and part A of the run reach the listener; the password is still asked) are
  served, so a port forwarded on the router does not open the console to the internet. The IPv6 ranges (::1,
  fe80::/10, fc00::/7) are already counted as local and are served once the listener takes IPv6 (LNK-01). Amended
  2026-12-13, approved by owner (FIX-70, FIX-71). The first message must be `{"v":1,"cmd":"login","password":"…","name":"MacBook van Aernout"}` (`name` is
  the Mac's name, 1–64 characters); right → `{"type":"login","ok":true}` and then the snapshot (IPC-03); wrong →
  `{"type":"login","error":"Wrong password"}` and the connection closes. Anything else first, or nothing within 10 s,
  closes it without a snapshot, so nothing of the show is sent before the login. RMT-05's limit holds: after 5 wrong
  logins from one address, 30 s of "Too many tries, wait 30 s". Tests `lnk_03_…` (an Origin, a public address, a
  command before the login, a wrong and a right password, the tries).
- **LNK-04** **The state on the wire.** The snapshot gains `link: {"on":true,"port":7322,"name":"Mac mini
  Kerk","addresses":["192.168.1.20"],"clients":[{"name":"MacBook van Aernout","address":"192.168.1.31"}]}`: `name` is
  Mac 1's computer name, `addresses` its IPv4 addresses (as RMT-02), `clients` the logged-in network clients; never the
  password. A change reaches every client as `{"type":"link","link":{…}}`, and a network client that logs in or goes
  is a `notice` ("MacBook van Aernout connected", "MacBook van Aernout left") in the message history (IPC-51). New keys
  and messages, `v` stays 1 (IPC-41). Tests `lnk_04_…`.
- **LNK-05** **The login is set on Mac 1 only.** `link.set` and `link.off`, and the phone's `remote.set_login` and
  `remote.off`, are answered only from a loopback client; from a network client they are refused with "Set this on
  <name of Mac 1>", so no one on Mac 2 can change or switch off the way in. Class neutral, not undoable, not in the show,
  allowed while locked from Mac 1 (as RMT-15). The assistant's refused families (AST-06) gain `link.*`. Tests `lnk_05_…`.
- **LNK-06** **Found by Bonjour.** While the listener is on, the daemon advertises `_cmdmx._tcp` on its port with the
  instance name of Mac 1's computer name and a TXT record `v=1` (the protocol, IPC-41), through macOS's own
  `DNSServiceRegister` (`dns_sd`, part of the system library: no new crate); off, the advert goes. A failed advert is a
  `warning` and the listener stays on, reachable by address. Test `lnk_06_…` (the advert seen with `dns-sd -B
  _cmdmx._tcp`, gone after `link.off`).

### Working together
- **LNK-07** **One console, seen from two Macs.** A network client gets every snapshot, delta, warning and notice a
  loopback client gets (IPC-05: a change made by one client reaches all), and its commands act as the loopback app's
  do, with the same refusals, undo steps and lock. So a fader, a Go, a selection, a wheel, a record or a patch edit made
  on Mac 2 shows on Mac 1 within a tick or two, and the other way round. There is **one programmer, one selection, one
  undo history and one page** for the whole console, as today with several clients: whatever Mac 2 selects is Mac 1's
  selection too, and Undo on either Mac steps back the last change, whoever made it (UNDO-15). Programmers of their
  own per Mac stay IDEA-34. Tests `lnk_07_…` (two clients, one on each listener: a command from each reaches both).
- **LNK-08** **What each Mac keeps for itself.** Everything the app keeps in its own preferences stays per Mac and is
  never sent: the workspace and the screen shown, the windows that are open and where (the Plan, Composer and Media
  windows, PLN-30), console mode and keep-awake (UI-35), the day theme, the keypad and Keys switches, the Fixtures
  window's view per workspace, the cue window's follow, and the Patch screen's options. Everything the engine holds is
  shared: the show, the page, Unfold, the programmer, the lock and the message history. What a client watches
  (`output.watch`, IPC-59; `zone.preview`, IPC-72) is per client, as today. Verified in the run (LNK-15).
- **LNK-09** **Surfaces stay on Mac 1.** MIDI, OSC and Stream Decks are opened by the daemon, so a surface on Mac 1
  works for the console as today and a surface plugged into Mac 2 does nothing. A remote app never sends
  `surface.follow` or `surface.armed` (IPC-64), so a BCF2000's keypad keeps typing into Mac 1's app only. The on-screen
  deck works from both Macs. Verified in the run.

### Files live on Mac 1
- **LNK-10** **Shows.** Open, New, Save As, Save Copy, Rename, Delete and Merge act on Mac 1's show folder, as they do
  today, because they go by name (SHW-15); the remote app's Show screen says "Shows on <name of Mac 1>" over the list.
  `--show-dir` is Mac 1's daemon's argument and holds for every client. Mac 2 keeps no copy of the show.
- **LNK-11** **GDTF from Mac 2's disk.** In a remote app, Import GDTF… reads the chosen file on Mac 2 and sends it:
  `library.import_gdtf {"name":"Robe@Robin Esprite.gdtf","data":"<base64>"}` in place of `path`. The daemon writes it
  to a temporary file and imports it as IPC-45 does, with the same answer and errors; a file over 30 MB is refused in
  the app before sending ("Import files over 30 MB on <name of Mac 1>") and by the daemon. The form takes `path` or
  `data`, never both (`error`). Allowed on both listeners; the `path` form only from loopback (a path on Mac 2 means
  nothing on Mac 1). New key, `v` stays 1. Tests `lnk_11_…`.
- **LNK-12** **What waits for Mac 1.** Commands that name a file on the client's own disk are refused from a network
  client with "Do this on <name of Mac 1>": `media.import`, `media.replace` and `show.collect` (MED-08, 09; videos are
  too large to send for now), and `library.import_gdtf` with `path`. In the remote app their buttons are disabled with
  that text as help. What comes back as a path on Mac 1 is shown, not opened: `show.report` gives the notice "Report
  written on <name of Mac 1>: <path>", and Show in Finder (media), Show engine log (REL-30) and Window › CMDMXVIZ are
  disabled. The media library and its thumbnails work, because they arrive in the messages (MED-08). Tests
  `lnk_12_…` (each refused command, from a network client only).

### The app on Mac 2
- **LNK-13** **Connect to a Mac.** **File › Connect to a Mac…** opens a sheet that lists the consoles Bonjour finds
  (`NWBrowser` for `_cmdmx._tcp`; the bundle's `NSBonjourServices` names it and REL-18's Local Network text says
  "to send DMX over the network and to operate another Mac's console"), each with its name, and a field for an
  address (`192.168.1.20` or `192.168.1.20:7322`) when Bonjour finds nothing, and the password. A console whose TXT `v`
  is not the app's is listed greyed with "another release". Connect stops this Mac's own engine first, as Quit does
  (REL-13: its output stops, so only Mac 1 sends DMX), then logs in; a wrong password shows in the sheet and nothing
  else changes. Connected, the status bar shows "On <name of Mac 1>" in the accent colour and the window title gains
  it. The password goes in this Mac's Keychain (a generic password per console), never in UserDefaults. Verified in
  the run.
- **LNK-14** **Staying on the other Mac.** A remote app starts no engine of its own and adopts none (REL-10, 11), and
  REL-31 never fires for it: losing Mac 1 never starts this Mac's engine. When the connection drops, the offline
  banner (IPC-08) reads "<name of Mac 1> offline: retrying" and the app retries every 2 s, logging in again with the
  Keychain's password and rebuilding from the snapshot (IPC-08). A retry whose login is refused with "Wrong password"
  (Mac 1's password changed) stops the retries, so a stale password never locks this Mac out (LNK-03's five tries): the
  app sends no further login, the banner shows the refusal, and the Connect sheet (LNK-13) opens with the address
  filled, the refusal shown and the password field empty; a dropped connection keeps retrying. Amended 2026-12-13,
  approved by owner (FIX-76). Mac 1, its show, its output and its other clients carry
  on untouched (IPC-44 holds for a network client). The choice is kept per Mac: the next launch connects to the same
  console again. **File › Use this Mac's engine** ends it: the app disconnects and starts its own engine as at launch
  (REL-10). Quit on Mac 2 asks as UI-36 does, says it leaves <name of Mac 1> running, and never stops Mac 1's engine
  (REL-13: an engine the app did not start is left alone). `--connect <address>[:port]` on the command line connects at
  launch (for the run). Verified in the run.
- **LNK-15** **Lock and assistant.** The lock is the console's (IPC-50): locked from either Mac, both show the lock cover
  (UI-38) and every change from either is refused; the code unlocks from either, and Lock without a code uses Mac 1's
  saved code (IPC-65). The assistant runs on Mac 1 only (its MCP server connects on loopback, AST-01); its switch and
  banner (AST-08) show on both Macs and work from both, so the operator at either Mac sees when it may change the show
  and can switch it off. Verified in the run.
- **LNK-16** **Settings › Network on Mac 1.** Settings gains **Network** beside Remote: a password field (dots, never
  read back), the port, Turn on / Turn off, and while on: this Mac's name and addresses as a Mac 2 types them, and the
  connected Macs by name and address. On a remote app the panel shows "Set on <name of Mac 1>" and nothing to edit
  (LNK-05). Verified by `swift build` and the run.

### The manual and the run
- **LNK-17** The manual (WEB-33) gets *Operating from a second Mac* in `remote.md`: turn on Network on Mac 1, connect
  from Mac 2, one programmer and one undo shared, what stays per Mac, what waits for Mac 1 (media import, the report,
  CMDMXVIZ), what happens when the network drops, and that the password crosses the network readable (LNK-18). Verified
  by `tests/manual/two-macs.md`: part A on one Mac with a second app on the Mac's own network address (`--connect`);
  part B on two real Macs (the owner's Mac and the church Mac) on Art-Net: connect by Bonjour, a wrong password, a fader,
  a selection and a record from each side seen on the other, Undo from the other Mac, the lock from Mac 2, GDTF import
  from Mac 2, a media import refused, Wi-Fi off on Mac 2 for 30 s while a cue runs (Mac 1's frames go on without a gap,
  Mac 2 shows offline and comes back), Quit on Mac 2 (Mac 1 runs on).

### Security
- **LNK-18** **The local network, plain WebSocket.** No TLS in this release: the password and the show cross the
  network readable to anyone on it who listens, as with the phone remote (RMT-03, its owner decision 3). The limits that
  stand in for it: off by default, a password of at least 8 characters with the tries of RMT-05, local addresses only
  (LNK-03), no browser (LNK-03), set on Mac 1 only (LNK-05), and the lock (IPC-50). The manual says to use it on the
  church's own network, not a public Wi-Fi. TLS is later work (IDEA-77's open point).

## Out of scope (this spec)
Taking over the output or the engine when Mac 1 goes (IDEA-69); a programmer, selection or undo of its own per Mac, and
rights per user (IDEA-34); TLS (LNK-18); IPv6 on the listener (LNK-01, FIX-70); media import from Mac 2's disk; surfaces on Mac 2 (LNK-09); CMDMXVIZ on Mac 2
(it reads the DMX on Mac 1's loopback); more than one password; operating over the internet or a VPN; a Flash or Swop
held on Mac 2 when its network drops stays held, as IPC-44 says for any lost client, and is let go from Mac 1.

## Owner decisions (P2-17, approved 2026-12-13: "akkoord, alles")
All ten questions as recommended: its own listener and password on 7322; one shared programmer, selection and undo;
Bonjour with a typed address; no TLS now, later as its own task; media import, the engine log, Show in Finder and
CMDMXVIZ wait for Mac 1, GDTF import works from Mac 2; the logins are set on Mac 1 only; the assistant switch works from
both Macs; Mac 2 remembers its console; builds LNK-01 + LNK-02 and LNK-03 + LNK-04 + LNK-05; 0.13.0 carries it, after
0.12.0 and before 1.0.0 (REL-26).

## Questions for the owner (P2-17)
Each has a recommendation; "akkoord, alles" accepts them all.
1. **Its own listener and password**, apart from the phone's: the phone may only patch, Mac 2 may do everything.
   Port 7322. *Recommended: this.* Not chosen: one listener and one login for both.
2. **One shared programmer, selection and undo**, as two clients today and as two Titan consoles on one user.
   *Recommended: this.* Not chosen: a programmer per Mac (that is IDEA-34, phase 3).
3. **Finding Mac 1: Bonjour, with a typed address** as the fallback. *Recommended: this.*
4. **No TLS for 0.13.0**, plain WebSocket on the local network only, as the phone remote. TLS on a LAN needs a
   certificate of our own and a new crate; Mac 2 could pin it on first contact without warnings, so it is a good later
   step. *Recommended: no TLS now, later as its own task.*
5. **What waits for Mac 1:** media import, replace and collect (videos are large), Show in Finder, the engine log and
   CMDMXVIZ. GDTF import from Mac 2 does work (sent along, up to 30 MB). *Recommended: this.*
6. **The login only on Mac 1**: Network and the phone's Remote are set and switched off only at Mac 1.
   *Recommended: this.*
7. **The assistant switch from both Macs**, banner on both. *Recommended: this.* Not chosen: only Mac 1.
8. **Mac 2 remembers its console**: the next launch connects again; File › Use this Mac's engine goes back.
   *Recommended: this.*
9. **Builds**: LNK-01 + LNK-02 (the daemon: listener, login, limits, Bonjour; LNK-01 is the one M); LNK-03 + LNK-04 +
   LNK-05 (the app: connecting and staying connected, Settings and what waits for Mac 1, the manual and the run;
   LNK-03 is the one M). *Recommended: this.*
10. **The release.** 0.13.0 is the release with this in it, after the service candidate 0.12.0 and before 1.0.0,
    which still follows a service that went well (REL-26 amended). *Recommended: this.*
