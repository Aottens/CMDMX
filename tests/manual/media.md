# The media library checklist (MED-08..10, FIX-31, FIX-32, FIX-34) — template

MED-10's hand check, by hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message shows done/total
("Stap 3/14"). Art-Net goes to 127.0.0.1 only and the Demo show is never opened on an output.

Setup, with a temp shows folder so the real shows and the real media folder stay untouched:
- `rm -rf /tmp/cmdmx-media && mkdir -p /tmp/cmdmx-media/Shows /tmp/cmdmx-media/Profiles /tmp/cmdmx-media/in`; a copy of
  a show saved before schema 29 that holds an image (*Kerk*, or a show made with `image.import` on an older release),
  with the saved profiles, `state.json` `{"last_show":"<name>"}`; in the copy the Art-Net node's target set to 127.0.0.1
  and the sACN and serial nodes disabled. Its media folder is `/tmp/cmdmx-media/Shows/Media` (`--show-dir`, ZNB-04).
- In `/tmp/cmdmx-media/in`: two PNGs, a JPEG, a 10 s H.264 clip whose first second is black and the rest colour, and a
  `notes.txt`.
- Daemon: a release `cmdmx-daemon --show-dir /tmp/cmdmx-media/Shows --profiles-dir /tmp/cmdmx-media/Profiles
  --ipc-port <port> --no-sacn --no-serial --media-helper <bundle>/cmdmx-media`.
- App: a bundle with its own bundle id, no daemon inside, started with `--ipc-port <port> -consoleMode NO -workspace 1`.

## The library and its window (MED-08, MED-09)
- [ ] Stap 1: the show from before schema 29 opens; its images are stills in the Media window with the same ids, in
      `/tmp/cmdmx-media/Shows/Media`, and every pixel effect and layer that showed one still shows it.
- [ ] Stap 2: **Media** on the rail and ⇧⌘M open the Media window, once; tabs All, Stills, Videos and Sources; a search
      field; Remove unused in the title row.
- [ ] Stap 3: the five files dropped from Finder onto the window: two PNGs and the JPEG are stills, the clip is a
      video, and one warning names `notes.txt`. The video's thumbnail is 96 × 96 at most and shows colour, not the black
      first frame (a tenth of its length, MED-08).
- [ ] Stap 4: grid and list: the list shows name, kind, size, length and used by. Search for part of a name keeps only
      that entry; Tags "Kerst" on two entries, then the Kerst chip keeps those two.
- [ ] Stap 5: an entry chosen: the detail panel shows a large preview (the video plays), the facts, Rename (the new
      name shows everywhere), Tags, Replace…, Reveal in Finder (Finder shows the file in the media folder) and Remove.

## Used by, remove, replace (MED-09, MED-05)
- [ ] Stap 6: a still dragged from the Media window onto a Composer layer card shows on that layer; a still dragged onto
      the Effect editor's image well is the effect's image. Used by lists both; the layer's line selects that zone and
      layer in the Composer.
- [ ] Stap 7: Remove is dimmed on the used still, with the reason; Remove on an unused still takes it away, ⌘Z brings it
      back on the same file. Remove unused takes every unused entry away; one ⌘Z brings them all back.
- [ ] Stap 8: Replace… on the still under a running zone (Intensity up) with the other PNG: the zone draws the new
      picture, Used by is unchanged.

## The pickers (FIX-31)
- [ ] Stap 9: the Composer's browser shows the library's stills, videos and sources; a tile's context menu has
      Import…, Remove (refused with the reason while used) and Show in Media (the Media window opens on that entry).
      The Effect editor's image picker shows the same stills with the same menu.

## Sources (FIX-32, MED-03)
- [ ] Stap 10: no NDI sender running: New zone › Ambilight asks for a source by name (the kept sources offered); the
      zone is made on it, its layer card says "No NDI source is sending" and so does the zone's status line; in the
      Media window's Sources the entry shows **off**.
- [ ] Stap 11: NDI Test Patterns started: the entry shows **live**, the layer shows the picture without touching it and
      the lines are gone; Test Patterns quit: off again and the lines are back.

## The Intensity slider (FIX-34)
- [ ] Stap 12: the Composer's Intensity dragged and let go at several places, fast and slow: the knob stays where it
      was let go and does not jump back and forth; the percentage ends at the value sent.

## Collect media and CPU (MED-07, UI-70)
- [ ] Stap 13: `show.collect` into `/tmp/cmdmx-media/Collected`; the media folder renamed; the collected show opened
      from its folder: no entry is missing and the zone draws its stills and video.
- [ ] Stap 14: `scripts/app-cpu.sh --media` within UI-70's budget (idle 5 %, demo 15 %).

## After
- [ ] `swift build` clean; the daemon log has no panic; the run's processes stopped, the test bundle, its UserDefaults
      and the temp folder removed.
