# After a jump the stage is right: the reports checked
The main session of area 2 laid each report beside its captures. The reports stay as they were written; what has to be read differently is here. CMDMX's own engine is in `console-comparison-jumps-cmdmx.md`. The short extra Eos run is at the end of the Eos part. The advice is in `console-comparison-jumps.md`.

## grandMA3 (`59beae80` on `claude/jumps-seen-grandma3-c551b8`), checked 2027-01-02
Most series recomputed from `levels.csv` and `log.csv`; five captures read by eye. Existing shows and back-ups unchanged, outputs off at the end. **The report holds.** One thing to add:
- **Try-out 4.** B follows "the running fade goes on, and the target fades in over it in its 10 s", to within 4 of 255 (computed 90, 148, 188 at 2, 5 and 8 s; read 88, 145, 187).

## MagicQ (`316713bc` on `claude/jumps-seen-magicq-945d68`), checked 2027-01-02
Each capture was matched to its step through the session's transcript, because the files are named by time. Read by eye: try-outs 0 to 5, with Yes and with No, except a few single repeats; the first runs of 6; and 7 except the first round of d. Try-out 0 is one run in *shown* and one in bytes, not two of each.
Checksums run again: four files differ from before, the ones the report names. **The readings hold.** What has to be read differently:

| Report | Checked |
|---|---|
| 1 and 2 with *Recalculate* No differ, "not examined" | The setting was No in both: the capture before try-out 2 shows it. With No, the whole state of cue 5 came only when the jump started **from cue 3, the Cue Only cue**; jumps from cues 1 and 6, and the timecode jumps on T-L from cue 1, brought only the target's own values. MagicQ's manual says that going on from a *Cue Only* cue returns to the state tracked before it. That fits every run, but it was **not isolated**: a jump 2 → 5 with No was not made |
| 5 c (5 → 35): "P1 not at all" | **Not shown.** After the jump A and E's intensity stand at a *lit* 0 %, as for a lamp that a playback holds, where untouched lamps show a grey 0 %. So P1 was most likely started and released in the same moment. Then b, c and f are one behaviour: **every event passed over is fired at once, in order**, and fades start from 0 |
| 5 a (5 → 60): nothing fires | Holds, four runs, and 25 → 60 in 6 b fired nothing either. What separates it from b and c is **open**: 60 lies after the track's last event (40), and it is also the longest jump. For outside timecode the manual says that a jump counts only between a stack's first and last time; for T-L that did not hold (10 → 55, last cue at 50, worked). Not a rule to build on |
| 5 i with Yes: B drops to 0 at once | Holds, three runs: B snaps out while A, D and the colour take 3 s. With No it fades. Unexplained |
| 7 a and d: A stays 0 | Holds, with H1's release at 5 s and at 0 |
| 7 b: A to 6, or to 100 with release 0 | Holds, but it is a **gap**, not a rule about who lets go. H1 goes at once, while H2 waits until timeline Y runs and reaches its first cue. In that gap N is free |
| 7 c: A 0 | **No answer to c.** H1 was still active in every capture |
| No bytes for 2 with No and for most timeline jumps | True. *Shown* and bytes agreed wherever both were read, so the findings do not hang on it |

**Must MagicQ be run again before Eos? No.** Three short steps would close what is open: 2 → 5 with No, 5 → 45 on T, and 7 c with an event in X that releases H1. None decides anything for Eos.

## Eos (`06ae2deb` on `claude/jumps-seen-eos-bd34e8`), checked 2027-01-02
All series printed again from the OSC logs; every event that fired in the two runs of each jump listed from the logs; all steady captures, the event lists and the output pages read by eye; the order of try-out 7 rebuilt from the times in the logs. The seven existing shows are unchanged and one is new.
Outputs off when last read, at 08:28, three minutes before the last run; the sACN and Local DMX pages of that moment are only in that session's transcript, not in the captures folder. **Try-outs 0 to 4 and the jumps of 5 hold. Try-out 7 is no answer to FIX-316.** What has to be read differently:

