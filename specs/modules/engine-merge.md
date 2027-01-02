# Module spec: engine-merge (ENG)

Owner: `cmdmx-core`. Status: **draft for owner approval**. Behavioural reference: Avolites Titan v19 manual, *Playback Options* and *Cue Playback*.

## Purpose
Turn the set of active sources (programmer, playbacks, masters) into one DMX frame per universe per tick, deterministically, using Titan's HTP/LTP and priority rules.

## Definitions
- **Attribute kind:** `Htp` (intensity/dimmer) or `Ltp` (everything else, including shutter/strobe).
- **Source:** something that proposes attribute values: the programmer, a playback, a master. Each source has a `priority` ∈ {Low, Normal, High, Programmer, VeryHigh} (ordered) and, for playbacks, a `level` 0.0–1.0 from its fader.
- **Tick:** `engine.tick(now: Timestamp)`; `now` is supplied by the caller, never read from the system clock inside core.
- **Frame:** 512 bytes per universe, DMX start code 0.
- **Base value:** the value of an attribute that ENG-01..10 resolve from the active sources
  (priority, HTP/LTP, fades, release, the held `Ltp` value, 0 for an `Htp` attribute nobody
  proposes). Until effects exist, the base value is the merged value.
- **Effect source:** a source (programmer, playback, cue, palette reference) that holds an
  **effect reference** for a fixture and attribute next to, or instead of, a value (ADR-007). An
  effect is **relative** (it adds an offset to the base value) or **absolute** (it replaces the
  base value). What an effect is and how it moves is specified in `effects.md` (phase 2); built-in
  fixture macros on an FX-group channel are ordinary values, not effects.

## Acceptance criteria

