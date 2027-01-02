# CMP-01

Status: doing
Size: L
Group: compared
Spec: PAT-54, PAT-55, SHW-53, LIB-04, ENG-06, PBK-30

Take out the repair that *Update from library* does in cues, palettes, effects and running fades (`subprojects/engine/cmdmx-core/src/engine/new_dimmer.rs`), and let blackout, the grand master and the group masters darken
the light itself of a lamp that has no dimmer; where the update would change what a cue means it is refused, with the place named. In the same build a lamp can be kept out of the masters, as a setting on the lamp (PAT-55), saved in the show by a schema step of its own (`ignore_masters` of SHW-53; `haze` stays with HAZ-01).
Done: a lamp with only white, UV or amber LEDs in a show made with 0.14.0 or older is dark in a blackout without an update, and a lamp that is kept out stays lit; FIX-242 and FIX-251 close with it.
`docs/research/console-comparison-darkens.md`; the trial is `docs/research/tryout-captures/cmdmx/darkens/trial.patch`. Before the next release.
