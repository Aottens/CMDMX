# Module spec: fixture-library (LIB)

Owner: `cmdmx-core::library` (model, parsing, conversion; pure) and `cmdmx-daemon` (reading files,
the bundled QLC+ library). Status: **LIB-01..16 approved by owner 2026-10-17 (P1-01); LIB-17 approved by owner 2026-10-17 (generic emitters); LIB-18 approved by owner 2026-10-17 (import conventions); LIB-14 detail and LIB-18 tolerance approved by owner 2026-10-17 (VS2-11); LIB-19..27 approved by owner 2026-10-23 (P1-14); LIB-28..35 approved by owner 2026-10-27 (P1-12); LIB-35 amendment approved by owner 2026-10-27 (VS2-43); LIB-36..39 approved by owner 2026-10-28 (P1-22, IDEA-32)**; LIB-47..51 approved by owner 2026-12-16 (#561); LIB-08 and LIB-47 extended: choices by the owner 2026-12-28, text checked by the spec reader. Decisions: ADR-006 (own
model, importers, QLC+ first), ADR-005 (target colour, direct emitters), ADR-010 (automatic
emitter mixing). Reference: QLC+ fixture
definition format (`.qxf`, `engine/src/qlcchannel.h` presets), Titan *Personality Builder*.

## Purpose
Every fixture in a show has a profile that says which channel does what. CMDMX does not
build its own library: it imports the open QLC+ library and lets the operator type a profile from
a channel list for anything missing. Whatever the source, the engine only ever sees one small
model, and a show carries the profiles it uses.

## Definitions
- **Profile:** one fixture type: `manufacturer`, `model`, `source` (e.g. `qlcplus:Shehds/…qxf`,
  `channel-list`), and one or more **modes**. Identified by `manufacturer/model`.
- **Mode:** `name`, `footprint` (channels), **attributes**, an optional **colour mixing system**,
  `virtual_dimmer` (true when the mode mixes colour but has no dimmer channel), optional
  **cells** and optional physical ranges (`pan_degrees`, `tilt_degrees`, `zoom_degrees`).
- **Cell:** one head of a multi-head mode, with its own colour components, emitters and
  optionally its own dimmer channel.
- **Attribute:** `name` (Dimmer, Pan, Tilt, Strobe, Zoom, Focus, White, Lime, …), `group`
  (I P C G B E S FX), `kind` (HTP/LTP), `channel` (1-based offset), optional `fine` offset,
  optional `slots` for wheel-type channels (ranges with a name and, for colour wheels, a colour), `default` (0.0–1.0, default 0), optional
  `locate` and `highlight` values, and `emitter` (true for an extra emitter, LIB-17).
- **Colour mixing system (ADR-005):** `RGB` or `CMY`, with the channel offset of each component.
  It is the fixture's one `Colour` attribute (group C, LTP). Extra emitters (White, Warm White,
  Cold White, Amber, Lime, UV, Indigo, and Cyan/Magenta/Yellow next to RGB) are ordinary C
  attributes marked `emitter`. A mode can have any number of them; a multi-cell mode has them
  per cell.
- **Import report:** per source channel: what it became (attribute, colour component, emitter) or
  "kept as a plain channel", plus warnings.

## Acceptance criteria

### Model and storage
- **LIB-01** A profile round-trips through JSON unchanged (`from_json(to_json(p)) == p`), keys in a
  fixed order (git-friendly, as SHW-02). The minimal test profiles of the scenario files stay
  valid as single-mode profiles (no mode name = mode "default").
- **LIB-02** A mode is rejected on load with a clear error if an attribute or colour component
  points outside the footprint, two attributes claim the same channel, or a `default`, `locate`
  or `highlight` value is outside 0.0–1.0. A rejected profile never reaches the patch.
- **LIB-03** An attribute that no source has proposed since the fixture was patched outputs its
  `default` (Showtec LED Par 56 "Mode" channel default 0 = RGB control, so the par does not run its
  built-in program). HTP attributes default to 0 (ENG-07 unchanged). The `Colour` attribute
  defaults to open white (1, 1, 1), so a fixture brought up on its dimmer alone shows white.
  A released LTP attribute (Colour included) holds its last value (ENG-07).
- **LIB-04** A `virtual_dimmer` mode outputs each colour channel as component × Dimmer, where Dimmer
  is a normal HTP attribute of that fixture without a channel of its own (Grand Master included).
  Emitters are scaled the same way, so Dimmer 0 or a Grand Master blackout darkens the whole
  fixture. Showtec LED Par 56 at Colour (1, 0.5, 0) and Dimmer 0.5 → R 128, G 64, B 0; U'King
  RGBL at Lime 1.0, Dimmer 0.5 → Lime 128. A mode with neither a virtual nor a real dimmer follows the masters in its light itself (ENG-34).

- **LIB-17** Emitters are generic: the engine recognises an extra emitter only by its `emitter`
  flag, never by its name, so every rule for emitters (direct wheels PRG-34, ADR-005 palette
  zeroing, LIB-03 defaults) holds for any number of them with any name. Each emitter name is
  unique within a mode (cell). Importers name an emitter after its preset (White, Amber, …);
  when two channels of a mode would get the same name (QLC+ has no Warm/Cold White preset, so
  both are `IntensityWhite` or colour hint White), each takes its channel name ("Warm White",
  "Cold White"). Cyan/Magenta/Yellow channels in a mode that also has Red/Green/Blue are
  emitters, not a CMY system (RGBACL par: RGB system + emitters Amber, Cyan, Lime). Loading a
  mode where `emitter` is set on an attribute outside group C, or where two emitters share a
  name, is rejected as LIB-02.

### QLC+ import (`.qxf`)
- **LIB-05** Preset mapping: `IntensityMasterDimmer`/`IntensityDimmer` → Dimmer (I, HTP);
  `IntensityRed/Green/Blue` → RGB system; `IntensityCyan/Magenta/Yellow` → CMY system, but
  emitters when the mode also has Red/Green/Blue (LIB-17);
  `IntensityWhite/Amber/UV/Indigo/Lime` → emitter attributes White/Amber/UV/Indigo/Lime (C, LTP);
  `ColorCTOMixer/CTCMixer/CTBMixer` → CTO / CTC / CTB (C, LTP, not emitters);
  `PositionPan`/`PositionTilt` → Pan/Tilt (P, LTP); `ShutterStrobe*` → Strobe (I, LTP);
  `ShutterIris*` → Iris (B); `BeamZoom*` → Zoom (B); `BeamFocus*` → Focus (B); `ColorWheel` →
  Colour Wheel (C); `ColorMacro` → Colour Macro (C); `GoboWheel`/`GoboIndex` → Gobo / Gobo Index
  (G); `PrismRotation*` → Prism Rotation (E); `Speed*` → Pan/Tilt Speed (S). Every `…Fine` preset
  becomes the `fine` offset of its coarse attribute.
- **LIB-06** Channels without a preset map by their QLC+ group: Intensity → I, Colour → C, Gobo → G,
  Prism → E, Shutter → I, Beam → B, Pan/Tilt → P, Speed/Effect/Maintenance/Nothing → S; the
  attribute takes the channel's name, LTP, default 0, and the report marks it "kept as a plain
  channel". A channel whose QLC+ colour hint names a colour (Red, Green, …) is treated like the
  matching preset. A channel that dims or closes the lamp follows LIB-47..50 instead.
- **LIB-07** Heads become cells: Shehds 19x15 "24 Channel" (three RGBW heads) → a mode with three
  cells, each with its own RGB components and White. The fixture as a whole still has one Colour
  and one White: setting them drives every cell (the master), so the fixture works before
  per-cell control exists. In the engine: a fixture attribute drives the mode's attribute of that
  name and the same-named attribute of every cell; Colour drives the mode's and every cell's
  mixing channels. Per-cell selection (`201.2`, Unfold) is a programmer task with its own
  PRG criteria (PRG-46..55); the model does not change for it.
