# Effects meeting each other and a Go: CMDMX itself
Measured 2027-01-02 in a throwaway clone of `origin/main` (`0ddb0da7`), with the sheet's rig, looks and lists (`console-comparison-effects-tryout.md`). The app was not started and nothing went to a network: the engine ran in a test and its
bytes were read from the frame every 25 ms. So these are exact numbers, not readings of a screen. The test, the rules tried and the core tests that fail with them are in `docs/research/tryout-captures/cmdmx/effects/` (`effects_sheet.rs.txt`, `trial.patch`, `core-tests.txt`); only what the test printed is not committed (`tryout-captures/cmdmx/effects/` in the main checkout).
First what it does now, then the question to the code and the simpler rules tried in the clone. All values are bytes; 128 is 50 %, 204 is 80 %. The advice is in `console-comparison-effects.md`.

## 0 to 2: who is seen
| | CMDMX |
|---|---|
| 0 | the wave starts at its own beginning (lamp A at its lowest) with the fader; closed for 3 s and opened again it starts again |
| 1a, c | W60 with W30 at the same point of the wave: **the higher**, 0–153 |
| 1b | the same, opposite: the higher of the two at every moment, 51–153, with bends |
| 1d | W30 at high priority: 0–77, also when W60 comes later |
| 1e | two relative waves over a level: **the newest alone**, 102–153 |
| 1f | relative wave over 50 %, then W30: nothing to see, the highest stays 51–204 |
| 2a, c | wave and a level of 20 %: **the higher**, 51–153, flat at the bottom; the order does not matter |
| 2b | wave and a level of 80 %: the level, still, at 204 |
| 2d | relative wave over 50 %, then a level of 80 %: the wave goes on around 80 %, cut off at 255 |

After each, the second let go: the first is back at once, in its old beat.

## 3: to half the size
The wave comes in evenly over the 10 s. At the Go the size goes evenly from 204 to 102 in the 10 s, no step (at most 3 per 25 ms), the beat is kept. A cue that says nothing about the lamps lets it go on.

## 4: from an effect to a level
| List | Seen |
|---|---|
| V, V0 as the sheet has them | **the wave does not end.** It goes on unchanged, 76–179 and 0–204, read to 16 s; the level of cue 2 is not seen at all |
| V, cue 2 on *Block*, fade 10 s | the wave shrinks evenly in its old beat, flat at 10 s. **The average dips from 128 to 96** at 4.6 s, and comes back |
| V0, cue 2 on *Block* | shrinks evenly, dark at 10 s |
| V, *Block*, fade in 4 s, fade out 0 s | **all four lamps dark at the Go**, then up to 128 in 4 s |
| V, *Block*, fade in 0 s, fade out 4 s | shrinks evenly, the average stays 128 |
| the other way: a level of 50 % to the wave 30–70, in 10 s and in 4 s | grows evenly, the average stays 128 |

So FIX-291's dip is there in one direction, from wave to level, and its worst case, which the record had only by reading, is now measured.

## 5: to another effect
To 4 s per cycle: the wave speeds up by degrees over the 10 s, no step, size unchanged, 4 s per cycle from 10 s on.

## 6: the Go comes while the effect is still coming in
| Cue 3 | Seen |
|---|---|
| as the sheet has it | the wave grows on to its full size, 0–204, and stays: it does not end, as in 4 |
| on *Block* | **it grows on first**: half swing 30 at the Go, 43 at 3.8 s, then smaller, flat at 10 s (FIX-299) |

## 7 to 9: fader, clock, movement
- **7.** Fader at 50 %: an absolute wave gets half the level and half the size (0–77); a relative one half the size around the level, which stays (89–166). At 0 both are still.
- **8.** Two playbacks keep their own clocks: started 3 s apart, they stay 3 s apart.
- **9 a.** A second movement on Pan: only the newest, with a step of 7 at the Go (M1 was about there by chance; the step depends on where it stands).
- **9 b.** In 10 s: the old one gives way evenly, no step.
- **9 c.** With its fader at 50 %: half of the old one stays, half of the new one comes: Pan 117–136 after 11 s, where the new one alone is 121–134.
- **9 d.** A new place: the movement goes on around it, in the same beat, with a step to the new place.

## What is seen while recording, and what comes back
Not on the sheet, added after the Eos run. A list runs the wave 30–70. The operator sets the four lamps to 50 % in the programmer: **the light stands still at 128**. That is recorded as cue 2 (four levels, no effect, on *Track*). Cleared, and the list played again:
at cue 2 **the wave goes on, 76–179, and the 50 % is never seen.** So the list does not give back what the operator recorded. In grandMA3 the wave ends by itself; Eos records a *stop* along with the level; MagicQ behaves as CMDMX, except that there the level does move the wave.

## The question to the code
**What do the rules of a Go cost, and is there one that carries them?**

