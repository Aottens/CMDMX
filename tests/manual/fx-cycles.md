# FX cycles checklist (FX-58, 59, 61, CUE-80, 81) — template

Cycle counts, one-shot chases and effects on chase steps in the app, checked by hand because there is no Swift test
target (CLAUDE.md). Copy to `tests/manual/runs/<date>-CYC-03.md` and tick it there. Claude drives every step and
listens to Art-Net; each step message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- `rm -rf /tmp/cmdmx-cyc`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --show-dir
  /tmp/cmdmx-cyc/Shows --profiles-dir /tmp/cmdmx-cyc/Profiles` (the Demo show; set its Art-Net node to 127.0.0.1).
- App: `cd subprojects/app && swift build && scripts/bundle-app.sh`, then open the bundle.
- Art-Net listener on universe 0. Demo washes 101–104 (9 channels from 9, 18, 27, 36: Dimmer, Pan, Pan fine, Tilt,
  …); RGBW pars 201–208 (5 channels from 45: Dimmer 45, 50, 55, 60, 65, 70, 75, 80).

## Cycles in the programmer (FX-58, 59, 61)
- [ ] Stap 1: select pars 201–204, the **Dimmer chase** look. The Effect window's **Advanced** tab shows *Cycles* with **∞**
      lit. Type 1: the field reads 1, ∞ goes out.
- [ ] Stap 2: Restart. On Art-Net 201, 202, 203 and 204 flash once in turn, then all four stay at their base. The
      Effect window shows the chip dimmed with its count (`1×`); the entry stays in the programmer.
- [ ] Stap 3: **Restart** (softkey): the chase runs once more, the chip lights while it runs and dims again. Tap **∞**:
      the chase runs on endlessly.
- [ ] Stap 4: Clear, pars 201–208, **Dimmer wave** (spread 360°), *Cycles* 1: one wave rolls through the pars, each par
      rises and falls once in turn, each an eighth of a cycle after the one before; then all at base.
- [ ] Stap 5: *Cycles* 0.5 on a fresh **Dimmer wave** on 201: the par rises to its top once (the first half of the
      wave) and then drops to its base, since a part cycle stops mid-shape.

## A one-shot in a cue (FX-59)
- [ ] Stap 6: a cue list: cue 1 pars 201–204 at 0, cue 2 the **Lightning** look on 201–204 with *Cycles* 1. Go to cue
      2: the pars flash within one cycle (a lightning cycle flashes each par at most once, some not at all), then stay
      dark. Go to cue 1, Go to cue 2: they flash again, once.

## Chases (CUE-80, 81)
- [ ] Stap 7: a chase of four steps, step k = par 200 + k at full, 60 BPM. Playback Options, Chase tab: *Loop* shows
      *Loop*, *Stop on final step* and *Release after one round*. Pick *Release after one round*; Go: 201, 202, 203,
      204 each a second, then the playback releases over its release time and its strip shows it off.
- [ ] Stap 8: *Stop on final step*; fader up: one round, it stays on 204. Go: a new round from 201.
- [ ] Stap 9: a two-step chase on washes 101–104, step 1 the **Circle** look, step 2 the **Eight** look, 30 BPM,
      crossfade 50 %: Pan/Tilt run the circle, then crossfade to the eight over the first half of the step without a
      jump (at most a few DMX steps per frame); a chase whose steps hold one circle at size 10 % and 30 % grows and
      shrinks over the crossfade without restarting the circle.

## The show keeps it (SHW-37)
- [ ] Stap 10: the show autosaves; open another show, open it again: the list's lightning keeps *Cycles* 1, the chase
      *Release after one round*.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
