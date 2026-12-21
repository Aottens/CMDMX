# Band gig

## Venue
A club of 600 standing, a four-piece rock band, a 90-minute set. You busk the show live; there is no time to program
cue lists per song.

## Rig
| Qty | Fixture | Mode | DMX (universe 1) | Where |
|---|---|---|---|---|
| 6 | Chauvet Rogue R2 Spot | the standard mode | 1, 21, 41, 61, 81, 101 | back truss, evenly spread |
| 8 | Stairville LED PAR64 MKII RGBW | 8 channel (or the nearest mode) | 201–257 by 8 | front truss, a wash |
| 4 | Showtec Pixel Bar 12 RGBW | the mode with every cell | 301, 351, 401, 451 | upstage floor, standing upright as an LED wall of four bars side by side |

## Ready when you start
The show is open and patched with this rig, and the output is set by the house. Nothing else is programmed.

## Goal
A page of faders and buttons you can busk the set from:
- A few colour looks for the wash and the spots (at least red, deep blue, amber, white).
- Movement: the spots in a slow sweep for ballads and a fast fan for the loud songs, and a way to stop it.
- A chase on the wash that steps in time with the music, with its speed set by tapping.
- The LED wall of four bars plays a moving picture across all four bars as one surface: a colour wave or a gradient
  that moves, in the colours of the look that is on.
- A strobe button and a blackout.

## Time box
60 minutes of work and at most 250 tool calls.

---
## Orchestrator only
**Setup:** patch the rig over IPC (`patch.add`), numbers 1–18, with the four pixel bars placed side by side on the
plan, before the LD starts.
**Check:** `show_state playbacks` and `effects`: colour palettes or looks, a movement effect on the spots, a chase on
the wash with a tap tempo, and a zone (Composer) over the four bars; a scene snapshot with the zone running shows one
picture across the four bars; Art-Net shows the bars' cells changing over time.
