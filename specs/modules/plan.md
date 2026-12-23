# Module spec: the rig plan (PLN)

Owner: `cmdmx-core` (a fixture's place, arranging), `cmdmx-daemon` (commands, snapshot) and `subprojects/app` (the Plan
view). Status: **PLN-01..18 approved by owner 2026-12-06 (P2-03, IDEA-25, every recommendation accepted); PLN-19..26 approved by owner 2026-12-06 (P2-04, every recommendation accepted).** **PLN-27 approved by owner 2026-12-09 (P2-10, every recommendation); amended by owner 2026-12-09 (the Selected panel's
*Pitch* field).** **PLN-28..32 approved by owner 2026-12-09 (P2-13, IDEA-62, every recommendation accepted).** Builds on `patch.md` (PAT-14,
PAT-19), `programmer.md` (PRG-01, PRG-03), `ui.md` (UI-11, UI-42, UI-60, UI-70, UI-71, UI-83, UI-88), `ipc.md` (IPC-06,
IPC-58), `showfile.md` (SHW-04) and `undo.md` (UNDO-01).

Behavioural reference: Titan's Layouts window and Layout View (v16 and later, *Controlling fixtures › Layouts*): elements
placed freely on a grid with snap, a box drawn to select, a live mimic of intensity and colour per element, an Arrange menu
with shapes. Titan keeps any number of layouts apart from the fixture handles, and a separate per-group layout for Shapes and
the Pixel Mapper. grandMA3 (layouts as pool objects; lasso, Align, Line, Grid and Circle arrangements) and Onyx (*2D Plan
View*: pages, layers, Align, Spread, Circle and Grid layouts, a background image) do the same. No console keeps its 2D
layout live with its 3D stage: each copies positions once. Research notes: the P2-03 PR.

## Purpose
See the rig as it hangs, from above: every fixture at its place, in its live colour at its intensity. Tap a fixture to select
it or draw a box over a row, in the order you drag. Placing the rig is quick: drag fixtures in, snap them to a grid, and lay
a selection out in a line, a grid or a circle. The place is a real position in metres, so the 3D visualiser (IDEA-41, phase
4) and pixel effects (IDEA-33 part 7, IDEA-58) can later read the same place instead of a second one.

## Definitions
- **Plan:** the top view of the stage. **x** runs left to right as the audience sees the stage, **y** from the front edge
  of the stage towards the back, **z** is height above the stage floor; all in metres, with (0, 0, 0) at the front edge in
  the middle. The plan is drawn with the front at the bottom, as a lighting plot.
- **Place:** a patched fixture's `place {x, y, z, rot}`. `rot` is its turn in degrees as seen from above, 0 to below 360,
  clockwise, 0 facing the back of the stage. A fixture without a place is **unplaced**.
- **Plan view:** the Fixtures window showing the plan (PLN-10).
- **Plan grid:** the spacing the plan snaps to, `plan_grid` in the show's settings.

## Acceptance criteria

### The place (core, show, daemon)
- **PLN-01** **A place per fixture.** A patched fixture may hold `place {x, y, z, rot}`; x, y and z lie in −500 … 500 m and
  rot in 0 … <360 (a value of 360 or more is taken modulo 360, a negative one likewise). A fixture patched new is unplaced.
  Cells (multi-cell fixtures) share their fixture's place. A parked fixture (PAT-29) keeps its place. Copy (PAT-40) gives
  the copies no place, so two fixtures never land on the same spot unasked. Test `pln_01_…`.
- **PLN-02** **Schema 17** (SHW-04 migration from 16). The patch entry gains `place`, left out when unplaced, and the show
  settings gain `plan_grid` (metres, 0.05 … 5, default 0.5), left out at its default. A schema 16 show loads with every
  fixture unplaced. An older engine refuses schema 17 (SHW-04): a show saved after this build does not open in 0.11.0, the
  service candidate. Tests `shw_33_…` (SHW-33 in `showfile.md` points here).
- **PLN-03** **Placing.** `patch.place {ids, x?, y?, z?, rot?}` sets the given fields on each fixture of the range (PAT-19)
  and keeps the others; an unplaced fixture takes 0 for a field not given. `patch.place_each {places: [{id, x, y, z?, rot?}]}`
  sets a place per fixture, for a drag of several. `patch.unplace {ids}` clears the place. A value out of range, given or
  computed (PLN-04), refuses the whole command with one `warning` naming the field (IPC-06, PAT-19), and nothing changes; a
  field of the wrong type stays an `error` to the sender. Each accepted command is one undo step (UNDO-01). Tests `pln_03_…`.
