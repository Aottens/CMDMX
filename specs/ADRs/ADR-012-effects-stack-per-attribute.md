# ADR-012: Effects stack per attribute: each entry replaces or adds

**Status:** accepted (owner, 2026-12-08: "Akkoord, alles", every recommendation of P2-07)
**Date:** 2026-12-08
**Origin:** IDEA-33 part 4 (layered effects per attribute), ADR-011's reversal trigger
**Amends:** ADR-011 decision 3 (last bullet: "at most one effect per attribute"); `engine-merge.md` ENG-15;
`effects.md` FX-14, 18, 19, 21, 22, 25, 26, 27

## Context
ADR-011 kept one effect per attribute (ENG-15): among the sources with an effect on an attribute, the top one acts.
That made the result easy to predict, and its reversal trigger named the way out: "allow adding layers with a fixed
order". IDEA-33 part 4 asks for that: a tilt bounce on top of a running circle, a hue shift on a rainbow, two
playbacks with dimmer shapes over the same pars. Titan says several shapes on one fixture combine; grandMA3 keeps
absolute and relative values apart so they can be combined. Neither manual says how, so the rule is CMDMX's own. It
must keep every existing show byte-identical and keep a plain tap on a look swapping effects, as today.

## Decision
1. **Every entry says `Replace` or `Add`.** `Replace` is the default and is what every entry was until now.
2. **One order, one walk.** Per member and attribute the entries are ordered as ENG-15 orders sources (priority, then
   activation, then playback id; within an owner by list position; tracked entries below a cue's own). From the top,
   the `Add` entries are taken down to the first `Replace` entry, which is taken too and ends the stack. The value is
   built bottom up: the `Replace` entry on the base, each `Add` entry on the value below it; a relative entry adds its
   offset, an absolute one gives its own value. One clamp at the end. With no `Add` entry this is ENG-15.
3. **Intensity shapes of playbacks are not stacked.** A playback's absolute entry on an `Htp` attribute takes the
   place of that playback's own level (FX-25, CYC-04) and merges HTP with the other sources. This widens FX-25 from
   the top playback to every playback.
4. **Titan's Shape Behaviour per playback**: `Overlay` (as now) or `Ltp`, where a later base value of the same or
   higher priority stops the playback's shape on that attribute until its next cue.
5. **No allocation, no limit.** The stack is found by walking the sources twice per member and attribute, never stored.

## Alternatives
- **Everything adds** (Titan's "combine"): busking a circle on top of a cue's circle makes one odd shape, and existing
  shows change. Rejected for the default; `Add` gives it where it is asked for.
- **Layers only inside one owner** (the programmer or one cue): simpler, but a tilt bounce on top of a running cue,
  the main use, would be impossible.
- **Fixed layer slots** (grandMA3-like layers 1–n): more to learn and to show; the order of sources already exists.
- **Other ways to combine** (multiply, highest-takes-precedence on `Ltp`): left for later; adding covers the asks.

## Consequences
- `effects.md` FX-62..68; ENG-15 carries an amendment note; show schema 22 (SHW-38) for `stack` and
  `shape_behaviour`.
- The programmer may hold several entries on one member and attribute; FX-14's swap stays for a plain apply.
- Cue changes pair entries by shape in list order (FX-26 as amended); tracking keeps a cue's own entries above the
  tracked ones.
- The app gains an *Add layer* switch, *Stack* in the editor, layers in the Effects window and *Shape behaviour*.

## Reversal trigger
Operators find adding too blunt (they want multiply or highest-wins), or keep stacking by accident (then make the
*Add layer* switch momentary).
