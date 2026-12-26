# Spreads checklist (FX-76..81) — template

Spreads in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-SPR-02.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only, never the Demo show.
- A release daemon from this branch with `--show-dir /tmp/cmdmx-spr/Shows --profiles-dir /tmp/cmdmx-spr/Profiles
  --ipc-port 7357 --no-sacn --no-serial`. A new empty show *Spreads* (`show.new`), the Demo file removed from the
  folder; 8 RGB pars (a user profile with RGB colour mixing, so colour looks run) and 4 spots (Dimmer, Pan, Tilt) patched
  over IPC on universe 1 (Art-Net port 0), the Art-Net node set to 127.0.0.1 (first `--no-artnet`, restart with
  Art-Net on).
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-spr02.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7357 -consoleMode NO`. Selection and levels over `scripts/ipc-send.py`; the spread
  controls through the app.
- Art-Net listener on universe 0; the run file names the Dimmer, Red/Green/Blue and Pan channels it reads.

## Size over the members (FX-76, FX-81)
- [ ] Stap 1: pars 1–8 at full, Shapes workspace, **Dimmer wave**, Spread 360°. Spread › Wings 2. In the Effect window
      **Size →** 25 %: the drawing shows the dots big at both ends and small in the middle; on Art-Net pars 1 and 8 swing
      the full size, pars 4 and 5 about a quarter of it. Flip: the other way round.
- [ ] Stap 2: the FX wheels show page 3 *Size →* and *Speed →*; *Size →* reads 25 %, a turn changes it and the editor follows.

## Speed over the members (FX-77)
- [ ] Stap 3: spots at full, **Circle**, **Speed →** 200 %: the last spot's Pan runs twice as fast as the first's; the
      spots drift apart. **Restart**: they start together again.

## Beats from the spread (FX-78)
- [ ] Stap 4: pars 1–8, a dimmer chase at spread 360°, beats chip **Spread**: a cycle lasts 8 beats (one par per beat).
      Select pars 1–4 only and apply again (or change the selection): 4 beats. The Beats wheel reads *Spread*. On a step
      effect the chip **Steps** is there too, on other shapes it is not.

## Offset between layers (FX-79)
- [ ] Stap 5: pars 1–8 at 50 %, a **Dimmer wave** in *Rel* at size 50 % and 60 BPM; *Add layer*, a second Dimmer wave,
      also *Rel*, 50 %, 60 BPM: in phase the pars swing 0–255. Its Phase 180°: the output stays flat at 127–128 on
      every par, without a Restart. (FX-81 names a cyan and a magenta layer; a colour-mix layer hides the one under it,
      see IDEA-59.)

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
