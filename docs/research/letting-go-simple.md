# Letting go of light: which rules can we do without
The complete report. The owner's short version in Dutch is `letting-go-simple-nl.md`.

**Recommendation: do not build on PR 679. Build letting go from one rule, on `main`: it is the fader going down by itself, and nothing more.** That rule alone (S below) steps in
2–17 of 3000 random shows of each kind, where PR 679 steps in 16–400 and `main` in 456–1236, and in situations 1 to 6 it gives what at least one of three
programs was seen to give. PR 679 adds two promises: *light that was let go does not come back* and *a dim cell fades evenly with its bar*. Both open defects
sit in them. The first no program was seen to keep; the second Eos keeps and grandMA3's numbers do not. Without them two things look different on stage. Both
were the owner's choices of 2026-12-30, so they go back to him with their price. No feature goes.

For `letting-go-brief.md`, 2026-12-31; nothing in CMDMX changed. **Documented:** manuals, links in `letting-go-tryout.md` §3. **Seen:** values on each program's
screen, no lamps, read by a Claude session on the owner's Mac mini (grandMA3 onPC 2.5.1.1, Eos 3.3.11 Offline, MagicQ PC 1.9.8.3 Demo; `letting-go-seen-*.md`
on the local branch `claude/letting-go-seen-grandma3-963cf5`). **?:** unknown.

**The owner's answer (2026-12-31):** build on this research, not on the earlier choices. Letting go is built from the one rule, on `main`; PR 679 is not
the basis; in all three choices put to him the one rule holds, so his two choices of 2026-12-30 (looks let go together stay dark; a dim cell fades evenly
with its bar) lapse. Nothing was built yet: that waits for his word.

## What the programs do (seen) and the two designs (measured, `seven`)
In % of full; the looks are those of the try-out sheet.

| Situation | grandMA3 | Eos | MagicQ | PR 679 | S |
|---|---|---|---|---|---|
| 1 full look let go (10 s) over one at 40 | 40 after 10 s; as HTP after 6 s | 40 after 6 s | 40 after 6 s | 40 after 6 s | 40 after 6 s |
| 1 a High look at 20 let go over the 40 | glides to 40 | glides | glides (with an option) | glides | glides |
| 2 that 20 let go (10 s), 5 s later the 40 (2 s) | up to 31, then down | up to 40, then 0 in a step | up to 40, then 0 in a step | up to 30, then down | up to 30, then down |
| 3 in a release a full look comes in over 4 s | up from 70 | up from 70 | dips to 51, then 100 | dips to 50; at High no dip | as PR 679 |
| 3 … a High look at 20 over 2 s | holds 0.8 s, then 20 | 20 after 2 s | 20 after 2 s | 20 after 2 s | 20 after 2 s |
| 3 … a dark High look at once | 0 at once | 0 at once | ? (set up wrongly) | 0 at once | 0 at once |
| 4 the hand takes the lamp in a fade, then Clear | at once; back into the fade | the same | the same | at once; then **dark** | at once; back into the fade |
| 5 Clear with a time; in Blind; Blind on meanwhile | glides; stage stays; jumps to the end | glides; not in Eos | glides; stage stays; fade runs on | as MagicQ | as MagicQ |
| 6 an effect let go alone | runs on, shrinking | the same | the same | the same | the same |
| 6 look and effect let go at the dark moment | 0 up to 91 | 76 up to 78 | 55 up to 100 | up only to the look that stays | up to 75, then down to it |
| 7 bar at full, a cell at 20, let go | cell's number up to 100 as the bar's falls; its light ? | cell's number down to 0 with the bar's | each cell has a dimmer: evenly | evenly, 20 to 0 | 20 up to 31, then 0 |

Documented, and seen: without *Soft LTP* grandMA3 lets a fader fall to 0 and then jumps to the value below. `main` does that in situation 1 today: 20 down to
2, then 40 in one tick (measured).

