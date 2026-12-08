# FX layers checklist (FX-62..66, FX-68) — template

FX layers in the app, checked by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-LAY-04.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- Two release daemons: *before* from the last commit without layers (`git archive e1f13b6 subprojects/engine`, built
  in its own target dir) and *now* from this branch. Run each with `--show-dir /tmp/cmdmx-lay/Shows --profiles-dir
  /tmp/cmdmx-lay/Profiles --ipc-port 7357 --no-sacn --no-serial` (first `--no-artnet`, set Art-Net node 1 to
  127.0.0.1 over IPC, restart with Art-Net on).
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-lay04.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7357 -consoleMode NO`. Set-up (selection, recording) over `scripts/ipc-send.py`.
- Art-Net listener on universe 0. Demo washes 101–104 (Dimmer 9, Pan 10, Tilt 12; 102 from 18), RGBW pars 201–208
  (Dimmer 45, 50, 55, 60, …; Red, Green, Blue of 201 on 46, 47, 48).

## An existing show (FX-67)
- [ ] Stap 1: with the *before* daemon, page 3: list 3.1 washes 101–104 at full with **Circle** 20 %, 3.2 **Dimmer
      chase** on 201–204, 3.3 **Rainbow** on 205–208, all faders up. Sample 9 s. Open the same show (schema 21) with
      the *now* daemon: it migrates to 22 and gives the same frames: Pan and Tilt 102–153 on a 3 s circle, the chase
      0/255 one par at a time, the rainbow 0–255 over 10 s (the clocks start at the Go, so phases differ).

## A layer on a cue's effect (FX-62, FX-64, FX-68)
- [ ] Stap 2: list 3.1 at full, washes 101–104 selected, Shapes workspace. Looks: **Add layer** on, tap **Tilt
      wave**. The Effects window shows **+ Tilt wave**. Pan keeps the circle's 102–153; Tilt goes wider (circle plus
      wave).
- [ ] Stap 3: Effect editor, **More**: *Stack* shows **Add**. **Replace**: Pan stands at its base 128, Tilt runs the
      wave alone. **Add** again: back to step 2.
- [ ] Stap 4: swipe the **+ Tilt wave** row sideways: that entry goes, Tilt runs the circle alone again.

## A hue shift on a rainbow (FX-62)
- [ ] Stap 5: Clear, pars 201–204 at full, **Add layer** off, **Rainbow**; then **Add layer** on, Looks' **Shapes**
      switch, **Hue shift**. The Effects window lists **+ Hue shift** above **Rainbow**. The rainbow (10 s per round,
      a few steps per frame) gains a fast swing of the hue (large steps per frame). Swipe **+ Hue shift**: only it
      goes, the rainbow runs on smoothly.

## Dimmer shapes on two playbacks (FX-63)
- [ ] Stap 6: 3.2 holds a forward **Dimmer chase** on 201–204; record 3.4 with the same chase backward. Either alone
      lights one par at a time; both up: one or two pars lit (each chase on its own); 3.4 at half gives 128 on its
      pars where 3.2 is off.

## Shape behaviour (FX-66, FX-68)
- [ ] Stap 7: list 3.1 gets cue 2 (**Circle** 30 %). On *Overlay* (default), Pan of 101 set in the programmer: the
      circle runs around it. Playback Options, Handle tab: *Shape behaviour* next to *Mask shapes*; **LTP**. Pan in
      the programmer again: 101 stands at that Pan, its Tilt still circles, 102 circles.
- [ ] Stap 8: Go on 3.1: cue 2's circle runs around the programmer's Pan. Back in the Shapes workspace **Add layer**
      is off (it turned off when the workspace closed).

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
