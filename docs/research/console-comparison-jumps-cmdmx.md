# After a jump the stage is right: CMDMX's own engine through the same sheet
Measured 2027-01-02 in a throwaway clone of `origin/main` (`0ddb0da7`), with the sheet's rig, list and timelines (`console-comparison-jumps-tryout.md`). The app was not started and nothing went to a network: the engine ran in a test and
its bytes were read straight from the frame, every 25 ms. So these are exact numbers, not readings of a screen. The test and the patch are in `docs/research/tryout-captures/cmdmx/jumps/` (`jumps_sheet.rs.txt`, `experiment.patch`); only what they printed is not committed (`tryout-captures/cmdmx/jumps/` in the main checkout).
The advice is in `console-comparison-jumps.md`.

## What CMDMX does, in the sheet's order
Lamps A B C D as bytes (255 is full), E as its colour.

| Try-out | Seen |
|---|---|
| 0, cues in order | 1: A 255, E blue. 2: B 204. 3: C 153. 4: A 128, C 0, E red. 5: D 255. 6: A 0, B 0 |
| 1, cue 1 → 5 | The whole state of cue 5 (also B of cue 2, A and E of cue 4), everything in **cue 5's 10 s**; half way at 5 s |
| 2, cue 3 → 5 | The same; C goes out in those 10 s |
| 3, Back from 5 | D goes out in **cue 4's 7 s**. 6 → 2: whole state in cue 2's 20 s |
| 4, a jump in the middle of a fade | No step. B stood at 41 on its way to 204 in 20 s; cue 5 holds B at the same value, so B **goes on in its own time** (92 at 5 s, 143 at 10 s, 204 at 16 s) while the rest takes 10 s |
| 5, timeline of looks: 5 → 60, 25, 35, 45; 60 → 5, 25 | In the same tick the light that playing there gives, also in the middle of a fade (to 25: B 128, half way). Compared with an engine that played on, every tick for 10 s: **difference 0** in all six |
| 5, list on a timeline: 10 → 55, 45; 55 → 10, 2 | The same, **difference 0** in all four; before the first event all off |
| 5, paused (5 → 25, 60 → 25) and started at 25 | The same light at once; the fade that was under way runs on to its end, paused or not |
| 6 a, P2 on by hand, then the timeline starts | P2 stays on; the clip at 20 takes it over without a dip |
| 6 b, the jump back to 5 with P2 and P4 on by hand | P2, which is also on the timeline, goes **out** at the jump, as playing to 5 would have it. P4, which is not on it, is never touched |
| 6 c, P2 let go by hand at 25, then a jump to 47 | P2 stays out while the timeline plays on; the jump brings it back at full |
| 6 d, Stop, then Release | After Stop all stays as it is. Release fades out what the timeline drives, each in its own time; P4 stays |

Try-out 7, one dark look relieves another over a lit one. Highest level of lamp A, which should stay 0:

| | let go over 5 s | let go over 0 s |
|---|---|---|
| a, by hand | 0 | 0 |
| b, a clip relieves a look by hand | **170** | **255** |
| c, a timeline relieves another timeline | **170** | **255** |
| d, on one timeline | 0 | 0 |

So FIX-316 is there, and it is a difference **within** CMDMX: the same two looks give other light by hand than with a timeline in between. In grandMA3, MagicQ and Eos hand and timeline gave the same light as each other.

## Beside the three
| | CMDMX | Nearest |
|---|---|---|
| Jump in a list | whole state, in the target cue's time | grandMA3, MagicQ |
| Back | that cue's state, in its time | grandMA3, MagicQ |
| Middle of a fade, in a list | no step; a fade to the same value goes on | grandMA3 |
| Jump on a timeline, running or paused | the exact light of playing, at once | **none** |
| A look by hand that is also on the timeline | stays until its clip, or until a jump | MagicQ |
| One look relieves another | stays dark by hand, lights with a timeline | MagicQ and Eos (LTP) by hand, **none** for the difference |

## The question to the code
**What does the exactness of TML-09 cost, and is there something simpler?**

