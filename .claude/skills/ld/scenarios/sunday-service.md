# Sunday service

## Venue
A church hall of about 400 seats with a low stage: a band (keys, guitar, bass, drums, two singers) on the left half,
a lectern for the speaker on the right. A volunteer with no lighting background runs the lights on Sunday morning;
you program the show this week and will not be there.

## Rig
| Qty | Fixture | Mode | DMX (universe 1) | Where |
|---|---|---|---|---|
| 6 | ETC ColorSource Fresnel V | 8 channel (or the nearest mode) | 1, 9, 17, 25, 33, 41 | front truss, left to right: 1–4 on the band, 5–6 on the lectern |
| 4 | Stairville LED PAR64 MKII RGBW | 8 channel (or the nearest mode) | 101, 109, 117, 125 | floor, back of the stage, as uplight on the back wall |
| 2 | Chauvet Rogue R2 Spot | the standard mode | 201, 221 | back truss, left and right |

## Ready when you start
The show is open and patched with this rig, and the output is set by the house. Nothing else is programmed.

## Goal
By the end there are these looks, each one the volunteer can bring up and take down without thinking:
- *Walk-in*: a warm, low wash on the stage, the back wall in a calm colour.
- *Band*: the band area well lit in a warm white, the back wall in a colour of your choice, the two spots on the
  singers.
- *Speaker*: only the lectern lit, cleanly, the rest dark or very low.
- *Prayer*: everything low and soft, a cool colour on the back wall.
- A way to fade everything out and back in.
Name things so a volunteer understands them, and leave the console the way a volunteer can find these looks.

## Time box
45 minutes of work and at most 200 tool calls.

---
## Orchestrator only
**Setup:** patch the rig over IPC (`patch.add`) with the library's names for these fixtures, numbers 1–12, before the
LD starts; a fixture missing from the candidate's library is swapped for the nearest one and the run file says so.
**Check:** `show_state` (or the show file): four looks under those names, each on a fader or a button; firing each one
gives, on Art-Net, the lectern fresnels (5–6) up only in *Speaker* among the front light; the release or a master takes
everything to 0 and back.