- **LIB-15** Wheel-type channels keep their slots (and, by LIB-18, every channel with two or more ranges): for each QLC+ capability range its name, and for
  colour-wheel slots its colour (QLC+ `Res1`/colour hint) converted to a target colour (ADR-005),
  so a target colour can later pick the nearest slot. `ColorWheel` → Colour Wheel (C) with slots;
  `GoboWheel` → Gobo (G) with slot names.
- **LIB-16** Physical ranges are imported where the source has them (QLC+ `Focus PanMax/TiltMax`,
  `Lens DegreesMin/Max`): Shehds 19x15 → pan 540°, tilt 180°, zoom 8–55°. They are stored for
  degree display on the wheels and position palettes; nothing depends on them yet.
- **LIB-08** A mode that mixes colour but has no Dimmer gets `virtual_dimmer = true` (Showtec LED
  Par 56 "6 Channel"). A mode with both a master dimmer and colour channels does not.
  **A lamp with only emitters** (White, UV, Amber, … in the mode or its cells, and no colour mixing: American DJ UV COB Cannon,
  Varytec LED Bar 240/8 CW/WW) gets one too, when nothing in it dims once LIB-47..50 are done: no HTP attribute of group I but a haze level or its fan (LIB-52..54), and
  no channel with a dimmer's name that those criteria left alone (ADJ Fusion FX Bar 5's "Moon Flower Dimmer / Strobe": a Dimmer for
  its white LEDs would hide from PAT-54 that the rest stays lit), and not with one or two of red, green and
  blue (Chauvet COLORstrip Mini: "Blue", with red and green on a channel that also picks programs). In such a mode the emitters with the word
  *white* in their name have `default`, `locate` and `highlight` 1.0 and the others 0; without a white one, all have 1.0 (owner,
  2026-12-28). So the Dimmer alone, Locate and Highlight light the lamp white, with amber and UV off, as open white does for a lamp that
  mixes colour (LIB-03, PRG-38, PRG-39). This holds for QLC+ and GDTF files and wins over a 0 in the file; a value above 0 in the file stays. A typed channel list (LIB-11) follows the same rule. A profile already in a show changes only by
  Update from library (PAT-42), which is refused while something stored holds its light (PAT-54); blackout and the masters darken it without (ENG-34), and one the user saved in the library before (LIB-12) stays as it was saved. Tests `lib_08_…` (one and two emitters, per cell, a strobe beside them, numbered dimmers beside
  them, a part's dimmer, a channel list, output under the Grand Master, DBO and Locate, the whole set).
- **LIB-09** Every mode of the file is imported with its QLC+ name and footprint. Scenario test:
  the QLC+ files for Shehds LED Beam+Wash 19x15W RGBW Zoom, Showtec LED Par 56 and Pro-Lights
  LumiPar 7QPro are checked into `tests/fixtures/qlcplus/` with their expected profiles; the
  importer reproduces them exactly.
- **LIB-18** Import conventions (VS2-09, approved by owner 2026-10-17):
  - *Names.* A preset gives the attribute name of LIB-05; a channel without one keeps its QLC+
    name. When two attributes of one mode (or cell) would share a name, each takes its channel
    name; if that still clashes, ` 2`, ` 3`, … is appended.
  - *Slots.* Every channel with two or more capability ranges keeps them as slots (Mode,
    Program, Strobe ranges, not only wheels), so the operator sees "RGB Control" on the Showtec
    Mode channel. A slot gets a colour only from a single colour (`Res1="#rrggbb"`, or the older
    `Color` attribute); two-colour ranges (`ColorDoubleMacro`) get none.
  - *Colours.* QLC+ hex colours are sRGB: decoded to linear and taken as nominal primaries, as
    ADR-005 decision 3 does for fixtures (`#ff0000` → (1, 0, 0), `#808080` → 0.216 grey).
    Calibration (IDEA-03) replaces this, not the stored data.
  - *Defaults.* A channel's QLC+ `Default` value becomes the attribute default (n / 255);
    otherwise 0 (LIB-03).
  - *Heads.* A head's colour channels and emitters form a cell; any other channel of a head
    (its own dimmer, strobe) is a cell attribute too. Colour channels outside heads form the
    mode's colour system.
  - *Colour systems.* Red, Green and Blue together form an RGB system; Cyan, Magenta and Yellow
    form a CMY system only without RGB (LIB-17); an incomplete set becomes emitters named by
    colour.
  - *Physical.* A range of 0 (QLC+ "unknown") is not stored; a fixed lens stores min = max.
  - *Footprint.* A mode's footprint is its number of channels; channel numbers must be unique
    and below it (LIB-10).
  - *Tolerance* (VS2-11, from importing the whole QLC+ library): channel names are compared and
    stored without surrounding spaces; a channel listed in more than one head (a master dimmer
    in every head) belongs to the mode, not to a cell.
- **LIB-10** Malformed XML, a mode referencing an unknown channel, or a channel number outside
  the mode → the import fails with an error naming the file and the problem; nothing is added to
  the library. Unknown presets are imported as plain channels with a warning, not a failure.

### Profile from a channel list
- **LIB-11** The engine builds a profile from `manufacturer`, `model`, `mode` and an ordered list of
  channel types: Dimmer, Dimmer fine, Red, Green, Blue, White, Warm White, Cold White, Amber,
  Lime, UV, Indigo, Cyan, Magenta, Yellow, Emitter (with a name, e.g. "Royal Blue"), Pan, Pan
  fine, Tilt, Tilt fine, Strobe, Zoom, Focus, Colour Macro, or Other (with a name, group and
  default). Same mapping rules as LIB-05/08: U'King RGBL as `[Red, Green, Blue,
  Lime]` → Colour RGB on 1–3, Lime on 4, `virtual_dimmer = true`.
- **LIB-12** A profile can be edited after import or creation (attribute names, groups, defaults,
  locate/highlight values) and saved as a user profile; a user profile with the same
  `manufacturer/model` wins over the bundled QLC+ one.

### Library
- **LIB-13** The daemon serves the library: the bundled QLC+ set (fetched at build time from a
  pinned QLC+ commit, Apache-2.0 notice included) plus user profiles from
  `~/Library/Application Support/CMDMX/profiles/`. A search by text returns
  manufacturer, model and mode names without converting every file; a profile is converted when
  it is picked.
- **LIB-14** IPC (extends `ipc.md`): `library.search {"query":"shehds"}` → to the asking client only
  `{"v":0,"type":"library.results","items":[{"manufacturer":"Shehds","model":"…","modes":["16 Channel","24 Channel"],"source":"qlcplus"}]}`
  (at most 50 items); `library.import_report {"manufacturer","model"}` → the report;
  `library.save_channel_list {...}` → creates a user profile (LIB-11). Errors as IPC-06.
  Detail (VS2-11, approved by owner 2026-10-17): a search matches when every word of the query occurs,
  case-insensitively, in "manufacturer model"; results are sorted by manufacturer then model, a
  user profile is listed as `"source":"user"` and hides the QLC+ entry with the same
  manufacturer/model (LIB-12). Replies go to the asking client only:
  `{"type":"library.import_report","manufacturer","model","report":{"channels":[{"mode","channel","source_name","became"}],"warnings":[…]}}`
  (a QLC+ entry; a user profile has no import report → error);
  `library.profile {"manufacturer","model"}` → `{"type":"library.profile","profile":{…}}` (the
  converted profile, for editing (LIB-12) and for the patch (VS2-12));
  `library.save_profile {"profile":{…}}` (LIB-12) and `library.save_channel_list {"manufacturer",
  "model","mode","channels":["Red","Green","Blue",{"Emitter":"Royal Blue"},{"Other":{"name":"Mode","group":"S","default":0.0}}]}`
  → validated (LIB-02), written atomically to the user profiles folder as
  `<manufacturer> - <model>.json`, answered `{"type":"library.saved","manufacturer","model"}`.
  The library is indexed in the background at daemon start; until then a search is answered
  with an error ("library is loading"). Output never waits for the library.

### Browsing the library (P1-14, IDEA-08; sketch `specs/ux/library-and-profile-editor.html`)
- **LIB-19** The index knows each mode's channel count without converting a profile: while
  indexing, a QLC+ mode counts its `<Channel>` entries and a user profile takes the mode's
  footprint. An index entry's modes are `{name, channels}`. Showtec LED Par 56 (QLC+) → "6 Channel"
  6, a user profile with a 3-channel mode → "3 Channel" 3; Shehds 19x15 → "16 Channel" 16,
  "24 Channel" 24. `library.search` (LIB-14) is
  unchanged.
- **LIB-20** Manufacturers: the index lists every manufacturer once, sorted case-insensitively,
  with its number of models (a user profile that hides a QLC+ one counts once, LIB-12). With a
  query, only manufacturers with at least one model matching it (the word rule of LIB-14), and
  the count is the number of matches. Wire: IPC-35.
- **LIB-21** Models: the models of one manufacturer, sorted case-insensitively, each with its
  modes (LIB-19) and source; with a query only the matches. With a query and no manufacturer,
  the matches across all manufacturers, sorted by manufacturer then model, at most 500 with a
  `truncated` flag. Without both it is an error. Wire: IPC-36.
- **LIB-22** The Add panel (app; replaces PAT-10's Add panel) is a full-width strip above the
  patch table, the Selected panel stays at the right. One search field over three columns:
  - *Manufacturer:* LIB-20's list for the current query, with counts. A selected manufacturer
    that no longer matches is deselected. On top, when it has matches, an entry **In this show**:
    the profiles of the patched fixtures (from the snapshot), whose modes come from the show's
    own copy (IPC-37), because a patch of a type the show already carries uses that copy.
  - *Model:* the selected manufacturer's models matching the query (LIB-21); with no
    manufacturer selected, every match, each prefixed with its manufacturer. A user profile
    carries a `USER` tag; each row shows its number of modes.
  - *Mode:* the picked model's modes with their channel counts; the first is preselected.
  Beside the columns: the pick ("Showtec Phantom 25 LED Spot · 11 Channel · 11 channels · user
  profile"), Count, Universe, Address, Number and Add as PAT-10, plus **Edit profile…** (LIB-23,
  disabled without a pick) and **New from channel list…** (LIB-26). Arrow keys move within and
  between the columns; Return adds when Add is enabled. Replies to an older query are dropped.
  Verified by `tests/manual/app-patch.md` (amended).

### Profile editor (P1-14, IDEA-13; ONYX's fixture editor as reference)
- **LIB-23** A full-screen profile editor ("Patch › Profile editor") opens from the Add panel's
  Edit profile… (on the picked model: the show's copy when the show carries it, IPC-37, else
  `library.profile`) or from the Selected panel's Edit profile… (the show's copy of that
  fixture's profile). It edits one mode at a time, chosen in a mode picker, opening on the
  picked or patched mode. Manufacturer and model are read-only. Left, the channels of the mode:
  channel, attribute name, group tag, kind, default (%), number of slots. Right, the selected
  channel: name, group (I P C G B E S FX), kind HTP/LTP, and Default, Locate and Highlight as a
  level in % with its DMX value. A fine channel reads "fine of Pan" and has no fields of its own;
  a colour-system component or emitter shows its role and keeps it (only its name and, for an
  emitter, its defaults change). + adds a plain channel at the end (name "Channel n", group S,
  LTP, default 0), − removes the selected one, ▲▼ move it; channel offsets follow the order.
  Cancel leaves without saving; unsaved changes ask once before leaving.
- **LIB-24** Slots: the selected channel's slots in a table (From, To, Name, and on group C
  channels a colour, entered as sRGB and stored as a target colour like LIB-18) over a bar from
  0 to 255 that shows each range; clicking a range in the bar selects its row. Editing:
  + Slot (on a channel without slots one slot 0–255, otherwise a Split), **Split** (the selected
  range in two halves; the lower half keeps name and colour), **Merge with next** (the selected
  range grows over the next; its name and colour stay), **Remove** (the neighbour below takes
  the freed values; when the first range is removed, the next one does). Gaps typed into From/To
  are allowed. Slots are stored sorted by From. Slots belong to the coarse channel; a fine channel
  has none.
- **LIB-25** Save sends the edited profile to the engine (IPC-38), all or nothing:
  - validated as LIB-02, plus: a slot with From above To, or two slots of one channel that
    overlap, is refused (only on this path; loading existing profiles is unchanged);
  - when the show carries a profile with this key, every mode a patched fixture uses must still
    exist with the same footprint, and no attribute that stored content (palettes, cues, playbacks, the
    programmer) holds for fixtures of this type may disappear;
    otherwise it is refused with a warning naming the mode or the attribute and where it is used
    ("Gobo is used by cue 1.3 of list 2");
  - on success the show's copy is replaced as one undo step "Edit profile Phantom 25 LED Spot",
    output follows on the next tick (an unproposed attribute outputs its new default, LIB-03),
    and then the user profile is written atomically (LIB-12), so it hides the QLC+ entry from
    then on. A failed file write after the show was updated is a warning ("Saved in the show,
    not in the library: …"). Undo restores the show's copy only, not the file.
  Scenario: the church Phantom 25 with Pan and Tilt defaults 0.5 saved → fixtures 201–204 with
  no Pan/Tilt in any source output Pan and Tilt 0.5 (16-bit with their fine channels) on the next
  tick.
- **LIB-26** New from channel list… opens the same editor on an empty profile with manufacturer,
  model and mode name editable; + adds a channel of a LIB-11 type (picked from the list, with a
  name for Emitter and Other). Save sends `library.save_channel_list` (LIB-11, LIB-14); the new
  profile is then picked in the Add panel.
- **LIB-27** Test: a **Test** toggle in the editor's header (red while on), enabled when the
  current selection holds fixtures of this profile ("Test on 201–204"). While on, clicking a slot
  sets the channel's attribute to the slot's middle DMX value ((From + To) / 2 / 255), and moving
  Default, Locate or Highlight sets the attribute to that level, both with `programmer.set`
  (IPC-39) for the selected fixtures of this profile: ordinary programmer values, which Clear
  removes. Leaving the editor does not clear them.

### GDTF import (P1-12; ADR-006 import order 3; approved by owner 2026-10-27)
GDTF (DIN SPEC 15800) is the manufacturers' own format: a `.gdtf` file is a zip archive with a
`description.xml`. It brings brand-name fixtures the QLC+ library lacks, and it can describe the
real colour of each emitter, which colour calibration (IDEA-03, phase 2) needs. Reference: the
GDTF 1.2 specification (`github.com/mvrdevelopment/spec`, Annex A for attribute names).

- **LIB-28** Pure import. `cmdmx-core::library::gdtf::import(bytes, source)` takes the bytes of
  a `.gdtf` archive (no file system; the zip is read from memory) and returns a profile and an
  import report, like the QLC+ importer. Parsing uses the `gdtf` crate (MIT, 0.3). The first
  fixture type of the file becomes the profile: `manufacturer` from its `Manufacturer`, `model`
  from its `LongName` (its `Name` when that is empty), `source` `gdtf:<file name>`. Every DMX mode
  is imported with its GDTF name; its footprint is the highest channel offset it uses.
- **LIB-29** Attribute mapping. The logical channel's attribute decides, `(n)` meaning any
  number (Annex A):
  - `Dimmer` → Dimmer (I, HTP).
  - `ColorAdd_R/G/B` and `ColorRGB_Red/Green/Blue` → the RGB system; `ColorSub_C/M/Y` and
    `ColorRGB_Cyan/Magenta/Yellow` → the CMY system, but emitters Cyan/Magenta/Yellow when the
    mode (cell) also has red, green and blue (LIB-17). `ColorAdd_C/M/Y` are always emitters.
  - Emitters (C, LTP, `emitter`): `ColorAdd_W` White, `ColorAdd_WW` Warm White, `ColorAdd_CW`
    Cold White, `ColorAdd_RY` Amber, `ColorAdd_GY` Lime, `ColorAdd_UV` UV, `ColorAdd_BM` Indigo,
    `ColorAdd_GC` Blue-Green, `ColorAdd_BC` Light Blue, `ColorAdd_RM` Pink.
  - `CTO`, `CTC`, `CTB` → CTO / CTC / CTB (C, LTP, not emitters); `Color(n)` → Colour Wheel (C);
    `ColorMacro(n)` → Colour Macro (C).
  - `Pan`, `Tilt` → Pan / Tilt (P, LTP); `Shutter(n)` and `Shutter(n)Strobe` → Strobe (I, LTP);
    `Iris` → Iris, `Zoom` → Zoom, `Focus(n)` → Focus, `Frost(n)` → Frost (B);
    `Gobo(n)` → Gobo, `Gobo(n)Pos` → Gobo Index, `Gobo(n)PosRotate` → Gobo Rotation (G);
    `Prism(n)` → Prism, `Prism(n)PosRotate` → Prism Rotation (E);
    `PanTiltSpeed`, `PositionMSpeed` → Pan/Tilt Speed (S).
    For `(n)` above 1 the number is appended ("Gobo 2", "Colour Wheel 2", "Strobe 2").
  - Any other attribute is kept as a plain channel (LTP, named by its `Pretty` name, else its
    `Name`), with its group from its feature group: Dimmer → I, Position → P, Color → C,
    Gobo → G, Beam, Focus and Shapers → B, anything else (Control, Video, …) → S. The report says
    "kept as a plain channel". LIB-18's naming rule (channel name, then ` 2`, ` 3`) settles clashes.
- **LIB-30** Channels and values.
  - *Fine bytes.* A DMX channel's `Offset` list gives coarse first: `1,2` → channel 1 with fine
    channel 2. A third byte (24-bit) is not used; the report warns, and it outputs 0.
  - *Virtual channels* (`Offset` "None") get no attribute and are listed in the report. A mode that
    mixes colour without a Dimmer channel gets `virtual_dimmer` by LIB-08, whatever GDTF
    relations say.
  - *Default and Highlight.* The default is the `Default` of the channel's initial function
    (GDTF 1.0/1.1: of the DMX channel); `Highlight` becomes `highlight`. A GDTF value `v/n`
    becomes v / (2^(8n) − 1): `128/1` → 0.502, `32768/2` → 0.500. GDTF has no locate value.
  - *Slots* (LIB-15, LIB-18). A channel's named channel sets become its slots; without named
    sets, a channel with two or more channel functions gets one slot per function, named after it.
    From and To are on the coarse byte; a range ends where the next begins. A slot on a colour
    wheel takes the wheel slot's `Color` (CIE xyY), converted to a target colour: xy to linear
    sRGB (D65), negative components clipped to 0, scaled so the largest is 1 (`0.3127,0.3290`
    → (1, 1, 1)).
  - *Physical* (LIB-16). Pan and Tilt store the span of their function's `PhysicalFrom`..`PhysicalTo`
    (−270..270 → 540°); Zoom stores min and max. GDTF's own default 0..1 counts as unknown and is
    not stored.
- **LIB-31** Cells from geometry. Every DMX channel names a geometry. When a mode's colour
  channels sit on two or more geometries (or geometry references), each of those is a cell, in
  order of its first channel, and every channel of that geometry belongs to it (LIB-18 heads);
  channels on any other geometry (a master dimmer on the body) belong to the mode. Channels
  instanced through a geometry reference get its DMX offset (`Break` offset of the reference,
  `DMXBreak="Overwrite"`). LIB-07 holds unchanged: the fixture's Colour drives every cell.
  Amended (FIX-259; the owner's choice, 2026-12-29): **parts with hue, or with only a dimmer.** Hue and saturation channels
  count as colour channels here (Martin MAC 401 Dual). A geometry with a Dimmer and no colour is a *dimmer part*. A dimmer part
  that holds every other part (in the geometry tree) is the master: its Dimmer belongs to the mode. The other dimmer parts are
  cells when there are two or more of them, none of them holds or lies inside another part but the master, and the mode has
  either no colour at all (Event Lighting StrobeX, with and without its master) or two or more colour cells. In every other
  case the Dimmer belongs to the mode, as before: a head with its Dimmer on the beam and its colour on the body stays one lamp.
  A part with neither colour nor a Dimmer (a strobe only) is no cell.
  A profile already in a show changes only by Update from library (PAT-42), which offers the cells once the GDTF is
  imported again (LIB-34). Until then the show's copy still matches its kept file (LIB-44, IPC-76) when it equals the import
  with or without this amendment, so CMDMXVIZ keeps the lamp's body. Tests `lib_31_…` (two hue parts, four dimmer parts, the
  same under a master, a master above colour cells, a dimmer on the beam of one colour head, one dimmer part beside colour
  cells, strobe-only parts), `lib_44_…` (an older copy keeps its file) and `lib_45_…` (both lamps keep their cells through an
  export and an import).
- **LIB-32** Emitter colours (for IDEA-03). When a colour component or emitter's channel
  function links an `Emitter` of the physical description that has a CIE `Color`, the profile
  stores its chromaticity as `cie: [x, y]` on that component or emitter attribute. An emitter
  with only a dominant wavelength, or no link, stores nothing (the report says so). Nothing reads
  `cie` yet; it round-trips (LIB-01), and LIB-02 rejects `cie` on an attribute that is not an
  emitter or with x, y outside 0..1 or x + y > 1.
- **LIB-33** Failure. Not a zip, no `description.xml`, malformed XML, no fixture type, or no mode
  left to import → the import fails with an error naming the file and the problem; nothing is
  added (LIB-10). A mode whose channels use a DMX break other than 1 is skipped with a warning
  (one fixture = one footprint, PAT). Unknown attributes are plain channels with a warning, not a
  failure. The daemon runs the import off the tick inside `catch_unwind`: a panic in the parser
  becomes an import error and output never waits.
- **LIB-34** Library. `library.import_gdtf {"path":…}` (IPC-45) makes the daemon read the file
  (at most 100 MB), import it, and save the profile as a user profile (LIB-12: atomic, in the
  user profiles folder, listed as `"source":"user"`, hides a QLC+ entry of the same
  manufacturer/model). An existing user profile with that manufacturer/model is replaced. The
  show's own copies of profiles do not change (SHW-01); profile edits stay with LIB-23..25.
- **LIB-35** App. The Add panel gets **Import GDTF…** beside New from channel list… (LIB-22). It
  opens a file panel for `.gdtf` files and sends IPC-45. On success a sheet shows the import
  report (mode, channel, GDTF name, what it became; then the warnings) and the new profile is
  picked in the Add panel; on failure the error is shown and nothing changes. Every report cell
  can be read in full: the Became text wraps onto more lines instead of being cut off with "…",
  and hovering a cell shows its full text. Escape closes the sheet like Done (Return still does
  too) (amended 2026-10-27, VS2-43). Verified by `tests/manual/app-patch.md` (amended).

Scenario tests (VS2-41): GDTF files written for this project, as `description.xml` sources in
`tests/fixtures/gdtf/<name>/` that the test zips in memory, each with its expected profile: an
RGBW par (a 4-channel mode with virtual dimmer and emitter colours, a 6-channel mode with Dimmer
and a Strobe channel with three functions), a moving-head spot (16-bit Pan −270..270 and Tilt
−135..135 with defaults `32768/2`, colour wheel with four coloured slots, gobo wheel, Zoom 10–40°,
Highlight on the Dimmer), a four-pixel bar (geometry references, master dimmer → four cells), and
one broken file per LIB-33 case. The `gdtf` crate's own `Generic@RGBW8@test.gdtf` (MIT) is
imported too, as a file not written by us. Found in VS2-41: the `gdtf` crate 0.3.0 rejects a
file with an emitter that has no `DominantWaveLength` or a wheel slot without `Color`, and does
not read a GDTF 1.0 `Default` on the DMX channel (the channel function's is used); VS2-42's
manual run checks a real GDTF-share file.

### Automatic emitter mixing (IDEA-32, ADR-010; approved by owner 2026-10-28)
The profile data behind ENG-20..24. Behaviour stays keyed on the `emitter` flag (LIB-17); names
only seed editable defaults.

- **LIB-36** A mode has `automix` (default false, written only when true; LIB-01 round-trips it).
  Multi-cell modes have one flag for all their cells. LIB-02 rejects `automix: true` on a mode
  without an RGB colour system (CMY or none). Every profile and show file without the field loads
  as today, with auto-mix off.
- **LIB-37** Emitter colour defaults. Switching `automix` on in the profile editor (LIB-39) gives
  every emitter of that mode without `cie` the default for its name, if any (case-insensitive,
  exact): White (0.3127, 0.3290, D65), Cold White (0.3135, 0.3237, 6500 K), Warm White
  (0.4366, 0.4042, 3000 K), Amber (0.5752, 0.4242, 590 nm), Lime (0.4100, 0.5500). Others (UV,
  Indigo, Cyan, …) get none and stay direct only until the operator enters a colour. A `cie`
  from GDTF (LIB-32) is kept. The defaults are written into the profile, so the engine never
  reads a name. LIB-32's "nothing reads `cie` yet" ends with ENG-20.
- **LIB-38** An emitter has `output` (0.25–4.0, default 1.0, written only when not 1.0): how bright
  it is at full compared with the light of its RGB equivalent (ENG-20, 21). A White LED twice as
  bright as the par's RGB white gets 2.0. LIB-02 rejects `output` out of range or on an attribute
  that is not an emitter.
- **LIB-39** Profile editor (LIB-23). On a mode with an RGB system the mode bar gets an **Auto-mix
  emitters** switch; on a CMY mode or a mode without colour it is absent. With the switch on, an
  emitter's detail shows CIE x and y (empty when unknown; both or neither, rejected as LIB-02
  otherwise), Output in %, and a status line: "Auto-mixed", or "Direct only" with the reason (no
  colour, outside the reference gamut). Switching on fills the LIB-37 defaults once; they show as
  ordinary values. Save follows LIB-23/25. Verified by `tests/manual/app-profile-editor.md`
  (amended).
- **LIB-40** (approved by owner 2026-11-04, P1-30) A plain dimmer is always in the library: `Generic` / `Dimmer`, source `"builtin"`, modes `1 channel` (Dimmer) and
  `2 channel 16-bit` (Dimmer, Dimmer fine), compiled into the daemon so it is there without the QLC+ folder. `dimmer`, `generic` and `generic dimmer` all find it. It behaves as a QLC+ entry: it cannot be
  overwritten, Edit profile starts a user copy, and a user profile `Generic/Dimmer` hides it (LIB-11). Test: `lib_40_…`.
- **LIB-41** (P1-39, E3; approved by owner 2026-11-08) `library.delete_profile {manufacturer, model}` removes a user profile: its file goes and the index
  lists it no more, so a QLC+ or built-in entry it hid is listed again (LIB-12). A QLC+ or built-in entry refuses ("… is part of
  the library"). Shows keep their own copy (ADR-006 decision 5), so nothing patched changes. No undo: the app confirms twice (UI-75).
  Tests `lib_41_…`.
- **LIB-42** (P1-39, E3; approved by owner 2026-11-08) `library.duplicate_profile {manufacturer, model, new_model}` saves a copy of any library entry as a
  user profile named `new_model` under the same manufacturer (LIB-12: atomic). A name already in the library, one that would land in another profile's file, or an empty one, refuses
  instead of replacing (LIB-14's save does replace). The reply is `library.saved` (LIB-14). Tests `lib_42_…`.

### Lamp macros and ranges (IDEA-52, IDEA-53, P1-45; approved by owner 2026-12-01)
- **LIB-43** **Macro slots** (IDEA-53). A slot (LIB-15) gains `macro`: `lamp_on`, `lamp_off` or `reset`, and `hold` in seconds.
  QLC+: a capability with `Preset="LampOn"`, `"LampOff"` or `"ResetAll"` (172, 186 and 446 of the bundled files carry them).
  GDTF: a channel set of a `LampControl` function whose name contains "on" or "off", and a function of `FixtureGlobalReset` or
  `ResetDevice` (Annex A names; checked against the bundled GDTF test files when built). `hold` is the number of seconds in the
  slot's name plus one ("Lamp On (3 sec)" → 4 s, "RESET (After 6 sec.)" → 7 s), else 5 s (P1-45 question 4). A profile without these
  imports as before. The profile editor shows and edits a slot's macro and hold, and a mode's pan and tilt range in degrees
  (LIB-16), so Flip and the macros work on a profile the source left without them. A patched fixture gets the data through Update
  from library (PAT-42). Tests `lib_43_…` on checked-in QLC+ and GDTF files.

### GDTF files for the visualiser (VIZ-06, `visualiser.md` V4; approved by owner 2026-12-12)
- **LIB-44** **Keep the GDTF file.** An import (LIB-34) also saves the original file next to the user profile it made,
  in the user profiles folder, under the profile file's own cleaned name (LIB-12's stem: `/`, `\`, `:` and control
  characters become `_`, no leading dot) with `.gdtf`, written atomically as LIB-12 writes the profile. So the file never
  leaves the folder, and it collides only where the profile itself does. The
  profile names it in `gdtf_file`, which is left out when there is none. A profile imported before this has no file
  until it is imported again. The show's own copy of a profile (SHW-01) carries no file.
  - **When it stands for the show's profile** (amended 2026-12-12, FIX-59). The show's copy can differ from the
    library's after a re-import (LIB-34), an edit (LIB-12, LIB-25) or a duplicate (LIB-42). So the kept file of the
    library profile with the show's profile's key is used for that show only when it matches: importing the file again
    (LIB-28, in memory, nothing written) gives a profile equal to the show's copy, field for field (manufacturer,
    model, modes, channels, attributes, slots, defaults and every other field), with `gdtf_file` and `source` left out
    (`source` names the original file, `gdtf:<name>`, and the kept file has the profile's stem). Otherwise the show has
    no kept file for that profile: SHW-49 makes one (LIB-45) and IPC-76 answers `null`.

  Tests `lib_44_…` (the file next to the profile, a re-import replaces both, a QLC+ profile has none, a model `../x`
  stays in the folder; the match: a show's copy as imported matches, also from a file whose name is not the stem, and a copy from before a re-import with other
  modes, an edited copy and a duplicate's copy do not).
- **LIB-45** **A GDTF from any profile.** `cmdmx-core::library::gdtf::export(profile) -> bytes` writes a GDTF 1.2 file
  for a profile that has no kept file. It holds:
  - the fixture type's manufacturer and model;
  - one DMX mode per mode, with its channels and attributes (LIB-29's mapping read backwards), its fine channels and
    its slots as channel sets;
  - a geometry by kind: a base, a yoke and a head with Pan and Tilt; one body otherwise; a beam per cell (LIB-31);
  - each beam angle from `zoom_degrees`.

  Pure, so it gets no file system and no time. LIB-28 imports it back to the same modes, channels, attributes and
  slots. Tests `lib_45_…` (a round trip of the Demo rig's profiles).

### Gobo pictures for the visualiser (VIZ-15, `visualiser.md` V3k; approved by owner 2026-12-15)
- **LIB-46** **A slot knows its gobo picture.** The QLC+ importer reads the picture a gobo range names (`Res1`, such as
  `Others/gobo00029.svg`) into the slot's `picture`: the path inside the QLC+ set's `gobos` folder. It is made by the
  importer only and never written to a profile file, a show or the wire, so no file changes and no schema moves;
  CMDMXVIZ imports the QLC+ file again to get it. A colour (`#…`), an absolute path or one with `..` gives none.
  - `scripts/fetch-qlcplus.sh` also fetches, from the same pinned commit, the pictures the fixtures name into
    `vendor/qlcplus/gobos/`, and fails when a named one is missing; the NOTICE names them.
  - `make-dmg.sh` puts the folder beside `fixtures` in the bundle, and `check-dmg.sh` fails when it is empty.

  Tests `lib_46_…` (a gobo range with its picture, a colour wheel without, `..` refused, a profile and a show written
  and read back are unchanged).

