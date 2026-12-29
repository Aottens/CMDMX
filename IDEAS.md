# CMDMX — Ideas inbox (IDEA-01 to IDEA-100)

Later ideas are files in `records/ideas/` (RCD-05). An idea below is still changed here.

The owner drops ideas in chat, in any form. Claude records each one here, triages it and
guards the scope. An idea is **not** a commitment and gets no acceptance criteria until its
phase is planned.

## How an idea moves
1. **new** — recorded below in the owner's intent, with an id `IDEA-nn`.
2. **triaged** — Claude proposes a phase, the module spec it belongs to, what it touches now,
   and open questions. The owner confirms or moves the phase.
3. **specced** — when its phase is planned: numbered criteria in `specs/modules/<module>.md`.
4. **backlog** — a task in `records/tasks/` pointing at those criteria. From here the normal
   loop (spec → test → code → review) applies.
5. **done** / **rejected** (with the reason, so it is not proposed again).

The table below is the index: every `### IDEA-nn` section has a row, and the row's Status moves
along in the same PR that moves the idea. It names an idea's tasks, never that one is open
(RCD-05), so finishing a task does not touch this file (`scripts/check-tracking.py` checks this in CI).

Scope rule: phase 1 is `specs/PRD.md`. A new idea lands in a later phase unless the owner
explicitly pulls it in. If an idea forces a decision *earlier* (because something being
specced now would otherwise have to be redone), Claude flags it and records that decision,
not the whole idea.

## Ideas

