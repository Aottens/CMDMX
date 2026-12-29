# Module spec: cue lists, chases and speed masters (CUE)

Owner: `cmdmx-core::playback` (cue lists, chases and masters are playbacks), `cmdmx-daemon`
(IPC, tap timestamps), the Go block, Cue list window, strips and Playback Options in
`subprojects/app`.
Status: **approved by owner 2026-10-21 (P1-08, gate 1); owner decisions at the end.** CUE-56..62: approved by owner 2026-11-04 (IDEA-35 batch B, P1-29). CUE-65..69 approved by owner 2026-11-14 (IDEA-35 batch I, P1-42). CUE-70..74 (Unfold, IDEA-46): **approved by owner 2026-12-03 (P1-46, every recommendation accepted)**.
Behavioural reference: Avolites Titan v19 manual, *Cue Lists* (https://manual.avolites.com/docs/cue-lists:
Creating, Playback, Editing, Timing, Options), *Chases* (https://manual.avolites.com/docs/chases:
Playback, Timing, Options) and *Running the Show → Playback controls* (speed masters, key
profiles), plus the Titan analysis doc linked in `PROJECT.md` ("Chases en cue lists", "Masters").
UI reference: UI v0.1 (`specs/ux/main-screen.html`: Go block, Cue list window, strip meta line
"Q3 › 4"; `research.md` design brief items 10 and 11, the Go row of the inventory). Builds on
`playbacks.md` ("What P1-08 builds on", PBK-09..23, 25..29, 34..40), `palettes.md` (PAL-13/14
fades and overlap, references), `ui.md` (UI-13, 19, 22, 23) and `showfile.md` (SHW-02, 04, 07).

## Purpose
A cue list is the theatre stack: numbered cues run one after the other with Go, each with its
own times, some following on by themselves. A chase steps through its cues by itself at a
tempo (BPM, Tap) with a crossfade. Both are **playbacks with more than one cue**: they live on
a handle like every playback (`playbacks.md`), keep its options (priority, release, groups,
paging, legend, halo), and add Go/Back/Stop, cue numbers, links and the chase clock. The church
runs a service as one cue list (walk-in, welcome, worship, prayer, sermon, video, walk-out)
next to the front spots on their own fader, with one big Go always in the same place.

Cue lists **track** in phase 1 (owner, 2026-10-21, pulled forward from phase 2): a cue stores
only touched attributes (PBK-10), and what it does not hold carries on from the cues before it
(CUE-50), as on Titan. Block, Cue Only and Solo per cue and the Update modes come with it
(CUE-51, 52). A list with tracking off, and every chase, behaves as CUE-13 says for a cue's own
values.

## Definitions
- **Memory, cue list, chase:** a playback of kind `Cues` with one cue is a memory and behaves
  exactly as `playbacks.md` says. A playback of kind `Cues` with two or more cues is a **cue
  list**. A playback of kind `Chase` is a **chase**; its cues are its **steps**. "List" below
  means a cue list or a chase.
- **Speed master:** a playback of kind `BpmMaster` or `RateMaster`: a handle without cues that
  sets the tempo of chases that follow it (CUE-35..37). It never enters the merge.
- **Cue number:** a decimal 0.001–9999.999 with at most three decimals, unique within its
  playback, written "Q2.5". Cues are kept in number order; that is the order Go runs them.
- **Current cue:** the cue a running list last started (by Go, a link, Go to cue or Back), `none`
  while the list is off. **Next cue:** the cue Go will start: the one after the current cue in
  number order, the first cue while the list is off, or the cue the operator set (CUE-19).
- **Cue state:** what a cue puts on stage, fixture by fixture and attribute by attribute (CUE-50):
  with tracking, its own (**hard**) values plus the values **tracked** from the cues before it;
  without tracking, its own values only.
- **Cue contents:** per fixture, per attribute, a value or palette reference (PBK-10, touched
  attributes only), and optionally a list of **effect entries** (shape, parameters, members;
  ADR-007, ADR-011, approved 2026-10-29, `effects.md` FX-21..27), absent until used, so a show
  without effects keeps its contents. Tracking (CUE-50) treats an entry per member and attribute
  like a value (FX-27).
- **Transition:** what starting a cue does to the output (CUE-13). Its **duration** is the
  longest delay + fade (overlap and group times included) over the attributes the transition
  fades, HTP fading out included (owner, 2026-10-21: a cue that changes nothing is complete at
  once); its **progress** runs from 0 to 1 over that duration (1 at once when it is 0).
- **Connected list:** the one list the Go block, Space and the Cue list window act on (CUE-26).
- **Effective BPM / step time:** a chase's tempo after its speed source (CUE-29); one step lasts
  *T* = 60 / effective BPM seconds.
- Timing is as in `playbacks.md`: counted from the tick in which the action reaches the engine,
  from the tick's timestamp only (ENG-11). Tap is the one exception (CUE-33).
- Church examples: the service list on handle 1.1 with the sketch's seven cues, front spots on
  1.8 `Locked` (PBK-07), demo rig of `programmer.md` (pars 201–226, washes 101–104, spots
  301–306).

## Acceptance criteria

### Kinds and cues
- **CUE-01** *(Amended, P2-20, approved by owner 2026-12-16: a kind `Timeline`, `timeline.md` TML-01; built with TLB-01.)*
  A playback has a `kind`: `Cues` (default), `Chase`, `BpmMaster` or `RateMaster`.
  `Cues` with one cue is a memory: nothing in this spec changes it. Appending or inserting a
  second cue (CUE-03..05) makes it a cue list; deleting down to one cue (CUE-07) makes it a
  memory again, its output unchanged until the next action. `playback.options {kind}` switches
  between `Cues` and `Chase` at any time, keeping the cues; a running list switched to the other
  kind keeps its output and continues by the new kind's rules from its current cue or step. A
  playback cannot be switched to or from a master kind (CUE-35).
- **CUE-02** A cue has `number` (CUE definitions), `legend` (0–32 characters, empty by default),
  the PBK times (`delay`, `fade_in`, `fade_out`, `overlap`), `link` (CUE-20), `track` (CUE-51)
  and `group_times` (CUE-14), and its values. A memory's single cue has the same fields; they only take effect
  once the playback holds more cues (its `group_times` also apply on fire, CUE-14).

### Recording into a list (extends PBK-09..13)
- **CUE-03** **Append** (`mode: "Append"` on a used handle, PBK-13): the programmer's contents in
  the record mask (PBK-09, PBK-10, palette references PBK-11) become a new cue at the end with
  number ⌊last⌋ + 1, legend empty, times from the PBK-12 settings and link `Wait`. On a chase it
  adds a step. A running list's output does not change; if the list stood on its last cue with
  nothing next (CUE-21), the new cue becomes the next cue. With nothing in the mask it is refused
  as PBK-09. Service list Q1..Q7, Append → Q8.
- **CUE-04** **Record to a cue number** (`cue` in `playback.record`): a number the list does not
  hold inserts a new cue there (times from the settings, link `Wait`), on any playback of kind
  `Cues` or `Chase`, a memory included (it becomes a list). A number it holds needs a mode, else
  it is refused ("Q3 exists: Replace, Merge or Update"): `Replace`, `Merge` and `Update` act on
  that cue as PBK-13 says, keeping its number, legend, times, link and group times. A live cue
  that changes is on stage on the next tick without a fade (PBK-13). A number out of range or
  with more than three decimals is refused.
- **CUE-05** **Insert** (`mode: "Insert"`): a new cue after the current cue (after the last one
  when the list is off), numbered halfway between the current and the next cue, cut to three
  decimals (between Q2 and Q3 → Q2.5; between Q2 and Q2.5 → Q2.25), or ⌊current⌋ + 1 when there
  is no next cue. Refused when no number fits ("No room between Q2.001 and Q2.002: renumber").
  It becomes the next cue, so Go runs it.
