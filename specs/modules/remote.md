# Module spec: remote (RMT)

Owner: `cmdmx-daemon` (listener, login, the page built into the binary) and `subprojects/app` (the login in
Settings). Status: **RMT-01..16 approved (P1-34, IDEA-42, 2026-11-06). RMT-17..33, and the amendments of RMT-01 and
RMT-03, approved by owner 2026-12-16 (P2-19, IDEA-06, every recommendation accepted).** Builds on
`patch.md` (PAT-04, 23, 29..33), `programmer.md` (PRG-26, 39), `ipc.md` (IPC-06, 07, 50) and, for the Easy page,
`easy.md` (EZY-01..09, 15). Field research for RMT-17..33: `docs/research/web-remote.md` (2026-12-16); each borrowed
idea is named in its criterion as *Borrowed:*.
Behavioural reference: Titan Remote (phone or tablet on the console's Wi-Fi) shows the DMX address patch
but does not edit it; Titan's Web API is plain HTTP on the console. This page goes further: it edits.

## Purpose
Alone on a stage, the console at the back and no printed patch: open a page on the phone, walk the rig
fixture by fixture, see which lamp is which, put a wrong address right and go on to the next. The
console serves the page itself as soon as the engine runs, behind a login set in the console. It is the
first slice of the web remote (IDEA-06, phase 2). The second slice is the **Easy page** (RMT-17..33): the show's Easy
view on a tablet, for the volunteer who runs the evening away from the Mac.

## Definitions
- **Remote listener:** the daemon's second port, on every network interface, apart from the app's
  loopback port (IPC-01). It serves the page and the page's WebSocket.
- **Login:** one username and password for the remote, set in the console. Not show data.
- **Remote client:** a WebSocket connection on the remote listener that logs in for the patch page. It is not an app
  client: it speaks only the commands of RMT-07. *(Amended, P2-19: an Easy client, RMT-17, is not a remote client:
  RMT-04, 06, 07, 08 and 14 are not about it; it gets RMT-21 and may send RMT-19's commands, nothing else.)*
- **Card:** the page's view of one fixture.

## Acceptance criteria

### Listener and login
- **RMT-01** The remote listener is off until a login is set. `remote.set_login {"username","password"}`
  (both 1–64 characters) turns it on and `remote.off` turns it off and closes every remote client. It
  listens on port 7320 (`remote.set_login` takes an optional `port`, 1024–65535); a port in use is a
  warning and the listener stays off. *(Amended, P2-19: the Easy page has its own
  switch, RMT-17; the listener runs while either is on, and `remote.off` closes only the patch page's clients and keeps its login
  out, RMT-18.)* The
  login, the port and on/off live in `state.json` (SHW-09), so opening another show keeps them, and come back when the daemon starts.
- **RMT-02** The password is stored as a salted hash, never as itself, and never leaves the daemon: the
  snapshot carries `remote: {"on":true,"username":"aernout","port":7320,"addresses":["192.168.1.20"],"clients":1}`,
  no password. `addresses` are the Mac's IPv4 addresses on the network, so the app can show the URL.
  A change to any of them reaches every app client as `{"v":1,"type":"remote","remote":{…}}`. In `state.json`
  the login is `remote: {on, username, salt, hash, port}`: PBKDF2-HMAC-SHA256, a 16-byte salt from `/dev/urandom`.
- **RMT-03** On the remote listener a plain HTTP `GET /` answers the page (RMT-09); any other path is
  404; a WebSocket handshake on `/ws` is accepted only when its `Origin` is the listener's own
  `http://<host>:<port>` (a page on another site cannot drive the console through the phone, as IPC-02
  guards the app's port). Plain HTTP: the password crosses the network readable to anyone on it who
  listens (owner decision 3). *(Amended, P2-19: `GET /easy` and its icon are
  served too, RMT-17 and RMT-28; the whole listener, `/` and `/ws` included, serves only local addresses, RMT-29.)*
- **RMT-04** A remote client's first message must be `{"v":1,"cmd":"login","username","password"}` or
  `{"v":1,"cmd":"login","token"}`. Right → `{"type":"login","token":"…"}` and then the remote snapshot
  (RMT-06); wrong → `{"type":"login","error":"Wrong username or password"}` and the connection closes.
  Anything else before a login closes it. A token stays valid until the daemon stops or the login
  changes, so a phone that reconnects does not ask again.
- **RMT-05** After 5 wrong logins from one address, logins from it are refused for 30 s
  ("Too many tries, wait 30 s"). The app's port and the tick are never slowed by the remote: a remote
  client is served like any client (IPC rule "no client can slow the tick").

### What a remote client sees and may do
- **RMT-06** The remote snapshot: `show` (name), `locked` (IPC-50), `highlight` (the fixture the page
  highlights or `null`) and `fixtures` in number order, each `{id, number, name, profile, mode, universe,
  address, footprint, parked}` (PAT-09's fields that the page needs, `parked` from PAT-34). A change to
  the patch, the show (another show opened), the lock or the highlight sends it again, at most once per
  tick, to every remote client.
- **RMT-07** A remote client may send only: `patch.move {id, universe, address, park_conflicting?}`
  (PAT-04, 32), `patch.name {id, name}` (PAT-23), `patch.park {ids}` and `patch.unpark {ids}` (PAT-29,
  31), `remote.highlight {id}` and `remote.highlight {id:null}` (RMT-08). Any other `cmd` →
  `error` to that client (IPC-06). Edits are edit commands as from the app: one undo step each at the
  console, refused while the console is locked (IPC-50); a refusal reaches the remote client as a
  `warning` and the app's clients as usual. Adding, removing, renumbering and changing the mode stay on
  the console (owner decision 1).
- **RMT-08** `remote.highlight {id}` makes that fixture the console's whole selection and switches
  Highlight on (PRG-26, 39); the fixture shows its highlight values on the rig. `{id:null}` switches
  Highlight off; the selection stays. It uses the console's own selection and Highlight, so the
  operator at the console sees it change (owner decision 2). A parked fixture cannot be highlighted
  (PAT-30): refused with "201 is parked". A remote client that disconnects leaves things as they are.

### The page
- **RMT-09** One HTML page with its script and style inline, built into the daemon: no outside
  resources, so it works on a church network without internet. It is laid out for a phone held
  upright (375 pt wide) and works on a tablet; touch targets at least 44 pt; Safari on iOS and Chrome on
  Android. The first visit shows a login form; a right login keeps the token in the browser (RMT-04), so a
  reload or a sleeping phone does not ask again.
- **RMT-10** The list: every fixture in number order as `201 · Front L · Phantom 25 · 1.37–1.50`
  (number, name, model, universe.first–last channel). A parked fixture is greyed with "parked (was
  1.37)". A search field at the top filters by number or name; typing a number jumps to it. Tapping a row
  opens its card.
- **RMT-11** The card: number, name (editable), model and mode, universe and address (number fields
  with the phone's number keypad), the footprint as `1.37–1.50`, and Save. Save sends `patch.move`;
  the result shows on the card: the new range, or the warning in the card itself ("201 would overlap 301
  at 1.45") with a button **Park 301 and move** that sends the move again with `park_conflicting`
  (PAT-32). A name is saved when the field is left.
- **RMT-12** Walking: **Previous** and **Next** on the card go to the neighbour in number order; with
  **Highlight** on, the card's fixture is highlighted (RMT-08) and Previous / Next take the highlight
  along, so walking the rig is one tap per lamp: the lamp that lights is the fixture on the card, a wrong
  one means a wrong address. Highlight off or leaving the card switches it off. Next skips parked
  fixtures while Highlight is on.
- **RMT-13** **Park** / **Unpark** on the card (PAT-29, 31): a lamp that does not hang is parked where it
  is found. Unpark that is refused (its old address is taken) shows the warning on the card, with the
  address fields ready to give it a new one.
- **RMT-14** Offline: when the connection drops the page shows "Console offline" over the list and
  retries every 2 s, logging in again with its token (RMT-04); another show opened at the console
  shows the new list, with its name at the top. While the console is locked the page shows "Console
  locked" and its edit buttons are disabled.

### In the console
- **RMT-15** In the app, Settings gains **Remote**: username, password (shown as dots, never read back),
  port, Turn on / Turn off, and when on: the address `http://192.168.1.20:7320` for each of `addresses`,
  a QR code of the first (Core Image, no dependency) and how many phones are connected. Turning on with an
  empty field is refused in the panel. The login commands are not undoable, not in the show, and allowed
  while locked only from the app (class neutral, UNDO-04).
- **RMT-16** The manual (WEB-33) gets a section *Walking the patch from a phone*: turn it on, scan the
  code, walk with Highlight, park what does not hang, and that the password crosses the network
  readable. Verified by `tests/manual/remote-patch.md`: a real phone on the owner's network, login, a
  wrong password, walking ten fixtures on Art-Net with Highlight, a readdress with a clash and Park
  and move, a lock at the console, the engine restarted under the page.

### The Easy page: access (P2-19, IDEA-06)
The Easy view (EZY) on an iPad or any browser on the network. It is the same view, the same `easy.tap` and
`easy.level`, so an LD builds nothing twice. *Definitions:* **Easy page:** the page at `/easy`. **Easy client:** a
WebSocket connection that logged in for it; the patch page's are the *remote clients* of RMT-01..16.
- **RMT-17** **Its own page, switch and password.** The remote listener serves the Easy page at
  `http://<address>:7320/easy`. It is off until `remote.set_easy {"password":"…"}` (8–64 characters, no username, an
  optional `port` as RMT-01); `remote.easy_off` turns it off and closes every Easy client. The patch page and the Easy
  page are switched apart: either can be on alone, a page that is off answers 404, and setting or turning off one does
  not disconnect the other's clients. They share one port: changing it closes all. In both
  `remote.set_easy` and `remote.set_login` a missing `port` keeps the port of the running listener; 7320 is the default
  only when neither page is on. The password is kept as RMT-02
  keeps the phone's, in `state.json` as `remote.easy: {on, salt, hash}`, never in the show. The snapshot's `remote`
  (RMT-02) gains `easy: {"on":true,"clients":2}`; `on` and `clients` beside it stay the patch page's. Both commands
  belong to the `remote.*` family: from loopback only (LNK-05), refused to the assistant (AST-06), class neutral,
  allowed while locked. *Borrowed:* Onyx's remote is off until switched on; MagicQ's is open when no user is made, so
  here there is no on without a password. Tests `rmt_17_…` (among them: each page switched on without a `port`
  while the other runs on another one).
- **RMT-18** **One login never opens the other.** An Easy client's first message is
  `{"v":1,"cmd":"login","page":"easy","password":"…"}` or the same with `token`; without `page` it is the patch login
  (RMT-04). The patch login's password or token is wrong on the Easy page and the other way round; a token belongs to
  its page, also when both have the same password. A page that is off takes no login on `/ws` either, by password or by
  token, and turning a page off ends its tokens: with only the Easy page on, a phone that still holds a patch token is
  answered as a wrong login, and the other way round. Wrong, anything else first, or nothing within 10 s: as RMT-04.
  RMT-05's limit is counted per page. An Easy token stays valid until the Easy page is turned off or its password is
  set again, **also over a restart of the engine**, so a volunteer is not asked for a password in the middle of a
  show. Tests `rmt_18_…` (each cross-over, a password and an old token for a page that is off, the restart,
  a new password).
- **RMT-19** **Only the tiles.** An Easy client may send `easy.tap`, `easy.level` (EZY-04, 06..08) and `beat`
  (RMT-20). Any other `cmd`, `easy.leave`, `easy.set`, `fader.set` and `lock.set` included, is an `error` to that
  client and changes nothing. So what a volunteer can reach is what the LD put on the view; there is no playback page,
  programmer or page turn behind it. A refusal of the engine reaches the sender as a `warning`, and the app's clients
  as usual. *Borrowed:* MagicQ's *Exec Only* user, QLC+'s *Virtual Console only* level. Tests `rmt_19_…`.

### The Easy page: what crosses the wire
- **RMT-20** **No late taps, no stale screen.** A tap that the network holds back must not change the stage half a
  minute later.
  - The daemon sends each Easy client `{"v":1,"type":"beat","n":17}` once a second; the page answers
    `{"v":1,"cmd":"beat","n":17}`. A client that has not answered for 10 s is closed.
  - Every `easy.tap` and `easy.level` from an Easy client carries `"beat"`, the last `n` the page received, and
    `"rev"` (RMT-21). When that beat was sent more than 3 s ago by the daemon's clock, or `rev` is not the view's
    present one, the command is dropped with a `warning` to that client only ("Too late, tap again"; "The view
    changed, tap again"). Missing either is an `error`. The app's own `easy.tap` carries neither and is unchanged.

  Tests `rmt_20_…` (an old beat, an old `rev`, a tap made just before another show opened, a silent client closed, the app's tap without them).
- **RMT-21** **The engine says what a tile shows.** After the login the client gets
  `{"v":1,"type":"easy_page","show":"Sunday","locked":false,"outputs":[…],"rev":12,"sections":[{"name":"Looks","tiles":[…]}]}`,
  and again when the show, the view or the lock changes; `rev` goes up when a section or tile is added, removed, moved or changes kind or playback, and
  when another show opens; it is the engine's own count, not the show's, and never repeats while the daemon runs.
  `outputs` is what EZY-09's dots show. A tile carries its `kind`, `legend` (EZY-01's, resolved) and, by kind: a look
  `state` (`"off"`, `"fading"`, `"on"`) and `halo`; a list `state`, `cue`, `next` and `level`; a fader or Grand Master
  `level` and `max`; blackout `on`. Changes go as
  `{"v":1,"type":"easy_tiles","tiles":[{"section":0,"tile":2,"state":"on"}]}`, changed tiles only, at most 10 messages
  a second. It never carries the Easy code, whether there is one, a password, the patch (RMT-06), or anything of the show that no tile
  shows. Tests `rmt_21_…` (each kind, the rate, nothing else in the message).

### The Easy page: the screen
- **RMT-22** **The Easy screen, for fingers.** One page with script and style inline, as RMT-09. A thin bar with the
  show name, the output dots, the connection (RMT-23) and the clock; below it the sections and tiles as EZY-09 shows
  them, in its colours, without the playback's icon. Tiles are at least 160 × 110 px and as many to a row as fit,
  landscape and portrait; on a phone (375 px) two to a row, a list tile over the full width. A tile fires when the
  finger lifts on it, once, and not when the finger scrolled; it shows the press at once, but its state only as the
  engine reports it. A level bar moves by the distance dragged and never jumps (UI-37), stops at its cap, sends at
  most 20 levels a second and always the last one; a touch that starts on a bar never scrolls the page. Several
  fingers on several tiles work. No zoom, text selection or callout on a long press. A mouse works the same, so a
  Mac's browser does too. The page holds no lighting logic: it sends section, tile and level and draws what RMT-21
  says. Verified in the run (RMT-33).
- **RMT-23** **Connection loss is plain to see.** When no beat came for 3 s, or the socket closes, the page covers the
  tiles with "Console offline: the lights stay as they are" and takes no touches. A touch made then is not kept and
  not sent later. It tries again every 2 s with its token, gives up an attempt that hangs after 5 s, and tries at once
  when the iPad wakes; once back it draws the engine's state afresh. On stage nothing changes: the engine runs on
  (IPC-44). *Borrowed:* Titan Remote's title bar shows the state of the connection; QLC+'s page reconnects but says
  nothing. Verified in the run.
- **RMT-24** **Nothing can hang.** The Easy page has no Flash, Swop or other button that acts while it is held
  (EZY-06), so a tablet that sleeps, drops or is closed leaves nothing held. A level bar under a finger when the
  connection goes stays at the last level that arrived; a cancelled touch ends the drag there. After the reconnect a
  finger still on the glass does nothing until it is lifted. Test `rmt_24_…` (a client killed in the middle of a drag:
  the level holds, the frames go on).
- **RMT-25** **Lock, another show, no view, no way out.** While the console is locked the page shows "Console locked"
  over the tiles and the engine refuses (IPC-50); it cannot be locked or unlocked from the page. Another show opened
  at the console shows its view; a show without one shows "<show> has no Easy view." until it has. There is no Leave
  Easy and no Easy code on the page: behind it there is nothing to leave to. Keeping the iPad itself on the page is
  iPadOS's Guided Access (RMT-32). Tests `rmt_25_…` (the lock, a show switch, no view).
- **RMT-26** **Several at once.** Up to 8 Easy clients; a ninth is told "Too many devices" and closed. All see the
  same state, the app's Easy screen included (EZY-15); the last touch wins, as with two clients today. A bar under a
  finger follows that finger, every other one follows the engine. *Borrowed:* grandMA3 limits its web remotes to 5.
  Tests `rmt_26_…`.
- **RMT-27** **Old iPads.** The Easy page works from **iOS 9.3** (iPad 2, iPad mini 1) and in current Safari, Chrome,
  Firefox and Edge. So its script is ES5 (no arrow functions, `let`, `const`, template strings, promises or `fetch`),
  its layout is flexbox without `gap` (no CSS grid), and it takes touch events beside pointer and mouse. A test scans
  the served page for what iOS 9.3 lacks; no simulator or inspector reaches that version, so a script error is shown
  on the page itself, and the proof is a run on a real one (gate 3). Test `rmt_27_…`.
- **RMT-28** **On the home screen.** The page carries Apple's home-screen tags and a 180 px icon at `/easy/icon.png`
  (built into the daemon, our own drawing), so *Add to Home Screen* gives "CMDMX Easy", which opens full screen
  without Safari's bars. It asks the password once more there, as iOS gives it storage of its own. No service worker:
  the page always comes from the console, so it is never older than the engine. The login answer carries the engine's
  `version`; a page left open over an update sees that it differs from its own and reloads itself. Tests `rmt_28_…`
  (the tags, the icon).

### The Easy page: limits
- **RMT-29** **Plain HTTP on the local network.** As RMT-03 and LNK-18: the password, the tokens and the taps cross
  the network readable to anyone on it who listens, and such a listener could log in. What stands in for encryption:
  off by default, 8 characters, RMT-05's tries, the `Origin` check (RMT-03), only the tiles (RMT-19), and, new for the
  whole remote listener, only peers with a local address (LNK-03's list), so a forwarded port does not open it to the
  internet. HTTPS stays later work. A page over plain HTTP cannot keep the iPad's screen on (browsers allow that over
  HTTPS only): Auto-Lock is set on the iPad (RMT-32). Tests `rmt_29_…` (a public address refused on `/`,
  `/easy` and `/ws`).
- **RMT-30** **The engine does not notice.** The page's state is made once for all Easy clients and outside the output
  path; each client has its own thread and bounded queue (IPC-07). With 8 Easy clients on the demo show with `--demo`,
  one of them never reading, no DMX frame is skipped (the Art-Net sequence has no gap) and the daemon's CPU rises by
  at most 5 % of one core over the same show without clients; the PR carries that number. Test `rmt_30_…` (the
  frames).

### The Easy page: console, manual and run
- **RMT-31** **In the console.** The Remote screen (RMT-15) gets two parts under one Port: *Patch on a phone* (as
  today) and *Easy on a tablet*: a password (dots, never read back), Turn on / Turn off, and while on the address with
  `/easy`, its QR code and how many tablets are connected. Without an Easy view in the show it says "This show has no
  Easy view yet" with a button to the Easy editor; turning on is still allowed. The QR code holds the address only,
  never the password. On Mac 2: "Set on <name of Mac 1>" (LNK-16). The app's CPU stays in UI-70's budget. Verified by
  `swift build` and the run.
- **RMT-32** **The manual** (WEB-33) gets *Easy on a tablet*: turn it on, scan, log in, add to the home screen;
  Auto-Lock on Never and the charger in; Guided Access to keep a volunteer on the page; what offline and locked look
  like; that a new password logs every tablet out; which iPads work; and that it belongs on the venue's own secured
  Wi-Fi, not a guest network. `easy.md` in the manual points to it. Written for any venue.
- **RMT-33** **The run.** `tests/manual/easy-tablet.md` on Art-Net, Claude driving a desktop browser at 1024 × 768,
  768 × 1024 and 375 × 667: on and off, a wrong password, the patch login refused here and the Easy password there,
  every kind of tile, a solo section, a cap, two pages at once beside the app's Easy screen, an edit of the view live,
  the lock, a show switch, the engine stopped and started under the page (no password asked), a page frozen for 30 s
  with a tap waiting (nothing changes late). `tests/hardware/easy-tablet.md` is the owner's (gate 3): an old iPad and
  a current one on real Wi-Fi: every tile, the home-screen icon full screen, sleep and wake, Wi-Fi off in the middle
  of a drag, Guided Access. `tests/hardware/church.md` gains an optional line: the volunteer runs part of the service
  from the iPad.

## Out of scope (this spec)
HTTPS (owner decision 3); more than one login per page, or rights per user (IDEA-34); faders, cues and playbacks on
the patch page; adding, removing, renumbering or changing the mode from the phone (owner
decision 1); the DMX values on the card's channels (the DMX view, UI-61, can come to the card later); a
highlight apart from the console's selection (owner decision 2).

Out of scope for the Easy page (RMT-17..33), later: a page for the LD with playback pages, the faders of a page and
the cue list (TouchOSC keeps that, CTL-60..66); Flash and Swop; palettes, colour or the programmer; a view of its own
per tablet, or several Easy views (EZY); building the view on the tablet; the playback's icon on a tile; haptics;
Bonjour or a name in place of the address; IPv6; HTTPS and with it the screen kept on; a native iPad app; use over the
internet.

## Owner decisions (2026-11-06, IDEA-42)
1. The page edits universe, address and name of fixtures that are patched; adding and removing stay on the
   console. Park and Unpark on the card are proposed with P1-35 (the stage case: a lamp that does not hang).
2. Highlight goes through the console's own selection and Highlight: simple, and the operator at the console
   sees it. Not chosen: a highlight layer of its own.
3. Proposed, to approve with this spec: plain HTTP. HTTPS on a LAN needs a self-signed certificate that every
   phone warns about; the login keeps strangers out of the patch, not out of the Wi-Fi.

## Owner decisions (P2-19, 2026-12-16: "Akkoord, alles", every recommendation accepted)
1. **What can the tablet operate?** *Recommended:* the Easy view only (RMT-19). An LD can put level bars, the cue
   list's Go and the Grand Master on it. Not chosen: a page with all playbacks and faders; later, as its own spec.
2. **Its own password,** apart from the phone's patch login and from Network for a second Mac (RMT-17, 18).
   *Recommended: this.* Not chosen: one login for everything.
3. **The login lasts** until you set a new password, also over a restart of the engine (RMT-18). *Recommended: this,*
   so a volunteer is not stopped by a password in a show; a lost iPad is shut out by a new password.
4. **How old an iPad?** *Recommended:* from iOS 9.3, so an iPad mini 1 as used for TouchOSC today works (RMT-27). It
   costs an older way of writing the page and a check on the real iPad. Not chosen: from iOS 12.5 (iPad mini 2 and
   later).
5. **No Leave Easy on the tablet,** and no Easy code (RMT-25); Guided Access holds the iPad on the page. *Recommended:
   this.*
6. **Plain HTTP** stays, as for the phone and the second Mac, now refused outside the local network for both pages
   (RMT-29). *Recommended: this.* The iPad's screen must then be kept on in its own settings.
7. **The release the first service runs on** becomes 0.13.0 in place of 0.12.0, as 0.12.0 has no Easy mode (REL-26).
   *Recommended: this.*
8. **Builds:** WRB-01 + WRB-02 (the engine's side), then WRB-03 + WRB-04 + WRB-05 (the page, the console's screen,
   manual and run). *Recommended: this.*
