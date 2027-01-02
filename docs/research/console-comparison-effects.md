# Effects meeting each other and meeting a Go: CMDMX set against grandMA3, Eos and MagicQ
Area 3 of `console-comparison-brief.md`. Finished 2027-01-02: documents, try-outs in the three programs, and CMDMX's own engine through the same sheet. Nothing in CMDMX was changed.

Where what stands: the sheet `console-comparison-effects-tryout.md`; the three reports checked and set beside each other `console-comparison-effects-checks.md`; CMDMX measured, and the rules tried, `console-comparison-effects-cmdmx.md`; the owner's version `console-comparison-effects-nl.md`.

**The owner's answer (2027-01-02): yes to the advice on all three choices.**
1. A level stored in a later cue ends the wave (changes FX-27), before v1.
2. A Go goes from what is there to what the cue asks for, in one fade (changes FX-26; FIX-291, with 299 and 300 along), together with 1 and before v1. If it cannot be done without exceptions, the build stops and comes back to the owner.
3. FIX-297, 298, 304, 306, 308 and 309 close as known and good enough.

He lifted the building stop the same day: `records/decisions/2027-01-02-the-stop-is-lifted-for-five-steps.md`, CMP-02 and FIX-291; the specs change in those builds. To look at before CMP-02: the show on the Mac in the church, for a cue that stores a level on a lamp on which an earlier cue's wave still runs.

## Recommendation
**Keep what an effect is in CMDMX, and mend the Go with two plain rules: a level in a later cue ends the wave, and a Go goes from the light that is there to the light the cue asks for. Promise one sentence: *a cue list plays back what you saw when you recorded it, and a Go goes there without the stage going dark or flashing on the way.***

1. **What an effect is stays as it is.** The four programs do not agree on that: in grandMA3 it is a value like any other, in MagicQ something on top of the level, in Eos a thing of its own, as in CMDMX. None is the right one, and ours works. What an operator relies on is the same everywhere, and CMDMX has it:
   of two movements only the newest is seen, nothing is added up by itself, an effect goes on through a cue that says nothing about it, and a movement that comes in over a time gives way evenly.
2. **A level stored in a later cue ends the wave** (changes FX-27). Now the operator sets the lamps to 50 % over a running wave, sees them stand still, records that as the next cue, and on playing it back the wave goes on and the 50 % never comes. In grandMA3 the wave ends; Eos records a *stop* with the level;
   in MagicQ it goes on, but the level at least moves it. FX-27 came with the whole effects spec of 2026-10-29 and was never put to the owner as a choice. It holds for waves that give a level or a colour of their own. A movement goes on around the new place, a dip and a relative wave go on too.
3. **A Go goes from what is there to what the cue asks for, in one fade** (changes FX-26). Now a level and a wave fade past each other, each by its own account. So the light dips on the way from a wave around 50 % to a level of 50 %, and with a fade in of 4 s and a fade out of 0 s all four lamps are dark at the Go. grandMA3 and MagicQ do not dip at all.
   Eos dips on one kind of wave, and never went dark. Point 2 makes this Go an everyday one, so the two belong together.
4. **The same rule carries what the owner decided on 2026-12-30** (FIX-299, FIX-300): an effect still coming in grows no further after a Go, and two dips to 50 % keep the light at 50 %. Of these only the first was tried. grandMA3 lets such a wave grow on, by about as much as CMDMX, so this is no reason for work of its own: it goes along if the one rule brings it, and is left if it asks for more.

**What goes and what comes.** *Block* is no longer needed to stop a wave; it stays for what else it does. Three open records close with one rule instead of a mending each (FIX-291, 299, 300). No feature goes.

**How sure this is.** The first rule is small and sure: 8 lines, and of the 2577 tests of the core only the one that works out the old rule fails. The second works for one list: of 2000 random lists 1094 left 50 %, and with it 29; 272 went (nearly) dark, and with it none.
**With another look on the same lamp the trial of the second rule is wrong**: in 3 of 200 random shows the light is darker than now on the way and steps at the end, and a jump in a timeline gives other light than playing there. So what it costs is not known, and the 75 lines it took are the least.
The build therefore gets a bound: if it takes a rule for one case more, it stops and comes back to the owner (ARV-20). What is left then is the first rule with the dip.

## The 80/20 list
Weighed by how many people in the room see it in an ordinary show, and whether a rule goes or comes. The owner decides the lists.

