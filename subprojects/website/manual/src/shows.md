# Shows and files

A show is one file that holds everything you programmed. CMDMX saves it by itself, so there is no
Save button to forget. This section explains where shows live, how to switch between them, and how
to keep a copy or take one to another Mac.

## Where shows live

Shows are kept in `~/Documents/CMDMX/Shows/`, the *CMDMX* folder in your Documents. A show named
*Sunday service* is the file `Sunday service.cmdmx.json`. The folder is made the first time the
engine starts, and you can open it in Finder like any other folder.

A show name is 1 to 64 characters long, may not contain `/` or `:`, and may not start with a dot.
Two shows cannot have names that differ only in capitals.

When the engine starts, it opens the show that was open last. If that show is gone, it opens
*Demo*, a built-in rig for trying things out, and makes it when it does not exist.

## The Show screen

Open **Show** in the rail, press the **Disk** function key, or choose **File › Open…** or **File › Save As…**: all
four open this screen, where you pick the show or type the new name.

![The Show screen: the open show Sunday service, saved 18 seconds ago, and the list of three shows with their modified times](images/show-screen.png)

*The open show is named at the top left, with how long ago it was saved. The list on the right
holds every show in the shows folder; the open one is marked `open`.*

- **Open**: select a show in the list, then click **Open**. The button asks once more
  (`Confirm open Rehearsal — output changes now`), because the stage changes to that show. Click
  it again to open it.
- **Keep this Mac's output**: on by default, under **Open**. The show opens with the outputs that
  are running now (the nodes of the **Output** screen), not the ones saved in the show, and the
  show saves them from then on. This is what you want when a show comes from another Mac: the
  venue's Mac keeps sending to its own USB interface. Untick it to use the outputs saved in the
  show. The app remembers your choice.
- **New**: type a name, choose what the new show keeps, and click **New**, then confirm.
  - **Patch, groups and palettes** (the default): next week's show. The fixtures, groups and
    palettes stay; playbacks, cue lists, masters and page names start empty, and so does Undo. The
    button says so before you confirm (`New Sunday 16 Nov — playbacks and cue lists start empty`).
  - **The patch**: the fixtures with their numbers, names, addresses, modes and parked state, and
    the settings. Groups, palettes, playbacks and masters start empty.
  - **Empty**: no fixtures, groups or playbacks, and the default settings.

  A new show always keeps the outputs that are running now, so it sends to the same interface at
  once. The old show stays as it was, so you can go back to it.
- **Save As**: type a name and click **Save As**. The show is saved under the new name and you go
  on working in the copy. Nothing on stage changes, so it does not ask.
- **Save Copy**: type a name and click **Save Copy**. A copy is saved under that name and you stay
  in the show you have open, with its Undo. Use it before you try something out.

Both take the show's 3D stage along: its stage file (`<show name>.mvr`, see *The visualiser*) is copied
to the new name.

Before you switch, the current show is saved. A name that is taken, a show that does not exist or
a show that is already open is refused with a message, and the current show keeps running.

A show selected in the list has four more buttons:

- **Rename**: type the new name in the field next to it and click **Rename**. The file gets the new
  name, and so do its `.bak` and its stage file (`.mvr`) if it has them. Renaming the open show first saves it; you go on
  working in it under the new name, with its Undo.
- **Delete**: click **Delete**, then confirm (`Delete Old rig — it goes to the Trash`). The show
  goes to the Trash with its stage file, so you can still drag it back from there in Finder. The open show cannot be
  deleted: open another show first.
- **Show in Finder**: opens the shows folder in Finder with the show's file selected.
- **Merge…**: takes groups, palettes and playbacks from that show into the one you have open. See
  below. It is off for the open show itself.

## Merge from another show

Use **Merge…** to bring looks from another show into this one: the cue list you made for Easter, the
palettes of last year's show. Select that show in the list and click **Merge…**. The other show is
read, not opened: nothing on stage changes and its file stays as it was.

The sheet has four tabs:

- **Groups**, **Palettes** and **Playbacks**: tick what you want to take. A playback can be a
  memory, a cue list, a chase or a master.
- **Fixtures**: each fixture of the other show and the fixture of this show it lands on. CMDMX
  proposes the fixture with the same number when it is the same kind of lamp. Type another number to
  change it, or clear the field to leave that fixture out. A fixture with no target is amber.

Each time you tick something or change a target, the bottom of the sheet shows what the merge will
do: where each group, palette and playback lands, which palettes and groups come along because a cue
uses them (*brought along*), and which fixtures and how many values are left out. Nothing is ever
put on top of what this show has: a number or handle that is taken moves to the first free one. A
palette or group that this show already has, the same and on the same fixtures, is used as it is.

Click **Merge** to do it. The sheet closes and a message says what came in, for example `Merged
from Sunday 9 Nov: 2 playbacks, 5 palettes, 1 group; 3 fixtures not in this show, 12 values left out`.
Merged playbacks arrive off. One **Undo** takes the whole merge back. If CMDMX refuses (a target that
is not the same kind of lamp, no free handle left, the console locked), the reason shows in the sheet
and nothing changes.