## What each rule of PR 679 buys and costs
| Rule | Buys on stage | Seen | Costs | How often |
|---|---|---|---|---|
| The fader goes down by itself (ENG-30's first sentence; Clear with a time and Blind follow) | everything above | 1 to 6 | nothing: it is S | every release |
| *Does not come back*; *a fall covers in the measure it still counts* | a dark High look and the full look it hides, let go in one moment, stay dark. S: 0, 25, 0 over 10 s; with the dark one at 0 s, a flash to full that fades | one moment: ?. 5 s apart all three let the hidden light up (2) | a note per fall at every letting go; FIX-302; situation 4 ends dark, unlike all three and `main` | needs a darker look above a brighter one, both let go with a time. Over 50 of 255 comes back in 73–276 of 3000 shows in S, 0–15 in PR 679 (no bar, no Blind); with one priority 2 and 2 |
| *Nothing gets lighter on the way out* (FX-108) | look and effect let go at the dark moment do not swell | no: all three swell (6) | the level on stage kept per fall; FIX-302 | only near an effect's dark moment |
| The exception for a cell of a bar with one dimmer (ENG-32) | a dim cell fades evenly. S: 20, 31, 0; a dark cell glows to a quarter (computed) | Eos yes; grandMA3's numbers no | FIX-303; all 16 plain shows in which PR 679 steps are on such cells | every timed release of such a bar with cells under half |

## Three designs
**S, the simplest.** A look that is let go stays in the ordinary merge while its cover runs from what the merge gave it down to 0 over its release time; then
it is gone. A Clear with a time does the same to what the hand held. Under the lowest look lies what the channel gives with nobody on it: dark, or full for a
cell's share. Nothing else is kept: no light on stage, no note of what lay above.
**B, before LGT-01 and LGT-02.** The highest priority on a lamp owns it, the highest level within it wins. A look let go falls from its level to 0 and owns its
lamp until the end; some six later rules mend overlaps (FIX-214, 219). Measured as built (f6bf6654) and as `main` (31151044), where LGT-01 mended coming in.
Mending its plainest jump, situation 1, is S's first sentence, so no mended B was built.
**P, PR 679** (766dc64f): S's first two sentences and the three additions above.

Shows of 3000 with a step over 20 of 255 in a tick in which no cut was asked, after the first letting go. A tick in which something comes in is judged too:
the light may not end beyond both where it was and what the standing looks ask, nor move on a lamp the cut does not touch.

| Shows | B | `main` | P | S | S, two switches follow |
|---|---|---|---|---|---|
| looks and dips | 456 | 456 | 16 | 2 | 0 |
| the same with the hand | 1103 | 1103 | 118 | 3 | 0 |
| rich (fades in, effects, let go together) | 407 | 674 | 62 | 11 | 1 |
| rich with the hand | 1038 | 1236 | 151 | 17 | 3 |
| rich with fader moves | 380 | 705 | 55 | 8 | 1 |
| rich, hand, fader moves | 970 | 1231 | 135 | 14 | 3 |
| the hand and Blind | 1028 | 1027 | 353 | 3 | 0 |
| rich, hand, fader moves, Blind | 943 | 1190 | 400 | 15 | 3 |

- Worst step: B and `main` 255, P 139–255, S 49–66. At a cut, light moving on a lamp the cut does not touch: B 4–30 shows, `main` 1–22, P 0–2, S 0; ending
  beyond both: alike in all (B 47–284, P 71–329, S 46–234).
- **S does not pass clean by itself.** Its steps come from two on/off rules of today's merge that flip when a fall ends: an effect on a whole fixture skips a
  cell with a value of its own (FX-106), and a relative effect needs some level. When those two turn with the look that goes, 0–3 shows are left: two are
  in the engine's output too, as a look comes in; one is a relative effect of a look that goes meeting a new level.
- **Found by the test:** S first stepped in 489 of 3000 rich shows. On a cell's share the merge switches a look in at full whatever its fader says (PRG-47),
  so a fall there must start from the cover the merge really gave; hence "from what the merge gave it".
- **A fault of S, found in the hard cases:** the hand sets one cell, clears it with a time and within that time sets the whole fixture: that cell follows
  only as the old Clear runs out (14 % where PR 679 shows 50 at once). In the random shows it is rare and the count for the hand arriving late is alike for
  both (105 and 106 shows of 3000). Not mended; section C.
- **Faults on purpose in S:** a fall from the full level steps in 1578–1881 rich shows; forgetting what goes, in 2401–2680 of every kind; a Clear that ends
  on other lamps is caught at the cut in 549–1201 shows with the hand.

## What would prove this wrong
- A dark look and the full look under it, let go in one moment, stay dark in the three programs. Not tried; it tests the first promise directly.
- S does not stay small in the engine. It is a model with its own merge: equal to the trial's merge on all 0.85–1.2 million lights per kind before the first
  letting go; that merge differs from the engine's on 0.2 % of the lights in rich shows. Swop, Flash, chases, the timeline and colour are not in it.
- The two on/off rules cannot turn gradually without a rule per overlap.

## What it means
- **PR 679:** do not merge it and do not take it as the basis (owner's question, 2026-12-31: why still start from it?). Its code is built around the two
  promises: a note per fall at every letting go, and the cell's exception. S needs neither, and coming in on `main` (LGT-01) is already the same rule the
  other way round. So S is built on `main`; from PR 679 only its random shows and tests come along as the yardstick, with the checks for the two promises
  taken out. Whether parts of its code for a Clear with a time and for Blind can be carried over was not looked into.
- **FIX-302, FIX-303:** not needed for letting go; their examples do not step in S (80 to 83 and 30 to 30, against 80 to 54 and 30 to 15). FIX-303's design,
  each cell a lamp of its own, still belongs to the merge and would make a dim cell fade evenly without an exception (reasoned, not tested).
- **Effects release:** not from `main` as it is: with LGT-01 in and LGT-02 out, rich shows step after a letting go more often than before LGT-01 (674–1236
  against 380–1038). It waits for letting go by the one rule.

## Not tested, not known
- Titan: its PC software needs an AvoKey; only its manual was read (`letting-go-tryout.md` §3).
- Real lamps: every value is a number on a program's own screen or in a run of the model.
- Two looks of different priority let go in the same moment, in any of the three programs. In situation 2 they were 5 s apart.
- grandMA3: the light of a cell (only the numbers of bar and cell were read); the end of situation 4 after ClearAll; why Fel was full after 2.0–2.3 s with
  an in time of 4 s.
- Eos: the release button on the fader (the window could not be opened); effect exits other than *Fade by Size* and *Stop and Fade*; lamps 3–4 in 2a.
- MagicQ: the dark High look of situation 3 with *All chans controlled LTP* on (without it its 0 did nothing: the fade of Vol went on; that the missing
  option is the cause is my reading); the fader of 1c without that option; a bar that has one dimmer for all cells.
- A mended B was not built; S was not built in the engine; release 0.14.0 was not measured (f6bf6654 is later than its tag).
- In the model: colour, position and other attributes that are not intensity; Swop, Flash, chases, cue lists that end by themselves, the timeline, the
  grand master; more than four looks and two values by hand at once; speed and allocation.
- The model's merge is a copy of the trial's merge, which differs from the engine's on 0.2 % of the lights in rich shows (442 of 226 618 in 600 shows)
  before any letting go; those differences were not looked into, one was met in seed 1373 (engine 28, model 0).

# Details
Everything below is the material the pages above were drawn from. Nothing here changes the advice.

## A. What was seen in each program
All on 2026-12-31 on the owner's Mac mini, no console hardware, no lamps. Times in seconds after the release unless said otherwise; levels in %.
The complete logs, settings and commands are in `letting-go-seen-grandma3.md`, `letting-go-seen-eos.md` and `letting-go-seen-magicq.md` on the local branch
`claude/letting-go-seen-grandma3-963cf5`; the captures lie beside that worktree in `tryout-captures/`, not committed.

### grandMA3 onPC 2.5.1.1
Commands from a Lua script at scripted times; levels read from screen crops of the Fixture Sheet, layer Output, with the script clock in each crop. Looks are
sequences, priority LTP, Zacht and Donker High; *Soft LTP* on unless said. No output to the network was enabled.
- **1** Vol let go over Basis: 98 at 0.2, 88 at 2.0, 70 at 4.9, 56 at 7.3, 40 at 10.2: one glide over the whole 10 s. With both sequences at priority HTP: 78
  at 2.2, 58 at 4.3, 47 at 5.3, 40 at 6.3. Zacht let go over Basis: 21, 25 at 2.5, 30 at 4.9, 34 at 7.2, 38 at 8.9, 40 at 10.0.
  Zacht's fader to 0 in 5 s: with *Soft LTP* off 19, 14, 10, 5, 1 at 4.9 and then 40 at 5.5, a jump; with it on 22, 26, 30, 35, 39, 40, no jump.
- **2** Vol then Basis: lamp 1 92 at 1.4, 81, 70 at 4.9, 58 at 6.1, 40 at 6.7, 27 at 7.3, 15, 4, 0 at 10.2; lamps 3–4 40 until 5.0, 19 at 6.1, 0 at 7.3.
  Zacht then Basis: 20, 23 at 1.6, 27 at 3.5, 30 at 4.75, **31 at 5.4**, 27 at 6.1, 13 at 6.6, 5 at 7.3, 3, 1, 0 at 10.5. Two runs, within 1.
- **3** Fel (in 4 s) started at 3.0: 70, 78, 87, 95, 100 some 2.3 s after the command (run 2: 2.0 s); no dip. Zacht (in 2 s): stays near 70 for about
  0.8 s, then 49, 27, 20 at 2.3 s after the command. Donker: 0 in the first frame.
- **4** The hand at 10: 10 at once, lamp 2 goes on (66, 52, 32). After ClearAll lamp 1 equals lamp 2: 27, 23, 18.
- **5** Program Time 10 s. A lamp set to 0 by hand over Basis shows 0. ClearAll: lamp 1 / lamp 2 99/1, 90/7 at 1.7, 72/18 at 4.6, 55/30 at 7.6, 40/40 at
  10.5; `Off Fixture 1 Thru 2` the same. In Blind: all four lamps 40 in every frame. Blind on 3 s into the clear: 89, 82, then **40 at once**, and it stays.
- **6** Golf swings lamp 3 between about 0 and 100, a period of about 2 s. Let go: the wave runs on while it shrinks, 99, 5 at 1.2, 55 at 2.6, 30 at 5.0, 39 at
  9.4, ends at 40. Vol+Golf let go at the low point (0): 20, 53, 83, **91** within a second, 66, 32, the wave runs on, 45 at 8.8, then 40. Let go at the high
  point: 40 at 0.6, 78 at 1.9, 20 at 5.0, ends at 40.
- **7** Ayrton Alienpix-RS, mode *Ex 16 Bit (52 ch)*: one dimmer channel on the bar, the cells' dimmers have none. Bar 100, cell 1 reads 20, the others 100.
  Let go, bar / cell 1: 98/22, 87/31 at 1.4, 76/39 at 2.4, 64/49 at 3.6, 53/58 at 4.7, 41/67 at 5.9, 30/76 at 7.0, 19/85 at 8.2, 7/94 at 9.3, 0/100 at 10.9;
  cells 2–5 read 100 throughout. Multiplied (my arithmetic, not seen) that is 22, 27, 30, 31, 31, 27, 23, 16, 7, 0: the course of S. With the hand on cell 2
  at 50: it reads 50 and keeps it; after ClearAll 100.

### Eos 3.3.11, ETCnomad, mode Offline
Commands over OSC on TCP to 127.0.0.1:3037; levels as Eos reports them over OSC for the selected channel, about every 0.1 s, on the same clock. Looks are
submasters (additive, proportional, HTP), priority 4, Zacht and Donker 5. Two ways of letting go were used: `Sub n At 0 Sneak <time>`, and submasters with
times of their own let go by the bump; both gave the same in 1 and 2.
- **1** Vol let go over Basis: 100, 50 at 5, 40 from 6 s on; it follows 100 to 0 in 10 s and stops at Basis. Zacht let go over Basis: glides from 20 to 40 in
  10 s. Zacht's fader to 0 in 5 s: about 30 halfway, 40 at the bottom, no jump, with the master *Proportional* and with *Intensity Master*.
- **2** Vol then Basis: about 50, 30, 0 at 5, 7, 10 s: one ramp; letting go of Basis changes nothing on lamp 1. Zacht then Basis: 21, 25, 28, 30 at 4.8, 31,
  34, 36, 39, 40 at 9.8, then **0 at 10.1** (five runs, both ways): it rises on after Basis has gone and drops at the end of Zacht's 10 s.
- **3** Fel: lowest 70, full about 4.1 s after the command. Zacht: falls from the command on, 20 after 2.0 s. Donker: 0 at once.
- **4** The hand at 10: 10 at once; taken away without a time, the lamp shows the rest of the fade (35, equal to lamp 2).
- **5** A lamp set to 0 by hand over Basis shows 0. `Sneak Time 10`: lamp 1 100, about 70 at 5, 40 at 10; lamp 2 0, about 20, 40. Blind is another thing
  in Eos; not tried.
- **6** Effect 915 *Ramp*, exit *Fade by Size*: Golf swings lamp 3 about 15–64, a cycle of about 5 s; let go, the wave runs on while it shrinks and ends at 40.
  With exit *Stop and Fade* (two runs) the wave stands still at the level it had and that level glides to 40 in about 10 s, down in one run, up in the other.
  Vol+Golf (range 75–100) let go at 76: up to 78, the wave runs on, ends at 40.
- **7** Chauvet 4Bar Flex Q, mode *19ch MC*: an intensity for the bar and one for each cell; the cells have colour channels only, so their intensity has no
  channel of its own, as with us. With nothing set a cell shows full and the bar 0. Bar full, cell 1 at 20, let go: cell 1 20, 15 at 2.3, 10 at 4.9, 5 at
  7.4, 0 at 9.9; cell 2 and the bar 100, 50 at 5, 0 at 10; right after, the cells show full again and the bar 0. With the hand on cell 2 at 50: 50 at once
  and it stays; the rest fades on.
- Every fade took its set time to within about 0.2 s.

### MagicQ PC 1.9.8.3, Demo mode
Commands from a two-step cue stack with macros; levels from screen crops of the Outputs window with a clock on head 6, about ±0.2 s. Looks are cue stacks;
Zacht has priority High and *All chans controlled LTP* on, Donker has High without it.
- **1** Vol let go over Basis: follows 100 to 0 in 10 s (43 at 5.8) and stops at 40. Zacht over Basis: without *All chans controlled LTP* the lamp shows 40 and
  Zacht's 20 is not seen; with it 20, and let go 25 at 2.6, 31 at 5.8, 36 at 8.4, 40 at 11.2. Zacht's fader pulled down by hand: the lamp follows it to 0 and
  stays 0; the playback stays active.
- **2** Vol then Basis (two runs): lamp 1 / lamp 3 70/40 at 3.0, 44/26 at 5.6, 40/18 at 6.0, 15/0 at 8.4, 0/0 at 10.6: lamp 1 does not stop at 40. Zacht then Basis: 20,
  25 at 2.6, 32 at 6.2, 37 at 8.8, 39 at 9.6, 40 at 10.0 and **0 at 10.0–10.2** (three runs).
- **3** Fel: down to about 60 at 4 s, **51 at 5.0**, then up, full at about 7.2 (my reading: the new look starts from 0 and the highest wins). Zacht: 71 at 2.8, 42 at
  4.0, 20 at 5.0, no dip below 20. Donker: the lamp is not out; Vol's fade goes on (62 at 3.8, 31 at 6.8, 9 at 9.0).
- **4** The hand at 10: 10 at once; after CLR without a time the lamp is back in the running fade (35, equal to lamp 2), 0 at about 10.4.
- **5** A lamp set to 0 by hand over Basis shows 0. `10 CLR`: lamp 1 / lamp 2 99/1, 75/16 at 4.6, 51/32 at 8.4, 40/40 at 11.0. In Blind: the stage stays 40
  throughout. Blind on 3 s into the clear: 85 at 3.0, 81, 67 at 5.8, 40: the fade goes on under Blind.
- **6** Golf: lamps 3 and 4 move opposite each other. Let go: the wave runs on while it shrinks; both end at 40. Vol+Golf (range 50–100) let go while lamp 3
  was low (two runs): from about 55 up to 100 within 1.5 s, still moving 7.5 s after, ends at 40. Let go while it was at 100: lamp 4 77 up to 100, ends at 40.
- **7** *Generic LED 10x1 Bar*, mode DRGB: a dimmer channel per cell, none for the whole bar. Let go: cell 1 / cell 2 20/100, 11/59 at 4.0, 3/16 at 8.4, 0/0
  at 10.6. With the hand on cell 2 at 50: 50 at once and it stays; the others fade to 0.

### What was changed on the Mac mini
- grandMA3: nothing in the network settings; show saved as `letting-go`.
- Eos: sACN set from Enabled to Disabled. Channels 200–201 were patched by mistake and are still patched. In the second sitting about 400 bytes of UDP left
  the two network interfaces in 10 s. Shows saved under their default names.
- MagicQ: all universes were Disabled as found, and the program still sent small amounts from UDP port 6454 (about 300 bytes in 10 s, later 40–60). Universe
  1 had Art-Net on for about two minutes, unicast to 127.0.0.1; it could not be shown that everything stayed on the loopback. Left Disabled.
- The Mac mini has no rig (owner).

## B. The seven situations on four engines
`release-from-output seven`, in % of full, seconds after the first letting go. B is the engine of f6bf6654, `main` that of 31151044, PR 679 that of 766dc64f;
S is the simple design without its two switches following. Basis is at Low, Vol and Fel at Normal, Zacht and Donker at High. 8a and 8b are not on the sheet:
they are the owner's choice of 2026-12-30 on looks let go together.

```
1a Vol (10 s) let go over Basis
  s                          0     1     2     3     4     5     6     7     8     9    10    11    12
  B, par                   100    90    80    70    60    50    40    40    40    40    40    40    40
  main, par                100    90    80    70    60    50    40    40    40    40    40    40    40
  PR 679, par              100    90    80    70    60    50    40    40    40    40    40    40    40
  S, par                   100    90    80    70    60    50    40    40    40    40    40    40    40
1b Zacht (High, 20 %) let go over Basis
  s                          0     1     2     3     4     5     6     7     8     9    10    11    12
  B, par                    20    18    16    14    12    10     8     6     4     2    40    40    40
  main, par                 20    18    16    14    12    10     8     6     4     2    40    40    40
  PR 679, par               20    22    24    26    28    30    32    34    36    38    40    40    40
  S, par                    20    22    24    26    28    30    32    34    36    38    40    40    40
1c the fader of Zacht pulled to 0 in 5 s
  s                          0     1     2   2.5     3     4   4.9     5   5.1     6
  B, par                    20    16    12    10     8     4     0    40    40    40
  main, par                 20    24    28    30    32    36    40    40    40    40
  PR 679, par               20    24    28    30    32    36    40    40    40    40
  S, par                    20    24    28    30    32    36    40    40    40    40
2a Vol let go, 5 s later Basis (2 s)
  s                          0     1     2     3     4     5     6     7     8     9    10    11    12
  B, par                   100    90    80    70    60    50    40    30    20    10     0     0     0
  main, par                100    90    80    70    60    50    40    30    20    10     0     0     0
  PR 679, par              100    90    80    70    60    50    40    30    20    10     0     0     0
  S, par                   100    90    80    70    60    50    40    30    20    10     0     0     0
2b Zacht let go, 5 s later Basis (2 s)
  s                          0     2     4     5   5.5     6   6.5     7     8     9   9.9    10  10.1    11
  B, par                    20    16    12    10     9     8     7     6     4     2     0     0     0     0
  main, par                 20    16    12    10     9     8     7     6     4     2     0     0     0     0
  PR 679, par               20    24    28    30    24    18    12     6     4     2     0     0     0     0
  S, par                    20    24    28    30    26    20    14     6     4     2     0     0     0     0
3a Vol let go, at 3 s Fel comes in (Normal, in 4 s)
  s                          0     2   2.9     3   3.1   3.5     4     5     6     7     8    10
  B, par                   100    80    71    70    69    65    60    50    75   100   100   100
  main, par                100    80    71    70    69    65    60    50    75   100   100   100
  PR 679, par              100    80    71    70    69    65    60    50    75   100   100   100
  S, par                   100    80    71    70    69    65    60    50    75   100   100   100
3a' the same with Fel at High
  s                          0     2   2.9     3   3.1   3.5     4     5     6     7     8    10
  B, par                   100    80    71    70     2    13    25    50    75   100   100   100
  main, par                100    80    71    70    70    69    70    75    85   100   100   100
  PR 679, par              100    80    71    70    70    69    70    75    85   100   100   100
  S, par                   100    80    71    70    70    69    70    75    85   100   100   100
3b at 3 s Zacht comes in (High, 20 %, in 2 s)
  s                          0     2   2.9     3   3.1   3.5     4     5     6     7     8    10
  B, par                   100    80    71    70     1     5    10    20    20    20    20    20
  main, par                100    80    71    70    67    54    40    20    20    20    20    20
  PR 679, par              100    80    71    70    67    54    40    20    20    20    20    20
  S, par                   100    80    71    70    67    54    40    20    20    20    20    20
3c at 3 s Donker comes in (High, 0 %, at once)
  s                          0     2   2.9     3   3.1   3.5     4     5     6     7     8    10
  B, par                   100    80    71     0     0     0     0     0     0     0     0     0
  main, par                100    80    71     0     0     0     0     0     0     0     0     0
  PR 679, par              100    80    71     0     0     0     0     0     0     0     0     0
  S, par                   100    80    71     0     0     0     0     0     0     0     0     0
4 Vol let go, at 3 s the hand takes the lamp at 10 %, at 6.5 s Clear in a tick
  s                          0   2.9     3     5   6.4   6.6     7     8    10
  B, par                   100    71    10    10    10    34    30    20     0
  main, par                100    71    10    10    10    34    30    20     0
  PR 679, par              100    71    10    10    10     0     0     0     0
  S, par                   100    71    10    10    10    34    30    20     0
5a Basis, hand at 100 %, Clear over 10 s
  s                          0   2.5     5   7.5    10    11
  B, par                   100    75    50    40    40    40
  main, par                100    75    50    40    40    40
  PR 679, par              100    85    70    55    40    40
  S, par                   100    85    70    55    40    40
5a Basis, hand at 0 %, Clear over 10 s
  s                          0   2.5     5   7.5    10    11
  B, par                    40    40    40    40    40    40
  main, par                 40    40    40    40    40    40
  PR 679, par                0    10    20    30    40    40
  S, par                     0    10    20    30    40    40
5b Basis, Blind, hand at 100 %, Clear over 10 s in Blind, Blind off at 12 s
  s                          0     5    10  11.9  12.1
  B, par                    40    40    40    40    40
  main, par                 40    40    40    40    40
  PR 679, par               40    40    40    40    40
  S, par                    40    40    40    40    40
5c Basis, hand at 100 %, Clear over 10 s, Blind on at 3 s, off at 12 s
  s                          0   2.9   3.1     5   7.5    10  11.9  12.1
  B, par                   100    71    69    50    40    40    40    40
  main, par                100    71    69    50    40    40    40    40
  PR 679, par              100    83    82    70    55    40    40    40
  S, par                   100    83    81    70    55    40    40    40
6a Basis and Golf (a dip, 5 s a wave), Golf let go over 10 s
  s                          0   0.5     1   1.5     2   2.5     3   3.5     4   4.5     5   5.5     6   6.5     7   7.5     8   8.5     9   9.5    10  10.5    11  11.5    12
  B, par                     0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  main, par                  0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  PR 679, par                0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  S, par                     0     6    16    28    37    40    37    31    24    20    20    24    30    35    39    40    39    38    37    38    40    40    40    40    40
6b Basis and Vol+Golf, let go at the bottom of the wave
  s                          0   0.5     1   1.5     2   2.5     3   3.5     4   4.5     5   5.5     6   6.5     7   7.5     8   8.5     9   9.5    10  10.5    11  11.5    12
  B, par                     0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  main, par                  0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  PR 679, par                0     5    16    28    37    40    37    31    24    20    20    24    29    35    39    40    39    38    37    38    40    40    40    40    40
  S, par                     0    13    37    60    74    75    65    50    36    28    25    27    30    35    39    40    39    38    37    38    40    40    40    40    40
8a Donker (High, 0 %) over Vol, let go together, 10 s both
  s                          0   0.1     1   2.5     4     5   7.5    10
  B, par                     0     0     0     0     0     0     0     0
  main, par                  0     0     0     0     0     0     0     0
  PR 679, par                0     0     0     0     0     0     0     0
  S, par                     0     1     9    19    24    25    19     0
8b the same, Donker at once and Vol over 5 s
  s                          0   0.1     1   2.5     4     5   7.5    10
  B, par                     0     0     0     0     0     0     0     0
  main, par                  0     0     0     0     0     0     0     0
  PR 679, par                0     0     0     0     0     0     0     0
  S, par                   100    98    80    50    20     0     0     0
7b a bar with one dimmer, cell 1 at 20 %, let go over 10 s
  s                          0     1     2     3     4     5     6     7     8     9    10    11    12
  B, bar cell 1             20    20    20    20    20    20    20    20    17     9     0     0     0
  B, bar cell 2            100    90    80    70    60    50    40    30    20    10     0     0     0
  main, bar cell 1          20    20    20    20    20    20    20    20    17     9     0     0     0
  main, bar cell 2         100    90    80    70    60    50    40    30    20    10     0     0     0
  PR 679, bar cell 1        20    18    16    14    12    10     8     6     4     2     0     0     0
  PR 679, bar cell 2       100    90    80    70    60    50    40    30    20    10     0     0     0
  S, bar cell 1             20    25    29    31    31    30    27    23    17     9     0     0     0
  S, bar cell 2            100    90    80    70    60    50    40    30    20    10     0     0     0
7c the same, at 3 s the hand takes cell 2 at 50 %
  s                          0     1     2     3     4     5     6     7     8     9    10    11    12
  B, bar cell 1             20    20    20    20    20    20    20    20    17     9     0     0     0
  B, bar cell 2            100    90    80    35    30    25    20    15    10     5     0     0     0
  main, bar cell 1          20    20    20    20    20    20    20    20    17     9     0     0     0
  main, bar cell 2         100    90    80    35    30    25    20    15    10     5     0     0     0
  PR 679, bar cell 1        20    18    16    14    12    10     8     6     4     2     0     0     0
  PR 679, bar cell 2       100    90    80    35    30    25    20    15    10     5     0     0     0
  S, bar cell 1             20    25    29    31    31    30    27    23    17     9     0     0     0
  S, bar cell 2            100    90    80    35    30    25    20    15    10     5     0     0     0
```

What this shows beyond the table at the top:
- B and `main` fall to 2 and then jump to 40 in 1b; B does the same with the fader (1c), which LGT-01 mended on `main`.
- B jumps from 70 to 2 when a High look comes in with a fade (3a', 3b); `main`, PR 679 and S do not.
- In situation 4 only PR 679 ends dark.
- A Clear with a time on B and `main` fades the hand's value toward 0 and shows the highest of that and the look: from 100 the lamp is at the look's 40
  after 6 s instead of 10, and with the hand at 0 it is at 40 from the first tick, where every program and PR 679 glide from 0 to 40.
- A dim cell of a bar on B and `main` stays at 20 until the bar reaches it.

## C. The count
**The shows.** The random shows of `jumps` in `fx_dip.rs`, draw for draw, as in the first round: 2 to 4 looks on a rig of a par, a bar with one dimmer and
cells without one, a strip whose cells each have a dimmer and no master, and a duo with a master and a dimmer per cell; levels 0, 20, 50, 80 and 100 %; the
priorities Low, Normal, High and Very High, with the hand between the last two; release times 1.5, 3 and 5 s; looks come up, are let go and killed. *Hand*
adds one or two values by hand at 0, 50 or 100 %, each cleared later over 1.5 or 3 s. *Rich* adds fades in of 1 and 2 s, dips that move, relative effects,
looks let go together and faders pulled to 0. New in this round: *fader moves* (one or two looks get
their fader moved to 75, 50, 25 or 0 % in one tick or over 1 or 1.5 s, sometimes back up) and *Blind* (Blind on, and off again with no fade or over 1.5 or
3 s). A tick is 25 ms. Each kind is 1500 seeds with dips and 1500 without, 3000 shows.

**The kinds**, as numbered in the tables: 1 looks and dips; 2 the same with the hand; 3 rich; 4 rich with the hand; 5 rich with fader moves; 6 rich, hand,
fader moves; 7 the hand and Blind; 8 rich, hand, fader moves, Blind.

**What counts as a cut:** a look that comes up with fade 0 or with an effect, a kill, a fader moved more than 8 % in a tick, a value by hand outside Blind,
Blind off without a fade. A Release and a Clear with a time are not cuts. In the tick of a cut the lamps that cut touches are not judged for a step, but
for where they end; every other lamp is judged as in any tick. *Late* is not judged while a fade from Blind runs, because the trial's model of what stands
takes the hand's new values at once there.

**All numbers,** shows of 3000 unless said. The three faults are faults put into S on purpose.

**Between: shows with a step over 20 of 255 in a tick with no cut, after the first letting go**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 456 | 1103 | 407 | 1038 | 380 | 970 | 1028 | 943 |
| `main` | 456 | 1103 | 674 | 1236 | 705 | 1231 | 1027 | 1190 |
| P | 16 | 118 | 62 | 151 | 55 | 135 | 353 | 400 |
| S | 2 | 3 | 11 | 17 | 8 | 14 | 3 | 15 |
| S, switches follow | 0 | 0 | 1 | 3 | 1 | 3 | 0 | 3 |
| fault: from the full level | 2 | 3 | 1632 | 1578 | 1881 | 1814 | 116 | 1856 |
| fault: forgets what goes | 2547 | 2680 | 2476 | 2628 | 2401 | 2591 | 2632 | 2523 |
| fault: the hand's Clear elsewhere | 2 | 2 | 11 | 14 | 8 | 10 | 2 | 12 |

**Before: the same before the first letting go**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 0 | 0 | 396 | 319 | 379 | 307 | 0 | 302 |
| `main` | 0 | 0 | 3 | 3 | 3 | 3 | 0 | 3 |
| P | 0 | 0 | 3 | 3 | 3 | 3 | 0 | 3 |
| S | 0 | 0 | 2 | 1 | 2 | 1 | 0 | 1 |
| S, switches follow | 0 | 0 | 2 | 1 | 2 | 1 | 0 | 1 |
| fault: from the full level | 0 | 0 | 2 | 1 | 2 | 1 | 0 | 1 |
| fault: forgets what goes | 0 | 0 | 2 | 1 | 2 | 1 | 0 | 1 |
| fault: the hand's Clear elsewhere | 0 | 0 | 2 | 1 | 2 | 1 | 0 | 1 |

**Worst step between, of 255**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| `main` | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| P | 139 | 255 | 180 | 252 | 180 | 252 | 255 | 254 |
| S | 49 | 62 | 62 | 66 | 62 | 66 | 63 | 66 |
| S, switches follow | 0 | 0 | 30 | 38 | 30 | 38 | 0 | 38 |
| fault: from the full level | 49 | 62 | 254 | 254 | 255 | 255 | 254 | 255 |
| fault: forgets what goes | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| fault: the hand's Clear elsewhere | 49 | 255 | 62 | 255 | 62 | 255 | 255 | 255 |

**Elsewhere: shows in which a cut moves a lamp it does not touch by more than 20**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 4 | 21 | 6 | 27 | 7 | 28 | 16 | 30 |
| `main` | 4 | 21 | 1 | 22 | 2 | 21 | 16 | 22 |
| P | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 2 |
| S | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| S, switches follow | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| fault: from the full level | 0 | 0 | 8 | 38 | 13 | 42 | 0 | 45 |
| fault: forgets what goes | 7 | 43 | 6 | 37 | 8 | 34 | 45 | 33 |
| fault: the hand's Clear elsewhere | 0 | 1201 | 0 | 1018 | 0 | 998 | 674 | 549 |

**Beyond, up: shows in which a lamp ends a cut more than 20 above both where it was and what the standing looks ask**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 84 | 149 | 47 | 110 | 58 | 128 | 284 | 261 |
| `main` | 84 | 149 | 50 | 112 | 59 | 129 | 285 | 267 |
| P | 92 | 172 | 71 | 150 | 86 | 177 | 320 | 329 |
| S | 87 | 170 | 46 | 126 | 63 | 159 | 234 | 212 |
| S, switches follow | 87 | 170 | 46 | 126 | 63 | 159 | 234 | 212 |
| fault: from the full level | 87 | 170 | 50 | 130 | 76 | 166 | 234 | 229 |
| fault: forgets what goes | 84 | 146 | 49 | 99 | 58 | 119 | 196 | 151 |
| fault: the hand's Clear elsewhere | 87 | 91 | 46 | 59 | 63 | 86 | 177 | 161 |

**Beyond, down**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 8 | 20 | 25 | 34 | 79 | 92 | 23 | 92 |
| `main` | 8 | 20 | 11 | 21 | 14 | 25 | 23 | 25 |
| P | 3 | 17 | 7 | 21 | 14 | 32 | 38 | 42 |
| S | 5 | 22 | 5 | 21 | 12 | 31 | 23 | 30 |
| S, switches follow | 5 | 22 | 5 | 21 | 12 | 31 | 23 | 30 |
| fault: from the full level | 5 | 22 | 5 | 27 | 9 | 34 | 23 | 30 |
| fault: forgets what goes | 5 | 17 | 5 | 20 | 11 | 29 | 18 | 29 |
| fault: the hand's Clear elsewhere | 5 | 12 | 5 | 14 | 12 | 23 | 17 | 26 |

**Back: shows in which light climbs more than 20 while nothing that stands gives that lamp light**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 17 | 471 | 72 | 506 | 56 | 475 | 431 | 441 |
| `main` | 17 | 471 | 67 | 525 | 53 | 492 | 430 | 454 |
| P | 24 | 136 | 72 | 199 | 60 | 180 | 255 | 296 |
| S | 963 | 1199 | 802 | 1055 | 676 | 919 | 1076 | 792 |
| S, switches follow | 963 | 1199 | 794 | 1045 | 667 | 909 | 1076 | 785 |
| fault: from the full level | 963 | 1199 | 1061 | 1294 | 1013 | 1246 | 1096 | 1136 |
| fault: forgets what goes | 216 | 315 | 208 | 345 | 176 | 293 | 270 | 247 |
| fault: the hand's Clear elsewhere | 963 | 966 | 802 | 890 | 676 | 764 | 962 | 720 |

**Back, more than 50**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 5 | 304 | 20 | 294 | 17 | 273 | 288 | 261 |
| `main` | 5 | 303 | 19 | 311 | 17 | 284 | 286 | 271 |
| P | 9 | 65 | 19 | 74 | 19 | 66 | 139 | 147 |
| S | 334 | 505 | 292 | 441 | 231 | 357 | 416 | 286 |
| S, switches follow | 334 | 505 | 286 | 436 | 228 | 352 | 416 | 283 |
| fault: from the full level | 334 | 505 | 458 | 619 | 423 | 573 | 433 | 508 |
| fault: forgets what goes | 55 | 96 | 59 | 123 | 50 | 102 | 81 | 85 |
| fault: the hand's Clear elsewhere | 334 | 395 | 292 | 347 | 231 | 281 | 370 | 254 |

**Back, the largest climb, of 255**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 114 | 255 | 151 | 255 | 119 | 255 | 255 | 254 |
| `main` | 114 | 255 | 119 | 255 | 119 | 255 | 255 | 254 |
| P | 131 | 252 | 125 | 252 | 125 | 252 | 244 | 245 |
| S | 175 | 203 | 183 | 186 | 183 | 186 | 175 | 186 |
| S, switches follow | 175 | 203 | 182 | 185 | 182 | 185 | 175 | 185 |
| fault: from the full level | 175 | 203 | 217 | 217 | 217 | 217 | 179 | 217 |
| fault: forgets what goes | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| fault: the hand's Clear elsewhere | 175 | 179 | 183 | 180 | 183 | 180 | 175 | 180 |

**Late: shows in which a look fully in and on top does not show its level**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 0 | 0 | 0 | 0 | 0 | 0 | 6 | 4 |
| `main` | 0 | 0 | 0 | 0 | 0 | 0 | 6 | 4 |
| P | 0 | 0 | 0 | 0 | 0 | 0 | 3 | 3 |
| S | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 3 |
| S, switches follow | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 3 |
| fault: from the full level | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 3 |
| fault: forgets what goes | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 3 |
| fault: the hand's Clear elsewhere | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 3 |

**Stuck: shows with light left when everything is gone**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `main` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| P | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| S | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| S, switches follow | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| fault: from the full level | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| fault: forgets what goes | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| fault: the hand's Clear elsewhere | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

**Hand late: shows in which, a tick after the hand takes a lamp with no effect on it and nothing above the hand, it is more than 20 from what the standing looks and the hand ask**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 0 | 101 | 0 | 97 | 0 | 95 | 53 | 48 |
| `main` | 0 | 101 | 0 | 88 | 0 | 86 | 53 | 43 |
| P | 0 | 105 | 0 | 91 | 0 | 90 | 54 | 45 |
| S | 0 | 106 | 0 | 90 | 0 | 89 | 52 | 42 |
| S, switches follow | 0 | 106 | 0 | 90 | 0 | 89 | 52 | 42 |
| fault: from the full level | 0 | 106 | 0 | 97 | 0 | 97 | 52 | 45 |
| fault: forgets what goes | 0 | 72 | 0 | 57 | 0 | 57 | 35 | 26 |
| fault: the hand's Clear elsewhere | 0 | 14 | 0 | 17 | 0 | 17 | 7 | 8 |

**The same with the cells of the one-dimmer bar left out** (`NO_BAR=1`), to see what is theirs:

**Between: shows with a step over 20 of 255 in a tick with no cut, after the first letting go**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 281 | 817 | 294 | 829 | 270 | 772 | 748 | 750 |
| `main` | 281 | 817 | 542 | 1012 | 571 | 1018 | 748 | 978 |
| P | 0 | 20 | 41 | 72 | 34 | 64 | 231 | 290 |
| S | 2 | 3 | 9 | 15 | 7 | 13 | 3 | 14 |
| S, switches follow | 0 | 0 | 1 | 3 | 1 | 3 | 0 | 3 |

**Worst step between, of 255**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| `main` | 255 | 255 | 255 | 255 | 255 | 255 | 255 | 255 |
| P | 0 | 242 | 82 | 251 | 82 | 251 | 255 | 254 |
| S | 49 | 62 | 62 | 66 | 62 | 66 | 63 | 66 |
| S, switches follow | 0 | 0 | 30 | 38 | 30 | 38 | 0 | 38 |

**Back: shows in which light climbs more than 20 while nothing that stands gives that lamp light**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 1 | 283 | 24 | 298 | 17 | 278 | 265 | 264 |
| `main` | 1 | 283 | 16 | 309 | 11 | 288 | 265 | 270 |
| P | 2 | 16 | 16 | 37 | 14 | 32 | 130 | 147 |
| S | 518 | 719 | 356 | 557 | 277 | 465 | 615 | 369 |
| S, switches follow | 518 | 719 | 352 | 552 | 271 | 457 | 615 | 364 |

**Back, more than 50**

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| B | 0 | 203 | 6 | 199 | 6 | 186 | 188 | 171 |
| `main` | 0 | 203 | 4 | 209 | 4 | 190 | 188 | 174 |
| P | 0 | 8 | 4 | 15 | 5 | 13 | 75 | 83 |
| S | 165 | 276 | 110 | 206 | 73 | 151 | 221 | 109 |
| S, switches follow | 165 | 276 | 106 | 203 | 71 | 148 | 221 | 107 |

**With every look on one priority and no effects** (rich with fader moves; 3000 shows): PR 679 steps in 10 shows and S in 0; more than 50 comes back in 20
shows on PR 679 and 137 in S. With the bar's cells left out both step in 0 and more than 50 comes back in 2 shows in both: without priorities and without
that bar the two are the same. With the hand and Blind added (kind 8 on one priority): PR 679 steps in 379 shows (260 without the bar's cells), S in 0.

**Where each steps.**
- B and `main`: situation 1b, where the lamp falls to 2 and then jumps to 40 (section B); and a cell's share of a look that is let go changes at once (seed 3
  without dips: a bar cell 0 to 255 at a Release of 3 s). Others, such as seed 12 with dips (the par 0 to 255), were not looked into one by one.
- PR 679, plain shows: all 16 on cells of the one-dimmer bar (seed 656: 139 to 0). With the hand, also on the strip (seed 131: 255 to 13, and 0 to 238 four
  ticks later). With Blind, on every kind of lamp (seed 250: 255 to 0; seed 44: 0 to 226). These are steps in the output of the engine of PR 679 as it is,
  not looked into one by one and not recorded as tasks, since this research may not change `records/`.
- S: seed 483 (149 to 100) is an effect on a whole fixture that reaches a cell at once when the cell's own value has gone; seeds 557, 28 and 172 (62, 30 and
  37 to 0) are a relative effect that stops at once when the last level under it has gone. With the two switches following, seeds 651, 1351 and 1373 are left.

**What comes back in S** and not in PR 679, in the cases looked at: a darker look that lay over a brighter one and goes together with it or before it; an effect
that took light away and goes with its look; a cell of the one-dimmer bar under half; the hand's dark value over a look, cleared with a time. With one
priority, no effects and that bar left out the two count the same (14 shows over 20, 2 over 50).

**The hand late.** The last table was added after hard case 10d (section D) showed a fault of S: the hand sets one cell of a strip, clears it over 5 s, and
within that time sets the whole strip. In S the cell follows only as the old Clear runs out (14 % where PR 679 shows 50 at once), because the hand's value
on a cell lies over its value on the whole fixture, as in the merge today, and a value that is being cleared keeps its place. Seed 72 with the hand is the
same on a duo: 4 where PR 679 shows 64. The count does not tell the two designs apart (105 and 106 shows, 91 and 90, 54 and 52): most of what it flags is a
fall that runs on beside the hand in both (seed 62). So the fault is real, it was not mended, and in these shows it is rare.

## D. The hard cases of the first round and of the reviews
`release-from-output points`, in %. S here has its two switches following. 9a and 9b are the examples of FIX-302 and FIX-303; 10a to 10d are the cases of the
third review of PR 679. The tool also prints the three variants of the first round's model, left out here; they are in the README of the trial.

```
1a full (4 s) let go at 1, 50 % (1 s) at 2
  s             0.9    1.5      2    2.5      3      4      5
  PR 679        100     87     75     62     50     25      0
  S             100     88     75     63     50     25      0
1b full (10 s) let go at 1, 10 % (0 s) at 2
  s             0.9  1.975      2      3      6     11
  PR 679        100     90     90     80     50      0
  S             100     90     90     80     50      0
1c High 20 % (10 s) let go at 1, the full Normal look below it (1 s) at 6
  s             0.9      3  5.975    6.5      7      9     11
  PR 679         20     36     60     34      8      4      0
  S              20     36     60     37      8      4      0
1d High 30 % (0 s) and full Normal (5 s) let go together
  s             0.9      1    1.5      3
  PR 679         30      0      0      0
  S              30    100     90     60
2a full (5 s) let go at 1, a new Normal look at full at 3, fade 0
  s             0.9      2  2.975      3      4      6
  PR 679        100     80     60    100    100    100
  S             100     80     61    100    100    100
2b the same with a new look at 30 %
  s             0.9      2  2.975      3      4      6
  PR 679        100     80     60     60     40     30
  S             100     80     61     60     40     30
2c the same with a dark High look, fade 0
  s             0.9      2  2.975      3      4      6
  PR 679        100     80     60      0      0      0
  S             100     80     61      0      0      0
2d a dark High look comes in over 1 s at 1, the full look (5 s) let go at 1.1
  s             0.9    1.1    1.5      2      3      4      6
  PR 679        100     90     46      0      0      0      0
  S             100     90     46      0      0      0      0
2e High 20 % (10 s) let go at 1, a full Normal look at 2, fade 0
  s             0.9  1.975      2      4      6     11
  PR 679         20     18     28     44     60    100
  S              20     18     28     44     60    100
2f a dark High look stands with its fader down; the full look (5 s) let go at 1, that fader up at 2
  s             0.9  1.975      2      3      4      6
  PR 679         99     80      0      0      0      0
  S              99     80      0      0      0      0
3 50 % let go beside a look at full
  s             0.9      1      2      5
  PR 679        100    100    100    100
  S             100    100    100    100
4a full High (4 s) let go at 1; the Normal look below, 50 %, has its fader pulled to 0 at 2
  s             0.9    1.5  1.975      2      3      5
  PR 679        100     94     88     75     50      0
  S             100     94     88     75     50      0
4b a dip of 50 % (4 s) let go at 1; the look at full below it cut by its fader at 2
  s             0.9    1.5  1.975      2      3      5
  PR 679         50     56     62      0      0      0
  S              50     56     62      0      0      0
4c a dark High look (4 s) let go at 1 over a look with a dip of 80 % that runs on, 30 a minute
  s             0.9    1.5      2    2.5      3    3.5      4    4.5      5
  PR 679          0      7      5     22     50     38     15     53    100
  S               0      8      5     22     50     38     15     52    100
5 a dark High look (4 s) let go at 1, the full look under it (4 s) at 2
  s             0.9    1.5      2    2.5      3      4      6
  PR 679          0     13     25     22     19     13      0
  S               0     12     25     33     38     38      0
6a the bar (4 s) let go at 1, the hand sets one cell to full at 2 (light of that cell)
  s             0.9    1.5  1.975      2      3      5
  PR 679        100     87     76     75     50      0
  S             100     88     76     75     50      0
6b the same, the cell to 50 %
  s             0.9    1.5  1.975      2      3      5
  PR 679        100     87     76     38     25      0
  S             100     88     76     38     25      0
6c the same, the look had the cell at 0 % and the hand sets it to full
  s             0.9    1.5  1.975      2      3      5
  PR 679          0      0      0     75     50      0
  S               0     11     18     75     50      0
6d a full Normal look (4 s) let go at 1, the hand sets the par to 0 % at 2
  s             0.9  1.975      2      3      5
  PR 679        100     76      0      0      0
  S             100     76      0      0      0
6e the same with a full Very High look
  s             0.9  1.975      2      3      5
  PR 679        100     76     75     50      0
  S             100     76     75     50      0
8a a dip of 80 %, 30 a minute, over a look at full, let go at 1 over 4 s
  s             0.9      1    1.5      2    2.5      3    3.5      4    4.5      5
  PR 679         98    100     65     40     75    100     85     80     95    100
  S              98    100     65     40     75    100     85     80     95    100
8b the same, let go at 2, when the wave is at its lowest
  s             1.9      2    2.5      3    3.5      4    4.5      5    5.5      6
  PR 679         22     20     65    100     75     60     85    100     95    100
  S              22     20     65    100     75     60     85    100     95    100
8c Low full look, its dip, both let go together
  s             1.4    1.5      2    2.5      3      4    5.5
  PR 679         73     60     53     45     38     22      0
  S              72     60     35     60     63     38      0
9a FIX-302: Very High 20 % (4 s) let go at 1, a full High look with a relative effect (4 s) at 2.7
  s             0.9      2   2.65  2.675    2.7      3      4    6.5
  PR 679         67      0     76     80     54     49     34      2
  S              68      0     76     80     83     99     33      5
9b FIX-303: bar at full, Very High has the cell at 20 %, the hand has it at full; looks (4 s) let go at 1, Clear (4 s) at 2
  s             0.9      1    1.5  1.975      2      3      5
  PR 679         20     20     26     30     15     10      0
  S              20     20     26     30     30     30      0
10a a full look; in Blind 0 % by hand and Clear in 2 s; Blind off 0.5 s later, at 2
  s             0.9   1.25  1.975      2    2.5    3.5
  PR 679        100    100    100     25     50    100
  S             100    100    100    100    100    100
10b dark Very High (1 s) over 100 % by hand; Clear 5 s at 0.5, Blind at 0.75, Release at 1, Blind off at 2.5
  s           0.475    1.5  2.475    2.5      3      5
  PR 679          0      0      0     60     50     10
  S               0     40     61     60     50     10
10c strip cell 100 % by hand, Clear 5 s at 0.5, dip of 50 % at 0.75, whole strip 40 % at 1, Clear 5 s at 1.5
  s           0.475  0.975      1  1.475    1.5  1.525      3    6.5
  PR 679        100     91     90     80     16     16     10      0
  S             100     45     47     44     44     44     32      0
10d the same with 20 % first and 100 % second
  s           0.475  0.975      1  1.475    1.5  1.525      3    6.5
  PR 679         20     18     50     50     40     40     25      0
  S              20      9     14     18     18     18     22      0
```

- Equal in both to within 3 of 100: 1a to 1c, 2a to 2f, 3, 4a to 4c, 6a, 6b, 6d, 6e, 8a, 8b.
- **1d** PR 679 goes dark at once, the owner's choice; S shows the full look for its 5 s. **5** both get lighter as the dark look opens; S goes on to 38
  where PR 679 turns at 25. **6c** a cell the look had at 0 glows in S while the bar goes out (18 % after 1 s of 4). **8c** look and dip let go together:
  PR 679 only goes down, S swings up once.
- **9a, 9b, 10a, 10b, 10c** PR 679 steps (80 to 54, 30 to 15, 100 to 25, 0 to 60, 80 to 16); S does not step in any of them. In 10b S lets the light of the
  hand up as the dark look opens, where PR 679 holds it at 0 and then steps.
- **10c, 10d** differ before that too. S goes on dipping the hand's value while it is cleared (45 against 91 at 0.975 s), because in S what goes stays an
  ordinary source; PR 679 does not dip a level that falls. And in 10d the whole strip set by hand at 1 s shows at once on PR 679 (50) and late in S (14):
  the fault of S described in section C under *The hand late*.

## E. What the model had to be taught, in the order it happened
Nothing here was left out of the numbers above; each is a place where the first version of S was wrong and what was done.
1. **A cell's share.** S stepped in 489 of 3000 rich shows (seed 1485: a bar cell 0 to 217). A look let go during its fade in had a cover of 0.15 in S, but
   on a cell's share today's merge gives a standing look its full cover at once (PRG-47). The fall there now starts from the cover the merge gave. This is
   the rule read as written rather than an exception, but without it S fails.
2. **The two on/off rules** (FX-106, and a relative effect needing a level). S keeps them as they are and steps in 2–17 shows; the column *switches follow*
   lets them turn with the look that goes. That is a change to two effect rules of the merge, not to letting go, and it is not in S's rule above.
3. **The hand after Blind.** A value by hand that fades in after Blind and is cleared meanwhile got its full cover on a cell's share (seed 473: 127 to 0).
   The hand is never switched in at once on a share; its cover is the one it has. The engine of PR 679 steps in the same kind of show (seed 860: 222 to 0).
4. **Fader moves** over 10 to 20 ticks gave honest steps over 20 on lamps whose light is master times cell; they were slowed to 40 and 60 ticks.
5. **Late** was flagged for the engine and for S alike in Blind shows by the model's own shortcut; see the cut rules above.
6. **The hand late** was added last, after the report's first version, when writing out case 10d; all three engines were run again with it and every
   other number came out the same.

## F. Background
- The owner's choices of 2026-12-30 (`records/decisions/2026-12-30-letting-go-anew.md`): letting go is built anew on the look staying in the merge; two looks
  of different priority let go together follow the upper one, also when its time is 0; a dim cell of a bar fades evenly with the bar. The decision's own
  trigger to turn back: the code does not get clearly smaller, or a second exception beside the cell's is needed.
- S is that decision's first sentence without the two choices. `let_go.rs` in PR 679 is 774 lines; no size can be given for S in the engine.
- The first round (`release-from-output/README.md`) tried another idea, gliding from the light on stage, and advised keeping PR 679: that design lost
  whose light it was. S keeps each look as a look, so its hard points 1, 2 and 4 do not arise.
- A later comparison of CMDMX with the three programs is planned in `console-comparison-brief.md` on the local branch `claude/console-comparison-plan-accc14`;
  it starts on the owner's word.
