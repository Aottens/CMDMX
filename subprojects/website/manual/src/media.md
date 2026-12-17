# Media

The media library holds every picture a zone or a pixel effect can show: **stills** (PNG, JPEG, HEIC, TIFF),
**videos** (MOV, MP4, M4V) and live **sources** (NDI, kept by name). It also takes **sounds** (WAV, AIFF, MP3, M4A,
FLAC, at most 500 MB), which stand under *All*. One library serves the whole show: the Composer's
browser, the Effect editor's image picker and the Media window all show the same entries.

Files live in the media folder, `~/Documents/CMDMX/Media`; the show refers to them. A show keeps the names, tags and
where each entry is used.

## The Media window

Press **Media** on the rail, or ⇧⌘M.

- **Title row:** the kinds as tabs (All, Stills, Videos, Sources), a search field, a chip for every tag (click one to
  see only that tag, again to see all), grid or list, **Import…**, **Collect media…** and **Remove unused**.
- **Grid or list:** the grid shows each entry's thumbnail; the list shows name, kind, size, length and how many places
  use it. A source shows **live** while its sender sends and **off** otherwise; a file that cannot be found shows
  **missing**.
- **Detail:** choose an entry to see a large preview (a video plays, a source shows its live picture where a layer uses
  it), its facts and **Used by**.

## Importing

Drag files from Finder onto the Media window, or use **Import…** (here, in the Composer's browser or in the Effect
editor's picker). Several files go in at once. A file CMDMX cannot use is refused with one message naming it; the
rest go in. The same file imported twice gives the entry that is already there. Stills larger than 4096 pixels are
made smaller on import; a still is at most 50 MB.

## Using an entry

Drag an entry from the Media window (or the Composer's browser) onto a Composer layer card to show it on that layer,
or between two cards to make a new layer. Drag a still onto the Effect editor's image well to make it the pixel
effect's image.

## Used by

**Used by** lists every layer, mask and pixel effect that uses the entry, and the cues and palettes that hold them.
Click a layer's line to jump to that zone and layer in the Composer.

## Renaming, tags, replacing and removing

- **Rename** changes the name everywhere it shows; the file keeps its name.
- **Tags** takes names separated by commas, for example `Kerst, Achterwand`. An entry can have several.
- **Replace…** puts a new file of the same kind under the same entry: every layer and effect that used the old one
  shows the new one at once.
- **Reveal in Finder** shows the file in the media folder.
- **Remove** takes an entry out of the library. While something uses it, Remove is dimmed and says what uses it. The
  file stays on disk. **Remove unused** removes every entry nothing uses. Each is one step for ⌘Z.

In the Composer's browser and the Effect editor's picker, a tile's context menu has **Import…**, **Remove** and
**Show in Media**, which opens the Media window on that entry.

## Sources

A source is an NDI sender kept by its name, so the show remembers "Beamer" even when the beamer is off. Choosing an
NDI source in the Composer keeps it. **New zone › Ambilight** while nothing sends asks for the source's name: the zone
is made, its layer card and the zone say "No NDI source is sending", and the picture comes by itself once the source
sends. See [NDI](zones.md#ndi).

## Missing files

A show whose file is gone still opens. CMDMX looks for the file by its contents, first in the show's own `Media`
folder (see *Collect media*), then in the media folder, and uses it without asking when found. Otherwise the entry
shows **missing**, the layers on it draw nothing and the show says once which files it misses. **Replace…** points it
at a file again.

## Collect media

To take a show to another Mac, use **Collect media…** in the Media window and choose an empty folder. CMDMX writes the
show and a copy of every file it uses into that folder: `<show>.cmdmx.json` and a `Media` folder beside it. Copy the
folder to the other Mac and open the show from there: it finds its files in its own `Media` folder first. If the disk
lacks room, nothing is written and CMDMX says so.

Shows from before the media library kept their images inside the show; the first time such a show opens, its images
become stills in the media folder with the same numbers, so every effect and layer keeps its picture.
