# Pixel effects checklist (FX-82..90, PLN-27) — template

Pixel effects in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-PIX-03.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only, never the Demo show.
- A release daemon from this branch with `--show-dir /tmp/cmdmx-pix/Shows --profiles-dir /tmp/cmdmx-pix/Profiles
  --ipc-port 7357 --no-sacn --no-serial`. A new empty show *Pixel* (`show.new`), the Demo file removed from the folder.
  Patched over IPC on universe 1 (Art-Net port 0): 8 RGB pars (a user profile with Dimmer and RGB mixing) and 4 RGB
  bars of 8 cells (a user profile with cells), the Art-Net node set to 127.0.0.1 (first `--no-artnet`, restart with
  Art-Net on).
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-pix03.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7357 -consoleMode NO`. Places and selection over `scripts/ipc-send.py` where the app
  is not the point; the pixel controls through the app.
- Art-Net listener on universe 0; the run file names the channels it reads.

## A rainbow wipe over a row turned (FX-82..85, FX-88)
- [ ] Stap 1: pars 1–8 placed in a row along x (1 m apart), full. Looks › **Pixel** › *Rainbow wipe*: on Art-Net the hue
      runs along the row and moves one row length per cycle (15 BPM: 4 s). The editor's canvas shows 8 dots in a line.
- [ ] Stap 2: **Angle** 90°: every par shows the same colour, changing together (the bands lie along the row). Back to 0°.

## A ripple over a grid (FX-84 Radial, FX-83 centre)
- [ ] Stap 3: pars placed in a 4 × 2 grid. *Ripple*: rings move out from the middle; the pars equally far from the
      centre show the same colour. A drag on the canvas moves the centre to a corner: the ring order follows.

## A bar's cells in a sweep (PLN-27, FX-82 cells)
- [ ] Stap 4: one bar placed, **Pitch** 0.25 in the Patch table (empty for a par). *Radar* on the bar: its 8 cells take
      part as 8 dots on the canvas; on Art-Net the white turns along the cells. Rot 90: the dots stand in a column.
      The Plan view shows the cells live in their own colours.

## Text scrolling over a grid of cells (FX-84 Text)
- [ ] Stap 5: the 4 bars placed above each other (a grid of 8 × 4 cells, more if the canvas allows), Source **Text**,
      "HI", Output Colour: the letters scroll across the cells once per cycle; the first colour on the second.

## An imported image (FX-86, FX-84 Image)
- [ ] Stap 6: Source **Image**, **Import…** a small PNG (a two-colour flag): the image chip appears with its thumbnail;
      picking it shows the image's colours on the grid, sliding one image width per cycle. A file larger than 4 MB is
      refused with a warning.

## A pixel look as an effect palette (FX-87)
- [ ] Stap 7: record the rainbow wipe of step 1 into an effect palette; select the bars (placed elsewhere) and apply the
      palette: the wipe runs over their cells. A fixture without a place in the selection: the warning "1 fixture has no
      place on the plan" and that fixture stays at its base.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70, also with the Plan view
      open on a live pixel effect.
