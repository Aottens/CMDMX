# CMDMX by Colourmotion

An open-source, native macOS lighting console built on the Avolites Titan way of working:
handles, a programmer, IPCGBES attribute groups, palettes, playbacks with fader modes. You
program the building blocks of a show once and run them as a cue list, as busking pages on a
MIDI controller, or both.

- **Show-proof by design.** The engine is a separate Rust process; if the app hangs or crashes,
  DMX keeps flowing and the app reconnects.
- **Native Mac app** in SwiftUI, built with the Command Line Tools only.
- **Out:** Art-Net, sACN and ENTTEC-Pro-compatible USB interfaces. **In:** any MIDI controller
  and any OSC app, mapped by Learn, with motor-fader and LED feedback; Mackie Control surfaces
  such as the Behringer BCF2000 work out of the box.
- **Beyond the Titan basics:** a rig plan, layered and pixel effects, zones that lay video, NDI and stills over the
  rig, and programming by asking Claude.
- **Fixtures:** the whole open QLC+ library (about 1800 fixtures), plus profiles typed from a
  plain channel list for fixtures nobody has a file for.

**Download:** [the latest DMG](https://github.com/Aottens/CMDMX/releases/latest)
(macOS 14+, Apple Silicon and Intel; all versions under
[Releases](https://github.com/Aottens/CMDMX/releases)). Releases are not notarised
yet: the first open needs right-click › Open, or *Open Anyway* in Privacy & Security on
macOS 15+.

The goal is a well-working general DMX console for any venue and any operator. Its first proof is a full live show
run on it from start to finish: moving-head washes, mixed RGBW / RGB+Lime / RGB pars and theatre spots.

![The main screen: groups, gel colour, position and gobo palettes, function keys, keypad, softkeys and playback faders](docs/screenshots/main-screen.png)

*The main screen on a test show of 62 fixtures: groups, LEE gel, position and gobo palettes, twelve spots in the
programmer (red) on L126 Mauve, and the cue list running by itself.*

![CMDMXVIZ: the same show in 3D, magenta and light blue spots in haze over a stage with three trusses](docs/screenshots/visualiser-show-colour-run.jpg)

*The same show at the same cue in CMDMXVIZ, our 3D visualiser, lit from the DMX each lamp gets.*

![The Plan window: a rig from above in its live colours, with two zones drawn as frames](docs/screenshots/plan-window.png)

*The Plan window: the rig from above in its live colours; the zones Kerstavond (a video) and Achterwand (a colour
wave with a ripple on top) colour the fixtures inside their frames.*

## Status

Phase 1, under active development, not yet trusted for a full show. CMDMX has driven a real 56-fixture rig through a USB
interface: fades comparable with Lightkey, and `kill -9` mid-show dropped no DMX frame. Phase 2 is well along: the rig
plan, effect layers and pixel effects, zones with video and NDI in planes and volumes, the media library, and
programming by asking an assistant. Next: Easy mode on a tablet (WRB-03..05), then the first full show on CMDMX (VS4-07
with VS8-01, then VS4-03); a second Mac on the console, built, its run on two Macs (LNK-05). Beside it run the desk
(HWB-10, HWB-11) and CMDMXVIZ, our 3D visualiser, a preview in the next release that opens MVR plots, draws gobos and
cuts beams with trusses ([spec](specs/modules/visualiser.md)).
[`STATE.md`](STATE.md), [`BACKLOG.md`](BACKLOG.md), [manual](https://aottens.github.io/CMDMX/).

## What works today

**Output**
- The engine runs at 40 Hz and sends every patched universe over Art-Net, sACN and USB (ENTTEC
  Pro protocol). A universe gets Art-Net and sACN by itself when its first fixture is patched;
  outputs are part of the show and can be added, changed, named and removed on the Output screen
  without the others dropping a frame. A named node reads `FOH USB-DMX (serial #3)` in messages and logs.
- The Eurolite USB-DMX512 PRO MK2 drives real dimmers and LED pars (250000 baud, about 33 Hz).
  The port chosen on the Output screen survives a restart; unplugging and replugging needs no
  restart. `--no-artnet`, `--no-sacn` and `--no-serial` silence a protocol for one run.
- A node that goes wrong or recovers says so once on the message line, and the engine keeps its last
  200 messages, so a restarted app gets them back. A click on the line opens the *Messages* sheet with
  the history, a count shows the warnings you have not seen, and a click on a status dot opens its screen.
- The message line shows good news (a notice, such as an autosave that works again) in the text colour, a warning
  in amber and an error in red.
- While the engine runs the Mac does not go to idle sleep, with or without the app; if macOS
  refuses that, it is one warning and output carries on. In console mode the display stays awake too.
- After a stall (the Mac froze for a moment) output carries on at its normal rate, without a burst
  of the missed frames; a running fade is where it should be.
- If the app hangs or is killed, output runs on without a dropped frame; the restarted app shows
  the live faders, cue and programmer.
- If the engine dies, the app starts it again within seconds, also one it adopted after an app crash, and
  says plainly which show is back and that nothing is running, once it is so. An engine that keeps failing is
  tried less often, down to every 30 s, under one steady line, for as long as the app is open.
- An app that was using another engine (one started by hand) starts its own engine at once when that one goes,
  with its own last show, and says so in Messages; it then stops it on quit like any engine it started.
- **Lock** in the status bar, ⌘L or the softkey covers the console with a code keypad: DMX, running playbacks and autosave go on, every
  control and surface input stops, and quitting refuses until the unlock. A Flash or Swop held when the lock comes still
  ends when you let go. An operational control, not show-file protection. A code saved on this Mac lets a surface's
  `key lock` lock at once; only the Mac unlocks.
- **Easy mode** for volunteers: a show with an Easy view opens in a screen of large tiles (looks on and off, one at a
  time in a solo section; a cue list's Go and Back, where a Go at fader 0 runs its first cue; capped faders and Grand
  Master; blackout), chosen at launch, with **Easy**, ⌘E or `--easy`. Keys and quitting do nothing there and the menus are grey;
  **Leave Easy** takes the view's code or the master code. The engine decides what a tile does. The view is built in
  the **Easy** editor (sections, tiles from the playbacks, Add page, drag, caps, the code, Try Easy), and a volunteer's
  Mac can always start in Easy.

**Patch and fixtures**
- A plain dimmer (`Generic` / `Dimmer`, 8-bit and 16-bit) is always in the library, also without the QLC+ set.
- Browse the library by manufacturer, pick a fixture, set mode, count, address and user number;
  clashes are refused. Move, renumber, rename, change mode and remove.
- Multi-select in the patch table: Shift/Cmd-click a range and move it back to back, renumber
  it, name it ("Par 1…6"), change its mode or remove it in one checked step.
- Find in the patch table by number, name or model; the Add panel can fold away, and Number and Address start over after an Add.
- Copy a patched fixture with all it has recorded, parked until it gets an address; two ranges can swap addresses.
- Update a patched type from the library in one undo step; duplicate any library type and delete your own.
- A lamp's dimmer is found by its name and ranges, so blackout and the masters reach it; CMDMX names the lamps they do not.
- Auto groups on Add: an `All <model>` group and a `<count> <model>` group, in the first free group numbers.
- Behaviour per fixture at the output: invert, limits, offset, curves and Swap Pan and Tilt, with `INV`, `LIM` and `CRV` tags in the
  patch; Freeze holds an attribute's output through cues, the Grand Master and DBO (`FRZ`).
- Lamp macros: **Lamp on**, **Lamp off** and **Reset** on the selection hold each fixture's control value for its own time,
  read from QLC+ and GDTF files or set in the profile editor; Lamp off and Reset ask first.
- Patching by RDM over Art-Net: the Patch screen's RDM tab finds the fixtures behind an RDM-enabled Art-Net node with
  their labels, address and mode, identifies one, sets its address or mode, and patches them by their labels, or as the
  type picked in Add, in one undo step. Tested against a simulated node; a real node's run waits for one to be bought.
- Removing a fixture or changing its mode also reaches effects, in cues, palettes and a cue running now, and
  a warning names each palette that holds something the new mode cannot do; Undo brings it all back.
- Fixture Exchange: give a range another type and mode. Number, groups, cues and palettes stay, wheel values move to the
  slot of the same name, one line names what dropped, and Undo brings it all back.
- Park a fixture that is not hung: it keeps its place, groups, palettes and cues but is dark, cannot be selected and
  frees its channels; Unpark puts it back. A move or add onto used channels can park what it covers. In the app
  a parked row is greyed, "parked (was 1.37)", with Park and Unpark in the Selected panel; its tile shows `PARK`.
- A profile editor for channels, defaults, wheel slots and emitter auto-mix (CIE colour and
  output per emitter); profiles are saved into the show.
- GDTF files (the manufacturers' own format) convert into profiles in the engine, with cells
  from the fixture's geometry and each emitter's measured colour kept for later calibration;
  Import GDTF… in the Patch screen's Add panel saves one as a user profile and shows what each
  channel became; the original file is kept beside it for the visualiser. The engine also writes any profile back out
  as a small GDTF 1.2 file (modes, channels, slots, a body by kind and a beam per cell), so the coming MVR export can
  carry every fixture.
- An MVR file (a designer's plot, as Vectorworks writes one) patches and places its fixtures in the engine: first a plan
  (numbers, addresses, clashes), then one undo step that checks every fixture before it patches any. Its GDTF files
  become user profiles with their file kept, and the MVR becomes the show's stage file when it has none.
- The engine writes the show back out as an MVR: every fixture with its number, address, mode and place, a GDTF file per
  profile (the kept file when it still matches, else one made from the show's copy), and the stage's layers and models
  without their fixtures. Importing that file into a new show gives the same patch.
- **File › Import MVR…** shows the plan in a sheet: number, profile, mode, address, place and any clash per fixture, a
  tick to leave one out and an offset in metres, each change asked of the engine again; a clash keeps Import waiting.
  **File › Export MVR…** saves the show's rig as an MVR. On a second Mac both are greyed: they are done on Mac 1.
- A phone remote behind a login set on the Remote screen: the engine serves a patch page on the network (port 7320),
  shown as an address and a QR code. On the phone: the fixtures in number order with search, a card to rename and
  readdress, and Previous / Next with Highlight following, so walking the rig is one tap per lamp. Park and Unpark
  on the card, and Park and move when a new address is taken.
- A second Mac on the console: behind a password set on Mac 1 (`link.set`), the engine opens the whole console on the
  local network (port 7322, found by Bonjour as `_cmdmx._tcp`). On Mac 2, **File › Connect to a Mac…** lists the
  consoles Bonjour finds or takes an address, keeps the password in the Keychain, stops Mac 2's own engine and shows
  "On <Mac 1>" in the status bar; it retries when the network drops, connects again at the next launch, and
  **File › Use this Mac's engine** goes back. Quit on Mac 2 leaves Mac 1 running. **Network** on Mac 1 turns it on
  and off, with this Mac's addresses and the Macs connected. Mac 2 opens Mac 1's shows and imports GDTF from its own
  disk; media import, Collect, the engine log and CMDMXVIZ wait for Mac 1, their buttons say so. The manual's
  *Operating from a second Mac* walks through it, with what is shared and why to keep it off public Wi-Fi.

**Programmer**
- Groups with legends: Record, Copy, Move, Delete and Set Legend on the Groups window, group masters
  follow a Move
- Select fixtures and groups, Fix ±1, odd/even, a Titan-style command line
  (`201 Thro 205 @ 50`), wheels, and the console keypad with command history. The command line
  already selects and sets single cells of multi-cell fixtures (`901 . 2 @ 50`, a colour on one
  cell over the fixture's colour), and cues, groups and palettes store those cell values
  (`901.2`). In the app a fixture button shows its cell count, Unfold lays the cells out as
  buttons right after it (`901.1`, `901.2`, …), and the Programmer and cue view list cell rows; Remove in the cue view takes a single cell's
  value out of a cue, and a cell value a cue list lets go fades back to its fixture (and one coming in fades from
  where the cell is).
- The Fixtures window: a named button shows its model under the name, Find matches number, name and model and Return
  selects the matches, and a selection made elsewhere (a group, the command line) brings its page and fixtures into
  view, with a dot on each page tab that holds a selected fixture. Buttons keep their place (page and slot), and
  Move takes a button to an empty slot, a new page, or swaps it with another. ⇧-click selects a range from the last
  button tapped and a box dragged over the buttons selects what it touches, both in window order, so Fan follows it.
  In Colour, Playbacks and Shapes a Fixtures | Groups | Plan switch in the title shows the Groups window or the rig
  plan there instead, remembered per workspace.
- The rig plan: the stage from above with every placed fixture in its live colour at its intensity (a pixel bar as its
  cells), front at the bottom. Symbols grow with the zoom and show their kind (mover, bar, wash, dimmer, other), keep
  their colour as a rim at 0 %, and carry their number and marks inside; Fit shows all, Expand fills the screen with
  the Fixtures window. Zoom, pan; tap to select, and a box selects in the direction you drag it, so one
  box sets the order a Fan follows. Edit places the rig: drag fixtures in from the Not placed strip, snap to a grid
  (the held fixture snaps, a selection keeps its shape), Line, Grid, Circle, Align and Distribute on the softkeys, and
  X, Y, Z and Rot in the Patch table.
- The Plan window: Pop out (or ⇧⌘P) puts the rig plan in a Mac window of its own, for a second screen or full screen,
  with its own zoom and Edit; keys typed there go to the command line, and it reopens where it was.
- Every workspace keeps what you left in it (Find text, page, scroll positions, Shapes' Raw) while you are in another
  workspace or on a screen such as Patch or Output.
- Blind: the Blind button (or a surface key) keeps the stage as the programmer was while you go on programming,
  with a violet frame and a BLIND tag; playbacks stay live, Highlight waits, a stored change to a cue or palette on
  stage asks first, and leaving asks what to do with the programmer and can fade the changes in over a typed time.
- Edit a palette: Edit, then tap the palette, sets the programmer aside and selects the palette's fixtures with its
  values, with an EDIT tag and the cell outlined; *Save palette* merges the change in as one undo step and *Cancel*
  drops it, and either gives the programmer back. In Blind the edit stays off stage.
- Fixture info: a right-click on a fixture button shows its type, address, groups, cues and palettes, and for each
  attribute why it has its value ("Dienst Q2 gives 100 %, tracked from Q1, Master Zaal (3.8) scales it to 0 %"), live while open; a tap on a row goes to that playback's page.
- Live output on the fixture buttons: the stripe along the bottom shows each fixture's colour at its intensity as it
  leaves the console, masters, Grand Master, DBO and effects included, so a chase runs across the buttons.
- The Views screen: Intensity (a block per fixture with its level and what gives it, `=` tracked and named by the cue
  that stored it, `~` effect), Grid
  (a row per fixture, a column per attribute, with palettes or sources) and DMX (a line's 512 channels as 0–255,
  each fixture tinted, a tap names the attribute), live while it is open.
- A palette on one line: when a fixture's values in one attribute group all come from one palette, the Programmer,
  the Cue view and the Grid show it once (`■ Warm`); a right-click shows the values.
- Fan: the Fan key (lit while on) makes a wheel spread its change over the selection order as a
  Line, Mirror, Wings or Arrow curve, picked on the Fan softkeys and shown as `FAN <CURVE>` next
  to the wheels (Pan spread, a rainbow on Hue); a `fan` control action puts it on a button.
- Selection orders: the Order softkeys Reverse, Shuffle, Sort and Revert the selection; the
  Pattern softkeys lay Odd/Even, 1 in *n*, *n* in *m*, Blocks, Divide, Outside in or Inside out
  over it (an amber `GRID 1 IN 3 · 2/3` tag, Fix ±1 or Next steps through it); with Fan on its
  softkeys keep Next, All, Order and Pattern. Fan, effects, palette
  overlap, groups and cues follow; the Effect editor has Flip and Reverse/Shuffle/Sort. A cue's
  fixture order (who starts first on an overlap) is edited by tapping in Playback Options ▸ Times.
- Colour as one value per fixture: HSI, RGB, CMY or Kelvin wheels or a colour picker with
  CTO/CTB correction steps and a LEE gel book (search by number or name, `Lee 201` on the command
  line, LEE's whole colour range). Extra emitters (White, Lime, …) are driven directly, or auto-mixed
  from the picked colour on types where the profile editor switches it on (a white on an RGBW par
  comes from its White LED).
- Locate, Highlight with lowlight, Off (per attribute group or one attribute), Rem Dim, and
  Clear with a choice of what LTP attributes do; `3` then Clear fades the programmer out over 3 s.
- **Flip** puts selected moving heads on the other side of their yoke, same beam: tilt mirrored, pan half a turn
  towards the middle of its range, into the programmer so it can be recorded; a second Flip goes back.
- **Align** copies a fixture's or a group's values onto the selection: tap the source, pick the attribute groups,
  Programmer or All, Repeat or Spread over a group, palettes kept as palettes or as values; one Undo takes it back.
- `@ + 10` and `@ - 10` move the selection's level from where it is, in the programmer or on stage, clamped at 0 and
  100 %. A wheel goes from 0 to full in 255 points of drag. All with an empty programmer says so.
- Type a value, then click a wheel's name: `50` on Pan is the middle of each fixture's range, `240` on Hue is blue,
  `3200` on the K wheel is 3200 K, and `3` on a gobo or colour wheel is each fixture's own third slot; a slot past the
  last is refused ("Gobo has 22 slots").
- `@ @` is full; with *Channel levels* at one digit, `@ 5` is 50 % as on a Titan.

**Palettes**
- Colours, positions and beams recorded as on Titan (Global/Shared/Normal decided
  automatically), applied by tap or `Palette 3 Enter`, snapping or fading with fixture overlap. A Normal palette that
  fits none of the selection says how to add those fixtures: set them and Update the palette.
- Cues and playbacks keep a reference, so changing a palette changes every place that uses it.

**Effects**
- The Shapes workspace (F5): select fixtures, tap a look (dimmer chase, circle, rainbow wave,
  …) and it runs at once around the current look; Size, Speed (BPM, Tap, BPM and Rate masters)
  and Spread on the screen and the encoders, a strip with a dot per fixture, wings, groups,
  blocks, direction and a colour list under More. The attribute tabs take the encoders back (I for
  the Dimmer), FX brings the effect wheels; an effect on dark fixtures says so.
- Shapes beyond the basics: pulse, half sine, flicker, lightning and burst; ballyhoo, spiral, star and random position;
  fire and water, with looks such as Candle, Lightning, Strobe burst, Fire and Two-colour bounce. The Effect window's
  shape row swaps an effect's shape and keeps the rest.
- Effects record into cues (a timed Go carries a circle on or crossfades to the next effect, the
  fader scales them) and into palettes ("circle around the pulpit" on any selection).
- Per playback, *Shape size* keeps shapes at their recorded size or lets only dimmer shapes follow the fader, and *Mask
  shapes* holds an earlier playback's circle still on the fixtures of a later cue. A held Swop stops the other
  playbacks' shapes, all of them or only the dimmer shapes (*Swop stops*).
- Size masters 1–4 shrink or grow every shape that follows them with one fader; their level is saved with the show.
  A playback can put all its shapes on a speed or size master (the service list on Rate 1 slows every shape in it)
  and let its fader set their speed, up to the recorded speed or twice it.
- An effect can run a number of cycles and stop at its base: a lightning that flashes once on Go, a wave rolled once
  through the pars (each fixture starts in turn). A chase can run one round and release itself, and Go starts an
  ended chase again; effects on chase steps carry on or crossfade over the step's crossfade.
- Effects can be layered: an effect added on top (*Add*) works on what runs below it, so a tilt wave rides on a cue's
  circle and a hue shift turns a rainbow, while a plain tap still swaps the look. A later cue can add a layer on a
  tracked effect; dimmer shapes of several playbacks merge as intensities; per playback, *Shape behaviour LTP* lets a
  later value stop its shapes until its next cue. In the app: *Add layer* in the Looks window, *Stack* under the
  Effect editor's More, a **+** on an adding row of the Effects window (top layer first, a swipe removes one), and
  *Shape behaviour* in Playback Options.
- Step effects: record a short list of looks from the programmer, step by step, then play it as an effect. Each step holds a value or a palette per attribute (a position palette points each spot at its
  own place), with its own time, fade and curve; size mixes from the base or plays the steps around the cue's
  position. Steps record into cues and effect palettes, and a Go keeps the clock of the same steps. In the app: the
  *Step effect* tile in the Looks window, *Add step*, *Update step* and *Finish* on the softkeys, and a strip of the
  steps in the Effect editor with Time, Fade and Ease per step, a drag to reorder and a swipe to remove.
- Spreads: an effect's size and speed can run from the first fixture to the last (*Size →*, *Speed →*), shaped by
  wings, groups, blocks and flip as the phase is: a dimmer wave full at both ends and a quarter in the middle, or
  spots circling faster towards one side, each on its own clock until a Restart. *Beats* can follow the spread (one
  fixture per beat, whatever the selection) or a step effect's steps, and an added layer joins the clock under it so
  two layers at a phase of 180° never peak together. In the app: *Size →* and *Speed →* fields in the Effect editor
  and on the wheels' third page, *Spread* and *Steps* beats chips, and the spread strip drawing each dot at its size.
- Pixel effects: a picture laid over the fixtures' places on the rig plan (bands, rings, a sweep, noise, scrolling
  text or an imported PNG or JPEG), sampled at each fixture or at each cell of a bar, as colour, as dimmer from
  brightness, or both. They run, record and crossfade like any effect; five Pixel looks start them. The Effect editor
  picks the source, output, angle, zoom and repeat, imports images, and shows a dot per fixture or cell where a drag
  moves the centre; the Patch table's *Pitch* sets the distance between a bar's cells.
- Blending layers: an absolute layer can be *Over* (its own value), *Add*, *Max* or *Multiply* on what lies below
  it, so a cyan and a magenta layer both show, a dimmer wave dims a cue's look and a ripple lays its rings over a wash.
  The effect wheels follow the effect: what it does not use is left out, and a pixel effect turns Angle (endless),
  Zoom and Repeat on the wheels. In the app: the *Blend* chips under *Stack*, in the map editor too.

![The Shapes workspace: the Pixel looks, the Effect editor on a Radial source and the effect wheels](docs/screenshots/effect-editor.png)

*The Shapes workspace with the Ripple pixel look on eighteen pars: the Effect editor's source, output, stack and
blend, and Size, Speed, Angle, Zoom and Repeat on the wheels.*

**Zones and media**
- Zones in the engine: a rectangle on the rig plan holding a stack of up to eight layers (a colour, bands, rings,
  noise, text, an image or a video file), each with opacity, a blend (Over, Add, Max, Multiply, Screen), a move, turn and scale,
  tint, brightness, contrast and a mask, composed into one picture that every fixture or bar cell inside the
  rectangle takes as colour, dimmer or both, on top of the playbacks and under the programmer. Saved in the show and
  undoable. A layer can show a live NDI picture from the network (NDI Tools installed on the Mac; CMDMX ships no NDI
  library): a source that goes silent turns transparent and comes back by itself. Videos (MOV, MP4, M4V; a phone's
  portrait clip plays upright) are copied into `~/Documents/CMDMX/Media` and decoded by a helper process; if it
  stops, the lamps hold the last picture and it comes back by itself. A zone is a fixture on its own handle (`Zone 1`
  on the keypad): its Intensity and each layer's opacity, content, move, turn, scale, tint, speed and brightness are
  recorded in cues and palettes, fade on a Go, release and answer to masters; each layer keeps a content list, and a
  cue crossfades one entry into the next. A zone can stand in space: on the floor plan (Top), across the stage facing
  the audience (Front), along its side (Side) or tilted, with the picture upright and a depth range that takes only
  the truss or only the floor, or fill a box in space: a volume, where a picture runs through the third axis and
  three contents live in 3D (a wash rising from the floor to the truss, shells out from a point, 3D noise).
- A media library in the engine: stills (PNG, JPEG, HEIC, TIFF), videos and NDI sources kept by name, imported
  several at once into `~/Documents/CMDMX/Media`; each entry knows which zone layers, masks, cues and palettes use it,
  can be renamed, tagged, replaced or removed (not while used), and a file that moved is found again by its contents.
  *Collect media* writes a show and its files into one folder for another Mac.
- The *Media* window (⇧⌘M, or *Media* on the rail): the library in a grid or list with tabs, search and tag chips; drop
  files from Finder to import; a playing preview, Used by (jumps to the zone's layer in the Composer), Rename, Tags,
  Replace…, Reveal and Remove (dimmed with the reason while used); Remove unused and Collect media…. Its entries drag
  onto Composer layers and the Effect editor's image well; the Composer's browser and that picker list the same library.
- The Plan from above, from the front and from the side: **Top · Front · Side** with the same symbols and colours,
  heights by drag or with **Height** (one height, or an even line), and zones drawn in the view they stand in. The
  Composer sets a zone's plane, tilt, depth range or volume, and offers the 3D contents on a volume.
- Zones in the app: each zone is a named frame on the Plan with a faint fill of its picture; in Edit a *Zone* tool
  draws one, *Zone from selection* puts one around the selected fixtures, and handles move, resize and turn it. The
  *Composer* window (⌥⌘Z, or *Composer* on the Plan) lists the zones with live pictures, shows each layer as a card
  with its preview, opacity, blend and an eye, the chosen layer's controls and content list, and a browser of
  generators, videos (with thumbnails) and NDI sources to drag onto a card. *New zone* offers *Ambilight* (the rig
  follows an NDI picture such as the presentation screen; with none sending it takes a source by name and says so), *Colour wave*, *Ripple from the centre*, *Text* and *Video*,
  each at Intensity 0. Changes go through the programmer; the window reopens where it was.

![The Composer: the zones with live pictures, the Achterwand zone's two layers as cards, the chosen layer's controls and the media browser](docs/screenshots/composer.png)

*The Composer: a Linear layer under a Radial one blended with Screen, and the library's stills and videos ready to
drag onto a card.*

![The Media window: stills and videos in a grid, with a video chosen and its facts, Used by and tags](docs/screenshots/media-window.png)

*The Media window: the video under the Kerstavond zone, with its size, length, where it is used and its tag.*

**Playbacks, cue lists and chases**
- Record the programmer onto a handle; Replace/Merge/Update, Copy/Move/Delete, Titan paging
  locks, fader modes with fades and kill point, Flash/Swop/Latch, legends with icons, and DBO. Release fades
  intensity too, over the release time. Release twice releases everything; Release and a page button releases that page
  or all but that page.
- A green bar on a page button says a playback on that page runs, so page 2 tells you something on page 1 is up.
- Copy, Move and Delete take several playbacks, palettes or groups at once, keeping the gaps (Retain Layout) or
  closing them (Bunch Up), and a Move can swap what is in the way; Delete takes several cues of a list. One refused
  item refuses it all, and it is one undo step. In the app you pick them with ⇧ for a range, ⌘ to add or drop one and
  an All softkey; Menu latch keeps Copy, Move or Delete armed after each action. A whole page copied to an empty page
  takes its legend along, a whole page deleted loses it, and the confirm names it ("page 2 Pasen").
- Level bars never jump: a click on a strip, group master or the Grand Master changes nothing, a drag
  moves the level by the distance dragged.
- *New cue times* in Playback Options ▸ Settings: the delay, delay out, fade in, fade out and overlap that cues recorded
  from then on start with; an existing cue keeps its own.
- Delay out and fade out are *As In* until you type a time: empty, they follow the delay and fade in. A show saved
  before this keeps its output; a show saved with this release does not open on an older engine.
- A number the engine refuses goes back in its field half a second later.
- Cue lists with Go, Back, Go to cue, links, loop and tracking (Block, Cue Only, Solo), times per
  attribute group, a Go block, a Cue list window with a Times view that sets one time on many cues, View and ⋯ on
  each row, a one-cue playback shown on a tap, and a Cue view that follows every change, Undo included, where you take out a
  value, an effect or a whole fixture, or set a value Off and On again. Include loads a cue back into the programmer,
  and Update offers what it can store into, cues and palettes, on softkeys. Create List and Create Chase stay in
  Record, so a list is built by making a look and tapping its handle. The current cue reads large and
  green, the next small and grey. Playback Options shows only what applies to the playback type. With the list's
  fader at 0 the Go block reads `fader 0 % · no output`. A second Go within half a second is ignored with a warning, so
  a double press on Space never skips a cue (*Ignore a second Go within*, 0 for none). The Cue list window follows the
  live cue, with a Follow toggle; a hand scroll lasts until the next Go.
- A new playback or cue names itself after what it holds ("Front · Blauw": the group with exactly its fixtures and the
  palettes it uses, else the fixture numbers), with a Legend softkey right after the store (*Automatic legends*).
- Move In Dark: a cue list set to Early or Late (the Cue list tab of Playback Options) moves a dark mover to the
  position, colour and beam of the cue that lights it next, a second after the cue completes and over two, so it never
  swings into place in view; a cue in between leaves it there, *No move in dark* on a cue's Times tab keeps a quiet
  moment still, and a small MID on the strip and in the Cue list window shows while fixtures move.
- Move or Copy a block of cues, a song of four for instance, to a number, after the last cue or into another list; a
  cue in the way refuses the block instead of renumbering, and one Undo takes it back.
- Chases at a BPM with crossfade and direction, Tap tempo, and BPM and Rate masters that drive
  several chases at once. The Go block sets tempo, crossfade and direction; Back runs a chase backward and Go forward
  again, as on a Titan, and an encoder bound to `speed`, `xfade` or `direction` does the same from a surface.
- Unfold a cue list or chase onto the faders, in the app or from a surface: each fader plays one cue's look with its
  times beside the list, both buttons flash it, the pages are cue pages, and a bar names the list with Exit Unfold.
  Record, Update, Copy, Move, Delete, Set Legend and Options work on a strip's cue; Insert puts a new cue before it (Q1.5).
  Speed masters, deck keys and surface taps keep the playback page you were on.
- Group masters: a group on a fader masters its fixtures' intensity (Scale, HTP, Limit or Take
  Over), whatever puts them there. A master that holds its group down shows an amber GRP tag from any
  page, is listed in Active playbacks and is named when a show opens.

**Control**
- Any MIDI device: enable it, press Learn, click a fader or key on screen, move the hardware
  control. Motor faders and LEDs follow.
- Mackie Control surfaces (BCF2000, X-Touch, iCON): motor faders follow the page, Bank changes
  the page, Channel scrolls when a page has more faders than the surface. Behind a MIDI interface
  a surface is recognised when it is switched on and gets its profile, motors and lamps.
- OSC, once switched on: a tablet sends to port 8000 and gets faders, page, cue and messages
  back on 9000; an existing layout's own addresses can be learned, so it needs no editing.
- A ready TouchOSC Mk1 layout for an iPad ([`touchosc/`](touchosc/), regenerated for any faders
  per page): faders with legends, page, Go/Back/Stop with cue texts, GM, DBO and the message line.
  `touchosc/serve.sh` puts it on the iPad over wifi, no TouchOSC Editor needed; checked on an
  iPad mini.
- Elgato Stream Decks (Original, MK.2, Mini, XL, Neo, +, Pedal) driven by the engine itself, no
  Elgato app needed: a fresh deck gets playback keys, page and Go, each key drawn with the
  playback's legend, colour, level and state. The Control screen draws the deck on screen, where you link keys by
  dragging a playback, Go, a page or the GM onto a key, by right-click or by Learn; a deck has its own pages. Keys copy
  and move to any page, and a page clears in one go.
- Mappings can be renamed and duplicated, a profile too, and their device pattern changed on the Control screen.
- Programming from a surface: with the app open, a surface's keypad types into the app's one command line
  (`BCF2000 › 1 Thro 4 @`), its Record, Update, Copy, Move, Delete and other function keys arm the app's buttons,
  and while one is armed a handle, group or palette press on the surface is the target.
- Bindings keep their numbers: deleting or moving a group, palette or playback names the controls that point at it, and
  the Control screen marks a binding to nothing in amber.

**Programming with an assistant**
- Claude in Claude Desktop or Claude Code reads the show and programs it by asking: groups per fixture type, colour
  palettes, a cue list from a running order. `cmdmx-mcp` in the app talks to the engine as the app does; the
  **Assistant** screen gives the setup line with Copy.
- It changes nothing until you switch **Allow the assistant to change the show** on (off at every start), with a banner
  and **Off** while it may. It never opens, renames or deletes a show, touches outputs, RDM or the remote, or locks;
  each change is one Undo step and a line in the engine log.
- With CMDMXVIZ open, it builds the stage too: it reads the parts, adds, edits and removes room, decks, trusses,
  screens and glTF models by their numbers, and looks at a 1280 × 720 picture of the scene to check its work, under the
  same switch (on its own, **A** in CMDMXVIZ allows it, with a banner).

**The visualiser**
- CMDMXVIZ comes with the app: **Window › CMDMXVIZ** opens it on the open show and quitting CMDMX quits it too
  (`cmdmx-viz` from the source runs on its own). It shows the rig in 3D: a body per patched fixture by kind
  (mover, wash, bar, dimmer, other) where the Plan places it, the unplaced ones in a row behind the stage under
  *Not placed in CMDMX*, each with its number and name (inside the room when the stage has one); **N** shows the
  number over every placed lamp too, kept in the stage file.
- The window: a sidebar of icons down the left (the tools, Add, the layouts, Numbers, house light, haze, beam quality,
  Inspector), each with a tooltip of its name and key, and an inspector down the right that shows the stage with
  nothing selected, or a lamp's fixture, patch, place, optics and live values (a swatch per cell), a part's kind,
  sizes, place and colour, or what a selection shares.
- Split views: the sidebar splits the stage into one, two or four views, each its own type (Perspective, Top, Front,
  Back, Left, Right) from its heading; a double-click on a heading fills the space with it. The view under the pointer
  takes the input: an orthographic view pans and zooms toward the pointer, **F** frames that view, and a drag moves in
  its plane. The layout and the types are kept in the stage file. Four views: 30 fps in *Fast* with a large rig lit.
- The stage around the rig: room, decks, boxes, stairs, screens, LED walls, trusses with their diagonals, pipes and
  imported glTF models, kept as `<show>.mvr` next to the show (an MVR file other visualisers open); it follows a switch
  or rename of the show, and an unreadable file is kept aside. Without a file, a deck set by `--deck` and `--deck-height`.
- A lit fixture's lens glows in its colour, brighter than white at full so it blooms (most when it faces the camera,
  not when hidden), and the picture keeps saturated colours; it draws a see-through beam, as wide as its lens, to the first part it
  meets or the floor, with a pool of light lying on that surface; cells light apart, and masters, the GM and DBO darken
  it as they darken the output. Beams are soft or hard by kind: brightest on the axis, fading to the edge and along
  their length, so a wash looks soft and wide and a mover a hard spot; a wider zoom spreads the pool thinner.
- A house light lights the stage for placing: the sun in the sidebar (upper half up, lower half down), or `[` and `]`, set it from 0 %
  (only the lamps) to 100 % in steps of 10; it is kept in the stage file, and a new stage starts at 30 %.
- Haze under it, the cloud, or `{` and `}`, from 0 % (no beams, only pools and lenses) to 100 % (the brightest beams
  and a light fog in the air, in the house light's colour); kept in the stage file, a new stage starts at 50 %.
- A beam is the light the haze scatters towards you, worked out per pixel by a shader: brightest at the lens and on its
  axis, soft at the edge, fading along its length, brighter looking into it; overlaps add up. Every fixture gives the
  same light, so a wide wash is a soft glow and a mover's beam stands out of it; a deep blue reads as bright as the eye
  sees it; in *Full* the haze is a little uneven and drifts. **B** switches *Full*
  (a few samples through near beams, 60 fps with a small rig on a MacBook Air) and *Fast* (one per beam: 60 fps with
  200 beams).
- Gobos: a gobo cuts the beam into shafts in the haze and lies as a picture in the pool; it shakes, turns, zooms and its
  wheel runs as the DMX says. The picture comes from the GDTF file or the QLC+ library, else one of twelve stand-ins,
  which the inspector names; 60 fps with 34 spots and every gobo in on a MacBook Air.
- Trusses in a beam: a beam goes on past a truss or a pipe, and each of its tubes throws a shadow, a dark line through
  the haze and on the floor and the parts behind it, that moves smoothly with the head.
- Every change to the stage is one undo step: ⌘Z and ⇧⌘Z in the window, the last 100; a change is written at once
  when CMDMXVIZ quits.
- Tools: Select (**V**), Orbit (**O**), Pan (**H**, or Space held), Zoom (**Z**) and Frame (**F**), each with its
  pointer and a hint line under the view saying what a drag does; Esc goes back to Select.
- Placing by hand: **Add** (**+**) opens a list of the parts and *Import model…*; a part's ghost follows the pointer,
  standing on the deck, box or stairs under it or the floor (a truss or pipe hangs at 4 m with a line down), on the
  plan grid (⌘ freely), red where it cannot go; a click places it in one undo step, ⇧-click places more, Esc stops,
  Return places it at the middle of the view, and a part dragged from the list lands where it is let go.
- Drag orbits, ⇧-drag or two fingers pan, scroll or pinch zoom, **F** is the front view and **P** the frame rate: 60 fps
  with a 56-fixture rig and the Demo rig all lit on a MacBook Air. Without CMDMX it says so and waits; a drop keeps the
  last picture, dimmed, until CMDMX is back.
- It reads every lamp's DMX through its profile: movers turn their yoke and head, beams follow pan and tilt, widen with
  zoom and flash with strobe (a channel named Shutter too), and a place's tilt and roll hang the body; 60 fps with every mover in an effect.
- A fixture imported from a GDTF file (inside CMDMX, its kept file) is drawn from that file: its parts and glTF models
  (a 3DS model or a primitive as a box of its size), pan and tilt about the file's own axes, and its beam from the
  file's lens with its beam and field angles, or its beam type when the file leaves them equal. An unreadable file
  keeps the kind's body and says so in the status line.
- Pre-vis by hand: a click selects a lamp or a part with an outline (⌘-click adds or removes, Esc clears); dragging
  the selection moves it on the show's plan grid (⌥ up and down, ⌘ freely), a lamp let go near a truss or pipe hangs
  under it (⌃ places it freely), and a drag is one undo step: lamps in CMDMX, where the Plan follows, parts in the
  window. A locked CMDMX refuses the move and says why; on its own CMDMXVIZ moves only the stage.
- Numbers by hand: the inspector's fields take the selection's numbers (a lamp's place, turns and cell pitch, a part's
  sizes, place, turns and colour, "—" where the selection differs); a number typed and Return moves every selected lamp
  in one step in CMDMX, or the parts in one stage step; ⌫ removes the selected parts.
- Handles: the selection gets arrows to move it along x, y or up (on the plan grid, up in 5 cm steps) and rings to
  turn `rot`, `tilt` and `roll` by the turn step the inspector sets (15°, 22.5°, 45° or 90°); ⌘ moves and turns freely,
  each lamp or part turns about its own place, and the move or turn shows beside the handle. One drag is one undo step.
- On its own, without CMDMX: `cmdmx-viz --show <file> --artnet` or `--sacn` takes the patch and places from a show file,
  reads it again when it is saved, and says which line has gone quiet.
- Other programs' MVR files: a stage file another program wrote (or the plot **Import MVR…** made the show's stage)
  shows its trusses, supports, screens and objects as glTF models, keeps them when CMDMXVIZ saves, and says how many it
  skipped (3DS only, or a missing file). `cmdmx-viz --mvr <plot.mvr> --artnet` runs on an MVR alone: its fixtures at
  their addresses and places, drawn from the file's GDTF bodies, its stage around them; the file is only ever read.

**Show, undo and app**
- A delete says what it does before you confirm: how many cues on how many playbacks use a palette, a running playback's output ending, the live cue; under Patch's Confirm remove, where a fixture is used and what ends up empty.
- Esc goes one level up on every screen, whatever Keys says, and never changes the stage; opening a screen disarms.
- Titan's PC keys on ⌥ whatever Keys says (⌥C Clear, ⌥R Record, ⌥⇧U Update, ⌥1–⌥7 the softkeys, …), Page Up and Down
  for pages, and a *Console* menu that lists them all; with Keys on the numeric `/` and `*` are Thro and `@`.
- When the engine stops unasked, Messages says why with its panic line from the log; *Show engine log* opens it.
- With Keys off, a Mac key or a click on the command line says how to turn Keys on. An armed function's own message goes when it disarms; a warning stays until the next command.
- An armed function or Record never does the normal action: every tap does what the table in the manual says or is refused with where it works, also a Flash or Swop; `Group 3 Enter` and `Palette 12 Enter` reach it from the command line, and Enter confirms a waiting Delete.
- The show is one readable JSON file in `~/Documents/CMDMX/Shows/`, autosaved within
  5 seconds of a change, crash-safe, and opened again at start.
- New makes next week's show by default: the patch, groups and palettes stay, playbacks and cue lists start empty; or
  only the patch, or nothing. The old show stays as it was, and a new show sends to the outputs that are running.
- **Save Copy** keeps a copy under a new name and leaves you in the open show, Undo and all.
- **Merge…** on the Show screen takes groups, palettes and playbacks from another show into the open one: fixtures map
  by number and profile (each line editable), nothing is overwritten, what they use comes along, the sheet shows the
  plan before you press Merge, and Undo takes it back in one step.
- Open keeps this Mac's outputs (*Keep this Mac's output*, on by default and remembered), so a show from home plays on
  the venue's interface at once and saves it from then on.
- Rename, Delete (to the Trash, never the open show) and Show in Finder on the Show screen; the open show carries on
  under its new name. The show's 3D stage (`<show>.mvr`) goes along: renamed, copied by Save As and Save Copy, and
  moved to the Trash with it.
- A show file changed outside CMDMX is never overwritten: it is kept aside before the next save, and Open of the open
  show loads it after keeping the running show.
- *Report* on the Show screen opens a printable page of the show in the browser: fixtures, groups, palettes and
  playbacks with their cues and times, on A4 or as PDF.
- Undo and redo of every edit, 100 steps, while live playing (Go, faders, Flash) is never
  touched; ⌘Z and ⇧⌘Z. A step from before the app opened reads *Undo (earlier)* and asks a second press.
  An undo that renumbers or takes away the cue a running list stands on keeps the list on that cue or the one below,
  so Go goes on.
- The app runs full screen with a status bar (engine, outputs, control devices, show), four
  workspaces, Patch, Output, Control and Show screens, and a dark and a day theme. The playback strips stay whole on
  a MacBook, full screen or in a window with the Dock: the rail scrolls and the side column keys shrink instead.
  Below 1440 pt the keypad takes the softkeys' place while **Keypad** is on.
- App and engine check each other's protocol version and say plainly which versions differ.
- Installs from a versioned DMG that GitHub builds from a `v*` tag (universal; signed with a
  Developer ID and notarised by Apple once the signing secrets are set, ad hoc before that):
  the app starts its own engine and stops it on quit, so Lightkey can take the USB interface;
  quitting asks first in every mode, from ⌘Q, the menu or the close button, and writes the last
  changes to the show.
- A website ([`subprojects/website/`](subprojects/website/)) offers the latest DMG with its
  SHA-256 and the install steps; GitHub Pages rebuilds it after every release.
- A user manual on the website (`manual/`, mdBook with search and a print page): introduction,
  getting started, concepts, patching, programming, palettes, playbacks and cues, cue lists,
  running a show, taking over a show someone else programmed, control surfaces, shows and files, a reference and release notes, with
  screenshots from the app; it is the manual of the latest release, or a
  marked preview while that release has none. The app carries the manual of its own version: the
  **Help** key, *Help › CMDMX Manual* and ⌘? open it in the browser, without internet.

## Build and run

To use it, download `CMDMX-<version>.dmg` from the
[releases](https://github.com/Aottens/CMDMX/releases) and follow the install steps
there. To build it:

Requirements: macOS 14+, Rust (stable), Xcode Command Line Tools (`xcode-select --install`).

```sh
# once: fetch the QLC+ fixture library (pinned, Apache-2.0)
subprojects/engine/scripts/fetch-qlcplus.sh

# engine (keep it running); `-- --help` lists the flags, `-- --show-dir <folder>` keeps a test run away from your shows
cd subprojects/engine && cargo run -p cmdmx-daemon

# app, in a second terminal
cd subprojects/app && swift build && scripts/bundle-app.sh && open .build/CMDMX.app
```

Tests: `cargo test` in `subprojects/engine`.

## Repository

```
PROJECT.md ARCHITECTURE.md DECISIONS.md STATE.md BACKLOG.md IDEAS.md CLAUDE.md
specs/              PRD, ADRs, module specs with numbered acceptance criteria, UX sketch
subprojects/engine  Rust workspace: cmdmx-core, -protocols, -control, -daemon, -mcp (the assistant's server)
subprojects/app     SwiftPM app and its cmdmx-media helper (Command Line Tools only, no Xcode.app)
subprojects/hardware  Open-hardware desk (phase 10 track): PCB, firmware, CAD, BOM
subprojects/website  Download site and the user manual (mdBook)
tests/              scenario tests, manual and hardware checklists
touchosc/           TouchOSC Mk1 layout and its generator
scripts/            tracking check and risk gate (run in CI), dashboard, IPC and CPU tools
docs/screenshots/   README images
```

## How work happens

Every feature starts as a spec with numbered acceptance criteria, then come failing tests, then
code, and the owner reviews every pull request. Claude also reviews every pull request on GitHub, and a tested
risk gate ([`risk-gate.py`](scripts/risk-gate.py)) labels it `risk: green`, `risk: amber` or `risk: owner` from the
findings and the paths it touches, and holds a green PR at amber until the findings it leaves are recorded in the
backlog. A review that did not hear all its reviewers counts as not reviewed and goes to the owner. A green PR
merges by itself once the owner turns the `AUTOMERGE` switch on; amber gets at most two fix rounds and red stays
with the owner ([`autoreview.md`](specs/modules/autoreview.md)).
The engine's tests never send DMX off the Mac: a test checks that every daemon start turns Art-Net, sACN and serial
off, or sends only to 127.0.0.1 (OUT-43).
Anything that touches hardware also gets a checklist that the owner runs on the real gear. Details are in
[`CLAUDE.md`](CLAUDE.md).

Licence: to be decided.