- **PLN-04** **Arranging.** `patch.arrange {ids, shape, …}` places the fixtures in the order `ids` gives (the selection order
  when the app sends it), placed or not, as one undo step:
  - `line {spacing}`: along x, `spacing` metres apart (default the plan grid), starting at the first fixture's place, or at
    (0, 0) when it is unplaced; y, z and rot come from that first fixture.
  - `grid {columns, spacing_x, spacing_y}`: rows of `columns`, filled left to right, then the next row towards the back,
    starting at the first fixture's place as `line` does.
  - `circle {radius}`: evenly on a circle around the mean x and y of the placed fixtures among `ids` (else (0, 0)), the
    first at the front of the circle, then clockwise as seen from above; z comes from the first fixture as `line` does, and
    each fixture's rot points away from the centre.
  `columns` is 1 … 64; `spacing`, `spacing_x`, `spacing_y` and `radius` are 0.05 … 100 m. 201–204 unplaced, `line {spacing: 1}`
  → 201 at (0, 0), 202 at (1, 0), 204 at (3, 0). 201–208 unplaced, `grid {columns: 4, spacing_x: 1, spacing_y: 2}` → 204 at
  (3, 0), 205 at (0, 2), 208 at (3, 2). 201–204 unplaced, `circle {radius: 2}` → 201 at (0, −2) rot 180, 202 at (−2, 0) rot
  270, 203 at (0, 2) rot 0, 204 at (2, 0) rot 90, all at z 0. A result outside −500 … 500 m (a `line {spacing: 100}` over ten
  fixtures) is refused whole as PLN-03 says. Tests `pln_04_…`.
- **PLN-05** **Align and distribute.** `patch.align {ids, edge}` with `edge` one of `left`, `right`, `front`, `back`,
  `middle_x`, `middle_y` gives every placed fixture of the range the smallest x, the largest x, the smallest y, the largest y,
  or the mean x or y of them. `patch.distribute {ids, axis}` (`x` or `y`) keeps the two outermost fixtures on that axis and
  spaces the others evenly between them, in the order of their current place on that axis (ties by user number). Unplaced
  fixtures are skipped; fewer than two placed (three for distribute) changes nothing and says so. One undo step each.
  Tests `pln_05_…`.
- **PLN-06** **Over the wire.** Each patched fixture in the snapshot and in patch deltas carries `place` (left out when
  unplaced); `plan_grid` rides with the show settings. The commands of PLN-03..05 and `settings.plan {plan_grid}` are listed
  in `ipc.md` as IPC-71, which points here. Tests `ipc_71_…`.

### The Plan view (app)
- **PLN-10** **Plan in the Fixtures window** (amends UI-88). The switch in the Fixtures window's title row becomes
  **Fixtures | Groups | Plan**, remembered per workspace as UI-88 says. Plan draws every placed fixture at its place, front
  at the bottom. The view opens fitted to the placed fixtures; scroll or pinch zooms, a two-finger drag or ⌥-drag pans, and
  **Fit** in the title row fits again. The title row's info reads "Plan · 48 placed · 8 not placed". Zoom and pan are kept
  per workspace as a window's scroll position is (UI-94).
- **PLN-11** **The symbol.** A fixture is a round symbol of fixed size on screen (not to scale), with its user number, its
  live colour at its intensity as the tile's stripe has it (UI-60, IPC-58), and the selected, target and in-programmer marks
  of UI-11. A multi-cell fixture is a bar with its cells as segments in cell order, turned by its rot. A parked fixture is
  grey with `PARK` and cannot be tapped (UI-11). An effect shows `~` as on a tile. The live colours are drawn on layers
  (UI-71) and the app stays within its CPU budget with the Plan on show (UI-70, `scripts/app-cpu.sh`).
- **PLN-12** **Selecting.** A tap on a symbol is a tile tap (UI-11): one `programmer.select`, the armed-function rules of
  UI-42 included. A drag of more than 4 pt over empty plan draws a box; on release the fixtures it touches are selected in
  the **direction of the drag**: ordered by where they lie along the line from where the drag started to where it ended,
  ties by user number. A box dragged left to right gives a row left to right; dragged right to left, the same row reversed.
  It sends one `programmer.select` per fixture and skips one already selected, as UI-83 does. Our own choice: Titan's manual
  does not say in which order a box selects. Checked by hand with Fan, so the order shows on stage.
