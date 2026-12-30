# The first cue of a list fades its effects in (FX-26, FIX-285, owner)

**Decision:** a cue list that starts fades the effects of its first cue in over the cue's fade in, on an empty stage and over a look below.
It holds for whichever cue the list starts in, also by Go to cue.
**Alternatives:** the effect is there at once, as it was.
**Reasoning:** it is what the fade in says; a level in the same cue and an effect in a later cue already do so. A chase's first step still
starts at once: the owner was asked about cue lists, and a step may cut (ENG-31).
**Reversal trigger:** an existing show needs an effect at once in a first cue with a fade in, and a cue of its own does not help.
