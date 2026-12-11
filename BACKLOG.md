# CMDMX — Backlog

Conventions (from the project-manage skill): one sentence per task with a verifiable done
criterion; T-shirt size (S ≤ 2 h, M ≤ half day, L ≤ day, XL = split it); owner reviews every PR.
Status (the first word of the Status cell, checked by `scripts/check-tracking.py` in CI):
`todo` · `doing` · `done` · `gate3` · `blocked`, details in brackets or after a colon.
- A task PR sets its own row to `done (date, #107)` in the PR itself: **merged = done**. There is
  no `review` or `merged` state; an open PR is visible on GitHub.
- `gate3: <checklist path>` = merged, only the owner's hardware run is left; the path must exist.
- `doing` only for a task that spans several PRs.
- Open points found in a run become their own row (or an IDEA) in the same PR, never a remark
  inside a `done` cell.

## Vertical slice 1
Software first (owner, 2026-10-17). Left: the hardware track (VS1-07 BCF2000 and VS1-04 Eurolite gate 3 runs, for when the hardware is at hand).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| VS1-01 | `cargo test` is green on a fresh clone, `swift build` produces a binary in `subprojects/app` on the owner's Mac. | — | S | done (2026-10-16; no Swift test target, see CLAUDE.md) |
| VS1-02 | Daemon opens an Art-Net broadcast socket and emits the current frame of universe 1 at 40 Hz; owner sees it in an Art-Net monitor. | OUT-01..04, 11, 12, 15 | M | done (2026-10-16; hardware run `tests/hardware/runs/2026-10-16-VS1-02.md`) |
| VS1-03 | Daemon emits sACN universe 1 (priority 100) alongside Art-Net; owner sees it in sACNView. | OUT-05..07, 16, 17 | S | done (2026-10-17; hardware run `tests/hardware/runs/2026-10-17-VS1-03.md`) |
| VS1-04 | Daemon detects the Eurolite MK2 by USB product string, opens its serial port and sends ENTTEC-Pro frames; owner's dimmer follows a fader. | OUT-08, 09, 12, 20..24, hardware checklist | M | done (2026-10-25, #111; serial lines of `tests/hardware/output.md` passed in `tests/hardware/runs/2026-10-25-church.md`) |
| VS1-05 | IPC contract v0: app connects, receives state snapshot, sends `fader.set`, receives delta; reconnect after daemon restart. | IPC-01..09 | M | done (2026-10-17; manual run `tests/manual/runs/2026-10-17-VS1-05.md`) |
| VS1-06 | App shows `faders_per_page` on-screen faders bound to playbacks of page 1; moving one changes DMX. | PBK (subset) | M | done (2026-10-18, #40 with UX-02d; PBK-01..05) |
| VS1-07 | (re-scoped 2026-10-23) Mackie Control profile on the generic control layer: window and banks from `faders_per_page` (never 8), default bindings, motor and touch rules; BCF2000 fader 1 moves playback 1 and the motors follow a page change; `tests/hardware/bcf2000.md` (gate 3). Needs VS7-02. | CTL-01..04, 17, 30..33 | M | done (2026-11-08, #278) |
| VS1-08 | Supervisor-less resilience check: kill the app while output runs; DMX keeps streaming; app reconnects and shows the live state. | ADR-002, IPC-44, IPC-08 | S | done (2026-10-25, #107; run `tests/manual/runs/2026-10-25-VS1-08.md`) |
| VS1-09 | Protocol version check: the app checks the snapshot's `v`, on another version closes, renders and sends nothing, shows the IPC-41 message in place of the offline banner and keeps retrying; the daemon's `error` names both versions (unit test with the id). Needs P1-06. | IPC-41 | S | done (2026-10-25, #105) |
| VS1-10 | `client_loss.rs` (IPC-44) passes 5 runs in a row with the QLC+ set in `vendor/qlcplus`: the library thread's late `library:` and `universe` lines no longer count as log lines for the lost client. | IPC-44 | S | done (2026-10-25, #116) |

## Phase 1 milestones — a general console; first proof: replace Lightkey in the church
Phase 1 delivers a well-working general DMX console (owner, 2026-10-22). Its first proof is a real
Sunday morning service in the church (reference rig, `PROJECT.md`) programmed and run on
CMDMX instead of Lightkey.

**Order now (owner, 2026-10-22, DECISIONS):** 1. P1-10 undo spec, then its build tasks; 2. VS2-05;
3. P1-18 multi-universe output; 4. P1-05 control surfaces (general MIDI + OSC, owner 2026-10-23), then VS7-01, VS7-02, VS1-07, VS7-03, VS7-04, VS4-04. Church hardware
runs and P1-14/P1-15 after that; P1-14 and VS2-23..26 done, P1-15 specified, VS2-27 and VS2-28 done (VS4-04 re-scoped to an own layout). Three demonstrable milestones; tasks
after the specs are added when each spec is approved (no sizing of code before its spec).

### VS2 — Programming: select, set, record, play back (screen only, output visible via Art-Net)
| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| UX-01 | Clickable HTML sketch of the Titan-style main screen (fixtures/groups, palette grid, programmer + encoders, playback faders, cue list), max two iterations; owner says it feels right. Guides the SwiftUI work. | — | M | done (2026-10-17; UI v0.1 = `specs/ux/main-screen.html`, research `specs/ux/research.md`) |
| P1-01 | Write `fixture-library.md`: GDTF subset + overlay, **and a profile from a plain channel list** for fixtures without GDTF (the church's Chinese pars), including a default value per attribute (used by Clear/release, VS2-05); owner approves. | LIB | M | done (2026-10-17; LIB-01..16 approved, ADR-006 accepted) |
| P1-07 | ADR-005: colour is stored as a device-independent target colour and mapped per fixture to RGB/RGBW/RGB+Lime/CMY, **and** extra emitters (W, Lime, later Amber/UV) can also be driven directly (owner, 2026-10-17: Lime makes a fine amber, W a real white); the ADR decides how direct emitter values combine with the target colour and how palettes store them; owner approves before P1-03. | PAL, SHW | S | done (2026-10-17; ADR-005 accepted) |
| P1-11 | Write `patch.md`: fixture = profile + mode + universe + address + user number, address collision check, patch commands over IPC and a patch screen, stored in the show file; written together with P1-01 (owner, 2026-10-17). | PAT | M | done (2026-10-17; PAT-01..14 approved) |
| P1-12 | Spec the GDTF importer into the own profile model (`gdtf` crate; emitter colours for IDEA-03), as a LIB section; owner approves (ADR-006, phase 1 after QLC+). | LIB | M | done (2026-10-27, #136; LIB-28..35 and IPC-45 approved, the five owner questions closed as recommended) |
| P1-13 | Spec per-cell selection (`201.2` on the command line, Unfold, cells on the Fixtures window) as new PRG criteria on top of LIB-07 cells; owner approves. | PRG | M | done (2026-10-25, #102; PRG-46..55, UI-29 and IPC-42 approved, the four owner questions as recommended; build tasks VS2-30..34) |
| P1-14 | Spec library browsing (IDEA-08): manufacturer list and models of one manufacturer over IPC, two columns next to the search field in the Add panel, as LIB criteria; plus the profile editor of IDEA-13 (slot names per channel, ONYX as reference; attribute defaults such as mover Pan/Tilt), sketch first; owner approves. | LIB | M | done (2026-10-23; LIB-19..27 and IPC-35..39 approved, sketch `specs/ux/library-and-profile-editor.html`; build tasks VS2-23..26) |
| P1-15 | Spec multi-select in the patch table (IDEA-09): remove, move (back to back from one start), renumber (order kept), change mode and numbered names on a range, each checked and refused as a whole like PAT-02, as PAT criteria; owner approves. | PAT | M | done (2026-10-24, #92; PAT-19..25 and IPC-40 approved; build tasks VS2-27, VS2-28) |
| VS2-23 | Library browsing in core and daemon: index entries carry `{name, channels}` per mode, manufacturer list and models of one manufacturer with an optional query (500 cap, `truncated`), `library.manufacturers`/`library.models` answered in the client thread; unit tests named after the criteria (Showtec LED Par 56 3/6 channels, Shehds 16/24). | LIB-19..21, IPC-35..36 | M | done (2026-10-23, #86; the QLC+ Showtec LED Par 56 has only 6 Channel, the 3-channel case is a user profile) |
| VS2-24 | Profile save into the show: `patch.profile` answered by the tick, `profile.save` checked all or nothing (LIB-02 plus slot order/overlap, used modes keep name and footprint, no attribute used by palettes, cues, playbacks or the programmer disappears), installed as one undo step, then the user profile written off the tick and indexed; `programmer.set` (absolute level, coalesced like a wheel); scenario: Phantom 25 Pan/Tilt default 0.5 outputs 0.5. | LIB-25, IPC-37..39 | L | done (2026-10-23, #87) |
| VS2-25 | App: the Add panel as a full-width strip over the patch table with search over Manufacturer / Model / Mode columns, In this show, keyboard moves and stale-reply dropping; `tests/manual/app-patch.md` amended and run with the owner. Needs VS2-23. | LIB-22, PAT-10 | M | done (#88; run `tests/manual/runs/2026-10-23-VS2-25.md` passed 2026-10-24) |
| VS2-26 | App: the profile editor (channels, channel properties, slots with bar, Split/Merge/Remove, Save via `profile.save`, New from channel list, Test via `programmer.set`) opened from the Add and Selected panels; checklist `tests/manual/app-profile-editor.md`, owner run fills the church Phantom 25 colour wheel and gobo slots. Needs VS2-24, VS2-25. | LIB-23, 24, 26, 27 | L | done (2026-10-24, #91) |
| VS2-27 | Range edits in core and daemon: `patch.move`/`renumber`/`name`/`change_mode` take `ids` (IPC-40), each checked as a whole and refused naming the first clash, back-to-back move, order-kept renumber, numbered names, shared-mode change, remove as a range; one undo step each with a count label; engine tests per criterion. | PAT-19..24, IPC-40 | M | done (2026-10-24, #94) |
| VS2-28 | App: multi-row selection in the patch table (Shift/Cmd-click, Cmd-A) and a Selected panel that sends the range forms for Move, Renumber, Name, Change Mode (shared modes) and Remove; `tests/manual/app-patch.md` amended and run with the owner. Needs VS2-27. | PAT-25, PAT-10 (amended) | M | done (2026-10-24, #96) |
| VS2-29 | App: numbers above 999 (fixture numbers, cue numbers) shown without a thousands separator everywhere, as the patch table since VS2-28 (`Text(String(n))` instead of `Text("\(n)")`, which shows 1301 as "1.301" in a Dutch locale); found in the VS2-28 run. | UI | S | done (2026-10-24, #99) |
| VS2-30 | Cell items in the programmer: selection, groups, Fix ±1, patterns and All on items, and the `.` keypad syntax on the command line; unit tests named after the criteria (Shehds 901–904 examples). | PRG-46, 48..50 | M | done (2026-10-25, #106) |
| VS2-31 | Cells in the merge: cell attributes and the virtual cell Dimmer under the master Dimmer, cell value over fixture value within one source and ENG rules between sources, Locate/Highlight/Off/Rem Dim per item; scenario files `tests/scenarios/PRG-47-*.json`, `PRG-51-*.json`. Needs VS2-30. | PRG-47, 51, 54 | M | done (2026-10-25, #125) |
| VS2-32 | Cell values stored by item: programmer contents, cues, groups and palettes keyed `"901.2"`, palette resolve with the cell first, cells a mode lacks kept but silent; show schema 7 with migration 6 → 7. Needs VS2-30. | PRG-52, 53 | M | done (2026-10-25, #128) |
| VS2-33 | Protocol v1 for cells in daemon and app together: items in `selection`/`sub_selection`/groups/`in_programmer`, `cells` per fixture, `programmer.select` with `cell`, the engine state per item; the app renders and sends v1 (IPC-41 check; its run also shows the VS1-09 mismatch line with an app of the previous release, not checkable before a real bump). Needs VS2-30. | IPC-42, PRG-55 | M | done (2026-10-26, #130; run also fixed a keypad-joined `901.2`, PRG-48) |
| VS2-34 | App: cell count on fixture buttons and Unfold in the Fixtures window (in place, Unfold + tap, Selected fixtures, Exit Unfold), and cell rows in the Programmer and cue-view windows (they hide cells since VS2-33); owner run with the Shehds at home on Art-Net. Needs VS2-33. | UI-29, IPC-42 (cell_attributes) | M | done (2026-10-26, #131) |
| VS2-37 | Remove a cell value from a cue in the cue view: `cue.remove` takes an item (`"fixture"` or a cell), the cue view's right-click picks cell values too (found in the VS2-34 run). Spec the IPC/CUE-54 amendment first; owner approves. | CUE-54, IPC-42 | S | done (2026-10-26, #132; cell items in `cue.remove`; run found VS2-38) |
| VS2-38 | A cell value a cue list's live state stops holding (a value removed from the live cue, a Go to a cue without it) lets the cell follow its fixture instead of fading as HTP to 0 and darkening the cell (found in the VS2-37 run, reproduced in core with two cues). Spec the PRG-51/CUE-13 amendment first; owner approves. | PRG-51, CUE-13 | S | done (2026-10-26, #133) |
| VS2-39 | App: after Undo of a cue-view Remove the Cue view shows the restored value at once (it shows it only after reopening the view; found in the VS2-38 run). | CUE-54, UI | S | done (2026-10-26, #135; the daemon sends the `playbacks` delta on a change of cue values alone) |
| VS2-40 | A cell value coming into a cue list that held none for that cell fades from where the cell is (its virtual Dimmer full when it follows its fixture), not from 0, and a cell Dimmer at 0 coming in is not skipped as "nothing changes" (seen in the VS2-38 review). Spec the CUE-13 amendment first; owner approves. | CUE-13, PRG-51 | S | done (2026-10-26, #134) |
| VS2-41 | GDTF importer in `cmdmx-core::library::gdtf` (`gdtf` crate, bytes in) with import report and emitter `cie`; the project's GDTF sources in `tests/fixtures/gdtf/` and the crate's Generic RGBW8 file reproduce their expected profiles. Needs P1-12. | LIB-28..33 | L | done (2026-10-27, #137) |
| VS2-42 | GDTF in the daemon and app: `library.import_gdtf` saves a user profile (catch_unwind, 100 MB limit), Import GDTF… in the Add panel with the report sheet; `tests/manual/app-patch.md` amended, with one real GDTF-share file imported (crate limits found in VS2-41). Needs VS2-41. | LIB-34, 35, IPC-45 | M | done (2026-10-27, #139) |
| VS2-43 | GDTF report sheet polish (VS2-42 run): the Became column can be read in full (wraps or shows the full text on hover) and Escape closes the sheet like Done. Amend LIB-35 first; owner approves. | LIB-35 | S | done (2026-10-27, #140) |
| VS2-44 | Automatic emitter mixing in the core: `automix` per mode and `output` per emitter in the profile model (LIB-02 checks, round-trip), RGB equivalents computed at load, the greedy extraction and direct-on-top in the frame writer, byte-identical output for modes without auto-mix; unit tests named after the criteria (201 RGBW, 211 RGB+Lime), a property test for ENG-24 and scenario `tests/scenarios/ENG-22-*.json`. Needs P1-22. | LIB-36..38, ENG-20..24 | M | done (2026-10-28, #159) |
| VS2-45 | Kelvin view and CTO/CTB steps in the core programmer: the Kelvin colour model, locus reading and setting (round trip within 5 K), relative mired turns with clamp and kept brightness, the eight CT steps; unit tests named after the criteria. Needs P1-22. | PRG-63..66 | M | done (2026-10-28, #160) |
| VS2-46 | Auto-mix and Kelvin over the wire and on the screen: IPC-46 (`Kelvin` model, `kelvin` reading, `programmer.ct_step`, `auto` on emitter wheels), the K button, CT row and +AUTO tags (UI-31), the Auto-mix switch with CIE and Output fields in the profile editor (LIB-39); manual files amended; owner run at home on Art-Net (Claude listens). Needs VS2-44, VS2-45. | IPC-46, UI-31, LIB-39 | L | done (2026-10-28, #161) |
| VS2-47 | The profile editor cannot open a Demo-show profile (VS2-46 run): Edit profile… on 201 asks `patch.profile` for `rgbw/` because the Demo patches under internal keys (`rgbw`, `wash`, …) and the editor splits keys into manufacturer/model. Give the Demo its profiles under `Demo/<model>` keys (or let the editor keep the fixture's own key); a Save must then update those fixtures. | LIB-23, IPC-37, IPC-14 | S | done (2026-10-28, #163) |
| VS2-48 | Gel numbers in the core: the gel table model and its checks (a test fixture of a few LEE rows: 201, 202, 203, 204, 205, 206, 218, 223, 106, 181), the `Lee n` token and the gel apply (keep max, any model, nearest slot), the gel reading, the CT agreement test, the gel legend on Record; unit tests named after the criteria. Needs P1-23. | PRG-67..70, PAL-33 | M | done (2026-10-28, #165) |
| VS2-49 | Gel numbers over the wire and on the screen: `programmer.gel`, `gel` in the colour object, `library.gels` (IPC-47); the gel book with search, outline and header, the L key (UI-32); manual and `tests/manual/app-programmer.md` amended; owner run at home on Art-Net (Claude listens). Needs VS2-48. | IPC-47, UI-32 | M | done (2026-10-28, #166; UI-32 amended in the run: a Mix or Gels switch, the search field gives the keys back) |
| VS2-50 | The full LEE table in `subprojects/engine/gels/lee.json` with its `NOTICE`, once LEE/Panavision gives written permission (owner asks, P1-23): every colour filter's number, name and tungsten x, y; the PRG-67 checks pass on all rows. | PRG-67 | S | done (2026-11-17, #343) |
| P1-02 | Write `programmer.md` from the Titan analysis (ordered selection, groups, touched attributes, colour picker RGB/CMY/HSI, Clear options, Locate/Highlight). | PRG | M | done (2026-10-17; PRG-01..37 approved) |
| P1-03 | Write `palettes.md` (Global/Shared/Normal auto-detection, quick record masks, quick palette, fade/overlap). | PAL | M | done (2026-10-18; PAL-01..32 approved, seven owner decisions) |
| VS2-17 | Palette core in `cmdmx-core::palette`: record from the programmer (masks, Record By, G/S/N detection incl. global Pan/Tilt in degrees, Replace/Merge/Quick Merge), resolve and apply as references with fallback values (quick palette, `Palette n Enter`, Include), references in the merge, Copy/Move/Renumber/Delete, patch changes, legends, automatic icons, show schema 2 with migration; `cmdmx-core/tests/palettes.rs` and scenarios PAL-07/11 green. | PAL-01..12, 17..24, 32 | L | done (2026-10-18, #41) |
| VS2-18 | Palette fades and overlap in the engine: typed time per fixture, overlap in target order, master time/overlap settings; scenarios on the frame. Needs VS2-17. | PAL-13..16 | M | done (2026-10-18, #42) |
| VS2-19 | Palettes over IPC (extend `ipc.md`) and in the app: palette windows on handles, Record/Update/Include/Copy/Move/Delete, Record softkeys (Mask, Record By, Record as), Quick Record, legend editor with the SF Symbols icon library, Palette softkeys (master time/overlap, Set Overlap), cyan references in the Programmer window; amend `ui.md` UI-13, 16..19; `tests/manual/app-palettes.md` run by the owner. Needs VS2-17 (VS2-18 for the timing softkeys). | PAL-25..31 | L | done (2026-10-18, #43; owner run `tests/manual/runs/2026-10-18-VS2-19.md` passed) |
| VS2-02 | Selection, sub-selection, patterns and groups in `cmdmx-core::programmer`, unit tested. | PRG-01..07, 14 | M | done (2026-10-17; `cmdmx-core/tests/programmer.rs`) |
| VS2-03 | Command-line parser and executor for the Titan keypad subset, unit tested (PRG-10 moves: `Locate` ending to VS2-05, `Palette n` to the palette tasks after P1-03). | PRG-08, 09, 11 | M | done (2026-10-17; `cmdmx-core/tests/command_line.rs`) |
| VS2-04 | Programmer contents as a merge source, relative wheels with Normal/Fine/Coarse steps; scenarios show untouched attributes coming from playbacks (palette references PRG-16, 22 move to the palette tasks after P1-03). | PRG-12, 13, 15, 17..21, 36, 37 | L | done (2026-10-17; `cmdmx-core/tests/wheels.rs`, scenarios PRG-12/13) |
| VS2-05 | Locate, Highlight/lowlight, Off, Rem Dim and Clear (precedence, mask; timed per ENG-10); scenarios on the frame. Uses locate/highlight values from the minimal test profile until P1-01. Includes IDEA-07: Off for one attribute (`programmer.off`), sent by a double-click on a wheel's name in the app (owner, 2026-10-17). Includes the Clear setting for LTP attributes: *freeze* or *release* to the playback value, else the attribute's default from the fixture profile (owner, VS2-07 run). | PRG-10 (Locate), 23..29, 38..44, ENG-10, IPC-32..34, UI-26 | M | done (2026-10-22, #66; owner run `tests/manual/runs/2026-10-22-VS2-05.md` passed) |
| VS2-07 | Programmer state and commands over IPC (extend `ipc.md` first), app attribute bar, fixtures and groups windows driven by it. | PRG-29 (default), 35, IPC-10..17 | L | done (2026-10-17; run `tests/manual/runs/2026-10-17-VS2-07.md`) |
| VS2-08 | Profile model v2 in `cmdmx-core`: modes, defaults, colour mixing system + emitters, virtual dimmer flag, cells, wheel slots, physical ranges; JSON round trip and load validation; an attribute nobody proposed outputs its default; scenario profiles keep working. | LIB-01..03, 16, 17 (flag + validation) | L | done (2026-10-17; `cmdmx-core/tests/profile.rs`, scenario LIB-03) |
| VS2-06 | (moved here) Colour as one value: a value type with a level and a colour case through programmer, playbacks and merge; HSI/RGB/CMY wheels and direct emitter wheels; nominal mapping incl. virtual dimmer. Needs VS2-08. | PRG-17 (C), 30..34, LIB-03 (Colour default white, hold), LIB-04, LIB-07 (engine: cells follow the fixture) | L | done (2026-10-17; `cmdmx-core/tests/colour.rs`, scenarios LIB-04, PRG-12 colour) |
| VS2-14 | Colour in the app: demo rig pars become RGBW / RGB+Lime / RGB (virtual dimmer) colour profiles (IPC-14), `programmer.colour_model {model}` over IPC, HSI/RGB/CMY buttons on the C tab and Hue shown in degrees; owner sets a colour on mixed pars and sees it in an Art-Net monitor. Extend `ipc.md` first. Needs VS2-06. | PRG-30, 35, IPC-14 (amended), 18, 19 | M | done (2026-10-17; run `tests/manual/runs/2026-10-17-VS2-14.md`) |
| VS2-09 | QLC+ `.qxf` importer (`quick-xml`) with import report; the church QLC+ files in `tests/fixtures/qlcplus/` reproduce their expected profiles. Needs VS2-08. | LIB-05..10, 15, 17 (import naming, C/M/Y next to RGB, CTO/CTB), 18 | L | done (2026-10-17; `cmdmx-core/tests/qlcplus.rs`, church files in `tests/fixtures/qlcplus/`) |
| VS2-10 | Patch core: internal id + user number, add N with auto address/number, overlap/range/number checks refused as a whole, move, remove, renumber, change mode, handles; command line resolves user numbers. Needs VS2-08. | PAT-01..07, 12..14 | L | done (2026-10-17; `cmdmx-core/tests/patch.rs`) |
| VS2-11 | Library in the daemon: bundled QLC+ set (fetch script, pinned commit, Apache-2.0 notice), user profiles folder, search + import report + channel-list profile over IPC, profile edits saved as user profiles. Needs VS2-09. | LIB-11..14 (LIB-11 incl. Warm/Cold White, Indigo, named Emitter), LIB-18 tolerance | M | done (2026-10-17; 1779 of 1781 QLC+ files import) |
| VS2-12 | Patch over IPC and the Patch screen in the app (table, Add panel with library search, Move/Renumber/Name/Change Mode/Remove), manual checklist `tests/manual/app-patch.md`. Needs VS2-10, VS2-11. | PAT-09, 10 | L | done (2026-10-17; owner run `tests/manual/runs/2026-10-17-VS2-12.md` passed) |
| VS2-13 | The church patch from the owner's Lightkey export (patch list or decoded show file) entered through the patch commands into the show *Kerk*; listed in `tests/hardware/church.md`. The patch is saved in the show file (PAT-08, SHW). Needs VS2-12. | PAT-08 (with P1-09), 11, 15..18 | S | done (2026-10-25, #111; 9 of 16 church lines seen in `tests/hardware/runs/2026-10-25-church.md`, the 7 for fixtures parked in Lightkey or not hung ticked on the owner's word) |
| VS2-16 | Change Mode on a patched row is a dropdown of that fixture's modes, current one preselected (owner, church run 2026-10-18): amend PAT-09 (snapshot `fixtures` entries carry `modes`, from the show's profile) and PAT-10, engine test, then the app. | PAT-09, 10 (amended) | S | done (2026-10-18; #38, owner run `tests/manual/runs/2026-10-18-VS2-16.md`) |
| VS2-15 | Tapping a group whose fixtures are all selected deselects them (IDEA-11): amend PRG-02 first, then a unit test and the engine change; `programmer.select_group` unchanged. | PRG-02 (amended) | S | done (2026-10-17) |
| UX-02 | SwiftUI main screen as UI v0.1 (`specs/ux/main-screen.html`), split 2026-10-17 into UX-02.0..d below (owner: work towards the real UI early, zone by zone). Zones whose engine part is not built yet stay visible but disabled, labelled with the spec they wait for. | IPC, UI | XL | done (split into UX-02.0..d, all done) |
| UX-02.0 | Write `specs/modules/ui.md`: UI v0.1 as numbered UI criteria per zone (status bar, workspace rail + workspaces, 2×2 window grid, function buttons, keypad, softkeys, attribute bar, playback area, theme), each marked *now* (existing IPC) or *with <spec>*, plus the few IPC additions the *now* zones need (output health for the status bar); owner approves. | UI, IPC | M | done (2026-10-17; `specs/modules/ui.md` UI-01..26, IPC-20..23 approved) |
| UX-02a | The shell: dark theme from the sketch, console mode (UI-26), status bar, workspace rail (four workspaces + Patch screen), 2×2 window grid with Fixtures, Groups and Patch in their sketch places and the other windows as labelled placeholders; owner says the frame matches the sketch, README gets a screenshot. Needs UX-02.0. | UI (shell) | L | done (2026-10-17; owner run `tests/manual/runs/2026-10-17-UX-02a.md` passed) |
| UX-02b | The attribute bar as in the sketch: coloured IPCGBES tabs, rolling encoders with value text, command line + message zone, programmer summary with Clear (Undo disabled until P1-10); the Colour workspace's picker window (the colour picker the owner asked for, VS2-14); `tests/manual/app-programmer.md` still passes. Needs UX-02a. | UI (attr), PRG, IPC | L | done (2026-10-17; owner run `tests/manual/runs/2026-10-17-UX-02b.md` passed) |
| UX-02c | The side column: function buttons (those with an engine behind them live, the rest disabled with their spec), keypad sending command-line tokens, softkeys zone, ⌘1–⌘4 for the workspaces next to F1–F4 (owner, UX-02a run); command history with Up/Down (IDEA-12); disabled buttons all look equally greyed; owner drives the command line from the keypad alone. Needs UX-02a. | UI (side) | M | done (2026-10-18, #33; owner run `tests/manual/runs/2026-10-18-UX-02c.md` passed) |
| UX-02d | The playback area: pages bar, playback strips (legend, level, Swop/Flash disabled until P1-04), Go block placeholder, GM (DBO with its engine criterion); built together with VS1-06 (faders bound to page-1 playbacks). Needs UX-02a. | UI (play), PBK subset | M | done (2026-10-18, #40; owner run `tests/manual/runs/2026-10-18-UX-02d.md` passed) |
| VS2-01 | Demo: patch the church rig, select the LED pars, set a colour and intensity, record a palette and a playback, bring it up on an on-screen fader; Art-Net shows the right values on every fixture type. | PAT, PRG, PAL, PBK | — | done (2026-10-23, owner: covered by the runs `tests/manual/runs/2026-10-18-VS2-19.md` and VS3-01, `tests/manual/runs/2026-10-21-VS3-05.md` + `2026-10-22-VS3-07.md`) |

### VS3 — Running a show: cue list and busking pages
| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| P1-08 | Write `cuelists.md` (Titan cue list: record/Append, Go/Back, fade/delay per cue, attribute-group times, link/follow, tracking (owner, 2026-10-21); chases with BPM, tap and the BPM/Rate masters, owner 2026-10-18). Builds on the playback cue model (`playbacks.md`). | CUE | M | done (2026-10-21; CUE-01..55 approved, tracking pulled into phase 1) |
| VS3-02 | Cue-list core storage in `cmdmx-core`: kinds, cue numbers and fields (legend, link, track, group times), Append / Insert / record to a cue, cue edits, speed masters on handles, list / chase / master options and settings, show schema 4 with migration and lenient load; `cmdmx-core/tests/cuelists.rs` and the CUE tests in `tests/showfile.rs` green. | CUE-01..09, 23, 35..39 (storage), 51 (field) | L | done (#48) |
| VS3-03 | Cue-list behaviour on the frame: transitions, group times, Go / Back / Stop / Go to / Set next, links, fader options, fire first cue, kill and reset, Flash, connected list, tracking with Block / Cue Only / Solo and Update modes, handle buttons; scenarios `tests/scenarios/CUE-*.json` green. Needs VS3-02. | CUE-10..27, 49..53, 55 | L | done (2026-10-21, #50) |
| VS3-04 | Chases, Tap and the speed masters on the frame (BPM, crossfade, direction, speed sources, tap timing, BPM-master fader modes, Rate masters); scenarios and unit tests green. Needs VS3-03. | CUE-28..37 | L | done (2026-10-21, #51; owner decision 7: chase details) |
| VS3-05 | Cue lists over IPC (extend `ipc.md`) and in the app: Go block, Cue list window, Cue view, strips, Record softkeys, Options tabs, Space; amend `ui.md` UI-03, 13, 18, 19, 22, 23; `tests/manual/app-cuelists.md` run by the owner. Needs VS3-04. | CUE-40..48, 54 | L | done (2026-10-21, #53; run `tests/manual/runs/2026-10-21-VS3-05.md` complete, partly by computer use; its open points are VS3-08) |
| VS3-06 | Group masters in `cmdmx-core`: kind `GroupMaster` on a handle (several per group), options Scale 100–1000 % / HTP / Limit / Take Over / Disabled, mastering in the tick after the merge (Scale → HTP → Limit, then the GM), Take Over into the programmer, Flash/Swop/Latch, show schema 5 with the saved level, migration and lenient load; `cmdmx-core/tests/group_masters.rs`, the GRM tests in `tests/showfile.rs` and `tests/scenarios/GRM-*.json` green. | GRM-01..14, 19 | M | done (2026-10-22, #55, CI green) |
| VS3-07 | Group masters over IPC and in the app: `master.record` kind Group, Record softkey, strips with the meta line and amber level, the Master tab of Playback Options; `tests/manual/app-group-masters.md` run by the owner. Needs VS3-06. | GRM-15..18, 20 | M | done (2026-10-22, #56; IPC-29 and GRM-20 approved; run `tests/manual/runs/2026-10-22-VS3-07.md` passed, owner and Claude) |
| VS3-08 | Fix the three open points of the VS3-05 run: a BPM master with fader Multiplier shows the effective multiplier on its strip (not the stored ×1); Playback Options hides the tracking options on a chase and the Fader tab on cue lists (CUE-15); the group-times row shows no empty fade row until a group gets times. Owner checks them in the app. | CUE-15, UI | S | done (2026-10-24, #98; run `tests/manual/runs/2026-10-24-VS3-08.md`) |
| P1-17 | ADR-007 (IDEA-18, owner 2026-10-22): leave room for the phase-2 FX generator in the merge and the stored contents, before more is built on them (cue playback VS3-03..05 is done, group masters VS3-06 in review). (1) The merge gets a **relative layer**: after HTP/LTP and priority resolve a base value, effect sources add an offset to it, evaluated from the tick time (ENG-11); an absolute effect is the special case that replaces the base; amend `engine-merge.md` with the order (base → effect offset → clamp → group masters → GM), no FX code. (2) Cue, palette and programmer contents can hold **effect references** next to attribute values (an optional field, show schema unchanged until used); amend `cuelists.md`/`palettes.md` definitions only. Owner approves. | ENG-14..19, CUE, PAL | S | done (2026-10-22; ADR-007 and ENG-14..19 approved by the owner) |
| P1-04 | Write `playbacks.md`: recording from the programmer (palette references with fallback), stored handles on pages with locks, fader modes 0/1/2 with times, priority, release mask/time, kill point, playback groups, Flash/Swop/Latch, legends with icons and halos, DBO, the cue model P1-08 builds on; owner approves. | PBK | L | done (2026-10-18; PBK-06..45 approved, seven owner decisions) |
| VS2-20 | Playback core storage in `cmdmx-core`: stored handles and paging locks, record (Replace/Merge/Update, palette references with fallback), Copy/Move/Delete, palette and patch changes, legends, automatic icon and halo, settings, show schema 3 with migration; `cmdmx-core/tests/playbacks.rs` and the PBK tests in `tests/showfile.rs` green. | PBK-06..14, 24, 31..34, 43..45 | L | done (2026-10-18, #44) |
| VS2-21 | Playback behaviour on the frame: fader modes 0/1/2 with times, references while fading, kill point, release mask/time, Release, playback groups, Flash/Swop/Latch, DBO; scenarios `tests/scenarios/PBK-*.json` green. Needs VS2-20. | PBK-15..23, 25..30 | L | done (2026-10-18, #45) |
| VS2-22 | Playbacks over IPC (extend `ipc.md`) and in the app: strips with legend/icon/halo/lock, live Swop/Flash, Record/Update/Copy/Move/Delete/Release/Latch/Set Legend on handles, Playback Options screen, Active playbacks window, DBO; amend `ui.md` UI-13, 16, 18, 21, 22, 24; `tests/manual/app-playbacks.md` run by the owner. Needs VS2-21. | PBK-35..42 | L | done (2026-10-20, #46; owner run `tests/manual/runs/2026-10-18-VS2-22.md` passed) |
| P1-09 | Write `showfile.md` criteria (SHW): one readable JSON, autosave + atomic rename, versioned schema. | SHW | M | done (2026-10-18; SHW-01..17 approved, SHW-18 added the same day) |
| SHW-a | Show file in `cmdmx-core::show`: schema v1, `Engine::to_show`/`from_show`, stable JSON, version check, lenient load; `cmdmx-core/tests/showfile.rs` and `tests/fixtures/shows/church-demo.cmdmx.json` green. | SHW-01..08 | M | done (2026-10-18, #30) |
| SHW-b | Daemon: shows folder, last show at start (Demo fallback), autosave in place on a saver thread, `.bak` after a lossy load, failing-autosave warning, `.tmp` recovery, `show.*` over IPC (extend `ipc.md`). Needs SHW-a. | SHW-09..15 | M | done (2026-10-18, #31) |
| SHW-c | App: show name and autosave age in the status bar, Show screen with Open/New/Save As and two-step confirm; `tests/manual/app-show.md` run by the owner. Needs SHW-b. | SHW-16, 17 | M | done (2026-10-18, #32; owner run `tests/manual/runs/2026-10-18-SHW-c.md` passed) |
| SHW-d | Daemon command line: `--help`/`-h` prints one line per flag and exits 0; an unknown argument or a bad `--ticks` value exits 2 with the usage; neither opens a show, socket or serial port; `cmdmx-daemon/tests/command_line.rs` green. | SHW-18 | S | done (2026-10-18, #47) |
| VS3-01 | Demo: a service-sized cue list (walk-in, worship, sermon, video, walk-out) plus the 6 front spots on their own fader runs with Go/Back and survives a daemon restart via the show file. | CUE, PBK, SHW | — | done (2026-10-22: the service list in the VS3-05 run, the front spots as a Locked Scale master next to it in `tests/manual/runs/2026-10-22-VS3-07.md`) |

### VS4 — The church: replace Lightkey
| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| VS4-01 | Write `tests/hardware/church.md`: checklist for running a service (rig patched, all fixture types match, front-out works, fallback to Lightkey ready). | — | S | done (2026-10-27, #141; service sections in `tests/hardware/church.md`, the owner fills in the band and speaker fresnels) |
| VS4-02 | VS1-04 serial lines of `tests/hardware/output.md` pass with the Eurolite (now on the owner's desk). | OUT-09, 20..24 | S | done (2026-10-25, #111; mid-run unplug OUT-12 and the fade passed, `tests/hardware/runs/2026-10-25-church.md`) |
| VS4-05 | Serial node writes on its own 30 ms timer instead of every second tick (33 Hz instead of 20 Hz, OUT-24 amended); owner drags a fade on the RGBL par at 361 with no flicker and compares the steps with Lightkey on the same par. If steps remain at 33 Hz, record a criterion for frames cut to the highest patched channel. **Next after VS3-03** (owner, 2026-10-21). | OUT-24 | S | done (2026-10-25, #111; fade comparable with Lightkey, `tests/hardware/runs/2026-10-21-VS4-05.md`; the fraction left is IDEA-29) |
| VS4-04 | (re-scoped 2026-10-24, owner) A TouchOSC layout made for CMDMX on the `/cmdmx` schema (CTL-36/37: faders with legends, page, Go/cue texts, GM/DBO, messages), shipped in the repo; `tests/hardware/touchosc.md` run on the church iPad mini (gate 3). The old layout is not exported. The iPad mini runs the old TouchOSC (Mk1, `.touchosc` layout file; owner 2026-10-24). Church check 2026-10-25: TouchOSC 1.9.8; today it drives Lightkey through MIDI Bridge, OSC host 192.168.178.36 port 21600, incoming 9000 (restore after runs); iPad at 192.168.178.27 on the same LAN as the Mac; OSC from the old layout (`/2/fader1..3` f) reached the Mac on 8000 and feedback to iPad:9000 moved its faders, so both directions work on the church network. iPad mini 1st gen, iOS 9.3.5 (its last), used landscape; layouts were loaded with the TouchOSC Editor's Sync. Needs VS7-03, VS7-04. Layout, generator and Bonjour loader in `touchosc/` (CTL-60..66, 2026-10-25). | CTL-36, 37, 60..66 | M | done (2026-10-25, #112; run `tests/hardware/runs/2026-10-25-VS4-04.md` at home passed after two fixes: `serve.sh` serves the bare `index.xml`, the layout leaves 48 px for TouchOSC's toolbar; Lightkey check in `tests/hardware/church.md`) |
| VS4-06 | Current and next cue clearly apart, on the TouchOSC layout and in the app: the current cue large and marked, the next cue small and grey with "Next:" (owner, VS4-04 run 2026-10-25). Criteria approved by owner 2026-10-25: CTL-63 and CTL-66 amended (`control-surfaces.md`), CUE-42 amended (`cuelists.md`); layout check `touchosc/test_generate.py` in CI; the app line is in `tests/manual/app-cuelists.md` (Claude checks it in the iPad run). | CTL-63, 66, CUE-42 | S | done (2026-10-25, #113; run `tests/hardware/runs/2026-10-25-VS4-06.md` at home passed) |
| VS4-07 | Versioned DMG: a GitHub Actions job on a `v*` tag builds `CMDMX-<version>.dmg` (app and daemon, version in the app's About and `Info.plist`), attached to a GitHub release; not notarised (DECISIONS 2026-10-27); installed and opened on the church Mac. Needs criteria first. Before VS4-03. Criteria approved by owner 2026-10-27 (`release.md`; universal build, Quit stops the engine, first tag `v0.1.0`). | REL-01..16 | M | gate3: `tests/hardware/release.md` |
| VS4-08 | Quit alert matches REL-13: quitting the bundled app says the engine and its DMX stop (the fallback can take the interface), and *Getting started* in the manual says the same; found in the VS8-03 run. UI-26 amended (text per case: engine started/adopted by the app, or not). | REL-13, UI-26, WEB-32 | S | done (2026-10-28, #157; the bundled text is a line in `tests/hardware/release.md`) |
| GRP-01 | Core and show: `delete_group`, `copy_group`, `move_group` (group masters follow), `set_group_legend`, the refusals (empty cell, used cell, mastered group), undo labels, show schema 10 with migration; unit tests `prg_85_…`..`prg_92_…`. Needs P1-24. | PRG-85..92 | M | done (2026-11-01, #196) |
| GRP-02 | Daemon: `group.delete`, `group.copy`, `group.move`, `group.legend` (class edit) and `legend` in the snapshot and `groups` delta; the undo labels of PRG-91 (the caller of `History::edit` gives them); IPC tests. Needs GRP-01. | PRG-92, 93 | S | done (2026-11-01, #197) |
| GRP-03 | App: Delete (two-step, softkey A), Copy, Move and Set Legend on the Groups window, legends in the cells and on group master strips; `tests/manual/app-groups.md` and the manual's *Groups* section; owner run at home before the church service. Needs GRP-02. | PRG-90, 94, 95 | M | done (2026-11-01, #198; run `tests/manual/runs/2026-11-01-GRP-03.md`) |
| GRP-04 | Daemon: the command line message of PRG-90 for a typed `Group 5 Enter` and a group selected from a control surface (GRP-03 shows it for a tap on the Groups window only; the engine sends no message for a successful select, and the app does not parse the line). Needs a small IPC decision: warnings are the only message type today. Also: `Group 5 Enter` on an empty group warns "nothing is selected" instead of naming the empty group (GRP-03 run). | PRG-85, 90, 96, IPC-49 | S | done (2026-11-01, #203; run `tests/manual/runs/2026-11-01-GRP-04.md`) |
| GRP-05 | App: a strip with a legend and no icon of its own shows the legend in full width, so "Front spots" fits a group master's 92 pt strip instead of "Front sp…" (GRP-03 run). | GRM-16, PBK-37 | S | done (2026-11-01, #200) |
| VS4-03 | One real Sunday morning service run entirely on CMDMX, Lightkey on standby as fallback; checklist ticked. | all phase 1 | — | todo |

### Show-proof (IDEA-35 batch A, spec P1-25)
Order approved by owner 2026-11-01, as in this table: what can darken a show first, each task on its own PR.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| SPF-04 | App: quitting asks in every mode and closing the window goes through it, so Cancel keeps the window; manual `running.md`; run in `tests/manual/app-main-screen.md`. | UI-36, REL-13 | S | done (2026-11-01, #210) |
| SPF-01 | Daemon: the power assertion from before the first tick to exit, a failure is one warning; macOS test on `pmset -g assertions` (`out_38_…`, `out_39_…`). | OUT-38, 39 | S | done (2026-11-01, #211) |
| SPF-02 | Daemon: a late tick does not catch up; `out_40_…` on a pure deadline function and the `SIGSTOP` test on loopback. | OUT-40 | S | done (2026-11-01, #212) |
| SPF-03 | App keeps the display awake in console mode; `tests/hardware/sleep.md` with a real sleep during a fade on the Eurolite and Art-Net; the manual says what does not keep the Mac awake (lid, Sleep). Needs SPF-01, 02. | UI-35, OUT-41 | S | gate3: `tests/hardware/sleep.md` |
| SPF-05 | App: an adopted engine that dies is restarted, the restart message; run with `kill -9` as REL-24. | REL-24, 25 | S | done (2026-11-01, #215) |
| SPF-06 | App: level bars never jump (strips, group masters, GM); manual and `tests/manual/app-main-screen.md`. | UI-37 | S | done (2026-11-01, #216) |
| SPF-07 | App and engine test: *New cue times* in the Settings tab; `pbk_46_…`; manual. | PBK-46 | S | done (2026-11-01, #217) |
| SPF-08 | Daemon: message history in the snapshot, `at` on messages, node state changes as messages; `ipc_51_…`, `ipc_52_…`. | IPC-51, 52 | S | done (2026-11-02, #218) |
| SPF-09 | App: Messages sheet with count, the app's own lines, dots that open their screen; manual. Needs SPF-05, SPF-08. | UI-39, 40 | M | done (2026-11-02, #219) |
| SPF-10 | Daemon: `lock.set`, refusals, surfaces dropped, playbacks running on; `ipc_50_…`. | IPC-50 | M | done (2026-11-02, #220) |
| SPF-11 | App: Lock softkey, cover, keypad, refused quit; manual and manual run. Needs SPF-04, SPF-10. | UI-38 | S | done (2026-11-02, #221) |

### Defects in what exists (IDEA-35 batch A2, spec P1-26)
Order approved by owner 2026-11-02, as in this table: what can stick or mislead during a show first.
Builds: DEF-01 + DEF-02; DEF-03; DEF-04 + DEF-05.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| DEF-01 | Daemon: what is held when the lock comes can be let go, from each surface and a client; `ipc_53_…`. | IPC-53 | S | done (2026-11-02, #228) |
| DEF-02 | App: a Flash held with the mouse ends through the cover; the real-mouse lines in `tests/manual/app-main-screen.md`. Needs DEF-01. | UI-41 | S | done (2026-11-02, #228) |
| DEF-03 | App: the restart note says "back" at the first snapshot, ends at the next command, and failures back off to 30 s; manual and the `exit 1` run. | REL-26, REL-27, REL-28 | S | done (2026-11-02, #229) |
| DEF-04 | Core: removal reaches cue, palette and running effects, the load drops palette effect members; `pat_26_…`. | PAT-26 | S | done (2026-11-02, #230) |
| DEF-05 | Core: a mode change reaches cue, programmer and running effects and warns about palettes; manual; `pat_27_…`, `pat_28_…`. | PAT-27, PAT-28 | S | done (2026-11-02, #230) |

### Before batch B (third gap review, spec P1-30)
Approved by the owner 2026-11-04. Patch 0.4.1 follows; nothing from it goes on the church Mac before the service of 2026-11-08. The owner's answers, each as recommended: Keys stays off by default (it keeps stray keys off a running show; UI-49 explains it). The dimmer has both modes, 8-bit and 16-bit. UI-50 clears only what the app said, so a warning never disappears unread.
Builds: NEW-01; NEW-02 + NEW-03.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| NEW-01 | Daemon: a built-in `Generic` / `Dimmer` in the library; `lib_40_…`. | LIB-40 | S | done (2026-11-04, #238) |
| NEW-02 | App: with Keys off a key or a click on the line says how to turn it on; manual; checklist. | UI-49 | S | done (2026-11-04, #239) |
| NEW-03 | App: an armed function's own message goes when it disarms; checklist and the run. | UI-50 | S | done (2026-11-04, #239) |

### Help at hand (fourth gap review, spec P1-32)
Approved when the spec PR merges. Patch follows; it does not change how an operator works. One build: the key needs the bundle, and the chapter is what it opens.
Builds: HLP-01 + HLP-02 + HLP-03.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| HLP-01 | Scripts: the manual in the bundle, `check-dmg.sh` checks it; a test release on the branch. | REL-29 | S | done (2026-11-05, #253) |
| HLP-02 | App: the Help key, menu item and ⌘? open the manual; manual and checklist. Needs HLP-01. | UI-55 | S | done (2026-11-05, #253) |
| HLP-03 | Manual: the chapter *Taking over a show*; a walk on a show not programmed by the reader. | WEB-36 | S | done (2026-11-05, #253) |

### Changing what is recorded (IDEA-35 batch B, spec P1-29)
Approved by the owner 2026-11-04. Sub-release 0.5.0 follows the batch, then a gap review with the app running; nothing goes on the church Mac before the service of 2026-11-08. Release alone: it may have to be reverted alone, as it changes what a running show does.
Builds: REC-01 + REC-02; REC-03; REC-04; REC-05 + REC-06 + REC-07; REC-08 + REC-09; REC-10 + REC-11 + REC-12.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| REC-01 | Core and daemon: As In and delay out on the frame, schema 11 with migration; `cue_56_…`, `cue_57_…` (settings), `cue_58_…`, `ipc_55_…`, scenarios. | CUE-56..58, IPC-55 | M | done (2026-11-04, #242) |
| REC-02 | App: As In in Times and *New cue times*, a refused number goes back; manual and run, read on Art-Net. Needs REC-01. | CUE-56, CUE-57, UI-52 | S | done (2026-11-04, #242) |
| REC-03 | Core: Release fades HTP over the release time; scenario `PBK-47-*.json`; manual and run on Art-Net. | PBK-47 | S | done (2026-11-04, #244) |
| REC-04 | Daemon and app: Times view in the Cue list window, `cue.times` with `cues`; `ipc_56_…`; manual and run. Needs REC-01. | UI-51, IPC-56 | M | done (2026-11-04, #245) |
| REC-05 | App: a one-cue playback in the Cue window, View and ⋯ on each row; manual and run. | UI-53, UI-54 | S | done (2026-11-04, #246) |
| REC-06 | Core and app: effects in the Cue view and their Remove, whole-fixture Remove; `cue_59_…`, `cue_60_…`; manual and run. | CUE-59, CUE-60 | S | done (2026-11-04, #246) |
| REC-07 | Core and app: Off and On, `dormant` stored; `cue_61_…`; manual and run on Art-Net. Needs REC-01 (schema 11). | CUE-61, IPC-57 | M | done (2026-11-04, #246) |
| REC-08 | Core and app: Include on a handle and a cue row; `pbk_48_…`; manual and run. | PBK-48, UI-42 | S | done (2026-11-04, #247) |
| REC-09 | Core and app: Update lists and stores its targets; `pbk_49_…`, `ipc_57_…`; manual and run on Art-Net. | PBK-49, IPC-57 | M | done (2026-11-04, #247) |
| REC-10 | Core and app: Record over a group asks Replace or Merge; `prg_97_…`; manual and run. | PRG-97, UI-42 | S | done (2026-11-05, #249) |
| REC-11 | Core and app: a group master changes its group; `grm_21_…`; manual. | GRM-21 | S | done (2026-11-05, #249) |
| REC-12 | Core and app: Create List and Create Chase stay in Record; `cue_62_…`; manual and run. | CUE-62 | S | done (2026-11-05, #249) |

### Seeing what the rig does (IDEA-35 batch C, spec P1-33)
Approved by the owner 2026-11-05, in the owner's order: L1 with J8 first, then L2, L3, L5, then C1 to C3 and K8. Sub-release 0.6.0 follows the batch; the next gap review waits for the first service on CMDMX.
Builds: SEE-01 + SEE-02; SEE-03; SEE-04 + SEE-05 + SEE-06; SEE-07 + SEE-08 + SEE-11; SEE-09 + SEE-10.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| SEE-01 | Core and daemon: `holding` on a group master and its notice when a show opens; `grm_22_…`, `grm_23_…`. | GRM-22, GRM-23 | S | done (2026-11-05, #255) |
| SEE-02 | App: the GRP tag and holding masters in Active playbacks; manual (*Taking over a show*, why is it dark) and run with a master at 0 seen from page 2. Needs SEE-01. | UI-56 | S | done (2026-11-05, #255) |
| SEE-03 | Core and daemon: `Engine::explain`, `why` and `usage` with `detail`; `eng_25_…` (explain equals the frame), `ipc_60_…`. | ENG-25, IPC-60 | M | done (2026-11-05, #256) |
| SEE-04 | App: the Fixture info sheet with type, groups, cues and palettes, and why each value is what it is; manual and run on Art-Net with a master down. Needs SEE-03. | UI-57 | M | done (2026-11-06, #257) |
| SEE-05 | App: the selection stays in sight in the Fixtures window, dots on page tabs; manual and run. | UI-58 | S | done (2026-11-06, #257) |
| SEE-06 | App: the model under a named tile and the find field; manual and run. | UI-59 | S | done (2026-11-06, #257) |
| SEE-07 | Daemon: `output` per fixture and `output.watch` for grid and DMX, made outside the tick; `ipc_58_…`, `ipc_59_…`. Needs SEE-03. | IPC-58, IPC-59 | M | done (2026-11-07, #266) |
| SEE-08 | App: live output on the tile stripe; manual and run against Art-Net. Needs SEE-07. | UI-60 | S | done (2026-11-07, #266) |
| SEE-11 | Daemon: live output and `output.watch` at most 25 a second instead of 10, the cost of a look measured on a big show; `ipc_58_the_rate_cap`, `ipc_59_…`; manual. IDEA-44, owner 2026-11-07. | IPC-58, IPC-59 | S | done (2026-11-07, #266) |
| SEE-09 | App: the Views screen with Intensity, Grid and DMX; manual and run, the screen against an Art-Net listener. Needs SEE-07. | UI-61 | M | done (2026-11-07, #268) |
| SEE-10 | App: a palette value on one line in Programmer, Cue view and Grid; manual and run with a 12-fixture cue. | UI-62 | S | done (2026-11-07, #268) |

### The screen fits (IDEA-39)
Asked for by the owner 2026-11-07, in the middle of the SEE-08 run: the playback strips fell off the bottom in console
mode on every workspace. The owner's ask is the approval of UI-63.
Builds: FIT-01.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| FIT-01 | App: status bar, attribute bar and playback area always whole from 1280 × 800 pt up and in console mode, the rail scrolls and the side column keys shrink; checklist, checked on the owner's MacBook. | UI-63 | S | done (2026-11-07, #265) |

### Snappy while the rig moves (owner, 2026-11-08)
The owner felt the app grow slower in recent releases; the ask to fix it is the approval of UI-68. UI-69, UI-70 and UI-71 approved by the owner 2026-11-08.
Builds: SNP-01; SNP-03 + SNP-02 (the script first, so SNP-02 is measured with it); SNP-04 + SNP-05; SNP-06.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| SNP-01 | App: live output and the Views data in their own observed object, so an output delta redraws only the tile stripes and the Views screen; CPU measured before and after with `--demo`. | UI-68 | S | done (2026-11-08, #272) |
| SNP-02 | App: the playbacks' live part in its own observed object, read by the strips, cue list windows, Active playbacks, status bar tags and the two sheets only; the rest reads it on a press; run file with the CPU before and after. Needs SNP-01. | UI-69 | M | done (2026-11-08, #273) |
| SNP-03 | Scripts: `scripts/app-cpu.sh` measures the app idle and with `--demo`; the budget (5 %, 15 %) in `DECISIONS.md` and in the PR template line of `CLAUDE.md`. | UI-70 | S | done (2026-11-08, #273) |
| SNP-04 | App: find the fixed cost of a redraw with Instruments; experiments and the cause in the run file. | UI-70 | M | done (2026-11-08, #274) |
| SNP-05 | App: live values drawn outside SwiftUI (tile stripes, strip level and progress, Active playbacks levels, cursor, clocks); `scripts/app-cpu.sh` within UI-70; run on Art-Net by eye. | UI-71, UI-70 | M | done (2026-11-08, #274) |
| SNP-06 | App: the Views screen's live intensities and grid on layers as UI-71, measured with Views open. | UI-71 | S | done (2026-11-16, #332) |

### Working on many at once (IDEA-35 batch D, spec P1-36)
Approved by the owner 2026-11-07, every recommendation accepted (`ui.md`). Unfold and the linked copy are IDEA-46 and IDEA-47.
Builds: MUL-01 + MUL-02; MUL-03; MUL-04; MUL-05.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| MUL-01 | Core and daemon: several playbacks in Copy, Move and Delete, with layout and swap; `pbk_50_…`, `pbk_51_…`, `ipc_61_…`. | PBK-50, PBK-51, IPC-61 | M | done (2026-11-07, #271) |
| MUL-02 | Core and daemon: several palettes, groups and cues; `pal_34_…`, `prg_98_…`, `cue_63_…`. Needs MUL-01. | PAL-34, PRG-98, CUE-63 | S | done (2026-11-07, #271) |
| MUL-03 | App: picking several with ⇧, ⌘ and All, the layout and swap softkeys and Menu latch; manual and run on Art-Net. Needs MUL-02. | UI-64, UI-65 | M | done (2026-11-08, #276) |
| MUL-04 | Core, daemon, control and app: Release all and a page's release; `pbk_52_…`, `ctl_68_…`, scenario; manual and run on Art-Net. | PBK-52, CTL-68, UI-66 | S | done (2026-11-08, #277) |
| MUL-05 | Daemon and app: a new show that keeps the patch; `shw_19_…`; manual and run. | SHW-19, UI-67 | S | done (2026-11-08, #279) |

### Patch and profiles (IDEA-35 batch E, spec P1-39)
Approved by the owner 2026-11-08, every recommendation accepted (`patch.md`). PTC-03 does not need PTC-01.
The Exchange Mapping screen is IDEA-49; Freeze, Curves, Flip, Lamp on/off with macros and RDM are IDEA-50..54.
Builds: PTC-01 + PTC-02; PTC-03; PTC-04; PTC-05 + PTC-06; PTC-07 + PTC-08.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| PTC-01 | Core and daemon: Fixture Exchange of a range, values, slots and palettes carried over; `pat_37_…`, `pat_38_…`, `pat_39_…`, `ipc_62_…`. | PAT-37..39, IPC-62 | M | done (2026-11-09, #284) |
| PTC-02 | App: Exchange on the Patch screen; manual, checklist and run on Art-Net. Needs PTC-01. | UI-72 | S | done (2026-11-09, #284; run `tests/manual/runs/2026-11-09-PTC-02.md`) |
| PTC-03 | App: find in the Patch list, the Add strip can hide, Number and Address empty after an accepted Add; manual and run on about 250 fixtures. | UI-73, UI-74 | S | done (2026-11-09, #285) |
| PTC-04 | Core, daemon and app: Copy a patched fixture and Swap Addresses; `pat_40_…`, `pat_41_…`; manual and run. | PAT-40, PAT-41, UI-75 | M | done (2026-11-09, #286; run `tests/manual/runs/2026-11-09-PTC-04.md`) |
| PTC-05 | Core, daemon and app: Update from library, delete and duplicate a user profile; `pat_42_…`, `lib_41_…`, `lib_42_…`; manual and run. | PAT-42, LIB-41, LIB-42, UI-75 | S | done (2026-11-09, #288; run `tests/manual/runs/2026-11-09-PTC-05-06.md`) |
| PTC-06 | Core, daemon and app: Auto Groups on Add; `pat_43_…`; manual and run. | PAT-43, UI-74 | S | done (2026-11-09, #288; run `tests/manual/runs/2026-11-09-PTC-05-06.md`) |
| PTC-07 | Core and daemon: behaviour at the output (Invert, Limits, Offset, Swap Pan/Tilt), its wire and show schema step, and PAT-40's copy of it; `pat_44_…`..`pat_47_…`, scenario on the frame. | PAT-44..47 | M | done (2026-11-10, #289; run `tests/manual/runs/2026-11-10-PTC-07-08.md`) |
| PTC-08 | App: the Behaviour sheet and its tags; manual and run on Art-Net. Needs PTC-07. | UI-76 | S | done (2026-11-10, #289; run `tests/manual/runs/2026-11-10-PTC-07-08.md`) |

### Controls and small things (IDEA-35 batch F, spec P1-40)
Approved by the owner 2026-11-10, every recommendation accepted (`ui.md`). F3 holds already, IDEA-39 was done by FIT-01; IDEA-38 is checked
in CTR-04's run: it still holds (2026-11-11), so UI-81 (CTR-10) fixes it.
Builds: CTR-01 + CTR-02; CTR-03; CTR-04 + CTR-05 + CTR-07; CTR-06 + CTR-08 + CTR-09; CTR-10 (IDEA-38, alone: it touches every
workspace and may have to be reverted alone).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| CTR-01 | Daemon and app: rename, duplicate and change the device pattern of a mapping on the Control screen; `ctl_70_…`; manual and run. | CTL-69, CTL-70 | S | done (2026-11-10, #291; run `tests/manual/runs/2026-11-10-CTR-01-02.md`) |
| CTR-02 | Daemon and app: copy, move and clear deck keys and a two-step Remove; `ctl_71_…`; manual and run with the Stream Deck. | CTL-71 | S | done (2026-11-10, #291; run `tests/manual/runs/2026-11-10-CTR-01-02.md`) |
| CTR-03 | Core, daemon and app: a name for an output node, schema 14, in the log lines and the status bar; `out_42_…`; manual and run on Art-Net. | OUT-42 | M | done (2026-11-10, #292; run `tests/manual/runs/2026-11-10-CTR-03.md`) |
| CTR-04 | App: Move a fixture's button in the Fixtures window; manual and run, which also checks IDEA-38 with an accessibility click. | UI-77 | S | done (2026-11-11, #293; run `tests/manual/runs/2026-11-11-CTR-04-05-07.md`) |
| CTR-05 | App: the keypad below 1440 pt, and the manual's Command-1 to 5 and `faders_per_page` lines; run at 1280 pt. | UI-78 | S | done (2026-11-11, #293; run `tests/manual/runs/2026-11-11-CTR-04-05-07.md`) |
| CTR-06 | Core and app: `@ +n` and `@ -n`, and the wheel's travel; `prg_100_…`; manual and run on Art-Net. | PRG-100, PRG-101 | S | done (2026-11-11, #295; run `tests/manual/runs/2026-11-11-CTR-06-08-09.md`) |
| CTR-07 | App: an Undo from before this app asks twice, and a notice goes on Clear and a screen change; manual and run. | UI-79, UI-80 | S | done (2026-11-11, #293; run `tests/manual/runs/2026-11-11-CTR-04-05-07.md`) |
| CTR-08 | Core and app: All with an empty programmer, the Normal palette hint and "fader 0 % · no output"; `prg_99_…`, `pal_35_…`; manual. | PRG-99, PAL-35, CUE-64 | S | done (2026-11-11, #295; run `tests/manual/runs/2026-11-11-CTR-06-08-09.md`) |
| CTR-09 | Core and app: a page's legend follows a whole-page copy or delete; `pbk_53_…`; manual and run. | PBK-53 | S | done (2026-11-11, #295; run `tests/manual/runs/2026-11-11-CTR-06-08-09.md`) |
| CTR-10 | App: a hidden workspace leaves the accessibility tree and a background press lands on the workspace on show, keeping each window's view state; run with background computer use and `app-cpu.sh`. | UI-81 | S | done (2026-11-11, #294; run `tests/manual/runs/2026-11-11-IDEA-38.md`) |

### Show files (IDEA-35 batch G, spec P1-41)
Approved by the owner 2026-11-12, every recommendation accepted (`showfile.md`). M1 first; G4's second half holds
already; *Merge from another show* stays P1-37.
Builds: FIL-01 + FIL-02 + FIL-03 (one Show screen row: New, Save Copy and Open's output, the same commands); FIL-04 + FIL-05 (the
shows folder's files); FIL-06 (the one M, apart).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| FIL-01 | Core, daemon and app: New keeps the patch, groups and palettes, a choice of three with that as default; `shw_20_…`; manual and run on Art-Net. | SHW-20 | S | done (2026-11-14, #301; run `tests/manual/runs/2026-11-12-FIL-01-02-03.md`) |
| FIL-02 | Daemon and app: Save Copy stays in the open show; `shw_21_…`; manual and run. | SHW-21 | S | done (2026-11-14, #301; run `tests/manual/runs/2026-11-12-FIL-01-02-03.md`) |
| FIL-03 | Daemon and app: Open keeps this Mac's output when asked, New always does; `shw_24_…`; manual and run on Art-Net with the Eurolite. | SHW-24 | S | gate3: `tests/hardware/church.md` |
| FIL-04 | Daemon and app: rename, delete to the Trash and Show in Finder on the Show screen; `shw_22_…`; manual and run. | SHW-22 | S | done (2026-11-14, #303; run `tests/manual/runs/2026-11-14-FIL-04-05.md`) |
| FIL-05 | Daemon and app: a file changed outside CMDMX is kept aside, and Open of the open show reloads it; `shw_23_…`; manual and run. | SHW-23 | S | done (2026-11-14, #303; run `tests/manual/runs/2026-11-14-FIL-04-05.md`) |
| FIL-06 | Core, daemon and app: a printable HTML report of fixtures, groups, palettes and playbacks; `shw_25_…`; manual and run. | SHW-25 | M | done (2026-11-14, #304; run `tests/manual/runs/2026-11-14-FIL-06.md`) |

### Merge from another show (spec P1-37)
Approved by the owner 2026-11-17, every recommendation accepted (`showfile.md`, SHW-27..31, UI-89). No schema change.
Builds: MRG-01 + MRG-02 (one behaviour across core and daemon: the daemon only reads the file and runs the core's plan; MRG-01 is
the one M); MRG-03 alone (the app's sheet, M, on the finished commands).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| MRG-01 | Core: the merge plan from two shows (proposed and edited fixture map, places without overwriting, palettes and groups brought along or linked, values of unmapped fixtures left out) and applying it as one undo step; `shw_28_…` to `shw_31_…`. | SHW-28..31 | M | done (2026-11-17, #342) |
| MRG-02 | Daemon: `show.merge.read` reads and migrates a show without writing it, `show.merge` with `dry_run`, the plan answer, the notice and the lock; `shw_27_…`, `shw_31_…`. Needs MRG-01. | SHW-27, 31 | S | done (2026-11-17, #342) |
| MRG-03 | App: *Merge…* on the Show screen, a sheet with Groups, Palettes, Playbacks and Fixtures tabs that shows each dry run's plan; `tests/manual/app-show.md` amended and run on Art-Net. Needs MRG-02. | UI-89 | M | done (2026-11-17, #344) |

### Blind and Edit (IDEA-35 B7, spec P1-31)
Approved by the owner 2026-11-17, every recommendation accepted: PRG-105..109, PAL-36, PAL-37, IPC-67, UI-90..92, CTL-75
(`ui.md`, *Owner decisions (P1-31)*). No schema change: Blind and an edit are live state.
Builds: BLD-01 + BLD-02 (one behaviour across core and daemon; BLD-01 is the one M); BLD-03 alone (the app, on the finished
commands); BLD-04 + BLD-05 (Edit across the layers, after BLD-01: its save asks in Blind).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| BLD-01 | Core: Blind keeps a frozen copy of the programmer for the output, refuses Highlight, leaves with a fade or a clear, asks before a stored change reaches the stage, and ends on New and Open; `prg_105_…` to `prg_109_…`. | PRG-105..109 | M | done (2026-11-17, #346) |
| BLD-02 | Daemon: `programmer.blind`, `confirm` and the `on_stage` reply, `blind` in snapshot and delta, `key blind` with its feedback; `ipc_67_…` (Blind part), `ctl_75_…` (Blind part). Needs BLD-01. | IPC-67, CTL-75 | S | done (2026-11-17, #346) |
| BLD-03 | App: the Blind button, violet frame, BLIND tag and Programmer title, the leave sheet and the on-stage sheet; the manual's Blind section; checked by hand on Art-Net. Needs BLD-02. | UI-90, UI-92 | S | done (2026-11-18, #347) |
| BLD-04 | Core and daemon: `palette.edit`, `edit_save` and `edit_cancel` with the programmer set aside and given back, the refusals while editing, `editing` in snapshot and delta, `key edit`; `pal_36_…`, `pal_37_…`, `ipc_67_…` (Edit part). Needs BLD-01. | PAL-36, 37, IPC-67, CTL-75 | S | done (2026-11-18, #349) |
| BLD-05 | App: the Edit button, the EDIT tag, the outlined cell, the Save and Cancel softkeys; the manual's palette page; checked by hand. Needs BLD-04. | UI-91 | S | done (2026-11-18, #349) |

### Small views: where a tracked value comes from, a screen visit (IDEA-45, IDEA-56; spec P1-44)
Approved by the owner 2026-12-01, every recommendation accepted (`engine-merge.md` ENG-26, `ipc.md` IPC-68, `ui.md` UI-93, UI-94,
*Owner decisions (P1-44)*). No schema change.
Builds: SMV-01 alone (one behaviour across core, daemon and app: the label follows the base); SMV-02 alone (the app only, and it
shares nothing with SMV-01).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| SMV-01 | Core, daemon and app: a tracked value's base, label and `why` name the cue that stored it, and Fixture info says "tracked from Q1"; `eng_26_…`, `ipc_68_…`; manual `running.md`; checked by hand on Art-Net. | ENG-26, IPC-68, UI-93 | S | done (2026-12-01, #353; run `tests/manual/runs/2026-12-01-SMV-01.md`) |
| SMV-02 | App: the workspaces stay built, hidden and out of reach, while a screen is on show, so a visit keeps every window's view state; `scripts/app-cpu.sh` with a screen on show; checked by hand. | UI-94 | S | done (2026-12-01, #354; run `tests/manual/runs/2026-12-01-SMV-02.md`) |

### Fixture extras: Freeze, Curves, Flip, Lamp macros, RDM (IDEA-50..54; spec P1-45)
Approved by the owner 2026-12-01, every recommendation accepted (`patch.md` PAT-48..51 and *Owner decisions (P1-45)*, `programmer.md` PRG-110,
`fixture-library.md` LIB-43, `output-protocols.md` OUT-44, 45, `showfile.md` SHW-32, `ipc.md` IPC-69, `ui.md` UI-95..97). Schema 16.
Builds: XTR-01 + XTR-02 (Freeze and Curves across the layers, both behaviour fields; XTR-01 is the one M); XTR-03 alone (Flip, needs
only LIB-16's ranges); XTR-04 + XTR-05 (the macros across the layers; XTR-04 is the one M); XTR-06 alone (RDM, L); XTR-07 alone (the
RDM tab, M, with its gate 3 run, so it keeps nothing else from being done).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| XTR-01 | Core and daemon: `curve` and `frozen` as behaviour fields at the output, `patch.freeze`, the `Frozen` modifier, schema 16; `pat_48_…`, `pat_49_…`, `shw_32_…`, `ipc_69_…` (Freeze and Curve part). | PAT-48, 49, SHW-32, IPC-69 | M | done (2026-12-01, #356; run `tests/manual/runs/2026-12-01-XTR-01-02.md`) |
| XTR-02 | App: Curve and Freeze in the Behaviour sheet, the `FRZ` and `CRV` tags, Fixture info's "frozen at"; manual `patch.md`; checked by hand on Art-Net. Needs XTR-01. | UI-95 | S | done (2026-12-01, #356; run `tests/manual/runs/2026-12-01-XTR-01-02.md`) |
| XTR-03 | Core, daemon and app: `programmer.flip` on the targets and the **Flip** softkey; `prg_110_…`, `ipc_69_…` (Flip part); manual; checked by hand on Art-Net. | PRG-110, IPC-69, UI-96 | S | done (2026-12-01, #357) |
| XTR-04 | Library, core and daemon: macro slots from QLC+ and GDTF with their hold, `patch.macro` at the output, the `Macro` modifier; `lib_43_…`, `pat_50_…`, `shw_32_…` (slot part), `ipc_69_…` (macro part). | LIB-43, PAT-50, SHW-32, IPC-69 | M | done (2026-12-02, #358; run `tests/manual/runs/2026-12-02-XTR-04-05.md`) |
| XTR-05 | App: **Macros** on the Selection softkeys with the questions for Lamp off and Reset, the profile editor's macro, hold and range fields; manual; checked by hand on Art-Net. Needs XTR-04. | UI-96, LIB-43 | S | done (2026-12-02, #358; run `tests/manual/runs/2026-12-02-XTR-04-05.md`) |
| XTR-06 | Protocols and daemon: RDM over Art-Net (discover, identify, address, personality) and `patch.rdm`; `out_44_…`, `out_45_…`, `pat_51_…`, `ipc_69_…` (RDM part) against a simulated node. | OUT-44, 45, PAT-51, IPC-69 | L | done (2026-12-02, #359; run `tests/manual/runs/2026-12-02-XTR-06.md`) |
| XTR-07 | App: the RDM tab in Patch; `tests/hardware/rdm.md` for the owner's run with an RDM-enabled Art-Net node. Needs XTR-06. | UI-97 | M | gate3: `tests/hardware/rdm.md` |

### Unfold a cue list or chase onto the faders (IDEA-46; spec P1-46)
Approved by the owner 2026-12-03, every recommendation accepted (`cuelists.md` CUE-70..74 and *Owner decisions (P1-46)*, `ipc.md` IPC-70, `control-surfaces.md`
CTL-76, `ui.md` UI-98). No schema change: Unfold is live state.
Builds: UNF-01 alone (the engine and the surfaces, L); UNF-02 alone (the app, M, needs UNF-01; it shares no code with it); UNF-03 alone (S, after its criterion line).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| UNF-01 | Core, daemon and control: `unfold.set`, cue pages on the slots, an unfolded fader playing its cue's state beside the list, leaving, Record `Insert` before a cue, the `page` object and `cue` on `fader.set` and `playback.button`, surfaces on the slot's cue; `cue_70_…` to `cue_74_…`, scenarios `CUE-72-*`, `CUE-73-*`, `ipc_70_…`, `ctl_76_…`. | CUE-70..74, IPC-70, CTL-76 | L | done (2026-12-03, #363) |
| UNF-02 | App: Unfold on a list's handle, the strips and pages column on cues, the Unfold bar with Exit Unfold, armed functions on an unfolded strip as on a cue row, Record's Insert; manual; checked by hand on Art-Net. Needs UNF-01. | UI-98 | M | done (2026-12-03, #364) |
| UNF-03 | App: while a list is unfolded, Record's BPM and Rate Master softkeys (lowest empty handle) and a deck key's page-relative `upper n` use the playback page shown before Unfold, not the cue page (open point of `tests/manual/runs/2026-12-03-UNF-02.md`); needs a line in UI-98 first. | UI-98, UI-18, CTL-58 | S | done (2026-12-04, #365; run `tests/manual/runs/2026-12-04-UNF-03.md`) |

### Calm messages, taking over, a BCF2000 behind MIDI (IDEA-24, IDEA-37, IDEA-48; spec P1-47)
Approved by the owner 2026-12-04, every recommendation accepted (`release.md` REL-31, `showfile.md` SHW-13's note, `ui.md` UI-99, `control-surfaces.md`
CTL-77, CTL-78, each with *Owner decisions (P1-47)*). No schema change.
Builds: MSG-01 alone (S); TKO-01 alone (S; the launcher, shares nothing with MSG-01); MCU-01 alone (M; holds a gate 3 run).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| MSG-01 | Daemon and app: "autosave of … works again" as a `notice`, and the message zone showing a notice in the text colour, a warning amber, an error red; `shw_13_works_again_is_a_notice`; manual; checked by hand. | SHW-13, UI-99 | S | done (2026-12-04, #368) |
| TKO-01 | App: an app on another engine starts its own bundled engine at once when that engine goes, with the Messages line; manual; the manual run of REL-31. | REL-31 | S | done (2026-12-04, #370; run `tests/manual/runs/2026-12-04-TKO-01.md`) |
| MCU-01 | Control and daemon: the Mackie host connection query decoded, full feedback on it, the Mackie Control profile for a device with nothing else; `ctl_77_…`, `ctl_78_…`; the manual on reaching slots 9 and up; `tests/hardware/bcf2000.md` lines for the owner's BCF2000 over DIN MIDI. | CTL-77, CTL-78 | M | gate3: `tests/hardware/bcf2000.md` |

### Behaviour that differs from Titan (IDEA-35 batch I, spec P1-42)
Approved by the owner 2026-11-14, every recommendation accepted (`cuelists.md`, *Owner decisions (P1-42)*). I1, I3, I6 and K6 went into
batch B; the rest of I with K4, K5, L4 and M4. The first build that saves a new option raises the schema to 15 (SHW-26).
Builds: TTN-05 + TTN-02 + TTN-03 (the Go and the connected chase: Go block, control vocabulary, CUE-32's code; K4 first);
TTN-04 + TTN-06 + TTN-10 (the cues in the Cue list window: follow, legends at recording, blocks of rows; the one M);
TTN-07 + TTN-08 + TTN-09 (shapes on playbacks: one function, `with_effect`, and the Handle tab); TTN-01 (the command line apart,
so it can be reverted alone if keypad habits disagree).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| TTN-01 | Core and app: `@ @` is full and the setting *Channel levels* gives Titan's single-digit mode; `prg_102_…`, `prg_103_…`, `shw_26_…`; manual and run on the keypad and Mac keys. | PRG-102, PRG-103, SHW-26 | S | done (2026-11-15, #313) |
| TTN-02 | Core, daemon and app: a crossfade field in the Go block and the `speed` and `xfade` control actions on the connected chase; `cue_65_…`; manual and run on Art-Net. | CUE-65 | S | done (2026-11-14, #307; run `tests/manual/runs/2026-11-14-TTN-05-02-03.md`) |
| TTN-03 | Core and app: Go and Back set a Forward or Backward chase's direction, a direction button in the Go block and a `direction` control action; `cue_66_…`; manual and run on Art-Net. | CUE-66 | S | done (2026-11-14, #307; run `tests/manual/runs/2026-11-14-TTN-05-02-03.md`) |
| TTN-04 | App: the Cue list window follows the live cue, with a Follow toggle; manual and run on a list of 40 cues. | CUE-67 | S | done (2026-11-14, #308; run `tests/manual/runs/2026-11-14-TTN-04-06-10.md`) |
| TTN-05 | Core, daemon and app: a second Go within `go_guard` (default 0.5 s) is ignored with a warning; `cue_68_…`, `shw_26_…`; manual and run with two Space presses. | CUE-68, SHW-26 | S | done (2026-11-14, #307; run `tests/manual/runs/2026-11-14-TTN-05-02-03.md`) |
| TTN-06 | Core and app: an automatic legend for a new playback or cue from its group and palettes, and a Legend softkey after a store; `pbk_54_…`, `shw_26_…`; manual and run. | PBK-54, SHW-26 | S | done (2026-11-14, #308; run `tests/manual/runs/2026-11-14-TTN-04-06-10.md`) |
| TTN-07 | Core and app: the playback option Shape size (Fader, Fixed, HTP Fader); `fx_46_…`, `shw_26_…`; manual and run on Art-Net. | FX-46, SHW-26 | S | done (2026-11-15, #312; run `tests/manual/runs/2026-11-15-TTN-07-08-09.md`) |
| TTN-08 | Core and app: a held Swop stops other playbacks' shapes, all or dimmer only by the setting Swop stops; `fx_47_…`, `shw_26_…`; manual and run on Art-Net. | FX-47, SHW-26 | S | done (2026-11-15, #312; run `tests/manual/runs/2026-11-15-TTN-07-08-09.md`) |
| TTN-09 | Core and app: the playback option Mask shapes per attribute group; `fx_48_…`, `shw_26_…`; manual and run on Art-Net. | FX-48, SHW-26 | S | done (2026-11-15, #312; run `tests/manual/runs/2026-11-15-TTN-07-08-09.md`) |
| TTN-10 | Core, daemon and app: move or copy a block of cues to a number, the end or another list; `cue_69_…`; manual and run. | CUE-69 | M | done (2026-11-14, #308; run `tests/manual/runs/2026-11-14-TTN-04-06-10.md`) |

### Input paths and what you can see (IDEA-35 batch J, spec P1-43)
Approved by the owner 2026-11-15, every recommendation accepted (`ui.md`, *Owner decisions (P1-43)*). J8 was batch
C; K3 joins, and K2's rest goes with J3. No schema change. DEF-06 and TST-01 (below, under the supporting specs) get their
criteria in the same spec and are built apart from J, as they share nothing with it.
Builds: INP-03 + INP-07 + INP-08 (the menu bar and the pages: the Console menu with its keys and Show engine log, Page keys
and the page marks; the one M; first, as K2 and J3 are daily); INP-02 + INP-09 (the Fixtures window: a range by mouse and the
Groups switch); INP-01 (alone: core, IPC and the wheels, the M, reverted alone if typing habits disagree); INP-04 (the L,
alone); INP-05 + INP-06 (the control layer's keys and bindings: the saved-code lock and bindings to nothing; the M).
DEF-06 alone and TST-01 alone, beside these.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| INP-01 | Core, daemon and app: a number on the command line, then a click on a wheel's name, sets that attribute in the wheel's unit or as a slot number; `prg_104_…`, `ipc_63_…`; manual and run on Art-Net. | PRG-104, IPC-63, UI-82 | M | done (2026-11-15, #321; run `tests/manual/runs/2026-11-15-INP-01.md`) |
| INP-02 | App: ⇧-click and a box drawn over the tiles select a range of fixtures in window order; manual and run on Art-Net with Fan. | UI-83 | S | done (2026-11-15, #320; run `tests/manual/runs/2026-11-15-INP-02-09.md`) |
| INP-03 | App: Titan's Alt keys on ⌥ whatever Keys says, Page Up and Down, the numeric `/` and `*`, and a Console menu that lists them; manual and run. | UI-86 | M | done (2026-11-15, #317; run `tests/manual/runs/2026-11-15-INP-03-07-08.md`) |
| INP-04 | Daemon and app: with the app open, a surface's keypad goes into the app's one command line and its programming keys arm the app's functions, a surface press being the target; `ipc_64_…`, `ctl_72_…`; manual and run with the on-screen deck and a virtual MIDI port. | IPC-64, CTL-72, UI-84 | L | done (2026-11-15, #322; run `tests/manual/runs/2026-11-15-INP-04.md`) |
| INP-05 | Daemon and app: `key lock` locks with a code saved on this Mac from the Lock prompt; `ipc_65_…`, `ctl_73_…`; manual and run. | IPC-65, CTL-73, UI-85 | S | done (2026-11-15, #324; run `tests/manual/runs/2026-11-15-INP-05-06.md`) |
| INP-06 | Daemon and app: `usage` names the controls on a group, palette or playback, a delete or Move says so, and the Control screen marks a binding to nothing; `ipc_66_…`, `ctl_74_…`; manual and run. | IPC-66, CTL-74 | M | done (2026-11-15, #324; run `tests/manual/runs/2026-11-15-INP-05-06.md`) |
| INP-07 | App: a page button shows a green bar while a playback on that page runs; manual and run on Art-Net. | UI-87 | S | done (2026-11-15, #317; run `tests/manual/runs/2026-11-15-INP-03-07-08.md`) |
| INP-08 | App: when the engine stops, its panic line from `daemon.log` in the Messages sheet, and Show engine log; manual and run with a bundle whose engine panics. | REL-30 | S | done (2026-11-15, #317; run `tests/manual/runs/2026-11-15-INP-03-07-08.md`) |
| INP-09 | App: a switch between Fixtures and Groups in the Fixtures window, remembered per workspace; manual and run on Colour and Playbacks. | UI-88 | S | done (2026-11-15, #320; run `tests/manual/runs/2026-11-15-INP-02-09.md`) |

### The phone patch page and parking (IDEA-42, IDEA-43; specs P1-34, P1-35)
Both before Christmas, when the church runs on CMDMX (owner, 2026-11-06). The phone page first, then parking; the
park buttons on the phone come with PRK-02.
Builds: RMB-01 + RMB-03; RMB-02; RMB-04; PRK-01; PRK-02.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| RMB-01 | Daemon: the remote listener on its own port, the login as a salted hash in `state.json`, tokens, the `Origin` check, five tries, the allow-list, the remote snapshot and `remote.highlight`; `rmt_01_…` to `rmt_08_…`. The park commands join the allow-list in PRK-02. | RMT-01..08 | M | done (2026-11-06, #259) |
| RMB-03 | App: Settings › Remote with username, password, port, on/off, the address and its QR code; manual. Needs RMB-01. | RMT-15 | S | done (2026-11-06, #259) |
| RMB-02 | Daemon: the built-in page (login, list, card, walking with Highlight, offline and locked); manual section and `tests/manual/remote-patch.md` run on a real phone against Art-Net. Needs RMB-01. | RMT-09..12, RMT-14, RMT-16 | M | done (2026-11-06, #260) |
| RMB-04 | Daemon: find why the RMB-02 run's remote login stopped taking the password it was set with (`tests/manual/runs/2026-11-06-RMB-02.md`), or close it with a restart-and-login test that shows it cannot. | RMT-01, RMT-04 | S | done (2026-11-07, #263) |
| PRK-01 | Core and daemon: `patch.park`, `patch.unpark`, `park_conflicting`, skipped live, what is kept, `parked` on the wire and the schema step; `pat_29_…` to `pat_34_…`. | PAT-29..34 | M | done (2026-11-06, #261) |
| PRK-02 | App and page: Park and Unpark on the Patch screen, greyed `PARK` tiles, Park conflicting and move; Park, Unpark and Park and move on the phone card; manual and run on Art-Net. Needs PRK-01 and RMB-02. | PAT-35, PAT-36, RMT-13 | S | done (2026-11-07, #262) |

### Functions and consequences (IDEA-35 batch H, spec P1-27)
Order proposed with the spec: what can change the stage by surprise first. Sub-release 0.4.0 follows the batch, then a gap review with the app running; nothing from H goes on the church Mac before the service of 2026-11-08.
Builds: FUN-01 + FUN-02; FUN-03 + FUN-04; FUN-05 + FUN-06.

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| FUN-01 | App: the UI-42 table on every target and Flash or Swop as a target while armed; manual and the run in `tests/manual/app-main-screen.md`. | UI-42, UI-43 | M | done (2026-11-03, #233) |
| FUN-02 | App: `Group n` and `Palette n` with Enter act as a tap, any other line is refused, Enter confirms a waiting Delete; manual and the run. Needs FUN-01. | UI-46 | S | done (2026-11-03, #233) |
| FUN-03 | App: Esc one level up, whatever Keys says, and opening a screen disarms; manual reference table and the run. | UI-44, UI-45 | S | done (2026-11-03, #234) |
| FUN-04 | App: Lock button in the status bar and ⌘L; manual reference table and the run. | UI-48 | S | done (2026-11-03, #234) |
| FUN-05 | Core and daemon: `usage` for a palette and for a set of fixtures; `ipc_54_…`. | IPC-54 | S | done (2026-11-03, #235) |
| FUN-06 | App: the delete and remove confirmations say what they touch; manual and the run. Needs FUN-05. | UI-47 | S | done (2026-11-03, #235) |

### VS8 — CMDMX by Colourmotion: name, logo and website (IDEA-19, IDEA-20)
Approved with P1-21 (owner, 2026-10-27). Order: VS8-01, then VS8-03 with a placeholder logo
(DECISIONS 2026-10-28), VS8-02 when the owner has the Colourmotion logo; the manual rows VS8-04..07
after VS8-03, in any order.

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| VS8-01 | Rename to CMDMX: app target, bundle, DMG and release names, sACN/Art-Net/Bonjour/TouchOSC names, messages, data folders with the daemon's one-time migration, living docs, repo links; `scripts/check-brand.sh` green in CI; the owner renames the GitHub repo; a `workflow_dispatch` DMG `CMDMX-0.0.0.dmg` opens on the owner's Mac and finds the shows from the old folder. | BRD-01..11 | M | gate3: `tests/hardware/release.md` |
| VS8-02 | Logo (starts when the owner has found the Colourmotion logo; the concepts build on it): three concepts shown to the owner, the pick recorded in DECISIONS, then the SVG masters, app icon in the bundle, favicons, og and social-preview images and the README lockup; the masters replace the placeholder files in `subprojects/website/brand/` under the same names. | BRD-20..25 | M | todo |
| VS8-03 | Website: `subprojects/website/` with the landing page, `build.sh` filling the latest release, `website.yml` on GitHub Pages under the owner's own domain (push, dispatch, called by `release.yml`), PR build check; the page is live and shows the latest DMG; `tests/hardware/website.md` (gate 3). Needs VS8-01; a placeholder logo until VS8-02 and `aottens.github.io/CMDMX` until the owner names the domain (one line in `subprojects/website/CNAME`; DECISIONS 2026-10-28). | WEB-01..03, 10..14, 20..22 | M | done (2026-10-28, #156; run `tests/hardware/runs/2026-10-28-VS8-03.md`) |
| VS8-04 | Manual skeleton: mdBook with search, print page and the mark, the release-tag checkout with the preview banner, the link check, CLAUDE.md and `check-tracking.py` manual rule; sections 1–3 and 13 written. Needs VS8-03. | WEB-23, 30..34 | M | done (2026-10-28, #148; live check in `tests/hardware/website.md`) |
| VS8-05 | Manual sections 4–6 (patching, programming, palettes) with screenshots. Needs VS8-04. | WEB-31, 32 | M | done (2026-10-28, #149) |
| VS8-06 | Manual sections 7–9 (playbacks and cues, cue lists, running a show) with screenshots. Needs VS8-04. | WEB-31, 32 | M | done (2026-10-28, #150) |
| VS8-07 | Manual sections 10–12 (control surfaces, shows and files, reference). Needs VS8-04. | WEB-31, 32 | M | done (2026-10-28, #151) |
| VS8-08 | Notarise the DMG (Developer ID signing and `notarytool` in `make-dmg.sh`, signing secrets in `release.yml`, stapled ticket, install steps shrink to drag-to-Applications); needs criteria in `release.md` and the owner's Apple Developer account first; done before the site is announced. | REL-17..23 (approved 2026-10-28, #152), REL-05, 08, 09, 15, 16 amended | M | gate3: `tests/hardware/release.md` (*Notarised install*; the owner sets the five secrets and runs a `workflow_dispatch` first) |
| VS8-09 | Notarisation later: a tag without the signing secrets builds an ad hoc release with a warning (REL-20 amended), and the install texts on the page, release notes and manual go back to the not-notarised steps until the first notarised tag (REL-22 amended). | REL-20, 22 (amended 2026-10-28) | S | done (2026-10-28, #154) |
| VS8-10 | First notarised release: when the owner has joined the Apple Developer Program and set the five secrets, a tag without them fails again (REL-20), the install texts shrink to drag to Applications (REL-22) and that PR cuts the tag; then the site is announced. Needs the owner's membership. | REL-20, 22 | S | todo |
| VS8-11 | CI and release on a supported macOS runner: `ci.yml` (app job) and `release.yml` (DMG job) move from `macos-14` (retired 2026-11-02, brownouts before) to `macos-15`; the app job and a `workflow_dispatch` DMG build are green there. | REL-09 | S | done (2026-10-31, #188) |

### Supporting specs (needed by the milestones above)
| Id | Task | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| P1-05 | Write `control-surfaces.md` as a **general MIDI and OSC control layer** (owner, 2026-10-23): any MIDI device in/out, actions, learn, feedback, portable mappings, several devices; surface profiles on top (Mackie Control / BCF2000); OSC schema and feedback, TouchOSC as one client; owner approves. | CTL | M | done (2026-10-23; #74, CTL-05..43 approved, the ten owner decisions in the spec) |
| VS7-01 | `cmdmx-control`: generic MIDI decode (note/CC/14-bit CC/pitch bend/program, relative encodings), mapping model + JSON, action catalogue, conversions, pickup, feedback diffing, learn guess, own OSC 1.0 codec; unit tests carry the CTL ids. Needs P1-05 approval. | CTL-05, 07, 09..13, 17..20, 22, 26, 27, 34, 36 | L | done (2026-10-23, merged #76) |
| VS7-02 | Daemon: CoreMIDI devices via `midir`, hotplug, mapping files + `state.json`, actions on the command channel, feedback after the tick, Learn, `control.*` over IPC; test with a virtual port. Needs VS7-01. | CTL-06, 08, 14..16, 21, 23..25, 28, 29, 39, 40 | L | done (2026-10-23, #77) |
| VS7-03 | Daemon: OSC socket, built-in `/cmdmx` schema, feedback clients, custom addresses and their Learn; loopback test. Needs VS7-02. | CTL-35..38 | M | done (2026-10-23, #80; spec records the details: `mapping` setting, feedback list, `clients` shape) |
| VS7-04 | App: Control screen (devices, OSC panel, bindings table, Export/Import), learn mode on the main screen, status-bar Control dot; owner run. Needs VS7-02. | CTL-41..43 | M | done (2026-10-23, #82; owner run `tests/manual/runs/2026-10-23-VS7-04.md` passed; also `control.order` for the Mackie unit order, CTL-31, and the MIDI hotplug fix) |
| P1-16 | Write group masters (Scale / HTP / Limit / TakeOver) as PBK or own criteria; owner approves (owner, 2026-10-18: own small spec, later in phase 1). | GRM | S | done (2026-10-21; GRM-01..19 approved, the six owner decisions as recommended; build tasks VS3-06/07) |
| P1-10 | **First (owner, 2026-10-22).** Decide and spec one engine-wide undo (programmer, palettes, playbacks, patch, show edits) as UI v0.1 shows it, with build tasks for it; owner approves. | — | M | done (2026-10-22; `specs/modules/undo.md` UNDO-01..20, IPC-30/31 and ADR-008 approved, the seven owner questions as recommended; build tasks VS5-01..03) |
| VS5-01 | Core: `cmdmx-core::undo` history and edit-state capture/restore on `Engine`; scenario tests `tests/scenarios/UNDO-*.json` green. | UNDO-01..03, 05..12, 16, 17 | M | done (2026-10-22; `cmdmx-core::undo`, `Engine::edit_state`, scenarios UNDO-05/09) |
| VS5-02 | Daemon: every IPC command classified (unit test), the history around `apply`, reset on show switch, `undo`/`redo` over IPC with the `undo` snapshot field and delta. Needs VS5-01. | UNDO-04, 13..15, IPC-30/31 | S | done (2026-10-22; `class` table in `cmdmx-daemon`, `run` wraps `apply` in the history, `undo`/`redo` commands, `undo` snapshot field and delta) |
| VS5-04 | Undo and redo let go of LTP attributes as Clear does (`clear_ltp`): after Undo of a Locate with Release, Pan/Tilt return to their defaults. Engine test with the criterion id; no IPC or app change. | PRG-45, UNDO-12 | S | done (2026-10-22, #67; owner, VS2-05 run finding 3) |
| VS5-03 | App: Undo/Redo keys in the programmer summary, Undo softkey, ⌘Z/⇧⌘Z, "Undone:" messages; owner run `tests/manual/app-undo.md` passes. Needs VS5-02. | UNDO-18..20 | M | done (2026-10-22; Undo/Redo keys with tooltip labels, softkey G, ⌘Z/⇧⌘Z outside text fields, "Undone:"/"Redone:" messages; run `tests/manual/runs/2026-10-22-VS5-03.md`). Undo complete |
| P1-18 | Multi-universe output: complete OUT-13 (lines → nodes in the show file, schema bump, IPC to view and edit nodes, what the app shows, the `--serial`/`--artnet-target` flags), replacing the slice-1 OUT-15/16; build tasks after approval. Done when a fixture patched on universe 2 leaves on Art-Net/sACN universe 2. Today the core renders every universe but the daemon sends line 1 only. | OUT | M | done (2026-10-22; OUT-13 rewritten, OUT-23 amended, OUT-25..37 approved, the six questions as proposed; build tasks VS6-01..03) |
| VS6-01 | Core: `output` in the show (schema 6, migration 5 → 6 with default nodes for every patched universe), node model, defaults, auto lines on patch edits, checks, undo; tests carry the criterion ids. | OUT-13, 25..28 | M | done (2026-10-22, merged #69; OUT-26 gains the rule for a default node whose destination is in use) |
| VS6-02 | Daemon: nodes from the show, one frame per line, reconcile on change without touching unchanged nodes, removed flags exit 2, `--no-*` kill switches, `output.add/edit/remove` and `output.ports` over IPC, OUT-23 hint; hardware checklist lines added. Done when a fixture patched on universe 2 leaves on Art-Net/sACN universe 2. Needs VS6-01. | OUT-23, 29..35 | M | done (2026-10-22, merged #71) |
| VS6-04 | Fix: on `output.add/edit` a number that does not fit its field (`priority` 300, `port_address`/`universe`/`line` 70000, negatives) gets OUT-28's range text instead of serde's (`invalid value: integer 300, expected u8`); found in the VS6-03 owner run. | OUT-28 | S | done (2026-10-22, merged #73) |
| VS6-03 | App: protocol dots in the status bar and the Output screen (table, add/edit/remove, serial port dropdown, "no output" warning row); owner run passes, the Eurolite chosen there survives a daemon restart. Needs VS6-02. | OUT-36/37 | M | done (2026-10-25, #111; Eurolite steps passed in `tests/hardware/runs/2026-10-25-church.md`) |
| P1-19 | Spec native Stream Deck support (IDEA-22, owner 2026-10-23: late phase 1, after VS7-04) as CTL criteria on the control layer: route (native HID / Elgato plugin), models, key images (legend, colour, level, state) as a feedback kind, linking playbacks to keys in the app (drag or Learn); owner approves. | CTL | M | done (2026-10-25, #103; CTL-44..58 and ADR-009 approved, the nine questions as recommended; build tasks VS7-05..08) |
| VS7-05 | `cmdmx-control`: Stream Deck model table (`profiles/streamdeck-models.json`), HID report codec (key/touch/dial/strip inputs, image packets, brightness), deck pages and the `deck page` actions, key looks, the pure key image renderer (golden images per key size), the default deck mapping. Needs P1-19. | CTL-45, 47..51 | L | done (2026-10-25, #115; the owner's deck is a Stream Deck Original, 0fd9:0060) |
| VS7-06 | Daemon: `deck` thread through `hidapi` (enumerate, exclusive open only when enabled, Busy retry 2 s, Unsupported, hotplug, newest-look writes, brightness, blank on disable/quit), deck inputs to commands, image feedback, Learn, snapshot `control.devices` deck fields and `control.deck`; fake-HID tests. Needs VS7-05. | CTL-44, 46, 52..54, 56, 57 | L | done (2026-10-25, #117; short check on the owner's Original passed, `tests/manual/runs/2026-10-25-VS7-06.md`) |
| VS7-07 | App: the on-screen deck in the Control screen (model layout, looks, deck pages, brightness), drag playbacks/Go/page/GM onto keys (groups and palettes through the right-click menu), right-click menu, Learn (also by clicking the on-screen key); daemon `control.deck {page}` and per-page `control.binding`/`unbind` (CTL-67); run amendments: level on top, lock on fixed keys, levels on keys only shown, Busy warns again; owner run and `tests/hardware/streamdeck.md` on the owner's deck (gate 3). Needs VS7-06. | CTL-46, 47, 50, 57, 58, 67 | M | done (2026-10-25, #118; run `tests/hardware/runs/2026-10-25-VS7-07.md` passed with a second daemon as the other program; the Elgato-app line waived by the owner, no Elgato app is installed) |
| VS7-09 | App: Control screen polish for decks (VS7-07 run): more room for the Deck panel and the bindings table side by side; the owner decides whether choosing a new action on a key clears its label (CTL-50: a label replaces the action's name). | CTL-58 | S | done (2026-10-25, #119) |
| P1-20 | Spec Fan (IDEA-27, owner 2026-10-25: phase 1; Align stays phase 2) as PRG criteria: fan mode on the Fan key, wheels spread a change over the selection order with the curves of UI v0.1 (Line, Mirror, Wings, Arrow), fanned values as plain programmer values, the app shows FAN and the curve softkeys; build tasks after approval; owner approves. | PRG | M | done (2026-10-25, #104; PRG-56..62, UI-30, IPC-43 and CTL-59 approved, the seven questions as recommended; build tasks VS2-35..36) |
| VS2-35 | Fan in the core programmer: Fan mode and last curve as live state (off on a new selection, kept by Fix ±1/patterns/All), fan list per attribute over items, the four curve factors, fanned wheel turns (clamp, Hue wrap, factor-0 items touched), engine state `fan`/`fan_curve`; unit tests named after the criteria (washes 101–105, pars 201–208, Shehds cells) and scenario `tests/scenarios/PRG-59-*.json`. | PRG-56..62 | M | done (2026-10-25, #123) |
| VS2-36 | Fan over the wire and on the screen: `programmer.fan` in the daemon (class live), `fan`/`fan_curve` in snapshot and delta, the `fan` control actions with LED feedback; app: Fan button lit, the Fan softkey context (Line, Mirror, Wings, Arrow, Fan off), the `FAN <CURVE>` tag; owner run fanning Pan on the washes at home on Art-Net. Needs VS2-35. | IPC-43, UI-30, CTL-59 | M | done (2026-10-25, #124) |
| P1-21 | Spec the rebrand (IDEA-19) and the website with the manual (IDEA-20): `brand.md` (BRD) and `website.md` (WEB), build tasks VS8-01..07; owner approves. | BRD, WEB | M | done (2026-10-27, #145; BRD-01..25 and WEB-01..34 approved, owner answers in the specs; build tasks VS8-01..08) |
| P1-22 | Spec automatic emitter mixing and the colour-temperature view (IDEA-32, owner decisions 2026-10-28): ADR-010 amends ADR-005, LIB/ENG/PRG/IPC/UI criteria, build tasks VS2-44..46; owner approves. | LIB, ENG, PRG, IPC, UI | M | done (2026-10-28, #158; ADR-010 and the criteria approved, the four questions as proposed) |
| P1-23 | Spec gel numbers, LEE first (IDEA-02, owner 2026-10-28): data source and licence, the reference source, PRG-67..70, IPC-47, UI-32, PAL-33, build tasks VS2-48..50; owner approves. | PRG, IPC, UI, PAL | M | done (2026-10-28, #164; the criteria approved, the four questions as proposed: tungsten 3200 K, owner asks LEE, test rows only until LEE answers, `Lee n` and the gel legend) |
| P1-24 | Spec the handle actions on groups (owner, 2026-11-01: a group could not be deleted in the first church try with v0.2.5): Delete, Copy, Move and Set Legend as PRG-85..95, what happens to group masters, undo, IPC and the Groups window; build tasks GRP-01..03; owner approves. | PRG | S | done (2026-11-01, #195; merged = PRG-85..95 and the three owner questions approved) |
| P1-25 | Spec IDEA-35 batch A, show-proof (owner, 2026-11-01): keep the Mac awake, quit always asks, faders that do not jump, Lock, message history, restarting an adopted engine, default cue times, as OUT-38..41, UI-35..40, IPC-50..52, REL-24, 25, PBK-46; build tasks SPF-01..11; owner approves. | OUT, UI, IPC, REL, PBK | S | done (2026-11-01, #208; all five owner questions approved as proposed) |
| P1-26 | Spec IDEA-35 batch A2, defects in what exists: each point checked in the code or a run (`tests/manual/runs/2026-11-02-A2-checks.md`; A2.5 does not happen), as PAT-26..28, IPC-53, UI-41, REL-26..28; build tasks DEF-01..05; approved by owner 2026-11-02. | PAT, IPC, UI, REL | S | done (2026-11-02, #225) |
| P1-27 | Spec IDEA-35 batch H, functions and consequences: each point checked in the code (`tests/manual/runs/2026-11-03-H-checks.md`; all six still happen), as UI-42..48, IPC-54; build tasks FUN-01..06; five owner questions answered 2026-11-03, each as recommended. | UI, IPC | S | done (2026-11-03, #232) |
| P1-28 | Gap review after v0.4.0 with the app running, one operator's evening (REL-26): third review in `docs/research/everyday-gaps.md`, run `tests/manual/runs/2026-11-04-gap-review.md`, proposals for B to G, I and J, and for IDEA-36..40. | REL-26 | S | done (2026-11-04, #237) |
| P1-29 | Spec IDEA-35 batch B, changing what is recorded, with I1, I3 and what the owner approves from the third review, as CUE-56..62, PBK-47..49, PRG-97, GRM-21, IPC-55..57, UI-51..54; build tasks REC-01..12; approved by owner 2026-11-04, the five questions as recommended (`cuelists.md`). | PRG, CUE, PBK, GRM, IPC, UI | S | done (2026-11-04, #241) |
| P1-30 | Spec the patch before batch B (owner, 2026-11-04): LIB-40, UI-49, UI-50, build tasks NEW-01..03; approved by owner 2026-11-04. | LIB, UI | S | done (2026-11-04, #237) |
| P1-31 | Spec Blind and Edit (IDEA-35 B7), apart from batch B (owner, 2026-11-04): find Titan's Blind page first; numbered criteria and build tasks; owner approves. Specified as PRG-105..109, PAL-36, 37, IPC-67, UI-90..92, CTL-75, build tasks BLD-01..05; approved by the owner 2026-11-17, every recommendation accepted (`ui.md`). | PRG, PAL, IPC, UI, CTL | S | done (2026-11-17, #345) |
| P1-32 | Spec the Help patch (L6, F7; owner 2026-11-05): UI-55, REL-29, WEB-36, build tasks HLP-01..03; approved by the owner when this PR merges. | UI, REL, WEB | S | done (2026-11-05, #252) |
| P1-33 | Spec IDEA-35 batch C, seeing what the rig does (L1, J8, L2, L3, L5, C1..C3, K8), as GRM-22..23, ENG-25, IPC-58..60, UI-56..62; build tasks SEE-01..10; approved by owner 2026-11-05, the five questions as recommended (`ui.md`). | GRM, ENG, IPC, UI | S | done (2026-11-05, #254) |
| P1-34 | Spec the phone patch page (IDEA-42, owner 2026-11-06: phase 1, before Christmas): new `remote.md` with RMT criteria (LAN listener, login set in the console, the page, highlight while walking), build tasks; approved by the owner when this PR merges. | RMT, PAT, PRG, IPC | S | done (2026-11-06, #258) |
| P1-36 | Spec IDEA-35 batch D, working on many at once (D1..D4), as PBK-50..52, PAL-34, PRG-98, CUE-63, SHW-19, IPC-61, CTL-68, UI-64..67; checks in `tests/manual/runs/2026-11-07-D-checks.md`; build tasks MUL-01..05; approved by owner 2026-11-07, the five questions as recommended (`ui.md`); Unfold and the linked copy became IDEA-46, IDEA-47. | PBK, PAL, PRG, CUE, SHW, IPC, CTL, UI | S | done (2026-11-07, #269) |
| P1-35 | Spec parking (IDEA-43, owner 2026-11-06: phase 1; a parked fixture is skipped live and kept in groups, palettes and cues for Unpark): PAT/PRG criteria checked against Titan's Park, build tasks; approved by the owner when this PR merges. | PAT, PRG, GRM, IPC, UI | S | done (2026-11-06, #258) |
| P1-39 | Spec IDEA-35 batch E, patch and profiles (E1..E3, K10, M2, M3; K1 was done by P1-30), as PAT-37..47, LIB-41, LIB-42, IPC-62, UI-72..76; checks in `tests/manual/runs/2026-11-08-E-checks.md`; build tasks PTC-01..08; approved by owner 2026-11-08, the seven questions as recommended (`patch.md`); what stayed out became IDEA-49..54. | PAT, LIB, IPC, UI | S | done (2026-11-08, #283) |
| P1-40 | Spec IDEA-35 batch F, controls and small things (F1, F2, F4..F7, K9, K12, L7, L8, M5, M6; F3 and IDEA-39 hold already), as CTL-69..71, OUT-42, PRG-99..101, PAL-35, PBK-53, CUE-64, UI-77..80; checks in `tests/manual/runs/2026-11-10-F-checks.md`; build tasks CTR-01..09; approved by the owner 2026-11-10, every recommendation accepted (`ui.md`). | CTL, OUT, PRG, PAL, PBK, CUE, UI | S | done (2026-11-10, #290) |
| P1-41 | Spec IDEA-35 batch G, show files (M1, G1..G5; G4's second half holds already), as SHW-20..25; checks in `tests/manual/runs/2026-11-12-G-checks.md`; build tasks FIL-01..06; approved by the owner 2026-11-12, every recommendation accepted (`showfile.md`). | SHW, IPC, UI | S | done (2026-11-12, #296) |
| P1-42 | Spec IDEA-35 batch I, behaviour that differs from Titan (I2, I4, I5, I7, I8, I9, K4, K5, L4, M4; I1, I3, I6, K6 were batch B), as PRG-102, 103, CUE-65..69, PBK-54, FX-46..48, SHW-26; checks in `tests/manual/runs/2026-11-14-I-checks.md`; build tasks TTN-01..10; approved by the owner 2026-11-14, every recommendation accepted (`cuelists.md`). | PRG, CUE, PBK, FX, SHW | S | done (2026-11-14, #306) |
| P1-43 | Spec IDEA-35 batch J, input paths and what you can see (J1..J7, J9, K3 and the rest of K2; J8 was batch C), as PRG-104, IPC-63..66, CTL-72..74, UI-82..88, REL-30, with DEF-06 (UNDO-21) and TST-01 (OUT-43) beside it; checks in `tests/manual/runs/2026-11-15-J-checks.md`; build tasks INP-01..09; approved by the owner 2026-11-15, every recommendation accepted (`ui.md`). | PRG, IPC, CTL, UI, REL, UNDO, OUT | S | done (2026-11-15, #315) |
| P1-37 | Spec *Merge from another show* (M1, fifth gap review; owner 2026-11-08): take playbacks, cues, groups or palettes from a show file into the open show, as SHW-27..31 and UI-89 (Titan: *Import Show*); build tasks MRG-01..03; approved by the owner 2026-11-17, every recommendation accepted (`showfile.md`). | SHW, UI | S | done (2026-11-17, #341) |
| P1-38 | Measure the engine's load in a release build on a rig of about 260 fixtures (M7, fifth gap review; owner 2026-11-08): the debug build took 78 % of a core against 10 % with 38 fixtures; write the result in a run file, and a budget like UI-70 only if it is too high. Release: about 13 % of a core with shapes, output and a client on 266 fixtures, so no budget (`tests/manual/runs/2026-11-16-P1-38.md`). | ENG | S | done (2026-11-16, #330) |
| P1-44 | Spec IDEA-45 and IDEA-56 (phase 1, owner 2026-12-01): a tracked value names the cue that stored it, and a screen visit keeps each workspace window's view state, as ENG-26, IPC-68, UI-93, UI-94; build tasks SMV-01..02; approved by the owner 2026-12-01, every recommendation accepted (`ui.md`). | ENG, IPC, UI | S | done (2026-12-01, #352) |
| P1-45 | Spec IDEA-50..54 (phase 1 later, owner decision 7 of P1-39; picked 2026-12-01): Freeze, Curves, Flip, Lamp macros and RDM patching, as PAT-48..51, PRG-110, LIB-43, OUT-44, 45, SHW-32, IPC-69, UI-95..97; build tasks XTR-01..07; approved by the owner 2026-12-01, every recommendation accepted (`patch.md`). | PAT, PRG, LIB, OUT, SHW, IPC, UI | S | done (2026-12-01, #355) |
| P1-46 | Spec IDEA-46 (phase 1 later, owner decision 3 of P1-36; picked 2026-12-03): Unfold a cue list or chase onto the faders, as CUE-70..74, IPC-70, CTL-76, UI-98; build tasks UNF-01..02; approved by the owner 2026-12-03, every recommendation accepted (`cuelists.md`). | CUE, IPC, CTL, UI | S | done (2026-12-03, #361) |
| P1-47 | Spec IDEA-24, IDEA-37, IDEA-48 (phase 1, owner 2026-12-04): a notice in the text colour, taking over when the other engine goes, a BCF2000 behind a MIDI interface, as SHW-13's note, UI-99, REL-31, CTL-77, CTL-78; build tasks MSG-01, TKO-01, MCU-01; approved by the owner 2026-12-04, every recommendation accepted. | SHW, UI, REL, CTL | S | done (2026-12-04, #367) |
| TST-01 | Daemon tests never send DMX: every test that starts the daemon passes `--no-artnet --no-sacn --no-serial` (`client_loss`, `lock`, `message_history`, `remote`, `surface` start Demo with Art-Net on, `message_history` with serial on, `late_tick` with sACN on), checked by `out_43_…` over `tests/*.rs`; tests that need real frames start twice, the second time on loopback only (owner, 2026-11-15) (found in the FIL-01..03 run; criterion in P1-43). | OUT-43 | S | done (2026-11-15, #326) |
| DEF-06 | Core: an Undo or Redo that takes away a running list's current cue (a Renumber or a block Move undone) leaves the list on its cue or the nearest one below, so Go goes on; `undo_21_…` (found in the TTN-04, 06, 10 run: Go did nothing, without a message; criterion in P1-43). | UNDO-21 | S | done (2026-11-15, #325; run `tests/manual/runs/2026-11-15-DEF-06.md`) |
| DEF-07 | App: when another engine takes the port during a restart or a takeover (REL-31's race), the first snapshot from that engine does not say "Engine restarted: <show> is back"; only this app's own engine's does (found in the TKO-01 run: "Demo is back" for 2 s before "Another engine is running on port 7319"; the app cannot yet tell which engine answers). | REL-26 | S | done (2026-12-05, #372) |
| P1-06 | (re-scoped 2026-10-23: schema, snapshot/delta and reconnect grew per slice as IPC-01..34) Finish `ipc.md`: one versioning criterion (when `v` goes up, what the app and the daemon do when the other speaks another version) and bring the out-of-scope list up to date (pages, palettes, VS2-05 are in); owner approves. | IPC | S | done (2026-10-25, #100; IPC-41 approved as proposed; build task VS1-09) |

### Tracking: the state stays true (spec `tracking.md`)
Builds: TRB-01 + TRB-02 (one question from the owner, how to see where the project stands). TRB-04 alone (a checker fix).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| TRB-01 | `STATE.md` is one screen; CI fails when it drifts from `BACKLOG.md`; every session start prints it from `main`; `scripts/test_tracking.py`. | TRK-01..04, TRK-09 | S | done (2026-11-05, #248) |
| TRB-02 | `scripts/dashboard.py`: a local page that follows `origin/main` by itself, with search and filters; run in the browser. | TRK-05..08 | S | done (2026-11-05, #248) |
| TRB-03 | `scripts/dashboard.py` moves its default port off 7320, the remote's port (RMT-01), and the LaunchAgent follows; owner picks the port. | TRK-05 | S | todo |
| TRB-04 | `check-tracking.py` sees a BACKLOG id inside a file name, so `STATE.md` naming a run file such as `tests/manual/runs/<date>-P1-38.md` of a done task fails CI (found in the review of #330); `trk_02_done_task_in_path_fails`. | TRK-02 | S | done (2026-11-16, #331) |

### Auto-review: the harness merges what is safe (spec `autoreview.md`, IDEA-57; approved by the owner 2026-11-13)
Builds: ARB-01 + ARB-02 (one behaviour, review then gate: the gate reads the review's findings); ARB-03 alone (it changes
gate 2, may have to be reverted alone, and waits for five PRs in shadow);
ARB-04 alone (found on #298 after its merge); ARB-05 alone (gate and review workflow only, in shadow, before ARB-03).
ARB-06 alone (the gate's rules after eight red PRs; gate and review workflow only, in shadow, before ARB-03).
ARB-07 alone (found on #317 after its merge; gate, prompt and review workflow only, in shadow, before ARB-03).
ARB-08 alone (test-only; a flaky required check stops a green PR from merging itself).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| ARB-01 | `.github/workflows/review.yml`: Claude reviews every PR of this repo on GitHub with inline comments and writes `findings.json`, keeps the earlier review after a push of `low` files only; tried on its own PR. Needs the owner's `CLAUDE_CODE_OAUTH_TOKEN` secret and the Claude GitHub App on the repo. | ARV-01..04 | M | done (2026-11-13, #298) |
| ARB-02 | `scripts/risk-gate.py` with `scripts/test_risk_gate.py` (every rule its id) and the `risk-gate` check: lane, labels, one comment on the PR, `## Tracking` names the lane; shadow only. Needs ARB-01. | ARV-05..09, ARV-17 | S | done (2026-11-13, #298) |
| ARB-03 | Green merges by itself behind `AUTOMERGE`, amber's fix rounds, *Fixes from reviews* rows of every lane, the fix block in `CLAUDE.md` (no patch tag: ARV-15 withdrawn 2026-11-14); repo settings (auto-merge, a ruleset with the three required checks); DECISIONS amends gate 2; run file of the first five PRs in shadow, then the owner turns it on. Needs ARB-02, ARB-05 and five PRs. | ARV-10..16 | S | done (2026-11-16, #333) |
| ARB-04 | A review that launched fewer agents than the code-review plugin's steps name (three to prepare, four to review) reads as *not reviewed*, so an empty list from a review that skipped its reviewers is never a clean review. | ARV-03 | S | done (2026-11-13, #299) |
| ARB-05 | The risk gate names every finding of the last review that the PR's own changes to `BACKLOG.md` and `STATE.md` do not record by `file:line`, and a green PR with one is amber; a push that changes a file a finding names, other than `BACKLOG.md` and `STATE.md`, is reviewed again, whatever its impact. | ARV-04, ARV-18 | S | done (2026-11-14, #302) |
| ARB-06 | The gate after eight red PRs: `specs/` is high only when a criterion line changes, `DECISIONS.md` and `INTERFACE.md` medium, `tests/` low except `tests/hardware/`; 600 lines counts code only; a sub-release only in the title; the review follows `.github/review-prompt.md` (the plugin's steps without its automated/trivial stop) and keeps its execution file. Owner, 2026-11-15. | ARV-01, ARV-03, ARV-05, ARV-07 | S | done (2026-11-15, #309) |
| ARB-07 | A review whose agents had not all reported when it returned (they ran in the background), or with a finding outside the diff (`N/A:0` on #317), reads as *not reviewed* and red with "re-run the review", never as a finding to record or a clean review; the prompt launches its agents in the foreground. Owner, 2026-11-15. | ARV-03, ARV-04, ARV-19 | S | done (2026-11-15, #318) |
| ARB-08 | The daemon tests that run many daemons at once (`new_show`, `blind`, `merge`) pick IPC ports from a block below the ephemeral range, as `lock.rs` does, so the required `engine (Rust)` check no longer fails now and then with `HandshakeError … ConnectionReset` (#367, main at 561d88d): a probe socket from `TcpListener::bind("127.0.0.1:0")` was inherited, still listening, by a daemon another test thread was spawning, and the connect landed in it; every such file takes a block of 50 ports per process. | ARV-10 | S | done (2026-12-04, #369) |

### Fixes from reviews (ARV-13, ARV-14)
Builds: FIX-01 alone (the first; review workflow and gate only, in shadow). FIX-03..07 are fix blocks the harness may
build without asking (ARV-14): FIX-08 alone first (review workflow, before auto-merge goes on, done); FIX-04 alone (core, done); FIX-03 alone (CAD docs, done); FIX-06 + FIX-07 (one checklist, the owner's run; done). FIX-19 alone (core, a fix block; done). FIX-20 + FIX-21 (core, the FX-layer merge, a fix block; done). FIX-22 alone (core, a fix block; done). FIX-23 + FIX-24 (core and daemon, the pixel effects, a fix block; done). FIX-33 + FIX-42 (the Plan's title row and AST-07's
timing test, a fix block; FIX-33 taken out of ZDB-03). FIX-43 + FIX-44 (the engine check's flaky merge and MCP
tests, a fix block; done).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
|---|---|---|---|---|
| FIX-01 | A review with a finding outside the diff writes no `findings.json`, so it uses no fix round: on #318 a placeholder such as `N/A:0` still wrote one and counted as round 1, and the re-run's round 2 left one round too few (`.github/workflows/review.yml:55`, review of #318). | ARV-19, ARV-11 | S | done (2026-11-15, #319) |
| FIX-02 | Root `STATE.md` named the finished P1-38 in a sentence and a run-file path; the handoff names no done task (`STATE.md:16`, review of #330). Fixed in #330. | TRK-02 | S | done (2026-11-16, #330) |
| FIX-03 | The flap's parts list still asks the frame maker for a 1 mm hinge mortise; the hinge leaf is 0.7 mm, so the pocket comes out 0.3 mm too deep (`subprojects/hardware/cad/klep/README.md:62`, review of #323). The model and STEP already cut 0.7 mm; only the README row was stale. | HWB-10 | S | done (2026-11-16, #339) |
| FIX-04 | An Undo that takes away a running list's cue changes the stage at the next tick, not at the next Go: `ListRun::restored` moves the list onto the cue below and `snap()` puts its state on stage (Q1 100 %, Q2 50 %, Copy Q1 to Q3, Goto Q3, undo: DMX 21 goes from 255 to 128 with no Go) (`subprojects/engine/cmdmx-core/src/engine.rs:2584`, review of #325). | UNDO-21 | S | done (2026-11-16, #338) |
| FIX-05 | Root `STATE.md` named a version (`The 1.0 release`); the handoff names none (`STATE.md:15`, review of #327). Fixed in #333. | TRK-01 | S | done (2026-11-16, #333) |
| FIX-06 | VS8-01 is done and its migration box ticked, but the migration was never run: on the owner's Mac both folders existed, nothing moved (`tests/hardware/release.md:15`, `BACKLOG.md:392`, review of #329; the owner merged it as it is). Not a code defect: the shipped 0.10.0 daemon moves an old layout under a temp `HOME`; the box was ticked on the both-exist branch. Unticked, its run moved to the church Mac, VS8-01 back to gate 3. | BRD-07, BRD-08 | S | done (2026-11-17, #340) |
| FIX-07 | The ticked About line of the release checklist asks for the window title CMDMX; the note records only the bundle name, version and copyright (`tests/hardware/release.md:14`, review of #329), plausible. The title is `CMDMX` (`Window("CMDMX")`; the installed 0.10.0's window list), now in the note. | BRD-02 | S | done (2026-11-17, #340) |
| FIX-08 | The ARV-10 merge step hands `secrets.AUTOMERGE_TOKEN` to a `pull_request` run, which runs the PR's own `review.yml` and `risk-gate.py`: a PR that changes the gate or the workflow decides its own lane, or uses the owner's token directly, whatever `AUTOMERGE` says; the lane and the merge must come from `main`'s code (`.github/workflows/review.yml:255`, review of #333). Fixed: `automerge.yml` merges from `main` on `workflow_run`, the token in an environment only `main` may use. | ARV-05, ARV-06, ARV-10 | S | done (2026-11-16, #335) |
| FIX-09 | FIX-08 named only ARV-10, but the gate grading its own PR green breaks ARV-05 and ARV-06 too (`BACKLOG.md:498`, review of #334), plausible. Fixed in #335. | ARV-13 | S | done (2026-11-16, #335) |
| FIX-10 | IDEA-58 named the phone remote as TRB's; TRB is the tracking and dashboard build, the phone page is IDEA-42 (`IDEAS.md:1078`, review of #362). Fixed in #362. | — | S | done (2026-12-03, #362) |
| FIX-11 | The risk gate counted every run of a check on the head SHA, so a check that failed and then passed kept the PR red (`.github/workflows/review.yml:209`, #365: `required check failed: tracking (BACKLOG, IDEAS)` after tracking passed). Fixed: only the latest run per check counts. | ARV-07 | S | done (2026-12-04, #366) |
| FIX-12 | PLN-13's arrow-key nudge collides with UI-86 (⌥-arrows are Fix ±1, All, Highlight) and UI-27 (↑ ↓ are the command history); the nudge and `patch.nudge` are dropped (`specs/modules/plan.md:88`, review of #374). Fixed in #375. | PLN-03, PLN-13 | S | done (2026-12-06, #375) |
| FIX-13 | PLN-13 snapped every dragged fixture to the grid, so dragging a circle or a close row lost its shape; now only the held symbol snaps (`specs/modules/plan.md:87`, review of #374). Fixed in #375. | PLN-13 | S | done (2026-12-06, #375) |
| FIX-14 | PLN-03 refused an out-of-range value with an `error`; an engine refusal is a `warning` (`specs/modules/plan.md:45`, review of #374). Fixed in #375. | PLN-03, IPC-06 | S | done (2026-12-06, #375) |
| FIX-15 | PLN-04's `circle` named no centre (mean or box middle) and no z, and had no example (`specs/modules/plan.md:53`, review of #374). Fixed in #375. | PLN-04 | S | done (2026-12-06, #375) |
| FIX-16 | A computed place outside −500 … 500 m had no rule (`specs/modules/plan.md:54`, review of #374); it now refuses the whole command. Fixed in #375. | PLN-03, PLN-04 | S | done (2026-12-06, #375) |
| FIX-17 | Typing `inf`, `nan` or `1e20` in the Line, Grid or Circle sheet crashes the app: `Int(c)` traps and a NaN or ∞ reaches `JSONSerialization` in `sendJSON`, whose exception `try?` does not catch; stored in `@AppStorage`, it crashes again on the next OK (`subprojects/app/Sources/CMDMX/SideColumn.swift:1036`, review of #378). Fixed: `PlanSnap.number` takes only finite values under 10⁶, and `sendJSON` drops a command that is not valid JSON. | PLN-15 | S | done (2026-12-06, #379) |
| FIX-18 | Typing `inf` in the Grid menu's *Other…* box crashes the app the same way (`subprojects/app/Sources/CMDMX/PlanView.swift:90`, review of #378). Fixed with FIX-17. | PLN-16 | S | done (2026-12-06, #379) |
| FIX-19 | Back on a `StopOnFinal` or `Release` chase standing on its last step fell through to CUE-32's back cue: a Forward chase stepped back but stayed Forward, and a Backward chase at its end stepped up where Back was refused before; the CUE-80 guard (`run.next.is_some()`) belongs to Go only (`subprojects/engine/cmdmx-core/src/engine.rs:3982`, review of #390). Fixed: `(!forward || run.next.is_some())`, tests `cue_66_…` in `chase_once.rs`. | CUE-66, TTN-03 | S | done (2026-12-07, #392) |
| FIX-20 | A playback whose only dimmer shape is an absolute `Add` run on an `Htp` attribute outputs nothing: `is_shape` takes every absolute Htp run out of the walk, the shapes pass only takes a `Replace` run as its bottom and skips `Add` runs (RampUp recorded with `Stack::Add` reads DMX 0 at t 0.5 and 0.75, with `Replace` 128 and 191); the topmost acting shape run should be the bottom whatever its stack (`subprojects/engine/cmdmx-core/src/engine.rs:12454`, review of #396). Fixed: in the shapes pass every shape run counts as `Replace`, test `fx_63_an_absolute_add_shape_takes_the_place_of_the_level`. | FX-63, FX-65 | S | done (2026-12-08, #398) |
| FIX-21 | On a non-tracking timed Go where the top playback's old cue holds a `Replace` effect and the new cue only `Add` runs, the leaving `Replace` ends the walk and hides the lower playback's effect during the fade, which then snaps in at full size (tilt jumps 54 DMX steps in one tick); main already jumps when the new cue holds no effect (`subprojects/engine/cmdmx-core/src/engine.rs:12356`, review of #396). plausible; confirmed against the code. Fixed: only the coming cue's `Replace` ends the walk, a leaving one alone fades out from the value below to its value on the stack's base; test `fx_65_a_leaving_replace_crossfades_into_the_layer_below`. | FX-26, FX-65 | S | done (2026-12-08, #398) |
| FIX-22 | An effect palette or cue recorded while a `Steps` entry is still recording keeps it with its 0–1 steps (`recorded_effects`, `record_palette_with`; `check_steps` allows that while recording), and `effect.apply {palette}` then makes a running `Steps` entry with fewer than two steps, a state Finish refuses; a cue recorded from it is left out at the next load ("invalid steps 1 (expected 2 to 32)") (`subprojects/engine/cmdmx-core/src/engine.rs:8299`, review of #401). blocker. Fixed: `recorded_effects` leaves out entries still recording; `effect.apply {palette}` skips a step entry that fails `check_steps` as a running one; tests `fx_73_an_entry_still_recording_…` (`step_recording.rs`), `fx_73_a_palette_entry_still_recording_…` (`step_effects.rs`). | FX-69, FX-72, FX-73 | S | done (2026-12-08, #403) |
| FIX-23 | A map with `Dimmer` output (or the dimmer half of `Both`) does nothing on cells without a Dimmer of their own: the virtual cell Dimmer branch never applies the map's value, though FX-85 names the cell's virtual Dimmer (PRG-46); three RGB cells set to white under a black-to-white `Linear` Dimmer map stay at 255 (`subprojects/engine/cmdmx-core/src/engine.rs:13036`, review of #409). Fixed: the virtual cell Dimmer takes the effect, still no masters; test `fx_85_a_dimmer_map_drives_a_cells_virtual_dimmer`. | FX-85 | S | done (2026-12-09, #411) |
| FIX-24 | `image.import` checks the 4 MB cap with `metadata().len()` and then reads the whole file with `std::fs::read` inside `apply()` on the tick loop: a non-regular file passes (`/dev/zero` reports 0 and reads without bound, a FIFO blocks) and a file that grows after the check gets past the cap, so the tick and output can stop; refuse anything not `is_file()` and read through `take(MAX_BYTES + 1)`, or read and decode off the tick as show open does (`subprojects/engine/cmdmx-daemon/src/images.rs:21`, review of #409). Fixed: only a regular file is read, through `take(MAX_BYTES + 1)`; test `fx_86_image_import_refuses_a_file_that_is_not_regular`. | FX-86 | S | done (2026-12-09, #411) |
| FIX-25 | The *Owner to decide* line for #412's findings gave the *Pitch* field as a bare `PatchView.swift:783` and image *Remove* with no `file:line`, so neither met ARV-13 nor matched the gate's record (`STATE.md:52`, review of #413). Fixed in #413: both with their full repo path and criterion. | ARV-13, ARV-18 | S | done (2026-12-09, #413) |
| FIX-26 | A tool call in `cmdmx-mcp`'s first second answers "CMDMX is not running: open the app first" while the daemon runs: `tool()` checks `connected()` before the link thread's first connect has finished, so the call should wait for that first attempt (up to its 1 s timeout) before saying the app is not running (`subprojects/engine/cmdmx-mcp/src/main.rs:331`, found programming *Kerk* over MCP, 2026-12-09). | AST-01 | S | done (2026-12-09, #421) |
| FIX-27 | In a narrow Fixtures window (seen in the Shapes workspace) the title row's switch truncates to "Fixt…", "Gro…": the `Find` field keeps a fixed 110 pt, so the switch gives way; the switch labels stay whole and Find shrinks first (`subprojects/app/Sources/CMDMX/Windows.swift:230`, `:408`; owner, 2026-12-09). | UI-88 | S | done (2026-12-10, #422) |
| FIX-28 | A deck key bound to `group <id>` shows "Group 1", not the group's legend ("Podium alle"); a `palette <id>` key does show its legend (CTL-50: "a group or palette its name"). `deck_subject` only looks up a name for `Action::Palette` (`subprojects/engine/cmdmx-daemon/src/control.rs:1924`; owner, 2026-12-09). | CTL-50 | S | done (2026-12-09, #421) |
| FIX-29 | A deck label with a character the deck font lacks (Atkinson Hyperlegible has no ◀ ▶ ← →) shows a crossed box on the Stream Deck, while the on-screen deck draws it with the system font, so the two disagree; the hardware image should fall back or the app should show what the deck shows (`subprojects/engine/cmdmx-control/src/deck_image.rs:157`; owner, 2026-12-09). | CTL-50 | S | done (2026-12-09, #421) |
| FIX-30 | A cue's `Ln Opacity 0` does not hide the layer: in the ZNB-03 hand check a white Solid recorded at `L2 Opacity 0` in both cues still drew at 100 %; the HTP merge seems to drop a 0 as nobody proposing, which `zone_values` makes 100 % (`subprojects/engine/cmdmx-core/src/engine/zones.rs:844`; hand check of ZNB-03, `tests/manual/runs/2026-12-10-ZNB-03.md` Stap 11), plausible. | ZON-08 | S | done (2026-12-10, #429) |
| FIX-31 | The Composer's browser cannot remove an image or a video (owner, 2026-12-10: "ik kan images niet uit de library verwijderen"): its Images and Videos sections (`subprojects/app/Sources/CMDMX/Composer.swift:783`, `:799`) have no Remove, `media.remove` is not wired in the app at all, and only the Effect editor's image picker (`ShapesWindows.swift:538`) sends `image.remove`; Images also has no Import… there. Owner report, logged not fixed. Fixed: the browser's Stills, Videos and Sources and the Effect editor's picker list the library, each with Import…, Remove (dimmed with the reason while used) and Show in Media; hand check `tests/manual/runs/2026-12-10-MLB-02.md` Stap 9. | ZON-18, FX-86, ZON-12 | S | done (2026-12-10, #437) |
| FIX-32 | *Ambilight* made while no NDI source sends gives a zone that does nothing and says nothing (owner, 2026-12-10: "hoe werkt de ambilight layer? Doet nu niks?"; NDI Tools is installed, `cmdmx-media --ndi-find` finds no source because no sender runs): ZON-19 takes "the first NDI source found", so with none the layer has no source; the owner added: "kan ik dan ook geen laag aanmaken daarvoor? Ik kreeg geen melding". Expected: an NDI layer can be made while nothing sends (on a source chosen by name or the next one that appears), the Composer says "No NDI source is sending" on the layer card and in the zone's status, and the layer follows the source once it sends (MED-03 keeps sources by name). Owner report, logged not fixed; plausible. Fixed: *Ambilight* with none sending asks for a source by name and makes the layer on it; the card and the zone say "No NDI source is sending" and the layer follows the source once it sends; Stap 10–11 of the same run. | ZON-19, ZON-14 | S | done (2026-12-10, #437) |
| FIX-33 | The Fixtures window's title row is too cramped with the Plan on (owner, 2026-12-10, screenshot: "Dit is echt te cramped"): the title shrinks to "…" and the buttons Fixtures, Groups, Plan, Composer, Edit, Fit, Expand, Pop out run off the end ("P…"), at a normal window width (`subprojects/app/Sources/CMDMX/PlanView.swift:95`..`:105`); ZON-26's Top · Front · Side switch would add to the same row, so ZDB-03 lays the row out again (the Plan's own actions in a second row or one menu, the window's title kept). Owner report, logged not fixed. Fixed: the title never gives way; the row keeps the switch, Edit and Fit, and a ⋯ menu holds Draw Zone, Zone from Selection and Grid (in Edit), Composer, Expand and Pop Out; a blue Zone shows while a zone is drawn. Checked in the running app on a copy of *Kerk* at 1280 and 1470 pt. | UI-88, PLN-10, PLN-28, ZON-26 | S | done (2026-12-11, #451) |
| FIX-34 | The Composer's zone Intensity slider bounces while it is dragged or let go (owner, 2026-12-10: "de intensity fader in de composer stuitert ook"). `ParamSlider` (`subprojects/app/Sources/CMDMX/Composer.swift:198`) shows its own value while dragging, sends at most every 50 ms and on release drops back to the engine's `live.values.intensity` (`:458`), which may still be an older echo, or, since Intensity goes into the programmer (ZON-08), a value that fades or merges; either makes the knob jump back and forth. Check which, then the slider holds its own value until the engine echoes the sent one. Owner report, logged not fixed; plausible. Cause: on release the slider fell back to the live echo, throttled at 100 ms, still the older value, so the knob jumped back, then forward. Fixed: it holds the sent value until the engine echoes it (at most 1 s); Stap 12 of the same run. | ZON-18, ZON-08 | S | done (2026-12-10, #437) |
| FIX-35 | The Shehds movers 901–904 (MH5–8, placed at y 2.2, 3 cells each) take no part in a Radial zone over the rig while the pars do (owner, 2026-12-10: "waarom doen de mh's niks als ik een radial selecteer?"). Seen over MCP: their output shows white from the programmer, as every lit fixture does, so `show_state {section: output}` does not show a zone's result, and the assistant cannot read zones (`zones` is no section); the cause is not found yet: their cells may sit in one band 10 cm apart, the cell colour may not reach the profile's cell channels, or the programmer's Dimmer-only values may block the zone (ZON-10 lets only the same attribute win). MH1–4 (Phantom 25 spots, 201–204) are unplaced and have a colour wheel, so no zone reaches them by design. Owner report. Cause, none of the three: under `Dimmer` or `Both` (automatic over the rig, the one-channel pars are members) the zone set the cells' virtual Dimmers but left the mover's own Dimmer (ch 7) at 0; *Kerk*'s pars have no Dimmer channel, so they lit. The cells' 10 cm pitch is by design, the colour reached the cell channels, a programmer Colour on the fixture wins by ZON-10, and `output` does show the zone. Fixed: the fixture's Dimmer opens by its strongest cell; test `zon_10_a_zone_dimmer_opens_the_dimmer_its_cells_hang_on`. | ZON-02, ZON-10, PLN-27, AST | S | done (2026-12-10, #433) |
| FIX-36 | Found in MLB-02's hand check (`tests/manual/runs/2026-12-10-MLB-02.md`): a video's library entry has no `bytes` (the Media list shows "320 × 180" in Size for *Klok test*, `subprojects/app/Sources/CMDMX/MediaWindow.swift:246`); and `missing` is only checked for media a zone streams (`subprojects/engine/cmdmx-daemon/src/media.rs:250`), so with the media folder renamed the library still said nothing was missing. Plausible. | MED-01, ZON-12 | S | done (2026-12-11, #442) |
| FIX-37 | Found while taking the README screenshots (2026-12-11): in a 1470 pt window the Effect editor's *Source* chips for a map break inside the word ("Linea r", "Radia l"), as the six chips do not fit the editor's width (`subprojects/app/Sources/CMDMX/ShapesWindows.swift:483`); the chips should wrap whole or shrink. | FX-90 | S | done (2026-12-11, #442) |
| FIX-38 | The required `engine (Rust)` check failed once on #440 (a docs-only PR) with `ast_05_…` "daemon never listened on 34806" (`subprojects/engine/cmdmx-daemon/tests/assistant.rs:101`): the port comes from ARB-08's block, but `connect` gives a daemon started under CI load only 10 s. Plausible: wait longer or read the daemon's `ipc: listening` line before connecting. | AST-05 | S | done (2026-12-11, #442) |
| FIX-39 | Review of #443: VZB-01 is done while VIS-01's Bevy pin (one exact version, no audio) is not built and no later task named it (`BACKLOG.md:735`); the deferral sat only in VZB-01's status cell. Fixed in the tracking: VZB-03 carries VIS-01 for the pin. | VIS-01 | S | done (2026-12-11, #443) |
| FIX-40 | Review of #447: ⇧-drag pans the wrong way vertically: the cursor delta is y-down, and the `-delta.y` flip moves the scene against the pointer (`subprojects/visualiser/cmdmx-viz/src/camera.rs:122`); the hand run saw ⇧-drag work, so check the direction first. Plausible. A defect: the trackpad's pixel delta is y-down too and passed unflipped; the pan maths is now `pan_target`, test `vis_12_shift_drag_moves_the_scene_with_the_pointer`. | VIS-12 | S | done (2026-12-11, #449) |
| FIX-41 | Review of #447: an unplaced fixture's number label goes stale after a renumber that keeps the order: `same_structure` does not compare `number`, so the rig is not rebuilt (`subprojects/visualiser/cmdmx-viz/src/rig.rs:119`). Plausible. Fixed: `same_structure` compares `number`; test `vis_06_a_renumber_rebuilds_the_unplaced_label`. | VIS-06, VIS-10 | S | done (2026-12-11, #449) |
| FIX-42 | The required `engine (Rust)` check failed twice on AST-07's timing test, on #427 (worst tick 253 ms against the 250 ms limit) and on #446's first run (`subprojects/engine/cmdmx-daemon/tests/assistant.rs:485`, `ast_07_a_flood_of_1000_commands_in_one_second_leaves_every_tick_on_time`): under CI load the bound is too tight or a tick really runs late. Plausible. In the test: its probe was `show.report`, which renders the report in the tick and writes the file off the tick, so the answer timed the disk under CI load, not the tick; it now asks `update.targets`, answered by the tick itself; the 250 ms limit stays. | AST-07 | S | done (2026-12-11, #451) |
| FIX-43 | The required `engine (Rust)` check failed on #450 (a spec-only PR) in `shw_31_merge_answers_the_plan_tells_every_client_and_is_one_undo_step` (`subprojects/engine/cmdmx-daemon/tests/merge.rs:268`): the other client's 500 ms drain after the dry run caught the *Saved a copy as Kerk 9 nov* notice of the earlier `show.save_copy` step, which reached it late under CI load; the test should drain that client after the save before the dry run. Plausible; the run passed on the PR's four earlier pushes. A defect in the test: the saver writes the file before the tick tells every client, so `start` saw the copy on disk while its notice was still on its way; `start` now waits for the notice itself. | SHW-31 | S | done (2026-12-11, #453) |
| FIX-44 | The required `engine (Rust)` check failed on #452 (a visualiser PR, no engine change) in `ast_01_it_keeps_trying_and_connects_without_an_origin_as_an_assistant` (`subprojects/engine/cmdmx-mcp/tests/mcp.rs:168`): `test_daemon` binds the port a free-port probe found earlier, and another test took it first (`AddrInUse`); the test should bind port 0 and hand the bound port on. Plausible; a re-run of the job is the workaround. A defect in the test: `free_port`'s block 40000–47500 lay in Linux's ephemeral range, so an MCP server's client port could take it; `test_daemon` now binds port 0 and hands the port on, and the one test whose daemon starts later probes 10000–20000, below every ephemeral range. | AST-01 | S | done (2026-12-11, #453) |
| FIX-45 | Run of VZB-08: a beam that lands at a slant draws its cone's base disc square to the beam, so half of it reaches below the deck or the floor (seen from under the floor; cosmetic) (`subprojects/visualiser/cmdmx-viz/src/rig.rs`, `aim_beams`). Plausible. | VIS-23 | S | done (2026-12-11, #462) |
| FIX-46 | Review of #455 (major, merged red without being recorded): `follow` in `subprojects/visualiser/cmdmx-viz/src/net.rs:63` dropped its sender, so with no listener (`--show` without `--artnet` or `--sacn`, a failed bind, a reader that ended) `recv_timeout` returned at once and the thread spun a core between its once-a-second show checks. Fixed: `follow` holds the sender, so the wait is always 100 ms; test `vis_22_a_source_with_nothing_to_listen_on_waits_without_spinning`. | VIS-22 | S | done (2026-12-11, #456) |
| FIX-47 | Review of #457 (major, merged red without being recorded): VIS-31 reopened the stage only on a snapshot, but renaming the open show sends only a `show` delta (SHW-22), so CMDMXVIZ would keep saving `<old>.mvr` after the daemon moved it to `<new>.mvr` (SHW-48) (`specs/modules/visualiser.md:313`). In the spec: VIS-31 follows a name-only `show` delta without reading again, a save still due goes under the new name. | VIS-31 | S | done (2026-12-11, #458) |
| FIX-48 | Review of #457: after a switch to a show whose stage file cannot be read, VIS-27 kept the stage "as it was", so the next save would write the previous show's stage under the new show's name (`specs/modules/visualiser.md:289`). In the spec: an unreadable file gives no parts and the stage becomes V1's deck (VIS-27, VIS-31). | VIS-27, 31 | S | done (2026-12-11, #458) |
| FIX-49 | Review of #457: VIS-07 allows `--deck-height 0`, but VIS-26 refused a size under 0.01 m, so V1's deck as a part could not be saved and read back (`specs/modules/visualiser.md:282`). In the spec: a Deck's height may be 0. | VIS-26 | S | done (2026-12-11, #458) |
| FIX-50 | Review of #462 (blocker, merged red): the truss diagonals call `f32::clamp(x0 + s, x1 - s)` with `s = size/24`, which panics when `length < size/12`, a truss VIS-26 allows (length 0.02, size 0.29); it crashes the window in `spawn_stage` and kills the saver thread in `to_mvr`, so the stage is no longer saved (`subprojects/visualiser/cmdmx-scene/src/stage.rs:512`). Fixed: a truss shorter than two strut widths gets chords only, the clamp is a max/min pair, and the saver catches a panic in a save (`vis_26_a_truss_of_every_allowed_length_draws_and_saves`). | VIS-30, VIS-31 | S | done (2026-12-11, #464) |
| FIX-51 | Review of #462 (major): a Mesh's glTF is loaded from `stage://<file>`, keyed by file name only, so after a switch to a show whose Mesh has the same file name but other bytes the asset server likely keeps the old show's model (no watcher on the memory source) (`subprojects/visualiser/cmdmx-viz/src/rig.rs:246`). Confirmed in Bevy 0.20.1's `AssetServer::load` (a path already loaded is not read again); fixed: the model's path is keyed by a hash of its bytes (`vis_31_a_same_named_model_of_another_show_loads_anew`). | VIS-30 | S | done (2026-12-11, #464) |
| FIX-52 | Owner, on #464: the `app (Swift, macOS)` job runs on every PR, also one that leaves `subprojects/app/` alone (#464 changes only the visualiser), and waits 10 minutes and more for a `macos-15` runner, so a PR's checks hang on it. Fix: skip its steps when nothing under `subprojects/app/` or the workflow changed, as `visualiser.yml` does (VIS-02), the job still passing so a required check stays green (`.github/workflows/ci.yml:62`). | REL-09 | S | done (2026-12-11, #465) |
| FIX-53 | Run of VZE-04 (#467): CMDMXVIZ's application menu reads *About cmdmx-viz*, *Hide cmdmx-viz* and *Quit cmdmx-viz* (winit names them after the process), though the menu bar and the Dock say CMDMXVIZ (BRD-26, UI-100); fix: the items say CMDMXVIZ (`subprojects/visualiser/cmdmx-viz/src/main.rs:284`). For the CMDMXVIZ session. | BRD-26, UI-100 | S | todo |
| FIX-54 | Run of VZE-04 (#467), plausible: a stage change still waiting for its save (VIS-31: a few seconds after the change) is lost when CMDMXVIZ quits, by ⌘Q or with CMDMX (UI-101), because the saver thread only writes on its own timer (`subprojects/visualiser/cmdmx-viz/src/main.rs:241`); check, and if so write it on quit. For the CMDMXVIZ session. | VIS-31, UI-101 | S | todo |

## Phase 10 track — hardware (parallel to phase 1)
The open-hardware desk (IDEA-23) runs beside phase 1 (owner, 2026-10-25, DECISIONS): own sessions
and PRs, no changes under `subprojects/engine` or `subprojects/app`, never ahead of a phase-1 task.
Its contract with the software is the general control layer (CTL). Build tasks are `HWB-nn` (criteria
are `HW-nn`), in the prototype order of HW-60; each ships a checklist in `tests/hardware/` (gate 3).

Builds: HWB-10 alone (it needs the screen, not the PCBs, so it goes ahead of HWB-02..06; HW-60). HWB-11 alone (a test
print that settles the top plate for HWB-07 while the strips are on their way).

| Id | Task (one sentence, verifiable) | Spec | Size | Status |
| --- | --- | --- | --- | --- |
| HW-01 | Write `specs/modules/hardware.md` from the owner's answers to the eleven open questions of `docs/research/hardware-desk.md`: scope of the reference desk, layout, fader strips, MCU and its USB-MIDI mapping, show-proof rules, licence, prototype order; numbered `HW-nn` criteria, owner approves. | HW | M | done (2026-10-25, #127) |
| HWB-01 | USB-MIDI box: Rust firmware on a Pico 2 with two motorised Bourns PSM faders (touch sense, stall stop), four RGB keys and one optical encoder, enumerating as `CMDMX Desk` with the HW-20 wire map; learned on the Mac, it plays faders 1–2, `upper`/`lower` and wheel 1 with LED feedback; checklist `tests/hardware/hw-box.md`. | HW-14, 16, 17, 18, 20, 22, 30, 32, 33, 61, 62, 70 | M | gate3: `tests/hardware/hw-box.md` |
| HWB-02 | Playback strip: KiCad PCB (two motorised Bourns PSM faders, touch sense, four RGB keys, RP2350, RS485) and strip firmware; checklist passed on one assembled strip. Needs HWB-01, and IDEA-70's scribble strips written into `hardware.md` first (display footprint on the strip, owner 2026-12-11). | HW-10..18, 30, 31, 37 | L | todo |
| HWB-03 | Main controller: PCB and firmware (USB-MIDI `CMDMX Desk`, RS485 master, addressing, LED dim knob, status console); checklist with one playback strip connected. Needs HWB-02. | HW-12, 13, 19..23, 31, 32, 37, 63 | L | todo |
| HWB-04 | Preset strip: PCB (two plain faders, two RGB keys, RP2350, RS485) on the strip firmware; checklist. Needs HWB-03. | HW-10, 11, 14, 15, 18, 37 | M | todo |
| HWB-05 | DMX board: PCB with four isolated DMX ports and firmware presenting four ENTTEC-Pro-compatible serial ports; checklist with a DMX monitor and a fixture through OUT-31 nodes. | HW-40..44 | L | todo |
| HWB-06 | Programmer panel: PCB with keypad, programmer and group keys, macro keys and four optical wheels on RS485; checklist. Needs HWB-03. | HW-07, 08, 22, 37 | L | todo |
| HWB-07 | Enclosure: the chosen form engineered (DECISIONS 2026-11-15): printed body with walnut frame on an inner frame, laser-cut top plate on a printed under-panel, screen flap with strut and rack, rear panel connectors, power and UPS (CAD native + STEP/DXF); checklist on the built body. Needs HWB-02..06. | HW-01, 04, 34, 36, 50, 51, 53 | L | todo |
| HWB-08 | Flight case drawings (outer dimensions, foam plan, standard hardware). Needs HWB-07. | HW-52 | S | todo |
| HWB-09 | Build guide, BOM with dated prices, licence files (CERN-OHL-S v2, CC BY-SA 4.0). | HW-02, 03, 35, 55 | M | todo |
| HWB-10 | Screen flap: printed flap shell, glass clamp and back cover for the HW-54 module, hinge, fold-out strut and sawtooth rack on a printed test base, cable path with strain relief (CAD native + STEP + STL); checklist `tests/hardware/flap.md` on a printed flap with the real screen. | HW-53, 54, 56, 57, 58 | M | gate3: `tests/hardware/flap.md` |
| HWB-11 | Top plate test backing: two printed backings (open rib lattice, closed skin) for the 1.5 mm engraving-plate test strip, ribs every 16.5 mm by a 20 N deflection estimate, heat-set inserts, fader rails with hidden screws and MX pockets (CAD native + STEP + STL, `subprojects/hardware/cad/acryl-proef/onderframe/`); checklist `tests/hardware/top-plate.md` on the delivered strip. | HW-50, 53 | S | gate3: `tests/hardware/top-plate.md` |

## Phase 2 — the FX generator (IDEA-18, flagship)
The owner picked the effect generator as the first phase-2 feature (2026-10-29). Spec P2-01
(`effects.md`, ADR-011); build rows in order FXB-01 → FXB-02 → FXB-03 and FXB-04 (either order)
→ FXB-05 → FXB-06, one PR each, tests first.
Next (owner 2026-10-29): selection orders (IDEA-15, broadened), spec P2-02, build rows SEL-01 →
SEL-02 and SEL-03 (either order) → SEL-04 → SEL-05 and SEL-06 → SEL-07. The FX engine's next
steps are IDEA-33 (phases confirmed 2026-10-29).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-01 | Spec the FX generator (IDEA-18, owner 2026-10-29): ADR-011 (effect entries on a built-in shape library), `effects.md` FX-01..44, ENG-17 reworded, build rows FXB-01..06; owner approves. | FX, ENG, PAL, CUE, IPC, UI | M | done (2026-10-29, #168; ADR-011 and FX-01..44 approved, the four decisions as proposed) |
| FXB-01 | Core `cmdmx-core::effect`: the shape functions, member positions (spread, wings, groups, blocks, direction), the effect clock with speed sources and Tap sync, the look table; unit tests `fx_nn_…` and the allocation and benchmark tests. Needs P2-01. | FX-01..13, 30 | M | done (2026-10-29, #169) |
| FXB-02 | Core: programmer entries in the merge (ENG-14..19 tests land here), apply / set / select / stop / restart / tap, effect wheels, Clear fade, undo classes; scenario tests `FX-nn-*.json`. Needs FXB-01. | FX-14..20, 31, ENG-14..19 | L | done (2026-10-29, #170; effect palettes `{palette}` apply with FXB-03) |
| FXB-03 | Core and show: entries in cues and palettes (Record, Update, effect palettes, palette pointers), playback *m* scaling, cue-list continuation and crossfade, tracking, show schema 8 with migration. Needs FXB-02. | FX-21..29 | L | done (2026-10-29, #171; effect palettes, `effect.apply {palette}` and `Palette n` on the command line included) |
| FXB-04 | Daemon: `effect_catalogue` in the snapshot, `effects` and `wheels` in engine state and deltas, the `effect.*` commands with warnings, the CTL actions; IPC tests. Needs FXB-02. | FX-32..35 | M | done (2026-10-29, #172; effect wheels ride in `wheels` as fractions of their FX-06 range, plus `effect_wheels`) |
| FXB-05 | App: the Shapes workspace (Looks, Effect editor with the spread strip, Fixtures, Effects and effect palettes), F5 and the softkey, effect wheels on the encoders; the manual's *Shapes and effects* page. Needs FXB-03, FXB-04. | FX-36..43 | L | done (2026-10-29, #173; FX-33 amended: `colours`, `white_base`, `runnable_looks`, palette `effects`) |
| FXB-06 | Home run on Art-Net (`tests/manual/effects.md`, Claude listens): chase, circle on a palette, rainbow wave, BPM master with Tap, a timed Go between effects, an effect palette recalled on another selection. Needs FXB-05. Run fixes: attribute keys take the effect wheels back in Shapes, the FX tab brings them back, a `dark` warning (owner 2026-10-29). | FX-44; FX-17, 33, 40, 42 amended | S | done (2026-10-29, #174) |
| FXB-07 | App: a timed Clear from the keypad (`3` then Clear sends `programmer.clear {time: 3}`), UI-26 amended; the run's step 21 ticked again. From the FXB-06 run. | UI-26, PRG-29, FX-20 | S | done (2026-10-29, #175; UI-26 amended) |
| FXB-08 | Demo rig: the Demo Wash's Pan and Tilt default to 0.5, so a Circle or Eight after Clear runs around the centre (IPC-14). From the FXB-06 run. | IPC-14, FX-05 | S | done (2026-10-29, #176; IPC-14 amended) |
| FXB-09 | Core: a cue's `groups` count the attributes of its effects, so a cue with only a Circle lists `P`. From the FXB-06 run. | FX-21, CUE | S | done (2026-10-29, #177; FX-21 amended) |
| FXB-10 | App: Record ▸ BPM Master takes the next empty handle as its softkey says (or says the page is full and which page has room). From the FXB-06 run. | CUE-35, UI | S | done (2026-10-29, #178; UI-18 amended) |
| P2-02 | Spec selection orders (IDEA-15, broadened by the owner 2026-10-29) and record the FX engine's next steps (IDEA-33): research `docs/research/selection-orders.md`, `programmer.md` PRG-71..84 (PRG-05/06 amended), IPC-48, UI-33/34, FX-45 (FX-06/07/14/38 amended), PAL-14 and PBK-15 amended, build rows SEL-01..07; owner approves. | PRG, FX, PAL, PBK, IPC, UI | M | done (2026-10-29, #180; merged = the criteria and the four decisions approved) |
| SEL-01 | Core: the grid and positions (FX-07's function with `flip`, shared), order tools (Reverse, Shuffle with the counter, Sort, Revert, the select order), stages and Fix ±1 by position, the PRG-75 shortcuts, `pattern` as groups; unit tests `prg_71_…`..`prg_75_…`, `prg_84_…`. Needs P2-02. | PRG-71..75, 84, PRG-05/06 | M | done (2026-10-29, #181) |
| SEL-02 | Core: Fan, a new effect and palette overlap read the positions (PRG-76..78), `flip` on effect entries and member Reverse/Shuffle/Sort (FX-45, FX-06/07/14); unit and scenario tests. Needs SEL-01. | PRG-76..78, FX-45 | M | done (2026-10-29, #182) |
| SEL-03 | Core and show: a group stores and restores its grid, a cue stores `order` (Record, Update, Merge), cue overlap staggers by it, `cue.order`, show schema 9 with migration; tests. Needs SEL-01. | PRG-79..81, 83, PBK-15 | M | done (2026-10-30, #183) |
| SEL-04 | Daemon: `grid`, `stage`, `positions`, `position_count` and a cue's `order` in snapshot and deltas, the `programmer.order`/`programmer.grid`/`cue.order` commands and the `effect.set` params, the CTL `order`/`grid` actions; IPC tests. Needs SEL-02, SEL-03. | IPC-48, PRG-82 | S | done (2026-10-30, #184) |
| SEL-05 | App: the Order and Pattern softkey contexts, the GRID tag, position numbers on selected cells, Flip and Order in the Effect editor; the manual's *Selecting fixtures* and *Shapes and effects* pages. Needs SEL-04. | UI-33 | M | done (2026-10-30, #185) |
| SEL-06 | App: Fixture order for a cue in Playback Options ▸ Times, with Auto increment; the manual's cue timing section. Needs SEL-04. | UI-34, PRG-81 | M | done (2026-10-30, #186) |
| SEL-07 | Home run on Art-Net (`tests/manual/selection-orders.md`, Claude listens): Reverse and Shuffle on a chase, Odd/Even and 1 in 3 with Next, Outside in and Inside out on a fan and a dimmer chase, a group with its grid, a cue whose overlap replays the order, its order edited. Needs SEL-05, SEL-06. | PRG-71..83, UI-33/34 | S | done (2026-10-31, #187) |
| SEL-08 | App: Fixture order Edit starts from the cue's current steps (taps overwrite them), Done shows the stored order with a short "Saved" note, Auto increment reads On/Off and is on at every Edit. From the SEL-07 run. | UI-34 | S | done (2026-11-01, #189) |
| SEL-09 | App: All, Next and Order reachable while Fan is on (Fan context keeps them or gets Back), and Next in the Pattern sub-context. From the SEL-07 run. | UI-33, PRG-76 | S | done (2026-11-01, #190) |
| KERK-01 | The show *Kerk* (church patch, 56 fixtures, profiles inside) in `shows/Kerk.cmdmx.json`, so the church Mac can start from it; owner 2026-11-01, before the first church service run. | SHW | S | done (2026-11-01, #192) |
| TRK-01 | `check-tracking.py`: README `## Status` has lines of at most 120 characters, no version number and names next by BACKLOG ids that are still open; `--summary` warns when a task finished and the status did not change; status rewritten. Owner, 2026-11-01. | CLAUDE.md step 5 | S | done (2026-11-01, #202) |
| VS8-12 | Release notes on the site come from `main` (`website.yml` restores `release-notes.md` after checking out the tag's manual), so 0.2.5's notes show without a new release. | WEB-35 | S | done (2026-11-01, #193) |
| VS8-13 | Release notes from the annotated tag (`add-tag-notes.sh`, on the site and in the app's manual), so a release needs no follow-up PR; 0.6.0 to 0.7.0 written. Spec approved by the owner when this PR merges. | WEB-37 | S | done (2026-11-08, #281) |

### The rig plan (IDEA-25; spec P2-03)
The owner picked the 2D rig overview as the next phase-2 feature (2026-12-06). Spec `plan.md` PLN-01..18, with IPC-71 and SHW-33
(schema 17). Approved by the owner 2026-12-06, every recommendation accepted (`plan.md`, *Owner decisions (P2-03)*).
Builds: PLB-01 alone (M; core, show and daemon); PLB-02 alone (L; the Plan view); PLB-03 alone (M; editing and the home run). The look (P2-04): PLB-04 with PLB-05, one build. The Plan window (P2-13): PLB-06 alone, with FIX-27 in its own commit.

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-03 | Spec the rig plan (IDEA-25, owner 2026-12-06): research Titan, grandMA3, Onyx and Eos layouts, `plan.md` PLN-01..18, IPC-71, SHW-33, build rows PLB-01..03; owner approves. | PLN, PAT, IPC, SHW, UI | S | done (2026-12-06, #374) |
| PLB-01 | Core, show and daemon: a fixture's place, schema 17, `patch.place`/`place_each`/`unplace`/`arrange`/`align`/`distribute`, `settings.plan`, `place` in snapshot and deltas; tests `pln_01_…` to `pln_05_…`, `shw_33_…`, `ipc_71_…`. Needs P2-03. | PLN-01..06, IPC-71, SHW-33 | M | done (2026-12-06, #376) |
| PLB-02 | App: Plan on the Fixtures window's switch, symbols with live colour on layers, zoom, pan and Fit, tap and box select in the drag's direction; the manual's *Rig plan* section; `scripts/app-cpu.sh` with the Plan on show. Needs PLB-01. | PLN-10..12, PLN-18 | L | done (2026-12-06, #377) |
| PLB-03 | App: Edit with drag and snap (the held symbol snaps, the rest keeps its shape), the Not placed strip, Arrange softkeys and sheets, the grid size, X/Y/Z/Rot in the Patch table; the home run `tests/manual/plan.md` on Art-Net, which also checks ⌥-drag panning and that a hidden workspace's plan stays out of the accessibility tree (PLB-02's open points). Needs PLB-02. | PLN-13..18 | M | done (2026-12-06, #378) |
| P2-04 | Spec the plan's look after the owner found it too small and not good-looking (2026-12-06): a sketch approved as direction, `plan.md` PLN-19..26 (kind per fixture, symbols that grow with the zoom, a shape per kind, colour at 0 %, marks inside, Fit, Expand), build rows PLB-04, PLB-05; owner approves. | PLN, IPC, UI | S | done (2026-12-06, #380) |
| PLB-04 | Core and daemon: a fixture's `kind` (mover, bar, wash, dimmer, other) from its profile, in the snapshot; tests `pln_19_…`. Needs P2-04. | PLN-19, IPC-71 | S | done (2026-12-06, #381) |
| PLB-05 | App: symbols to scale between 22 and 72 pt, a shape per kind, colour kept at 0 %, marks inside without overlap, Fit with nothing cut off, Expand on the Fixtures window; the manual's screenshot and lines; the hand check; `scripts/app-cpu.sh --plan`. Needs PLB-04. | PLN-20..26 | M | done (2026-12-06, #381) |
| P2-13 | Spec the Plan as a window of its own (IDEA-62, owner 2026-12-09: the Plan is too small to use): `plan.md` PLN-28..32, build row PLB-06; owner approves. | PLN, UI | S | done (2026-12-09, #420; every recommendation accepted) |
| PLB-06 | App: Pop out and ⇧⌘P open a Plan window on any screen, with its own zoom, keys to the command line, reopening where it was, the lock cover, `scripts/app-cpu.sh --plan-window`; the manual and the hand check on a copy of *Kerk*; with FIX-27 in its own commit. Needs P2-13. | PLN-28..32 | M | done (2026-12-10, #422) |

### Zones, a composed picture on the rig (IDEA-63; spec P2-14)
The owner wants a pixel and media engine like Onyx DyLOS, extensive and easier to use, with NDI so the church rig can be
an ambilight of the projector (2026-12-10: build it now, not needed for Christmas). Spec `zones.md` ZON-01..20, ADR-015,
IPC-72, SHW-43 (schema 27). Approved by the owner 2026-12-10, every recommendation accepted (`zones.md`, *Owner decisions*).
Builds: ZNB-01 alone (L); ZNB-02 alone (M); ZNB-03 alone (L); ZNB-04 alone (L), beside ZNB-03; ZNB-05 alone (M); ZNB-06 alone (S), on the owner's word.

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-14 | Spec zones (IDEA-63, owner 2026-12-10): research DyLOS and NDI, `zones.md` ZON-01..20, ADR-015, IPC-72, SHW-43, build rows ZNB-01..05; owner approves. | ZON, IPC, SHW | S | done (2026-12-10, #424; every recommendation accepted) |
| ZNB-01 | Core, show and daemon: zones, members, canvas points, layers with solid, generator and image content, compositing, masks, mapping in the merge, schema 27, zone commands and snapshot; tests `zon_01_…` to `zon_07_…`, `zon_10_…`, `zon_11_…`, `shw_43_…`, `ipc_72_…`. Needs P2-14. | ZON-01..07, 10, 11, 15, 16 | L | done (2026-12-10, #425) |
| ZNB-02 | The zone as a fixture: its profile and handle, programmer, cues, palettes, fades, release and the content crossfade, a deleted zone's values leaving the programmer, cues and palettes; tests `zon_08_…`, `zon_09_…`; ZON-10's `white` dropped by the owner (the lamp's white emitter is its own, `zon_10_…`). Needs ZNB-01. | ZON-01, 08..10 | M | done (2026-12-10, #427) |
| ZNB-03 | App: zones on the Plan, the Composer window with daemon previews, templates, the manual's zones page without video, the 64 × 64 video thumbnail in `media` (ZON-15; ZNB-04 left it out), the hand check, `scripts/app-cpu.sh --composer`. Needs ZNB-02. | ZON-15, 17..20 | L | done (2026-12-10, #428) |
| ZNB-04 | `cmdmx-media` (Swift, AVFoundation) with video files, the media library and the daemon's helper watch with restart; tests `zon_12_…`, `zon_13_…`. Needs ZNB-01. | ZON-07, 12, 13 | L | done (2026-12-10, #426) |
| ZNB-05 | NDI in the helper (runtime loaded at run time), the NDI picker with the trademark line, the *Ambilight* template, the manual's video and NDI part, a rotated video turned upright (the helper ignores `preferredTransform` since ZNB-04) and the home run `tests/manual/zones.md` on Art-Net; tests `zon_14_…`. Needs ZNB-03, ZNB-04. | ZON-14, 19, 20 | M | done (2026-12-10, #430) |
| ZNB-06 | The notarised app loads the user's NDI runtime: `cmdmx-media` signed with `com.apple.security.cs.disable-library-validation` in `make-dmg.sh`, as OBS's DistroAV is; REL-17 says no entitlements, so the owner decides first (`tests/manual/runs/2026-12-10-ZNB-05.md`, Open points). Needs the owner's word and VS8-08. | ZON-14, REL-17 | S | todo |

### The media library (IDEA-64; spec P2-15) and zones in 3D (IDEA-65; spec P2-16)
The owner, after trying the Composer (2026-12-10): one library for stills, video and sources, and zones in 3D for movers
on the stage floor and fixtures in the truss; both phase 2, now. Specs `media.md` MED-01..10 (IPC-73, SHW-44) and
`zones.md` ZON-21..28 (IPC-74, SHW-45). Approved by the owner 2026-12-10, every recommendation accepted.
Builds: MLB-01 alone (M), beside ZDB-01; MLB-02 alone (L), with FIX-31, FIX-32 and FIX-34 in their own commits; ZDB-01 alone (M);
ZDB-02 alone (M); ZDB-03 alone (L). FIX-33 left ZDB-03 for the fix block FIX-33 + FIX-42 (2026-12-11).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-15 | Spec the media library (IDEA-64, owner 2026-12-10): `media.md` MED-01..10, IPC-73, SHW-44, build rows MLB-01..02; owner approves. | MED, IPC, SHW | S | done (2026-12-10, #432; every recommendation accepted) |
| P2-16 | Spec zones in 3D (IDEA-65, owner 2026-12-10): `zones.md` ZON-21..28, IPC-74, SHW-45, build rows ZDB-01..03; owner approves. | ZON, IPC, SHW | S | done (2026-12-10, #432; every recommendation accepted) |
| MLB-01 | Core, show and daemon: media entries of three kinds, stills as files with their copies, sources, used by, rename, tags, remove, remove unused, replace, relink, missing files, collect media, schema 29 (ZDB-01 took 28); tests `med_01_…` to `med_08_…`, `ipc_73_…`, `shw_44_…`. Needs P2-15. | MED-01..08 | M | done (2026-12-10, #435) |
| MLB-02 | App: the Media window, the Composer's browser and the Effect editor's picker on the library, with FIX-31, FIX-32 and FIX-34 in their own commits; the manual's *Media*, `tests/manual/media.md`, `scripts/app-cpu.sh --media`; the helper's video thumbnail at 96 × 96 from a tenth of the length (MED-08; MLB-01 left the helper's 64 px one). Needs MLB-01. | MED-09, 10 | L | done (2026-12-10, #437) |
| ZDB-01 | Core, show and daemon: zone planes (Top, Front, Side, Tilted), projection, depth range, schema 28 (it merged before MLB-01), `zone.set` and the snapshot; tests `zon_21_…`, `zon_22_…`, `zon_24_…`, `ipc_74_…`, `shw_45_…`. Needs P2-16. | ZON-21, 22, 24, 25 | M | done (2026-12-10, #434) |
| ZDB-02 | Volumes, slices and the 3D contents `Plane3`, `Sphere`, `Noise3`, the benchmark; tests `zon_23_…`, `zon_24_…`. Needs ZDB-01. | ZON-23, 24 | M | done (2026-12-10, #436) |
| ZDB-03 | App: the Plan's Front and Side views, Arrange › Height, zones drawn in a view, the Composer's plane, depth, volume and 3D contents; the manual and `tests/manual/zones-3d.md` on a copy of *Kerk* with real heights; the Top · Front · Side switch goes in the Plan's title row beside the ⋯ menu FIX-33 made. Needs ZDB-02. | ZON-26..28 | L | todo |

### The visualiser as a project of its own (IDEA-41)
The owner moved the visualiser forward (2026-12-10): a project of its own that runs standalone or inside CMDMX, built in
parallel; first a product brief.
V1 spec `specs/modules/visualiser.md` VIS-01..14, with PLN-33, PAT-52, SHW-46, SHW-47 and BRD-26 (VIZ-02). The VZE rows
are CMDMX's and go to its session.
Builds: VZB-01 + VZB-02 (the workspace and CI job, then the scene and the IPC client; VZB-02 is the one M); VZB-03 +
VZB-04 (the window and drawing, then the brand line, manual and run; VZB-03 is the one M); VZE-01 alone (before V2);
VZE-02 alone (before V4).
V2 spec `visualiser.md` VIS-15..25 with IPC-75 (VIZ-03). Builds: VZE-03 alone (the CMDMX session); VZB-05 alone (M);
VZB-06 + VZB-07 + VZB-08 (the daemon source and drawing, Art-Net and sACN, the manual and run; VZB-06 is the one M; needs
VZB-05 and VZE-03); VZE-04 alone (M, the CMDMX session).
V3 spec `visualiser.md` VIS-26..36 with AST-10 and SHW-48 (VIZ-04). Builds: VZE-05 alone and VZE-06 alone (the CMDMX
session; they share nothing); VZB-09 alone (M); VZB-10 alone (M, with FIX-45, the same beam drawing); VZB-11 + VZB-12
(the scene server, then the manual and run; VZB-11 is the one M; needs VZB-10, VZE-05, VZE-06).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| VIZ-01 | Write the visualiser's product brief (`specs/visualiser-brief.md`): goal and users, the reference products (Capture, Depence, Vision, WYSIWYG, grandMA3D, Realizzer), how it couples to CMDMX's whole background structure (daemon, IPC, show file, fixture library and GDTF, plan places, zones, media) so it runs standalone or inside CMDMX, taking over the patch and creating the fixtures, building the stage model from a plot with an AI assistant, rendering and platform choices, phases and first milestone; the owner approves. | IDEA-41 | M | done (2026-12-11, #439) |
| VIZ-02 | Write the module spec `specs/modules/visualiser.md` for V1 of the brief (the rig in 3D from IPC-58, the workspace and its CI job, the CMDMXVIZ name in `brand.md`) and the two early CMDMX criteria it asks for (orientation in the place, a fixture uuid), with the `Builds:` line; the owner approves. | IDEA-41 | S | done (2026-12-11, #441; every recommendation accepted) |
| VZB-01 | `subprojects/visualiser/` as its own Cargo workspace with `cmdmx-scene` and `cmdmx-viz`, Bevy pinned, and its own workflow `.github/workflows/visualiser.yml` (job `visualiser (Rust)`) that passes at once when nothing there changed. Needs VIZ-02. | VIS-01, 02 | S | done (2026-12-11, #443; Bevy is pinned with VZB-03) |
| VZB-02 | `cmdmx-scene` (bodies, the unplaced row, the deck, cells, live light) and the IPC client that builds the scene from a test daemon, headless; tests `vis_03_…` to `vis_09_…`. Needs VZB-01. | VIS-03..09 | M | done (2026-12-11, #443) |
| VZB-03 | The Bevy window: bodies by kind, cones and pools, the orbit camera, the frame-rate overlay, 60 fps with the church rig. Needs VZB-02. | VIS-01 (the Bevy pin), VIS-10..13 | M | done (2026-12-11, #447) |
| VZB-04 | The CMDMXVIZ name in the window and docs, the manual page *The visualiser*, `tests/manual/visualiser.md` on Art-Net with a copy of *Kerk*. Needs VZB-03. | VIS-14, BRD-26 | S | done (2026-12-11, #447; 59–61 fps, Bevy stays) |
| VIZ-03 | Write the module spec for V2 of the brief (movement and optics: DMX decoding with the profile, pan, tilt, zoom, focus and strobe; the IPC watch of all lines; Art-Net and sACN input; orientation from PLN-33; the app's menu item and `cmdmx-viz` in the bundle) with the `Builds:` line; the owner approves. Needs VZB-04. | IDEA-41 | S | done (2026-12-11, #450; every recommendation accepted) |
| VZE-01 | CMDMX core, show and daemon: `tilt` and `roll` in the place, the next schema; tests `pln_33_…`, `shw_46_…`. For the CMDMX session, before V2. Needs VIZ-02. | PLN-33, SHW-46 | S | done (2026-12-11, #446) |
| VZE-02 | CMDMX core, show and daemon: a uuid per patched fixture, made by the daemon, the next schema; tests `pat_52_…`, `shw_47_…`. For the CMDMX session, before V4. Needs VIZ-02. | PAT-52, SHW-47 | S | done (2026-12-11, #448) |
| VZE-03 | CMDMX daemon: `output.watch {view: "dmx", lines: "all"}`, one `output_dmx` per changed line, new lines included; tests `ipc_75_…`. For the CMDMX session, before VZB-06. Needs VIZ-03. | IPC-75 | S | done (2026-12-11, #454) |
| VZB-05 | `cmdmx-scene` decodes a fixture's DMX with its profile (`cmdmx-core` by path): intensity and colour equal to IPC-58, pan, tilt, orientation, zoom, strobe; profiles asked with `patch.profile`; `visualiser.yml` also runs on changes to `cmdmx-core`, `cmdmx-protocols` and `cmdmx-daemon`; tests `vis_15_…` to `vis_20_…`. Needs VIZ-03. | VIS-15..20 | M | done (2026-12-11, #452) |
| VZB-06 | `cmdmx-viz` watches every line (IPC-75) and draws turned heads, aimed and zoomed beams and flashes; tests `vis_21_…`. Needs VZB-05, VZE-03. | VIS-21, 23 | M | done (2026-12-11, #455) |
| VZB-07 | `cmdmx-viz --show <file> --artnet / --sacn`: the network sources with the show file's patch, places and profiles; tests `vis_22_…`. Needs VZB-06. | VIS-22 | S | done (2026-12-11, #455) |
| VZB-08 | The manual's sources and flags, `tests/manual/visualiser.md` extended, the run with movers, zoom, strobe, orientation, Art-Net and sACN, and the frame rate. Needs VZB-07. | VIS-24, 25 | S | done (2026-12-11, #455) |
| VZE-04 | CMDMX app and release: `CMDMXVIZ.app` in `CMDMX.app/Contents/Helpers/`, **Window › CMDMXVIZ** opens it, quit with CMDMX; its `ui.md` and `release.md` criteria written first for the owner (gate 1), then the build and the manual. For the CMDMX session, any time after V1. Needs VIZ-03. | UI-100..102, REL-32..34 | M | done (2026-12-11, #467) |
| VIZ-04 | Write the module spec for V3 of the brief (the stage and the assistant: parts by numbers, glTF, the stage as MVR next to the show, beams ending on parts, the scene server and its guard, `cmdmx-mcp`'s stage tools) with the `Builds:` line; the owner approves. Needs VZB-08. | IDEA-41 | S | done (2026-12-11, #457) |
| VZE-05 | CMDMX `cmdmx-mcp`: the stage tools `scene_state`, `scene_command`, `scene_commands`, `scene_snapshot` on CMDMXVIZ's scene server; tests `ast_10_…`. For the CMDMX session, before VZB-12. Needs VIZ-04. | AST-10 | S | done (2026-12-11, #469) |
| VZE-06 | CMDMX daemon: a show's `<name>.mvr` follows `show.rename`, `save_as`, `save_copy` and `delete`; tests `shw_48_…`. For the CMDMX session, before VZB-12. Needs VIZ-04. | SHW-48 | S | done (2026-12-11, #468) |
| VZB-09 | `cmdmx-scene`'s stage: the parts and their refusals, MVR written and read back, undo, the beam's end on a part, and Shutter read as Strobe; tests `vis_26_…` to `vis_29_…`, `vis_20_…`. Needs VIZ-04. | VIS-20, 26..29 | M | done (2026-12-11, #459) |
| VZB-10 | `cmdmx-viz` draws the parts and glTF models, beams as wide as their lens and their pools on parts (and FIX-45), and opens and saves the stage file next to the show; tests `vis_31_…`, `vis_36_…`. Needs VZB-09. | VIS-30, 31, 36 | M | done (2026-12-11, #462) |
| VZB-11 | `cmdmx-viz`'s scene server on 7321: the contract, the guard from the daemon or the **A** key, `scene.snapshot`; tests `vis_32_…` to `vis_34_…`. Needs VZB-10. | VIS-32..34 | M | todo |
| VZB-12 | The manual's *Building the stage*, `tests/manual/visualiser.md` extended, the run where Claude builds *Kerk*'s stage. Needs VZB-11, VZE-05, VZE-06. | VIS-35 | S | todo |

### Align, more forms, Move In Dark (IDEA-33 part 1; spec P2-05)
The owner picked these three as the next phase-2 batch (2026-12-06). Spec `programmer.md` PRG-111..116 (Align),
`effects.md` FX-49..53 (forms and looks), `cuelists.md` CUE-75..79 (Move In Dark), SHW-34/35. Approved by the owner 2026-12-07, every recommendation accepted.
Builds: ALN-01 + ALN-02 (one behaviour across the layers; ALN-01 is the one M); FXF-01 + FXF-02 (the forms and their
stills; FXF-01 is the one M); MID-01 alone (L); MID-02 alone (M, needs MID-01). In this order (question 9).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-05 | Spec Align, more forms and Move In Dark (owner 2026-12-06): research Titan, grandMA3, Eos and Onyx, PRG-111..116, FX-49..53, CUE-75..79, SHW-34/35, build rows; owner approves. | PRG, FX, CUE, SHW | S | done (2026-12-07, #382; every recommendation accepted) |
| ALN-01 | Core and daemon: `programmer.align` with source, mask, Programmer/All, Repeat/Spread, Keep/Values, one undo step and its warnings; tests `prg_111_…` to `prg_115_…`. Needs P2-05. | PRG-111..115 | M | done (2026-12-07, #384) |
| ALN-02 | App: Align on the Selection softkeys, the panel and the source tap (fixture tile, plan symbol, group tile); the manual's Align lines; `tests/manual/align.md` on Art-Net. Needs ALN-01. | PRG-116 | S | done (2026-12-07, #384) |
| FXF-01 | Core, show and daemon: the forms Pulse, HalfSine, Flicker, Lightning, Burst, Ballyhoo, Spiral, Star, RandomPosition, Fire, Water, the twelve looks, schema 18, `shapes` in the snapshot; tests `fx_49_…` to `fx_53_…`, `shw_34_…`. Needs P2-05. | FX-49..53, SHW-34 | M | done (2026-12-07, #385) |
| FXF-02 | App: a still of each new form in the picker and the Looks tiles; the manual's lines; a step in `tests/manual/effects.md` on Art-Net. Needs FXF-01. | FX-53 | S | done (2026-12-07, #385) |
| MID-01 | Core and show: Move In Dark (Off/Early/Late, delay, fade, `mid: Never`), the dark and target-cue rules, schema 19; tests `cue_75_…` to `cue_78_…`, scenarios `CUE-76-*.json`, `shw_35_…`. Needs P2-05. | CUE-75..78, SHW-35 | L | done (2026-12-07, #386) |
| MID-02 | Daemon and app: the options and `cue.times {mid}` over IPC, `mid_moving` in the live cue, Move in dark in Playback Options and the Times tab, the MID mark; the manual's section; `tests/manual/move-in-dark.md` on Art-Net. Needs MID-01. | CUE-79 | M | done (2026-12-07, #387) |

### FX masters and cycles (IDEA-33 parts 2 and 3; spec P2-06)
The owner picked IDEA-33's parts 2 and 3 as the next phase-2 batch (2026-12-07). Spec `effects.md` FX-54..61, `cuelists.md`
CUE-80/81, SHW-36/37. Approved by the owner 2026-12-07, every recommendation accepted.
Builds: FXM-01 + FXM-02 + FXM-03 (size masters, sources and speed on the fader across the layers; FXM-01 is the one M);
CYC-01 + CYC-02 + CYC-03 (cycles and one-shot chases across the layers; CYC-01 is the one M); FXM-04 + CYC-05 (two small app
fixes from the runs, both in the FX windows); CYC-04 alone (a core merge fix from CYC-03's run that may have to be reverted alone; FX-25 reworded first, owner 2026-12-08).
Masters first (question 9).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-06 | Spec FX masters and cycles (owner 2026-12-07): research Titan, FX-54..61, CUE-80/81, SHW-36/37, build rows; owner approves. | FX, CUE, SHW | S | done (2026-12-07, #388; every recommendation accepted) |
| FXM-01 | Core, show and daemon: size masters 1–4 (record, `size_scale`, saved level, Flash), `size_source` on entries, schema 20, the IPC keys; tests `fx_54_…`, `fx_55_…`, `shw_36_…`, `fx_60_…`. Needs P2-06. | FX-54, 55, 60, SHW-36 | M | done (2026-12-07, #389) |
| FXM-02 | Core and daemon: the playback options `shape_speed_source`, `shape_size_source` and `shape_speed`; tests `fx_56_…`, `fx_57_…`. Needs FXM-01. | FX-56, 57, 60 | S | done (2026-12-07, #389) |
| FXM-03 | App: the Size Master softkey and strip, the three playback options, the size source chips; the manual's lines; `tests/manual/fx-masters.md` on Art-Net. Needs FXM-02. | FX-60 | S | done (2026-12-07, #389) |
| FXM-04 | App: a size master's strip shows the level Flash gives while Flash is held, not its fader (FXM-03 run, `tests/manual/runs/2026-12-07-FXM-03.md`). | FX-60 | S | done (2026-12-08, #394) |
| CYC-01 | Core, show and daemon: `cycles` on entries, the members in turn, `finished`, Restart and cue fire, schema 21, the IPC keys; tests `fx_58_…`, `fx_59_…`, scenario `FX-59-*.json`, `shw_37_…`, `fx_61_…`. Needs P2-06. | FX-58, 59, 61, SHW-37 | M | done (2026-12-07, #390) |
| CYC-02 | Core and daemon: a chase's `loop: Release`, Go after a `StopOnFinal` round, effects on chase steps over the step crossfade; tests `cue_80_…`, `cue_81_…`. Needs CYC-01. | CUE-80, 81 | S | done (2026-12-07, #390) |
| CYC-03 | App: Cycles in the Effect editor, a finished entry dimmed, *Release after one round*; the manual's lines; `tests/manual/fx-cycles.md` on Art-Net. Needs CYC-02. | FX-61 | S | done (2026-12-07, #390) |
| CYC-04 | Core: an active playback at fader 0 whose cue holds an absolute shape on an `Htp` attribute leaves the other playbacks' level of those fixtures alone; today `playback_effect` puts the shape on the merged HTP value and scales it all by its own fader, so it pulls them to 0 (`cmdmx-core/src/engine.rs:12273`, CYC-03 run, `tests/manual/runs/2026-12-07-CYC-03.md`). | FX-25 | S | done (2026-12-08, #393) |
| CYC-05 | App: the Effect editor's *Cycles* field is empty while the entry is endless, and shows the engine's value after ∞ is tapped while the field has focus (CYC-03 run). | FX-61 | S | done (2026-12-08, #394) |

### FX layers (IDEA-33 part 4; spec P2-07)
The owner picked IDEA-33's part 4 as the next phase-2 batch (2026-12-08). Spec `effects.md` FX-62..68, ADR-012, the
ENG-15 amendment, SHW-38. Approved by the owner 2026-12-08, every recommendation accepted.
Builds: LAY-01 + LAY-02 + LAY-03 (the stack in core and daemon, one behaviour across programmer, cues and playbacks;
LAY-01 is the one M); LAY-04 alone (the app, M: with the three core tasks one build would hold two M).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-07 | Spec FX layers (owner 2026-12-08): research Titan and grandMA3, FX-62..68, ADR-012, ENG-15 amendment, SHW-38, build rows; owner approves. | FX, ENG, SHW | S | done (2026-12-08, #395; every recommendation accepted) |
| LAY-01 | Core, show and daemon: `stack` on entries, the stack in the merge, `effect.apply {stack}`, `effect.remove`, schema 22, the IPC keys; every older scenario gives its old bytes; tests `fx_62_…`, `fx_64_…`, `fx_67_…`, `fx_68_…`, `shw_38_…`. Needs P2-07. | FX-62, 64, 67, 68, SHW-38 | M | done (2026-12-08, #396) |
| LAY-02 | Core: layers in cues and palettes, pairing by shape on a Go, tracked entries below a cue's own, chase steps; tests `fx_65_…`, scenario `FX-65-*.json`. Needs LAY-01. | FX-65 | S | done (2026-12-08, #396) |
| LAY-03 | Core and daemon: dimmer shapes of several playbacks merge as intensities, `shape_behaviour` Overlay/LTP; tests `fx_63_…`, `fx_66_…`. Needs LAY-02. | FX-63, 66, 68 | S | done (2026-12-08, #396) |
| LAY-04 | App: the *Add layer* switch, *Stack* in the editor, layers with **+** and a one-entry swipe in the Effects window, *Shape behaviour* in Playback Options; the manual's *Layers*; `tests/manual/fx-layers.md` on Art-Net. Needs LAY-03. | FX-68 | M | done (2026-12-08, #399) |

### Step effects (IDEA-33 part 5; spec P2-08)
The owner picked IDEA-33's part 5 as the next phase-2 batch (2026-12-08). Spec `effects.md` FX-69..75, ADR-013, SHW-39.
Approved by the owner 2026-12-08, every recommendation accepted.
Builds: STP-01 + STP-02 (the step shape and its recording in core and daemon; STP-01 is the one M); STP-03 alone (the
app, M: with the two core tasks one build would hold two M).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-08 | Spec step effects (owner 2026-12-08): research Titan and grandMA3, FX-69..75, ADR-013, SHW-39, build rows; owner approves. | FX, SHW | S | done (2026-12-08, #400; every recommendation accepted) |
| STP-01 | Core, show and daemon: the `Steps` kind with 2–32 steps (values or palette references), step timing (time, fade, ease), absolute and relative size, cues, palettes and pairing, schema 23, the IPC keys; tests `fx_69_…`, `fx_70_…`, `fx_71_…`, `fx_73_…`, `fx_74_…`, `fx_75_…`, `shw_39_…`. Needs P2-08. | FX-69..71, 73..75, SHW-39 | M | done (2026-12-08, #401) |
| STP-02 | Core and daemon: `effect.steps` add, finish, update, insert, remove, move and set, the silent recording entry, the one-value warning, undo; tests `fx_72_…`. Needs STP-01. | FX-72, 75 | S | done (2026-12-08, #401) |
| STP-03 | App: the *Step effect* tile, *Add step* / *Update step* / *Finish*, the step strip with Time, Fade, Ease, reorder and remove; the manual's *Step effects*; `tests/manual/fx-steps.md` on Art-Net. Needs STP-02. | FX-75 | M | done (2026-12-08, #404) |

### Spreads (IDEA-33 part 6; spec P2-09)
The owner picked IDEA-33's part 6 as the next phase-2 batch (2026-12-08). Spec `effects.md` FX-76..81, SHW-40.
Approved by the owner 2026-12-08, every recommendation accepted.
Builds: SPR-01 alone (core, show and daemon, M); SPR-02 alone (the app, the manual and the run, S: it needs SPR-01's IPC
keys, and with it one build would hold an M and an app run that could keep the core from being done).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-09 | Spec spreads (owner 2026-12-08): research Titan and grandMA3, FX-76..81, SHW-40, build rows; owner approves. | FX, SHW | S | done (2026-12-08, #405; every recommendation accepted) |
| SPR-01 | Core, show and daemon: `size_to` and `speed_to` over the positions, a clock per member, `beats` Spread and Steps, an added layer on the clock below it, schema 24, the IPC keys; tests `fx_76_…` to `fx_80_…`, `fx_81_…` for the keys, `shw_40_…`. Needs P2-09. | FX-76..81, SHW-40 | M | done (2026-12-08, #406) |
| SPR-02 | App: the wheels' third page, the **→** fields under Size and Speed, the *Spread* and *Steps* beats chips, the dots at their size; the manual's *Spreads*; `tests/manual/fx-spreads.md` on Art-Net. Needs SPR-01. | FX-81 | S | done (2026-12-08, #407) |

### Pixel effects (IDEA-33 part 7; spec P2-10)
The owner picked IDEA-33's part 7 as the next phase-2 batch (2026-12-09). Spec `effects.md` FX-82..90, ADR-014,
`plan.md` PLN-27, SHW-41. Approved by the owner 2026-12-09, every recommendation accepted.
Builds: PIX-01 + PIX-02 (the map shape and its sources in core, then text, images and the IPC in core and daemon;
PIX-01 is the one M); PIX-03 alone (the app, M: with the two core tasks one build would hold two M).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-10 | Spec pixel effects (owner 2026-12-09): research Titan and grandMA3, FX-82..90, ADR-014, PLN-27, SHW-41, build rows; owner approves. | FX, PLN, SHW | S | done (2026-12-09, #408; every recommendation accepted) |
| PIX-01 | Core: the `Map` kind, canvas points from places and cells (`cell_pitch`), angle, zoom, centre and motion, the `Linear`, `Radial`, `Sweep` and `Noise` sources, the outputs, cues, palettes and pairing, the Pixel looks; tests `fx_82_…` to `fx_85_…`, `fx_87_…` to `fx_89_…`, `pln_27_…`. Needs P2-10. | FX-82..85, 87..89, PLN-27 | M | done (2026-12-09, #409) |
| PIX-02 | Core and daemon: the `Text` source with its font, images (`image.import`, rename, remove, the `Image` source), schema 25, the IPC keys; tests `fx_84_…` (text, image), `fx_86_…`, `fx_90_…`, `shw_41_…`. Needs PIX-01. | FX-84, 86, 90, SHW-41 | S | done (2026-12-09, #409) |
| PIX-03 | App: the Pixel looks, the Effect editor for a map (source, output, angle, zoom, repeat, colours, the canvas with its dots, image import), the Pitch column; the manual's *Pixel effects*; `tests/manual/fx-pixel.md` on Art-Net. Needs PIX-02. | FX-90, PLN-27 | M | done (2026-12-09, #412) |

### Blending layers and wheels per kind (IDEA-59, IDEA-60; spec P2-11)
The owner picked IDEA-59 and IDEA-60 as the next phase-2 batch (2026-12-09). Spec `effects.md` FX-91..94, SHW-42.
Approved by the owner 2026-12-09, every recommendation accepted.
Builds: BLN-01 + BLN-02 + BLN-03 (blend in core and daemon, the wheels per kind, the app with the manual and the run;
three S that change the same entry and its editor).

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-11 | Spec blending layers and wheels per kind (owner 2026-12-09): FX-91..94, SHW-42, build rows; owner approves. | FX, SHW | S | done (2026-12-09, #415; every recommendation accepted) |
| BLN-01 | Core and daemon: `blend` Over, Add, Max and Multiply on the stack, its refusals, recording and pairing, schema 26, the IPC key; tests `fx_91_…`, `fx_92_…`, `shw_42_…`. Needs P2-11. | FX-91, 92, SHW-42 | S | done (2026-12-09, #416) |
| BLN-02 | Core and daemon: the effect wheels built from the current entry, a map's wheels with an endless Angle; tests `fx_93_…`. Needs P2-11. | FX-93 | S | done (2026-12-09, #416) |
| BLN-03 | App: the Blend chips in the Stack row; the manual's *Blend* and a map's wheels; `tests/manual/fx-blend.md` on Art-Net. Needs BLN-01, BLN-02. | FX-92, 94 | S | done (2026-12-09, #416) |

### Programming with an assistant (IDEA-17; spec P2-12)
The owner picked IDEA-17 as the next phase-2 batch (2026-12-09), so the Christmas show can be programmed by asking.
Spec `assistant.md` AST-01..09. Approved by the owner 2026-12-09, every recommendation accepted; the service
candidate becomes the release cut after this build (`release.md` REL-26).
Builds: MCP-01 + MCP-02 + MCP-03 (the guard, the MCP server, the app with the manual and the run; MCP-02 is the one M),
so the assistant is usable as soon as the build merges.

| Id | Task (one sentence, verifiable) | Spec ids | Size | Status |
| --- | --- | --- | --- | --- |
| P2-12 | Spec programming with an assistant (owner 2026-12-09): AST-01..09, build rows, the release question; owner approves. | AST | S | done (2026-12-09, #417; every recommendation accepted) |
| MCP-01 | Daemon: `hello {client: "assistant"}`, engine state `assistant {allowed, connected}`, `assistant.allow`, the refusals while not allowed and of the `show.*`, `output.*`, `rdm.*`, `remote.*` and `lock.*` families, the log line; tests `ast_04_…` to `ast_07_…`. Needs P2-12. | AST-04..07 | S | done (2026-12-09, #418) |
| MCP-02 | `cmdmx-mcp`: an MCP server over stdio, a client of the daemon, with `show_state`, `command` and the command list generated from `ipc.md`, in the app bundle; tests `ast_01_…` to `ast_03_…`. Needs MCP-01. | AST-01..03 | M | done (2026-12-09, #418) |
| MCP-03 | App: the Assistant settings with the MCP line and the switch, the banner and its Off button; the manual's *Programming with an assistant*; `tests/manual/assistant.md` with Claude Code on Art-Net. Needs MCP-02. | AST-08, 09 | S | done (2026-12-09, #418) |

## Later phases
Ideas waiting for their phase live in `IDEAS.md`. They get backlog rows when their phase is planned.

## Open questions (owner decides)
- Licence: MIT or GPL-3.0? Reopened by IDEA-21 (paid above 1 universe): source-available, open source + paid builds, or closed?
