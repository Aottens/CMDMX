# An effect gives way as far as the one over it is in (FIX-296, FX-62, owner)

**Decision:** an effect that comes in or goes by its master over another hides that one as far as it is in itself, as light does (ENG-29). In a PR of its own
after #680, before 0.15.0.
An absolute effect on Pan, Tilt, Zoom and the like
comes in evenly from what is there, also when it runs alone (FX-25): with the fader at half it stands halfway, where it moved half as far under its Top.
**Alternatives:** the jump of an absolute effect to its Top stays, as a known point; the cut stays: the lower effect stops in the tick in which the other is fired.
**Reasoning:** the light glides while the movement under it stopped at once; one rule for every layer also takes the exception for looks that are let go away.
**Reversal trigger:** an operator is troubled by a lower movement that shows through a look whose fader stands halfway.
