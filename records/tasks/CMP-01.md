# CMP-01

Status: done (2027-01-02, #688)
Size: L
Group: compared
Spec: ENG-34, PAT-54, PAT-55, SHW-53, LIB-04, ENG-06, PBK-30

Take out the repair that *Update from library* does in cues, palettes, effects and running fades (`subprojects/engine/cmdmx-core/src/engine/new_dimmer.rs`), and let blackout, the grand master and the group masters darken
the light itself of a lamp that has no dimmer; where the update would change what a cue means it is refused, with the place named. In the same build a lamp can be kept out of the masters, as a setting on the lamp (PAT-55), saved in the show by a schema step of its own (`ignore_masters` of SHW-53; `haze` stays with HAZ-01).
Done: a lamp with only white, UV or amber LEDs in a show made with 0.14.0 or older is dark in a blackout without an update, and a lamp that is kept out stays lit; FIX-242 and FIX-251 close with it.
`docs/research/console-comparison-darkens.md`; the trial is `docs/research/tryout-captures/cmdmx/darkens/trial.patch`. Before the next release.

## Built
`engine/new_dimmer.rs` is gone, with `add_dimmer` (`programmer.rs`) and `rebase` (`cuelist.rs`).
- **The masters (ENG-34).** `Mode::lacks_dimmer` (no virtual dimmer, no HTP attribute of group I); `Pass::master_factor` is what the group masters, GM and DBO make of a level of 1.
  The tick starts `scale` at it, so it lands where a virtual dimmer's does: after behaviour and the mix. A freeze of all its light (`light_frozen`) holds the
  factor too, as the frozen value of `Dimmer`; a freeze of a part has no case of its own. `explain` shows the value with the factor in it and names them.
- **The update (PAT-54).** `check_fit` also refuses a first Dimmer while the programmer (Blind and a palette edit's set-aside included), a cue or a palette holds an emitter or the Colour,
  effects too. Effects in a palette name no lamp (FX-22) and hold nothing up. The notice is silent for a lamp that is all LEDs and colour (`library/dimmers.rs` `only_emitters`,
  shared with LIB-08) and says *darken its LEDs only* of one with a part no master reaches.
- **Kept out (PAT-55).** `Fixture::ignore_masters`, `patch.ignore_masters {ids, on}`, schema 36; the toggle in Patch's Selected panel and the tag `NGM`.

Tests `cmdmx-core/tests/no_dimmer.rs`: 300 random shows with the masters at full give the bytes of the engine before this (`no_dimmer_golden.txt`, written by that engine; never
regenerate it), and the same shows with the masters moving; the same lamp with and without a virtual dimmer side by side, 600 random shows; a show written by 0.14.0; `emitters_only.rs`; scenario `ENG-34-…`. The tests of the repair went with it.
Run `tests/manual/runs/2027-01-02-CMP-01.md`.
