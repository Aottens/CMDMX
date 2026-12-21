# The visualiser

CMDMXVIZ shows the rig in 3D while you program, at home or with the lamps still down: every patched fixture hangs
where the Plan puts it, and when you raise a fader its beam lights in its colour, with a pool of light where it lands.
Movers turn, zooms widen and strobes flash, because CMDMXVIZ reads the DMX each lamp gets and decodes it with the
fixture's profile. It changes nothing in the show.

![CMDMXVIZ: a festival stage with three trusses, magenta and light blue spots in haze, a rainbow over the pixel bars](images/visualiser-show-colour-run.jpg)

## Starting it

Choose **Window › CMDMXVIZ** in CMDMX. CMDMXVIZ comes with the app and opens on the show CMDMX has open; it watches
the same console, so it needs nothing set. A window titled CMDMXVIZ opens; drag it to a second screen or make it full
screen as any window. CMDMXVIZ is a program of its own, with its own name and icon (a blue card with a lens) in the Dock and the menu bar:

- Choosing the item again brings the open window to the front; it never opens a second one.
- ⌘Q in CMDMXVIZ quits only CMDMXVIZ. Quitting CMDMX quits CMDMXVIZ too.
- When the console is not running it says **CMDMX is not running** and keeps trying once a second. If CMDMX stops
  without quitting (a crash), the last picture stays, dimmed, until CMDMX is back; then **Window › CMDMXVIZ** finds the
  same window.
- The item works while the console is locked: CMDMXVIZ only looks.
- A CMDMX built from the source without CMDMXVIZ says **CMDMXVIZ is not in this build**.

From the source, or for the options and the network sources below, start it from Terminal:

```bash
cd subprojects/visualiser && cargo run --release -p cmdmx-viz
```

It finds the console on its own (port 7319). One started this way is left open when CMDMX quits.

## The window

A sidebar of icons runs down the window's left edge and the inspector down its right edge; the stage fills the space
between them. Hold the pointer over an icon for half a second and a tooltip gives its name and its key.

