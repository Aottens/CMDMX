# Effect window checklist (FX-95..104) — template

The whole Effect window in one busking session, with the frames read back from Art-Net. Copy it to
`tests/manual/runs/<date>-FXL-04-05.md` and tick it there. Claude drives every step and listens to Art-Net; each step
message shows done/total.

Setup: a fresh shows folder so the real one stays untouched, Art-Net to 127.0.0.1 only, the window at 1280 × 800.
- `rm -rf /tmp/cmdmx-fxw`
- Daemon: `cd subprojects/engine && cargo run --release -p cmdmx-daemon -- --no-sacn --no-serial --ipc-port 7461
  --show-dir /tmp/cmdmx-fxw/Shows` (the Demo show; set its Art-Net node to 127.0.0.1 before anything else).
- App: `cd subprojects/app && swift build -c release`, then `.build/release/CMDMX --ipc-port 7461 -workspace 4`.
- Art-Net listener on universe 0. Demo washes 101–104: 9 channels from 9, 18, 27 and 36 (Dimmer, Pan, Pan fine, Tilt,
  Zoom, R, G, B, White).

## A slow circle (FX-97..100, FX-104)
- [ ] Stap 1: washes 101–104 at full, the **Circle** look, Spread 360°: Speed reads seconds a round with the BPM beside
      it, and four dots run clockwise over the outline.
- [ ] Stap 2: type 20 in Speed, Return: "20 s a round · 3 BPM"; on Art-Net Pan goes round in 20 s. A dot takes as long.
- [ ] Stap 3: drag the Speed slider: the dots go faster or slower from where they are, without a jump; put it back near
      20 s. All the way left: *stopped*, the dots stand still, and so does Pan.
- [ ] Stap 4: Direction ←: the dots run the other way; ↔: there and back. **Cycles** 1 on the Advanced tab: after
      one round the dots and the lamps stand still; Restart runs them once more. Back to ∞.

## A chase on a BPM master (FX-98, FX-101)
- [ ] Stap 5: a BPM master at 60; pars in group 3, **Dimmer chase**, *Follows* › **BPM 1**: Speed is grey and says "follows
      BPM 1"; one par after the other is up on Art-Net, a round in 1 s; the dots keep
      that pace (at Spread 0° there is one dot to time).
- [ ] Stap 6: the master to 120: the dots go twice as fast, as Art-Net does.

## A step effect (FX-97, FX-102)
- [ ] Stap 7: record a step effect of three colours: while it records the dots stand still, the Shape tab is open and the
      three *Goes to* buttons are grey; after **Finish** the dots run over the blocks.

## A pixel effect (FX-97)
- [ ] Stap 8: placed fixtures that all mix colour, at full, **Rainbow wipe**: each dot stands at its place on
      the plan in the colour its lamp has on Art-Net. Turn **Angle** to 90°: the colours run the other way over the dots and over the lamps.

## Reduce motion and hidden windows (FX-98)
- [ ] Stap 9: started with `-reduceMotion YES` the dots stand at their offsets; a pixel effect keeps its live colours.
- [ ] Stap 10: another workspace, and the window covered: the app uses no more CPU than with *Reduce motion*; back on
      Shapes the dots run again.

## Goes to (FX-103)
- [ ] Stap 11: a circle, **Playback**: lit, "Tap an empty fader"; tap it again: off, and the message goes. **Playback**,
      then an empty handle: it holds the circle; the button is off. Clear, its fader up: Pan and Tilt run on Art-Net.
- [ ] Stap 12: **Cue**, "Tap the fader of a cue list"; tap the list's handle, **Append** on the softkeys: the list has a
      cue more, and on its Go the circle runs.
- [ ] Stap 13: **Palette**: Groups + Palettes shows, "Tap an empty palette"; tap an empty position cell: the palette is
      there and Shapes is back. **Palette** again, then Esc: Shapes is back and nothing is recorded.
- [ ] Stap 14: **Palette**, then F5: Shapes, the button lit; a tap on it cancels. **Palette**, then F4, then Esc: Playbacks
      stays.
- [ ] Stap 15: while a palette is edited (Edit) the three are grey, as the Record key is.
