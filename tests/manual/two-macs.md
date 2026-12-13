# Operating from a second Mac (LNK-08, 09, 13..18) — template

The app's side of the link has no test target (no Swift unit tests, CLAUDE.md), so it is checked by hand. Copy to
`tests/manual/runs/<date>-<task>.md` and tick it there. Each step message shows done/total ("Stap 3/12").
**Never the Demo show on the real rig**: its fixtures on 9–150 light real lamps.

- **Part A**, one Mac, two apps: Claude does every step, the owner only types a password Claude gives in chat.
- **Part B**, two real Macs: gate 3, only the owner can tick it (LNK-17).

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
- An Art-Net listener on UDP 6454 that counts frames per second and the largest gap, and prints DMX 1–8.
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
      Mac 1 has made no edit of its own, UI-79 asks for a second Undo, FIX-78).
- [ ] Mac 1's workspace and screen do not follow Mac 2's (each app keeps its own).
- [ ] No `surface.follow` or `surface.armed` comes from Mac 2 (LNK-09).

### Lock (LNK-15)
- [ ] Lock with a code from Mac 2: both apps show the cover, a change from Mac 1 is refused; the code unlocks from
      Mac 1.

### What waits for Mac 1 (LNK-11, 12)
- [ ] Mac 2's media Import… and Collect, Show engine log and Window › CMDMXVIZ are disabled with "Do this on <name>"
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

The owner's MacBook ("Mac 2") and the church Mac ("Mac 1"), both on the same network, the installed CMDMX of the same
release on both. **Art-Net only**: no Eurolite, no lamps. Mac 1 opens a copy of *Kerk* (never the Demo show).
Copy this part to `tests/manual/runs/<date>-LNK-05-two-macs.md` and tick it there. While Mac 2 is on the network,
Claude can count Mac 1's Art-Net frames on it (a listener on UDP 6454) and read Mac 1's values.

### Setup
- [ ] Both Macs on the same network (the church's own Wi-Fi or a cable, not a public Wi-Fi: LNK-18).
- [ ] Mac 1: CMDMX open on a copy of *Kerk*; its Output screen sends Art-Net to the network, no Eurolite line on.
- [ ] Mac 1: **Network** (beside Remote): a test password of 8 or more characters, port 7322, **Turn on**. It reads
      "On", Mac 1's name and its address (write the address down).
- [ ] Mac 2: the installed CMDMX started on its own engine: the status bar reads Engine online, `pgrep -l
      cmdmx-daemon` on Mac 2 shows one engine.

### Connect (LNK-13, 14)
- [ ] Mac 2: **File › Connect to a Mac…** lists Mac 1 by name (Bonjour), with no address typed.
- [ ] A wrong password: the sheet says "Wrong password"; Mac 2 still runs its own show and engine.
- [ ] The right password: the sheet closes, the status bar reads **On** with Mac 1's name. On Mac 2, `pgrep -l
      cmdmx-daemon` finds nothing: Connect stopped the bundled engine, so only Mac 1 sends DMX. Mac 1's Network
      screen lists Mac 2 by name and address, and the message history says "<Mac 2> connected".
- [ ] Wait 30 s: still no engine on Mac 2 (losing nothing starts nothing, REL-31).

### One console from two Macs (LNK-07, 08, 09)
- [ ] A fader on Mac 2 moves on Mac 1 within a moment, and one on Mac 1 moves on Mac 2.
- [ ] A selection made on Mac 2 shows on Mac 1, and the other way round.
- [ ] A group recorded on Mac 2 shows on Mac 1; a cue recorded on Mac 1 shows on Mac 2.
- [ ] Undo on Mac 1 takes back the last of those, whoever made it; it goes on Mac 2 too.
- [ ] What stays per Mac: another workspace, the day theme and the keypad switched on Mac 2 do not change Mac 1.
- [ ] A surface on Mac 1 (the Stream Deck or the BCF2000, if one is on the desk) works for the console; plugged into
      Mac 2 it does nothing.

### Lock and the assistant (LNK-15)
- [ ] Lock with a code from Mac 2: both Macs show the lock cover and refuse changes; the code unlocks it from Mac 1.
- [ ] The assistant's switch on Mac 2 shows on Mac 1 and the other way round.

### Files (LNK-10, 11, 12)
- [ ] Mac 2's Show screen reads "Shows on <Mac 1>" and lists Mac 1's shows.
- [ ] Import GDTF… on Mac 2 with a file from Mac 2's disk: the profile is in Mac 1's library.
- [ ] Media import on Mac 2 is disabled and says "Do this on <Mac 1>".

### The network goes (LNK-14, 17)
- [ ] A cue with a long fade (20 s or more) started from Mac 1. Turn Wi-Fi off on Mac 2 for 30 s: Mac 1's Output
      screen (its DMX view) goes on changing and the fade ends as it would; Mac 2's status bar reads "<Mac 1>
      offline: retrying".
- [ ] Wi-Fi back on: within a few seconds Mac 2 is on Mac 1 again and shows the console as it is now.
- [ ] Mac 1 has no engine change and no warning from the drop, only "<Mac 2> left" and "<Mac 2> connected".

### Leaving (LNK-14)
- [ ] Quit on Mac 2: it asks and says Mac 1 keeps running. Quit: Mac 1 runs on, its Art-Net goes on, its Network
      screen no longer lists Mac 2.
- [ ] Start CMDMX on Mac 2 again: it connects to Mac 1 by itself.
- [ ] **File › Use this Mac's engine** on Mac 2: Mac 2 starts its own engine (Engine online, one `cmdmx-daemon`).
      Mac 1 runs on.
- [ ] Mac 1: **Network › Turn off**. Mac 2's Connect sheet no longer lists it.

Afterwards: delete the test password's Keychain item *CMDMX link* on Mac 2 (Keychain Access), so a later connect
asks again.
