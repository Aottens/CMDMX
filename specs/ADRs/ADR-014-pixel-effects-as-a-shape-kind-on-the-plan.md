# ADR-014: Pixel effects are a shape kind sampled at places on the plan

**Status:** accepted (owner, 2026-12-09: "Akkoord, alles", every recommendation of P2-10)
**Date:** 2026-12-09
**Origin:** IDEA-33 part 7 (pixel / matrix effects), IDEA-58 half 1 (video pixel-mapped onto the rig)
**Amends:** ADR-011 decision 2 (shapes are built in): one more kind, `Map`, whose value depends on where a member hangs

## Context
Every shape runs through its members by their order: FX-07 gives each a position and the phase follows it. A pixel
effect runs over the rig by where things hang: a gradient wipes across the stage, a ring spreads from the middle, text
scrolls over a wall of bars. Titan's Pixel Mapper draws shapes, text and images onto a per-group layout that is kept
apart from everything else, in up to four layers of its own. grandMA3 plays a bitmap (an image, a video, NDI) onto a
canvas laid over the selection grid. Both sample a 2D picture at each fixture or cell. Since P2-03 every fixture has a
real place on the plan (`plan.md`), and IDEA-58 asks that a video stream later be one more picture, not a second mapper.

## Decision
1. **`Map` is a shape kind.** Its entry holds a source and an output instead of a function of the phase. Speed sources,
   masters, cycles, the stack, cues, effect palettes, Mask and Swop apply unchanged; the order-based keys (spread,
   wings, groups, blocks, flip, phase, `size_to`, `speed_to`) do not.
2. **The plan is the layout.** A member's canvas point is its place on the plan, scaled into the members' bounding box.
   There is no second layout per group: where a fixture hangs is the one truth that the plan, pixel effects and the 3D
   visualiser (IDEA-41) read.
3. **Cells get places** in a line through their fixture, turned with it, at a pitch per fixture. A whole fixture with
   cells is mapped per cell.
4. **A source is a picture behind one interface**: given a canvas point and the clock, it returns a colour. Bands
   (linear, radial, sweep), noise, text and imported images are the first; a video stream can be added later without
   touching the mapper.
5. **Output is colour, dimmer from brightness, or both.** Other attributes stay out.

## Consequences
- Pixel looks sit in the Looks gallery and in cues next to every other look, and layers come from FX-62, not from the
  effect itself.
- A show stores images (at most 256 × 256 each), so it grows; the autosave writes them as it writes the rest.
- An unplaced fixture cannot be in a pixel effect: placing the rig becomes part of programming one.
- Two pixel looks on different groups cannot share one canvas: each entry has its own bounding box.

## Alternatives considered
- **A pixel mapper apart from effects** (Titan): its own layouts, layers and playback. Rejected: a second layout to
  keep in step with the plan, and a second set of layers, speeds and masters.
- **A canvas laid by hand over the plan** (grandMA3's canvas rectangle): more control, one more thing to set before
  anything lights. Kept as a later option: `centre` and `zoom` cover the usual need.
- **Cell positions from the GDTF geometry**: exact for imported profiles, absent for our own and for older shows.

## Reversal trigger
Operators need one picture over several selections at once, a canvas that does not follow the members, or pixel
mapping onto attributes other than colour and dimmer.