| Report | Checked |
|---|---|
| 5 a, b, c, g: the jump itself changes nothing | **Holds**, both runs of each, all driven the same way. The list was on and the clock did move: in b the event at 30 came 5.0 s after the jump, in c the one at 40 and in h the one at 50 likewise. In a and g no event lies after the new place, but without the jump the next one (10 on T, 15 on T-L) would have fired 5 s later, and it did not |
| 5 e (60 → 25): "the events at 30 and 40 change nothing" | **Wrong for 40.** There P3's *On* fired while P3 was on, and P3 **went out**: C 80 → 72 within a second in both runs, and 7 in the capture 23 s after the jump. The readings stop at 10 s and do not show it |
| An *On* event lets go a submaster that is already on | **Holds**: 5 d (P2), 5 e (P3), 6 a (P2), 6 b (P1, P2), each twice, with the submaster's own fader going down. The list says *Sub n On*, and the log reports "on" while it goes out. So after a jump back, playing on gives **other light than playing did**. The manual only says that an event turns a submaster on and off; it describes "a second press lets go" for the bump button with *Dwell* at *Hold*. All our looks had *Dwell* at *Manual*. Whether another *Dwell* changes it was **not tried** |
| `Go_To_Cue Timecode`: "cannot" | **Not shown.** The manual says that the *first* timecode list is used unless the cue list is tied to another. The first was T, which has no cues, and list L was never tied to T-L. So "event not found" says nothing about Eos. This is the one command of Eos that asks for the cue that belongs at a time |
| 7 a, b, d: A to 100, and it stays there | The **readings hold**: 12 runs, each starting right (A 100 under N, 0 under H1), plus the one with captures, which are from 19 and 22 s, not 25. It is **not a relief**: see below |
| 7, "checks first" | H2 alone was measured **after** the 12 runs, not before |
| `a-rel5-run3` and `-run4` | In the stuck state, and with H1's release at 0 in spite of their name. Rightly not in the table |

### Why try-out 7 in Eos says nothing about FIX-316
H1 and H2 were submasters as Eos makes them: **HTP**, the highest level wins, both at P5. In grandMA3 and MagicQ the same looks were LTP. With HTP a 0 cannot hold down another look of the same priority:
- H1, let go, fades from its 0 back to what lies below it (N, 100). H2 wants 0. The highest is H1's way up, so A goes to 100 in H1's release time, and at once with release 0. That is the whole rise, in every run.
- H2 alone does take A to 0, because then only N is against it, at the lower P4.
- **Ruled out by the logs:** the order of firing (H2 24–30 ms before H1 let go in b, 0–3 ms after it in a and d: the same), the *Background* setting (Enabled in the 12 runs and in the H2 check alike) and H2's fader (1.0 at the end of every run).
- **Still open:** why A stays at 100 once H1 is gone. By the rule above H2's 0 should then win, and in `a-rel5-run2` it did, for 4 s (A 0.2 and then 0.1, with H2 at 51 and 71 %), after which A went back to 100 without a command. The documents do not explain it.

So one thing may be said: by hand, with a clip and from one list **the same** was seen. Whether Eos lights the lamp when one look truly relieves another was not measured.

**Lamp A stuck at 0** came after all 12 runs: the last ended at 08:17, H2 alone ran at 08:17:50, and the next run already started with A at 0. It lasted until 08:29. In that time were made `a-rel5-run3` and `-run4`, `diag-N-alone`, the two checks for 7 c (which read the submaster, not the lamp) and try-out 4 (which reads lamp B). The table is not touched by it. Like the staying at 100 it concerns two HTP submasters at the same priority that hold a 0; the cause was not found.

