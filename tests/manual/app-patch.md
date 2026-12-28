# App patch checklist (PAT-09, PAT-10, PAT-25, PAT-35, UI-72, UI-75, UI-76, LIB-22, LIB-35, UI-103..108) — template

No Swift test target exists (CLAUDE.md), so the Patch screen of `specs/modules/patch.md` PAT-10
is checked by hand. Copy to `tests/manual/runs/<date>-<task>.md` and tick it there.

Setup: fetch the QLC+ set once (`subprojects/engine/scripts/fetch-qlcplus.sh`). Two terminals.
Daemon: `rm -rf /tmp/cmdmx-patch && cd subprojects/engine && cargo run -p cmdmx-daemon -- --no-sacn --show-dir /tmp/cmdmx-patch` (a fresh Demo; wait for
`library: … profiles`). App: `cd subprojects/app && swift build && scripts/bundle-app.sh && open
.build/CMDMX.app`. Optional: an Art-Net monitor on universe 1.
The demo show (IPC-14) uses universe 1 channels 1–150.

## Getting there (PAT-10)
- [ ] The workspace rail on the left has Program and Patch; Patch fills the window with the patch
      table, Program brings back the fixtures/groups windows, attribute bar and faders
- [ ] The table lists the demo show sorted by number: 1–8, 101–104, 201–208, 211–216, 221–226,
      301–306, with name, profile, mode, universe.address (e.g. `1.45` for 201) and footprint;
      the RGB+Lime and Showtec pars say "virtual dimmer"

## Add panel (LIB-22, PAT-10 amended)
- [ ] The Add panel is a full-width strip above the patch table, the Selected panel at the right;
      it has one search field and the columns Manufacturer, Model and Mode
- [ ] With an empty search the Manufacturer column lists every manufacturer with its number of
      models, and "In this show" on top with the number of profiles patched in the demo;
      Model says "Pick a manufacturer or search" (FIX-232)
- [ ] Type `phantom`: the manufacturers narrow to those with a matching model, counts are the
      matches; Model lists every match prefixed with its manufacturer, each with its number of modes
- [ ] Click Showtec: Model shows only Showtec's matches without the prefix; type `phantom 25`,
      then change it to `par 56`: Showtec stays selected while it matches; type `xyzzy`: no
      manufacturer matches, Showtec is deselected and Model says "No match"
- [ ] Pick a model: its modes appear with their channel counts, the first is picked, and the pick
      line reads "<manufacturer> <model>" with "<mode> · <n> channels · QLC+" (or "user profile");
      a user profile in the Model column carries a `USER` tag
- [ ] Click "In this show": Model lists the demo's profiles; pick one, its modes come from the show
- [ ] Edit profile… and New from channel list… are there and disabled (VS2-26)
- [ ] Keyboard: from the search field ↓ goes into the columns, ↑↓ move within a column, ←→ move
      between columns, Return adds (same as clicking Add)
- [ ] Type fast (`showtecparxx` then back to `showtec`): the lists end on the last query, no
      flicker back to an older result

## Import GDTF (LIB-34, LIB-35, IPC-45)
Before this section, download one fixture from GDTF-share (`gdtf-share.com`, needs the owner's free
account; pick a real manufacturer file, e.g. a Robe, Martin or Chauvet fixture, not a `Generic@`
one) into `~/Downloads`. Restart the daemon with `--profiles-dir /tmp/cmdmx-patch/profiles` added,
so the imports stay out of the real user profiles folder.
- [ ] The Add panel has **Import GDTF…** beside New from channel list…; it opens a file panel that
      only lets `.gdtf` files be picked
- [ ] Pick `tests/fixtures/gdtf/Generic@RGBW8@test.gdtf`: a sheet shows "Generic Generic RGBW
      8-bit" with one line per channel (mode Default, channels 1–4, the GDTF name, what it became:
      the three RGB colour channels and the White emitter) and the warnings below; Done closes it and the Add panel has Generic
      › Generic RGBW 8-bit picked, `USER` tag, mode Default · 4 channels
- [ ] In the sheet, every Became cell reads in full: long text wraps onto more lines, no "…";
      hovering a Became or GDTF name cell shows its full text. Escape closes the sheet like Done
      (reopen it by importing again for the next check) (LIB-35 amended, VS2-43)
