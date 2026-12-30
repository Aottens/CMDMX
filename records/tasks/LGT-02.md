# LGT-02

Status: done (2026-12-30, #679)
Size: M
Group: one-light
Spec: ENG-10, ENG-30, ENG-31, ENG-32, PBK-47, FX-106, FX-108

A Release, a playback group and a timed Clear take the cover down with the level, and light that was let go does not come back; the rules in the merge that knew of falls beside other priorities (FIX-214, 219) go out. Done: the random test passes with releases, the tests in `subprojects/engine/cmdmx-core/tests/hold.rs` of the closed #670 that still say what the criteria say pass, and the PR names each rule that went. After LGT-01. The review of #671 (2026-12-29) found the text of ENG-30 about a Swop too wide (`specs/modules/engine-merge.md:63`); it was put right in #672, and this task has a test for it: Normal at full and High at 0 %, released together under a Swop that ends meanwhile → dark throughout.

## Built
Built anew on design A (ADR-017), not on the first version (`claude/lgt-02-letting-go`), whose tests and random shows are the yardstick.
A look that is let go becomes a `Fall`: per lamp and `Htp` attribute the level and cover it showed by itself, worked out by the ordinary merge with that look
as the only source (`Engine::let_go`, `capture`, in the new `subprojects/engine/cmdmx-core/src/engine/let_go.rs`). `put_falls` in `engine.rs` lays all falls and a
timed Clear on the light of what stays, from the highest priority down; `note` writes down at each letting go how far the falls above cover a level. A virtual
cell Dimmer (`OnCell`) goes with the factor it had.
Out went: `falls_of`, `LetGo`, `release_falls`, `release_now`, `CellLimit`, `limit_cells`, `Hold`, `released_cell`, `stays_on`, `level_that_goes`, `master_falls`, and with
them the rules: falls among themselves by level and not by priority; a fall is no more than what is on stage; a running fall is not lowered under a higher look; a level
takes along the shapes that have none; the higher of the Clear and the look below; a cell held at its light by a limit per tick.
138 lines fewer in `cmdmx-core/src` than before; the first version had 480 more. A jump on a timeline costs what it did.
Found in the review of the code: a Release between two ticks also stepped the lists and chases that stay, so a chase that ended just then never went
(`pbk_52_a_release_between_ticks_does_not_move_a_list_or_a_chase`).
The review of #679 found three more, each mended at its cause: a relative effect had a light of its own beside the look it moved; a timed Clear was copied to the
cells of its fixture, so a touch did not end it there (what is noted is now kept apart from the fades, `Programmer::noted`); a second Release within one tick
counted an effect on a running fall twice (`Fall::before`). `pbk_52_random_looks_and_effects_let_go_in_any_order` finds these three; effects let go with
a look were not in the random shows.
The second review found five more. Four are one kind, a whole fixture against its cells: a Clear of the whole that forgot the dip of one cell, a hidden hand value that
came up on a virtual cell, a cell's own Clear that took its fixture's note, and a relative effect on a cell over a running fall of the whole. The fifth: a look without
an intensity showed as releasing. The kind is found by `eng_30_random_looks_on_fixtures_and_cells_go_without_a_jump` (`CELL_SHOWS`) and, with the hand in it,
`eng_10_random_clears_on_fixtures_and_cells_seldom_jump`.
Not right yet, both before 0.15.0: what a relative effect leaves on a look that is already on its way out (FIX-302), and cells of a bar with one Dimmer (FIX-303).
