# visualiser — State

_Last updated: 2026-12-11 (VZB-03, VZB-04; FIX-40, FIX-41)_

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

## Next
VIZ-03: the V2 module spec (movement and optics, Art-Net and sACN input, the app's menu item and the bundle). PLN-33's
`tilt` and `roll` in the place (VZE-01) are in the daemon now; V2 reads them.

## Good to know
- Bevy is pinned to `=0.20.1` with `default-features = false`; add a feature only when the window uses it (VIS-01).
- The look constants (`BEAM_GAIN`, `POOL_LUMENS`, `AMBIENT`, the greys) are in `rig.rs`; Bevy counts a spot light's
  lumens as if it shone all ways, so the pools need millions.
- `cargo test` here starts the real daemon for `vis_03_…`: build it first (`cargo build -p cmdmx-daemon` in
  `subprojects/engine`) or set `CMDMX_DAEMON` to its path. CI builds it in the same job.
- A debug build with Bevy is about 6 GB of `target/`; `cargo clean` after a task (the disk is tight).
- To screenshot the window in a driven run, wrap the binary in a run-only `.app` with its own bundle id
  (`tests/manual/visualiser.md`).
