# CMDMX — Architecture

## High-level data flow

```
                 ┌─────────────────────────────────────────────────────────┐
                 │  CMDMX.app (Swift/SwiftUI, macOS)             │
                 │  thin client: faders, preset grid, programmer view      │
                 └───────────────▲───────────────────────┬─────────────────┘
                 state snapshots │  local IPC (TCP/WS,   │ commands
                 + deltas        │  JSON, loopback only) │ (fader, palette, record…)
                 ┌───────────────┴───────────────────────▼─────────────────┐
                 │  cmdmx-daemon (Rust, headless, separate process)        │
                 │                                                         │
   MIDI in/out   │  cmdmx-control ──► cmdmx-core ──► cmdmx-protocols       │  DMX out
  (BCF2000 MCU, ─┼─►  MCU / MIDI map    programmer     Art-Net / sACN /  ──┼─► network,
   generic CC)   │  ◄─ motor feedback   palettes       ENTTEC Pro serial   │  USB serial
                 │                      playbacks                          │
                 │                      HTP/LTP merge                      │
                 │                      40 Hz tick, injectable clock       │
                 └──────────────────────────┬──────────────────────────────┘
                                            │ autosave (JSON show file)
                                            ▼
                                     ~/…/show.cmdmx.json
```

A third process, `cmdmx-media` (Swift, AVFoundation, in the app bundle beside the daemon), decodes video files (and
NDI pictures, ZNB-05) for zones (ZON-13). Only the daemon talks to it: it starts the helper when the show first has a
video layer and stops it when none is left, asks it for one stream per layer over its stdin, and reads small frames
(at most 256 px, 30 per second) from one memory-mapped ring file per stream; the core gets the newest frame as input
and samples it at the members' points. If the helper exits, hangs or writes a malformed frame, the layers hold their
last frame, the daemon logs once and restarts it after 1, 2, 4 … 30 s. The protocol and ring layout are in
`subprojects/engine/cmdmx-daemon/src/media.rs`.

The same program runs a second time as `cmdmx-media --sound` while the show has a timeline with a song (TML-16), apart from
the one for video, so a broken video never stops the music. It plays the file on the chosen output and reports ten times a
second where the song is by the sound card's clock, with the moment of the Mac's own clock that belongs to it; the daemon
carries that position forward and gives it to the core as the timeline's clock. No tick waits for it: when it stops, hangs or
has no output the position runs on by itself. Protocol and rules: `subprojects/engine/cmdmx-daemon/src/sound.rs`.

Why two processes: a UI hang or crash must never stop DMX output. The daemon keeps running, holds the last look, and the app reconnects and re-syncs state. A supervisor (later) restarts the daemon from the last autosave if the daemon itself dies.

## Subprojects
- `subprojects/engine/` — Rust Cargo workspace, four crates:
  - `cmdmx-core` — pure domain model and engine. No I/O, no threads, no clock of its own (the tick receives a timestamp). Everything here is deterministic and covered by scenario tests.
  - `cmdmx-protocols` — byte-exact packet/frame builders and parsers. No sockets; the daemon owns sockets and serial ports.
  - `cmdmx-control` — the general MIDI and OSC control layer as pure code: MIDI and OSC decode/encode, mappings, pickup, feedback, learn, and surface profiles on top (Mackie Control first). No CoreMIDI or sockets; the daemon owns MIDI ports and the OSC socket (`control-surfaces.md`).
  - `cmdmx-daemon` — the only crate with I/O: sockets, serial, MIDI, timers, IPC server, autosave.
- `subprojects/app/` — SwiftPM package. Renders state, sends commands. Zero lighting logic. Its second executable,
  `cmdmx-media`, is the daemon's media helper: decoding and playing the song only, no show state, no lighting logic.

## Key external dependencies
- Rust crates (kept minimal, each one a decision): `serde`/`serde_json` (show file, IPC, scenarios), `thiserror` (error types); daemon: `serialport` (ENTTEC Pro: USB product string + raw port, default features off), `tungstenite` (IPC WebSocket, sync, one thread per client — no async runtime). `midir` (MIDI, macOS only, VS7-02). `hidapi` (Stream Decks, macOS only, default features off, VS7-06) and `libc` (SIGINT/SIGTERM blank the decks, unix). Control: `fontdue` and `jpeg-encoder` (key images, VS7-05).
- macOS: Command Line Tools (Swift toolchain + SDK). No Xcode.app.
- GDTF: zip + XML; parser lives in `cmdmx-core::library` (planned).

## Cross-cutting concerns
- **Show-proof rules (see ADR-002 and CLAUDE.md):** no `unwrap`/`expect`/`panic!` in engine code outside tests (clippy `deny`); no allocation in the per-tick hot path once the slice is stable; panics caught at thread boundaries; last look held on any error; autosave every few seconds.
- **Determinism:** the core receives time as a parameter. Scenario tests drive it with a virtual clock.
- **Attribute groups** (I P C G B E S FX) are a property of the attribute in the fixture profile, used as the mask everywhere (record, clear, release, locate). Never a UI concept.
- **Palettes are references.** Cues store palette ids, resolved at playback time.
- **Fader count is configuration** (`faders_per_page`, default 8). Pages are multiples of it; nothing in the model assumes 8 or 10.
