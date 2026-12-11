# visualiser — State

_Last updated: 2026-12-11 (VZB-06..08)_

## Current step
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

## Next
VZE-04 in the CMDMX session: CMDMXVIZ in the app bundle and its Window menu. FIX-45 (a slanted cone's base below the
deck) for a fix block; whether VIS-20 also reads an attribute named Shutter waits on the owner.

## Good to know
- Bevy is pinned to `=0.20.1` with `default-features = false`; add a feature only when the window uses it (VIS-01).
- The look constants (`BEAM_GAIN`, `POOL_LUMENS`, `AMBIENT`, the greys) are in `rig.rs`; Bevy counts a spot light's
  lumens as if it shone all ways, so the pools need millions.
- `visualiser (Rust)` also builds when `cmdmx-core`, `cmdmx-protocols` or `cmdmx-daemon` change (VIS-15).
- Decoder choices the spec leaves open: a colour wheel's slot without a colour (Open) is warm white; a cell's
  intensity is its own Dimmer (else 1) times the fixture's real Dimmer (else 1), as IPC-58 gives it; a cell takes
  Pan, Tilt, Zoom and Strobe from the fixture unless it has its own.
- `cargo test` here starts the real daemon for `vis_03_…`, `vis_15_…` and `vis_16_…`: build it first (`cargo build -p cmdmx-daemon` in
  `subprojects/engine`) or set `CMDMX_DAEMON` to its path. CI builds it in the same job.
- A debug build with Bevy is about 6 GB of `target/`; `cargo clean` after a task (the disk is tight).
- To screenshot the window in a driven run, wrap the binary in a run-only `.app` with its own bundle id
  (`tests/manual/visualiser.md`).
