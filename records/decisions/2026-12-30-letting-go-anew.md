# Letting go is built anew on the one-light design (LGT-02, ADR-017, owner)

**Decision:** design A: a look that was let go stays a source in the merge, held as it was, and its part goes to 0. LGT-02 is built anew on it.
**Alternatives:** finish the version that was built (`claude/lgt-02-letting-go`); leave letting go as it is for 0.15.0.
**Reasoning:** the faults of December came from a snapshot kept right beside the merge, with a rule per kind of overlap. The built version was right
but made that part larger; the owner chose the way with one rule. Its tests and random shows are the yardstick.
**Reversal trigger:** the code does not get clearly smaller, or a second exception beside the virtual cell Dimmer is needed; then the built version goes in.

Two choices with it (owner, 2026-12-30): two looks of different priority let go together follow the upper one, the one you saw, also when its time is
0 and that of the hidden one is not (ENG-30); a dim cell of a bar fades evenly with the bar, where it stayed at its level first (ENG-32).

Changes: 2026-12-27 — Cells without a Dimmer channel are held at their light, not at a factor (FIX-220)
