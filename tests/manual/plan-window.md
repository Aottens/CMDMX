# The Plan window checklist (PLN-28..31) — template

PLN-32's hand check, by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message shows done/total
("Stap 3/8"). Art-Net goes to 127.0.0.1 only and the Demo show is never opened: the run uses a copy of *Kerk*, whose rig
is placed.

Setup, with a temp shows folder so the real show stays untouched:
- `rm -rf /tmp/cmdmx-plan-window && mkdir -p /tmp/cmdmx-plan-window/Shows /tmp/cmdmx-plan-window/Profiles`; copy
  `~/Documents/CMDMX/Shows/Kerk.cmdmx.json` and the saved profiles in, `state.json` `{"last_show":"Kerk"}`; in the
  copy the Art-Net node's target set to 127.0.0.1 and the sACN and serial nodes disabled.
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-plan-window/Shows --profiles-dir
  /tmp/cmdmx-plan-window/Profiles --ipc-port <port> --no-sacn --no-serial`.
- App: a release bundle with its own bundle id (its UserDefaults hold the Plan window's place, apart from the owner's),
  no daemon inside, started with `--ipc-port <port> -consoleMode NO -workspace 1`, Keys on.

## Opening (PLN-28)
- [ ] Stap 1: the Fixtures window on **Plan**: its title row reads Fixtures | Groups | Plan in full, then Edit, Fit,
      Expand and **Pop out**. Pop out opens a window "Plan · Kerk" with the placed rig, the Not placed strip, Edit and
      Fit, and no switch, Expand or Pop out. **Window › Plan** (⇧⌘P) while it is open brings it to the front; the
      Window menu lists Plan once.

## Keys and Edit (PLN-29)
- [ ] Stap 2: a box over a row in the Plan window selects it there and in the main window; `@ 50 Enter` typed with the
      Plan window in front sets the row to 50 % in the programmer.
- [ ] Stap 3: ⌘Z in the Plan window takes the 50 % back; ⇧⌘Z puts it back.
- [ ] Stap 4: **Edit** in the Plan window: grid lines and the Grid menu there, the Plan edit softkeys in the main
      window, and the Fixtures window's own Edit stays off. Esc in the Plan window ends its Edit; a second Esc clears
      the command line (UI-44).

## Where it was (PLN-30)
- [ ] Stap 5: the Plan window moved and resized (to the right half), the app quit with Quit and started again: the Plan
      window opens at the same place and size. Full screen, quit, start: it opens full screen.
- [ ] Stap 6: its close button closes only the Plan window; at the next start it stays closed. With a second screen
      (owner): on the second screen, quit, unplug it, start: it opens on the main screen.

## Lock and CPU (PLN-31)
- [ ] Stap 7: Lock with a code: the Plan window shows the same cover (Locked, the show, the clock, the code keypad) and
      takes no input on the plan; the code typed on its keypad unlocks both windows.
- [ ] Stap 8: `scripts/app-cpu.sh --plan-window` within UI-70's budget (idle 5 %, demo 15 %).

## After
- [ ] `swift build` clean; the daemon log has no panic; the run's processes stopped, the test bundle, its UserDefaults
      and the temp folder removed.
