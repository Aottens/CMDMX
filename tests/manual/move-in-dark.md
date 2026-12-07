# Move in dark checklist (CUE-75..79) — template

Move In Dark in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-MID-02.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- `rm -rf /tmp/cmdmx-mid`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --show-dir
  /tmp/cmdmx-mid/Shows --profiles-dir /tmp/cmdmx-mid/Profiles` (the Demo show; set its Art-Net node to 127.0.0.1).
- App: `cd subprojects/app && swift build && scripts/bundle-app.sh`, then open the bundle.
- Art-Net listener on universe 0. Demo washes 101–104 (9 channels from 9, 18, 27, 36: Dimmer, Pan, Pan fine, Tilt,
  Zoom, R, G, B, White).
- A list on a free handle: Q1 101–104 at 100 %, Pan 0; Q2 101–104 at 0 (Dimmer only); Q2.5 a par at 100 %; Q3 101–104
  at 100 %, Pan full, fade 2 s.

## The options (CUE-75, 79)
- [ ] Stap 1: Playback Options › **Cue list** shows **Move in dark** *Off*, and no delay or fade. **Early**: *MID delay*
      1 s and *MID fade* 2 s appear. Type 61 into *MID fade*: refused with a warning, the field goes back to 2.

## Early, and the MID mark (CUE-76, 78)
- [ ] Stap 2: fader up (Q1): 101 Dimmer 255, Pan 0. **Go** (Q2): Dimmer to 0; 1 s after Q2 is complete Pan runs from 0
      to 255 over 2 s, on all four washes, and the strip and the Cue list window show **MID** while it runs, not after.
- [ ] Stap 3: **Go** (Q2.5) and **Go** (Q3): Pan stays at 255 the whole time; Q3 fades only the dimmers up.

## Late and No move in dark (CUE-75, 76, 79)
- [ ] Stap 4: **Late**; Go to Q1, **Go** (Q2): Pan stays at 0. **Go** (Q2.5): Pan moves to 255 after 1 s over 2 s.
- [ ] Stap 5: **Early**; Times tab of Q2: **No move in dark** *On*. Go to Q1, **Go** (Q2): Pan stays at 0. **Go**
      (Q2.5): Pan moves. *No move in dark* back to *Off*.

## Saved (SHW-35)
- [ ] Stap 6: MID delay 0.5 s, MID fade 3 s; save the show and open it again: the Cue list tab shows *Early*, 0.5 s,
      3 s; Q2's *No move in dark* is *Off*.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` within UI-70 (`EngineClient` changed).
