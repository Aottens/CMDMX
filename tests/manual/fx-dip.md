# Effects that dip checklist (FX-105..112, SHW-54): template

A look at full with a dipping wave on another fader, with the frames read back from Art-Net. Copy it to
`tests/manual/runs/<date>-DIP-01-03.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only, the window at 1280 × 800.
- `rm -rf /tmp/cmdmx-dip`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --ipc-port 7471
  --show-dir /tmp/cmdmx-dip/Shows` (the Demo show; set its Art-Net node to 127.0.0.1 before anything else).
- App: `cd subprojects/app && swift build -c release`, then `.build/release/CMDMX --ipc-port 7471 -workspace 4`.
- Art-Net listener on universe 0; note every value of the lamps, not one now and then.

## Making one (FX-111, FX-110)
- [ ] Stap 1: pars selected, **Dimmer wave**: the drawing has **Adds light | Dips light**, *Adds* lit. A circle on the
      washes has no switch.
- [ ] Stap 2: no look up, **Dips light**: "No light here to dip: bring up a look first". A look at full on a fader: the line
      goes; Size reads "100 % · down to 0 %", *Top* and *Mode* are gone, the wave is cut out of a full field. Undo: back to
      *Adds* in one step.
- [ ] Stap 3: *Goes to* › **Playback**, an empty fader, Clear twice: the strip shows **▼** while its fader is at 0.

## The fader is the depth (FX-105, FX-107)
- [ ] Stap 4: the look at full, the dip's fader slowly from 0 to 100 % and back: no value above the look, no jump at 0 or
      100 %, down to 0 at full. The strip and its row in Active playbacks say **DIPS** in amber.
- [ ] Stap 5: a lamp in the dip that the look does not light stays 0 all the time.
- [ ] Stap 6: Swop held on the dip: the look stays up and dips. Flash the same; let go: the look is back at once.

## Letting go (FX-108)
- [ ] Stap 7: Release on the dip, 2 s: the light comes back evenly over 2 s while the wave runs on; **DIPS** goes at the end.
- [ ] Stap 8: look and dip released together, at the bottom of the wave and half way up: the values only go down.

## What it does not reach (FX-106, FX-109)
- [ ] Stap 9: a lamp of the look taken in the programmer at full in the dark moment: 255 at once and steady; Clear: it dips
      again.
- [ ] Stap 10: a second dip of another depth on a third fader: the deepest of the two counts, not both.
- [ ] Stap 11: Grand Master 50 %: half of the dipped level; DBO: 0 everywhere; off again: as it was.
- [ ] Stap 12: the lamp's Fixture info names the dip and what it leaves.

## Easy (FX-112)
- [ ] Stap 13: a section that lets one look on at a time with a look and the dip: a tap on the dip leaves the look up and its tile says
      **DIPS**; a tap on another look puts the dip out.

## An older show (SHW-54)
- [ ] Stap 14: a show saved with 0.14.0 with a dimmer wave on *Multiply* on a playback, over a look: the frames are those
      0.14.0 gives, and the effect reads *Adds light* once it is in the programmer.
