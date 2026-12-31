# Programming

Programming is building a look: you select fixtures, change their values, and record the result
as a palette, a group or a playback. Everything you change goes into the *programmer* first (see
[Concepts](concepts.md#the-programmer)).

The **Fixtures + Groups** workspace (F2) is a good place to start: it shows the Fixtures window,
the Groups window, the colour palettes and the Programmer window.

![Four washes selected in order, with Pan fanned out over them](images/programmer-fan.png)

*Four washes selected in order (the small numbers on the buttons), Fan on with the Line curve, and
the Programmer window showing their Pan values spread out.*

## Selecting fixtures

### Tapping

Tap a fixture button to select it; it turns blue. Tap it again to deselect it. The order in which
you tap counts: each selected button shows its place in the selection, and stepping, patterns and
Fan follow that order.

When a group, the command line or a control surface changes the selection, the Fixtures window jumps
to the page of the first selected fixture and scrolls it into view. A page tab with a blue dot holds
a selected fixture, and the title says, for example, "6 selected · 4 on page 2" when some of them
are on other pages. Tapping in the Fixtures window itself never moves the page.

A fixture with a name shows its model on a second, smaller line under the name. The Find field in the
Fixtures title row matches the number (from its start), the name and the model as you type: buttons
that do not match dim and the window goes to the page of the first match. Return selects the matches
in number order, skipping any that are already selected, then empties the field and gives the keys back to the
command line; Esc empties the field without selecting.

Each fixture button has its own place: a page and a slot, as in the patch, so a gap between buttons
stays an empty button. To move a button, press **Move**, tap the fixture, then tap an empty button or
another fixture's button; the two swap places. While a fixture is taken, every slot of the page shows,
and one empty page more, so a button can go to a new page. Tap the taken fixture again to let it go.
With **Menu latch** on, Move stays armed for the next button. Moving a button changes nothing on stage
and **Undo** takes it back. Copy, Delete and Set Legend on a fixture button point you to the
[Patch screen](patching.md).

The stripe along the bottom of a fixture button shows what that fixture sends out right now: its
colour at its intensity, with masters, the Grand Master, DBO and running effects already in. A
fixture at 0 shows a dark stripe with a grey outline, so a chase runs across the buttons and a
master at 0 turns its fixtures' stripes dark. An unfolded cell's button shows that cell. The
stripe follows the engine about twenty times a second; it is what leaves the console, not a preview.

Tap a group to add its fixtures in the group's own order. Fixtures that are already selected keep
their place. Tapping a group whose fixtures are all selected deselects them. A group button lights when all its
fixtures are selected; [parked](patching.md#parking-a-fixture-that-does-not-hang) ones do not count, and a group with only parked fixtures never lights.

Once you have changed a value, the next tap starts a new selection. The fixtures you worked on
keep their values in the programmer. So you can select the washes, set them, then tap a par and
carry on with just that par.

### A range with the mouse

Hold ⇧ and click a fixture button to select every button from the one you last tapped up to this one,
in the window's order: row by row, left to right. When the clicked button comes first, the range runs
backwards, as `5 Thro 1` does, so 306 then ⇧-click 302 selects 306, 305, 304, 303, 302 in that order.
You can also drag over the buttons: a blue box follows the mouse, and when you let go, every button it
touches is selected in the window's order. Either way a button that is already selected stays selected
and keeps its place, and empty and parked buttons are left out; the cells of an unfolded fixture count
as buttons. With Record or a function armed, a range is refused as a tap would be; with Move armed, a
⇧-click is just Move's tap. Fan and stepping then follow the range's order. After a value change a range
starts a new selection, as a tap does, from its first button that was not selected yet.

### The command line

The keypad builds a line of commands under the attribute bar; **Enter** runs it. A typed
selection replaces the current one.

- `201 Thro 208 Enter` selects 201 to 208. `208 Thro 201` selects them in reverse order.
- `201 And 205 Enter` selects two fixtures.
- `Group 3 Enter` selects group 3.
- `201 Thro 208 @ 50 Enter` selects them and sets their intensity to 50 %. With fixtures selected,
  `@ 80 Enter` sets the selection to 80 %.
- `@ @ Enter` is full, as `@ 100 Enter` is: `Group 2 @ @ Enter`.
- With *Channel levels* at **One digit**, a single digit is ten times itself, as on a Titan: `@ 5 Enter` is 50 %, `@ 0 Enter`
  is 0 %. Two or more digits (`@ 05`, `@ 50`), `@ @` and `@ + 5` mean the same as with **Two digits**, the default. The
  setting is in the show-wide part of the *Playback Options* screen, under *Programmer*, and counts for every keypad, the
  phone's included.
- `@ + 10 Enter` raises every target's intensity by 10 points, `@ - 10 Enter` lowers it. It starts from the level the
  programmer holds for a fixture, or from what is on stage when it holds none, and stops at 0 and 100 %.
- Ending the line with **Locate** instead of Enter selects and locates in one go.
- With Record or a function armed, `Group 3 Enter` or `Palette 12 Enter` is a tap on that cell. Any other line is refused and stays,
  to be corrected, and a palette that does not exist has to be tapped, because its cell decides where it goes.
- With a Delete waiting, Enter on an empty line confirms it, as softkey A does. A second tap on the target does not.
- `201 Thro 208 Lee 106 Enter` selects them and gives them LEE 106's colour (see
  [The gel book](#the-gel-book)). With fixtures selected, `Lee 201 Enter` does the same.

**Back** removes the last word, **Exit** empties the line. A line the engine cannot use is refused
with a message next to it, and nothing changes. A click on the message opens the history (see
[Messages](reference.md#messages)).

With **Keys** on in the status bar, the Mac keyboard types into the line as well: the digits, `-`
for Thro, `+` for And (right after `@` they type `-` and `+`, for a relative level), `@` (twice for full), `f` for Fixture, `g` for Group, `p` for Palette and `l` for Lee. On the numeric keypad `/` is Thro and `*` is `@` as well. Return is Enter.
Escape is Exit too, also with **Keys** off, and with nothing to exit it goes one level up (see the
[reference](reference.md)).
With **Keys** off, which is how the app starts the first time, those keys do nothing, and they or a click on the line
say so in the message zone: use the keypad, or turn **Keys** on. On a narrow window the keypad shows
while **Keypad** is on in the status bar, in the place of the softkeys (see [Running a show](running.md#the-keyboard)).
Clear, Record, Update and the other function keys have Option shortcuts that work with **Keys** off too, such as
⌥C for Clear and ⌥R for Record; [Running a show](running.md#the-keyboard) lists them, and so does the **Console** menu.

### Stepping and patterns

These work on the selection without changing it. The part they pick out is called the *targets*;
the wheels change only the targets.

- **Fix +1** and **Fix −1** step through the selection one fixture at a time, and wrap around at the
  ends. The current one has an outline.
- **Odd/Even** splits the selection in two: the first, third, fifth fixture and so on, then the
  others. Fix +1 moves to the other half.
- **All** (a softkey) ends the stepping, so the whole selection is the target again. With nothing
  stepped it selects every fixture that is in the programmer. With nothing stepped and an empty programmer it keeps
  the selection as it is and says "All: nothing in the programmer".

Fix ±1 and All are also on the *Selection* softkeys at the right, together with **Rem Dim**;
Odd/Even sits there under **Pattern**.

### Order

The **Order** softkey reorders the selection without changing anything else; **Back** returns to
the Selection softkeys.

- **Reverse** turns the order around.
- **Shuffle** gives a random order, a new one every press. It is the same every time you repeat
  the same steps, so a shuffled chase in a cue replays as you recorded it.
- **Sort** puts the fixtures in number order.
- **Revert** goes back to the order in which you selected them.

The numbers on the buttons follow the new order, and so do Fix ±1, Fan, effects and palette
overlap. A dimmer chase on a reversed selection runs the other way; on a shuffled one it is a
random chase.

While Fan is on, its softkeys keep **Next**, **All**, **Order** and **Pattern** below the curves, so
you can reorder or step the selection without switching Fan off; **Back** in Order or Pattern
returns to the Fan softkeys.

### Patterns

The **Pattern** softkey lays a pattern over the selection: fixtures that share a number in the
pattern go together. Fix +1 and Fix −1 step through the numbers, so you can set the odd and the
even pars apart, or work from the outside in.

- **Odd/Even**: every other fixture.
- **1 in n**: every n-th fixture; type the number first (`3`, then 1 in n), else 3.
- **n in m**: n neighbours out of every m; type `2 Thro 6` first for Titan's "2 in 6" (a lone
  number is m, with n = 1).
- **Blocks n**: n neighbours together (else 2).
- **Divide n**: halves, thirds, quarters: `3`, then Divide (else halves).
- **Outside in**: the two ends first, then towards the middle. **Inside out** the other way.
- **Grid off** ends the pattern.
- **Next** (Fix +1) steps to the next number of the pattern without leaving it.

While a pattern is on, the attribute bar shows an amber tag such as `GRID 1 IN 3 · 2/3` (the
second of three steps) or `· ALL` after **All**; tap the tag to end the pattern. The buttons show
each fixture's number in the pattern. The pattern stays while you tap fixtures in or out and
through Order and All, and ends when a new selection starts. Fan, a new effect and palette overlap
use it: with Outside in and All, a Fan Line is mirrored around the middle and a dimmer chase runs from
both ends inwards. Record a group while a pattern is on and the group brings it back.

The keypad's **Odd/Even** key stays as it was.

## The attribute bar and the wheels

The attribute bar shows the groups **I P C G B E S FX**. A group is available when the selected
fixtures have attributes in it. Pick one and the wheels show its attributes in the order of the
fixture's profile, except that on **I** the Dimmer is always the first wheel; the encoders on a
connected controller follow the same page.

Drag a wheel up or down to change its value on every target: each point is one step, so a drag of about 255 points
takes a level from 0 to full. Values you change turn red, and the
fixture gets a red strip. Hold **Option** while dragging for fine steps, or **Shift** for big
steps.

**Off** takes the active attribute group out of the programmer for the targets, so a playback can
show through again for just that group. To take out one attribute, double-click its name above
the wheel.

### Typing a value

Type a number on the keypad or the Mac keys, then click a wheel's name: that attribute goes to the number on
every target, as on Titan (a value, then the attribute's key). While a lone number is on the command line, each
wheel's name shows it, for example `PAN = 50`. The number is read in the wheel's own unit:

- a percentage of the range: `50` on Pan is the middle of each fixture's own pan range, whatever its degrees;
- degrees on **Hue** (0–360), keeping each fixture's saturation and brightness;
- kelvin on the **K** wheel (1800–10000);
- on a wheel with slots, such as a gobo wheel, a colour wheel or a prism, the slot's number: `3` is the third
  slot as the profile lists it, and each fixture takes its own third slot.

A number out of range, or a slot past the last one, is refused with a message such as "Gobo 1 has 7 slots", and
nothing changes. The click empties the line, so the second click of a double-click does not also take the
attribute out. One Undo takes back one typed value. With Record or a function armed the click is refused, as a
fixture tap is.

## The colour picker

When the selection has fixtures that mix colour, the **C** group shows four buttons, **HSI**,
**RGB**, **CMY** and **K**, with wheels for that model. They are four views of the same colour:
switching between them never changes the output. **K** shows one Kelvin wheel along the line of
white light, from 1800 K (candle) to 10000 K (blue sky), read as for example "3200 K"; it reads
"—" while the colour is black. Extra emitters, such as White or Lime, have a wheel of their own;
it changes only the fixtures that have that emitter.

In its **Mix** view, the picker has two rows of colour-correction steps: **CTO** ⅛ ¼ ½ Full warm the
colour like an orange correction gel, **CTB** ⅛ ¼ ½ Full cool it like a blue one. They move the
colour along the line of white light, as real correction gels do: CTB makes a cooler white, not a
saturated blue. Each step is a fixed shift in mired, so ½ CTO takes 3200 K to about 2540 K and
6500 K to about 3800 K. They work in every model and keep the brightness.

### The gel book

Switch the picker from **Mix** to **Gels** and the whole window becomes the gel book: a **LEE** tab, a search
field and a grid of swatches with each gel's number and name. Type a number to find it (`10` shows
101, 102, 103, …) or part of a name (`congo` finds 181 Congo Blue). Return or Escape leaves the
search field, so the keyboard drives the command line again. Tap a swatch to give the targets that gel's
colour, or type `Lee 201` on the command line. A gel sets the colour, not the brightness: a par
at half level stays at half level. The colour is what the gel shows in front of a 3200 K tungsten
lamp, so LEE 201 Full C.T. Blue makes daylight white, as it does on a theatre lamp.

While the colour is exactly a gel's colour, its swatch is outlined and the picker shows its name
above the field, for example "LEE 201 Full C.T. Blue". Turn any wheel and it is just a colour
again. A Colours palette recorded from one gel takes its name as legend: "L201 Full C.T. Blue".

The gel book holds LEE's whole colour range, with the names and tungsten values LEE publishes on
leefilters.com, used with LEE Filters' permission. Diffusion and neutral density filters are not in
it: they change no colour.

When a fixture type *auto-mixes* its emitters (switched on in the profile editor), the engine
uses White, Warm White, Amber or Lime to make the colour you pick, so a white on an RGBW par comes
from the White LED. Such an emitter wheel shows **+AUTO** under its name: what you set on it
comes on top of the mix.

The **Colour** workspace (F3) has the Colour picker window: a field of hues and saturations to
click, next to the colour wheels.

![The Colour workspace: fixtures, the colour picker, colour palettes and the Programmer window](images/colour-workspace.png)

*The Colour workspace with the colour picker.*

CMDMX holds one target colour per fixture and works out the emitter levels for each kind of
fixture itself. RGBW, RGB with Lime and plain RGB fixtures all show the same colour from one
pick. Intensity stays on the Dimmer: HSI has no intensity wheel of its own.

## Fan

Fan spreads a wheel change over the targets instead of moving them all the same. Press **Fan** in
the Functions column: it lights, and the softkeys show the curves.

- **Line:** the first and last fixture move most, in opposite directions; the middle stays.
  Good for spreading Pan.
- **Mirror:** two Lines from the middle outwards, mirrored.
- **Wings:** the outer thirds move, the middle third stays.
- **Arrow:** both ends move the same way, the middle stays. A V shape on Tilt or Dimmer.

Fan follows the order of your selection. It works on every wheel, colour included, but not on
typed levels, palettes or the colour picker. It stays on until you press Fan again (or **Fan off**)
or start a new selection; Fix ±1, Odd/Even and All keep it on, and with fixtures selected the Fan
softkeys also offer Next, All, Order and Pattern. The fanned values are ordinary
values: record them like any other.

## Locate, Highlight and Rem Dim

- **Locate** brings the targets to a known state: intensity full, shutter open, Pan and Tilt centred, open
  white, using the levels from the fixture profile. The fixture buttons show `LOC`. Located values are not
  recorded. Turn a wheel on a located fixture and that attribute enters the programmer from where
  it is.
- **Highlight** makes the targets stand out while you work: they go to full in open white, and
  while you step with Fix ±1 the others in the selection drop to a low level (25 % by default). Press it again to switch it off.
  It is never recorded.
- **Rem Dim** (a softkey) sets the intensity of every fixture that is not selected to zero, in the
  programmer. With nothing selected it is refused, so it can never black out the whole rig.

## Flip

Select moving heads and press **Flip** (a *Selection* softkey, or **Console › Flip**). Tilt mirrors and
pan turns half a turn towards the middle of its range, so the beam points the same way from the other
yoke side. The values go into the programmer as Pan and Tilt, so you can record them. A second Flip goes
back, except on a pan range over 360° from a pan near an end. A head without a pan and tilt range in its
profile, or where the half turn does not fit, is left alone and counted in one warning ("No pan and tilt
range: 2 fixtures"). One **Undo** takes the Flip back.

## Align

Align copies values from one fixture or group onto the selection, so a mover left out of a look takes
its neighbour's position and colour with one touch. Select the fixtures to change and press **Align** (a
*Selection* softkey). A small panel opens with the line "Touch the fixture or group to align from"; the
next tap on a fixture button, a symbol on the rig plan or a group button is the source, and does not change
the selection. The panel then reads "Align 3 fixtures from 101": press **Align** to copy, or **Cancel** (or
Esc) to leave everything as it was.

The panel's choices:
- **I P C G B E S**: the attribute groups copied, all on at first. Outside them a fixture keeps its own values.
- **Programmer** copies only what the source holds in the programmer; **All** also copies what it shows on
  stage now, from a playback or its defaults.
- With a group (or more than one source fixture), **Repeat** gives the selection the sources in turn (A B A
  B …); **Spread** gives each source a run of neighbours (A A A B B B). The selection order counts, and the
  sources are read before anything is written, so overlapping sources never chain.
- **Keep palettes** copies a palette as a palette, so the fixtures follow it when it changes; **Values**
  copies the value the palette gives the source.

The values go into the programmer, so you can record them, and one **Undo** takes the Align back. The
choices stay until you quit the app. A source that holds nothing in the chosen groups is refused ("Align:
101 holds nothing in P"), and selected fixtures that have none of the copied attributes are counted in one
warning. Effects are not copied.

## Lamp macros

Discharge lamps and many moving heads are struck, doused and reset by holding a value on a control
channel for a few seconds. Select the fixtures and press **Macros** (a *Selection* softkey, shown
while a selected fixture has one), then **Lamp on**, **Lamp off** or **Reset**; **Console › Macros**
lists them too. Each fixture puts its own value on its control channel for its own hold time, then
the channel goes back to what the programmer and playbacks give it. **Lamp off** and **Reset** ask
first, as a struck-off lamp needs minutes to strike again and a reset moves every head; **Lamp on**
does not ask. A fixture without that macro is left alone and counted in one warning ("No Lamp off:
2 fixtures"). A macro is not a programmer value: nothing to record, no Undo, and it is refused
while the console is locked. Which slot is a macro, and its hold, is set in the profile editor.

## Clear

**Clear** glows red while there is something selected or in the programmer.

- The first press deselects.
- The second press empties the programmer, and the playbacks show through again.

Type a time first to fade it out: `3` then **Clear** empties the programmer over 3 seconds and
keeps the selection. Each lamp's intensity then glides from what you held to what the playbacks give, up or down.
Take a lamp in hand again meanwhile and it goes to your value at once.

What happens to colour, position and other LTP values when they leave the programmer is a setting:
**Release** (they go back to what the playbacks or their defaults give) or **Freeze** (they stay
where they are). The Clear order (selection first, both at once, or programmer first), this setting, the Rem Dim low level and
*Channel levels* are in the show-wide part of the *Playback Options* screen, under *Programmer*.

## Blind

**Blind** lets you program without the audience seeing it. Press Blind (or pick it in the *Console* menu,
or press a surface key bound to Blind): the stage keeps what the programmer gave it at that moment, and
everything you change in the programmer after that stays off the stage. Playbacks, cue lists, masters,
Flash and the grand master keep working, so a cue fired in Blind is on stage and the service goes on.

You cannot miss it: the window gets a violet frame, the status bar shows **BLIND**, the Blind button is
lit violet and the Programmer window is titled *Programmer · Blind*. Highlight is refused in Blind, as it
would change the stage.

Press Blind again to leave. With an empty programmer it leaves at once. Otherwise a sheet asks first
how many fixtures would go on stage, with three answers:

- **Go live:** the stage takes the programmer as it is now.
- **Clear, then go live:** the programmer is emptied first, so the stage goes back to what the playbacks give.
- **Stay blind** (Esc): nothing changes.

Type a time first to fade: `3` then **Blind** leaves over 3 seconds.

In Blind, a change to a cue that is live on a playback, or to a palette that is on stage (Record, Update,
Merge, Delete), would show at once. The console asks first ("Cue 1.3 is live on playback 4: the change
shows now"): **Change it now** does it, **Cancel** (Esc) leaves it. In Live nothing asks.

Blind is never saved in a show: the console always starts live, and New and Open end Blind.

## Rig plan

![The rig plan expanded: dimmers, washes, four movers turned four ways and an LED bar in their live colours; 201 to 204 and the bar at 0 % keep their colour on the rim; 301 to 305 selected with 302 the current one; 306 parked](images/rig-plan.png)

The rig plan shows the stage from above, every fixture where it hangs, in its live colour at its intensity. It sits
in the Fixtures window: the switch in its title row reads **Fixtures | Groups | Plan**, and each workspace remembers
its choice. The front of the stage is at the bottom, as on a lighting plot, and the audience's left is on the left.
The title row says how many fixtures are placed and how many are not: "Plan · 30 placed · 8 not placed". A fixture
without a place is not drawn.

- **Looking around:** the plan opens fitted to the placed fixtures. Pinch or turn the mouse wheel to zoom, drag with
  two fingers or ⌥-drag to move it, and press **Fit** in the title row to see every placed fixture again, with its marks
  and a margin around them. Each workspace keeps its own zoom while you visit other workspaces and screens.
- **Three views:** **Top · Front · Side** in the title row. Front shows the rig as the audience sees it, with the height
  up; Side shows it from stage left, the front of the stage on the left. Symbols, colours, selecting and Edit work the
  same in each; a drag in Front changes the place across and the height, in Side the place front to back and the height. After a
  change of heights **Fit** brings the rig back into view.
- **The ⋯ menu:** the title row keeps the switch, **Edit** and **Fit**; **Composer**, **Expand** and **Pop Out**, and
  in Edit **Draw Zone**, **Zone from Selection** and **Grid**, are in its **⋯** menu, so the title stays readable in a
  narrow window.
- **Expand:** choose **Expand** in the title row's ⋯ menu to give the plan the whole window area of the workspace, while the
  side column, the attribute bar and the playbacks stay, so you can program from the big plan. Choose it again, or
  visit another workspace, to get the four windows back; the zoom stays as it was.
- **The Plan window:** choose **Pop Out** in the title row's ⋯ menu, or choose **Window › Plan** (⇧⌘P), to open the plan in a
  window of its own: move it to a second screen, size it, or make it full screen as any Mac window. See
  [The Plan window](#the-plan-window).

- **The symbols:** each fixture is drawn at its size on the stage, about 40 cm across, so zooming in makes it bigger;
  however far you zoom it stays between about 22 and 72 points on screen. Its shape says what kind of fixture it is,
  from its profile:
  - a **moving head** is a circle with a gap at its back, as its yoke seen from above, and a short tick pointing the
    way it is turned;
  - a **wash** or par (it mixes colour: RGB, CMY, hue and saturation, or a colour wheel), and any **other**
    fixture, is a plain circle;
  - a **dimmer** is a rounded square;
  - an **LED bar** (two or more cells) is a rounded bar with one segment per cell, in cell order, 25 cm per cell,
    turned the way it hangs.

  The fill is what the fixture sends out right now, as the stripe on a fixture button: its colour at its intensity.
  At 0 % the fill is empty and the rim keeps the colour, so a fixture that is out still shows its colour; above 0 % the
  rim is a lighter shade. Each cell of a bar does the same on its own; a bar coloured as a whole shows that colour in
  every cell.
- **The marks** all sit on the symbol, never on a neighbour: the number inside, dark or light to read on the fill; a
  small blue badge top right with the fixture's place in the selection; a thicker blue ring for the current fixture
  while you step; a small red dot top left when it is in the programmer; a small `~` at the bottom when an effect runs
  on it. A parked fixture has a dashed grey rim and no fill, and cannot be selected. Zoomed far out, symbols that
  touch may overlap; the later one in button order is drawn on top.
- **Selecting:** tap a symbol to select or deselect it, as a fixture button: an armed function treats the tap as it
  treats a fixture button's. Drag a box over empty plan to select every fixture it touches, **in the direction you
  drag**: a box dragged from left to right selects a row left to right, dragged from right to left the same row
  right to left, and dragged from the back to the front the back fixtures come first. So one box sets the order a
  Fan or a step follows. A fixture that is already selected keeps its place.
- **Deselecting:** click on empty plan, beside the lamps, and the whole selection goes. What you set stays in the
  programmer, and one Undo brings the selection back. Nothing happens with ⇧ or ⌘ held, or while Record or a function
  button is lit.
- **Zones:** each zone is a thin frame with its name, filled faintly with its picture while it is lit; tap the name to
  select the zone. **Composer** in the title row's ⋯ menu opens the Composer. See [Zones](zones.md).

A place is a real position in metres from the front edge of the stage, in the middle, and is saved with the show.

### The Plan window

![The Plan window on a show with pars and movers: 101 to 109 selected in a box from left to right and in the programmer at 50 %; the Not placed strip at the bottom](images/plan-window.png)

The Plan window shows the same plan as the Fixtures window, with its own zoom, its own **Edit** and **Fit**: select,
place and arrange there as described on this page; the Arrange softkeys show in the main window while its Edit is
on. What you type while it is in front goes to the command line of the main window, so you can box a row on the
second screen and type `@ 50 Enter` without clicking back. **Esc** ends its Edit first, then clears the line;
**⌘Z** and **⇧⌘Z** undo and redo. There is one Plan window: Pop Out or ⇧⌘P while it is open brings it to the
front. This Mac remembers whether it was open, where, at what size and whether it was full screen, and opens it
there at the next start; when that screen is gone it opens on the main screen. Its close button closes only the
Plan window. While the console is locked, it shows the same cover as the main window.

### Placing the rig

Press **Edit** in the Plan's title row to place fixtures; press it again when you are done. Edit belongs to the window
and turns off when you leave the workspace. While it is on, the plan shows its grid lines, and taps and boxes still
select as before: Edit changes nothing in the programmer.

- **Not placed:** a strip under the plan lists the fixtures without a place, in the order of their buttons. Tap one to
  select it. In Edit, drag one onto the plan to place it there; drag a placed fixture onto the strip to take its place
  away. The strip hides once every fixture is placed.
- **Dragging:** in Edit, drag a symbol to move it. When it is selected, every selected fixture moves with it. The one
  you hold lands on the grid and the others move by the same amount, so a row or a circle keeps its shape. Hold ⌘ while
  you drop to leave it off the grid, for fine placing. A drag is one step for **Undo**. The arrow keys do not move
  fixtures: they keep stepping through the selection and the command history.
- **Grid size:** **Grid** in the title row's ⋯ menu, shown while Edit is on, sets the spacing the plan snaps to: 0.1, 0.25, 0.5, 1 or 2 m, or
  **Other…** to type one (0.05 to 5 m). It is saved with the show.
- **Arrange:** in Edit the softkeys arrange the selection, in its selection order:
  - **Line** puts the fixtures in a row from left to right, the spacing you give apart, starting where the first one is.
  - **Grid** fills rows of the number of columns you give, left to right, then the next row towards the back.
  - **Circle** spreads them evenly on a circle of the radius you give, around the middle of the placed ones, the first
    at the front and then clockwise, each turned to face outwards.
  - **Align** gives them the same left, right, front or back edge, or the same middle across or deep.
  - **Distribute** keeps the two outermost and spaces the others evenly between them, across or deep.
  - **Height** sets how high the placed fixtures hang, in metres: one height for all, or a first and a last for an even
    line in selection order. Where they hang as seen from above stays as it is.
  - **Unplace** takes the selection off the plan.

  Line, Grid, Circle and Height ask for their values in a small sheet that remembers what you used last. With nothing selected
  they say what to select first.
- **Typing a place:** the Patch table shows each fixture's **X**, **Y**, **Z** (height) and **Rot** (its turn in
  degrees, clockwise as seen from above, 0 facing the back). Select rows and type a value under **Place** to set that
  field on every selected fixture. Clearing X or Y asks whether to take the place away.

## Groups

A group is a saved selection, with its order. The Groups window shows each group with its legend
("Group 5" when it has none) and its number of fixtures.

The **Colour**, **Playbacks** and **Shapes** workspaces have no Groups window of their own. The title
row of their Fixtures window has a switch **Fixtures | Groups | Plan**: Groups shows the Groups window in that
place, with all it does (tap, Record, Copy, Move, Delete, Set Legend). Each workspace remembers its
choice, also after a restart; a new install starts on Fixtures. Plan shows the [rig plan](#rig-plan).

- **Record a group:** select fixtures in the order you want, press **Record**, then tap a group
  cell. An empty cell gets a new group. A used one asks on the softkeys: **Replace** stores the selection,
  **Merge** adds the selected fixtures it does not hold after its own and keeps its grid, **Cancel**
  leaves it. Both keep the legend. With nothing selected the record is refused. **Update** does not
  work on a group: use Record and Merge.
- **Use a group:** tap it, type `Group 3 Enter` or press its button on a control surface. Each shows
  the group on the message line ("Group 5 Pars outside in"); an empty group says "Group 7 is empty"
  and the selection stays.
- **Set Legend:** press **Set Legend**, tap a group, type up to 32 characters and press Set. An
  empty field clears the legend. A group master's strip shows the legend too.
- **Copy:** press **Copy**, tap the group, then tap an empty cell. The copy has the same fixtures,
  order and legend. A group master stays on the original.
- **Move:** press **Move**, tap the group, then tap an empty cell. Its group masters follow it to
  the new number, so nothing changes on stage. There is no separate renumber: Move is the renumber.
  A surface binding to the old number does not follow; the message says so (see
  [Control surfaces](controls.md#a-binding-to-a-group-palette-or-playback-that-moved-or-went)).
- **Delete:** press **Delete**, tap the group, then confirm on softkey A. Cues, palettes and the
  selection hold fixtures rather than groups, so they do not change. A group that a group master
  uses is not deleted: the message line names the handle, and you delete the master first.
- **Several at once:** with Copy, Move or Delete armed, **⇧-tap** a range of groups, **⌘-tap** to add or drop one, **All**
  (softkey B) for every group, as for [playbacks](playbacks.md#working-on-many-at-once).

While one of these is armed a tap on a group does not select it, and neither does any other armed function: see
[What an armed function does](reference.md#what-an-armed-function-does). **Clear** disarms. A refusal, such
as a Copy onto a used cell, shows its warning on the message line and changes nothing. Each action
is one Undo step.

## Fixture info

Right-click a fixture tile in the **Fixtures** window (Control-click works too). A sheet opens with the
fixture's number, name, model, mode, universe and address, then the groups it is in and the cues and
palettes that use it.

Under **Now** there is one row per attribute (a cell's rows say which cell) with its value and, in words,
why: `Dimmer 0 %` and below it `Dienst Q4 gives 100 %, Master Zaal (1.8) scales it to 0 %`. It names what
gives the value (the Programmer, a cue, a palette, a value held from an earlier look, or nothing), and
what then changes it: a group master, the Grand Master, DBO, an effect, Locate or Highlight. The sheet
updates every second. Tap a row that names a playback to go to its page; the sheet closes.

## Undo

Command-Z undoes the last change, and Shift-Command-Z redoes it. The Undo and Redo buttons next to
the command line do the same. A run of wheel turns on one attribute is one step. Fan on or off,
Highlight and live playing are not undo steps.

Next: [Palettes](palettes.md).
