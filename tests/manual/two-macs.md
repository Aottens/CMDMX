# Operating from a second Mac (LNK-08, 09, 13..18) — template

The app's side of the link has no test target (no Swift unit tests, CLAUDE.md), so it is checked by hand. Copy to
`tests/manual/runs/<date>-<task>.md` and tick it there. Each step message shows done/total ("Stap 3/12").
**Never the Demo show on the real rig**: its fixtures on 9–150 light real lamps.

- **Part A**, one Mac, two apps: Claude does every step, the owner only types a password Claude gives in chat.
- **Part B**, two real Macs: gate 3, only the owner can tick it (LNK-17): `tests/hardware/two-macs.md`.

## Part A: one Mac, two apps (Claude)

"Mac 2" connects to this Mac's own listener on loopback, which the daemon serves (LNK-03). Both apps share the
Keychain; each has a bundle id of its own, so their UserDefaults stay apart and the owner's app is untouched. What
LNK-08 keeps per Mac is checked for real in part B.

Setup:
- `rm -rf /tmp/cmdmx-link && mkdir -p /tmp/cmdmx-link/Shows /tmp/cmdmx-link/Profiles`
- Daemon ("Mac 1"), with a temp `HOME` so `state.json` and the listener's password stay out of the owner's:
  `HOME=/tmp/cmdmx-link subprojects/engine/target/release/cmdmx-daemon --demo --show-dir /tmp/cmdmx-link/Shows
  --profiles-dir /tmp/cmdmx-link/Profiles --ipc-port 7352 --no-sacn --no-serial`. The Demo show's Art-Net line
  broadcasts: at once set it to **127.0.0.1** and disable the other lines (`output.edit` over IPC).
- `scripts/artnet-count.py` (UDP 6454): frames per 5 s, the largest gap and DMX 1–8.
- The listener: `link.set {"password":"<throwaway test password>"}` over IPC on loopback.
- Two copies of a `bundle-app.sh` release bundle (no daemon inside) in `~/Applications`: `CMDMX-lnk-a.app`
  ("Mac 1", bundle id `nl.colourmotion.dmx.lnka`, `--ipc-port 7352 -consoleMode NO`) and `CMDMX-lnk-b.app` ("Mac 2",
  `nl.colourmotion.dmx.lnkb`, `--connect 127.0.0.1 -consoleMode NO`). Computer use drives one at a time (two apps
  with one bundle id cannot be told apart).
- After the run: both apps and the daemon stopped, both bundles and their UserDefaults domains removed, the Keychain
  item *CMDMX link* for `127.0.0.1:7322` deleted, `/tmp/cmdmx-link` removed. `defaults read nl.colourmotion.dmx
  consoleMode` is as before the run (the owner's app).

### Connect (LNK-13)
- [ ] Mac 2 with `--connect` and no password in the Keychain opens **File › Connect to a Mac…** with the address
      filled in; the list shows this Mac's console by its computer name (Bonjour, `_cmdmx._tcp`).
- [ ] A wrong password: the sheet says "Wrong password", Mac 2 shows no console. The right one: the sheet closes,
      the status bar reads "On <name>" in the accent colour, the window title gains it, the daemon's `link.clients`
      lists Mac 2, the Keychain holds *CMDMX link*, Mac 2's UserDefaults hold no password.

### One console from two apps (LNK-07, 08, 09)
- [ ] A fader on Mac 2 moves on Mac 1; a fader on Mac 1 moves on Mac 2.
- [ ] A fixture selected on Mac 2 is selected on Mac 1 and the other way round (one selection).
- [ ] A group recorded on Mac 2 shows in Mac 1's Groups window; Undo on Mac 1 removes it on both (one undo; while
      Mac 1 has made no edit of its own, UI-79 asks for a second Undo).
- [ ] That question on Mac 1 says "Undo Record group n, done on the other Mac? Undo again to go ahead" and the softkey has no
      "(earlier)", also after a fader was moved on Mac 1; the same on Mac 2 for a step of Mac 1 (UI-79).
- [ ] Mac 1's workspace and screen do not follow Mac 2's (each app keeps its own).
- [ ] No `surface.follow` or `surface.armed` comes from Mac 2 (LNK-09).

### Lock (LNK-15)
- [ ] Lock with a code from Mac 2: both apps show the cover, a change from Mac 1 is refused; the code unlocks from
      Mac 1.

### What waits for Mac 1 (LNK-11, 12)
- [ ] Mac 2's media Import… and Collect, Show engine log, Window › CMDMXVIZ and File › Import MVR… and Export MVR… (UI-108) are disabled with "Do this on <name>"
      as help.
- [ ] Import GDTF… on Mac 2 with a file outside the daemon's folders: the profile lands in the daemon's
      `--profiles-dir`.

### The network goes (LNK-14, IPC-44)
- [ ] A cue fading on Mac 1 with Art-Net counted: Mac 2's app frozen for 30 s (`kill -STOP`, the closest to Wi-Fi off
      on one Mac): the Art-Net frames go on without a gap, Mac 1 works on; `kill -CONT`: Mac 2 shows the console as
      it is now.
- [ ] Stop the daemon: Mac 2 reads "<name> offline: retrying", no engine of its own starts (REL-31 stays off). Start
      it again: Mac 2 is back within a few seconds, logged in with the Keychain's password.
- [ ] Quit Mac 2: it asks, says <name> keeps running; after it the daemon and the Art-Net frames go on. Start it
      without `--connect`: it connects to the same console.
- [ ] **File › Use this Mac's engine**: the status line goes, the next launch starts on this Mac's engine.

## Part B: two Macs (owner, gate 3)

Part B needs a second real Mac, so it is a gate-3 checklist of its own: `tests/hardware/two-macs.md`.