### Every lamp has a dimmer the masters reach (FIX-112; approved by owner 2026-12-16 (#561), every recommendation accepted)
Found in the run of FIX-107. Only QLC+'s own dimmer presets become the Dimmer (LIB-05); a channel described by hand,
even one named "Dimmer", comes in as a plain LTP channel (LIB-06). The group masters, the Grand Master and DBO act on HTP
only (ENG-06, GRM-06, PBK-30), so they pass such a lamp by: at full it stays at 255 with the Grand Master at 50 % and
under DBO (measured on five lamps, among them the Chauvet SlimPAR 38 and the Robe ClubSpot 150 CT). Its playback fader
does not dim it, `@ 50` does nothing, and the Plan mostly shows it dark.

In the QLC+ set of 1779 fixtures; the first row and the fourth are counted by the build of DIM-01, the others by a script that
stands in for the rules below (DIM-03 counts again):

| What the lamp has | Fixtures | Today |
| --- | --- | --- |
| A channel that only dims ("Dimmer", "Master Dimmer", "Intensity") | 69 | blackout and masters pass it by |
| One channel that dims and strobes ("Dimmer/Strobe", a "Shutter" with a dimming range) | 53 | the same |
| Only a shutter that closes and opens | 69 | the same |
| Colour mixing and a channel that only dims, so a virtual dimmer too (LIB-08) | 26 | blackout works; two dimmers, one of them hidden |

