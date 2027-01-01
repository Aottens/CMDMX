# LGT-03

Status: done (2027-01-01, #683)
Size: S
Group: one-light
Spec: ENG-33, TML-09

After a timeline jump level, cover and the level and cover a release started from are those of playing. Done: `tml_09_…` with clips of two priorities, and a release running at the jump, within 1 DMX step. After LGT-02.

`tml_09_also_with_effects_in_the_cues` (`subprojects/engine/cmdmx-core/tests/timeline_jump.rs`, FIX-285) plays its random shows with one priority. With *Normal* and *High*, as the other kinds have, 58 of 3000 gave other light after a jump (2026-12-30), mostly where a jump comes from elsewhere: `start_cue_runs` then reads the covers of the last tick before the jump (`Engine::covers`). This task lets the line in `playback` that sets one priority go.

## Built
What a timeline drives covers as any look does: the two places that gave it cover 1 at once (`htp_cover`, `shape_cover`) are gone, which is FIX-284. For *Changing over* (ENG-29) a look that
fires reads, where it fires (`timeline_reads` in `subprojects/engine/cmdmx-core/src/engine/timeline_run.rs`), how far the driven looks cover as the moment of its event begins: of a look that
another event of that moment changed already, what it covered before (`TimelineRun::before`). It reads them from the looks and leaves those as they are. Playing and a jump take the same way.
The first review of #683 found five faults; four had one cause, that the first version read the covers at another place and by rules of its own. `eng_33_random_clips_give_the_light_of_faders_by_hand`
finds that whole kind: random clips against the same faders moved by hand, on lamps and on cells (143 of 300 differed, now 0 of 12,000). It also found that two clips that meet let the look
below flash through. Random jumps (`MEETS`) now have clips that meet and a chase.
Found on the way and mended at the cause, also without a timeline: a list let go while a cue takes it between an intensity shape and a stored level went out with the square of what was left
(`playback_layer`, since LGT-02).
On a cell without a Dimmer channel a shape covers all at once, so `with_effect` fades it in from the light without it: its priority's own level and, of the light below, what only the shape hides.
The second review found that two cases were not enough there; now it is one sum. `eng_31_random_shapes_come_in_and_go_without_a_step` finds that kind: 0 of 3000, 28 before, 6 on the engine before LGT-03. Two older steps it found are FIX-312 and FIX-313.
The third review found that a list read no covers for cells it seemed to have already; that filter is gone (FIX-314).
The fourth review found the same at the point where a timeline loops: whether to keep the covers of a moment was a saving of its own, and is gone as well (FIX-315).
