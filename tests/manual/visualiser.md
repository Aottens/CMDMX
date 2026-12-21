# CMDMXVIZ checklist (V1: VIS-10..14; V2: VIS-23..25; V3: VIS-26..36; V3b: VIS-37..43; V3c: VIS-48..52; V3d: VIS-53..58; V3e: VIS-59..62; V3h: VIS-80..85; V3f: VIS-63..66; V4: VIS-44..47; V3i: VIS-86..91) — template

VIS-14's hand run: the window, the bodies, the beams, the camera and the frame rate cannot be tested headless. Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message shows done/total
("Stap 3/16"). Art-Net and sACN go to 127.0.0.1 only, never to a lamp; the Demo rig never leaves the Mac.

Setup, with a temp shows folder so the real show stays untouched:
- `rm -rf /tmp/cmdmx-viz-run && mkdir -p /tmp/cmdmx-viz-run/Shows /tmp/cmdmx-viz-run/Profiles`; copy
  `~/Documents/CMDMX/Shows/Kerk.cmdmx.json` and the saved profiles in, and `Shows/state.json` `{"last_show":"Kerk"}`
  (the daemon reads `<show-dir>/state.json`; without it the copy opens on the Demo show); in the
  copy the Art-Net node's target set to 127.0.0.1 and the sACN and serial nodes disabled. *Kerk* has no heights yet
  (`STATE.md`, Owner to decide): the copy gives its placed fixtures a z (front truss and back truss) so beams have a
  length; say which in the run file.
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-viz-run/Shows --profiles-dir
  /tmp/cmdmx-viz-run/Profiles --ipc-port <port> --no-sacn --no-serial`; Claude listens to Art-Net on 127.0.0.1.
- App: a release bundle with its own bundle id, no daemon inside, started with `--ipc-port <port> -consoleMode NO
  -workspace 1`.
- CMDMXVIZ: `subprojects/visualiser/target/release/cmdmx-viz --ipc-port <port> --deck 10x5`, started by hand. To
  screenshot it in the background, wrap the binary in a run-only `.app` with a bundle id of its own and start that
  with `open -n … --args …`; remove it after.

## Connecting (VIS-03, BRD-26)
- [ ] Stap 1: CMDMXVIZ started before the daemon: a window titled CMDMXVIZ says "CMDMX is not running". The daemon
      started: within a second or two the rig appears.

## Bodies (VIS-05, 06, 10)
- [ ] Stap 2: every unparked fixture of *Kerk* has a body: the placed ones where the Plan shows them (left and right as
      the audience sees it, front at the front edge), the unplaced in a row on the floor behind the deck with their
      numbers. Each kind looks like its kind (mover, wash, bar, dimmer, other).

## Light (VIS-09, 11)
- [ ] Stap 3: a fader up on a playback with a coloured look: its fixtures' lenses glow and their cones and pools light
      in the colour the Plan shows; cones stop at the deck inside its outline and at the floor outside it; where
      cones overlap they add up.
- [ ] Stap 4: a fixture with cells, its cells set to different colours: each cell lights apart.
- [ ] Stap 5: a master (or the grand master) at 0: the cones, pools and lenses go dark; back up: they light again.

## Looking around (VIS-12)
- [ ] Stap 6: drag orbits, ⇧-drag and two fingers pan, scroll and pinch zoom; **F** returns to the front view (from the
      audience, the whole deck in view); a click on nothing changes nothing; the window goes full screen.

## A drop (VIS-03)
- [ ] Stap 7: the daemon quit: the last scene stays, dimmed, with "CMDMX is not running"; the daemon started again: it
      reconnects and shows the show as it is.

## Frame rate (VIS-13)
- [ ] Stap 8: **P** shows the frame rate. *Kerk* with every fixture lit (Locate or a full look), window 1440 × 900: at
      least 60 fps. Write the number down.
- [ ] Stap 9: the Demo rig (a copy of *Demo* in the temp folder, its fixtures placed in a grid at 4.5 m since *Demo* has
      no places, daemon with `--no-artnet --no-sacn --no-serial`) all lit: at least 60 fps. If either is below 60, say so plainly: the renderer choice goes back to the owner.

## V2: movement and optics (VIS-23..25)
Setup: a copy of *Demo* in the temp folder (never on the real rig), its fixtures placed in a 10-wide grid at 4.5 m with
`patch.place` (*Demo* has no places), its Art-Net node's target 127.0.0.1 and its sACN node unicast to 127.0.0.1, the
serial node off; nothing leaves the Mac. Daemon and CMDMXVIZ as above, CMDMXVIZ with `--deck 10x6`.
- [ ] Stap 10: the movers (*Demo/Wash*) at full in a circle effect on Pan and Tilt: yokes and heads turn, the beams
      follow the heads and their pools draw circles on the deck; no jumps beyond the DMX's own 25 frames a second
      (VIS-23; if it looks jerky, say so: smoothing is the owner's call).
- [ ] Stap 11: a Zoom fade from 0 to 100 % on the movers: the cones and pools widen over the profile's zoom range.
- [ ] Stap 12: Strobe on the movers at a slow and a fast setting: the beams flash, slow and fast; Strobe back to open:
      steady.
- [ ] Stap 13: a par placed with `patch.place` tilt 45 on the front edge at 4.5 m: its beam aims down and back onto
      the deck; roll and rot turn it as PLN-33 says.
- [ ] Stap 14: **P** with every mover in the circle effect and the rest of *Demo* lit: at least 60 fps (VIS-24); and
      *Kerk* all lit as in Stap 8. Write the numbers down.
- [ ] Stap 15: CMDMXVIZ quit and started on its own: `cmdmx-viz --show /tmp/…/Demo.cmdmx.json --artnet --deck 10x6`
      while CMDMX sends Art-Net to 127.0.0.1: the same picture as over IPC (circles, zoom, strobe). The daemon's
      Art-Net node disabled: after 5 s the top says "line 1: no data for 5 s" and the lamps keep their last state.
- [ ] Stap 16: the same with `--sacn` (Art-Net node off, sACN unicast to 127.0.0.1): the same picture; a place moved in
      CMDMX and written by its autosave: CMDMXVIZ moves the body without a restart.

## V3: the stage and the assistant (VIS-26..36)
Setup: a copy of *Kerk* in a temp shows folder (`--show-dir /tmp/…`), its Art-Net node's target 127.0.0.1, the sACN and
serial nodes off; nothing reaches a lamp. No `Kerk.mvr` in the copy. The daemon and the app as above; CMDMXVIZ opened
from **Window › CMDMXVIZ** (or by hand with `--ipc-port <port>`). Claude talks to the stage through `cmdmx-mcp
--ipc-port <port>` (AST-10), as an assistant. Before Stap 17, ask the owner for *Kerk*'s heights (floor to the bar of
the front and back truss, the stage height) and the room around it; record the answer in `STATE.md`. This part counts
its own steps: Stap 1/9 is Stap 17.
- [ ] Stap 17: CMDMXVIZ shows the plain deck. `scene_state` reads one Deck and the file `<copy>/Kerk.mvr`. With
      **Allow the assistant** off in CMDMX, a `scene.add` is refused: "The assistant may not change the stage: allow it
      in CMDMX", and nothing changes; `camera.view` and `scene_snapshot` still answer. Allowed: the next step works.
- [ ] Stap 18: Claude builds *Kerk*'s stage from the owner's description through `cmdmx-mcp`: room, deck, front and
      back truss, screen. Each part appears as it is added; a few seconds later `Kerk.mvr` lies beside the show.
- [ ] Stap 19: `scene_snapshot` from the front and the top: the picture matches the description (1280 × 720, the
      window's own view unchanged). The front fixtures placed on the front truss with `patch.place_each`: they hang
      on its bar.
- [ ] Stap 20: fixtures aimed at the screen and at the side walls, lit: their beams end on the screen and on the walls
      with their pools lying on them (VIS-29), not behind them.
- [ ] Stap 21: undo steps back through the build, part by part (`scene.undo`, then ⌘Z in the window), and ⇧⌘Z
      brings it back. A change followed at once by ⌘Q (within the 3 s before the save): CMDMXVIZ reopened, the change
      is there (FIX-54).
- [ ] Stap 22: another show opened in CMDMX and *Kerk* again: the stage comes back. The copy renamed in CMDMX:
      `Kerk.mvr` follows to the new name, the stage stays on screen, the next change saves under the new name (SHW-48).
- [ ] Stap 23: a glTF model (`.glb`) imported as a Mesh: it stands where it was put, upright, at its size, lit by the
      beams that reach it; it does not stop them (VIS-29).
- [ ] Stap 24: CMDMXVIZ quit and started on its own with `--show <copy> --artnet`: the same stage. A change from the
      assistant is refused with "…: press A in CMDMXVIZ"; **A** shows the banner "Assistant may change the stage" and
      the change goes through; **A** again hides it.
- [ ] Stap 25: **P** with *Kerk*'s stage and every fixture lit, window 1440 × 900: at least 60 fps (VIS-30). Write the
      number down.

## V3b: pre-vis by hand (VIS-37..43)
Setup: a copy of *Kerk* and its `Kerk.mvr` (the stage of Stap 18, or the owner's) in a temp shows folder
(`--show-dir /tmp/…`), its Art-Net node's target 127.0.0.1, the sACN and serial nodes off; nothing reaches a lamp. The
daemon and the app as above, the Plan window open beside CMDMXVIZ; CMDMXVIZ from **Window › CMDMXVIZ**. Claude drives
the window with the mouse and keys, CMDMX's lock and undo through the app or IPC. This part counts its own steps: Stap
1/9 is Stap 26.
- [ ] Stap 26: a click on a par selects it: an outline, and the panel at the side shows its number and name and x, y,
      z, rot, tilt and roll. ⌘-click a second par: the panel shows "2 fixtures", and "—" for a field they do not share.
      Esc clears; a click on a part shows its name, its numbers, x, y, z, the turns and its colour.
- [ ] Stap 27: a par dragged onto the front truss and let go near it: it hangs under the bar, and the Plan window
      shows it at its new place. ⌘Z in CMDMX takes it back, in CMDMXVIZ too.
- [ ] Stap 28: a height typed into the panel's z for the selected par, Return: the par moves up or down and the Plan
      follows. A value CMDMX refuses (z 900): the status line gives CMDMX's reason and the field shows the old value.
- [ ] Stap 29: four pars selected and dragged at once: they move together on the grid, and one ⌘Z in CMDMX takes all
      four back.
- [ ] Stap 30: **Deck** and **Truss** from the buttons: each lands at the middle of the view (the deck on the deck or
      the floor, the truss at 4 m), already selected. Each dragged, and the truss's length typed in the panel. Both
      selected and ⌫: gone in one step; ⌘Z in the window brings both back.
- [ ] Stap 31: **Import model…**: a file dialog; a `.glb` chosen: the model stands at the middle of the view, selected.
- [ ] Stap 32: CMDMX locked: a par dragged goes back, and the status line shows CMDMX's text. CMDMXVIZ quit and
      started on its own with `--show <copy> --artnet`: a par cannot be dragged and the status line says "Fixtures are
      placed in CMDMX"; a part still moves.
- [ ] Stap 33: **P** while dragging a part and a par, on the grid and with ⌘ (free): the frame rate holds (VIS-13, at
      least 60 fps on the bar). Write the numbers down.
- [ ] Stap 34: VZB-13's ceilings, looked at on screen: a ⌘ free drag of a par, a selected model (it has no outline),
      a par let go near a tilted truss, and a par ⌥-dragged and let go near a bar. Say for each whether it matters.

## V3c: handles (VIS-48..52)
Setup as V3b, on a copy of *Kerk* with its stage; the Plan window open beside CMDMXVIZ. Steps that need ⌘ or ⌥ held
with a press are the owner's (a modifier sent with a click does not reach the window). This part counts its own
steps: Stap 1/7 is Stap 35.
- [ ] Stap 35: a par selected: a handle at its middle, arrows red (x), green (y), blue (up) and rings blue (`rot`), red
      (`tilt`), green (`roll`), drawn over the truss; zoomed in and out it keeps its size on screen; the grip under
      the pointer lights up. Nothing selected, or CMDMXVIZ on its own with only a par selected: no handle.
- [ ] Stap 36: the par moved along x by its red arrow: it moves along x only, on the plan grid, the label reads
      "x +… m" as it goes, and the Plan follows on release. Then raised 0.35 m by the blue arrow, in 5 cm steps; the
      daemon holds the new z. Each is one undo step in CMDMX, and an arrow drag past a truss does not hang the par.
- [ ] Stap 37: the panel's turn step on 45° (the default): the par's red ring turned to tilt 45°, the label reads
      "tilt 45°" and the panel's tilt 45. Then the step on 22.5° and the ring turned to tilt 22.5.
- [ ] Stap 38: four pars on a truss selected (the owner, ⌘-click), the blue ring turned by 90°: each turns about its
      own place (none moves), `rot` +90 on all four, and one ⌘Z in CMDMX takes all four back.
- [ ] Stap 39: a truss selected, its blue ring turned by 45°: `rot` 45 in the panel, it turns about its own middle;
      ⌘Z in the window takes it back.
- [ ] Stap 40: **P** while turning a par and the truss: the frame rate holds (VIS-13, at least 60 fps on the bar).
      Write the numbers down.
- [ ] Stap 41: the owner, with ⌘ held: an arrow drag moves freely and a ring turns by whole degrees; an ⌥-drag
      moves up and down in 5 cm steps with the plan grid at 0.5 m.

## V3d: beam falloff (VIS-53..58)
Setup as V3c, on a copy of *Kerk* with its stage (`--show-dir /tmp/…`, Art-Net to 127.0.0.1 only, sACN and serial
off). This part counts its own steps: Stap 1/5 is Stap 42.
- [ ] Stap 42: a wash, a dimmer (fresnel) and a mover side by side at full, open white: the wash's cone and pool are
      soft and wide, the fresnel's softer still, the mover's a hard shaft with a crisp pool. A screenshot of the three.
- [ ] Stap 43: a zoom fade on a mover from narrow to wide: its pool widens and dims, and its edge stays hard.
- [ ] Stap 44: the cones seen from the side: brightest on their axis, they fade along their length and across, and
      do not stop at a hard rim. A screenshot.
- [ ] Stap 45: **P** with *Kerk* all lit, window 1440 × 900: at least 60 fps (VIS-13). Write the numbers down.
- [ ] Stap 46: the manual's *What it shows* says what the softness is.

## V3e: house light (VIS-59..62)
Setup as V3d, on a copy of *Kerk* with its stage (`--show-dir /tmp/…`, Art-Net to 127.0.0.1 only, sACN and serial
off), a few lamps lit. This part counts its own steps: Stap 1/4 is Stap 47.
- [ ] Stap 47: *Kerk* opens at "House 30 %": the stage is plainly visible and the pools of the lit lamps still show.
      A screenshot at 30 %.
- [ ] Stap 48: `]` up to 100 % and `[` down to 0 %, one step a press, stopping at each end; then the + button up to
      50 %. Screenshots at 100 % and 0 %.
- [ ] Stap 49: quit CMDMXVIZ and start it again: the level is 50 %.
- [ ] Stap 50: **P** with *Kerk* all lit at 30 %: the frame rate holds (VIS-13). The manual's *What it shows* says how
      to set the house light.

## V3h: the beam look (VIS-80..85)
CMDMXVIZ on its own (`--show <copy> --artnet --deck 10x5 --deck-height 0.6`, a release build in a run-only `.app`), on
a copy of a show with a deck and trusses (`--show-dir /tmp/…`, Art-Net to 127.0.0.1 only, sACN and serial off). The
copy hangs six movers on the back truss and washes or pars on both trusses, all on one line no other program sends on.
The looks come from a run-only script that sends ArtDmx to 127.0.0.1, or from a console. The window is 1440 × 900;
**P** shows the frame rate and the quality ("60 fps · Full"). Read it several times per scene: a capture of the window
can cost a frame, so a lone dip is noise, a level that stays low is not. This part counts its own steps: Stap 1/9 is
Stap 51.

Reference scenes, each at haze 0, 50 and 100 % (the − and + beside "Haze"), in *Full* and *Fast* (**B**), house 0 %:
- **Fan:** the six movers in a fan towards the audience, open white, then a saturated colour (deep blue); front view (**F**).
- **From below:** the same white fan, the camera low in front of the deck looking up into the beams.
- **Warm:** the washes and pars in a warm amber, movers off.
- **Effect:** one mover in a slow circle on pan and tilt, open white.

The bench rig: `scripts/viz-bench.py make /tmp/cmdmx-viz-bench`, then CMDMXVIZ with
`--show /tmp/cmdmx-viz-bench/Bench.cmdmx.json --artnet --deck 26x14` and `scripts/viz-bench.py send`: 200 movers on
lines 11–14, all lit, half of them moving.

- [ ] Stap 51: at haze 0 % no beam is drawn in any scene, only pools and lenses.
- [ ] Stap 52: *Fan* white at 50 and 100 %: each beam brightest at the lens, soft at its edge, fading along its length;
      no slices or bands. The deep blue stays blue in beam, pool and lens.
- [ ] Stap 53: *From below*: the beams are drawn when seen from inside or below; brighter looking towards the lenses.
- [ ] Stap 54: *Warm* at 50 %: the washes read as warm light in the haze, the room stays dark.
- [ ] Stap 55: *Effect* at 100 %: the beam follows the movement without flicker or stepping.
- [ ] Stap 56: *Full* and *Fast* look alike in every scene at every level; screenshots of each go in the run file.
- [ ] Stap 57: frame rates at haze 100 %: each scene in *Full* (aim 60 fps) and *Fast*, and the bench rig in *Fast*
      (holds 60). Write the numbers down.
- [ ] Stap 58: quit CMDMXVIZ and start it again: it opens at the haze and quality it was left at.
- [ ] Stap 59: the owner judges whether the beams are convincing; what is missing is written under *Open points*.

## V3f: the window (VIS-63..66)
CMDMXVIZ inside CMDMX (`--ipc-port <port>`, a release build in a run-only `.app`), on a copy of a show with movers,
washes, a fixture with cells, a truss and a few fixtures not placed in CMDMX (`--show-dir /tmp/…`, its Art-Net node to
127.0.0.1 on a line no other program sends on, sACN and serial off). The window is 1440 × 900. This part counts its own
steps: Stap 1/9 is Stap 60.
- [ ] Stap 60: the row of buttons at the top is gone; the sidebar runs down the left edge in groups (since V3i: the
      tools, then Add; Numbers; house light, haze and beam quality; Inspector at the bottom). The pointer over each
      entry lights it, and after half a second its tooltip gives its name and its key: "Numbers (N)",
      "House light ([ ])", "Haze ({ })", "Beam quality (B)". A screenshot with a tooltip.
- [ ] Stap 61: each part of **Add**'s list (Room, Deck, Box, Stairs, Screen, LED wall, Truss, Pipe), placed with Return,
      lands at the middle of the view, selected; ⌫ removes it. **Import model…** opens the file dialog; cancel adds
      nothing. (Since V3i; placing by pointer is Stap 88 on.)
- [ ] Stap 62: the sun: a click on its upper half 30 → 40 %, on its lower half back to 30 %; **]** and **[** the same.
      The cloud the same with **}** and **{**. The quality icon and **B** switch *Full* and *Fast*, the value under the
      icon follows. **Inspector** hides the inspector and shows it again, its icon lit while shown.
- [ ] Stap 63: nothing selected: the inspector shows the parts by kind, how many lamps are placed, the numbers of those
      not placed in CMDMX, the house light and "Light from CMDMX".
- [ ] Stap 64: the inspector for a mover with cells (*Fixture*, *Patch* with `u.aaa` and channels, *Place* with the
      pitch, *Optics*, *Live* with a swatch per cell, lit in three colours), a par, a lamp in the row (*Not placed in
      CMDMX*), a truss (*Part*, *Place*, *Look*) and a mixed selection ("3 fixtures, 1 part", "—" where they differ).
      Screenshots of the mover and the mix.
- [ ] Stap 65: a z typed for the par in the inspector, Return: the par moves and the daemon holds the value; a value
      CMDMX refuses (z 900): the reason in the status line, the field shows the old value. The truss's length typed:
      it grows.
- [ ] Stap 66: the row stands under **Not placed in CMDMX**, each label "number name". **N** and the Numbers icon:
      the number over every placed lamp, the icon lit; again: gone. A screenshot with Numbers on.
- [ ] Stap 67: quit CMDMXVIZ with Numbers on and open it again: Numbers is still on.
- [ ] Stap 68: **P** with every lamp lit: the frame rate holds (VIS-13). Write the numbers down.

## V3f: cells (VIS-72..75)
CMDMXVIZ inside CMDMX as for the window above, on the same copy: a moving wash (or mover) with three cells, and from
the library a bar with cells and a dimmer with four cells patched into the copy and placed, all on a line no other
program sends on. The window is 1440 × 900 and **in front** (a window in the background may be held at 30 fps by
macOS). This part counts its own steps: Stap 1/5 is Stap 69.
- [ ] Stap 69: the moving wash's three cells in red, green and blue: on its lens a disc in the middle and two rings
      around it, each in its own colour; one beam, its colour the three mixed by how much of the lens each takes
      (the outer ring most). Every cell white at full: the beam is the fixture at full. A screenshot.
- [ ] Stap 70: pan and tilt moved: the rings turn with the head and the one beam follows it.
- [ ] Stap 71: the bar: its cells in a line as before, each cell its own beam.
- [ ] Stap 72: the four-cell dimmer, a static fixture with cells: CMDMX makes it a bar (PLN-19), so its cells stand in
      a line, cell 1 on the left as the audience sees it, each lit cell its own narrow beam (VIS-72 as amended). A grid
      or a fixed wash's rings come only from a GDTF file's `Beam` geometries (VIS-74; `vis_74_…` checks the test file
      `tests/fixtures/gdtf/viz-cells`). A screenshot.
- [ ] Stap 73: **P** with every lamp lit, haze 50 %: the frame rate in *Full* and *Fast*, with the cells' fixtures lit
      and with them dark (VIS-13). Write the numbers down.

## V3f: split views (VIS-67..71)
CMDMXVIZ inside CMDMX as for the window above, on the same copy, every lamp of the rig placed and lit on a line no
other program sends on. The window is 1440 × 900 and **in front** (a window in the background may be held at 30 fps by
macOS). This part counts its own steps: Stap 1/8 is Stap 74.
- [ ] Stap 74: the sidebar's three layouts: two views give Perspective on the left (the camera as it was) and Front on
      the right; four give Top, Front, Left and Perspective; one gives the current view alone. A 1 px line between the
      views, the layout's icon lit. Screenshots of two and four views.
- [ ] Stap 75: each view's heading ("Front ▾"): a click lists the six types and a choice changes that view only; each
      orthographic type looks along its axis, shows the deck whole and a faint 1 m grid on its plane. A double-click on
      a heading makes it the only view; again, back to four.
- [ ] Stap 76: a click in a view makes it current, with a lit border. Perspective orbits, pans and zooms as before; in
      an orthographic view a drag on nothing pans, ⇧-drag and two fingers pan, the wheel and a pinch zoom toward the
      pointer, nothing orbits. **F** frames the deck in the view under the pointer only.
- [ ] Stap 77: a truss dragged in Front moves sideways and up, on the grid and the height step; a lamp dragged in Left
      moves in depth and height and CMDMX holds its place; both show in every view as they move. A handle's arrow drags
      in an orthographic view too.
- [ ] Stap 78: `scene.snapshot {"view": "current"}` with an orthographic view current: the picture is that view.
- [ ] Stap 79: quit CMDMXVIZ with four views (one of them retyped) and open it again: the same layout and types; each
      view framed afresh (a view's camera is not kept). A stage file without them opens in one Perspective view.
- [ ] Stap 80: **P**, haze 50 %, every lamp lit: one view and four views, *Full* and *Fast* (VIS-71: one view 60, four
      at least 30). Write the numbers down.
- [ ] Stap 81: the manual's *Split views* matches what the window does.

## V4: MVR in and out, GDTF bodies (VIS-44..47)
A new show in the temp shows folder, the daemon as above, CMDMXVIZ inside CMDMX. The test MVR is written by
`python3 tests/fixtures/mvr/make-viz-plot.py /tmp/<run>/plot.mvr` (`tests/fixtures/mvr/README.md`): its fixtures are on
universe 9, so the daemon's Art-Net node sends line 9 to 127.0.0.1 only. Import and export may be driven through the
app's **File** menu or the daemon's IPC (`patch.import_mvr`, `show.export_mvr`); say which. Start the daemon with
`--no-artnet` until every Art-Net node is set: a patch on a new universe adds a node that broadcasts. A second
CMDMXVIZ from the same bundle cannot be screenshot while the first runs: check it by `scene.snapshot` or stop the
first. This part counts its own steps: Stap 1/6 is Stap 82.
- [ ] Stap 82: the test MVR imported into the new show: Par 1..4 and Mover 1..2 patched as numbers 1..6 at 9.1, 9.7,
      9.13, 9.19, 9.31 and 9.41 and placed; the MVR became the show's stage file. CMDMXVIZ shows the deck, the two
      trusses and the tower as models where the file puts them, the pars under the front truss tilted toward the back,
      the movers under the back truss with their GDTF head; the top of the window says one object was skipped (the 3DS
      speaker). Screenshot.
- [ ] Stap 83: the pars lit: their beams leave the lenses tilted 30° toward the back. A mover lit at pan 90° and tilt
      90° (through the programmer): its yoke turns about its own vertical axis and its head about the yoke's, and the
      beam leaves the head. Screenshot.
- [ ] Stap 84: a truss moved in the window: a few seconds later the stage file holds the deck, trusses and tower as
      CMDMXVIZ's own parts (imported models), no fixtures, and the skipped speaker is gone from it; reopened (another
      show and back), the same stage, nothing skipped.
- [ ] Stap 85: the show exported to `/tmp/<run>/export.mvr`. A second CMDMXVIZ on its own, `--mvr
      /tmp/<run>/export.mvr --artnet --scene-port <free port>`, while CMDMX sends line 9 to 127.0.0.1: the same rig, its
      bodies, places and light as inside CMDMX, the stage with it. A truss dragged there leaves `export.mvr` unchanged.
      Screenshot.
- [ ] Stap 86: a show with a fixture from a QLC+ profile exported to MVR; that file imported into a new show: the
      fixture is patched with a profile from its generated GDTF (LIB-45), at its address and place.
- [ ] Stap 87: the manual's *GDTF bodies* and *On Art-Net or sACN* (`--mvr`) in the visualiser chapter, and *MVR in
      and out* in *Patching*, match what CMDMX and CMDMXVIZ do.

## V3i: tools and placing (VIS-86..91)
CMDMXVIZ inside CMDMX as for the window above, on a copy of *Kerk* (`--show-dir /tmp/…`, Art-Net off with
`--no-artnet` until every node in the copy is set, sACN and serial off). The window is 1440 × 900 and in front. Undo
(⌘Z) after each step that adds a part leaves the stage as it was. This part counts its own steps: Stap 1/12 is
Stap 88.
- [ ] Stap 88: the sidebar's first group holds Select, Orbit, Pan, Zoom and Frame, the second **Add**; no part's icon is
      left in the sidebar. Select is lit at start. Tooltips "Select (V)", "Orbit (O)", "Pan (H)", "Zoom (Z)",
      "Frame (F)", "Add (+)".
- [ ] Stap 89: each tool by its button and by its key: lit, the pointer an arrow (Select, Orbit, Zoom) or an open hand
      (Pan, closed while dragging); with Orbit a drag only orbits and a click selects nothing, with Pan it pans, with
      Zoom a drag up comes closer; the wheel and a pinch zoom in every tool. Orbit in Front pans. **F** and Frame frame
      the deck. Esc goes back to Select. A screenshot with the hint line.
- [ ] Stap 90: Space held while in Select: Pan lit, the hand; let go: Select again. Space never presses a sidebar
      button. **A**, **B**, **N** and **P** still do what they did.
- [ ] Stap 91: **+** and the Add button open the list beside the sidebar, each part with its icon and name, then
      **Import model…**; Esc and a click elsewhere close it. A screenshot of the list.
- [ ] Stap 92: a Deck from the list: its ghost follows the pointer, standing on the floor, the crosshair, the hint
      "Click to place a Deck · Shift-click to place more · Esc to stop · On the floor"; a click places it, selected,
      and Select is back. A Box then placed on that deck: the hint says "On Deck", the box stands on it. A screenshot
      of a ghost.
- [ ] Stap 93: a Truss: it hangs at 4 m with a line down to its mark; Shift-click twice places two trusses and keeps
      placing; Esc stops; ⌘Z twice takes them away one by one.
- [ ] Stap 94: the ghost snaps to the plan grid; with ⌘ held it follows the pointer freely.
- [ ] Stap 95: a part placed in Top and one in Front (it stands on the deck in its middle, or on the floor beside it).
- [ ] Stap 96: the pointer just under the horizon: the ghost is red and a click places nothing.
- [ ] Stap 97: Esc mid-placing and a right-click mid-placing: nothing placed, Select back. Return while placing: the
      part at the middle of the view.
- [ ] Stap 98: a part dragged from the list into a view and let go: placed there.
- [ ] Stap 99: **Import model…**: the file dialog, then a box-shaped ghost of the model standing on the surface,
      the middle of its base under the pointer; a click places it there (FIX-92). The
      manual's *Tools* and *Placing by hand* match what the window does.

## V3j: beams that stay beams (VIS-92..96)
CMDMXVIZ on its own on a copy of a show with washes, movers, a zooming fixture and a bar with cells
(`--show /tmp/<run>/….cmdmx.json --artnet --deck 10x5 --deck-height 0.6`), the light from a script that sends ArtDmx to
127.0.0.1 only. Every picture twice from one camera: with the build before V3j and with this one, the house light at
0 %. This part counts its own steps: Stap 1/8 is Stap 100.
- [ ] Stap 100: haze 50 %, warm washes alone: lens, beam and pool have one colour, the colour CMDMX's Plan shows; the
      washes are dimmer in the air than before. Screenshots before and after.
- [ ] Stap 101: the warm washes with white movers, then with deep blue movers: the movers stand out of the wash.
      Screenshots before and after.
- [ ] Stap 102: haze 100 %, white next to deep blue movers: the blue reads as a beam, white is about as bright as
      before; the same from below, looking up into the beams. Screenshots before and after.
- [ ] Stap 103: a bar with lit cells beside two movers (its beams together about one fixture's light); one fixture at
      four zooms, wide to narrow (narrower is brighter); red, magenta and blue next to white. Screenshots.
- [ ] Stap 104: even against uneven haze on the washes (a build with `UNEVEN` 0): soft patches, no grain, stains or
      pattern, and no jump while zooming. Screenshots.
- [ ] Stap 105: *Full* and *Fast* on one scene: the same light and colour, the haze even in *Fast*. Screenshots.
- [ ] Stap 106: **P**, the window in front, every lamp lit: one view and four views, before and after (one view 60 in
      *Full*, four at least 30). Write the numbers down.
- [ ] Stap 107: the owner judges the washes, the blue and the haze; the manual's *What it shows* matches.

## V3k: gobos (VIS-97..102)
CMDMXVIZ on its own, the light from a script that sends ArtDmx to 127.0.0.1 only (`--show /tmp/<run>/….cmdmx.json
--artnet --deck 10x5 --deck-height 0.6`): a fan of eight spots from the QLC+ set (it needs `scripts/fetch-qlcplus.sh`),
four spots with a profile typed from a channel list, so with stand-ins, and an MVR with a spot whose GDTF file holds
pictures (`--mvr`). The house light at 0 % for the pictures. This part counts its own steps: Stap 1/8 is Stap 110.
- [ ] Stap 110: the fan at haze 50 and 100 %, from the front, from below and in Top: shafts in the air, each ending on
      its own spot of the pool; the picture on the floor is the picture of the gobo, not mirrored. Screenshots.
- [ ] Stap 111: the spots with stand-ins, and the spot with GDTF pictures: each its own pattern; the inspector's *Gobo*
      row says the slot's name, "(stand-in)" only for the first. Screenshots.
- [ ] Stap 112: a gobo shaking, the wheel running both ways, a gobo turning slowly and fast, filmed: no jitter, no
      grain, beam and pool turn together.
- [ ] Stap 113: zoom from wide to narrow with a gobo in: the picture grows and shrinks with the beam and stays sharp.
- [ ] Stap 114: *Full* against *Fast* with gobos: the pool as sharp, the shafts a little coarser. Screenshots.
- [ ] Stap 115: no gobo, this build against the one before V3k: the same picture. Screenshots.
- [ ] Stap 116: **P**, the window in front, every spot's gobo in: one view (60 in *Full*), four views (at least 30), and
      the bench rig with gobos in *Fast*. Write the numbers down.
- [ ] Stap 117: the owner judges the shafts, the floor, the stand-ins and the movement; the manual's *What it shows*
      matches.

## V3l: beams cut by trusses (VIS-103..108)
CMDMXVIZ on its own, a show of the run only, Art-Net to 127.0.0.1 only, the house light at 0 % for the pictures. The
scenes: a fan of twelve movers behind a truss; 36 spots on three trusses; a pipe in a beam; a lamp aimed up through the truss it
hangs from; a beam along a truss; the bench rig (200 fixtures) with two trusses in its beams. This part counts its own
steps: Stap 1/9 is Stap 118.
- [ ] Stap 118: the fan at haze 50 and 100 %, from the front, from below and in Top: each chord, diagonal and the pipe
      a dark line through the beam, going on into its own shadow on the floor. Screenshots, beside the approved look
      (`docs/screenshots/visualiser-v3l-proposal.jpg`).
- [ ] Stap 119: a lamp aimed up through its own truss, and a beam along a truss: no beam that blinks out or turns hard.
- [ ] Stap 120: the same pictures with gobos in: shafts and shadows together, on the deck and on the floor in
      front of it.
- [ ] Stap 121: the fan sweeping slowly past the truss, filmed and compared frame by frame, in *Full* and *Fast*: no
      jump, no flicker, no grain.
- [ ] Stap 122: *Full* against *Fast*: the same floor, and lines in the air in both.
- [ ] Stap 123: no truss, this build against the one before V3l: the same picture.
- [ ] Stap 124: frame times off the screen, waiting for the GPU (a window's own rate says little on macOS): one view
      (60 in *Full*), four views (at least 30), gobos in, and the bench rig in *Fast*; many slanted lamps without
      trusses against the build before the pools changed (FIX-98). Write the numbers down.
- [ ] Stap 125: the time of picking the tubes with the bench rig: at most 2 ms a frame.
- [ ] Stap 126: the owner judges the shadows in the air and on the floor; the manual's *What it shows* matches.
- [ ] Stap 127 (FIX-123, VIS-13): a copy of the *Demo Festival* show, all at full (`101 Thro 606 @ @ Enter`), in a
      1440 × 900 window: **P** shows at least 60 fps on the cameras of `tests/manual/runs/2026-12-21-FIX-123.md`, 2 m
      up and 6 m before the stage the slowest; a bar's cells light one pool, the rainbow of cue 4 a blend per bar.

## After
- [ ] Screenshots for the PR; the daemon log has no panic; CMDMXVIZ's stderr has no panic; the run's processes stopped,
      the test bundle, its UserDefaults and the temp folder removed.
