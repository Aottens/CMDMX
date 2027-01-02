# Running a show

This section covers the controls you use while the show is on: pages, the masters, undo, and what
CMDMX does when something goes wrong.

Taking over a show someone else made? Start with [Taking over a show](taking-over.md).

## Pages

The page buttons on the left of the playback area switch between the ten pages. The current page
is highlighted, and the strips show its handles.

- Changing the page never changes what is running. A playback that is up on page 1 keeps running
  while you look at page 2, and shows its level again when you go back.
- A green bar along the bottom of a page button says that a playback on that page is running or still
  releasing, so from page 2 you see that something on page 1 is up. Page Up and Page Down on the Mac keyboard go to
  the previous and next page.
- **Set Legend**, then a click on a page button, names the page (up to 32 characters). The name
  is shown next to the number.

![The Playbacks workspace during a show: page 1 named Service, four playbacks running, the Grand Master at 70 % and DBO on](images/running.png)

*Page 1 is named "Service". The Grand Master is at 70 % (amber), DBO is on (amber button and the
DBO tag in the status bar), and the group master on 1.8 is at 70 %.*

### Locking a handle to every page

The **Handle** tab of Playback Options sets how a playback shows across pages:

- **Unlocked** (the default): only on its own page.
- **Locked**: at its slot on every page. A playback stored at that slot on another page cannot be
  reached while the lock is there. Two locked playbacks on one slot are refused.
- **Transparent lock**: at its slot on every page where that slot is empty.

Away from its own page, a locked strip shows a lock and `page 2`. Lock the front spots on slot 8
and you can take them out for a video from any page.

## Active playbacks

