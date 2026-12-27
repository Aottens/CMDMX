# Step effects checklist (FX-69..75) — template

Step effects in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-STP-03.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- A release daemon from this branch with `--show-dir /tmp/cmdmx-stp/Shows --profiles-dir /tmp/cmdmx-stp/Profiles
  --ipc-port 7357 --no-sacn --no-serial` (first `--no-artnet`, set Art-Net node 1 to 127.0.0.1 over IPC, restart with
  Art-Net on). The Demo show, never on real lamps.
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-stp03.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7357 -consoleMode NO`. Set-up (selection, programmer values, palettes, cues) over
  `scripts/ipc-send.py`; the step effect itself through the app.
- Art-Net listener on universe 0. Demo washes 101–104 (Dimmer 9, Pan 10, Tilt 12; 102 from 18), RGBW pars 201–208
  (Dimmer 45, 50, 55, 60, …; Red, Green, Blue of 201 on 46, 47, 48).

## A three-colour chase with uneven times (FX-69, FX-70, FX-72, FX-75)
- [ ] Stap 1: pars 201–204 at full, Shapes workspace. Programmer red, Looks: **Step effect**. The chips show a
      recording **Steps** entry (REC), the softkeys are *Add step*, *Update step*, *Finish*; the output stays red
      (recording is silent).
- [ ] Stap 2: green, **Add step**; blue, **Add step**. The drawing shows three swatches. **Finish**: the chase runs.
- [ ] Stap 3: select step 3, *Time* 2; steps 1–3 *Fade* 0. 201's colour holds red ¼, green ¼, blue ½ of the cycle,
      snapping between them.

## Editing while it runs (FX-72)
- [ ] Stap 4: select step 2, set the programmer to white, **Update step**: green becomes white from the next tick.
      Drag step 3 two cells to the left: it is first, the selection moves with it; ▸ moves it back one. Remove a step (swipe up or down, or **×** on the Shape tab):
      two are left; removing one more is refused with "A step effect needs two steps".
- [ ] Stap 5: *Ease* **Smooth** and *Fade* 100 % on step 1: the change to step 2 moves instead of snapping.

## Four positions from palettes, relative around a cue (FX-69, FX-71, FX-73)
- [ ] Stap 6: four position palettes on washes 101–104 (corners of a square). Programmer palette 1, **Step effect**,
      then palettes 2, 3, 4 with **Add step** each; **Finish**. The drawing names the palettes. Advanced › *Mode* **Rel**.
- [ ] Stap 7: record cue 1 on a playback with Pan/Tilt elsewhere and the step effect; Clear twice (the first drops only the
      selection), Go: the washes walk the four corners around the cue's position, not around the palettes' place.

## An effect palette on other fixtures (FX-73)
- [ ] Stap 8: record the colour chase of steps 1–3 as an effect palette; select pars 205–208, apply it: the chase runs on
      them with the same steps.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