**The gaps the report names.** Bytes only at steady states: no finding hangs on it, *shown* and bytes agreed wherever both were read at rest. `jumps-before` not reopened: the submaster settings at the end are the same as at the start, in captures. The event lists are in no file: only a repeat has to build them again. Network traffic not measured: the outputs were off; more cannot be said.

**Must Eos be run again? Not for the question of area 2.** What a jump does is clear. One short run would close the rest: 7 a and d with H1 and H2 at **LTP**; `Go_To_Cue Timecode` with list L tied to T-L; *On* on a running submaster with *Dwell* at *Hold*. The first counts only if Eos has to weigh in FIX-316, where grandMA3 and MagicQ differ.

### The extra run, 2027-01-02, 09:07 to 09:27
Run by the main session in the same show, whose event lists were still there. Outputs read before and after: sACN, Art-Net, ArtPoll and Local DMX all Disabled. The eight show files are unchanged. Nothing was saved; H1 and H2 were put back on HTP and the
list was untied. Logs and captures: `tryout-captures/eos/jumps/extra/`. Levels are *shown*, over OSC; lamp A's bytes were not read.

| Step | Seen |
|---|---|
| 7 with H1 and H2 at **LTP**, checks | H1 let go alone: A back to 100 in 5 s. H2 alone: A to 0 in 10 s. So N was on below |
| 7 a, b, d, H1 let go over 5 s, twice each | **A stays 0** in all six |
| 7 a, b, d, H1 let go over 0 s | a: A stays 0, 6 of 6. b: 2 of 2. d: 5 of 6; **once A went to 100 at once and down to 0 in H2's 10 s**. In every d run H1 went 2 to 3 ms before H2 came; what made that one run differ was not found |
| `Go_To_Cue Timecode` with list 1 tied to event list 2 | **Works.** For 55 s it goes to cue 5, for 45 s to cue 4, twice each, in the 5 s of *Go To Cue Time*. At rest after 55 s the whole state of cue 5: A 50, B 80, D full, E red |
| *On* on a submaster that is already on, with *Dwell* at Manual and at Hold, twice each | It lets go both times, in its 10 s. So this does not hang on *Dwell* |

So Eos does answer FIX-316 when the looks are LTP: dark, and the same by hand and from a list. What is said above about HTP stands beside it: there the lamp lights, also the same by hand and from a list.

## The three beside each other
| | grandMA3 | MagicQ | Eos |
|---|---|---|---|
| Jump in a list, as found | whole state of the target cue, in its time | the same | whole state of the target cue, in a **fixed 5 s** (*Go To Cue Time*); with `Time` in that cue's own time |
| Back | that cue's state, in its time | the same | that cue's state, in a **fixed 1 s** (*Back Time*) |
| Jump in the middle of a fade | no step; the old fade goes on under the new | no step; from where it stood, in the target's time | no step; from where it stood, in the jump's 5 s |
| Timeline that presses playbacks, jump forward while running | nothing until the next event | the events passed over fire at once, fades from 0; to 60 nothing | nothing until the next event |
| The same, paused | the events passed over fire, fades from 0 | the same | nothing, also after it plays on, until the next event |
| Jump back | nothing until the next event | nothing until the next event | nothing until the next event; then an *On* lets go a look that is still on |
| Cues in a list on timecode, jump while running | nothing until the next event | the state of the cue that belongs there, in its time; before the first cue nothing | nothing until the next event; that cue then brings its whole state, in its time. On command (`Go_To_Cue Timecode`) the cue that belongs there, in 5 s |
| The exact light of playing, in the middle of a fade | no | no | no |
| A look on by hand that is also on the timeline | released when the timeline starts from 0 (*Assert Previous Events* Yes) | stays on | let go when its *On* event comes |
| One look relieves another at the same moment (FIX-316) | lamp A lights, by hand and by timeline alike (only with N's *OffWhenOverridden* at No) | A stays 0, by hand and by timeline alike | LTP: A stays 0, by hand and from a list alike (one run in six lit at 0 s). HTP: A lights, alike too |
