# Module spec: the visualiser, CMDMXVIZ (VIS)

Owner: `subprojects/visualiser/` (its own Cargo workspace: `cmdmx-scene`, pure, and `cmdmx-viz`, the binary). Status:
**VIS-01..14 approved by owner 2026-12-11 (VIZ-02, every recommendation accepted).** Covers V1 of `specs/visualiser-brief.md` (section 11), approved by the owner
2026-12-11. Builds on `ipc.md` (IPC-01, 02, 03, 05, 58, 71), `plan.md` (PLN-01, 19, 27) and `brand.md`. The two early
CMDMX criteria the brief asks for (section 10, items 1 and 2) live in their own specs: `plan.md` PLN-33 (orientation)
and `patch.md` PAT-52 (a fixture uuid), with `showfile.md` SHW-46 and SHW-47.
References: the brief's sections 6 and 9 (coupling, Bevy); Capture and grandMA3's 3D viewer as the look to reach at V1:
cones in haze, a pool of light on the floor, nothing photoreal.

## Purpose
See the rig in 3D while programming at home. Open *Kerk*, open CMDMXVIZ, raise a fader: the cone of that fixture lights
in its colour at its place on the stage. V1 shows where the lamps hang and what colour and level they give, from what
the daemon already sends. It decodes no DMX, so movers point straight down until V2, and it changes nothing in the show.

## Definitions
- **CMDMXVIZ:** the product name (BRD-26). `cmdmx-viz` is the binary and its crate, `cmdmx-scene` the pure library.
- **Scene:** what `cmdmx-scene` holds: the stage (VIS-07) and one **body** per fixture with its place, kind, cells and
  light state. Plan coordinates (PLN definitions): x to the right as the audience sees it, y from the front edge to the
  back, z up, metres. Only `cmdmx-viz` turns them into the renderer's axes.
- **Light state:** a body's (or cell's) intensity and colour from IPC-58 (`i`, `rgb`).
- **Rest aim:** straight down, as every fixture is drawn in V1 (orientation comes with V2, PLN-33).

## Acceptance criteria

### The workspace and its check
- **VIS-01** **A workspace of its own.** `subprojects/visualiser/` is a Cargo workspace (stable Rust, edition 2021) with
  two crates: `cmdmx-scene` (library, no I/O, no renderer, the engine's crate-level lints: `unwrap_used`,
  `expect_used`, `panic`, `indexing_slicing` denied) and `cmdmx-viz` (the binary). V1 depends on no engine crate: it
  reads the daemon's JSON. Bevy is pinned to one exact version, with only the features it uses (no audio). The engine
  workspace does not depend on it and its `cargo test` does not build it. Test: CI (VIS-02).
- **VIS-02** **Its own CI pipeline** (amended by owner 2026-12-11, review of #441: a workflow of its own, not a job in
  `ci.yml`). `.github/workflows/visualiser.yml` has one job, `visualiser (Rust)`, that runs `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` and `cargo test` in `subprojects/visualiser/`, with its own build cache.
  It starts on every PR and every push to `main`, with no path filter on the workflow, so the check always reports;
  its first step compares the PR with its base and, when nothing under `subprojects/visualiser/` or the workflow file
  changed, ends the job as passed without building. The owner adds `visualiser (Rust)` to the ruleset *main: required
  checks* after its first run (ARV-10). Test: a PR that touches only the visualiser builds and tests it; one that does
  not passes in seconds.

### Connecting (cmdmx-viz)
- **VIS-03** **A client of the daemon.** `cmdmx-viz [--ipc-port <n>]` connects to `127.0.0.1:7319` (or the port)
  without an `Origin` header (IPC-02), takes the snapshot (IPC-03) and follows the deltas (IPC-05) as the app does. V1
  sends no command and no `hello`: it only reads. Without a daemon the window shows "CMDMX is not running" and it tries
  again once a second; when the connection drops it keeps the last scene on screen, dimmed, and reconnects, and a new
  snapshot replaces the scene whole. Tests `vis_03_…` against a test daemon (`cmdmx-daemon --ipc-port`): connect, the
  scene after the snapshot, a drop and reconnect.
