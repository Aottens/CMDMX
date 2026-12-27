# visualiser — State

## Built until 2026-12-27
Closed: what a later build made is under `## Built` in its task (`records/tasks/`, RCD-04).

FIX-123 (2026-12-21, VIS-36 and VIS-92 amended by the owner): a bar with more than one cell throws one pool.
`cmdmx-scene/src/cells.rs`: `Source::Bar`, `Scene::pools` (what `rig.rs` spawns pools for; cones still per `sources`),
`pool_share` (1 for the bar's pool), `bar_ray` (the middle of the first and last cell, their mean aim, the row as lens) and
the cells' light mixed in `light`. `cuts.rs` picks the bar pool's own tubes (it has no cone), with `rig::reach`. With all
102 beams at full the worst camera went from 17.8 to 10.6 ms. Run `tests/manual/runs/2026-12-21-FIX-123.md`.

FIX-114 (2026-12-21, VIS-20): `cmdmx-scene/src/intensity.rs` `shutter` takes `cell`; in a cell a shutter's name may carry
FIX-110's part words (`cmdmx_core::intensity::Name::of` now lets them count for `ok_shutter`, only cells pass `true`) or a
word another channel of the cell without a shutter word carries too (`shared`). FIX-123 in part (VIS-13): `lit.wesl`'s
`hidden` skips a light whose surface faces away before it sums the tubes (the rest: one pool per bar, above). Run
`tests/manual/runs/2026-12-21-FIX-114-123.md`; its harness (no window, frames to an image) is in the session notes only.

DIM-03 (2026-12-17, VIS-16): `cmdmx-scene/src/intensity.rs` `dimmer` reads a Dimmer with a `range` back with `cmdmx_core::intensity::split_level`:
its place in the dimming range, 0 in the dark one, else full with the shutter its partner's slot names. Run `tests/manual/runs/2026-12-17-DIM-03-05.md`.

FIX-121 (2026-12-16, VIS-13): many beams in the picture are drawn together. `cmdmx-viz/src/wide.rs` `plan` counts each frame
how many beams 60 rays of each view meet (`cmdmx-scene/src/wide.rs`); above ten million pixels of beams it hides the lit
cones without a gobo and `draw` sums them at 1/N of the view (N at most 8) with `beam.wesl`'s `WIDE` variant, between the
opaque and the transparent pass. `wide.wesl` keeps the nearest and the farthest depth per block and adds the light back by them.
No shader is compiled by `cargo test`: after a change to a `.wesl` file start the app and read its log. Run
`tests/manual/runs/2026-12-16-FIX-121.md`.

FIX-118 + FIX-119 (2026-12-16): `gobo.rs` reads a slot with the whole word "none" or "empty" as open (VIS-97).
`main.rs` `light_lists` starts Bevy's `GlobalClusterSettings` at 16,384 slices and 524,288 indices a view (about
2.2 MiB): Bevy grows them from a GPU readback frames later, and a snapshot's camera is new each time (VIS-34). A rig that
needs more logs "Resizing the view clustering" again. Run `tests/manual/runs/2026-12-16-FIX-118-120.md`.

DIM-01 (2026-12-16): the rule for a dimmer's name and a range's meaning moved from `cmdmx-scene/src/intensity.rs` to
`cmdmx_core::intensity`; the scene keeps what reads DMX bytes (`dimmer`, `shutter`, `level`). A newly imported profile names its
dimmer "Dimmer", so 73 modes of the QLC+ set decode otherwise: the real dimmer now counts beside colour, never brighter.

CMDMXVIZ V1 (`specs/modules/visualiser.md`) is built: VIS-01..14 met, the hand run in
`tests/manual/runs/2026-12-11-VZB-04.md` (59–61 fps at 60 Hz with *Kerk* and the Demo rig all lit). A Cargo workspace
of its own with `cmdmx-scene` (pure, show-proof lints) and `cmdmx-viz` (the Bevy window); no engine crate. CI:
`.github/workflows/visualiser.yml`, job `visualiser (Rust)`, a required check that passes without a build when nothing
here or in the workflow changed (VIS-02); on ubuntu it installs the X11 and Wayland headers and builds without debug info.

`cmdmx-scene::Scene::apply(text)` takes one daemon message (snapshot, `fixtures`, `output` per IPC-58) into bodies in
number order: unplaced ones in a row behind the deck (VIS-06), cells along the place (VIS-08), bad input a `Fault`
(VIS-04). The beam rules are pure too: `Kind::beam_angle` (VIS-10) and `Deck::landing_z` / `beam_length` (VIS-11).

`cmdmx-viz [--ipc-port n] [--deck WxD] [--deck-height m] [--headless]`: the IPC client runs on its own thread (read only,
no `hello`) and hands the latest scene to the window through a mutex the render loop only `try_lock`s. Files:
`main.rs` (flags, IPC thread, app), `view.rs` (the only place that knows plan and Bevy axes; front view), `rig.rs`
(stage, bodies, lenses, cones, pools, labels, status text; respawned when the structure changes, recoloured otherwise),
`camera.rs` (orbit, pan, zoom, **F**, **P**; pan in window pixels, y down, through the pure `pan_target`). `--headless` prints the scene as before, for the `vis_03_…` tests.

