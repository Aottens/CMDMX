# Blending layers and the wheels per kind (FX-91..94) — template

Blend and the map's wheels in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-BLN-03.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only, never the Demo show.
- A release daemon from this branch with `--show-dir /tmp/cmdmx-bln/Shows --profiles-dir /tmp/cmdmx-bln/Profiles
  --ipc-port 7357 --no-sacn --no-serial`. A new empty show *Blend* (`show.new`), the Demo file removed from the folder;
  8 RGB pars (a user profile with Dimmer and RGB on 4 channels) patched over IPC on universe 1 (Art-Net port 0) and
  placed in a row (x 0–7), the Art-Net node set to 127.0.0.1 (first `--no-artnet`, restart with Art-Net on).
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-bln03.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7357 -consoleMode NO`. Selection, levels, colours and cues over
  `scripts/ipc-send.py`; the blend chips and the wheels through the app.
- Art-Net listener on universe 0; the run file names the Dimmer and Red/Green/Blue channels it reads.

## Two colour layers (FX-91, FX-92)
- [ ] Stap 1: pars 1–8 at full, a **ColourMix** cyan and black (crossfade 100 %, 60 BPM, spread 0°); *Add layer*, a
      **ColourMix** magenta and black, crossfade 100 %, 60 BPM, Phase 180°. Advanced › Stack row: the chips *Over*, *Add*,
      *Max*, *Multiply* show, *Over* lit. With *Over*: Art-Net shows only the top layer (magenta, black). Tap **Add**:
      each par runs cyan, (½, ½, 1) between, magenta, and back; never black.
- [ ] Stap 2: tap **Max**: between cyan and magenta the pars pass (½, ½, ½) instead of (½, ½, 1).
- [ ] Stap 3: on a relative entry (a *Dimmer wave* in *Rel*, added as a layer) the blend chips are not shown and
      `effect.set {param: "blend", value: "Add"}` over IPC is refused: "A relative effect already adds". (A path's
      refusal needs fixtures with Pan and Tilt; `fx_91_blend_is_refused_on_a_relative_entry_and_on_a_path` covers it.)

## A Multiply dimmer wave over a cue (FX-91)
- [ ] Stap 4: pars 1–8 at 80 % recorded into cue 1 on a playback, Clear, the fader up: 204 on every Dimmer. Pars 1–4
      selected, **Dimmer wave**, size 100 %, 60 BPM, blend **Multiply**: pars 1–4 swing 0–204 (never above the cue's
      80 %), pars 5–8 stay at 204. Fader at 50 %: pars 1–4 swing 0–102.

## A ripple added over a wash (FX-91, FX-87)
- [ ] Stap 5: Clear, pars 1–8 full in blue. Looks › Pixel › **Ripple**, its colours set to black and white (so its own
      colours differ from the base); with *Over* the pars show only black and white. Blend **Add** in the map editor:
      the white rings pass over the blue, and where the ripple is black the blue stays.

## The map's wheels (FX-93)
- [ ] Stap 6: with the Ripple current, the FX wheels show *Size, Speed, Angle, Zoom* and on the next page *Repeat,
      Crossfade, Beats* (Output Colour: no Top); no Spread, Phase or Wings. Output **Dimmer**: *Top* appears between
      Crossfade and Beats.
- [ ] Stap 7: Angle turned up from 330° in 15° steps: 345°, then 0°, 15°: it passes 360° without stopping; turned down
      from 15° it passes 0° to 345°. The editor's Angle follows. Zoom steps 10 %, Repeat 1, Crossfade 5 %.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
