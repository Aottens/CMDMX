# ADR-016: A timeline is a playback that follows a clock it is given; sound and LTC live in a helper

**Status:** accepted (owner, 2026-12-16: "Akkoord, alle", every recommendation of P2-20)
**Date:** 2026-12-16
**Origin:** IDEA-05 (owner 2026-12-16: LTC, and a timeline CMDMX can play by itself)

## Context
CMDMX has no sound input or output today. A timeline needs a song to play and a time to follow, or a time that comes in
as sound (LTC). The core may not read a clock (ENG-11), only the daemon does I/O, and DMX must never wait for sound. A
sound card's clock drifts from the computer's, so lights on the computer's clock slowly leave the song.

## Decision
1. **A timeline is a playback kind** on a handle. Its tracks point to other playbacks and work their faders and cues;
   they are not copied into it. Preset tracks are the timeline's own values in the merge, as a cue list's.
2. **The core gets a position each tick** and runs the events passed since the last. It can also compute the state at any
   position, so every jump, from a seek or from LTC, is the same code.
3. **One clock rules at a time:** LTC while Follow is on; else the song's own playing position; else the tick's time.
   The daemon turns each into the same reading. When a clock fails, the daemon carries the position on and the light
   follows that, never the failing device.
4. **Sound lives in `cmdmx-media --sound`**, a second run of the helper we already ship, using macOS's own audio
   engine: it plays the song, draws the waveform and takes in the LTC channel. It decides nothing. The daemon starts and
   watches it as it does for video (ADR-015).
5. **LTC is decoded by our own pure Rust** in `cmdmx-protocols`, with no I/O, tested on generated signals.
6. **Devices, offset and Follow are per Mac** (`state.json`), the timecode start is in the show.

## Consequences
- No new dependency and no new licence. The formats are what macOS plays.
- A crash in sound or video code never reaches the process that drives DMX.
- The released app gets its first entitlement (`com.apple.security.device.audio-input`) and a microphone question.
- The input hangs on the app's permission through the parent chain (app, daemon, helper); an engine that outlived a
  crashed app may not be allowed to open it again. TLB-08 starts by finding out (TML-37).
- Playing a timeline moves real faders, so a surface with motors moves along.
- The helper is for macOS; the Linux desk (IDEA-30) will need another one behind the same messages.

## Alternatives considered
- **Times on the cues of a cue list** (Onyx, MagicQ): less to build, but one list per song and no looks or presets as blocks.
- **The timeline plays copies in a layer of its own:** every jump would be simple, but an edited look would not change
  in the song, and the operator could not see or grab what runs.
- **Sound in the daemon with `cpal` and `symphonia`** (Apache-2.0, MPL-2.0): two dependencies, and sound drivers in the
  process that must not stall.
- **Sound in the app:** stops when the app closes or hangs, and on Mac 2 it would play in the wrong place.
- **`libltc`** (LGPL-3.0): a C library and a licence to settle while our own licence is still open. **`timecode-tools`**
  (MIT): two months old and three commits; to look at, not to rest a show on.

## Reversal trigger
Seeking or starting a song takes longer than 100 ms through the helper, or macOS will not give it the input: then input
moves to the daemon with `cpal`. Operators need several timelines at once: then decision 3 becomes a clock per timeline.