The merge never patches a fixture or adds a profile: patch the fixtures first if you want their
values too.

## A report of the show

Click **Report** under the open show's name to get the show on paper. CMDMX writes one page with
four tables and opens it in your web browser:

- **Fixtures**: number, name, profile, mode, universe and address, and whether it is parked;
- **Groups**: number, legend and the fixture numbers in the group's order;
- **Palettes**: number, legend, kind (colour, position or beam), how many fixtures it holds (or
  *global* or *by type*) and the attribute groups in it;
- **Playbacks**: page, handle, legend and kind, and for a cue list or chase each cue with its
  number, legend, fade in, fade out and delay.

The show's name and the time are at the top. Print it from the browser (**File › Print**) on A4,
or choose **Save as PDF** there. The file stays in the *Reports* folder next to your shows, named
after the show and the minute, for example `Sunday 2026-11-15 0930.html`. The report only reads the
show: it changes nothing on stage. If the file cannot be written, a message says why.

## What a show holds

A show holds what you programmed and expect back after a restart:

- the settings (such as the number of faders per page);
- the fixture profiles it uses, so the show opens on a Mac that does not have them;
- the patch, groups and palettes;
- the playbacks, cue lists, chases and masters, and the pages with their names;
- the outputs (the Art-Net, sACN and USB nodes of the **Output** screen).

What is happening right now is not in the show and starts fresh after a restart: the fader
levels, the programmer and the selection, the Grand Master and DBO. The level of a group master is
the exception; it is saved with the show.

Your control surface mappings and OSC settings are not in the show either. They belong to the Mac
(see [Mappings](controls.md#mappings)), so a show opened on another Mac uses that Mac's surfaces.

## Autosave

A few seconds after every change to the show, the engine saves it. Moving a fader or selecting
fixtures is not a change to the show, so it does not cause a save. The status bar shows the
show's name and how long ago it was saved (`saved 4 s ago`), and the same appears on the Show
screen. Quitting the app saves the last changes too.

The engine never writes over the show file directly. It writes the new version to a file next to
it, ending in `.tmp`, and swaps that in when it is complete. So the show file is always a complete
version: the one before the change or the one after it.

- **Saving fails** (the disk is full, or the folder may not be written): the save age turns amber
  and a message says so once. The engine keeps running and tries again every few seconds. When it
  works again, a notice tells you, in the normal text colour: it is good news, not a warning.
- **The Mac or the engine stopped during a save**: at the next start, the engine finds the `.tmp`
  file. If it is newer than the show and complete, it uses it and says that the autosave was
  recovered. Otherwise it removes it and says so.
- **A show from an older version** of CMDMX is updated when it opens. The original file is first
  copied next to it as `<name>.cmdmx.json.bak`. The same happens when something in the show could
  not be loaded (for example a fixture whose profile is broken): it is left out with a message, and
  the `.bak` keeps the file as it was.
- **The show file was changed outside CMDMX** (for example, a newer copy of the show was put over it
  in Finder while it was open): CMDMX never writes over it. Before its next save, the engine renames
  that file to `<name> outside <date> <time>.cmdmx.json` and says so once, then saves the show that
  is running as usual. The Show screen also tells you when it lists the shows.
- **A show from a newer version** is refused (`… was made by a newer CMDMX`) and not touched. Use
  the newer version of CMDMX to open it.

See also [When something goes wrong](running.md#when-something-goes-wrong).

## Backups

The shows folder is an ordinary folder, so you can back it up the way you back up anything else:
Time Machine, a copy on a USB stick, a synced folder, or a git repository. Copying a show while
CMDMX is running is safe, because the file is always complete.

The file is readable JSON, written the same way every time: saving an unchanged show gives the same
file byte for byte. In a git repository, a change shows up as a small, readable difference.

Before a show that matters, use **Save Copy** to keep a copy of the version that worked (for
example *Sunday service 2026-11-01*); you go on in the original.

## Moving a show to another Mac

1. In Finder, copy `<name>.cmdmx.json` from the shows folder to the same folder on the other Mac
   (`~/Documents/CMDMX/Shows/`). Make the folder if CMDMX has not run there yet.
2. Open CMDMX on the other Mac, go to **Show**, select the show and click **Open**. If that show
   was already open there, **Open** loads the copied file: the show that was running is first saved
   as `<name> before open <date> <time>`, and a message names it. (Open of the open show is refused
   while its file has not changed.) Leave
   **Keep this Mac's output** ticked to keep that Mac's outputs; untick it to bring the outputs of
   the first Mac along.
3. Check the **Output** screen. With the box unticked, Art-Net and sACN nodes come along as they
   were, and a USB interface that was chosen by its port shows `port not found` until you plug it
   in or choose its port again (see [Connect output](getting-started.md#connect-output)).
4. If you use control surfaces, **Export** their mappings on the first Mac and **Import** them on
   the other one (see [Mappings](controls.md#mappings)), then tick **On** for each device.

The fixture profiles travel inside the show, so you do not need to copy them. Profiles you made
yourself are also kept per Mac, for patching new fixtures; see [Reference](reference.md#file-locations)
for where they are.

Next: [Reference](reference.md).
