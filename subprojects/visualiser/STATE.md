# visualiser — State

_Last updated: 2026-12-11 (VZB-05)_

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

V2's decoder (VIS-15..20) is in `cmdmx-scene/src/head.rs`, with `cmdmx-core` by path (the engine never depends on
the visualiser): `decode(mode, address, line)` gives the head state (intensity, colour, pan, tilt, zoom angle, shutter)
and one per cell; `aim` and `orient` turn pan, tilt and the place's `rot`, `tilt`, `roll` into a direction in plan
axes. The scene keeps each body's profile, mode, line and address, asks `patch.profile` once per profile (again after a
profile or mode change; `Scene::queries`, sent by `follow`) and `Scene::decode(id, line)` decodes a body. The window
still draws V1's light from IPC-58: drawing the decoded state waits for the DMX of every line (VZB-06, IPC-75).

## Next
VZB-06 after the CMDMX session's VZE-03 (IPC-75): watch every line, decode each body and draw turned heads, aimed and
zoomed beams and flashes (VIS-21, 23).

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
