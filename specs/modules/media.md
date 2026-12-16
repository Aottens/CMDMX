# Module spec: the media library (MED)

Owner: `cmdmx-core` (entries, users), `cmdmx-daemon` (files, commands, snapshot, the media helper's thumbnails) and
`subprojects/app` (the Media window, the Composer's browser, the Effect editor's picker). Status: **MED-01..10 approved by owner
2026-12-10 (P2-15, IDEA-64, every recommendation accepted).** Builds on `zones.md` (ZON-07, ZON-12..15, ZON-18), `effects.md`
(FX-86, FX-90), `showfile.md` (SHW-04), `ipc.md`, `undo.md` (UNDO-01) and `ui.md` (UI-70, UI-71). Takes in FIX-31.

Behavioural reference: Onyx DyLOS keeps media in numbered library slots (0–255 per folder), imported by holding EDIT on
an empty slot or by drag-and-drop, optimised on import, with factory content apart and user content saved in the show
file only through *Save With Content*. grandMA3 keeps images and videos in pool objects with a thumbnail, imported from a
drive, and the show file references them. Resolume keeps a file browser beside its clips and *Collect* copies a
composition's files into one folder. CMDMX keeps one library for everything a picture can come from, shows where each
thing is used, and lets a show travel with its files.

## Purpose
One place for stills, videos and live sources. Drop files in, see them, play them, rename, replace and remove them, and
see which zones, layers and effects use each one. The Composer's browser and the Effect editor's picker are views of the
same library. A show and its files can be collected into one folder for another Mac, so the church Mac gets the same
pictures as home.

## Definitions
- **Entry:** one item of the library: a **still**, a **video** or a **source** (a live NDI picture kept by name).
- **Media folder:** `~/Documents/CMDMX/Media` (`<show-dir>/Media` with `--show-dir`, ZNB-04).
- **User:** something that refers to an entry: a zone layer's content list (ZON-09), a pixel effect's image (FX-84), a
  mask image (ZON-06).

## Criteria
- **MED-01** **Entries.** The show's `media` holds entries `{id, kind: Still|Video|Source, name, tags[]}`; a still or
  video also `{file, sha256, bytes, width, height}`, a video also `{duration, fps, codec}`, a source `{ndi_name}`.
  Ids are unique across kinds and never reused within a show. `media.import {paths}` takes several files at once and
  sorts them by extension: PNG, JPEG, HEIC, TIFF are stills (at most 50 MB, scaled down on import to at most 4096 px on
  the long side), MOV, MP4, M4V are videos (ZON-12); anything else is refused with one warning naming it, and the rest
  import. *(Amended, P2-20, approved by owner 2026-12-16: a fourth kind `Audio`, `timeline.md` TML-15; built with TLB-02.)* Same bytes as an entry already in the show return that entry instead of a second one. Tests `med_01_…`.
- **MED-02** **Stills are files.** A still lives in the media folder as a file, like a video. The core gets a copy made
  once per still: at most 512 px on the long side for zones and masks, and FX-86's 256 × 256 for pixel effects, both
  kept in memory and remade only when the file changes. Schema 29 (SHW-44) moves the images a show holds inside it into
  the media folder on its first load as stills with the same ids, so every pixel effect and layer keeps working. Tests
  `med_02_…`.
- **MED-03** **Sources.** `media.source_add {ndi_name, name?}` keeps an NDI source by name; picking an NDI source in the
  Composer adds one if it is not there. A source entry shows **live** while its sender sends and **off** otherwise; a
  layer on a source that is off is transparent and the zone says so (FIX-32). A source has no file and no hash. Tests
  `med_03_…`.
- **MED-04** **Used by.** Each entry carries `users`: every zone layer, mask and pixel effect entry that refers to it,
  and through them the cues and palettes that hold those, as `{kind, zone?, layer?, cue?, palette?, label}`. Computed
  when a user changes, never per tick. Tests `med_04_…`.
- **MED-05** **Managing.** `media.rename`, `media.tag {media, tags}`, `media.remove {media}` (refused while the entry has
  users, naming the first; the file stays on disk, ZNB-04), `media.remove_unused` (every entry without users, one undo
  step), `media.replace {media, path}` (a new file of the same kind under the same id: every user follows, sizes and
  hash are remade) and `media.relink {media, path}` (ZON-12, now for stills too). Every one is an undo step (UNDO-01);
  undoing a remove brings the entry back on the same file. Tests `med_05_…`.
- **MED-06** **Missing files.** A still or video whose file is not found by name loads; the library looks for its hash
  in the show's own `Media` folder (MED-07), then in the media folder, and relinks it silently when found; else the entry
  is **missing**, its users draw transparent, and the show warns once naming the files. Tests `med_06_…`.
- **MED-07** **Collect media.** `show.collect {path}` writes the show and a copy of every file its entries use into one
  folder, `<path>/<show>.cmdmx.json` and `<path>/Media/`, on a worker thread with progress, refused with a warning when
  the disk lacks room (and nothing is half written). A show opened from such a folder finds its files there first
  (MED-06). Tests `med_07_…`.
- **MED-08** **On the wire and in the show** (IPC-73, SHW-44). The snapshot and deltas carry `media` with each entry's
  fields, `users`, `missing`, `live` (sources) and a 96 × 96 thumbnail (a still's, a video's frame at a tenth of its
  length); the commands of MED-01, 03, 05 and 07 are new (UNDO-04's table: all but `show.collect`). The show's `images`
  key goes (SHW-44 migrates it). Tests `ipc_73_…`, `shw_44_…`.
- **MED-09** **The Media window.** **Media** (on the rail and ⇧⌘M) opens a window: kinds as tabs (All, Stills, Videos,
  Sources), a search field and tag chips, the entries as a grid of thumbnails or a list (name, kind, size, length,
  used by); dropping files from Finder imports them. Choosing an entry shows a detail panel: a large preview (a video
  plays, a source shows its live picture), the facts, **Used by** (each line selects that zone and layer in the
  Composer), **Rename**, **Tags**, **Replace…**, **Reveal in Finder**, and **Remove** (dimmed with the reason while
  used). **Remove unused** sits in the window's title row. An entry dragged out onto a Composer layer card or the Effect
  editor's image well is used there. The Composer's browser (ZON-18) and the Effect editor's picker (FX-90) show the
  same entries, with **Import…**, **Remove** and **Show in Media** in each tile's context menu (FIX-31). Within UI-70's
  budget with the window open (`scripts/app-cpu.sh --media`). Tests: the hand check.
- **MED-10** **Manual and run.** The manual gains *Media*: the library, importing, used by, replacing, sources and
  *Collect media*. `tests/manual/media.md` on a copy show under `--show-dir /tmp/…`: import stills and a video by drag,
  remove one in use (refused) and one not, replace a still under a running zone, a source going off and on, a show from
  before schema 29 whose images become stills, and a collected show opened from its folder with the media folder renamed.

## Questions for the owner (P2-15)
1. **Stills move out of the show into the media folder** (MED-02), as videos already are. *Recommended*: one rule for
   all media, stills larger than 256 × 256 for zones, and a show file that stays small for the autosave; *Collect media*
   (MED-07) is how a show travels. Not chosen: stills kept inside the show.
2. **Sources are entries** kept by name (MED-03). *Recommended*: a show remembers "Beamer" when the beamer is off, and
   a layer on it says why it is dark.
3. **Tags, no folders.** *Recommended*: an entry can be in more than one set ("Kerst", "Achterwand"); folders come later
   if tags fall short.
4. **A camera on the Mac** (a video input) as a source kind: *Recommended*: later, as its own idea; NDI covers the
   ambilight, and a camera needs AVFoundation capture in the helper and the camera permission.
5. **FIX-31 is built with MLB-02** in its own commit, as FIX-27 was with PLB-06. *Recommended.*

## Builds (P2-15)
- **MLB-01** alone (M): core, show and daemon: entries of three kinds, stills as files with their copies, sources,
  used by, rename, tags, remove, remove unused, replace, relink, missing files, collect media, schema 29
  (MED-01..08).
- **MLB-02** alone (L): the app: the Media window, the Composer's browser and the Effect editor's picker on the library,
  with FIX-31 and FIX-32 in their own commits; the manual and the hand check (MED-09, 10). Needs MLB-01.

## Owner decisions (P2-15, 2026-12-10: every recommendation accepted)
1. Stills move out of the show into the media folder, as videos are (MED-02); *Collect media* is how a show travels.
2. Sources are entries kept by name (MED-03).
3. Tags, no folders.
4. A camera on the Mac as a source comes later, as its own idea.
5. FIX-31 is built with MLB-02 in its own commit (with FIX-32 and FIX-34).