- **PLN-13** **Edit.** An **Edit** toggle in the title row unlocks the plan (Titan: Lock). While it is on:
  - dragging a symbol moves it, and when it is selected, every selected placed fixture with it; the drop snaps the symbol
    held to the plan grid (⌘ held: no snap) and moves the others by the same amount, so an arrangement keeps its shape, and
    sends one `patch.place_each`, so a drag is one undo step;
  - the arrow keys do nothing new: ⌥ with an arrow stays Fix ±1, All and Highlight (UI-86), and ↑ and ↓ stay the command
    history while Keys is live (UI-27); fine placing is a drag with ⌘ or typing in the Patch table (PLN-17);
  - a box still selects (PLN-12) and a tap still selects; Edit changes nothing in the programmer.
  Edit is per window and off when the workspace is left. Plan grid lines show while Edit is on.
- **PLN-14** **Not placed.** Under the plan a strip lists the unplaced fixtures in handle order, as small symbols with their
  user number. A tap selects one as a tile tap does. In Edit, dragging one onto the plan places it there (snapped);
  dragging a placed one onto the strip unplaces it. The strip hides when every fixture is placed.
- **PLN-15** **Arrange.** In Edit, the softkeys offer **Line**, **Grid**, **Circle**, **Align** (left, right, front, back,
  middle across, middle deep) and **Distribute** (across, deep), and **Unplace**. Line, Grid and Circle open a small sheet with
  the values of PLN-04, filled with the last values used (the plan grid at first), and send one `patch.arrange` for the
  selection in selection order. Each refuses with no selection and says what to select.
- **PLN-16** **Grid size.** The plan grid is set in the Plan's title row menu, shown while Edit is on (PLB-05) (0.1,
  0.25, 0.5, 1, 2 m, or typed) and sent as `settings.plan {plan_grid}`.