- [ ] Import the same file again: the sheet says it replaced the existing user profile; the Model
      column still lists it once
- [ ] Pick the GDTF-share file: the sheet lists its modes and channels; write the file name and any
      warnings in the run file; the profile is picked, and adding one fixture of it puts a row in
      the patch table with the expected footprint. If the import fails (the `gdtf` crate rejects an
      emitter without `DominantWaveLength` or a wheel slot without `Color`), the error names the
      file and the problem: note it under Open points and try a second file
- [ ] Pick any non-GDTF file renamed to `.gdtf` (e.g. copy a `.txt`): an error naming the file is
      shown, no sheet, the Add panel is unchanged
- [ ] While the GDTF-share import runs, the Art-Net output (or the faders) keeps moving: output
      never waits for an import

## Add (PAT-01..03, PAT-09)
- [ ] Type `showtec par 56` in the Add panel's search: Showtec LED Par 56 is listed; pick it, its
      modes appear; pick "6 Channel"
- [ ] Count 6, universe 1, address 201, number 1221, Add: 1221–1226 appear at 1.201, 1.207, …
      1.231, footprint 6, "virtual dimmer"; the Fixtures window (Program) shows them too
- [ ] Add 2 more with address and number empty: they get the next free numbers (1227, 1228) and
      the first free channels (1.151, 1.157)
- [ ] Add 2 at address 140: refused, the panel shows the warning ("… would overlap 226 at 1.140");
      the table is unchanged
- [ ] Add one with number 201: refused ("number 201 is already in use"), nothing changes

- [ ] Search something, leave Patch and come back: with the search empty, the Model column does not show the old result

## Add starts over (UI-74)
- [ ] Count 2, universe 2, address 1, number 3001, Add: accepted, Address and Number are empty again;
      Count, Universe and the pick stay
- [ ] Number 3001, Add: refused, Address and Number stay as typed

## Find in Patch and Hide (UI-73), on a rig of about 250
- [ ] A rig of about 250 (the Demo show plus 216 Generic Dimmer): the title says "254 fixtures"
- [ ] Type `par` in Find: only the pars show, the title says "20 of 254", without a delay in typing
- [ ] Add with a warning (the first Add on a new universe) still empties Address and Number
- [ ] Type a number prefix and a name: both narrow the table
- [ ] Select a dimmer, type `par 56` with the mouse resting on a row: the selection is empty, no row
      gets selected by itself, the Selected panel says "Select a row"
- [ ] Return in Find: every row shown is selected ("Selected · 54 fixtures"), the find text stays
- [ ] Narrow further so some selected rows leave: the Selected panel's count drops with them
- [ ] A plain click on a row inside the multi-selection keeps that row while filtered (PAT-25)
- [ ] Esc in Find empties it, all rows are back; a second Esc leaves the Patch screen (UI-44)
- [ ] Type something in the Add panel, Hide: the table takes the height; Show Add brings the panel back
      with the typing kept
- [ ] Hide, close and restart the app: the Add panel is still hidden; Show Add, restart: shown

## Edit a selected row (PAT-04..06, 13, PAT-09/10)
- [ ] Select 1221, Move to universe 1 address 300: the row shows 1.300; Move it onto 1.45:
      refused with the overlap warning
- [ ] Renumber 1221 to 1301: the row moves in the sorted table; on Program, `1301 Enter` selects it
- [ ] Name it `Front left`: the name shows in the table
- [ ] Select 101 (a wash, one mode): Mode is a dropdown showing only its mode, and Change stays
      disabled (PAT-10 amended, VS2-16)
- [ ] Add one Shehds LED Beam+Wash 19x15W in 16 Channel, select it and set its Pan in Program;
      back on Patch the Mode dropdown lists 16 Channel and 24 Channel with 16 Channel picked; pick
      24 Channel: Change asks to confirm first; after confirming the row shows 24 Channel with
      footprint 24 (or the overlap warning) and Pan is kept
- [ ] Remove 1222: the button asks to confirm; after confirming the row is gone, its channels
      (1.207–212) go to 0 on Art-Net, and it leaves any group it was in

