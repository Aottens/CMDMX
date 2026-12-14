# Module spec: Easy mode (EZY)

Owner: `cmdmx-core::show` (the Easy view in the show, its checks), `cmdmx-daemon` (IPC) and `subprojects/app` (the
Easy screen, the chooser, the editor). Status: **draft for owner approval (P2-18, IDEA-83).**
Builds on `playbacks.md` (PBK-15..17, 25, 35, 37, 41), `cuelists.md` (CUE-42), `group-masters.md` (GRM-01),
`ui.md` (UI-03, 26, 35, 36, 38, 70, 71, 86), `ipc.md` (IPC-50), `showfile.md` (SHW-04, 19, 20), `link.md` (LNK-07),
`remote.md` (RMT) and `assistant.md` (AST-06).

## Purpose
Let someone who is not a lighting operator run a show. The lighting designer (LD) prepares an **Easy view** in the
show: a few large buttons for the looks of the evening, the cue list's Go, perhaps a master and blackout. A volunteer
opens the app in Easy and sees only those: no programmer, no windows, no pages, nothing to break. It is the same show
and the same engine; only the screen is different (owner, 2026-12-14). A show without an Easy view offers no Easy
mode at all.

References:
- **Lightkey** (the ease we compete with): its Live view runs cues as large coloured tiles, and editing is a separate
  mode the operator switches into. Easy takes the tiles and the clear split between running and editing, and keeps the
  programming on the full console.
- **ChamSys MagicQ's Execute window** and **ETC Eos Magic Sheets**: a layout of buttons and faders the programmer
  builds for someone else to run. Easy is the same idea with less freedom: sections of equal tiles, so a view is built
  in minutes and always reads well.
- **grandMA3 user profiles** with playback-only rights, and **Titan's lock** (Avo+Lock, *Set Saved Password*): a
  restricted operator who cannot reach the programmer, and a code to get out. Easy is per screen, not per user: the
  LD on a second Mac keeps the full console while the volunteer's Mac shows Easy.

## Definitions
- **Easy view:** stored in the show: up to 8 **sections**, each with a name and up to 24 **tiles**, at most 48 tiles
  in all, and an optional **Easy code** (1–8 digits). A view with no tiles counts as no view.
- **Tile:** one button on the Easy screen. Its kind is one of:
  - `look {playback}`: any playback (a single look, a cue list or a chase). A tap turns it on or off.
  - `list {playback}`: a cue list: Go and Back, with the current and next cue.
  - `fader {playback}`: a level bar for a playback or a group master.
  - `grand_master`: a level bar for the Grand Master.
  - `blackout`: DBO.
  Every tile may carry its own `legend` (0–24 characters); without one it shows the playback's legend (PBK-37), else
  its handle `page.slot`.
- **Easy screen:** the app's window while in Easy mode (EZY-06).
- **Regular:** the app as it is today.
- **Easy mode** is a state of one app, not of the console: another app on the same engine (Mac 2, LNK-07) stays as
  it is.

## Acceptance criteria

### The Easy view in the show (engine)
- **EZY-01** **Stored in the show.** The show gains `easy: {sections: [{name, tiles: [{kind, playback?, legend?}]}],
  code?}`, left out when there is no view. The next schema (SHW-50, SHW-04 migration): an older show loads with no
  view, and an older release refuses the new schema with SHW-04's message. A tile names its playback by id, so moving
  or renumbering a playback keeps the tile (PBK-14). Round trip as SHW-03. Tests `ezy_01_…`.
- **EZY-02** **One command builds it.** `easy.set {"sections":[…]}` replaces the whole view (the code is kept) and is
  one undo step "Edit Easy view" (class edit). It is refused with a `warning`, and nothing changes, when: more than 8
  sections, more than 24 tiles in a section or 48 in all; a section name not 1–32 characters or a legend over 24; an
  unknown kind; a playback that does not exist; `list` on a playback that is not a cue list or chase; `fader` on a
  playback whose fader does nothing (none today: every playback and group master has one). `easy.set {"sections":[]}`
  removes the view. Tests `ezy_02_…` (each refusal, the undo step).
- **EZY-03** **The view follows the show.** Deleting a playback takes its tiles out in the same undo step; a section
  left empty stays, so the LD sees where it was. A merge (SHW-27..31) does not bring the other show's view. A new show
  (SHW-19, SHW-20) starts without one, as its playbacks start empty. Tests `ezy_03_…`.