| Id | Idea | Status | Phase | Module |
| --- | --- | --- | --- | --- |
| IDEA-01 | More USB-DMX interfaces than the ENTTEC Pro family | triaged | 2 | OUT |
| IDEA-02 | Colour picking in several models: RGB, CMY, HSL/HSI, gel numbers (LEE first) | basic picker done (VS2-06); gels specified 2026-10-28 (P1-23, #164; VS2-48, VS2-49 and VS2-50 done) | 1 (owner 2026-10-28, gels too) | PRG, PAL, IPC, UI |
| IDEA-03 | Colour calibration so different fixtures match each other | triaged | 2 | LIB, PAT, core |
| IDEA-04 | Phase 1 = programming the building blocks of any show (robust programmer); cue lists and busking both run on them | accepted 2026-10-17 | 1 | PRD, PRG, new `cuelists.md` |
| IDEA-05 | Timecode: a timeline per song on our own audio player or on LTC; drag cues, looks and presets onto it, or record them with Go | specified 2026-12-16 (P2-20, `timeline.md` TML-01..38; TLB-01 done, TLB-02 done) | 2 (owner 2026-12-16; was 3) | `timeline.md`, MED, IPC, SHW, UI, REL |
| IDEA-06 | Own web remote: anyone on the network with a password, from an iPad or the Mac's browser (replaces TouchOSC) | built: `remote.md` RMT-17..33 (WRB-01..05), the Easy view on a tablet; on real iPads at gate 3 | 2 (OSC bridge in 1); 0.13.0 (owner, 2026-12-16) | IPC, CTL, RMT, EZY |
| IDEA-07 | Double-click a wheel to take that one attribute out of the programmer (release instead of recording 0) | done (VS2-05, #66) | 1 | PRG, IPC, app |
| IDEA-08 | Browse the library by manufacturer, then model | done (P1-14; VS2-23 #86, VS2-25 #88) | 1 | LIB, IPC, app |
| IDEA-09 | Multi-select in the patch table: every edit on a range | done (P1-15; VS2-27 #94, VS2-28 #96) | 1 | PAT, app |
| IDEA-10 | Output lamps on fixture buttons (what each fixture outputs now) | in IDEA-35 batch C (C3); spec P1-33 approved (UI-60, IPC-58) | 1, with batch C | IPC, UI |
| IDEA-11 | Tap a selected group again to deselect it | done (VS2-15) | 1 | PRG |
| IDEA-12 | Command history with the arrow keys | done (UX-02c, #33) | 1 | UI |
| IDEA-13 | Easy editing of wheel and slot names, and attribute defaults | done (P1-14; VS2-24 #87, VS2-26 #91) | 1 | LIB, app |
| IDEA-14 | Icon library for legends, plus a user folder with own drawings | done for phase 1 (library + picker, VS2-19/VS2-22); user folder triaged | 1 / 2 (user folder) | PAL, PBK, app |
| IDEA-15 | More selection orders and patterns: random, 1 in 3, …, broadened (owner 2026-10-29) | specified 2026-10-29 (P2-02, approved as proposed; `programmer.md` PRG-71..84, IPC-48, UI-33/34, FX-45; SEL-01..07) | 2 (next, owner 2026-10-29) | PRG, FX, PAL, PBK, IPC, UI |
| IDEA-16 | BPM masters follow Ableton (Link or MIDI clock), with subdivisions and multiples | triaged | 2 | CUE, CTL |
| IDEA-17 | MCP server: build shows with an AI assistant | triaged; spec P2-12 (2026-12-09) | 2 | IPC |
| IDEA-18 | FX/shape generator as the best on the market: intuitive, fast, professional results | specified 2026-10-29 (P2-01, `effects.md` FX-01..44, ADR-011; FXB-01..06) | 2 (flagship), now (owner 2026-10-29) | `effects.md`, ENG, PRG, CUE, PAL, IPC, UI |
| IDEA-19 | Rebrand to CMDMX by Colourmotion | specified 2026-10-27 (P1-21, `brand.md` BRD-01..25; VS8-01, VS8-02) | 1 (after VS6) | docs, app, README |
| IDEA-20 | Website: the place to download CMDMX | specified 2026-10-27 (P1-21, `website.md` WEB-01..34; VS8-03 done) | 1 (owner 2026-10-27) | `website.md`, `release.md` |
| IDEA-21 | Paid: 1 universe free (full feature set), more universes cost a little; licence GPL-3.0-or-later (2026-12-20), paid model open | triaged | 1 (decision now) / end of 1 (build) | new `licensing.md`, OUT |
| IDEA-22 | Elgato Stream Deck natively: link playbacks to keys intuitively, keys show legend, colour and state | specified 2026-10-25 (P1-19, CTL-44..58; VS7-05, VS7-06, VS7-07 and VS7-09 done) | late 1 (after VS7-04; owner 2026-10-23) | CTL, app |
| IDEA-23 | Open-hardware maker desk: free build plans for a real desk (2× 15" touch, playback faders, buttons) with flight case, show-proof | specified 2026-10-25 (`hardware.md` HW-01..71; HW-01 done) | 10 (hardware; parallel track beside phase 1) | `hardware.md`, CTL, licence |
| IDEA-24 | An info message type, so good news ("autosave works again") is not amber like a warning | specified 2026-12-04 (P1-47: SHW-13 note, UI-99; MSG-01), approved by the owner 2026-12-04 | 1 (owner 2026-12-04) | IPC, UI |
| IDEA-25 | 2D rig overview from above: fixtures where they hang, select and see output there | done 2026-12-06 (P2-03 #374, `plan.md` PLN-01..18; PLB-01 #376, PLB-02 #377, PLB-03 #378); its look reworked in P2-04 (PLN-19..26) | 2, now (owner 2026-12-06) | PAT, UI, IPC |
| IDEA-26 | User pages (as in Onyx): own pages with a free layout of windows and widgets (show clock, …) next to fixed default workspaces | triaged | 2 (owner 2026-10-25) | UI, SHW, IPC |
| IDEA-27 | Fan in phase 1: spread a value over the selection order (moving heads above all) | specified 2026-10-25 (P1-20, PRG-56..62; VS2-35 done) | 1 | PRG, UI |
| IDEA-28 | Local AI assistant: a small model on the Mac, a chat window in the app that builds palettes, groups and more on request | triaged | 2, with IDEA-17 (owner 2026-10-25) | IPC, UI, new `assistant.md` |
| IDEA-29 | Serial fade steps: check the "fraction" more steps than Lightkey with an engine cue fade; cut frames to the highest patched channel only if they remain | new | 2, right after 1.0 (owner 2026-12-29) | OUT |
| IDEA-30 | Cross-platform UI, so the reference desk runs on Linux (HW-02) | triaged | 10, after the surface (owner 2026-10-25; phase renumbered 2026-11-01) | UI, IPC, daemon on Linux |
| IDEA-31 | Stream Deck + and Neo extras (dials, touch strip, touch keys, info screen; was VS7-08), for a volunteer who owns one | triaged | later (owner 2026-10-27) | CTL, app |
| IDEA-32 | Automatic mixing of extra emitters (White, Warm White, Amber, Lime, …) from the target colour, plus a colour-temperature view (Kelvin, CTO/CTB steps) | done (2026-10-28, VS2-44..46: #159, #160, #161) | 1 (owner 2026-10-28) | LIB, ENG, PRG, IPC, UI |
| IDEA-33 | The FX engine is still sparse; much more should go in later (owner 2026-10-29) | triaged; phases confirmed 2026-10-29; part 1 in spec P2-05 (2026-12-06); parts 2 and 3 in spec P2-06 (2026-12-07); part 4 in spec P2-07 (2026-12-08); part 5 in spec P2-08 (2026-12-08); part 6 in spec P2-09 (2026-12-08); part 7 in spec P2-10 (2026-12-09) | 2, in parts (owner 2026-10-29; part 7 after IDEA-25) | `effects.md`, ENG, PRG, CUE, PBK, IPC, UI |
| IDEA-34 | Multi-user support in the software | triaged | 3 (owner 2026-11-01) | ENG, PRG, IPC, UI, undo |
| IDEA-35 | Everyday gaps: actions an operator takes for granted that nobody wrote down (`docs/research/everyday-gaps.md`) | batch A done (v0.3.0); second review 2026-11-02 added A2, H, I, J; third review 2026-11-04 proposes K into the batches; batch C specified (P1-33); batch D specified (P1-36); batch E specified (P1-39) | 1, in order A2, H, B to G, I, J (owner 2026-11-02); H specified (P1-27) | PRG, CUE, PBK, PAT, LIB, SHW, CTL, IPC, UI |
| IDEA-36 | A refused number stays in its field: the field shows a value the engine does not hold (SPF-07 run, 2026-11-02) | REC-02 done (UI-52) | 1 (owner 2026-11-02) | UI |
| IDEA-37 | The app takes over when another engine goes away: today it stays offline (DEF-03 run, 2026-11-02) | specified 2026-12-04 (P1-47: REL-31; TKO-01), approved by the owner 2026-12-04 | 1 (owner 2026-12-04) | REL |
| IDEA-38 | Workspaces that are not on show leave the accessibility tree (FUN-01 run, 2026-11-03) | done (UI-81; CTR-10 #294) | 1 (owner 2026-11-11) | UI |
| IDEA-39 | Strips are cut off on a window with the Dock (FUN-01 run, 2026-11-03) | spec UI-63, build FIT-01 | 1 (owner 2026-11-07) | UI |
| IDEA-40 | A function's hint stays after it is disarmed (FUN-03 run, 2026-11-03) | spec P1-30 proposed (UI-50) | 1 (owner 2026-11-04) | UI |
| IDEA-41 | Our own 3D visualiser: a project of its own that runs standalone or inside CMDMX (owner 2026-11-04; amended 2026-12-10) | triaged; brief approved 2026-12-11 (`specs/visualiser-brief.md`, VIZ-01); V1 built (VZB-01..04); V2 built (VZB-05..08) but for the app menu (VZE-04); V3 spec VIS-26..36 (VIZ-04); V3 built (VZB-09..12): the stage by parts, drawn and saved next to the show, built by the assistant; V3b (IDEA-71, VIZ-05) built (VZB-13..15): placing by hand; V3c (IDEA-73, IDEA-75, VIZ-07) built (VZB-19, VZB-20): handles; V4 spec written (VIZ-06); next VIZ-08, then V4 | a track of its own beside phase 1, as phase 10 (owner 2026-12-11) | new `visualiser.md`, PAT, LIB, IPC, UI |
| IDEA-42 | A phone page the console serves on the network, with a login set in the console: walk the patch fixture by fixture, readdress, highlight to check | spec P1-34 approved (`remote.md` RMT-01..16); RMB-01, RMB-02 and RMB-03 done; parking on the phone with PRK-02 | 1 (owner 2026-11-06, before Christmas) | new `remote.md`, PAT, PRG, IPC, daemon |
| IDEA-43 | Park fixtures: the rig on paper is bigger than what hangs; a parked fixture leaves output, groups and selection, its programming kept | done (P1-35; PRK-01 #261, PRK-02 #262) | 1 (owner 2026-11-06) | PAT, PRG, GRM, IPC, UI |
| IDEA-44 | The live stripes on the fixture tiles step visibly during a fade or a fader move | done (IPC-58, IPC-59 at 25 a second; SEE-11 done) | 1 (owner 2026-11-07) | IPC, UI |
| IDEA-45 | A tracked value's source names the cue running now, not the cue it came from (SEE-09 run, 2026-11-07) | done (P1-44; SMV-01 #353) | 1 (owner 2026-12-01) | IPC, ENG, UI |
| IDEA-46 | Unfold a cue list or chase onto the faders: each cue on its own fader, edited there (Titan's Unfold) | done (P1-46; UNF-01 #363, UNF-02 #364) | 1, later, its own spec (picked 2026-12-03) | CUE, PBK, CTL, UI |
| IDEA-47 | A linked playback copy: the same cues on another handle, with its own times and options (Titan's Link) | triaged; out of batch D (owner decision 4, P1-36) | 2, right after 1.0 (owner 2026-12-29) | PBK, CUE, SHW |
| IDEA-48 | A BCF2000 behind a MIDI interface: fresh feedback after a power-cycle, the profile found without a name match, a way to reach slots 9 and up | specified 2026-12-04 (P1-47: CTL-77, CTL-78; MCU-01), approved by the owner 2026-12-04 | 1 (owner 2026-12-04) | CTL |
| IDEA-49 | Titan's Exchange Mapping screen: see and change how old attributes map to new ones on an exchange | triaged; out of batch E (owner decision 3, P1-39) | 2, right after 1.0 (owner 2026-12-29) | PAT, UI |
| IDEA-50 | Freeze an attribute of a fixture at the output | done (P1-45; XTR-01 #356, XTR-02 #356) | 1, later | PAT, ENG |
| IDEA-51 | Output curves per fixture and attribute | done (P1-45; XTR-01 #356, XTR-02 #356) | 1, later | PAT, ENG |
| IDEA-52 | Flip a moving head to its other yoke position | done (P1-45; XTR-03 #357) | 1, later | LIB, PRG |
| IDEA-53 | Lamp on/off and fixture macros through the control channel | done (P1-45; XTR-04 #358, XTR-05 #358) | 1, later | LIB, PRG, UI |
| IDEA-54 | RDM patching: discover and address fixtures on an RDM-enabled Art-Net node | built (P1-45; XTR-06 #359); XTR-07 (`tests/hardware/rdm.md`) | 1, later | OUT, PAT |
| IDEA-55 | Group buy of the desk's top panel, selling the extra panels to other builders | parked (owner, 2026-11-09) | 10, after HWB-07 | HW |
| IDEA-56 | A screen visit keeps each workspace window's view state (IDEA-38 run, 2026-11-11) | done (P1-44; SMV-02 #354) | 1 (owner 2026-12-01) | UI |
| IDEA-57 | The harness reviews its own PRs on GitHub, fixes what is safe and merges by itself where a mistake is cheap | specced and approved 2026-11-13 (`autoreview.md`); review and gate built; green auto-merge waits for the owner's `AUTOMERGE` switch (ARB-03 done) | 1 (owner 2026-11-13: also for this project, now) | ARV, TRK |
| IDEA-58 | Live touch visuals pixel-mapped over the whole rig, video in over NDI | triaged; phases confirmed 2026-12-03 | 2 late with IDEA-33 part 7, then 3 (owner 2026-12-03) | `effects.md`, PAT, OUT, IPC, UI |
| IDEA-59 | Colour layers that mix: a cyan and a magenta colour layer both seen on the output (SPR-02 run) | triaged; spec P2-11 (2026-12-09) | 2 (owner 2026-12-09) | `effects.md` (FX-62, 79) |
| IDEA-60 | Effect wheels for a pixel effect: angle, zoom and repeat instead of spread, phase and wings (PIX-03 run) | triaged; spec P2-11 (2026-12-09) | 2 (owner 2026-12-09) | `effects.md` (FX-17, 82, 90) |
| IDEA-61 | Fuller argument examples for the assistant's command list (MCP-03 run) | captured | 2 (proposed) | `assistant.md`, `ipc.md` |
| IDEA-62 | The Plan as a view of its own: large, torn off into its own window or onto a second screen | captured | 1 (owner 2026-12-09) | `plan.md` (PLN-10), `ui.md` (UI-88) |
| IDEA-63 | A pixel and media engine like Onyx DyLOS: zones on the plan, each a canvas with layers of content, mapped onto the fixtures | planned | 2, now (owner 2026-12-10); spec P2-14 | `zones.md`, ADR-015, `plan.md`, OUT, UI |
| IDEA-64 | One media library for stills, video and live sources: a window of its own with import, preview, remove, rename, replace, where each is used, and media that travels with the show | planned | 2, now (owner 2026-12-10); spec P2-15 | `zones.md` ZON-12, 18, `effects.md` FX-86, SHW, UI |
| IDEA-65 | Zones in 3D: a canvas that stands up (front or side view) or a volume, so movers on the stage floor and fixtures in the truss take different parts of the picture | done (P2-16, #432; ZDB-01..03) | 2 (owner 2026-12-10) | `zones.md` ZON-21..28, `plan.md` (z), ADR-015 |
| IDEA-66 | Built-in content for zones: a library of ready generators and looks (fire, water, metaballs, tunnels, bouncing shapes, gradients) shipped with CMDMX | captured | 2 late (proposed) | `zones.md` ZON-07, `media.md` |
| IDEA-67 | Filters on zone layers and a corrected mapping: blur, keying, edge, mirror, kaleidoscope, colour grading per layer; gamma, white balance and brightness per zone output | captured | 2 late (proposed) | `zones.md` ZON-04..06, ZON-10 |
| IDEA-68 | Zones that drive more than colour and dimmer: aim movers (pan and tilt), zoom, strobe or any attribute from the picture | captured | 3 (proposed) | `zones.md` ZON-10, ADR-015 |
| IDEA-69 | Large rigs: more compute (more cores, output processors or nodes on the network), redundancy (a backup engine that takes over) and the maturity to run a big show | captured | 5 or later (proposed) | ARCHITECTURE, daemon, OUT, ENG |
| IDEA-70 | Scribble strips on the desk, as on a Behringer X32: a small colour display above each fader with its legend, colour and state | triaged | 10, with the desk (owner 2026-12-11) | `hardware.md` (HW-05, 10, 11, 20), CTL |
| IDEA-71 | Pre-vis by hand in CMDMXVIZ: select a fixture or a stage part in the 3D window, drag it and type its numbers, so lamps are placed and the stage is built without the assistant | triaged; spec VIS-37..43 (VIZ-05); built (VZB-13..15) | CMDMXVIZ track, after V3, before V4 (owner 2026-12-11) | `visualiser.md` (V3 out of scope: no panel), PLN-01, PLN-33, IPC (`patch.place`) |
| IDEA-72 | Plots and paperwork for riggers from CMDMXVIZ: a top and front view with fixture symbols, numbers, addresses and truss names, and a fixture schedule, as PDF | triaged | CMDMXVIZ track, after V4 (owner 2026-12-11) | brief section 5 (plots ruled out at first), `visualiser.md`, SHW-25 (the show report) |
| IDEA-73 | Handles in CMDMXVIZ, as in Fusion or a slicer: arrows to move a fixture or part along one axis and rings to turn it, with rotation snapping to 90°, 45°, 22.5° | built (VZB-19, VZB-20); spec VIS-48..52 (VIZ-07) | CMDMXVIZ track, after V3b, before V4 (owner 2026-12-12) | `visualiser.md` V3b (VIS-38, 40; a rotate handle out of scope, question 7) |
| IDEA-74 | CMDMXVIZ's ambient light is too dark; make it adjustable | built (VZB-23, VZB-24); spec VIS-59..62 (VIZ-09) | CMDMXVIZ track, beside V4 (owner 2026-12-12) | `rig.rs` `AMBIENT` (300 cd/m², fixed), `visualiser.md` |
| IDEA-75 | A finer step for height in CMDMXVIZ: an ⌥-drag moves on the plan grid, 0.5 m in *Kerk*, too coarse for a height | built (VZB-19, VZB-20); spec VIS-51 (VIZ-07) | CMDMXVIZ track, with IDEA-73's handles in V3c (owner 2026-12-12) | VIS-38, PLN-02 (`plan_grid`) |
| IDEA-76 | Realistic beam falloff in CMDMXVIZ: a soft edge and a bright centre, so a wash looks like a wash and not every beam like a hard spot | built (VZB-21, VZB-22); spec VIS-53..58 (VIZ-08); VIS-57 with VZB-17 (V4) | CMDMXVIZ track, after V3c, before V4 (owner 2026-12-12) | VIS-10, 11, 36, 46 (V4's `Beam`), `rig.rs` (cone and pool) |
| IDEA-77 | Operate the console from a second Mac: the full app on Mac 2 drives Mac 1's engine live, output stays on Mac 1 | specced: `link.md` LNK-01..18 (P2-17, #494; approved 2026-12-13) | the release after the service candidate (owner 2026-12-13) | IPC-01 (loopback stays), RMT login code, REL-26, REL-31, AST-06 |
| IDEA-78 | A showcase show for the site and demos: a rig with a ground package and interesting fixtures (movers, washes, beams), looks in gel colours, for CMDMXVIZ screenshots | triaged | right after VZE-12, beside phase 1 (owner 2026-12-13); its screenshot replaces the site's (WEB-38) | WEB-38, VZB-16 (trusses as MVR stage objects), VZB-17 (GDTF bodies), PAT-53 (MVR import) |
| IDEA-79 | CMDMXVIZ's window: a sidebar of icons instead of the row of buttons, an inspector with a fixture's properties, numbers that say what they are | specced: `visualiser.md` VIS-63..66 (VIZ-10) | CMDMXVIZ track, next (owner 2026-12-13) | VIS-06, 40, 41, 60 (`ui.rs`) |
| IDEA-80 | CMDMXVIZ in two or four views, each its own type (Perspective, Top, Front, Back, Left, Right), as 3ds Max | specced: `visualiser.md` VIS-67..71 (VIZ-10) | CMDMXVIZ track, after IDEA-79 (owner 2026-12-13) | VIS-12, 34, 37..39, 48..51 (`camera.rs`, `edit.rs`) |
| IDEA-81 | CMDMXVIZ draws multi-cell fixtures as they are built: rings on a wash's or mover's lens, a grid, a line for a bar; cells from GDTF | specced: `visualiser.md` VIS-72..75 (VIZ-10) | CMDMXVIZ track, beside IDEA-79 (owner 2026-12-13) | VIS-08, 10, 46 (`rig.rs`, `gdtf.rs`) |
| IDEA-82 | Haze in CMDMXVIZ as a level the operator sets: beams that show only in haze, the air hazy, kept with the stage | specced: `visualiser.md` VIS-76..79 (VIZ-11); its look goes on in IDEA-85 (V3h) | CMDMXVIZ track, before V3f's builds (owner 2026-12-13) | VIS-11, 55, 59..61, 63 (`rig.rs` `BEAM_GAIN`) |
| IDEA-83 | Easy (volunteer) mode: a separate playback-only screen, on looks the LD defines, so non-experts can run the same show without being daunted | specced: `easy.md` EZY-01..19 (P2-18, #526; approved 2026-12-14) | 2 (owner 2026-12-14); usable at the first service (VS4-03) | UI, `playbacks.md`, `cuelists.md`, `showfile.md` |
| IDEA-84 | Before a spec is written, the harness judges whether field research is needed; if so, research agents report on how others solve it first | built (RSB-01); spec `research.md` RSC-01..09 | harness, now (owner, 2026-12-14) | RSC: the harness (`CLAUDE.md`), `docs/research/` |
| IDEA-85 | CMDMXVIZ's beams as convincing as Capture's: light in the haze, glowing lenses, colours that hold; research how the big tools do it, Bevy reconsidered | specced: `visualiser.md` VIS-80..85 (VIZ-12); research `specs/visualiser-beams.md`; V3j VIS-92..96 (VIZ-14), research `docs/research/beam-look.md`; V3k VIS-97..102, gobos, built (VIZ-15), research `docs/research/beam-gobos.md`; V3l VIS-103..108, beams cut by trusses, built (VIZ-16), research `docs/research/beam-trusses.md` | CMDMXVIZ track, now, before V3f's builds (owner 2026-12-14) | VIS-10, 11, 13, 53..56, 76..79 (`rig.rs`, `camera.rs`) |
| IDEA-86 | Placing parts in CMDMXVIZ feels vague (a click adds at once): navigation tools first, then a place button and a ghost to place with | specced: `visualiser.md` VIS-86..91 (VIZ-13; approved 2026-12-14); research `docs/research/visualiser-tools.md` | CMDMXVIZ track, now (owner 2026-12-14) | VIS-12, 37, 38, 41, 63, 69 (`ui.rs`, `window.rs`) |
| IDEA-87 | A presentation app of our own, as ProPresenter: songs, layouts, several screens, NDI, Blackmagic, corner pin and edge blend; runs fully without CMDMX, and together they form an ecosystem | triaged | a project of its own, [CMVERSE](https://github.com/Aottens/CMVERSE); builds after the first service (owner 2026-12-16) | its own repo; MED, CTL, TML, LNK and BRD as touch points |
| IDEA-88 | One brand for the ecosystem: a logo family and house style for Colourmotion, CMDMX, CMDMXVIZ and CMVERSE, research-led and without AI slop, for a new website and promo material | triaged; the gel book chosen 2026-12-18, its card mark and cuts 2026-12-19; brand book draft 1; the design work, brief and research moved to `Aottens/colourmotion` 2026-12-19 | design track; phase 7 around 1.0 (owner 2026-12-29) | BRD, WEB; CMVERSE; the desk (HWB) |
| IDEA-89 | Send the open show from one CMDMX to another over the network (home Mac to church Mac), in place of copying the file by hand | triaged | proposed: the release after 0.13.0, on top of the link (LNK) | SHW, LNK, IPC |
| IDEA-90 | Updates in the app: first a quiet notice when a newer release exists, later real auto-update (Sparkle) | triaged; phase 1 for the notice confirmed 2026-12-19 (owner); the Sparkle step waits for VS8-08 | 1 for the notice, after the Christmas build pause (owner 2026-12-19); Sparkle with the Apple Developer account | `release.md` (REL; Sparkle is *Out of scope* there), the app (`subprojects/app`), IDEA-20 |
| IDEA-91 | Built-in generative colour fields for zones (cosine palettes, noise, plasma, aurora, mesh gradients, swirl, liquid), computed in CMDMX and coloured from palettes and LEE gels | captured | 2 late (proposed, with IDEA-66) | `zones.md` ZON-18, `media.md`, PAL, CMDMXVIZ |
| IDEA-92 | An independent lighting designer tests every release candidate before its tag: a fresh agent with only a user's view (the manual, the app, CMDMXVIZ), a venue, a rig and a goal; where it gets stuck becomes a FIX row | built (LDB-01, LDB-02); spec `ld-review.md` LDR-01..21; LDB-03 | harness and tooling, used before each release from after Christmas 2026 (owner 2026-12-21); the Christmas build pause does not apply | `release.md` (REL-35), the skill `.claude/skills/ld/`, `check-tracking.py`, `tests/manual/runs/` |
| IDEA-93 | Say why a lamp stays dark: when the programmer opens a dimmer and a master, blackout, parking or Blind keeps it closed, CMDMX says which one, without a right-click | captured | 1, after 1.0 (proposed) | UI-57 and IPC-60 (`why` already knows it), GRM, PAT-30, the programmer |
| IDEA-94 | A hazer or smoke machine as a level of its own: 0 is always 0, a choice per machine whether blackout and the Grand Master reach it, perhaps one fader that holds all haze back | specced: `fixture-library.md` LIB-52..56, PAT-55, 56 (HAZ-01..03) | 1, after 0.14.0 | the profiles (LIB), PAT-54, ENG, GRM, PBK-17 (FIX-160) |
| IDEA-95 | A control surface held on a page of its own: the screen shows page 1 while the controller plays page 4, so two rows of faders are at hand at once | specified and approved 2026-12-23 (P1-48, `control-surfaces.md` CTL-79..87, IPC-79, UI-112, 113); SPG-01..03 | 1, after 1.0 (owner 2026-12-23) | CTL, IPC, UI, AST |
| IDEA-96 | The owner answers the few choices in a spec on a card on his phone instead of reading and approving the spec; a second Claude reads the text and he judges the result by what he sees | built (CHB-01); spec `choices.md` CHO-01..12; the trial CHB-02, CHB-03 | harness, now (owner, 2026-12-24) | CHO: the harness (`CLAUDE.md`), `check-tracking.py`; ARV-05 stays as it is |
| IDEA-97 | A release time on Flash: let the button go and the look fades out instead of dropping at once | triaged | 1, before 1.0 (owner 2026-12-24) | PBK, UI |
| IDEA-98 | Playbacks on buttons, without a fader: a window of buttons for looks, shapes and zones, and a Record in the Composer and the Effect window that says where a look goes | triaged | 1, before 1.0 proposed; the owner confirms | PBK, UI, ZON |
| IDEA-99 | An effects engine that explains itself: a moving drawing on top, three big controls, the rest behind tabs, and where it goes at the bottom | built (P1-49, `effects.md` FX-95..104); FXL-01..05 | 1, before 1.0 (owner 2026-12-26) | FX, UI |
| IDEA-100 | Effects that dip: a dimmer effect on its own fader that takes light away from what other faders give, instead of adding to it | built (P1-49, `effects.md` FX-105..112, SHW-54); DIP-01..03 | 1, before 1.0 (owner 2026-12-26) | FX, PBK, SHW |

### IDEA-01 — More USB-DMX interfaces (2026-10-17)
**Owner's intent:** the daemon now speaks only the ENTTEC Pro protocol; other interfaces must follow.
**Triage:**
- Phase 1 already covers every interface that speaks the ENTTEC Pro protocol (ENTTEC DMX USB Pro, Eurolite USB-DMX512 PRO, DMXking ultraDMX — see `enttec::KNOWN_PRODUCT_STRINGS`). Art-Net/sACN nodes cover network interfaces.
- The output model is already one node per interface, so a new driver is a new node type next to `serial_out.rs`; nothing to change now.
- Caution: "Open DMX"-style interfaces (a bare FTDI chip without its own processor) make the Mac generate the DMX timing itself. That is timing-sensitive on macOS and at odds with the show-proof rule; each such interface needs its own decision.
**Open questions:** which interfaces does the owner actually meet (church, rental, own stock)? Add them here by name and model.

### IDEA-02 — Colour picking in several colour models (2026-10-17)
**Owner's intent:** like ONYX, choose a colour as RGB, CMY(K), HSL, or by **LEE filter number** — older lighting techs know those numbers by heart.
**Triage:**
- Basic picker (RGB/CMY/HSI on the encoders) belongs in phase 1 with the programmer (P1-02).
- Gel numbers (LEE first; Rosco/GAM later) in phase 2: needs a gel library with a reliable colour per filter, and only looks right across fixture types with IDEA-03.
- Note: K (black) has no meaning in light; fixtures mix additively (RGB/RGBW/…) or subtractively (CMY). The picker offers CMY; "CMYK" is read as CMY.
**Open questions:** source and licence for the LEE colour data (LEE publishes transmission curves; ready-made RGB tables are often inaccurate). Which other gel ranges matter?
**Outcome (2026-10-28):** owner picked the gel part for phase 1 now (ONYX-style), after the Kelvin/CTO/CTB view (IDEA-32). Specified as P1-23: PRG-67..70, IPC-47, UI-32, PAL-33, approved by owner 2026-10-28 with the four questions as proposed (tungsten 3200 K; the owner asks LEE; test rows only until LEE answers; `Lee n` with the L key and the gel legend). What the research found:
- **Data:** each filter page on leefilters.com publishes CIE x, y and transmission Y for two sources, Tungsten (3200 K) and Daylight (Source C), plus the nominal mired shift; the spectral curve is in the page as 5 nm points from 405 to 700 nm only. LEE's own x, y come from its full measurement, so CMDMX uses those instead of recomputing from the truncated curve: no spectral maths and no CIE tables in the engine. No open gel dataset with a clear licence exists (the R package photobiologyFilters has seven LEE gels, digitised from plots).
- **Source: tungsten 3200 K.** A gel number means the colour it gives on a theatre lamp; ETC Eos (575 W HPL in a Source Four) and Hog use a tungsten reference too. On tungsten LEE 201 is a 5600 K daylight white, as lighting techs know it; on a daylight source it would be a deep blue. D65 (ADR-005's white) was the other candidate: it is "the gel on the fixture's white", but no tech knows the numbers that way.
- **CT agreement:** with LEE's tungsten x, y, every CT gel lands within 6 mired of 3200 K plus the PRG-66 step, except 204 Full CTO (15 mired: LEE's data says 2190 K, nominal +159 says 2120 K). PRG-66's ½, ¼, ⅛ CTO values match what LEE 205, 206, 223 do on tungsten (+79, +41, +26), not the +109, +64, +26 LEE prints for daylight. PRG-66 stays as approved.
- **Licence:** the pages say "Copyright Panavision" (LEE's owner); there is no licence for reuse, and a whole table of LEE's values is a database extraction (UK/EU database right), whatever the copyright status of single numbers. Proposed: the owner asks LEE/Panavision for written permission to ship number, name and tungsten x, y with attribution; tests use a handful of rows meanwhile; the full table lands when LEE says yes (VS2-50). If LEE says no: a user-supplied gel file instead (later idea).
- **Palettes** store only the colour; the gel is read back from it (PRG-69), so a palette shows its gel without the show file changing.

### IDEA-03 — Fixture colour calibration and matching (2026-10-17)
**Owner's intent:** with mixed (often Chinese) LED fixtures, one chosen colour (e.g. one LEE filter) must look the same on two different fixture types; fixtures must be calibratable against each other.
**Triage:** phase 2. Two layers:
- **Per fixture type:** the colour of each emitter (red, green, blue, white, …) as CIE coordinates. GDTF can describe emitters this way (ADR-004); for fixtures without good data a measurement or overlay value fills in.
- **Per fixture instance:** a trim per emitter, because two units of the same model also differ. Set by eye against a reference fixture, or measured with a colour meter.
- The engine then converts one target colour into the right emitter levels per fixture.
**Open questions:** does the owner have (or want) a colour meter, or is matching by eye enough? Is intensity matching (one fixture brighter than another) part of this too?

### IDEA-04 — Big programmed shows are the main use (2026-10-17)
**Owner's intent:** not only busking: cue lists and running whole shows; "very big shows" must be programmable. Busking must work but is not the main thing.
**Triage:** this changes the phase-1 goal in `PROJECT.md` and `specs/PRD.md` ("one evening of busking", cue lists with tracking in phase 3+). Proposal: phase 1 becomes "program and run a show": cue lists (Titan cue list behaviour: cues with fade/delay, go/back, link/follow) move into phase 1; busking (palettes on a grid, playbacks, fader modes) stays. Tracking is the open point — it is what makes big shows editable, and it is a large engine feature.
**What it touches now:** the playbacks spec (P1-04) and the show file; the engine merge already has priorities and playback states that cue lists build on.
**Outcome (2026-10-17):** owner: phase 1 is *programming* — set up the building blocks for any type of show; the focus moves to a robust programmer. `PROJECT.md` and `specs/PRD.md` updated: cue lists (no tracking) join phase 1, tracking goes to phase 2, cues store touched attributes only so tracking can follow. Provisional design target 16 universes / 500 fixtures / 1000 cues, owner to confirm.

### IDEA-05 — Timeline synced to Ableton (2026-10-17)
**Owner's intent:** a timeline that syncs to e.g. Ableton, so timecoded shows are easy to make by dragging presets onto it.
**Triage:** phase 3 (timelines are out of scope for now in `PROJECT.md`; "software first"). Sync options to choose later: MIDI Time Code or LTC (absolute time), MIDI clock or Ableton Link (tempo and beat, no absolute position). Builds on cue lists (IDEA-04) and palettes.
**Open questions:** sync to song position (timecode) or to the beat, or both?
**Research (2026-11-09):** the LG Lighting Smart 5 records running cues against an audio file, edits them on a waveform and plays shows from a list, with MIDI and LTC on the same recorder; a workflow to weigh when this idea is planned (`docs/research/smart5-console.md`). Phase unchanged.
**Owner's words (2026-12-16):** "Idee, timecode, dat wil ik er redelijk snel in hebben. LTC, maar ook een timeline dat je
zelf playback kan doen vanuit CMDMX."
**Read back by Claude, the same day:** one timeline per song or show, with cues, looks and presets put on it by dragging or
recorded live with Go while the music runs; two clocks for the same timeline: internal (CMDMX plays the audio file with
play, pause and seek, and shows its waveform) and LTC (the time comes in as an audio signal, from Ableton for example).
When LTC drops out it runs on briefly and then holds. The owner answered "Ja, spec starten".
**Phase:** 3 → 2 (owner, 2026-12-16; DECISIONS). It does not hold up the release for the first service.
**Answered:** the open question of 2026-10-17 (song position or beat): song position. Following Ableton's beat stays
IDEA-16, which no longer waits for or precedes this one: they share no code.
**Spec:** `timeline.md` TML-01..38 and ADR-016 (P2-20), every recommendation accepted by the owner the same day ("Akkoord, alle"); builds TLB-01..09 in `BACKLOG.md`;
field research in `docs/research/timecode-timeline.md`.

### IDEA-06 — Own web remote with a password (2026-10-17)
**Owner's intent:** in the church a TouchOSC layout on an old iPad mini in another room is the remote today. Rather: our own web app, usable by anyone on the network who has the password, from an iPad or the browser on the Mac there. Hardware control (BCF2000 or similar) in the church is wanted too.
**Triage:** phase 2. It reuses the WebSocket contract (`ipc.md`); it needs a LAN listener, a password/session and a touch-friendly page. For the phase-1 finish line (replace Lightkey) the existing TouchOSC layout can keep working through the OSC schema that phase 1 already has (CTL, P1-05) — so the remote is not lost when Lightkey goes. The BCF2000 is phase 1 already (VS1-07, MCU driver).
**Open questions:** which controls does the TouchOSC layout have today (faders, cue Go, presets)? That defines the OSC schema in P1-05. (Asked again as question 8 of `control-surfaces.md`; custom-address Learn, CTL-38, keeps the layout unchanged. 2026-10-24: the owner chose a new layout made for ColourmotionDMX instead, VS4-04.)
**Planned (2026-12-16):** the owner picked "webremote op iPad" as the next spec for 0.13.0. The patch page on the phone
(RMT-01..16, IDEA-42) was the first slice. The second, `remote.md` RMT-17..33 (P2-19), is the show's Easy view (IDEA-83)
in a browser, behind a password of its own; builds WRB-01..05 in `BACKLOG.md`, field research in
`docs/research/web-remote.md`. The iPad is an iPad mini 1 on iOS 9.3.5 (VS4-04 run), so the page is written for that.
**Later, not specced:** a page for the LD with playback pages, faders and the cue list; until then TouchOSC does that.

### Decision these ideas force now
IDEA-02 and IDEA-03 only work if palettes and cues store a colour as a **target colour** (device-independent) and not as raw DMX channel values. The palettes spec (P1-03) and the show file fix that format, so this decision must come **before** P1-03, otherwise phase 2 means rewriting palettes and show files. → `BACKLOG.md` P1-07.

### IDEA-07 — Double-click a wheel to clear that attribute (2026-10-17, VS2-14 run)
**Owner's intent:** turning White back to 0 % still leaves "White 0 %" in the programmer, so it
would record as a value. Often you want the attribute *out* of the programmer instead, so it
shows through from the playbacks again. Double-clicking the wheel (or the parameter) should do that.
**Triage:**
- The engine side already exists as a concept: PRG-27 **Off** removes touched values by attribute
  group mask (VS2-05, not built yet). This idea is the same action for one attribute of the
  targets, plus a quick gesture in the app.
- Proposed: a PRG criterion "Off for one attribute" next to PRG-27 (`programmer.off {attribute}`
  over IPC), built with VS2-05; double-click on a wheel in the app sends it. The BCF2000 and
  later remotes get their own gesture (e.g. Off + touch the encoder, as consoles do).
- Touches nothing built so far; the Colour wheels (Hue/Saturation/Red/…) would take Colour out
  as a whole, since it is one value (ADR-005).
**Owner decisions (2026-10-17):** phase 1, built with VS2-05. The double-click is on the wheel's
**name** only, not on the wheel itself, so a drag can never trigger it ("safe, but functional").
Clears the attribute for all targets, as wheels act on all targets. The PRG criterion is written
at the start of VS2-05.

### IDEA-08 — Browse the library by manufacturer, then model (2026-10-17, VS2-12 run)
**Owner's intent:** in the Patch screen's Add panel, picking a fixture by search alone is sometimes
awkward; browsing manufacturer → model must be possible too.
**Triage:**
- Proposed phase 1 (the patch screen is phase 1). Needs one LIB criterion: a manufacturer list
  and the models of one manufacturer over IPC (e.g. `library.manufacturers`,
  `library.models {manufacturer}`), answered in the client thread like `library.search`
  (LIB-14); the app shows two columns next to the search field.
- Touches now: `cmdmx-core::library::Index` (already keyed by manufacturer + model), the daemon's
  library requests, the Add panel.
**Outcome (2026-10-17):** owner: phase 1. Spec task P1-14 in `BACKLOG.md`.
**Note (UX-02a run, 2026-10-17):** the owner is not yet sure about the search field plus result list
itself; P1-14 should rethink the whole Add panel (browse columns, search, picking a mode), ideally
with a quick sketch first.
**Specified (2026-10-23, P1-14):** LIB-19..22, IPC-35..36; build tasks VS2-23 and VS2-25.

### IDEA-09 — Multi-select in the patch table (2026-10-17, VS2-12 run)
**Owner's intent:** select several rows in the patch table and edit them at once.
**Triage:**
- Proposed phase 1. `patch.remove {ids}` already takes many; move, renumber and change mode of a
  range need PAT criteria for what "at once" means (e.g. renumber 1221–1226 from 1301 keeps the
  order; move a range back to back from one start address, checked as a whole like PAT-02;
  change mode for all, refused as a whole if one does not fit).
- Touches now: the PAT-09 commands (new multi-fixture forms or a new command), the Patch screen's
  Selected panel.
**Outcome (2026-10-17):** owner: phase 1, every edit on a range — remove, move, renumber, change
mode and name (numbered, e.g. "Par 1…6"). Spec task P1-15 in `BACKLOG.md`.
**Specified (2026-10-24, P1-15):** PAT-19..25, IPC-40; build tasks VS2-27 and VS2-28.
**Done (2026-10-24):** engine VS2-27 (#94), app VS2-28 (#96); run `tests/manual/runs/2026-10-24-VS2-28.md`.

### IDEA-10 — Output lamps on fixture buttons (2026-10-17, UX-02.0)
**Owner's intent:** the sketch's coloured strip on each fixture cell, showing what the fixture
outputs right now (intensity × colour), so the screen shows the stage at a glance.
**Triage:**
- Proposed: later in phase 1, after UX-02d. Needs an IPC addition: each fixture's output colour
  and intensity, sent a few times a second (not every tick) and only for changed fixtures, so the
  tick stays cheap.
- Touches now: only a disabled stripe on the fixture cells (UI-11).
- FXB-06 run (2026-10-29): FX-41 (the fixture tiles show a chase run) waits for this; the run
  judged effects on a stage view Claude drew from the Art-Net frames.
**Open questions:** the owner confirms the phase. Batch C (P1-33, 2026-11-05) takes it as C3: UI-60 on the feed of IPC-58.

### IDEA-11 — Tap a selected group again to deselect it (2026-10-17, UX-02a run)
**Owner's intent:** clicking the group you just selected a second time should deselect it, as a
fixture tap already does (PRG-01).
**Triage:**
- Proposed phase 1, a small engine task. Amend PRG-02: selecting a group whose fixtures are all
  in the selection removes them from it (the rest of the selection keeps its order). With only
  some of them selected, the tap appends the missing ones, as today. Titan's group buttons
  behave like this.
- Touches now: `cmdmx-core::programmer` (`select_group`), one scenario/unit test, no IPC change
  (`programmer.select_group` stays), and the Groups window shows it through the existing
  selection state.
**Outcome (2026-10-17):** owner: phase 1. Task VS2-15 in `BACKLOG.md`.

### IDEA-12 — Command history with the arrow keys (2026-10-17, UX-02b run)
**Owner's intent:** as in a terminal, Up recalls the previous command on the command line ("nice to
have").
**Triage:**
- Proposed phase 1, built with UX-02c (the token command line and Mac keys): Up and Down step
  through the commands sent in this session, app-side only (no engine change; history is not
  part of the show). Needs one UI criterion next to UI-19.
**Outcome (2026-10-17):** owner: phase 1, built with UX-02c. Open: keep the history across app restarts or
only per session (decided when UI-19 is amended at the start of UX-02c).
**Done (2026-10-18):** UI-27 with UX-02c; history kept across app restarts (owner).

### IDEA-13 — Easy editing of wheel and slot names (2026-10-18, VS2-13)
**Owner's intent:** slot names (colour wheel, gobo, prism, programs) must exist on every fixture,
also ones built from a channel list, and editing them has to be user-friendly; ONYX does this
well (owner does not remember how Avolites does it).
**Triage:**
- Proposed phase 1, with P1-14 (library browsing and the Add panel rethink): a slot editor in
  the profile editor (LIB-12): per channel a list of ranges (from–to DMX, name, optional colour
  or gobo picture), with a split/merge of ranges and a live DMX test on the selected fixture.
  Look at ONYX's fixture editor and Titan's Fixture Tools/Personality Builder before the spec.
- Touches now: nothing. The church Phantom 25 and Fuze 75S (PAT-16) are patched with plain
  wheel channels; their slot data is in the Lightkey show and can be filled in once this exists.
- Open questions: take the slots from the Lightkey show automatically (a Lightkey profile
  importer) or enter them by hand in the editor.
**Outcome (2026-10-18):** owner: phase 1, with P1-14. Same editor: attribute defaults must be
settable there too (owner, VS2-13 review: the church movers start at Pan/Tilt 0, the owner wants
to set e.g. 0.5 per fixture type; LIB-12 already allows editing defaults, the editor is missing).
**Specified (2026-10-23, P1-14):** LIB-23..27, IPC-37..39 (slots per channel, not ONYX's linked
wheels; slots typed by hand, a Lightkey importer stays open); build tasks VS2-24 and VS2-26.

### IDEA-14 — Icon library for legends, plus a user folder with own drawings (2026-10-18, VS2-13 run)
**Owner's intent:** playbacks, cues, palettes, groups and the like carry pictures, as on Titan
(legend pictures). The difference: ColourmotionDMX ships its own tight, consistent icon
library that can already show most things (colours, positions, gobos, effects, fixture types,
moments in a service), plus a user folder with icons the user draws themselves.
**Triage:**
- Proposed phase 1 for the library and picking it (an `icon` id on each legend, next to the
  text, in the show file); a built-in icon set drawn in one style (SF Symbols-like line icons,
  licence checked); assign from a picker in the app; palettes and playbacks show them on their
  buttons. Specified with P1-03 (palettes) and P1-04 (playbacks), as UI + SHW criteria.
- Proposed phase 2 for the user folder with an icon editor (draw in the app, stored as SVG in
  `~/Library/Application Support/ColourmotionDMX/icons/`, referenced by id and copied into the
  show like profiles, ADR-006 decision 5, so a show travels with its icons).
- Touches now: nothing; the show file schema gets an optional `icon` field when the first
  legend criterion lands (SHW-04 migration not needed for an optional field).
**Outcome (2026-10-18):** owner: phase split as proposed (library + picker in phase 1 with
P1-03/P1-04; user folder in phase 2). The user folder starts with importing SVG/PNG; drawing in
the app comes after that. Automatic icons as on Titan: a colour palette shows its colour, a
position palette its pan/tilt, unless an icon is picked.

### IDEA-15 — More selection orders and patterns: random, 1 in 3, … (2026-10-18, P1-03)
**Owner's intent:** more ways to order and split a selection than Odd/Even: random order, every
third fixture ("1 in 3"), and further options; ONYX has this, as far as the owner remembers.
**Triage:**
- Proposed phase 2, next to Fan/Align (`PROJECT.md`), where selection order matters most
  (fans, overlap, chases across fixtures).
- Touches now: little. The engine already splits a selection into *n* stages (PRG-05,
  `programmer.pattern {"stages": n}`), so "1 in 3" is only a UI control away; the UI shows
  Odd/Even alone. Palette overlap (PAL-14) follows the target order, so a reordered selection
  will stagger palettes too.
- Look at ONYX (selection tools) and Titan (*Select If*, *Shuffle Selection*, pattern select)
  before the spec. Candidate orders: reverse, random/shuffle (a seed kept in the selection, so
  the engine stays deterministic, ENG-11), inside-out, outside-in; patterns: 1 in *n* with an
  offset, blocks of *n*.
- Open questions: is "1 in 3" wanted earlier than phase 2 (it would be a small UI-only task);
  does random reshuffle on every press or stay until the selection changes?
**Outcome (2026-10-18):** owner: phase 2, "1 in 3" included. Random reshuffles on every press
(each press takes a new seed, so the same actions still give the same result, ENG-11).
**Outcome (2026-10-29):** owner picked selection orders as the next feature after the FX generator,
"but more than I had in the idea". Researched in `docs/research/selection-orders.md` (Titan, grandMA3
MAtricks, Onyx grouping tools) and specified as P2-02 (approved by the owner 2026-10-29, the four decisions as proposed):
- **Order and grid are two things.** Order tools permute the selection: Reverse, Shuffle (a seeded
  permutation, new every press), Sort, Revert (Onyx, Titan's Random Order). The grid gives items
  shared positions with the FX generator's own function (FX-07): wings, groups, blocks, plus a flip
  for Inside out (MA3 MAtricks). Onyx's Every / Block / Divide / Mirror and Titan's `2 In 6` are
  shortcuts onto it: Odd/Even, 1 in *n*, *n* in *m*, Blocks *n*, Divide *n*, Outside in, Inside out.
- **One set of positions for everything that spreads:** Next/Previous step stage by stage; Fan,
  a new effect, palette overlap and cue overlap read the same positions. All ends the stage and keeps
  the grid, so Fan and effects run across the stages (odd against even; Onyx's Fan/FX toggle).
- **Stored order:** a group keeps its order and its grid; a cue keeps each item's position, so its
  overlap replays the recorded order (Titan); a fixture-order editor for cues, with shared step
  numbers (Titan *Fixture Order*); an effect's members keep their order, with Reverse/Shuffle/Sort
  on a running entry.
- **Later:** MA3's Width, Shift, X/Y/Z axes and From/To layers, a MAtricks pool; Titan's 2D Direction
  (with IDEA-25); a keypad pattern syntax; Select If.
Criteria: `programmer.md` PRG-71..84 (PRG-05/06 amended), `ipc.md` IPC-48, `ui.md` UI-33/34,
`effects.md` FX-45 (FX-06, 07, 14, 38 amended), PAL-14 and PBK-15 amended; build rows SEL-01..07.

### IDEA-16 — BPM masters follow Ableton, with subdivisions and multiples (2026-10-21, P1-08)
**Owner's intent:** besides Tap and typing, a BPM master can sync to Ableton and run chases at
subdivisions or multiples of Ableton's tempo ("isn't that a sick new feature?").
**Triage:**
- Proposed phase 2 (busking depth), before the Ableton timeline of IDEA-05 (phase 3; phase 2 since 2026-12-16), which
  needs the same link. Owner to confirm or pull it into phase 1.
- Touches now: only the shape of the BPM master. `cuelists.md` CUE-35 gives it a tempo set by
  Tap or typing plus a multiplier (/4 … ×4); a sync source would be a third way to set that
  tempo, so nothing has to be redone. No criteria until its phase is planned.
- Two ways in: **Ableton Link** (tempo *and* beat phase over the network, so chase steps can land
  on Ableton's beat; also used by Traktor, Rekordbox and many apps) or **MIDI clock** (24 pulses
  per beat over CoreMIDI/IAC, tempo only, no phase; the daemon gets MIDI anyway for CTL).
- Open questions: Link's SDK is C++ and dual-licensed GPLv2+ or proprietary (check before
  choosing), so with Link the open licence question (MIT or GPL-3.0, `BACKLOG.md`) leans to GPL;
  MIDI clock has no such tie. Should a chase step on the beat (phase), or only follow the tempo?
**Outcome (2026-10-21):** owner: phase 2.

### IDEA-17 — MCP server: build shows with an AI assistant (2026-10-21, VS3-05 run)
**Owner's intent:** an MCP (Model Context Protocol) server in ColourmotionDMX, so an assistant
such as Claude can build shows smartly: patch, groups, palettes, cues and cue lists by asking,
on the same engine the operator uses ("that is new, we must have it").
**Triage:**
- Proposed phase 2 (once the phase-1 programming model is stable); owner to confirm or pull it
  forward.
- Touches now: only the IPC contract. Every `ipc.md` command is already a natural MCP tool and
  the snapshot a natural resource, so the MCP server can be a small separate client of the same
  WebSocket JSON (ADR-002, like the remotes of IDEA-06), with no change to the engine. Until its
  phase the one requirement is to keep every command in `ipc.md` complete and documented, as
  now. No criteria until its phase is planned.
- Show-proof: it goes through the same refusals and warnings as the app; it must never stop the
  tick, and must not change live output during a show without the operator (a blind / prepare
  mode, or a confirm in the app); loopback only as IPC-01/02, authentication with IDEA-06.
- Open questions: what should it do first (build a service list from a running order, palettes
  for a patched rig, import a Lightkey or other show, explain what is on stage)? Blind only or
  also live? Its own binary (stdio MCP, Rust or Swift) or inside the daemon? Which clients
  (Claude Desktop, Claude Code, others)?
**Outcome (2026-10-21):** owner: phase 2; details later.
**Picked (2026-12-09):** as P2-12, so the Christmas show can be programmed by asking (`assistant.md` AST-01..09;
`BACKLOG.md`); the local model of IDEA-28 follows after its spike.

### IDEA-18 — The best FX generator on the market (2026-10-22)
**Owner's intent:** the effects (shape) generator must become the best in the market. Moving
from Titan to ONYX was a disappointment: getting a good result there was hard work. Here it has
to be intuitive and fast, and easily give a professional result. How is not clear yet, but it
must be taken along in everything we build. The owner wants to invest heavily in it.
**Triage:**
- Phase 2 already holds the "shape generator" (`PROJECT.md`); this idea makes it a **flagship**
  of phase 2, not a checkbox, and asks phase 1 not to block it.
- Before any spec: a design study. Compare Titan (shapes: pick a shape, size/speed/spread on
  the encoders, per attribute group), ONYX (FX engine, where the pain was), grandMA3 (phasers:
  steps as keyframes, powerful but abstract) and ChamSys/Hog (FX palettes). Write down what
  made Titan quick and ONYX slow, then sketch the UI before criteria (as with P1-14).
- Directions to weigh: start from a result, not a waveform (a gallery of ready looks with a
  live preview on the fixture buttons, IDEA-10); a few big controls (size, speed, spread,
  direction) on the encoders and BCF2000; spread follows the selection order (IDEA-15: odd/even,
  1 in 3, random, inside-out); speed locks to a BPM master (CUE-35, IDEA-16); effects as
  palettes and in cues; effects relative to the base value (circle around a position palette)
  or absolute.
- **What it touches now** (phase 1 must leave room, no FX code yet):
  - *Engine merge:* an effect is mostly a *relative offset* on top of the value from the
    programmer/cues, evaluated from the tick time (deterministic, ENG-11). The merge needs a
    place for that layer; adding it later should not mean redoing `engine-merge.md`.
  - *Cues and palettes:* they will have to store effect references next to attribute values.
    Show schema 4 just landed; an optional field later needs no migration, but the shape of a
    cue's contents should allow it.
  - *Fixture library:* the FX attribute group already exists (IPCGBES-FX); built-in fixture
    macros on a channel are a different thing from generated effects.
**Open questions:**
- What exactly made ONYX hard: too many parameters, unclear spread/phase, no preview, effects
  that would not combine with cues, something else? And what did Titan do right?
- Pull a small first version into phase 1 (a few shapes: dimmer chase, colour, pan/tilt circle;
  size/speed/spread), or keep it all in phase 2 and only guard the engine shape now?
- Fix the two engine points above (relative layer in the merge, room for effects in cues) now
  as a decision in `BACKLOG.md`, before cue playback is built on the merge?
**Outcome (2026-10-22):** owner: fix the two engine points now → `BACKLOG.md` P1-17 (ADR-007). Cue playback (VS3-03..05)
was already built by then, so the ADR also checks it against the relative layer.
The phase and a possible small first version in phase 1 are still open.
ADR-007 approved (owner, 2026-10-22): `engine-merge.md` ENG-14..19 and an optional effect reference in cue
and palette contents.
**Outcome (2026-10-29):** owner picked the FX generator as the next feature (phase 2 starts
here). Specified as P2-01: ADR-011 (an effect is an *entry*: shape + parameters + ordered members,
owned by the programmer, a cue or a palette; it amends where ADR-007's effect reference lives)
and `effects.md` FX-01..44, with build rows FXB-01..06. What the design study settled:
- **Start from a result.** A gallery of fourteen looks (Dimmer chase, Circle, Rainbow wave, …)
  with good defaults runs at once on the selection; Size, Speed and Spread are the three big
  controls on screen and encoders (Titan's speed); raw shapes are behind a *Looks | Shapes*
  switch. ONYX's page of parameters before anything moves is what to avoid.
- **Relative by default** (a circle around the cue's position, Titan), **absolute for dimmer
  waves and colour shapes** (a dimmer chase on a dark rig still runs: Titan's beginner trap).
- **One effect per attribute** (ENG-15); a Path covers Pan + Tilt together.
- **Spread over the selection order** with grandMA3's wings, groups and blocks; "1 in 3" from
  IDEA-15 is groups 3. Random member order stays with IDEA-15.
- **Tempo** from the chase speed sources (Free, BPM masters with Tap, Rate masters); Ableton
  Link / MIDI clock (IDEA-16) later as a BPM master source.
- **Colour** on the one target colour (ADR-005): Rainbow, Hue shift, Colour mix over 2–8
  colours; auto-mix (ADR-010) runs after the effect, so it needs nothing new.
- **Later:** user key-frame shapes, layered effects, size masters, the pixel mapper.

Approved by the owner 2026-10-29 with the four decisions as proposed. The owner: "not like ONYX,
which I find not user-friendly"; which ONYX pain mattered most is still to hear, and each FXB
run checks the result against it.

### IDEA-19 — Rebrand to CMDMX (2026-10-22)
**Owner's intent:** rename the product to CMDMX, written in all caps.
**Triage:**
- The crates are already `cmdmx-*`, so the code barely changes. What changes: the app name and
  bundle (`scripts/bundle-app.sh`, `Info.plist`, window titles), README, PROJECT.md, the docs,
  the GitHub repo name (`Aottens/ColourmotionDMX` → e.g. `Aottens/CMDMX`; GitHub redirects the
  old URL) and the local folder.
- Cheap now, more expensive with every PR. One small task, no criteria needed beyond "no user-
  visible ColourmotionDMX left".
**Open questions:**
- Does "Colourmotion" stay as the maker's name ("CMDMX by Colourmotion"), or go away completely?
- Rename the GitHub repo and the bundle id (`…colourmotiondmx` → `…cmdmx`) too? An existing show
  file / settings folder then moves: fine now, there are no users yet.
- Check the name is free: a quick search for existing "CMDMX" products and domains
  (cmdmx.com / .app / .nl) before the website is built on it.
**Owner's answer (2026-10-22):** the brand is **"CMDMX by Colourmotion"**. CMDMX is the product
name; Colourmotion stays as the maker.
**Timing (owner, 2026-10-22):** the rebrand runs as its own task right **after VS6** (multi-universe
output, VS6-01..03) is done, not before.

### IDEA-20 — Website to download CMDMX (2026-10-22)
**Owner's intent:** a website that becomes the place where you download the tool.
**Triage:**
- Needs a release to download: a signed and **notarized** `.app` (or `.dmg`). Without
  notarization macOS Gatekeeper blocks the download for normal users. That takes an Apple
  Developer account (€99/year) and a signing step in `scripts/bundle-app.sh` / CI.
- Small static site (download button, screenshots, what it does, price, docs link). Hosting can
  be GitHub Pages or similar; downloads from GitHub Releases. Updates in the app (Sparkle)
  come later.
- Fits at the end of phase 1, when there is a first release worth downloading. The site itself
  can be a separate subproject (`subprojects/website/`).
**Open questions:**
- Domain name (follows IDEA-19).
- Dutch, English or both? (The audience beyond the church is international.)
- When: placeholder page now ("coming soon") or only with the first release?

### IDEA-21 — Paid: 1 universe free, more costs a little (2026-10-22)
**Owner's intent:** the tool is paid after all. One universe is free; more universes cost
money. Not much, but something.
**Triage:**
- **Conflicts with what is written now:** `PROJECT.md` lists "any licensing dongle or paywall"
  as out of scope, and README/PROJECT call the project open-source. Both change if this is
  accepted.
- **Forces a decision now (licence).** The open question "MIT or GPL-3.0" is no longer the right
  question. With MIT or GPL anyone may remove the universe limit and redistribute it. Options:
  1. *Source-available* (e.g. PolyForm Noncommercial / Business Source Licence / Fair Source):
     code stays public on GitHub, but using more than one universe needs a paid licence.
  2. *Open source + paid builds*: GPL code, the limit only in the official download; whoever
     builds it themselves gets everything. Honest, but the limit is a courtesy.
  3. *Closed source*: the repo goes private.
- **Forces a decision now (engine shape).** Multi-universe output (VS6) is being built right now.
  The limit should sit in **one** place: the daemon counts active output universes and refuses
  more than the licence allows, as a warning in the UI. Core stays pure (licence state comes in
  as a value).
- **Show-proof:** a licence check may never stop output during a show. A missing, broken or
  expired licence only blocks *patching/enabling* an extra universe; universes that are running
  keep running. The check works offline (a signed licence key checked locally, Ed25519); no
  internet needed at the venue.
- Selling: a "merchant of record" (Paddle, Lemon Squeezy) handles payment, EU VAT and licence
  keys; the site from IDEA-20 links to it. Pricing: a one-off price per universe count, or tiers
  (e.g. 1 free / 4 / unlimited).
**Open questions:**
- Licence model: 1, 2 or 3 above?
- Tiers and price (per extra universe, or fixed tiers; one-off or with paid major updates)?
- Does the church get a free full licence?
- Is "universe" the counter: what about Art-Net/sACN output the engine sends to several nodes
  (does the same universe sent to two nodes count once)?
**Owner's answers (2026-10-22):**
- Licence model: still open, the owner is thinking about it.
- **Licence decided (2026-12-20):** GPL-3.0-or-later with an additional permission for NDI and Blackmagic (option 2: open
  source + paid builds, `DECISIONS.md`). The paid model, tiers and price stay open; outside contributions need a
  contributor agreement first (`BACKLOG.md`, open questions).
- The **only** limit is the universe count. No features are held back: the free version is the
  full pro tool on one universe. Many churches and small venues are fully served by that; you pay
  only when you really need more.
- Avolites: CMDMX follows Titan's *behaviour* with its own code, which is not infringement.
  Still to keep in mind for the website: "Avolites" and "Titan" are trademarks. A descriptive
  mention ("works the way Titan users expect") is fine; no logos, no look-alike branding, and
  no copied manual text or screenshots.

### IDEA-22 — Stream Deck natively compatible (2026-10-23)
**Owner's intent:** make Elgato Stream Decks work natively with CMDMX: link a Stream Deck to
playbacks in an intuitive way, straight from the software.
**Triage:** late phase 1, after VS7-04 (owner, 2026-10-23; spec task P1-19), as a surface profile on the general control layer
(`control-surfaces.md`, CTL). A Stream Deck is not MIDI: it is a USB HID device with an LCD per
key (Stream Deck+ also has dials and a touch strip). Two routes:
1. **Native HID in the daemon** (`hidapi`): CMDMX drives the keys itself, draws each key image
   (playback legend, icon, halo colour, level bar, active/flash state), follows pages; no Elgato
   app needed, but the Elgato app must not hold the device at the same time.
2. **An Elgato Stream Deck plugin** (Elgato SDK) that talks to CMDMX over OSC (CTL-36) or IPC:
   lives next to other Stream Deck actions, needs the Elgato app running.
"Intuitive": in the app, drag a playback (or Go, page, a palette) onto a key of an on-screen
Stream Deck, or Learn by pressing the key (CTL-25); a key follows its handle like a fader does
(CTL-21).
**What it touches now:** nothing forced. The CTL action catalogue already fits (`upper`/`lower`,
`go`, `page`, `palette` …); route 1 adds a feedback kind "key image" (legend, colour, state) to
CTL-17 and one dependency (`hidapi`) in the daemon when its phase comes.
**Open questions:**
- Route 1 (native, no Elgato app), route 2 (plugin), or both?
- Which models: Stream Deck (15), Mini, XL, Stream Deck+ (dials for wheels/levels), Neo?
- What a playback key does by default: Go, Flash or Swop (as the handle's buttons, CUE-25)?

**Specified 2026-10-25 (P1-19):** route 1, native HID from the daemon (ADR-009); all models as a
table; a playback key is its handle's `upper` button; CTL-44..58, build tasks VS7-05..08.

### IDEA-23 — Open-hardware desk for the maker community (2026-10-23)
**Owner's intent:** CMDMX becomes a lighting desk for the maker community. The software stays
1 universe free, more for a small fee (IDEA-21). Next to it, open build plans so anyone can
build a real, full-size desk: two 15" touch screens, playback faders under them, the needed
keys, a flight case design, and show-proof. A ~€1000–2500 build would beat desks that cost
many times more.
**Triage:**
- **The engine does not change.** Under "control is general MIDI + OSC" (CTL, VS7) the desk
  surface is one more controller profile, like the BCF2000: a microcontroller (Teensy 4.1 /
  RP2040) reads faders, keys and encoders and shows up as a USB-MIDI device. Fader count stays
  configuration (`faders_per_page`).
- **Build path in steps:** (1) the surface as a USB-MIDI box on today's Mac app; (2) Mac mini
  plus two screens in an enclosure = a full desk on the current software; (3) a Linux/ARM build
  (Pi 5, RK3588, N100) for a cheaper, Apple-free desk.
- **Step 3 needs a cross-platform UI.** The engine already builds on Linux; the UI is SwiftUI.
  The UI talks to the daemon over WebSocket and holds no lighting logic, so it is a rewrite of
  the screens, not of the console. `PROJECT.md` lists "Windows/Linux UI" out of scope; that
  changes if step 3 is accepted. For makers a Linux build is the natural target.
- **Licence gets a hardware axis.** Plans (PCB, firmware, CAD, BOM, build guide) need their
  own licence, e.g. CERN-OHL-S/W or CC BY-SA, separate from the software choice in IDEA-21.
  Not forced now.
- **Show-proof hardware:** no SD card (NVMe), read-only root filesystem, locking power
  (PowerCON/IEC lock) and a small UPS or supercap, locking USB/Ethernet (etherCON), a firmware
  watchdog, and the surface failing safe: if the UI crashes, the daemon keeps output alive
  (already the rule), and a lost surface never changes levels.
- **Flight case:** parametric design around the desk (standard case hardware, birch ply with
  aluminium extrusion), published as drawings a case maker or a maker can build from.
- **Repo shape:** a `subprojects/hardware/` (KiCad PCB, firmware, enclosure and case CAD, BOM,
  build guide), hosted on the IDEA-20 website. Hardware tasks ship with owner-only checklists
  (gate 3).
**Open questions:**
- Step 3 at all: Mac mini only, or a Linux/ARM build with a cross-platform UI?
- Layout: how many playback faders and keys per fader, encoders, keypad (closer to Titan
  Mobile or Tiger Touch)?
- Motorised faders (clean page changes, ~€15–25 each) or pickup/catch on plain faders?
- DMX XLR outputs built in (RS485 on the surface MCU) or Ethernet/Art-Net only plus a USB
  interface?
- Plans only, or also sell kits/PCBs later?
- Hardware licence (CERN-OHL-S, CERN-OHL-W, CC BY-SA)?
**Owner's answer (2026-10-23):** phase 3 becomes the hardware phase; IDEA-23 goes there.
**Research (2026-10-23):** candidate parts, sample BOMs and open questions in `docs/research/hardware-desk.md`; §5a records the owner's modular fader-strip boards (2 faders per JLCPCB board on a bus to one main controller).
**Owner's answer (2026-10-25):** phase 3 starts now as a parallel track beside phase 1 (DECISIONS); `subprojects/hardware/`, first task HW-01 (the open questions, then `hardware.md`).
**Specified (2026-10-25, HW-01):** the owner answered the eleven questions (`hardware.md`, *Owner decisions*): a Tiger Touch II-size desk with one touch screen, Linux reference compute (IDEA-30), 10 motorised playback + 10 preset faders, four optical wheels, four isolated DMX ports, CERN-OHL-S v2. Build tasks HWB-01..09, the USB-MIDI box first.
**Owner's answer (2026-11-01):** the hardware phase moves from 3 to 10, which leaves phases up to 9 for other work (DECISIONS).
**Research (2026-11-09):** the finished LG Lighting Smart 5 (26 faders, 8 DMX ports) lists at about $910–950, below the ~€1000–2500 build, so the "beats desks that cost many times more" argument does not hold against it. The case rests on openness, repair, show-proof behaviour and updates that do not depend on one maker (`docs/research/smart5-console.md`). Scope unchanged.

### IDEA-24 — An info message type for good news (2026-10-18, SHW-c run; recorded 2026-10-24)
**Owner's intent (from the SHW-c run, finding 1):** "autosave of <name> works again" is shown in
amber, as every engine message is, so good news looks like a warning.
**Triage:**
- Proposed later in phase 1: an `info` level next to the warning level on engine messages
  (`ipc.md`), shown in a calm colour in the message zone (`ui.md`).
- Touches now: nothing; the SHW-13 text stays as it is.
**Open questions:** the owner confirms the phase.

### IDEA-25 — 2D rig overview from above (2026-10-25)
**Owner's intent:** a 2D overview of the rig, seen from above.
**Triage:**
- Phase 2 (the PRD keeps the visualiser out of phase 1; a 2D plan is the light part of
  it). A window that draws every patched fixture at its spot on a top-down plan; tap or
  lasso to select (PRG), and each fixture shows its live output colour and intensity (the same
  feed IDEA-10 needs).
- Titan reference: the Fixtures window's layout view (fixture buttons placed freely). Onyx has a
  similar fixture layout.
- Patch gets a position per fixture (x, y, and later rotation; metres or grid units), set by
  dragging on the plan. Patching from the plan stays out of scope (`patch.md`).
- It is a natural window type for a user page (IDEA-26).
**What it touches now:** nothing forced. The position is an extra optional field on a patched
fixture in the show file (SHW), added when its phase comes; old shows load without it.
**Open questions:**
- Free placement only, or also helpers (grid snap, "line up selected", truss bars as drawing)?
- A background image (the venue's floor plan) under the fixtures?
- Does a fixture show beam direction (pan/tilt), or only colour and intensity?
**Owner's answer (2026-10-25):** phase 2.
**Picked (2026-12-06):** the owner pulled it forward as the next phase-2 feature; spec P2-03 (`plan.md`) answers the
open questions above in its questions 5 to 7.

### IDEA-26 — User pages, as in Onyx (2026-10-25)
**Owner's intent:** in Onyx you can make a page and lay it out yourself; that worked well. Best
of both worlds: we steer with default pages (the workspaces we think are right, not editable),
and the user can add own pages next to them, with things like a show clock.
**Triage:**
- Phase 2. The fixed workspaces of UI-07/UI-08 stay as they are: they are the default
  pages and cannot be edited. User pages are added below them in the rail (F5 onward), are
  stored in the show file and never change show state (UI-08's rule).
- A user page is a free grid: the user places and sizes windows from a catalogue — the existing
  windows (Fixtures, Groups, palettes, Programmer, Cue list, Active playbacks, …) plus widgets
  that only make sense here: show clock, countdown/timer to a time, the rig overview (IDEA-25),
  a few playback faders or keys, macro buttons, a text note.
- Show clock: the UI has a wall clock in the status bar (UI-06); a show clock adds a big
  clock, a stopwatch since show start or since a cue, and a countdown. Time comes from the
  daemon (core stays time-as-parameter), so a remote (IDEA-06) shows the same.
- Duplicate a default page as a start for an own page, so the defaults teach the layout.
**What it touches now:** nothing forced. UI-08 keeps fixed workspaces; windows are already
self-contained (UI-09), which is what a free grid needs.
**Open questions:**
- Grid (cells that snap) or fully free placement? A grid is quicker and stays tidy on other
  screen sizes.
- Per show (in the show file) or per user/Mac (so own pages travel between shows)?
- Which widgets first besides the show clock?
- Does a user page also replace the side column and attribute bar, or only the 2×2 grid?
**Owner's answer (2026-10-25):** phase 2.

### IDEA-27 — Fan belongs to basic programming (2026-10-25)
**Owner's intent:** plain fanning is part of basic programming, moving heads above all, so it
goes in phase 1 instead of phase 2.
**Owner's decision (2026-10-25):** Fan moves to phase 1; Align stays in phase 2. Spec task
P1-20 in `BACKLOG.md`.
**Triage:**
- Titan: Fan mode on the Fan key; while it is on, a wheel spreads its change over the selected
  fixtures in selection order (the middle fixture stays, the ends move most for Line), with fan
  curves on the softkeys. UI v0.1 already sketches this: Fan key, curves Line, Mirror, Wings,
  Arrow on the softkeys, and a FAN tag on the attribute bar (`specs/ux/main-screen.html`).
- It is programmer logic (PRG): the core computes the per-fixture values; the app only sends
  the wheel delta with "fan on" and the curve, so the UI holds no lighting logic.
- Fanned values are plain programmer values per fixture, so record, palettes and cues need
  nothing new.
- Fan follows the selection order of PRG; the extra orders of IDEA-15 (random, 1 in 3) stay in
  phase 2 and plug into the same rule later.
**Open questions (for P1-20):**
- Which curves in phase 1: Line only, or Line, Mirror, Wings, Arrow as sketched?
- Fan from the middle (Titan: symmetric around the centre) or from the first fixture?
- Does Fan stay on until switched off (latched) or only while the key is held?
- Fan on groups: does a group's own order count, and how do sub-selections (Next/Prev) fan?
- Fan from a fader or encoder on the BCF2000 (CTL action "fan") in phase 1?

**Specified 2026-10-25 (P1-20):** the four curves of UI v0.1 with exact factors (Mirror and Arrow
redefined, the sketch had them as one curve), Fan latched and off on a new selection, one list in
selection order over items, only wheels fan, a `fan` control action; PRG-56..62, UI-30, IPC-43,
CTL-59, build tasks VS2-35..36. Phase 2 remainder: Titan's Pull curves, Fan parts, the group
options, press-and-hold Fan, a keypad fan.

### IDEA-28 — A local AI assistant with a chat window (2026-10-25)
**Owner's intent:** next to the MCP server for a cloud assistant (IDEA-17), run a model locally.
Everything is JSON and the whole context (patch, profiles, groups, palettes) is already there,
so a relatively small model should manage. A chat window in the app takes requests like "make
the default colours for all fixtures", "build basic groups", "do this, do that".
**Triage:**
- Phase 2, together with IDEA-17: both talk to CMDMX through the same tool layer (the
  IPC commands, `ipc.md`), so the work is shared. The app holds no lighting logic, so the
  chat window only shows the conversation and a preview; the model and its tool calls live
  outside the UI.
- Show-proof as IDEA-17: what the assistant wants to change is shown first and applied as one
  undoable step (`undo.md`); never live output without the operator; the model runs in its own
  process so it can never slow the DMX tick.
- Feasibility study: `docs/research/local-llm-assistant.md` (2026-10-25). Verdict: feasible
  on a 16 GB Apple Silicon Mac (8 GB with care) with a ~4B model at 4-bit, when the model only
  chooses and fills parameters of built-in deterministic "wizards" (colour palettes from wheel
  slots and colour mixing, groups by type, odd/even); the lighting maths stays code. Aiming
  ("movers at the stage") needs fixture positions, so it waits for IDEA-25.
- Proposed shape: `llama-server` (llama.cpp, MIT) as its own process on loopback, output
  constrained to a JSON schema; candidate models Qwen3.5-4B, Gemma 4 E4B, Phi-4-mini, downloaded
  on first use, never in the app bundle; Apple Foundation Models (macOS 26) as a zero-download
  option. A separate `cmdmx-assistant` process, a client of the same IPC and tool catalogue as
  the IDEA-17 MCP server; the chat window shows the diff and an Apply button.
- Engine work it needs (useful without a model too): blind store commands (`palette.store`,
  `group.store`) — today `palette.record` records through the programmer, which is live, so
  building palettes would light the rig — and `plan.preview` / `plan.apply` as one undo step.
- Spike before any spec (1–2 days, no engine change): the church demo show on Art-Net only,
  three 4B models and Apple FM, 20 Dutch and English prompts for a schema-constrained plan of
  today's IPC commands; pass bar ≥ 18/20 correct, < 10 s, no tick overrun.
**What it touches now:** nothing forced; like IDEA-17 it needs every IPC command complete and
documented, as now.
**Open questions:**
- Which church laptop (chip, RAM, macOS)? Not recorded in the repo; it decides 8 vs. 16 GB.
- Wizards first as plain commands in the app (no model), with the assistant on top later?
- Locked while playbacks are live, or always allowed as a planning tool (nothing changes until
  Apply)?
**Owner's answer (2026-10-25):** phase 2, together with IDEA-17.

### IDEA-29 — Serial fade steps after VS4-05 (2026-10-25)
**Found in:** the church run (`tests/hardware/runs/2026-10-25-church.md`, section 2). At 33 Hz the fade on P37 was
"comparable" with Lightkey, but the owner saw "a fraction" more steps in ColourmotionDMX.
**Note:** that fade was Claude's IPC script (30 `programmer.set` per second, ~2 DMX per step), coarser than an
engine cue fade, which the engine computes every tick.
**Phase:** 2, right after 1.0 (owner 2026-12-29). First look again with a cue fade on the Eurolite; only if steps remain,
a criterion in `output-protocols.md` for serial frames cut to the highest patched channel (shorter frames, a higher
rate). Touches now: nothing.
**Open questions:** does the Eurolite MK2 accept short label-6 frames; what rate does a 373-channel frame allow?

### IDEA-30 — Cross-platform UI for the Linux desk (2026-10-25, HW-01)
**Owner's intent:** the reference desk runs Linux (macOS needs a paid touch driver, and a desk
without touch is not acceptable); development stays on the Mac. "At some point we have to go to
the cross-platform UI."
**Triage:**
- Phase 10, after the surface (owner 2026-10-25; the hardware phase was 3 until 2026-11-01). The UI holds no lighting logic and talks to the
  daemon over WebSocket, so it is a rewrite of the screens, not of the console.
- The daemon needs Linux too: MIDI through ALSA instead of CoreMIDI, serial ports under
  `/dev/tty*` instead of `/dev/cu.*` (OUT-09/35), paths outside `~/Library`.
- `PROJECT.md` lists "Windows/Linux UI" out of scope for this milestone; that stays until this
  idea's phase is planned.
**What it touches now:** nothing; HW-02 keeps the Mac mini as a variant and HW-35 waits for it.
**Open questions:** which UI toolkit (web UI in a kiosk browser, Qt, Slint, Flutter, …); does
the Mac keep the SwiftUI app or move to the same UI?

### IDEA-31 — Stream Deck + and Neo extras, for a volunteer (2026-10-27, was VS7-08)
**Owner's intent:** the owner will not buy a Stream Deck + or Neo for this, so VS7-08 leaves the
backlog. It stays open for a volunteer who owns one.
**Triage:**
- Later phase, no backlog row (owner 2026-10-27). CTL-55 and the model table rows (CTL-47) stay
  in `control-surfaces.md` as approved; only the build is parked.
- A volunteer needs the deck itself: the gate-3 check runs on real hardware.
**What it touches now:** nothing; the Original keeps working (VS7-05..07, 09).
**Open questions:** none until someone with a + or Neo offers to build it.

### IDEA-32 — Automatic emitter mixing and a colour-temperature view (2026-10-28)
**Owner's intent:** with the target colour as the one colour value (ADR-005), a fixture with extra
emitters should use them by itself: a warm white on an RGBW par comes mostly from its White, an
amber on an RGB+Lime par uses the Lime. Next to that, the operator wants to pick a white by colour
temperature (Kelvin) and to warm or cool a colour the way a CTO or CTB gel does.
**Owner decisions (2026-10-28):**
1. Auto-mix is opt-in per fixture type (per mode), default off, so existing shows do not change.
2. The direct emitter wheels stay live and add on top of the auto-mixed level, so the operator
   keeps direct control.
3. The colour of an emitter comes from GDTF `cie` (LIB-32), otherwise a name-based default
   (White, Warm White, Cold White, Amber, Lime), editable in the profile editor.
4. Colour temperature as a target colour: a Kelvin view and CTO/CTB steps. LEE gel numbers stay
   in IDEA-02.
**Triage:**
- Pulls ADR-005's "automatic white/lime extraction" forward ahead of calibration (IDEA-03), on the
  nominal model: ADR-010 amends ADR-005 decisions 2 and 4. Stored colours do not change; it is
  output only, like the nominal mapping it extends.
- Criteria: LIB-36..39 (opt-in, emitter colour, output factor, profile editor), ENG-20..24
  (the mix in the frame writer), PRG-63..66 (Kelvin view, CTO/CTB steps), IPC-46, UI-31.
  Task row P1-22; build rows after approval.
- UV (and any emitter without a colour) is never auto-mixed; CMY fixtures and colour wheels have
  no auto-mix.
**What it touches now:** nothing until the spec is approved; then the frame writer (`set_mixing`
in `cmdmx-core::engine`), the profile model and editor, the programmer's colour models.
**Owner's answers (2026-10-28):** ADR-010's four questions as proposed: direct adds on top (clamped),
profile order for two whites, 1800–10000 K with the nominal mired values, Kelvin for every colour fixture.

### IDEA-33 — The FX engine is still sparse; much more should go in later (2026-10-29)
**Owner's intent:** (when picking IDEA-15) "I also found the FX engine rather sparse; more must go in
there too in the future." The FX generator of IDEA-18 (FX-01..44, v0.2.4) is a good start, not the end.
**Triage:** what Titan, grandMA3 and Onyx offer that CMDMX lacks (`docs/research/selection-orders.md`,
second part), in parts, each with a proposed phase. Every part builds on ADR-011 (entries on a
shape library), so none has to be redone first.
1. **More forms and looks** — waves (Saw, Pulse, half-sine, Flicker/Candle, Lightning, Strobe burst),
   paths (Ballyhoo, Spiral, Star, Random position, Fly in/out), colour (Two-colour bounce, Fire,
   Water); more looks in the gallery (FX-30). Each form is one row and one test (ADR-011). *Phase 2,
   right after IDEA-15.*
2. **Speed, Size and Rate masters on playbacks** — a fader that sets an effect's size or speed (Titan
   shape size/speed on a playback, MA3 speed/rate masters, Onyx FX masters), *Speed on fader*, size
   masters per group. *Phase 2, after part 1.*
3. **Cycles and one-shots** — an effect that stops after *n* cycles (Titan Cycles, part cycles
   allowed), a one-shot chase on Go, effects on chase steps. *Phase 2.*
4. **Layered effects per attribute** — several entries on one attribute adding up or overriding, with
   Titan's Overlay/LTP choice per playback; lifts ENG-15's one-effect rule (ADR-011 amendment).
   *Phase 2, later.*
5. **Step / key-frame FX** — user effects made of steps (values or palettes per step, fade or snap,
   per-step time and acceleration): Titan Key Frame Shapes, MA3 phasers, Onyx step FX. Also user
   shape files. *Phase 2, later; the biggest part.*
6. **Spread layers over the grid** — MA3's From/To for phase, size, speed and fade over the selection
   positions (PRG-73), Titan's Offset between shapes and *Match to Spread*; buddying is already
   blocks. *Phase 2, with or after part 4.*
7. **Pixel / matrix effects** — images, gradients and text over a 2D layout of fixtures and cells
   (Titan Pixel Mapper, MA3 bitmap fixtures, Onyx Matrix FX). Needs the rig overview (IDEA-25).
   *Phase 2 late, after IDEA-25, else phase 3.*
8. **Tempo from outside** — Ableton Link / MIDI clock (IDEA-16) and audio beat detection as BPM master
   sources. *With IDEA-16 (phase 2).*
**What it touches now:** nothing; IDEA-15 (P2-02) keeps FX-07 as the one position function, which
parts 6 and 7 build on.
**Open questions:** which part matters most for the church (the owner's playground, not its limit);
which ONYX pain from IDEA-18 each part must avoid.
**Outcome (2026-10-29):** owner confirmed the phases and the order as proposed (parts 1–6 phase 2 in
this order after IDEA-15, part 7 after IDEA-25, part 8 with IDEA-16). No criteria until each part is planned.
**Picked (2026-12-06):** part 1 with Align and Move In Dark as P2-05 (`effects.md` FX-49..53; `BACKLOG.md`).
**Picked (2026-12-07):** parts 2 and 3 as P2-06 (`effects.md` FX-54..61, `cuelists.md` CUE-80/81; `BACKLOG.md`).
**Picked (2026-12-08):** part 4 as P2-07 (`effects.md` FX-62..68, ADR-012; `BACKLOG.md`).
**Picked (2026-12-08):** part 5 as P2-08 (`effects.md` FX-69..75, ADR-013; `BACKLOG.md`).
**Picked (2026-12-08):** part 6 as P2-09 (`effects.md` FX-76..81; `BACKLOG.md`).
**Picked (2026-12-09):** part 7 as P2-10 (`effects.md` FX-82..90, ADR-014, `plan.md` PLN-27; `BACKLOG.md`).

### IDEA-34 — Multi-user support in the software (2026-11-01)
**Owner's intent:** "Multi-user support in the software", for phase 3.
**Triage:**
- Phase 3 (owner 2026-11-01). Spec in a new module when the phase is planned.
- The daemon already takes several clients and sends each change to all of them (IPC-01), so the
  transport is there. The state is not: phase 1 has one programmer (`programmer.md`, out of scope)
  and one shared undo history (UNDO-15). Titan gives each user their own Undo History column
  (`undo.md`), and ADR-008 expects a per-user programmer part, which its design does not block.
- Loopback only today (IPC-01), so users on other machines need the LAN listener and password of
  IDEA-06 (phase 2).
**What it touches now:** nothing; no decision is forced before phase 3.
**Open questions:**
- What is a user: several operators working at once, each with an own programmer and selection, or
  also named profiles with own preferences and rights?
- Several devices on one daemon only, or also several consoles sharing a show (TitanNet, out of
  scope in `PROJECT.md`)?
- Which parts are per user (programmer, selection, undo, pages (IDEA-26)), and what happens when two
  users change the same fixture?

### IDEA-35 — Everyday gaps in the console (2026-11-01)
**Owner's intent:** surprised that a group could not be deleted (P1-24), the owner asked for a search
for more such gaps. "The church Mac has nothing to do with the app: we test there, but we just build
the app."
**Triage:**
- `docs/research/everyday-gaps.md` lists about 40 candidates in batches A to G, found by reading code,
  specs and the Titan manual. Ordered by what a general console needs, not by church dates.
- Phase 1, batch by batch; each batch gets its own spec with criteria, checked against Titan.
**What it touches now:** batch A is specified (P1-25, SPF-01..11); the other batches nothing until specified.
**Outcome (2026-11-01):** owner: all of it in phase 1, worked through in order, A to G.
**Owner's answer (2026-11-01):** when batch A is done, the version goes straight to 0.3.0, followed by a new gap review.
**Second review (2026-11-02):** batches A2 (defects), H, I and J in `docs/research/everyday-gaps.md`; owner: A2 and H first, then B to G, I and J; I1 and I3 go with B as advised.
**Third review (2026-11-04):** one operator's evening with the app running: batch K in `docs/research/everyday-gaps.md`, proposed into B to G, I and J; awaits the owner's approval of the order.
**A2 (2026-11-02):** spec P1-26 approved by the owner, every recommendation accepted; build tasks DEF-01..05.
**C (2026-11-05):** spec P1-33 approved by the owner, every recommendation accepted: L1 and J8 first, then L2, L3, L5, C1..C3 (IDEA-10) and K8; build tasks SEE-01..10.

### IDEA-36 — A refused number stays in its field (2026-11-02)
**Found in:** the SPF-07 run; not from the owner.
**What happens:** type fade in 602 in Playback Options: the engine refuses it and keeps 3, the warning shows, but the field goes on
showing 602 until the tab is reopened. `NumberField` shows what was sent (VS3-05 run: the old value looked like a jump back), and
the file's header says a refused value stays as it was. Every `NumberField` in Playback Options does this, also a cue's own times.
**Triage:** phase 1 (owner, 2026-11-02); `ui.md`; its place in the order is still open. Nothing recorded wrong: the show holds the old value.
**Third review (2026-11-04):** proposed in batch B, which changes times anyway.
**Open question:** how the field learns of the refusal, since warnings carry no field; and whether it snaps back at once or on leaving the field. P1-29, approved by the owner 2026-11-04: it need not learn, half a second after sending it shows what the engine holds (UI-52).

### IDEA-37 — The app takes over when another engine goes away (2026-11-02)
**Found in:** the DEF-03 run; not from the owner.
**What happens:** an app that found another engine on port 7319 (REL-11) connects to it and owns nothing. When that engine goes, the app says "Engine offline" and stays
offline until it is restarted; it does not start its own bundled engine. Only reachable with a second engine by hand, so not in an ordinary show.
**Triage:** proposed phase 1, after A2; `release.md`. Owner to confirm the phase. Nothing touched now.
**Third review (2026-11-04):** proposed phase 2 instead of 1: only reachable with a second engine by hand. Owner to confirm.
**Open question:** take over at once or ask, and with the same show?

### IDEA-38 — Workspaces that are not on show leave the accessibility tree (2026-11-03)
**Found in:** the FUN-01 run; not from the owner.
**What happens:** the workspaces stay built while hidden, and their buttons stay in the accessibility tree at their own positions. An accessibility click on a cue row in Playbacks landed on the Looks tile "Dimmer wave" of the hidden Shapes workspace and applied the effect; a real mouse does not. It reaches VoiceOver and anything that drives the app by accessibility, such as background runs.
**Triage:** proposed phase 1, with the gap review of 0.4.0; `ui.md`. Owner to confirm the phase. Nothing touched now.
**Third review (2026-11-04):** proposed batch F; not met with a real mouse. Owner to confirm.
**Open question:** hide them from accessibility, or stop keeping hidden workspaces built?
**Checked (CTR-04 run, 2026-11-11):** still holds, so not closed as P1-40 decision 1 expected. Hidden workspaces have
`.allowsHitTesting(false)` and `.accessibilityHidden(true)`, yet an accessibility press on Group 2 went to *Dimmer wave* of the
hidden Shapes workspace, and one on a fixture tile to *Breathe*; with nothing selected the engine only warned "nothing is
selected". A real mouse hits the right tile. The modifiers do not take the buttons out of the macOS accessibility tree.

**Done (2026-11-11):** UI-81 (owner 2026-11-11), build CTR-10 (#294): a hidden workspace is one accessibility element with
no children. Run `tests/manual/runs/2026-11-11-IDEA-38.md`.

### IDEA-39 — Strips are cut off on a window with the Dock (2026-11-03)
**Found in:** the FUN-01 run; not from the owner.
**What happens:** on the owner's MacBook with the Dock showing the window is 832 pt high. The workspace layout then cuts off the strips below the fader readout, so the handle buttons are out of reach; empty bands stay above and below the window grid. On the screens that replace the grid (Patch, Playback Options) the upper button shows, the lower is cut off.
**Triage:** proposed phase 1, with the gap review of 0.4.0; `ui.md`. Owner to confirm the phase. Nothing touched now. Console mode may not have this; not tried in the run.
**Third review (2026-11-04):** seen on the first screen, cleared by full screen; proposed batch F. Owner to confirm.
**Open question:** the minimum height, and whether the bands can give their room to the strips.
**Outcome (2026-11-07):** seen in console mode on every workspace in the SEE-08 run; the owner asked for the fix now
(phase 1). Cause: the rail's items (at least 44 pt each) set the height of the middle row, so the stack grew past the
screen and the playback area fell off. It grew with every rail item; the Remote screen (RMT-15, #259, 2026-11-06)
took it past a MacBook's full screen, a window with the Dock was past it before. UI-63: the minimum is UI-01's
1280 × 800 pt of content (832 pt with the title bar); the middle row takes what is left, the rail scrolls and the side
column keys shrink to 34 pt. FIT-01 builds it.

### IDEA-40 — A function's hint stays after it is disarmed (2026-11-03)
**Found in:** the FUN-03 run; not from the owner.
**What happens:** the hint said on arming ("Unfold: tap a fixture to unfold or fold its cells.") stays in the message zone after Esc, Exit or a screen disarms the function, until the next message. Patch and Control show it too, with nothing armed. A delete's message does the same since UI-47, with its count and "Confirm on softkey A" (FUN-05 + FUN-06 run).
**Triage:** proposed phase 1, with the gap review of 0.4.0; `ui.md`. Owner to confirm the phase. Nothing touched now.
**Third review (2026-11-04):** seen again after Esc and through an engine restart. Owner: in a patch before B, so phase 1 (P1-30).
**Open question:** clear only hints (`say`) on a disarm, so a warning from the engine stays?

### IDEA-41 — Our own built-in 3D visualiser (2026-11-04)
**Owner's intent:** phase 4 is our own 3D visualiser, built into CMDMX, not an outside program such as Capture.
**Triage:**
- Phase 4, confirmed by the owner. Module spec to write when the phase is planned (`visualiser.md`).
- It draws the rig in 3D from the live output, so a show can be programmed without lamps. The engine holds
  no 3D: the app draws what the engine sends, on the same feed as IDEA-10 and IDEA-25.
- Builds on IDEA-25 (2D rig overview, phase 2): the same fixture positions, selecting in the view.
**What it touches now:** nothing forced. When IDEA-25 is specced, the position on a patched fixture should
leave room for height and orientation, so the 3D view does not need a second position model.
**Open questions:**
- What it must show: beams with zoom and gobo, or light on surfaces as well?
- Where the stage comes from: simple shapes drawn in the app, or an imported model?
- Where a fixture's size and beam angle come from: the profile (GDTF has them), or set per fixture?
- A window in the app, on a user page (IDEA-26), or also a second screen?
- On the Linux desk (IDEA-30), or macOS only? This weighs on the choice of rendering.
**Amended (owner, 2026-12-10):** the visualiser comes forward, as a project of its own that is integrated into CMDMX:
it uses CMDMX's backend structure, so it can be coupled, but it is an application that runs standalone on a system or
fully inside CMDMX; that lets the two be built in parallel. Wanted: smart things such as taking over the patch and
creating the fixtures from it, and building the 3D model by describing it from a plot with an AI assistant ("Er zijn
zat mogelijkheden!"). First a product brief (VIZ-01, `BACKLOG.md`) that takes CMDMX's background structure in full
(daemon, IPC, show file, fixture library, plan places, zones) and says how the visualiser couples to it.
**Brief (2026-12-11, VIZ-01):** `specs/visualiser-brief.md`, approved. It proposes `cmdmx-viz`, a Rust +
Bevy program in its own workspace (`subprojects/visualiser/`) that is a client of the daemon inside CMDMX and listens to
Art-Net, sACN or an MVR on its own; the stage lives in an MVR next to the show, the engine stays without 3D. First
milestone V1: the rig in 3D from IPC-58, no engine change. Early CMDMX tasks it proposes: orientation in the place, a
fixture uuid, keeping imported GDTF files. **Approved by the owner 2026-12-11**, every recommendation accepted; the
name is CMDMXVIZ, styled as CMDMX; the church Mac is a Mac mini with the MacBook Air's chip (brief, section 13).

### IDEA-42 — A phone page for walking the patch (2026-11-06)
**Owner's intent:** alone on a stage with the console somewhere at the back and no printed patch. A
mobile web page that the console serves on the network as soon as the show is up: click through the
fixtures, patch them and go on to the next. Ideally a highlight, or something basic to see whether
the address was entered right. Behind a username and password set in the console. Wanted in phase 1:
at Christmas the church runs on this console.
**Titan reference:** the Titan Remote app (phone/tablet over Wi-Fi) shows the DMX address patch but does
not edit it; Titan's Web API is HTTP on the console. Patch editing from a phone goes past Titan.
**Triage:**
- Phase 1 (owner 2026-11-06). A first slice of IDEA-06 (web remote, phase 2): the LAN listener, the
  login and one page. IDEA-06 later adds faders and cues to the same listener.
- The daemon serves it (the only crate with I/O): one page built into the binary, over the WebSocket
  it already speaks (`tungstenite`), no web framework. The app's own port stays as it is: loopback only
  and `Origin` refused (IPC-01, IPC-02). The page gets its own port on the LAN, off until a username
  and password are set in the console.
- The page: fixtures in number order (number, name, type, mode, universe.address, footprint), jump by
  number; a fixture's card edits universe and address through the existing patch commands (PAT-04,
  clashes refused as today); Previous / Next walks on. Highlight follows the card: the shown fixture
  is highlighted (PRG Highlight, `programmer.highlight`), Next moves it on, so a wrong lamp lighting up
  shows a wrong address.
**What it touches now:** IPC-01/02 stay; a new module spec (`remote.md`, RMT) that IDEA-06 extends later.
**Open questions:**
- Only readdress existing fixtures, or also name, renumber, add and remove from the phone?
- Highlight through the console's own selection and programmer (simple, as a remote does), or apart
  from it, so someone programming at the console is not disturbed?
- Plain HTTP on the LAN (the password crosses the Wi-Fi readable) or HTTPS with a self-signed
  certificate (the phone warns once)? Where the login lives: the console's settings, not the show.
- Does the page also show the DMX values going out on the fixture's channels, as the address check?
**Owner's answers (2026-11-06):** universe, address and name of existing fixtures (adding and removing
stay on the console); highlight through the console's own selection and programmer.

### IDEA-43 — Park fixtures (2026-11-06)
**Owner's intent:** the church rig is bigger on paper than what really hangs, which makes programming
hard. Parking a fixture should take it out of groups and the selection as well. How does Titan do it?
**Titan reference** (*Changing the Patch*): Park (Patch › Repatch Fixtures › Park) takes the fixture off
the DMX output map; all its programming is kept and its old line and address are remembered, so
Unpark puts it back. Patch View can show parked fixtures greyed out where they were patched. A repatch
onto a used address offers *Park Conflicting Fixtures* (and a user setting to always do so). Titan's
Park is not the Park of other consoles (holding an output value): that is Titan's Freeze. The manual
says nothing about groups or the selection.
**Triage:**
- Proposed phase 1: programming the church for Christmas needs it, and the church notes already list
  what is parked in Lightkey (`tests/hardware/church.md`).
- Proposed behaviour, Titan's park plus the owner's wish: a parked fixture outputs nothing, cannot be
  selected, and is skipped wherever fixtures are taken live (a group's selection, All, selection order,
  Fan, effect spread, recording). The show still holds it in its groups, palettes and cues, so Unpark
  gives everything back. Parked fixtures show greyed in the patch and are left out of the fixture window.
- With park, a range clash in the patch (patch.md, P1-15: "CMDMX has no parking, so every clash
  refuses") can offer Park Conflicting, as Titan does.
**What it touches now:** nothing forced; PAT-05 (remove) stays as it is.
**Open questions:**
- The owner said "out of the group": skipped while parked but kept for Unpark (proposed), or really
  removed from the groups?
- Park only from the console, or also on the phone page (IDEA-42) while walking the rig?
- Does Unpark go back to the old address, or refuse when that address is taken by now?
**Owner's answers (2026-11-06):** phase 1, spec P1-35 beside P1-34; skipped while parked and kept for Unpark.

### IDEA-44 — The live stripes step during a fade (2026-11-07)
**Found in:** the SEE-07 + SEE-08 run; the owner: "the playback in the fixtures reacts a bit jerkily".
**What happens:** the stripe on a fixture tile follows the engine at most 10 times a second (IPC-58's rate cap), and
the app adds nothing in between (FX-41), so a fade or a fader move shows in steps of 0.1 s. Art-Net itself is smooth.
**Triage:** proposed phase 1, `ipc.md`; owner to confirm. Proposed: raise the cap to 25 a second (the live feed and
`output.watch` alike), profiled with the Demo show first, since every look runs `Engine::explain` on the daemon loop.
**What it touches now:** nothing forced; the cap is one constant (`live::EVERY`).
**Open question:** 25 a second enough, or should the app ease between two values after all (FX-41 says no)?
**Owner's answer (2026-11-07):** phase 1, the cap at 25 a second (SEE-11, in the SEE-07 + SEE-08 build).

### IDEA-45 — A tracked value names the cue it came from (2026-11-07)
**Found in:** the SEE-09 + SEE-10 run.
**What happens:** after GO from Q1 to Q2, the pars that track their Q1 values show "3.1 · Q2" as source in the
Intensity view and the Grid's *Sources*, with the magenta `=` for tracked. The label names the playback's current cue
(IPC-58, ENG-25's base), so the operator cannot see that Q1 set the value.
**Triage:** proposed phase 1, `ipc.md` (IPC-58, IPC-59) and `engine.md` (ENG-25); owner to confirm. Proposed: a
tracked value's label names the cue that stored it ("3.1 · Q1"), as Titan's tracking display points back to the
source cue; `why` (IPC-60) already carries a `cue`.
**What it touches now:** nothing forced; the label is made by the daemon outside the tick.
**Open question:** the cue that stored it, or both ("3.1 · Q1 → Q2")?
**Owner's answer (2026-12-01):** phase 1, spec P1-44 (build SMV-01); the open question is question 1 there.

### IDEA-46 — Unfold a cue list onto the faders (2026-11-07)
**Found in:** IDEA-35 batch D (D4), from Titan's *Editing Cue Lists* and *Editing a Chase*.
**Intent:** Unfold, then a list's handle, puts each cue on its own fader, page by page; raising a fader runs that cue
with its times, Record Step changes it, Unfold again leaves. An editing view, not copies.
**Triage:** phase 1, later, with a spec of its own (owner decision 3, P1-36, 2026-11-07): it is as large as the rest of
batch D, and the Cue list window already edits every cue.
**What it touches now:** nothing; the app's Unfold folds a fixture's cells only (UI-29).
**Open questions:** what the faders' own playbacks do meanwhile; whether it runs on the surfaces' faders.
**Specced:** P1-46, approved by the owner 2026-12-03 with every recommendation, `cuelists.md` CUE-70..74, IPC-70, CTL-76, UI-98; both questions are owner decisions 1 and 7
there. Build tasks UNF-01, UNF-02.

### IDEA-47 — A linked playback copy (2026-11-07)
**Found in:** IDEA-35 batch D (D4), from Titan's *Copying, Moving, Linking and Deleting a Cue List*.
**Intent:** Copy twice (or Link) makes a playback on another handle that shows the same cues, with its own times and
playback options; a change to a cue shows on both.
**Triage:** later (owner decision 4, P1-36, 2026-11-07); the phase is to be confirmed. Cues shared between playbacks
change the show file and every cue edit.
**What it touches now:** nothing; `copy_playback` clones the cues.
**Phase:** 2, right after 1.0 (owner 2026-12-29).

### IDEA-48 — A BCF2000 behind a MIDI interface (2026-11-08)
**Found in:** the VS1-07 run, where the BCF2000 had to run over DIN MIDI because its USB output does not work on the
owner's M4 Mac.
**Intent:** the BCF works as smoothly behind a MIDI interface as it would over USB.
- A power-cycled BCF keeps the wrong motor and LED state until it is unticked and ticked in Control. It sends the
  Mackie sysex `F0 00 00 66 14 01 …` at power-on, which could trigger the full feedback of CTL-21.
- The profile matches by device name, so a surface behind `H4MIDI-WC Port 1` needs the mapping chosen by hand.
- The BCF2000 has no Channel buttons, so with more than 8 faders per page slots 9 and up cannot be reached from it.
**Triage:** later, phase to confirm; the owner's desk works without it (Control re-sends everything at once).
**What it touches now:** nothing; `control-surfaces.md` CTL-16, 21, 30 and 32 when it is planned.
**Open questions:** which phase; which button could stand in for Channel on a BCF2000.

### IDEA-49 — Titan's Exchange Mapping screen (2026-11-08)
**Found in:** IDEA-35 batch E (M2), from Titan's *Changing the Patch*.
**Intent:** when a fixture type is exchanged, the operator sees how the old attributes map to the new ones and can change it.
**Triage:** later, phase to confirm (owner decision 3, P1-39, 2026-11-08). The screen is as large as the exchange itself, and names
are already normalised on import, so the automatic match of PAT-38 comes first.
**What it touches now:** nothing; PAT-38 matches by name, kind and slot name and reports what drops.
**Phase:** 2, right after 1.0 (owner 2026-12-29).

### IDEA-50 — Freeze an attribute of a fixture (2026-11-08)
**Found in:** IDEA-35 batch E (E1), from Titan's *Fixture Personality Options*.
**Intent:** an attribute of a fixture stays at its value at the output while the Freeze option is on.
**Triage:** phase 1, later (owner decision 7, P1-39, 2026-11-08). It needs a per-attribute record of the last output, which is not there.
**What it touches now:** nothing; PAT-44..45 hold the other options.
**Open question:** what Titan does when Freeze is switched off during a fade.
**Specified (2026-12-01):** P1-45 as PAT-48; build tasks XTR-01, XTR-02.

### IDEA-51 — Output curves per attribute (2026-11-08)
**Found in:** IDEA-35 batch E (E1), from Titan's *Fixture Personality Options* and *Curves*.
**Intent:** a curve between the programmed value and the output, chosen per fixture and attribute.
**Triage:** phase 1, later (owner decision 7, P1-39, 2026-11-08). Titan's manual describes only Linear, so the shapes need defining first.
**What it touches now:** nothing; PAT-45 is where the output write would apply it.
**Open question:** which shapes, and from where.
**Specified (2026-12-01):** P1-45 as PAT-49; build tasks XTR-01, XTR-02.

### IDEA-52 — Flip a moving head (2026-11-08)
**Found in:** IDEA-35 batch E (E1), from Titan's *Fixture Personality Options*.
**Intent:** Flip moves a selected head to its other yoke position, with the same beam direction.
**Triage:** phase 1, later (owner decision 7, P1-39, 2026-11-08). Titan defines its settings in the personality; our profiles do not hold them.
**What it touches now:** nothing; `fixture-library.md` when it is planned.
**Open question:** where the flip data comes from for QLC+ and GDTF profiles.
**Specified (2026-12-01):** P1-45 as PRG-110; build tasks XTR-03.

### IDEA-53 — Lamp on/off and fixture macros (2026-11-08)
**Found in:** IDEA-35 batch E (E4), from Titan's *Fixture Personalities*.
**Intent:** Lamp On, Lamp Off and Reset run through a fixture's control channel with its timing, one press for a selection.
**Triage:** phase 1, later (owner decision 7, P1-39, 2026-11-08). Profiles hold no macro data. A control channel's named slots can
already be set by hand (LIB-15).
**What it touches now:** nothing; LIB-15 is the nearest thing.
**Open question:** where macro data comes from for QLC+ and GDTF profiles.
**Specified (2026-12-01):** P1-45 as LIB-43, PAT-50; build tasks XTR-04, XTR-05.

### IDEA-54 — RDM patching (2026-11-08)
**Found in:** IDEA-35 batch E (E4), from Titan's manual.
**Intent:** the console discovers RDM fixtures on an Art-Net node and patches or addresses them from there.
**Triage:** phase 1, later (owner decision 7, P1-39, 2026-11-08). It needs a discovery path in the protocols crate and an
RDM-capable node to test with. Titan needs an RDM-enabled Art-Net node as well; XLR does not carry it.
**What it touches now:** nothing; `cmdmx-protocols` has output only.
**Open question:** which RDM-capable node to test with.
**Specified (2026-12-01):** P1-45 as OUT-44, OUT-45, PAT-51; build tasks XTR-06, XTR-07.

### IDEA-55 — Group buy of the desk's top panel (2026-11-09)
**Found in:** the enclosure research (owner, in chat).
**Intent:** order a batch of the bent, powder-coated top panel so the unit price drops, and sell the extra panels to other builders
at about €200 each. Laser op Maat quoted about €110 ex VAT per panel at 5 pieces, bent and powder-coated (the trial model).
**Triage:** parked (owner, 2026-11-09): first one panel for the owner's own desk, then see. If it returns: phase 10, after HWB-07.
**What it touches now:** nothing. Owner decision 7 of HW-01 already allows selling kits later; HW-55 (CERN-OHL-S v2) allows selling
as long as the design stays published.
**Open questions:** is there demand before a desk exists; panel only, or a kit with the strip PCBs; selling privately or through a
business (VAT, consumer return rights); shipping a large powder-coated panel without damage; the Fusion Personal licence is
non-commercial, so does the final panel move to FreeCAD or a paid licence.

### IDEA-56 — A screen visit keeps each workspace window's view state (2026-11-11)
**Found in:** the IDEA-38 run; not from the owner.
**What happens:** a workspace switch keeps every window's view state (UI-08, UI-81), but a visit to a screen (Patch, Views,
Output, …) and back rebuilds all workspaces, so the Fixtures window's Find text and page, each window's scroll and Shapes' Raw
start over.
**Triage:** proposed phase 1, small; `ui.md` (UI-08). Owner to confirm the phase. Nothing touched now.
**What it touches now:** `MainScreen.Frame`, which builds `Workspaces` only while no screen is on show.
**Open question:** keep the workspaces built under a screen (as hidden workspaces are now), or move the view state into `UIState`?
**Owner's answer (2026-12-01):** phase 1, spec P1-44 (build SMV-02); the open question is question 2 there.

### IDEA-57 — The harness reviews, fixes and merges its own PRs where that is safe (2026-11-13)
**Found in:** the owner, in chat: a harness that reviews its own PRs on GitHub, builds a risk matrix of the bugs still
in them, and from that decides whether it may run a fix block and push by itself; "zoveel mogelijk handwerk
automatiseren". After the research: "ik wil het gewoon zo gaan doen, ook voor dit project".
**Research (2026-11-13):** every part exists, the deciding part does not. Claude Code's GitHub Action with the code-review
plugin reviews a PR and comments inline; Claude's managed Code Review does the same but needs a Team or Enterprise plan and
never approves or blocks; Auto-fix answers failing CI and review comments with pushed fixes but never merges; GitHub
auto-merge merges once required checks pass. Practice in 2026: the agent may stop a merge but not decide one, the decision is
a tested rule over paths and size, sensitive paths never merge by themselves, the risk is scored again at every push, and
the decisions are logged. Sources: code.claude.com/docs/en/code-review, /github-actions, /claude-code-on-the-web (Auto-fix),
/routines; augmentcode.com/guides/ai-agents-pull-request-approval-guardrails; github.com/spdolan/factory/pull/24;
nhimg.org/faq/should-teams-allow-ai-agents-to-auto-merge-code-when-risk-scores-are-low;
radar.firstaimovers.com/ai-pull-request-auto-merge-enterprise-guide-2026.
**Triage:** phase 1 (owner, 2026-11-13); specced in `specs/modules/autoreview.md` (ARV-01..17), build tasks ARB-01..03.
**What it touches now:** gate 2 in `CLAUDE.md` (amended by ARB-03, not before), CI, the repo settings (auto-merge, a ruleset
on `main`), and the owner's `CLAUDE_CODE_OAUTH_TOKEN` secret.
**Open questions:** none; the owner accepted the five recommendations of `autoreview.md` (2026-11-13).

### IDEA-58 — Live touch visuals pixel-mapped over the whole rig (2026-12-03)
**Owner's intent:** seen today: an app on a touchscreen where touching the screen creates visuals live. It sent them out
over NDI into a grandMA3, which pixel-mapped them over the rig, so big effects could be thrown over the whole rig in real
time.
**Triage:** two halves, each with its own proposed phase.
1. **Video in, pixel-mapped onto the rig** — CMDMX takes a video stream (NDI over the network; Syphon from an app on the
   same Mac is the cheap sibling) and samples it over the fixtures and cells at their place on the plan, as MA3's bitmap
   fixtures and Titan's Pixel Mapper do with a media source. This is IDEA-33 part 7 with a video stream as one more image
   source next to images, gradients and text. *Phase 2 late, with IDEA-33 part 7, after IDEA-25.*
2. **Our own touch-visual surface** — draw with fingers on a touchscreen (the desk's screen, an iPad, the phone page of
   IDEA-42) and the strokes become a live layer over the rig, without an outside app. Builds on half 1's mapper. *Phase 3.*
**What it touches now:** nothing forced. IDEA-25's fixture position is the plan the mapper samples on; IDEA-33 part 7
should treat its image as a source behind one interface, so a video stream is one more source, not a second mapper.
**Open questions:**
- NDI is a free but closed SDK under its own licence: does it fit an open-source console (licence still open, IDEA-21),
  or only as an optional plug-in? Syphon is open (BSD) but local to this Mac.
- How the mapped layer merges with the programmer and playbacks: on a playback with its own fader (HTP on intensity, LTP
  on colour, as MA3 does), or as an effect entry (ADR-011)?
- Which fixtures it may touch: only colour and intensity, or also pan/tilt for a moving-head "mirror ball" of the image?
- Frame rate and latency: the engine ticks without allocation (show-proof rules), so decoding stays in the daemon and
  only a small sampled grid reaches the core per tick; the daemon holds the last good frame when the stream drops.
**Outcome (2026-12-03):** owner confirmed the phases as proposed (half 1 in phase 2 with IDEA-33 part 7, half 2 in
phase 3). No criteria until each half is planned.

### IDEA-59 — Colour layers that mix (2026-12-08)
**Found in:** the SPR-02 run (`tests/manual/runs/2026-12-08-SPR-02.md`). FX-79 and FX-81 give a cyan and a magenta
layer at phase 180° as the example of Titan's Offset. The clocks do join (checked with two Dimmer layers), but on the
output only the top colour layer shows: a `ColourMix` layer gives its own colours whether it is *Abs* or *Rel*, so the
cyan one below it is hidden (FX-62: an absolute layer gives its own value; a colour mix has no relative offset).
**Intent:** two colour layers on the same pars that both show, so an offset between them is seen: a cyan pulse and a
magenta pulse half a cycle apart.
**Triage:** proposed phase 2, later, with the other ways to combine layers that P2-07 left out (multiply, the highest of
two). Module `effects.md` (FX-62, 79).
**What it touches now:** nothing forced. The manual's *Spreads* section shows the offset with two Dimmer layers.
**Open questions:**
- How two colour layers combine: add the colours (cyan + magenta reach white), the highest per component (HTP on
  colour), or a relative colour mix that adds its movement away from its first colour.
- Whether a `ColourMix` in *Rel* should mean that, or a new stack mode.
**Picked (2026-12-09):** with IDEA-60 as P2-11 (`effects.md` FX-91, 92, 94; `BACKLOG.md`).

### IDEA-60 — Effect wheels for a pixel effect (2026-12-09)
**Found in:** the PIX-03 run (`tests/manual/runs/2026-12-09-PIX-03.md`). With a `Map` entry current, the FX wheels
(FX-17) still show Spread, Phase, Width, Wings, Size → and Speed →, which FX-82 says do not apply to a map; Angle,
Zoom and Repeat are only in the Effect editor. Turning those wheels changes nothing a map uses.
**Intent:** the wheels follow the entry: on a map, Size, Speed, Angle, Zoom, Repeat and Crossfade.
**Triage:** proposed phase 2, later, a small engine change (the wheel list comes from the engine) with a criterion
next to FX-17 and FX-90. Module `effects.md`.
**What it touches now:** nothing forced; the editor has every map control.
**Open questions:**
- Which wheels and in which order; whether Angle turns endlessly (360° wraps to 0°).
**Picked (2026-12-09):** with IDEA-59 as P2-11 (`effects.md` FX-93, 94; `BACKLOG.md`).

### IDEA-61 — Fuller argument examples for the assistant's command list (2026-12-09)
**Found in:** the MCP-03 run (`tests/manual/runs/2026-12-09-MCP-03.md`). `cmdmx-mcp`'s `commands` list (AST-03) takes
each command's arguments from the first example in the specs. Some examples leave out an argument the assistant needs:
`playback.record` shows no `cue`, so Claude found how to append a cue to a list by trying (and once merged into cue 1,
then undid it). `programmer.select` takes the fixture id, not its number, which the list does not say.
The list also leaves out the `control.*` commands (`control-surfaces.md` CTL-40, 67, 71): the daemon takes them from an
assistant (a Stream Deck was patched that way on 2026-12-09), but `commands` does not name them.
**Intent:** the list says enough to program a show on the first try: every argument of a command, not one example.
**Triage:** proposed phase 2, small: either fuller examples in the specs (the list follows by itself) or a
per-command argument line in `ipc.md`. Module `assistant.md`, `ipc.md`.
**What it touches now:** nothing forced; the assistant recovers by trying, and Undo steps back.
**Open questions:**
- Fuller examples where each command is specified, or one table of every command and its arguments in `ipc.md`?

### IDEA-62 — The Plan as a view of its own (2026-12-09)
**Owner's intent:** the Plan inside the Fixtures window is far too small to use when programming *Kerk*: "echt te
klein, onpraktisch, niet bruikbaar". It should be a view of its own that can be torn off the main window, or later
live on a second screen.
**Triage:** phase 1 (owner 2026-12-09), app only (the plan is in the show already, PLN-*). Module `plan.md`, `ui.md`.
**What it touches now:** nothing forced; PLN-10 keeps the Plan in the Fixtures window until this is specced.
**Open questions:**
- A full workspace of its own, a separate macOS window that can be dragged to any screen, or both?
- Does the Plan stay in the Fixtures window's switch as well, or move out of it?
- Shared with IDEA-41's question (a 3D view): one second-screen window for both, later?

### IDEA-63 — A pixel and media engine like Onyx DyLOS (2026-12-10)
**Owner's intent:** after the pixel effects were explained (FX-82..90), the owner said they still feel like an FX
engine; what they see is a DyLOS as Onyx has it: compose a picture and map it onto the rig, rather than run an effect
per attribute.
**What DyLOS is** (Onyx manual, *DyLOS*): **zones** drawn on the 2D Plan, each a rectangular canvas that acts as a small
media server of its own; a **Zone Composer** window that stacks **layers** of content (generators, images, video, text,
shapes, colour palettes and effect filters) on a zone and shows each step and the result, also while the zone is not
output; per layer its own transform, opacity and beam controls; and **mapping** that puts the canvas's colour,
intensity and opacity onto the fixtures in the zone.
**Triage:** proposed phase 2 late or 3, with IDEA-58 (live visuals over NDI), which needs the same canvas. Modules
`effects.md`, `plan.md`, UI; it would revisit ADR-014, which made pixel effects a shape kind on the plan rather than a
canvas of their own.
**What it touches now:** nothing forced. FX-82..90's sources (Linear, Radial, Sweep, Noise, Text, Image) are the
generators such a zone would stack, and the plan's places are what it maps onto.
**Owner's answers (2026-12-10):**
- Several zones per show.
- Extensive: a real competitor to DyLOS, and easier to use. So each zone gets a layer stack of its own in a composer
  window (content, transform, opacity, blend, masks, live preview), not only the effect layers of FX-91..94.
- It plays from a playback; asked what is wise. Recommended (to confirm in the spec): a zone's composition is recorded
  into a cue as any look is, so it fades, times, releases and stacks with the rest from any playback or cue list.
- Video from the start: NDI in, and a choice of source: moving images (video files) or stills. NDI makes the church rig
  an ambilight of the projector picture (e.g. a presentation program's NDI output).
- Phase: not needed for Christmas, but soon; then "we gaan wel gewoon bouwen": build it now (P2-14).
- Answer 2 confirmed (2026-12-10): a Composer window per zone (option A), not the effect layers.
- Later: *Save with media*, one folder with the show and its video files (P2-14 question 5).
**Open questions (for the spec):**
- NDI: the SDK is free but not open source; check its licence terms against this project's licence (IDEA-21) and how
  it is shipped in the DMG.
- Video decoding on the Mac (AVFoundation) in the daemon or the app, with the daemon the only crate with I/O
  (ARCHITECTURE); CPU budget and latency for an ambilight.
- ADR-014 (pixel effects as a shape kind) is amended or superseded by a zone ADR.

### IDEA-64 — One media library for stills, video and sources (2026-12-10)
**Owner's intent:** after trying the Composer: images cannot be removed from the library (FIX-31), and "hebben we
nagedacht over een media library? Stills, video, sources?"
**What exists now:** images live inside the show (FX-86, at most 256 × 256, removed only from the Effect editor's
picker); video files live in `~/Documents/CMDMX/Media`, referenced by hash (ZON-12), with no remove in the app; NDI
sources are found live (ZON-14) and are not kept anywhere. Three places, two of them half-managed in the Composer's
browser.
**Proposed:** one **Media** window (and the Composer's browser as a view of it) holding stills, video and live sources:
import by drag or Import…, a thumbnail and a playable preview, rename, remove (refused while used, naming the user),
replace a file in place, a *Used by* list (zones, layers, cues, palettes, pixel effects), folders or tags, and the file's
size and length. Stills move out of the show into the media folder too (larger than 256 × 256 for zones), live sources
are kept by name so a show remembers "Beamer" when its sender is off. *Save with media* / *Collect media* puts a show
and its files in one folder for another Mac (P2-14 decision 5).
**Proposed phase:** 2, next after zones. **Modules:** `zones.md`, `effects.md` FX-86, `showfile.md`, UI.
**Open questions:** stills out of the show (one rule for all media) or kept inside for small shows; folders or tags;
does a camera (a Mac's video input) count as a source next to NDI.

### IDEA-65 — Zones in 3D (2026-12-10)
**Owner's intent:** "Kunnen we ook 3D zones doen? Mijn mh's staan op het podium, de rest hangt in de truss!" A zone is
now a rectangle on the top view (ZON-01..03): height plays no part, so a mover on the floor and a par above it in the
truss take the same pixel.
**References:** DyLOS places a zone's canvas in 3D (*Placing the Canvas in 3D Space*: rotation, position, size per
axis). grandMA3 and Madrix map onto 3D positions; Madrix also has volumetric generators (a plane or sphere moving
through space).
**Proposed, two steps:**
1. **A canvas that stands in space.** A zone gains an orientation: *Top* (as now), *Front* (x and height, as the
   audience sees the rig), *Side* (depth and height) or any plane by two angles, plus a depth range, so a zone can take
   only the truss or only the floor. Members are projected onto the plane. A *Front* zone over the whole rig puts a
   picture across the truss with the movers as its bottom row. Needs each fixture's height (`z`), which `plan.md`
   already holds and the Patch table edits.
2. **Volumes.** Generators that live in 3D, sampled at (x, y, z): a plane sweeping up or across, a sphere growing from a
   point, 3D noise; and a picture extruded through depth.
**Proposed phase:** 2, step 1 with or right after IDEA-64; step 2 later. **Modules:** `zones.md`, `plan.md`, ADR-015.
**Open questions:** does the Plan get a front view to draw such a zone in; movers' pan/tilt from a picture (a zone that
aims beams) is a different idea, kept out; are the church fixtures' heights to be entered first (most are at z 0).

### IDEA-66 — Built-in content for zones (2026-12-10)
**Owner's intent:** from the comparison with DyLOS, grandMA3, MagicQ, Titan and Madrix: CMDMX has no content of its
own; DyLOS ships factory generators (Plasma, Voronoi, Bouncing Balls, Metaballs, Matrix shapes, Fire, Steam).
**Proposed:** a set of generators and ready looks that ship with CMDMX and sit in the Media window and the Composer's
browser: fire, water, steam, metaballs, tunnels, bouncing shapes, gradients, starfields, all deterministic and
parameterised as FX-84's sources. **Phase:** 2 late (proposed). **Open:** which ten first; made as code or as shipped
video loops.

### IDEA-67 — Filters on zone layers and a corrected mapping (2026-12-10)
**Owner's intent:** from the comparison: DyLOS has keying and effect filters per slot and gamma, white and brightness
per mapping; CMDMX has tint, brightness, contrast and masks only.
**Proposed:** filters per layer (blur, edge, mirror, kaleidoscope, pixelate, hue shift, chroma and luma key, colour
grading) and per zone output gamma per channel, white balance and a brightness curve; the white emitter stays the
lamp's (owner decision on ZON-10). **Phase:** 2 late (proposed). **Open:** how many filters per layer; cost per tick.

### IDEA-68 — Zones that drive more than colour and dimmer (2026-12-10)
**Owner's intent:** from the comparison: grandMA3 can let a pixel's intensity drive an attribute such as tilt; a CMDMX
zone sets colour and dimmer only. Kept out of P2-16 on purpose (question 6) and now captured on the owner's word.
**Proposed:** a zone output per attribute: pan and tilt from the picture (movers that follow a shape or aim where the
picture is bright), zoom, strobe, or any attribute by brightness. **Phase:** 3 (proposed). **Open:** aiming in 3D needs
the visualiser's geometry (IDEA-41); position palettes as limits.

### IDEA-69 — Large rigs: compute, redundancy and maturity (2026-12-10)
**Owner's intent:** "Ook het draaien van grote rigs in de toekomst is een interessante stap. Meer compute zou dit
mogelijk moeten maken natuurlijk. Krachtigere processoren, bepaalde redundancy, volwassenheid daarin." The other
consoles spread a big show over processors, nodes or media servers; CMDMX runs everything in one daemon and is tested
to 2000 points per tick.
**Proposed:** measure first (universes, fixtures, zone points per tick on a given Mac); then use more cores (zones and
effects in parallel per universe), output processors on the network that take a share of the universes, and a backup
engine that follows the main one and takes over without a blackout (tracking backup), with the maturity that comes
from long runs and load tests. **Phase:** 5 or later (proposed). **Open:** our own processor hardware (with IDEA-23's
desk) or any Mac on the network; how a backup is told the main one is gone.

### IDEA-70 — Scribble strips on the desk (2026-12-11)
**Owner's intent:** "Ik had nog een HW idee wat we niet hebben meegenomen, scribble strips... a la behringer X32."
On the X32 each channel strip has a small LCD with a name, an icon and a backlight colour; the desk's faders today
carry only RGB keys, so the operator reads the legend off the touch screen.
**Proposed:** a small colour display per fader (a 0.96" 80x160 IPS TFT or a 1.3" OLED fits the 33 mm pitch, HW-05)
showing the playback's legend, its colour (halo) and its state (running cue, level, flash), driven by the strip's own
RP2350 (HW-11). The engine already has the data: legends, icons and halos per playback (PBK-37), and the Stream Deck
feedback that sends legend, colour and state to a key (CTL-50) is the same kind. **Phase:** 10, with the desk
(owner, 2026-12-11). **What it touches now:** `hardware.md` lists "scribble strips or displays per fader" under *Out of scope*; the
playback strip PCB (HWB-02) and the top plate layout (HWB-07) need the display's footprint and window, so the
in-or-out decision comes before HWB-02 starts. **Open:** on the playback strips only, or the preset strips too; one
display per fader or one wide display per strip; how text reaches the desk over USB-MIDI (HW-20: SysEx, as Mackie
Control does for the X-Touch's scribble strips) and whether CMDMX then also drives an X-Touch's strips through the MCU
profile; RS485 load at a page change (HW-37: frames ≤ 1 ms).

### IDEA-71 — Pre-vis by hand in CMDMXVIZ (2026-12-11)
**Owner's intent:** "Is het straks ook mogelijk om de lampen zelf te positioneren en de stage enzo ook te bouwen?
Zodat we ook echte pre-vis dingen kunnen gaan doen." Today a lamp is placed in CMDMX's Plan or by the assistant
(`patch.place_each`), and CMDMXVIZ follows; V3 builds the stage only through the assistant (`visualiser.md`, V3
owner decision 2: a panel only if missed).
**Proposed:** in the 3D window, a click selects a fixture or a part, a drag moves it on the deck plane (⌥ for height),
and a small panel shows its numbers to type. A fixture's move goes to the daemon as `patch.place` (one position
model: CMDMX keeps the places, PLN-01) and is an undo step there; a part's move is a scene command (VIS-32) and an
undo step in the stage (VIS-28). Adding parts from a palette (deck, truss, screen…). Together with V5's *select in
3D* it makes CMDMXVIZ a pre-vis tool like Capture. **Phase:** CMDMXVIZ track, a step after V3, before V4 (owner, 2026-12-11).
**What it touches now:** nothing yet; V3's server already gives the commands a panel needs. **Open:** a fixture
moved in 3D while the Plan window is open (both follow the daemon, so it should just work); snapping to a truss.

### IDEA-72 — Plots and paperwork for riggers (2026-12-11)
**Owner's intent:** "En plots renderen voor riggers etc.?" The brief rules plots and paperwork out at first
(`specs/visualiser-brief.md`, section 5: Vectorworks and WYSIWYG do that).
**Proposed:** CMDMXVIZ draws a plot from the stage and the patch: a top view and a front view to scale (1:50, 1:100),
each fixture as a symbol by kind with its number, address, mode and orientation, trusses and pipes with their names
and heights, a legend and a title block; plus a fixture schedule (number, type, mode, address, truss, position) and a
power and weight sum where profiles carry it. Exported as PDF; the show report (SHW-25) can link it. Needs the stage
(V3) and is best with GDTF bodies and real names (V4). **Phase:** CMDMXVIZ track, after V4 (owner, 2026-12-11). **What it
touches now:** the brief's section 5 line now points here. **Open:** DWG or DXF too, or PDF
only; symbols of our own or a standard set; the paper sizes the riggers at the church use.

### IDEA-73 — Handles to move and turn in CMDMXVIZ (2026-12-12)
**Owner's intent:** "voor het plaatsen van fixtures wil ik handles, met snaps op de 45 graden, evt. 22,5, 90 etc.
Net zoals in Fusion, of een Slicer." V3b moves by dragging the selection on the deck plane (⌥ for height) and turns
only by typed numbers; it put a rotate handle out of scope (`visualiser.md` V3b, question 7: "a rotate handle in 3D is
a build of its own").
**Proposed:** a gizmo on the edit selection (VIS-37), drawn at its centre and the same size on screen at any zoom:
- three arrows (x, y, z) that move along one axis, snapping to `plan_grid` (VIS-38);
- three rings that turn about `rot`, `tilt` and `roll` (PLN-33's order), snapping to a step: 15°, 22.5°, 45° or 90°
  (a setting, 45° by default), ⌘ for free, the angle shown while dragging;
- the same for stage parts, sent as one `scene.edit_each`; fixtures as one `patch.place_each`, one undo step per drag.

A many-fixture selection turns each about its own centre or about the selection's centre (a choice, as in Fusion).
**Phase:** CMDMXVIZ track, after V3b, before V4 (owner, 2026-12-12); spec V3c, `visualiser.md` VIS-48..52 (VIZ-07). **What it touches now:** nothing;
VZB-14's typed `rot`/`tilt`/`roll` and VZB-13's drag stay. **Open:** the default step and
which steps to offer; turning a group about its centre or each on its own; a handle in the global frame or the part's
own (Fusion's local/global switch); whether a lamp hung on a bar may only turn about the bar.

### IDEA-74 — Adjustable ambient light in CMDMXVIZ (2026-12-12, VZB-15 run)
**Owner's intent:** "het omgevingslicht is te donker! Dat moet ook instelbaar worden." The ambient light is a fixed
300 cd/m² (`cmdmx-viz/src/rig.rs`, `AMBIENT`), kept low so pools of light show; while placing by hand the stage is
hard to see. **Proposed:** a house-light level the operator sets in the window (a key or a slider, 0–100 %), kept with
the stage so a show opens as it was left; perhaps a brighter default while editing and the show level while
programming. **Phase:** CMDMXVIZ track, beside V4 (owner, 2026-12-12); spec V3e, `visualiser.md` VIS-59..62 (VIZ-09). **What it touches now:** nothing.
**Open:** kept per show or per Mac; a key, a slider or both; does it follow a DMX channel (house lights on a fader).

### IDEA-75 — A finer step for height in CMDMXVIZ (2026-12-12, VZB-15 run)
**Owner's intent:** in the run, an ⌥-drag "ging in stappen van een halve meter". VIS-38 snaps every move to the
show's `plan_grid` (PLN-02), 0.5 m in *Kerk*: fine on the floor, coarse for a height (3.75 m under a truss is only
reached by typing it, VIS-40). **Proposed:** the up-and-down drag snaps to a finer step of its own (0.1 m, or a tenth
of the grid), or IDEA-73's handles bring their own steps. **Phase:** CMDMXVIZ track, with IDEA-73 in V3c: VIS-51 (owner, 2026-12-12, VIZ-07 question 6).
**What it touches now:** nothing. **Open:** a step of its own or a fraction of the grid; does ⇧ give a finer step.

### IDEA-76 — Realistic beam falloff in CMDMXVIZ (2026-12-12)
**Owner's intent:** "de licht bundels hebben ook een iets meer realistische falloff nodig. Nu zijn het allemaal spots
lijkt het, terwijl we natuurlijk ook washes enzo hebben." Today every cone is see-through with one even brightness to
its edge, and every pool is a spot light whose soft rim is a fixed 80 % of its angle (`rig.rs`), so a 25° wash looks
like a 25° spot. Nothing in the spec covers this: VIS-10 gives one beam angle per kind, VIS-11 an even cone, and V4's
VIS-46 reads only `BeamAngle` and `BeamRadius` from GDTF.
**Proposed:** each beam gets two angles and a falloff, as lighting data has them:
- a **beam angle** (where it is still half as bright as the centre) and a **field angle** (where it is a tenth), so
  the light fades between them instead of stopping;
- a profile by kind until GDTF brings the real values: a wash or PC soft (field about twice the beam), a fresnel very
  soft, a spot or profile hard (field a little wider than the beam), a par in between, a bar cell soft;
- the cone brighter in the middle and fading towards its rim and along its length; the pool with the same soft edge
  (the spot light's inner and outer angle from the two angles), and dimmer with distance;
- in V4, GDTF's `FieldAngle` and `BeamType` (Wash, Spot, PC, Fresnel…) replace the kind's defaults (amends VIS-46).

Focus and a sharp gobo edge stay with V5 (VIZ-03's question 2).
**Phase:** CMDMXVIZ track, a small step after V3c with the kind's defaults, before V4, which adds GDTF's values
(owner, 2026-12-12); spec V3d, `visualiser.md` VIS-53..58 (VIZ-08). **What it touches now:** nothing. **Open:** whether the zoom changes
the softness too; how bright a soft cone may be before haze (V5) makes it a real beam.

### IDEA-77 — Operate the console from a second Mac (2026-12-13)
**Owner's intent:** "0.13.0 moet eigenlijk de release worden met de remote control erin. Dus dat ik op een 2e mac ook de
sessie kan openen" and "DMX overnemen hoefde nog niet van mij. Eerst bedienen en meekijken. Dus wat je op Mac 2 bedient
zie je ook op Mac 1 veranderen." The full app on Mac 2 operates Mac 1's engine live; the output stays on Mac 1.
**Triage:**
- Phase: ships in **0.13.0**, the release after the service candidate 0.12.0 (owner, 2026-12-13). Spec `link.md`
  LNK-01..18 (P2-17).
- Related, not repeated here: IDEA-06 (our own web remote with a password, phase 2) and its first slice RMT
  (`remote.md`, the phone's patch page on its own LAN listener with a login), whose login code this reuses with a
  listener and password of its own; IPC-01 (the app's port is loopback only, and stays so); IDEA-34 (multi-user,
  phase 3: a programmer per user), which this does not do, as both Macs share one programmer; IDEA-37 / REL-31 (an app
  takes over when another engine on the same Mac goes), which must never fire for a remote app; IDEA-69 (tracking
  backup: taking over the output when Mac 1 goes), later.
**What it touches now:** the daemon (a third listener, a login, Bonjour), the app (connect, stay connected, what waits
for Mac 1), `release.md` REL-26 (0.13.0 between 0.12.0 and 1.0.0), `assistant.md` AST-06 (`link.*` refused).
**Open questions:** answered: the owner accepted P2-17's recommendations (2026-12-13, "akkoord, alles"). Left for later: TLS with a certificate Mac 2
pins on first contact; media import from Mac 2's disk; CMDMXVIZ and surfaces on Mac 2; a programmer per Mac (IDEA-34).

### IDEA-78 — A showcase show for the site and demos (2026-12-13, VZE-12 spec)
**Owner's intent:** on the site's CMDMXVIZ screenshot: "Echt spectaculair is de show nou nog niet echt he... Moet dat
niet mooier?" and "Misschien ook de rig interessanter maken? Ground package erin, wat leuke fixtures? etc?"
**Triage:**
- Phase: right after VZE-12, beside phase 1 (owner, 2026-12-13: "Ja, direct erna"). VZE-12 ships first with the best screenshot
  *Kerk* gives today; this show's screenshot replaces it, which WEB-38 allows without a spec change.
- Shape: a show file in the repo (not *Kerk*, not the Demo show that must never run on the real rig), built through
  the app or the assistant: a truss and a ground package, GDTF movers, washes and beams, a few looks in LEE gels.
**What it touches now:** a show file and its screenshots in `docs/screenshots/`; CMDMXVIZ draws only what it can today
(GDTF bodies, VZB-17; trusses as stage objects need VZB-16, the CMDMXVIZ session's row); MVR import (PAT-53) could bring
a rig in from another program.
**Open questions:** which fixtures (GDTF files we may ship in the repo); a truss before VZB-16 lands, or wait for it;
haze in CMDMXVIZ (not built) for visible beams in a photo.

### IDEA-79 — CMDMXVIZ's window: sidebar and inspector (2026-12-13)
**Owner's intent:** "De knoppen bovenin, eigenlijk lelijk, ik wil een nette sidebar links met iconen, of bovenin, rechts
wil ik een nette property view, met de properties van een fixture. Uitgebreider dan nu en mooier." And: "Wat zijn de
cijfers die nu op het podium staan? Ik kan ze niet plaatsen" (the numbers of fixtures without a place, VIS-06's row).
**Phase:** CMDMXVIZ track, next; spec V3f, `visualiser.md` VIS-63..66 (VIZ-10). **What it touches now:** `ui.rs` (the row
of buttons, the panel). **Open:** in the spec's questions.

### IDEA-80 — Split views in CMDMXVIZ (2026-12-13)
**Owner's intent:** "Beeld moet in 2 of 4 te splitten zijn zoals vroeger in 3d studio max bijvoorbeeld, 1 3d weergave en
een front en side ofzo. Waar men dat wil natuurlijk! Vrij te assignen. 1 view is ook gewoon oke en mag zoals het nu is."
**Phase:** CMDMXVIZ track, after IDEA-79; spec V3f, `visualiser.md` VIS-67..71 (VIZ-10). **What it touches now:**
`camera.rs` and `edit.rs` (one camera today). **Open:** in the spec's questions.

### IDEA-81 — Multi-cell fixtures drawn as built (2026-12-13)
**Owner's intent:** "Multicell fixtures moeten goed worden weergegeven." Today every fixture with cells draws them as a
bar's, lenses in a line, while a moving wash with pixel rings has its cells as rings on one lens. **Phase:** CMDMXVIZ track,
beside IDEA-79; spec V3f, `visualiser.md` VIS-72..75 (VIZ-10). **What it touches now:** `rig.rs`, `gdtf.rs` (only the
first `Beam`). **Open:** a layout per profile (QLC+'s `Layout`) when a fixture is not built as its kind.

### IDEA-82 — Haze in CMDMXVIZ (2026-12-13)
**Owner's intent:** "Eerst haze dacht ik?", then, on hearing the brief put it in V5: "Ja, ik wil hem wel eerst, want dan
zien we ook beter in het vervolg wat de app doet." **Phase:** CMDMXVIZ track, before V3f's builds; spec V3g,
`visualiser.md` VIS-76..79 (VIZ-11). **What it touches now:** `rig.rs` (`BEAM_GAIN`, one fixed cone brightness).
**Open:** a hazer's DMX driving the level. The look goes on in IDEA-85.

### IDEA-83 — Easy mode for volunteers (2026-12-14)
**Owner's intent:** "Idee, vrijwilligersmode, we moeten iets zien te vinden om dik met lightkey te kunnen concurreren, dus
ik dacht een soort vrijwilligersmodus die minder daunting is voor leken." Non-experts run a show without being daunted:
compete with Lightkey on ease without giving up the console's power.
**Shape, as decided by the owner:** "Het moet in eerste instantie in de app, in een los scherm, die makkelijk te vinden is,
of tijdens het opstarten kan je kiezen, regular of basis ofzo? Je krijgt hetzelfde project, maar andere indeling, alleen
playback geen programmer, gebasseerd op looks die vooraf gedefinieerd zijn. De easy mode is door de LD te bouwen en klaar
te zetten, er komt dus ook geen optie easy mode als de view niet opgebouwd is!"
- In the app first: a separate screen that is easy to find; it can also be chosen at launch (Regular or Easy).
- The same show, a different layout: playback only, no programmer, based on looks the LD has defined in advance.
- The LD builds and sets up the Easy view. A show without one offers no Easy option at all.
**Triage:**
- Phase: 2 (owner, 2026-12-14), and usable at the first service (VS4-03): "Fase 2 is goed, want ik wil dat het bij de
  eerste kerk run (dat is nog wel steeds ons meetpunt) al gebruikt kan worden!" The phase groups the work, it is not
  the order: it is planned now and lands before VS4-03.
- Module: UI; playbacks and cue lists, and the show file (the view is stored in the show) as likely touch points.
**What it touches now:** existing looks and playbacks; console mode (UI-26) and the lock with its lock code (UI-38,
UI-85), the likely way out of Easy mode; the phone remote (IDEA-42, `remote.md` RMT) and the assistant as possible
later extensions.
**Open questions:** can a volunteer change anything beyond playback, such as intensity or colour within limits the LD
sets; how the LD builds the view (picking looks, playbacks and cue lists onto a grid, or generated from the show's
looks); how you leave Easy mode (a code, or the lock); whether it comes to the phone or iPad later; which Lightkey
features it is measured against.
**Spec:** `easy.md` EZY-01..19 (P2-18), with a recommendation for each open question; builds EZB-01..05 in `BACKLOG.md`;
field research in `docs/research/easy-mode.md`.
**Answered:** the owner accepted every recommendation of P2-18 (2026-12-14, "Akkoord, alles").

### IDEA-84 — Field research before a spec (2026-12-14)
**Owner's intent:** "idee voor het harnas. Als er een spec geschreven wordt, moet het harnas inschatten of veld research
nodig is. Zo ja, dan moeten er research agents worden gestart die eerst met een resultaat terugkomen. Dit om te zorgen dat
we competetief blijven in het werkveld, maar ook om te zorgen dat we het wiel niet opnieuw uitvinden, beter goed gejat dan
slecht bedacht is een beetje het idee hierachter. Straigth up kopieren hoeft niet, maar inspiratie putten uit daarentegen..."
- Before writing a spec, the harness judges whether field research is needed.
- When it is, research agents study how other products solve it and report back first; the spec builds on that.
- To stay competitive and not reinvent the wheel ("better well stolen than badly invented"): take inspiration, don't copy.
**Triage:**
- Phase: harness, now (owner, 2026-12-14).
- Module: the harness, `CLAUDE.md` loop step 1, perhaps with a criterion module as `autoreview.md` has; findings in
  `docs/research/`.
**What it touches now:** `CLAUDE.md` step 1 *Spec first*; the existing `docs/research/` (for example `everyday-gaps.md`);
Titan is already the named behavioural reference. First applied by hand to the IDEA-83 Easy mode spec
(`docs/research/easy-mode.md`).
**Answered (owner, 2026-12-14):** the spec session decides whether research is needed, and every specs PR names its
research file or says why none was needed, checked in CI. The fixed comparison set is Titan, grandMA3, ChamSys, Eos,
Onyx, Lightkey and QLC+, extended per topic. Built now, in the harness, like auto-review.
**Specced (2026-12-14):** `specs/modules/research.md` RSC-01..09, build task RSB-01. The cost limit is proposed there
(RSC-04) and approved with it.

### IDEA-85 — The beam look in CMDMXVIZ (2026-12-14)
**Owner's intent:** stopping the haze build in its run: "Heel eerlijk, ik vind de bundels niet overtuigend, vooral niet
als ik het vergelijk met een capture sweden bijvoorbeeld"; "De bundel is alles! Daar valt of staat de hele viz tool
mee!"; then "Je mag het gerust een stap groter trekken!", with a research team on how WYSIWYG, Capture and others do it,
and whether Bevy is the right tool. **Phase:** CMDMXVIZ track, now; research `specs/visualiser-beams.md` (the first
use of IDEA-84's field research), spec V3h, `visualiser.md` VIS-80..85 (VIZ-12; approved by owner 2026-12-14).
**What it touches now:** `rig.rs` (the shells, `BEAM_GAIN`), `camera.rs` (`AcesFitted`), the Bevy features.
**Open:** beams cut by trusses (V3l, VZB-43..45 to build; `docs/research/beam-trusses.md`); focus, two gobos at once, prisms, iris
and frost.

### IDEA-86 — Tools and placing in CMDMXVIZ (2026-12-14)
**Owner's intent:** "ik vind de bar waar je dingen kan plaatsen vaag. Want ineens plaats je iets! Je zou eigenlijk
verwachten dat je daar eerst modifiers hebt, als zoomen, pannen etc. en dan een knop plaatsen en dat je dan dingen kan
plaatsen ofzo. Kan je nog ui/ux onderzoek doen hoe dit te verbeteren en intuitief te maken?" **Phase:** CMDMXVIZ track,
now; research `docs/research/visualiser-tools.md`, spec V3i, `visualiser.md` VIS-86..91 (VIZ-13; approved by owner 2026-12-14).
**What it touches now:** VIS-41 (a click adds at the middle of the view), VIS-63 (the sidebar's groups), VIS-12 and 69
(navigation), V3b's question 1 (no edit mode).
**Open:** a truss snapping end to end; turning while placing; a menu bar with Insert.

### IDEA-87 — A presentation app of our own, and an ecosystem (2026-12-16)
**Owner's intent:** "een ProPresenter achtige applicatie [...] die onze look and feel heeft. Belangrijk voor mij zijn
Blackmagic integratie, NDI, meerdere schermen, 1 centrale database aan nummers, schermopmaak, layouts, bediengemak,
snelheid, bij beamers edge blend en aanpassen van losse projectoren (corner pin enzo). Integratie met CMDMX"; "Ding is
inderdaad dat ik een ecosysteem wil ontwikkelen"; "het wordt een volledig eigen app die los kan draaien van de rest, dus
je kan ervoor kiezen om het systeem volledig te adopteren, of slechts een gedeelte."
**Where it lives now (owner, 2026-12-16):** a project of its own, apart from CMDMX: <https://github.com/Aottens/CMVERSE>
(working name CMVERSE), with the same harness. Its specs, research, questions and tasks are kept there; what follows here
is where it started. Here only what CMDMX itself has to change for the link gets a task, when that is planned.
**Shape, as decided by the owner:**
- An app of its own, complete without CMDMX or CMDMXVIZ. A user adopts the whole system or only a part of it.
- Together they know each other; the look and feel is the same.
**What follows from that (proposed):**
- No app needs another one to start, to open its files or to run a service; one that stops takes no other down.
- Each app keeps its own data. Connected, they refer to each other's songs and cues; there is no shared database that
  one of them must host. The central song library belongs to the presentation app and serves its own Macs.
- The links also work with other makers' products, over MIDI, OSC and NDI: CMDMX beside ProPresenter, our presentation
  app beside another console.
- Code is shared when the second app needs it, not as a platform built in advance.
**Triage:**
- Phase: a track of its own, after the first service on CMDMX (owner, 2026-12-16). A brief comes first, as
  `specs/visualiser-brief.md` did, with field research (ProPresenter, FreeShow, OpenLP and others).
- Proposed order: (1) songs, service list, layouts, audience and stage screens, NDI out, the link with CMDMX;
  (2) video, Blackmagic out, a second Mac; (3) corner pin, then edge blend.
**What it touches now:** nothing forced. Reusable: the media library's model (MED), the NDI loader (ZON-14, receiving
only), the login and Bonjour (LNK), the app's theme. Not reusable: `cmdmx-media`'s video, at most 256 px (ZON-13).
A timeline per song (TML) can refer to a song of this app in a later schema.
**Found so far (2026-12-16, first look, not field research):**
- CCLI takes no new partners for the SongSelect API (<https://documenter.gw.postman.com/view/metadata/TzseGkmA>).
- DeckLink Duo 2 and Quad 2: Blackmagic's page names a Mac Pro; in a Thunderbolt chassis not tried. UltraStudio
  Express HD gives fill and key
  (<https://www.blackmagicdesign.com/products/decklink/techspecs>,
  <https://www.blackmagicdesign.com/products/ultrastudio/techspecs>). Nothing tried on hardware.
- NDI's SDK is royalty-free, with terms on naming, linking and the EULA when its library is shipped
  (<https://docs.ndi.video/all/developing-with-ndi/sdk/licensing>).
**Open questions:**
- Licence and price for the whole: IDEA-21's free universe says nothing for this app or CMDMXVIZ. Free apart and paid
  together, a price per app, or one licence?
- Its name: "DMX" does not fit; is Colourmotion the name over all of them?
- How songs get in without the API: pasted text, files from SongSelect, an import from ProPresenter; which formats.
- What the song library is on two Macs: one that serves with a copy on the other, or files that sync.
- Who holds the service list when CMDMX and this app run together, and what *Next* does when one of them is gone.
- Whether screens on one Mac stay in step well enough for an edge blend with moving video; try it before promising it.
- macOS only, as CMDMX's app, or also Windows, where many churches run their presentation.

### IDEA-88 — One brand for the ecosystem (2026-12-18)
**Owner's intent:** stop waiting for the old Colourmotion logo (VS8-02 waited for it since October) and start a proper,
research-led design process for the whole ecosystem (IDEA-87): one serious logo family and a full house style for a new
website and promo material, without AI slop, conveying what the products offer.
**Decided (owner, 2026-12-18; DECISIONS the same day):**
- Endorsed family: CMDMX, CMDMXVIZ and CMVERSE each get a mark of their own, all built on one grid, typeface and colour
  system; Colourmotion is the maker ("… by Colourmotion") with a maker mark of its own.
- Claude does research, strategy, hand-constructed SVG marks and the system; at the refinement of the chosen mark the
  owner decides whether a human logo or type designer does a pass.
- The brand lives in a public repo of its own (proposed `Aottens/colourmotion`: masters, brand book, the umbrella
  website); the product repos take their assets from it. The name is confirmed before the repo is made.
- No waiting for the old logo (amends `brand.md` owner decision 4).
**Process (phases; the owner picks at the end of each):** 0 record; 1 research (field scan, ban list, craft, names and
domains); 2 brief; 3 three or four territories as reference boards; 4 mark sketches on a grid as a family, 16/32/1024 px,
dark and light; 5 refinement; 6 system and brand book; 7 applications (website, social, one-pager, slides, desk badge).
Every round is checked by a critic that sees only the ban list and the field scan.
**What it touches now:** VS8-02 (BRD-20..25), the website's placeholder files in `subprojects/website/brand/`, the
desk's colours (anthracite, walnut, off-white) as a source for the palette.
**Direction (owner, 2026-12-18):** B, the gel book, of three territories (DECISIONS the same day). Phase 4 draws the
marks in it: one swatch per app with its own cut, the maker mark a stack of three.
**Mark (owner, 2026-12-19):** K, the card (16 × 24 on a 32 grid), of three variants; the maker mark becomes the three
cards side by side, and CMVERSE takes L128 Bright Pink for L110 (`specs/brand-brief.md` section 12). Phase 5 refined
the cuts (two faders, the lens, now and next) and drew a one-card maker mark for 16 px (12.1).
**System (owner, 2026-12-19):** no designer's pass; the masters, their scripts and the brand book are in the public repo
`Aottens/colourmotion` (brief section 13). Phase 7, the applications, is next, in that repo: its
design work, brief and research moved there 2026-12-19 (owner); CMDMX keeps VS8-02 and BRD-20..25.
**Hosting (owner, 2026-12-29):** the owner's Hetzner server, around 1.0 (the domain is colourmotion.nl).
**Open questions:** who hosts the mail; a licence for the marks.

### IDEA-89 — Send a show to another CMDMX over the network (2026-12-18)
**Owner's intent:** "Kunnen we vanuit CMDMX de show pushen naar een andere CMDMX over het netwerk? Dat is een mooie
functie!" Seen while programming *Kerstmusical 2026* on the owner's Mac for the church Mac: each change had to be copied
by hand (the `.cmdmx.json` with its `.mvr`), with the risk of overwriting what was changed at the church since.
**Triage:**
- Today: the link (IDEA-77, `link.md`) lets Mac 2 operate Mac 1's engine, but the show stays on Mac 1 (LNK-10: Mac 2
  keeps no copy) and the transfer goes by hand.
- Proposed shape: *File › Send Show to a Mac…* picks a CMDMX found by Bonjour (LNK), logs in with its Network password
  (LNK-16) and sends the show with its side files; the receiving Mac stores it under the show's name in its show
  folder and never opens it or overwrites the open show on its own. Its operator sees a notice and opens it when
  they choose.
- Phase: proposed the release after 0.13.0, as it reuses the link's listener, login and discovery. Not before
  Christmas (the build pause).
- Second form (owner, the same evening): push from the remote. While linked, today every change made on Mac 2 acts on
  Mac 1's console at once (LNK-07: one programmer, one show). The wish is to edit on Mac 2 apart from the running show
  and push the result when ready, e.g. program next week's cues while the church Mac plays. That needs a show of Mac
  2's own beside the link, and pushing it back is IDEA-89's send; how the two meet (a whole show replaced, or only the
  changed cues, groups and palettes merged in, as Merge does, SHW) is not decided. The owner: "Weet nog niet hoe dit
  gaat werken."
**What it touches now:** nothing; later SHW (show files, SHW-15 names), LNK-10 and LNK-16..18 (listener, password, the
plain WebSocket: the show crosses the network readable), IPC (a new command), the manual's `remote.md`.
**Open questions:** the push from the remote: a whole show, or a merge of what changed? A show with the same name on the receiving Mac: refuse, ask there, or keep both with a suffix? Send
the media (video, images) as well, or only the show and the `.mvr`? Pull (fetch from the other Mac) as well as push?
Refuse a receive while the receiving Mac is playing a show, or only never touch the open one?

### IDEA-90 — Updates in the app (2026-12-19)
**Owner's intent:** after installing 0.13.0: "auto update in de app... zit er niet in, vet onlogisch". The app never
tells its user that a newer release exists.
**Triage:** two steps, both confirmed by the owner.
- Step 1, phase 1 (after the Christmas build pause): an update check. At launch the app asks GitHub for the latest release
  (`/repos/Aottens/CMDMX/releases/latest`); when it is newer than the running version it shows a quiet notice with the
  version and a download button that opens the release page. It never shows during a show, it can be turned off, and
  offline it says nothing. No Apple Developer account is needed.
- Step 2, later, once the Apple Developer account exists (VS8-08, notarisation): real auto-update with Sparkle
  (download, replace, restart with one click); it needs the signed, notarised build.
- Links: `specs/modules/release.md` lists auto-update (Sparkle) under *Out of scope*, and IDEA-20 says "updates in the
  app (Sparkle) come later"; step 2 changes both lines, step 1 fits beside them without touching them.
**What it touches now:** nothing; later `release.md` (new criteria, the Out of scope line), the app (the notice, a
setting to turn it off, the manual), and for step 2 VS8-08, the DMG build and the update feed.
**Open questions:** where the notice sits (the status bar or the Show screen)? Check at every launch, or once a day?
May an update be offered while a show is open but no cue is running? Step 1 gets its criteria and its task row when its
build is planned.

### IDEA-91 — Built-in generative colour fields for zones (2026-12-20)
**Owner's intent:** CMDMX ships its own moving colour fields as content for the Composer (ZON-18): cosine palettes,
noise, plasma, aurora, mesh gradients, swirl, and liquid or particle-like fields. Each is parameterised (speed, scale,
palette, direction). The fields are computed in CMDMX itself, so everything shipped is GPL-3.0-or-later.
**Colour:** from palettes and from real gel colours (LEE gels, Kelvin whites), not RGB primaries: the gel direction of
IDEA-02 and DECISIONS 2026-10-28 (gel numbers use LEE's published x, y; palettes store only the colour).
**Where it came from, and a licence line:** the owner found huegrid.app (theblanck), a proprietary shader-gradient
tool. Its licence forbids sublicensing and redistributing exports and presets, and its free tier is personal and
non-commercial only. **Never bundle HueGrid output, presets, exports or code in CMDMX.** Only publicly known techniques
(cosine palettes, noise, domain warping, mesh gradients) are inspiration, and each field is written from scratch.
**Triage:** a narrower slice of IDEA-66 (built-in zone content), which stays the general library (fire, tunnels,
bouncing shapes); this idea is the colour-field family and its gel-based colouring. Phase: 2 late, proposed with
IDEA-66, where zones (P2-14) and the media library (P2-15) live. The owner confirms the phase.
**What it touches now:** nothing. Later the Composer's media sources (`media.md`, FX-84's parameterised sources),
palettes and gels (PAL, PRG-67..70), and the CMDMXVIZ preview, which must show the same picture the output gets.
**Open questions:**
- Where is it computed: in the engine (UI contains no lighting logic, so the engine renders) on the CPU, or on a GPU in
  the app/CMDMXVIZ with the result sent back? Determinism, `cmdmx-core` having no I/O, and the hot-path no-allocation
  rule all weigh on it.
- Frame rate of the fields versus the DMX rate (a field at 30 or 60 fps against 44 Hz frames): sampled per tick, or
  interpolated?
- A media source (like a video loop) or an effect type (like FX generators)? It decides where it appears in the
  Composer's browser and how a show stores it.
- Which built-in set ships first (three or four fields), and does IDEA-66's "which ten first" become one list?
- A field's palette: a reference to a palette id (so it follows palette edits) or a copy?

### IDEA-92 — An independent LD tests every release candidate (2026-12-21)
**Owner's intent:** the first service on 0.13.0 (2026-12-20) showed usability gaps that the spec-driven tests and
reviews had all missed (FIX-141..143: the Composer only in the Window menu, no visible way back from remote mode, a
greyed item that looks broken). An independent lighting designer would have caught them. The owner wants an LD skill
that takes over part of the testing with a different eye and runs just before each release tag.
**Triage:** harness and tooling, not a product feature. The owner asked for it now, during the Christmas build pause,
so it can be used before the first release after Christmas. Spec `specs/modules/ld-review.md` (LDR-01..21) and one
criterion in `release.md` (REL-35); build LDB-01 (the skill, its scenarios, the check) and LDB-02 (a first trial run on
the installed 0.13.0).
**What it touches now:** the release steps (`release.md`), `check-tracking.py` (run files of an LD run), `BACKLOG.md`
(*Fixes from reviews*, where its findings go). No app or engine code.
**Open questions:** in the spec, *Owner questions* (which model plays the LD, the time box, rotation of scenarios).

### IDEA-93 — Say why a lamp stays dark (2026-12-22)
**Owner's intent:** in the venue the four movers did nothing with their dimmer at 100 % ("waarom doen mijn shehds op
dimmer 100% niks?"). The group master *Shehds* on 1.4 was at 0 ("Jup... lame"). The programmer said 100 %, and only a
right-click on the fixture tile (UI-57, *Now*) would have told why.
**The idea:** when the programmer opens a dimmer and nothing comes out, a line by the programmer names the cause:
"Shehds: held closed by group master 1.4". The causes the engine knows: a group master, the Grand Master, blackout, a
parked fixture, Blind. `why` (IPC-60) already gives masters per attribute.
**Triage:** phase 1 proposed, after 1.0; the owner confirms the phase.
**What it touches now:** nothing. Later the programmer (`programmer.md`), `ui.md` and perhaps the wire.
**Open questions:** a line by the programmer, a mark on the fixture tile, or both? Only at 0, or also when a master takes
most of the light away? One line for a selection held by several causes?

### IDEA-94 — Hazers and smoke machines as a level of their own (2026-12-22)
**Owner's intent:** the hazer kept blowing with its fader at 0 ("die blijft nu geven"). That is a defect (FIX-160), but
it showed that CMDMX treats haze like colour or position: the last value stays, and blackout and the masters do not
reach it.
**The idea:** the output of a hazer or smoke machine is a level that merges as a dimmer, so a fader at 0 is always 0. Per
machine the operator chooses whether blackout and the Grand Master reach it. Perhaps one fader holds all haze back,
so no cue can start a machine while it is closed.
**How others do it:** on ETC's forum users patch a hazer as two dimmers, haze and fan, choose per channel whether the
grand master is exempt, and some keep a haze inhibit submaster
(https://community.etcconnect.com/control_consoles/eos-family-consoles/f/eos-family/35350/). Titan's manual pages on
playback and fade modes say nothing about hazers.
**Triage:** phase 1. The owner chose it on 2026-12-23 over a change of fader mode 2 ("Ja, haze als dimmer"); the spec proposes after 0.14.0.
**What it touches:** `fixture-library.md` LIB-52..56, `patch.md` PAT-55 and 56, `showfile.md` SHW-53; its three questions stand there.

### IDEA-95 — A control surface held on its own page (2026-12-22)
**Owner's intent:** let a MIDI controller play a page that is not the one on the screen, "zodat je eigenlijk 2 rijen
faders in 1x kan doen": lock the controller to a page, not the fader, "want die verschuift dan mee over alle paginas".
The owner remembers this from Onyx; its manual pages we could reach did not confirm how it works there.
**The idea:** per enabled device a choice, *Follow the screen* (as now) or *Page n*. A device on its own page keeps its
faders, buttons and feedback there whatever the screen shows, and its own page keys turn only that device.
**What works today:** a binding to `fader 4.1` instead of `fader 1` is fixed to page 4 (CTL-05), one binding at a time.
**Triage:** phase 1, after 1.0 (owner, 2026-12-23).
**What it touches now:** nothing. Later the handle-relative targets, the Mackie profile's bank keys (CTL-32), feedback
after a page change (CTL-21), OSC clients and the Control screen.
**Open questions:** does the choice belong to the Mac, as mappings do, or to the show? What does a handle locked to every
page (PBK-07) do on the device's page: cover the slot there too, or not? Does the screen show which page a device is on, or
a second row of faders? What does Unfold (CTL-76) do on such a device?
**Outcome (2026-12-23, P1-48):** specified after field research (`docs/research/surface-pages.md`). The owner chose: the page keys
of a held controller turn only that controller, the screen shows a line with the names of the held page, and the choice is kept
on this Mac. Settled in the spec: a held page shows what the screen would show there, locked handles included; Unfold leaves a
held surface alone; Stream Decks and OSC clients can be held too. Onyx: no lock by that name found, but its *Wing IDs* let
devices keep banks of their own.

### IDEA-96 — The owner answers choices, not specs (2026-12-24)
**Owner's intent:** to approve specs and pull requests on his phone, without having to read whole specs. On the
proposal below: "klinkt goed, kan je dit uitwerken".
- A card with at most three questions in plain words, each a situation in a show, with an advice.
- A second Claude, which did not write the spec, reads it before the card goes out.
- After the build he sees screenshots or a short recording of the situation he chose about.
- Fixes and clarifications nobody notices need no card; what can darken a show gets one with a warning.
**Triage:** the harness, now (owner, 2026-12-24).
**What it touches now:** `CLAUDE.md` loop steps 1 and 3, the PR description, `check-tracking.py`. Not the risk gate: a
changed criterion stays red, so the owner still merges it.
**Open question:** may a spec change that an operator does not notice merge by itself (`choices.md`, *Owner question*)?

### IDEA-97 — A release time on Flash (2026-12-24)
**Owner's intent:** "als ik flash en dan loslaat, dat daar een release time op kan": letting a Flash go should fade the
look out over a set time instead of dropping it at once.
**The idea:** a time on the playback that Flash uses when it is let go: the intensity falls from full to where the fader
stands. At 0 s, the default, Flash works as now.
**What works today:** a released Flash follows its fader at once and ignores the fade-out time (PBK-26). If that kills the
playback (fader at 0), the release time fades only the attributes in the release mask, such as colour and position, not
the intensity (PBK-20); only a Release (PBK-22) fades the intensity over it (PBK-47), a fall Flash could use too.
**Elsewhere:** Titan's Flash has no times either; its key profiles offer a separate *Timed Flash* (release notes v15.0),
which by a forum answer uses the cue's own fade times (https://forum.avolites.com/viewtopic.php?p=17948). `playbacks.md`
lists Timed Flash as out of scope for phase 1.
**Triage:** phase 1, before 1.0 (owner, 2026-12-24); small. Next is its spec.
**What it touches now:** nothing. Later PBK-26 and Playback Options, the show file, and Flash from the screen, MIDI, OSC
and a Stream Deck alike.
**Open questions:** a time of its own per playback, or the cue's fade-out? A fade-in on the press too, as Titan's Timed
Flash? Does it hold for Swop, a latched Flash, cue lists, chases, group masters and unfolded cues? What does a second
press during the fall do: back to full at once?

### IDEA-98 — Playbacks on buttons, without a fader (2026-12-26)
**Owner's intent:** after making a look in the Composer: "waar zet je het neer? Ik heb geen playback knoppen gevonden,
alleen palettes. Misschien dat je een FX als playback wilt aanmaken, maar dat moet dan verplicht op een fader."
**The idea:** a window of playback buttons beside the faders: Record, tap an empty button, and a tap starts or releases the
look. Any playback can live there: a zone, a shape, a chase, a scene. And the Composer and the Effect window say where to
put what was made, with a Record of their own that arms the same Record.
**What works today:** a zone or a shape records as a fixture does: Record, then the legend of an empty strip, or into a
palette or a cue. Every playback takes a fader's handle.
**Elsewhere:** Onyx has *Virtual Playback Buttons*, pages of 100 buttons that hold cuelists, "instead of or in conjunction
with" faders, and records DyLOS into a cuelist
(https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Virtual_Playback_Buttons.htm). MagicQ's Playbacks
window shows all 202 playbacks as buttons and records to them (its manual, *Playback*). Titan saves a Pixel Mapper effect
to a playback (https://manual.avolites.com/docs/effects/pixel-mapper). In grandMA3 a bitmap's values go into a preset or
a cue (https://help.malighting.com/grandMA3/2.3/HTML/bitmap.html).
**Triage:** phase 1 proposed, before 1.0; the owner confirms the phase.
**What it touches now:** nothing. Later `playbacks.md` (virtual faders and executor buttons are out of scope there), `ui.md`,
`zones.md` ZON-18, the show file, and pads, Stream Decks and OSC, which could play the buttons.
**Open questions:** does a button hold its look at full, or with a level of its own? Toggle, or also Flash per button? Pages
of their own, or the faders' pages?

### IDEA-99 — An effects engine that explains itself (2026-12-26)
**Owner's intent:** "verder moet de FX engine misschien intuitiever, dat zou nog wel echt een ding kunnen zijn."
**What use showed so far:** a shape's speed seemed fixed while it followed a BPM master (FIX-194); the Speed slider and
wheel are useless at a mover's slow tempo (FIX-192, 193); it is not clear where a finished effect goes (IDEA-98).
**The idea:** first those rows; then watch the owner make one movement and one colour effect from nothing, note where they
stop to think, and design from that. Perhaps speed as seconds per round for movement, and a start speed per kind of effect.
**Triage:** phase 1, before 1.0 (owner, 2026-12-26).
**What it touches now:** nothing. Later `effects.md` and the Shapes workspace in `ui.md`.
**Outcome (2026-12-26, P1-49):** after three services the owner named the layout itself ("niet intuïtief") and said "Ja, werk uit" to a
direction from field research (`docs/research/fx-layout.md`); specified as FX-95..104.

### IDEA-100 — Effects that dip (2026-12-26)
**Owner's intent:** "ik wil ook fx kunnen doen die dippen in plaats van toevoegen ... Ik had de looks/cues op fader 1.1 en die laat ik gewoon
op 100% draaien, maar een relatief fx wat alleen toevoegt daarop zie je niet. Dus je moet ook negatief kunnen, zodat je het wel ziet." Only
an idea, the owner adds.
**What works today:** the highest level wins, so a dimmer effect on a second fader does not show on a look at full. A relative one shows half
its wave and lights lamps that were dark. In the programmer the blend *Multiply* does dip a running look, but not once recorded.
**Elsewhere:** `docs/research/fx-dip.md`; MagicQ has it per effect (*Minus*), Eos on an effect submaster.
**Triage:** phase 1, before 1.0 (owner, 2026-12-26).
**What it touches now:** nothing. Specified as FX-105..112.
