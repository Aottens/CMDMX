# Module spec: Easy mode (EZY)

Owner: `cmdmx-core::show` (the Easy view in the show, its checks, what a tap does), `cmdmx-daemon` (IPC) and
`subprojects/app` (the Easy screen, the chooser, the editor). Status: **EZY-01..19 approved by owner 2026-12-14 (P2-18, IDEA-83, every recommendation accepted).**
Builds on `playbacks.md` (PBK-15..17, 25, 35, 37, 41), `cuelists.md` (CUE-42), `group-masters.md` (GRM-01),
`ui.md` (UI-03, 06, 22, 24, 26, 35, 36, 37, 38, 70, 71, 86), `ipc.md` (IPC-09, 14, 41, 50), `showfile.md` (SHW-03, 04,
19, 20, 27..31), `link.md` (LNK-07), `remote.md` (RMT) and `assistant.md` (AST-06).
Field research: `docs/research/easy-mode.md` (Titan, Onyx, MagicQ, grandMA3, Eos, Lightkey, QLC+; 2026-12-14). Each
borrowed idea is named in its criterion as *Borrowed:*.

## Purpose
Let someone who is not a lighting operator run a show. The lighting designer (LD) prepares an **Easy view** in the
show: a few large buttons for the looks of the evening, the cue list's Go, perhaps a master and blackout. A volunteer
opens the app in Easy and sees only those: no programmer, no windows, no pages, nothing to break. It is the same show
and the same engine; only the screen is different (owner, 2026-12-14). A show without an Easy view offers no Easy
mode at all.

The research found no console with a screen made for a layperson: Titan's Venue Mode and MagicQ's full-screen Execute
Window restrict a console screen, Lightkey locks its Design view, QLC+ starts in a kiosk. Easy takes their best parts
(start straight in it, linked objects, one look at a time, capped levels, a code with a master code) and leaves the
free canvas every one of them uses: sections of equal tiles are built in minutes and read well on any screen.

## Definitions
- **Easy view:** stored in the show: up to 8 **sections** and an optional **Easy code** (1–8 digits). A section has a
  name, up to 24 **tiles** (at most 48 in the view) and `solo` (off). A view with no tiles counts as no view.
- **Tile:** one button on the Easy screen, of one kind:
  - `look {playback}`: any playback (a single look, a cue list or a chase). A tap turns it on or off.
  - `list {playback}`: a cue list or chase: Go and Back, with the current and next cue.
  - `fader {playback, max?}`: a level bar for a playback or a group master, capped at `max` (1–100 %, default 100).
  - `grand_master {max?}`: the Grand Master, capped likewise.
  - `blackout`: DBO.
  Every tile may carry its own `legend` (0–24 characters); without one it shows the playback's legend (PBK-37), else
  its handle `page.slot`.
- **Easy screen:** the app's window while in Easy mode (EZY-09). **Regular:** the app as it is today.
- **Easy mode** is a state of one app, not of the console: another app on the same engine (Mac 2, LNK-07) stays as
  it is. *Borrowed:* grandMA3 ties the restricted screen to the user at one station, not to the console.

## Acceptance criteria

### The Easy view in the show (engine)
- **EZY-01** **Stored in the show.** The show gains `easy: {sections: [{name, solo?, tiles: [{kind, playback?, max?,
  legend?}]}], code?}`, left out when there is no view, defaults left out. The next schema (SHW-50, SHW-04 migration):
  an older show loads with no view, and an older release refuses the new schema with SHW-04's message. A tile names
  its playback by id, so moving a playback keeps the tile (PBK-14). Round trip as SHW-03. *Borrowed:* MagicQ's Execute
  items are links to show objects, not copies. Tests `ezy_01_…`.
- **EZY-02** **One command builds it.** `easy.set {"sections":[…]}` replaces the whole view (the code is kept) and is
  one undo step "Edit Easy view" (class edit). It is refused with a `warning`, and nothing changes, when: more than 8
  sections, more than 24 tiles in a section or 48 in all; a section name not 1–32 characters or a legend over 24; an
  unknown kind; a playback that does not exist; `list` on a playback that is not a cue list or chase; `max` outside
  1–100. `easy.set {"sections":[]}` removes the view. Tests `ezy_02_…` (each refusal, the undo step).
