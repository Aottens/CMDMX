# Patching

Patching tells CMDMX which lamps you have and where they listen. Click **Patch** in the rail on the
left (or the **Patch** function key) to open the Patch screen. It fills the window: the *Add*
panel along the top, the patch table below it and the *Selected* panel on the right. Click
**Patch** again, or a workspace, to go back.

![The Patch screen: the Add panel on top, the patch table and the Selected panel](images/patch-screen.png)

*The Patch screen: a model picked in the Add panel, and six fixtures selected in the table.*

## The fixture library

CMDMX looks for profiles in three places:

- **The built-in dimmer.** `Generic` / `Dimmer` is always there, also without the QLC+ set, with the
  modes *1 channel* and *2 channel 16-bit*. Search for `dimmer` or `generic dimmer`. The line under
  the columns says *built in*.
- **The QLC+ set.** The app comes with the fixture definitions of the open QLC+ project, nearly
  1,800 lamps from about 150 manufacturers. CMDMX converts a definition into its own
  profile when you pick it.
- **Your user profiles.** Profiles you import, make or edit are saved in
  `~/Library/Application Support/CMDMX/profiles/`. A user profile with the same manufacturer and
  model hides the QLC+ one or the built-in dimmer. In the lists it carries a `USER` tag. **Edit
  profile…** on the built-in dimmer starts such a copy; the built-in one itself never changes.

### Finding a fixture

The Add panel has one search field and three columns: **Manufacturer**, **Model** and **Mode**.

- With an empty search, Manufacturer lists every manufacturer with its number of models. On top
  sits **In this show**, the profiles that are already patched.
- Type a few words, such as `showtec par 56`. The manufacturers narrow to those with a matching
  model, and Model lists the matches.
- Pick a model to see its modes with their channel counts. The line under the columns shows what
  you picked, for example *6 Channel · 6 channels · QLC+*.

You can stay on the keyboard: the down arrow goes from the search field into the columns, the
arrow keys move within and between them, and Return adds the fixture. Esc empties the search field, as it does
the table's Find.

### Importing GDTF

**Import GDTF…** opens a `.gdtf` file, the format many manufacturers publish on GDTF-share. CMDMX
turns it into a user profile and shows a report: per mode and channel, the GDTF name and what it
became, followed by any warnings. Close it with **Done** or Escape. The new profile is picked in
the Add panel, ready to patch. Importing the same file again replaces the earlier user profile.

CMDMX also keeps a copy of the original `.gdtf` file beside the user profile, in the profiles folder
(`~/Library/Application Support/CMDMX/profiles`). The visualiser draws the fixture's body from it. A
profile imported before this keeps no file until it is imported again, and the copy counts only
while the show's profile is still the one the file gives: after an edit it is not used.

A file that is not valid GDTF is refused with a message that names the file. Output keeps running
while a file is imported.

### Lamps that blackout does not darken

Blackout, the Grand Master and the group masters darken a lamp's dimmer, and where a lamp has none, its light itself: its LEDs and its colour. A playback's
fader works on the dimmer only. CMDMX finds that dimmer also when the
definition gives it another name, such as *Master Dimmer*, *Intensity* or *Value*, and calls it **Dimmer**. A lamp that mixes colour and
has no dimmer channel gets a virtual one. A pack with several numbered dimmers keeps their names, and the masters reach each of them.

Two kinds of lamp share one DMX channel between two attributes, the **Dimmer** and the strobe or shutter beside it:

- **A lamp that dims and strobes on one channel**, for example 8–134 dims and 135–239 strobes. The Dimmer stays inside the dimming
  range, so a fader, a fade and the Grand Master never push the lamp through its strobe. Set **Strobe** to a strobe range and the
  lamp strobes at full whatever the Dimmer says, except at 0, where it is dark. Some of these lamps run down (134 dark, 8 full); the
  Dimmer still goes up from dark to full.
- **A lamp with only a shutter.** It cannot dim, so its Dimmer opens it: 0 is dark and anything above is open.

- **A lamp with only white, UV or amber LEDs.** It has no dimmer channel, so CMDMX gives it a *virtual dimmer* that scales its LEDs. The Dimmer
  alone, Locate and Highlight light its white LEDs, with amber and UV off until you turn them up. A lamp without white lights all its LEDs.
