<h1><picture>
<source media="(prefers-color-scheme: dark)" srcset="subprojects/website/brand/lockup-dark.svg">
<img src="subprojects/website/brand/lockup.svg" alt="CMDMX by Colourmotion" width="360">
</picture></h1>

An open-source lighting console for the Mac that works the way Avolites Titan operators expect: program groups,
palettes and cues once, then run them as a cue list, as busking pages on a MIDI controller, or both.

**[Download the latest DMG](https://github.com/Aottens/CMDMX/releases/latest)** (macOS 14+, Apple Silicon and Intel) ·
[Website](https://aottens.github.io/CMDMX/) · [Manual](https://aottens.github.io/CMDMX/manual/)

![CMDMXVIZ: a test show of 62 fixtures in 3D, magenta and light blue spots in haze over a stage with three trusses](docs/screenshots/visualiser-show-colour-run.jpg)

![The CMDMX main screen on the same show: groups, gel colour, position and gobo palettes, keypad, playback faders and a cue list](docs/screenshots/main-screen.png)

*The same cue of a 62-fixture test show in CMDMXVIZ, the 3D visualiser, and on the console.*

## Status

Phase 1, under active development. It ran a whole Sunday service on a real 56-fixture rig over USB, and
killing the app mid-show dropped no DMX frame. Next: [five steps from a comparison with three other
consoles](records/groups/compared.md), then [a run by an independent lighting
designer](records/groups/ld-review.md) on the effects release, then playing live, with [a control surface on
its own page](records/groups/control-surface-page.md), and more releases, each with a theme, before 1.0.
More in [`STATE.md`](STATE.md) and [`records/`](records).

## What works today

- **Output:** Art-Net, sACN and ENTTEC-Pro-compatible USB at 40 Hz. The engine is its own process: if the app hangs or
  crashes, DMX keeps flowing.
- **Fixtures:** about 1800 types from the QLC+ library, GDTF import, a profile editor, and MVR plots in and out.
- **Programming:** a Titan-style command line, wheels, palettes with LEE gels, fan, blind, 100 steps of undo.
- **Playback:** cue lists with tracking, chases, masters, fader modes and Move In Dark.
- **Effects:** shapes, step and pixel effects in layers, and zones that lay video, NDI and stills over the rig.
- **Control:** any MIDI or OSC device by Learn, motor faders, Stream Decks, a TouchOSC layout, a phone for patching.
- **CMDMXVIZ** (preview): the rig in 3D from the DMX each lamp gets, with haze, gobos, trusses and stage parts.
- **For the crew:** Easy mode for volunteers, a second Mac on the console, and programming by asking Claude.

The [manual](https://aottens.github.io/CMDMX/manual/) describes all of it.

## Build and run

The DMG is not notarised yet: the first time, right-click › Open, or on macOS 15+ *Open Anyway* in Privacy & Security.

To build it you need macOS 14+, Rust (stable), Xcode Command Line Tools (`xcode-select --install`).

```sh
# once: fetch the QLC+ fixture library (pinned, Apache-2.0)
subprojects/engine/scripts/fetch-qlcplus.sh

# engine (keep it running); `-- --help` lists the flags, `-- --show-dir <folder>` keeps a test run away from your shows
cd subprojects/engine && cargo run -p cmdmx-daemon

# app, in a second terminal
cd subprojects/app && scripts/bundle-app.sh && open .build/CMDMX.app
```

Tests: `cargo test` in `subprojects/engine`.

## Repository

```
PROJECT.md ARCHITECTURE.md STATE.md CLAUDE.md records/ (tasks, ideas, decisions; before 2026-12-27: BACKLOG.md IDEAS.md DECISIONS.md)
specs/              PRD, ADRs, module specs with numbered acceptance criteria, UX sketch
subprojects/engine  Rust workspace: cmdmx-core, -protocols, -control, -daemon, -mcp (the assistant's server)
subprojects/app     SwiftPM app and its cmdmx-media helper (Command Line Tools only, no Xcode.app)
subprojects/hardware  Open-hardware desk (phase 10 track): PCB, firmware, CAD, BOM
subprojects/website  Download site and the user manual (mdBook)
tests/              scenario tests, manual and hardware checklists
touchosc/           TouchOSC Mk1 layout and its generator
scripts/            tracking check and risk gate (run in CI), dashboard, IPC and CPU tools
docs/screenshots/   README images
```

## How work happens

Every feature starts as a spec with numbered criteria, then failing tests, then code. Claude and a tested risk gate
review every pull request ([`autoreview.md`](specs/modules/autoreview.md)), and what touches hardware gets a checklist on
the real gear. Details are in [`CLAUDE.md`](CLAUDE.md).

Licence: GPL-3.0-or-later with an additional permission for the NDI and Blackmagic libraries, see
[`LICENSE`](LICENSE) and [`LICENSE-EXCEPTION.md`](LICENSE-EXCEPTION.md). Copyright (C) 2026 Colourmotion. The hardware
(`subprojects/hardware`) has its own licence (CERN-OHL-S, CC BY-SA).