- **EZY-03** **The view follows the show.** Deleting a playback takes its tiles out in the same undo step; a section
  left empty stays, so the LD sees where it was. A merge (SHW-27..31) does not bring the other show's view. A new show
  (SHW-19, SHW-20) starts without one, as its playbacks start empty. Tests `ezy_03_…`.
- **EZY-04** **On the wire.** The snapshot carries `easy` as stored, but `has_code: true|false` instead of the code;
  a change reaches every client as an `easy` delta. `easy.code {"code":"4711"}` sets the Easy code and `{"code":null}`
  clears it, one undo step "Set Easy code" (class edit; the code is in the show, so it is undone with the show as
  UNDO-06 says); a code that is not 1–8 ASCII digits is refused with the `warning` "The Easy code is 1 to 8 digits"
  and nothing changes. `easy.leave {"code":"4711"}`
  answers the asking client `{"type":"easy.leave","ok":true}` when the code is the Easy code or the master code
  `68340` (IPC-50), or when the view has no code; otherwise the `warning` "Wrong code"; class neutral, answered while
  locked. `easy.tap {"section":0,"tile":2}` and `easy.level {"section":0,"tile":3,"level":0.6}` act as EZY-06..08 say
  (class live, refused while locked as IPC-50). An assistant client is refused `easy.code` as it is `lock.*` (amends
  AST-06); it may build the view with `easy.set`. New message types, so `v` stays 1 (IPC-41); IPC-77 points here.
  Tests `ezy_04_…` (each code refusal: empty, a letter, nine digits; undo of a code).
- **EZY-05** **The demo show has one.** The daemon's demo show (IPC-09, IPC-14) carries an Easy view: a section
  "Looks" with a `look` tile per demo playback on page 1, `solo` on, and a section "Master" with `grand_master` and
  `blackout`, no code. So `--demo` and `scripts/app-cpu.sh` can show Easy without building one. Test `ezy_05_…`.

### What a tile does (engine)
The engine does what a tap means, so the app stays a thin client and a later phone page (EZY-16) needs no logic of
its own.
- **EZY-06** *(a playback that only dips leaves the others up: `effects.md` FX-112)* **A look tile.** `easy.tap` on a look whose playback is not active sets its fader to full; on an active
  one it sets the fader to 0. So it fades in and out as the playback's fader mode and times say (PBK-15..17), which the
  LD sets in Playback Options. In a `solo` section a tap that turns a look on also sets every other look of that section
  to 0, so one look of the section is on at a time; the playbacks' own groups (PBK-25) still apply. There is no Flash
  in Easy: a tap is a press. *Borrowed:* QLC+'s Solo Frame, set where the LD builds the view instead of in each
  playback's options. Tests `ezy_06_…` (on, off, solo, a fader moved elsewhere then tapped).
- **EZY-07** **A list tile.** `easy.tap` with `"button":"go"` or `"back"` on a list tile runs `cuelist.go` or
  `cuelist.back` on that list, whatever list is connected. When the list's fader is at 0, the engine runs `cuelist.go`
  first and then sets the fader to full, so a volunteer's Go is never dark and the list, already active, does not
  fire a second cue on the rising fader (CUE-16, `fire_first_cue`): the first Go on a list that is off runs its first
  cue, not its second. A fader between 0 and full stays as it is. Tests `ezy_07_…` (Go at fader 0 on a list that is off runs Q1, with `fire_first_cue` on and off).
- **EZY-08** **Fader, Grand Master and blackout.** `easy.level` on a `fader` tile sets that playback's or group
  master's level, on `grand_master` the Grand Master, both clamped to the tile's `max`; a level set elsewhere above
  `max` is not changed until the tile is moved. `easy.tap` on `blackout` toggles DBO (PBK-41). These are the only
  levels a volunteer can change, and only where the LD put them: Easy has no colour, position or programmer.
  *Borrowed:* QLC+'s slider limits. Tests `ezy_08_…`.

