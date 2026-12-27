# Easy mode

Not everyone who runs the lights is a lighting operator. Easy mode lets you, the lighting designer, prepare a screen
of a few large buttons for the looks of the evening, a cue list's Go, perhaps a master and blackout, and hand the Mac
to someone else. They see only those buttons: no programmer, no windows, no pages, nothing to break. It is the same
show and the same engine; only the screen is different.

The same view also runs in a browser on an iPad or another tablet: see [Easy on a tablet](easy-tablet.md).

Easy exists only in a show that has an *Easy view*. A show without one shows no Easy button, no menu item and no
question at launch.

## Building the view

Click **Easy** in the rail, or pick **Console › Edit Easy View…**. The Easy editor is there in every show, so you can
build the first view in it.

A view has up to 8 **sections**, each with a name and a grid of equal **tiles**: up to 24 in a section and 48 in all.
**Add section** adds one; rename it in its name field, move it up or down, or delete it.

Click a section to add to it, then pick from the list beside it:

- **A playback** (its handle, legend and kind are listed): a cue list or chase comes in as a **list** tile with Go and
  Back and its current and next cue; a group master as a **fader** tile; anything else as a **look** tile, which turns
  the playback on or off.
- **Grand Master**: a level bar for the Grand Master.
- **Blackout**: turns blackout on and off.

**Add page** adds a tile for every playback on the page you pick, in slot order, the same way. Drag a tile to move it
within its section or to another one.

Click a tile to change it: its **legend** (up to 24 characters; left empty it shows the playback's legend), its
**kind** (look, list for a cue list or chase, or fader), and for a fader or the Grand Master its **max**, the highest
level the bar can reach (1 to 100 %). A level set elsewhere above the max stays until the bar is moved. **Delete**
takes the tile out. Deleting a playback takes its tiles with it; its section stays, so you see where it was.

Every change is one step in the show, so ⌘Z takes it back, and a second Mac sees it at once.

### One look at a time

Turn on **Solo** for a section and a look turned on there turns the other looks of that section off, so one look of
the section is on at a time. Playback groups keep working beside it. A playback that only
[dips](effects.md#effects-that-dip) leaves the looks up, since it dips one of them; a look turned on puts it out.

### Fades

A look tile moves its playback's fader to full or to 0, so it fades as the playback's fader mode and times say
([Times and fader modes](playbacks.md#times-and-fader-modes)). In fader mode 0 a look goes out at once; set
**fader mode 1** and a fade out time in Playback Options for a soft fade out. A list tile's Go on a list whose fader is
at 0 runs the first cue and raises the fader, so the first Go is never dark.

### The Easy code

Type 1 to 8 digits and click **Set code**; **Clear code** removes it. The editor only says whether a code is set, it
never shows it. With a code, leaving Easy asks for it; without one, it only asks "Leave Easy?". The master code
`68340` always leaves Easy too, so a forgotten code never ends a show.

The code is an operational control, like the [console lock](running.md#locking-the-console): it keeps a volunteer on
their buttons. It does not protect the show file: anyone at the Mac can still copy or open the files in the Finder.

## Starting in Easy

When the show has an Easy view, the app asks at launch: **Easy** or **Regular**. The button chosen last on this Mac is
the default, so after a restart one press of Return goes back to where you were.

On a volunteer's Mac, tick **On this Mac, always start in Easy** in the editor. The app then skips the question and
opens in Easy, so a crash or restart never hands a volunteer the full console. When the console is locked at that
moment, the app opens Easy under the lock, so after the unlock the volunteer is in Easy. The box belongs to this Mac, not to the
show. **Try Easy** in the editor opens the Easy screen now, to see what a volunteer will see.

You can also enter Easy from Regular with **Easy** in the status bar, ⌘E or **Console › Easy Mode**.

## What a volunteer sees

The Easy screen fills the display. A thin bar on top shows the show name, the output dots (so they can see the console
is live), the clock and **Leave Easy**. Below it the sections, with their tiles:

- A **look** is outlined green with a green strip while it is on, amber while it fades in or out, and grey when it
  is off. A tap turns it on or off. **DIPS** in amber: it takes light away from the other looks
  (see [Effects that dip](effects.md#effects-that-dip)).
- A **list** shows its legend, the current cue in large type and the next one below it, a large **Go** and a **Back**.
  When its fader is below full it says so in amber.
- A **fader** or the **Grand Master** is a level bar to drag, with its max marked. **DIPS** in amber on a fader:
  it takes light away from the other looks.
- **Blackout** is amber while it is on.

That is all they can do. The Mac keyboard does nothing; the menu bar drops down when the pointer goes to the top, but
every item in it is grey except About, Quit and **Leave Easy…**; the window stays full screen with the display awake, and quitting refuses with "Leave Easy to quit.". Control surfaces keep working as you set them up, so
you can give a volunteer real faders, or fire playbacks from presentation software over MIDI. Entering or leaving Easy
never changes the output or the running playbacks.

The [console lock](running.md#locking-the-console) covers the Easy screen as it covers the console. On a
[second Mac](second-mac.md) you can edit the view while a volunteer runs Easy on the first: the tiles change live.

## Leaving

**Leave Easy**, on the Easy screen's bar or in the app menu, asks for the Easy code on a keypad (or "Leave Easy?" without one, with Cancel the default). A wrong code
says "Wrong code" and stays. The right code, or the master code, opens the console as it was.
