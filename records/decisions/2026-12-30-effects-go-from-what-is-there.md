# A Go takes effects and dips from where they are (FIX-299, FIX-300, owner)

**Decision:** an effect that a Go takes away while it still fades in goes out from the size it has at that moment, and grows no further. A list
that goes from one dip to another goes straight from the depth that is there to the new one: two dips to 50 % keep the light at 50 %.
The owner took over the advice of the session on both questions. They wait until after LGT-03 and do not hold 0.15.0 up.
**Alternatives:** the old fade in runs on under the new fade out, so a movement first gets up to almost three times as big; each dip
fades by itself, so the light goes 50, 75, 50 %.
**Reasoning:** levels already go from what is there (CUE-13), and one rule for all that changes is what the design of this day is about.
**Reversal trigger:** an operator wants to see the light come up between two dips, or misses the rest of a fade in after a Go.
