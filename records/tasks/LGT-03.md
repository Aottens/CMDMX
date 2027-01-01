# LGT-03

Status: done (2027-01-01, #683)
Size: S
Group: one-light
Spec: ENG-33, TML-09

After a timeline jump level, cover and the level and cover a release started from are those of playing. Done: `tml_09_…` with clips of two priorities, and a release running at the jump, within 1 DMX step. After LGT-02.

`tml_09_also_with_effects_in_the_cues` (`subprojects/engine/cmdmx-core/tests/timeline_jump.rs`, FIX-285) plays its random shows with one priority. With *Normal* and *High*, as the other kinds have, 58 of 3000 gave other light after a jump (2026-12-30), mostly where a jump comes from elsewhere: `start_cue_runs` then reads the covers of the last tick before the jump (`Engine::covers`). This task lets the line in `playback` that sets one priority go.

## Built
What a timeline drives covers as any look does: the two places that gave it cover 1 at once (`htp_cover`, `shape_cover`) are gone, which is FIX-284. For *Changing over* (ENG-29) an event on a
timeline reads the covers of its own moment and not those of the last tick: `timeline_covers` in `subprojects/engine/cmdmx-core/src/engine/timeline_run.rs` works them out from the driven looks
of that priority and those on their way out, only for what the firing playback does not hold yet. Playing and a jump take the same way, so where ticks lie makes no difference. A jump costs what it
did, within about 10 % (without that limit it cost three to four times as much).
Found by the random shows and mended at its cause: a list let go while a cue takes it from an intensity shape to a stored level went out with the square of what was left (`playback_layer`, since LGT-02).
Random jumps, with both priorities in every kind: 12,000 shows each of plain looks, groups, clips on lists and effects, one differs (FIX-310); before, 67 of 3000 with effects.
