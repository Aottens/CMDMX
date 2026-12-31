# ADR-017: A look that was let go stays in the merge, and nothing else is kept

**Status:** accepted (owner, 2026-12-31)
**Date:** 2026-12-31
**Origin:** LGT-02; FIX-214..227 and 283 came from the old way

## Context
ENG-28 made coming in one rule. Letting go did not follow it: a Release worked out a snapshot of levels per lamp, and a second merge kept those right
beside the first, with a rule per kind of overlap. A first rebuild (#679, closed) put the look in the merge but kept two promises that needed notes and an exception.

## Decision
1. **What goes is a look like any**, held as it was, its level and cover times a part that runs from 1 to 0. Merge, dips, effects and Explain read it as they
   read a playback that stands. It starts from the cover the merge gave it, not from full.
2. **The hand's timed Clear is the same** at the hand's priority.
3. **Every attribute has a ground**, what it gives with nobody on it: 0, and full for the virtual cell Dimmer. So no kind of attribute lets go by a rule of its own.
4. **Nothing else is remembered.** Hidden light may show on the way (ENG-30).

## Consequences
- A new case needs no rule. When one seems to, the design is wrong: stop and ask the owner.
- What goes does not depend on the playback any more, so it can be fired again or edited meanwhile.
- The on/off rules of effects still switch as the last level on a lamp ends (FIX-304).

## Alternatives considered
#679 (a note per fall, the cell's exception); gliding from the light on stage (`docs/research/release-from-output/README.md`), which lost.

## Reversal trigger
A rule for one more case is needed.
