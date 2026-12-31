# LGT-03

Status: doing
Size: S
Group: one-light
Spec: ENG-33, TML-09

After a timeline jump level, cover and the level and cover a release started from are those of playing. Done: `tml_09_…` with clips of two priorities, and a release running at the jump, within 1 DMX step. After LGT-02.

`tml_09_also_with_effects_in_the_cues` (`subprojects/engine/cmdmx-core/tests/timeline_jump.rs`, FIX-285) plays its random shows with one priority. With *Normal* and *High*, as the other kinds have, 58 of 3000 gave other light after a jump (2026-12-30), mostly where a jump comes from elsewhere: `start_cue_runs` then reads the covers of the last tick before the jump (`Engine::covers`). This task lets the line in `playback` that sets one priority go.