**What DIM-01 changed** (the old import against the new, every mode): 103 fixtures, 210 modes; no mode lost a channel and
the other fixtures are the same to the byte. 69 of them (118 modes) had no dimmer the masters reach, 26 (55 modes) lost the
virtual dimmer for their real one, and 19 (37 modes) had an HTP dimmer by another name or its fine byte on another dimmer;
eleven are in two of these. The script had 73 and 33. It went by name, so it also counted dimmers that do not rise from dark at 0
to full at the top (JB iRock 5C, Futurelight DJ-Color200, Proel Dreamlight 250, Chauvet Mega Strobe III) and, in the 33, channels
that also strobe, which are DIM-03's.

**What DIM-03 changed** (the same count, on top of DIM-01): 134 fixtures, 180 modes; no mode lost a channel and the others are the same.
75 fixtures (109 modes) have a split channel, 58 (70) a Dimmer that opens their only shutter, the iRock 5C one that runs down; 23 (29) lost
the virtual dimmer for the real one. Fixtures with a mode blackout passes by: 151, from 268; most are strobes without an open position, lasers and
fog machines, thirteen have a channel that could do it (FIX-127).

**What FIX-234 and FIX-235 changed** (the same count, by FIX-234's wider PAT-54): 30 fixtures (38 modes) have only
emitters and got a virtual Dimmer, one fixture
(MARQ, 2 modes) two HTP sides; every other mode is the same. Lasers and pattern LEDs beside such emitters (Stairville All FX Bar) are not
the Dimmer's, as with any lamp that mixes colour.

**What FIX-127 changed** (the same count, on top of DIM-03): 6 fixtures, 7 modes, all of which blackout passed by; every other mode is the same.
145 fixtures (171 modes) are left. A name may now say which of the lamp's modes it belongs to ("5ch", "8/10ch", "5ch mode": no number, no
unknown word), and a shutter's may say *shaking*, *blackout* and *must be open*. A range "Blackout Open" is open and "Blackout 0-100%" dims.
Seven of the thirteen stay as they were, and PAT-54 names them:
- *A part's dimmer* (LIB-47): ADJ Fusion FX Bar 5 (the moon flower; its white LEDs and lasers go on), Chauvet FXpar 3 and FXpar 9 (the pars, not
  the strobes; in the FXpar 9's 22 channels it would also drive out the virtual dimmer of the colours), MARQ Gesture Beam Wash 102 in 7 channels, until FIX-235
  (one for side A, one for side B; a letter cannot count as a number, as "B Dim" is the blue of the Shehds Big Bee Eyes).
