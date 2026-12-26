# FX masters checklist (FX-54..57, FX-60) — template

Size masters, the size source and the playback's shape options in the app, checked by hand because there is no Swift
test target (CLAUDE.md). Copy to `tests/manual/runs/<date>-FXM-03.md` and tick it there. Claude drives every step and
listens to Art-Net; each step message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only.
- `rm -rf /tmp/cmdmx-fxm`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --show-dir
  /tmp/cmdmx-fxm/Shows --profiles-dir /tmp/cmdmx-fxm/Profiles` (the Demo show; set its Art-Net node to 127.0.0.1).
- App: `cd subprojects/app && swift build && scripts/bundle-app.sh`, then open the bundle.
- Art-Net listener on universe 0. Demo washes 101–104 (9 channels from 9, 18, 27, 36: Dimmer, Pan, Pan fine, Tilt,
  Zoom, R, G, B, White). A circle's size is read as the swing of Pan and Tilt around their base.

## A size master on a busked circle (FX-54, 55, 60)
- [ ] Stap 1: **Record**: the softkeys show **BPM Master**, **Rate Master**, **Group Master** and **Size Master**.
      **Size Master**: a master on the lowest empty handle of the page, its strip reads `SIZE 1 · 100%` with the fader
      at full; Record ends.
- [ ] Stap 2: washes 101–104 at full, the **Circle** look. In the Effect window, under *Follows* › Size, the choices **Own** and
      **Size 1**–**Size 4** show, **Own** lit. Tap **Size 1**: the circle runs as before (the master is full).
- [ ] Stap 3: pull the size master to half: the strip reads `SIZE 1 · 50%` and the Pan/Tilt swing on Art-Net halves;
      at 0 the washes stand still at their base. Hold its **Flash**: the full circle while held, back on release.
- [ ] Stap 4: Playback Options of the master: the Master tab shows **Size 1** and *Size scale* 100 % / 200 %. 200 %
      with the fader at half: the circle as big as recorded; full: twice it.

## A cue's circle (FX-55, 56)
- [ ] Stap 5: record the circle (source **Size 1**) on an empty handle as a memory, Clear. Its fader to full: the
      circle follows the size master as the busked one did; its own fader at half halves it again (*Shape size* Fader).
- [ ] Stap 6: in the memory's Playback Options, next to *Shape size*: *Speed source*, *Size source* and *Speed on
      fader*. Record a second circle with source **Own**; set its playback's *Size source* to **Size 1**: it now
      follows the master; back to **Entry**: its own size again.

## A list on Rate 1 and speed on the fader (FX-56, 57)
- [ ] Stap 7: **Record**, **Rate Master** (Rate 1). On the memory with the circle: *Speed source* **Rate 1**. The rate
      master at half (200 %): the circle runs at its own speed; at a quarter: half speed; at 0 it stops, without a jump
      when it starts again.
- [ ] Stap 8: *Speed source* back to **Entry**, *Speed on fader* **Fader**: the playback fader at full runs the circle
      at its speed, at half at half speed, smoothly (no jump on Art-Net); at 0 the playback is released as before.
      **Fader ×2**: at half its speed, at full twice it.

## The show keeps it (FX-54, SHW-36)
- [ ] Stap 9: the size master at 40 %. Save the show, open another, open it again: the master's fader opens at 40 %
      and the circles follow it; the playback options are as set.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
