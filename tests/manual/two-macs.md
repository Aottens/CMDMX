# Operating from a second Mac (LNK-08, 09, 13, 14, 15, 17) — template

The app's side of the link has no test target (no Swift unit tests, CLAUDE.md), so it is checked by hand. Copy to
`tests/manual/runs/<date>-<task>.md` and tick it there. Claude drives the daemon, both apps and an Art-Net listener;
each step message shows done/total ("Stap 3/12"). Never the Demo show on the real rig.

## Part A: one Mac, two apps (Claude)

The second app connects to this Mac's own listener on loopback, which the daemon serves (DECISIONS 2026-12-13).
On one Mac both apps share UserDefaults and the Keychain, so what LNK-08 keeps per Mac is checked in part B.

Setup:
- `rm -rf /tmp/cmdmx-link && mkdir /tmp/cmdmx-link`
- Daemon ("Mac 1"): `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-artnet --no-sacn
  --no-serial --show-dir /tmp/cmdmx-link --demo` (no output: part A checks the console over IPC).
- The listener: `link.set {"password":"<test password>"}` over IPC on loopback (Settings › Network is LNK-04).
- App ("Mac 2"): `cd subprojects/app && swift build -c release && scripts/bundle-app.sh` and start it with
  `open -n .build/CMDMX.app --args --connect 127.0.0.1`. The bundle's own engine finds port 7319 taken (REL-11).
- After the run: `defaults delete nl.colourmotion.dmx linkConsole` and the Keychain item *CMDMX link* for
  `127.0.0.1:7322`, so the owner's app starts on its own engine again.
- A GDTF imported in the run lands in the owner's real profiles folder (`~/Library/Application Support/CMDMX/profiles`),
  not in `--show-dir`: move the files the run made to the Trash.

### Connect (LNK-13)
Claude cannot type into a password field, so the owner types the test password Claude gives in chat, once.
- [ ] `--connect` with no password in the Keychain opens **File › Connect to a Mac…** with the address filled in.
- [ ] The sheet lists this Mac's console by its computer name (Bonjour, `_cmdmx._tcp`).
- [ ] A wrong password: the sheet says "Wrong password"; the app still shows the engine it showed before.
- [ ] The right password: the sheet closes, the status bar reads "On <name>" in the accent colour, the window
      title gains it; the daemon's `link.clients` lists the app's Mac name.
- [ ] The Keychain holds a generic password *CMDMX link* for the console; `defaults read nl.colourmotion.dmx`
      shows no password.

### Working (LNK-08, 09, 15)
- [ ] A fader moved in the app shows on the daemon (IPC); a `fader.set` sent over loopback shows in the
      app's fader.
- [ ] The daemon logs no `surface.follow` and no `surface.armed` from the network client (LNK-09).
- [ ] Lock from the app: the cover shows; the daemon is locked; unlock with the code from the app.

### Dropping and coming back (LNK-14)
- [ ] Stop the daemon: the status bar reads "<name> offline: retrying"; no engine of this app starts (no second
      `cmdmx-daemon` process, REL-31 does not fire).
- [ ] Start the daemon again: within a few seconds the app is back on it, logged in with the Keychain's password,
      and shows its show.
- [ ] Quit the app and start it again without `--connect`: it connects to the same console.
- [ ] Quit asks, says the console keeps running, and the daemon still runs after it.
- [ ] **File › Use this Mac's engine**: the status line goes, the app starts its own engine (or, with the port taken,
      says another engine runs, REL-11) and the next launch starts on this Mac's engine.

### Settings › Network and what waits for Mac 1 (LNK-10, 11, 12, 16)
A second app on this Mac's own engine plays Mac 1 (`open -n .build/CMDMX.app`, no `--connect`; the bundle has no
engine, so it finds the daemon on 7319).
- [ ] Mac 1's **Network** screen (beside Remote): Turn on with a password and port 7322; it reads "On", this Mac's
      name and its addresses; the connected Macs list the remote app by name and 127.0.0.1. A password of 7
      characters is refused; Turn off closes the remote app's connection, Turn on brings it back.
- [ ] The remote app's Network and Remote screens show "Set on <name>" and nothing to edit.
- [ ] The remote app's Show screen reads "Shows on <name>" over the list; its Show in Finder is disabled.
- [ ] Import GDTF… in the remote app: a `.gdtf` file is sent as `data` and the report shows as on Mac 1; the profile
      is in the daemon's library.
- [ ] Disabled in the remote app, with "Do this on <name>" as help: media Import… and drop, Replace…, Reveal in
      Finder, Collect, Show engine log, Window › CMDMXVIZ. Report gives the notice "Report written on <name>: <path>"
      and opens nothing.

## Part B: two Macs (owner and Claude, LNK-05)

Written by LNK-05: Bonjour between two Macs, what stays per Mac (LNK-08), surfaces on Mac 1 only (LNK-09), the
lock and the assistant from both Macs (LNK-15), Wi-Fi off on Mac 2 while a cue runs, Quit on Mac 2.
