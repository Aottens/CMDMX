# Small theatre

## Venue
A black-box theatre of 120 seats. A one-act play of about 50 minutes; the stage manager calls the cues and an operator
presses Go.

## Rig
| Qty | Fixture | Mode | DMX (universe 1) | Where |
|---|---|---|---|---|
| 8 | Showtec ACT Fresnel 150 WW | the mode with a dimmer channel | 1–8 by 2 (1, 3, 5, …) | front of house, a warm wash in two rows of four |
| 4 | ETC ColorSource PAR | 5 channel (or the nearest mode) | 21, 26, 31, 36 | side booms, two each side |
| 2 | ETC ColorSource Spot | the standard mode | 51, 61 | front of house, specials on the armchair and the door |

## Ready when you start
The show is open and patched with this rig, and the output is set by the house. Nothing else is programmed.

## Goal
A cue list the operator runs with Go only:
1. Pre-set: the armchair special at a low level, the house look off.
2. Lights up over 5 seconds: the warm wash, the side light in a pale blue at half.
3. Evening: over 12 seconds the wash drops to 40 % and the side light turns amber.
4. The door special snaps on (no fade) with the rest as before.
5. Slow fade to the armchair special alone over 20 seconds.
6. Blackout over 3 seconds.
Check the whole list runs with Go from the top, that you can go back a cue if the stage manager asks, and that a cue
can be changed after a rehearsal note ("cue 3 is too dark, take the wash to 50 %").

## Time box
45 minutes of work and at most 200 tool calls.

---
## Orchestrator only
**Setup:** patch the rig over IPC (`patch.add`), numbers 1–14, before the LD starts.
**Check:** `show_state cuelists`: one cue list with six cues in order with the fade times asked (cue 4 at 0 s); on
Art-Net, Go through the list from the top shows the wash, side light and specials in the levels asked, and cue 6 at 0
everywhere.