- **A lamp with a dimmer per side** (*A Master Dimmer*, *B Master Dimmer*). Each side keeps its own dimmer, and the masters and blackout reach both.

Some lamps have something no master reaches: a strobe without an open position, a laser, a fog machine, a lamp whose dimmers each reach only a part of it. CMDMX says so once per type and mode when you patch such
a lamp or open a show that has it:

> SlimPAR 38, 7 channel (101–108): blackout and the masters do not darken it: its profile has no dimmer.

Of a lamp that has LEDs as well, the message says that blackout and the masters *darken its LEDs only*. Nothing is refused, but close such a lamp yourself at the end of a look: put its shutter or intensity at 0 in the cue.

An older show can hold a copy of a type from before CMDMX found its dimmer. Then the message ends with *Update from library mends it*:
select a fixture of that type and click [**Update from library**](#updating-a-type-from-the-library). When a cue, a palette or the programmer
still uses the channel under its old name, or the strobe of a channel that gets a Dimmer, the update would be refused, and the message
names where. Take the value out there, update, and record it again on the Dimmer.

A lamp with only white, UV or amber LEDs that you patched in 0.14.0 or earlier has no Dimmer in that show. Blackout, the Grand Master and the group masters darken it all the same,
without an update. What it does not do there is follow `@ 50`, Rem Dim or a playback's fader at half. To give it a Dimmer, take its LEDs out of the cues and
palettes, click **Update from library**, and record them again with the Dimmer. While a cue, a palette or the programmer still holds them, the update is refused and names the place
(*White is used by cue 1 of list 1*): with a new Dimmer that nothing brings up, those looks would be dark.

### Keeping a lamp out of blackout

House lights, a work light or a hazer may have to stay on when you press **DBO**. Select the fixtures and tick **Ignore Grand Master and blackout** in the Selected panel. Then the
Grand Master, DBO and Rem Dim leave them as they are; cues, faders, Flash, Swop and group masters still work. The Mode column shows `NGM` for such a fixture.
The setting belongs to the fixture: it is saved with the show, stays when you change its mode or type, and a copy takes it along. Each change is one step for Undo.

## The profile editor

**Edit profile…** opens a full-screen editor for the picked model, or for the selected fixture
from the Selected panel. **New from channel list…** opens the same editor on an empty profile,
for a lamp that is not in the library.

![The profile editor with the channel list on the left and the selected channel on the right](images/profile-editor.png)

*The profile editor on one mode of a fixture. Select a channel on the left to edit it on the right.*

- **Channels.** The list shows each channel's number, attribute, group, kind (HTP or LTP), default
  and slots. Select a channel to set its name, its attribute group (I P C G B E S FX), HTP or LTP,
  and its default, Locate and Highlight levels. Levels are in percent, with the DMX value beside
  them. **+** adds a channel, **−** removes one, and the arrows move it. A fine channel belongs to
  its coarse channel and has no settings of its own. Colour mixing channels such as Red, Green
  and Blue keep their role; only their name can change.
- **Two attributes on one channel.** A lamp that dims and strobes on one channel has two rows with the same number: the Dimmer and, say,
  Strobe. Select either one. The Dimmer's **Range** says which values it uses, such as *dark at 0, dims from 8 to 134*; it comes from the
  import and cannot be changed here. The arrows and **−** work on the channel, so on both.
- **New channels.** In a new profile, **+** offers the channel types: Dimmer, Pan, Tilt, the colour
  components, an *Emitter* (an extra colour such as Lime, with its name) or *Other* (with a name,
  group and default).
- **Slots.** A wheel or a channel with several ranges is split into *slots*, each with a From and To
  value and a name. A colour slot can also have a colour. **+ Slot**, **Split**, **Merge with
  next** and remove work on the list; the bar under it shows the ranges, and clicking a range
  selects its row. A slot can also be a **Macro**: *Lamp on*, *Lamp off* or *Reset*, with its
  **Hold** in seconds, how long the value must stay on the channel before the fixture acts (see
  *Lamp macros* in Programming). Imported QLC+ and GDTF profiles fill these in; the hold is the
  seconds in the slot's name plus one ("Lamp On (3 sec)" holds 4 s), else 5 s.
- **Pan° and Tilt°.** On a mode with Pan or Tilt, the mode bar takes the pan and tilt range in
  degrees, which **Flip** needs when the source file left them out.
- **Auto-mix emitters.** On a mode that mixes red, green and blue, the mode bar has an
  **Auto-mix emitters** switch. Switched on, the engine makes the picked colour with the extra
  emitters as well (White, Warm White, Amber, Lime …). Each emitter then shows its colour as CIE x
  and y and its **Output** in percent: how bright it is at full compared with the fixture's own
  white from red, green and blue (200 % for a White LED twice as bright). Switching on fills in
  the usual values for White, Cold White, Warm White, Amber and Lime once; correct them from the
  fixture's data sheet. A status line says **Auto-mixed**, or **Direct only** with the reason: no
  colour entered, or a colour outside what the engine can mix (UV, deep indigo). A direct-only
  emitter keeps its own wheel and is not mixed.
- **Test.** Select fixtures on a workspace first, then switch **Test** on (it turns red). Clicking a
  slot or moving a default now sends that value to the selected fixtures, so you can check a gobo
  or colour against the lamp. The values stay in the programmer when you leave; **Clear** removes
  them.
- **Save** sends the profile to the engine, which checks it as a whole. It is refused, with the
  reason, when slots overlap, when a channel you remove is still used in a palette, cue or the
  programmer, or when a patched mode would change its number of channels. The editor then stays
  open with your changes. **Cancel** asks first if you changed something.

A saved profile is a user profile, and the show uses it straight away. Saving can be undone with
Command-Z.

## Adding fixtures

With a model and mode picked, fill in the fields of the Add panel and click **Add**:

- **Count:** how many fixtures to add.
- **Universe** and **Address:** where the first one starts. The others follow back to back.
- **Number:** the user number of the first one. The others count up.

Leave Address or Number empty and CMDMX takes the first free channels and the next free numbers.
A patch that would overlap another fixture, or a number that is in use, is refused with a message
that names the clash. Nothing changes then, and your typing stays so you can correct it.

After an Add that went through, Address and Number go empty again, so the next type you add lands on
the next free channels and numbers. Count, Universe and the picked model stay.

Tick **Auto groups** and an Add of two or more also makes two groups in the first free group numbers: **All Wash** with every Wash in the
show, and **4 Wash** with the four you just added. A later Add of the same type joins the existing **All Wash**, and adding one fixture joins
it without making a group of one. Undo takes the fixtures and their groups back together. Your Mac remembers the tick, and it starts off.

**Hide** in the title of the Add panel folds it away, so the table takes the screen. **Show Add** in
the title of the patch table brings it back, with what you had typed. Your Mac remembers the choice.

## The patch table

The table lists every fixture, sorted by number: number, name, profile, mode, address as
`universe.address` (for example `1.45`) and footprint. A mode with colour, white or UV LEDs and no dimmer
channel says *virtual dimmer*: CMDMX gives it a dimmer of its own.

The **Find** field in the title of the table narrows it as you type, on number, name or profile (maker
and model as the row shows them, so typing a maker such as "stairville" finds all of its fixtures), and the
title counts what is left (`12 of 254`). A selected fixture that drops out of the table also drops out
of the selection, so an edit never reaches a row you cannot see. Return selects every row shown. Esc
empties the field.

Click a row to edit it in the Selected panel:

- **Move** to another universe and address.
- **Renumber** to another user number.
- **Name** the fixture.
- **Place** it on the [rig plan](programming.md#rig-plan): X, Y, Z (height) and Rot, in metres and degrees. The table
  shows them in its X, Y, Z and Rot columns, empty for a fixture without a place. Clearing X or Y asks to confirm and
  takes the place away.
- **Mode**: pick another mode of the same profile and click **Change**. It asks to confirm, and
  keeps the values the fixture had for the attributes both modes share. Values and effects the
  new mode cannot do leave the programmer and the cues, also a cue that is running, with a warning.
  Palettes keep what they store, in case the old mode comes back; a warning names each palette that
  holds something for this fixture the new mode cannot do. Undo brings everything back.
- **Remove**: asks to confirm, and under **Confirm remove** it says where the fixture is used:
  `In 2 groups, 14 cues on 3 playbacks and 5 palettes. 1 group and 2 cues end up empty and stay.
  Undo brings it all back.` or `Not used anywhere.` The fixture's channels go to zero and it leaves its groups, palettes,
  cues and effects, also an effect that is running: the other fixtures in that effect close up, as
  they would after reopening the show. A group or cue that ends up empty stays, with its number,
  links and timing. Undo brings it back in its place.

### Working on many fixtures at once

Click one row and Shift-click another to select a range, Command-click to add or drop a row, or
press Command-A for all of them. The panel then reads *Selected · 6 fixtures*.

- **Move** places them back to back from the address you give, in table order.
- **Renumber** numbers them up from the number you give, in the same order.
- **Name** with a number at the end numbers them: `Par 1` gives Par 1, Par 2, Par 3 and so on.
  A name without a number gives all of them the same name.
- **Place** sets the one field you type on all of them, so typing 4 under Z hangs them all at 4 m.
- **Mode** lists only the modes they all have.
- **Remove** removes them all, after you confirm. The text under **Confirm remove** counts them as a
  whole, so a group that only all of them together empty counts as empty.

Each of these is one step for Undo, and each is refused as a whole when one fixture would clash.

### Exchanging fixtures for another type

When the rig changes, give the fixtures that hang there another type without removing them. Select the
rows, then pick the new model and mode in the Add strip above the table. The Selected panel now offers
**Exchange to Wash 19 · 16 Channel**. Click it, read what the fixtures are in, and click
**Confirm exchange**.

Each fixture keeps its number, name and button, and stays in its groups, cues and palettes.

- **Address.** With Address empty in the Add strip, each fixture stays where it is, and the exchange is
  refused as a whole when a bigger type would run into the next fixture. With Address filled in, the
  fixtures go back to back from Universe and Address in the strip, in table order: use this when the
  block grows. A parked fixture stays parked unless you fill in an address.
- **Values.** Values carry over by attribute name, and the kind of value must match. Pan, Tilt, Dimmer and
  Colour match across types. A position stays the same number, so check it on stage: a fixture with
  another pan range may point elsewhere, and needs an update, as on Titan.
- **Wheels.** A level in a named slot, such as *Star*, moves to the middle of the slot called *Star* on the
  new wheel. With no slot of that name it is dropped and the fixture goes to its default, so no other gobo
  appears on stage.
- **What dropped.** One line names it for the whole range: `Dropped Gobo, Strobe on 7 fixtures`.
- **Palettes.** A palette keeps what it has for each fixture, wheel values moved by the same rule. A value by
  type gets a copy for the new type, unless the palette already has values for that type. A value the new
  type cannot do stays in the palette and a warning names it (`in this type`), so an exchange back brings it into use.

Undo takes the whole exchange back in one step.

### Parking a fixture that does not hang

A lamp that is in the show but not on the rig today (in for repair, not hung for this service) can be
**parked** instead of removed. Select its row (or a range) and click **Park**. The fixture keeps its
number, name, groups, palettes and cues, but outputs nothing and frees its channels for another fixture.
Its row is greyed and its address reads *parked (was 1.37)*; in the Fixtures window its tile stays where
it is, greyed with a `PARK` tag, and cannot be selected. Groups, Thro, All and effects simply leave it out.

**Unpark** puts it back at its old address and it plays its cues again. When another fixture holds those
channels by now, Unpark is refused with the clash (`201 would overlap 1201 at 1.37`); give it a new
address with **Move**, which also unparks it.

When a **Move** clashes, the warning in the panel offers **Park conflicting and move**: the fixtures in
the way are parked and the move goes through, as one step for Undo.

### Copying a fixture

Hanging the same type elsewhere, with what the original already plays? Select the rows and click **Copy**
in the Selected panel. Fill in a start number, or leave it empty for the first numbers after the highest in use.

Each copy has the type, mode and name of its original and takes the next free button in the Fixtures window. It is
**parked** at the original's address, so nothing changes on stage, and the panel says `Copied 4 fixtures, parked: give them
an address`. Give the copies an address with **Move**, which also unparks them.

A copy comes with everything recorded on the original: its values in cues and palettes (cells included), cue order, its place in effects,
and it joins the original's groups right behind it. What is in the programmer and what is selected stay as they were.
Undo takes all copies back in one step.

### Swapping addresses

Two lamps were hung the wrong way round? Trade their addresses instead of re-recording anything. Select the first
fixtures and click **Swap addresses**. The panel says *Pick the fixtures to swap with*. Select as many other fixtures, using Find if you need it, and click
**Confirm swap**. Esc or **Clear** stops without changing anything.

The lowest number of the first selection trades with the lowest of the second, and so on. Each fixture keeps its own cues, palettes and
groups, so the look follows the fixture to its new place. Undo takes it back in one step.

The swap is refused as a whole when the selections differ in size, when a fixture is in both, when a fixture is parked (`201 is parked`), or when a type with more channels would
run into another fixture on its new address (`101 would overlap 301 at 1.8`).

### Behaviour: invert, limits, offset, curve and freeze

A moving head hung the other way round, or a dimmer that must never go above 80%? Select the rows and click **Behaviour…** in the Selected panel.
The sheet lists the attributes every selected fixture has, each with:

- **Invert**: 25% comes out as 75%.
- **Low** and **High**: the output stays between them. Dimmer full under a High of 80 sends DMX 204.
- **Offset**: added to the level, from −100 to 100. 95% with an Offset of 10 comes out full.
- **Curve**: bends the level before anything else. *Linear* leaves it alone; *Square* makes the low end finer (50% comes out as 25%,
  DMX 64); *Square root* the other way; *S-curve* is slow at both ends and keeps 0, 50 and 100%; *Relay > 50 %* is off below half and full
  from half up; *Always on* is always full.

A level goes through its curve first, is then inverted, then the offset is added, then it is held between Low and High. This is the very last step before the DMX goes out, so
it counts for everything: the programmer, cues, effects, Locate and Highlight. What you stored does not change, and the programmer may hold a value outside the
limits. A value that differs across the selection shows empty, and Invert shows off. Typing a value and pressing Return sets it on the whole selection.
Colour holds no level of its own, so it is not in the list.

**Freeze** holds what the fixture puts out right now, for the attributes ticked in the Freeze column (all of them, and Colour too, when every
row is ticked). From then on the programmer, cues, effects, group masters, the Grand Master, DBO, Locate and Highlight no longer reach it: a
house light frozen at 60% stays at 60% through a blackout. Freeze only the colour or one LED of a lamp and its dimmer is still free, so a blackout darkens it; that
holds for a lamp without a dimmer too. Values you send to it are kept and show where they are now. Curve, invert and limits
still apply after it. **Unfreeze** gives the attributes back on the next tick, without a fade. Fixture info says "frozen at 60 %".

**Swap Pan and Tilt** appears when every selected fixture has both: the Pan value goes to the Tilt channels and the other way round, after each
one's own invert and limits. **Reset** puts Invert, Low, High, Offset and Curve back on the selection and ends Freeze. It leaves Swap Pan and Tilt as it is.

A row with an invert shows `INV` in the Mode column, a row with a limit or offset `LIM`, a curve `CRV` and a frozen attribute `FRZ`. Behaviour belongs to the fixture and is saved with the show. Changing mode or type
keeps it for the attributes that remain, and a copy takes it along. Each change is one step for Undo.

### Updating a type from the library

A show keeps its own copy of every fixture type, so a better profile in the library changes nothing by itself. To bring it in, select
fixtures of that type and click **Update from library**. All fixtures of the type follow, and the output changes on the next tick. Undo takes
it back in one step. The button is off when the selection holds more than one type.

The update is refused as a whole when a mode in use lost its name or changed its channel count, or when an attribute that a cue, palette or
the programmer holds has gone, or when a lamp would get its first Dimmer while something holds its light. The message names it (`Gobo is used by cue 1.3 of list 2`). When the show's copy already matches, the panel says
*already up to date*.

### Copying and deleting a type

**Duplicate…** in the Add strip saves the picked type under a new model name, as your own user profile, to change without touching the
original. A name that is already in the library is refused.

**Delete profile** appears on your own user profiles and asks once more before it goes. There is no undo. Shows that use the type keep their
copy, and a bundled type your profile was hiding is listed again.

## MVR in and out

An MVR file (My Virtual Rig) carries a whole rig: every fixture with its number, address, mode and
position, the GDTF files of its fixture types, and the stage around it. Vectorworks, Capture,
grandMA and many visualisers read and write it, so a rig drawn there can be patched here, and
CMDMX's rig can go back.

### Importing an MVR

**File › Import MVR…** opens an `.mvr` file and shows what the import will do, before anything
changes. One row per fixture, in the file's order:

- **Import**: untick a fixture to leave it out.
- **Number**: the file's fixture id, or the next free number when it has none or it is taken.
- **Profile** and **Mode**: a user profile of the same make and model, or the one the file's GDTF
  will make (marked *new*).
- **Address** as universe.address, and **Place** in metres, or *unplaced*.
- **Problem**, in red: a clash with the patch or with a fixture before it, a mode the profile does
  not have, or no address.

**Offset** X, Y and Z move every placed fixture by that many metres, for a plot drawn with its
origin somewhere else. Every change of a tick or an offset asks the engine again, so the rows always
show what **Import** will do. While a fixture that is not left out has a problem, Import waits:
untick it, or change the patch first. Renumber afterwards in the patch table.

Import patches every fixture at once, as one step that **Undo** takes back. The new profiles join
your user library with their `.gdtf` files and stay after an Undo. When the show has no stage yet,
the file becomes its stage, which the visualiser draws. If anything changed since the rows were
shown, the import is refused, the reason shows in the sheet and nothing changes.

### Exporting an MVR

**File › Export MVR…** saves the show's rig as an `.mvr` file: every patched fixture with its
number, address, mode and place (unplaced ones in a layer *Unplaced*), one GDTF file per fixture
type, and the stage's layers. It works while the console is locked. If the file cannot be written,
a warning says why.

On a second Mac both items are greyed: do them on the Mac that runs the console.

## Patching by RDM

RDM lets a fixture tell the console what it is and where it sits. CMDMX speaks it over Art-Net, so you need an Art-Net node
that carries RDM, with an output on the Output screen aimed at it. A USB DMX interface such as the Eurolite does not carry
RDM.

Pick **RDM** at the top of the patch table. **Discover** asks every Art-Net node for the RDM fixtures on its lines; it takes
a few seconds, and the lights keep running meanwhile. Each fixture that answers gets a row: its UID, the node and universe it
was found on, the maker and model it reports, its start address, its mode as *n of m* with its channel count, and under
*Patched as* the fixture number that already sits at that address. A dash means the fixture did not say.

- **Identify** makes the fixture flash or show its identify pattern, so you know which one it is. Click it again to stop.
- Type another start address in the **Address** cell and press Return to readdress the fixture itself.
- Pick another mode in the **Mode** cell to change the fixture's own mode. The row follows once the fixture says yes; a
  fixture that refuses or does not answer is named on the message line.
- **Patch selected** patches the selected rows at their own universe and address, as the type in the library with that maker
  and model and the mode with that channel count. **Patch all** does the same for every row. It is one step for Undo.
- A fixture the library does not know is refused by name. Pick its type and mode in the Add panel above, then **Patch
  selected as …** patches the selected rows as that type.
- A fixture whose channels would overlap one in the patch is refused, and nothing is patched.

Identify, Address and Mode change the fixture itself, not the show, so Undo does not take them back. A locked console refuses
them, and Patch too; Discover still works. After an Undo, press **Discover** again to see which fixtures are patched.

## Universes and output nodes

A **universe** is one set of 512 DMX channels. An **output node** sends a universe somewhere: as
Art-Net or sACN on the network, or to a USB DMX interface.

When you patch the first fixture on a new universe, CMDMX adds an Art-Net and an sACN node for it,
and the message line says so. Click **Output** in the rail to see and edit the nodes.

![The Output screen with one row per output node](images/output-screen.png)

*The Output screen: one row per node, with its name, universe, protocol, settings and state.*

- Each row has an **On** tick and a coloured dot for its state. Untick a node to stop it
  without removing it.
- **Name** is yours to fill in, up to 32 characters, such as `FOH USB-DMX`: type it and press
  Return. The message line, the log and the status-bar dots then call the node
  `FOH USB-DMX (serial #3)` instead of `serial #3`. Empty the field to drop the name.
- **Art-Net** has a port address, such as `0:0:1`, and a destination (broadcast by default).
- **sACN** has a priority (0–200) and sends by multicast, or to one address you type.
- **Serial** is a USB DMX interface. Choose its port from the dropdown; see
  [Connect output](getting-started.md#connect-output).
- The *Add* panel on the left puts a new node on a universe: type the universe, pick the protocol
  and click **Add**. **Remove** asks to confirm first.

A universe with fixtures but no node gets a warning row above the table. Two nodes that are on cannot
send to the same destination, such as one Art-Net port address; the edit is refused and the
field returns to its old value. Output
edits can be undone.

Next: [Programming](programming.md).
