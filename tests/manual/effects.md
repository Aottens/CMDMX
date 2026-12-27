# Effects checklist (FX-36..44) — template

The FX generator's home run (FXB-06, FX-44) and the Shapes workspace (FX-36..42), checked by hand
because there is no Swift test target (CLAUDE.md). Copy to `tests/manual/runs/<date>-FXB-06.md`
and tick it there. Claude drives the boring steps and listens to the Art-Net frames; the owner
judges by eye on the fixture tiles and says what feels wrong. Each step message shows done/total.

Setup: two terminals and a fresh shows folder so the real one stays untouched.
- `rm -rf /tmp/cmdmx-fx`
- Daemon: `cd subprojects/engine && cargo run -p cmdmx-daemon -- --no-sacn --show-dir /tmp/cmdmx-fx`.
- App: `cd subprojects/app && swift build && scripts/bundle-app.sh && open .build/CMDMX.app`.
- Art-Net listener on universe 1 (demo rig: washes 101–104 with Pan/Tilt/Zoom, RGBW pars 201–208,
  RGB+Lime pars 211–216, RGB pars 221–226, front spots 301–306). Groups: 2 washes, 3 pars,
  4 spots.

## The workspace (FX-36, 39, 40)
- [ ] The rail's **Shapes** entry is live with F5; F5, ⌘5 and the Main softkey **Shapes &
      Effects** all open it. It shows Looks and Fixtures on the left, Effect on the right half (FX-95).
- [ ] In the Shapes workspace the softkeys read Stop FX, Restart, Tap, Record (and Undo).
- [ ] With no effect, the Effect window says to tap a look; the encoders show the normal wheels.

## Looks (FX-37, 31)
- [ ] Nothing selected: every look is dimmed. Select group 3 (pars): the colour and dimmer looks
      light, Circle, Eight, Fan sweep, Tilt wave and Zoom pulse stay dimmed.
- [ ] Tiles are grouped Intensity / Position / Colour / Beam with their group hue and a small
      drawing of the shape. **Looks | Shapes** shows the raw shapes per kind and back.

## A dimmer chase (FX-44 a, FX-38, 41, 42)
- [ ] Select group 3, tap **Dimmer chase**: on the tiles and in the frames the pars run one after
      the other at 120 BPM (Claude: each of the 20 pars at full about 1/20 of a 0.5 s cycle in turn). The tiles show no
      output yet (IDEA-10): judge on a stage view of the frames.
- [ ] The Effect window shows Size, Speed (120, Free, beats 1), Spread 360° and the drawing with a
      dot per par spread over one cycle. Spread chip 0°: all dots together, the pars flash
      together; 720°: two runs. *Every n* 3: every third par together.
- [ ] Spread tab: Direction ← runs the chase the other way; Wings 2 runs it in from both ends (the
      drawing's dots mirror). Shape tab: Width is shown (square wave), Crossfade is not.
- [ ] In Shapes, tap I: the encoders show Dimmer; tap FX (or a look, or a chip): the
      effect wheels are back (FX-17, FX-40 amended).
- [ ] The encoders show Size, Speed, Spread, Phase with "100 %", "120 BPM", "360°", "0°"; turning
      Speed changes the tempo without a jump in the frames.

## A circle around a position palette (FX-44 b, FX-22)
- [ ] Select group 2, set Pan/Tilt somewhere off centre and record Positions cell 1. Clear, select
      group 2, apply the palette, then tap **Circle**: the washes circle around that position
      (Claude: Pan and Tilt run a sine a quarter cycle apart around the palette's values).
- [ ] Size 0 stops the movement on the palette's position; back to 20 %.

## A rainbow wave on the pars (FX-44 c)
- [ ] Select group 3, tap **Rainbow wave**: the colours run across the pars (Claude: hue offset
      per par, 6 BPM). The chips on top of the Effect window list Dimmer chase, Circle and Rainbow wave;
      tapping a chip makes it current.
- [ ] Shapes ▸ Hue shift on the pars with no colour set: in the drawing, in amber, "The base colour is white:
      Hue shift shows nothing".

## Speed on a BPM master with Tap (FX-44 d, FX-09, 10)
- [ ] Make a BPM master on a handle (Record ▸ BPM Master). Current effect the dimmer chase:
      *Follows*: **BPM 1**. Tap the master's tempo four times at about 100 BPM: the chase follows
      and lands on the beat (Claude: cycle length about 0.6 s).
- [ ] The **Tap** softkey on a Free effect sets its BPM; **Restart** starts all effects in step.

## A timed Go from a circle to an eight (FX-44 e, FX-26)
- [ ] Clear. Group 2 (the Demo Wash rests at Pan/Tilt 50 %), Circle; record cue 1 on a cue list. Clear, group 2 **Eight**; record cue 2.
      Give cue 2 a 3 s fade. Go cue 1, then Go cue 2: the movement crossfades over 3 s without a
      jump (Claude: no Pan/Tilt step between frames over the fade).
- [ ] Pull the cue list's fader to half: the eight gets smaller.

## An effect palette on another selection (FX-44 f, FX-22, 39)
- [ ] Group 3 Rainbow wave; Record, tap an empty Colours cell: the palette shows the rainbow's
      drawing. **Palettes** in the Looks window lists it.
- [ ] Clear, select 211–216 only, tap the palette in Looks › **Palettes**: the Effect window says
      "Intensity is 0: this effect shows nothing"; `@100`: the rainbow runs on those six pars only.

## Stop, Clear, Undo (FX-19, 20)
- [ ] **Stop FX** on the selected fixtures stops their effect; Undo brings it back.
- [ ] Clear with a time (`3` then Clear on the keypad): the effects shrink to nothing over 3 s, no jump.

## More forms (FX-49..53)
- [ ] Looks shows Candle, Lightning, Strobe burst, Pulse chase, Bounce (Intensity), Ballyhoo, Spiral, Star, Random
      position (Position), Fire, Water, Two-colour bounce (Colour), each with its own drawing; **Shapes** shows the new
      waves, paths and colours with theirs.
- [ ] Group 3, **Candle**: the pars flicker between about 70 and 100 %, never jumping (Claude: no step above 0.2 of
      full between frames). **Lightning**: dark with a double flash in about half the cycles (Claude: 12 BPM, flashes
      of about 0.15 s, 0.2 s apart).
- [ ] Group 2 at Pan/Tilt 50 %, **Ballyhoo**: a wide pan sweep with three tilt swings per cycle (Claude: Pan one sine,
      Tilt three per cycle, 8 BPM).
- [ ] Group 3 with intensity, **Fire**: deep red to orange-yellow (Claude: red stays high, green follows, blue 0).
- [ ] The Effect window's shape row: tap a flicker on a dimmer wave, a star on a circle: the shape changes, the rest
      stays; Pulse and Burst show Width on the Shape tab.

## Shapes on playbacks (FX-46..48)
- [ ] [Jij] A playback with a circle at 50 %, Handle tab *Shape size*: Fader shows half the circle, Fixed the whole circle, Dimmer shapes on fader the whole circle and a dimmer chase at half.
- [ ] [Jij] Another playback's Swop held: every other playback's shape stops at its base; with *Swop stops* Dimmer shapes only the dimmer shapes stop. Released, they carry on.
- [ ] [Jij] A static position cue with *Mask shapes* P, fired after a playback that runs a circle on the same fixtures: they stand still, the others keep turning; fire the circle again and it runs again.

## Open points
