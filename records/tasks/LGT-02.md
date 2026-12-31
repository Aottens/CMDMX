# LGT-02

Status: doing
Size: M
Group: one-light
Spec: ENG-10, ENG-30, ENG-31, ENG-32, PBK-47, FX-106, FX-108

A Release, a playback group and a timed Clear take the cover down with the level, and light that was let go does not come back; the rules in the merge that knew of falls beside other priorities (FIX-214, 219) go out. Done: the random test passes with releases, the tests in `subprojects/engine/cmdmx-core/tests/hold.rs` of the closed #670 that still say what the criteria say pass, and the PR names each rule that went. After LGT-01. The review of #671 (2026-12-29) found the text of ENG-30 about a Swop too wide (`specs/modules/engine-merge.md:63`); it was put right in #672, and this task has a test for it: Normal at full and High at 0 %, released together under a Swop that ends meanwhile → dark throughout.
