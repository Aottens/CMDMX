# ADR-013: Step effects are a shape kind whose entry holds its steps

**Status:** accepted (owner, 2026-12-08: "Akkoord, alles", every recommendation of P2-08)
**Date:** 2026-12-08
**Origin:** IDEA-33 part 5 (step / key-frame FX); ADR-011's reversal trigger ("their own waveforms")
**Amends:** ADR-011 decision 2 (shapes are built in): one kind, `Steps`, is the operator's own

## Context
ADR-011 made every shape a built-in function and kept user key frames for later, because a free key-frame editor is
what made ONYX slow. ColourMix (2–8 colours) covered the colour chase. IDEA-33 part 5 asks for the rest: a chase of
positions, a sequence of looks with uneven times, a figure recorded on stage. Titan records key frames from the
programmer or from palettes, each with a start, a fade width and a curve; grandMA3 builds phaser steps from presets or
values with width, transition and acceleration, absolute or relative, and sizes them from their centre. Where the steps
live decides how much of the effect model they reuse.

## Decision
1. **`Steps` is a shape kind.** Its entry holds 2–32 steps instead of a built-in function. Everything an entry has
   (members, spread, wings, groups, blocks, direction, speed sources, masters, cycles, stack, cues, effect palettes)
   applies unchanged.
2. **A step holds one value or one palette reference per attribute**, never a value per fixture: a palette resolves per
   member, so a step effect stays usable on any selection and as an effect palette.
3. **Timing per step**: a time weight, a fade share and one of four curves, evaluated like ColourMix's crossfade.
4. **Size**: absolute (mix from the base) by default; relative around the centre of the steps for scalar attributes.
5. **Recording as Titan**: *Add step* from the programmer, the entry silent until *Finish*.

## Alternatives
- **A separate step-effect library** (named user effects, ONYX-like): a second model beside entries, and the pool fills
  with numbered effects; an effect palette already gives sharing.
- **Values per fixture in a step** (grandMA3 phaser values): exact, but ties the effect to the fixtures it was made on.
- **A free curve editor** (Titan's per-frame curve drawing): powerful and slow to use; four curves cover the asks.
- **Grow ColourMix to any attribute**: a colour list per entry is too narrow a container for positions and mixes.

## Consequences
- `effects.md` FX-69..75; show schema 23 (SHW-39).
- The catalogue lists `Steps`; the Looks window gets a *Step effect* tile and the Effect editor a step strip.
- Per tick a step entry looks up its step from boundaries computed at edit time; no allocation.

## Reversal trigger
Operators need a value per fixture in a step without palettes (then allow per-member overrides), or keep asking for
curves the four do not give (then a curve editor).
