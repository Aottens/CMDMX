# A fader pulled down by hand over a look of lower priority

Kind: decide

A look of high priority stands at full over a look that also stands at full. A Release now glides back and nothing moves
(FIX-283). Pulling its fader down by hand still dims the lamps to 0 with the fader, and at 0 the look below is back at once.
Keep that (the fader dims what it holds, as in 0.14.0), or let the fader glide to the look below as well?