- **EZY-04** **On the wire.** The snapshot carries `easy` as stored but with `has_code: true|false` instead of the
  code, and a change reaches every client as an `easy` delta. `easy.code {"code":"4711"}` sets the Easy code and
  `{"code":null}` clears it (class edit, not undoable, so Undo never removes a code someone relies on).
  `easy.leave {"code":"4711"}` answers the asking client `{"type":"easy.leave","ok":true}` when the code is the Easy
  code or the master code `68340` (IPC-50), or when the view has no code; otherwise the `warning` "Wrong code". It
  changes nothing, so it is class neutral and answered while locked. An assistant client is refused `easy.code` as it
  is `lock.*` (amends AST-06); it may build the view with `easy.set`. A new message type, so `v` stays 1 (IPC-41).
  IPC-77 points here. Tests `ezy_04_…`.
- **EZY-05** **The demo show has one.** The daemon's demo show (IPC-09, IPC-14) carries an Easy view: a section
  "Looks" with a `look` tile per demo playback on page 1, and a section "Master" with `grand_master` and `blackout`,
  no code. So `--demo` and `scripts/app-cpu.sh` can show Easy without building one. Test `ezy_05_…`.

### Choosing Easy (app)
- **EZY-06** **The Easy screen.** It fills the window and holds, top to bottom:
  - a thin bar: the show name, the output dots (read only, UI-06), the clock, and **Leave Easy** on the right;
  - the sections in their order, each a heading and a wrapping grid of equal tiles (at least 160 × 110 pt, legend in
    large type), scrolling only when they do not fit.
  Nothing else: no rail, windows, side column, attribute bar, command line, playback area, pages or softkeys. Colour
  means state as UI-03: a `look` tile is outlined green with a green strip while its playback is active, amber while
  it fades or releases, grey when off; its halo colour and icon are the playback's (PBK-37).
- **EZY-07** **Two ways in, only when there is a view.** When the open show has an Easy view:
  - at launch, once the app is connected, a full-window chooser asks **Easy** or **Regular**, with the show name; the
    button chosen last on this Mac is the default (Return), so a restart in the middle of a show is one key;
  - the status bar gains an **Easy** button and the Console menu (UI-86) an item **Easy Mode** with ⌘E.
  When the show has no view, there is no chooser, no button and no menu item: not disabled, absent (owner,
  2026-12-14). The app's `--easy` argument opens Easy straight away when there is a view (for `scripts/app-cpu.sh`
  and a volunteer's Mac that should never ask); without a view it starts Regular.
- **EZY-08** **Start in Easy on this Mac.** The Easy editor (EZY-14) has a checkbox *On this Mac, always start in
  Easy* (off; per Mac, in the app's settings, not in the show). While on, the chooser is skipped and the app opens
  in Easy, as `--easy`.

### Running in Easy (app)
- **EZY-09** **A look tile.** A tap on an off tile sets its playback's fader to full (`fader.set`), a tap on an active
  one sets it to 0, so it fades in and out as the playback's fader mode and times say (PBK-15..17): the LD sets that in
  Playback Options. The tile shows the playback's state (PBK-35), not the last tap: a fader moved on Mac 2 or a
  surface shows on the tile. Looks that should replace each other go in one playback group (PBK-25), so a tap on
  *Speech* takes *Walk-in* out. A tap is one press, not a hold: there is no Flash in Easy.
- **EZY-10** **A list tile.** A wide tile with the list's legend, the current cue large and "Next: …" small and grey
  (as CUE-42), and two buttons **Go** (large, green outline) and **Back**, which send `cuelist.go` and `cuelist.back`
  on that list, whatever list is connected. When the list's fader is at 0, Go sets it to full first (`fader.set`, then
  `cuelist.go`), so a volunteer's Go is never dark; a fader between 0 and full stays and the tile shows it in amber, as
  CUE-42's "fader 40 %".
- **EZY-11** **Fader, Grand Master and blackout tiles.** A `fader` tile and the `grand_master` tile are level bars as
  UI-22 and UI-24, moved by a drag as UI-37 (a press alone changes nothing); the Grand Master is amber below 100 %.
  The `blackout` tile toggles `dbo.set` and is amber while on (PBK-41). These are the only levels a volunteer can
  change, and only where the LD put them: Easy has no colour, position or programmer.
- **EZY-12** **Nothing else reaches the console.** In Easy the Mac keyboard does nothing (Keys, the keypad keys and the
  ⌥ keys of UI-86 included), except the digits, Delete, Return and Esc in the code prompt; every menu item is disabled
  except About, Quit and Leave Easy. Control surfaces keep working as set up (CTL), so an LD may give a volunteer a
  BCF2000. Quitting is refused as on the lock (UI-38): "Leave Easy to quit."; with the engine offline it asks as UI-36.
  Easy is always full screen with the display awake (UI-26, UI-35), whatever the Console toggle says; leaving returns
  to that toggle.
