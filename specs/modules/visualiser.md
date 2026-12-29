# Module spec: the visualiser, CMDMXVIZ (VIS)

Owner: `subprojects/visualiser/` (its own Cargo workspace: `cmdmx-scene`, pure, and `cmdmx-viz`, the binary). Status:
**VIS-01..14 approved by owner 2026-12-11 (VIZ-02, every recommendation accepted).** **VIS-15..25 (V2) approved by owner 2026-12-11 (VIZ-03, every recommendation accepted).** **VIS-26..36 (V3) approved by owner 2026-12-11 (VIZ-04, every recommendation accepted; VIS-36 the owner's).** **VIS-37..43 (V3b, IDEA-71) approved by owner 2026-12-12 (VIZ-05, every recommendation accepted).** **VIS-44..47 (V4) approved by owner 2026-12-12 (VIZ-06, every recommendation accepted).** **VIS-48..52 (V3c, IDEA-73) approved by owner 2026-12-12 (VIZ-07, every recommendation accepted).** **VIS-53..58 (V3d, IDEA-76) approved by owner 2026-12-12 (VIZ-08, every recommendation accepted).** **VIS-59..62 (V3e, IDEA-74) approved by owner 2026-12-13 (VIZ-09, every recommendation accepted).** **VIS-63..75 (V3f, IDEA-79..81) approved by owner 2026-12-13 (VIZ-10, merged as #516, every recommendation accepted).** **VIS-76..79 (V3g, IDEA-82) approved by owner 2026-12-13 (VIZ-11, every recommendation accepted; VIS-76 amended and VIS-79 replaced by V3h).** **VIS-80..85 (V3h, IDEA-85) approved by owner 2026-12-14 (VIZ-12, every recommendation accepted).** **VIS-86..91 (V3i, IDEA-86) approved by owner 2026-12-14 (VIZ-13, every recommendation accepted).** **VIS-92..96 (V3j, IDEA-85) approved by owner 2026-12-15 (VIZ-14, every recommendation accepted).** **VIS-97..102 (V3k, IDEA-85) approved by owner 2026-12-15 (VIZ-15, every recommendation accepted).** **VIS-103..108 (V3l, IDEA-85) approved by owner 2026-12-16 (VIZ-16, every recommendation accepted).** Covers V1 of `specs/visualiser-brief.md` (section 11), approved by the owner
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

## V2: movement and optics (VIZ-03; approved by owner 2026-12-11)
V2 of the brief (section 11): the beams move. CMDMXVIZ reads the DMX every lamp gets and decodes it with the fixture's
profile, so a mover points where the DMX sends it, a zoom widens, a strobe flashes, and a fixture hangs as PLN-33 says.
The same decoder serves three sources: the daemon inside CMDMX, and Art-Net or sACN from any console with a CMDMX show
file for the patch. Builds on `ipc.md` (IPC-37, 50, 59, and IPC-75 below), `plan.md` PLN-33, `fixture-library.md`
(the profile model, LIB-08, LIB-15, LIB-16), `engine-merge.md` ENG-20 and `output-protocols.md` (OUT-13, OUT-25).

### Definitions (V2)
- **Decoder:** the pure function in `cmdmx-scene` from a fixture's mode, its address and the DMX of its line to its
  **head state**: intensity, colour, pan, tilt, zoom angle and shutter, per cell where the mode has cells.
- **Source:** where the DMX comes from: `ipc` (the daemon, default), `artnet` or `sacn`.
- **Rest aim** (amends V1's): straight down, turned by the fixture's orientation `rot`, `tilt`, `roll` (PLN-33).

### Decoding (cmdmx-scene)
- **VIS-15** **Profiles from the show.** `cmdmx-scene` depends on `cmdmx-core` by path and decodes with its profile
  model; the engine still never depends on the visualiser. Inside CMDMX the visualiser asks `patch.profile` (IPC-37)
  once per profile the patch uses, and again when a patch delta changes a fixture's profile or mode; a query is
  answered while locked (IPC-50). V1's "sends no command" (VIS-03) is amended: it sends queries and `output.watch`,
  never a change. VIS-02's change filter is amended with it: `visualiser (Rust)` also builds and tests when a PR changes
  the engine crates the visualiser uses or runs, `subprojects/engine/cmdmx-core/`, `cmdmx-protocols/` (VIS-22) and
  `cmdmx-daemon/` (the tests that start it), so an engine change cannot break the visualiser unseen. Tests `vis_15_…`
  (a profile asked once for several fixtures, again after a profile change).
- **VIS-16** **The head state from DMX.** A value is the channel's byte over 255, or the 16-bit value over 65535 when
  the attribute has `fine`. Intensity is Dimmer (1 when the mode has a virtual dimmer, LIB-08, or no intensity at all
  but colour); colour is the colour IPC-58 gives for the same values (ENG-20, with cmdmx-core's functions; a colour
  wheel's slot colour, LIB-15; warm white 3200 K without colour attributes); cells per cell (LIB-07). The light
  replaces IPC-58 as the source of VIS-09's light state, in every source. A virtual dimmer is already in the colour's
  DMX, so the decoder gives intensity 1 and a dimmed colour where IPC-58 gives the dimmer's level and a full colour:
  what must agree is the visible light, intensity × colour. A split channel (LIB-49, approved by owner 2026-12-16 (#561))
  is read back through its `range`: a byte in a dark range is 0, a byte in the dimming range its place from `from` to `to`,
  any other byte full with the shutter its range names. With `from` equal to `to` (LIB-50) every byte outside a dark range is full. Output behaviour (PAT-45: invert, offset, limits, curves)
  is in the DMX but not in IPC-58, so a fixture with behaviour may differ from IPC-58, and the decoder shows what the
  lamp gets. **Two colour wheels mix** (FIX-261; the owner's choice, 2026-12-29): the light goes through every colour wheel, so
  its colour is the product, per linear component, of the slot colours of the wheels that stand in a slot with a colour. A
  wheel in a slot without one (open, a rotation, a split colour) changes nothing, and with none in a colour the light is warm
  white. Red and blue together are dark, as in the lamp. This holds where one wheel gave the colour before: colour
  mixing still wins over wheels, and a cell with a wheel of its own uses only its own wheels. IPC-58 reads no wheel, so the Plan
  and the tiles do not follow it, as before. Tests `vis_16_two_wheels_…`. Tests `vis_16_…`: for the Demo rig's fixtures without behaviour, virtual-dimmer pars included, at a set of
  values the decoded intensity × colour equals IPC-58's `i` × `rgb` for the same frame.
- **VIS-17** **Pan and tilt.** Pan is (value − 0.5) × `pan_degrees`, tilt (value − 0.5) × `tilt_degrees` (LIB-16;
  540° and 270° when the mode has none). At 0° and 0° the head points along the rest aim. Pan turns the head about the
  fixture's rest-beam axis, clockwise as seen looking along the rest beam (from above for a hung fixture); tilt then
  tips it about the yoke towards the fixture's front. So a mover hung at orientation 0 (PLN-33) at pan 0°, tilt 90° aims at the back of the stage; at
  pan 90°, tilt 90° at the audience's right. Every fixture type turns this way until GDTF bodies (V4) bring their own.
  Tests `vis_17_…` (the two examples, 16-bit, no ranges, a mover standing on the floor at tilt 180).
- **VIS-18** **Orientation.** A body hangs as its place's `rot`, `tilt` and `roll` say (PLN-33), and a fixture
  without Pan and Tilt aims along its rest aim: rot 0, tilt 45 aims down and to the back (a front-truss par at the
  stage). Tests `vis_18_…` with PLN-33's examples.
- **VIS-19** **Zoom.** The beam angle runs linearly from `zoom_degrees`' first value at zoom 0 to its second at 1
  (LIB-16, so the profile's order says which way); without `zoom_degrees` or without Zoom the kind's angle (VIS-10).
  Tests `vis_19_…`.
- **VIS-20** **Shutter and strobe.** The Strobe attribute (group I) is read from its slots (LIB-15) by name: a slot
  named open shines, closed or blackout is dark, a strobe, pulse or random slot flashes at 1 Hz at its start to 20 Hz
  at its end, a third of each period lit. Without slots, 0 is open and the rest flashes from 1 to 20 Hz. An attribute named Shutter counts as Strobe when the mode has no
  Strobe (VIZ-04). Time comes in
  as a parameter, so the flashing is tested without a clock. Tests `vis_20_…` (open, closed, 5 Hz on and off at given
  times, no slots).

### Sources (cmdmx-viz)
- **VIS-21** **Every line from the daemon.** Inside CMDMX the visualiser watches every line's DMX (IPC-75) and decodes
  each fixture from its line. Tests `vis_21_…` against a test daemon: a fader up reaches the head state; a second
  universe patched is watched without a restart.
- **VIS-22** **Art-Net and sACN on their own.** `cmdmx-viz --show <file> --artnet` listens for ArtDmx on UDP 6454, with
  Art-Net port-address *p* as line *p* + 1 (OUT-25); `--sacn` joins the multicast groups of the lines the show patches
  and takes sACN universe *n* as line *n*, the highest priority winning (OUT-07). Both may run at once; the latest frame
  of a line wins. The show file (a CMDMX show of any schema the visualiser's `cmdmx-core` reads, read only) gives the
  patch, the places and the profiles; the visualiser re-reads it when it changes on disk. The sockets share their port
  with CMDMX on the same Mac. A line that falls silent keeps its last frame, and the status line names it ("line 2: no
  data for 5 s"). Without `--show` the network flags are refused at start. Tests `vis_22_…` (an ArtDmx and an sACN
  packet built by `cmdmx-protocols`' framing reach the head state; the port-address and universe mapping).

### Drawing (cmdmx-viz)
- **VIS-23** **Heads, beams and flashes.** A mover's yoke turns with pan and its head with tilt; every beam, cone and
  pool follows its aim and zoom angle and lands where it meets the deck or the floor (VIS-11); a strobe flashes. Values
  are drawn as they arrive, without smoothing. Checked in the run.
- **VIS-24** **Still fast enough.** VIS-13's bar holds with every mover of the Demo rig in a position effect and *Kerk*
  all lit. Measured with **P** in the run.

### Proof
- **VIS-25** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives: on a copy of the Demo show a circle
  effect on the movers draws circles on the floor, a zoom fade widens the pools, a strobe flashes; a par set to tilt 45
  with `patch.place` aims at the stage; then CMDMXVIZ on its own with `--show <copy> --artnet` beside CMDMX sending
  Art-Net to 127.0.0.1, and again with `--sacn`, shows the same; the frame rate of VIS-24. The manual's *The
  visualiser* page gains the sources, the flags and what still does not show (gobos, prisms, focus).

### CMDMX criteria V2 needs (in their own specs)
- `ipc.md` **IPC-75**, the DMX of every line in one watch (VZE-03).
- The app's menu item and `CMDMXVIZ.app` in the bundle (VZE-04): `ui.md` and `release.md` criteria, written by the
  CMDMX session with that task, because they change the app and the release.

### Out of scope for V2
Focus, gobos, prisms, iris, frost (V5); smoothing between DMX frames; per-type pan and tilt directions (GDTF, V4); MVR
input (V4); stage parts and the assistant (V3); Windows.

### Questions for the owner (V2)
Each with a recommendation.
1. **The light from DMX in every source**, not IPC-58 (VIS-16). *Recommended:* one decoder, tested once, and the
   visualiser shows what the lamps get, output curves and inverts included; a test holds it equal to IPC-58.
2. **Focus later, with gobos (V5).** *Recommended:* without a gobo the edge of a pool says little, and the profile has
   no focus range to map.
3. **The menu item and the bundle as CMDMX tasks** (VZE-04): `CMDMXVIZ.app` inside `CMDMX.app/Contents/Helpers/`,
   opened from **Window › CMDMXVIZ**, quit with CMDMX. *Recommended:* it changes the app and the release, which are
   the CMDMX session's, and a nested app gets its own name in the Dock and menu bar.
4. **Strobe read from slot names** (VIS-20). *Recommended:* QLC+ names them well enough; GDTF bodies (V4) bring the
   real values.
5. **No smoothing** between DMX frames (VIS-23). *Recommended:* the run shows whether 25 frames a second looks jerky;
   smoothing is added only then.
6. **One pan and tilt direction for every type** until GDTF (VIS-17). *Recommended.*

### Builds (V2, proposed)
- **VZE-03** alone (S, the CMDMX session): IPC-75. VZB-06 needs it.
- **VZB-05** alone (M): the decoder in `cmdmx-scene` with `cmdmx-core`, profiles through `patch.profile` (VIS-15..20).
- **VZB-06 + VZB-07 + VZB-08**, one build (one M): the daemon source and the drawing (VIS-21, 23), Art-Net, sACN and
  `--show` (VIS-22), then the manual and the run (VIS-24, 25). Needs VZB-05 and VZE-03.
- **VZE-04** alone (M, the CMDMX session): the menu item and `CMDMXVIZ.app` in the bundle and the release; any time
  after V1.

### Owner decisions (VIZ-03, 2026-12-11: every recommendation accepted)
1. The light comes from DMX in every source; IPC-58 is no longer the visualiser's source (VIS-16).
2. Focus comes with gobos in V5.
3. The menu item and `CMDMXVIZ.app` in the bundle are CMDMX tasks (VZE-04).
4. Strobe is read from slot names until GDTF (V4).
5. No smoothing between DMX frames unless the run shows it is jerky.
6. One pan and tilt direction for every type until GDTF (V4).

## V3: the stage and the assistant (VIZ-04; approved by owner 2026-12-11)
V3 of the brief (section 11, with sections 6 and 8): the stage stands around the rig. It is built from parts by numbers
(a room, decks, trusses, pipes, screens, LED walls, boxes, stairs) and from imported glTF models, saved as an MVR file
next to the show, and an assistant builds it through `cmdmx-mcp` as it programs the show (`assistant.md`). Beams end
on the parts they meet. Builds on `assistant.md` (AST-01..07, and AST-10 below), `showfile.md` (SHW-22, and SHW-48
below), `ipc.md` (IPC-01, 02, 06, 41) and V1's coordinates: x to the audience's right, y from the stage's front edge
to the back, z up from the deck top, metres.

### Definitions (V3)
- **Part:** one piece of the stage, by kind and numbers, with an `id` (a uuid the visualiser makes), a `name`, an
  `at {x, y, z}`, an orientation `rot`, `tilt`, `roll` in degrees (PLN-33's order and senses, default 0) and an
  optional `colour` (`#rrggbb`).
- **Stage:** the list of parts. **Stage file:** the stage saved as MVR.
- **Scene server:** the visualiser's own WebSocket, by which the assistant reads and changes the stage.

### The stage (cmdmx-scene)
- **VIS-26** **Parts by numbers.** The kinds and their numbers, sizes in metres:
  `Room {width, depth, height}` a floor with a back wall and two side walls, open towards the audience;
  `Deck {width, depth, height}` a stage deck; `Box {width, depth, height}` a set piece;
  `Stairs {width, depth, height, steps}`; `Screen {width, height}` a projection surface;
  `LedWall {width, height}`; `Truss {length, size}` a square box truss (size default 0.29);
  `Pipe {length, diameter}` (diameter default 0.048); `Mesh {file, scale}` an imported glTF model (`.glb` or
  `.gltf`, scale default 1).
  Where `at` lies: for a Truss and a Pipe, the middle of its axis, which runs along x before turning (so a truss
  at z 4.5 has its axis at 4.5 m); for a Mesh, the model's own origin; for every other kind, the middle of its front
  bottom edge (Screen and LedWall stand upright facing the audience). So V1's stage is
  `Deck {width 8, depth 6, height 0.6}` at `{0, 0, −0.6}`.
  A size outside 0.01 … 200 m (a Deck's height 0 … 200 m, so V1's `--deck-height 0` is a deck flush with the floor),
  `steps` outside 1 … 50 or a Mesh file that is missing or not glTF is refused with the
  part named. Defaults are left out of the file. Tests `vis_26_…` (each kind's defaults and refusals, the anchors).
- **VIS-27** **The stage file is MVR.** A stage is saved as an MVR file (MVR 1.6: a zip with
  `GeneralSceneDescription.xml`): one layer *CMDMXVIZ stage*, one `SceneObject` per part with its uuid, its name, its
  matrix (millimetres, the plan axes) and a `Geometry3D`: a `.glb` the visualiser makes from the part's numbers, or
  the imported model copied in. The numbers themselves go in the file's `UserData` under provider `CMDMXVIZ`, keyed by
  uuid, so CMDMXVIZ reopens a part as numbers while another visualiser sees its shape. Reading a file CMDMXVIZ wrote
  gives the same parts back. A file that cannot be read gives an error and no parts; what the window then shows is VIS-31's. Fixtures, GDTF
  files and other programs' MVR content are V4. Tests `vis_27_…` (a round trip of every kind, a damaged file).
- **VIS-28** **Undo.** Every scene command that changes the stage is one undo step: `scene.undo` and `scene.redo`
  (and ⌘Z and ⇧⌘Z in the window) step through the last 100. Opening another stage empties the steps. Tests
  `vis_28_…`.
- **VIS-29** **Beams end on parts.** A beam ends where it first meets a part's surface (every kind but Mesh; a Room
  from the inside), and its pool lies on that surface. A beam that meets no part ends on the deck or the floor as
  before. This amends VIS-11. A Mesh does not stop light until shadows come (V5). The point is computed in
  `cmdmx-scene`. Tests `vis_29_…` (a beam on a back wall, on a screen, past a truss it misses, through a Mesh).

### Drawing and the file (cmdmx-viz)
- **VIS-36** **A beam starts as wide as its lens** (owner, 2026-12-11; amends VIS-11). A beam leaves the lens with
  the lens's width and widens from there at its beam angle (VIS-10, VIS-19), as if it came from the lamp behind the lens.
  So a cone is cut off at the lens, and a pool at distance *d* has radius *r* + *d* × tan(angle / 2), with *r* the lens
  radius. Lens diameters by kind until GDTF bodies (V4) bring the real ones: mover 0.12 m, wash 0.20 m, dimmer 0.15 m,
  other 0.10 m, and a bar cell its cell pitch (PLN-27) or 0.04 m. The pool's size is computed in `cmdmx-scene` with
  VIS-29's end point. Tests `vis_36_…` (the pool's radius at a distance, each kind's lens, a bar cell).
  Amended, owner 2026-12-21 (FIX-123): **a bar's cells throw one pool**, not one each. Its light sits in the bar's
  middle, halfway between its first and last cell's lens, and points along their beams' mean direction, with the cells'
  beam and field angle; its lens is the line of cells, from the first cell's outer edge to the last's (the distance
  between their lenses plus one cell's lens). So the round pool reaches as far along the bar as the cells' pools
  together. A bar with one cell, and every lamp that is not a bar, keep their pools; each cell keeps its own beam and
  lens. Tests `vis_36_…` (a bar of four cells has one pool, its place, direction and width, also tilted and turned; a
  bar of one cell and lamps that are not bars unchanged).
- **VIS-30** **Drawing the parts.** Each kind is drawn as itself: a truss with its four chords and its diagonals, a
  pipe as a tube, a screen matte white (it takes the light), an LED wall black (media come in V5), a room's walls seen
  from the inside only (so the camera outside looks in), and the rest in plain colours, or a part's own `colour`. A
  Mesh is the glTF model, turned from glTF's y up to the plan's z up, metres. With a stage file, V1's deck from
  `--deck` gives way to the stage's decks, and VIS-06's row of unplaced fixtures stands behind the deepest deck; when
  the stage has a Room, it stands 1 m in front of the Room's back wall instead, so it is inside the room (amended
  2026-12-12, V3b question 8). The 40 m floor lies under the lowest room or deck. VIS-13's bar holds with *Kerk*'s stage. Checked in the run; the row's place is
  computed in `cmdmx-scene`, test `vis_30_the_unplaced_row_stands_inside_the_room`.
- **VIS-31** **The stage follows the show.** Inside CMDMX the stage file is `<shows folder>/<show name>.mvr` (the
  folder from `show.list`'s `dir`, SHW-22; the name from the `show` snapshot). It opens at start and again when a
  snapshot brings another show. A `show` delta that only changes the name (a rename, SHW-22) points the stage at
  `<new name>.mvr` without reading it again (the daemon has moved the file, SHW-48), and a save still due goes under
  the new name. The stage is saved a few seconds after a change: written to a temp file, then renamed over
  the old one. On its own, with `--show <file>`, it is `<file>` with `.mvr` in place of `.cmdmx.json`; `--stage
  <file.mvr>` names another. With no file yet, the stage is V1's deck, and the first change writes the file. A file
  that cannot be read is never written over: the stage becomes V1's deck, never the stage of the show before, the
  status line says so, and before the first save the file is renamed to `<name> (unreadable).mvr`. Tests `vis_31_…`
  (the names, the switch, a rename, the save, a switch to an unreadable file, which is kept).

### The scene server (cmdmx-viz)
- **VIS-32** **A contract of its own.** CMDMXVIZ listens on `127.0.0.1:7321` (`--scene-port <n>`) with IPC's rules:
  loopback only, a connection with an `Origin` header refused (IPC-02), messages `{"v": 1, …}` (IPC-41), answers `ok`,
  `error` or `warning` (IPC-06). A client may send `hello {client: "assistant"}` first. A client gets the snapshot
  `{"type": "scene", "parts": […], "allowed": …, "file": "<path>"}` on connecting, and the deltas
  `{"type": "part", "part": {…}}` and `{"type": "part_removed", "id": "…"}` for every change. The commands:
  `scene.add {part}` (answers the new `id`), `scene.edit {id, …}` (only the fields given), `scene.remove {id}`,
  `scene.undo`, `scene.redo`, `camera.view {view}` (`front`, `top`, `side` or `home`; moves the window's camera) and
  `scene.snapshot {view}` (VIS-34). If the port is in use, CMDMXVIZ runs without the server and the status line says so.
  Tests `vis_32_…` (each command, an Origin refused, a second client sees the delta).
- **VIS-33** **Only while allowed.** A change from an assistant client follows AST-05's guard. Inside CMDMX, the
  daemon's `assistant.allowed` (AST-04) decides, so one switch covers show and stage. On its own, **A** in the window
  allows and disallows; it is off at start, and while it is on a banner says "Assistant may change the stage". A
  refused change answers the `warning` "The assistant may not change the stage: allow it in CMDMX" (or "…: press A in
  CMDMXVIZ" on its own). Reading, `camera.view` and `scene.snapshot` are always allowed. Tests `vis_33_…`.
- **VIS-34** **A picture for the assistant.** `scene.snapshot {view}` renders the window's scene from that view
  (`current` by default) at 1280 × 720 and answers only the asking client: `{"type": "scene.snapshot", "png":
  "<base64>"}`. That lets the assistant compare what it built with the plot. Tests `vis_34_…` (the answer's shape from
  a test renderer); the picture itself is checked in the run.

### Proof
- **VIS-35** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives, on a copy of *Kerk*
  (`--show-dir /tmp/…`):
  - Claude builds *Kerk*'s stage from the owner's description through `cmdmx-mcp`: room, deck, front and back truss,
    screen. It checks the build against the description with `scene_snapshot`, then places the front fixtures on the
    front truss with `patch.place_each`. Beams land on the screen and the walls.
  - Undo steps back through the build.
  - Switching shows and back brings the stage back; renaming the copy takes its stage along (SHW-48).
  - A glTF model is imported.
  - CMDMXVIZ on its own with `--show <copy> --artnet` opens the same stage.
  - The frame rate holds (VIS-30).

  The manual's *The visualiser* page gains *Building the stage*, with Dutch and English example requests.

### CMDMX criteria V3 needs (in their own specs)
- `assistant.md` **AST-10**, the scene tools in `cmdmx-mcp` (VZE-05).
- `showfile.md` **SHW-48**, the stage file follows its show (VZE-06).

### Out of scope for V3
An editing panel in the window (the assistant is the editor in V3); curved truss, round decks, drapes; meshes that
stop light, shadows and haze controls (V5); media on screens and LED walls (V5); fixtures, GDTF and foreign content
in the MVR (V4); selecting a part with the mouse.

### Questions for the owner (V3)
Each with a recommendation.
1. **The stage in MVR from V3** (VIS-27), with the numbers in its `UserData`. *Recommended:* the brief's decision 4
   holds, and another visualiser opens the stage from day one. A JSON file now with MVR in V4 would be less work but
   means a migration.
2. **The assistant as the only editor in V3.** *Recommended:* parts by numbers are what an assistant does well
   (brief, section 8). A panel in the window is a build of its own, made only if you miss it.
3. **Its own port, 7321, with the daemon's guard** (VIS-32, VIS-33). *Recommended:* one switch in CMDMX allows both
   show and stage, and the visualiser keeps running when CMDMX is closed.
4. **The MCP tools as a CMDMX task** (VZE-05). *Recommended:* `cmdmx-mcp` is in the engine workspace, and the CMDMX
   session owns it, as with VZE-03.
5. **Light stops on every part but imported models** (VIS-29). *Recommended:* the parts are simple shapes, so the
   hit is cheap and tested. A model would need its triangles, which come with shadows in V5.
6. **The stage follows a renamed or copied show** (SHW-48). *Recommended:* otherwise a *Save as* loses its stage.
7. **Shutter read as Strobe** (VIS-20, the open question in `STATE.md`). *Recommended:* yes. An attribute named
   Shutter is read as Strobe when the mode has no Strobe, so the Phantom 25 and the beamZ Fuze flash too. It is a
   small fix, built with VZB-09.

### Builds (V3, proposed)
- **VZE-05** alone (S, the CMDMX session): AST-10. VZB-11 needs it for its run.
- **VZE-06** alone (S, the CMDMX session): SHW-48.
- **VZB-09** alone (M): the stage in `cmdmx-scene`: parts, MVR, undo and the beam hit (VIS-26..29), and Shutter
  (VIS-20).
- **VZB-10** alone (M): drawing the parts, glTF, beams as wide as their lens, and the stage file next to the show
  (VIS-30, 31, 36). Needs VZB-09.
- **VZB-11 + VZB-12**, one build (one M): the scene server, the guard and the snapshot (VIS-32..34), then the manual
  and the run (VIS-35). Needs VZB-10, VZE-05 and VZE-06.

### Owner decisions (VIZ-04, 2026-12-11: every recommendation accepted)
1. The stage is saved as MVR from V3, with the numbers in its `UserData`.
2. The assistant is the only editor in V3; a panel only if missed.
3. The scene server on port 7321, guarded by CMDMX's assistant switch, or **A** on its own.
4. `cmdmx-mcp`'s stage tools are a CMDMX task (VZE-05).
5. Light stops on every part but imported models until shadows (V5).
6. The stage file follows a renamed, copied or deleted show (SHW-48).
7. An attribute named Shutter is read as Strobe.
8. The owner's addition: a beam starts as wide as its lens, from the lamp behind it (VIS-36).

## V3b: pre-vis by hand (VIZ-05, IDEA-71; approved by owner 2026-12-12, every recommendation accepted)
IDEA-71 (owner, 2026-12-11: after V3, before V4): lamps are placed and the stage is built in the 3D window itself, by
mouse and by typed numbers, without the assistant, so CMDMXVIZ becomes a pre-vis tool. One position model stays:
CMDMX keeps the fixtures' places (PLN-01) and CMDMXVIZ sends its moves to the daemon, so the Plan window follows; the
stage stays CMDMXVIZ's (VIS-26..31). Builds on `plan.md` (PLN-01, 03, 33, `plan_grid`), `ipc.md` (IPC-50), `undo.md`
(UNDO-01) and V3. Needs no CMDMX change.

### Definitions (V3b)
- **Edit selection:** the fixtures and parts selected in the 3D window to move or edit. It is not the programmer's
  selection (PRG-01); selecting in 3D for programming is V5.

### Criteria
- **VIS-37** **Selecting.** A click on a fixture's body or on a part selects it: it gets an outline and the panel
  (VIS-40) shows it. ⌘-click adds or removes one; a click on nothing or Esc clears. A drag that starts on nothing
  orbits as before (VIS-12). A click on a bar's cell selects its fixture. The hit test lies in `cmdmx-scene`: a body by
  its box, a part by its surface (VIS-29) and a Mesh by its bounds; the nearest hit wins. Tests `vis_37_…` (the nearest
  of two, a cell, a Mesh, nothing).
- **VIS-38** **Moving.** A drag that starts on a selected item moves the whole selection across the horizontal plane at
  its height; ⌥-drag moves it up and down. Moves snap to the show's `plan_grid` (PLN-02), or to 0.1 m on its own (up and down: VIS-51's step); ⌘
  while dragging moves freely. The window draws the move as it goes and sends it once, on release: the fixtures as one
  `patch.place_each` (one undo step in CMDMX, the Plan follows by its delta), the parts as one `scene.edit_each`. That
  is a new scene command, `scene.edit_each {parts: [{id, …}]}`: one undo step for many parts, open to the assistant too
  (amends VIS-32). A place beyond PLN-01's range is refused by the daemon and the fixture goes back. Tests `vis_38_…`
  (the snap, the one command per drag, a refusal).
- **VIS-39** **Hanging on a bar.** A fixture released within 0.3 m of a Truss's or Pipe's axis, measured from above,
  hangs on it: its place moves onto the line under the bar (the truss's bottom face, the pipe's underside) and keeps
  its position along it. ⌃ while releasing places it freely. Tests `vis_39_…` (a truss, a pipe, a turned truss, ⌃).
- **VIS-40** **Numbers by hand.** A panel at the side shows the edit selection:
  - for a fixture: its number and name, and `x`, `y`, `z`, `rot`, `tilt` and `roll`;
  - for a part: its name, its kind's numbers, `at`, `rot`, `tilt`, `roll` and colour.

  A field takes a typed number; Return sends it. For fixtures that is one `patch.place` of that field on every
  selected fixture (PLN-03); for parts it is one `scene.edit_each`. A field the selection does not share shows "—".
  A refused value shows the reason, and the field goes back. Tests `vis_40_…` (the command a field makes, "—").
- **VIS-41** **Adding and removing parts.** A row of buttons adds a Room, Deck, Box, Stairs, Screen, LED wall, Truss or
  Pipe. The new part lands on the deck or the floor at the middle of the view, already selected, with these sizes:

  | Kind | Size |
  | --- | --- |
  | Room | 20 × 15 × 6 m |
  | Deck | 2 × 2 × 0.6 m |
  | Box | 1 × 1 × 1 m |
  | Stairs | 1 × 1 × 0.6 m, 4 steps |
  | Screen | 4 × 2.25 m |
  | LED wall | 3 × 2 m |
  | Truss | 3 m, hung at 4 m |
  | Pipe | 3 m, hung at 4 m |

  **Import model…** opens a file dialog for a glTF file. ⌫ removes the selected parts in one undo step, with a new
  scene command `scene.remove_each {ids: […]}`, open to the assistant too (amends VIS-32). Fixtures are
  never added or removed here: patching stays CMDMX's. Tests `vis_41_…` (each default passes VIS-26, `scene.remove_each`
  is one step).
- **VIS-42** **Where editing works.** Parts can always be edited from the window: that is the person at the screen, so
  the assistant's guard (VIS-33) does not apply. Fixtures can only be moved inside CMDMX. While CMDMX is locked, the
  daemon refuses a move (IPC-50) and the status line shows its text. On its own, a fixture cannot be dragged, and the
  status line says "Fixtures are placed in CMDMX". This amends VIS-03 and VIS-15: the visualiser now sends `patch.place`
  and `patch.place_each`, and no other change. ⌘Z and ⇧⌘Z in the window undo the stage (VIS-28); a fixture's move is
  undone in CMDMX, where it is one step. Tests `vis_42_…` against a test daemon (`patch.place_each` sent, a lock
  refusal, standalone refusal).
- **VIS-43** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of *Kerk*
  (`--show-dir /tmp/…`):
  - A par is dragged onto the front truss and hangs there, and the Plan window follows. ⌘Z in CMDMX takes it back.
  - A height is typed into the panel.
  - Four pars are moved at once.
  - A deck and a truss are added from the buttons, then moved and removed.
  - A model is imported.
  - A move is refused while CMDMX is locked, and a fixture cannot be dragged with CMDMXVIZ on its own.
  - The frame rate holds while dragging (VIS-13).

  The manual's *The visualiser* page gains *Placing by hand*.

### Out of scope for V3b
Rotating by dragging (rot, tilt and roll are typed in V3b; a rotate handle comes later). Selecting for programming
(V5). Adding or unpatching fixtures from the window. Snapping parts to each other.

### Questions for the owner (V3b)
Each with a recommendation.
1. **No edit mode.** *Recommended:* a click selects, a drag on the selection moves it, and a drag elsewhere orbits.
   Nothing moves unless it was selected first, so an orbit cannot move a lamp by accident.
2. **A fixture's move is undone in CMDMX** (VIS-42). *Recommended:* it is a show change, and CMDMX keeps one history
   for the show. ⌘Z in the window undoes only the stage.
3. **Fixtures move only inside CMDMX.** *Recommended:* on its own, CMDMXVIZ reads the show file and never writes it.
   Writing a show file is the daemon's job (SHW-11).
4. **A fixture hangs on a bar by default**, and ⌃ places it freely (VIS-39). *Recommended:* that is where lamps hang.
5. **The edit selection is not the programmer's** until V5. *Recommended:* selecting to place and selecting to
   program are different tasks. V5 joins them.
6. **`scene.edit_each`** for a move of many parts as one step, open to the assistant too (VIS-38). *Recommended.*
7. **Rotation by typed numbers only** in V3b. *Recommended:* a rotate handle in 3D is a build of its own. Add it when
   typing turns out slow.
8. **The unplaced row inside the room** (the open question in `STATE.md`, from VZB-12's run): today it stands behind
   the deepest deck, which in *Kerk* is outside the back wall. *Recommended:* when the stage has a Room, the row stands
   1 m in front of its back wall, so you can see it and drag lamps from it. VIS-30 says so, and VZB-13 builds it.

### Builds (V3b, proposed)
No CMDMX task: `patch.place`, `patch.place_each`, `plan_grid` and the lock exist.
- **VZB-13** alone (M): picking, the edit selection, moving with the grid, hanging on a bar, sending the moves and
  where editing works (VIS-37, 38, 39, 42), with `scene.edit_each`.
- **VZB-14 + VZB-15**, one build (VZB-14 is the one M): the panel with typed numbers, the buttons and Import (VIS-40,
  41); then the manual and the run (VIS-43). Needs VZB-13.

## V3c: handles to move and turn (VIZ-07, IDEA-73; approved by owner 2026-12-12, every recommendation accepted)
IDEA-73 (owner, 2026-12-12: before V4): "handles, met snaps op de 45 graden, evt. 22,5, 90 etc. Net zoals in Fusion,
of een Slicer." V3b moves the selection by dragging it across the deck plane and turns it only by typed numbers
(V3b question 7). V3c adds a handle, as in Fusion 360 or a slicer: arrows that move along one axis and rings that turn
about one axis, with snapping. IDEA-75's finer height step joins it (VIS-51). Builds on V3b (VIS-37, 38, 40, 42),
`plan.md` (PLN-01, 02, 33) and VIS-26. Needs no CMDMX change: `patch.place_each` takes `rot`, `tilt` and `roll`.

### Definitions (V3c)
- **Handle:** the arrows and rings drawn on the edit selection (VIS-37) while it holds something that can move here
  (VIS-42: parts always, fixtures only inside CMDMX).
- **Turn step:** the angle a ring snaps to: 15°, 22.5°, 45° or 90°.

### Criteria
- **VIS-48** **The handle.** While the edit selection holds something that can move, a handle stands at the centre
  of its bounds:
  - three arrows along the plan's x, y and z (red, green, blue);
  - three rings, one for each of `rot`, `tilt` and `roll`.

  It is drawn on top of the scene and keeps its size on screen at any zoom. A ring lies about the axis that its own
  field turns about in PLN-33's order: `rot` about the vertical, `tilt` about the item's left-to-right axis after
  `rot`, `roll` about its front-to-back axis after `tilt` and `rot`. With several items, the rings follow the first
  selected. A press on a handle grabs it before a body or a part behind it (VIS-37), and the hovered handle lights up.
  The hit test lies in `cmdmx-scene` (a ray against arrows and rings at the handle's scale). Tests `vis_48_…` (the
  centre, the ring axes after a rot and a tilt, a handle wins over the body behind it, no handle for fixtures on
  their own).
- **VIS-49** **Moving along an axis.** Dragging an arrow moves the whole selection along that axis only. x and y snap
  as VIS-38 does (`plan_grid`, or 0.1 m on its own); z snaps to the height step (VIS-51); ⌘ moves freely. The move is
  drawn as it goes, with the distance next to the arrow ("x +1.50 m"), and sent once, on release, as VIS-38 sends it:
  one `patch.place_each` and one `scene.edit_each`. A move by arrow never hangs a lamp on a bar (VIS-39 is for the
  free drag). Tests `vis_49_…` (each axis, the snaps, one command per drag, no hanging).
- **VIS-50** **Turning with a ring.** Dragging a ring turns every selected item about its own place by the same angle,
  on that ring's field alone; the places stay. The angle snaps to the turn step: with one item its value lands on a
  multiple of the step (from 10° a 45° step gives 45°, 90°…), with several the angle turned is a multiple of the step,
  so items that differ keep their difference. ⌘ turns freely, in whole degrees. The field's new value is shown next to
  the ring as it turns ("tilt 45°"): `rot` wrapped into 0 … <360 (PLN-01), `tilt` and `roll` into −180 … 180
  (PLN-33), for parts as for fixtures. On release it is sent as VIS-38 sends a move.
  The turn step is chosen in the panel (amends VIS-40): 15°, 22.5°, 45° or 90°, 45° when the window opens; it is not
  saved.
  Tests `vis_50_…` (each field, a value onto a multiple, several keep their difference, rot 270 + 180 is 90 and tilt
  170 + 45 is −145, ⌘ free).
- **VIS-51** **A height step** (IDEA-75). Moving up and down, by ⌥-drag (VIS-38) or by the z arrow, snaps to 0.05 m,
  apart from `plan_grid`: `plan_grid` stays the step across the deck. ⌘ still moves freely. This amends VIS-38. Tests
  `vis_51_…` (⌥-drag and the z arrow on 0.05 m with a 0.5 m grid).
- **VIS-52** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of *Kerk*
  (`--show-dir /tmp/…`):
  - a par is moved along x by its arrow and raised 0.35 m by its z arrow;
  - it is turned to tilt 45° with the 45° step, then to 22.5° with the 22.5° step;
  - four pars are turned at once by `rot` 90°, each about its own place, in one undo step in CMDMX;
  - a truss is turned by `rot` 45°;
  - the frame rate holds while turning (VIS-13).

  The manual's *Placing by hand* gains *Handles*.

### Out of scope for V3c
Turning a group about its common centre (each item turns about its own place). A handle in the item's own frame for
the arrows (they move along the plan's axes). A rotate step typed by hand. Saving the turn step. Scaling by handle.

### Questions for the owner (V3c)
Each with a recommendation.
1. **Rings that each change one field** (VIS-48). *Recommended:* a ring turns `rot`, `tilt` or `roll` and nothing
   else, so what you see in the panel is what you dragged and a snap lands on a round number. Fusion's free rotation
   about the world's axes would change all three at once and leave odd values.
2. **Each item turns about its own place** (VIS-50). *Recommended:* turning four pars on a truss aims them all; it
   does not swing them around the truss. A group turn about its centre can come later, for set pieces.
3. **Which steps, and 45° first** (VIS-50). *Recommended:* 15°, 22.5°, 45° and 90°, 45° by default, chosen in the
   panel and not saved, so the window always opens the same way.
4. **Snapping to round values with one item, by steps with several** (VIS-50). *Recommended:* one lamp lands on 45°,
   not on 55° when it started at 10°; a group that differs keeps its spread.
5. **An arrow never hangs** (VIS-49). *Recommended:* an arrow is the precise tool; hanging stays with the free drag,
   and a lamp on a truss along x stays on it when moved by the x arrow.
6. **IDEA-75 joins V3c with a 0.05 m height step** (VIS-51). *Recommended:* heights such as 3.75 m need a fine step,
   while across the deck `plan_grid` keeps lamps in line. This sets IDEA-75's phase to V3c.
7. **Arrows along the plan's axes only** (VIS-48). *Recommended:* the stage is square to the plan; a turned truss is
   moved along its own length by typing or a free drag. A local/global switch as in Fusion comes when missed.

### Builds (V3c, proposed)
No CMDMX task.
- **VZB-19 + VZB-20**, one build (VZB-19 is the one M): the handle, moving by arrow, turning by ring with the turn
  step and the height step (VIS-48..51); then the manual and the run (VIS-52). Needs VZB-15.

## V3d: beam falloff (VIZ-08, IDEA-76; approved by owner 2026-12-12, every recommendation accepted)
IDEA-76 (owner, 2026-12-12: after V3c, before V4): "de licht bundels hebben ook een iets meer realistische falloff
nodig. Nu zijn het allemaal spots lijkt het, terwijl we natuurlijk ook washes enzo hebben." Today a cone has one even
brightness to its edge (VIS-11) and a pool's soft rim is a fixed 80 % of its angle, so a 25° wash looks like a 25° spot.
V3d gives every beam a beam angle and a field angle, as lighting data has them, and lets cone and pool fade between
them: by kind now, from GDTF in V4 (VIS-57). Builds on VIS-10, 11, 19, 29 and 36. Needs no CMDMX change.

### Definitions (V3d)
- **Beam angle:** the full angle at which the light is half as bright as on its axis. VIS-10's angles by kind and
  VIS-19's zoom angle are beam angles.
- **Field angle:** the full angle at which the light is a tenth as bright as on its axis.
- **Cut-off:** the full angle at which the light is gone: 1.2 × the field angle. Cone and pool are drawn to it.
- **Softness:** the field angle over the beam angle; 1.3 is a hard spot, 2 or more a soft wash.

### Criteria
- **VIS-53** **Two angles by kind** (amends VIS-10). Each kind has a softness, constants in one place next to its beam
  angle and tuned in the run: `mover` 1.3 (a spot), `wash` 2.0, `dimmer` 2.5 (a fresnel), `other` 1.5 (a par), `bar`
  2.0 per cell. The field angle is the beam angle × the softness; with zoom (VIS-19) the beam angle changes and the
  softness stays. Computed in `cmdmx-scene`. Tests `vis_53_…` (each kind's field angle, a zoomed mover keeps 1.3).
- **VIS-54** **The falloff.** One function in `cmdmx-scene` gives the brightness at an angle off the axis, relative to
  the axis: 1 on the axis, 0.5 at half the beam angle, 0.1 at half the field angle, 0 at half the cut-off and beyond.
  Between these points it falls smoothly and never rises. The cone follows it; the pool as near as VIS-56 allows. Tests `vis_54_…` (the four
  points for a hard and a soft beam, falling everywhere, 0 outside).
- **VIS-55** **A cone that fades** (amends VIS-11 and VIS-36). A cone starts as wide as its lens (VIS-36) and widens
  at its cut-off, so its rim is where the light is gone. Across its width it is brightest on its axis and fades as
  VIS-54 says; along its length it fades as it widens: at distance *d* its brightness is the lens's width over the
  beam's width there, to the power 0.5, never below 20 % (constants in one place, tuned in the run). On its axis at the
  lens it is as bright as a cone is today, so a soft cone looks fainter overall and a hard one stays a bright shaft.
  Overlapping cones still add up. How it is drawn (rings of vertex colours or a shader) is the build's choice, within
  VIS-13's frame rate. Tests `vis_55_…` (the width at a distance, the fade along the length at the lens, at 5 m and the
  floor).
- **VIS-56** **A pool with a soft edge** (amends VIS-11 and VIS-36). A pool's light reaches to the cut-off (VIS-36's
  radius at the cut-off angle) and is half as bright at the beam angle as at its centre: its spot light's outer angle is
  half the cut-off and its inner angle is computed from Bevy's falloff to give that half. Where Bevy's falloff cannot
  give that half (a softness above about 1.54: wash, bar, dimmer), the inner angle is 0, the softest pool Bevy draws,
  about 0.65 to 0.78 at the beam angle (owner, 2026-12-13, FIX-66). A wider beam spreads the same
  light: at the same level a pool's power scales with the solid angle of a 25° beam over its own (25° keeps today's
  power, 50° about a quarter, 12.5° about four times), so a zoom out dims the pool. Distance already dims it (Bevy's
  inverse square). A slanted pool is lit up to its far side, with a gobo and without one: the light's range goes past
  the farthest point of its field, up to 4.2 times the distance to its middle (an almost level beam may never land); the
  place nearest the lamp is as bright as with a range of 1 m past the beam's end, and the rest follows by distance.
  Straight down, the middle is as bright as before and the rim keeps more of its light (owner, 2026-12-16, FIX-98,
  FIX-104, FIX-105). Computed in `cmdmx-scene`. Tests `vis_56_…` (inner and outer for a hard and a soft beam, half at
  the beam angle where Bevy can, else inner 0, the power at 12.5°, 25° and 50°, the near and the far side of a slanted
  pool and its limit, the middle and the rim straight down, the same with and without a gobo).
- **VIS-57** **GDTF's angles** (V4; amends VIS-46). A GDTF beam's `BeamAngle` is its beam angle and its `FieldAngle` its
  field angle. When the field angle is not wider than the beam angle (many files leave both at 25), the softness comes
  from `BeamType`: `Spot` 1.3, `PC` 1.8, `Wash` 2.0, `Fresnel` 2.5, any other the kind's (VIS-53). Zoom keeps the
  softness (VIS-53). Built with VIS-46 (VZB-17). Tests `vis_57_…` (a file's two angles, equal angles with each
  `BeamType`, zoom).
- **VIS-58** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of *Kerk*
  (`--show-dir /tmp/…`, Art-Net to 127.0.0.1):
  - a wash, a dimmer (fresnel) and a mover side by side at full: the wash's cone and pool are soft and wide, the
    mover's a hard shaft with a crisp pool;
  - a zoom fade on a mover widens its pool and dims it, and its edge stays hard;
  - the cones fade along their length and do not stop at a hard rim;
  - the frame rate holds with *Kerk* all lit (VIS-13).

  Screenshots of the three beams go in the run file. The manual's *What it shows* says what the softness is.

### Out of scope for V3d
Haze and a beam that shows only in haze (V5). Focus and a sharp gobo edge (V5). A fixture's real light output
(GDTF's `LuminousFlux`): every kind keeps today's power at 25°. Colour fringes at the edge. Shadows (V5). A softness
typed per fixture in the show.

### Questions for the owner (V3d)
Each with a recommendation.
1. **The softness by kind** (VIS-53). *Recommended:* mover 1.3, wash 2.0, dimmer 2.5, other 1.5, bar cell 2.0. The kinds
   are CMDMX's own (PLN-19); a par is `other` or `wash` in its profile, a fresnel `dimmer`. Tuned in the run.
2. **Zoom keeps the softness** (VIS-53; IDEA-76's first open point). *Recommended:* a zoom changes the size, not the
   edge, which is how most zoom fixtures behave; a soft edge that changes with zoom waits for GDTF's physical values (V5).
3. **The light is gone at 1.2 × the field angle** (VIS-54). *Recommended:* data stops at the field angle (a tenth); a
   short fade beyond it avoids a visible ring where the cone is cut.
4. **A soft cone is fainter, not brighter** (VIS-55; IDEA-76's second open point). *Recommended:* the axis keeps
   today's brightness, so the look of *Kerk* does not jump; how much haze makes a beam show is V5.
5. **A cone fades along its length** (VIS-55). *Recommended:* as it widens, the same light is spread thinner; to the
   power 0.5 and with a floor of 20 %, so a long throw still shows. Tuned in the run.
6. **A wider beam gives a dimmer pool** (VIS-56). *Recommended:* the same light over a larger floor; a zoom out on a
   mover then dims its spot on the deck, as it does in the room.
7. **GDTF's field angle first, `BeamType` when it is missing** (VIS-57, amends VIS-46). *Recommended:* real data wins;
   many files leave both angles at the default, and then the beam type still tells a fresnel from a spot.

### Builds (V3d, proposed)
No CMDMX task.
- **VZB-21 + VZB-22**, one build (VZB-21 is the one M): the two angles, the falloff, the cone and the pool (VIS-53..56);
  then the manual and the run (VIS-58). Needs VZB-20.
- VIS-57 joins **VZB-17** (V4's GDTF bodies), which now needs VZB-21 too.

## V3e: house light (VIZ-09, IDEA-74; approved by owner 2026-12-13, every recommendation accepted)
IDEA-74 (owner, 2026-12-12: beside V4): "het omgevingslicht is te donker! Dat moet ook instelbaar worden." The ambient
light is a fixed 300 cd/m² (`rig.rs`, `AMBIENT`), kept low so pools of light show; while placing by hand the stage is
hard to see. V3e gives the window a house light the operator sets, kept with the stage. It is the last piece before
CMDMXVIZ ships with CMDMX 0.12.0 as a preview (owner, 2026-12-13; DECISIONS). Builds on VIS-11, 27, 40 and 41. Needs no
CMDMX change.

### Definitions (V3e)
- **House light:** the window's ambient light as a level from 0 to 100 %, in steps of 10 %.

### Criteria
- **VIS-59** **A house light level.** The ambient brightness is the level × 3000 cd/m², so today's 300 cd/m² is 10 %;
  at 0 % only the lamps light the stage. A level outside 0 … 100 is clamped. A new stage starts at 30 % (constants in
  one place, tuned in the run). The level changes nothing but the ambient light: beams, pools and lenses stay as they
  are. Computed in `cmdmx-scene`. Tests `vis_59_…` (0, 10 and 100 %, clamping, a new stage's level).
- **VIS-60** **Setting it.** The row of part buttons (VIS-41), always shown, ends with the house light: a − and a +
  button and the level between them ("House 30 %"). Each press moves it one step; so do the keys `[` and `]` while no
  field is being typed in (VIS-40). The change shows at once. It works inside CMDMX and on its own, also when the lock
  refuses edits (VIS-42): it is a view setting, not an edit, so it is no undo step (VIS-28). Tests `vis_60_…` (a step
  each way, stops at 0 and 100, keys ignored while typing).
- **VIS-61** **Kept with the stage.** The level is saved in the stage file's CMDMXVIZ user data (VIS-27) when the stage
  is saved, and a stage opens at its level; a stage file without one opens at 30 %. Other programs ignore it. Tests
  `vis_61_…` (a round trip, a file without the level).
- **VIS-62** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of *Kerk*
  (`--show-dir /tmp/…`, Art-Net to 127.0.0.1):
  - *Kerk* opens at 30 % and the stage is plainly visible while the pools of lit lamps still show;
  - `]` to 100 % and `[` to 0 %, then the buttons back to 50 %;
  - quit and open again: the level is 50 %;
  - the frame rate holds (VIS-13).

  Screenshots at 0, 30 and 100 % go in the run file. The manual's *What it shows* says how to set the house light.

### Out of scope for V3e
House light from a DMX channel or a fader in CMDMX (a later idea, IDEA-74's third open point). A level per view or per
mode (editing versus watching). The background colour, fog and haze (V5).

### Questions for the owner (V3e)
Each with a recommendation.
1. **Kept with the stage, not per Mac** (VIS-61; IDEA-74's first open point). *Recommended:* *Kerk* and a theatre want
   different levels, and the stage file is what moves with the show.
2. **Buttons in the part row and two keys** (VIS-60; the second open point). *Recommended:* always in view and one
   press per step; a slider in Bevy's UI is more work for little gain.
3. **30 % for a new stage** (VIS-59). *Recommended:* three times today's, so the stage reads while placing and the pools
   still show; tuned in the run.
4. **Not from DMX yet** (out of scope; the third open point). *Recommended:* house lights on a fader is a feature of its
   own, with a patch entry for the house; recorded as an idea when wanted.

### Builds (V3e, proposed)
No CMDMX task.
- **VZB-23 + VZB-24**, one build (both S): the level, its buttons and keys and the stage file (VIS-59..61); then the
  manual and the run (VIS-62). Needs VIZ-09.

## V3f: the window, split views and cells (VIZ-10, IDEA-79, 80, 81; approved by owner 2026-12-13, every recommendation accepted)
The owner, 2026-12-13, four points:
- "Wat zijn de cijfers die nu op het podium staan? Ik kan ze niet plaatsen." They are the numbers of the fixtures that
  have no place on CMDMX's Plan, standing in VIS-06's row. Nothing says so.
- "De knoppen bovenin, eigenlijk lelijk, ik wil een nette sidebar links met iconen, of bovenin, rechts wil ik een nette
  property view, met de properties van een fixture. Uitgebreider dan nu en mooier."
- "Beeld moet in 2 of 4 te splitten zijn zoals vroeger in 3d studio max, 1 3d weergave en een front en side ofzo. Vrij
  te assignen. 1 view is ook gewoon oke en mag zoals het nu is."
- "Multicell fixtures moeten goed worden weergegeven." Today every fixture with cells draws them as a bar's: lenses in
  a line, 10° each (VIS-08, VIS-10). A moving wash with ring cells (a 19 × 15 W beam/wash with three rings, say) is
  drawn as three slits; a matrix blinder as a long strip.

V3f gives the window a sidebar of icons and an inspector, lets the view split as 3ds Max's does, and draws cells as the
fixture is built. Builds on VIS-06, 08, 10..12, 37..41, 46, 48..51, 59..61. Needs no CMDMX change.

### Definitions (V3f)
- **Sidebar:** the column of icon buttons at the window's left edge.
- **Inspector:** the panel at the window's right edge that shows the selection's properties (it replaces VIS-40's).
- **View:** one picture of the scene with a camera of its own, in a **layout** of one, two or four.
- **View type:** Perspective (the orbit camera of VIS-12) or one of the orthographic Top, Front, Back, Left and Right,
  each looking along a plan axis.
- **Cell layout:** where a fixture's cells sit on its lens: a **line**, **rings** or a **grid**.

### The window
- **VIS-63** **A sidebar of icons** (amends VIS-41 and VIS-60). The row of buttons at the top goes; a sidebar 48 px wide
  runs down the window's left edge, in groups with a line between them:
  - the parts VIS-41 adds (Room, Deck, Box, Stairs, Screen, LED wall, Truss, Pipe) and **Import model…**;
  - the layouts of VIS-67 (one, two, four views);
  - **Numbers** (VIS-65), a toggle;
  - the house light (VIS-60): a sun with the level under it ("30 %"), a click on its upper half one step up, on its
    lower half one step down; under it the haze (VIS-77), a cloud, the same way;
  - at the bottom, **Inspector**, a toggle that shows or hides the inspector.

  Each entry is an icon from an icon font kept in `fonts/` with its licence (*Recommended:* Lucide, ISC). The pointer
  over an entry lights it, and after half a second a tooltip gives its name and its key, if it has one; a toggle that is
  on shows in the accent colour. What each entry does is VIS-41's and VIS-60's, unchanged. The entries are one list in
  one place, with their icon, name, key and action. Tests `vis_63_…` (every addable kind and every action has an entry
  with a name, a key's tooltip).
- **VIS-64** **The inspector** (replaces VIS-40's panel; its typing, sending, "—" and refusals stay). A column 300 px
  wide down the window's right edge, in sections, each with a heading; a label on the left, the value on the right with
  its unit (m, °, %); a field that takes a typed number has a field's background, the one being typed in is lit. It
  shows:
  - **nothing selected:** *Stage*: the parts by kind; the fixtures placed and *not placed in CMDMX*, with their numbers;
    the house light; where the light comes from (CMDMX, Art-Net, sACN or a file);
  - **one fixture:** its number and name as the heading; *Fixture*: make and model, mode, kind, cells; *Patch*: universe
    and address (`1.001`), channels; *Place*: x, y, z, rot, tilt, roll and, with cells, pitch (PLN-27, one
    `patch.place`), or *Not placed in CMDMX* for one in the row; *Optics*: beam and field angle, and whether they come
    from the GDTF file or the kind; *Live*: intensity, the colour as a swatch with its hex, pan, tilt, zoom and strobe, and
    with cells a swatch per cell;
  - **one part:** its name as the heading; *Part*: its kind and its numbers; *Place*: at, rot, tilt, roll; *Look*: its
    colour as a swatch with its hex;
  - **more than one:** "3 fixtures", "2 parts" or "3 fixtures, 1 part" as the heading and the fields they share, "—"
    where they differ (VIS-40).

  Live values refresh at most ten times a second. The inspector's rows are made in `cmdmx-scene`; `cmdmx-viz` only draws
  them. Tests `vis_64_…` (the rows, units and "—" for nothing, a fixture with cells, an unplaced fixture, a part and a
  mixed selection).
- **VIS-65** **Numbers that say what they are** (amends VIS-06). The unplaced row carries a caption at its left end,
  "Not placed in CMDMX", and each of its labels reads the number and the name ("120 Spot L"). Where labels of the row
  would overlap, or a name does not fit in its view, a label shows its number alone, and nothing when that does not fit
  either; the caption gives way to no label (FIX-93; owner, 2026-12-15). **Numbers** in the sidebar (key **N**) shows the
  number over every placed fixture too; it starts off and is kept with the stage (VIS-61). Tests `vis_65_…` (the
  caption's place, the labels with Numbers on and off, the row with and without room).
- **VIS-66** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of a show with movers,
  washes, a cell fixture, a truss and a few unplaced fixtures (`--show-dir /tmp/…`, Art-Net to 127.0.0.1): every
  sidebar entry by click and by key; the inspector with nothing, a mover with cells, a par, an unplaced fixture, a
  truss and a mixed selection; a typed value sent; the caption over the unplaced fixtures and Numbers on; the frame rate holds (VIS-13). Screenshots in the run file; the manual's *The
  window* replaces the buttons with the sidebar and the panel with the inspector.

### Split views
- **VIS-67** **One, two or four views.** The views fill the space between the sidebar and the inspector with a 1 px line
  between them: one (as today), two side by side, or four in a square. A layout from the sidebar keeps the views it
  had and adds the rest: two are Perspective and Front, four are Top, Front, Left and Perspective (3ds Max's). A
  double-click on a view's heading makes it the only view, and again returns to the layout. Tests `vis_67_…` (each
  layout's rectangles in a window, the defaults, the double-click and back).
- **VIS-68** **Each view its own type.** A heading in each view's top-left corner names its type ("Perspective ▾"); a
  click opens the list of the six and a choice changes that view only. A type may show in more than one view. An
  orthographic view looks along its plan axis (Front from the audience, as VIS-12), shows the deck whole when it opens,
  and draws a faint 1 m grid on its plane through the origin. Tests `vis_68_…` (each type's axis and up, the grid's
  plane).
- **VIS-69** **Working in a view.** The view under the pointer takes the mouse, trackpad and keys:
  - Perspective orbits, pans and zooms as VIS-12; an orthographic view pans by drag on nothing, ⇧-drag or two fingers,
    and zooms toward the pointer, and never orbits;
  - **F** frames the deck in that view;
  - selecting, dragging, hanging and the handles (VIS-37..39, 48..51) work in every view and show in all of them; a drag
    in an orthographic view moves in the view's plane (Front and Back: sideways and height; Left and Right: depth and
    height; Top as VIS-38), with VIS-38's and VIS-51's steps;
  - the last view clicked is the **current** one, with a lit border; `scene.snapshot {view: "current"}` (VIS-34) draws
    it.

  Tests `vis_69_…` (the view under a point, the plane a drag moves in per type, the current view).
- **VIS-70** **Kept with the stage.** The layout and each view's type are saved in the stage file's CMDMXVIZ user data
  (VIS-61), so a stage opens as it was left; a file without them opens in one Perspective view. A view's camera is not
  kept. Tests `vis_70_…` (a round trip, a file without them).
- **VIS-71** **Fast enough, and a hand run.** With VIS-13's rig all lit, one view holds its 60 frames per second and
  four views at least 30, in a 1440 × 900 window on the MacBook Air, measured with **P**. The run, on the show of
  VIS-66: each layout from the sidebar, the six types, a truss dragged in Front and a lamp in Left, **F** in each,
  quit and open again, the frame rates. Screenshots of two and four views in the run file; the manual's *The window*
  gains *Split views*.

### Cells
- **VIS-72** **Cells as the fixture is built** (amends VIS-08's drawing and VIS-10; PLN-27's places for effects stay).
  A body's cell layout follows its kind: a bar's cells in a **line** as today; a mover's and a wash's in **rings** on
  its round lens, cell 1 a disc at the centre and each next cell a ring around it, the rings equally wide; a dimmer's
  and an other's in a **grid** on the lens, ⌈√n⌉ columns, cell 1 at the top left as the audience sees it, row by row.
  The body keeps its kind's size (only a bar grows with its cells), and each cell's part of the lens glows in its own
  light (VIS-09). Computed in `cmdmx-scene`. Tests `vis_72_…` (three rings, a 2 × 2 and a 3 × 3 grid, a bar unchanged).
  From CMDMX a fixture with cells and no Pan and Tilt is a `bar` (PLN-19), so its cells draw in a line. A matrix's
  grid or a fixed ring wash's rings come from its GDTF file's `Beam` geometries (VIS-74). The grid and rings by kind
  stay for kinds a later PLN-19 may give (amended 2026-12-14, FIX-89, owner).
- **VIS-73** **Their beams.** A line's and a grid's cells each throw their own beam, from where they sit, as wide as
  the cell, with the kind's beam and field angle (a bar's 10° stays). Rings throw one beam from the whole lens with the
  kind's angles and zoom; its colour and brightness are the cells' light added, each weighted by its share of the
  lens, so every cell at full is the fixture at full. Every cell of a mover follows its pan and tilt. Tests `vis_73_…`
  (the ring beam's colour from three cells, a grid cell's start and width, a mover's cells turned with the head).
- **VIS-74** **Cells from the GDTF file** (amends VIS-46). When a fixture's GDTF file holds as many `Beam` geometries as
  the fixture has cells, counted in the geometry tree's order with references included, cell k shines from the k-th
  `Beam`, with its angles, radius and type, and its lens disc glows in that cell's light. Otherwise the file's first
  `Beam` is the lens and VIS-72's layout by kind lies on it. Tests `vis_74_…` (a test GDTF with three beam references,
  a file whose count differs).
- **VIS-75** **A hand run**, `tests/manual/visualiser.md` extended, on the show of VIS-66: a moving wash's three ring
  cells in three colours, as rings on its lens and as one mixed beam that follows pan and tilt; a bar and a
  four-cell dimmer from the library patched into the copy; the frame rate holds (VIS-13). Screenshots in the run
  file; the manual's *What it shows* says how cells are drawn.

### Out of scope for V3f
A layout per profile (QLC+'s `Layout` width × height, or a field in CMDMX's profile editor) for a fixture that is not
built as its kind; per-cell pan and tilt (multi-head fixtures); a camera kept per view, named cameras and a view from a
fixture's lens; panels that dock, float or resize; three views; a light theme.

### Questions for the owner (V3f)
Each with a recommendation.
1. **The sidebar on the left, not on top** (VIS-63). *Recommended:* with the inspector on the right it leaves the full
   height to the views, as Capture, WYSIWYG and 3ds Max do.
2. **Lucide's icon font** (VIS-63). *Recommended:* one font file under ISC, drawn as text as the window's font is, so no
   image pipeline; its set has a truss-like grid, a box, stairs, a screen and a sun.
3. **The inspector replaces the panel** (VIS-64), with *Live* and *Optics* read only. *Recommended:* the place and the
   part's numbers stay typed as today; what the light does belongs to CMDMX.
4. **The unplaced row stays, with a caption** (VIS-65). *Recommended:* a fixture without a place is still lit and
   worth seeing; the caption and the inspector say why it stands there. **Numbers** on every fixture is off at first.
5. **3ds Max's defaults** (VIS-67): two views Perspective and Front, four Top, Front, Left and Perspective.
   *Recommended:* what the owner knows; any view can be changed.
6. **A drag in an orthographic view moves in that view's plane** (VIS-69). *Recommended:* what you see is what moves:
   in Front a lamp goes sideways and up, which is the hard move in Perspective today.
7. **Layout and view types kept with the stage** (VIS-70), as the house light is. *Recommended:* the stage file is what
   moves with the show; a per-Mac preference would be a second place to keep things.
8. **Four views at 30 frames per second** (VIS-71). *Recommended:* four pictures cost about four times one; 30 is smooth
   for placing, and one view keeps 60 for the show.
9. **Cell layout by kind** (VIS-72): rings for movers and washes, a grid for dimmers and others. *Recommended:* it is
   right for most LED washes with pixel rings and for matrix blinders; a GDTF file says it exactly (VIS-74); a layout per
   profile follows as an idea if a fixture looks wrong.
10. **Rings as one mixed beam** (VIS-73). *Recommended:* the rings shine through the same lens and zoom, so three cones
    on one axis would look the same and cost three times; the lens shows the rings apart.

### Builds (V3f)
No CMDMX task.
- **VZB-25 + VZB-26**, one build (VZB-25 is the one M): the sidebar, the inspector and the numbers (VIS-63..65); then
  the manual and the run (VIS-66). Needs VIZ-10 and VZB-31 (haze, V3g).
- **VZB-27 + VZB-28**, one build (VZB-27 is the one M): the layouts, view types and input per view (VIS-67..69); then
  keeping them, the frame rate, the manual and the run (VIS-70, 71). Needs VZB-25 (the sidebar holds the layouts, the
  views fill the space it leaves).
- **VZB-29 + VZB-30**, one build (VZB-29 is the one M): cells by kind, their beams and cells from GDTF (VIS-72..74);
  then the manual and the run (VIS-75). Needs VIZ-10 and VZB-31 (haze, V3g), and can run beside VZB-25: it touches `rig.rs` and
  `gdtf.rs`, the window builds touch `ui.rs`, `camera.rs` and `edit.rs`.

## V3g: haze (VIZ-11, IDEA-82; approved by owner 2026-12-13, every recommendation accepted)
IDEA-82 (owner, 2026-12-13): haze first, before V3f's builds, "want dan zien we ook beter in het vervolg wat de app
doet". The brief put haze in V5. Today every lit fixture draws its cone at one fixed brightness (`rig.rs`,
`BEAM_GAIN`), as if the room always held the same thin haze. V3g makes the haze a level the operator sets, kept with
the stage: none shows only pools and lenses, a lot shows every beam and the air between them. Builds on VIS-11, 55,
59..61 and 63. Needs no CMDMX change.

### Definitions (V3g)
- **Haze level:** how much haze hangs in the room, from 0 to 100 %, in steps of 10 %.

### Criteria
- **VIS-76** **A haze level.** A cone's brightness (VIS-55) is multiplied by the level over 50 %, so 50 % looks as
  today, 100 % twice as bright and 0 % draws no cones: then only pools and lenses show. The air holds the haze too: a
  distance fog whose density grows with the level (none at 0 %; at 100 % a wall 20 m away is half hidden), its colour
  the house light's (VIS-59) scaled down, so a dark room stays dark. A level outside 0 … 100 is clamped. A new stage
  starts at 50 % (constants in one place, tuned in the run). Pools, lenses and the house light are unchanged. Computed in
  `cmdmx-scene`. Tests `vis_76_…` (the cone's factor at 0, 50 and 100 %, the fog's density at 0 and 100 %, clamping, a
  new stage's level).
- **VIS-77** **Setting it** (amends VIS-60 and VIS-63). Beside the house light in the row of buttons: a − and a + and
  the level between them ("Haze 50 %"); each press moves one step, as do `{` and `}` (⇧`[` and ⇧`]`) while no field is
  being typed in. The change shows at once. It is a view setting, as the house light is: it works inside CMDMX and on
  its own, also while locked, and is no undo step. In the sidebar (VIS-63) it is an entry under the house light, a
  cloud with the level under it, clicked the same way. Tests `vis_77_…` (a step each way, stops at 0 and 100, keys
  ignored while typing).
- **VIS-78** **Kept with the stage.** The level is saved in the stage file's CMDMXVIZ user data (VIS-61) and a stage
  opens at its level; a file without it opens at 50 %. Tests `vis_78_…` (a round trip, a file without it).
- **VIS-79** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives on a copy of a show with movers and
  washes (`--show-dir /tmp/…`, Art-Net to 127.0.0.1): at 0 % the pools only; at 50 % as before V3g; at 100 % with a
  mover in a position effect, its beam plain to follow; the house light at 0 and at 50 % under full haze; quit and open
  again at the level left; the frame rate holds (VIS-13). Screenshots at 0, 50 and 100 % in the run file; the manual's
  *What it shows* says how to set the haze.

### Out of scope for V3g
Volumetric light (a beam lit inside the haze, cut by the trusses in its way, Bevy's volumetric fog); haze that drifts
or moves; haze from a hazer fixture's DMX in the patch; a haze level per view.

### Questions for the owner (V3g)
Each with a recommendation.
1. **Haze as the cones' brightness and a light fog in the air**, not Bevy's volumetric fog (VIS-76). *Recommended:* it
   keeps VIS-13's 60 frames per second on a MacBook Air; volumetric light needs a shadow map per lamp and is measured
   later as an idea of its own, if the cones fall short.
2. **50 % looks as today, and a new stage starts there** (VIS-76). *Recommended:* nothing jumps for a stage already
   made; 100 % is a hazy rock show, 0 % a clean room.
3. **Buttons beside the house light and `{` `}`** (VIS-77). *Recommended:* the house light's own pattern, one key apart
   from its `[` `]`.
4. **Not from DMX yet** (out of scope). *Recommended:* a hazer in the patch driving the level is a feature of its own,
   recorded as an idea when wanted.
5. **Before V3f's builds** (owner). *Recommended order:* this build first; then VZB-25 (the sidebar takes the haze
   entry) and VZB-29 (cells), which both touch what this build touches (`ui.rs`, `rig.rs`).

### Builds (V3g)
No CMDMX task.
- **VZB-31 + VZB-32**, one build (both S): the level, its buttons and keys, the fog and the stage file (VIS-76..78);
  then the manual and the run (VIS-79). Needs VIZ-11. VZB-25 and VZB-29 wait for VZB-31.

## V3h: the beam look (VIZ-12, IDEA-85; approved by owner 2026-12-14, every recommendation accepted)
IDEA-85 (owner, 2026-12-14). The haze build (VZB-31 + VZB-32) stopped in its hand run. The owner's words: "Heel
eerlijk, ik vind de bundels niet overtuigend, vooral niet als ik het vergelijk met een capture sweden bijvoorbeeld", and
"De bundel is alles! Daar valt of staat de hele viz tool mee!" Then: "Je mag het gerust een stap groter trekken!",
with a research team to look at how the big tools do it, and whether Bevy is the right tool.

The research is in `specs/visualiser-beams.md`. In short:
- **The products** (Capture, WYSIWYG, Depence, grandMA3, Vision, L8) all draw light scattered in the haze. That light
  is brightest on the axis and near the lens, and brighter when you look towards the lens. All of them use HDR with
  tone mapping, and glow at the lens.
- **The technique** that gives this at our scale is a shader per beam on a cone. It solves the scattering per pixel,
  with a short march for near beams. A fog grid blurs thin moving beams. Bevy's own volumetric fog costs every light
  in every pixel, and it has no forward scattering and no gobos.
- **The engine:** stay on Bevy. The shader is a custom `Material` there, and bloom and better tone mapping are Bevy
  features we left off. Unreal and Unity fail the open-source licence. Godot draws a fog grid and its Metal driver is
  experimental.

Today a beam is a set of shells added onto the picture at one low brightness (`rig.rs`, `BEAM_GAIN` 0.05). It has no
HDR, no bloom and no forward scattering, and its tone mapping (`AcesFitted`) shifts saturated colours. V3h replaces
the shells with light in the haze, and adds HDR, tone mapping that keeps colours, glowing lenses and a beam quality.
The order is the owner's: **first judge the look, then measure the cost.** V3h builds on VIS-11, 13, 53..56 and 59..61,
and on V3g's VIS-76..78. It replaces VIS-79 and needs no CMDMX change.

### Definitions (V3h)
- **Scattered light:** the light a beam sends towards the camera from the haze along the view ray, summed where the
  ray crosses the beam. It is what you see of a beam.
- **Forward scattering:** haze sends light mostly onwards. A beam is brighter when you look towards its lens than from
  the side. One constant *g* (Henyey–Greenstein) sets how much.
- **HDR and bloom:** the picture is computed brighter than white, and bright parts glow over their surroundings, as a
  camera sees a lamp.
- **Beam quality:** *Full* or *Fast* (VIS-83).
- **Reference scenes:** the scenes the run puts next to Capture pictures (VIS-85).

### Criteria
- **VIS-80** **A beam is light in the haze.** This amends VIS-11, 55 and 76, and the shells go. Each beam is drawn by
  one shader on a cone that reaches to its cut-off. The cones are added together in HDR, so overlaps add up and nothing
  is sorted. For each pixel the shader finds where the view ray enters and leaves the cone. It cuts that stretch off at
  whatever is in front (the deck, the floor, a body), and sums the light scattered along it:
  - **Across** the beam, VIS-54's falloff, so the soft edge comes from the beam's own two angles.
  - **Along** the beam, the light fades with distance from the lens (a tempered inverse square, so the beam is
    brightest at the lens) and with the haze's extinction.
  - **Towards the camera**, forward scattering with *g*.
  - **With the haze level**, scattering grows with the level (VIS-76). At 0 % there is no beam, only pools and lenses.
  - **Looking from inside**, a beam seen from inside its cone, such as looking up from the deck, is drawn as well.
  - **Without artefacts**, there are no visible slices or bands in the reference scenes. Steps are jittered when the
    shader marches, but not where many beams are drawn together at a lower resolution (VIS-84): there the steps crowd at
    the lens, so the grain is gone and a core at its lens is as bright as the exact sum (owner, 2026-12-16, FIX-121).

  The numbers live in `cmdmx-scene`, with the same maths as the shader: the ray's stretch inside a cone, the phase,
  the fade along the beam and the scattering at a level. Constants are in one place and tuned in the run.
  Tests `vis_80_…`:
  - the stretch for a ray through the cone, a ray that misses it, a ray from inside it, and one cut off by the deck;
  - the phase towards the lens and from the side;
  - the fade at the lens, 5 m and 10 m;
  - the scattering at 0, 50 and 100 %.
- **VIS-81** **Lenses that glow**, amending VIS-10.
  - The picture is HDR with bloom. A lit lens shines brighter than white, in its light's colour and growing with its
    intensity, so a lens at full blooms and one at 10 % only glows.
  - A lens facing the camera blooms most and one seen from the side least, with one constant for how much. A lens
    hidden behind something does not bloom.
  - Pools and bodies are lit as today. The bloom strength is a constant tuned in the run.
  - The lens's brightness is computed in `cmdmx-scene`. Tests `vis_81_…`: at full and at 10 %, on the axis and 90° off
    it, and dark when unlit.
- **VIS-82** **Colours that hold.** A saturated colour (a deep blue, a congo, a primary red) stays saturated in the
  beam, the pool and the lens, with no shift in hue. White at full is white, not grey. Colours that overlap mix
  towards white.
  - The tone mapping is AgX or TonyMcMapface, not `AcesFitted`; the two are compared in the run.
  - A beam's body stays below white, so only the core and the lens go past it.
  - Checked in the run (VIS-85).
- **VIS-83** **Beam quality**, amending VIS-60 and VIS-63.
  - *Full* marches near and large beams and solves far and small ones in one step.
  - *Fast* solves every beam in one step.
  - Bloom, glowing lenses and colour are the same in both.
  - **B** switches between them while no field is being typed in, and a new stage starts at *Full*.
  - It is a view setting, as the house light and the haze are. It is kept in the stage file's CMDMXVIZ user data
    (VIS-61), and a file without it opens at *Full*. In the sidebar (VIS-63) it sits under the haze.
  - Tests `vis_83_…`: the switch, a round trip, a file without it, and the key ignored while typing.
- **VIS-84** **Fast enough, measured**, amending VIS-13. The frame rate is measured with **P** in a 1440 × 900 window on
  the owner's MacBook Air (M4) at haze 100 %, in *Full* and in *Fast*, with:
  - each reference scene;
  - a bench rig of 200 beams, all lit and half of them moving (`tests/manual/visualiser.md` says how it is made).

  *Full* aims at 60 frames per second in the reference scenes, and *Fast* holds 60 with the bench rig. When *Full*
  falls short, the build lowers what costs, each as a constant: steps, the size at which a beam is marched, and the
  resolution the beams are drawn at. The numbers go in the run file, and the owner decides the default.
- **VIS-85** **The run against Capture**, replacing VIS-79. `tests/manual/visualiser.md` is extended. Claude drives on
  a copy of a show (`--show-dir /tmp/…`, Art-Net to 127.0.0.1), with the owner watching.
  - Four reference scenes:
    - six movers in a fan, white and then a saturated colour, seen from the audience;
    - the same fan seen from the deck, looking up into the beams;
    - washes and pars in a warm look at haze 50 %, room dark;
    - one mover in a position effect at haze 100 %.
  - For each scene, screenshots in *Full* and *Fast* at haze 0, 50 and 100 %, next to the owner's Capture pictures of
    the same kind of scene. The constants are tuned live with the owner.
  - The frame rates of VIS-84, quit and open again at the same haze and quality, and the haze keys (VIS-77).
  - The owner judges whether it is convincing. If not, the run stops with what is missing, and that goes into the
    next spec rather than into more tuning.
  - Screenshots and numbers go in the run file. Capture's pictures stay out of the repository. The manual's *What it
    shows* says how to set the haze and the quality.

### Out of scope for V3h (the research's next steps, in its order)
- Haze that is not even: noise that moves through the beam (rank 4).
- Gobos, prisms, iris and frost in the beam and on surfaces (rank 5). This needs a fixture's wheels, the gobo channels
  decoded, and a check that Bevy's light textures work on Metal.
- Beams cut by trusses and set pieces (rank 6): a small shadow map per fixture.
- A hazer's DMX driving the level; a haze level or quality per view.

### Questions for the owner (V3h)
Each comes with a recommendation.
1. **Stay on Bevy, with our own beam shader** (VIS-80). *Recommended:* the research found no engine with better beams
   that also fits an open-source Mac app. The look comes from the technique, and the technique is a shader we write
   in any engine. If V3h's run still falls short, the next spec changes the shader, not the engine.
2. **Capture pictures for the comparison** (VIS-85). *Recommended:* send three or four screenshots of Capture: your
   own, or from Capture's site or videos, one per kind of scene. They are used in the run only and stay out of the
   public repository. Which do you have?
3. **Light in the haze, HDR and colour first; gobos, moving haze and trusses after** (out of scope). *Recommended:*
   ranks 1–3 and 7 of the research are what every tool has and what we lack most. Each later rank is a spec of its
   own (V3i, gobos first), written once V3h's run is in.
4. **Two qualities, *Full* and *Fast*, on **B**** (VIS-83). *Recommended:* the way grandMA3 and WYSIWYG keep large
   rigs smooth. *Fast* is the answer on a slower Mac, kept with the stage like the haze.
5. **The haze work that is done comes along** (VIS-76..78). *Recommended:* the branch `claude/vzb-31-32-haze` already
   holds the level, the − and + buttons, ⇧[ ⇧], the distance fog for the air and the stage file, tested. It merges
   first, and the beam shader then replaces its cone factor.
6. **Order** (owner). *Recommended:* V3h before V3f's builds, as haze was. The sidebar (VZB-25) gets the haze and
   quality entries, and cells (VZB-29) draw their beams with the new shader.

### Builds (V3h)
There is no CMDMX task.
- **VZB-31 + VZB-34**, one build, both S:
  - VZB-31: the haze level, its buttons and keys, the air's fog and the stage file (VIS-76..78), from the branch.
  - VZB-34: HDR, bloom, glowing lenses and the tone mapping (VIS-81, 82).
  - The build checks it with a short look and screenshots; the full run is VIS-85.
  - Needs VIZ-12.
- **VZB-33 + VZB-32**, one build, VZB-33 the one M:
  - VZB-33: the beam shader, the quality and the bench rig (VIS-80, 83, 84).
  - VZB-32: the manual and the run against Capture (VIS-85).
  - Needs VZB-34, and the owner's Capture pictures before the run.
- VZB-25 and VZB-29 wait for VZB-33.

## V3i: tools and placing (VIZ-13, IDEA-86; approved by owner 2026-12-14, every recommendation accepted)
IDEA-86 (owner, 2026-12-14). Its intent, in the owner's words: "ik vind de bar waar je dingen kan plaatsen vaag. Want
ineens plaats je iets! Je zou eigenlijk verwachten dat je daar eerst modifiers hebt, als zoomen, pannen etc. en dan een
knop plaatsen en dat je dan dingen kan plaatsen". V3b chose no edit mode (its question 1). That still holds for
selecting and moving, but a part that appears at the middle of the view on one click surprises.

The research is in `docs/research/visualiser-tools.md`. In short:
- **Placing is armed almost everywhere:** you say where before a part appears. WYSIWYG, Vectorworks, Vision, SketchUp
  and Blender do it as a tool and then a click in the view. Capture, Depence and Lightkey do it by dragging from a
  library. Only the consoles' own visualisers (grandMA3, MagicQ, Titan) add at a default spot, as CMDMXVIZ does today.
- **Navigation stays on mouse and gestures, with tools as a second route.** grandMA3, Vision, Fusion and Blender show
  orbit, pan and zoom as tools or buttons. A held Space pans in Vision, Vectorworks, Lightkey and Figma.
- **A mode shows itself at least twice** (NN/g): a lit tool and a changed pointer. WYSIWYG adds a prompt line that names
  the next step, and grandMA3 names the mode in the title bar.
- **Esc cancels everywhere.** Figma goes back to selecting after one placement; WYSIWYG keeps placing until told
  otherwise.

The criteria (VIS-86..91):
- **VIS-86** **Tools at the top of the sidebar** (amends VIS-63's groups). The sidebar's first group holds the tools,
  one of them on at a time, lit in the accent colour:
  - **Select** (**V**), on at start and after Esc. It works as today: a click selects, a drag on the selection moves
    it, a drag elsewhere orbits, ⇧-drag or two fingers pan, scroll or pinch zoom (VIS-12, VIS-37, VIS-38).
  - **Orbit** (**O**), **Pan** (**H**) and **Zoom** (**Z**). A drag only does that: orbit, pan, or zoom with a drag up
    to come closer. They select nothing and move nothing. In an orthographic view **Orbit** pans, as such a view never
    orbits (VIS-69). Gestures, scroll and pinch keep working in every tool.
  - **Frame** (**F**), a button and not a tool: it frames the deck as **F** does now (VIS-12, VIS-69).
  - Space held lends **Pan** while it is held, then the tool before comes back. Space reaches the view, never a
    sidebar button.
  The pointer shows the tool: an arrow for Select, an open hand for Pan that closes while dragging, and a crosshair
  while placing (VIS-88). Tools, keys and tooltips come from VIS-63's one list. The tool state lies in `cmdmx-scene`.
  Tests `vis_86_…` (each key picks its tool, Esc picks Select, Space lends Pan and gives it back, Orbit pans in an
  orthographic view).
- **VIS-87** **One button to add** (amends VIS-41 and VIS-63). The parts' icons leave the sidebar. In the second group,
  **Add** (**+**, a plus) opens a list beside the sidebar: each kind of VIS-41 with its icon *and* its name, then
  **Import model…**. Picking a kind starts placing it (VIS-88), and Esc or a click elsewhere closes the list. **Import
  model…** opens the file dialog first, then places the model the same way. A part may also be dragged from the list
  into a view, with the same ghost and the same drop. Tests `vis_87_…` (every addable kind in the list with a name,
  a pick starts placing that kind).
- **VIS-88** **Placing with a ghost.** While placing, a see-through body of the part at its VIS-41 size follows the
  pointer:
  - It stands on the surface under the pointer: the top of a deck, a box or stairs, else the room's floor, else the
    floor plane. Its anchor is the middle of its base, so it stands under the pointer and not beside it.
  - A Truss or Pipe hangs at its VIS-41 height above that spot, with a thin line down to a mark on the surface. The height is
    measured from the surface under the pointer: on a deck, from the deck's top (the owner's choice, 2026-12-29).
  - The spot snaps as a move does (VIS-38: the `plan_grid`, or 0.1 m), and ⌘ places freely.
  - In an orthographic view the pointer gives the two axes of the view. The part lands on the first surface along
    the view's direction, else on the floor at the deck's middle.
  - Where the part cannot go (beyond VIS-26's or PLN-01's range), the ghost turns red and a click places nothing.
  A click places it with the part's command of VIS-41, one undo step. The part is selected, and the tool goes back
  to Select. ⇧-click places it and keeps placing for the next one. Esc, a right-click or a click on another tool stops
  with nothing placed. Return places the part at the middle of the view, as VIS-41 does today, for the keyboard. The
  spot, the snap and the surface are computed in `cmdmx-scene`. Tests `vis_88_…`:
  - on a deck, on the floor and outside everything;
  - a truss's height;
  - the snap and ⌘;
  - an orthographic view;
  - a red spot that places nothing;
  - one command for a click;
  - Select after a click, placing still on after ⇧-click.
- **VIS-89** **A hint at the bottom.** Under the current view, one quiet line says what a click does now and how to
  stop, for every tool but Select. Examples:
  - "Click to place a Deck · ⇧-click to place more · Esc to stop";
  - "On Deck 2", or "On the floor", added while placing;
  - "Drag to orbit · Esc for Select".
  With Select there is no line, so the screen stays clean for those who know it. The texts come from `cmdmx-scene`.
  Tests `vis_89_…` (a text per tool, none for Select, the surface's name).
- **VIS-90** **The manual's *The window*** gets the tools, **Add** and the hint, and the keys in its key table.
- **VIS-91** **A hand run**, `tests/manual/visualiser.md` extended. Claude drives it on a copy of *Kerk*:
  - every tool by button and by key;
  - Space held while in Select;
  - a deck placed on the floor and a box on the deck;
  - two trusses with ⇧-click;
  - a part placed in Top and in Front;
  - a red ghost outside the range;
  - Esc mid-placing;
  - a part dragged from the list;
  - **Import model…**;
  - undo after each.
  Screenshots of the list, a ghost and the hint go in the run file.

### Out of scope (V3i)
- Turning a part while placing it. The ring handles (VIS-50) turn it after.
- A truss that snaps end to end onto another, as WYSIWYG does, and placing a fixture by hand: fixtures stay
  CMDMX's (VIS-41).
- A menu bar with an **Insert** menu: the window has none yet.
- Labels under the sidebar's icons. The list of **Add** carries names, the tools carry tooltips.

### Questions for the owner (V3i)
Each comes with a recommendation.
1. **Navigation tools beside the gestures, not instead of them** (VIS-86). *Recommended:* Select keeps today's
   drag-to-orbit, so nobody loses speed. Orbit, Pan and Zoom are there for whoever looks for them, and for a mouse
   without a wheel, as grandMA3 and Vision do.
2. **One Add button with a named list** (VIS-87). *Recommended:* it is the "button to place" you asked for, and the
   names say what each icon is. The alternative is to keep the eight icons in the sidebar, each starting placing:
   one click less, but icons without names.
3. **After one placement, back to Select; ⇧-click places more** (VIS-88). *Recommended:* the way Figma works. A
   placing tool that stays on leaves extra decks behind by accident; ⇧ makes "more" a choice.
4. **No hint line with Select** (VIS-89). *Recommended:* a line always on is noise for a regular user. It shows while
   a tool or placing is on, when it says something new.
5. **Keys V, O, H, Z, F, + and Space** (VIS-86, 87). *Recommended:* the common keys in SketchUp, Figma and Vision.
   **A**, **B**, **N** and **P** keep what they do now.

### Builds (V3i)
There is no CMDMX task.
- **VZB-35 + VZB-36**, one build, VZB-35 the one M:
  - VZB-35: the tools, **Add** and its list, placing with the ghost, the hint (VIS-86..89).
  - VZB-36: the manual and the run (VIS-90, 91).
  - Needs VIZ-13.

## V3j: beams that stay beams, blue that reads (VIZ-14, IDEA-85; approved by owner 2026-12-15, every recommendation accepted)
The owner's findings on V3h's beams (2026-12-14): warm washes are "a bit too much wash" and turn into haze where they
stack (FIX-85), and a deep blue beam is too dark next to white (FIX-86). White convinces, so the technique of VIS-80
stays; what goes into it changes.

The research is in `docs/research/beam-look.md`, with a picture of today against this spec from an offline model:
`docs/screenshots/visualiser-v3j-proposal.jpg` (top today, middle VIS-92..94, bottom with VIS-95). In short:
- **A defect:** the pool and the lens convert the fixture's colour from screen colour to light and the beam does not, so
  a warm beam is beige above an orange pool. CMDMX sends light already (found in the build, see VIS-92).
- **Washes are too bright in the air:** the light fades too slowly along the beam, and a large lens counts as more light.
- **Blue:** the eye sees saturated light brighter than a meter does, and the picture follows the meter.

V3j builds on VIS-54, 56, 73, 80, 82 and 83. It needs no CMDMX change and adds no button.

### Criteria
- **VIS-92** **One colour from lens to floor** (amends VIS-80 and VIS-82). A beam's colour is the fixture's colour
  as CMDMX sends it, multiplied by the intensity, and so are its lens's and its pool's. One function in `cmdmx-scene`
  does it for all three. A sent colour is linear light already (ADR-005; CMDMX's Plan draws it so), so no curve goes
  over it, and warm white (VIS-09) is 3200 K as linear light. The inspector's swatch and hex show the colour as a
  screen does. Tests `vis_92_…`: the colour as sent is the light; warm white and a deep blue give the same colour for
  lens, beam and pool; half intensity is half the light; white stays white; the swatch of a deep blue.
  Amended by the owner in the run (2026-12-15): it first asked for a conversion from screen colour, which applied the
  curve twice and made warm washes orange and blue darker than in the Plan.
  Amended, owner 2026-12-21 (FIX-123): a bar's one pool (VIS-36) carries its cells' light mixed, the mean of their
  colours as sent times their intensity, with the whole fixture's light (VIS-93) instead of one cell's share. Cells all
  alike give the pool their colour, and the pool as much light as their pools gave together. Tests `vis_92_…` (four
  cells in four colours give their mean; four alike give their colour; the pool's light is the cells' together).
- **VIS-93** **Every fixture sends out the same light** (amends VIS-80's fade; FIX-85). At full, each fixture has one
  amount of light, whatever its lens or angle, as its pool has (VIS-56):
  - The light in the beam falls with the square of the beam's width, instead of the power 1.5. The haze's extinction
    stays.
  - It is measured against one reference width, a mover's lens, and no longer against the fixture's own lens. A wide
    beam is thus dimmer in the air than a narrow one, and zooming in makes a beam brighter.
  - A fixture with a beam per cell (VIS-73) shares its light evenly over them.
  - The scattering constant is set again in the run, so a white mover at haze 50 % looks about as bright as today.

  Tests `vis_93_…`:
  - twice the width is a quarter of the light;
  - two lenses of different size give the same light where their beams are equally wide;
  - 25° against 15° at 5 m;
  - eight cells together give one fixture's light.
- **VIS-94** **Saturated colours read as bright as the eye sees them** (amends VIS-82; FIX-86). The light of a beam
  and its pool is multiplied by a lift that depends on the colour only: the colour's largest channel over its
  luminance, to the power 0.35 (a constant, tuned in the run). White gets 1, a pure green about 1.1, a pure red about
  1.7, the deep blue of FIX-86 about 2.3. The hue does not change. The lens keeps VIS-81's brightness. Tests
  `vis_94_…`: those four values, the same lift at half intensity, and no lift for black.
- **VIS-95** **Haze that is not even** (amends VIS-80 and VIS-83). In *Full* the haze is a little thicker in one place
  than in the next, in soft patches of about 1.5 m that drift slowly, so a wash has depth:
  - The average stays 1, so the beams are as bright as without it. The unevenness is one constant (0.35), tuned in the
    run; at 0 the haze is even.
  - The patches have their place in the room. Two beams through one patch both show it, and it stays put when the
    camera turns.
  - It fades in with a beam's apparent size from where *Full* starts to march it (VIS-83), so nothing jumps while
    zooming. Beams solved in one step, and *Fast*, have even haze.
  - No grain, stains or repeating pattern shows in the reference scenes.
  - The drift follows the time passed in, never a clock in `cmdmx-scene`.

  Tests `vis_95_…`: the average over the room, the same value at the same place and time, the fade with the size,
  none in *Fast*, none at 0.
- **VIS-96** **The run: before and after.** `tests/manual/visualiser.md` is extended. Claude drives on a copy of a
  show, as in VIS-85, with the owner watching. The scenes are the four columns of the proposal picture and VIS-85's view
  from below, each from the same camera with the build before V3j and with this one:
  - The owner judges the washes, the blue, and the haze even against uneven. The constants are tuned live. If the
    uneven haze does not convince, it is set to 0.
  - *Full* and *Fast*. The frame rates hold: one view 60 per second in *Full* (VIS-84), four views at least 30 (VIS-71).
    If VIS-95 breaks that, it goes to 0 and the numbers go to the owner.
  - A bar with lit cells, a mover zoomed from wide to narrow, and a red and a magenta beam next to white.
  - Screenshots in the run file. The manual's *What it shows* says a wide beam is dimmer in haze than a narrow one,
    and that *Full* has uneven haze.

### Out of scope (V3j)
- **The real output of a fixture** (GDTF's `LuminousFlux`), with a setting to soften it as grandMA3's *Luminous
  Spread*. CMDMX's profiles hold no output today.
- **New controls:** exposure, a brightness for beams alone, the haze's unevenness. The haze level does most of it.
- Gobos, prisms, iris and frost, and beams cut by trusses: the next ranks of `specs/visualiser-beams.md`.
- Another tone mapping, or a contrast curve before it: it changed little in the model.

### Questions for the owner (V3j)
Each comes with a recommendation.
1. **Every fixture equally strong** (VIS-93). *Recommended:* the pools already work that way, and CMDMX does not know a
   fixture's output. A par and a big mover then differ by their angle only. Real output can follow later from GDTF.
2. **Lift saturated colours in beam and pool** (VIS-94). *Recommended:* it is what your eye does in the room. Red and
   magenta come up a little too, not only blue.
3. **Uneven haze, in *Full* only** (VIS-95). *Recommended:* try it in this build and judge it in the run. It is its own
   commit and one constant, so it can go without touching the rest. In the model it helped the washes a little and
   the fans hardly.
4. **No new buttons** (out of scope). *Recommended:* first get the look right by itself; a setting should not be
   needed to make it good.

### Builds (V3j)
There is no CMDMX task.
- **VZB-37 + VZB-38 + VZB-39**, one build, VZB-38 the one M:
  - VZB-37: colour, output and the lift (VIS-92..94). It closes FIX-85 and FIX-86 when the owner is content in the run.
  - VZB-38: uneven haze (VIS-95).
  - VZB-39: the manual and the run (VIS-96).
  - Needs VIZ-14.

## V3k: gobos in the beam and on the floor (VIZ-15, IDEA-85; approved by owner 2026-12-15, every recommendation accepted; VIS-97's names widened by the owner in the run, 2026-12-15)
A spot with a gobo in draws a plain cone today. V3k shows the gobo: shafts in the haze and the picture on the deck, the
floor and whatever else the beam hits. It is rank 5 of `specs/visualiser-beams.md`; V3h and V3j left it out.

The research is in `docs/research/beam-gobos.md`, with a picture from a trial build on the owner's Mac:
`docs/screenshots/visualiser-v3k-proposal.jpg` (left today, right with gobos, below the pictures used and the floor from
above). In short:
- **It works and it is cheap:** 180 frames per second against 236 for twelve movers, with no limit on the frame rate.
- **The pictures:** the QLC+ library names one for 277 of its 455 fixtures with gobos, and a GDTF file carries its own.
  A profile typed from a channel list has none and gets a stand-in.
- **Borrowed:** gobo movement as a thing of its own (grandMA3), a floor that stays sharp when the air gets cheaper
  (Capture).

It builds on VIS-16, 20, 46, 80, 83, 92 and 93. It needs one CMDMX change, LIB-46 (`fixture-library.md`).

### Definitions (V3k)
- **Gobo channel:** an attribute of group G with *Gobo* in its name and with slots (LIB-15), that is no turner.
- **Turner:** an attribute with *index*, *indexing*, *rotation* or *rotate* after *Gobo* in its name ("Gobo
  Rotation", "Gobo Wheel 1 Rotation", "Rotating gobo index"); "Rotation Gobo" and "Rotating Gobo Wheel" are gobo
  channels, and so is one with a gobo picture among its slots; a *fine* one is neither. One with *index* and no word
  for rotation sets the angle, any other turns.
- **Gobo picture:** a square grey picture: white lets the light through, black does not, black outside the circle.
- **Stand-in:** one of twelve patterns drawn by our own code, used when a gobo has no picture.

### Criteria
- **VIS-97** **Which gobo is in, and what it does.** The decoder (VIS-16) reads a fixture's gobo channels from the DMX
  line into its head state: the slot, and whether it stands still, shakes or turns. A slot's name says what it does,
  in this order, capitals ignored:
  - *shake* (and *shaking*, *bounce*): the gobo of the number in the name, shaking;
  - *gobo* with a number: that gobo, also when the name says it rotates ("Rotating Gobo 1");
  - *stop*, *no rotation*, *no spin*, *rotation off*: nothing moves; on a gobo channel, no gobo;
  - *rotate*, *rotation*, *spin*, *scroll*, *cw*, *ccw*, *clockwise*: the wheel runs: its gobos come by one after the
    other, backwards with *ccw*, *counter*, *anti*, *reverse*, *backward*, *opposite* or *negative*;
  - *open*, *no gobo*, *no function*, the whole word *none* or *empty* (FIX-118), or a name without any of these words
    and no picture: no gobo;
  - any other slot with a picture: that gobo.

  Amended (FIX-260; the owner's choice, 2026-12-29): **more names.** A group G channel with the word *pattern*, or named *Rot
  Wheel*, is a gobo channel too, when at least one of its slots has a picture; without pictures (lasers, effect lamps) it stays
  none. A slot with *cycle* in its name runs the wheel, as *scroll* does. Tests `vis_97_…` (each name with and without
  pictures, "Cycle gobos", and the whole QLC+ set: no channel that was a gobo channel stops being one).

  A turner turns the gobo that is in: an index by 0 to 360° over the channel, a rotation by its slots' names as above
  (without slots, still at the middle and faster to either side); one with a number turns that wheel only. With *slow*
  and *fast* in a name, their order is the speed's direction over the range. CMDMX's profiles hold no speeds, so a turn
  runs from 5 to 180° a second and a shake from 1 to 5 times a second by 5° to each side; constants. Movement follows the
  time passed in, as strobe does (VIS-20). A gobo channel without slots shows no gobo. Tests `vis_97_…`: the church
  show's Phantom 25 slots by name, shake, both directions, *Rotating Gobo 1*, open, an index of 90°, no slots, and a
  table of names from the QLC+ library with what each does.
- **VIS-98** **Where the picture comes from.** In this order, per slot:
  1. **The fixture's GDTF file** (VIS-46): the PNG its wheel slot names.
  2. **The QLC+ set:** when the profile's `source` is a QLC+ file, the picture that file names for the same channel and
     the same DMX range (LIB-46). It looks in the set shipped in CMDMX.app, or in `--qlcplus-dir <dir>`. So a show made
     before LIB-46 has its pictures too, and nothing in the show changes.
  3. **A stand-in:** the pattern with the slot's gobo number, starting again after twelve: dots, large dots, ring, bars,
     triangle, star, cross, rays, spiral, leaves, squares, tunnel.

  An unreadable picture is a stand-in and one line in the log. A picture is read once, however many fixtures use it,
  off the drawing thread; until it is there the beam has no gobo. A coloured picture counts by its brightness. Tests
  `vis_98_…`: each source and their order, a range that does not match, a broken file, the twelve stand-ins all differ
  and let between 10 and 70 % of the light through.
- **VIS-99** **Shafts in the haze** (amends VIS-80, VIS-83). The light at each point of a beam is multiplied by the gobo
  there, the picture spread over the field angle:
  - The shader averages the picture over each piece of the view ray, so shafts are smooth and sharp without grain. In
    *Full* a near or large beam is four pieces (VIS-83's steps), in *Fast* two; a far or small one is one piece.
  - The gobo takes light away and gives none back: a beam with a gobo is dimmer by what the gobo closes.
  - A beam without a gobo looks and costs the same as today.
  - Every beam of the fixture has the same gobo.

  Tests `vis_99_…` on the shader's twin in `cmdmx-scene`: the place in the picture for a point on the axis, on the
  field's edge and at two distances; a half-closed picture gives half the light seen from the side; a quarter turn turns
  the shafts; a white picture equals no gobo.
- **VIS-100** **The picture on what it hits** (amends VIS-11, VIS-55). The pool is multiplied by the same picture, at the
  same turn and size, so each shaft ends on its own spot. Seen from the lamp, the picture stands upright and is not
  mirrored. It is as sharp in *Fast* as in *Full*. Tests `vis_100_…`: one point in the picture gives the same direction
  for beam and pool, at two turns and two zooms; not mirrored.
- **VIS-101** **The inspector names it.** A selected fixture with a gobo channel has a row *Gobo* under its light: the
  slot's name ("Gobo 3", "Gobo 3 shake", "Open"), with "stand-in" after it when the picture is ours, and "no slots" for
  a channel without them. "—" where a selection differs (VIS-64). Tests `vis_101_…`.
- **VIS-102** **The run.** `tests/manual/visualiser.md` is extended; Claude drives as in VIS-96, with the owner judging:
  - a fan of spots with gobos from the QLC+ set, one with GDTF pictures, and *Kerk*'s Phantom spots with stand-ins, at
    haze 50 and 100 %, from the front, from below and in Top;
  - shake, the wheel running, a turning gobo filmed for jitter, zoom from wide to narrow;
  - *Full* against *Fast*, without gobo against before V3k;
  - the frame rate with every spot's gobo in: one view 60 in *Full*, four views at least 30; the bench rig with gobos in
    *Fast*, where the number goes to the owner.
  - If *Full* falls short, the averaging or the pieces go down, each a constant. Screenshots in the run file. The
    manual's *What it shows* says which gobos have a picture and what a stand-in is.

### Out of scope (V3k)
- **Focus.** A gobo is always sharp. CMDMX does not know at what distance a focus value is sharp, and a channel nobody
  touched would blur every gobo.
- **Two gobos at once** (two wheels) and animation wheels: the turning wheel's gobo is drawn, else the first one's.
- **Prism, iris and frost;** coloured glass; the wheel seen sliding from one gobo to the next.
- **Beams cut by trusses.** It is next, with a trial first: shadow maps cost too much (bench rig 106 to 4 frames per
  second), and the research has a cheaper way.
- **Gobo pictures in CMDMX's own app** (on a palette's button). LIB-46 makes it possible; it is CMDMX's to plan.

### Questions for the owner (V3k)
Each comes with a recommendation.
1. **A stand-in when a gobo has no picture** (VIS-98). *Recommended:* yes, and the inspector says so. The other choice is
   a plain beam, which hides that a gobo is in. *Kerk*'s Phantoms come from a channel list, so they show stand-ins.
2. **Ship QLC+'s gobo pictures** (LIB-46). *Recommended:* yes, the 584 its fixtures name: 5.3 MB more in the download,
   same licence and notice as the fixtures.
3. **Always sharp, no focus yet** (out of scope). *Recommended:* yes, for the reason above.
4. **One gobo at a time** (out of scope). *Recommended:* yes. Two together cost twice and the floor can take only one
   picture.
5. **Gobos first, beams cut by trusses in the next spec.** *Recommended:* yes. Gobos are tried and cheap; trusses need
   their own trial.

### Builds (V3k)
- **VZE-13**, alone, for the CMDMX session, first: LIB-46 and the pictures in the bundle.
- **VZB-40 + VZB-41 + VZB-42**, one build, VZB-41 the one M:
  - VZB-40: the decoder, the stand-ins, the inspector's row (VIS-97, 101).
  - VZB-41: the pictures, the shader and the pool (VIS-98..100).
  - VZB-42: the manual and the run (VIS-102).
  - Needs VIZ-15 and VZE-13.

## V3l: beams cut by trusses (VIZ-16, IDEA-85; approved by owner 2026-12-16, every recommendation accepted)
A truss in a beam is handled badly today. A beam whose middle line meets the truss ends there, in mid-air, and the floor
under it stays dark; a beam that just misses it goes on as if there were no truss. So a moving head's beam blinks off and
on as it sweeps past. V3l lets the beam go on and gives the truss its shadow: dark rays in the haze, and the truss's
pattern on the floor. It is rank 6 of `specs/visualiser-beams.md`; V3k put it next, with a trial first.

The research is in `docs/research/beam-trusses.md`, with a picture from the trial:
`docs/screenshots/visualiser-v3l-proposal.jpg` (left today, right with the shadows). In short:
- **It works and it costs little.** The shadow is calculated, not drawn: 8.0 ms a frame against 6.4 for twelve movers
  behind a truss, 13 against 11 for 36 spots with gobos.
- **A stage without trusses looks the same and costs nothing.**
- **Borrowed:** a larger lens gives a softer shadow (Depence); shadows that are on by themselves (Capture). Others add a
  switch per fixture and per object because their shadows are expensive; ours are not.

It amends VIS-29 and builds on VIS-36, 80, 83, 99 and 100. It needs no CMDMX change.

### Definitions (V3l)
- **Tube:** a straight round bar that cuts light: each of a Truss's four long tubes and its diagonals, as VIS-30 draws
  them, and a Pipe.
- **Shade:** the share of a lamp's lens that a tube hides, seen from one point: 0 is full light, 1 none.

### Criteria
- **VIS-103** **A beam goes on past a truss or a pipe** (amends VIS-29). A Truss and a Pipe no longer end a beam: it ends
  on the first other part behind them, else on the deck or the floor, and its pool lies there. Every other kind ends a
  beam as before. Tests `vis_103_…`: a beam straight through a truss ends on the deck, through a pipe on a back wall, on a
  screen in front of a truss.
- **VIS-104** **How dark a tube's shadow is.** Computed in `cmdmx-scene` from the lens (VIS-36, or the GDTF file's), the
  tube and the point:
  - only points behind the tube, seen from the lens, are shaded, so a truss never darkens its own front;
  - the shadow has a soft edge as wide as the lens makes it, along its sides and at the tube's ends;
  - what several tubes let through multiplies, so their shade together is 1 − the product of (1 − shade): two that each
    let half through let a quarter through, a shade of 0.75;
  - a tube that reaches the middle of the lens has no shade, so a lamp in or against its own truss is never put out.

  Tests `vis_104_…`: against a count over 400 points of the lens, at most 0.1 off, for a thin tube near and far and a tube
  thicker than the lens; in front of the tube 0; past its end 0; two tubes; a lens inside a tube.
- **VIS-105** **Dark rays in the haze** (amends VIS-80, VIS-83, VIS-99). The light of a beam is lowered by the shade of
  its tubes, worked out along each view ray in one go, so without steps or grain. Per beam the tubes with the strongest
  shade count: four in *Full* (eight until the run of VZB-45, by VIS-108's rule) and four in *Fast*, each a constant. With a gobo in, both show.
  - A tube's strength, by which it is picked, starts at 0 at the beam's rim and grows as the tube comes further in.
  - A picked tube fades in and out at that limit: it has its full shade when it is twice as strong as the strongest tube
    left out, none when it is just as strong, and evenly in between. With no tube left out all have their full shade.

  Tests `vis_105_…` on the shader's twin in `cmdmx-scene`: along a ray the same as the mean of VIS-104 over 1000 points
  of it, at most 0.02 off for one tube; for the tubes of a beam together at most 0.02 on 97 % of the rays and never more
  than 0.06 (owner, 2026-12-16); the strongest tubes are picked; a tube outside the beam is not; a tube as strong as the
  strongest left out, one and a half times and twice as strong.
- **VIS-106** **The truss's pattern on the stage** (amends VIS-100). The floor and every part the visualiser draws itself
  (VIS-30), trusses too, lose a lamp's light by the shade of its tubes at that point; another lamp's light there stays.
  At most 64 tubes per beam count, picked and faded as in VIS-105, in *Full* and *Fast* alike. Bodies of fixtures and imported
  models are not shaded. Tests `vis_106_…`: the shadow on the deck lies in line with lens and tube, at two heights; a
  point lit by two lamps loses only one; more than 64 tubes keep the strongest.
- **VIS-107** **No jumps, and no cost without trusses.**
  - A head that sweeps past a truss changes the light evenly: no tube comes in or goes out with a visible jump.
  - Without a Truss or a Pipe on the stage the picture is the same as before V3l, and so is the frame time.
  - Picking the tubes takes at most 2 ms a frame with the bench rig. When the list is full, the last beams go uncut; it
    never fails.

  Tests `vis_107_…`: a head sweeps in steps of 0.1° past one truss and past two, with a field of 8° and of 25°, and the
  light changes by at most 0.05 of full light a step, at points of the deck and, on VIS-105's twin, along view rays
  through the beam, in *Full* and in *Fast*, with more tubes in the beam than either limit; no tubes without trusses; a
  full list.
- **VIS-108** **The run.** `tests/manual/visualiser.md` is extended; Claude drives as in VIS-102, with the owner judging:
  - a fan of movers behind a truss, 36 spots on three trusses with and without gobos, at haze 50 and 100 %, from the front,
    from below and in Top; a pipe; a lamp aimed up through its own truss; a beam along a truss;
  - the fan sweeping past the truss, filmed and compared frame by frame;
  - no truss, against the build before V3l: the same picture;
  - the frame rate as in VIS-102, trusses in the beams: one view 60 in *Full*, four views at least 30; the bench rig with
    trusses in its beams in *Fast*, where the number goes to the owner. The trial had 27 ms there, 37 frames per second.
  - If *Full* falls short, the tubes in the air go down, a constant. Screenshots in the run file. The manual's *What it
    shows* says what cuts a beam and what does not.

### Out of scope (V3l)
- **Shadows of decks, boxes, stairs, walls and screens.** They end a beam where its middle line meets them, as today.
- **Imported models** (a `.glb`, or a truss from another program's MVR, VIS-44): they let light through, as today.
- **Shadows on fixtures, and of fixtures,** and of people.
- **A setting for shadows** (question 2).

### Questions for the owner (V3l)
Each comes with a recommendation.
1. **A beam goes on past a truss instead of ending there** (VIS-103). *Recommended:* yes. It is what light does, and it ends
   the blinking.
2. **No setting of its own** (out of scope). *Recommended:* none. It costs 1 to 3 ms in one view of a normal rig, 7
   with the camera close under the truss, and *Fast* already makes it cheaper. Other programs have a switch because theirs is expensive.
3. **Eight tubes per beam in the air** (VIS-105). *Recommended:* eight. Sixteen adds a few fine rays just under the truss,
   but with the camera close by it falls from about 60 to 45 frames per second.
4. **Trusses from another program cut nothing yet** (out of scope). *Recommended:* accept it now; they arrive as one model
   without tubes. A truss added in CMDMXVIZ does cut. When you miss it, it becomes a task of its own.
5. **Decks, walls and boxes get no shadow edge yet** (out of scope). *Recommended:* not now. They already stop light; only
   a beam half on an edge looks wrong, and that is seen far less than a truss.

### Builds (V3l)
There is no CMDMX task.
- **VZB-43 + VZB-44 + VZB-45**, one build, VZB-44 the one M:
  - VZB-43: the tubes, their shade and which tubes meet a beam, pure, and beams that go on (VIS-103, 104).
  - VZB-44: the shader's twin, picking the strongest tubes and their fade, pure, then the shader and the stage
    (VIS-105..107).
  - VZB-45: the manual and the run (VIS-108).
  - Needs VIZ-16. One build, because beams that go on without a shadow would look worse than today.

## V4: MVR both ways, and GDTF bodies (VIZ-06; approved by owner 2026-12-12, every recommendation accepted)
V4 of the brief (sections 7 and 10, item 3). A designer's plot reaches CMDMX in one step, and CMDMX hands its rig to any
other visualiser:
- **MVR import into CMDMX:** patch, places and GDTF files.
- **MVR export from CMDMX:** with a GDTF file for every profile, generated where the profile did not come from one.
- **CMDMXVIZ reads other programs' MVR:** their stage objects, and on its own their whole rig.
- **GDTF bodies:** a fixture with a GDTF file is drawn from its own geometry and turns about its own axes.

Builds on `fixture-library.md` (LIB-28..35), `patch.md` (PAT-01, 02, 52), `plan.md` (PLN-01, 33), `showfile.md`
(SHW-48) and V3. MVR is 1.6 (`GeneralSceneDescription.xml`: millimetres, z up); GDTF is 1.2.

### Definitions (V4)
- **MVR fixture:** a `Fixture` element. It carries `uuid`, `name`, `FixtureID`, `GDTFSpec` (the file in the MVR),
  `GDTFMode`, `Addresses` and `Matrix`.
- **The MVR's place:** a matrix's offset in metres, plus the import's `offset`, gives `x`, `y` and `z`. Its rotation is
  split into `rot`, `tilt` and `roll` in PLN-33's order. MVR's identity is PLN-33's rest, and a test fixes the axes with
  a file laid out as Vectorworks writes one.
- **Kept GDTF:** the original `.gdtf` file a profile was imported from (LIB-44).

### CMDMX criteria V4 needs (in their own specs)
- `fixture-library.md` **LIB-44**, keep the GDTF file, and **LIB-45**, a GDTF made from any profile.
- `ipc.md` **IPC-76**, `library.gdtf {profile}`: the kept file's path.
- `patch.md` **PAT-53**, MVR import: a dry run, then one undo step.
- `showfile.md` **SHW-49**, MVR export.
- The app's **Import MVR…** and **Export MVR…**, with the import's plan sheet. The CMDMX session writes these `ui.md`
  criteria first, with its task, as VZE-04 did.

### Criteria (CMDMXVIZ)
- **VIS-44** **Other programs' stage objects.** A stage file may hold objects that CMDMXVIZ did not write
  (`SceneObject`, `Truss`, `Support`, `VideoScreen`, `Projector`, `Group` content). These become Mesh parts from their
  glTF geometry, named as in the file, at their matrix, and are kept when CMDMXVIZ saves. A 3DS geometry or a missing
  file is skipped, and the status line says how many were skipped. `Fixture` elements are never stage parts: inside
  CMDMX the patch comes from the daemon, and on its own see VIS-45. This amends VIS-27. Tests `vis_44_…` (a truss and a
  scene object from a foreign file, a 3DS skipped, kept on save).
- **VIS-45** **On its own from an MVR.** `cmdmx-viz --mvr <file> --artnet` (or `--sacn`) takes the patch, the places
  and the profiles from the MVR. Each GDTF file is imported in memory with `cmdmx-core`'s importer (LIB-28), and each
  fixture is decoded at its address on its line. The stage comes from the same file (VIS-44). The file is read again
  when it changes. This works as `--show` does (VIS-22), and the two flags exclude each other. This amends VIS-22: the network
  flags need `--show` or `--mvr`. Tests `vis_45_…` (a
  test MVR's fixtures reach the head state from an ArtDmx packet).
- **VIS-46** **GDTF bodies.** A fixture whose profile has a GDTF file is drawn from that file's geometry. Inside CMDMX
  the file comes from IPC-76, so only a kept file that matches the show's profile (LIB-44); with `null` the fixture
  keeps the kind's body. On its own, the file comes from the MVR.
  - Its models are glTF models; a 3DS model or a primitive is drawn as a box of its Length × Width × Height.
  - Pan turns the geometry the Pan channel names and Tilt the geometry the Tilt channel names, each about its own axis.
    This replaces VIS-17's one direction for that type.
  - The beam leaves the `Beam` geometry with its `BeamAngle` and `BeamRadius`, in place of VIS-10's angle by kind and
    VIS-36's lens by kind, and with its `FieldAngle` and `BeamType` as VIS-57 says (amended by VIZ-08). Zoom still
    widens it (VIS-19).
  - A GDTF file it cannot read gives the kind's body and one line in the status line.

  Tests `vis_46_…`: a test GDTF's geometry tree gives the bodies, axes and beam; a mover's pan sense; a broken file.
- **VIS-47** **A hand run**, `tests/manual/visualiser.md` extended, Claude drives:
  - A test MVR laid out as Vectorworks writes one (made for this project) is imported into a new show
    (`--show-dir /tmp/…`). The fixtures are patched and placed, and CMDMXVIZ shows the stage.
  - The show is exported again. CMDMXVIZ opens the export on its own with `--mvr` and CMDMX sending Art-Net, and shows
    the same rig.
  - A mover from a GDTF file pans and tilts about its own axes.
  - A QLC+ profile's generated GDTF imports back into a new show.

  The manual gains *MVR in and out* (CMDMX) and *GDTF bodies* (CMDMXVIZ).

### Out of scope for V4
MVR-xchange and live sync with another program (V6); a 3DS reader; GDTF's physical values (real strobe frequencies,
colour wheels from images: V5); focus, gobos and prisms (V5); writing CMDMX's fixtures into CMDMXVIZ's own stage file
(the export writes them).

### Questions for the owner (V4)
Each with a recommendation.
1. **MVR import lives in CMDMX** (the daemon reads the file, the core parses it), not in CMDMXVIZ. *Recommended:* this
   is what the brief says (section 7). It patches the show, and that is the console's job.
2. **Imported fixtures keep the MVR's uuid** (PAT-53 amends PAT-52). The show's own uuid wins only when the show
   already holds that uuid. *Recommended:* this keeps the plot and the show linked for a second import.
3. **A dry run first**, as with merging a show (SHW-27): a plan with numbers, addresses, clashes, an `offset` and
   fixtures to skip. A clash refuses the whole import (PAT-02). *Recommended.*
4. **The MVR becomes the show's stage file** when the show has none (PAT-53). *Recommended:* one import brings the
   room and the truss along. With a stage already there, the stage stays as it is and the plan says so.
5. **Keep the GDTF file from now on** (LIB-44). A profile imported earlier gets its file when it is imported again.
   *Recommended:* the brief asked for this early, so nothing more is lost.
6. **A small generated GDTF** for a profile without one (LIB-45): its modes, channels and attributes, a body by kind
   and a beam. *Recommended:* other visualisers then open every fixture. A real body needs the maker's GDTF.
7. **glTF only, no 3DS reader.** A 3DS model is drawn as a box of its size. *Recommended:* GDTF 1.2 and MVR 1.6 carry
   glTF, and a 3DS reader is a build of its own, made only if a fixture we use comes in 3DS only.
8. **The core reads fixtures from an MVR; `cmdmx-scene` keeps reading its stage.** *Recommended:* the engine never
   depends on the visualiser. The visualiser uses the core's fixture reader when it runs on its own (VIS-45).

### Builds (V4, proposed)
CMDMX tasks, for the CMDMX session (named here so the owner can start them there first):
- **VZE-07** alone (S): LIB-44 and IPC-76, keep the GDTF file. Start it first, so every import from then on keeps its
  file.
- **VZE-08** alone (M): LIB-45, a GDTF made from a profile.
- **VZE-09** alone (M): PAT-53, MVR import in core and daemon.
- **VZE-10 + VZE-11**, one build (VZE-10 is the one M): SHW-49, the export; then the app's Import and Export with the
  plan sheet, its `ui.md` criteria written first. Needs VZE-07, 08 and 09.

CMDMXVIZ tasks:
- **VZB-16** alone (M): VIS-44 and VIS-45. Needs VZE-09 (the core's MVR fixture reader).
- **VZB-17** alone (M): VIS-46, GDTF bodies, with VIS-57's angles (VIZ-08). Needs VZE-07 and VZB-21.
- **VZB-18** alone (S): VIS-47, the manual and the run. Needs VZB-16, VZB-17 and VZE-11.