### Merge rules
- **ENG-01** For an `Htp` attribute, the output is the highest proposed value among active sources at the highest priority that proposes it. Two Normal-priority playbacks at 60 % and 40 % on the same dimmer → 60 %.
- **ENG-02** For an `Ltp` attribute, the output is the value of the most recently activated source at the highest priority that proposes it. Playback A (pan 10 %) fired at t=1, playback B (pan 90 %) fired at t=2 → 90 %; releasing B returns pan to A's 10 % (A is still active).
- **ENG-03** A source of lower priority never changes an attribute currently owned by a higher-priority source. High-priority spotlight playback owning dimmer 5; firing a Normal playback with dimmer 5 at full → no change on dimmer 5.
- **ENG-04** Programmer values override all playbacks except `VeryHigh`.
- **ENG-05** A `Htp` attribute scales with the playback fader level in fader mode 0 (level 0.5 on a cue with dimmer 100 % → 50 %), while `Ltp` attributes snap to the cue value once the fader passes the trigger point (default 2 %) and do not scale.
- **ENG-06** Grand Master scales all `Htp` output after merge: GM 50 % with merged dimmer 80 % → 40 %. A lamp without a dimmer: ENG-34. A fixture kept out of the Grand Master and DBO: PAT-55.
- **ENG-34** **The masters reach a lamp that has no dimmer** (amends ENG-14; owner, 2027-01-01: the masters and blackout darken a lamp's dimmer, and where it has none, its light itself).
  A mode without a virtual dimmer and without an HTP attribute of group I, in itself and in its cells, has no dimmer (a haze level and its fan are none, LIB-52..54): a lamp with only
  white, UV or amber LEDs in a show from before LIB-08 gave it one. It then behaves as if it had a virtual dimmer (LIB-04) that stands at full: every emitter and the
  Colour, of the lamp and of its cells, goes out times what the masters make of a level of 1, the group masters that hold it in the order of GRM-06, then the Grand Master, then DBO (PBK-30).
  So with the masters at full every byte is what it would be without this, GM 50 % makes White 80 % → 40 %, and DBO is dark, whoever sets the light: the
  programmer, a playback, an effect, Locate, Highlight or a value that was left on. As on the colour of a lamp with a virtual dimmer at full, a Limit master at 50 % halves the light, and no
  master, `Scale` at 200 % or `Htp`, brings it above what its looks give.
  - The factor comes last, where a virtual dimmer's does: after the emitter's own behaviour (PAT-45) and after the mix (ENG-21). So an inverted White, or one with a Low, is dark in a blackout.
  - Colour and emitters stay LTP in every other way: the newest look wins, a fader in mode 0 or 1 does not dim them (ENG-05), `@` and Rem Dim find no intensity on the lamp, the merged value itself is held, and the
    light is back at once when the masters are. A strobe, a shutter or another channel of the lamp is not its light and stays.
  - A freeze (PAT-48) has no case of its own. An emitter or the Colour that is frozen keeps its value, and the masters still darken the lamp, as they do on one with a virtual dimmer. A freeze that holds
    all the light of the lamp holds the dimmer it behaves as if it had as well, at the level the masters gave it: it stays as it is through a blackout. That level stands under `Dimmer` in the
    fixture's behaviour (SHW-32), none is full, and it goes when one of the lamp's LEDs or its Colour is let go (owner, 2027-01-02: his rule holds without an exception).
  - `explain` (ENG-25) gives an emitter and the Colour of such a lamp the masters as its modifiers, and the value with the factor in it.
  - A lamp whose numbered dimmers stand beside LEDs of its own (LIB-08: UV with *Dimmer 1* and *Dimmer 2*) has a dimmer, and its LEDs are left, as before.

  Nothing allocates in the tick (ENG-13). Tests `eng_34_…` (random shows that hold such lamps, lamps with a dimmer and group masters: at full the bytes of before this criterion, dark at GM 0
  and DBO, with PAT-55 as if the Grand Master were at full and DBO off; behaviour and the mix; the same lamp with and without a virtual dimmer, side by side through random freezes, masters, behaviour and values; a show file written by 0.14.0; `explain`), a scenario.

### One light per lamp: priorities taking over and letting go (FIX-270, 283..286)
Status: choices by the owner 2026-12-29, text checked by the spec reader (its ten findings are worked in). The choices: a look of higher
priority fades in from the light on stage, 0 % included; let go, the light glides to the look below; its fader glides between the two; a
timed Clear lets the hand go in the same way. ENG-10, 30, 31, 32 and 33 were rewritten for letting go from one rule (choices by the owner
2026-12-31, `records/decisions/2026-12-31-letting-go-from-one-rule.md`, ADR-017), text checked by the spec reader.
Research: `docs/research/priority-takeover.md`, `docs/research/letting-go-simple.md`. Trial model: `tests/models/one_light.py`. These rules hold for `Htp` attributes; `Ltp`
ones already work so (PBK-15, 20, 21).

- **ENG-28** **One rule.** (Amends ENG-01, ENG-03.) Beside its level a source has a **cover** from 0 to 1: how far it lies over what is
  below it in priority. From the lowest priority to the highest: *light* = the highest level of this priority + (1 − its widest cover) ×
  the *light* below. Below the lowest there is 0. The light of the highest priority is the base value. With one priority in play every
  frame is what it was (ENG-01), and under a source at cover 1 nothing of a lower priority shows (ENG-03).
- **ENG-29** **The cover is what the level is scaled by**, so it needs no times of its own and a stored 0 % covers too.
  - A memory: *m* (PBK-15..17), its fade-in and its fader together; in fader mode 1 it goes down with *m* over `fade_out`, in mode 2 it is
    the fader. A Flash or Swop puts it at 1 (PBK-26, 27); a source a Swop silences has neither level nor cover.
  - A cue list or chase: the fader (CUE-15, 31) × a cover per attribute that rises to 1 with the fade that brings the value in (CUE-13). A
    next cue that gives the attribute another value takes the cover from where it is to 1 over its own fade, a cut at once; with the same
    value the fade runs on (CUE-13). A cue or step without the attribute fades the level to 0 and the cover on to 1, as the list keeps the
    lamp today: a par that is not in the step is dark. A stored 0 % that comes in counts for the cover only: the cue's overlap and its
    duration stay what they are without it.
  - An intensity shape: that of its playback, also when the playback stores no level (FIX-285); where *Shape size* is `Fixed` (FX-46)
    without the fader: 1, in a list or chase only the fades of its cue. In a
    list that stores no level for it: the fader × the shape's own fade in and out (FX-25), so the look below returns as the shape goes. In
    a list the cover is mixed as the level is: where a level and a shape meet, or two shapes, from the cover of the one to that of the other.
    Every look at 50 % over a look at 50 % → 50 % throughout, whatever fades, faders and segments do.
  - The programmer: 1, at once (ENG-04).
  - High memory at 20 %, `fade_in` 4 s, over a Normal look at full → 60 % at 2 s, 20 % at 4 s, never lower on the way; its fader then
    pulled to half → 60 %, to 0 → 100 %. High list, Q1 at 50 % over 10 s, after 1 s Go to Q2 at 0 % in 0 s → 0 at once.
  - **Changing over:** a playback that fires starts its cover from the widest its priority has on that attribute at that moment (what
    a Swop silences counted as without it), not from 0. So a lower look stays hidden while two looks of one priority relieve each other, as today: two High looks at 0 %, one released over
    1 s and the other fired with `fade_in` 4 s, over a Normal look at full → dark throughout.
- **ENG-30** **Letting go is the fader going down by itself.** (Amends PBK-47, PBK-25, FX-24, FX-108.) A look that is let go stays in the merge of
  ENG-28, at its own priority, as it was at that moment. Its level and its cover, from what the merge gave them, both go evenly to 0 over its
  release time; then it is gone. Its faders and fades stand still at that moment, its effects, of whatever attribute, run on and shrink with
  it, whatever *Shape size* says (FX-46). Nothing else is kept: no light on stage, no note of what lay above or below it. A playback group does so in the time of PBK-25, a timed
  Clear with what the hand held (ENG-10).
  - Release time 0 is at once. A second Release or Clear does not hurry what is on its way out, as before; a new value, a look that covers, the
    Grand Master or blackout does change it. What has neither level, cover nor effect at that moment (a fader at 0) leaves nothing behind.
  - Several let go at one moment each do so by themselves, in whatever order (PBK-52). A look fired meanwhile, also the same playback again,
    is a look beside it. An edit of the playback does not change what is on its way out; deleting the playback takes it away.
  - A Swop silences it as any look, and the fall runs on unseen; a playback let go in its own Swop falls from what it shows.
  - 20 % at High let go over 10 s, over a Normal look at 40 % → 20, 24, 30, 36, 40 % at 0, 2, 5, 8, 10 s. That Normal look let go over 2 s at
    5 s → 30, 20, 6, 4, 0 % at 5, 6, 7, 8, 10 s.
  - High and Normal look both at full, High let go over 2 s → full throughout; both let go → 94, 75, 44, 0 % at each half second.
    High let go at 0 s and a Normal look at 50 % at 1 s, both over 2 s → 75 % at 1 s, 25 % at 2 s, 0 at 3 s.
  - Light that was hidden shows as what lies over it goes: a High look at 0 % and a Normal look at full, let go together over 2 s → 0, 19, 25,
    19, 0 % at each half second; the High one at 0 s → 100 % and down to 0 in the time of the Normal one.
  - 70 % left of a Normal look on its way out when a High look at 20 % comes in over 2 s → from 70 to 20 % over those 2 s, no dip.
- **ENG-31** **No jump.** With no cut asked for (a time of 0, Flash, Swop, a chase step, the programmer; a look that comes in, and an effect
  that switches, on what ENG-32 names), the base value never changes by more in a tick than its running fades and faders together can move it. The core has a test that plays random shows with 2 to 5 sources
  (memories, lists, chases, shapes, dips, the programmer; all priorities; fires, Go, releases, timed Clears, faders, Flash, Swop; 40 Hz) and checks:
  no step over 24 of 255 with fades of 1 s or longer; a source at cover 1 with nothing above it gives its
  level; never above full; dark at the end; one priority alone, without effects and on a lamp without the cells of ENG-32, gives the frames of
  the engine before ENG-28. A second test does so on fixtures with cells, with dips, the hand and Blind. It also runs
  with a fault built in (the cover at 1 at once; a fall from the full level; what was let go forgotten at once) and must fail then.
- **ENG-32** **Around it.** (Amends FX-106, FX-109.) A dip acts on the *light* of the priorities it reaches and is let go as FX-108 says:
  its *m* falls and the wave runs on. A cell with a channel of its own is an attribute like any. Explain (ENG-25) names the highest priority
  with a cover as the source, the rest as others.
  - **The virtual cell Dimmer** (PRG-47) rests at full: there the *light* below the lowest priority is 1, not 0. A look on it that is let go goes to
    what lies below it like any other, so with nobody else on the cell to full, while the bar goes by itself. A bar at full with cell 1 at 20 %, let go over
    10 s → cell 1 gives 20, 29, 31, 17, 0 % at 0, 2, 4, 8, 10 s, a cell without a level of its own 100, 80, 60, 20, 0 %.
  - There, and on an attribute whose default is not 0, a look that comes in or whose fader moves covers all at once, whatever its fade or fader
    says (FIX-289). Such a look has cover 1, so when it is let go it glides from there.
  - **Not in this design:** an effect on a whole fixture that skips a cell with a value of its own, and a relative effect that needs a level, switch
    on or off in one tick as the last level on that lamp ends (FIX-304).
- **ENG-33** **The timeline.** A driven playback, and a preset track at the timeline's priority (TML-07), come in and let go by the same rules.
  All of it follows from the source's own last event, of one fired again also its last letting go, and, for *Changing over*, from the covers at the moments of
  the events, so a jump (TML-09) works it out from the driven tracks in the order of their events, for what TML-09 covers (memories and
  tracking lists). Looks run by hand do not count in it (FIX-284).

### Release
- **ENG-07** An `Htp` attribute that no active source proposes outputs 0 (programmer cleared, last playback killed): only `Ltp` attributes hold their last value. When a playback is killed, `Htp` attributes it owned fall to the next source's value or to 0; `Ltp` attributes it owned keep their last value unless the playback's release mask includes that attribute's group.
- **ENG-08** With the release mask including Intensity (Titan strobe-cue pattern), killing the playback returns shutter/strobe to the previous owner's value or the locate value.
- **ENG-09** Release fades over the playback's `release_time` when set, otherwise over the global release time.
- **ENG-10** `Clear` with a time t > 0 empties the programmer and the located set at once
  (`contents()` is empty) but fades their output: an `Htp` value is let go as ENG-30 says, at the
  hand's priority, its level and cover from what they were to 0 over t, so the light glides from the
  hand to the look below, up or down, and is there at t. Over a playback at 100 %, 0 % by hand
  cleared in 2 s → 0, 50, 100 % at 0, 1, 2 s; over one at 50 %, 100 % by hand → 100, 75, 50 %. A look
  on its way out below the hand is taken up again where it is by then. `Ltp`
  values follow `clear_ltp` (PRG-43): `Release` fades linearly from the current output to the
  playback value or the profile default over t, `Freeze` behaves as an untimed Clear. A touch
  on a fading attribute ends its fade and starts from the faded value (PRG-20). A touch on a whole
  fixture is one on each of its cells that follow it, so it ends their fades too and the hand has
  the lamp at once: a cell at 20 % by hand, cleared over 5 s, then the whole strip to 100 % at 1 s →
  that cell at 100 % at once. (The virtual cell Dimmer does not follow the fixture, PRG-47.) The fades are
  live state. Amended 2026-10-22 (VS2-05, approved by owner 2026-10-22): the settings are PRG-42.
  Amended 2026-12-29 (choice by the owner): before, the highest of the fading value and the playbacks
  counted, so a lamp held at 0 % jumped to its look. The faded value a touch starts from is the light.

### Effect layer (ADR-007; no effect sources exist in phase 1, tests land with the first effect task)
- **ENG-14** Per fixture, attribute and tick the output is computed in this order: base value →
  effect → clamp → group masters (GRM-06, `Htp` only) → Grand Master and DBO (ENG-06, PBK-30,
  `Htp` only) → frame writer (virtual dimmer, or the masters on the light of a lamp without one, ENG-34; coarse/fine). With no effect source the output is
  exactly today's.
- **ENG-15** At most one effect acts on an attribute per tick: among the active sources that hold
  an effect for it, the one with the highest priority and, at equal priority, the most recently
  activated (LTP, for `Htp` attributes too: effects do not add up). This choice is made independently of which
  source owns the base value: a programmer circle on Pan/Tilt runs around the position the cue
  list gives.
  *Amended by ADR-012 (P2-07, approved by owner 2026-12-08):* an entry on `Add` acts on top of the entries below it, down to the
  first `Replace` entry (`effects.md` FX-62), and a playback's absolute effect on an `Htp` attribute acts on that
  playback's own level, so several of them merge as intensities (FX-63). With no `Add` entry the rule above holds once the top effect is all the way in; until then, and while
  a cue list crossfades (FX-26), what is under it acts too, for the part that it is not in (FX-62, FIX-296).
- **ENG-16** *(a playback's dip scales the merged level, before the stack: `effects.md` FX-105)* A relative effect adds its offset to the base value; an absolute effect replaces it
  (a playback's absolute effect on an `Htp` attribute replaces only that playback's level, FX-25).
  Either way the result is clamped to 0.0–1.0 (each component for a colour) before the group
  masters, so a Limit master stays a hard limit and the Grand Master scales a dimmer effect like
  any other intensity.
- **ENG-17** An effect is evaluated from tick timestamps only (ENG-11): its clock advances by Δt
  per tick as a chase's does (CUE-28), never from the system clock; two engines fed the same
  scenario produce the same effect output. Reworded by ADR-011 (approved by owner 2026-10-29, `effects.md`
  FX-09): "its own start time only" would make a tempo change jump the phase.
- **ENG-18** The held `Ltp` value (ENG-07) is the base value, never base + offset: when the effect
  stops (its source killed, the reference removed), the attribute returns to its base
  value in the next tick; of a source that is released it shrinks to it (ENG-30).
- **ENG-19** The Take Over pass of GRM-10 compares the master level with the mastered output,
  effect included (what is on stage).

### Colour to channels: automatic emitter mixing (IDEA-32, ADR-010; approved by owner 2026-10-28)
The frame writer (ENG-14) maps a fixture's merged target colour onto its channels. Without
auto-mix that stays ADR-005's nominal mapping (RGB as is, CMY inverted). For a mode with
`automix` (LIB-36) it first moves light from R, G, B to the mixable extra emitters. Church
examples: 201 (RGBW) and 211 (RGB+Lime) with auto-mix on, White and Lime at their LIB-37 defaults.

- **ENG-20** RGB equivalent. Per emitter with `cie: [x, y]` (LIB-32, LIB-37), a pure function of
  the profile (a few multiply-adds, allocation-free): XYZ = (x / y, 1, (1 − x − y) / y), converted to
  linear BT.2020 RGB (ADR-005 decision 1) and scaled so its largest component is 1. A component
  below −0.05 means the colour lies outside the reference gamut: that emitter is **not mixable**
  (UV, deep violet). Otherwise each component below 0.05 becomes 0 (an amber or lime is mixed
  as its two main primaries; up to 5 % of one primary at that emitter's level is lost, a known
  ceiling of the nominal model) and the others are rounded to 0.001, so float noise cannot tip a
  channel over a DMX rounding step. White (0.3127, 0.3290) → (1, 1, 1); Lime (0.41, 0.55) →
  (0.81, 1, 0); Amber (0.5752, 0.4242) → (1, 0.36, 0); UV (0.174, 0.005) → not mixable.
- **ENG-21** Extraction. Per tick, per fixture (or cell, LIB-07) of an `automix` mode: the
  remainder starts as the target colour after merge, effect and clamp. For each mixable emitter in
  profile order, with RGB equivalent *e* and output factor *o* (LIB-38): *k* = the smallest
  remainder_c / e_c over the components where e_c > 0; level = min(1, *k* / *o*); remainder −=
  level · *o* · *e*, each component clamped at 0. The R, G, B channels get the remainder. 201 at
  (1, 0.5, 0.5) → White 0.5, R 0.5, G 0, B 0. 211 at (1, 0.8, 0) → Lime 0.8, R 0.35, G 0, B 0.
  201 at (1, 1, 1) with White output 2.0 → White 0.5, RGB 0; with output 0.5 → White 1.0,
  RGB 0.5 each. 201 at blue (0, 0, 1) → White 0, B 1.
- **ENG-22** Direct on top. An emitter's channel gets min(1, auto level + its own merged value):
  the direct value (PRG-34) merges as today and is added afterwards. 201 at (1, 0.5, 0.5) with
  programmer White 0.3 → White channel 0.8. Palette zeroing (PAL-07) zeroes the direct value
  only: applying Blue after that look gives White 0, B 1, not pastel blue. Highlight's open white
  (PRG-39) on 201 → White 1.0, RGB 0.
- **ENG-23** Where it does not act. A mode without `automix` writes byte-identical frames to
  today (an existing show does not change); a non-mixable emitter or one without `cie` is direct
  only; CMY modes and colour wheels never mix (LIB-36). The virtual dimmer (LIB-04, PRG-47)
  scales R, G, B and every emitter after the mix, auto part included: 201 at (1, 0.5, 0.5) on a
  virtual Dimmer of 0.5 → White 0.25, R 0.25.
- **ENG-24** Safety. The mix is a fixed number of multiply-adds per emitter with no allocation
  (ENG-13), no division by a zero component (skipped), and every channel stays within 0.0–1.0 for
  any target colour in 0.0–1.0 and any profile LIB-02 accepts (a property test over a grid of
  colours and the church profiles). Same inputs, same bytes (ENG-11).

### Why a value is what it is (IDEA-35 batch C, P1-33; approved by owner 2026-11-05)
Titan has no single "why is this lit" view (checked 2026-11-05: *Viewing and editing fixture values*, *Playback controls*); its Intensity View names the cue that controls a fixture's intensity and marks tracked and effect values. J8 asks for that per attribute.
- **ENG-25** **Explain** (J8). `Engine::explain(fixture)` returns, per attribute of the fixture (and per cell, LIB-07), the value it gives on the next frame and how it got there, in order:
  - the **base**: the source that won ENG-01..10 (`Programmer`, a playback with its id and, for a list or chase, the cue number; `Held` for an LTP value nobody proposes, `Default` for an HTP 0), with whether the value is tracked from an earlier cue (CUE-50) and the palette it refers to (PAL-07);
  - for an HTP attribute, the other sources that propose a value and lost, with their values;
  - each **modifier** that changed it (on a lamp without a dimmer the masters change its emitters and Colour, ENG-34): an effect (FX), each group master (id, mode, level, GRM-06..10), the Grand Master, DBO, Locate, Highlight, Rem Dim, Off, and auto-mix for an emitter (ENG-21).
  Every group master that holds the fixture is listed, also at full; the Grand Master below full only. Rem Dim and Off put
  programmer values, so they show as the `Programmer` base. The values are those of the time of the last tick (the
  core has no clock of its own).
  It reads the engine's state and changes nothing. It is not called by the tick: the daemon calls it between ticks (IPC-58..60), so it may allocate. A test asserts, for every case below, that the value `explain` gives equals the channel in the next frame: programmer, a memory, a running list with a tracked value, two HTP playbacks, a Scale master at 0 %, a disabled master, an effect, GM at 50 %, DBO. Test `eng_25_…`.

### Where a tracked value comes from (IDEA-45, P1-44; approved by owner 2026-12-01)
- **ENG-26** **The cue that stored it** (IDEA-45; amends ENG-25). The base of a tracked value (ENG-25 `tracked`, CUE-50) also names
  the cue that stored it: the last cue at or before the list's current cue that holds the value hard, which is the cue its
  value comes from. For a value hard in the current cue, and for anything but a list, it is the current cue or none, as now.
  On a tracking list, Q1 sets a par to 60 %, Q2 leaves it out, Q3 sets it to 80 %: in Q2 the base says tracked from Q1, in Q3
  hard in Q3; with Q1 renumbered to 0.5 it says Q0.5. `explain` still changes nothing and is not called by the tick. Test
  `eng_26_…`.
- **ENG-27** **A split channel** (LIB-49, 50; approved by owner 2026-12-16 (#561)). Its one byte is made from both attributes after the merge, the
  masters, the Grand Master, DBO and the fixture's behaviour (PAT-45), in this order:
  1. Dimmer 0 gives `dark`, whatever the other attribute says, so blackout is black (`from` when the channel has no dark
     range, LIB-49: never a strobe);
  2. else the other attribute's own byte, when it lies in a range that is neither dark, dimming nor open (a strobe, a
     reset): a strobe runs at full, as the lamp cannot dim it;
  3. else `from` + (`to` − `from`) × Dimmer, rounded: never a byte outside the dimming range.

  Chauvet MiN Wash: Dimmer 100 % → 8, 50 % → 71, DBO → 0; with Strobe at byte 200 → 200, under DBO 0. Nothing allocates in
  the tick (ENG-13). `explain` (ENG-25) gives each attribute its own answer. Tests `eng_27_…`, a scenario per step.

### Determinism and safety
- **ENG-11** Two engines fed the same scenario (same patch, same timestamped actions) produce byte-identical frames at every sampled timestamp.
- **ENG-12** No input combination makes `tick` return an error that stops output: invalid actions are rejected with a `Warning` and the previous frame is retained.
- **ENG-13** `tick` performs no heap allocation in steady state after vertical slice 1 (verified with an allocation counter test; marked `#[ignore]` until the slice is stable).

## Scenario test format
`tests/scenarios/<ID>-<slug>.json`:

```json
{
  "spec": "ENG-01",
  "profiles": { "dimmer": { "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } },
  "patch": [ { "id": 1, "profile": "dimmer", "universe": 1, "address": 1 } ],
  "playbacks": [
    { "id": 1, "priority": "Normal", "fader_mode": 0, "values": { "1": { "Dimmer": 1.0 } } },
    { "id": 2, "priority": "Normal", "fader_mode": 0, "values": { "1": { "Dimmer": 1.0 } } }
  ],
  "actions": [
    { "t": 0.0, "fader": { "playback": 1, "level": 0.6 } },
    { "t": 0.0, "fader": { "playback": 2, "level": 0.4 } }
  ],
  "expect": [ { "t": 0.1, "universe": 1, "channels": { "1": 153 } } ]
}
```

Profiles use the model of `fixture-library.md` (full shape with `modes`, or the minimal `{ "attributes": [...] }` above = one mode "default"); a patch entry may name a `mode` (default: the first). Values are 0.0–1.0 in profiles/cues; expected channels are raw DMX 0–255 (`round(v * 255)`). The runner in `cmdmx-core/tests/scenarios.rs` loads every file, replays actions in time order with a virtual clock, ticks at 40 Hz, and asserts each expectation.

## Out of scope here
Fade curves, fixture overlap, effect shapes and parameters (own specs; `effects.md` in phase 2). 16-bit attributes are covered in `patch.md` (coarse/fine channel pairs) and must be respected by the frame writer (ENG tests use 8-bit only).