A jump plays the events again, each at its own moment, through the same code as playing. `engine/timeline_run.rs` is 2649 lines. Only for jumps are `timeline_jump` (52), `jump_plan` (152) and `timeline_skip_rounds` (73). The larger part (what happens between two
events, the order of moments) is there so that playing itself does not depend on where the ticks fall, and would stay with any jump.

`jump_plan` exists for speed: in a large show not everything can be played again, so it picks what matters. Three ways were tried beside it, on 2400 random shows of 20 s with one jump each (400 of each of six kinds: looks, groups, clips on lists, effects, cells, clips that meet).
These shows pile up to six looks on six lamps, so the shares are far higher than in a show someone made. *Settled* is 30 s after a pause, when every fade is done.

| How a jump works | Light differs at once | Settled: intensity differs | Settled: position, colour or zoom differs (on a lit lamp) | The jump itself, a song (20 tracks, 500 items) / TML-02's limits, at 99 % |
|---|---|---|---|---|
| As it is | 0 of 2400 | 0 | 0 | 24 ms / 19 ms |
| **Everything again**, no plan | 0 of 3600 (another set, whose jumps all lay near the same moments) | 0 | 0 | 28 ms / **446 ms** |
| **The plan's minimum**, always | 230 of 2400 | **0** | 187 (88) | **4 ms** / 18 ms |
| **Only the last event of each track** | 1395 of 2400 | 72 | 955 (567) | 2 ms / 9 ms |

What that says:
- **There is no free simplification.** Everything again is the simplest code and exact, but takes up to half a second in the largest show. Only the last event is short and quick, and leaves wrong intensity standing in 3 % of these shows, so it would break "the right looks are on" too, not just the exact fade.
- **Nearly all the difficulty is in one sentence of TML-09:** *a clip that is over leaves its position, colour and beam values behind*. With the plan's minimum the intensity was right every time, in and after fades. What differed was only what earlier looks had left on a lamp.
  To know that exactly, the whole history before the jump is needed.
- **The three programs do not promise this.** None gave the exact light in the middle of a fade, and two do nothing at all until the next event. What an ended look leaves behind after a jump was not on the sheet, so nothing is claimed about it.
- **TML-34's 10 ms is not met** on this Mac: 19 ms at the limits and 24 ms in the song. The tick is 25 ms and costs 9 ms in this show without a jump. FIX-130 already names the song; the limits were under 10 ms when it was written. A tick that comes late after a jump is not wrong light. 100 jumps per row, one run, other programs open.

**The open fix records on TML-09** (130, 134, 169, 294, 310) are all about the last few of thousands of random shows, or about speed. In the sheet's ordinary shows nothing was found.

**The sentence of ENG-33** (*looks run by hand do not count*). In the clone every look on stage was counted, a change of one place:
- at 5 s b and c stay at 0, like a and d;
- at 0 s b and c still go to 255, because the look is gone before the first event comes;
- all 70 tests of `timeline_jump` pass.

This repeats what FIX-316 reports. Its second attempt was built again too: while a timeline plays, what covered in the last tick counts as well.
- **All four cases stay at 0, at 5 s and at 0 s.**
- A jump then differs a little from playing in a few shows, always in the middle of a fade: 20 of 1500 shows of lists (2 to 4 of 255), 8 of 2000 shows of clips (seven by 2 or 3, one by **10**), 4 of 9000 other random shows (2 or 3).
  Without the change the same 1500 lists give 0.
- On 6000 random shows, 30 s after the jump: **no difference at all**.
- All tests of the core: 2581 pass without the change; with it 2579 pass and 2 fail (`tml_09_a_clip_that_ends_over_an_older_one`, `eng_33_random_lists_give_the_light_of_the_same_gos_by_hand`). Both ask for 1 step and get 2 or 3 in a fade. The daemon was not run with it.

## Not measured
Chases and effects after a jump: TML-09 itself exempts them, they belong to area 3. Jumps by outside timecode: they take the same path in the code, not run here. Random shows with pixel maps were not part of the four-way table.
