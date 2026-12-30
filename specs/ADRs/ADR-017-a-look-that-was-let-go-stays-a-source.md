# ADR-017: A look that was let go stays a source in the merge

**Status:** accepted (owner, 2026-12-30: design A of three)
**Date:** 2026-12-30
**Origin:** LGT-02; FIX-214..226 came from the old way

## Context
A lamp gets its light from looks of several priorities. ENG-28 made coming in one rule: every look asks for a part of the lamp, what lies
above it goes first, and what is left is for the look below. Letting go did not follow it. At a Release the engine worked out a snapshot of
levels per lamp, and a second merge kept those right beside the first, with a rule for each kind of overlap: another priority, a cell, an
effect, a Swop, a timed Clear. About 940 lines of `engine.rs` did only that.

## Decision
1. **A look that was let go stays a look.** It is held as it was at that moment, level and cover, dips over it included, and both go to 0
   over the release time. It is merged by ENG-28 with the rest. A timed Clear is the programmer let go the same way.
2. **What it frees goes to looks that stay, never to looks that go too.** Between two looks that go, the shade is that of the moment the
   second one went. Each held level notes it; nothing else is remembered.
3. **What a look shows is worked out by the ordinary merge** with that look as the only source, at the moment it is let go. So there is
   no second way of working out a level, a shape or a cell.
4. **One exception, the virtual cell Dimmer** (PRG-47): it only scales the master, so it cannot be held as a light of its own. A look that is
   let go keeps the factor that cell had, and the cell is the light of all looks, each times its own factor, over that of the master.

## Consequences
- A new case (another kind of source, another order of events) needs no rule of its own. When one seems to, the design is wrong: stop.
- Held levels do not depend on the playback any more: it can be fired again, edited or deleted while its light goes out.
- A cell without a Dimmer channel goes to 0 evenly with its bar; before, a dim cell stayed at its level for most of the time.
- The timeline comes on the same rule with LGT-03, and dips that follow each other or are taken away on their way in after that (FIX-299, 300).

## Alternatives considered
- **Finish the first build of LGT-02** (branch `claude/lgt-02-letting-go`): right in 2000 random shows of each kind, but a snapshot
  beside the merge still, and 290 lines more than before.
- **A new engine:** it ran three services; the faults sat in this one part (`records/decisions/2026-12-30-one-design-for-what-changes.md`).

## Reversal trigger
A second exception beside the virtual cell Dimmer is needed, or the part that lets go grows back to what it was.
