# LGT-01

Status: done (2026-12-29, #672)
Size: M
Group: one-light
Spec: ENG-28, ENG-29, ENG-31, ENG-32

The merge gives each priority its light over the one below, by level and cover, for memories, lists, chases, shapes and the programmer; coming in, changing over and the fader follow from it. Done: the random test of ENG-31 (ported from `tests/models/one_light.py`, written first) passes without releases, and with one priority every frame is that of `main`.

## Built
`Light` in `subprojects/engine/cmdmx-core/src/engine.rs`: a level and a cover per priority, folded once; `merge_attribute` fills it, `with_effect` adds
shapes and dips. The cover of a memory is `memory_cover`, of a list `ListFade::cover` (`cuelist.rs`). `Engine::covers` keeps the covers of the last tick,
for a look that changes over. A fall counts at cover 1 and a timed Clear by its level, as before, until LGT-02; a driven playback covers at 1 until
LGT-03. `tests/one_light.rs` plays random shows (shapes and dips too) on a Rust port of the model and on the engine, and compares them tick by tick;
27,000 were run once. A tick with 20 playbacks over 22 fixtures went from about 163 to 169 µs.
