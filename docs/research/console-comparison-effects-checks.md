# Effects meeting each other and a Go: the reports checked
The main session of area 3 laid each report beside its raw data. The reports stay as they were written, under *Area 3* in `console-comparison-seen-<program>.md`; what has to be read differently is here. CMDMX's own engine is in `console-comparison-effects-cmdmx.md`, the advice in `console-comparison-effects.md`.

## The programs beside each other
Everything as the program comes out of the box unless it says so. Levels in percent. "Wave" is a dimmer effect of 8 s over four lamps; *absolute* gives a level of its own, *relative* moves around the level that is there.

| | grandMA3 | MagicQ | Eos | CMDMX |
|---|---|---|---|---|
| **1. Two absolute waves, two playbacks** | the newest alone | the newest alone | submasters (HTP as made): the higher; set to LTP: the newest alone | the higher |
| **1. Two relative waves** | the newest alone | the newest alone | the newest alone | the newest alone |
| **The second is let go** | **dark**: the first was switched off (*Off when Overridden*, default Yes); with No it is back in its beat | the first is back in its beat | the same | the same |
| **2. An absolute wave, then a level on another playback** | the level; the wave is gone | the wave goes on **on top of** the level | the higher; set to LTP: the level | the higher |
| **3. Go to half the size** | shrinks evenly, beat **not** kept | jumps in one frame, beat kept | shrinks evenly, beat kept | shrinks evenly, beat kept |
| **4. Go to a cue with a plain level, as somebody records it** | the wave shrinks evenly in its beat and **ends** | the wave **goes on**, until *F* is taken out of the cue's *Track* | recorded from Live the cue gets a *stop* by itself: the wave shrinks and **ends**. Typed in Blind without it: it goes on | the wave **goes on**, and the level is not seen at all |
| **4. On the way from a wave around 50 to a level of 50** | average stays 50 | average stays 50 | relative: stays 50. Absolute: **dips to 38** | dips to 38 (on *Block*) |
| **4. The same, fade in 4 s, fade out 0 s** | not run | not run | relative: stays 50. Absolute: dips to 37 | **dark at the Go**, back in 4 s |
| **5. Go to another tempo** | one fades into the other, no step | the tempo changes at once, no step | one fades into the other, no step | speeds up by degrees, no step |
| **6. Go while the wave is still coming in, to a level** | grows on first, then goes (half swing 10.5 → 16.5) | grows to full and stays (tracks; *F* out not run) | with the stop: only gets smaller. Without: grows to full and stays | grows to full and stays; on *Block* it grows on first (12 → 17), then goes |
| **7. Fader at 50, absolute wave** | half the level, half the size | the same | level halved, size not (0–45); set to *Intensity Master*: both halved | half the level, half the size |
| **7. Fader at 50, relative wave** | half the size | half the size | the size not; set to *Intensity Master*: half | half the size |
| **8. Two playbacks** | not run | each its own clock | each its own clock | each its own clock |
| **9. A second movement** | the newest alone; in 10 s it gives way evenly | the same | the same | the same |
| **9. The same with its fader at 50** | not conclusive | the old one gone all the same | the old one gone all the same | **half of the old one stays** |
| **9. A new place on another playback** | the movement goes on around it | the same | **stands still** at the new place | goes on around it |

**All three agree, and CMDMX with them:** of two relative waves or movements only the newest is seen; nothing is ever added up; a movement that comes in over a time gives way evenly; a cue that says nothing lets the effect go on; no step at a Go to another tempo.

**They differ among themselves:** whether a wave and a level of two playbacks go by the newest, the highest or on top of each other; whether the beat is kept.

**Where CMDMX stands alone:** the level of a later cue that is *not seen at all*. In MagicQ the wave goes on too, but there the level moves it up, so the operator sees that the cue did something.
In grandMA3 and, recorded from Live, in Eos the wave ends. And a lamp that is lit before and after a Go goes dark in between.

## grandMA3 (`88c11301` on `claude/effects-seen-grandma3-5a4d69`), checked 2027-01-02
The levels recomputed from the readings of the stored pictures; the earlier tries all agree with the report. **The report holds.** Not run: try-out 8, the values of *Auto Stomp*, 9 with *Off when Overridden* off. In 9 c it is not shown that the fader did anything: that series is the same as with the fader open.

## MagicQ (`f65db44d` on `claude/effects-seen-magicq-b3bf6c`), checked 2027-01-02
Recomputed from the raw Art-Net logs: 0 a, 0 c, 1 a, 1 d, 1 e, 1 f, 2 a, 2 b, 2 d, 2 e, 3 b, 4 a, 4 b, 4 c (V), 5, 6, 7, 8 and 9. **The report holds.** The logs of 1 b, 1 c, 3 c and 4 c (V0) were not recomputed one by one. The fade of 10 s of cue 2 in lists S and T was read on the session's pictures.
Four show files differ from before (`jumps.sbk`, `lastshow.shw`, `laststatus.dat`, `status.dat`); MagicQ writes them itself, and copies were made first. Its IP setting stays at an address of this Mac on its network. Not run: 6 with *F* out, 8 with *Sync next playback*, 9 c with *Fader controls FX size*.

## Eos (`60282a31` on `claude/effects-seen-eos-40bcd3`), checked 2027-01-02
Tries 1 to 9 recomputed from the `runs/*.csv` files with another script, 2 to 6 in both runs: every number agrees, and there the two runs agree with each other. Try 0 was not recomputed by itself; the same waves are in 1 and 2. The *stop* in the recorded cue, and its absence in the typed one, read by eye (`mark-list2-cue2`, `nostop-list22-cue2-mark`). The eight existing shows have the same checksums as before; three new ones were added.
**The report holds.** To keep in mind:

| Report | How to read it |
|---|---|
| No DMX | True: Offline sent nothing, not even to this Mac. The values are what Eos shows, read over OSC in tenths of a percent |
| 4 a absolute: a dip from 50 to 38 | The same dip as in CMDMX, for the same reason: the level climbs from nothing while the wave goes down. Eos has it with equal up and down times as well |
| Lists 22 to 28 | Typed in Blind, not in a saved show; fired with a cue command and not with a fader |
| The stop | Found by chance: nobody had asked for it. It comes when a level is recorded from Live over a running effect |
| The name of the session's first message | The session reported with the word PLACEHOLDER in place of its line; its commit, captures and closed program were checked instead |
