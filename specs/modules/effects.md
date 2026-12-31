# Module spec: effects (FX)

Owner: `cmdmx-core::effect` (shapes, entries, clocks; pure), the merge in `cmdmx-core::engine`,
`cmdmx-daemon` (IPC) and `subprojects/app` (Shapes workspace).
Status: **FX-95..112 (P1-49, IDEA-99, IDEA-100): choices by the owner 2026-12-26, text checked by the spec reader; FX-95..104 built (FXL-01..05), the rest not yet**. **FX-17 amended by owner 2026-12-24 (the Speed wheel's step, FIX-192)**. **FX-91..94 approved by owner 2026-12-09 (P2-11, every recommendation)**. **FX-82..90 approved by owner 2026-12-09 (P2-10, every recommendation); FX-90 amended by owner 2026-12-09 (`map.points`, PIX-03; a thumbnail's *Remove*, review of #412)**. **FX-76..81 approved by owner 2026-12-08 (P2-09, every recommendation)**. **FX-69..75 approved by owner 2026-12-08 (P2-08, every recommendation)**. **FX-62..68 approved by owner 2026-12-08 (P2-07, every recommendation)**. **FX-60 amended by owner 2026-12-08 (a size master's live `size`, FXM-04)**. **FX-54..61 approved by owner 2026-12-07 (P2-06, every recommendation)**. **FX-49..53 approved by owner 2026-12-07 (P2-05, every recommendation)**. **FX-01..44 approved by owner 2026-10-29 (P2-01, IDEA-18), the four owner decisions as proposed**;
**FX-45 and the FX-06, 07, 14, 38 amendments (selection orders, P2-02) approved by owner 2026-10-29**. FX-46..48 approved by
owner 2026-11-14 (IDEA-35 batch I, P1-42).
Structural choices: ADR-011 (on top of ADR-007), ADR-014 (pixel effects). Merge
order: `engine-merge.md` ENG-14..19.
Behavioural reference: Avolites Titan v19 manual, *Shapes and Effects* — Shape Generator
(https://manual.avolites.com/docs/effects/shape-generator) and Key Frame Shapes
(https://manual.avolites.com/docs/effects/key-frame-shapes); operators' praise for Eos/ChamSys
FX palettes and grandMA3's wings/groups/blocks. The behaviour below is CMDMX's own.

## Purpose
The effect generator is the phase-2 flagship (IDEA-18): **intuitive, fast, a professional result
in seconds.** The operator selects fixtures, taps a *look* ("Dimmer chase", "Circle", "Rainbow
wave"), and it runs at once around the current look; three big controls (Size, Speed, Spread)
on the screen and the encoders shape it; it records into cues and palettes like any value. What
made ONYX slow (a page of parameters before anything moves) is avoided by starting from a result
with good defaults; what made Titan quick (relative shapes, Size/Speed/Spread on the wheels) is kept.

## Definitions
- **Shape:** a built-in function of a phase θ (in cycles) to a value. Three kinds (ADR-011):
  - **Wave** on one scalar attribute: `Sine`, `Triangle`, `RampUp`, `RampDown`, `Square`,
    `Random`; gives *w* ∈ [0, 1].
  - **Path** on the Pan/Tilt pair: `Circle`, `Eight`, `Square`, `Triangle`, `LinePan`,
    `LineTilt`; gives an offset (*x*, *y*) ∈ [−½, ½]².
  - **Colour** on the `Colour` attribute (ADR-005): `Rainbow`, `HueShift`, `ColourMix`.
- **Look:** a named preset in the gallery: a shape, the attribute(s) it acts on and default
  parameters (FX-30). Looks are what the operator picks; they are not stored, the entry is.
- **Effect entry** (ADR-011): a shape, its attributes, its parameters (FX-06) and its
  **members**: the ordered fixtures (or cells, PRG-46) it runs on. Owned by exactly one of: the
  programmer, a cue, a palette. A palette's entries have no members. An entry may instead of its
  own parameters point at an **effect palette** (`palette`), resolved every tick (PAL-11).
- **Current entry:** the programmer entry the effect controls (screen, encoders) act on.
- **Base value:** as `engine-merge.md`: the value ENG-01..10 resolve, before the effect.
- **Effect clock:** per running entry, θ_total (cycles since the entry started), advanced every
  tick from tick timestamps (FX-12).
- Church examples: washes 101–104, RGBW pars 201–208, RGB+Lime pars 211–216, RGB pars 221–226,
  front spots 301–306 (moving heads with Pan/Tilt in the demo rig).

## Acceptance criteria

### Shapes (pure functions; θ is the fractional phase in [0, 1))
- **FX-01** Waves, *w*(θ): `Sine` ½ − ½·cos 2πθ (starts at 0, top at θ = ½); `Triangle`
  1 − |2θ − 1|; `RampUp` θ; `RampDown` 1 − θ; `Square` 1 while θ < `width`, else 0; `Random` a
  value in [0, 1] from a fixed hash of (entry seed, member position *k*, whole cycle number),
  held for the whole cycle, so members at the same position flash together and the same scenario
  gives the same sparkle (ENG-11). The entry seed is set from a counter when the entry is made
  and saved with it.
- **FX-02** Paths, (*x*, *y*)(θ): `Circle` (½ sin 2πθ, ½ cos 2πθ); `Eight` (½ sin 2πθ,
  ½ sin 4πθ); `Square` and `Triangle` run their outline at constant speed through their corners
  at equal parts of the cycle, starting at the first: `Square` (−½, −½), (½, −½), (½, ½), (−½, ½)
  at θ = 0, ¼, ½, ¾; `Triangle` (0, ½), (½, −½), (−½, −½) at θ = 0, ⅓, ⅔; `LinePan`
  (½ sin 2πθ, 0); `LineTilt` (0, ½ sin 2πθ). When the fixture's profile has both `pan_degrees`
  and `tilt_degrees` (LIB), *y* is multiplied by `pan_degrees / tilt_degrees` so a circle is
  round on stage, not an ellipse (spot with 540°/270° → *y* doubled).
- **FX-03** Colours: `Rainbow` the target colour of HSI (θ · 360°, saturation 1, intensity 1)
  with PRG-30's conversion; `HueShift` the base colour with its hue turned by size · (*w* − ½) ·
  360° (*w* from a `Sine`), saturation and intensity kept: on a white base it shows nothing (the
  operator sees why in the editor, FX-42); `ColourMix` runs through its list of 2–8 colours
  *c*₀…*c*ₖ₋₁ (values or colour-palette references, resolved every tick): step *s* = ⌊θ·*k*⌋,
  *f* = frac(θ·*k*), and the colour fades from *c*ₛ to *c*ₛ₊₁ (wrapping) by
  *t* = clamp((*f* − (1 − `crossfade`)) / `crossfade`, 0, 1) — over the step's last `crossfade`
  part (0 % snaps, 100 % blends all the time), linearly in linear target RGB as
  cue fades are (PBK-15). The colour entry list is the one thing a key frame was needed for.
- **FX-04** Every shape function is total: any finite θ gives a finite value in its range; a
  non-finite θ gives the value at θ = 0 and logs once (show-proof rules).

### Parameters
- **FX-05** Value on the base, per member and attribute, after FX-07's phase:
  - **Relative** (`mode: Relative`): scalar wave = base + size · (*w* − ½); path = base + size ·
    *x* on Pan and base + size · *y* on Tilt; `HueShift` as FX-03.
  - **Absolute** (`mode: Absolute`): scalar wave = `top` − size · (1 − *w*) (`top` default 1.0);
    a path is centred on `top_pan`, `top_tilt` (defaults: the base when the entry was made);
    `Rainbow` and `ColourMix` give a colour *e* and the value is lerp(base, *e*, size), so size
    100 % is the effect's colour and less mixes the base in.

  Then ENG-16's clamp. Defaults: `Absolute` for a wave on an `Htp` attribute, `Rainbow` and
  `ColourMix`; `Relative` for everything else. Washes 101 Pan 0.5, `Circle` size 0.2 → Pan runs
  0.4–0.6 around the cue's position; Dimmer `Square` absolute, size 1.0, top 1.0 → 0 or 100 %
  whatever the base; size 0.5 → 50 % or 100 %.
- **FX-06** Parameters and ranges (refused with a warning outside them, nothing changes):
  `size` 0–1 (in attribute units; for a path in Pan units); `top`; `bpm` 0–600 (0 = stopped;
  cycles per minute at `beats` 1); `beats` ¼, ½, 1, 2, 4, 8 or 16 (a cycle lasts `beats` beats);
  `speed_source` `Free` | `Bpm n` | `Rate n` (as CUE-29); `spread` 0–1440°; `phase` 0–360°;
  `width` 1–100 % (`Square`); `crossfade` 0–100 % (`ColourMix`); `direction` `Forward` |
  `Backward` | `Bounce`; `wings` 1–8; `groups` 0 (off) or 2–32; `blocks` 1–32; `mode`.
  *Amended (P2-02, approved by owner 2026-10-29):* `flip` true | false (default false; FX-07 step 4).
- **FX-07** Member positions. Members are numbered *i* = 0…*n*−1 in their order (the selection
  order when applied, PRG-57's list: members without the entry's attributes take no position).
  Each member gets a position *k* of *N*, in this order:
  1. **Wings** *W*: parts of *L* = ⌈*n*/*W*⌉ members; in every odd part (2nd, 4th, …) the order
     runs backwards: *j* = *i* mod *L*, mirrored to *L* − 1 − *j* in odd parts; *N* = *L*.
  2. **Groups** *G* (when on): *j* = *j* mod *G*, *N* = min(*G*, *N*) — every *G*-th member
     moves together ("1 in 3" is groups 3).
  3. **Blocks** *B*: *k* = ⌊*j*/*B*⌋, *N* = ⌈*N*/*B*⌉ — *B* neighbours move as one.
  4. **Flip** (*amended, P2-02, approved by owner 2026-10-29*): when `flip` is on, *k* ← *N* − 1 − *k*, so
     wings 2 with flip starts in the middle (Inside out) while `direction` keeps the way a path turns.

  This is the one position function of core: the programmer's grid uses it too (`programmer.md`
  *Positions of a list*, PRG-73), so a stage, a fan and an effect over the same selection agree.

  The member's phase offset is φ = (`spread` / 360°) · *k*/*N*. Spread 0 → all together;
  360° → one wave over the members, a chase of 4 is offsets 0, ¼, ½, ¾; 720° → two waves. 8
  pars, spread 360°, wings 2 → positions 0 1 2 3 3 2 1 0: the chase runs in from both ends to
  the middle; with `Backward` from the middle out.
  Positions are computed when the entry or its members change, never per tick (FX-13).
- **FX-08** Phase per member: θᵢ = frac(θ_dir + `phase`/360° − φᵢ), where θ_dir follows
  `direction`: `Forward` θ_total; `Backward` −θ_total (a circle turns the other way, a chase runs
  from the last member to the first); `Bounce` u = θ_total mod 2, θ_dir = *u* when *u* < 1, else
  2 − *u* (the wave travels there and back). Forward chase over 201–204: 201 leads, 204 follows
  ¾ cycle later.

### Clock and tempo
- **FX-09** An entry's clock starts at 0 when the entry starts to run: when it is made in the
  programmer, when its cue fires (after the cue's `delay`), when its palette is applied. Every
  tick it advances by Δt · *rate*, *rate* = effective BPM / (60 · `beats`), with Δt from tick
  timestamps (ENG-17 as amended by ADR-011): a speed change never jumps the phase. Effective BPM:
  `Free` = `bpm`; `Bpm n` = BPM master *n*'s tempo with its multiplier (CUE-35); `Rate n` = `bpm`
  · Rate master *n*'s rate (CUE-36); a missing master runs as `Free` and is kept (as CUE-29).
- **FX-10** Tap on the current entry (`effect.tap`) times taps as CUE-33 (moment of receipt, 2 s
  series, mean of the last three intervals, 1–600 BPM, 0.1 BPM steps): on `Free` it sets the
  entry's `bpm`, on `Bpm n` it taps that master. Every tap from the second on beat-syncs: the
  clock is set to the nearest whole beat, θ_total ← round(θ_total · `beats`) / `beats`. A tap
  on a BPM master (CUE-33) beat-syncs every running entry that follows it the same way.
- **FX-11** Restart (`effect.restart`) sets the clocks of all programmer entries to 0 at once,
  so they run in step (Titan *Restart Shapes*); entries of playbacks are not touched.
- **FX-12** Determinism: same scenario (patch, timestamped actions, tick timestamps) → the same
  bytes at every tick on the same machine (ENG-11), with effects running; no system clock, no
  unseeded randomness.
- **FX-13** Per tick, effects allocate nothing (ENG-13): positions, offsets and resolved
  parameters live in the entry and are updated when the entry is edited; the tick evaluates one
  shape function per member and attribute. 500 members × 2 attributes stay within one tick's
  budget at 40 Hz (benchmark test, `#[ignore]` as ENG-13).

### The programmer
- **FX-14** `effect.apply {look}` (or `{shape, attribute?}`, or `{palette}`) makes a programmer
  entry from the targets (PRG definitions) that have the shape's attribute(s), in target order,
  with the look's defaults (FX-30) or the palette's parameters; targets without them are skipped,
  none left → refused with a warning ("No selected fixture has Pan/Tilt"). The new entry becomes
  the current entry and runs at once. Each target that already has a programmer effect on one of
  those attributes leaves that entry first (an entry with no members left goes away): one
  programmer effect per fixture and attribute.
  *Amended (P2-02, approved by owner 2026-10-29):* with no stage selected and the programmer's grid on, the
  entry takes `wings`, `groups`, `blocks` and `flip` from the grid instead of the look's defaults
  (PRG-77); the members' order is the target order, reordered or shuffled included.
- **FX-15** The entry's attributes are touched in the programmer (PRG-15 `contents()` lists them
  with the entry), at programmer priority (ENG-04). An attribute with an effect and no value of
  its own keeps showing the base from the playbacks underneath (ENG-15): a programmer circle on
  spots whose position comes from a running cue circles that position.
- **FX-16** `effect.set {param, value}` changes a parameter of the current entry from the next
  tick; positions are recomputed when spread, wings, groups, blocks or direction change. Changing
  a parameter of an entry that points at an effect palette copies the palette's parameters into
  the entry first (it becomes its own, as PRG-22 for values).
- **FX-17** *(the Speed wheel rests while a BPM master is followed: FX-101)* The effect wheels: while the Shapes workspace is open or `effect.wheels {on: true}`
  is set, the wheel layout (PRG-17) is Size, Speed (BPM), Spread, Phase on page 1 and Width /
  Crossfade, Top, Beats, Wings on page 2, acting on the current entry; on the screen, the
  BCF2000 and OSC alike (`wheels` in engine state). A wheel turn is a relative step (PRG-21 step
  sizes: size 1 %, BPM 1, spread 15°, phase 15° per `Coarse` step).
  *Amended by owner 2026-12-24 (FIX-192):* a Speed step is not 1 BPM but about 3 % of the entry's `bpm` and at least
  0.1 BPM, so 85 steps go from 20 to 240 BPM and a wheel can leave 0. Away from the ends, turning back the same number
  of steps lands within 0.1 BPM of the start. The range stays 0–600 (FX-06).
  *Amended after the FXB-06 run (owner 2026-10-29):* an attribute-group pick
  (`programmer.attribute_group`, from the app, the BCF2000 or OSC) switches the effect wheels off,
  so I, P, C … give that group's wheels in the Shapes workspace too (Titan: an attribute key takes
  the wheels back); `effect.wheels {on: true}` brings them back.
- **FX-18** `effect.select {entry}` makes another programmer entry current. Selecting fixtures
  that are exactly the members of one entry makes it current too.
- **FX-19** `effect.stop` removes the targets from every programmer entry (all attributes), or
  only on the attributes of the active attribute group when one is chosen; `Off` on an
  attribute (PRG Off) removes the effect on it too. `Clear` empties all entries; Clear with a time
  *t* (ENG-10) takes every entry's share in the output to 0 over *t* and then removes it, so an effect never
  stops with a jump from Clear, an intensity goes to the look below (ENG-30) and an effect below comes back as far as the entry is gone (FX-62).
- **FX-20** Undo (`undo.md`): apply, stop, select, restart and every `effect.set` are edit steps;
  wheel turns and repeated `effect.set` of the same parameter on the same entry coalesce (UNDO-05).
  The clock is live state: undo does not rewind it.

- **FX-45** Member order of an entry (P2-02, approved by owner 2026-10-29). `effect.set {param: "order",
  value}` with `Reverse`, `Shuffle` or `Sort` reorders the current entry's members as PRG-71/72
  reorder a selection (Shuffle takes the programmer's shuffle counter, so it is deterministic and
  never gives back the same order), recomputes positions (FX-07) and leaves the clock running. It is
  an `effect.set` for undo (FX-20). Recording keeps the members in this order (FX-21), so a cue
  replays a shuffled chase in the same order every time. Dimmer chase on 201–204, Reverse → 204
  leads.

### Recording and palettes
- **FX-21** Recording a cue (PBK-09..13, Record By, masks) stores the programmer entries whose
  attributes are in the mask, members cut to the recorded fixtures; an entry with no members or
  attributes left is not stored. A palette-pointing entry stays a pointer (PBK-11). Update and
  Merge replace a cue's effect per member and attribute as they replace values.
  *Amended 2026-10-29 (FXB-09):* a cue's `groups` (CUE-40) and its playback's (PBK-35) count the
  attributes of its effect entries as they count its values, so a cue holding only a `Circle` lists `P`.
- **FX-22** **Effect palette.** Recording into a palette stores, next to the values as today, the
  programmer entries in the palette's groups **without members**: shape, attributes, parameters
  (and `palette` pointers resolved to parameters). Applying such a palette to the targets
  applies its values (PAL-07) and makes an entry per stored entry with the targets as members
  (FX-14). "Circle around the pulpit" = a position palette with a circle in it. A palette with
  only entries and no values is shown in the pool with the effect's look icon.
- **FX-23** An entry pointing at an effect palette reads the palette's parameters every tick
  (PAL-11): editing the palette changes every cue that points at it, from the next tick. A
  deleted palette leaves its last parameters in the entry (as a value reference's fallback).

### Playback
- **FX-24** *(the effects of a look that is let go run out: ENG-30, FX-108)* A cue's entries start when the cue fires (FX-09) and stop with their source (a kill,
  the next cue that does not track them); on a release they run out with it (ENG-30). They act through ENG-15 at the playback's
  priority.
- **FX-25** *(a dip takes the place of no level: FX-105)* The playback's *m* (PBK-15..17, CUE-31) scales an entry: an absolute effect on an
  `Htp` attribute takes the place of the playback's own level of that attribute, scaled like any
  intensity (ENG-05), and that value merges with the other sources as any intensity does
  (ENG-01..04: the highest priority, then the highest value), so at *m* = 0 the playback adds
  nothing; of a relative effect the size is multiplied by *m*, and any other absolute effect (Pan, Zoom, a colour) comes in *m* of the way
  from what is below it to what it gives (owner, 2026-12-31, FIX-296: not from its *Top*, which made it jump). So the fader shrinks a circle, a
  rising *m* fades an effect in over `fade_in`, and a release time fades it out; with *m* = 0 a
  effect leaves what is below it (FX-62). Amended 2026-12-08 (CYC-04, approved by owner 2026-12-08): an
  active playback at fader 0 with a dimmer chase no longer holds the other playbacks' fixtures at 0.
- **FX-26** On a cue list going from cue A to cue B, per member and attribute: if B holds (or
  tracks, CUE-50) an entry with the same shape, the clock continues and size, top and BPM fade
  from what they have reached to B's values over the attribute's fade time (CUE-14), the rest changes at once; if
  not, the effect's output crossfades from A's effect to B's (or to what is under it) over that
  fade time. But for that rest a cue list never jumps an effect on a timed Go, also not when the Go comes while an earlier fade or delay still runs (FIX-295): with effects that stand still the light moves no faster than its fades. (A delay without a fade: FIX-293.)
  The cue a list starts in, its first or the one of a Go to cue (CUE-18),
  fades in its effects, tracked ones too, in the same way from what is under it, in that cue's times (owner, 2026-12-29), and as far as the cue
  itself is in after a jump on a timeline (TML-09). A memory's effects come in with its master (*Shape size* `Fixed`: at once, FX-46), and those
  of a chase's first step start at once. **One way of fading.** A
  list remembers per lamp and attribute what each Go made it show: of the **intensity shapes** (FX-63) a cue runs there the last entry, own
  entries above tracked ones, whatever their stack (FX-62) and however the cue was reached, or none, which is the stored level; of the **other
  effects** the ones that act (FX-62: the top `Replace` entry and the `Add` entries above it), or none, which is what is under them, also the
  effects of a lower source. Are they the same entries as before
  the Go (paired as FX-65 says), then there is no crossfade and their parameters fade as above; else the light fades from what is there to them, after the delay and over the fade in when this cue starts one of them, else in the delay out and fade out of what goes or was under it: one time for the lamp and attribute, also with several entries. So [X, Y] → [Y] and [Y] → [X, Y] with Y on top keep showing Y. A stored level that takes over keeps its own fade (CUE-13), so it may dip on the way (FIX-291). What an earlier Go
  made it show stays under the fade until that is all the way in, also with a Go on the way (FIX-290), and no longer: a chase or a looping
  list whose fades overlap without end keeps no more effects than fades that still run, and a lamp counts the newest 64 of them. A **dip**
  (FX-105) works on the merged level, so it has a depth of its own instead: gone on the way in, it goes out from the depth it had reached at the Go, and holds that through a delay out.
- **FX-27** Tracking (CUE-50) tracks entries per member and attribute as it tracks values; a
  blocking cue stops a tracked effect only where it holds a value or an entry of its own.

### Safety
- **FX-28** No input combination makes an effect stop the tick: a malformed entry in a show is
  refused at load with a warning and the rest loads; a bad value at run time holds the last good
  value for that attribute and logs once (show-proof rules). No `unwrap`/indexing that can panic.
- **FX-29** Show schema 8 (SHW-04): cues, palettes and the saved programmer gain an optional
  `effects` list; schema 7 shows load unchanged (no entries); a show without effects saves
  byte-identical apart from the version number.

### The gallery of looks
- **FX-30** The built-in looks and their defaults (size in attribute units, BPM at `beats` 1):

  | Look | Group | Shape (attribute) | Mode | Size | BPM | Spread | Other |
  | --- | --- | --- | --- | --- | --- | --- | --- |
  | Dimmer chase | I | Square (Dimmer) | Abs | 1.0 | 120 | 360° | width 100 %/*N* |
  | Dimmer wave | I | Sine (Dimmer) | Abs | 1.0 | 60 | 360° | |
  | Breathe | I | Sine (Dimmer) | Abs | 0.5 | 20 | 0° | |
  | Sparkle | I | Random (Dimmer) | Abs | 1.0 | 240 | 360° | |
  | Comet | I | RampDown (Dimmer) | Abs | 1.0 | 90 | 360° | |
  | Circle | P | Circle | Rel | 0.2 | 20 | 0° | |
  | Eight | P | Eight | Rel | 0.25 | 15 | 0° | |
  | Fan sweep | P | LinePan | Rel | 0.3 | 15 | 180° | wings 2 |
  | Tilt wave | P | LineTilt | Rel | 0.2 | 20 | 360° | |
  | Rainbow | C | Rainbow | Abs | 1.0 | 6 | 0° | |
  | Rainbow wave | C | Rainbow | Abs | 1.0 | 6 | 360° | |
  | Colour chase | C | ColourMix | Abs | 1.0 | 60 | 360° | colours: base + its complement, crossfade 0 % |
  | Colour fade | C | ColourMix | Abs | 1.0 | 10 | 0° | as above, crossfade 100 % |
  | Zoom pulse | B | Sine (Zoom) | Rel | 0.3 | 30 | 0° | |

  Defaults that need the selection (*N*, base, complement) are taken once, when the look is
  applied. The table is code (ADR-011), so a later look is one row and one test.
- **FX-31** A look is offered only when some target has its attribute(s); `effect.apply {look}`
  on targets that have none is refused (FX-14).

### IPC (extends `ipc.md`; protocol `v` unchanged: new keys and commands only, IPC-02)
- **FX-32** The snapshot carries `effect_catalogue` once: the looks (id, name, group, shape,
  attribute kind) and the shapes by kind, so the app draws the gallery without lighting logic.
- **FX-33** Engine state carries `effects`: the programmer entries in order, each `{id, look,
  shape, attributes, members, positions, params, palette, current}`, with `positions` the *k*/*N*
  of FX-07 per member (for the spread strip, FX-42), and `wheels` (FX-17). A delta follows every
  change; the clock is never sent (the stage, and the fixture tiles, show it).
  *Amended with FXB-05 (2026-10-29), new keys only:* each entry also carries `colours` (the
  `ColourMix` list as `{r, g, b}`, empty for other shapes; FX-38) and `white_base` (true for a
  `HueShift` whose first member's base has saturation below 1 %; FX-42); the programmer view
  carries `runnable_looks`, the catalogue ids of the looks some target can run, in catalogue order
  (FX-31, FX-37); a palette in the snapshot's `palettes` carries `effects` `[{look, shape}]` when
  it holds entries (key absent otherwise; FX-22, FX-39). So the app dims, lists and warns without
  lighting logic.
  *Amended after the FXB-06 run (2026-10-29), new key only:* each entry carries `dark`: true when
  none of its attributes is in group I and its first member's intensity (its `Dimmer`, or the
  virtual dimmer) is 0 in the base the entry starts from; false otherwise (FX-42).
- **FX-34** Commands: `effect.apply`, `effect.set`, `effect.select`, `effect.stop`,
  `effect.restart`, `effect.tap`, `effect.wheels`; refusals come back as warnings (IPC). Each is
  in UNDO-04's table with the class of FX-20.
- **FX-35** The control layer's action catalogue (CTL) gains the effect wheels (through FX-17,
  nothing new on the device side), `effect.tap`, `effect.restart` and `effect.stop`, so a BCF2000
  button or a TouchOSC key can tap an effect's tempo.

### App: the Shapes workspace (amends `ui.md` UI-07, UI-08, UI-18)
- **FX-36** *(three windows: FX-95)* The rail's Shapes entry is enabled and opens a fifth workspace (F5) with four windows:
  **Looks** (the gallery), **Effect** (the editor of the current entry), **Fixtures** (live, so the
  operator sees the effect), and **Effects** (the programmer's entries, with a tab for the effect
  palettes in the pool). The main context's *Shapes & Effects* softkey opens it.
- **FX-37** Looks: tiles grouped Intensity / Position / Colour / Beam in IPCGBES order with the
  group hue, each with a small still drawing of its shape; looks no target can run are dimmed
  (FX-31). One tap applies the look to the targets (FX-14). A *Looks | Shapes* switch (as
  *Mix | Gels*, UI-32) shows the raw shapes per kind for operators who want them.
- **FX-38** *(another order: FX-95, 99..102)* Effect editor, for the current entry, built from a few big controls, top to bottom:
  **Size**, **Speed** (BPM field, Tap, the source chips `Free`, `BPM 1–8`, `Rate 1–4`, and
  `beats`), **Spread** (degrees, with chips 0°, 90°, 180°, 360° and *Every n*), then a fold-out
  *More* with Direction (→ ← ↔), Phase, Wings, Groups, Blocks, Mode (Rel/Abs), Top, Width or
  Crossfade, and for `ColourMix` the colour list (add from the colour picker or a Colours palette,
  reorder, remove). No control the shape does not use is shown.
  *Amended (P2-02, approved by owner 2026-10-29):* *More* also has Flip and an Order row (Reverse, Shuffle,
  Sort; FX-45), UI-33.
- **FX-39** *(a row in the Effect window: FX-96)* Effects window: one row per programmer entry (look icon, look name, attribute group
  hue, member count, BPM); a tap makes it current (FX-18); a swipe or the *Stop* button stops it
  (FX-19). Softkeys in the Shapes workspace: Stop FX, Restart, Tap, and Record as in the main
  context (an effect palette is a palette with entries, FX-22).
- **FX-40** The encoders (IPC-16 wheels on screen, BCF2000, OSC) show the effect wheels of FX-17
  while the Shapes workspace is open, with their names and values.
  *Amended after the FXB-06 run (owner 2026-10-29):* opening the workspace turns the effect
  wheels on; the attribute tabs I P C … switch to that group's wheels (FX-17); in the Shapes
  workspace the **FX** tab stands for the effect wheels: enabled while the programmer has an
  entry, lit while the effect wheels are on, and a tap turns them on again. Tapping a look or an
  Effects row turns them on too. (The fixtures' own FX-group attributes stay reachable outside
  the Shapes workspace.)
- **FX-41** *(the drawing moves: FX-98)* The fixture tiles show output values with the effect in (as today), so the operator
  sees the chase run on the tiles; the app animates nothing itself.
- **FX-42** *(the drawing: FX-97)* Under the Spread control a strip shows one cycle of the shape with a dot per member at
  its position from `positions` (FX-33), so spread, wings, groups and blocks are visible before the
  operator looks up at the rig. A `HueShift` on a base without saturation says so under Size
  ("The base colour is white: Hue shift shows nothing").
  *Amended after the FXB-06 run (owner 2026-10-29):* an entry without an intensity attribute
  whose first member's intensity is 0 says so under Size too ("Intensity is 0: this effect shows
  nothing"), from the entry's `dark` flag (FX-33).
- **FX-43** The manual (`subprojects/website/manual/src/`) gains a *Shapes and effects* page in the
  same PR as the app (WEB-33).

### Run
- **FX-44** A home run on Art-Net (`tests/manual/effects.md`, Claude listens to the frames): a
  dimmer chase, a circle around a position palette, a rainbow wave on the pars, speed on a BPM
  master with Tap, a cue list with a timed Go from a circle to an eight, record an effect palette
  and recall it on another selection; the owner judges by eye on the tiles and in the run file.

### Shapes on playbacks (IDEA-35 batch I, P1-42; approved by owner 2026-11-14)
Checks: `tests/manual/runs/2026-11-14-I-checks.md`. Titan: *Playback Options* (Effects tab: *Shape Size*), *User Settings*
(*Swop Shapes*), and, search only, the v14 release notes (*Mask Shapes* replaced *Block Shapes*). Questions in `cuelists.md`,
*Owner decisions (P1-42)*.
- **FX-46** *(never for a dip: FX-107)* **Shape size per playback** (I8; amends FX-25 and owner decision 3; P1-42 question 8). A playback option
  `shape_size`: `Fader` (default, FX-25 as now), `Fixed` (no entry follows *m*: the size is the recorded size and an absolute
  effect on an `Htp` attribute is not scaled by *m*) or `HtpFader` (entries on `Htp` attributes follow *m* as FX-25, the others
  are `Fixed`). The kill point still ends every entry with its playback (PBK-19). Playback Options show it on the Handle tab of a
  memory, cue list and chase as *Shape size: fader / fixed / dimmer shapes on fader*. Tests `fx_46_…`.
- **FX-47** **Swop stops shapes** (I9, as Titan's *Swop Shapes*; makes PBK-27 true for effects; P1-42 question 8). While another
  playback's Swop is held (PBK-27), a playback's effects act according to the playback setting `swop_shapes`: `All` (default,
  Titan) none of them acts, so the attribute shows its base; `Intensity` only its effects on `Htp` attributes stop. The
  programmer's effects never stop, and the Swop owner's own effects run. Released, they continue on their clocks, which kept
  running (FX-24). Playback settings show it as *Swop stops: all shapes / dimmer shapes*. Tests `fx_47_…`.
- **FX-48** **Mask Shapes** (I9, Titan's *Mask Shapes*, which replaced *Block Shapes*; amends ENG-15; P1-42 question 9). A
  playback option `mask_shapes`, a set of attribute groups (I P C G B E S; default none). While the playback is active, no effect
  of another playback that was activated before it, at its priority or lower, acts on the attributes of those groups of the
  fixtures its current cue holds values or entries for; its own effects and the programmer's are not masked, and a playback
  activated later is not masked either (LTP, ENG-15). Playback Options show it on the Handle tab as one toggle per group,
  *Mask shapes*. Tests `fx_48_…`: a position shape on 1.1 masked by a static position cue on 1.2 for P, the dimmer shape of 1.1
  untouched, 1.1 fired again after 1.2 runs its shape again.

### More forms (IDEA-33 part 1, P2-05; approved by owner 2026-12-07)
Titan's Shape Generator and grandMA3's phaser forms reach further than FX-01..03. The forms below fill the gaps an
operator reaches for first: a candle, fire, water and lightning for a service or a passion play, a ballyhoo or a
spiral for movers. Each is one more pure function in the shape library (ADR-011): a variant, a still in the app and
a test. Nothing else in the effect model changes: spread, wings, groups, blocks, direction, speed sources, modes and
FX-05's value rules apply as they are. Saw is `RampUp` and `RampDown` (FX-01) and gets no form of its own; Fly in/out
is left out, as no console's manual names it as a form and `LineTilt` covers a tilt sweep (question 5).
- **FX-49** **More waves**, *w*(θ) in [0, 1] as FX-01 (θ the member's phase, *c* its whole cycle number, *h*(…) FX-01's
  hash of the entry seed, the member position *k* and a number, as a value in [0, 1]):
  - `Pulse`: a sine pulse in the first `width` part of the cycle, dark after: ½ − ½·cos(2π·θ/`width`) while
    θ < `width`, else 0. `width` 100 % is `Sine`; 30 % is a short swell and a pause.
  - `HalfSine`: |sin πθ|: a fast rise, a round top and a hard turn at the bottom (a bouncing ball).
  - `Flicker`: smooth noise. Eight points per cycle at θ = *j*/8 take *h*(8*c* + *j*); between two points the value
    eases from one to the next by ½ − ½·cos π*t* (*t* the part between them), the last into the next cycle's first.
    It never jumps, and members at the same position flicker alike, as `Random` (FX-01).
  - `Lightning`: dark, with a double flash in about half the cycles. With *u* = *h*(*c*): when *u* < ½ the cycle
    flashes at *s* = 1.6·*u*: 1 while *s* ≤ θ < *s* + 0.03 or *s* + 0.07 ≤ θ < *s* + 0.10, else 0; when *u* ≥ ½ it
    stays 0.
  - `Burst`: a strobe burst. In the first `width` part of the cycle six flashes, 1 while frac(6·θ/`width`) < ½, else
    0; dark after. Width 25 % at 15 BPM: six flashes in one second, then three seconds dark.

  `width` (FX-06) applies to `Pulse` and `Burst` as it does to `Square`. Tests `fx_49_…`: each form at θ = 0, ¼, ½
  and ¾; `Pulse` at width 100 % equals `Sine`; `Flicker` and `Lightning` equal for two members at one position and
  the same seed, and `Flicker` changes by less than 0.2 between θ and θ + 0.01; FX-04 for every new form.
- **FX-50** **More paths**, (*x*, *y*)(θ) in [−½, ½] as FX-02, with its pan/tilt correction:
  - `Ballyhoo`: (½ sin 2πθ, ½ sin 6πθ): one wide pan sweep there and back, with three tilt swings on the way.
  - `Spiral`: radius *r* = ½·(1 − |2θ − 1|) (from the centre out to ½ and back in), (*r* sin 8πθ, *r* cos 8πθ):
    four turns out and in per cycle.
  - `Star`: a five-pointed star outline at constant speed through its corners, as `Square` (FX-02): corner *j* =
    (½ sin(144°·*j*), ½ cos(144°·*j*)) at θ = *j*/5, *j* = 0…4, starting at the top.
  - `RandomPosition`: each cycle *c* has a point *P*(*c*) = (*h*(2*c*) − ½, *h*(2*c* + 1) − ½); during cycle *c* the
    member moves from *P*(*c* − 1) to *P*(*c*), eased by ½ − ½·cos πθ, so it slows into each point and never jumps.

  Tests `fx_50_…`: each path at θ = 0, ¼, ½, ¾; `Spiral` at the centre at θ = 0; `Star` at its corners at θ = *j*/5;
  `RandomPosition` continuous at a cycle's turn and equal for one position and seed; the pan/tilt correction on each.
- **FX-51** **More colours**, a colour *e* as FX-03, then FX-05's absolute lerp from the base:
  - `Fire`: with *n* the `Flicker` noise of FX-49, *e* = HSI(hue 5° + 40°·*n*, saturation 1, intensity ½ + ½·*n*)
    through PRG-30's conversion: deep red at the bottom of the noise, bright orange-yellow at the top.
  - `Water`: with *n* the `Flicker` noise but two points per cycle instead of eight (a slow swell), *e* = HSI(hue
    185° + 45°·*n*, saturation 1 − 0.3·*n*, intensity 0.7 + 0.3·*n*): cyan to blue, lighter on the crest.

  A two-colour bounce is a look, not a form: `ColourMix` with two colours, direction `Bounce`, crossfade 100 %
  (FX-52). Tests `fx_51_…`: `Fire` at *n* = 0 and 1, `Water` at *n* = 0 and 1, both continuous over a cycle's turn.
- **FX-52** **More looks.** FX-30's table gains these rows, after *Zoom pulse*, so the ids of the looks there stay:

  | Look | Group | Shape (attribute) | Mode | Size | BPM | Spread | Other |
  | --- | --- | --- | --- | --- | --- | --- | --- |
  | Candle | I | Flicker (Dimmer) | Abs | 0.3 | 30 | 360° | |
  | Lightning | I | Lightning (Dimmer) | Abs | 1.0 | 12 | 360° | |
  | Strobe burst | I | Burst (Dimmer) | Abs | 1.0 | 15 | 0° | width 25 % |
  | Pulse chase | I | Pulse (Dimmer) | Abs | 1.0 | 60 | 360° | width 30 % |
  | Bounce | I | HalfSine (Dimmer) | Abs | 1.0 | 60 | 360° | |
  | Ballyhoo | P | Ballyhoo | Rel | 0.4 | 8 | 90° | |
  | Spiral | P | Spiral | Rel | 0.3 | 6 | 0° | |
  | Star | P | Star | Rel | 0.25 | 10 | 0° | |
  | Random position | P | RandomPosition | Rel | 0.4 | 15 | 360° | |
  | Fire | C | Fire | Abs | 1.0 | 30 | 360° | |
  | Water | C | Water | Abs | 1.0 | 8 | 360° | |
  | Two-colour bounce | C | ColourMix | Abs | 1.0 | 20 | 360° | base + its complement, crossfade 100 %, Bounce |

  FX-31 applies to them. Tests `fx_52_…`: the catalogue's new rows in order with these defaults; the existing ids
  unchanged.
- **FX-53** **Everywhere a form is named.** The snapshot's `shapes` (FX-32) lists the new forms; `effect.set {shape}`
  takes them on an entry of the same kind (a wave for a wave, FX-34); the Effect editor's shape picker and the Looks
  tiles show a still of each (the app draws it, as today; no output is computed there); a show saving a new form is
  schema 18 (SHW-34). The manual's *Shapes and effects* page lists the new forms and looks with a line each, and a step
  in `tests/manual/effects.md` runs Candle, Lightning, Ballyhoo and Fire on Art-Net (Claude listens). Tests `fx_53_…`
  (IPC) and `shw_34_…`.

### Masters and cycles (IDEA-33 parts 2 and 3, P2-06; approved by owner 2026-12-07)
Titan puts a shape's speed and size on the playback. Its Effects tab has *Shape Size* (FX-46), *Shape & Effect Speed*
on the fader, and a *Speed Source* and *Size Source* that tie the playback's shapes to a speed master or to one of
four *Size Masters*; its Shape Generator stops a shape after a number of *Cycles*, part cycles allowed. grandMA3 has
speed and size masters on executors and runs phasers single-shot. The criteria below add these without changing
FX-01..53: a size master is a master like the speed masters (CUE-35..37), an entry gains a size source next to its
speed source, a playback can choose both for its cues, and an entry can stop after a number of cycles. Chases:
`cuelists.md` CUE-80/81.
- **FX-54** **Size masters 1–4** (Titan *Size Masters*). `master.record {page, slot, kind: "Size", number}` puts one
  on an empty handle, refused as CUE-35 (a used handle, a number in use or outside 1–4). Its factor is the master
  level · `size_scale` (option 100 or 200 %, default 100 %): at 0 the shapes that follow it have size 0, at full their
  recorded size (twice it at 200 %). CUE-37 applies: never in the merge, never killed or released, it pages, locks,
  copies, moves and deletes as a playback, and recording onto its handle is refused. As a group master (GRM-05), a new
  size master starts at the level that changes nothing (full at 100 %, half at 200 %) and its level is saved with the
  show, so opening a show never shrinks the rig's shapes; Flash lifts it to full while held (PBK-26). Deleting it
  makes the entries that follow it run as FX-55 says for a missing master. Tests `fx_54_…`.
- **FX-55** **Size source.** An entry gains the parameter `size_source`: `Own` (default) or `Size n` (1–4), set by
  `effect.set` and recorded into cues and palettes as `speed_source` is (FX-06, 21, 22). Every tick an entry on `Size
  n` has its size multiplied by master *n*'s factor, before FX-25 and FX-46 apply the playback's *m*; a master that
  does not exist counts as 1 and the source is kept, so a master recorded later with that number takes over (as
  CUE-29). Programmer entries follow it too, so a busked circle shrinks on the master. Spots 301–306 on a `Circle` of
  size 0.2 with `Size 1`, master 1 at 50 % → size 0.1; in a cue whose fader is at 50 % with *Shape size: fader* →
  0.05. Tests `fx_55_…`.
- **FX-56** **The playback chooses the sources** (Titan's Effects tab, *Speed Source* and *Size Source*). Playback
  options `shape_speed_source`: `Entry` (default: each entry its own `speed_source`), `Free`, `Bpm n` or `Rate n`; and
  `shape_size_source`: `Entry` (default) or `Size n`. Anything but `Entry` takes the place of the source of every
  entry of the playback's cues while it runs; the entries keep their own, so `Entry` brings them back. Memories, cue
  lists and chases have both options; masters do not. The service list on `Rate 1` slows every shape in it with one
  fader. Tests `fx_56_…`.
- **FX-57** **Speed on the fader** (Titan *Shape & Effect Speed: On Fader*). Playback option `shape_speed`: `Fixed`
  (default, as now), `Fader` (the rate of the playback's entries is multiplied by the handle's effective level *f*: 0
  stops them, full is the recorded speed) or `Fader200` (multiplied by 2*f*: half is the recorded speed, full twice
  it). It multiplies after FX-09's sources and FX-56, and a change never jumps a clock (FX-09). It acts on the
  playback's effects, not on a chase's steps (CUE-28). At *f* = 0 the playback is killed as before (PBK-19), so no
  frozen effect is left on stage. Tests `fx_57_…`.
- **FX-58** **Cycles** (Titan *Cycles*, grandMA3's single-shot phasers). An entry gains the parameter `cycles`: 0
  (default: endless, as now) or a number from 0.1 to 1000, kept to two decimals. Each member runs *n* cycles of the
  shape, one after another: member *i* starts after *d*ᵢ = (`spread` / 360°) · *k*′/*N* cycles (FX-07's *k* and *N*;
  *k*′ = *N* − 1 − *k* for `Backward`, else *k*), so a spread of 360° rolls one wave through the members instead of
  starting each mid-wave. With *e*ᵢ = θ_total − *d*ᵢ the member shows the effect while 0 ≤ *e*ᵢ < *n*, its phase from
  FX-08 with *e*ᵢ in place of θ_total and φᵢ = 0; before and after, the effect leaves the attribute at its base. The
  entry is *finished* when every member is past *n*. A part cycle stops mid-shape: a `LinePan` with 0.5 sweeps out and
  back to the base once. Dimmer chase on 201–204 (spread 360°, width 25 %) with cycles 1 → 201, 202, 203 and 204 flash
  once in turn and the entry is finished at θ_total 1¾; a Dimmer wave with cycles 1 runs one wave through the pars.
  Tests `fx_58_…`.
- **FX-59** **When a cycle count runs.** The count starts with the entry's clock (FX-09): in the programmer when the
  entry is made and when `effect.restart` sets the clocks to 0, so Restart runs a finished one-shot again; in a cue
  when the cue fires. A finished entry stays where it is (the programmer lists it, the cue keeps it) and acts on
  nothing until its clock starts again. A cue that continues the entry (FX-26: the same shape on the same member and
  attribute) continues its count, so a tracked one-shot does not run twice. A change of `cycles` on a running entry
  counts against the clock as it stands; a tap and its beat sync (FX-10) never restart a count. Tests `fx_59_…` and a
  scenario `FX-59-*.json`: *Lightning* with cycles 1 in cue 2 of a list, fired twice by Go to cue, flashes once per
  fire.
- **FX-60** **Masters everywhere** (IPC, app, show, manual, run). The snapshot and deltas carry size masters as
  masters of kind `Size` with `size_scale` and their level, and their live part carries `size`, the master's factor
  now (its fader, full while Flash is held, times the scale; owner 2026-12-08, FXM-04); `playback.options {master {size_scale}}` sets it as it
  sets `rate_scale` (CUE-41); `playback.options` carries `shape_speed_source`, `shape_size_source` and `shape_speed`;
  `effect.set` takes `size_source` and the entries (FX-33) carry it. In the app: a *Size Master* softkey in the Record
  context next to *BPM* and *Rate Master*; a size master's strip shows that live `size` as a percentage; Playback Options
  show *Speed source*, *Size source* and *Speed on fader* next to *Shape size* (FX-46); the Effect editor shows the
  size source chips `Own`, `Size 1–4` under Size, as Speed has its chips. Show schema 20 (SHW-36). The manual's
  *Shapes and effects* page and its playback options section say how; `tests/manual/fx-masters.md` on Art-Net (Claude
  listens): a size master shrinking a busked circle and a cue's circle, a list on `Rate 1`, speed on the fader. Tests
  `fx_60_…` and `shw_36_…`.
- **FX-61** **Cycles everywhere** (IPC, app, show, manual, run). `effect.set` takes `cycles`; the entries (FX-33)
  carry `cycles` and `finished`. In the app the Effect editor's *More* gains *Cycles* (∞ or a number), the Effects
  window dims a finished entry and shows its count, and a chase's Playback Options show CUE-80's *Release after one
  round*. Show schema 21 (SHW-37). The manual's *Shapes and effects* page and its chase section say how;
  `tests/manual/fx-cycles.md` on Art-Net (Claude listens): a lightning one-shot on Go, Restart of a finished
  programmer one-shot, a wave rolled through the pars once, a chase that runs once and releases, a chase with a circle
  and an eight on its steps. Tests `fx_61_…` and `shw_37_…`.

### Layers (IDEA-33 part 4, P2-07; approved by owner 2026-12-08)
Until now one effect acts on an attribute (ENG-15): the top source's. Titan says several shapes on one fixture
"combine", and grandMA3 keeps absolute and relative values apart so they can be combined; neither manual says how.
CMDMX's rule is its own (ADR-012) and is built so that a show without layers gives the same bytes: every entry says
whether it **replaces** what is below it (the default, as now) or **adds** on top of it. Titan's *Shape Behaviour*
(Overlay or LTP), which decides whether a later value stops a playback's shape, comes with it (FX-66).
- **FX-62** **The stack** (amends ENG-15). An entry gains `stack`: `Replace` (default) or `Add`. Per member and
  attribute, the entries that could act are ordered as ENG-15 orders sources, from the top: the highest priority, at
  equal priority the latest activated, the programmer at its priority (ENG-04), equal keys by playback id; within one
  owner a later entry in its list is higher, and a cue's tracked entries (FX-27) sit below its own. Going down from the
  top, every `Add` entry is taken until the first `Replace` entry, which is taken too and ends the stack; with no
  `Replace` entry the stack ends at the base. **A `Replace` entry hides what its owner stands over as far as it is
  in itself** (owner, 2026-12-31, FIX-296), and ends the stack only once it is all the way in: what the owners below make of the base counts for the part it
  is not in yet. How far it is in: the *m* of its playback (FX-25: fade in, fader, a timeline's fader), what is left of an effect that is let go (ENG-30),
  the fade of a list's Go (FX-26), and for the programmer what a Clear with a time leaves of it (FX-19). So a movement that fades in over another takes over evenly, one with its
  fader at 50 % leaves half of the one below (own choice: the Titan manual does not say), and as the fader closes the one below comes back in the same measure. An owner's own
  lower `Replace` entries, tracked ones too, stay hidden. While two looks of one priority relieve each other, a lower one shows for a part. A size master (FX-55) does not
  count: at 0 the effect stands still and hides as before. What still cuts: a movement or colour effect that does not follow the master (FX-46, `Fixed` and
  `HtpFader`) when it is fired or ended by the fader, a release time of 0, a playback group
  that takes a look out at once (PBK-25), Swop, Mask Shapes and shape behaviour `Ltp` (FX-47, 48, 66).
  The value is then built from the bottom up: the `Replace` entry acts on
  the base value (ENG-14) as FX-05 says, and each `Add` entry above acts on the value below it in the same way: a
  relative one adds its offset (a `HueShift` turns the hue of the colour below), an absolute one gives its own value.
  The result is clamped once (ENG-16). Masked (FX-48) and swopped (FX-47) sources take no part, as now. A path counts
  on Pan and Tilt alike. With every entry on `Replace` and the top one all the way in only that one acts, which is ENG-15. Example of a
  takeover: base Pan 50 %, a low look holds an effect that stands at −30 %, a high look one at +20 % with a fade in of 4 s → 20, 32.5, 45, 57.5, 70 % at 0, 1, 2, 3, 4 s. Example of a layer: a cue list
  runs a `Circle` of size 0.2 on spots 301–306 and the programmer adds a `Tilt wave` (`LineTilt`, size 0.1, `Add`):
  Tilt = base + the circle's *y* + the wave's *y*, Pan follows the circle only. A `HueShift` added on a `Rainbow` turns
  the rainbow's hue. Tests `fx_62_…`.
- **FX-63** *(a dip acts on the merged level: FX-105)* **Dimmer shapes of several playbacks** (widens FX-25). A playback's absolute entry on an `Htp` attribute is
  not stacked: as FX-25 says, it takes the place of that playback's own level. So the dimmer shapes of several
  playbacks on the same fixtures each act on their own playback's level and merge as intensities do (ENG-01..04: the
  higher priority, then the higher value); today only the top playback's shape acts. A `Dimmer chase` on 1.1 and
  `Sparkle` on 1.2 over pars 201–208 → each par shows the higher of the two. Relative `Htp` entries and the
  programmer's entries stack as FX-62, on top of that merged intensity. Tests `fx_63_…`.
- **FX-64** **Adding a layer in the programmer** (amends FX-14, 18, 19). `effect.apply` takes `stack: "Add"`: the new
  entry goes on top of what acts on the targets (the programmer's own entries and the playbacks'), and the targets stay
  in the programmer's other entries on those attributes. A plain apply is `Replace` and takes them out as FX-14 says,
  so tapping looks one after another still swaps them. `effect.set {param: "stack"}` switches the current entry.
  `effect.remove {entry}` removes one entry, an edit step (FX-20); `effect.stop` and Off still remove every programmer
  entry on the attribute (FX-19). Selecting fixtures that are exactly the members of several entries makes the top
  one current (FX-18). Tests `fx_64_…`.
- **FX-65** **Layers in cues, palettes and on a Go** (amends FX-21, 22, 26, 27). Recording keeps every entry with its
  `stack`; Update and Merge replace a cue's entries on a member and attribute with the programmer's as one set.
  Applying an effect palette makes its entries with their stacks, in order. On a Go (FX-26) the entries of cue A and
  cue B on one member and attribute are paired by shape in list order (A's first `Circle` with B's first `Circle`): a
  pair continues its clock and fades its parameters, an entry without a partner crossfades out or in. With tracking
  (FX-27) a cue's own entries sit above the tracked ones and FX-62 decides what acts: a later cue's `Add` entry runs on
  top of a tracked effect, its `Replace` entry hides it as a blocking value would; of intensity shapes only the top one shows (FX-26). Chase steps (CUE-81) pair the same
  way. Tests `fx_65_…`, a scenario `FX-65-*.json`: a list whose cue 1 holds a `Circle` and cue 2 adds a `Tilt wave`,
  tracked, then cue 3 replaces both with an `Eight`.
- **FX-66** **Shape behaviour: Overlay or LTP** (Titan's *Shape Behaviour*). Playback option `shape_behaviour`:
  `Overlay` (default, as now: the playback's shapes keep running whatever later sets the attribute's base) or `Ltp`
  (Titan: changes of the same or higher priority override the shape). On an `Ltp` attribute of a fixture, while the
  source that gives the base value (ENG-07) has the same or a higher priority than the playback and was activated after
  the playback's current cue started, the playback's entries do not act there. They act again when the playback starts
  a later cue or is fired again. `Htp` attributes follow FX-63 either way. Playback Options show *Shape behaviour:
  overlay / LTP* next to *Mask shapes* (FX-48). A list on `Ltp` runs a `Circle` on 301, the programmer sets Pan → 301
  stands at that Pan, its Tilt still circles; Go on the list → the next cue's circle runs around the programmer's Pan.
  Tests `fx_66_…`.
- **FX-67** **Safety.** The stack allocates nothing per tick (ENG-13): it is found by walking the sources twice, down
  to where it ends and back up to build the value, so it needs no limit on layers. The same scenario gives the same
  bytes (ENG-11), and every scenario that existed before P2-07 gives the bytes it gave before (a test runs them all).
  Tests `fx_67_…`.
- **FX-68** **Layers everywhere** (IPC, app, show, manual, run). The entries (FX-33) carry `stack`; `effect.apply` and
  `effect.set` take it; `effect.remove {entry}` is new (FX-34, UNDO-04's table); `playback.options` carries
  `shape_behaviour`. In the app the Looks window has an *Add layer* switch (off by default; while it is on, a tap adds
  the look as a layer, and it turns off when the workspace closes); the Effect editor's *More* has *Stack: replace /
  add*; the Effects window marks an adding entry with **+**, lists entries top first, and its swipe removes that entry
  only; Playback Options show *Shape behaviour*. Show schema 22 (SHW-38). The manual's *Shapes and effects* page gains
  *Layers*; `tests/manual/fx-layers.md` on Art-Net (Claude listens): a tilt wave added on a cue's circle, a hue shift on
  a rainbow, dimmer chases on two playbacks, a list on LTP stopped by a programmer Pan and run again by Go, and an
  existing show giving the same frames as before. Tests `fx_68_…` and `shw_38_…`.

### Step effects (IDEA-33 part 5, P2-08; approved by owner 2026-12-08)
The built-in shapes are functions; a step effect is the operator's own: a short list of looks the members run through.
Titan records *key frames* from the programmer or from palettes, each with a start time, a fade width and a curve, and
a frame built from a palette follows the palette when it changes. grandMA3 builds a *phaser* step by step from presets
or values, each step with a width, a transition share and acceleration, absolute or relative, and sizes it from the
centre of its steps. CMDMX takes the common core (ADR-013): a step effect is one more shape kind, `Steps`, whose entry
holds its steps, so spread, wings, direction, speed sources, masters, cycles, layers, cues and effect palettes work on
it as on any shape. ColourMix (FX-03) stays as the quick colour chase.
- **FX-69** **The step shape.** An entry of kind `Steps` holds 2 to 32 **steps**. A step holds, per attribute, either
  a value or a palette reference (PAL-11, resolved per member every tick, so a step built from a position palette
  points each spot at its own place, and editing the palette changes the effect). The entry acts on every attribute
  some step holds, a path's Pan and Tilt counted as two; an attribute a step does not hold keeps the value it has in
  the step before (wrapping), so a step can change only the colour. The members, positions and phases are FX-07 and
  FX-08 as for any shape. Tests `fx_69_…`.
- **FX-70** **Step timing.** Each step has `time` (a weight 1–16, default 1), `fade` (0–100 % of its time, default
  100 %) and `ease` (`Linear` default, `Smooth` = ½ − ½·cos π*t*, `In` = *t*², `Out` = 1 − (1 − *t*)²). Step *k* takes
  the part `time`ₖ / Σ`time` of the cycle. With *t* the member's progress through step *k* (0 to 1), the value is step
  *k*'s while *t* < 1 − `fade`ₖ and then moves to step *k* + 1 (wrapping) by `ease`ₖ(*u*), *u* = (*t* − (1 − `fade`ₖ))
  / `fade`ₖ, as FX-03's crossfade does: 0 % snaps, 100 % is always moving. `Colour` moves in linear target RGB
  (PBK-15). The step boundaries are computed when the entry changes, not per tick (FX-13). A chase of three colours,
  `time` 1, 1, 2 and `fade` 0 → the third colour holds half the cycle. Tests `fx_70_…`.
- **FX-71** **Size on steps.** `Absolute` (default): the value is lerp(base, step value, size), as FX-05 does for a
  colour shape, so size 100 % is the steps and less mixes the base in. `Relative` (scalar attributes only): the steps
  are played around the base, value = base + size · (step value − *c*), *c* the mean of the steps' values on that
  attribute for that member (grandMA3 sizes from the centre of its steps): four positions recorded on stage become a
  figure around wherever the cue puts the spot. `Colour` is always absolute. Then ENG-16's clamp. Tests `fx_71_…`.
- **FX-72** **Recording steps** (Titan's *Add Frame*). `effect.steps {op: "add"}` takes the programmer's values and
  palette references of the targets on the attributes of the active attribute group (all of them with none chosen):
  with no current `Steps` entry being recorded it makes one on the targets (FX-14) and starts recording; else it adds
  a step at the end. Where the targets hold different raw values on an attribute, the step takes the first target's in
  selection order and warns once ("Steps hold one value per attribute: 101's Pan is used; use a palette for one per
  fixture"). While an entry records it does not act, so the operator sees the programmer's look. `op: "finish"` ends
  recording and starts its clock (FX-09); fewer than two steps is refused ("A step effect needs two steps"). `op:
  "update", index` replaces a step's values from the programmer as `add` takes them, `"insert", index` adds one before
  it, `"remove", index`, `"move", index, to`, and `"set", index, time | fade | ease` edit it; on a running entry they
  act from the next tick. Each op is an edit step (FX-20). The values the steps took stay in the programmer, so the
  next step is built from the last one. Tests `fx_72_…`.
- **FX-73** **Where steps live.** Recording a cue keeps a `Steps` entry with its steps (FX-21); an effect palette
  keeps it without members, so it runs on any selection (FX-22); `effect.apply {palette}` makes it on the targets. On
  a Go (FX-26, FX-65) two `Steps` entries pair: with the same steps the clock continues and the parameters fade; with
  different steps the output crossfades over the fade time. Cycles (FX-58), layers (FX-62), masters (FX-54..57) and
  Mask and Swop (FX-47, 48) apply unchanged. Tests `fx_73_…`.
- **FX-74** **Safety.** Per tick a step entry finds its step from the boundaries computed at edit time and allocates
  nothing (ENG-13); a step whose palette is gone keeps its last values (as FX-23); a show with a malformed step list
  is refused at load for that entry only, with a warning (FX-28). 500 members on a 32-step entry stay within a tick's
  budget (benchmark, `#[ignore]`). Tests `fx_74_…`.
- **FX-75** **Steps everywhere** (IPC, app, show, manual, run). The entries (FX-33) carry `steps` (per step: `time`,
  `fade`, `ease` and per attribute a value or `palette`) and `recording`; the catalogue lists `Steps` as a kind;
  `effect.steps` is new (FX-34, UNDO-04's table). In the app the Looks window has a **Step effect** tile that starts
  recording; while an entry records the Shapes softkeys show *Add step*, *Update step* and *Finish*, and the Effect
  editor shows a strip of the steps (a swatch for a colour step, a short value or the palette's name otherwise) where
  a tap selects one for *Time*, *Fade* and *Ease*, a drag reorders and a swipe removes. Show schema 23 (SHW-39). The
  manual's *Shapes and effects* page gains *Step effects*; `tests/manual/fx-steps.md` on Art-Net (Claude listens): a
  three-colour step chase with uneven times, four position steps from palettes played relative around a cue's
  position, a step changed while running, the effect saved as an effect palette and applied to other fixtures. Tests
  `fx_75_…` and `shw_39_…`.

### Spreads over the members (IDEA-33 part 6, P2-09; approved by owner 2026-12-08)
Until now only the phase differs between members: `spread` lays it over FX-07's positions, and every member runs the
same size at the same speed. grandMA3 lets each fixture's phaser have its own speed and phase, and its Phaser Editor
fans them over the selection (divide the speed by the fixtures, shift phases, align them on a grid). Titan keeps one
size and one speed per shape, but sets its *Beats per Cycle* from the spread (*Match to Spread*) or from the number of
key frames, and gives a shape an *Offset* so two shapes on the same attributes do not peak together. CMDMX takes the
part an operator reaches for: a size and a speed that run from the first position to the last, a cycle that matches
the spread or the steps, and layers that keep their offset. The ranges use FX-07's positions, so wings, groups, blocks
and flip shape them as they shape the phase, and no new curve is needed.
- **FX-76** **Size and speed over the members** (grandMA3's per-fixture phaser layers). An entry gains `size_to`
  (0–200 %, default 100 %) and `speed_to` (25–400 %, default 100 %): the factor at the last position, the first being
  100 %. With FX-07's position *k* of *N*, *f* = *k* / (*N* − 1) (0 when *N* is 1), the member's size is the entry's
  size (after its size source, the playback's *m* and its size options, FX-25, 46, 55) times lerp(1, `size_to`, *f*),
  and its rate is the entry's rate (FX-09) times lerp(1, `speed_to`, *f*). So 8 pars with a Dimmer wave, wings 2 and
  `size_to` 25 % run full at both ends and a quarter in the middle; with flip the other way round; groups 3 gives
  every third par the same size. The factors are computed with the positions (FX-07), never per tick (FX-13). A step
  effect (FX-69..71) takes both as any shape. The phase range stays `phase` and `spread` (FX-06..08): its first member
  at `phase`, its last at `phase` + `spread` · (*N* − 1) / *N*. Tests `fx_76_…`.
- **FX-77** **A clock per member** (amends FX-09..11, FX-58, 59). With `speed_to` at 100 % every member runs on the
  entry's clock as now. Otherwise each member keeps its own clock, made with the positions and advanced every tick by
  Δt times its own rate, so a change of `speed` or `speed_to` never jumps a member's phase; the members drift apart by
  design, as grandMA3's per-fixture speeds do. `effect.restart` sets every member's clock to 0; a tap's beat sync
  (FX-10) sets each to its own nearest whole beat; on a Go that continues the entry (FX-26) the member clocks continue
  and `size_to` and `speed_to` fade with size. With cycles (FX-58) each member counts against its own clock, and the
  entry is finished when every member is. Tests `fx_77_…`.
- **FX-78** **Beats from the spread or the steps** (Titan's *Match to Spread* and *Key Frame*). `beats` (FX-06) takes,
  besides its numbers, `Spread` and `Steps`. `Spread`: a cycle lasts *N* · 360° / `spread` beats, so the wave moves
  one position per beat whatever the selection: 8 pars at spread 360° → 8 beats, with wings 2 → 4 beats; at spread 0
  it runs as 1 beat and says so ("Spread is 0: Beats from spread runs as 1"). `Steps` (a `Steps` entry only): a cycle
  lasts Σ`time` beats (FX-70), so each step of weight 1 takes one beat. Both are recomputed when the members, the
  spread or the steps change, never per tick, and the speed sources (FX-09, 55) drive the beat as before. Tests
  `fx_78_…`.
- **FX-79** **Offset between layers** (Titan's *Offset*). CMDMX's `phase` (FX-06, 08) is Titan's Offset: a cyan and a
  magenta layer on the same pars, the second at `phase` 180°, never peak together, as long as their clocks run in
  step. So an entry applied with `stack: "Add"` (FX-64) starts its clock (or its member clocks, FX-77) at the clock of
  the entry it is stacked on (the top entry under it on its first member's first attribute) instead of at 0, when both
  have the same `beats`; else at 0 as FX-09 says. In a cue the entries start together (FX-24), as now. Tests
  `fx_79_…`.
- **FX-80** **Safety.** `size_to` and `speed_to` outside their ranges are refused with a warning and nothing changes
  (FX-06); member factors and clocks are made with the positions and allocate nothing per tick (ENG-13); a show with a
  malformed value loads that entry at the default with a warning (FX-28). 500 members with `speed_to` set stay within
  a tick's budget (benchmark, `#[ignore]`). Every older scenario gives its old bytes. Tests `fx_80_…`.
- **FX-81** **Spreads everywhere** (IPC, app, show, manual, run). The entries (FX-33) carry `size_to`, `speed_to` and
  `beats` as a number, `"Spread"` or `"Steps"`; `effect.set` takes them (FX-16, FX-20 undo). The effect wheels (FX-17)
  gain a third page with *Size →* and *Speed →*. In the Effect editor (FX-38) Size and Speed each get a **→** field
  for the value at the last position, the `beats` chips gain *Spread* and, on a step effect, *Steps*, and the strip
  under Spread (FX-42) draws each member's dot at its own size. Recording keeps the keys (FX-21, 22, 65, 73). Show
  schema 24 (SHW-40). The manual's *Shapes and effects* page gains *Spreads*; `tests/manual/fx-spreads.md` on Art-Net
  (Claude listens): a Dimmer wave with wings 2 and `size_to` 25 %, a `Circle` on spots with `speed_to` 200 % and a
  Restart, a chase on *Beats: Spread* over 8 and then 4 pars, and a cyan and a magenta layer at `phase` 180°. Tests
  `fx_81_…` and `shw_40_…`.

### Pixel effects (IDEA-33 part 7, P2-10; approved by owner 2026-12-09)
Every shape so far runs through the members by their order; a pixel effect runs over the rig by where it hangs.
Titan's Pixel Mapper draws shapes, text, scribbles and images with motion onto a group's own layout of fixtures and
cells, in up to four layers. grandMA3 plays a bitmap (an image, a video, NDI) onto a canvas over the selection grid
and maps it to any attribute, colour and dimmer first. Both sample a 2D picture at each fixture or cell. CMDMX takes
that core (ADR-014): a pixel effect is one more shape kind, `Map`, whose source is a picture sampled at its members'
places on the plan (`plan.md`), so speed sources, masters, cycles, layers, cues, effect palettes and Mask and Swop
work on it as on any shape. A picture is a source behind one interface, so a video stream (IDEA-58) is later one more
source.
- **FX-82** **The map shape.** An entry of kind `Map` has a `source` (FX-84) and an `output` (FX-85). Its members are
  the targets; a target fixture with cells (LIB-07) takes part as its cells, each a member at its own place (PLN-27),
  and a cell item (PRG-46) as that cell. Each member's **canvas point** (*u*, *v*) is its place's (x, y) scaled into
  the members' bounding box: the box's longer side runs 0 to 1, the shorter side is centred and keeps its aspect, *u*
  left to right as the audience sees it and *v* front to back; a single member, or members on one spot, sit at (½, ½).
  A member without a place (PLN-01) takes no part: the effect leaves it at its base, and the entry says so once ("3
  fixtures have no place on the plan"). The canvas points are computed when the members or their places change, never
  per tick (FX-13). FX-07's positions, `spread`, `wings`, `groups`, `blocks`, `flip`, `phase`, `size_to` and
  `speed_to` do not apply to a `Map` entry; its members share the entry's clock. Tests `fx_82_…`.
- **FX-83** **Moving the picture.** The source is drawn on the canvas turned by `angle` (0–360°, default 0, clockwise
  as seen from above), scaled by `zoom` (10–1000 %, default 100 %) around `centre` (*u*, *v* each 0–1, default ½, ½).
  The entry's clock (FX-09, every speed source) moves it: θ_total advances the source by one repeat per cycle as FX-84
  says, and `direction` (`Forward`, `Backward`, `Bounce`, FX-08) runs it either way or there and back. Cycles (FX-58)
  count θ_total. Tests `fx_83_…`.
- **FX-84** **Sources.** Each gives a colour *e* (linear target RGB, PBK-15) at a canvas point and θ:
  - `Linear`: bands across the canvas at right angles to `angle`, through the `colours` list (2–8 values or colour
    palette references, as ColourMix, FX-03) with its `crossfade`, `repeat` (1–16, default 1) times over the canvas,
    sliding one repeat per cycle. A rainbow wipe, a two-colour split, bars.
  - `Radial`: the same bands as rings out from `centre`, moving outwards (`Forward`) or inwards. Ripples.
  - `Sweep`: the bands around `centre` by angle, turning once per cycle. A radar, a pinwheel.
  - `Noise`: smooth value noise from a fixed seed, mapped through the `colours` list, drifting at the cycle's pace;
    `zoom` sets its grain. Plasma, water, fire with the right colours.
  - `Text`: `text` (1–64 characters, the built-in 5×7 font, letters A–Z, digits and common signs) in the first colour
    on the second, scrolling across the canvas along `angle`, once per cycle.
  - `Image`: an image of the show (FX-86), scaled to fit the canvas (`zoom` 100 %), sliding one image width per cycle
    along `angle`; `repeat` tiles it.
  The same inputs give the same colour (FX-12): no source reads the system clock or a random generator per tick.
  Tests `fx_84_…`.
- **FX-85** **Output.** `output` is `Colour`, `Dimmer` or `Both`. `Colour`: the member's colour is lerp(base, *e*,
  size), as FX-05 does for a colour shape. `Dimmer`: the member's Dimmer (a cell's own or virtual Dimmer, PRG-46) is
  `top` − size · (1 − *l*), *l* the brightness of *e* (the highest of its components), as an absolute wave. `Both`
  does both. Default: `Colour` when every member has a colour, else `Dimmer`; a member without the attribute the
  output needs takes no part. As every absolute `Htp` entry, a playback's `Dimmer` output takes the place of its own
  level (FX-25, 63). Then ENG-16's clamp. Tests `fx_85_…`.
- **FX-86** **Images in the show.** `image.import {path}` (daemon) reads a PNG or JPEG of at most 4 MB, scales it down
  to at most 256 × 256 pixels with its aspect, and stores it in the show as an image `{id, name, width, height}` with
  its pixels; a larger or unreadable file is refused with a warning and nothing changes. `image.rename` and
  `image.remove` (refused while an entry, cue or palette uses it, naming the first). Images save with the show
  (SHW-41) and are part of undo (FX-20). An entry whose image is gone shows black and warns once (FX-23). Tests
  `fx_86_…`.
- **FX-87** **Where maps live.** Recording keeps a `Map` entry with its source and parameters (FX-21); an effect
  palette keeps it without members, so it runs on any placed selection (FX-22). On a Go (FX-26, 65) two `Map` entries
  pair when their source kind is the same: the clock continues and `angle`, `zoom`, `centre`, `size` and the colours
  fade; else the output crossfades. Layers (FX-62): a `Map` entry with `stack: "Add"` on `Colour` gives its own
  colour, as an absolute layer does. Masters, cycles, Mask and Swop apply unchanged. Tests `fx_87_…`.
- **FX-88** **The looks.** FX-30's table gains a group **Pixel**, after *Beam*, with these looks: *Rainbow wipe*
  (`Linear`, the six hue colours, crossfade 100 %, 15 BPM), *Ripple* (`Radial`, two colours from the base and white,
  repeat 2, 20 BPM), *Radar* (`Sweep`, white on black, crossfade 30 %, 20 BPM), *Plasma* (`Noise`, blue, cyan and
  magenta, 6 BPM) and *Split* (`Linear`, two colours, crossfade 0 %, 0 BPM: a still split the operator turns with
  `angle`). A pixel look is offered when two or more targets have a place (FX-31). Tests `fx_88_…`.
- **FX-89** **Safety.** Per tick a `Map` entry samples its source at the canvas points made at edit time and allocates
  nothing (ENG-13); a member whose place changes is resampled from the next tick; a malformed map or image in a show
  is refused at load for that entry or image only, with a warning (FX-28). 2000 cells on a `Noise` map stay within a
  tick's budget (benchmark, `#[ignore]`). Every older scenario gives its old bytes. Tests `fx_89_…`.
- **FX-90** **Pixel effects everywhere** (IPC, app, show, manual, run). The entries (FX-33) carry `map` (`source`,
  `output`, `angle`, `zoom`, `centre`, `repeat`, `colours`, `crossfade`, `text`, `image`, and `points`: each member's
  canvas point `[u, v]` in member order, `null` for a member without a place; amended by owner 2026-12-09, PIX-03) and
  `unplaced` (the count of members without a place); the catalogue lists the sources and the Pixel looks; the snapshot and deltas carry
  `images` (`id`, `name`, `width`, `height`, a 64 × 64 thumbnail); `effect.set` takes the map's keys; `image.import`,
  `rename` and `remove` are new (FX-34, UNDO-04's table). In the app the Looks window shows the **Pixel** group; the
  Effect editor for a `Map` entry shows **Source** (with the image picker, where a thumbnail's *Remove* sends `image.remove`, and *Import…*, or the text field),
  **Output**, Size and Speed as for any shape, then **Angle**, **Zoom**, **Repeat** and the colour list, and under
  them a small canvas with a dot per member at its canvas point, where a drag sets `centre`; the Plan view (PLN-10)
  shows the effect live on the rig, the cells at their places. Show schema 25 (SHW-41). The manual's *Shapes and
  effects* page gains *Pixel effects*; `tests/manual/fx-pixel.md` on Art-Net (Claude listens): a rainbow wipe over
  pars placed in a row turned to 90°, a ripple over a grid, a bar's cells in a sweep, text scrolling over a grid of
  cells, an imported image, and a pixel look saved as an effect palette and applied to fixtures placed elsewhere.
  Tests `fx_90_…` and `shw_41_…`.

### Blending layers and wheels per kind (IDEA-59, IDEA-60, P2-11; approved by owner 2026-12-09)
Two things the runs of parts 6 and 7 found. A colour layer on top of another hides it (FX-62: an absolute entry gives
its own value), so a cyan and a magenta layer half a cycle apart show only magenta. And the effect wheels (FX-17) keep
spread, phase and wings when the current entry is a pixel effect that uses none of them. Titan combines its
pixel-mapper layers by opacity and grandMA3 phasers on the same attribute by priority; neither offers what an operator
reaches for here, so CMDMX takes the four blends of any picture tool: over, add, the highest, multiply.
- **FX-91** *(on a playback's dimmer *Multiply* is a dip: FX-105)* **Blend** (amends FX-62; IDEA-59). An entry gains `blend`: `Over` (default), `Add`, `Max` or `Multiply`.
  It says how an absolute entry acts on the value below it in the stack (FX-62), the base for the lowest. With *v* the
  value below and *x* the entry's own output scaled by its size (for a scalar wave size · *w*, for a colour shape or a
  map size · *e* per component in linear target RGB, PBK-15): `Over` is FX-05 as now; `Add` gives *v* + *x*; `Max` the
  higher of *v* and *x* per component; `Multiply` *v* · (1 − size + *x*), so size 0 leaves *v* and size 100 % scales
  it by the shape. Then ENG-16's clamp. `blend` other than `Over` is refused with a warning on a relative entry ("A
  relative effect already adds") and on a path ("Blend works on single values and colours"); a playback's absolute
  entry on an `Htp` attribute takes the place of its level as FX-25 and FX-63 say, and its blend has no effect. Pars
  201–208, a `ColourMix` cyan and black (crossfade 100 %) below and a `ColourMix` magenta and black with `stack:
  "Add"`, `blend: "Add"` and `phase` 180° on top → each par runs cyan, through white where both are up, to magenta. A
  `Multiply` dimmer wave over a cue's intensities dims them by the wave. Tests `fx_91_…`.
- **FX-92** **Blend everywhere** (IPC, app, show). The entries (FX-33) carry `blend`; `effect.set {param: "blend"}`
  sets it (FX-16, an undo step FX-20); recording keeps it (FX-21, 22, 65); on a Go a changed blend changes at once
  (FX-26). In the Effect editor (FX-38) the **Stack** row gains the chips *Over*, *Add*, *Max* and *Multiply*, shown
  for an absolute entry that is not a path. Show schema 26 (SHW-42). Tests `fx_92_…` and `shw_42_…`.
- **FX-93** **Wheels follow the entry** (amends FX-17 and FX-81; IDEA-60). The engine builds the effect wheels from
  the current entry: a wheel whose parameter the entry does not use (FX-38's rule for the editor) is left out and the
  next closes up. For a `Map` entry the pages are Size, Speed, Angle, Zoom; then Repeat, Crossfade, Top (with a
  `Dimmer` output) and Beats; Angle turns endlessly (350° + 15° → 5°). Step sizes per `Coarse` step: angle 15°, zoom
  10 %, repeat 1, crossfade 5 %. The other kinds keep FX-17's layout with FX-81's third page, less what they do not
  use. `wheels` in engine state carries the layout, so the screen, the BCF2000 and OSC show it alike. Tests `fx_93_…`.
- **FX-94** **The manual and a run.** The manual's *Layers* section gains *Blend*, and its *Pixel effects* section the
  map's wheels; `tests/manual/fx-blend.md` on Art-Net (Claude listens): the cyan and magenta layers of FX-91 with
  `Add`, then `Max`; a `Multiply` dimmer wave over a cue; a *Ripple* map added over a colour wash with `Add`; and a
  map's Angle turned past 360° on the wheels. Tests: the run file.

### An Effect window that explains itself (IDEA-99, P1-49)
Research: `docs/research/fx-layout.md`. Borrowed: the few big controls first from Titan and MagicQ's simple view, the
moving path with a dot per fixture from QLC+ and grandMA3, controls that change with the choice from grandMA3, a round
in seconds from QLC+. The engine's effects do not change; the window shows and sends what it did, in another order.
**IDEA-98** (playbacks on buttons) later adds its target to FX-103's row; it is not specified here.
- **FX-95** **The window and its place** (amends FX-36, FX-38 and `ui.md` UI-08). The Shapes workspace has three
  windows: **Looks** and **Fixtures** on the left as now, **Effect** over the whole right half. From top to bottom: the
  title, the running effects (FX-96), the drawing (FX-97), the three controls (FX-99), the *Follows* line (FX-101), the
  tabs with the open tab's content (FX-102), and *Goes to* (FX-103). Only the open tab's content scrolls; everything
  else is always in view. At UI-01's smallest window (1280 × 800 pt) the drawing keeps at least 90 pt of height and the
  tab's content 72 pt; in a higher window both grow, the drawing to at most 40 % of the window's height. With no effect
  in the programmer the window says only "Tap a look to start an effect". Checked by hand at 1280 × 800 and full screen.
- **FX-96** **The running effects** (replaces the Effects window of FX-39; amends FX-61, 68, 75). One row of chips above
  the drawing, one per programmer entry, the top layer first: look name, **+** on an adding layer, **REC** while it
  records, the count of a finished one, which is dimmed. A tap makes it current (FX-18); its **×** removes that entry
  only (`effect.remove`); the row scrolls sideways when it is full. The effect palettes move to the Looks window, whose
  switch becomes *Looks | Shapes | Palettes*. The softkeys Stop FX, Restart, Tap and Record stay as FX-39 has them.
- **FX-97** **The drawing** (replaces the strip of FX-42 and the canvas of FX-90). It shows the current entry as large
  as its place allows, with a dot per member; more than 64 members show 64, evenly picked. A **path**: its outline, each
  dot at its member's phase (FX-08). A **wave**: one cycle, the dots on the curve. A **colour**: the band of its
  colours, the dots along it. **Steps**: a block per step as wide as its time (FX-70), with its swatch, value or palette
  name, the dots running over them; a tap picks the step that the Shape tab edits. A **pixel effect** (`Map`): the
  canvas of FX-90, each dot at its place on the plan in the live colour its lamp gives, as the Plan draws it; a drag
  sets `centre`. A dot's size follows FX-81. The warnings of FX-42, FX-78 and FX-90 stand in the drawing, in amber.
- **FX-98** **It moves** (amends FX-41). The dots move at the effect's speed, in its direction, there and back on
  `Bounce`, and stand still at speed 0, while it records and once it is finished. The motion shows shape, order and
  speed, not the moment: the dots need not be where the lamps are, as the clock is not sent (FX-33); the manual says so.
  Where a form is random the dots move over its still. With macOS's *Reduce motion* they stand still at their offsets.
  The motion runs on layers through Core Animation without a SwiftUI update per frame (UI-71), and a hidden workspace or
  a covered window runs none (UI-81). `scripts/app-cpu.sh` gains `--effect` (Shapes open, a circle and a dimmer wave on
  30 fixtures): the app stays within UI-70's 15 %, and within 2 points of the same rig with *Reduce motion* on.
- **FX-99** **Three controls** (amends FX-38, FX-60, FX-81). **Speed** with *Tap*, **Size** and **Spread**, each a
  slider with a number field; a pixel effect has **Angle** in place of Spread, as it has no spread (FX-82). A number
  field sends on Return and when it is left with a changed value, and goes back on Esc (UI-44); this takes the Shapes
  part of FIX-173. For a **path**, Speed reads as seconds a round with the BPM beside it ("20 s a round · 3 BPM"), and a
  number typed is seconds; for every other shape as BPM with the seconds of a cycle beside it. Speed 0 reads *stopped*,
  and typing 0 stops either kind. The seconds are the engine's (FX-104) and count `beats` and the master that is
  followed.
- **FX-100** **The sliders' travel** (replaces FIX-193). With *x* from 0 (left) to 1: a path gives 0.25 · 240^*x* rounds
  a minute, so 0.25 (four minutes) at the left, 15.5 s half way and 1 s at the right end; its first hundredth is
  *stopped*. Every other shape gives 600 · *x*³ BPM: 9.4 at a quarter, 75 half way, 253 at three quarters. A speed
  outside a slider's travel puts the knob at the nearest end and is kept until the knob is moved. Only the place of the
  knob is the app's.
- **FX-101** **The *Follows* line** (replaces the rows of source chips; amends FX-38, FX-60; replaces the app's part of
  FIX-194). One line, "Follows: own tempo · own size", with the master's name and tempo or level when one is followed
  ("Follows: BPM 1, Drums, 96 BPM · Size 2, 50 %"). A tap opens a list in place of the tab content: *own tempo*, BPM
  1–8, Rate 1–4, then *own size*, Size 1–4, and *Beats* (FX-06, FX-78). Masters that exist come first with name and
  value; the others are greyed, and can be chosen. While the entry follows a BPM master that exists, the Speed slider
  and field are grey, show that master's tempo and say "follows BPM 1", and so does the Speed wheel, which then does
  nothing (amends FX-17), so no speed changes unseen; Tap taps the master (FX-10). On *Rate n*, on a master that is not
  there and on a Size master the entry's own value still counts, so its control stays live. A missing master reads "BPM
  3, not there: own tempo".
- **FX-102** **Three tabs** (replaces *More* of FX-38, 61, 68, 75, 81, 90, 92). No control the shape does not use is
  shown, and an empty tab is greyed. The open tab is kept as UI-94 keeps a window's state.

  | Kind | Spread | Shape | Advanced |
  |---|---|---|---|
  | Wave, path, colour | 0°, 90°, 180°, 360°, Direction, Wings, Every n (`groups`), Blocks, Flip, Order, Size →, Speed → | the other forms of its kind (FX-53), Width, Crossfade, the colours | Phase, Mode, Top, Cycles, Stack, Blend |
  | Steps | the same | the picked step's Time, Fade and Ease, move, insert, remove (FX-75) | the same |
  | Pixel effect | Direction | Source with its text or images, Output, Zoom, Repeat, Crossfade, the colours | Top, Cycles, Stack, Blend |

  While a step effect records, the Shape tab opens by itself, once, and the softkeys are FX-75's.
- **FX-103** **Goes to** (new). At the bottom of the window: **Playback**, **Cue**, **Palette**. Each arms the Record
  that is there already (UI-18), with its mask and options, and the message zone says what to tap: "Tap an empty fader",
  "Tap the fader of a cue list", "Tap an empty palette". *Palette* shows the Groups + Palettes workspace and comes back
  to Shapes when the palette is stored or Record is cancelled. The armed button is lit, and a second tap on it cancels.
  The three are greyed while a step effect records and in an app that may not record. What is recorded, and what the
  programmer keeps, is as Record does it (FX-21, FX-22).
- **FX-104** **On the wire, the manual and the run.** The entries (FX-33) gain `round_s`: the seconds of one cycle at
  the effective speed, `beats` and master included, `null` when stopped; a followed master's change of tempo sends it.
  `effect.set {param: "round_s", value}` (0 to 86 400, 0 stops) sets the `bpm` that makes `round_s` read that value
  back, `beats` and a Rate master included; it is one undo step that coalesces as `bpm` does (FX-20). It is refused when
  that `bpm` is over 600 (FX-06: "The fastest here is 0.1 s a round"), with a Rate master at 0 ("Rate 1 stands at 0")
  and while the entry follows a BPM master that exists. No show schema change. The manual's *Shapes and effects* page is
  rewritten to this order with new pictures, and its part on speed names a BPM master's *Fader maximum* for slow movers.
  `tests/manual/fx-window.md` (Claude drives, on Art-Net): a circle at 20 s a round typed and by slider, a chase on a
  BPM master, a step effect recorded, a pixel effect turned, each of the three *Goes to*, all at 1280 × 800. Tests
  `fx_104_…`: a round at `beats` 1 and 4, on a BPM master, on a Rate master at 50 % (typed and read back the same) and
  at 0, at 0 s, over the limit, one undo.

### Effects that dip (IDEA-100, P1-49)
Research, with what the engine does today: `docs/research/fx-dip.md`. A look at full on one fader hides a dimmer effect
on another, as the highest level wins (FX-25, FX-63); a relative one shows half its wave there and lights lamps that
were dark. A **dip** only takes light away: MagicQ's *Minus*, sized by the fader as in Titan and Eos, the lowest winning
as with Onyx's inhibitive submasters. Titan has no switch for it: its relative shapes swing both ways, and only an
edited shape file subtracts.
- **FX-105** **What a dip is** (amends FX-25, FX-63, FX-91 and ENG-16). An entry of a playback that is `Absolute`, has
  blend `Multiply` and drives `Htp` attributes only is a dip: it proposes no level, and the playback's own level, if it
  has one, merges as any. After the merge of the playbacks and their shapes (FX-63), before the stack of FX-62, the
  zones and the masters (ENG-14), the intensity is multiplied by the dip's factor *d* = 1 − *m* · *s* · (1 − *w*),
  limited to 0–1: *w* the shape's output (a map's brightness, a step's value), *s* its size with its sources (FX-55, 56,
  76), *m* the playback's level (FX-107). So *d* is never above 1: a dip never lifts anything, and a lamp nobody lights
  stays dark. `top` has no part in it. A `Sine` of size 100 % at full over a look at 80 % runs 0–80 %; of size 50 %,
  40–80 %. A member that is out of its cycles (FX-58) is not dipped. `Add` and `Max` stay without effect on such an
  entry. An entry that drives other attributes too (a map on `Both`, steps with a colour) is never a dip: it stays as
  FX-91 has it, its blend counting for the colour. A dimmer effect with `Multiply` in the programmer dims what is under
  it, held values included (FX-91), and does not change; it works on top of the dips of the faders. Record leaves it in
  the programmer, so a recorded dip shows alone after a Clear, as any recorded effect does. Tests `fx_105_…`, scenario
  `FX-105-*.json`.
- **FX-106** **What it reaches, and several at once.** A dip acts on the levels of its own priority and of lower ones;
  a look of higher priority is not dipped (ENG-03) and hides the dipped light as far as it covers (ENG-28, ENG-32). A value in the programmer or a located one
  wins at Programmer priority, so it is not dipped by a playback below *VeryHigh*: what the operator holds by hand stays
  lit, and a lamp taken in hand during a dip goes to the level of the hand at once. What is on its way out is dipped as it was
  before: a value that a timed Clear fades out (ENG-10) by a *VeryHigh* dip only, a look that was let go (ENG-30) by the dips that reach its priority. Where
  several dips act on one lamp the lowest factor counts, not their product: two of 50 % give 50 %. Highlight is not
  dipped (PRG-26). Mask Shapes and Swop stop a dip as any shape (FX-47, 48); Shape behaviour does not concern it
  (FX-66). Tests `fx_106_…`: each priority, a programmer value, a timed Clear, two dips, a mask.
- **FX-107** **The fader is the depth** (amends FX-46). *m* is the playback's intensity master, fade-in, fade-out, Flash
  and a timeline's fader included, whatever *Shape size* says: at 0 nothing is dipped, at 100 % the full dip. So a fader
  that is opened or closed never makes the light jump. Swop on a playback that *only dips* (its current cue holds or
  tracks, CUE-50, a dip and no intensity or other dimmer effect) acts as Flash (amends PBK-27), since silencing the rest
  would leave nothing to dip and black out the rig. Tests `fx_107_…`: the output at fader 0, 1, 50 and 100 %, `Fixed`, a
  fade-in, Flash, Swop.
- **FX-108** **Letting go** (amends FX-24, FX-26, FX-92, PBK-47). A dip that is released (PBK-22, 23, 52, CUE-17) runs
  on while *m* falls evenly from its value then to 0 over the release time, so the light comes back in that time and not
  at once; fired again meanwhile, it keeps its clock and its depth is the greater of the fall and the new *m*. Every other
  effect, on an intensity, a movement or a colour, runs on, shrinks and keeps its clock in the same way (owner, 2026-12-31, FIX-307): a circle
  let go over 4 s is half as wide after 2 s, and an effect below comes back in that measure (FX-62). Fired again meanwhile it runs beside
  the one on its way out (ENG-30), so with a fade in of 0 an `Add` layer counts double at first (FIX-308). The Titan manual pages we read do not say what shapes do on a release: our own choice. A look and a dip let go together each go by themselves
  (ENG-30), so let go in the dark moment of the wave the light swells once before it goes: a look at full with a dip of 5 s a wave, let go over 10 s
  at the bottom, beside a look at 40 % of the same priority → 0, 37, 74, 65, 36, 25, 40 % at 0, 1, 2, 3, 4, 5, 10 s. A kill by the fader has no dip left. A playback
  group (PBK-25) ends it as it ends an intensity: over `fade_out` in fader mode 1, else at once. On a Go a dip fades in
  and out over the Dimmer's fade time; a dip and an entry that is none do not pair, but crossfade. Tests `fx_108_…`, and
  scenarios `FX-108-*.json`: a dip released over 2 s over a standing look; look and dip released together at the bottom
  and half way up the wave, with 2 s for both, and with 5 s and 0 s; one cue that holds both; a dip fired again 0.4 s
  into a release of 4 s; a list from a dip to none.
- **FX-109** **What ends it at once.** The fader to 0 (in fader mode 1 over its fade-out), Flash let go, Swop on another
  playback, a programmer or located value on the lamps, or a look of higher priority that covers at once; one that fades
  in hides it as far as it covers, without a jump (ENG-32). One that was released before goes by itself: the fader of its
  playback, fired again, does not end it (ENG-30). Group masters, the Grand Master
  and DBO work after the dip (GRM-06, PBK-30): a *Limit* stays a limit, an *HTP* master lifts a dipped lamp to its
  level, and blackout is black. A lamp dipped to 0 does not count as dark for Move In Dark (CUE-76), so no mover travels
  in a dip's dark moment. Tests `fx_109_…`: each of these, GM 50 %, DBO, each group master mode.
- **FX-110** **It shows why the stage is dark** (amends ENG-25, FX-42, PBK-37). `explain` names the dip that acted, with
  its playback and *d*. The live state of a playback carries `dips`: true while it is on with *m* above 0 and its
  current cue holds or tracks a dip, and while that dip fades out; its strip then says **DIPS** in amber, and so do its
  row in Active playbacks and its tile in Easy (EZY-09). The snapshot's stored part carries `holds_dip`, so a dip's
  strip shows a ▼ when it is off. In the programmer a dip with nothing to dim says "No light here to dip: bring up a
  look first", from the entry's `dark` flag, which for a dip is true when its first member's intensity under it is 0.
  Tests `fx_110_…`.
- **FX-111** **Choosing it.** In the drawing's corner a dimmer effect has the switch **Adds light | Dips light**; every
  look starts on *Adds*, as now. It sends `effect.set {param: "light", value: "Adds" | "Dips"}`: `Dips` sets `mode`
  Absolute and `blend` Multiply, `Adds` sets `mode` Absolute and `blend` Over, one undo step (FX-20); the entries
  (FX-33) carry `light`, `null` for an entry that cannot be one, and `Other` with another blend or mode, where neither
  side is lit. On an entry that cannot be a dip it is refused. An entry that drives other attributes too does not have
  it (FX-105); a pixel effect has it with output `Dimmer`. For a dip the wave is drawn as light taken from a full field,
  Size reads "60 % · down to 40 %", and *Top* and *Mode* are not shown. Tests `fx_111_…`.
- **FX-112** **The show, the assistant, the manual and the run.** Show schema: SHW-54. A second Mac and a control surface need nothing of their own: a dip is a playback like any.
  In a `solo` section of Easy (EZY-06) a tap on a playback that only dips (FX-107) leaves the others up, since the look
  it dips may be among them; a tap on a look there still sets the dip to 0. The manual's *Shapes and effects* page gains
  *Effects that dip*, with what ends one, and says that a relative dimmer effect also lights dark lamps.
  `tests/manual/fx-dip.md` on Art-Net (Claude listens): a look at full with a dipping wave on another fader moved slowly
  from 0 to full and back, a release over 2 s, a lamp the look does not light, a programmer value held in it, a second
  dip, DBO, and a show saved with 0.14.0. Every older scenario gives its old bytes.

## Scenario test format
Scenario files `tests/scenarios/FX-nn-*.json` (format of `engine-merge.md`) gain an `effect`
action (`apply`, `set`, `stop`, `restart`, `tap` with the IPC arguments) and sample frames at
given tick timestamps. Shape functions and positions (FX-01..08) are unit tests in
`cmdmx-core::effect` named `fx_nn_…`.

## Out of scope (later ideas)
- User shape files (importing and exporting step effects), a free curve editor, steps holding a value per fixture.
- A limit on layers; blends beyond Over, Add, Max and Multiply (screen, difference), and opacity per layer.
- A range over the members for fade, width or top, curves of their own for ranges, grandMA3's Phaser Editor with a dot
  per fixture, and alignment on a 2D grid (needs IDEA-25).
- Size masters per group (a master that scales the shapes of one group's fixtures, IDEA-33 part 2), Titan's Rate Grand
  Master and *LocalClock* speed source.
- Effect direction from a 2D layout for shapes that run by order. Video and NDI as a pixel source (IDEA-58), Titan's
  pixel elements, spawning and scribbles, mapping a picture to Pan or Tilt. Random member order is FX-45 and PRG-72
  (IDEA-15). The FX engine's next steps: IDEA-33.
- Ableton Link / MIDI clock as tempo source (IDEA-16); it plugs in as a BPM master source.
- Gobo / prism / shutter "effects": these are fixture macros on FX-group channels (ordinary values).
- Cycle counts on a chase (a chase stopping after *n* rounds); a one-shot fading out instead of ending at its base.
- Forms beyond FX-49..52 (IDEA-33 part 1): user curves and key frames are IDEA-33 part 5.

## Questions for the owner (P2-11: blending layers and wheels per kind)
FX-91..94 above and SHW-42. Each has a recommendation; no ADR, as an entry only gains a key.
1. **Four blends** per entry, `Over` (as now), `Add`, `Max` and `Multiply`, on every absolute entry, not only colour.
   *Recommended: these four.*
2. **Blend acts on the value below**, the base for the lowest entry, so a `Multiply` dimmer wave can dim a cue's look.
   *Recommended: yes.*
3. **Not on relative entries and paths**, which already add or have no sensible sum; a playback's own dimmer shape
   keeps FX-63. *Recommended: this.*
4. **`ColourMix` in *Rel* stays as it is** (its colours are its own): the blend is the way to mix colour layers.
   *Recommended: this.*
5. **Wheels follow the entry**: a wheel the entry does not use is left out; a map gets Size, Speed, Angle, Zoom, then
   Repeat, Crossfade, Top and Beats, Angle turning endlessly. *Recommended: this.*
6. **Builds**: BLN-01 + BLN-02 + BLN-03 in one build (blend and schema 26 in core and daemon; the wheels in core and
   daemon; the app, the manual and the run), each S. *Recommended: this.*

## Questions for the owner (P2-10: pixel effects)
FX-82..90 above, ADR-014, `plan.md` PLN-27 and SHW-41. Each has a recommendation.
1. **A pixel effect is a shape kind**, `Map`, sampled at the members' places on the plan, so speed, masters, cycles,
   layers, cues and effect palettes work on it; no separate pixel-mapper layout per group as Titan has. *Recommended:
   yes.*
2. **The canvas** is the members' bounding box on the plan, its aspect kept, so the same look fits a row of pars and a
   grid of bars. *Recommended: this.*
3. **Cells** lie in a line through their fixture's place, turned with it, at a `cell_pitch` per fixture (default
   0.1 m); a whole fixture with cells is mapped per cell. *Recommended: this.*
4. **Sources in this part**: `Linear`, `Radial` and `Sweep` bands over a colour list, `Noise`, `Text` in a built-in
   font and `Image` (PNG or JPEG imported into the show, at most 256 × 256). Video and NDI wait for IDEA-58.
   *Recommended: these.*
5. **Output**: colour, dimmer from brightness, or both; colour by default where every member has one. *Recommended:
   this.*
6. **Motion by the entry's clock**: one repeat per cycle, with every speed source; spread, wings, groups, blocks,
   phase and the spreads of part 6 do not apply to a map. *Recommended: this.*
7. **Members without a place** stay at their base and the entry says how many. *Recommended: this.*
8. **Five Pixel looks**: Rainbow wipe, Ripple, Radar, Plasma and Split. *Recommended: these.*
9. **Left out**: Titan's elements, spawning and scribbles, layers inside one effect (layers are FX-62's), mapping to
   other attributes such as Pan (grandMA3's bitmap channels), video and NDI (IDEA-58), several canvases per show, a
   colour per cell recorded as a value. *Recommended: leave out.*
10. **Builds**: PIX-01 + PIX-02 (the map shape, its sources and cells in core, then text, images and the IPC in core
    and daemon; PIX-01 is the one M); PIX-03 alone (the app, the manual and the run, M). *Recommended: this.*

## Questions for the owner (P2-09: spreads)
FX-76..81 above and SHW-40. Each has a recommendation; no ADR, as nothing structural changes (an entry gains keys).
1. **Ranges over the positions**: size and speed run from 100 % at the first position to a factor at the last, over
   FX-07's positions, so wings, groups, blocks and flip shape them as they shape the phase; no curve of their own.
   *Recommended: this.*
2. **Which ranges**: size and speed. The phase range is already `phase` plus `spread`; a fade, width or top per member
   stays out. *Recommended: size and speed.*
3. **Speed per member drifts**: members with their own speed run apart until a Restart or a new cue, as grandMA3's do.
   *Recommended: yes.*
4. **Beats from the spread or the steps** (Titan's *Match to Spread* and *Key Frame*), kept live as the selection
   changes. *Recommended: both, live.*
5. **Titan's Offset is `phase`**, and a layer added in the programmer joins the clock of the entry under it, so an
   offset of 180° holds without a Restart. *Recommended: this.*
6. **Left out**: a range per step or per member for fade, width and top, curves of their own for the ranges, the
   grandMA3 Phaser Editor with a dot per fixture to drag, and alignment on a 2D grid (needs IDEA-25). *Recommended: leave out.*
7. **Builds**: SPR-01 alone (core, show and daemon, M), then SPR-02 alone (the app, the manual and the run, S).
   *Recommended: this.*

## Questions for the owner (P2-06: FX masters and cycles)
FX-54..61 above and `cuelists.md` CUE-80/81. Each has a recommendation.
1. **Size masters 1–4** as Titan, as a new master kind beside BPM 1–8 and Rate 1–4. *Recommended: yes.*
2. **Where the masters are chosen**: each entry gets a size source next to its speed source (as speed works now, so a
   busked effect can follow a master too), and a playback can choose both for all its cues (Titan's Effects tab).
   *Recommended: both.*
3. **A new size master starts full and keeps its level in the show**, as group masters do, so opening a show never
   shrinks the shapes (a Rate master's level is live, as every fader's is). *Recommended: as group masters.*
4. **Speed on the fader**: off, up to the recorded speed, or up to twice it (Titan's multiplier above the programmed
   speed). *Recommended: these three.*
5. **Cycles roll through the members**: with a spread, each fixture starts its cycles in turn, so one wave runs through
   the rig once; the other way stops all of them at the same moment, cutting into most mid-wave. *Recommended: in turn.*
6. **The end of a one-shot**: the attribute goes back to its base at once, as when an effect stops; the other way holds
   the last value. *Recommended: back to the base.*
7. **One-shot chase**: a new loop choice *Release after one round*, and Go on a *Stop on final step* chase that has
   ended starts it again. *Recommended: both.*
8. **Effects on chase steps** run per step already; CUE-81 writes that down with the step's crossfade and tests it.
   *Recommended: keep it as it works.*
9. **Builds**, masters first: FXM-01 + FXM-02 + FXM-03, then CYC-01 + CYC-02 + CYC-03; the schema numbers (SHW-36 20,
   SHW-37 21) follow that order. *Recommended: this order*, as masters are what a service uses every week.

## Owner decisions (P2-07, approved 2026-12-08: "Akkoord, alles")
All eight questions as recommended: each entry replaces by default and adds when asked; an *Add layer* switch in the
Looks window and *Stack* in the editor; dimmer shapes of several playbacks merge as intensities; an absolute layer on
top gives its own value; on a Go layers pair by shape in list order, and a later cue's added layer runs on top of a
tracked effect; Titan's Shape behaviour per playback, Overlay by default; Offset, From/To layers, other ways to combine
and a layer limit left out; the builds LAY-01 + LAY-02 + LAY-03, then LAY-04. Owner decision 2 of 2026-10-29 (one
effect per attribute) is amended by ADR-012.

## Owner decisions (P2-11, approved 2026-12-09: "Akkoord, alles")
All six questions as recommended: four blends, Over, Add, Max and Multiply, on every absolute entry; a blend acts on the
value below, the base for the lowest; not on relative entries and paths, and a playback's own dimmer shape keeps FX-63;
`ColourMix` in *Rel* stays as it is; the wheels follow the entry, a map's with an endless Angle; one build, BLN-01 +
BLN-02 + BLN-03.

## Owner decisions (P2-10, approved 2026-12-09: "Akkoord, alles")
All ten questions as recommended: a pixel effect is the shape kind `Map`, sampled at the members' places on the plan
(ADR-014); the canvas is the members' bounding box with its aspect kept; cells lie in a line through their fixture at a
pitch per fixture and a fixture with cells is mapped per cell; the sources Linear, Radial, Sweep, Noise, Text and Image;
colour, dimmer or both as output; motion by the entry's clock; members without a place stay at their base; five Pixel
looks; Titan's elements, layers inside one effect, other attributes, video and NDI left out; the builds PIX-01 + PIX-02,
then PIX-03.

## Owner decisions (P2-09, approved 2026-12-08: "Akkoord, alles")
All seven questions as recommended: size and speed run from the first position to a factor at the last over FX-07's
positions, with no curve of their own; the phase range stays `phase` and `spread`; members with their own speed drift
apart until a Restart or a new cue; beats from the spread or the steps, kept live; Titan's Offset is `phase`, and an
added layer joins the clock under it; ranges for fade, width and top, own curves, a phaser editor and 2D alignment left
out; the builds SPR-01, then SPR-02.

## Owner decisions (P2-08, approved 2026-12-08: "Akkoord, alles")
All eight questions as recommended: a step effect is a shape kind whose entry holds its steps; one value or a palette
reference per attribute per step, the first fixture's value with a warning where raw values differ; time, fade and four
curves per step; absolute size by default and relative around the steps' centre for scalar attributes; recording as
Titan, silent until *Finish*, the values staying in the programmer; at most 32 steps; user shape files, a curve
editor, a gallery look of its own and steps per fixture left out; the builds STP-01 + STP-02, then STP-03.

## Questions for the owner (P2-08: step effects)
FX-69..75 above, ADR-013 and SHW-39. Each has a recommendation.
1. **A step effect is a shape kind** whose entry holds its steps, so everything that works on shapes (spread, wings,
   speed, masters, cycles, layers, cues, effect palettes) works on it; no separate effect library. *Recommended: yes.*
2. **One value per attribute per step**, or a palette reference that resolves per fixture; raw values that differ
   between fixtures take the first fixture's, with a warning. The other way stores a value per fixture, which ties the
   effect to those fixtures and makes it useless as an effect palette. *Recommended: one value or a palette.*
3. **Timing per step**: a time weight, a fade share and four curves (linear, smooth, in, out), defaults 1, 100 % and
   linear. grandMA3's separate acceleration and deceleration percentages stay out. *Recommended: these.*
4. **Size**: absolute by default (size mixes from the base to the steps); relative for scalar attributes, played around
   the centre of the steps, as grandMA3 does. *Recommended: both, absolute by default.*
5. **Recording as Titan**: *Add step* takes the programmer's values on the active attribute group; the effect does not
   run until *Finish*; the values stay in the programmer. *Recommended: this.*
6. **At most 32 steps.** *Recommended: 32.*
7. **Left out**: user shape files (import and export of step effects; an effect palette carries one between selections),
   a free curve editor, a step effect in the Looks gallery as a look of its own, and steps per fixture. *Recommended:
   leave out.*
8. **Builds**: STP-01 + STP-02 (the shape, its timing and size, recording and editing in core and daemon; STP-01 is the
   one M), then STP-03 alone (the app, M). *Recommended: this.*

## Questions for the owner (P2-07: layers)
FX-62..68 above, ADR-012 and the ENG-15 amendment. Each has a recommendation.
1. **Replace or add, per entry, replace by default**: an existing show and a plain tap on a look behave as now; a layer
   is something you ask for. The other way is Titan's "shapes combine": everything adds, which changes busking on top of
   a running cue (a programmer circle on a cue's circle would make one odd shape). *Recommended: replace by default.*
2. **How to add a layer**: an *Add layer* switch in the Looks window (works on the touch screen and from a deck key),
   and *Stack* in the editor's *More*. The other way is ⌥-tap on a look. *Recommended: the switch.*
3. **Dimmer shapes of several playbacks** merge as intensities, each on its own playback's level (FX-63), as FX-25 now
   does for one. This changes a show where two playbacks run dimmer shapes on the same fixtures: today only the top one
   acts. *Recommended: yes.*
4. **An absolute layer added on top** gives its own value, so it hides what is below it, as it would alone; only
   relative layers add. *Recommended: yes*, the rule stays one line.
5. **On a Go** layers pair by shape in list order, and with tracking a later cue's added layer runs on top of a tracked
   effect while a replacing one hides it. *Recommended: these.*
6. **Titan's Shape behaviour** per playback, Overlay by default (as now) or LTP; no show-wide default (Titan's
   *Global*). *Recommended: per playback, Overlay by default.*
7. **Left out**: Titan's *Offset* between shapes and grandMA3's From/To layers (IDEA-33 part 6), other ways to combine
   than adding (multiply, the highest of two Pan values), a limit on the number of layers. *Recommended: leave out.*
8. **Builds**: LAY-01 + LAY-02 + LAY-03 (core and daemon, one M), then LAY-04 alone (the app, M). *Recommended: this.*

## Owner decisions (P2-06, approved 2026-12-07: "Akkoord, alles")
All nine questions as recommended: size masters 1–4 as a new master kind; a size source on each entry and the playback
choosing both sources for its cues; a new size master starts full and keeps its level in the show; speed on the fader
off, up to the recorded speed or up to twice it; cycles roll through the members in turn and a one-shot ends at its
base; a chase may release after one round and Go restarts an ended *Stop on final step* chase; effects on chase steps
as they work; the builds masters first, then cycles.

## Questions for the owner (P2-05: Align, more forms, Move In Dark)
The three features of P2-05 share these questions; Align is `programmer.md` PRG-111..116, Move In Dark `cuelists.md`
CUE-75..79, the forms FX-49..53 above. Each has a recommendation.
1. **Align copies from a source you touch** (Titan): select the targets, Align, touch the fixture or group to copy
   from. grandMA3's Align spreads values instead, which Fan already does. *Recommended: as Titan.*
2. **What Align copies by default**: only what the source holds in the programmer (Titan's *Matching Source*), with
   *All* as the other choice (its output values too). *Recommended: Programmer.*
3. **Palettes on Align**: a palette reference stays a reference, with *Values* as the other choice. *Recommended: Keep.*
4. **The forms**: five waves (Pulse, HalfSine, Flicker, Lightning, Burst), four paths (Ballyhoo, Spiral, Star, Random
   position), two colours (Fire, Water) and twelve looks; Saw is RampUp. Add or drop any. *Recommended: as listed.*
5. **Fly in/out**: left out (no manual names it; LineTilt sweeps tilt). *Recommended: leave it out.*
6. **Move In Dark off by default**, for every list and new ones (Titan), switched on per list in Playback Options; the
   other way is Early on new lists. *Recommended: Off, so no show changes without asking.*
7. **Move In Dark's times**: 1 s after the cue completes, a 2 s move, per list. *Recommended: these.*
8. **Move In Dark's scope**: Off / Early / Late per list and *No move in dark* per cue; Titan's Cue Number and Cue
   Offset, MA3's preference and Eos's marks stay out. *Recommended: this subset.*
9. **Builds**, one per feature, in this order: Align (ALN-01 + ALN-02), the forms (FXF-01 + FXF-02), Move In Dark
   (MID-01 alone, as it is L; then MID-02). *Recommended: this order*, the smallest and most everyday first; the
   schema numbers (SHW-34 18, SHW-35 19) follow it.

## Owner decisions (P2-05, approved 2026-12-07: "Akkoord, alles")
All nine questions as recommended: Align as Titan, copying what the source holds in the programmer and keeping palette
references; the forms and looks as listed, Fly in/out left out; Move In Dark off by default, 1 s and 2 s, the subset
Off / Early / Late with *No move in dark* per cue; the builds Align, forms, Move In Dark in that order.

## Owner decisions (approved 2026-10-29, as proposed; the owner: not like ONYX, which is not user-friendly)
1. Relative by default; absolute for dimmer waves and colour shapes (FX-05).
2. One effect per attribute, no layering (ENG-15, ADR-011).
3. The playback fader scales effect size (FX-25), as Titan's default.
4. Key-frame shapes later; Colour mix over 2–8 colours covers the colour chase now (FX-03).