- **PLN-17** **In the Patch table.** The Patch table gains the columns **X**, **Y**, **Z** and **Rot**, empty for an
  unplaced fixture. Editing one on a multi-selection (PAT-19, UI's patch edits) sends one `patch.place` with that field for
  every selected row; clearing X or Y of a placed fixture asks whether to unplace it.
- **PLN-18** **The manual and a run.** The manual gets a *Rig plan* section on the Fixtures window page, and a home run on
  Art-Net (`tests/manual/plan.md`, Claude listens) places the Demo rig, arranges a row and a circle, selects a row by box both
  ways and fans it, and checks that Undo takes back a drag.

### The plan's look (P2-04; approved by owner 2026-12-06)
After PLB-03 the owner found the plan too small to use and its symbols not good-looking (2026-12-06): every fixture the same
small circle at every zoom, labels and marks overlapping their neighbours, a fixture at 0 % a black hole, and Fit cutting off
the bottom row. The owner approved the direction of a sketch: a symbol per kind of fixture that grows with the zoom, marks
inside the symbol, and a plan that can fill the screen. These criteria amend PLN-10 and PLN-11 and the owner's decision 7.

- **PLN-19** **A fixture's kind** (engine). Each patched fixture in the snapshot carries `kind`, derived from its profile in
  core, in this order: `mover` when it has Pan and Tilt; `bar` when it has two or more cells; `wash` when it mixes colour
  (RGB, CMY or emitters) or has a colour wheel; `dimmer` when its only attributes are intensity; else `other`. The kind
  follows a profile update (PAT-42) and is not stored in the show. IPC-71 lists it. Tests `pln_19_…`, one per kind: `mover`,
  `wash` and `dimmer` on the Demo rig's profiles (its Wash has Pan and Tilt, so it is a `mover`), `bar` and `other` on
  inline test profiles as `cmdmx-core/tests/cells.rs` builds them. The Demo rig itself does not change.
- **PLN-20** **Symbols grow with the zoom** (amends PLN-11 and decision 7). A symbol is drawn to a nominal size on the plan:
  0.4 m across for `mover`, `wash`, `dimmer` and `other`; a `bar` is 0.25 m deep and 0.25 m per cell long. On screen the
  across size (a bar's depth) stays between 22 and 72 pt, so a far zoom still shows every fixture and a near one does not
  fill the screen; a bar's length scales with the same factor. Zooming in makes symbols bigger, not only further apart.
- **PLN-21** **A shape per kind.** `mover`: a circle with a gap at its back, as a yoke seen from above, and a short tick on
  its rim in the direction of its rot. `wash` and `other`: a plain circle. `dimmer`: a rounded square. `bar`: a rounded bar
  with its cells as segments in cell order, turned by its rot (as PLN-11).
- **PLN-22** **Colour that stays visible.** The fill is the live colour at its intensity (UI-60, IPC-58). At 0 % the fill is
  the plan's background and the rim keeps the colour at full, so a fixture that is out still shows its colour; above 0 %
  the rim is a lighter tint of the fill. Each cell of a bar does the same on its own.
- **PLN-23** **Marks on the symbol, never on a neighbour.** The user number is drawn inside the symbol, in a dark or
  light text colour chosen by the fill's brightness, its size following the symbol's (8 to 20 pt, never wider than the
  symbol); it is always drawn (amended in PLB-05's hand check, owner 2026-12-06: below 28 pt it had left every number
  off at Fit). The selection order is a small blue badge on the top-right of the rim with its number; the current target
  gets a thick blue rim (UI-11's double border); in programmer is a small red dot on the top-left of the rim; an effect
  is a small `~` on the bottom of the rim. A parked fixture has a dashed grey rim and no fill, and cannot be tapped; no
  text says so. Nothing is drawn under or beside a symbol: every mark stays within the symbol's box plus its badge, so a
  mark never lies over a neighbour as long as the two symbols themselves do not touch. At a zoom so far out that the 22
  pt minimum makes neighbours touch, symbols may overlap and the later one in handle order is drawn on top.
- **PLN-24** **Fit fits everything.** Fit, and the fit on open, include every placed symbol with its badge, with a margin
  of 24 pt on each side; no symbol is cut off. Checked by hand on the Demo rig in a grid.
- **PLN-25** **Expand** (our own choice). The Fixtures window's title row gets **Expand** while it shows the Plan: the
  window then takes the whole window grid of its workspace, the other three windows hidden, while the side column,
  attribute bar and playback area stay, so the plan is big and programming stays at hand. **Expand** again, or a workspace
  switch and back, gives the grid back; the plan keeps its zoom and pan through both. It is remembered per workspace.
- **PLN-26** **The manual and a hand check.** The manual's *Rig plan* section gets a new screenshot and a line per kind
  and mark; a hand check on the Demo rig (Claude drives) compares the sketch's points. The run patches an LED bar from the
  library into its temporary show, so every kind but `other` is on the plan: a symbol per kind, growth with the zoom, a
  fixture at 0 % still coloured, marks only on their own symbol in a grid at 1 m, the number readable at Fit, Fit with
  nothing cut off, Expand and back.

### Cells on the plan (P2-10, IDEA-33 part 7; approved by owner 2026-12-09)
- **PLN-27** **A place per cell** (for pixel effects, `effects.md` FX-82). A multi-cell fixture's place gains `cell_pitch`
  (metres, 0.01 … 2, default 0.1, left out at its default). Its cells lie in a line through the fixture's place, in cell
  order, `cell_pitch` apart and centred on it, along the fixture's left-to-right axis turned by `rot`: with rot 0 cell 1
  is at the left as the audience sees it. `patch.place {ids, cell_pitch}` sets it (PLN-03, one edit step); the Patch
  table's **Rot** column is followed by **Pitch**, empty for a fixture without cells (PLN-17), and the Selected panel
  has a **Pitch** field, shown while a placed fixture with cells is selected, that sets it for those (amended by owner
  2026-12-09, review of #412). The snapshot carries it
  with the place (PLN-06). The bar symbol (PLN-11, 21) stays as it is drawn. Schema 25 (SHW-41). Tests `pln_27_…`.

### The Plan in a window of its own (P2-13, IDEA-62; approved by owner 2026-12-09)
Programming *Kerk* (2026-12-09), the owner found the Plan in the Fixtures window still too small to use, even with Expand
(PLN-25), and asked for a view of its own that can be torn off the main window and later go to a second screen. Consoles
with external screens (Titan, grandMA3, Onyx) let a layout or plan window go to any screen. These criteria keep the Fixtures window's Plan (PLN-10) and add a window beside it.

- **PLN-28** **The Plan window.** A **Pop out** button in the Plan's title row (PLN-10, beside Fit and Expand), and
  **Window › Plan** (⇧⌘P) in the menu bar, open the **Plan window**: a separate macOS window titled "Plan · <show>" that
  can be moved to any screen, resized and made full screen as any Mac window. It shows the same plan as the Fixtures
  window's Plan, with everything PLN-10..26 give it: symbols with live colour, tap and box selection, Fit, Edit with drag,
  snap, the Not placed strip and Arrange, and the grid size. It sends the same commands, so a selection made there shows in
  the main window at once. There is one Plan window; Pop out or ⇧⌘P while it is open brings it to the front. Checked by hand.
- **PLN-29** **Its own zoom and keys.** The Plan window keeps its own zoom, pan and Edit toggle, apart from any Fixtures
  window's Plan. While it has focus, a key typed goes to the main window's command line as if typed there (Keys live,
  UI-27; the keypad tokens and Enter), so a selection on the second screen and `@ 50 Enter` on the keyboard work without
  clicking back; Esc ends Edit first, then clears the line as UI-44 says. ⌘Z and ⇧⌘Z are Undo and Redo as in the main
  window. Checked by hand.
- **PLN-30** **Where it was.** The app remembers whether the Plan window was open, and its screen, frame and full-screen
  state, per Mac (not in the show). At the next start it opens there again; when that screen is gone it opens on the main
  screen. Closing it with its close button closes only the Plan window. Checked by hand with a second screen and without.
- **PLN-31** **Lock and the CPU budget.** While the console is locked (UI-38) the Plan window shows the same cover as the
  main window and takes no input. With the Plan window open on a placed rig, the app stays within its CPU budget (UI-70):
  `scripts/app-cpu.sh --plan-window` adds the case, idle and with `--demo`; the live colours are drawn on layers (UI-71).
- **PLN-32** **The manual and a hand check.** The manual's *Rig plan* section gets a paragraph and a screenshot of the
  Plan window; a hand check (Claude drives, on *Kerk*'s placed rig in a copy) pops it out, moves and resizes it, selects a
  row there and types `@ 50 Enter`, checks Undo, quits and restarts the app to see it reopen where it was, and locks the
  console.

### Orientation (VIZ-02, for the visualiser; approved by owner 2026-12-11, every recommendation accepted)
The visualiser (`visualiser.md`) and aiming from 3D (IDEA-68) need to know which way a fixture hangs: upside down under a
truss, standing on the floor, a bar on its side, a par tilted at the stage. `rot` alone cannot say it.

- **PLN-33** **Tilt and roll in the place.** A place gains `tilt` and `roll` in degrees, −180 … 180 (a value outside is
  wrapped into it), default 0 and left out of the file and the wire at 0. Their meaning, shared by every reader: a
  fixture at rest hangs with its beam straight down, its left-to-right axis along x and its front towards the back of
  the stage; `roll` turns it about its front-to-back axis, then `tilt` about its left-to-right axis, then `rot` about the
  vertical (PLN-01). So rot 0, tilt 45 aims the beam down and towards the back (a front-truss par at the stage); rot 180,
  tilt 45 down and towards the audience; tilt 180 points it straight up (standing on the floor); roll 90 points it to the
  audience's right and stands a bar's cells upright. `patch.place` and `patch.place_each` take `tilt` and `roll` as they
  take `rot` (PLN-03); `patch.arrange` takes them from the first fixture as it takes z (PLN-04); a cell keeps its fixture's
  (PLN-27). The engine only stores them: no output depends on them. The snapshot and patch deltas carry them in `place`
  (IPC-71). Schema step SHW-46. Tests `pln_33_…` (set, wrap, left out at 0, arrange, the wire).

### A click beside the lamps (approved by owner 2026-12-23)
- **PLN-34** **A click on empty plan deselects.** A click (no drag, PLN-12) on the plan where there is no symbol empties the
  selection, in the Plan of a window and in the Plan window (PLN-28). Only the selection goes, whatever `clear_precedence`
  says (PRG-29): the programmer keeps its values. It sends `programmer.deselect`, one undo step of its own, "Deselect", so
  one Undo brings the selection back; with nothing selected nothing is sent and there is no step. It does nothing with ⇧ or
  ⌘ held, while Record or a function is armed (it stays armed, UI-42), on the strip (PLN-14) or on a parked fixture. Inside a
  zone is empty plan too; the zone's name selects the zone as before. With Edit on it is the same, except on a zone's outline
  or handles and while a zone is being drawn. Tests `pln_34_…` for the command; the click by hand in both.

## Out of scope (this spec)
- More than one Plan window, a Plan window per show, and the 3D visualiser's window (IDEA-41): a second screen may later
  hold both, decided with IDEA-41.
- Several plans or layouts per show, and playbacks, macros or groups as elements on them: they come with user pages (IDEA-26).
- A background image (the venue's floor plan), drawn truss, text and shapes: a later task when asked.
- Beams and pan/tilt direction on the symbol: the 3D visualiser (IDEA-41, phase 4).
- Shapes that read the place (pixel effects are `effects.md` FX-82..90), video on the plan (IDEA-58), and the place on
  the phone page (IDEA-42).
- Patching from the plan (adding fixtures by drawing them).
- Arranging by a group's own layout as Titan's Group Layout Editor does: the group grid (PRG-73) stays the selection's order
  tool; the plan is where things hang.

## Questions for the owner (P2-03; answered below)
1. **One plan, real places.** One plan per show, on each fixture's place in metres, which 3D and pixel effects can read
   later. *Recommended.* Not chosen: Titan's free layouts, several per show, not tied to where things hang (they come with
   user pages, IDEA-26).
2. **Where it shows.** A third choice on the Fixtures window's switch, **Fixtures | Groups | Plan**, so every workspace with a
   Fixtures window can select from the plan while programming. *Recommended.* Not chosen: a screen of its own on the rail,
   where the programmer and palettes are out of reach.
3. **Front at the bottom**, origin at the front edge in the middle, x left to right as the audience sees it. *Recommended*,
   as a lighting plot reads.
4. **A box selects in the direction of the drag** (PLN-12). *Recommended*: it makes a fan in the order you want with one
   gesture. Not chosen: always left to right, as the Fixtures window's box (UI-83).
5. **Helpers in this spec:** grid snap, Line, Grid, Circle, Align, Distribute and nudging with the arrow keys. *Recommended.*
   Titan has snap and shapes; Align and Circle are what grandMA3 and Onyx add.
6. **Background image later.** *Recommended*: the church plan is easy to place by hand, and an image in the show file needs
   its own care in the autosave. Say if you want it in this spec.
7. **Symbols not to scale**, the same size at every zoom. *Recommended*; a size per fixture can follow with 3D.
8. **Schema 17**: a show saved after PLB-01 does not open in 0.11.0. *Recommended to accept*: program *Kerk* for the service
   on 0.11.0 as planned, and place its rig on a later build.

## Builds (proposed)
- **PLB-01** alone (M): core, show and daemon: PLN-01..06, schema 17.
- **PLB-02** alone (L): the Plan view: PLN-10..12, its part of PLN-18's manual. Needs PLB-01.
- **PLB-03** alone (M): editing: PLN-13..17 and the run of PLN-18. Needs PLB-02.

## Questions for the owner (P2-04; answered below)
1. **Big through Expand** on the Fixtures window (PLN-25), keeping the attribute bar and side column so you can program
   from the big plan. *Recommended.* Not chosen: a Plan tab on the Views screen, where the attribute bar is not shown.
2. **The kind is derived** from the profile's attributes in the engine (PLN-19). *Recommended.* A way to set it by hand in
   the profile editor can follow if a fixture is drawn as the wrong kind.
3. **Nominal 0.4 m, 22 to 72 pt on screen** (PLN-20). *Recommended*; the numbers are easy to tune in the hand check.
4. **Trusses later**, with the background image (out of scope above). *Recommended*: the sketch showed them only as
   context.

## Builds (P2-04)
- **PLB-04** with **PLB-05**, one build: PLB-04 (S) the engine's `kind` (PLN-19); PLB-05 (M) the app's look, size, Fit,
  Expand and the hand check (PLN-20..26). One behaviour across layers, so together.

## Questions for the owner (P2-13)
1. **A Mac window you pop out** (PLN-28), movable to a second screen and full screen. *Recommended*: it gives the most room
   and needs no second screen today. Not chosen: a screen of its own on the rail, which hides the programmer and the
   palettes again (P2-03 decision 2), or a bigger Expand only (PLN-25 already takes the whole grid).
2. **The Plan stays in the Fixtures window too.** *Recommended*: a quick look without opening a window; Pop out is one
   click from there.
3. **Keys go to the command line** while the Plan window has focus (PLN-29). *Recommended*: select on the plan, type the
   level, as on a desk. Not chosen: a Plan window that ignores typing.
4. **It reopens where it was**, per Mac, not in the show (PLN-30). *Recommended*: the church Mac and the home Mac have
   different screens.
5. **One Plan window.** *Recommended*: several layouts come with user pages (IDEA-26).
6. **FIX-27 goes with it**: the Fixtures window's switch truncates in a narrow window (UI-88); the Pop out button lands in
   the same title row, so the fix belongs in the same build. *Recommended.*

## Builds (P2-13)
- **PLB-06** alone (M): the Plan window, its keys, where it reopens, the lock cover and the CPU case (PLN-28..31), the
  manual and the hand check (PLN-32), with **FIX-27** (S) in its own commit. App only; one behaviour, so one build.

## Owner decisions (P2-13, 2026-12-09: every recommendation accepted)
1. The Plan pops out as a Mac window that can go to any screen and full screen (PLN-28), not a screen on the rail.
2. The Plan stays in the Fixtures window too; Pop out is one click from there.
3. Keys typed in the Plan window go to the main command line (PLN-29).
4. The Plan window reopens where it was, per Mac, not in the show (PLN-30).
5. One Plan window; several layouts come with user pages (IDEA-26).
6. FIX-27 is built with PLB-06, in its own commit.

## Owner decisions (P2-03, 2026-12-06: every recommendation accepted)
1. One plan per show, on each fixture's place in metres; free layouts come with user pages (IDEA-26).
2. Plan is a third choice on the Fixtures window's switch, not a screen of its own.
3. Front at the bottom, origin at the front edge in the middle, x left to right as the audience sees it.
4. A box selects in the direction of the drag (PLN-12).
5. Grid snap, Line, Grid, Circle, Align, Distribute and arrow-key nudge are in this spec. *(Nudge dropped after the review
   of #374, owner 2026-12-06: the arrow keys are UI-86's and UI-27's.)*
6. A background image comes later, as its own task when asked.
7. Symbols are not to scale.
8. Schema 17 is accepted: *Kerk* is programmed for the service on 0.11.0; its rig is placed on a later build.

## Owner decisions (review of #374, 2026-12-06: every recommendation accepted)
1. No arrow-key nudge and no `patch.nudge`: the keys belong to UI-86 and UI-27 (FIX-12).
2. A drag snaps only the symbol held; the others move by the same amount (FIX-13).
3. A value out of range is a `warning`, as every engine refusal (FIX-14).
4. `circle` turns around the mean of the placed fixtures, takes z from the first, and has a worked example (FIX-15).
5. A computed place outside −500 … 500 m refuses the whole command (FIX-16).

## Owner decisions (P2-04, 2026-12-06: every recommendation accepted)
1. The plan gets big through Expand on the Fixtures window (PLN-25), not a tab on the Views screen.
2. The engine derives a fixture's kind from its profile (PLN-19); a way to set it by hand can follow.
3. Symbols are 0.4 m nominal, 22 to 72 pt on screen (PLN-20), tuned in the hand check if needed.
4. Trusses come later, with the background image.

## Owner decisions (review of #380, 2026-12-06: every recommendation accepted)
1. Marks stay on the symbol: below 28 pt the number is not drawn (since PLB-05's hand check: always drawn), the effect
   `~` sits on the rim, and a parked fixture is told by its dashed rim alone. The promise is no mark over a neighbour
   while the symbols themselves do not touch (PLN-23).
2. `bar` and `other` are tested on inline test profiles; the hand check patches an LED bar into its temporary show; the
   Demo rig does not change (PLN-19, PLN-26).

## Owner decisions (PLB-05's hand check, 2026-12-06)
1. The number is always drawn inside the symbol, its font scaling down to 8 pt, because below 28 pt Fit left every number
   off, in the window grid and in Expand alike (PLN-23 amended).
2. The title row's switch and buttons never shrink; the Grid menu shows only while Edit is on, so the Plan's row fits in a
   quarter of the window grid (PLN-16 amended).
