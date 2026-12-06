# Rig plan checklist (PLN-10..17) — template

The rig plan's home run (PLN-18), checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step, the owner's too, and listens to
Art-Net; each step message shows done/total ("Stap 3/10"). Art-Net goes to 127.0.0.1 only: never run this on the
real rig (the Demo show's fixtures light real lamps).

Setup, with a temp shows folder so the real ones stay untouched:
- `rm -rf /tmp/cmdmx-plan && mkdir -p /tmp/cmdmx-plan/Shows /tmp/cmdmx-plan/Profiles`
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-plan/Shows --profiles-dir
  /tmp/cmdmx-plan/Profiles --ipc-port 7353 --no-sacn --no-serial` on the Demo show; over IPC its Art-Net node set to
  127.0.0.1 and its sACN and serial nodes disabled before Art-Net goes on.
- App: a release bundle with its own bundle id (so the owner's remembered switches stay as they are), started with
  `--ipc-port 7353 -consoleMode NO -workspace 1` (Fixtures + Groups), its Fixtures window on **Plan**.
- IPC by `scripts/ipc-send.py --port 7353`; places read from the autosave in `/tmp/cmdmx-plan/Shows`; Art-Net
  universe 0 logged on UDP 6454.

## Placing (PLN-13, PLN-14, PLN-16)
- [ ] Stap 1: every fixture unplaced: the plan says "No fixture is placed yet." and the Not placed strip lists them
      all in handle order. **Edit** turns blue and grid lines show. The **Grid** menu set to 1 m: the lines widen and
      the show's `plan_grid` is 1.
- [ ] Stap 2: 201 dragged from the strip onto the plan lands on a grid point and leaves the strip; 202 dropped with ⌘
      held lands off the grid (owner: computer use sends no ⌘ with a drop). 202 dragged back onto the strip is unplaced
      again. A tap on a strip symbol selects it.

## Arranging (PLN-15)
- [ ] Stap 3: with nothing selected, **Line** sends nothing and says what to select. `201 Thro 208 Enter`, **Line**
      with spacing 1: 201 … 208 at x 0 … 7 in a row. Its sheet opens next time with 1 filled in.
- [ ] Stap 4: `211 Thro 216 Enter`, **Grid** then **Circle** with radius 2: six fixtures evenly on a circle, the first
      at the front, clockwise, each turned outwards. **Align** ▸ Front edge and **Distribute** ▸ Across on 101–104 move
      only those.

## Dragging (PLN-13)
- [ ] Stap 5: with 211–216 selected, 211 dragged a few metres: the held symbol lands on the grid, the circle keeps its
      shape (the distances between the six are unchanged in the autosave). One unselected symbol dragged moves alone.
- [ ] Stap 6: **Undo** once puts the whole circle back where it was: a drag is one undo step.

## Selecting and fanning (PLN-12, with Edit on and off)
- [ ] Stap 7: Clear, a box dragged left to right over the 201–208 row: selection 201 … 208; Dimmer at 50 %, Fan ▸
      **Line**, the Dimmer wheel up: Art-Net rises from 201 to 208.
- [ ] Stap 8: Clear, the same box right to left: selection 208 … 201; the same fan falls from 201 to 208.

## The Patch table (PLN-17)
- [ ] Stap 9: the Patch table shows X, Y, Z and Rot; empty for an unplaced fixture. 201–208 selected, Z typed as 4:
      all eight at z 4 in one undo step. X of 208 cleared: it asks, and **Confirm unplace** takes 208 off the plan.

## Edit is per window (PLN-13) and PLB-02's open points
- [ ] Stap 10: Edit on in Fixtures + Groups, a visit to Colour and back: Edit is off. ⌥-drag on empty plan pans
      (owner: computer use sends no ⌥ with a drag). With Colour's Fixtures window also on Plan, Accessibility Inspector
      finds no "Fixture 201" button of Colour's plan while Fixtures + Groups shows (owner).

## After
- [ ] `swift build` clean; `scripts/app-cpu.sh --plan` within UI-70's budget; the daemon log has no panic; the run's
      processes stopped, the test bundle and `/tmp/cmdmx-plan` removed.