FX-26 is the largest of the effect criteria, and 6 of the 15 open fix records on effects are about it. In the code a list keeps two accounts for a dimmer: the fades of its stored levels (`ListRun::transition`, `cuelist.rs`) and, per lamp, the chain of effects each Go made it show (`CueFx::shown`, `engine.rs`).
They do not know of each other. When a level takes over from a wave, the level climbs from 0 in one while the wave goes down in the other; that is the dip, and with a fade out of 0 it is the dark stage. An earlier fade in runs on under a later fade out in the same way; that is the growing.

Three rules were tried behind a switch, about 90 lines together (`trial.patch`, with the captures):

| | The rule | Lines, about |
|---|---|---|
| **A** | A level stored in a later cue ends a wave that gives a level of its own, without *Block*. A relative effect, a movement and a dip go on | 8 |
| **B** | The chain also knows the stored level: **a Go goes from what is there to what the cue asks for**, in one fade | 75 |
| **C** | What was still coming in stays where it is at the Go, and grows no further (what the owner chose for FIX-299) | 7 |

| | Now | With A | With A and B | With A, B and C |
|---|---|---|---|---|
| Recorded 50 % over the wave, played back | 76–179, the wave | **128, still** | 128, still | 128, still |
| V as the sheet has it, without *Block*: the average on the way to 50 % | the wave never ends | dips to 96 | **stays 128** | stays 128 |
| V, *Block*, fade in 4 s, fade out 0 s | all dark at the Go | all dark at the Go | **stays 128**, the wave gone in 4 s | the same |
| V, *Block*, fade in 0 s, fade out 4 s | shrinks over 4 s | the same | **at once**: the time of the level counts | the same |
| A level of 80 or 20 % hidden under the wave, then 50 % | average up to 147, or down to 108 | the same | stays 128 | stays 128 |
| A Go to 20 % half way | goes on from there, no step | the same | the same | the same |
| A movement, then a new place in the same list | goes on around it | the same | the same | the same |
| G with *Block*: half swing after the second Go | 30 → 43 | the same | the same | **never above 30** |

**2000 random lists** of five cues, each giving 50 % by a level, by a still shape or by both, with Gos at random moments, also in the middle of fades:

| | Now | With B |
|---|---|---|
| Leave 50 %, fade in and out the same | 1095 | **29** |
| Leave 50 %, fade in and out may differ | 1094, of which 272 go (nearly) dark | **29**, none dark |

The 29 left are all of one kind: a level whose own fade still ran, unseen, under a shape. **1000 random Gos** while a wave comes in: now it grows on after the Go in 822, by up to 75 of 255; with C in none.

**What the trial does not show.** With several lists of different priorities, faders half open and *Stop*, lights that should stay at 50 % still leave it in 237 of 600 random shows, and in about as many with the rules. The trial does not touch what makes them: with lists on *Track* and all levels starting
together it is 127 of 600. So the rules do not make overlaps between lists flat.

**The other tests of the core.** As it is, all 2577 pass. With A one fails, with B four, with C two, with all three together five:

| Test | With | Why |
|---|---|---|
| `fx_26_stacked_shapes_show_the_top_one_…` | A, B, C | It works out the light by the old rules; it would be rewritten with them |
| `fx_26_shapes_that_follow_each_other_without_end_stay_few` | C | Gos that overlap without end pile up (40 runs), because what is held is never forgotten. Foreseen in the question to the owner of 2026-12-30 |
| `eng_31_random_shapes_come_in_and_go_without_a_step` | B | 3 of 200 shows step, by 23 to 40, at the moment the Go's fade ends. Each time another look is on the same lamp. Before the step the light is **darker than it is now** (63 against 149): the level in the chain hides the other look more than it should |
| `tml_09_also_with_effects_in_the_cues`, `tml_09_let_go_on_the_way_from_a_shape_to_a_level` | B | Jumping to a moment in a timeline gives other light than playing to it (97 against 0, 252 against 213). The cause was not found |

A as tried looks at *absolute* and not at the attribute, so it would also end an absolute movement (FX-05) when a later cue stores Pan or Tilt; that was not tried, and a build has to leave movements alone.
So **A stands by itself in 8 lines. B is shown for one list and not for looks that overlap**: there the trial is wrong, and a build has to solve it. What B costs is not known; the 75 lines are the least. Only the core was run, not the daemon, the protocols or the app.

## Highest or newest between playbacks (FX-63)
Not changed in a trial. Measured, the highest asks nothing extra: level, size and release all follow the fader. The newest alone would need what the movements have (FX-62's stack, with a crossfade for a playback that comes in or goes out), and 4 of the open fix records are about that stack. So the newest is not the simpler rule here.

## Does rule A change existing shows?
It does where a later cue of a list stores a level on a lamp on which an earlier cue's wave still runs. `Kerk.cmdmx.json` holds no cues yet, and none of the eleven shows in `tests/fixtures/shows` has such a cue. The show on the Mac in the church was not seen.
