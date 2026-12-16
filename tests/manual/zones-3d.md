# Zones in 3D checklist (ZON-26..28) — template

ZON-28's hand check, by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total ("Stap 3/14"). Art-Net goes to 127.0.0.1 only, and the Demo show is never opened on output.

Setup, so the real shows stay untouched:
- `rm -rf /tmp/cmdmx-zones3d && mkdir -p /tmp/cmdmx-zones3d/Shows /tmp/cmdmx-zones3d/Profiles`, and a copy of a show
  with a rig on the plan in `Shows` (here *Kerk*). In the copy: the Art-Net node to 127.0.0.1, sACN and serial removed.
- **Before the first start** write `{"last_show":"<the copy's name>"}` to `/tmp/cmdmx-zones3d/Shows/state.json`: without it
  the daemon opens the Demo show, whose Art-Net goes out as a broadcast. Start once with `--no-artnet` and check that the
  log says `show: <the copy>` before starting with Art-Net.
- Daemon: `cmdmx-daemon --show-dir /tmp/cmdmx-zones3d/Shows --profiles-dir /tmp/cmdmx-zones3d/Profiles --ipc-port <port>
  --no-sacn --no-serial`. App: a bundle with its own bundle id, no daemon inside, `--ipc-port <port> -consoleMode NO
  -workspace 1`. Art-Net read on 127.0.0.1:6454, filtered on the rig's universe (another session may send too).
- Heights of *Kerk* (owner, 2026-12-11): a deck 10 × 5 × 0.6 m (height assumed), trusses on both edges 4.5 m up. So the
  movers that stand on the deck at z 0.6 and everything that hangs at z 4.5, set in Stap 2 and 3.

## The Plan in three views (ZON-26)
- [ ] Stap 1: the Plan's title row has **Top · Front · Side** beside Edit, Fit and ⋯, readable at the usual window width;
      Front and Side each open fitted, with the same symbols, colours and marks; a tap and a box select there.
- [ ] Stap 2: Edit, the hanging fixtures selected, **Height** `4.5`: Front and Side show them at 4.5 m, x and y
      unchanged; one ⌘Z takes it back, ⇧⌘Z puts it again. The movers `0.6` the same way.
- [ ] Stap 3: **Height** from `3` to `4.5` over a row: an even line in selection order, as Front shows; undone. An
      unplaced fixture in the selection stays unplaced.
- [ ] Stap 4: in Front a fixture dragged changes x and z and keeps y; in Side y and z and keeps x; snapped to the grid
      (⌘: not), one undo step each.
- [ ] Stap 5: in Front, **Draw Zone** and a drag over the whole rig: a zone on plane Front, in Front only; moved, resized
      and turned by its handles, one undo step each. **Zone from Selection** in Side makes a Side zone around the
      selection.

## The Composer (ZON-27)
- [ ] Stap 6: the header has **Plane**, **Depth** (near and far, empty for none); the Front zone's preview stands upright
      (a Linear layer turned 90° runs from bottom to top).
- [ ] Stap 7: **Tilted** shows *Pan* and *Tilt*; the plan shows its outline in all three views and it follows them.
- [ ] Stap 8: **Volume** gives the zone a box, seen on Top, Front and Side; **Slice** shows, Depth goes; its corners in
      Front change the height, on Top the width and depth. The browser and the + menu offer *Plane3*, *Sphere* and
      *Noise3* now, and not on a flat zone.

## On Art-Net (ZON-28)
- [ ] Stap 9: a `Front` zone with a `Linear` wipe at 270° runs from the movers up to the truss (90° runs down: angles turn
      clockwise, FX-83; ZON-28 says 90°, the owner decides about its text).
- [ ] Stap 10: a `Top` zone with depth near 3 lights only what hangs; far 1 only what stands on the deck (*Output* on
      *Both*: movers alone get colour only on *Auto*, ZON-10).
- [ ] Stap 11: a volume with a `Sphere` grows from the middle of the stage.
- [ ] Stap 12: a `Plane3` rises from the deck to the truss.

## The CPU and after
- [ ] Stap 13: the show saved and opened again: planes, depths, the box and the heights are as they were.
- [ ] Stap 14: `scripts/app-cpu.sh --composer` within UI-70 (idle 5 %, demo 15 %).
- [ ] `swift build` clean; the daemon log has no panic; the run's processes stopped, the test bundle, its UserDefaults
      and the temp folder removed; the real show file unchanged.

## By hand
What a run in the background cannot reach (pop-up menus, tile drags, modifier keys); tick it once at the Mac.
- [ ] The Plan's ⋯ menu in Front: **Draw Zone** and **Zone from Selection** make a Front zone.
- [ ] The Composer's **Plane** and **Slice** menus and the layer **+** menu; *Sphere* dragged from the browser onto the
      layers of a volume.
- [ ] ⌘ while dragging a fixture in Front: no snap. ⇧-scroll on *Pan* and *Tilt*: 10° a step.