**Before v1**
1. *A level in a later cue ends the wave.* Everybody sees it, and the operator cannot tell why it happens.
2. *A Go goes from what is there to what the cue asks for*, FIX-291 with 299 and 300 along, with the bound above. The effects release already waits for FIX-291.

**After v1**
3. *FIX-293*: a movement in a cue with a delay and no fade jumps to its first place at the Go and starts to move only after the delay.
4. *FIX-251* needs nothing of its own: it is a limit of the repair that the owner's answer on area 1 takes out, and closes with that build (corrected after his answer; it stood here as work for after v1).
5. *FIX-210, 271, 272, 280*: about making effects, not about what they do on stage. They were not part of this study and stay where they are.

**Left as it is, knowingly**
- *Two dimmer waves of two playbacks, and a wave with a level: the higher is seen* (FX-63). The three programs differ: grandMA3 shows the newest, MagicQ the newest wave and a wave on top of a level, Eos goes by a setting and has submasters on highest. Highest is what every dimmer in CMDMX does, and it needs no rule of its own.
  The newest alone would need one more crossfade.
- *A movement whose fader stands at 50 % leaves half of the one below* (FX-62; owner, 2026-12-31). MagicQ and Eos show the new one alone. Nobody asked for it to change.
- *A Go to another tempo speeds up by degrees*; grandMA3 and Eos fade one wave into the other. Both without a step.
- *FIX-297, 298, 304, 306, 308 and 309*, closed as known and good enough. What stays: now and then a step in a movement, a relative effect or an effect on the cells of a bar, in rare overlaps: editing the cue that is just fading in, an effect marked *Add* over an effect that runs outside the range of the lamp, the last level on a lamp ending under a relative effect,
  or a look fired again while it is still going out. Found by random shows and by reading, never in a show. FIX-306 and 308 were never measured.

## Our own hard cases against the makers' idea
| Case | Answer |
|---|---|
| **FX-27** (a level does not end a wave) | Two of three programs end it, in the way people record. Changed: point 2 |
| **FX-26** (6 open records) | One rule in place of two accounts that do not know of each other. Takes 291, 299 and 300; 297 and 298 are closed, 293 stays for later |
| **FX-63** (the higher shows) | No agreement among the makers. Left |
| **ENG-15, FX-62** (the newest acts, *Add* lays one on top) | All three agree on the newest. *Add* is CMDMX's own extra: without it nothing changes. Left |
| **FX-65** (layers on a Go) | No open record. Left |
| **FX-25** (the fader scales the effect) | The same as grandMA3 and MagicQ. Left |

## What would prove this advice wrong
- An operator who counts on a wave going on under the levels of later cues, for instance because every cue stores all levels. Titan's manual says that shapes track until they are stopped, and MagicQ does so. To look at before the build: the show on the Mac in the church. In the shows in the repository it does not occur.
- Somebody who uses a different fade out to let a wave go slower than the new level comes. With point 3 the time of the level counts for both, as in Eos.
- The second rule cannot be made to work for looks that overlap without exceptions of its own. In the trial it does not work there yet.

## What was not found out
- What Titan does: documents only. Its manual says *Overlay* and tracking by default, so on point 2 it stands with MagicQ.
- What grandMA3 does with two playbacks' clocks (try-out 8), and with the fader in 9 c.
- What happens in grandMA3 and MagicQ at a Go with a fade in of 4 s and a fade out of 0 s: only Eos was run.
- A relative wave that meets a level in a later cue of the same list in grandMA3.
- FIX-300's two dips in the trial.

---
# The documents
*What follows was written before the try-outs and is left as it was, but for the column of decisions in the table of CMDMX's own rules, which was checked against the records on 2027-01-02. Where it says "unknown" the answer may now stand in the checks file.*

**Documented** = in the maker's own text, by link. **Source** = read in QLC+'s code at `3fef050`, not run. **Seen** = on the program's screen, in an earlier area. **Unknown** = looked for and not found.
Titan is documents only (the manual of version 19.0), QLC+ source only. The pages were read by helper sessions; the sentences that carry most weight were read again at the source, and are marked ✓.

