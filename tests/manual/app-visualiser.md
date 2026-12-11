# CMDMXVIZ from the app (UI-100..102, REL-32) — template

UI-102's hand run: the menu item, a running one brought forward, a missing helper, quitting together and apart, an app
crash. Copy to `tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message
shows done/total ("Stap 3/8"). Art-Net goes to 127.0.0.1 only; the Demo rig never leaves the Mac.

Setup, with a temp shows folder so the real shows stay untouched:
- `rm -rf /tmp/cmdmx-appviz && mkdir -p /tmp/cmdmx-appviz/Shows`; a copy of the Demo show in it, `state.json`
  `{"last_show":"Demo"}` (or the daemon's `--demo` on the empty folder).
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-appviz/Shows --ipc-port <port>
  --no-sacn --no-serial`, Art-Net to 127.0.0.1.
- App: `VIZ=1 subprojects/app/scripts/bundle-app.sh` (REL-32), then the bundle copied to a run-only bundle with its
  own bundle id and no daemon inside (so it talks to the daemon above), started with `open -n … --args --ipc-port
  <port> -consoleMode NO -workspace 1`. Remove it after.

## Opening (UI-100)
- [ ] Stap 1: **Window › CMDMXVIZ**: a window titled CMDMXVIZ opens with the Demo rig; CMDMXVIZ has its own name in the
      Dock and the menu bar. `ps` shows `cmdmx-viz --ipc-port <port>`, run from the bundle's `Contents/Helpers`.
- [ ] Stap 2: a fader up in CMDMX lights that fixture's beam in CMDMXVIZ.
- [ ] Stap 3: CMDMX in front, **Window › CMDMXVIZ** again: the same window comes to the front; `ps` shows one
      `cmdmx-viz`.
- [ ] Stap 4: the app locked (⌘L): the item still brings CMDMXVIZ forward. Unlock.

## Quitting (UI-101)
- [ ] Stap 5: ⌘Q in CMDMXVIZ quits only it; CMDMX stays. The item opens it again.
- [ ] Stap 6: ⌘Q in CMDMX, Cancel: both stay. ⌘Q, Quit: CMDMXVIZ is gone within 2 s.
- [ ] Stap 7: open the app and CMDMXVIZ again, `kill -9` the app: CMDMXVIZ stays, dimmed. Open the app again,
      **Window › CMDMXVIZ** brings that same one forward (one `cmdmx-viz`); ⌘Q in CMDMX quits both.

## Without the helper (UI-100, REL-32)
- [ ] Stap 8: a bundle built without `VIZ=1`: **Window › CMDMXVIZ** says "CMDMXVIZ is not in this build" in the
      message zone; the app goes on.

## After
- Stop the daemon, remove the run-only bundle and `/tmp/cmdmx-appviz`.