V2 (VIS-15..25) is built but for the app menu (VZE-04, the CMDMX session). The decoder is in `cmdmx-scene/src/head.rs`,
with `cmdmx-core` by path (the engine never depends on the visualiser): `decode(mode, address, line)` gives the head
state and one per cell; `aim` and `orient` turn pan, tilt and the place's `rot`, `tilt`, `roll` into a direction. The
scene keeps one 512-byte frame per line (`Scene::set_line`, the one entry for every source), asks `patch.profile` once
per profile and decodes every body on a line when its frame changes; a decoded body ignores IPC-58's light and
`light_at(t)` flashes it by the clock. `follow` watches every line (`output.watch` `lines: "all"`, IPC-75).

`Scene::load_show(json)` builds the same scene from a show file, and `cmdmx-scene/src/net.rs` (`Network`) takes ArtDmx
(port-address n−1 = line n) and E1.31 (universe n = line n; the higher priority holds for 2.5 s) and names the lines
silent for 5 s. `cmdmx-viz --show <file> --artnet / --sacn` (`cmdmx-viz/src/net.rs`) binds 6454 and 5568 with
SO_REUSEADDR and SO_REUSEPORT, joins each patched line's multicast group and reads the show again when it changes.

The window: `rig.rs` turns the yoke with pan and the head with tilt (`pose`), and sets every cone and pool from the
decoded aim and zoom, cut at the deck or floor by `Deck::throw` (`aim_beams`); a mover's beam starts at its lens
(`view::mover_lens`, the head turns about `PIVOT`). `relight` runs every frame for the strobe clock and writes a
material only when it differs. The run: `tests/manual/runs/2026-12-11-VZB-08.md` (59–62 fps).