- **EZY-13** **Leaving.** **Leave Easy** opens a prompt like the Lock prompt (UI-38): the Easy code on a keypad,
  Enter sends `easy.leave`; a wrong code shows "Wrong code" and stays. When the view has no code it asks "Leave Easy?"
  with Cancel as the default. Leaving opens Regular as it was.

### With the rest of the console (app)
- **EZY-14** **The Easy editor.** A screen in Regular (UI definitions; in the rail as **Easy**, and in the Console
  menu as *Edit Easy View…*), shown also when the show has no view, so the LD can build the first. It shows the
  sections as the Easy screen will, and lets the LD: add, rename, reorder and delete sections; add tiles from a list of
  the show's playbacks (handle, legend, kind) and of Grand Master and Blackout; **Add page n**, which adds a `look`
  tile for every playback on that page (a `list` tile for a cue list); drag tiles to reorder or to another section;
  set a tile's legend and kind; delete a tile; set or clear the Easy code; and **Try Easy**, which opens the Easy
  screen. Every change sends `easy.set` (or `easy.code`), so Undo works and Mac 2 sees it at once.
- **EZY-15** **Lock, second Mac, show switch.** The lock (UI-38) covers the Easy screen as it covers Regular, and
  follows the engine's `locked`. A remote app (Mac 2) has Easy and the editor as Mac 1 has: an LD can edit the view
  on Mac 2 while a volunteer runs Easy on Mac 1, and the tiles change live. When the open show changes under an app in
  Easy (opened from Mac 2), Easy shows the new show's view; when it has none, the screen says "<show> has no Easy
  view." with only Leave Easy, which then asks no code.
- **EZY-16** **The phone remote stays as it is.** The phone page (RMT) gains nothing here; Easy on a phone or tablet
  is later work on the same view (IDEA-06). The Easy view's format names only playbacks and kinds, so a later page can
  draw the same tiles.
- **EZY-17** **The CPU budget holds** (UI-70): `scripts/app-cpu.sh --easy` measures the Easy screen on the demo show's
  view, at most 5 % idle and 15 % with `--demo`; a `fader` or `grand_master` tile's level is drawn on its own layer
  (UI-71), and a tile redraws only when its playback's state, cue or legend changes. The numbers go in the PR.

### The manual and the run
- **EZY-18** **The manual.** A page *Easy mode* after *Running a show*: what it is for; building a view (sections,
  tiles, Add page, a playback group for looks that replace each other, fader mode 1 for a soft fade out, the code);
  starting in Easy on a volunteer's Mac; what a volunteer sees and can do; leaving; that the code is an operational
  control, not protection of the show file (as UI-38). Written for any venue.
- **EZY-19** **The run.** `tests/manual/easy.md` on Art-Net, Claude driving: build a view from page 1 with a cue list
  and a group of looks; the chooser at launch; looks that replace each other and fade; Go at fader 0; Grand Master and
  blackout; the keyboard and ⌘Q refused; a wrong and a right code; Mac 2's edit appearing live (part B with
  `tests/hardware/two-macs.md`'s setup, optional); a show without a view shows no Easy anywhere.
  `tests/hardware/church.md` gains an optional line for VS4-03: a volunteer runs part of the service in Easy.

## Out of scope (later)
- Easy on the phone or a tablet (IDEA-06); colour or position choices for a volunteer within limits the LD sets;
  a free layout with tiles of different sizes; several Easy views per show; per-user rights (IDEA-34).

## Open questions (recommendations; owner decides)
1. **What may a volunteer change?** *Recommended:* only what the LD puts on the view: tap looks on and off, Go and
   Back, and level bars for the playbacks and masters the LD chooses (EZY-11). No colour or position: that needs the
   programmer or new limits, and makes Easy less easy. Later if asked.
2. **Grid or free layout?** *Recommended:* sections of equal tiles (EZY-06): built in minutes, always readable, no
   layout to break on another screen size. A free layout is later.
3. **How do you leave Easy?** *Recommended:* an Easy code the LD sets in the view, with the master code as the way
   out of a forgotten one (EZY-13); without a code a confirm. Not the console lock: the lock stops the playbacks a
   volunteer needs.
4. **Easy per screen or for the whole console?** *Recommended:* per app (Definitions), so an LD on Mac 2 keeps the
   full console while the volunteer's Mac shows Easy.
5. **Start in Easy without asking?** *Recommended:* a per-Mac checkbox (EZY-08), off; the chooser at launch remembers
   the last choice.