### Choosing Easy (app)
- **EZY-09** **The Easy screen.** It fills the window and holds, top to bottom:
  - a thin bar: the show name, the output dots (read only, UI-06) as the sign that the console is live, the clock, and
    **Leave Easy** on the right;
  - the sections in their order, each a heading and a wrapping grid of equal tiles (at least 160 × 110 pt, legend in
    large type), scrolling only when they do not fit.
  Nothing else: no rail, windows, side column, attribute bar, command line, playback area, pages or softkeys. Colour
  means state as UI-03: a `look` tile is outlined green with a green strip while its playback is active, amber while
  it fades or releases (PBK-35 `fading` or `releasing`), grey when off; its halo colour and icon are the playback's (PBK-37). A `list` tile is wide:
  the list's legend, the current cue large and "Next: …" small and grey (CUE-42), a large **Go** and a **Back**, and
  CUE-42's amber "fader 40 %" when its level is below full. `fader` and `grand_master` tiles are level bars as UI-22
  and UI-24, dragged as UI-37, with the cap marked; the `blackout` tile is amber while on. Every press sends
  `easy.tap` or `easy.level`. *Borrowed:* Titan's Venue Mode shows only playback windows; Eos shows the console is
  live while a sheet fills the screen.
- **EZY-10** **Two ways in, only when there is a view.** When the open show has an Easy view:
  - at launch, once the app is connected, a full-window chooser asks **Easy** or **Regular**, with the show name; the
    button chosen last on this Mac is the default (Return), so a restart in the middle of a show is one key;
  - the status bar gains an **Easy** button and the Console menu (UI-86) an item **Easy Mode** with ⌘E.
  When the show has no view there is no chooser, no button and no menu item: not disabled, absent (owner,
  2026-12-14). The app's `--easy` argument opens Easy straight away when there is a view; without one it starts
  Regular.
