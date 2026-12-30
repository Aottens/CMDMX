# Does an effect that a Go takes away on its way in stop growing?

Kind: decide
Answer: A, every effect goes out from the size it has at the Go (owner, 2026-12-30)

A cue list fades an effect in over 4 s, and after 1 s comes a Go to a cue without it. The old fade in runs on under the new fade out, so the
effect first gets bigger and only then goes. Measured from its size at the Go: a movement or a relative dimmer effect 8 → 12 steps of DMX
with a fade out of 4 s, 8 → 22 with 12 s or with a delay out of 2 s; an intensity shape 12 → 18 and 12 → 36, as it does since FIX-290. A dip
stops at once (FX-26), a stored level goes from where it is (CUE-13).
A: every effect goes out from the size it has at the Go (recommended: as levels and dips do). B: as it is, the fades run on over each other.
A changes FX-26 and gets a build of its own; a list whose fades overlap without end then has to forget old effects in another way.
