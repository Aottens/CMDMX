# Control surfaces

You can play CMDMX from hardware as well as from the screen: a MIDI controller, a motor-fader
surface in Mackie Control mode, a tablet running an OSC app, or an Elgato Stream Deck. A hardware
control does exactly what the screen control it is bound to does. Undo, refusals and messages are
the same, so a fader on a MIDI box is just another hand on the same fader.

## The Control screen

Open **Control** in the rail. The screen has three parts:

- **Devices**: every MIDI device and Stream Deck the engine has seen, with its state (**Ok**,
  **Missing** when it was seen before but is not plugged in now, **Disabled**), an **On** tick box,
  the mapping it uses and a count of messages it sent that could not be read.
- **OSC**: the settings for OSC over the network (see [OSC](#osc)).
- **Bindings**: the bindings of the mapping chosen at the top of the panel.

**LAST INPUT** at the top shows the last thing any enabled device sent, such as
`Test Pad · CC 7 ch 1 · 64`. Use it to see whether a device is talking at all.

![The Control screen with a BCF2000 and a MIDI pad enabled, OSC on, and the bindings of the Mackie Control profile](images/control-screen.png)

*Two devices are enabled: the BCF2000 uses the Mackie Control profile, shown on the right, and the
pad its own mapping. OSC is on and has heard one client.*

A device you plug in for the first time is listed **Disabled** and does nothing. Tick **On** to use
it. It then gets the mapping made for it when there is one (a Mackie Control surface gets the
**Mackie Control** profile), or an empty mapping you fill by Learn. CMDMX remembers this per
device name, so the next time it is plugged in it works straight away.

When a device is unplugged it goes **Missing** with one warning, and keeps its mapping. Plug it in
again and it is back within two seconds, with its motor faders and lights up to date.

What you were holding on it lets go: a Flash, a Swop or DBO ends as if you took your finger off, so after a held DBO the
light comes back. The same happens when you turn the device off or give it another mapping. A **Toggle** button and a
Latch stay on; the toggle's next press switches it off. What someone also holds on the screen or on another device
stays. A controller behind a MIDI interface is never seen to go. A Mackie Control surface there lets go when it powers on
again; with any other controller, press and release the button again.

The **Control** dot in the status bar shows the worst state of the enabled devices and OSC. It is
amber when something is missing or busy; hover over it to see which. A click on it opens the Control screen.

## Mappings

A mapping is a named list of bindings, each one input on a device bound to one action. The
mapping list at the top of the Bindings panel holds:

- **Profiles**, marked `(profile)`, which come with the app. They cannot be changed. Editing a
  binding in one saves your own copy, which then takes its place.
- **Your mappings**, made by Learn or with **New**. **New** asks for a name and a device pattern:
  the name of the device, or a pattern with `*` (a `*` alone matches any device).

Mappings belong to the Mac, not to the show: opening another show keeps them. **Export** saves the
mapping shown as a `.json` file and **Import** reads one back, so you can take your mappings to
another Mac. Importing a mapping with a name that already exists asks before replacing it.
**Delete** asks for a second click.

Beside the mapping list, the **Device** field shows the mapping's device pattern; type a new one and press Return
to change which devices it is for. Several patterns are separated by `|` (`*BCF2000*|*X-Touch*`). **Duplicate…**
saves a copy under a new name, also of a profile, so you can start from one and change it. **Rename…** gives one of
your mappings a new name; the devices that use it keep using it. A profile's device pattern cannot be changed and a
profile cannot be renamed: duplicate it first. A name that is already in use is refused with a message.

## Learn

Learn binds the next control you move to an action. There are two ways to start it.

From the Bindings panel:

1. Type an action at the bottom of the panel, for example `fader 1` (see [Actions](#actions)).
2. Click **Learn**.
3. Move the control on the device. The message zone says, for example,
   `Learned: Test Pad CC 7 ch 1 → fader 1`, and the binding appears in the table.

From the main screen, which is quicker for many controls:

1. On the Control screen, click **Learn mode**. The status bar shows **LEARN**.
2. Go to the main screen and click the control you want to bind: a fader, a handle button, a key
   in the Go block, a page button, the GM or a programmer key. It does not act; the message zone
   says `Move a control for fader 3 … (Esc cancels)`.
3. Move the hardware control. CMDMX learns it and stays in Learn mode, so you can click the next
   control on the screen.
4. Press Esc, or click **LEARN** in the status bar, to stop.

A few rules make Learn safe to use:

- A fader or knob has to move a few steps before it is learned, so a control that jitters does not
  get bound by accident. A button is learned on the first press.
- One input does one action in a mapping. Learning an input that is already bound replaces the old
  binding and says what it was, for example `CC 7 was fader 2`. One action may have several inputs.
- Learn guesses what the input is (a button, a fader, a 14-bit fader, an endless encoder) and
  sets the options to match. You can change them in the table.
- **Learn** on a row of the table arms Learn for that row's action, to bind one more control to
  it. The row itself stays; remove it if you no longer want it.

## Binding options

Each row of the Bindings table can be edited in place. Type in a field and press Return; a value
the engine does not accept is refused with a message and the field goes back.

- **Action**: what the input does. **Remove** deletes the row after a second click.
- **Pickup** or **Jump**, for faders without a motor. With **Pickup**, a fader that is not where
  the level is does nothing until you move it through the level (or within 2 % of it); then it
  follows. This stops the level jumping after a page change or when someone moved it on the screen.
  With **Jump**, every move sets the level at once. Motor faders always follow the level and never
  need pickup.
- **Inv**: turns the control around (up is down).
- **Mode**: **Momentary** passes press and release on as they are. **Toggle** turns each press into
  on, then off, which is useful for DBO or a Flash button you want to latch.
- **Encoding**: for endless encoders, the way the device counts steps (**Sign magnitude**,
  **Two's complement** or **Binary offset**). If a knob turns the wrong way or jumps, try another.
- **Min** and **Max**: the part of the input's travel that is used. Values outside are clamped.
- **FB**: send feedback back to the control (a motor fader's position, an LED, a value on a
  tablet). On by default.
- **On** and **Off**: the values sent to light or dim an LED (127 and 0 by default). On pad
  controllers the value often picks the colour.
- **Page**: the deck page of a Stream Deck key (see [Stream Deck](#stream-deck)).

When a control's kind does not match its action, CMDMX converts: a fader on a button action
presses above half way and releases below it, and a button on a fader action sends full while held
and zero on release, which makes a quick bump.

## Actions

An action is a short text. These are the actions you can bind:

| Action | What it does |
| --- | --- |
| `fader 3` | the fader of slot 3 on the current page |
| `fader 2.3` | the fader of slot 3 on page 2, whatever page is shown |
| `playback 12 level` | the level of playback 12, wherever it is |
| `upper 3`, `lower 3` | the upper or lower button of slot 3 |
| `go`, `back`, `stop`, `release`, `tap` | on the connected cue list; `go 3` acts on slot 3, `go playback 12` on playback 12 |
| `release all`, `release page` | releases every running playback, or those on the page shown |
| `page next`, `page prev`, `page 4` | the page |
| `gm` | the Grand Master |
| `dbo` | DBO while held (use **Toggle** mode to latch it) |
| `key clear`, `key locate`, `key highlight`, `key rem_dim`, `key undo`, `key redo`, `key all`, `key step_next`, `key step_prev` | the programmer keys |
| `keypad 1`, `keypad @`, `keypad Thro`, `keypad Enter`, `keypad Exit`, … | a key of the on-screen keypad, into the app's command line (see [Programming from a surface](#programming-from-a-surface)) |
| `key record`, `key update`, `key include`, `key delete`, `key copy`, `key move`, `key legend`, `key options`, `key release` | the function buttons Record, Update, Include, Delete, Copy, Move, Set Legend, Options and Release of the app; lit while that one is armed |
| `key lock` | locks the console with the code saved on this Mac (see [Locking the console](running.md#locking-the-console)); lit while locked. A surface never unlocks |
| `wheel 2` | the second wheel of the attribute group that is open |
| `speed`, `xfade` | an encoder that turns the connected chase's tempo (1 BPM per detent, to the BPM master it follows) or crossfade (1 % per detent); `speed 3` and `xfade playback 12` as with `go`. Refused on a cue list |
| `direction forward`, `direction backward`, `direction bounce`, `direction random` | sets the connected chase's direction; `direction bounce 3` and `direction random playback 12` as with `go` |
| `attribute_group C` | opens an attribute group (`I P C G B E S FX`) |
| `fan`, `fan line`, `fan mirror`, `fan wings`, `fan arrow`, `fan off` | Fan on and off, or with a curve |
| `group 3`, `palette 12` | selects the group, or applies the palette |
| `channel next`, `channel prev` | moves the fader window of a Mackie Control surface |
| `deck page next`, `deck page prev`, `deck page 2` | the page of the Stream Deck that sent it |

An action that is not on this list is refused, for example `unknown action "fader x"`.

Actions that follow the page (`fader 3`, `upper 3`) are the usual choice: the surface plays
whatever page you are on, and motor faders and lights follow when you change page. An empty slot
sends its fader to zero and its lights off.

### A binding to a group, palette or playback that moved or went

A binding names a group, palette or playback by number (`group 5`, `palette 12`, `go playback 4`, `fader 2.3`), and
it keeps that number: a Move or Delete never rewrites it. Mappings belong to this Mac and serve every show opened on it,
so a binding that is wrong for one show may be right for the next. CMDMX says so instead:

- A Delete names the controls before you confirm: "BCF2000 Note 32 ch 1 and deck key 1/3 say group 5 and will do
  nothing."
- After a Move of a group or a playback: "Group 5 is now 9. BCF2000 Note 32 ch 1 still says group 5." A palette keeps
  its number when it moves, so its bindings go with it. A playback moved to another handle keeps its id, so
  `playback 4 level` follows it; `fader 2.3` does not.
- On the Control screen a binding whose group, palette or playback does not exist, or whose `page.slot` is empty, is
  amber and reads "nothing at group 5", for MIDI, OSC and Stream Deck keys alike. Pressing it does nothing, with no
  warning, as on an empty slot. Learn or edit it to put it right.

## Programming from a surface

While the CMDMX app is open, a surface programs the way the screen does, on the same command line:

- A `keypad` key goes into the app's command line, as the on-screen key would. While the line holds
  a key from a surface it says where it came from: `BCF2000 › 1 Thro 4 @`. The Mac keys and the
  on-screen keypad add to the same line, and **Enter** on any of them runs it. `keypad Exit` is the
  keypad's **Exit**: it empties the line and disarms Record or a function.
- A `key record`, `key copy`, … arms that function button in the app, as a click would. Its lamp
  or deck key is lit while the function is armed, whoever armed it.
- While Record or a function is armed, a surface's `upper`, `lower`, `group` or `palette` press is
  the target: it is a tap on that handle, group or palette, whether or not its window is on show.
  So **Record** on the surface, then a button of a fader strip, records onto that handle. Faders,
  Go, Back, the GM and DBO keep working as always.

Without the app open the surface works on its own: the keypad keys build a line in the engine
that **Enter** runs and `keypad Exit` empties, and a function key is refused with a message such
as `Record on BCF2000 needs the CMDMX app`. While the console is locked, surfaces do nothing.

No profile binds these keys: bind them by Learn, or on a Stream Deck through the key's right-click
menu, **Action ▸ Programming**.

## Mackie Control surfaces

A surface in Mackie Control mode, such as the Behringer BCF2000 or an X-Touch, gets the
**Mackie Control** profile when you enable it. On the BCF2000, hold the second button from the
left in the top row while you switch it on, until the display shows `NC C`. On a Mac with Apple
silicon the BCF2000's USB output may not work: connect it with MIDI cables through a USB-MIDI
interface and set its global setup to `S-4`. Behind an interface it carries the interface's name
(`H4MIDI-WC Port 1`), so its name finds no profile and it gets an empty mapping. When the surface is
switched on it says it is a Mackie Control surface, and CMDMX then gives it the profile, with the
notice `H4MIDI-WC Port 1: a Mackie Control surface, profile Mackie Control`. A device whose mapping
you chose on the Control screen, or that has bindings, keeps its mapping. The profile binds:

- faders 1 to 8 to the slots of the current page, with the motors following the levels; a
  master fader, where the surface has one, to the GM;
- the **REC** and **MUTE** rows to the upper buttons and the **SELECT** row to the lower buttons,
  each with its own lamp (the BCF2000's top row sends the MUTE notes);
- the encoders to the wheels, with the LED ring showing the wheel's value, and a push on the first
  encoder to the next fixture in the selection;
- **Bank ◀ ▶** to the previous and next page, and **Channel ◀ ▶** to the fader window;
- the transport keys **Play**, **Stop** and **Rewind** to Go, Stop and Back.

While you hold a motor fader it does not fight your hand. When you let go it settles where the
engine has the level, so a move that was refused springs back. The BCF2000 has no touch sensor, so
it cannot tell that a fader is held still: its motor follows the engine as soon as you stop moving.
Switched off and on, a Mackie Control surface gets its motors and lamps up to date again, also when it
is connected with MIDI cables.

**The fader window.** A surface with 8 faders shows 8 slots at a time, starting at slot 1. With
more faders per page than the surface has, **Channel ▶** shows the next slots; faders past the end
of the page go to zero and do nothing. A page change always starts at slot 1 again. An extender
adds 8 faders: the units count up in the order of the device table, which you change with the
**▲ ▼** arrows in the **Order** column.

**Slots 9 and up on a BCF2000.** The BCF2000 has no **Channel ◀ ▶** buttons. With more than 8
faders per page, give two of its free buttons the fader window yourself: select the **Mackie
Control** profile, click **Duplicate…** and name the copy, select the BCF2000 and choose the copy as
its mapping. Then in the copy click **Learn** on `channel next`, press the first button, and do the
same for `channel prev` with the second. The profile itself stays as it is.

The X-Touch and iCON names are in the profile but have not been tested with it yet. Other MIDI
controllers are set up by Learn.

### Unfold on a surface

While a cue list or chase is unfolded, the faders of every surface show its cues instead of the
page's playbacks: fader 1 is the first cue, fader 2 the second, and the fader after the last cue
is the append slot. The motors go to each cue's level and the lamps of the buttons light while a
cue is up. A fader plays its cue with the cue's times, beside the list, without moving the list's
current cue; either button flashes the cue. **Bank ◀ ▶** (or any `page` binding) moves through the
cue pages, eight cues at a time with eight faders. The append slot and the faders after it do
nothing. When Unfold is left, every cue still up is pulled down and released, and the motors go
back to the playbacks of the page you were on.

## OSC

OSC lets a tablet or another program control CMDMX over the network. It is off until you turn it
on in the **OSC** panel of the Control screen:

- **Enabled**: on or off.
- **Port**: where CMDMX listens, 8000 by default, on every network interface of the Mac.
- **Feedback**: the port CMDMX sends values back to, 9000 by default.
- **Allow**: leave it empty to accept any sender, or list IP addresses or subnets to accept only
  those.
- **Clients**: extra `host:port` addresses that always get feedback.
- **Mapping**: the mapping for addresses you learn (see below).

Below the settings, the panel lists the clients it has heard and how long ago. Every sender heard
in the last ten minutes gets feedback on its own IP address at the feedback port. If the port
cannot be opened (another program has it), the panel shows the error in amber and the console
keeps running.

CMDMX understands its own addresses under `/cmdmx` out of the box, for faders, buttons, Go, pages,
the GM, DBO, the keys, the keypad and the wheels. They are listed in the
[Reference](reference.md#osc-addresses).

You can also use a layout made for another program. Arm Learn with an action and send the address
from the tablet: `Learned: OSC /1/fader1 → fader 1`. The binding goes into the OSC mapping and the
control gets its feedback on the same address. The `/cmdmx` addresses keep working next to it.

## The TouchOSC layout

CMDMX comes with a layout for TouchOSC (the first version, "Mk1") on an iPad held landscape. It is
the file `touchosc/CMDMX.touchosc` in the
[CMDMX repository](https://github.com/Aottens/CMDMX/tree/main/touchosc), with a short README on
loading it. It has:

- a strip per fader: the name its strip shows on the Mac, upper button, fader and lower button;
- along the top, page ◀ and ▶ with the page number and name, and the last message;
- on the right, the current cue in large green text, the next cue small and grey after `Next:`, a
  large **GO**, **BACK**, **STOP**, **DBO** and a **GM** fader.

While a cue list is unfolded, the strips show its cues as on a Mackie Control surface (above), and
the page number reads `Q1`, `Q2` … for the cue page.

DBO on the tablet is a toggle: tap once for blackout, again to come back. The layout has 8 fader
strips. For a show with another number of faders per page, run `python3 touchosc/generate.py
--faders 10` (with your number) to make a layout to match.

To connect it:

1. Turn on OSC in the Control screen.
2. In TouchOSC, under **Connections › OSC**, set **Host** to the Mac's IP address, the outgoing
   port to `8000` and the incoming port to `9000`.
3. Move a fader on the tablet. It moves on the screen, and the tablet's legends fill in.

## Stream Deck

CMDMX drives an Elgato Stream Deck itself, over USB. You do not need the Elgato app, a plugin or a
driver; in fact, quit the Elgato app, because only one program can use the deck at a time.

1. Plug in the deck. It is listed in the device table by model and the last four characters of its
   serial number, for example `Stream Deck Original (8715)`, and is **Disabled**. CMDMX leaves it
   alone while it is disabled, so another program can still use it.
2. Tick **On**. The keys light up with a ready-made mapping: the first keys are the upper buttons of
   the slots, and the last three are page ◀, page ▶ and Go (on a small deck, the last key is Go).
3. If another program holds the deck, it is **Busy**. CMDMX tries again every two seconds and takes
   it as soon as it is free.

Unticking **On** blanks the keys and lets go of the deck at once.

**What a key shows.** A playback key shows its legend, what its button does (`Flash`, `Swop`,
`Go`, …) and a bar along the top in the playback's halo colour that fills with its level. A key is
bright while its playback is up and dimmed while it is down, and inverted while you hold a Flash on
it. A key fixed to one page shows a small lock. Other keys show a short name, such as `Go`,
`Page 2` or `Clear`; a group or palette key shows its name. An empty slot or a key with nothing
bound is black. The deck draws ◀ and ← in a label as `<`, ▶ and → as `>`, and leaves out any other
character its font has no shape for.

### Setting up the keys

Click the deck in the device table. The Control screen then shows the deck as it looks, with its
keys drawn as on the hardware, the **Brightness** and the **Deck page**. **‹ Devices** (or Esc)
brings the device table back.

- **Drag** onto a key: a playback handle (the key becomes that slot's upper button and follows the
  page; hold ⌥ while dropping to fix it to the playback you drag, on every page), a key of the Go
  block, a page button or the GM. Drag a key onto another key to move it; when that key is bound too,
  the two swap. Dropping on a bound key replaces it and says what it was.
- **Right-click** a key for its menu: **Action** (pick an action, or a deck page), **Group** and
  **Palette** (the groups and palettes of the show), **Edit action…** to type one, **Label…** to
  give it your own text, **Colour** for its bar, **Copy to…**, **Move to…** and **Remove**. Choosing a new action
  drops the old label and colour. **Remove** asks before it removes the key.
- **Copy to…** and **Move to…** pick the key up: it gets a blue outline and the message line says
  `Pick a key for Group 3`. Switch the deck page if you like, then click the key where it should go, on any page.
  A move onto a bound key swaps the two; a copy onto a bound key is refused (`key 5 is in use`), so pick an empty
  one. Click the key itself or press Esc to put it down.
- **Learn**: in Learn mode, click a control on the main screen, then press the key on the deck or
  click it on the screen.

**Deck pages.** A deck can have more pages than one. The **Deck page** selector picks the page
the deck and the screen show; **+** adds an empty page, which becomes real once you bind a key on
it. Bind keys to `deck page 2` and back to `deck page 1` to make a folder. The deck page is the
deck's own and does not change the console page. Right-click a page button for **Clear page…**, which asks first
(`Clear page 2? It holds 9 keys.`) and then empties that page of the deck in one go; MIDI and OSC bindings in the
same mapping stay.

The Stream Deck Original is the model CMDMX has been tested with. The MK.2, Mini, XL, Neo, + and
Pedal are listed as `untested` but work the same way. The dials and touch strip of the Stream Deck
+ and the touch keys and info screen of the Neo are not drawn on the screen yet.

Next: [Shows and files](shows.md).