- **EZY-11** **Start in Easy on this Mac.** The Easy editor (EZY-14) has a checkbox *On this Mac, always start in
  Easy* (off; per Mac, in the app's settings, not in the show). While on, the chooser is skipped and the app opens in
  Easy, as `--easy`, so a crash or restart never hands a volunteer the full console. *Borrowed:* Titan's *Lock on
  Startup* into Venue Mode, MagicQ's *Run in Execute Window*, QLC+'s kiosk start.

### Running in Easy (app)
- **EZY-12** **Nothing else reaches the console, and no way around the code.** In Easy the Mac keyboard does nothing
  (Keys, the keypad keys and the ⌥ keys of UI-86 included), except the digits, Delete, Return and Esc in the code
  prompt; every menu item is disabled except About, Quit and Leave Easy; no key, menu, window button or gesture leaves
  Easy or shows another screen. Quitting is refused as on the lock (UI-38): "Leave Easy to quit."; with the engine
  offline it asks as UI-36. Easy is always full screen with the display awake (UI-26, UI-35), whatever the Console
  toggle says; leaving returns to that toggle. Control surfaces keep working as set up (CTL), so an LD may give a
  volunteer faders, or fire playbacks from presentation software over MIDI. Output and running playbacks are never
  touched by entering or leaving. *Borrowed, as a warning:* MagicQ's *view max* and Eos's Shift + Displays leave
  their restricted screen without a code.
- **EZY-13** **Leaving.** **Leave Easy** opens a prompt like the Lock prompt (UI-38): the Easy code on a keypad,
  Enter sends `easy.leave`; a wrong code shows "Wrong code" and stays. When the view has no code it asks "Leave Easy?"
  with Cancel as the default. Leaving opens Regular as it was. *Borrowed:* Titan's separate venue password and its
  master code, so a forgotten code never ends a show (MagicQ has none: "call your dealer").

### With the rest of the console (app)
- **EZY-14** **The Easy editor.** A screen in Regular (UI definitions; in the rail as **Easy**, and in the Console
  menu as *Edit Easy View…*), there also when the show has no view, so the LD can build the first. It shows the
  sections as the Easy screen will, and lets the LD: add, rename, reorder and delete sections and switch `solo`; add
  tiles from a list of the show's playbacks (handle, legend, kind) and of Grand Master and Blackout; **Add page n**,
  which adds a `look` tile for every playback on that page (a `list` tile for a cue list); drag tiles to reorder or to
  another section; set a tile's legend, kind and `max`; delete a tile; set or clear the Easy code; and **Try Easy**,
  which opens the Easy screen. Every change sends `easy.set` (or `easy.code`), so Undo works and Mac 2 sees it at
  once. The Easy screen itself never edits. *Borrowed:* Onyx and Eos keep editing behind an unlock, apart from running.
- **EZY-15** **Lock, second Mac, show switch.** The lock (UI-38) covers the Easy screen as it covers Regular, and
  follows the engine's `locked`. A remote app (Mac 2) has Easy and the editor as Mac 1 has: an LD can edit the view on
  Mac 2 while a volunteer runs Easy on Mac 1, and the tiles change live. When the open show changes under an app in
  Easy (opened from Mac 2), Easy shows the new show's view; when it has none, the screen says "<show> has no Easy
  view." with only Leave Easy, which then asks no code.
- **EZY-16** **The phone remote stays as it is.** The phone page (RMT) gains nothing here; Easy on a phone or tablet
  is later work on the same view and the same `easy.tap` (IDEA-06). *(Specced 2026-12-16, P2-19: the Easy page on a
  tablet, `remote.md` RMT-17..33; the patch page stays as it is.)* *Borrowed, for later:* MagicQ sizes its remote
  grids for phone (5 × 5) and tablet (10 × 10).
- **EZY-17** **The CPU budget holds** (UI-70): `scripts/app-cpu.sh --easy` measures the Easy screen on the demo show's
  view, at most 5 % idle and 15 % with `--demo`; a level bar's fill is drawn on its own layer (UI-71), and a tile
  redraws only when its playback's state, cue or legend changes. The numbers go in the PR.

### The manual and the run
- **EZY-18** **The manual.** A page *Easy mode* after *Running a show*: what it is for; building a view (sections,
  solo, tiles, Add page, caps, fader mode 1 for a soft fade out, the code); starting in Easy on a volunteer's Mac;
  what a volunteer sees and can do; leaving, and the master code; that the code is an operational control, not
  protection of the show file (as UI-38). Written for any venue.
- **EZY-19** **The run.** `tests/manual/easy.md` on Art-Net, Claude driving: build a view from page 1 with a cue list,
  a solo section of looks and a capped master; the chooser at launch; looks that replace each other and fade; Go at
  fader 0; Grand Master cap and blackout; the keyboard and ⌘Q refused; a wrong and a right code; Mac 2's edit
  appearing live (optional, with `tests/hardware/two-macs.md`'s setup); a show without a view shows no Easy anywhere.
  `tests/hardware/church.md` gains an optional line for VS4-03: a volunteer runs part of the service in Easy.

## Out of scope (later)
- Easy on the phone or a tablet (IDEA-06; now `remote.md` RMT-17..33); colour or position for a volunteer, even within limits; quick palettes in
  Easy (Titan's Venue Mode keeps them); a free layout (QLC+, Eos, Lightkey); a tile that does several things (Eos
  macro buttons); several Easy views per show; users and rights (grandMA3; IDEA-34).

## Owner decisions (P2-18, 2026-12-14: "Akkoord, alles", every recommendation accepted)
1. **What may a volunteer change?** *Recommended:* only what the LD put on the view: looks on and off, Go and Back,
   and level bars with a cap the LD sets (EZY-08, as QLC+). No colour or position: no product researched offers it,
   and it needs the programmer.
2. **Grid or free layout?** *Recommended:* sections of equal tiles (EZY-09). Every product researched uses a free
   canvas, and that is the LD's work and breaks on another screen; sections are built in minutes.
3. **How do you leave Easy?** *Recommended:* an Easy code the LD sets, with the master code for a forgotten one
   (EZY-13, as Titan); without a code a confirm. Not the console lock: the lock stops the playbacks a volunteer needs.
4. **One look at a time?** *Recommended:* a `solo` switch per section (EZY-06, QLC+'s Solo Frame), so the LD sets it
   where the view is built; playback groups keep working beside it.
5. **Start in Easy without asking?** *Recommended:* a per-Mac checkbox (EZY-11, as Titan and MagicQ), off; the
   chooser at launch remembers the last choice.
