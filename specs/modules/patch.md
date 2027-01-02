# Module spec: patch (PAT)

Owner: `cmdmx-core::patch` (pure) and `cmdmx-daemon` (IPC), patch screen in `subprojects/app`.
Status: **PAT-01..14 approved by owner 2026-10-17 (P1-11); PAT-09 wire details approved 2026-10-17 (VS2-12)**; PAT-15..18 (the church one-off, VS2-13) approved by owner 2026-10-18; PAT-09/10 amendment (modes dropdown, VS2-16) approved by owner 2026-10-18; PAT-19..25 (range edits, P1-15) approved by owner 2026-10-24; PAT-26..28: approved by owner 2026-11-02 (IDEA-35 batch A2, P1-26). PAT-29..36 (parking, IDEA-43, P1-35): approved by owner 2026-11-06. PAT-37..47 (batch E, P1-39): approved by owner 2026-11-08. Builds on `fixture-library.md` (profile + mode).
Behavioural reference: Titan *Patching* (fixtures from the library, user numbers, auto address).

## Purpose
Put the rig into the show: pick a fixture type and mode from the library, say how many, where
they start in DMX and which numbers the operator will type, and the engine places them without
overlaps. The patch is what the programmer, palettes and cues refer to, so it must be impossible
to end up with two fixtures on the same channel by accident.

## Definitions
- **Fixture:** `id` (internal, assigned by the engine at patch time, never shown, never reused;
  every reference in the show — selection, programmer, groups, palettes, cues — uses it),
  `number` (the user number the operator types and sees; unique; changeable), `name` (optional
  legend), `profile` (`manufacturer/model`), `mode`, `universe` (1-based), `address` (1–512),
  `handle` (its button position in the Fixtures window: page and slot).
- **Footprint:** the mode's channel count; a fixture occupies `address … address + footprint − 1`.

## Acceptance criteria
- **PAT-01** `patch.add` places `count` fixtures of one profile and mode: numbers from `number`
  upwards, addresses from `address` upwards, each starting right after the previous fixture's
  footprint. 6 × Showtec LED Par 56 "6 Channel" from number 221, universe 1 address 37 → 221–226
  at 37, 43, 49, 55, 61, 67.
- **PAT-02** A patch that would overlap an existing fixture's channels, run past slot 512, or reuse
  an existing number is refused as a whole (no partial patch), with a warning naming the first
  clash ("226 would overlap 301 at 1.67"). Nothing changes.
- **PAT-03** Without an `address`, the patch takes the first free run of channels big enough for
  all `count` fixtures in the given universe; without a `number`, the first free run of numbers
  after the highest used. Refused if no such run exists.
- **PAT-04** `patch.move` gives one fixture a new universe/address under the same checks as PAT-02
  (its own old channels do not count as a clash). Programmer values, groups and recorded data
  follow the fixture because they refer to its id.
- **PAT-05** `patch.remove` removes fixtures. They leave the selection, the programmer and
  every group; the frame channels they used drop to 0 at the next tick. Removal is always allowed
  in phase 1; recorded data referring to a removed number is ignored with a warning on load
  (SHW-08 rule for dangling references).
- **PAT-06** `patch.renumber` changes a fixture's user number to an unused one; nothing else
  changes, because every reference uses the id. Renumbering 201–208 to 1201–1208 leaves groups,
  programmer values and recorded data untouched; `1201 Enter` now selects what `201` did.
- **PAT-12** User numbers are resolved to ids at the edges: the command line (PRG-08) and remote
  surfaces take user numbers; IPC messages and the show file carry ids, and the snapshot's
  `fixtures` list maps id → number for display. Internal ids are never reused after removal, so a
  stale reference can never point at a different fixture.
- **PAT-13** `patch.change_mode` gives a fixture another mode of its profile. Attributes are matched
  by name; programmer values and recorded data for attributes the new mode lacks are dropped with
  a warning; a bigger footprint is checked as in PAT-02 and refused on a clash.
- **PAT-14** Handles (Titan fixture buttons): a patch assigns each new fixture the next free slot in
  the Fixtures window in patch order (pages of `handles_per_page` slots, a setting, default 40); `patch.handle {id, page, slot}` moves a button to a free slot
  (or swaps with the occupant). The Fixtures window (IPC-15) shows fixtures by handle.
- **PAT-07** A fixture patched with a mode that has `virtual_dimmer` gets a Dimmer attribute
  without a channel (LIB-04); the patch list shows it as "virtual dimmer".
- **PAT-08** The patch is part of the show file (`patch` key, SHW-01) together with the profiles
  it uses (ADR-006 decision 5); loading a show re-runs the PAT-02 checks and reports clashes as
  warnings instead of refusing the show.