- **VIS-04** **Bad input never stops it.** A message it cannot read, a field of the wrong type or an unknown fixture id
  in an output delta is skipped and logged once per kind of fault; the scene keeps its last good state and drawing goes
  on. Unknown message types and keys are ignored (IPC-41). Tests `vis_04_…` (garbage, a wrong type, an unknown id).

### The scene (cmdmx-scene)
- **VIS-05** **A body per patched fixture.** Each patched fixture in the snapshot (and in patch deltas: added, removed,
  placed, renumbered, profile changed) has one body, keyed by its `id`, with its `number`, `kind` (PLN-19), `place` and
  cells. A parked fixture (PAT-29) has none. A placed fixture's body hangs at its `place {x, y, z}`, turned by `rot`
  (PLN-01). Tests `vis_05_…` (the Demo rig's snapshot: one body each, at its place; a delta adds, moves and removes one).
- **VIS-06** **Unplaced fixtures in a row.** Unplaced fixtures stand in a row behind the stage so none is missing: in
  number order, 0.5 m apart, centred on x = 0, at y = the larger of the deepest placed y and the deck's depth (VIS-07),
  plus 1 m, standing on the room floor (z = −deck height); each carries its number as a label. Placing one (a delta) moves it to its place and closes the row.
  Tests `vis_06_…`.
- **VIS-07** **The stage from two numbers.** A floor and a deck: the deck is `--deck <width>x<depth>` metres (default
  `8x6`) with its top at z = 0, front edge on y = 0, centred on x = 0; `--deck-height <m>` (default 0.6) sets how far the
  room floor lies below it. The room floor is a plain grey plane, 40 × 40 m. Out-of-range values (width or depth
  outside 1 … 100, height outside 0 … 5) are refused at start with a message. Tests `vis_07_…` (parsing, defaults,
  refusals).
- **VIS-08** **Cells per cell.** A fixture with cells has one emitter per cell, placed as PLN-27 places them: in cell
  order, `cell_pitch` apart (default 0.1), centred on the place, along the fixture's left-to-right axis turned by `rot`;
  rot 0 puts cell 1 at the left as the audience sees it. Tests `vis_08_…` (a 4-cell bar at rot 0 and at rot 90, the
  default pitch).
- **VIS-09** **Live light.** An output entry (IPC-58) sets its body's light state; a cell entry (`"201.3"`) sets that
  cell only. The beam colour is `rgb` scaled by `i`; `rgb: null` (no colour attributes) is warm white, 3200 K. At
  `i = 0` there is no beam and the lens is dark. The scene keeps the latest value per entry; drawing reads it once per
  frame, so a burst of deltas costs no more frames. Tests `vis_09_…` (a delta lights a body, a cell, null colour, zero).

### Drawing (cmdmx-viz)
- **VIS-10** **Bodies by kind.** A generic body per `kind` (PLN-19), drawn to scale: `mover` a base, yoke and head;
  `wash` a can; `bar` a bar as long as its cells × pitch; `dimmer` a fresnel; `other` a box. Each has a lens that glows
  in its light state. Beam angles per kind, at rest aim: mover 15°, wash 25°, bar 10° per cell, dimmer 30°, other 20°
  (constants in one place, tuned in the run). Checked in the run (VIS-14).
- **VIS-11** **Beams and pools.** A lit body draws a cone from its lens along its rest aim until it meets the deck (inside
  the deck's outline) or the room floor, as an additive, see-through cone whose brightness follows the light state; and a
  pool of light where it lands (a spot light without shadows). Overlapping cones add up. Checked in the run.
- **VIS-12** **Looking around.** Drag orbits around a point on the deck, ⇧-drag or two-finger drag pans, scroll or pinch
  zooms; **F** returns to the front view (from the audience, eye height 1.7 m, 12 m from the front edge, the whole deck
  in view). A click on nothing does nothing in V1 (selection is V5). **P** shows the frame rate in a corner. The window
  is titled "CMDMXVIZ" and can go to any screen and full screen. Checked in the run.
- **VIS-13** **Fast enough.** With *Kerk*'s rig (about 30 fixtures) all lit, and with the Demo rig, CMDMXVIZ holds at
  least 60 frames per second in a 1440 × 900 window on the owner's MacBook Air, which stands for the church Mac too
  (brief, section 13). Measured with **P** in the run. If it cannot, the run says so and the renderer choice goes back to
  the owner (brief, section 9: Godot as the fallback); no V2 work starts before.

### Proof
- **VIS-14** **A hand run on Art-Net**, `tests/manual/visualiser.md`, Claude drives (`--show-dir /tmp/…`, a copy of
  *Kerk*): open the app and CMDMXVIZ; every patched fixture has a body, the placed ones where the Plan shows them, the
  unplaced in their row; a fader up lights its cones in the colour the Plan shows; a bar's cells light apart; a master
  at 0 darkens them; quitting and starting the daemon again reconnects; the frame rate of VIS-13. The manual gets a
  page *The visualiser* (how to start it, the keys, what V1 does not show yet).

## Out of scope for V1
Pan, tilt, zoom, gobos and any DMX decoding (V2); the app's menu item and shipping `cmdmx-viz` in the app bundle
(question 1); Art-Net, sACN and MVR input (V2, V4); stage parts beyond the deck, glTF, the scene contract and the
assistant (V3); selecting in 3D, screens and media (V5); volumetric fog (V5; the cones stand in for haze).

## Questions for the owner
Each with a recommendation.
1. **How V1 starts.** *Recommended:* by hand (`cmdmx-viz`, Claude starts it in the run), not from the app's menu and not
   in the app bundle yet. Bevy makes the bundle tens of MB larger and touches the release (REL); the menu item and the
   bundle come with V2, once the frame rate (VIS-13) has settled Bevy. Say if you want the menu item in V1.
2. **Criteria ids `VIS-nn`**, not `VIZ-nn` as the brief wrote. *Recommended:* `VIZ-nn` are already the backlog's task
   ids (VIZ-01, VIZ-02), and one id meaning two things breaks the tracking check (TRK-09).
3. **When the two CMDMX criteria are built.** Both cost no migration later: a field at 0 is left out of the file, and
   a uuid is given to an old show on load. *Recommended:* orientation (PLN-33) by the CMDMX session before V2, which is
   its first user; the uuid (PAT-52) before V4, the MVR build, which is its only user. Each is a small build of its own
   with its own schema step.
4. **Tilt and roll in the app.** *Recommended:* PLN-33 is engine only: the assistant and `patch.place` set them; the
   Patch table's Tilt and Roll columns come with V2, when the visualiser shows what they do.
5. **The deck from flags** (VIS-07) until V3 brings the stage file. *Recommended*; *Kerk*'s real deck size is welcome
   for the run's defaults.

## Builds (proposed)
- **VZB-01 + VZB-02**, one build (one M): the workspace and CI job (VIS-01, 02), then `cmdmx-scene` and the IPC client
  printing the scene headless (VIS-03..09). One needs the other.
- **VZB-03 + VZB-04**, one build (one M): the Bevy window, bodies, beams, camera and frame rate (VIS-10..13), then the
  brand line (BRD-26), the manual page and the run (VIS-14). Needs VZB-02.
- **VZE-01** alone (S, the CMDMX session): orientation in the place (PLN-33, SHW-46), before V2.
- **VZE-02** alone (S, the CMDMX session): a fixture uuid (PAT-52, SHW-47), before V4.

## Owner decisions (VIZ-02, 2026-12-11: every recommendation accepted)
1. V1 starts by hand; the app's menu item and the bundle come with V2.
2. Criteria ids are `VIS-nn`; `VIZ-nn` stay the backlog's task ids.
3. Orientation (PLN-33, VZE-01) is built before V2, the uuid (PAT-52, VZE-02) before V4.
4. Tilt and roll are engine only for now; the Patch table's Tilt and Roll columns come with V2.
5. The deck comes from command-line flags until V3's stage file.
6. CMDMXVIZ gets a CI pipeline of its own, `visualiser.yml`, a required check that passes at once when the PR does not
   touch it (VIS-02, ARV-10; review of #441).
