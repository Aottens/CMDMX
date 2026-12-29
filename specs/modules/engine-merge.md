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
- **ENG-06** Grand Master scales all `Htp` output after merge: GM 50 % with merged dimmer 80 % → 40 %.
- **ENG-28** **Taking over and letting go** (FIX-270, FIX-283; the owner's choices, 2026-12-29; amends ENG-01 and ENG-03 for `Htp` attributes while something fades). A playback has, beside its level on an `Htp` attribute, a **hold** from 0 to 1: how far it has taken the attribute over from what is below it in priority. The output of a priority with what is below it is *V* + (1 − *H*) · *U*: *V* the highest level and *H* the highest hold among its sources, *U* the output of the lower priorities (0 with none), worked out from the lowest up. At hold 1 that is ENG-03: nothing below shows. At equal priority nothing changes: the highest level wins (ENG-01).
  - **Coming in:** a memory's hold is its fade in, *p* of PBK-15 (0 in the delay, 1 once a Flash or Swop has put it at full), whatever the fader stands at; a list's or chase's goes with the fade of the cue that brings the attribute in (CUE-13). With no fade in it is 1 at once: a cut. In fader mode 2 it is 1 (PBK-17: times are ignored). A source at hold 0, one whose master is at 0 and one a Swop silences (PBK-27) are not there, and hold nothing.
  - **Changing over at one priority:** a hold does not start at 0 but at the highest hold the playbacks (their falls included, not the programmer) of the same priority had on that attribute in the tick before the source came in, in its delay too; where one of a higher priority held it at 1, at 1. A higher priority that is only partly in or out does not count (the owner's choice, 2026-12-29): it already holds back by its own hold, so counting it twice would make the light drop. So where one High look takes over from another (a playback group, a Go on another list, a Release by hand meanwhile) the look below never shows through.
  - **Letting go:** in the fall of a Release (PBK-47) or of a playback group (PBK-25) level and hold go evenly to 0 together, the hold from where it was, so the light goes in one line to what is below. A fall holds back only what stands, not another fall: falls merge among themselves by level, whatever their priority, each from the level it had on stage (FX-108).
  - **By hand:** a fader that goes down, in fader mode 1 too, keeps its hold as long as the master is above 0, as before: at 0 the look below is back at once.
  - The programmer holds at 1; a timed Clear stays ENG-10. A playback's intensity shape (FX-25, FX-63) has the hold of its playback. A dip acts on the level of each priority it reaches (FX-106) before they are put together, so a pulse in the look below fades out with that look. A cell with a channel of its own is taken over and let go as a fixture is. The virtual cell Dimmer (PRG-47) and an attribute whose default is not 0 keep hold 1, as before.
  - A playback a timeline drives (TML-05) comes in at hold 1, as before, so that a jump gives the frames that playing gives (TML-09): the history a fade over the look below needs is not known after a jump (FIX-284). It lets go as above.
  - Explain (ENG-25) names the highest priority that is there as the source, and what is below among the others.
  - High memory at 20 %, `fade_in` 4 s, over a Normal look at full → 60 % at 2 s, 20 % at 4 s, never lower on the way.

### Release
- **ENG-07** An `Htp` attribute that no active source proposes outputs 0 (programmer cleared, last playback killed): only `Ltp` attributes hold their last value. When a playback is killed, `Htp` attributes it owned fall to the next source's value or to 0; `Ltp` attributes it owned keep their last value unless the playback's release mask includes that attribute's group.
- **ENG-08** With the release mask including Intensity (Titan strobe-cue pattern), killing the playback returns shutter/strobe to the previous owner's value or the locate value.
- **ENG-09** Release fades over the playback's `release_time` when set, otherwise over the global release time.
- **ENG-10** `Clear` with a time t > 0 empties the programmer and the located set at once
  (`contents()` is empty) but fades their output: `Htp` values fade linearly from their value to
  0 over t, so the output is the highest of the fading value and the playbacks (ENG-01); `Ltp`
  values follow `clear_ltp` (PRG-43): `Release` fades linearly from the current output to the
  playback value or the profile default over t, `Freeze` behaves as an untimed Clear. A touch
  on a fading attribute ends its fade and starts from the faded value (PRG-20). The fades are
  live state. Amended 2026-10-22 (VS2-05, approved by owner 2026-10-22): the settings are PRG-42.

### Effect layer (ADR-007; no effect sources exist in phase 1, tests land with the first effect task)
- **ENG-14** Per fixture, attribute and tick the output is computed in this order: base value →
  effect → clamp → group masters (GRM-06, `Htp` only) → Grand Master and DBO (ENG-06, PBK-30,
  `Htp` only) → frame writer (virtual dimmer, coarse/fine). With no effect source the output is
  exactly today's.
- **ENG-15** At most one effect acts on an attribute per tick: among the active sources that hold
  an effect for it, the one with the highest priority and, at equal priority, the most recently
  activated (LTP, for `Htp` attributes too: effects do not add up). This choice is made independently of which
  source owns the base value: a programmer circle on Pan/Tilt runs around the position the cue
  list gives.
  *Amended by ADR-012 (P2-07, approved by owner 2026-12-08):* an entry on `Add` acts on top of the entries below it, down to the
  first `Replace` entry (`effects.md` FX-62), and a playback's absolute effect on an `Htp` attribute acts on that
  playback's own level, so several of them merge as intensities (FX-63). With no `Add` entry the rule above holds.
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
  stops (its source released or killed, the reference removed), the attribute returns to its base
  value in the next tick, or fades to it as `effects.md` will define.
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
  - each **modifier** that changed it: an effect (FX), each group master (id, mode, level, GRM-06..10), the Grand Master, DBO, Locate, Highlight, Rem Dim, Off, and auto-mix for an emitter (ENG-21).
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