- *Two dimming ranges* (LIB-49): Futurelight DJ-Color200, a spot and a wash on one channel; a Dimmer on one could not reach the other.
- *Lamp control:* Showtec Explorer 575. Split, its other half would be called Strobe and put the lamp out at 60–69, and lamp on would not leave
  while the Dimmer is at 0.
- *A name that says nothing of light:* lightmaXX Mini PAR Quad, "2ch Macro 1".

By the script the first three rows were 193 fixtures together, as two have one mode in the first and another in the third. A second count,
by what CMDMXVIZ's decoder lights instead of by name, found 122 where the script's first two rows gave 126. Beside these, 25
fixtures have two or more channels with QLC+'s dimmer preset: those clash, keep their channel names and are HTP, so blackout,
the masters and `@ 50` work and only the Plan shows them dark.

Research: `docs/research/named-dimmers.md`. From QLC+: what is an intensity is settled in the profile, not at the output.
From GDTF: one DMX channel may hold two attributes, each with its own range. From QLC+'s forum, as a warning: a master
that scales the whole byte pushes the lamp through its strobe. How the consoles' masters treat such a channel was not found.

- **Dark, dimming, open, strobe:** what a range of a channel does, read from its name ("Closed", "100-0%", "Strobe slow
  to fast", "Open"). CMDMXVIZ's rules for this (`cmdmx-scene/src/intensity.rs`, FIX-101, FIX-106, FIX-107) moved to
  `cmdmx-core`, one copy for the importer, the daemon and CMDMXVIZ.
- **Split channel:** one DMX channel that holds two attributes, a Dimmer with a range and what is left.

- **LIB-47** **Which channel dims.** Of a mode without an HTP attribute named Dimmer, the importers take the channel named exactly
  "Dimmer", else the first channel of group I that is a dimmer by its name, with QLC+'s dimmer preset or without: every word
  known, one of them a dimmer's, no number ("Dimmer 1", "Dimmer1") unless it is the only one. Without one, they take the channel named Shutter or Strobe that has a dimming range
  (LIB-49), else the shutter of LIB-50. A cell's channels are read the same way, and there the part may be named
  ("Group A Value", FIX-110). Outside a cell a part's dimmer ("Background Dimmer"), a curve, a speed and fog do not count.
  The importers are QLC+'s and GDTF's. A channel list (LIB-11) is no import: an `Other` channel stays what the user asked for.
  **A dimmer per side.** Two or more dimmers of a mode whose names differ only in one letter, and those letters run A, B, … without a
  gap ("A Master Dimmer" and "B Master Dimmer", MARQ Gesture Beam Wash 102 in 7 channels), count as numbered dimmers (LIB-48): they keep
  their names and become HTP, so masters, DBO and `@` reach each side. "G Dim" and "B Dim" (Shehds Big Bee Eyes) are colours: no A.
  In a mode with a virtual Dimmer (the same lamp in 15 channels) the sides stay as they are, as LIB-48 says of numbered dimmers.
  Tests `lib_47_…` (each kind from a real file of the set, and what does not count).
- **LIB-48** **A channel that only dims is the Dimmer.** When its ranges run from dark at 0 up to full at the top, or it
  has none, it becomes Dimmer (I, HTP) with its fine byte and slots. So masters, DBO, `@`, Locate, palettes and the
  Plan work as with any lamp, and a mode that mixes colour gets no virtual dimmer (LIB-08). A "Master dimmer" or "Total
  Dimmer" beside the dimmers of the lamp's parts becomes the Dimmer too; the parts keep their names. Several numbered dimmers
  ("Dimmer 1" to "Dimmer 4") keep their names and become HTP, unless a virtual dimmer already dims the mode. The report says
  "attribute Dimmer". Tests `lib_48_…` (the SlimPAR 38, the Par 64 Floor, the beamZ BT430's "Master Dimmer", a mode that had a
  virtual dimmer, a dimmer pack, the whole set: no mode loses a channel). Five points the build of DIM-01 settled:
  - *Direction.* Byte 0 is dark when its range says so ("Closed", "Off", "Black", "No function" below a dimming range) or is the
    low end of the dimming range; the top is full, or the high end. A range named 100 to 0 or bright to dark runs down, so the
    channel is not this criterion's, unless the ends count the dimming: the Martin Roboscan 518's "Full dimming 0–14, 100 -> 0
    15–239, No dimming 240–255" rises. The direction is also read of a single range, which is no slot (LIB-18).
  - *Down.* A channel that only dims but runs down (JB Systems iRock 5C, "Bright to dark" over 0–255) becomes a Dimmer with
    LIB-49's `range` and no partner: `{dark: 255, from: 255, to: 0}`. Built with the `range`, in DIM-03; until then it stays as
    it is and PAT-54 names it.
  - *One range, two things.* A range that names a strobe beside the dimming (beamZ MHL108, "Dimmer & Strobe" 11–255) does not say
    where it strobes: the channel stays as it is.
  - *Fine byte.* The fine byte belongs to the dimmer it names: "Master Dimmer fine" sat on the first dimmer of the mode (Clay Paky
    Tambora, DTS Katana).
  - *Parts that mix colour.* The virtual dimmer goes only when the new Dimmer reaches all colour: it is the mode's own, or every
    cell that mixes colour has one and no colour lies outside the cells. Else it stays, and a cell's Dimmer follows it
    (Chauvet GigBar IRC: "Strobe Dimmer" is its strobe's, the pars keep the virtual one).
- **LIB-49** **A channel that dims and does more is split.** It becomes two attributes on the same DMX channel: Dimmer
  (I, HTP) with `range {dark, from, to}` in DMX values, and the channel itself, LTP with all its slots, named Strobe (its
  own name when that is Shutter, Strobe, or Strobe is taken). Chauvet MiN Wash, "Closed 0–7, 100-0% 8–134, Strobe 135–239,
  Open 240–255" → `{dark: 0, from: 134, to: 8}`: a range that runs down is read from its name.
  `from` is always the dim end. A channel without a dark range ("Strobe 0–127, Dimmer 128–255" → `{dark: 128, from: 128,
  to: 255}`) gets `from` as its `dark`, the darkest it has. The Strobe's `default` is the file's when that
  byte is dark, dimming or open, else `from`: a lamp nobody told to strobe dims (ENG-27, step 3). LIB-02 allows two attributes on
  one channel only for such a pair, and refuses a `range` outside 0–255 or on another attribute; without a partner it allows
  one only on a Dimmer that runs down (LIB-48). What leaves
  is ENG-27. Tests `lib_49_…` (rising, falling, no dark range, a file whose
  default lies in the strobe, a pair that is not one, a JSON round trip).
- **LIB-50** **A lamp with only a shutter gets a Dimmer that opens it.** A shutter with a dark and an open range and no
  dimming one, in a mode without any dimmer and without colour mixing, is split too, with `from` equal to `to`, the first byte of the first open
  range: Dimmer 0 is dark, anything above is open. The report says "opens and closes, does not dim". A shutter that
  cannot close ("No strobe", "Strobe") gets nothing. Tests `lib_50_…` (the Eurolite TS-250; one that cannot close).
- **LIB-51** **GDTF files hold a split channel as GDTF does.** GDTF gives such a channel two logical channels, each with
  a *NoFeature* function over the other's range; today the import reads only the first. LIB-28 reads both into the pair of
  LIB-49 and LIB-45 writes the pair so. A GDTF channel whose Dimmer function covers part of the bytes gets its `range`.
  Tests `lib_51_…` (a file written by us and read back; a Dimmer over 0–139).

The profile editor (LIB-23) lists both rows of a split channel; its `range` is shown and not edited. Not in this spec: numbered
split channels (two fixtures) and lamps with no channel that darkens them (strobes, lasers, fog): PAT-54 names those with a channel of group I.

**Owner decisions (2026-12-16, #561: every recommendation accepted)**
1. The shared channel is split (LIB-49): it costs one build more, but the lamp then dims on its fader like every other, and it
   is how GDTF describes it.
2. A lamp with only a shutter gets a Dimmer that jumps open (LIB-50): blackout must be black, and 69 lamps come up on a
   playback fader. It also answers VIS-16's question: such a lamp is lit when its shutter is open.
3. A real dimmer takes the virtual one's place (LIB-48, 26 fixtures; the script had 33). VIS-16's other question goes away with it.
4. Shows you already have keep their profile until you press Update profile (PAT-42), which refuses while a cue holds the old
   name; PAT-54 says which lamps are concerned. *Kerk*'s profiles all have a real or a virtual dimmer, so nothing changes there.

Builds: DIM-01 + DIM-02 (the simple lamps and the warning, two S; blackout works for most after it); DIM-03 + DIM-04 +
DIM-05 (the split channel across profile, engine, GDTF and CMDMXVIZ, then the run; DIM-03 is the one M). The second
may have to be reverted alone: it changes what leaves at the output and the show's schema.

### Haze is a level (IDEA-94)
Status: the owner asked for it 2026-12-23 ("Ja, haze als dimmer"); approved by merging its PR. A hazer's output is imported as an ordinary value, so it
stays where the last playback left it, blackout and the masters pass it by, and in three cases it goes on with every fader at 0, also
in fader mode 2: a second Mode 2 look came on top and the first went out first; its playback group killed it (PBK-25); the programmer held
the haze when its fader went up. In the QLC+ set 49 of the 58 hazers and smoke machines come in so. Fader mode 2 does not change.

Research: `docs/research/haze-machines.md`. From Eos users and Titan's forum: patch the haze, and the fan, as dimmers. From Eos (*GM Exempt*) and
Onyx (*Exclude from Grandmaster*): a switch per fixture that keeps the masters off. From Eos: one master that holds all haze back, which
CMDMX has as a group master.

- **Haze level:** the attribute that sets how much a hazer or smoke machine puts out: group I, HTP, with the flag `haze`.
- **LIB-52** **The importer finds the haze.** In a mode of a QLC+ fixture of type *Hazer* or *Smoke* one channel becomes the haze level: the first
  whose name has the word haze, hazer, fog, faze, smoke or pump; without one the first with volume, output, amount, density, intensity or level. A name with
  a fan or blower counts only when no other fits; one with a time (duration, interval, delay, time), a
  colour or an auto program counts last, and only with one of the first six words in it (the ADJ Fog Fury Jett's *Fog & Random Colour Change*). It keeps
  its name, its fine byte, its slots and its default, so what a show stored stays valid. The report says "haze level". A channel that is a Dimmer by its preset
  (LIB-05) in a machine without lamps is the haze level under the name Dimmer. Hz-200 at Haze 100 %, playback at 50 % → 128; fader at 0 → 0, whatever the
  fader mode, the group (PBK-25) or the look on top did. Tests `lib_52_…` (over the set: 75 of the 79 modes have one, all but those of the ADJ Fog Storm,
  which has only times, and the MagicFX Eco2Jet, a CO2 jet; a machine with lamps; one with a time channel; the three cases above end at 0).
- **LIB-53** **A haze level is not light.** Locate, Highlight and its lowlight, and Rem Dim (PRG-23, 26, 28) leave it alone. A level typed with `@`,
  and the level keys, reach it only when no selected fixture has another dimmer: `701 @ 30` sets the haze, `201 Thru 701 @ Full` does not. It never
  counts as the mode's dimmer, so a smoke machine with LEDs keeps its Dimmer or virtual dimmer (LIB-08, 47..50), and the Plan and CMDMXVIZ do not
  show the machine as a lamp that is lit. Tests `lib_53_…` (one per tool; a selection with and without lamps; a machine with LEDs).
- **LIB-54** **The fan is a level too.** In a mode with a haze level the first channel named fan or blower becomes HTP in group S, also where LIB-06
  puts it in I (eight machines, such as the Martin JEM K1). So it goes to 0
  with its playback as the haze does, and `@` does not touch it. A fan anywhere else stays an ordinary value. Tests `lib_54_…` (the Hz-200; a K1,
  whose fan QLC+ counts as intensity: `@`, Locate, Highlight and Rem Dim leave it alone).
- **LIB-55** **GDTF.** `Haze(n)` and `Fog(n)` are read as haze levels and, in a mode with one, `Fan(n)` and `Blower(n)` as LIB-54 (LIB-29); the export
  writes a haze level as `Haze1`, its fan as `Fan1`, and reads them back the same (LIB-45). Tests `lib_55_…`.
- **LIB-56** **By hand.** The channel list (LIB-11) has the type *Haze*, and the profile editor (LIB-23) a tick *Haze* on a channel of group I that is HTP.
  Taking the tick off makes it an ordinary dimmer. Tests `lib_56_…`.

Two more criteria go with these: PAT-55 (keep the masters off a fixture) and PAT-56 (a show with the old profile). The schema step is SHW-53. To hold all
haze back, put the machines in a group with a group master (GRM-07): at 0 no cue starts them. The manual says so.

**Not in this:** those two machines, which stay as they are; a machine whose output channel does not go to off (MDG ATMe: its own on/off channel stays an ordinary value, and the manual says so); the bytes
where 100 % primes the machine (some Martins), as now; a warning that a machine runs for long; haze in CMDMXVIZ that follows the machine (IDEA-82).

**For the owner to decide** (merging accepts the recommendation)
1. Blackout and the Grand Master stop haze by default. **Recommendation:** yes, as with any dimmer; PAT-55 turns it off per machine.
2. The fan is a level as well (LIB-54). **Recommendation:** yes: at fader 0 all is still, as in *Kerstavond 2026* now, where both are patched as dimmers.
   No maker's manual we read asks for a fan that runs on under DMX.
3. When: phase 1, after 0.14.0. **Recommendation:** yes. Until then a hazer patched as dimmers does the same, but Locate and Highlight start it.

Builds: HAZ-01 + HAZ-02 + HAZ-03 (one behaviour through library, engine, patch and app; HAZ-01 is the one M).

## Out of scope (this spec)
Downloading from GDTF-share inside the app (it needs an account); GDTF's 3D models, gobo images,
DMX profiles (dimmer curves), mode masters and relations; modes over more than one DMX break
(LIB-33). The OFL
importer (later: QLC+ already covers most of OFL's budget fixtures); Lightkey profile import
(checked once a file is available); per-cell selection (PRG task, LIB-07); picking a colour-wheel
slot from a target colour (VS2-06 follow-up, LIB-15 provides the data); showing degrees on the
wheels (UX). In the profile editor (LIB-23..27): gobo pictures on slots (with the icon library,
IDEA-14), adding, copying or removing modes, renaming manufacturer or model, editing cells and the
colour system of multi-head modes, and ONYX's separate wheels linked to channels (slots stay per
channel, owner 2026-10-23).

## Open questions for the owner
1. ~~Shehds 19x15 Focus or Zoom?~~ Closed 2026-10-18 (VS2-13, owner): Lightkey calls it Zoom
   (10–60°); the church user profile renames it (PAT-16).
2. ~~Which QLC+ mode per church fixture?~~ Closed 2026-10-18: the Lightkey export gives them
   (`patch.md` PAT-16 table; Shehds 24 Channel).
3. ~~*(P1-14)* An edit that removes or renames an attribute that palettes, cues or the programmer
   hold for fixtures of this type: refuse the Save and name where it is used (LIB-25), or carry
   the values across a rename? **Recommendation:** refuse for now; a rename that carries values
   is a later task once someone needs it (the church renames were done at import, PAT-16).~~ Closed 2026-10-23 (owner): refuse.
4. ~~*(P1-14)* Test needs an absolute programmer value, which IPC does not have yet (only wheel
   steps and the command line). **Recommendation:** add `programmer.set` (IPC-39), the same as a
   wheel move to an absolute level, so Test is ordinary programmer content.~~ Closed 2026-10-23 (owner): `programmer.set`.
5. ~~*(P1-14)* One mode at a time in the editor, without adding or copying modes. **Recommendation:**
   yes; a profile with a missing mode is made from a channel list (LIB-26) for now.~~ Closed 2026-10-23 (owner): one mode at a time.
6. ~~*(P1-12)* Where do GDTF files come in? **Recommendation:** Import GDTF… picks a file, which is
   converted once and saved as a user profile (LIB-34), as ADR-006 says. The alternative, a GDTF
   folder indexed like the QLC+ set and converted on pick, keeps the original file but adds a
   third library source.~~ Closed 2026-10-27 (owner): as recommended.
7. ~~*(P1-12)* Importing a model that is already a user profile (perhaps one you edited)?
   **Recommendation:** replace it; the reply says so. Refusing would need a delete step first.~~ Closed 2026-10-27 (owner): as recommended.
8. ~~*(P1-12)* Test files. **Recommendation:** files we write ourselves (no licence question) plus
   the `gdtf` crate's MIT test file. A real manufacturer file (say a Robe or Showtec one you
   download from GDTF-share) is checked once in a manual run, and only committed if its licence
   allows.~~ Closed 2026-10-27 (owner): as recommended.
9. ~~*(P1-12)* Store emitter colours (LIB-32) now, although only calibration (IDEA-03, phase 2)
   uses them? **Recommendation:** yes: it is the reason GDTF is in phase 1, and an imported profile
   that lacks them would have to be imported again.~~ Closed 2026-10-27 (owner): as recommended.
10. ~~*(P1-12)* `cmdmx-core` gets bytes, not text, for GDTF (the zip is read in memory, still no file
    system), and the `gdtf` crate brings `zip`, `uuid` and a second `quick-xml` version into core.
    **Recommendation:** accept; writing our own GDTF parser is the larger risk. Recorded in
    `DECISIONS.md` once you agree.~~ Closed 2026-10-27 (owner): as recommended.
