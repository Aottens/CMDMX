# LGT-02

Status: doing
Size: M
Group: one-light
Spec: ENG-10, ENG-30, ENG-31, ENG-32, PBK-47, FX-106, FX-108

A Release, a playback group and a timed Clear take the cover down with the level, and light that was let go does not come back; the rules in the merge that knew of falls beside other priorities (FIX-214, 219) go out. Done: the random test passes with releases, the tests in `subprojects/engine/cmdmx-core/tests/hold.rs` of the closed #670 that still say what the criteria say pass, and the PR names each rule that went. After LGT-01. The review of #671 (2026-12-29) found the text of ENG-30 about a Swop too wide (`specs/modules/engine-merge.md:63`); it was put right in #672, and this task has a test for it: Normal at full and High at 0 %, released together under a Swop that ends meanwhile → dark throughout.

## Built
Letting go is in the merge with the rest (`merge_attribute`, `subprojects/engine/cmdmx-core/src/engine.rs`): a fall brings a level and a cover to its own
priority, both going to 0 in its time. `Engine::judge_falls` notes at every letting go how far the falls above cover each fall; `still_counts` is the measure
in which a fall covers. A timed Clear is a fall of the programmer. An intensity shape without a stored level falls too (`loose_shape`, FIX-285).
Rules that went out: falls among themselves by level and not by priority; a fall that is over has no say beside one that runs; a fall is no more than what is
on stage; a running fall is not lowered under a higher look (`covered`); the falling level takes along the shapes that have none (`loose_shapes`); the
higher of the Clear and the look below. With a virtual cell Dimmer or a default that is not 0 the old way stays (FIX-289).
Tests: the random shows of `tests/one_light.rs` now let go too (2000 of each of the nine kinds and 6000 at 50 % run once without a difference); they found a
cell with a shape of its own that covered as its fixture did. Of the 35 tests of #670 32 pass; the other three ask for what ENG-29 decided otherwise: a
fader that does not scale the cover, a stored 0 % that counts in the progress, and a look that comes in hidden and keeps what is below dark at once.