The **Active playbacks** window, in the **Playbacks** workspace (F4), lists every playback that is
running or releasing, in the order they started: handle, legend, level, state and attribute
groups. The title says how many are running. A tap on a row releases that playback (see
[Release](playbacks.md#release)). It is the quickest way to find and stop something you cannot see
on the current page.

Group masters that hold their group down (see [Group masters](#group-masters)) follow the running
playbacks, in amber: handle, legend and `GRP · 0 %`, or `LOCKED 0 %` while disabled. A master is
never released: a tap on its row goes to its page, so its strip is under your hand.

## Views: Intensity, Grid and DMX

**Views** on the rail opens a screen that shows what leaves the console right now, with masters, the Grand Master,
DBO and effects in. The playbacks and the status bar stay, so you can run the show and watch. It has three tabs:

- **Intensity**: a block per fixture with its number, name, intensity in % and a bar, and what gives it
  (`Dienst · Q4`, `Programmer`, `Master Zaal 0 %`). A `=` in magenta means the intensity tracks from an earlier
  cue, and the label then names the cue that stored it: after GO to Q2, a value tracked from Q1 shows `Dienst · Q1`,
  and Fixture info says "tracked from Q1". A `~` in amber means an effect moves it. The block's top is blue when the
  fixture is selected, red when it is in the programmer.
- **Grid**: a row per fixture (an unfolded cell under it), a column per attribute. **I P C G B E S FX** choose the
  attribute group. **Palettes** shows a value from a palette as the palette's legend, once for the whole group
  when all its values come from one palette (`■ Warm`). **Sources** shows in each cell what gives that value.
  The Grid only shows: set values in the Programmer or on the command line.
- **DMX**: the 512 channels of one line, as 0–255, exactly what is sent. Pick the line at the top. Each fixture's
  channels are tinted, with its number on its first channel. Tap a channel and the message line names the fixture
  and the attribute (`201 Par links: Red (channel 2 of 4)`).

In Intensity and Grid, **All**, **Stage** (above 0), **Programmer** and **Selected** filter the fixtures, and
**Find** narrows them by number, name or model; Return selects what it found. A tap on a block or a row selects
that fixture, as a tap on its fixture button does; a right-click opens [Fixture info](programming.md#fixture-info).
Parked fixtures are left out. The values follow the stage up to 25 times a second.

## Grand Master and DBO

The **GM** fader on the far right scales the intensity of everything: every playback, the
programmer and the group masters. It turns amber below 100 %, so a dim stage is explained. Like
every level bar it only moves when you drag it, so a stray click at a live moment does nothing.

**DBO** (dead black out) under it is a toggle. While it is on, all intensity is 0, the button is
amber and the status bar shows **DBO**. Colour, position and the rest do not change, so the rig
is ready when you switch it off again. DBO is always off when the engine starts. The GM and DBO
are the same on every page.

A lamp without a dimmer follows them in its light itself. A lamp that has to stay on, such as a house light, can be
[kept out of both](patching.md#keeping-a-lamp-out-of-blackout) in Patch.

## Group masters

A group master is a fader that controls the intensity of one group of fixtures, whatever brings
that intensity up: the programmer, single looks, cue lists or chases.

To make one:

1. Press **Record**.
2. Press the **Group Master** softkey.
3. Tap a group in the Groups window (see [Groups](programming.md#groups)).
4. Tap an empty handle.

The strip shows the group and what the master does, such as `GRP·SCALE 100%`. It starts at
the level where it changes nothing, so making a master never changes the stage. Its level is saved
with the show. Re-record the group and the master follows the new fixtures.

The **Group** field on the **Master** tab of its Playback Options points the master at another group. Level and mode
stay. A number that is no group goes back.

The **Master** tab of its Playback Options sets the **Mode**:

- **Scale** (the default): the fader scales the group's intensity. Full is unchanged, 0 is out.
  Pushed back up, the fixtures come back to whatever the playbacks have them at now. With a
  **Scale** of 200 % (up to 1000 %) the fader can lift them above their level: at 200 %, half way
  is unchanged.
- **HTP**: the fader is a floor. The group is at least as bright as the fader, so it works as a
  quick submaster without recording anything.
- **Limit**: the fader is a ceiling. Nothing can make the group brighter than the fader.
- **Take Over**: the fader does nothing until it passes a fixture's current intensity. Then that
  fixture's dimmer goes into the programmer and follows the fader from there.

**Disabled** locks the master at the level it had: fader moves and Flash are ignored, and the strip
shows `LOCKED` and the level in amber. When a master darkens or lights its group (Scale or Limit
below 100 %, HTP above 0), its level is amber too.

A master that holds its group down (Scale or Limit below full, also while disabled) is also seen
away from its page: the status bar shows an amber **GRP** tag, and a click on it lists the masters
in the message line, such as `Master Zaal (1.8) holds Group 3 at 0 %`. They are listed in
[Active playbacks](#active-playbacks) too. When a show opens, each one says so once in the message
line, so a show saved with a master at 0 does not open dark without a word.

Its lower button is **Flash**: the master is at full while you hold it. Group masters are never
released or stopped, and have no priority or release options.

## Speed masters

A speed master sets the tempo of the chases that follow it. Press **Record**, then the **BPM
Master** or **Rate Master** softkey: the master goes on the first empty handle of the current page
(**Size Master** makes a size master the same way).
When the page is full, the app says which page has room; change page and press the softkey again. Masters are numbered: BPM 1 to 8
and Rate 1 to 4. A chase follows one through its **Speed source** on the Chase tab (see
[Chases](playbacks.md#chases)).

- A **BPM master** holds a tempo. Its lower button is **Tap**: a tap on it sets the tempo and puts
  every running chase that follows it on the beat. Tap or type on a chase that follows it, and the
  master takes the tempo. The strip shows, for example, `BPM 1 · 120 ×1`. On its Master tab:
  - **Multiplier**: /4, /2, ×1, ×2 or ×4 on the tempo it gives its chases.
  - **Fader**: *None* (the default: the fader does nothing), *Bpm* (the fader sets the tempo, from
    0 to the **Fader maximum**, 240 BPM by default) or *Multiplier* (the fader picks the multiplier
    in five zones).
- A **Rate master** scales the speed of its chases with its fader. With the **Rate scale** at
  200 % (the default), half way is normal speed, full is twice as fast and 0 stops them. At 100 %
  full is normal speed. The strip shows the rate, for example `RATE 2 · ×1.0`.

If a chase follows a master that does not exist, it runs at its own BPM until you make one with
that number.

Effects follow speed masters too, through *Follows* in the Effect window or a playback's *Speed source*, and a **Size
master** sets the size of the shapes that follow it (see [Size masters](effects.md#size-masters)).

## The keyboard

**Keys** in the status bar lets the Mac keyboard drive the console. While it is on, **Space** is Go
and **Shift+Space** is Back on the connected list. While it is off, Space does nothing, so a stray
key never runs a cue. Space never acts while you are typing in a text field. Command-1 to
Command-5 switch workspaces whether Keys is on or not.

Titan's PC shortcuts work on the Option key (⌥) whether Keys is on or not, as long as you are not typing in a text
field and no sheet or lock is up. Each does what its button on the screen does, and a key held down counts once:

| Key | Does | Key | Does |
|---|---|---|---|
| ⌥C | Clear | ⌥⇧C | Copy |
| ⌥R | Record | ⌥⇧R | Release |
| ⌥U | Unfold | ⌥⇧U | Update |
| ⌥I | Include | ⌥D | Delete |
| ⌥M | Move | ⌥L | Locate |
| ⌥G | Go on the connected list | ⌥1 to ⌥7 | softkeys A to G |
| ⌥← and ⌥→ | Fix −1 and Fix +1 | ⌥↑ | All |
| ⌥↓ | Highlight | Page Up and Page Down | the previous and next page |

The **Console** menu in the menu bar lists them all with their keys, greyed where the screen has no such button
(on Patch or Show, say), so you can also pick them there. The softkey items carry what the softkey says now.

**Keypad** in the status bar shows or hides the keypad. On a window narrower than 1440 points, such as a
laptop screen, there is no room for both: the keypad then takes the place of the softkeys, and turning
**Keypad** off brings the softkeys back.

**Console** in the status bar puts the app full screen with the Dock and menu bar hidden.

**Easy** in the status bar, ⌘E or **Console › Easy Mode** shows the show's Easy view instead of the console: a few large
tiles for its looks, a cue list's Go and Back, capped faders and blackout, for someone who is not a lighting operator.
They appear only when the show has an Easy view (the Demo show has one), and then the app asks at launch whether to start
in **Easy** or **Regular**, with the last choice on Return. In Easy the keyboard and the menus do nothing and quitting
refuses. **Leave Easy** asks the Easy code, if the view has one, or the master code `68340`; output and running
playbacks never change by entering or leaving. Building the view, and starting a volunteer's Mac in Easy, are in
[Easy mode](easy.md).

## Locking the console

**Lock** in the status bar, ⌘L, or **Lock** on the softkeys of the Main context (nothing selected) keeps fingers off the console while the show runs
or while you step away. The button and ⌘L work from every screen, also with **Keys** off. It asks for a code. Type digits on the keypad or the Mac keyboard and press **Enter**. You
can also press Enter with no digits, then Enter alone unlocks. **Cancel** or Escape leaves it unlocked.

While locked, a cover hides everything below the status bar. It shows "Locked", the show name, the clock and a keypad.
The status bar stays so you can read the state of the outputs, but its buttons do nothing.

- **Keeps running:** DMX output, the playbacks and fades that are running, chases, effects and autosave.
- **Stops working:** every button and fader in the app, the Mac keyboard's shortcuts, and all input from MIDI,
  OSC and Stream Deck. Feedback to those surfaces keeps running. After the unlock a fader without motor picks up
  when it reaches the level again, and a motor fader follows the engine's level.
- **Letting go still lets go:** a Flash, a Swop or a momentary DBO you are holding when the lock comes stays on, so the
  stage does not change by locking, and it ends when you let go, from the app, MIDI, OSC or a Stream Deck. Holding Flash
  or Swop with the mouse, it ends at the moment the cover comes. A mouse still down after the unlock can bring it on again,
  and letting go ends it. A latched Flash or a DBO that was toggled on stays on.

To unlock, type the code and press **Enter**. A wrong code shows "Wrong code" and the console stays locked.

**Locking from a surface.** A `key lock` on a MIDI or OSC surface or a Stream Deck locks at once, without a
prompt, with the code saved on this Mac (see [Control surfaces](controls.md#actions)). To save one, tick **Save as
this console's code** in the Lock prompt before you press **Enter**: the console locks and the code is kept for the
surfaces. While a code is saved the prompt says "A code is saved for surfaces", with **Forget** to remove it. Without a
saved code the key is refused with "Save a lock code first". A surface never unlocks: type the code on the Mac, or
the master code below. The saved code belongs to this Mac, not to the show, so it stays when you open another show.

**The master code `68340` always unlocks**, so a forgotten code never ends a show. It is printed here on purpose, so
anyone who reads this manual can unlock the console. The lock is an operational control against accidents and
casual fingers. It does not protect the show file: anyone at the Mac can still copy or open the files in the
Finder.

Quitting while locked does not ask: the cover says "The console is locked. Unlock it to quit." Unlock first and
the usual quit question comes. If the engine is offline nothing can unlock, so quitting asks as usual. Force Quit
always works and does not stop the engine.

The lock lives in the engine and is not saved. If the app restarts, the cover comes back. If the engine restarts,
the console is unlocked.

## Undo

Command-Z undoes the last edit and Shift-Command-Z redoes it; the **Undo** softkey shows what it
will undo. Recording, editing, deleting and patching can all be undone (see
[Undo](programming.md#undo)). Running the show cannot: Go, Back, faders, Flash, the page, the GM
and DBO are not undo steps, so an undo during a show never changes what is running.

An undo can still take away or renumber the cue a running list stands on, for example a Renumber or a
Move of cues undone. The list then stays on that cue under its old number, or, when the cue is gone, on
the nearest cue below it. The stage does not change, the Go block shows the new current cue, and Go
goes on from there.

The engine keeps the last 100 steps. The history is shared by everything connected to the engine
and is gone when the engine restarts.

When the app opens on an engine that already has a history, the last step was done before this app was
there, perhaps by the last operator. Until you make an edit yourself, the softkey reads **Undo (earlier)**
with the step's name, and Undo or Command-Z asks first: "Undo Edit cue, done before this app opened? Undo
again to go ahead". A second Undo does it. After your first edit, Undo works at once again.

Until that first edit, it asks the same way when somebody else made the step while your app was open, and then
says who: "done on the other Mac", "done on a phone or tablet", "done by the assistant", "done from a surface", or
"done outside this app" for CMDMXVIZ on the same Mac. The softkey then reads **Undo** without "(earlier)".

## Help

The **Help** function key, *Help › CMDMX Manual* and ⌘? open this manual in your browser. It is the
copy inside the app, the one for your version, so it works without internet. A build you made
yourself has no copy and opens the website instead. Help changes nothing on stage, and what is armed
stays armed. While the console is locked it does nothing.

## When something goes wrong

CMDMX is built to keep the light on.

- **The app crashes or hangs:** the engine keeps running and keeps sending DMX. Open the app
  again and it reconnects.
- **Quitting by accident:** quitting always asks first, with Cancel as the default button, whether
  Console is on or not: Command-Q, the app menu, the window's close button, even a logout (a [locked console](#locking-the-console) refuses instead). Force Quit
  does not ask, and it does not stop the engine: DMX keeps flowing. Open the app again and it reconnects.
- **The engine stops unexpectedly:** the status bar says "Engine exited, restarting" and the app starts it again
  after 2 seconds, also after you reopened the app following a crash. Once the engine is really back it says "Engine restarted: Demo is back,
  nothing is running", with the name of your show: the saved show is loaded, but no playback runs and the stage has changed, so start your look again.
  The line goes at your next command and stays in [Messages](reference.md).
  Messages also gets a red line that says why: "Engine stopped (code 101): …" with the engine's own last words from
  its log, the panic line when it panicked. Send that line along when you report the problem.
- **The engine keeps failing:** the app waits longer each time, up to 30 seconds, and never gives up while it is open.
  From the third failure in a row the status bar says "Engine does not start (code N), trying every 30 s", with the place of the log.
- **The Mac stays awake:** while the engine runs, with or without the app, the Mac does not go to sleep
  by itself, because a sleeping Mac sends no DMX. If macOS refuses this, you get one warning
  and the engine keeps running: set the Mac's sleep setting by hand then. While **Console** is on the
  display stays on as well; outside Console it follows the Mac's setting and output carries on.
- **What does not keep the Mac awake:** closing the lid without an external display, Sleep in the Apple
  menu, the power button and an empty battery. A sleeping Mac sends no DMX, so do not close the lid during
  a show and keep a laptop on mains. On wake, output returns by itself without any action.
- **An output fails** (a network error, the USB interface unplugged): the engine keeps the last
  good frame, keeps running and warns once. The output row on the **Output** screen and its dot
  in the status bar show the state. A USB interface that comes back is picked up again within a
  second, without a restart.
- **A command cannot be done:** it is refused with a message and nothing changes. No command can
  stop the engine or its output.
- **Autosave:** the show is saved a few seconds after each change. The engine writes a new file
  first and swaps it in, so the show file on disk is always complete. If saving fails (a full
  disk, no permission), the engine keeps running, warns, and tries again every few seconds. It
  tells you when saving works again. The status bar shows the show's name and how long ago it was
  saved.
- **The Mac or the engine crashes while saving:** the next start finds the half-finished save and
  uses it when it is complete, with a warning.
- **A show from an older version** is updated when it opens. The original is kept next to it as a
  `.bak` file first.
- **Falling back to another program:** quitting CMDMX stops the engine and frees the USB
  interface, so a backup lighting program on the same Mac can take it over.

Next: [Control surfaces](controls.md).
