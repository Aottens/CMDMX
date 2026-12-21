# Busking from scratch

## Venue
A corporate event in a hotel ballroom: an awards night with a stage, a lectern and a dance floor after dinner. The rig
was hung this afternoon; the show file is empty, and doors open in two hours.

## Rig
| Qty | Fixture | Mode | DMX (universe 1) | Where |
|---|---|---|---|---|
| 4 | Martin MAC Aura | the standard mode | 1, 21, 41, 61 | front truss, evenly spread |
| 6 | Stairville LED PAR64 MKII RGBW | 8 channel (or the nearest mode) | 101–141 by 8 | floor, uplight on the drapes behind the stage |
| 2 | ETC ColorSource Spot | the standard mode | 201, 211 | front of house, on the lectern |

## Ready when you start
An empty show is open, and the output is set by the house. Nothing is patched.

## Goal
Patch the rig as the plot says, with sensible numbers and names, then make what you need to busk the night:
- Groups: all the wash lights, the uplights, the lectern spots, odd and even where it helps.
- Colour palettes for the night (the client's colours are deep blue and gold) and a few positions for the moving
  heads (stage centre, lectern, the dance floor).
- On the faders: a walk-in look, an awards look (lectern bright, stage in the client's colours), a dance-floor look
  with movement, and the lectern spots on their own fader.
Save the show under the name *Awards night*.

## Time box
60 minutes of work and at most 250 tool calls.

---
## Orchestrator only
**Setup:** none beyond the safe engine: the run's show folder holds one empty show with the Art-Net line on
127.0.0.1, open.
**Check:** `show_state patch`: 12 fixtures at the plot's addresses with the profiles asked; `groups` and `palettes`
hold the groups and palettes asked; `playbacks` holds the four faders; the show folder holds *Awards night*; Art-Net
shows each fader's look when it is raised.