- **CUE-06** `Replace`, `Merge` and `Update` on a cue list or chase without a `cue` number act on
  its current cue (Titan: update the live cue); on a list that is off they are refused ("Name a cue:
  Service is not running"). On a memory they act on its cue as before (PBK-13).

### Editing cues
- **CUE-07** `cue.delete {id, cue}` removes the cue; the playback's last cue cannot be deleted
  ("Delete the playback instead", PBK-14). Deleting the current cue leaves the output as it is;
  the next Go starts the cue after the deleted number. The app asks for a two-step confirm
  (PAT-10).
- **CUE-08** `cue.renumber {id, cue, to}` gives a cue a new number and moves it to its place in
  the order (refused when `to` is used or invalid). `cue.renumber_all {id}` numbers every cue
  1, 2, 3 … in their order. `cue.copy {id, cue, to}` copies a cue (values, times, legend, link,
  group times) to a free number in the same list. The current and next cue follow their cue.
- **CUE-09** `cue.times {id, cue, delay?, fade_in?, fade_out?, overlap?, link?, group_times?}` and
  `cue.legend {id, cue, legend}` change one cue; out-of-range values are refused (times 0–600 s,
  overlap 0–100 %, link offset 0–600 s, as PBK-12). A change to a running transition applies from
  the next cue started; the running one keeps its times.

### Running a cue list
- **CUE-10** **Go** (`cuelist.go {id}`): on a list that is off it fires the list at its next cue
  (the playback becomes active, PBK-25 groups apply, CUE-26 connects it) and starts that cue's
  transition; on a running list it starts the next cue. At the end with nothing next (CUE-21) it
  is refused with a warning ("Q7 Walk-out is the last cue") and nothing changes. Go on a paused
  list resumes it instead (CUE-12).
- **CUE-11** **Back** (`cuelist.back {id}`): starts the cue before the current one in number
  order, with that cue's fades and overlap but no delay, and without following links. The next
  cue becomes the one after it. On the first cue, or on a list that is off, it is refused with a
  warning. Back never wraps to the last cue.
- **CUE-12** **Stop** (`cuelist.stop {id}`): pauses the list: every running fade, delay, overlap
  stagger and link timer of the list holds where it is and the list's output freezes. Go resumes
  them with the time they had left; it does not start the next cue. Stop on a paused list does
  Back (Titan: Stop while paused goes back to the previous cue). Stop on a list with nothing
  running does nothing. Paused is live state.
- **CUE-13** **The transition.** When cue B starts (by Go, a link, Go to cue or Back), for each
  attribute of each fixture:
  - B's state (CUE-50) holds it at another value than the one it has or is fading to: it fades
    after B's delay from its current value to that value, staggered by B's overlap as PBK-15
    (fixtures in user-number order), `Colour` in linear target RGB, palette references live
    (PBK-18). B's times are used for tracked values too, so a jump to a cue fades everything to
    that cue's state in that cue's times. The current value of an HTP attribute is the list's own
    level for it before the fader (not the merged output); of an LTP attribute its current
    output. HTP rises over `fade_in` and falls over `fade_out`; LTP fades over `fade_in`.
  - B's state holds it at the value it has or is fading to (a tracked value after a plain Go):
    nothing changes; a running fade of an earlier cue runs on to its end.
  - The list output it before and B's state does not hold it: HTP fades to 0 over B's
    `fade_out` after B's delay; LTP keeps its current value as the list's value (held, not
    asserted again, so it does not beat a later LTP source, ENG-02).
  - Amendment (VS2-38, owner approved 2026-10-26): the previous rule is for
    whole fixtures. A **cell** attribute (PRG-47) the list output before and B's state does not
    hold is released to its fixture: after B's delay it fades over B's times (HTP `fade_out`, LTP
    `fade_in`) from its current value to what the cell follows, then the list no longer holds it
    for that cell, so within the list the cell shows its fixture's value (PRG-51), as it would had
    the list never held the cell. What the cell follows: the fixture's value for that attribute in
    B's state; without one, HTP 0 and LTP its current value. The virtual cell Dimmer has no
    fixture value (PRG-47) and goes to full. This holds for a cell value at 0 too, and for a snap
    (CUE-53: no delay, no fade). Two-cue list, both cues `901` and `901.2` at 30 %, fader full:
    removing `901.2` from the live Q1 → cell 2 is lit as cells 1 and 3 are (as on a fresh load),
    not dark; Q1 `901` red, Q2 `901` red and `901.2` blue, Go Q2 then Back → cell 2 fades to red.
  - Amendment (VS2-40, owner approved 2026-10-26): the mirror case. A **cell** attribute B's state
    holds and the list does not hold for that cell (it never did, or released it) comes in from
    where the cell is within the list: the current value of the list's fixture value for that
    attribute; without one, HTP 0 (LTP: its current output, as the first rule). The virtual cell
    Dimmer comes in from full. Its fade then follows the first rule (HTP falls over `fade_out`,
    rises over `fade_in`), and a cell value at 0 coming in is a change, not "nothing changes", so
    the cell goes dark. A released cell value still fading to its fixture (VS2-38) comes in from
    where that fade is. Q1 `901` full, Q2 `901` full and `901.2` at 30 % with 2 s fades: Go Q2 →
    cell 2 falls from full to 30 % over 2 s, never dark first; Q2 `901.2` at 0 instead → cell 2
    fades to dark.

  - Amendment (FIX-270; the owner's choice, 2026-12-29): an HTP attribute of a **whole fixture** that B's state holds and
    the list does not hold yet is **taken over** in B's times, whatever its value, a stored 0 included: after the
    delay and (above 0) its overlap stagger, over `fade_in` (a group time or a chase's crossfade in its place), its hold (ENG-28)
    goes from 0 to 1 while the list's own level goes from 0 to the value. Over a source of lower priority the light so
    fades from what stands there to the value; at equal priority nothing changes (ENG-01). A stored 0 that comes in
    counts in the cue's duration and progress, but takes no place in the overlap (it starts right after the delay), so
    the stagger of existing shows stays. A Go before the take-over is done goes on from the hold and level it has: the hold
    to 1 in the time the level takes, also when that cue drops the attribute (the level then goes to 0, held). An
    attribute the list has not held since it fired and the state does not hold stays open to lower priorities; one it
    has held stays at 0 as the third rule says. A cell comes in from the level VS2-40 names, with
    the hold its fixture has in the list. Move In Dark counts a fixture
    stored dark in the first cue as dark from there (CUE-76). High list, Q1 pars at 0 with `fade_in` 5 s, over a Normal
    look at full: Go at t = 0 → 128 at 2.5 s, 0 at 5 s.

  Service list, Q1 pars 201–208 at 45 %, Q2 only spots 301–306 at 80 % with `fade_out` 2 s:
  with tracking, Go → the spots rise and the pars stay at 45 % (tracked from Q1); with tracking
  off, the pars fade to 0 in 2 s while the spots rise.
- **CUE-14** **Attribute-group times** (owner decision 5 of `playbacks.md`): a cue's
  `group_times` maps attribute groups (I P C G B E S FX) to `{delay, fade}`. For the attributes of
  a listed group the group's `delay` replaces the cue's delay and its `fade` replaces both
  `fade_in` and `fade_out`; overlap still applies. Groups not listed use the cue's times. On a
  memory they apply to the LTP attributes of the listed groups when it triggers (PBK-15/16); its
  HTP attributes follow *m* as before. Fader mode 2 ignores them (PBK-17); chases ignore them
  (CUE-29). Washes Q3 with fade 2 s and P `{delay 1, fade 5}` → colour and dimmer in 2 s, Pan and
  Tilt start after 1 s and arrive after 6 s.
- **CUE-15** **The fader on a cue list** is its intensity master: *m* = the effective level (fader,
  Flash) at once; the list's HTP values are scaled by *m*, its LTP values are not. Fader modes
  0/1/2 and the kill point (PBK-15..17, 19) do not apply to a cue list; the cues' times do the
  fading. The list option `fader` decides what 0 means (owner, 2026-10-21: configurable per list;
  the setting `cue_list_fader` is the value a playback gets when it becomes a cue list):
  - `KillWithOff` (default, Titan *Intensity Kill With Off*): at 0 the list stays active
    on its current cue (HTP out, LTP held, Go still works); only Release kills it (CUE-17).
  - `KillAtZero` (Titan *Intensity Kill At 0*): when the effective level falls to 0 the list is
    killed (CUE-17). Go with the fader already at 0 runs the list with its HTP out (owner,
    2026-10-21), as `KillWithOff`.
- **CUE-16** **Fire first cue** (list option `fire_first_cue`, default on): the effective level
  rising above 0 on a list that is off fires it at its next cue, as Go. Off: the list becomes
  active with nothing on stage until Go.
- **CUE-17** **Kill and reset.** A list is killed by `KillAtZero`, by Release (PBK-22, PBK-23, the
  Go block's Release) and by its playback group (PBK-25). Every fade, delay and link timer of the
  list stops; the attributes of all its cues release as PBK-20 says (the release mask covers what
  any cue of the list holds); the list is off and its next cue is its first cue again. Fired
  again, it starts from the top: Go fires it at once, the fader only after it has been at 0
  (PBK-22).
- **CUE-18** **Go to cue** (`cuelist.goto {id, cue}`): starts that cue now with its own times, as
  Go would, in any order; on a list that is off it fires the list there. An unknown number is
  refused with a warning.
- **CUE-19** **Set next** (`cuelist.next {id, cue}`): the next cue becomes that cue, on or off;
  nothing changes on stage. Go then starts it (Titan: picking the next cue with wheel A). An
  unknown number is refused.
- **CUE-20** **Links** (Titan *Link Wait For Go / After Previous / With Previous*; the owner's
  follow and wait). A cue's `link` is `{"type":"Wait"}` (default: it waits for Go),
  `{"type":"After","offset":s}` (it starts *s* seconds after the cue before it has completed its
  transition: follow) or `{"type":"With","offset":s}` (it starts *s* seconds after the cue
  before it started: wait time). Links follow a cue started by Go, Go to cue or another link,
  never one started by Back. With loop on (CUE-21) the first cue's link follows the last cue. A
  cue started by a link never starts another one in the same tick (a chain of zero-time links
  moves one cue per tick, so a looping chain cannot stall the tick). Stop pauses the link timers
  (CUE-12), a kill cancels them (CUE-17), and Go on the list while a link is pending starts the
  pending cue at once. Service Q5 Sermon → Q6 Video with `After` 0: Go on Q5, once Q5 is done
  Q6 starts by itself.
- **CUE-21** **End of list** (list option `loop`): `StopOnFinal` (default for cue lists) leaves the
  last cue on stage with nothing next; `Loop` makes the first cue the next one after the last.
- **CUE-22** **Flash on a cue list** works as PBK-26 on the effective level; on a list that is off
  it fires the list at its next cue (released at fader 0 with `KillAtZero`, the list is killed).
  Swop works on a list as PBK-27 says when `handle_buttons` puts it on a button (CUE-25).
- **CUE-23** Priority, playback groups, release mask and time, paging locks, legends, icons and
  halos are per playback and apply to a list unchanged (PBK-07, 20, 24, 25, 31..33). The
  automatic icon and halo come from the first cue (PBK-32). Copy, Move and Delete of a playback
  (PBK-14) carry all its cues and list options; Delete kills a running list first (CUE-17).
- **CUE-24** The live state of a list (current cue, next cue, paused, progress of the current
  transition, running fades and link timers) is not saved (SHW decision 3); after a daemon start
  every list is off with its first cue next.

### Tracking (owner, 2026-10-21: pulled forward from phase 2)
- **CUE-50** **Tracking** (list option `tracking`, default on, Titan; chases never track). With
  tracking on, the state of cue *n* holds, for every fixture and attribute, the value of the last
  cue at or before *n* in number order that holds it (hard in that cue, tracked in the cues after
  it), looking back no further than the nearest Block cue at or before *n* (or *n* itself when it
  is a Solo cue), and skipping Cue Only and Solo cues before *n* (CUE-51: a Solo cue before *n*
  is not there for *n*, as a Cue Only cue). With tracking off, the state of cue *n* is its own
  values. Switching tracking changes no cue and applies from the next cue started. Church: Q3
  Worship holds only the washes' colour and position; the pars' Q2 look tracks into Q3, so no
  cue has to repeat the pars.
- **CUE-51** Per cue `track` (Titan's cue tracking options): `Track` (default); `Block`: nothing
  tracks into this cue (its state is its own values) and later cues track from it; `CueOnly`: its
  values do not track into later cues, so the next cue's state is as if this cue were not there
  and what it changed comes back; `Solo`: Block and Cue Only together. Q6 Video `CueOnly` takes
  the pars to 15 % and the spots to 0; Go to Q7 Walk-out brings back the Q5 state for everything
  Q7 does not hold.
- **CUE-52** **Update modes** (Titan): with tracking on, Update and Merge on a cue (CUE-04, 06) store
  each changed attribute by the setting `update_mode` (default `Forwards`, overridable per record).
  On a tracking list Update takes the attributes of the cue's state, tracked ones included (owner,
  2026-10-21); with tracking off, those the cue holds (PBK-13).
  - `Forwards`: in the cue; later cues that do not hold it track the new value.
  - `CueOnly`: in the cue, and the cue right after it, when it neither holds it nor is a Block or
    Solo cue, gets the attribute's old state value as a hard value, so later cues keep what they had (an
    attribute the state did not hold before gets 0 there when it is HTP; an LTP one tracks on).
  - `Backwards`: in the cue its value tracks from (the cue itself when the value is hard there or
    new), so every cue in between changes too, and protected after the cue as `CueOnly`.
  - `Both`: in the cue its value tracks from, without protection, so it also changes forwards
    until a cue holds it.

  With tracking off every mode stores in the cue. `Replace` stores the cue's new contents; later
  cues track from them.
- **CUE-53** Tracking follows the stored order: a cue that is inserted, recorded to a new number or
  copied tracks into the cues after it; after a Delete the cues after it track from the cue
  before it (what only the deleted cue set is gone from them); Renumber changes the order tracking
  follows. An edit that changes the current cue's state is on stage on the next tick without a
  fade (PBK-13); the other cues show their new state when they start.
- **CUE-54** **Cue view.** `cue.view {id, cue}` → to the asking client only (as LIB-14)
  `{"v":0,"type":"cue.view","playback":1,"cue":3.0,"fixtures":[{"fixture":201,
  "values":{"Dimmer":{"value":0.45,"from":1.0}}}]}`: the cue's state sorted by fixture, `from` the
  cue the value is hard in (this cue when hard), references and colours as PAL-25. The app asks
  again after a `playbacks` delta while the view is open. `cue.remove {id, cue, fixture,
  attribute?}` takes a hard value (or all of a fixture's) out of a cue, so it tracks from earlier
  cues again. App: the Cue softkey **View Cue** shows the Cue view in place of the Cue list window:
  a row per fixture, columns as the Programmer window (UI-14), hard values in normal text,
  tracked values magenta, references cyan; a right-click on a hard value offers Remove (two-step).
  The Cue list window gains a Track column (`·`, B, CO, S). UI-03 gains magenta = tracked value
  (research: the cross-vendor rule).
  Amendment (VS2-37, approved by owner 2026-10-26): `cue.remove`'s `fixture` is an
  item (IPC-42): `201` for the fixture, `"901.2"` for a cell. An item is one row of the Cue view and
  is removed alone: a cell item takes out only that cell's hard values (the fixture's own values and
  its other cells stay), a fixture item without `attribute` only the fixture's own values (its cells'
  values stay; remove those row by row). A cell that holds no hard value of `attribute` (or none at
  all) is refused with a warning naming the item ("Q3 holds no 901.2 of its own", CUE-49). App: a
  right-click on a hard value in a cell row picks it as on a fixture row; the Remove softkey names
  the cell ("Dimmer of 901.2") and sends the cell item.
  Amendment (VS2-39, approved by owner 2026-10-26): a change of a cue's values alone is a stored
  change, so it sends the PBK-35 `playbacks` delta even when nothing else in the list's entry
  moves (the entry carries no values). This covers Remove, Undo and Redo of it (from the app or a
  control surface) and an Update into an existing cue; the open Cue view asks again on that
  delta, so a restored row shows at once. The app sends no extra `cue.view` after Remove.

### Handle buttons (answers PBK-29)
- **CUE-25** The two buttons of a handle follow what is on it (owner, 2026-10-21; Titan's key
  profiles have a section per kind for the same reason). Defaults:

  | Kind | Upper button | Lower button |
  | --- | --- | --- |
  | Memory | Swop (PBK-27) | Flash (PBK-26) |
  | Cue list | **Go** (CUE-10 on this list) | Flash (CUE-22) |
  | Chase | **Tap** (CUE-33) | Flash (CUE-31) |
  | BPM master | — | **Tap** (CUE-33, 35) |
  | Rate master | — | — |

  The setting `handle_buttons` (a small key profile for the whole show; key profiles per user
  stay later; owner, 2026-10-21) is one of:
  - `BestPractice` (default): the table above, so a playback takes the buttons of its kind the
    moment it becomes a cue list or chase (Append, Insert, a kind change) and loses them when it
    goes back to a memory.
  - `Titan`: Titan's factory key profile, Swop / Flash on every kind except masters (a BPM master
    keeps Tap); Go is then in the Go block and Space only.
  - `Custom`: a pair per kind (`Memory`, `CueList`, `Chase`, `BpmMaster`, `RateMaster`; a kind
    left out uses `BestPractice`). Each button is one of: Flash, Swop, Go, Back, Stop, Tap,
    Release or none, as far as the kind has it (Go/Back/Stop on lists, Tap on chases and BPM
    masters, Flash/Swop/Release on everything but masters). A handle's Go acts on its own list,
  wherever the Go block points.
- **CUE-55** `playback.button {id, button: "upper"|"lower", on}` presses or releases a handle
  button; the engine does what `handle_buttons` assigns (held functions, Flash and Swop, follow
  `on`; the others act on the press). The app's strips and later the control surfaces (CTL) send
  this, so the assignment lives in the engine. `playback.flash`/`playback.swop` stay (PBK-36)
  and work on lists too; `playback.flash` on a master is refused with a warning.

### The connected list and the Go block (owner decision 1)
- **CUE-26** *(Amended, P2-20, approved by owner 2026-12-16: a timeline can be connected, but is never picked by itself,
  `timeline.md` TML-13; built with TLB-01.)* The engine keeps one **connected** list (live state, not saved): a cue list or a
  chase, or none. It changes:
  - by `cuelist.connect {id}` (in the app: a plain tap on a list's strip legend, CUE-44);
  - while the setting `auto_connect` is on (default on, Titan *Auto Connect*): when a list fires,
    or gets Go, Go to cue or Set next from its own handle;
  - when there is none (daemon start, show opened, the connected list deleted, turned into a
    memory or a master): the first list in handle order (page, then slot) becomes connected, so
    the Go block always has a list when the show has one.

  Connecting never changes what is on stage. A `connected` delta follows every change.
- **CUE-27** `cuelist.go`, `cuelist.back`, `cuelist.stop`, `cuelist.goto`, `cuelist.next` and
  `playback.release` without an `id` act on the connected list; with none they are refused with a
  warning ("No cue list connected"). The Go block and Space send them without an id.

### Chases (owner decision 6 of `playbacks.md`)
- **CUE-28** A chase runs its steps by itself, in the order of CUE-30, each lasting *T* = 60 /
  effective BPM. Its clock advances each tick by Δt / *T* steps from the tick's timestamp, so a
  tempo change takes effect at once without a jump in the running step; it moves at most one step
  per tick: a tick that finds more than one step due (a stalled tick) starts one and keeps less
  than a step of the rest. It starts with its first step (the last one when the direction is
  `Backward`), or the step Set next chose, when it fires (fader, Flash or Go), and a kill (PBK-19
  kill point, PBK-22, PBK-25) resets it to that step. A step is due when the clock reaches it
  (allow 1e-6 of a step for float error). The first step fades in over the crossfade as every
  step does (Titan: LTP follows the chase's fade times as soon as the fader is above zero).
- **CUE-29** Chase options (`chase`): `bpm` 1–600 (default 120), `crossfade` 0–100 % (default 0),
  `direction`, `loop` (default `Loop`), `speed_source` (default `Free`). On each step the step's
  values fade from their current value over `crossfade` · *T* with CUE-13's rules (HTP not in the
  step fades to 0, LTP held); 0 snaps; at 50 % the step fades for half its time and holds for the
  other half (Titan). The steps' own times, overlap, group times and links are ignored in
  phase 1. Effective BPM: `Free` = `bpm`; `Bpm n` = BPM master *n*'s tempo (CUE-35); `Rate n` = `bpm` ·
  Rate master *n*'s rate (CUE-36). A source whose master does not exist runs as `Free` and is
  kept, so a master recorded later with that number takes over.
- **CUE-30** `direction`: `Forward` (default), `Backward`, `Bounce` (1 2 3 2 1 2 …) or `Random`
  (never the same step twice in a row, chosen by a fixed pseudo-random sequence seeded from the
  playback id and the step count and restarted by a kill, so it is deterministic, ENG-11). With
  `loop` `StopOnFinal` the chase runs one round and stays on its last step, active (owner,
  2026-10-21): `Forward` on the last step, `Backward` on the first, `Bounce` after going there and
  back (1 2 3 2 1, stays on 1), `Random` after as many steps as the chase has.
- **CUE-31** The fader on a chase is its intensity master as on a memory in mode 0 without times:
  *m* = the effective level at once, HTP scaled, LTP not (and not gated by the LTP trigger level,
  as on a cue list); the kill point applies (PBK-19) when the effective level falls to 0, so a
  chase pulled to 0 is killed and reset. Go with the fader already at 0 runs the chase with its
  HTP out (owner, 2026-10-21: the common practice, as CUE-15 `KillAtZero`). Flash fires it and
  lifts it to full while held (PBK-26).
- **CUE-32** Go, Back and Stop on a chase (Go block, connected chase): Go on a chase that is off
  fires it (CUE-28); Stop pauses its clock and the running crossfade; Go on a paused chase resumes
  it; Go on a running chase starts the next step now and restarts the step clock; Back starts the
  previous step now and restarts the step clock; Go to cue *n* starts step *n* and restarts the
  step clock. Set next sets the step Go or the clock starts next. The previous step is one step
  against the direction (owner, 2026-10-21): `Forward` *n* − 1, `Backward` *n* + 1, `Bounce`
  against its current way, `Random` the step shown before the current one; with `Loop` it wraps
  (Back on step 1 of a `Forward` chase starts the last), with `StopOnFinal` Back at the start is
  refused. On a paused chase Back and Go to cue step with the crossfade and the chase stays
  paused (Titan: Prev/Next Step while stopped); Stop on a paused chase does Back (as CUE-12);
  only Go resumes the clock, counting the step from the resume. Back, Stop, Go to cue and Set
  next on a chase that is off are as on a cue list (CUE-11, 12, 18, 19). Release kills it
  (CUE-17).
- **CUE-33** **Tap** (`playback.tap {id}`, the chase's upper button, the Go block's Tap): taps are
  timed at the moment the daemon receives the command, passed to the core with the action (not
  the tick, which would round to 25 ms). The first tap, or a tap more than 2 s after the previous
  one, starts a new series and changes nothing; each further tap sets the BPM to 60 / the mean of
  the series' last three intervals at most, clamped to 1–600 and rounded to 0.1 BPM, and starts
  the next step at that moment (beat sync): the step clock counts from the tap's time, so the
  step after it falls *T* after the tap. On a chase following `Bpm n` the tap goes to that
  master; otherwise it sets the chase's own `bpm` (saved). A tap on a BPM master beat-syncs every
  running chase that follows it (owner, 2026-10-21: everything on the master taps in time). A
  tap on a paused or an inactive chase only sets the tempo. Tap on a memory, a cue list or a Rate
  master is refused.
- **CUE-34** `playback.bpm {id, bpm}` types a tempo for a chase or a BPM master (1–600, else
  refused); the Go block's BPM field sends it. On a chase following `Bpm n` it goes to that
  master, as a tap does (owner, 2026-10-21). It changes no running step (CUE-28).

### Speed masters (owner decision 6 of `playbacks.md`; owner decision 5)
- **CUE-35** **BPM masters 1–8** (Titan *BPM 1–8*). `master.record {page, slot, kind: "Bpm",
  number}` puts one on an empty handle (a used handle, a number in use or outside 1–8 is refused).
  It holds `bpm` (default 120, saved), set by Tap (CUE-33) and by `playback.bpm`, and a
  `multiplier` (/4, /2, ×1, ×2, ×4, default ×1) that scales the tempo it gives chases. Its
  `fader` option (owner, 2026-10-21: tap or type by default, Titan's behaviour possible):
  - `None` (default): the fader is not used; the strip shows the tempo instead of a level.
  - `Bpm` (Titan *BPM On Fader*): the fader sets the BPM, 0 % → 0 (stopped) to 100 % →
    `fader_max` (option, default 240 BPM); the last of a fader move, a tap or a typed tempo sets
    the tempo, so a tap is never undone until the fader moves again.
  - `Multiplier` (Titan *Multiplier on Fader*): the fader picks the multiplier in five equal
    zones /4, /2, ×1, ×2, ×4; the tempo comes from Tap or typing.

  Ableton sync (IDEA-16, phase 2) will be a third tempo source next to Tap and typing.
- **CUE-36** **Rate masters 1–4** (Titan *Rate 1–4*). `master.record {…, kind: "Rate", number}`
  as CUE-35. Its rate is fader · `rate_scale` (option 100 or 200 %, default 200 %: fader 50 % =
  ×1, full = ×2, 0 = stopped); the fader level is live state like every level. Rate masters
  scale chases in phase 1 (shapes in phase 2).
- **CUE-37** Masters never enter the merge, are never killed or released, and ignore priority,
  group and release options; they page, lock, Copy, Move and Delete as playbacks (PBK-07, 14);
  a copy gets the next free number of its kind (refused when there is none). Recording, Append or
  Insert onto a master's handle is refused ("Handle 1.3 holds BPM 1").
  Their Playback Options show only Handle and Master tabs. Deleting a master makes its chases run
  as CUE-29 says for a missing master.

### Show file (extends `showfile.md`, `playbacks.md` PBK-34)
- **CUE-38** Schema version 4 (SHW-04 migration from 3):
  - each cue gains `number`, `legend`, `link`, `track` and `group_times` (only the groups set, in
    I P C G B E S FX order), after `overlap` and before `values`;
  - each playback gains, after `group`, `kind`, `list` (`{"tracking":true,"fader":"KillWithOff",
    "fire_first_cue":true,"loop":"StopOnFinal"}`) and `chase` (`{"bpm":120.0,"crossfade":0.0,
    "direction":"Forward","loop":"Loop","speed_source":"Free"}`), always written, and `master`
    (`{"number":1,"bpm":120.0,"multiplier":1.0,"fader":"None","fader_max":240.0}` or
    `{"number":1,"rate_scale":200}`) on masters
    only; `speed_source` is `"Free"`, `{"Bpm":n}` or `{"Rate":n}`;
  - `settings` gains `auto_connect` (true), `cue_list_fader` (`KillWithOff`), `update_mode`
    (`Forwards`) and `handle_buttons` (`"BestPractice"`, `"Titan"` or
    `{"Custom":{"CueList":["Go","Back"]}}`, CUE-25).

  The 3 → 4 migration numbers each playback's cues 1, 2, 3 … in their order, with empty legends,
  link `Wait`, track `Track`, no group times, kind `Cues` and the default `list` and `chase`
  options.
- **CUE-39** Lenient load (SHW-07), each with one warning naming it: a cue whose number is out of
  range, has more than three decimals or repeats an earlier one is left out (a playback left
  without cues stays, PBK-44); a link, group time or list/chase option out of range is set to its
  default; a `Custom` button a kind cannot have is set to that kind's `BestPractice` button; a
  master whose number is out of range or used by an earlier master of its kind is left
  out; a master with cues loads without them.

### IPC (extends `ipc.md`, PBK-35/36)
- **CUE-40** Each snapshot `playbacks` entry gains `kind`; `cues` (`[{"number":2.5,"legend":"Welcome",
  "delay":0,"fade_in":2,"fade_out":2,"overlap":100,"link":{"type":"Wait"},"track":"Track","group_times":{},
  "groups":["I","C"]}]`, without values); `list`, `chase` and `master` as CUE-38, `chase` with
  `effective_bpm`; and live `cue` (`{"current":2.0,"next":3.0,"progress":0.4,"paused":false}`,
  `current`/`next` `null` when none; for a chase the step numbers). `groups` (PBK-35) becomes the
  groups of all cues. The small `playback` delta gains `cue` and, on chases and masters, `bpm`
  (effective); it is sent at most once per tick while a transition runs (IPC-05). Any stored cue
  change sends the PBK-35 `playbacks` delta. The snapshot gains `"connected": 1` (an id or `null`)
  and a `connected` delta; `playback_settings` gains the four CUE-38 settings.
- **CUE-41** Commands (refusals are warnings, IPC-06), each `id` optional where CUE-27 says so:
  `cuelist.go {id}` · `cuelist.back {id}` · `cuelist.stop {id}` · `cuelist.goto {id, cue}` ·
  `cuelist.next {id, cue}` · `cuelist.connect {id}` · `playback.button` (CUE-55) ·
  `playback.tap {id}` · `playback.bpm {id, bpm}`
  · `playback.record` gains `mode` `Append`/`Insert`, `cue` and `update_mode` (CUE-03..06, 52) ·
  `playback.options` gains `kind`, `list {…}`, `chase {…}`, `master {…}` (each field optional) ·
  `cue.times`, `cue.legend`, `cue.delete`, `cue.renumber`, `cue.renumber_all`, `cue.copy`
  (CUE-07..09) · `cue.track {id, cue, track}` (CUE-51) · `cue.view`, `cue.remove` (CUE-54) ·
  `master.record {page, slot, kind, number?}` (no number: the lowest free one, `ipc.md` IPC-26) ·
  `settings.playback` gains the CUE-38 settings. Wire details: `ipc.md` IPC-24..27 (VS3-05).

### App (UI v0.1; amends `ui.md` UI-13, 18, 19, 22, 23 and PBK-37..39 when approved)
- **CUE-42** **Go block** (UI-23) shows the connected list:
  - header: its legend (else `page.slot`) and handle on the left; live and next fade time
    ("live 3s · next 2s", in/out as "2/4s") on the right; for a chase "120 BPM · xfade 50 %";
    an amber "fader 40 %" when the list's effective level is below 100 % (so a Go at fader 0 is
    explained);
  - the "now" line: current cue number in green and its legend, with the progress while a
    transition runs; amber "paused" while paused;
  - the GO button with the next cue's number and legend, a progress bar along its bottom, "end of
    list" and disabled when nothing is next;
  - the row Back · Stop · Release (Stop lit amber while paused); a chase adds Tap and the BPM
    field (scroll to adjust, type to set, CUE-34);
  - with no connected list, the block is disabled with "No cue list". It is never covered (UI-23).
  - **Amended 2026-10-25 (VS4-06), approved by owner 2026-10-25:** current and next must not be
    mistaken for each other (the VS4-04 run mixed them up on the Mac). The "now" line is the
    largest text in the block: the current cue number and legend at 20 pt, green, with a green
    bar along its left edge like the current row of the Cue list window (CUE-43). The next cue on
    the GO button is small and grey: `Next: <number> <legend>` at the small size in the secondary
    text colour (`fg2`), never green; "end of list" keeps that style. The word GO stays the
    button's large green caption. Titan reference as CTL-63: the live cue highlighted, the next
    cue quieter. Checked in `tests/manual/app-cuelists.md` (a Go block line: current large and
    green, next small and grey with "Next:").
- **CUE-43** (A tap with a function armed: UI-42.) **Cue list window** (UI-13) shows the connected list: title "Cue list · <legend>",
  info "1.1 · 7 cues"; columns Q, Legend, Delay, Fade (in/out), Link (`·`, "follow +1s", "with
  +2s"), Track (CUE-54), Groups; the current row marked green, the next row outlined; a running transition shows
  its progress in its row. A tap on a row sets it next (CUE-19), so a tap can never change the
  stage. A right-click on a row opens the Cue softkeys: Go to cue (CUE-18), View Cue (CUE-54),
  Edit Times (the
  Times tab for that cue, CUE-46), Set Legend, Renumber (type a number), Copy (type a number),
  Delete (two-step). With no list: the sketch's empty table and "No cue list connected".
- **CUE-44** **Strips** (UI-22, PBK-37): the two buttons are labelled with what `handle_buttons`
  assigns to the kind (GO, TAP, FLASH, …; CUE-25), send `playback.button` (CUE-55) and are live
  while pressed; the legend's second
  line shows "Q3 › 4" on a cue list, the step and BPM on a chase ("2/8 · 120"), "BPM 1 · 120 ×1"
  or "RATE 2 · ×1.0" on a master (a BPM master's tempo and × are the effective ones: with fader
  `Multiplier` the × is the fader's zone, not the stored multiplier; IPC-28, VS3-08); the level bar of a running cue list shows the transition's
  progress (sketch); the connected list's strip has a 2 pt blue frame (UI-03: the selected
  playback). A plain tap on a list's legend (no function button armed) connects it (CUE-26).
- **CUE-45** **Record** on a used handle shows the softkeys Replace, Merge, **Append**, **Insert**
  and Cancel (PBK-38). Record + tap a row of the Cue list window shows Replace, Merge, Update and
  Cancel for that cue (CUE-04). Record, a number on the keypad, then a tap on a handle records to
  that cue number (Titan *Record, Cue n*). On a tracking list the Record context has an Update
  Mode softkey (Forwards, Cue Only, Backwards, Both; CUE-52) for this record.
- **CUE-46** **Playback Options** (PBK-39) gains, by kind: a **Cue list** tab (kind, tracking,
  fader, fire first cue, loop) and a **Chase** tab (kind, BPM, crossfade, direction, loop, speed source);
  the **Times** tab gets a cue picker (default the current, else the first cue), link type and
  offset, track (CUE-51), and an IPCGBES row of group times (delay, fade, or "—" for the cue's times); a master
  shows Handle and **Master** tabs (number, multiplier, fader mode and maximum, or rate scale).
  `Auto connect`, the cue-list fader default, the update mode and the handle buttons per kind
  sit in the Playback settings.
  Only what applies is shown (VS3-08): the **Fader** tab (fader mode, kill point) only on a memory,
  since neither applies to a cue list (CUE-15) or a chase (CUE-31); on a chase the Cue list tab
  shows only kind and Renumber All and the Times tab has no track (a chase never tracks and
  ignores the list's fader, fire first cue and loop, CUE-28..31, 50). The group-times row of a cue
  without group times is the group letters and a "—" button each; the delay and fade rows appear
  once a group has its own times.
- **CUE-47** **Keys** (UI-19 amended): while Keys is live, Space = Go and Shift+Space = Back on the
  connected list; never while a text field has focus (UI-19). Space does nothing while Keys is
  off, so a stray key never fires a cue (research: "Space = Go only when armed").
- **CUE-48** `tests/manual/app-cuelists.md` walks the service list (VS3-01): Append Q1..Q7 without
  Clear between cues and with tracking, a Cue Only video cue, Update in each mode, the Cue view,
  Insert Q2.5, renumber all, link Q5 → Q6, group times on the washes, Go /
  Back / Stop / Go to cue / Set next from the Go block, Space and the handle's Go, a second list
  connected by a tap and by auto connect, the fader options, Release and reset, a chase with Tap,
  crossfade, Bounce and a BPM master in each fader mode and a Rate master, changed handle
  buttons, read on Art-Net; and a daemon restart with the
  lists back from the show.

### Safety and determinism
- **CUE-49** Every refused list action returns a warning and changes nothing (PBK-43); nothing a
  list, link chain, chase or master does can stop the tick or the output (ENG-12). Same patch and
  same timestamped actions (tap times included) → identical list state and frames (ENG-11). The
  core has no clock and no random source of its own (CUE-30, 33).

### Changing what is recorded (IDEA-35 batch B, P1-29; approved by owner 2026-11-04)
Titan pages used: *Cue List Timing*, *Creating a Cue List*, *Editing Cue Lists*, *Editing Cues*. What a page does not say is marked as our own choice.
- **CUE-56** **As In** (I1; amends CUE-02, 09, 13, PBK-16; Titan: Fade Out and Delay Out default to *As In*, a typed value overrides, a blank box links them again). A cue's
  `fade_out` and new `delay_out` are a time or **As In**, default As In: they then have the value of `fade_in` and `delay`. CUE-13's HTP attribute falling waits `delay_out` and
  falls over `fade_out`; rising HTP and LTP keep `delay` and `fade_in`; an effect the cue lacks leaves as a falling HTP does (FX-26). The transition's duration (CUE definitions) and so the `After` link use these values. Back has no delay (CUE-11), out included.
  Group times (CUE-14) still replace both; chases ignore all of them (CUE-29). A memory has only `fade_out` (PBK-16, mode 1; As In follows `fade_in`) and ignores `delay_out`: Titan's *Cue Timing* has no delay out, and as an own choice its fade out follows
  as on a list, so one cue has one rule. Q2 pars 80 % → Q3 pars 20 %, `fade_in` 3 s, nothing else set: Go → down over 3 s; `fade_out` 5 → over 5 s; As In again → 3 s.
  Tests `cue_56_…`, scenario `CUE-56-*.json`.
- **CUE-57** New cues (amends PBK-12, PBK-46). The settings `cue_fade_out` and new `cue_delay_out` are a time or As In, default As In. *New cue times* gains Delay out, and both out rows show "as in" with an empty field: an empty field means As In. `cue_56_…` covers a recorded cue.
- **CUE-58** Schema 11 (SHW-04 migration from 10; a show keeps its output on load). Each cue gains `delay_out` and `dormant` (CUE-61), both absent when As In or empty. A `fade_out` equal to its `fade_in` becomes As In, which changes no output; any other `fade_out` stays
  the number it was, so a cue with `fade_in` 3 and `fade_out` 0 still snaps down, and shows that 0 in the Out column. Settings the same. Lenient load as CUE-39. An older engine refuses schema 11 (SHW-04), so a show saved with this release does not open on the church Mac until that Mac is updated. Test `cue_58_…`.
- **CUE-59** **Effects in the Cue view** (B3; amends CUE-54; Titan: Cue View has a Shapes view). `cue.view` gains `effects: [{"entry":7,"look":"Sweep","shape":"Sine","attributes":["Pan"],"members":[301,302],"from":2.0}]`, the entries of the cue's state (FX-27), `from` as CUE-54, an entry tracked for only some members listed with
  those members. App: one row per entry under the fixture rows: look or shape, attributes, member count, magenta when tracked. `cue.remove_effect {id, cue, entry}` takes a hard entry out, two-step as Remove (softkey *Remove*, a right-click picks the row), on stage on the next tick (CUE-53); a tracked one is refused ("Q3 holds no effect 7 of its own"). Changing parameters goes through Include (PBK-48). Test `cue_59_…`.
- **CUE-60** **Remove a whole fixture** (B5; amends CUE-54; Titan: *Remove Fixtures* in Cue View). A right-click on the fixture number of a row picks the item; softkey *Remove* names it ("fixture 201", "901.2") and sends `cue.remove` without `attribute`. `cue.remove` of an item also takes it out of the members of the cue's own effect entries, and an entry left without members goes. It takes out hard values only, as CUE-54: what tracks from an earlier cue stays visible. Test `cue_60_…`.
- **CUE-61** **Off and On** (B5; Titan: "Off" is not a recorded zero, the attribute is skipped when the cue fires; *Off*/*On* softkeys in Cue View). `cue.off {id, cue, fixture, attribute?, off}` moves a hard value (or all of an item's) between `values` and a new `dormant` map of the cue, so nothing that plays a cue sees a dormant value: the attribute
  tracks from earlier cues as if the cue did not hold it, and a live cue shows that on the next tick (CUE-53). A tracked value, or one that is not there, is refused. Dormant values are kept through Copy, follow palette deletion (PAL-18), fixture removal (PAT-26) and mode change (PAT-27) as values do, and are counted by IPC-54. Record or Merge of that attribute stores the new value and drops the dormant one; Replace drops all of the cue's dormant values; Update and Include do not read them. `cue.view` gains `dormant` per fixture with `value`; the row shows it struck through and dim; softkeys *Off* and *On* act on the picked value. Test `cue_61_…`.
- **CUE-62** **Stay in Record to build a list** (I3; amends CUE-45; Titan: Record, Create Cue List, the handle; each further press of its Select or Append Cue stores the next cue; Exit ends. It warns against Clear between cues). The Record context gains **Create List** and **Create Chase**. Then:
  - A tap on a handle stores the programmer's contents and Record stays armed on that handle: an empty handle gets its first cue (`playback.record` gains `kind`, `Chase` or `Cues`, honoured only on a new playback), a used one takes an Append without the softkeys. A strip's Flash or Swop is that tap (UI-43); softkey *Append* does the same; a further tap appends. "Building 1.1: tap it or Append for the next cue, Exit ends."
  - A tap on another handle, or Create Chase on a used handle that is not a chase, is refused and stays armed. An empty programmer is refused as PBK-09 and stays armed. A number on the line records to that number as CUE-45.
  - From Create List or Create Chase until it ends, a fixture tile, group tile, palette cell (effect palettes too) and the command line do their normal action, so the next look can be made; only a handle stores, and a cue row is refused with the Building message (amends UI-42; owner's answer 2026-11-05: Titan's flow changes the programmer between cues). A Clear does not end it.
  - Exit, Esc or a screen opening ends it (UI-44, 45). The programmer stays as it is between cues (PBK-09), each cue is one undo step, Go and Space stay live. The Options route to a chase stays. Test `cue_62_…` for `kind`; the rest by hand.

### Working on many at once (IDEA-35 batch D, P1-36; approved by owner 2026-11-07)
- **CUE-63** **Delete several cues** (D1; amends CUE-07; Titan: hold the first cue, press the last, *Not* takes one out). `cue.delete {id, cues: [2, 3, 3.5]}`: each cue goes as CUE-07, and tracking afterwards is as if they were deleted one by one in number order (CUE-51). Deleting every cue of the playback is refused ("Delete the playback instead", PBK-14). An unknown cue refuses it all. One undo step. Copying or moving several cues stays out, as copying cues between lists does. Test `cue_63_…`: three cues out of five, tracking after, all cues refused, one undo.

### Go at zero (IDEA-35 batch F, P1-40; approved by owner 2026-11-10)
- **CUE-64** **A Go with the fader at 0 says why it is dark** (K12; CUE-15 and CUE-42 stay). While the list's fader is at 0 %, the
  amber text in the Go block reads "fader 0 % · no output"; between 0 and 99.5 % it stays "fader n %". Checked by hand.

### Behaviour that differs from Titan (IDEA-35 batch I, P1-42; approved by owner 2026-11-14)
Checks behind these criteria: `tests/manual/runs/2026-11-14-I-checks.md`. Titan pages used: *Chase Playback*, *Chase Options*,
*Cue List Playback*, *Editing Cue Lists*, *Creating a Cue List*. What a page does not say is marked as our own choice. The rest of
batch I is PRG-102, 103 (`programmer.md`), PBK-54 (`playbacks.md`), FX-46..48 (`effects.md`) and SHW-26 (`showfile.md`); the
questions are below, *Owner decisions (P1-42)*.
- **CUE-65** **A connected chase's speed and crossfade at hand** (I4; amends CUE-42; P1-42 question 3; Titan: the left wheel
  is speed, the right wheel crossfade while a chase is connected). The Go block of a chase shows crossfade as a field beside the
  BPM field (CUE-34): scroll to adjust in whole percents, type to set, saved to `chase.crossfade` as the Chase tab does. The
  control vocabulary gains `speed` and `xfade` (relative, same targets as `tap`, none = the connected list): a turn of one step
  moves the tempo by 1 BPM (to the BPM master the chase follows, as CUE-34) or the crossfade by 1 %; on a list that is not a chase
  they are refused. The attribute wheels stay attribute wheels. Tests `cue_65_…` for the two actions; the field by hand.
- **CUE-66** **Go and Back set a chase's direction** (I7; amends CUE-32; P1-42 question 4; Titan: Next Step and Prev Step set the
  direction of the connected chase). On a running chase whose direction is `Forward` or `Backward`, Back starts the previous step
  and sets `Backward`, and Go starts the next step and sets `Forward`; the step is taken in the new direction, so Back starts step
  *n* − 1 and Go step *n* + 1 whatever the direction was, wrapping with `Loop` and refused past the end with `StopOnFinal` as
  CUE-32 (clarified in TTN-03: CUE-32's "one step against the direction" would make Back on a `Backward` chase go up). A paused
  chase steps as CUE-32 and keeps its direction. The direction is saved, as a tapped tempo is (CUE-33). On
  `Bounce` and `Random` Go and Back step as CUE-32 and leave the direction alone (our own choice: a key press never undoes a
  bounce). The Go block of a chase gains a direction button that cycles Forward, Backward, Bounce, Random (Titan: ↔ for bounce,
  Review for random); the control vocabulary gains `direction <forward|backward|bounce|random>` with the targets of `tap`.
  Tests `cue_66_…`.
- **CUE-67** **The Cue list window follows the live cue** (I5; amends CUE-43; P1-42 question 5; Titan: Playback View scrolls to
  keep the active cue in sight). When the current cue of the shown list changes (Go, Back, a link, Go to cue, a connect), the window
  scrolls so that the current row and the row after it are in sight, with one row above when there is room; a cue that was already
  in sight does not scroll. A **Follow** toggle in the window's header (on by default, remembered by the app) turns it off; a hand
  scroll does not, so the next Go brings the live cue back. Checked by hand on a list of 40 cues.
- **CUE-68** **A second Go too soon is ignored** (K4; amends CUE-10, CUE-32; P1-42 question 6; Titan documents no guard, so this
  is our own choice: Space and a mouse repeat easily in the dark). The playback setting `go_guard` (0–2 s in 0.1 s steps,
  default 0.5 s; 0 = no guard, as Titan) refuses a Go on a list or chase that comes less than `go_guard` after the last Go it
  accepted on that list, with the warning "Go ignored: 0.3 s after the last Go (guard 0.5 s)". The time is when the daemon receives
  the command, passed to the core with the action, as a tap is (CUE-33). Every source counts the same (app, Space, a surface, the
  phone, OSC). Back, Stop, Go to cue, Set next and a Go that resumes a paused list are never guarded. Playback settings show it as
  *Ignore a second Go within*. Tests `cue_68_…`.
- **CUE-69** **Move or copy a block of cues** (M4; amends CUE-08, CUE-63's out-of-scope note; P1-42 question 10; Titan: Copy or
  Move, a block of cues, `@ n`). `cue.move {id, cues: [3, 4, 5, 6], to, target?}` and `cue.copy {id, cues, to, target?}`:
  - the cues, in number order, become a block numbered `to`, `to` + 1, …; `to: "end"` starts the block at the first whole number
    after the last cue of the target (Titan `@ @`). `target` is another cue list or chase (default the same list); a memory or a
    master as target is refused;
  - nothing changes when a cue is unknown, a new number is not valid (CUE definitions), or a new number is held by a cue of the
    target that is not itself moving; the warning names the first ("Q21 is in the way: renumber or pick another number");
  - Copy keeps what `cue.copy` keeps (CUE-08) plus effects and dormant values (CUE-59, 61). Move keeps the cues themselves, so
    hard values stay hard; in a tracking list what a cue tracks follows its new place, as after a renumber (CUE-08, 51). Moving
    every cue out of a list, or moving the live cue of a running list to another list, is refused ("Q3 is live on 1.1");
  - the current and next cue follow their cue (CUE-08). One undo step.
  In the app, Move or Copy armed, then cue rows picked as for Delete (UI-64: a tap, ⇧ for a range, ⌘ for one more), then a number
  and Enter on the keypad, or *End*; a tap on another list's handle before the number makes it the target ("Move 4 cues to 1.3:
  type the first number"). Tests `cue_69_…`: a song of four cues moved after Q20, a copy to another list, a block that collides,
  tracking after a move, one undo.

### Unfold (IDEA-46; P1-46, approved by owner 2026-12-03)
Titan's *Editing a Cue List using Unfold* and *Editing a Chase Using Unfold* (v17, v18): Unfold, then a list's handle, puts
one cue on each fader; raising a fader plays that cue with its times; Record Step, Insert Step, Copy, Move, Delete and Set
Legend work on the cue under a fader; Unfold again leaves. Titan is silent on what the page's own playbacks, the list's running
state and two raised faders do; CUE-70..73 choose (owner decisions P1-46).
- **CUE-70** **Unfold a list** (`unfold.set {id}`): on a cue list or chase the faders show its cues (CUE-71) until it is
  left (CUE-73). A memory, a master or an unknown id is refused ("Unfold needs a cue list or chase: 1.3 holds one cue").
  Unfold is live state of the engine, one list at a time for every client and surface; it is not saved (CUE-24) and not
  undoable. Unfolding another list leaves the first (CUE-73). Entering changes nothing on stage: the list keeps running,
  or stays off, as it was; every playback keeps its level and whether it is active, as on a page change (PBK-02), Locked
  ones included (owner decisions 1 and 3).
- **CUE-71** **Cue pages.** While unfolded, slot *s* of cue page *p* shows the cue at position (*p* − 1) · `faders_per_page`
  + *s* in number order, and the slot right after the last cue is the **append slot** (CUE-74); slots after it are empty.
  Every slot shows cues, a slot covered by a `Locked` or `TransparentLock` playback included (owner decision 3). There are
  ⌈(cues + 1) / `faders_per_page`⌉ cue pages; Unfold opens on cue page 1, and `page.set`, page prev and next move through
  cue pages while unfolded (Titan: softkeys F and G for a list, Previous and Next Page for a chase). The slots follow the
  number order at every change: a cue inserted, deleted or renumbered moves the cues after it to their new slots. Service
  Q1..Q7, 8 faders: cue page 1 holds Q1..Q7 and the append slot on 8; Append Q8 → two cue pages.
- **CUE-72** **An unfolded fader** (`fader.set {playback, cue, level}`) plays that cue beside the list, never through it: as
  a memory in fader mode 0 (PBK-15) of the cue's state (CUE-50: hard and tracked values on a tracking list, the cue's own
  values on a list with tracking off and on a chase; effects and palette references as in a memory), with the cue's
  `delay`, `fade_in` and `overlap` and its group times as a memory's (CUE-14), and the list's priority, release mask and
  release time (owner decision 2). Pulled to 0 it is killed and released as PBK-19, 20. Each unfolded cue is its own
  source: two raised faders merge as ENG-01..04 (HTP highest, LTP latest). It starts no transition of the list, follows
  no link and moves no current or next cue; what the list itself outputs stays underneath. Either button of an unfolded strip flashes
  the cue (effective level 1 while held, PBK-26), whatever `handle_buttons` says; Swop, Latch, Go and the other button
  functions do nothing on an unfolded strip (owner decision 4). An unfolded fader left up when its cue page goes away keeps playing, as a
  playback on another page (PBK-02). Service, tracking on: Q3 Worship holds the washes' colour; its fader at full shows
  the washes and the pars at their Q2 level, Q3's state.
- **CUE-73** **Leaving** (`unfold.set {id: null}`, another list unfolded, the list deleted, or a show opened or cleared):
  every unfolded fader above 0 is pulled to 0 and released by CUE-72, and the playback page that showed before comes back
  with its playbacks as they are (owner decision 5). A cue that is deleted while its fader is up is released the same way.
- **CUE-74** **Editing through an unfolded slot** uses the cue commands with that slot's cue: Record with `Replace`, `Merge`
  or `Update` (CUE-04, 06 with `cue`), Delete (CUE-07, 63), Copy and Move (CUE-08, 69), times and legend (CUE-09). Record on
  the append slot is Append (CUE-03). One addition, Titan's Insert Step: `playback.record {id, mode: "Insert", before: n}`
  records a new cue right before cue *n*, numbered halfway between the cue before *n* and *n* (Q2, Q3 → Q2.5), or *n* / 2
  when *n* is the first cue (Q1 → Q0.5), cut to three decimals; refused as CUE-05 when no number fits. Unlike CUE-05 it
  leaves the next cue as it is. Tests `cue_70_…` to `cue_74_…`; the frame parts (CUE-72, 73) as scenarios
  `tests/scenarios/CUE-72-*.json`, `CUE-73-*.json`.

## Scenario test format
Scenario playback entries gain the CUE-38 fields (`kind`, `list`, `chase`, `master`, and per cue
`number`, `legend`, `link`, `track`, `group_times`; `number` may be left out and then counts 1, 2, 3 … in
file order). New actions: `go`, `back`, `stop` `{playback}` (no `playback` = the connected list),
`goto`/`next {playback, cue}`, `connect {playback}`, `tap {playback, at}` (`at` = the receive
time, CUE-33), `bpm {playback, bpm}`, `button {playback, button, on}` (CUE-55); scenarios may
set `settings` (`handle_buttons`, `update_mode`). Example, CUE-20 follow with fire first cue:

```json
"playbacks": [ { "id": 1, "page": 1, "slot": 1,
  "cues": [ { "number": 1, "fade_in": 2.0, "values": { "1": { "Dimmer": 1.0 } } },
            { "number": 2, "fade_in": 4.0, "fade_out": 4.0,
              "link": { "type": "After", "offset": 1.0 },
              "values": { "2": { "Dimmer": 1.0 } } } ] } ]
{ "t": 0.0, "fader": { "playback": 1, "level": 1.0 } }
"expect": [ { "t": 1.0, "universe": 1, "channels": { "1": 128, "2": 0 } },
            { "t": 5.0, "universe": 1, "channels": { "1": 128, "2": 128 } } ]
```

(Q1 fires with the fader and is complete at 2 s; Q2 follows at 3 s; at 5 s it is halfway.)
Recording, editing, numbering, kinds, masters, the connected list and the show file are unit
tests on `cmdmx-core` (`tests/cuelists.rs`, `tests/showfile.rs`); everything that reaches the frame
(CUE-10..22, 28..36) is a scenario file `tests/scenarios/CUE-nn-*.json`.

## Build tasks (`BACKLOG.md`, sized after approval)
1. **VS3-02** core storage: kinds, cue numbers and fields, Append / Insert / record to a cue,
   cue edits, masters on handles, list/chase/master options, schema 4 with migration and lenient
   load (CUE-01..09, 23, 35..39 storage, the CUE-51 field). Tests: `cmdmx-core/tests/cuelists.rs`, `tests/showfile.rs`.
2. **VS3-03** cue-list behaviour on the frame: transitions, group times, Go / Back / Stop / Go to
   / Set next, links, the fader options, fire first cue, kill and reset, Flash, the connected list,
   tracking with Block / Cue Only / Solo and the Update modes, handle buttons
   (CUE-10..27, 49..53, 55). Tests: scenarios `CUE-*.json`, `cmdmx-core/tests/cuelist_run.rs`.
3. **VS3-04** chases, Tap and the speed masters (CUE-28..37). Tests: scenarios, unit tests for tap
   and the random order.
4. **VS3-05** IPC and the app: Go block, Cue list window, strips, Record softkeys, Options tabs,
   Space, the Cue view, `tests/manual/app-cuelists.md` (CUE-40..48, 54); the owner's run is VS3-01's demo.

### Move In Dark (P2-05; approved by owner 2026-12-07; decisions in `effects.md`)
Titan reference: *Cue List Playback*, Move In Dark (MID); grandMA3 *Move In Black* and Eos *AutoMark* do the same.
A mover that is dark in this cue and lit in a later one takes that later cue's position, colour and beam while it is
dark, so it never visibly swings into place when it comes on. It needs no new cue state: the move is the later cue's
values started early, so when that cue runs those attributes are already there and do not fade (CUE-13, second rule).
- **CUE-75** **The setting.** A cue list has the option `move_in_dark`: `Off` (default, Titan; every list as it was),
  `Early` (move as soon as the fixture is dark) or `Late` (move in the cue right before the one that lights it), and
  `mid_delay` (0–60 s, default 1 s) and `mid_fade` (0–60 s, default 2 s). A cue has `mid`: `List` (default) or `Never`
  (Titan's *MID Inhibit*: nothing starts moving in the dark while this cue is the current one, for a quiet moment).
  Chases and masters have neither. Switching the option applies from the next cue that completes.
- **CUE-76** *(a lamp dipped to 0 is not dark: `effects.md` FX-109)* **When a fixture moves.** Each time a cue *n* of a list with `move_in_dark` on has completed its
  transition (every fade, delay and overlap of it done), and again when a fixture of the list goes dark later while *n*
  is still current, each fixture of the list that has an intensity attribute (group I) is looked at:
  - it is **dark**: every I attribute the list holds for it is 0 in *n*'s state, and its output on those attributes is
    0 (no other playback or the programmer lights it), so the move cannot be seen;
  - its **target cue** *m* is the first cue after *n* in number order (past the last to the first when the list
    loops, CUE-21, never back to *n*) whose state holds an I attribute of it above 0;
  - `Early` moves it now, `Late` only when *m* is the cue right after *n*; a cue *n* with `mid: Never` moves nothing,
    so with `Early` the move waits for the next cue that allows it, as long as the fixture is still dark.
  It **moves** every non-I attribute that *m*'s state holds at another value than the list has for it: after
  `mid_delay` it fades from its current value to *m*'s value over `mid_fade` (LTP, as CUE-13, palette references
  live). These are the list's values from then on (they are what *m* will hold), so Back, a kill or a release treat
  them as the list's own. A fixture without an I attribute, or with none the list holds, never moves in the dark.
  Effects in *m* are not started early; only their base values move (FX-21).
  *Amended (review of #382, owner 2026-12-07):* **the move holds until *m*.** While the fixture stays dark, a cue
  after *n* and before *m* in list order (wrapping past the last to the first as *m* does) that starts (by Go, a link,
  Go to cue or Back) leaves the attributes Move In Dark moved at their moved value: its state's value for them, tracked or
  hard, gives way (CUE-13 does not fade them), so the fixture never fades back in the dark; a move still fading goes
  on to *m*'s value. The hold ends when *m* starts, when a cue outside that range starts (Back to before *n*, Go to a
  cue past *m*: CUE-13 as always), and on a kill or release.
- **CUE-77** **When it is lit again before *m*.** A fixture lit by anything while its move runs keeps moving (nothing
  is undone); one lit before its move starts does not move, and is looked at again when it is dark. Apart from
  CUE-76's hold (a cue between *n* and *m* while the fixture is dark), Go to a cue, Back and a Go during the move work
  as CUE-13 always does: from the current value to the new cue's state, so a move that was not finished fades on to
  where the new cue wants it. Stop pauses a move with the list (CUE-12).
- **CUE-78** **Tracking off and the cue view.** With tracking off a cue's state is its own values (CUE-50); MID works
  the same on it. The live `cue` of the playback (CUE-40) gains `mid_moving` (the number of fixtures moving in the
  dark now); the playback's strip and the cue list window show a small **MID** mark while it is above 0 (*amended,
  review of #382, owner 2026-12-07*: a mark per cue would need the dark and target-cue rules in the app). Tests
  `cue_75_…` to `cue_78_…` and scenarios `CUE-76-*.json`: the church list (Q2 spots dark, Q3 spots lit at another
  position) with `Early` moves them after Q2 completes plus 1 s, over 2 s, and Q3 then fades only their intensity;
  with `Late` and Q2, Q2.5, Q3 they move only in Q2.5; `mid: Never` on Q2 moves them in Q2.5; a spot lit by the
  programmer is not moved; an RGB par without a dimmer is not moved; with `Early` and Q2, Q2.5 (spots still dark,
  their Pan tracked from Q2 in one scenario and hard at another value in a second), Q3, Go Q2.5 after the move and Go
  Q2.5 during it both leave them going where Move In Dark sends them and Q3 fades only their intensity; a looping list
  Q1 (lit), Q2, Q3 (dark) holds the move through Q3 and Q1 fades only their intensity.
- **CUE-79** **IPC, show and app.** `playback.options {list: {move_in_dark, mid_delay, mid_fade}}` and
  `cue.times {mid}` set them; the snapshot's `list` and `cues` carry them (CUE-40). They are saved in the show (schema
  19, SHW-35). The Playback Options *Cue list* tab gains **Move in dark** (Off / Early / Late) with its delay and fade;
  the Times tab of a cue gains **No move in dark** (`mid: Never`). The manual's cue list page gains a *Move in dark*
  section. A step in `tests/manual/move-in-dark.md` checks it on Art-Net (Claude listens to the frames).

### Chases that run once, and effects on steps (IDEA-33 part 3, P2-06; approved by owner 2026-12-07)
Effects' cycle counts are `effects.md` FX-58..61; these two are their chase side. Titan's chase options have *Loop* and
*Stop on Final Cue*; a one-shot chase that goes when its round is done is CMDMX's own.
- **CUE-80** **A chase that runs once.** `loop` gains `Release`: the chase runs one round as `StopOnFinal` does
  (CUE-30) and is then released as a Release would release it (CUE-17, 32), so a chase fired by Go runs once and goes.
  On a `StopOnFinal` chase that has ended its round, Go starts a new round from its first step (the last for
  `Backward`), as a fire does (CUE-28). Playback Options' chase tab shows *Loop:
  loop / stop on final step / release after one round*. Tests `cue_80_…`: a four-step `Release` chase fired by Go is
  off after its fourth step; a `StopOnFinal` chase at its end starts again on Go.
- **CUE-81** **Effects on chase steps** (writes down what the engine does since FX-24, and tests it). A chase step
  holds effect entries as any cue does (FX-21). They start when their step starts and stop when the next step starts;
  when the next step holds the same shape on the same member and attribute, the clock continues and size, top and BPM
  fade over the step's crossfade (`crossfade` · *T*, CUE-29) as FX-26 fades them over a cue's fade; otherwise the
  effect crossfades out over that time while the next one crossfades in. A step's entry with `cycles` counts from its
  step's start (FX-59). Tests `cue_81_…`: a two-step chase with a `Circle` on step 1 and an `Eight` on step 2 at
  crossfade 50 %, and a chase whose steps hold one `Circle` at sizes 0.1 and 0.3.

## Out of scope (phase 1 unless noted)
Editing in a tracking view (turning hard values into tracked ones and back), Update on several
cues at once, shape tracking (with shapes, phase 2); the manual crossfader fader mode (with fader
mode 3, phase 2); a typed time on Go ("3 Go"); Snap / Snap Back and Cut Next Cue To Live; Move In
Dark beyond CUE-75..79 (Titan's per-cue Cue Number and Cue Offset, MA3's preference, Eos's referenced marks, MID on
chases); Cue Release; disabling a cue; Cue Links Disabled; link offsets in %;
per-attribute or per-fixture times; per-step times, fixture overlap and speed multipliers (×/÷)
on chases; LocalClock and Edge Sync; Ableton or MIDI-clock sync (IDEA-16, phase 2); the Rate
Grand Master; cycle counts on a chase (`effects.md` FX-58 counts an effect's cycles); key profiles per user and
beyond the two handle buttons (CUE-25); a Cue / Connect key on the keypad; Quick Build and Record Stage; autoloads, macros and timecode / MIDI triggers in cues
(timecode is `timeline.md`, phase 2); Blind editing; the set list. With Unfold (P1-46): opening on the cue page of the live cue, two lists unfolded at once,
Unfold on the phone remote, and Titan's chase Insert Step by a typed number (Record to a cue number, CUE-04, does that).

## Owner decisions (P1-46, Unfold, 2026-12-03: every recommendation accepted)
1. **Entering changes nothing (CUE-70):** the list keeps running or stays off, and the faders' own playbacks keep their levels,
   as on a page change? Recommended: yes; Unfold is a way of looking at a list, so opening it in a service must not touch the
   stage. Not chosen: killing the list on Unfold, or pulling the page's playbacks down.
2. **What a raised fader plays (CUE-72):** the cue's state, tracked values included, as a memory with the cue's times, beside
   the list? Recommended: yes; the fader shows the cue as the show shows it, so Record Step edits what you see. Not chosen: the
   cue's own values only (an unfolded Q3 would show the washes' colour with nothing lit around it), or Go to cue on the list
   itself (one fader would move the live list, and two faders could not both be up).
3. **Locked handles (CUE-71):** every slot shows cues while unfolded, Locked ones included; they keep running and come back when
   Unfold is left? Recommended: yes; cues land on faders 1, 2, 3 … without gaps, and DBO, Release all and the Active playbacks
   list still reach a locked playback. Not chosen: locked slots stay (the church's front spots on 1.8 would split every cue
   page, and the cue on a fader would depend on the page's locks).
4. **The strip's buttons (CUE-72):** both flash that cue? Recommended: yes, so a cue can be checked without moving a fader, which
   on the BCF2000 is a motor fader. Not chosen: a dead button, or the list's own `handle_buttons` (a Go there would run the list
   from an editing view).
5. **Leaving with faders up (CUE-73):** pulled down and released with the list's release time? Recommended: yes; after leaving no
   fader would be left to pull them down. Not chosen: refusing to leave while a fader is up (a stand-in under pressure would not
   know why), or leaving them running.
6. **Insert (CUE-74):** Record and *Insert* on an unfolded strip puts a new cue before that one, numbered halfway (Titan's Insert
   Step), and Record on the strip after the last cue appends? Recommended: yes. Not chosen: CUE-05's Insert after the current cue
   only, which on an unfolded list does not say where the cue goes.
7. **Where Unfold lives (CUE-70, CTL-76):** in the engine, so the BCF2000 and TouchOSC faders follow the app? Recommended: yes;
   with Unfold as app view state (as the cells of UI-29) a surface fader would keep moving a playback while the screen shows a
   cue under it. Not chosen: app view state.

## Owner decisions (P1-42, batch I, 2026-11-14: every recommendation accepted)
1. **What is in batch I:** I2 (PRG-102, 103), I4 (CUE-65), I5 (CUE-67), I7 (CUE-66), I8 (FX-46), I9 as Titan has it now
   (FX-47, 48), K4 (CUE-68), K5 with L4 (PBK-54) and M4 (CUE-69), with schema 15 for the new options (SHW-26)? Recommended: yes.
   I1, I3, I6 and K6 went into batch B (P1-29). Not chosen: also the *Absent and untracked* list (Record By Fixture, Temporary
   Speed, Tempo Units and the rest): none of it was seen in a run, and none is daily.
2. **Keypad level (PRG-102, 103):** `@ @` gives full, and a setting *Channel levels* with Titan's single-digit mode, two digits
   by default? Recommended: yes; `@ v` as v % is already Titan's default, so only `@ @` changes what anyone types today. Not
   chosen: `@ @` only, leaving single-digit out (the church does not need it, but a Titan operator will look for it).
3. **A connected chase's speed and crossfade (CUE-65):** a crossfade field in the Go block beside BPM, and `speed` and `xfade` in
   the control vocabulary, so an encoder of the BCF2000 or the desk does what Titan's wheels do? Recommended: yes. Not chosen:
   the attribute wheels turning into chase wheels when a chase connects (Titan), which changes what a wheel does under the
   operator's hand while programming.
4. **Chase direction (CUE-66):** Go sets Forward and Back sets Backward on a running Forward or Backward chase, saved; Bounce and
   Random only from the Go block's direction button or Options? Recommended: yes. Not chosen: Go and Back always setting the
   direction (the manual does not say what Titan does to a bouncing chase), or never (as now).
5. **The Cue list window follows (CUE-67):** on by default, with a *Follow* toggle; a hand scroll lasts until the next cue
   change? Recommended: yes. Not chosen: always following with no toggle, or a hand scroll stopping the follow until it is turned
   on again.
6. **A second Go too soon (CUE-68):** a guard of 0.5 s by default, 0 for Titan's behaviour? Recommended: yes; K4 lost a cue to
   two Space presses 0.4 s apart, and a deliberate skip takes more than half a second. Not chosen: no guard (Titan), or a guard
   only while the last Go's fade runs (a 0 s cue would never be guarded).
7. **Legends at recording (PBK-54):** an automatic legend for a new playback and a new cue, made from the group and the palettes
   it holds, as a setting that is on by default, and a *Legend* softkey right after a store? Recommended: yes; a stand-in reads
   "Front · Blauw" where now there is "1.3". Not chosen: the softkey only (Titan documents no automatic cue legend; its *Auto
   Legend* is for palettes, where our automatic icons already are), or plain "Q1", "Q2" (says no more than the number).
8. **Shapes and the fader, and Swop (FX-46, FX-47):** Titan's *Shape Size* per playback (Fixed, Fader, HTP Fader; default Fader,
   as now) and *Swop Shapes* (All, Intensity; default All)? Recommended: yes. With All, a Swop also stops another playback's
   position or colour effect, which no show does today; Intensity only makes PBK-27 true for dimmer effects. Not chosen: default
   Intensity (smaller change, not Titan), or *Speed on fader* (stays out, with Size masters, `effects.md`).
9. **Mask Shapes (FX-48):** in this batch? Recommended: yes; it is the only way to stop another playback's circle from a cue,
   since effects do not add up and a relative effect runs around any position (ENG-15). Not chosen: an IDEA for later, as Titan
   dropped the name Block Shapes and nobody asked for it yet.
10. **A block of cues (CUE-69):** the block takes the numbers from `n` up, `End` after the last cue, and another list as target,
    with a cue in the way refusing the whole move? Recommended: yes; a song of four cues moves in one action, and nothing is
    renumbered without asking. Not chosen: inserting after `n` and renumbering the cues behind it (changes numbers the operator
    may have written on the service sheet), or the same list only.

## Owner decisions (P1-29, 2026-11-04: every recommendation accepted)
1. **Third review:** K6, K11, I6 and IDEA-36 go in this batch. Not chosen: leaving them in I, B or their own place.
2. **B7, Blind and Edit:** apart, in its own spec (P1-31). Not chosen: in this batch.
3. **CUE-58, cues that exist:** a fade out that differs from the fade in stays the number it was, so a show keeps its output on load. Not chosen: a 0 becomes As In.
4. **CUE-61, Off and On:** in this batch, as Titan. Not chosen: later.
5. **PBK-49, Update's softkeys:** playbacks ticked, palettes unticked. Not chosen: both ticked, or both unticked.

## Owner decisions (2026-10-21, answers to the first gate-1 questions)
1. **Go per fader and one Go block (A):** a cue list sits on any handle with its own Go
   (CUE-25); the Go block, Space and the Cue list window follow the connected list (CUE-26: a tap
   on its legend, auto connect when it fires, else the first list in the show). Not chosen: a Go
   block pinned to one list (B), no Go block (C).
2. **Handle buttons follow what is on the handle** (CUE-25, 55). Owner asked what is usual:
   Titan's key profiles assign the buttons per kind (cues, chases, cue lists, masters), with
   Flash/Swop as the factory default for all; operators commonly put Go on a cue list's button,
   and Go or Tap on a chase's. The CUE-25 table is that practice and the default (a list or chase
   on a handle gets it at once); `handle_buttons` switches to Titan's Swop/Flash or a custom pair
   per kind (owner follow-up, same day), and makes it
   configurable per kind for the whole show.
3. **Cue-list fader at 0:** `KillWithOff` by default, configurable per list and as the setting
   for new lists (CUE-15).
4. **Tracking comes into phase 1** (CUE-50..54): Track / Block / Cue Only / Solo per cue, Update
   modes, a Cue view with tracked values in magenta. Reverses part of DECISIONS 2026-10-17
   ("cue-list tracking moves to phase 2"); the cue data model was made for this (touched
   attributes only), so no stored format changes beyond schema 4.
5. **Speed masters:** BPM masters by Tap or typing by default, with Titan's BPM-on-fader and
   multiplier-on-fader as options (CUE-35); Rate masters 0–200 %, 50 % = normal speed (CUE-36).
   Ableton sync with subdivisions and multiples is a new idea, IDEA-16.
6. **Approval (same day):** tracking (CUE-50..54, `update_mode` default `Forwards`), the
   handle buttons (CUE-25 with `BestPractice` / `Titan` / `Custom`, CUE-55) and the BPM-master
   fader modes (CUE-35) approved; IDEA-16 (Ableton sync) is phase 2.

7. **Chase details (VS3-04 gate 1, same day):** Go on a chase at fader 0 runs it with its HTP
   out, killed when the level falls to 0 (CUE-31, the common practice on Titan and grandMA);
   Back and Go to cue on a paused chase step and keep it paused (CUE-32, Titan's Prev/Next Step);
   Tap and typing on a chase following a BPM master go to the master, and a tap on a master
   beat-syncs every chase that follows it (CUE-33, 34); Back goes one step against the
   direction and wraps with `Loop`, `StopOnFinal` runs one round per direction (CUE-30, 32).

Smaller proposals, accepted with the approval: cue numbers with up to three decimals; Back uses
the previous cue's fades without delay; a tap on a Cue list row sets the next cue instead of
jumping; `auto_connect` on by default; chase defaults 120 BPM, crossfade 0 %, Forward, Loop;
Shift+Space = Back; Cue Only on an attribute the state did not hold puts HTP 0 in the next cue.