## The open question: what is an effect, and which few rules carry it?
| | The idea | Does it belong to the cue? | Rules it needs, as documented |
|---|---|---|---|
| **grandMA3** | No thing of its own: an attribute's value with two or more steps, a *phaser*. Absolute and relative values are kept and played back apart [M1] | As any value: it tracks until something else is said [M2] | The rules for values (priority, newest or highest) [M3], plus one: with *Auto Stomp* on, an absolute value from a cue ends a phaser of another playback [M4] ✓ |
| **Eos** | A numbered thing of its own; a cue or submaster points at it, with its own size and rate. Three types: step, absolute, and relative (an offset on the level) [E1] [E2] | It tracks; a relative one runs until it is told to stop, a step or absolute one also ends on a new instruction [E2] ✓ | Several, and they differ by type |
| **MagicQ** | A thing beside the level and by default added to it; the level may come from another playback [Q1] | By the *F* of *Track*: on in the tracking modes, off in the others [Q2] ✓ | One effect per channel, of the playback touched last [Q3] ✓; plus settings to block |
| **Titan** | A *shape*: a movement around the value that is there [T1] | Shapes track with the cue list by default [T2] ✓ | *Overlay* (default: the shape keeps the attribute whatever else is played) or *LTP* (a later playback takes it) [T1] ✓; a second shape crossfades from the running one [T3] ✓ |
| **QLC+** | No layer: an effect is a function that writes values, like a scene | No: the step that ends stops it (source, `chaserrunner.cpp`) | Highest for intensity, newest for the rest (source, `universe.cpp`) |
| **CMDMX** | A thing of its own with a shape and members, on top of the value (ADR-011); entries replace or add (ADR-012) | It tracks (FX-27) | See below |

**What the documents agree on:** an effect goes on through a cue that says nothing about it (grandMA3, Eos, Titan, and MagicQ in tracking mode).
**Where they differ:** whether an effect is a value or a layer, and so whether a plain level of another playback ends it. That is the core of this area.

## The seven situations, as documented
The wave is a dimmer effect of 8 s over four lamps.

| | grandMA3 | Eos | MagicQ | Titan | QLC+ (source) |
|---|---|---|---|---|---|
| **1. Two playbacks, each a wave** | Unknown for two phasers; the rules for values suggest the newest | Step and absolute effects from HTP sources run together by HTP [E3] ✓; cue lists are LTP by default, submasters HTP [E4]. Two LTP sources, or two relative ones: unknown | The one touched last; no way to add was found [Q3] ✓ | The newest, by a crossfade [T3] ✓. Two playbacks adding: unknown | Highest |
| **2. A wave, and a plain level from another playback** | Auto Stomp on: the wave ends [M4]. Off: unknown. The default is not stated | Unknown | The wave goes on, now on top of the level, unless that playback blocks it [Q3] | Overlay: the wave goes on and the level does not show. LTP: the level takes over, and the wave comes back after it [T1] | Highest |
| **3. Go to the same wave at half size** | Unknown | Not restarted unless *Repeat on Go* [E2] ✓. Whether the size glides: unknown | Unknown | Unknown | Restarts, and grows from nothing |
| **4. Go to a plain level** | Fades, no snap, since v1.1 [M5] ✓. Whether the wave runs on meanwhile: unknown; a relative phaser: unknown | Absolute: ends. Relative: runs on over the new level until a stop (an ETC example shows it) [E5] | Tracking: the wave runs on. Not tracking: it fades out [Q2] ✓ | Tracking: the wave runs on until stopped. Otherwise it stops when the next cue starts [T2] ✓ | Cut at once |
| **5. Go to another wave** | Unknown | Unknown | A crossfade, said in passing [Q4] ✓ | A crossfade [T3] ✓ | Old one cut, new one grows |
| **6. A cue that says nothing** | Goes on [M2] | Goes on [E6] | Goes on when *F* is on [Q2] | Goes on by default [T2] ✓ | Ends |
| **7. Fader at 50 %** | *Master* works on intensity; no fader for size [M6] | Depends on the mode of the submaster and fader [E7] [E8]; a cue list's plain master: unknown | Size goes along for intensity; separate settings for size and speed [Q2] | Dimmer shapes: the size [T1]; options fixed, all, or only dimmer [T4] | Level |

Seen in the letting-go study, and closed: on a release the wave goes on while it shrinks in all three; Eos can also be told to stand still and glide.