### IPC and app
- **PAT-09** IPC (extends `ipc.md`): the snapshot's `fixtures` entries become `{id, number, name,
  profile, mode, universe, address, footprint, virtual_dimmer, handle}`; a `fixtures` delta is
  sent after any patch change. Commands: `patch.add {profile, mode, count, universe, address?,
  number?}`, `patch.move {id, universe, address}`, `patch.remove {ids}`, `patch.renumber {id,
  number}`, `patch.name {id, name}`, `patch.change_mode {id, mode}`, `patch.handle {id, page,
  slot}`. Refusals are warnings (IPC-06).
  Wire details (VS2-12, within the approved criterion): `profile` is the engine's profile key; a
  fixture type from the library is patched under the key `"<manufacturer>/<model>"` (split at the
  first `/`), and the daemon fetches and converts it from the library in the client thread, never
  in the tick. A key already in the show keeps the copy the show has (ADR-006 decision 5), so
  fixtures patched earlier never change under the operator. `mode` is required, `address` and
  `number` are optional (PAT-03). In the snapshot `mode` is the mode's name (the first mode when
  none was given), `virtual_dimmer` is LIB-04's virtual dimmer, `handle` is `{page, slot}` or
  `null`, and the delta is `{"v":0,"type":"fixtures","fixtures":[…]}` (full list, at most one per
  tick, only when the list changed).
  Amended (VS2-16, owner 2026-10-18): each entry also carries `modes`, the names of every mode of
  the fixture's profile as the show holds it (ADR-006 decision 5), in profile order, e.g.
  `["16 Channel","24 Channel"]` for the Shehds; the client never asks the library for them.
- **PAT-10** (The Remove confirmation says what it touches: UI-47.) A Patch screen (full screen from the workspace rail, UI v0.1): a table of the patch
  (number, name, manufacturer/model, mode, universe.address, footprint), sorted by number; an Add
  panel with library search (LIB-14), mode, count, universe, start address and start number
  (both optional, PAT-03); Move, Renumber, Name, Change Mode and Remove on a selected row, Remove
  and Change Mode with a two-step confirm. A refused action shows the warning in the panel. Verified by
  `tests/manual/app-patch.md`.
  Amended (VS2-16, owner 2026-10-18): Change Mode is a dropdown of the row's `modes` (PAT-09) with
  the current mode preselected, not a text field; Change stays disabled while the current mode is
  picked, so a one-mode fixture cannot be changed.
  Amended (P1-14, approved by owner 2026-10-23): the Add panel is LIB-22's (search over manufacturer,
  model and mode columns, a full-width strip above the table); the Selected panel gains Edit
  profile… (LIB-23).
  Amended (P1-15, approved by owner 2026-10-24): the table takes a multi-row selection (PAT-25).
- **PAT-25** Multi-select on the Patch screen (P1-15, approved by owner 2026-10-24): click selects one row,
  Shift-click a run of rows, Cmd-click adds or drops a row, Cmd-A selects all (macOS table
  conventions). With more than one row selected the Selected panel is titled "Selected · 6
  fixtures" and its actions send the range forms (IPC-40) for the whole selection: Move (start
  universe and address, PAT-20), Renumber (start number, PAT-21), Name (prefilled with the first
  row's name, hint "Par 1 numbers them Par 1, Par 2, …", PAT-23), Change Mode (a dropdown of the
  modes every selected row has, in the first row's order, the shared current mode preselected or
  none when they differ; Change disabled while nothing new is picked, PAT-22) and Remove ("Remove 6
  fixtures", two-step confirm). Edit profile… is enabled only when every selected row has the
  same profile. The selection stays on the same fixtures (ids) after an edit, so the table shows
  where they went; a refused range edit shows its warning in the panel and changes nothing.
  Verified by `tests/manual/app-patch.md` (amended).

### Range edits (P1-15, IDEA-09; approved by owner 2026-10-24)
Titan reference (*Changing the Patch*, *Copying, moving and deleting fixtures*): fixtures selected
together are repatched from one start address, get user numbers counting up from the one typed,
can share one legend, and are deleted in one go; a clash is refused or the clashing fixtures are
parked. Titan exchanges fixture types one fixture at a time and has no multi-fixture mode change.
CMDMX had no parking then (a removed fixture is gone, PAT-05), so every clash refuses; Park Conflicting
is PAT-32 (P1-35).

- **Range:** the fixtures one range command acts on, given as a list of ids (`ids`). A range is
  worked in **number order** (ascending user number), whatever order the list or the clicks came
  in. A range of one fixture behaves exactly as the single-fixture command (PAT-04, 06, 13).

- **PAT-19** A range command is checked as a whole before anything changes: if one fixture of the
  range would be refused, the command is refused with one warning naming the first clash in
  number order ("224 would overlap 301 at 1.67"), and nothing changes (PAT-02). An empty `ids`,
  an id not in the patch or an id listed twice refuses the command. An accepted range command is
  one undo step (UNDO-01, UNDO-03), labelled with the count when it holds more than one fixture
  ("Patch move 6 fixtures").
- **PAT-20** Move a range back to back: `patch.move` with `ids` places the range in number order
  from the given universe and address, each fixture right after the previous one's footprint as
  in PAT-01, whatever gaps or order the fixtures had before. The range's own old channels do not
  count as a clash (PAT-04). 221–226 (6 Channel) at 1.37–1.67 moved to 2.101 → 2.101, 107, 113,
  119, 125, 131. A range that would run past slot 512 or overlap a fixture outside the range is
  refused (PAT-19).
- **PAT-21** Renumber a range, order kept: `patch.renumber` with `ids` gives the range consecutive
  user numbers from the given number, in number order. 1221–1226 from 1301 → 1301–1306 (1221 →
  1301 … 1226 → 1306); 1221, 1223, 1225 from 1301 → 1301, 1302, 1303 (gaps close). The range's own
  old numbers do not count as used, so 201–206 from 203 is allowed (→ 203–208) unless 207 or 208
  belongs to a fixture outside the range, which refuses the command naming it. Nothing but the
  numbers changes (PAT-06).
- **PAT-22** Change the mode of a range: `patch.change_mode` with `ids` gives every fixture of the
  range the named mode; every fixture's profile must have a mode of that name, otherwise the
  command is refused naming the first fixture without it. Fixtures keep their addresses; each
  new footprint is checked against fixtures outside the range and against the range's own new
  footprints, so six 6-channel pars back to back cannot grow to 7 channels in place (refused,
  "221 would overlap 222 at 1.43"; the operator moves the range first, or after a smaller mode,
  PAT-20). Attributes are matched by name per fixture as in PAT-13; dropped programmer values and
  recorded data give one warning for the range ("Dropped Strobe on 6 fixtures").
- **PAT-23** Numbered names: `patch.name` with `ids` names the range in number order. A name that
  ends in a number counts up from it, keeping the number of digits: "Par 1" → Par 1 … Par 6;
  "P40" → P40 … P45; "Par 01" → Par 01 … Par 09, Par 10, …. A name
  without a trailing number is given to every fixture as it is (Titan Set Legend on a group); an
  empty name clears every name. Names need not be unique, so a name never clashes.
- **PAT-24** Remove a range: `patch.remove {ids}` (PAT-05) is a range command under PAT-19: an
  unknown or repeated id refuses the whole removal; an accepted one is one undo step that brings
  every removed fixture back with its groups, palettes and cue data (UNDO-03).

### Effects and palettes follow the patch (IDEA-35 batch A2; approved by owner 2026-11-02 (IDEA-35 batch A2, P1-26))
- **PAT-26** Removal reaches the effects. `patch.remove` (PAT-05) takes the fixture and its cells out of every
  cue's effects, every palette's effects and the effects of the cues running now, in the same command. Member
  positions are worked out again (FX-07); an entry left without members goes. So a running show gives the same
  frames as that show saved and reopened, which today it does not: the load drops these members
  (`from_show`) and `patch_remove` leaves them, also as the first member the FX-42 checks read. The load
  drops them from palette effects too (SHW-07), which it does not yet. No warning: removal is silent
  today, and what a delete should say is batch H5. Undo brings the members back, also in a running cue and in the fade that runs there.
  Tests `pat_26_…` (frames equal to a reopen, palette effects, a gone first member and FX-42, undo while running).
- **PAT-27** A mode change reaches the effects as it reaches the values. A fixture whose new mode has none of the
  attributes an entry drives leaves that entry, in cue effects, the programmer's effects and the
  cues running now; an entry left without members goes. An entry that still has one of its attributes keeps the
  member. A cell member stays in every mode, as a cell's values do (PRG-53). It counts in the warnings of
  `apply_mode`: per value for one fixture, and the one line of PAT-22 for a range ("Dropped Strobe on 6
  fixtures"). Undo brings it back. Tests `pat_27_…`.
- **PAT-28** A mode change says what a palette can no longer do. Palettes keep what they store (PAL-19: the old
  mode can come back, and a shared value also serves other fixtures), but where a palette holds a
  value or effect for the fixture, per fixture or by type, on an attribute the new mode lacks, one warning per
  palette names it: `Palette 3 Fast strobe: no Strobe on 6 fixtures in this mode, the value stays`. A
  global value says nothing: it is meant for any fixture that has the attribute; an effect entry without members,
  as FX-22 records it, is the same (DEF-05, see `DECISIONS.md`). A change that loses nothing
  says nothing. Tests `pat_28_…`.

### Parking (P1-35, IDEA-43; approved by owner 2026-11-06)
Titan reference (*Changing the Patch*): Park "removes the fixture from the DMX output map, but all
programming is retained"; the old line and address are remembered and Unpark restores them; Patch View can
show parked fixtures greyed where they were patched; a repatch onto used channels offers *Park Conflicting
Fixtures*. Titan's Park is not the Park of other consoles (an output value held): that is Freeze. The manual
says nothing about groups or the selection; the owner wants a parked fixture out of them (IDEA-43), so
CMDMX skips it everywhere live and keeps it in the show for Unpark (owner decision 2026-11-06).

- **Parked:** a fixture that stays in the show (id, number, name, profile, mode, handle, its universe and
  address remembered, every group, palette and cue it is in) but is off the output map and out of every
  live list. Its channels are free for other fixtures.

- **PAT-29** `patch.park {ids}` parks fixtures; a range command under PAT-19 (an unknown or repeated id
  refuses all; a fixture already parked stays as it is). In the same command the fixtures leave the
  selection, the programmer, the located set and Highlight, as PAT-05 does for a removal, and their
  frame channels drop to 0 at the next tick. Nothing recorded changes. One undo step ("Park 4
  fixtures"), an edit command (UNDO-04), refused while locked (IPC-50).
- **PAT-30** Skipped live. A parked fixture cannot be selected: a tap on its tile or `201 Enter` is refused
  with "201 is parked"; a group (PRG-02), `Thro`, `And`, All and Rem Dim (PRG-28) leave it out without a word.
  A group whose fixtures are all parked selects nothing and warns "Group 3: every fixture is parked". So
  selection order, the grid, Fan and Fix ±1 count only what hangs. In effects (FX-07) member positions are
  worked out over the members that are not parked, so a chase over a group runs over the lamps that hang;
  the parked members stay in the entry.
- **PAT-31** `patch.unpark {ids}` puts fixtures back at their remembered universe and address under the
  PAT-02 checks as a range (PAT-19): when another fixture holds those channels by now, the whole command is
  refused naming the first clash ("201 would overlap 1201 at 1.37: give it a free address") and nothing
  changes. `patch.move` on a parked fixture (PAT-04, 20) unparks it at the new address (Titan: give it a new
  address). An unparked fixture is selectable again and plays its recorded data from the next tick.
  One undo step.
- **PAT-32** Park Conflicting. `patch.move` (one fixture or a range) and `patch.add` take
  `park_conflicting: true`: every fixture outside the move whose channels it would overlap is parked in
  the same command instead of refusing it, and the result says so ("Moved 201 to 1.37, parked 301, 302").
  A move past slot 512 or onto a used number is still refused. One undo step for the move and the parks.
- **PAT-33** What is kept. Recorded data for a parked fixture is kept as it is by every record, update and
  merge (cues, palettes, PBK-49): it outputs nothing and records nothing new while parked, because it
  cannot be in the programmer. Recording onto a used group (PRG-07) keeps the group's parked fixtures,
  after the recorded selection in their old order, so a group re-recorded while the stage is half hung
  still has them after Unpark. Removing a parked fixture (PAT-05) removes it as any other.
- **PAT-34** Wire and show. Snapshot `fixtures` entries (PAT-09) gain `parked` (bool); `universe` and
  `address` stay the remembered ones. IPC-58's `output` has no entry for a parked fixture. The show file's
  patch entry gains `parked: true` (absent = false), a schema step under SHW-04 with a migration that
  parks nothing. Loading a show leaves parked fixtures out of the PAT-08 clash checks.
- **PAT-35** In the app. The Patch screen shows a parked row greyed, its address column "parked (was
  1.37)"; the Selected panel has **Park** and **Unpark** for one row or a range (PAT-25), and Move with
  a clash offers **Park conflicting and move** under the warning. In the Fixtures window a parked
  fixture's tile stays at its handle, greyed with a `PARK` tag and not tappable (UI-11), so the layout does
  not shift and Unpark brings it back where it was. Verified by `tests/manual/app-patch.md` (amended).
- **PAT-36** The phone page (`remote.md` RMT-13) offers Park and Unpark on a fixture's card, and Park and
  move after a clash (RMT-11), through these same commands.

### Patch and profiles (IDEA-35 batch E, P1-39; approved by owner 2026-11-08)
From `docs/research/everyday-gaps.md` E, K10, M2 and M3; checked in `tests/manual/runs/2026-11-08-E-checks.md`. Titan
pages: *Changing the Patch*, *Copying, moving and deleting fixtures*, *Fixture Personality Options*, *Fixture Groups*.
Titan keeps programming through an exchange ("All programmed items including palettes will be preserved"), keeps Pan, Tilt
and Dimmer always, and matches the other functions, adjustable in Exchange Mapping. It exchanges one fixture at a time.
Here it takes a range, because M2 was seven washes. The Exchange Mapping screen is an owner question.

- **PAT-37** **Fixture Exchange** (M2). `patch.exchange {ids, profile, mode, universe?, address?}` gives fixtures another
  profile and mode, a range command under PAT-19. Each keeps its `id`, number, name and handle, so groups, the selection and
  everything recorded stay with it. The profile comes as in `patch.add` (PAT-09: a key the show has keeps the show's copy).
  An unknown profile or mode refuses the command, naming it. Without a place, each fixture keeps its universe and address and
  the new footprints are checked as in PAT-22. With `universe` and `address`, the range is placed back to back from there
  as in PAT-20, in the same command, because a block that grows cannot be moved apart first. A parked fixture has no channels
  to check and stays parked; with a place given it is unparked there (PAT-31). Old channels drop to 0 at the next tick where
  the new footprint no longer covers them, and the new type plays from that tick. One undo step ("Exchange 7 fixtures"), an edit
  command (UNDO-04), refused while locked (IPC-50). The seven washes of the M2 run stay in groups 5, 16 and 17 with
  all their cues. Tests `pat_37_…`.
- **PAT-38** **What carries over** (M2). In the programmer, in each cue's values and dormant values, an attribute is matched by
  name and kind of value as in PAT-13. Names come from LIB-05, so Pan, Tilt, Dimmer and Colour match across types; a
  virtual dimmer (LIB-04) is a Dimmer. A level inside a named slot (LIB-15), going to an attribute that has slots, moves to the
  middle of the slot with the same name; with no slot of that name it is dropped like a missing attribute, because the same
  level on another wheel is another gobo. Every other level stays as it is; position is not converted between pan
  ranges (LIB-16), so positions may need an Update, as on Titan. A palette reference stays a reference. Cell items
  follow PRG-53 and effects PAT-27. What is dropped gives one line for the range ("Dropped Gobo, Strobe on 7 fixtures").
  Running cues give the same frames as the show saved and reopened (PAT-26). Tests `pat_38_…`.
- **PAT-39** **Palettes carry over** (M2, and so no M5 refusal after an exchange). A palette's values for the fixture itself
  stay, with PAT-38's slot rule. A value on an attribute the new type lacks stays and is named as in PAT-28 ("in this
  type"), so an exchange back brings it into use. A palette with shared values (and shared cell values) for the old type and none
  for the new type gets a copy under the new type, by PAT-38's rule; the old type's values stay for fixtures that were not
  exchanged, and a palette that has its own values for the new type keeps them. Global values and effect entries without
  members do not change. Tests `pat_39_…`.
- **PAT-40** **Copy a patched fixture** (E2). `patch.copy {ids, number?}`, a range command under PAT-19, makes new
  fixtures of the same profile, mode and name, numbered upwards from `number` or after the highest in use (PAT-03), each on the
  next free handle (PAT-14). A copy starts parked at the original's place (Titan: "Parked", no DMX channel), so a Move gives it its
  address (PAT-31). It comes with everything recorded on the original, cells included: cue values, dormant values and order,
  effect membership right after the original, palette values for the fixture, and behaviour (PAT-44). It joins the original's
  groups right after it (owner question 5). The programmer and the selection do not change. One undo step ("Copy 4
  fixtures"); the message says "Copied 4 fixtures, parked: give them an address". Tests `pat_40_…`.
- **PAT-41** **Swap Addresses** (E2). `patch.swap_addresses {ids, with}` takes two ranges of equal size with no fixture in both;
  pairs in number order trade universe and address (Titan's *One For One*). Different sizes refuse the command, as does a
  parked fixture in either range ("201 is parked"). The new footprints are checked as a whole against every fixture outside
  both ranges and against each other (PAT-19). Nothing else changes, since recorded data follows the id. One undo step.
  Tests `pat_41_…`.
- **PAT-42** **Update from the library** (E2; Titan *Updating Patched Personalities*). `patch.update_profile {profile}` replaces the
  show's copy of one profile (PAT-09) with the library's current one, under LIB-25's checks: each used mode keeps its name and
  footprint, no stored attribute disappears and no stored look loses its light to a new Dimmer (PAT-54), otherwise it is refused naming the mode or attribute, and nothing changes. Output
  follows on the next tick. One undo step ("Update profile Phantom 25 LED Spot"). No file is written. A key the library does not
  have refuses; an identical copy says "already up to date" and adds no step. Tests `pat_42_…`.
- **PAT-43** **Auto Groups** (E2, K run). `patch.add` takes `auto_groups: true`. A count of two or more makes a group of the
  new fixtures in number order, legend `<count> <model>` (Titan's "4 BB4"). A group legended `All <model>` (Titan's "All
  Robe Pointe") gets every fixture of the profile: appended to an existing group of exactly that legend, new otherwise, numbered in
  the first free group numbers with the type's group first. A count of one appends to an existing `All` group and makes
  no group. In the same undo step as the add. Tests `pat_43_…`.
- **Behaviour:** per fixture and attribute, what the output stage does to a level: `invert`, `low` and `high` (limits,
  0.0–1.0), `offset` (−1.0–1.0). All off by default. It lives on the fixture, not the profile.
- **PAT-44** **Setting behaviour** (E1). `patch.behaviour {ids, attribute, invert?, low?, high?, offset?}`, a range command under
  PAT-19, sets only the fields given. A fixture without the attribute refuses the command naming it. `low` above `high`, or
  a value out of range, refuses. Colour holds no level, so it refuses ("Colour cannot be inverted: use its channels"); a virtual
  Dimmer can take behaviour. `patch.behaviour_reset {ids}` puts every field back (Titan's Reset Behaviour; it leaves PAT-46's
  swap alone, as Titan does). Each is one undo step. Tests `pat_44_…`.
- **PAT-45** **At the output** (E1; Titan: applied "just before final output"). After merge and masters, before the DMX write, a
  level goes: invert (1 − v), then add the offset, then clamp to `low`..`high`. Every source goes through it: programmer,
  cues, effects, Locate, Highlight and a profile default. A cell's attribute takes the fixture's behaviour of that name. A virtual
  Dimmer's scale is the value after behaviour. What is stored never changes, and the programmer may hold values outside the limits
  (Titan). Pan 0.25 inverted outputs 0.75; Dimmer 1.0 with `high` 0.8 outputs DMX 204; offset +0.1 on 0.95 outputs 1.0. A
  fixture without behaviour costs one check per tick and nothing allocates. Tests `pat_45_…`, scenario on the frame.
- **PAT-46** **Swap Pan and Tilt** (E1). `patch.swap_pan_tilt {ids, swapped}`, a range command under PAT-19, sends the Pan
  value to Tilt's channels and the Tilt value to Pan's, coarse and fine, after each attribute's own behaviour. A fixture without both
  refuses the command naming it. One undo step. Tests `pat_46_…`.
- **PAT-47** **Wire and show.** Snapshot `fixtures` entries (PAT-09) gain `behaviour` (attribute → the fields that are not default)
  and `swap_pan_tilt`, both absent at their defaults. The show file's patch entry gains them too, as the next schema step
  under SHW-04, with a migration that changes nothing. A mode change or exchange keeps the behaviour of attributes that
  remain and drops the rest; a Copy takes it along. Tests `pat_47_…`.

### Fixture extras: Freeze, Curves, Lamp macros, RDM patching (IDEA-50, 51, 53, 54; P1-45; approved by owner 2026-12-01)
Titan pages: *Fixture Personality Options* (Freeze, Curve, Reset Behaviour), *Curves*, *Fixture Advanced Options* (Fixture
Macros), *Patching New Fixtures or Dimmers* (Patching by RDM). Answers in *Owner decisions (P1-45)* below.

- **PAT-48** **Freeze** (IDEA-50; Titan: frozen attributes "are not affected by playbacks or by the programmer"). `patch.freeze
  {ids, attributes?, frozen}`, a range command under PAT-19; without `attributes` it takes every attribute of the fixture and its
  cells. Freezing keeps, per attribute, the value the fixture gives at the last tick before behaviour (ENG-25's `value`), and from
  then that attribute outputs it whatever the programmer, playbacks, effects, group masters, the Grand Master, DBO, Locate and
  Highlight do (P1-45 question 1; of a lamp without a dimmer, ENG-34: when all its light is frozen); behaviour (PAT-45, PAT-49) still applies after it. Values sent to a frozen attribute are kept, not
  refused, and show where they are now. Unfreezing gives the attribute back to the merge on the next tick, without a fade
  (P1-45 question 2). The frozen value is a behaviour field, so Reset Behaviour (PAT-44) ends it, Copy (PAT-40) takes it, the show keeps
  it (SHW-32) and `explain` (ENG-25) lists the modifier `Frozen`. Each command is one undo step. Tests `pat_48_…`: a dimmer frozen at
  60 % stays at DMX 153 through a cue to 0, GM 0 and DBO; Unfreeze gives the cue's value on the next tick; Reset and Undo end it.
- **PAT-49** **Curves** (IDEA-51; Titan: "can be applied to any attribute", Linear by default). `patch.behaviour` (PAT-44) gains
  `curve`, one of `linear`, `square`, `square_root`, `s_curve`, `relay_50` and `always_on` (P1-45 question 3): v, v², √v, 3v² − 2v³,
  1 from 0.5 up and 0 below, and 1. It is the first step of PAT-45's chain: curve, invert, offset, limits. Colour refuses it, as
  invert. A 16-bit attribute takes the curve before it is split; `linear` is left out of the wire and the file, and a fixture with
  only linear curves costs nothing more per tick. Tests `pat_49_…`: square on Dimmer 0.5 outputs DMX 64, relay_50 on 0.49 outputs
  0, s_curve keeps 0, 0.5 and 1, curve before invert.
- **PAT-50** **Fixture macros** (IDEA-53; Titan: Macro › Fixture Macros on the selection, "can take up to 30 seconds").
  `patch.macro {ids, macro}` with `lamp_on`, `lamp_off` or `reset`: for each fixture whose profile has that macro (LIB-43) the
  control channel outputs the slot's middle DMX value for the slot's hold time, counted from the tick that applies it, then goes
  back to whatever the merge gives, without a fade. Fixtures of different types run together, each with its own slot. It is not a
  programmer value: nothing to record, no undo step, not in the show, refused while locked (IPC-50); a second macro on the same
  fixture replaces the first. Fixtures without it are named in one warning and the rest run ("No Lamp off: 4 fixtures"). `explain`
  lists the modifier `Macro` while it holds. Tests `pat_50_…`: two profiles with different slots, the hold ends on the right tick,
  a fixture without the macro is named, a replacement.
- **PAT-51** **Patching by RDM** (IDEA-54; Titan: the RDM tab, Patch and RDM Quick Patch). `patch.rdm {uids, profile?, mode?}`
  patches devices found by OUT-44 at their own universe and address: without `profile` it picks the library profile whose
  manufacturer and model match the device's labels after LIB-18's normalising, and the mode whose footprint matches the device's
  current personality; a device with no single match is refused naming it, so the operator picks. Clashes refuse as PAT-03. One
  undo step for all. Tests `pat_51_…` on OUT-44's simulated node.

### A fixture uuid (VIZ-02, for MVR; approved by owner 2026-12-11, every recommendation accepted)
- **PAT-52** **A uuid per fixture.** Each patched fixture holds `uuid`, a random RFC 4122 version 4 uuid as a lower-case
  string, which MVR uses to name fixtures (`visualiser.md`; brief section 10). The daemon makes it when the fixture is
  patched (PAT-01, a copy PAT-40, RDM PAT-51) and hands it to core as a value, so core stays deterministic. Renumbering,
  moving, parking, a profile update and undo keep it; undoing a removal brings the same uuid back. A show without uuids
  gets one per fixture on load, saved with its next save. Two fixtures with the same uuid in a loaded file: the later one
  (by id) gets a new uuid and one `warning` says so. The daemon makes these too, in a step between reading the show
  (`Show::from_json`) and starting the engine with it; core's migration (SHW-47) treats `uuid` as optional and makes none. The snapshot and patch deltas carry it (IPC-71). Schema step SHW-47.
  Tests `pat_52_…` (patch, copy, renumber keeps it, undo of a removal, an old show, a duplicate).

### MVR import (VIZ-06, `visualiser.md` V4; approved by owner 2026-12-12)
- **PAT-53** **Patching from an MVR.**
  - **The dry run.** `patch.import_mvr.read {path}` reads an MVR file on the client thread (at most 500 MB; the core
    parses the bytes) and answers the asking client only with a plan, `{"type": "patch.import_mvr.plan", "fixtures":
    […], "profiles": […], "stage": true | false}`. Each fixture carries:
    - `uuid` and `name`;
    - `number`: its `FixtureID`, or the next free number when it has none or the number is taken;
    - `profile`: a user profile of the same manufacturer and model, or the one its GDTF file will make;
    - `mode`: by its `GDTFMode` name;
    - `universe` and `address`: an `Address` written as `u.a` as it stands, an absolute *n* as universe
      ⌊(*n* − 1) / 512⌋ + 1 and address ((*n* − 1) mod 512) + 1;
    - `place`: from its matrix, as `visualiser.md` V4 defines it; a fixture in a layer named *Unplaced* (SHW-49)
      stays unplaced, and `offset` leaves it so;
    - `clash`: the first PAT-02 clash, when it has one.

    `stage` says whether the import will become the show's stage file.

    The dry run also takes the import's `offset` and `skip` (amended 2026-12-13 for VZE-11, UI-104; approved by owner), so the
    plan is what the import will do: a skipped fixture is left out, the numbers and clashes are reckoned without it, and
    the places are moved by the offset. Test `pat_53_read_takes_offset_and_skip`.
  - **The import.** `patch.import_mvr {path, offset? {x, y, z}, skip? [uuid]}` checks everything before it writes
    anything (amended 2026-12-12, FIX-58):
    1. **Checks, nothing written.** The daemon reads the MVR again and parses each GDTF file the plan names in memory
       (LIB-28), saving no profile and no file. With those profiles and the library's, it checks every fixture not
       skipped, in the file's order, against the patch and the fixtures before it: a known mode, a GDTF file or a
       user profile, an address that fits, and no clash (PAT-02).
    2. **Writes, only when every check passed, in this order:** (a) every fixture not skipped is patched at its number
       and address, under its name, with its place moved by `offset`; the show's copies of the new profiles come from
       step 1 (SHW-01); the patch and the places are one undo step; (b) each new profile is saved as a user profile,
       then its kept `.gdtf` file (LIB-34, LIB-44), one profile after the other; (c) the stage copy, below. A failed
       write in (b) or (c) leaves the patch as it is and gives one `warning`, "Patched, but not saved in the library:
       …" or "Patched, but the stage was not copied: …", as LIB-25 does.

    The imported GDTF profiles stay after an undo, as every library change does (IPC-45, UNDO-04), and so does the
    stage file's copy.
  - **Uuids.** A fixture keeps the MVR's uuid, unless the show already holds it; then the daemon makes a new one
    (amends PAT-52).
  - **Refusals.** A check that fails in step 1 refuses the whole import, naming the first failure, as PAT-02 does: a
    clash, an unknown mode, a GDTF file that will not parse, a fixture without a GDTF file or user profile, or an
    address that does not fit. Then nothing changes: not the show, not the user profiles folder, not the show folder.
  - **The stage file.** When the show has no stage file (SHW-48), step 2 (c) copies the MVR there as `<show>.mvr`
    (to a temp file, then renamed), so CMDMXVIZ shows its stage.

  Class: a patch edit; the lock refuses it (IPC-50). Tests `pat_53_…`: a test MVR laid out as Vectorworks writes one;
  addresses in both forms; a clash; skip; an offset; the uuid kept and taken; the stage copied or left; the *Unplaced* layer; undo takes back the patch and
  the places and leaves the profiles and the stage file; `pat_53_refused_import_leaves_library_unchanged` (an MVR whose
  first GDTF is new and whose last fixture clashes: the user profiles folder, the show and the show folder hold the
  same files and bytes as before).
- **PAT-54** **A lamp blackout cannot darken says so** (FIX-112; approved by owner 2026-12-16 (#561); the update by his answer of 2027-01-01,
  `docs/research/console-comparison-darkens.md`). The masters darken a lamp's dimmer, and where it has none its light itself (ENG-34). What they still
  do not reach is named. Patching a fixture, opening a show and
  Update profile give one message per profile and mode that has an attribute of group I, none of them HTP (a haze level or its fan does not count, LIB-52..54), and no virtual
  dimmer, unless its light is all colour and LEDs: it mixes colour, or it is a lamp with only emitters as LIB-08 means it. So the white LED lamp of an older show
  is not named, with or without a strobe beside its LEDs. The message:
  - "SlimPAR 38, 7 channel (101–108): blackout and the masters do not darken it: its profile has no dimmer.";
  - of a lamp that has emitters as well (ADJ Fusion FX Bar 5: white LEDs, and a moon flower on a dimmer of its own): "… (101): blackout and the masters darken its
    LEDs only: the rest of it has no dimmer."

  When the library's copy would mend it: "… Update from library mends it." (PAT-42); when PAT-42 would refuse that copy, its reason comes
  instead: "… Update from library would mend it, but Master Dimmer is used by cue 1 of list 1." It is a notice: nothing is refused or
  changed. The library is read outside the tick, and the message waits for it.

  **An update that would change what a cue means is refused, with the place named** (PAT-42; editing a profile, LIB-25, too), and it never writes in a cue, a
  palette or the programmer. Two cases beside an attribute that disappears:
  - the new copy makes a Dimmer out of a channel (LIB-49, 50) whose old attribute stored content still holds, even under the same name: a cue that opened the
    lamp with its Shutter would leave it dark;
  - the new copy gives a Dimmer, real or virtual, to a lamp that had none (ENG-34), and stored content holds an emitter or the Colour of that lamp or of one of
    its cells: nothing there says a level for the new Dimmer, so the look would be dark. "White is used by cue 1 of list 1".

  Stored content is a value or an effect of the programmer (with Locate's values, in Blind also what is on stage, and what a palette edit set aside), of a cue, or
  of a palette per fixture or shared for the type. A palette's global level and its effects (FX-22) name no lamp and hold nothing up. To give such a lamp its Dimmer: take its light out of
  the cues and palettes, update, and record it again. A lamp nobody stored anything for gets it at once; LEDs that a released look left on go out with it.
  Tests `pat_54_…` (patch, open, a lamp with only emitters is silent, one with a part that stays lit, mended by an update, an update a cue would refuse, that refusal
  (DIM-03), the refusal of a new Dimmer for each kind of stored content with nothing changed, a lamp with a virtual dimmer is silent, ten fixtures give one message).

### Keeping a lamp out of the masters
- **PAT-55** **Keep the masters off a fixture** (Eos *GM Exempt*, Onyx *Exclude from Grandmaster*; owner, 2027-01-01). `patch.ignore_masters {ids, on}`, a range command under
  PAT-19 and one undo step, for any fixture: the Grand Master and DBO (ENG-06, ENG-34, PBK-30) and Rem Dim (PRG-28) leave it as it is. Faders, Swop and group
  masters still reach it. Off by default. It is a setting of the fixture, not of its type: it stays through a mode change, an exchange and an update, and a Copy takes it along. On
  the next tick after it is switched on during a blackout the lamp is back at what its looks give; switched off, it is dark. Patch's Selected panel has the toggle
  *Ignore Grand Master and blackout*, and the fixture list shows which have
  it. `explain` names no Grand Master and no DBO for such a fixture, and PAT-54 does not name it. The snapshot's `fixtures` entries carry `ignore_masters`, absent when off. Class: a
  patch edit; the lock refuses it (IPC-50). Tests `pat_55_…` (GM at 50 %
  and DBO with one of two lamps exempt; a virtual dimmer; a lamp without a dimmer; cells; a group master at 0; Rem Dim; mode change and copy; undo).

### Haze and the masters (IDEA-94)
Approved by merging its PR; `fixture-library.md` LIB-52..56 says what a haze level is.
- **PAT-56** **A show with the old profile says so.** When a channel is a haze level or its fan (LIB-54) in the library's copy and not HTP in the patched mode, patching, opening a show and Update
  profile give one message, as PAT-54 does and never both: "Hz-200 (701): its haze stays on when a fader goes to 0. Update from library mends it." When
  only the fan is not: "… its fan stays on …". A machine whose haze, and fan if it has one, were dimmers already goes to 0, so it gets no message. Nothing changes by itself. The
  update keeps every stored value (PAT-42). Tests `pat_56_…` (open; after the update silent; silent for an old profile whose only output is a Dimmer; the fan's text for one that has a fan too; a cue and a palette with haze keep their values).

### The church
- **PAT-11** The church rig from the owner's Lightkey export is patched once through these commands
  (or a one-off script that calls them) into the church show; the result is listed in
  `tests/hardware/church.md` (VS4-01) so the patch can be checked against the real fixtures.

The one-off is `cargo run -p cmdmx-daemon --example church -- <export.tsv>` (VS2-13, owner
decisions 2026-10-18). It reads the owner's Lightkey patch export from disk; the export and the
Lightkey show stay out of git. Options: `--show-dir` (default `~/Documents/CMDMX/Shows`),
`--profiles-dir` (default `~/Library/Application Support/CMDMX/profiles`) and
`--qlcplus-dir` (default the bundled `vendor/qlcplus/fixtures`).

- **PAT-15** The export is Lightkey's tab-separated patch list with the header `Universe, Address,
  Count, Manufacturer, Model, Manufacturer & model, Mode, Channels, Short name, Comments`; each
  row is one fixture. A different header, a row with `Count` other than 1, or a universe,
  address or channel count that is not a number refuses the run with the line number; nothing
  is written.
- **PAT-16** Each Lightkey fixture type (manufacturer + model) maps to one profile and mode
  (table below). Types QLC+ has with the same channel order come from QLC+; the others are
  channel lists (LIB-11) written from the channel layout in the Lightkey show. The Shehds is the
  QLC+ profile with its `Focus` attribute renamed `Zoom` (Lightkey: Zoom, 10–60°; closes
  fixture-library open question 1), saved as a user profile (LIB-12). On the Phantom 25 and Fuze
  75S, DMX 0 closes the shutter (0–3 and 0–31), so their Shutter defaults to open (1.0, LIB-03).
  A type not in the table, or a mode whose footprint differs from the export's `Channels`,
  refuses the run naming the type.
- **PAT-17** Numbers come in blocks of 100 per type (Titan style): the types in order of their
  first address get 101.., 201.., 301.., …, and within a block the fixtures are numbered in
  address order; a type with more than 99 fixtures refuses the run. The name is the Lightkey
  short name; a short name an earlier fixture (by address) already has becomes the next one of
  its letter prefix (highest number with that prefix + 1): the RGBL par at 373 (`P40`, also the
  BTF50Z at 234) becomes `P45`, the Fuze 75S at 464 and 477 (`MH6`, `MH7`, also Shehds) become
  `MH9` and `MH10`. Fixtures are patched in number order, so their handles (PAT-14) group by type.
- **PAT-18** Every fixture goes through `patch_add` with count 1, its address and its number, so
  each one passes the PAT-02 checks; a refusal stops the run before anything is written. The run
  writes the show `Kerk` (SHW-01, carrying the profiles it uses, PAT-08) into the shows folder
  only when no show of that name exists (never overwrites), writes each channel-list profile
  and the Shehds profile into the user profiles folder unless a file of that name is already
  there (kept and reported), and prints the patch as a Markdown table (number, name, profile,
  mode, universe.address, footprint) for `tests/hardware/church.md`.

| Lightkey type | Profile key (mode) | Source | Fixtures | Numbers |
| --- | --- | --- | --- | --- |
| Showtec LED PAR 56 Short DMX | `Showtec/LED Par 56` (6 Channel) | QLC+ | 20 | 101–120 |
| Showtec Phantom 25 LED Spot | `Showtec/Phantom 25 LED Spot` (11 Channel): Pan, Tilt, Pan fine, Tilt fine, Pan/Tilt Speed (S), Colour Wheel (C), Shutter (I, default 1.0), Dimmer, Gobo (G), Control (S), Programs (S) | channel list | 4 | 201–204 |
| Prolights Lumipar6UQ | `Pro-Lights/Lumipar6UQ` (4 Channel): Red, Green, Blue, White | channel list | 8 | 301–308 |
| Generic PAR Spot | `Generic/PAR Spot` (1 Channel): Dimmer | channel list | 6 | 401–406 |
| Showtec Compact Par 7 Tri | `Showtec/Compact Par 7 Tri` (3 Channel) | QLC+ | 2 | 501–502 |
| Generic PAR Wash (RGBW) | `Generic/PAR Wash (RGBW)` (4 Channel): Red, Green, Blue, White | channel list | 2 | 601–602 |
| Stairville Hz-200 DMX | `Stairville/Hz-200 DMX` (Default) | QLC+ | 1 | 701 |
| beamZ BTF50Z Mini Fresnel | `beamZ/BTF50Z Mini Fresnel` (3 Channel): Dimmer, Warm White, Cold White | channel list | 2 | 801–802 |
| Shehds LED Beam+Wash 19x15W RGBW Zoom Light | `Shehds/LED Beam+Wash 19x15W RGBW Zoom Lighting` (24 Channel) | QLC+, Focus → Zoom, user profile | 4 | 901–904 |
| Generic PAR Spot (RGBL) | `Generic/PAR Spot (RGBL)` (4 Channel): Red, Green, Blue, Lime | channel list | 4 | 1001–1004 |
| beamZ Fuze 75S Spot | `beamZ/Fuze 75S Spot` (16 Bit): Pan, Pan fine, Tilt, Tilt fine, Colour Wheel (C), Gobo (G), Shutter (I, default 1.0), Dimmer, Focus, Prism (E), Gobo/Prism Rotation (G), Pan/Tilt Speed (S), Programs (S) | channel list | 2 | 1101–1102 |
| Generic PAR Spot (RGB) | `Generic/PAR Spot (RGB)` (3 Channel): Red, Green, Blue | channel list | 1 | 1201 |

Colour wheel, gobo and prism channels of the Phantom 25 and Fuze 75S are plain channels without
slot names for now (the Lightkey show has them; adding them is a LIB-12 edit later).

## Out of scope (this spec)
Per-cell selection and Unfold (cells exist in the model, LIB-07; selecting them is PRG-46..55),
a fixture spanning several universes (pixel products, with the pixel mapper), patching from a
visual plot (with the visualiser). Not in batch E (P1-39, owner questions 3 and 7): Titan's Exchange Mapping screen, Park Conflicting
on an exchange, Swap Addresses' Retain Layout, Update All, Freeze, Curves, Flip, Lamp on/off and fixture macros, RDM patching.

## Owner decisions (P1-45, fixture extras: IDEA-50..54, 2026-12-01: every recommendation accepted)
1. **Does the Grand Master or DBO reach a frozen attribute?** (PAT-48) Recommended: no. Titan calls Freeze its Park, which holds a
   channel whatever happens, so a frozen house light stays on through DBO. Not chosen: masters still scale it, which makes Freeze a
   programmer value that only cues cannot touch.
2. **Unfreeze during a fade** (PAT-48; IDEA-50's open question; Titan does not say). Recommended: the attribute takes what the merge
   gives on the next tick, a snap, as Unpark does. Not chosen: a fade over the programmer's fade time.
3. **Which curves** (PAT-49). Titan's *Curves* page names thirteen and defines none. Recommended: six we can define, named after
   Titan's where it has the name: Linear, Square, Square root, S-curve, Relay on > 50 %, Always on. Not chosen: all thirteen of
   Titan's names with definitions of our own guessing, or only Linear and Square.
4. **How long a macro holds** (LIB-43, PAT-50). Titan says macros "can take up to 30 seconds" and gives no rule. Recommended: the
   seconds in the slot's name plus one, else 5 s, editable in the profile editor. Not chosen: always 5 s, which is too short for a
   reset that names 6 s.
5. **Ask before Lamp off and Reset** (UI-96). Recommended: one question each, as a struck-off discharge lamp is minutes of dark and a
   reset moves every head. Lamp on does not ask. Not chosen: no question, as on Titan.
6. **Flip writes the programmer** (PRG-110; Titan does not say). Recommended: yes, so a flipped position can be recorded in a cue or
   palette. Not chosen: an output-only flip, which is lost on the next cue.
7. **RDM now** (OUT-44, OUT-45, UI-97). There is no RDM-enabled Art-Net node on the desk; the Eurolite cannot carry RDM.
   Recommended: build it last, against a simulated node in the tests, with the gate 3 run (`tests/hardware/rdm.md`) waiting until a
   node is bought, a choice of its own. Not chosen: leave RDM out of this spec until there is a node.
8. **Schema 16** (SHW-32). Shows saved after XTR-01 do not open in 0.10.0. Recommended: accept it; *Kerk* is programmed on the
   service candidate, as `STATE.md` already says. Not chosen: hold XTR-01 back until after the first service.

## Owner decisions (P1-39, batch E, 2026-11-08: every recommendation accepted)
1. **What is in batch E:** Fixture Exchange, find in Patch, Number and Address after Add, Copy, Swap Addresses, Update from library,
   Auto Groups, delete and duplicate a profile, Invert, Swap Pan/Tilt, Limits and Offset? Recommended: yes. Not chosen: Exchange and
   find alone now, the rest later, which leaves E's other points open for another spec round.
2. **The third review's proposal for E (K1 first, add K10):** K1 is already done (LIB-40, NEW-01), so only K10 remains. Approve K10
   in E? Recommended: yes, UI-74. Not chosen: leaving it, so each next type starts with a refusal.
3. **Exchange Mapping (PAT-38):** match by name, kind and slot name, and report what drops? Recommended: yes, the Exchange
   Mapping screen becomes an idea for later (IDEA-49). It is a screen as large as the exchange itself, and names are already normalised on
   import. Not chosen: Titan's screen now.
4. **A wheel value with no slot of that name (PAT-38):** drop it and say so? Recommended: yes, the fixture falls back to its default and
   the message names it. Not chosen: keep the level, which puts an unknown gobo or colour on stage without a word.
5. **Copy and groups (PAT-40):** the copy joins the original's groups? Titan's page names cues and palettes and says nothing about
   groups. Recommended: yes, it is parked until addressed, so it changes nothing live (PAT-30). Not chosen: no groups, so each
   needs adding by hand.
6. **Auto Groups by default (UI-74):** off, a toggle in the Add strip that the Mac remembers? Recommended: off, so nobody's group pool
   fills unasked. Titan's page does not give its default. Not chosen: on.
7. **Freeze, Curves and Flip (E1), Lamp on/off with fixture macros and RDM patching (E4):** out of batch E, each an idea for later in
   phase 1 (IDEA-50..54)? Recommended: yes. Each needs something that is not there: Freeze a per-attribute record of the last output, Curves shapes the
   manual does not define (only Linear is described), Flip and macros data the profiles do not hold, RDM a discovery path in
   the protocols crate and an RDM-capable node to test with. A control channel's named slots can already be set by hand. Not chosen:
   in E, which would double it.

## Owner decisions (P1-35, 2026-11-06, IDEA-43)
1. Phase 1, beside the phone page (P1-34).
2. A parked fixture is skipped live and kept in groups, palettes and cues for Unpark (PAT-30, 33). Not
   chosen: taking it out of its groups, which Unpark could not undo.
3. Both proposals approved with this spec on 2026-11-06: Unpark onto taken channels is refused, not re-placed
   elsewhere (PAT-31); the tile stays greyed in the Fixtures window rather than disappearing (PAT-35).

## Owner decisions (P1-15, 2026-10-24: every recommendation accepted)
1. **Move: back to back or keep the spacing?** Titan's repatch keeps the address gaps between the
   selected fixtures; the backlog row says back to back. *Recommend back to back* (PAT-20): it is
   what you asked for and what a church rig of identical pars needs. Keeping gaps can be a later
   option if you miss it.
2. **Change mode that no longer fits in place: refuse or re-pack?** *Recommend refuse* (PAT-22)
   with the clash in the warning: re-packing silently moves fixtures the operator did not ask to
   move. Change mode then Move is two undo steps, each one visible.
3. **Change mode on mixed fixture types:** *recommend allowed* when every type has a mode of that
   name (PAT-22; the dropdown shows only shared modes), instead of only one profile per range.
4. **Name without a trailing number:** *recommend the same name for every fixture* (Titan), so
   "Front" names all six "Front" and "Front 1" numbers them (PAT-23).
5. **Order:** *recommend number order*, not click order (the table is sorted by number, so what
   you see is what you get).
6. **Wire:** *recommend `ids` on the existing commands* (IPC-40) instead of new `*_range`
   commands: one command per edit, and a range of one is the old command.
7. **Handles of a range** (moving several Fixtures-window buttons at once, Titan Move with Retain
   Layout / Bunch Up) stay out of this spec: *recommend* a later PRG/UI task when the Fixtures
   window gets its own Move.

## Owner decisions (2026-10-17)
1. Internal id and user number are separate, as on Titan (PAT-06, PAT-12): the church is the
   playground, not the limit.
2. PAT-05: removal is always allowed and dangling data is ignored with a warning; a confirm
   for fixtures used in cues comes with cue lists (P1-08).

## Owner decision (P1-26, 2026-11-02: the recommendation accepted)
1. **PAT-27, an effect on a mode without its attribute:** the fixture leaves the entry, with a warning, as values do, so
   a cue's values and effects cannot disagree; undo brings it back. Not chosen: staying and warning, which would
   restore the effect if the mode comes back, but leaves a member in the cue that does nothing.