![CMDMXVIZ's window: the sidebar on the left, a mover with its properties in the inspector on the right](images/visualiser-window.png)

The sidebar, from the top:

| Icon | What it does | Key |
| --- | --- | --- |
| Select, an arrow | Click to select, drag the selection to move it, drag on nothing to orbit; on when the window opens | **V** |
| Orbit | A drag only orbits; in an orthographic view it pans | **O** |
| Pan, a hand | A drag only moves the view sideways | **H** |
| Zoom | A drag up comes closer, a drag down goes away | **Z** |
| Frame | Frames the deck in the current view | **F** |
| Add, a plus | Opens the list of parts to place ([Placing by hand](#placing-by-hand)) | **+** |
| Numbers | Shows each lamp's number over it too; lit while on | **N** |
| House light, a sun | Its level under it, "30 %": click the upper half of the icon for 10 % more, the lower half for less | **[** **]** |
| Haze, a cloud | The same, for the haze | **{** **}** |
| Beam quality | *Full* or *Fast* under it; a click switches | **B** |
| Inspector | Shows or hides the inspector; lit while shown | |

### Tools

One tool is on at a time, lit in orange; the pointer shows which. **Select** works as the window always did, so you can
leave it on: click to select, drag the selection to move it, drag on nothing to orbit, ⇧-drag or two fingers to pan,
the wheel or a pinch to zoom. **Orbit**, **Pan** and **Zoom** are for a mouse without a wheel, or for whoever looks
for them: a drag then only does that, and selects or moves nothing. The wheel, a pinch and two fingers keep working
whatever tool is on.

- **Space** held lends **Pan** for as long as you hold it; let go and the tool before is back.
- **Esc** goes back to **Select** from any tool.
- The pointer is an arrow with **Select**, an open hand with **Pan** that closes while you drag, and a crosshair while
  you place a part.

While a tool other than **Select** is on, a quiet line at the bottom of the current view says what a click or drag does
and how to stop, for example "Drag to orbit · Esc for Select", or "Click to place a Deck · Shift-click to place more ·
Esc to stop · On the floor". With **Select** the line is gone, so the stage stays clean.

The inspector shows what is selected, in sections. A value with a light field behind it can be typed: click it, type,
and press Return (*Placing by hand*). The rest only shows. A long list scrolls with the wheel or two fingers over the
inspector; a value too long for its line ends in "…", and "—" stands for what a lamp does not have (no cells, no pan).

- **Nothing selected:** the stage: how many parts of each kind, how many lamps are placed and which are not placed in
  CMDMX, the house light, and where the light comes from (CMDMX, Art-Net, sACN or a file).
- **One lamp:** its number and name, then *Fixture* (make, model, mode, kind, cells), *Patch* (the address as
  universe.address, `1.001`, and the channels), *Place* (x, y, z, rot, tilt, roll and, with cells, the cell pitch),
  *Optics* (beam and field angle, and whether they come from the GDTF file or the lamp's kind) and *Live* (intensity,
  the colour as a swatch with its hex value, pan, tilt, zoom, strobe and, with a gobo channel, the gobo, and a swatch
  per cell). A lamp in the row has *Not placed in CMDMX* in place of its place: give it one in the Plan.
- **One part:** its name, then *Part* (kind, name and sizes), *Place* and *Look* (its colour).
- **More than one:** "3 fixtures, 1 part" and the values they share; "—" where they differ.

Lamps not yet placed in CMDMX stand in a row behind the stage, under the caption **Not placed in CMDMX**, each with its
number and name ("120 Spot L"). **Numbers** shows the number over every placed lamp as well; it starts off and is
kept with the stage. Where two numbers would overlap, only the one of the lamp nearer the camera shows; zoom in to see the
others. A label shows only when all of it fits in its view, so with two or four views none runs over the
sidebar or into the next view.
In a small view a label of the row that has no room for its name shows its number alone, or nothing when even that does
not fit; zoom in and the names come back.

### Split views

The three layout icons in the sidebar split the stage into one, two or four views, as in 3ds Max. Two views are
Perspective on the left and Front on the right; four are Top, Front, Left and Perspective. A layout keeps the views
you had, with their cameras, and adds the rest; one view keeps the current view.

![Four views: Top, Front, Left and Perspective](images/visualiser-four-views.png)

- **A view's type:** each view names its type in its top-left corner, "Front ▾". Click it for the list of six:
  Perspective, Top, Front, Back, Left and Right. A choice changes that view only, and a type may show in more than one.
  Front looks from the audience, Left from the audience's left; an orthographic view (all but Perspective) shows the
  deck whole and a faint 1 m grid on its plane through the origin.
- **One view for a moment:** double-click a view's heading and it fills the space; double-click again for the layout.
- **The current view:** the view you clicked last has a lit border. The view under the pointer takes the mouse, the
  trackpad and the keys: **F** frames the deck in that view only. A snapshot of the current view
  (`scene.snapshot`) draws it.
- **Moving around:** Perspective orbits, pans and zooms as in [Looking around](#looking-around). An orthographic view
  never orbits: a drag on nothing, ⇧-drag or two fingers pan, and the wheel or a pinch zooms toward the pointer.
- **Placing:** select, drag, hang and use the handles in any view; every view shows the move. A drag in Front or Back
  moves sideways and up, in Left or Right in depth and up, in Top over the plan, on the grid and the height step.

The layout and each view's type are kept with the stage; a view's camera is not, so each view opens framed.

Four views draw four pictures, so they cost more: with a whole rig lit they hold at least 30 frames per second at
*Full*, and *Fast* (**B**) keeps them near 60.

## The stage

Around the rig stands the show's stage: a room, decks, set pieces, stairs, projection screens, LED walls, trusses,
pipes and imported 3D models. It is kept in a file next to the show, `<show name>.mvr` in the shows folder, so
a show *Concert* has its stage in `Concert.mvr` beside `Concert.cmdmx.json`. MVR is the exchange format of lighting
visualisers, so another visualiser can open the stage too.

- CMDMXVIZ opens the stage of the show CMDMX has open, and the other show's stage when you open another show.
- When you rename a show in CMDMX, CMDMXVIZ keeps the stage on screen and saves it under the new name.
- The stage file follows its show in CMDMX: **Rename** renames it, **Save As** and **Save Copy** copy it to the new
  name, and **Delete** moves it to the Trash with the show. If the stage file cannot be moved or copied, a message
  says so and the show itself is still renamed, saved or deleted.
- A change to the stage is saved a few seconds later.
- A show without a stage file shows a plain deck, set by the options below; the first change to the stage writes the
  file.
- A stage file that cannot be read is never written over. CMDMXVIZ then shows the plain deck, says so at the top of
  the window, and before it saves a new stage it renames the old file to `<show name> (unreadable).mvr`.
- A stage file from another program (Vectorworks, Capture, grandMA and others write MVR), or the MVR that **Import
  MVR…** made the show's stage: its trusses, supports, screens, projectors and other objects show as imported models,
  with their names, where the file puts them. An object with only a 3DS model, or whose model is missing from the
  file, is left out, and the top of the window says how many. The file's fixtures are not drawn from it: the patch
  is CMDMX's. When CMDMXVIZ saves the stage, the objects stay in it as imported models.

How the stage is drawn: a truss with its four chords and diagonals, a screen matte white, an LED wall black, a room's
walls only from the inside (so from outside you look in), the rest in greys or the part's own colour. The floor lies
under the lowest room or deck. You build the stage by hand (*Placing by hand* below), or the assistant builds it
(*Building the stage*).

| Option | What it sets | Default |
| --- | --- | --- |
| `--deck <width>x<depth>` | The plain deck without a stage file, in metres, its front edge where the Plan's front edge is, centred left to right. 1 to 100 each. | `8x6` |
| `--deck-height <m>` | How far the room floor lies below that deck. 0 to 5. | `0.6` |
| `--ipc-port <n>` | The console's port, when it runs on another than 7319. | `7319` |
| `--qlcplus-dir <dir>` | The `fixtures` folder of a QLC+ set, with its `gobos` folder beside it: where the gobo pictures come from. | the one in CMDMX.app |

For a 10 × 5 m deck without a stage file: `cargo run --release -p cmdmx-viz -- --deck 10x5`.

## Building the stage

The assistant builds the stage for you, by its sizes in metres, while it programs the show
([Programming with an assistant](assistant.md)). Describe the room as you would to a stage builder: how wide and deep
the stage is, how high the deck stands, where the trusses hang and how high, where the screen is. The assistant
adds the parts, looks at a picture of the result and corrects what does not match your description. Measures go
from the stage's front edge: x to the right as the audience sees it, y from the front edge to the back, z up from
the deck top.

Example requests, in Dutch or in English:

- "Bouw een podium van 10 meter breed, 5 meter diep, 60 cm hoog, in een zaal van 20 bij 25 meter en 8 meter
  hoog."
- "Hang een truss van 10 meter boven de voorrand op 4,5 meter, en een tweede achterin op 5 meter."
- "Zet een projectiescherm van 4 bij 2,25 meter achter op het podium, onderkant op 1 meter."
- "Hang de frontlampen gelijk verdeeld op de voortruss."
- "Make the back truss 30 cm higher and paint it black."
- "Import the drum riser model riser.glb from my Documents folder and stand it at the back of the deck."
- "Show me the stage from the top."

The parts it can build:

| Part | Its numbers |
| --- | --- |
| Room | width, depth, height: a floor, a back wall and two side walls, open to the audience |
| Deck | width, depth, height: a stage deck |
| Box | width, depth, height: a set piece |
| Stairs | width, depth, height, steps |
| Screen | width, height: a projection screen, upright and facing the audience |
| LED wall | width, height |
| Truss | length, size (0.29 m unless said): a square box truss |
| Pipe | length, diameter (0.048 m unless said) |
| Model | an imported glTF model (`.glb` or `.gltf`) and its scale |

Each part also has a place, a turn (rotation, tilt and roll, as the Plan turns fixtures), a name and, if you like, a
colour.

- **Allowing it.** Inside CMDMX the same switch as for the show allows it: with **Allow the assistant to change the
  show** off, a change to the stage is refused with "The assistant may not change the stage: allow it in CMDMX".
  Started on its own, press **A** in the CMDMXVIZ window to allow it, and **A** again to stop it. Either way, while
  it is allowed a banner in the window says **Assistant may change the stage**. Looking at the stage and taking a picture are always allowed.
- **Undo.** Every change is one step: ⌘Z in the window undoes it, ⇧⌘Z does it again, for the last 100 steps. The
  assistant can undo too ("undo the last two changes"). Opening another show's stage starts afresh.
- **The camera.** The assistant can turn the window's camera to the front, the top, the side or back home, and takes
  its pictures at 1280 × 720 without moving your view.
- **The connection.** The assistant reaches CMDMXVIZ on port 7321 of this Mac only; a browser cannot. If another
  program holds that port, CMDMXVIZ works without it and the top of the window says so; start it with
  `--scene-port <n>` and give the assistant the same port.

## Placing by hand

You can also hang the lamps and build the stage in the CMDMXVIZ window itself, by mouse and by typed numbers. The
lamps' places stay CMDMX's: a lamp you move in 3D moves in the Plan too, and the other way round.

- **Select** a lamp or a part with a click: it gets an outline and the inspector on the right shows it. ⌘-click adds or
  removes one; a click on nothing or Esc clears.
- **Move** the selection by dragging it: it snaps to the show's plan grid. ⌥-drag moves it up and down in 5 cm steps,
  and holding ⌘ while you drag moves it freely. A lamp let go within 30 cm of a truss or pipe hangs under it; hold ⌃ as you let go to
  place it freely instead.
- **Type numbers** in the inspector. For a lamp: x, y, z (its height), rot, tilt, roll and, with cells, the pitch. For a part: its name, its sizes,
  x, y, z, the turns and a colour (`#rrggbb`, empty for its own). Click a field, type, and press Return; Esc leaves it
  as it was. With more than one item selected, a field they do not share shows "—", and a typed value goes to every
  selected item. A value that is refused leaves the field as it was, and the top of the window says why.
- **Add a part** with **Add** (the plus in the sidebar, or **+**): a list opens beside the sidebar with each part's
  icon and name. Pick one and a see-through ghost of it follows the pointer, standing on what is under the pointer:
  the top of a deck, a box or stairs, else the floor. A truss or pipe hangs at 4 m, with a thin line down to a mark on
  the floor or deck below it. The ghost snaps to the plan grid as a move does; hold ⌘ to place it freely. The line at
  the bottom of the view says what it stands on.
  - **Click** to place it: it is added as one step, selected, and the tool goes back to **Select**, so you can drag it
    or type its sizes straight away.
  - **Shift-click** places it and keeps placing, for a row of trusses or decks.
  - **Esc**, a right-click or another tool stops placing with nothing added.
  - **Return** places it in the middle of the view, for the keyboard.
  - **Drag** a part from the list into a view to place it there in one move.
  - Where a part cannot go, more than 500 m away (aiming just under the horizon, say), the ghost turns red and a
    click places nothing.
  - In a Top view the ghost stands on what you point at from above. In Front, Back, Left or Right the pointer gives
    the two directions you see; the part stands on the first deck, box or stairs behind the pointer, in its middle,
    else on the deck's middle or the floor beside it.

  The sizes it starts with:

  | Part | Size |
  | --- | --- |
  | Room | 20 × 15 × 6 m |
  | Deck | 2 × 2 × 0.6 m |
  | Box | 1 × 1 × 1 m |
  | Stairs | 1 × 1 × 0.6 m, 4 steps |
  | Screen | 4 × 2.25 m |
  | LED wall | 3 × 2 m |
  | Truss | 3 m |
  | Pipe | 3 m |

- **Import model…**, at the bottom of **Add**'s list, opens a file dialog for a glTF model (`.glb` or `.gltf`); then
  you place it as any part, its ghost a box of its size. Finder shows the dialog, so you can type in it at once (⇧⌘G for a path); Finder is hidden again afterwards. The
  first time, macOS may ask whether CMDMX may control Finder: allow it.
- **⌫** removes the selected parts in one step. Lamps are never added or removed here: patch them in CMDMX.
- **Undo.** ⌘Z in CMDMXVIZ undoes the stage. A lamp's move is a change to the show: undo it in CMDMX, where each drag
  or typed value is one step.
- **Where it works.** Parts can always be changed in the window, whatever the assistant is allowed. Lamps move only
  while CMDMXVIZ runs inside CMDMX: while CMDMX is locked a move is refused and the top of the window says so, and
  started on its own it says **Fixtures are placed in CMDMX**.

### Handles

While something that can move is selected, a handle stands in the middle of the selection, as in Fusion 360 or a
slicer. It is drawn on top of everything and keeps its size as you zoom. The part of it under the pointer lights up,
and a press on it wins over the lamp or part behind it.

- **Arrows** move the selection along one axis only: red along x (left to right), green along y (front to back), blue
  up and down. Left and right and front to back snap to the plan grid; up and down snaps to 5 cm. Hold ⌘ to move
  freely. The distance shows next to the pointer while you drag, for example **x +1.50 m**. An arrow never hangs a
  lamp on a bar: that is the plain drag's job.
- **Rings** turn the selection: the blue ring turns its rotation (`rot`), the red one its tilt and the green one its
  roll, one value each, the same values the inspector shows. Each lamp or part turns about its own place; four pars on a
  truss turned by 90° all aim the other way and stay where they hang. With several selected, the rings follow the
  first one you selected.
- **The turn step.** A ring snaps by the step chosen in the inspector: 15°, 22.5°, 45° or 90°, 45° when the window opens.
  One item turned lands on a round value (from 10°, a 45° step gives 45°, then 90°); several turn by whole steps and
  keep their differences. Hold ⌘ to turn freely, by whole degrees. The new value shows next to the pointer, for
  example **tilt 45°**.
- **Height.** Up and down moves in 5 cm steps, by the blue arrow or by ⌥-drag, whatever the plan grid is.

A move or turn is sent when you let go, as one step: ⌘Z in CMDMX undoes the lamps, ⌘Z in CMDMXVIZ the parts.

## On Art-Net or sACN, without CMDMX running

CMDMXVIZ can also show what another console sends, or what CMDMX sends on the network, without talking to CMDMX. It
then needs a CMDMX show file, or an MVR file, for the patch, the places and the profiles:

```bash
cargo run --release -p cmdmx-viz -- --show ~/Documents/CMDMX/Shows/Concert.cmdmx.json --artnet --sacn --deck 10x5
cargo run --release -p cmdmx-viz -- --mvr ~/Desktop/Concert.mvr --artnet
```

| Option | What it does |
| --- | --- |
| `--show <file>` | The show file to take the fixtures from. It is only read, and read again when it changes on disk, so a save in CMDMX shows at once. |
| `--artnet` | Listens for Art-Net on port 6454. Art-Net universe (port-address) 0 is line 1, 1 is line 2, as CMDMX sends them. |
| `--sacn` | Listens for sACN on port 5568 and joins the multicast group of every line the show patches. sACN universe 1 is line 1. When two consoles send the same universe, the higher priority wins. |
| `--mvr <file>` | An MVR file to take the fixtures, their places and their GDTF files from, and its stage. It is only read, and read again when it changes on disk. Instead of `--show`, not with it. |
| `--stage <file.mvr>` | The stage file to use with `--show`. Without it, the stage is the show file's name with `.mvr`: `Concert.mvr` for `Concert.cmdmx.json`. |

With `--mvr`, each fixture is patched at its address on its line (universe 1 is line 1) and placed where the file
puts it; the fixture id is its number. A fixture that overlaps one before it, has no address or has a mode its GDTF
file lacks is left out, and the top of the window says so. The stage is the file's own (*The stage* above). The MVR
belongs to the program that wrote it, so CMDMXVIZ never writes it: a change to the stage in the window lasts until
the file changes or the window closes.

`--artnet` and `--sacn` may go together; the newest frame of a line wins. Without `--show` or `--mvr` they are
refused. Both
share their port with CMDMX, so they work on the same Mac while CMDMX sends: point its Art-Net output at 127.0.0.1,
or leave it on broadcast. Frames sent to 127.0.0.1 reach one CMDMXVIZ only: for two on one Mac, use broadcast or sACN
multicast. When a line stops sending, its lamps keep their last state and the top of the window says
so, for example **line 2: no data for 5 s**.

## What it shows

- **A body per fixture**, at its place in the Plan and its height (the place's z), turned as the Plan turns it: a mover
  as base, yoke and head, a wash as a can, a bar as long as its cells, a dimmer as a fresnel, anything else as a box.
  A parked fixture has none. Fixtures not yet placed stand in a row on the floor behind the stage, under **Not placed in CMDMX**, with their numbers and names; when the stage has
  a room, the row stands 1 m in front of its back wall, inside the room.
- **Light**: a lit lens glows in the fixture's colour, brighter with its level. At full it shines brighter than white
  and blooms over its surroundings, as a camera sees a lamp; at a low level it only glows. It blooms most when it
  faces you and least seen from the side, and not at all when something stands in front of it. A lit fixture draws a beam that leaves the lens as wide as
  the lens and widens from there. It ends on the first part of the stage it meets (a wall, a screen, a deck), but goes
  on past a truss or a pipe (see *Trusses in a beam*), or on the floor, with a pool lying on that surface; a beam that lands at an angle makes a long pool, brightest near
  the lamp. Overlapping beams add up. An imported model does not stop light
  yet. Lens, beam and pool have one colour, the one the fixture has in CMDMX's Plan; a fixture that mixes by hue and
  saturation shows that colour too, and one without colour shows warm white. Master, grand master and blackout darken it as they darken the output. The light is what the lamp gets,
  so output curves, inverts and limits on a fixture show too. The dimmer and the shutter are found by name, however the
  profile spells them: "Master Dimmer", "Intensity", "Dimmer/Strobe" or "Shutter, strobe" work as "Dimmer" and "Strobe" do.
  On a lamp without a dimmer, a shutter channel with a dimming range dims it. A lamp that dims and strobes on one channel strobes
  at full light, as the real one does.
  A cell's own level and shutter may name the part they are of, as in "Group A Value", "Block 1 Dimmer" or
  "Derby 2 Strobe", so that cell flashes and closes on its own. A strobe of one colour of a cell ("Strobe Rate for Red")
  is not the cell's shutter.
- **Cells**: a fixture with cells shows them on its lens as it is built, and its body keeps its kind's size (only a
  bar grows with its cells). A bar has its cells in a line, and each cell throws its own beam; together they throw one
  pool, from the bar's middle and as long as the row of cells, in their light mixed, so cells in different colours
  make one pool of their blend. A mover or a wash has
  them in rings: cell 1 a disc in the middle, each next cell a ring around it, each glowing in its own light; the
  rings shine through one lens, so they throw one beam, its colour the rings' light mixed by how much of the lens each
  takes. Every cell at full is the fixture at full. A dimmer or anything else has its cells in a grid on its lens,
  cell 1 at the top left as the audience sees it, row by row, and each cell throws its own beam, as wide as the cell.
  A fixture drawn from a GDTF file with as many beams as it has cells shows each cell on its own beam, with that
  beam's size and angles; otherwise its cells lie on the file's first beam, laid out by kind.
- **Movement**: a mover's yoke turns with pan and its head with tilt, and its beam goes where the head points. With pan
  and tilt at half their range the head points along its rest beam: straight down for a hung fixture.
- **GDTF bodies**: a fixture whose profile was imported from a GDTF file is drawn from that file: its own parts and
  models, pan and tilt about its own axes, and its beam from its own lens with the file's beam and field angles.
  Inside CMDMX the file is the one the library kept for that profile (a profile changed since, or one made by hand,
  keeps the body by kind); on its own with `--mvr`, the GDTF files in the MVR. A part with a glTF model is drawn as
  that model; a part with only a 3DS model, or a plain shape, as a box of the size the file gives it. A file it
  cannot read leaves the body by kind and a line in the status line.
- **Hanging**: a fixture hangs from its place, its body below it, as its place's rotation, tilt and roll say, so a
  par hung on a truss hangs under it and one tilted 45° on the front truss aims at the stage. A fixture placed at
  height 0 hangs inside the deck until it gets a height; tilt 180 stands it on the floor.
- **Soft and hard beams**: a beam is brightest on its axis and fades to its edge, along its length too, as it
  spreads. How soft it is depends on the fixture's kind: a mover is a hard spot with a crisp pool, a wash and a bar
  are soft, a dimmer (a fresnel) is softest, anything else is a par in between. At its beam angle the light is half
  as bright as on the axis; it is gone a little beyond its field angle, the softness times the beam angle. A zoom
  changes the size of the beam, not its edge. Every fixture at full gives the same amount of light, so a wider beam
  spreads it thinner: its pool gets dimmer and so does the beam in the haze. A wash is a soft glow behind a mover's
  beam, and zooming in makes a beam brighter. Saturated colours, a deep blue most, are drawn a little brighter than a
  light meter would read them, since that is how the eye sees them.
- **Gobos**: a gobo cuts the beam into shafts in the haze and lies as a picture in the pool, each shaft ending on its
  own spot. Zoom makes the picture larger or smaller, and it turns with the head. A gobo channel is one with "Gobo" in
  its name; CMDMXVIZ reads its slots by their names: "Gobo 3" is that gobo, "Gobo 3 shake" the same one shaking, "Rotate CCW" or "Reverse rotation" the
  wheel running backwards with its gobos coming by one after the other, "Open", "None" or "Empty" no gobo. A *Gobo Index* or *Gobo Rotation* channel turns the
  gobo that is in. A profile holds no speeds, so a turn runs from 5 to 180° a second and a shake from 1 to 5 times a
  second. A gobo takes light away, so its beam is dimmer than an open one.

  ![Spots with a turning gobo: shafts in the haze, dots of light on the stage](images/visualiser-show-gobos.jpg)

  - **Which gobos have their own picture**: those of a fixture with a GDTF file that holds pictures of its wheels, and
    of a fixture from CMDMX's library whose QLC+ file names them (about six in ten of the library's fixtures with gobos).
  - **Stand-ins**: any other gobo, such as one of a profile typed from a channel list, gets one of twelve patterns by
    its number: dots, large dots, ring, bars, triangle, star, cross, rays, spiral, leaves, squares and tunnel, and
    after twelve they start again. The beam is cut as a gobo would cut it, but not by the lamp's own pattern. The
    inspector's *Gobo* row names the slot and says "(stand-in)" when the picture is one of these, or "no slots" when the
    profile has a gobo channel without slots: then no gobo is drawn.
- **Trusses in a beam**: a beam goes on past a truss or a pipe, and each tube in it, chords, diagonals and the pipe
  itself, throws its shadow: a dark line through the beam in the haze and on the floor, the decks and the parts the
  light lands on. A tube close to the lens takes a little light from the whole beam; one far from the lens draws a
  sharp line. The shadows move with the lamp, the truss and the zoom, and a lamp hung under its truss and aimed down
  is not touched by it. In the air a beam shows its four strongest tubes;
  on the floor and the parts it shows all of them, up to 64. A truss or support from an MVR is an imported model and
  cuts nothing yet, and a deck, a wall or a set piece ends a beam without a shadow of its edge.
- **Zoom and strobe**: the beam widens and narrows with Zoom over the profile's zoom range; a strobe flashes, from
  1 to 20 flashes a second over its range; a closed shutter is dark. A profile that calls its strobe channel Shutter
  (the Phantom 25, the beamZ Fuze) flashes the same. What a range does is read from its name: "No strobe"
  and "Strobe off" are steady light. A GDTF file that only numbers its strobe ranges
  ("001" to "100") flashes over them too, as the file itself says what they do. Values show as they arrive, without
  smoothing.
- **House light**: the stage is lit by a house light as well as the lamps, so it can be seen while placing. The sun in
  the sidebar shows its level, "30 %": a click on its upper half or lower half moves it in steps of 10 %, from 0 % (only
  the lamps light the stage) to 100 %; so do the keys **[** and **]** when no number is being typed. It changes
  nothing but the house light, is no step for ⌘Z, and works when CMDMX is locked too. The level is kept with the stage,
  so a show opens as it was left; a new stage starts at 30 %.
- **Haze**: how much haze hangs in the room. The cloud under the sun shows its level, "50 %", and a click on its
  upper or lower half moves it in steps of 10 %; so do **{** and **}** (⇧[ and ⇧]) when no number is being typed. A beam is the light the haze
  scatters towards you: brightest near the lens and on its axis, soft at its edge, fading along its length, and
  brighter when you look towards the lens than from the side. Overlapping beams add up. At 0 % the room is clean: no
  beams, only the pools and the lit lenses. 50 % is the usual look; at 100 % the beams are at their brightest and the
  air itself glows faintly, so the far side of the room fades a little. The haze takes the house light's colour, so
  with the house light at 0 % the room stays dark. Like the house light it changes nothing in the show, is no step for
  ⌘Z, works when CMDMX is locked, and is kept with the stage; a new stage starts at 50 %. In *Full* the haze is not
  quite even: soft patches of about 1.5 m, a little thicker or thinner, hang in the room and drift slowly through the
  near and large beams.
- **Beam quality**: *Full* or *Fast*, shown with the frame rate (**P**, "60 fps · Full"). **B** or the sidebar's icon under the
  cloud switches between them when no number is being typed. *Full* takes a few samples through each near or large beam; *Fast* works out every
  beam in one go, for a slower Mac or a large rig. A gobo's shafts are a little less fine in *Fast*; its picture in the pool is
  as sharp in both. They look nearly alike; only *Full* has uneven haze, and lenses, bloom and colour are the same in
  both. The quality is kept with the stage, like the haze; a new stage starts at *Full*. When many beams fill the picture at
  once, as when you look into a row of blinders, they are drawn together a little more coarsely in both, so the frame rate holds.

## Looking around

| Do | To |
| --- | --- |
| **V**, **O**, **H**, **Z** | Pick Select, Orbit, Pan or Zoom ([Tools](#tools)); Esc goes back to Select |
| Space, held | Pan for as long as it is held |
| **+** | Open or close **Add**'s list |
| Drag on nothing, or on something not selected | Orbit around the stage (with Select or Orbit) |
| Click a lamp or a part | Select it (an outline); ⌘-click adds or removes one; a click on nothing or Esc clears |
| Drag the selection | Move it on the plan grid (0.1 m on its own); ⌥-drag up and down, ⌘ while dragging moves freely |
| Let go of a lamp near a truss or pipe | It hangs under it; hold ⌃ to place it freely |
| ⌫ | Remove the selected parts |
| Click, Shift-click, Return | While placing: place the part; place it and keep placing; place it in the middle of the view |
| ⇧-drag, or two fingers on the trackpad | Move the view sideways |
| Scroll wheel, or pinch | Zoom in and out |
| **F** | Back to the front view: from the audience, at eye height, 12 m from the stage; in a Top, Front, Back, Left or Right view, the deck framed |
| **P** | Show or hide the frame rate and the beam quality in the corner |
| **[** and **]** | House light down and up, 10 % a press |
| **{** and **}** | Haze down and up, 10 % a press |
| **B** | Beam quality: *Full* or *Fast* |
| **N** | Numbers over every lamp, or only over the row |
| ⌘Z, ⇧⌘Z | Undo and redo a change to the stage |
| **A** | Started on its own: allow the assistant to change the stage, or stop it |

## Not yet

CMDMXVIZ shows where the lamps hang and point, their colour, level, zoom and strobe. Not yet:

- **Focus, prisms, iris and frost.** A gobo is always sharp and a pool without one always has a soft edge, whatever the
  lamp is set to.
- **Two gobos at once.** Of a lamp with two gobo wheels in, the turning wheel's gobo is drawn, else the first one's.
  Animation wheels are not drawn.
- **Each type's own pan and tilt without a GDTF file.** A fixture with no GDTF file turns the same way round as every
  other; a lamp that pans the other way shows mirrored.
- **A fixture without a dimmer.** A lamp whose profile has no colour and no channel that is a dimmer by its name, such as
  a laser, stays dark. A lamp with only a shutter has a Dimmer that opens it; in a show from before that, click **Update from
  library** first.
- **3DS models.** A stage object with only a 3DS model is left out, and a GDTF part with one is a box.
- **Groups in an MVR moved as a whole.** An object or fixture inside a group that the file moves or turns stands
  where it would without the group's move.
- **Shadows.** A part stops a beam, but casts no shadow on what lies behind it.
- **A fixture's real output.** Every fixture at full gives the same light, whatever its lamp; only its angle differs.
- **Selecting** a fixture in 3D, and screens and media.