## Traps for the try-outs
- **grandMA3's speed counts per step.** A phaser of two steps at 15 BPM takes 8 s; 7.5 BPM would take 16 (reckoned from [M1] and [M7]).
- **Contradictions in the makers' own texts.** grandMA3: *Auto Stomp* is On or Off on one page and Prio on another. Eos: one page lets a new level end an absolute effect, a support article says that an effect runs until a stop. MagicQ: *Intensity (HTP) FX Can Add, Subtract* is No in the text and Yes in the table of the same page.
  These are read in the program first.

## CMDMX's own rules, and why they are there
| Rule | In plain words | Decision behind it |
|---|---|---|
| ENG-15, FX-62 | On one attribute the newest effect acts; one marked *Add* goes on top | ADR-012 (owner, 2026-12-08): two manuals said that effects combine and neither said how, so the rule is CMDMX's own |
| FX-25, FX-46 | The fader scales the effect | Owner (2026-10-29), as Titan's default |
| FX-26, FX-65 | A Go to the same shape: it keeps its beat, and size, top and tempo fade. To another shape: a crossfade | Approved with the whole spec (2026-10-29), not put as a choice; the first cue (2026-12-29) and FIX-299 and 300 (2026-12-30) are the owner's |
| FX-27 | An effect tracks, and a level in a later cue does not end it unless that cue is on *Block* | Approved with the whole spec (2026-10-29), not put as a choice |
| FX-63 | Dimmer waves of several playbacks: each with its own fader, the highest shows | Owner, 2026-12-08 |
| FX-66 | Titan's *Overlay* (default) or *LTP* | Owner, 2026-12-08 |
| FX-105 to FX-108 | A *dip* takes away from whatever level is there | Owner (2026-12-26) |

**Where its faults are.** Of the 15 open fix records on effects, 6 name FX-26 (the Go): FIX-291, 293, 297, 298, 299 and 300. Four name FX-62 (the stack): FIX-298, 306, 308 and 309. FX-27 has one, FX-65 none.
FIX-299 and FIX-300 are decided (owner, 2026-12-30: from where it is) and not built. The hard cases of our own come last in this study, as a check.

## What the try-outs must settle
1. Two waves: newest, highest or sum, in each program as it comes out of the box.
2. A plain level of another playback against a wave: who wins, and does the wave come back in its beat.
3. The Go: does the size glide, is the beat kept, does the average dip on the way to a level, what is seen between two tempos, and what becomes of an effect that is still coming in.
4. The fader at half. 5. The same questions for a movement (Pan).

## Sources
Read on 2027-01-02.
grandMA3 2.5, `https://help.malighting.com/grandMA3/2.5/HTML/`: [M1] `phaser.html`; [M2] `cue_tracking.html`; [M3] `cue_playback.html`; [M4] `cue_sequence_settings.html`; [M5] `key_rn_v1_1.html`; [M6] `executor_assign.html`, `keyword_fadermaster.html`; [M7] `qsg_phasers.html`.
Eos, `https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/`: [E1] `14_Effects/About_Effects.htm`; [E2] `14_Effects/01_Effects_Editor/About_the_Effects_Editor.htm`; [E3] `14_Effects/Multiple_Intensity_HTP.htm`; [E4] `04_System_Basics/Important_Concepts.htm`;
[E5] `https://support.etcconnect.com/ETC/Consoles/Eos_Family/Software_and_Programming/Effects_Track_in_Cue_Only_mode`; [E6] `14_Effects/Effect_Status_%5BTab_6%5D.htm`; [E7] `14_Effects/02_Effects_on_Faders/Running_Effect_From_Sub.htm`; [E8] `15_Submasters/Submaster_Fader_Button.htm`.
MagicQ 1.9.8.x, `https://docs.chamsys.co.uk/magicq/1.9.8.x/manual/`: [Q1] `FX_engine.html`; [Q2] `cue_stacks.html`, `cue_stack_settings.html`; [Q3] `advanced_cue_stacks.html`; [Q4] `cue_stacks.html`, *Tracking Out FX*.
Titan, `https://manual.avolites.com/docs/`: [T1] `effects/shape-generator`; [T2] `cue-lists/cue-list-options`; [T3] `effects/advanced-options`; [T4] `cues/playback-options`.
QLC+, `https://github.com/mcallegari/qlcplus/tree/3fef050/engine/src`: `efx.cpp`, `chaserrunner.cpp`, `universe.cpp`, `genericfader.cpp`.
