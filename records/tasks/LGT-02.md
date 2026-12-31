# LGT-02

Status: done (2026-12-31, #680)
Size: M
Group: one-light
Spec: ENG-10, ENG-30, ENG-31, ENG-32, PBK-47, FX-106, FX-108

A Release, a playback group and a timed Clear let go from the one rule of ENG-30 (owner, 2026-12-31, ADR-017): what goes stays in the merge while its cover runs to 0,
and nothing else is kept. The rules in the merge that knew of falls beside other priorities (FIX-214, 219, 220) go out. Done: the seven situations of
`docs/research/letting-go-simple.md` give the values of S, the random shows with releases and timed Clears pass, and the PR names each rule that went. After LGT-01.
Tests of the closed #670 and #679 that still say what the criteria say come along; a Swop that ends during a release has one.

## Built
A Release, a playback group and an Off keep a copy of the look (`Fall`, `subprojects/engine/cmdmx-core/src/engine/let_go.rs`) as one more source of the ordinary merge;
its level and cover, and those of its shapes and dips, go down with one factor. A Clear with a time does the same to each value of the hand (`Fade.cover` in `programmer.rs`).
Under the lowest priority lies what the channel gives with nobody on it (`Light.ground`). `engine.rs` lost about 1300 lines net: gone are the list of falling levels
(PBK-47), the falls of dips apart (FIX-215), the level kept per lamp (FIX-214), the limit that cells share (FIX-220), the held cell (FIX-219) and the virtual cell apart.

Measured with `docs/research/release-from-output` on 3000 random shows of each kind: the engine steps in 3 to 16, the trial model of the rule in 2 to 17, `main` in 456 to over 1190. What
is left are the two on/off rules of effects, FIX-304. The seven situations give the values of the model, but for up to 1 % in a few moments (a tick in a dip or a fade).

- 16 tests in `fx_dip.rs` that held a lapsed promise are deleted, and the walks of `fx_release_walk.rs` ask for no step instead of nothing lighter.
- A playback let go and fired again is a look beside the one that goes: its fader does not end the older one (FX-109).
- A look that is let go is what the last tick showed.
- The review found a running `Clear` counted twice as Blind ends with a time (`engine.rs:8539`, `engine.rs:8557`). One cause: a value set in Blind did not end the clear
  under it, as a touch does. Mended there; the random shows now leave Blind up to three times and have positions too. What is left of it is FIX-305, older than this.
- The second review found a chase that ends by itself in its own held Swop dark for one tick (`engine/let_go.rs:74`): the Swop that counts was chosen before what went by
  itself in that tick. It is chosen after it now. Its other finding is FIX-296.
- The third review found that Blind off without a time ended a running `Clear` under values that nobody had changed (`engine.rs:8585`). The same kind as the first, so mended at its source:
  one list says what Blind changed (`Programmer::changed_since`), only that is touched, with or without a time. The random shows leave Blind without a time and without a change too.