V3's stage model (VIS-26..29, VZB-09) is in `cmdmx-scene/src/stage.rs`: `Part` (an `id`, `name`, `at`,
`rot`/`tilt`/`roll`, `colour` and a `Shape`: Room, Deck, Box, Stairs, Screen, LedWall, Truss, Pipe, Mesh) reads and
writes the spec's JSON with defaults left out; `Part::check(model)` refuses bad numbers naming the part, `extent()`
gives its box in its own frame and `triangles()` its geometry (a truss with chords and diagonals; one shorter than
size/12 gets chords only, FIX-50). `Stage` holds the parts, each Mesh's model bytes by `file`, and 100 undo steps
(`add`, `edit`, `remove`, `undo`, `redo`). `to_mvr()` /
`from_mvr(bytes)` write and read MVR 1.6 (layer *CMDMXVIZ stage*, a `SceneObject` and a `.glb` per part, the numbers
as JSON in `<Data provider="CMDMXVIZ"><Part uuid=…>`). `hit(from, dir)` gives where a beam first meets a part with
the surface normal; `end(from, dir)` adds the floor under the lowest room or deck (`deck()`, what V1's rules see) and
`MAX_THROW`. `Stage::v1(deck)` is V1's deck as the one part. A decoder reads Shutter as Strobe (VIS-20).

VZB-10 draws it and keeps its file (VIS-30, 31, 36, FIX-45):
- `cmdmx-scene/src/stagefile.rs` (pure): `Follow::apply(text)` turns the daemon's `show.list` `dir`, the snapshot's
  `show.name` and a `show` delta into `Move::Open(<dir>/<name>.mvr)` or `Move::Rename(…)`; `stage_for_show` and
  `unreadable_name` give the names.
- `cmdmx-viz/src/stagefile.rs` (I/O): `StageFile::open` (a pending change saved to the old file first; no file is
  V1's deck; an unreadable one is V1's deck and a note), `rename`, `changed`/`due` (3 s after the first unsaved
  change), `save` (a dot temp file, then a rename; an unreadable file moved to the first free `(unreadable n)` name).
  `Shared` holds `stage: Arc<Stage>`, the `StageFile` and the note; a saver thread checks every 250 ms. `QuitSave`, a
  resource, writes a change still due from its `Drop` (FIX-54): on ⌘Q winit's `applicationWillTerminate` clears the
  world and exits, so `app.run()` never returns.
- `main.rs`: the IPC client also sends `show.list`; `--stage <file.mvr>` with `--show`. `pull` gives the window's
  scene the stage's deck (`Scene::set_deck`), so the unplaced row stands behind the deepest deck.
- `rig.rs`: each part a flat-shaded mesh from `triangles()`; a Mesh's glTF from the memory asset source `stage://`
  (`Models`), under a path keyed by its bytes (`model_path`, FIX-51: Bevy keeps what it
  loaded under a path); the floor 5 mm under the lowest room or deck; F's front view follows `stage.deck()`. A beam is a
  frustum of its own (`beam_edges`), as wide as the lens (`Kind::lens`, `Body::cell_lens`) and ending on
  `Stage::end` with its far ring on that surface; its mesh is rewritten only when the beam changed (`BeamShape`). The
  pool's spot light sits at the lens, its cone as wide as the pool where the beam ends (`pool_half_angle`, FIX-55). The sanity run: 61–64 fps with the Demo rig on Art-Net, all channels
  sweeping, and a stage of every kind plus a glTF model.

VZB-11 is the scene server (VIS-32..34), `cmdmx-viz/src/server.rs`:
- `listen(port)` binds 127.0.0.1 only (`--scene-port`, 7321); a port in use leaves the window without it and
  `server_note` says so in the status line. `serve` runs one thread per client (`catch_unwind`), refusing an `Origin`.
- A client gets the `scene` on connecting; then, every 50 ms and after each command, it compares the parts it last sent
  with `Shared.stage` (only when `generation` moved) and sends `part` / `part_removed`, so a change from anywhere (another
  client, ⌘Z, a show switch) reaches it, before the command's answer.
- `scene.edit` merges the given keys onto the part's JSON (`Stage::edit` replaces the whole part). A Mesh's `file` is a
  path on this Mac, read on add and edit; a failed read falls back to the model the stage holds.
- The guard: `Shared.allowed` from the daemon's `assistant` state (`assistant_allowed`, IPC source: `inside`), dropped
  to false on a drop; on its own **A** toggles it. Only a client that said `hello {client: "assistant"}` is guarded.
- `scene.snapshot`: the server thread puts a request in `Shared.snaps` and waits 4 s; the window's `snapshot` system
  renders it with a camera of its own (`SnapCam`, `rig_camera`) to a 1280 × 720 image, five frames on, captures it
  with `Screenshot::image` and encodes a PNG (`image`). `camera.view` goes through `Shared.view` to `PendingView`;
  `Orbit::of(View)` gives front (= home, the start view), top and side.
- ⌘Z / ⇧⌘Z: `server::step`, unguarded (the operator's). The banner shows while `allowed`, inside CMDMX too.

The run: `tests/manual/runs/2026-12-11-VZB-12.md` (*Kerk*'s stage built through `cmdmx-mcp`, 58–63 fps).

VZB-13 is pre-vis by hand, part 1 (VIS-30, 37..39, 42):
- `cmdmx-scene/src/edit.rs` (pure): `pick` (the nearest body by its turned `Body::extent` box, or part by
  `Stage::pick`: a surface, a Mesh by its glTF `POSITION` bounds, node transforms ignored), `Selection` (click,
  ⌘-click, clear), `Drag` (`to` snaps the grabbed item to the grid, `release` gives `Moves`: fixture places, hung by
  `hang` unless ⌃, and the moved parts), `drag_point` (the pointer on the level plane, or the upright one for ⌥),
  `place_each` (one `patch.place_each`). `Scene::grid()` is the daemon's `plan_settings.plan_grid`, else 0.1;
  `Scene::preview` draws a move; `Scene::set_stage` puts the unplaced row 1 m in front of a Room's back wall.
  `Stage::edit_each` is many parts in one undo step, all or nothing.
- `cmdmx-viz`: `scene.edit_each` on the scene server (guarded like the others); `server::edit_each` is the window's,
  unguarded. `place.rs` sends a fixture move on a short-lived IPC connection of its own and waits for the `fixtures`
  delta or the daemon's `warning` (the daemon sends no `ok`); on its own it refuses with "Fixtures are placed in CMDMX".
  `edit.rs` is the window side: press, click, drag, Esc, the gizmo outline, the live preview on the window's copy and
  the edit note in the status line.

VZB-14 is part 2 (VIS-40, 41):
- `cmdmx-scene/src/panel.rs` (pure): `panel(scene, stage, items)` gives the title and rows ("101 Par L", "2 fixtures",
  "1 fixture, 1 part"; `NOT_SHARED` "—" where they differ; a mix shows the place only); `typed(…)` turns a field and
  its text into one `patch.place` JSON for the selected fixtures and the edited parts, or a reason ("not a number",
  "#rrggbb", "a Deck has no length"); `ADDABLE` and `new_part(label, id, at)` give each button's default (a footprint
  centred on `at`, a Truss or Pipe at z 4); `landing(stage, from, dir)` is where the middle of the view meets a deck
  top (normal z > 0.7) or the floor. `Body.name` comes from the daemon's `name` and from a show file (`load_show`).
- `Stage::remove_each(ids)`: one undo step, all or nothing; `scene.remove_each` on the scene server, guarded like the
  others; `server::add` and `server::remove_each` are the window's, unguarded.
- `cmdmx-viz/src/ui.rs`: the button row (top left), the 260 px panel (right, rebuilt when its data changes), `Over`
  (a press that starts on the UI never reaches the 3D view) and `Typing` (a field being typed keeps A, ⌘Z, Esc, F, P
  and ⌫ from the window); **Import model…** runs `osascript choose file` on a thread of its own (`catch_unwind`).
  `edit::send_place` sends a typed fixture field as one `patch.place`. The fps label moved to the bottom left.

The run: `tests/manual/runs/2026-12-12-VZB-15.md` (all nine steps; 57–66 fps while dragging).

VZB-19 is V3c, the handle (VIS-48..51):
- `cmdmx-scene/src/handle.rs` (pure): `handle(scene, stage, items, fixtures)` gives the centre of the selection's
  turned box and the rings' axes, which follow the first item (PLN-33's order); none on its own for fixtures alone.
  `grab` hits arrows as segments and rings on their plane (`RING`, `REACH` of the handle's size; a ring seen on its
  edge, under `EDGE`, is no grip, FIX-64); `target` lets a grip win over `pick`. `Turning` follows the pointer's angle
  on the ring (`ring_angle`), snaps one item to a multiple of the step or turns many by one, wraps (`wrap`: rot
  0…<360, tilt and roll −180…180) and gives `Moves` with `turns`; `turn_each` is the one `patch.place_each`.
  `move_label` / `turn_label` are the readout. `Drag::along` moves on one axis (never hangs); a height snaps to
  `HEIGHT_STEP` (0.05 m), also for an ⌥-drag. `Scene::preview_turns` draws a turn live.
- `cmdmx-viz/src/edit.rs`: the handle sized to 0.15 of the camera's distance, drawn with gizmos on top, the hovered or
  held grip lit; a press on a grip follows after `CLICK` px; the release sends `scene.edit_each`, `patch.place_each`
  and the turns. `Readout` is the label by the pointer ("tilt 45°"). `ui.rs`: the
  panel's *turn step* row (`Click::Step`), 45 by default, not saved.

The run: `tests/manual/runs/2026-12-12-VZB-20.md` (all seven steps; 57–58 fps turning the back truss).

VZB-21 is V3d, beam falloff (VIS-53..56):
- `cmdmx-scene/src/lib.rs` (pure): `Kind::softness` and `field_angle`, `cut_off` (1.2 × the field, below 170°),
  `falloff` (a monotone cubic through 1, 0.5, 0.1 and 0 at the axis, beam, field and cut-off), `length_fade`,
  `pool_angles` (outer at the cut-off; inner from Bevy 0.20's a² spot falloff for a half at the beam angle, 0 when
  the beam is too soft for that) and `pool_power` (a 25° beam's solid angle over its own). Constants in one block.
  Since FIX-98 `pool_reach` gives the light's range and power, so a slanted pool is lit to its far side.
- `cmdmx-viz/src/rig.rs`: a cone is `SHELLS` (6) nested frustums of `SEGMENTS` (8) rings × `SIDES` (24), all from the
  lens ring, each widening at its own angle up to the cut-off; vertex colours carry each shell's share of the falloff
  times the length fade (they sum to 1 at the lens, so the axis is as bright as before). The pool's `PoolPower`
  component carries `pool_power` from `aim_beams` to `relight`.

The run: `tests/manual/runs/2026-12-12-VZB-22.md` (all five steps; 56–61 fps with *Kerk* all lit, main's build the
same 57–61).

VZB-17 is V4's GDTF bodies (VIS-46, VIS-57):
- `cmdmx-scene/src/gdtf.rs` (pure, the `gdtf` crate cmdmx-core uses): `read(bytes, mode)` gives a `Fixture3d`: the
  mode's root geometry as `Part`s in tree order (matrix row-major, metres, read through the crate's serde form), a
  `Model::Gltf` when the archive holds `models/gltf/<file>.glb`, else `Model::Box` of Length × Width × Height; `pan` and
  `tilt` are the parts the Pan and Tilt channels name; `beam` the first `Beam` (angle, field, radius, `BeamType`).
  `pose(pan, tilt)` turns the pan part about its own +z and the tilt part about its own +x (right-handed); `aim` gives
  the beam's start and direction in the plan. `Beam::softness` is field over beam, else the beam type's (`SOFT_*` in
  lib.rs), else the kind's. GDTF's frame is the fixture's own frame of `orient` (beam −z), unconverted.
- `Scene`: `queries()` asks `library.gdtf` (IPC-76) per profile; each answer drops what was read before;
  `gdtf_wanted()` hands each path out once, `set_gdtf` takes the bytes or the read error, `fixture3d(id)` is the body's
  parse for its mode, `notes()` one line per unreadable file. `decode_at` lets a GDTF beam's angle be the rest angle.
- `cmdmx-viz`: `follow` reads the files (100 MB at most); `rig.rs` draws each part as a `GdtfPart` at `view::part(pose)`
  (C·M·C⁻¹), a glTF through `stage://` as the stage's Meshes, the lens disc on the beam part; `beam_of` uses `aim`.

A short look (the full run is VZB-18's): a test GDTF mover with a glTF head, imported into a daemon on a temp folder
(outputs off), drew its base and yoke as boxes and its head from the glTF; at pan 90°, tilt 90° its beam left the
turned head level to the audience's left; `docs/screenshots/visualiser-gdtf-bodies.png`. The look found the cones and
pools missing for GDTF bodies (fixed before the PR). *Kerk* all lit on its own: 60, 59, 61, 61 fps.

VZB-23 is V3e, the house light (VIS-59..61):
- `cmdmx-scene/src/stage.rs` (pure): `HOUSE_FULL` (3000 cd/m² at 100 %), `HOUSE_START` (30), `HOUSE_STEP` (10),
  `house_brightness`, `house_step`, `house_key` (`[`/`]`, nothing while typing). `Stage::house()` and `set_house`
  (clamped, rounded to a step); a view setting, so no undo step. The stage file keeps it as the `house` attribute of
  `<Data provider="CMDMXVIZ" ver="1">`; missing or not a number → 30. Tests: `cmdmx-scene/tests/house.rs`.
- `cmdmx-viz`: `server::house` steps it like any window change (no guard, the save follows); `ui.rs` adds `-`,
  "House 30 %" (`HouseLabel`) and `+` at the end of the part-button row (`Click::House`); `operator` in `main.rs`
  takes `[` and `]`; `house_light` sets `GlobalAmbientLight` when `Current` changes. `rig.rs`'s `AMBIENT` is gone.

The run: `tests/manual/runs/2026-12-13-VZB-24.md` (all four steps; 60–63 fps with *Kerk* all lit at 30 %).


V3h's first build, VZB-31 + VZB-34 (VIS-76..78, 81, 82):
- The haze level from branch `claude/vzb-31-32-haze`: `Stage::haze`, `haze_gain`, `haze_density`, `haze_colour`,
  `haze_step`, `haze_key` in `cmdmx-scene/src/stage.rs` (constants `HAZE_START`, `HAZE_WALL`, `HAZE_SHADE`); the −/+
  buttons and ⇧[ ⇧] in the window; `DistanceFog` on `rig_camera`, set by `haze_fog`. The cones take no fog
  (`fog_enabled: false`): fog mixed into each additive shell summed to grey.
- HDR, `Bloom` and `TONEMAP` (TonyMcMapface) on `rig_camera`, so the snapshot gets the same look. A lit lens paints
  `lens_glow(i, facing)` (`cmdmx-scene/src/lib.rs`, with `LENS_GLOW`, `LENS_SIDE`, `BLOOM`) times its linear colour;
  `facing` is the beam's direction against the way to the window's camera. The bevy features add `bevy_post_process`,
  `tonemapping_luts` and `zstd_rust` (the LUTs are KTX2/zstd).
- The look: `tests/manual/runs/2026-12-14-VZB-34.md`.

V3h's second build, VZB-33 + VZB-32 (VIS-80, 83..85):
- The shells and `BEAM_GAIN` are gone. `cmdmx-viz/src/beam.rs` holds `BeamMaterial` (a `Material` with
  `AlphaMode::Add`, front faces culled, depth test off, the depth prepass read under `DEPTH_PREPASS`) and its uniform,
  and `mesh()`, a capped frustum to the cut-off. `beam.wesl` finds the ray's stretch in the cone (`cone_span`), clipped
  at the opaque depth, and sums falloff × fade × phase × scattering. Every function there has a Rust twin in
  `cmdmx-scene/src/scatter.rs` (`cone_span`, `phase`, `beam_fade`, `scattering`, `march_steps`, `Quality`) and the
  constants live only there (`SCATTER`, `SCATTER_G`, `REF_LENS`, `UNEVEN`, `MARCH_STEPS`, `MARCH_SIZE`).
- *Full* marches 4 jittered steps for beams larger than `MARCH_SIZE` on screen, and the views use FXAA, not 4× MSAA
  (FIX-87, DECISIONS 2026-12-14): MSAA cost each view a full-size target and depth copy. `Stage::quality` is kept
  in the stage file (`quality=`), **B** switches it, the **P** text shows it.
- `scripts/viz-bench.py` makes and drives the 200-beam bench rig. The run: `tests/manual/runs/2026-12-14-VZB-32.md`;
  the owner found the beams convincing, with FIX-85 (warm washes merge into one haze) and FIX-86 (deep blue too dark)
  left for V3j.

V3f's first build, VZB-25 + VZB-26 (VIS-63..66):
- `cmdmx-scene/src/window.rs` (pure): `SIDEBAR` (one list: icon, name, key, action, group; `Entry` is exported as
  `SidebarEntry`), `TOOLTIP_DELAY`, `numbers_key`, `label` and `caption_at` (VIS-65), and `inspector(scene, stage,
  items, source)`, which arranges `panel()`'s typed rows into sections and adds the read-only ones (VIS-64).
  `typed` takes `pitch` as PLN-27's `cell_pitch`. `Stage::numbers` is kept as `numbers="1"` (written only when on).
- `cmdmx-viz/src/ui.rs`: the 48 px sidebar (icons from `fonts/Lucide.ttf`, a 23-glyph subset of Lucide 1.91.0, ISC;
  the layout icons for VZB-27 are already in it), the tooltip, and the 300 px inspector, worked out at most every
  0.1 s. `rig.rs` gives every body a `Label` whose text `labels` sets each frame, and spawns the `Caption`.
- The run's fixes: the row's labels stand in three tiers (`label_lift`), *Live*'s intensity is the light that comes
  out (i × the brightest of r, g, b, for virtual dimmers), the turn step sits under *Place* and cells are chips that
  wrap. The run: `tests/manual/runs/2026-12-14-VZB-26.md` (FIX-87: *Full* at 30 fps with *Kerk* all lit, main too;
  FIX-88: the inspector's small points). `[ ] { }`, ⌘-click and the Finder dialog need the window in front.
- FIX-88 + FIX-90 (`tests/manual/runs/2026-12-14-FIX-88-90.md`): `window.rs` gives `fit` (a value cut with "…" to
  `LINE_CHARS`, 30, measured) and `scroll`; Cells, Pan and Tilt are "—" where the fixture has none. `ui.rs` scrolls the
  inspector (`InspectorScroll` keeps the offset across its rebuilds, `ui::scroll`; the wheel over the UI moves no view)
  and draws it at `GlobalZIndex(5)`; the stage's unplaced list still wraps. `rig.rs` `labels` shows a label or the
  caption only when `Rect::holds` its whole box in the current view.

V3f's cells, VZB-29 + VZB-30 (VIS-72..75):
- `cmdmx-scene/src/cells.rs` (pure): `Kind::layout()` (line, rings, grid), `lay_cells`, and on `Scene` `sources`
  (one beam per cell, or one for the rings), `cell_lenses` (each cell's part of the lens), `ray` (where a beam starts,
  its direction, angles and lens, a mover's turned with the head) and `light` (rings mixed by their share, `mix`).
- `gdtf.rs` keeps every `Beam` (`beams`, `beam()` the first), follows `GeometryReference`s to their target and gives
  `axes_part`; when the beams match the cells, cell k shines from the k-th (VIS-74). `PIVOT` and `mover_lens` moved
  to `head.rs`. `rig.rs` spawns one cone and pool per source and the lens parts (a ring is an `Annulus` extrusion).
- The run: `tests/manual/runs/2026-12-14-VZB-30.md`. PLN-19 makes every fixture with cells and no pan and tilt a bar,
  so it draws in a line; VIS-72 amended to that (FIX-89, owner): a grid or rings come from GDTF beams. Cells cost no visible frame rate.

V3f's split views, VZB-27 + VZB-28 (VIS-67..71):
- `cmdmx-scene/src/views.rs` (pure): `ViewType` (six, `look()` the axis and up, `grid`, `frame`), `ViewLayout` (one,
  two, four and their defaults) and `Views` (layout, types, current, solo: `rects` with a 1 px line, `at`, `click`,
  `double_click`, `set_layout` keeps the current view first, `restore`). `edit.rs`: `Drag::on` and `plane_point`
  move in an orthographic view's plane. `Stage::views` / `set_views` keep `layout=` and `views=` (no undo step).
- `cmdmx-viz/src/split.rs`: four `ViewCam`s, each a `Viewport`; the input view is frozen while a button is held;
  `Ortho` pans and zooms toward the pointer; headings, menus and grids per view. Bevy's viewport conversions take
  window coordinates (offset included). All cameras share one HDR texture: only the first visible view clears, the UI
  camera is HDR with no tonemapping, and a LineList grid cannot take a depth bias (wgpu), so it sits 1 cm forward.
  `beam.wesl` marches along the view direction in an orthographic view; `haze_fog` is off there.
- The run: `tests/manual/runs/2026-12-14-VZB-28.md`. FIX-87's run (`2026-12-14-FIX-87.md`): with *Kerk* all lit
  four views hold 32–58 fps at *Full*, one view 58–61; the Metal HUD (`MTL_HUD_ENABLED=1`) gives the GPU time.

V4's MVR side, VZB-16 + VZB-18 (VIS-44, 45, 47):
- `Stage::from_mvr` also reads other programs' `SceneObject`, `Truss`, `Support`, `VideoScreen` and `Projector`
  (nested too, never under a `Fixture`) as Mesh parts at `cmdmx_core::mvr::place` of their own Matrix, the first
  Geometry3D's glTF or glb as the model; a 3DS, a missing file or one `add` refuses counts in `skipped()`. A group's
  Matrix is not composed (DECISIONS 2026-12-14). Saved, they become CMDMXVIZ's own parts.
- `Scene::load_mvr(bytes)` is `Engine::import_mvr` on an empty engine (a dry run first; a clash is skipped and named),
  then `load_show` and the MVR's GDTF files through `set_gdtf`. `cmdmx-viz --mvr <file> --artnet / --sacn`: `follow`
  reads it again when it changes and sends `Event::Stage`, which opens the file read only (`StageFile::open_read_only`:
  shown, never written). The status line names skipped fixtures and stage objects.
- The run: `tests/manual/runs/2026-12-14-VZB-18.md` (`tests/fixtures/mvr/make-viz-plot.py`'s MVR in and out).

V3i's tools and placing, VZB-35 + VZB-36 (VIS-86..91):
- `cmdmx-scene/src/tools.rs` (pure): `Tool` (Select, Orbit, Pan, Zoom, Place), `Tool::nav` (what a drag does; Select
  and Orbit pan in an orthographic view), `pointer`, `tool_key`, `drag_zoom`, and `Tools` (the pick, Space lending
  Pan, Add's list, `placed(more)`). `spot(stage, from, dir, view, grid)` gives where a part's base centre lands: the
  highest up-facing deck, box or stairs under it or the floor, snapped to the plan grid (none with ⌘), `ok` within
  PLN-01's ±500 m; `place` is `new_part` only when ok, `drop_line` a truss's or pipe's line down, `hint` the line.
  `window.rs`: `SIDEBAR` holds the tools and **Add**; `ADD_LIST` the parts and *Import model…*. `Stage::hits`.
- `cmdmx-viz/src/tools.rs`: the keys, `aim` (the spot under the pointer in the view it is over), `commit` (a click or
  Return; one `server::add`), the ghost (unlit, red when not ok; a model as its bounds), the drop line, the pointer's
  look and the hint bar. `ui.rs` draws the list (no tooltip while it is open); `edit.rs` presses only in Select.
- The run: `tests/manual/runs/2026-12-15-VZB-35-36.md`, in the background: Space, ⇧, ⌘, the right-click, ⌘Z and
  *Import model…* (Finder's dialog) stay for a run at the keyboard.
- FIX-92 + FIX-91 (`tests/manual/runs/2026-12-15-FIX-92-91.md`): `model_at(spot, bounds)` puts the middle of an imported
  model's base on the spot, for the part and its ghost; `mesh_bounds` walks Scene(0)'s nodes, so picking follows them too.
  `numbers_shown(row, numbers)` in `window.rs` keeps the nearest number of those that overlap on screen (`DIGITS` of a
  line's height, `NUMBER_GAP` sideways); what the row shows and the caption hide a number under them.
- FIX-93 + FIX-94 (`tests/manual/runs/2026-12-15-FIX-93-94.md`): `row_top` keeps the row's tiers apart on screen and
  `row_shown` gives each of its labels its name, its number or nothing, in the row's order (`window.rs`); an unplaced
  fixture has two `Label`s in `rig.rs`, the second with the number alone. In a test that starts children, take ports and
  start children under one lock (`SPAWN` in `tests/vis_03_client.rs`): on macOS a child inherits an open listener.

V3j's beams, VZB-37 + VZB-38 + VZB-39 (VIS-92..96):
- `Light::beam` is the light of lens, beam and pool: CMDMX's `rgb` is linear already, so no curve goes over it
  (DECISIONS 2026-12-15); `WARM_WHITE` is linear too, and `window.rs`'s `on_screen` makes the swatch and hex.
- `beam_fade` is `(REF_LENS / width)²` × extinction, so every fixture sends out the same light; `Scene::share` splits it
  over a fixture's cell beams, in beam and pool. `lift(colour)` brightens saturated colours in beam and pool, not the
  lens. `SCATTER` is 7.5: a white mover at haze 50 % is about as bright as before.
- Uneven haze, *Full* only: `haze_noise` makes a tiling 64³ noise at start (12 m, patches of about 1.5 m), `beam.wesl`
  takes one sample per march step; `unevenness` fades it in with the beam's size; `HAZE_DRIFT` is whole tiles per hour,
  so Bevy's wrapped clock never jumps. `UNEVEN` 0 turns it off.
- The run: `tests/manual/runs/2026-12-15-VZB-37-39.md`; the owner is content with washes, blue and uneven haze.

V3k's gobos, VZB-40 + VZB-41 + VZB-42 (VIS-97..102):
- `cmdmx-scene/src/gobo.rs`: `slot_does(name, picture)` reads a slot's name by the word lists at the top (a word is one
  edit); `read` gives the one gobo in the light (the turning wheel's, else the first's) with its shake, turn, run and
  index; `Gobo::angle(t)`. A wheel is any group G attribute with *gobo* in its name that is no turner (`turner`).
- Pictures: `Scene::gobo(body, t)` says which, from the GDTF file's wheel, else the QLC+ set, else `stand_in`.
  `cmdmx-viz/src/pictures.rs` reads the QLC+ SVGs on the source's thread, only when `Scene::art_is_new`; `picture.rs`
  makes a PNG or SVG (`resvg`) a 256² grey picture with its mips. LIB-46 gives a fresh import its `picture`; the set is
  the engine's `vendor/qlcplus/gobos/` or `CMDMX.app/Contents/Resources/qlcplus/gobos/`, or `--qlcplus-dir`'s.
- Beam: `gobo_light` is `beam.wesl`'s twin: the ray inside the cone in four pieces (*Full*), two (*Fast*) or one (far),
  each one anisotropic `textureSampleGrad`, so no jitter and no grain. A beam without a gobo takes the old path.
- Pool: Bevy's `SpotLightTexture`, the light turned by the gobo's angle; `pool_reach` (VIS-56) carries it over a slanted pool.
- Limits: an angle is speed × time, so a change of speed jumps; the read pictures are never dropped; a Mac whose GPU
  lacks tier 2 argument buffers takes eight light textures.
- The run: `tests/manual/runs/2026-12-15-VZB-40-42.md`. A window's frame rate says little on macOS (60 or 30, less when
  covered): compare builds by drawing off the screen and waiting for the GPU.

V3l's truss shadows, VZB-43 + VZB-44 + VZB-45 (VIS-103..108):
- `cmdmx-scene/src/shadow.rs`: `Part::tubes` gives the bars of a Truss or Pipe, `Shadow` a bar seen from a lens (two
  planes and a length), `Shadow::shade` how much of the lens it hides at a point. `Tubes::meeting` finds the bars in a
  beam, `pick` the strongest with their fade: `AIR_FULL` 4 (eight cost 2 ms more in four views), `AIR_FAST` 4,
  `FLOOR_TUBES` 64.
- The shade of a bar goes to 0 from 1.25 times its radius off the lens middle to the bar itself, so a head that turns
  past its own truss does not blink (VIS-104).
- Air: `cut_air` is `beam.wesl`'s twin: per bar the dark stretch of the view ray by five half lines, its mean by four
  Gauss points, spread over the ray's quarters. Stage: `lit.wesl`, `StandardMaterial` less the light the bars hide, on
  the room floor and every part `rig.rs` draws itself; bodies and models keep `StandardMaterial`.
- `cmdmx-viz/src/cuts.rs` writes one buffer of a fixed size. A beam finds its rows by `cut.x`, its light by
  `SpotLight.shadow_depth_bias`, which Bevy reads only with shadow maps; turn those on and this needs another place.
- `lit.wesl` copies a part of Bevy 0.20's lighting (the cluster loop): look at it again when Bevy goes up.
- The run: `tests/manual/runs/2026-12-16-VZB-43-45.md`.

## Next
CMDMXVIZ ships in the service candidate as a preview (DECISIONS 2026-12-13); the site's landing page has a CMDMXVIZ
block (WEB-38); IDEA-78's showcase show will give it a better screenshot. V4 and V3i to V3l are built. Next: FIX-110.
FIX-66 waits on the owner (VIS-56).

## Good to know
- The window's text is Atkinson Hyperlegible Bold (`cmdmx-viz/fonts/`, SIL OFL 1.1), put at Bevy's default font id in
  `main.rs`: Bevy's own default is a subset without "—", "…", "·" and "°" (FIX-60).
- A place is the point a lamp hangs from: a placed kind body hangs below it and its lens lies its height below along
  the rest beam (`Body::extent`, `Body::lens_at`); GDTF bodies hang as their file says; the unplaced row stands on the
  floor on its lenses (FIX-61). A lamp placed in the Plan at z 0 therefore hangs inside the deck until it gets a height.
- Every beam starts at its lens as drawn: `Scene::lens_of` lowers it for a kind body only (FIX-68).
- **Import model…**'s dialog is shown by Finder, which is hidden afterwards so the keyboard is back in the window
  (FIX-62: osascript's own dialog never gets the keyboard). The first import may make macOS ask whether CMDMX (or the
  terminal that started CMDMXVIZ) may control Finder.
- Bevy is pinned to `=0.20.1` with `default-features = false`; add a feature only when the window uses it (VIS-01).
  `bevy_gltf` needs `reflect_auto_register`, or its world spawner panics on the first model.
- The look constants (`POOL_LUMENS`, the greys) are in `rig.rs`, the beam's in `cmdmx-scene/src/scatter.rs`, the house light's in `cmdmx-scene`; Bevy counts a spot light's
  lumens as if it shone all ways, so the pools need millions.
- `visualiser (Rust)` also builds when `cmdmx-core`, `cmdmx-protocols` or `cmdmx-daemon` change (VIS-15).
- Decoder choices the spec leaves open: a colour wheel's slot without a colour (Open) is warm white; a colour wheel is
  known by its name (`is_colour_wheel` in `cmdmx-core`, which the Plan's kind uses too, FIX-97, FIX-102), and of two (25 QLC+ fixtures) only
  the first with coloured slots counts; a dimmer and a shutter are known by name (`intensity.rs`, FIX-101): the exact
  "Dimmer", "Strobe" and "Shutter" first, then a name made only of known words, then any other HTP channel as a
  dimmer, then an exact shutter with a range that dims (FIX-107); every shutter's ranges are read by one function,
  `range` (FIX-106), and a GDTF strobe range named by a number only gets its function's name first, from the kept file
  (`put_strobes`, FIX-113: the show's profile does not change); the colour is RGB or CMY, else hue and saturation (`hue_saturation` in core, which IPC-58 uses
  too, FIX-108), else a wheel; a part's dimmer ("Background Dimmer") is not the fixture's, a fog channel no dimmer, but
  inside a cell a level may name its part ("Group A Value", FIX-110; its shutter not yet, FIX-114); a cell's
  intensity is its own Dimmer (else 1) times the fixture's real Dimmer (else 1), as IPC-58 gives it; a cell takes
  Pan, Tilt, Zoom and Strobe from the fixture unless it has its own.
- `cargo test` here starts the real daemon for `vis_03_…`, `vis_15_…` and `vis_16_…`: build it first (`cargo build -p cmdmx-daemon` in
  `subprojects/engine`) or set `CMDMX_DAEMON` to its path. CI builds it in the same job.
- A debug build with Bevy is about 6 GB of `target/`; `cargo clean` after a task (the disk is tight).
- Stage choices the spec leaves open: a Screen is 0.02 m deep and an LedWall 0.1 m, both behind their front face;
  Stairs rise from the front edge to the back; a Truss and a Pipe stop no light (VIS-103); a click still finds them by
  their envelope; a Room is met only from the inside. Every number must be finite and a Mesh's scale above 0,
  since JSON cannot hold an infinity. A `.gltf` is copied in alone, so one with external buffers will not open.
- Choices of VZB-10: a bar cell's lens is the distance between its cells (one cell: 0.04 m); the pool's light sits at
  the lens, so nothing behind it is lit (FIX-55; angle 0.5–170°); `Stage::deck()` takes Rooms and Decks only, 0 without; V1's deck
  part has a fixed uuid; a failed save is tried again every 250 ms and logged once.
- VZB-13's choices: a hung fixture's place is under the bar (axis minus half its size, straight down; on a tilted bar
  it follows the slope, run of VZB-15); a ⌥-drag
  released near a bar hangs too (⌃ keeps it free); a drag that snaps back to its start sends nothing; a free (⌘)
  drag respawns the rig each frame it moves.
- Keys (⌘Z, **A**, **P**) without a modifier reached the window in the background in VZB-22's run (computer use's
  `app_key`); ⌘Z may still need it in front. `[` and `]` do not: `app_key` refuses them, so they need full-screen
  control (VZB-24's run).
- The scene server's `camera.view` and `scene.snapshot` give the run's views and pictures without touching the window.
  A ⌘ or ⌥ sent with a click does not reach it at all (winit reads modifiers from key events): those steps are the
  owner's.
- VZB-17's choices: a GDTF glTF is drawn as it is (y up, as the stage's glb), not scaled to the model's size; a
  `GeometryReference` draws the referenced model without its children; a body with cells, or a file without a Beam,
  keeps the kind's lenses and beams; with `--show` every body stays the kind's (the file comes from the MVR, VZB-16).
- To screenshot the window in a driven run, wrap the binary in a run-only `.app` with its own bundle id
  (`tests/manual/visualiser.md`).