## Multi-select (PAT-25, PAT-19..24)
Start from a fresh Demo (restart the daemon with the `rm -rf` above) and add 1221–1226 (Showtec
LED Par 56, 6 Channel) at 1.201 as in *Add*.
- [ ] Click 1221, Shift-click 1226: six rows are selected and the panel reads "Selected · 6
      fixtures"; Cmd-click 1223 drops it (5 fixtures), Cmd-click it again adds it back; click one
      row: back to one fixture ("Selected · 1224"); Cmd-A in the table selects every row
- [ ] With 1221–1226 selected, a plain click on 1223 (inside the selection) leaves only 1223
      selected, in one click (macOS 26 Table workaround, VS2-28 run); the No column shows 1221,
      not "1.221" (no thousands separator)
- [ ] Select 1221–1226: Move shows universe 1 address 201 (the first row's); Move to 2.101:
      the rows show 2.101, 2.107 … 2.131, back to back, still selected; Undo brings them back to
      1.201 … in one step (PAT-20)
- [ ] Select 1221, 1223, 1225 (Cmd-click), Move to 1.40: refused with the overlap warning naming
      the first clash; nothing moved (PAT-19)
- [ ] Select 1221–1226, Renumber from 1301: they become 1301–1306 in the same order and stay
      selected; Renumber them from 201: refused ("… already in use"), nothing changes (PAT-21)
- [ ] Name is prefilled with the first row's name and shows the hint "Par 1 numbers them Par 1,
      Par 2, …"; set `Par 1`: Par 1 … Par 6; set `Front`: all six are named Front (PAT-23)
- [ ] With the six pars selected the Mode dropdown lists only 6 Channel (the Par 56's one mode),
      picked, with Change disabled. Add two Shehds LED Beam+Wash 19x15W in 16 Channel at 2.1 (1401,
      1402), select both: 16 and 24 Channel listed, 16 picked; pick 24 Channel, Change asks to
      confirm, then refused (1401 would overlap 1402, addresses are kept); move 1402 to 2.201 and
      change both again: both show 24 Channel, footprint 24 (PAT-22)
- [ ] Add one Shehds LED Beam+Wash 19x15W in 16 Channel, select it and set its Pan in Program;
      back on Patch the Mode dropdown lists 16 Channel and 24 Channel with 16 Channel picked; pick
      24 Channel: Change asks to confirm first; after confirming the row shows 24 Channel with
      footprint 24 (or the overlap warning) and Pan is kept
- [ ] Remove 1222: the button asks to confirm; after confirming the row is gone, its channels
      (1.207–212) go to 0 on Art-Net, and it leaves any group it was in

## Multi-select (PAT-25, PAT-19..24)
Start from a fresh Demo (restart the daemon with the `rm -rf` above) and add 1221–1226 (Showtec
LED Par 56, 6 Channel) at 1.201 as in *Add*.
- [ ] Click 1221, Shift-click 1226: six rows are selected and the panel reads "Selected · 6
      fixtures"; Cmd-click 1223 drops it (5 fixtures), Cmd-click it again adds it back; click one
      row: back to one fixture ("Selected · 1224"); Cmd-A in the table selects every row
- [ ] Select 1221–1226: Move shows universe 1 address 201 (the first row's); Move to 2.101:
      the rows show 2.101, 2.107 … 2.131, back to back, still selected; Undo brings them back to
      1.201 … in one step (PAT-20)
- [ ] Select 1221, 1223, 1225 (Cmd-click), Move to 1.40: refused with the overlap warning naming
      the first clash; nothing moved (PAT-19)
- [ ] Select 1221–1226, Renumber from 1301: they become 1301–1306 in the same order and stay
      selected; Renumber them from 201: refused ("… already in use"), nothing changes (PAT-21)
- [ ] Name is prefilled with the first row's name and shows the hint "Par 1 numbers them Par 1,
      Par 2, …"; set `Par 1`: Par 1 … Par 6; set `Front`: all six are named Front (PAT-23)
- [ ] With the six pars selected the Mode dropdown lists the Par 56 modes with 6 Channel picked and
      Change disabled; pick another mode: Change asks to confirm, then all six change or the panel
      shows the refusal (PAT-22)
- [ ] Select a Shehds together with a par: Mode
      shows only modes both have (none → empty dropdown, Change disabled), nothing preselected when
      their modes differ; Edit profile… is disabled (two profiles) and enabled again with only pars
      selected
- [ ] Select three pars, Remove reads "Remove 3 fixtures", asks to confirm; after confirming the
      three rows are gone and the panel says "Select a row"; Undo brings all three back in one step
      (PAT-24)

## Parking (PAT-35)
From a fresh Demo, with an Art-Net monitor on universe 1.
- [ ] Select 203, Park: the row is greyed and reads *parked (was 1.x)*; Art-Net shows its channels at 0; in the
      Fixtures window (Program) 203's tile stays at its place, greyed with `PARK`, and a tap does not select it
- [ ] Select 201–208 and Park: one undo step ("Park 7 fixtures" or similar, 203 already parked); Undo; then
      Unpark 203: back at its old address, its tile normal and selectable again
- [ ] Park 204, Move 205 onto 204's old address, then Unpark 204: refused with the overlap warning, nothing changes;
      Move 204 to 2.1: unparked there
- [ ] Select 202, Move into 203's channels: the warning shows **Park conflicting and move**; click it: 202 moves,
      203 is parked, the panel says so; Undo brings both back in one step

## Exchange (UI-72, PAT-37..39)
From a fresh Demo, with an Art-Net monitor on universe 1.
- [ ] No pick in the Add strip: the Selected panel's **Exchange to …** is disabled; pick a model and mode: it reads
      *Exchange to <model> · <mode>*
- [ ] Click it: it asks **Confirm exchange** and states what the fixtures are in; changing the pick disarms it
- [ ] Confirm on a range in place: the rows show the new type, number and name stay, the selection stays; groups and cues
      still hold them; the new type plays on Art-Net and old channels beyond the new footprint are 0
- [ ] A bigger type in place: refused, the panel shows the overlap, nothing changes; with Address filled in: back to back from there
- [ ] A dropped attribute gives the one line `Dropped … on N fixtures`
- [ ] Undo brings the whole range back in one step

## Copy and Swap addresses (UI-75, PAT-40, PAT-41)
From a fresh Demo, with an Art-Net monitor on universe 1.
- [ ] Select two rows, Copy with no number: two new rows after the highest number, greyed, *parked (was …)* at the originals' place;
      the panel says "Copied 2 fixtures, parked: give them an address"; Art-Net does not change; the selection stays
- [ ] Copy with a start number: numbered from it; a number in use: refused, the panel names it
- [ ] The copies are in the originals' groups, right after them, and in their cues; Move gives one an address and it plays the running cue
- [ ] Undo takes the copies away in one step
- [ ] Swap addresses: the message says "Pick the fixtures to swap with …"; Confirm swap is disabled on the same selection
- [ ] A new selection of the same size, Confirm swap: the rows trade addresses, one undo step, and Art-Net shows each look at its fixture's new place
- [ ] Different sizes: refused, the panel says so; a parked fixture: refused ("… is parked")
- [ ] Esc disarms and the Patch screen stays; **Clear** disarms; leaving Patch and coming back: not armed
- [ ] With text in Find the armed range stays named in the message; the second range is picked from the rows shown

## Update from library, Duplicate, Delete profile (UI-75, PAT-42, LIB-41, LIB-42)
- [ ] A selection of two types: **Update from library** is off; one type: on
- [ ] Update when the show's copy matches: the panel says "… is already up to date"; no undo step
- [ ] Change a library copy's default (Edit profile on a copy in another show), Update here: Art-Net follows on the next tick; undo label "Update profile …"
- [ ] A library copy that lost a used mode or a stored attribute: refused, the panel names it, nothing changes
- [ ] **Duplicate…** on a bundled type: the copy is listed as a user profile and picked; the same name again: refused
- [ ] **Delete profile** only on a user profile; it asks "Delete user profile X? Shows that use it keep their copy."; Cancel keeps it
- [ ] Delete: the type leaves the list; a bundled type it hid is listed again; fixtures of it in the show stay and keep playing

## Auto groups (UI-74, PAT-43)
- [ ] The toggle starts off; an Add makes no group
- [ ] On, Add 4 of a type: the Group pool shows `All <model>` and `4 <model>` in the first free numbers, the type's group first
- [ ] Add 2 more of the type: `All` grows to 6, a new `2 <model>`; Add 1 more: `All` grows to 7, no new group
- [ ] Undo after an Add takes the fixtures and the groups together
- [ ] Quit and reopen the app: the toggle is as you left it

## Behaviour (UI-76, PAT-44..47)
- [ ] **Behaviour…** on a selection: the sheet lists the attributes every selected row has, no Colour; Swap Pan and Tilt only when all have both
- [ ] Invert Pan with Pan at 25 %: Art-Net Pan reads 191; the row shows `INV`
- [ ] High 80 on Dimmer at full: Art-Net 204; the row shows `LIM`; Offset 10 on Zoom at 95 %: 255
- [ ] A selection where one row is inverted and another is not: Invert off, the differing Low, High, Offset fields empty
- [ ] Low above High, or a value out of range: refused, the sheet names it, nothing changes
- [ ] Swap Pan and Tilt: Pan's value on the Tilt channels and the other way round; off: back
- [ ] Reset: tags gone, output as it was; Swap Pan and Tilt stays
- [ ] Undo (each one step); save, quit, reopen: behaviour and the tags are back

## MVR in and out (UI-103..109, PAT-53, SHW-49)
Claude drives. Daemon with `--show-dir /tmp/cmdmx-mvr --profiles-dir /tmp/cmdmx-mvr/profiles`, Art-Net to 127.0.0.1
only. Make the test MVR from the repo root (the layout `tests/fixtures/mvr/README.md` names):
```bash
d=/tmp/cmdmx-mvr/plot && rm -rf $d && mkdir -p $d && cp tests/fixtures/mvr/GeneralSceneDescription.xml $d/
(cd tests/fixtures/gdtf/rgbw-par && zip -qr "$d/Colourmotion Test@Test RGBW Par.gdtf" .)
(cd tests/fixtures/gdtf/spot && zip -qr "$d/Colourmotion Test@Test Spot 300.gdtf" .)
(cd $d && zip -q ../plot.mvr *)
```
- [ ] The File menu has Import MVR… and Export MVR… below Connect to a Mac…, after a divider (UI-103)
- [ ] In the Demo show, Import MVR… on `plot.mvr`: the sheet "Import plot.mvr" lists Front 1, Front 2, Spot 1, Spot 2
      with numbers, *new* profiles, modes, addresses, places (Spot 2 *unplaced*); the universe-1 fixtures show a red
      problem (the Demo uses 1.1–1.150), the footer counts them and Import is disabled (UI-104, UI-105)
- [ ] Untick every row with a problem: Import is enabled; untick the rest: "Nothing to import"
- [ ] Cancel; File › New show (empty), Import MVR… again: no problems; Offset X 1: the placed rows' x move by 1, Spot 2
      stays *unplaced*; untick Front 2: its row greys with —, the others keep their numbers
- [ ] Import: the sheet closes, "Imported 3 fixtures from plot.mvr" shows, the patch table and the Plan have them;
      Undo takes them back, Redo brings them (UI-106)
- [ ] With the sheet open, add a fixture at 1.1 from the Add panel in a second app window or by the assistant, then
      Import: the refusal shows red in the sheet, the rows are asked again and Front 1 shows the clash; nothing changed
- [ ] Export MVR…: the save panel offers "<show>.mvr"; Save gives "MVR written: <path>"; import that file into another
      new show: the same patch and places (UI-107)
- [ ] Export to a folder that cannot be written (e.g. `/`): the amber "Cannot write the MVR: …"
- [ ] Lock (⌘L): Import MVR… is disabled, Export MVR… works; unlock
- [ ] Connected from a second app as Mac 2 (`two-macs.md` part A): both items are greyed and read "— do this on
      <name>" (UI-108)

## Still works
- [ ] A second app window (or a restart of the app) shows the same patch: the table comes from the
      snapshot and the `fixtures` deltas (PAT-09)
- [ ] Stop and restart the daemon: the banner shows, the app reconnects and the table is the patch
      as you left it, because the show is autosaved and reopened (SHW-10/11)
