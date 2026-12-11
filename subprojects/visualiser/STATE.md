# visualiser — State

_Last updated: 2026-12-11 (VZB-01, VZB-02)_

## Current step
CMDMXVIZ V1 (`specs/modules/visualiser.md`), headless so far. A Cargo workspace of its own with `cmdmx-scene` (pure,
show-proof lints) and `cmdmx-viz` (the binary); no engine crate, no Bevy yet. CI: `.github/workflows/visualiser.yml`,
job `visualiser (Rust)`, passes without a build when nothing here or in the workflow changed (VIS-02).

`cmdmx-scene::Scene::apply(text)` takes one daemon message: `snapshot` replaces the scene, `fixtures` (the whole patch
list) rebuilds the bodies keeping each id's light, `output` (IPC-58) sets lights per fixture or cell (`"201.3"`, cell
3). Bodies in number order; unplaced ones in a row behind the deck (VIS-06); cells along the place as
cmdmx-core's `Place::cell_xy` (VIS-08). Bad input is a `Fault` (`Unreadable`, `WrongType`, `UnknownId`) and changes
nothing it cannot read (VIS-04).

`cmdmx-viz [--ipc-port n] [--deck WxD] [--deck-height m]` reads only (no `hello`, no commands) and prints one line per
event: `CMDMX is not running` (once per outage, retry each second), `scene <json>` on a change, `disconnected` on a
drop. Faults go to stderr once per kind.

## Next
VZB-03: the Bevy window (VIS-10..13) replaces the printing; Bevy pinned to one exact version (VIS-01).

## Good to know
- `cargo test` here starts the real daemon for `vis_03_…`: build it first (`cargo build -p cmdmx-daemon` in
  `subprojects/engine`) or set `CMDMX_DAEMON` to its path. CI builds it in the same job.
- Test data `cmdmx-scene/tests/data/demo-snapshot-placed.json` is the Demo show's snapshot with 101..104 and 201 placed
  and 306 parked.
