# What darkens a lamp: CMDMX set against grandMA3, Eos and MagicQ
Area 1 of `console-comparison-brief.md`, finished 2027-01-01. The documents were read, the same sheet (`console-comparison-darkens-tryout.md`) was run in grandMA3 2.5.1.1, MagicQ 1.9.8.3
and Eos 3.3.11, and then put through CMDMX's own engine. Results: `console-comparison-seen-grandma3.md`, `-seen-magicq.md`, `-seen-eos.md`; CMDMX: `tryout-captures/cmdmx/darkens/`.
Nothing in CMDMX was changed.

**Seen** = on the program's screen, with its version. **Measured** = CMDMX's engine at `origin/main` 0ddb0da7. **Documented** = in the maker's own text. **Unknown** = looked for and not found, or
not looked for; which of the two is said. Titan is documents only, QLC+ source only.

## The owner's answer (2027-01-01)
He takes the advice over, on all four choices he was given: the repair goes out and the one sentence comes in its place, before the next release (this replaces his decision of 2026-12-28 that an update keeps every look); keeping a lamp out of the masters is a setting on the lamp,
taken out of the haze work and built with it, before v1; Exchange names the cues that leave a lamp dark, after v1; nothing is built until he lifts the building stop, and then this comes first. He lifted it on 2027-01-02: `records/decisions/2027-01-02-the-stop-is-lifted-for-five-steps.md` and CMP-01;
the build writes the criteria (PAT-54, PAT-55, LIB-04, ENG-06, PBK-30) and closes FIX-242 and FIX-251. Exchange is FIX-238.

## Recommendation
**CMDMX is right about darkness, and has one repair too many. Keep the idea, take the repair out, and replace it by one sentence: the masters and blackout darken a lamp's dimmer, and where a lamp has none, its
light itself.**

1. **The idea stays.** A lamp that mixes colour gets an intensity when it is patched, and the masters act on that. Eos does the same always, grandMA3 by its library type. Measured against both, CMDMX gives the same result in
   every try-out of blackout, grand master, fader, shutter and hand, and it treats a bar without a dimmer better than Eos does.
2. **Blackout reaches every lamp that has colour or emitters,** also one that got no dimmer in an older show. MagicQ does this (seen: red, green, blue and white of a lamp without dimmer follow DBO and the grand master) and so does QLC+
   (source). The lamp's colours stay "the newest wins"; only the masters reach them.
3. **An update no longer writes into cues.** Today *Update from library* works out every cue, palette, effect and running fade again, so that a lamp that gets a Dimmer looks as it did. No other console was seen
   to do anything like it. It is the source of 17 fix records, 2 of them still open. With point 2 the reason for it is gone: blackout works without the update. Where the update would change what a cue means it is refused, with the
   place named, as CMDMX already does for every other lamp (PAT-42, PAT-54).
4. **Keeping a lamp out of the masters is brought forward.** All three programs have it. CMDMX has it specified (PAT-55) and not built, tied to the work on haze.

**Why now:** the repair is in no release. 0.14.0 is of 2026-12-24, the repair of 2026-12-28 and 29. Taking it out before the next release costs no user anything; afterwards it is a promise.

**It was tried.** In a throwaway copy the repair was deleted and points 2 and 3 were put in its place: 700 lines of engine code out, 30 in (`trial.patch`). Of the core's 2582 tests 2558 pass, among them every scenario and every golden file. The
24 that fail are all tests of the repair itself, each because the update is now refused. The daemon's tests of the warning pass; the rest of the daemon and the app were not run with it. Not in the trial: `explain` naming the masters on such a lamp, and the new wording of the warning.

## The open question: what is "dark", and which few rules carry it?
| | The idea | Rules it needs |
|---|---|---|
| **Eos** | Every lamp with colour has an intensity, always; dark is intensity 0 | One. *Documented* [1] and *seen*: the fixture editor puts the intensity back when it is deleted |
| **grandMA3** | The type says per attribute whether a master reaches it; the library gives an RGB lamp a virtual dimmer | One, plus a well-made library. *Seen*: with that dimmer deleted from the type, the lamp stays lit at grand master 0 and is white when nothing plays |
| **MagicQ** | What is patched as HTP goes to 0. Colours of a lamp without a dimmer are HTP, unless the type's mode says LTP | One, and a trap. *Seen*: an RGB or white lamp in mode LTP, and the cells of a bar, stay lit in a blackout, and nothing says so |
| **Titan** | A virtual dimmer is in the type, or not [16]; the grand master controls intensity [17] | Blackout on a lamp without one: not found |
| **QLC+** | Everything in the group intensity is HTP, colours included | One (source, `universe.cpp`, `outputpatch.cpp` at `3fef050`) |
| **CMDMX** | As Eos for a lamp that mixes colour. A lamp with only white, UV or amber LEDs gets its intensity since 2026-12-28, and in an older show only by an update | Two, and the update needs a dozen of its own |

**No console seen has a rule for "the lamp got an intensity later".** Eos never needs one. In the other two the lamp simply goes dark.

## Per situation
Bytes, 0–255. "GM" is the grand master. grandMA3 has no blackout that could be found; GM 0 stood in for it.

| Situation | CMDMX (measured) | Eos (seen) | grandMA3 (seen) | MagicQ (seen) |
|---|---|---|---|---|
| RGB lamp, red: GM 50 %, blackout | 128, 0 | 128, 0 | 128, 0 | 128, 0; **in mode LTP 255, 255** |
| The same by hand | 128, 0 | 128, 0 | 128, 0 | 128, 0 |
| Only red set, no intensity | dark | dark | dark | lit; with a virtual dimmer dark |
| Only intensity set | white | white | white | no intensity to set: the colour goes to full |
| Lamp with one white LED | virtual dimmer, dark in a blackout; **in a show from before, or with that older type: stays 255** | its one channel is the intensity: dark | the same as Eos | white is HTP: dark; **in mode LTP 255** |
| Playback fader at 50 % | 128 | 255 as set by default, 128 with *Master: Int* | 128 | 128 |
| Mover: what moves | the dimmer | the dimmer | the dimmer | the dimmer |
| Bar with its own dimmer, cell 50 %, GM 50 % | dimmer halves, cell stays | dimmer **and** cells halve, so the light is dimmed twice | dimmer halves, cell stays | dimmer halves, cell stays |
| Bar without dimmer at 50 %, cell at 50 % | 64, the share | 64, the share | 128, its own | no level for the bar |
| The same bar, all full, GM 50 % | 128 | **64**, twice | 128 | not touched |
| A lamp kept out | **not built** | on the lamp; playback and hand | on the lamp; playback and hand | on the playback; by hand the masters reach it |

MagicQ's grand master was set by hand near 50 % and lamp 1 then read 129 to 132 (142 in try-out 3 d). In CMDMX the bar *all full* was red, not white: 128 0 0.

### A lamp gets an intensity in a show that has cues
| | What happens | Is it said? | Taking it back |
|---|---|---|---|
| **Eos** (seen) | Cannot arise: the intensity is there from the start. From virtual to real dimmer: a cue with an intensity stays lit, also while it is on stage. A cue with only colour was dark and stays dark | No | `[Undo]` takes it back |
| **grandMA3** (seen) | Cues keep their colours and hold no intensity: **dark in all of them**, also on stage | No | By changing the type back; `Oops` did not reach it (on screen, not captured) |
| **MagicQ** (seen) | The same: **dark in all of them**, in the palette too, also on stage; a blocking cue takes over the colour and the effect but no intensity. Adding a virtual dimmer: the same, and after removing it the lamp stayed dark until the show was loaded again | It asks to confirm, and says that the bigger type was unpatched; nothing about cues | By morphing back; `UNDO` did not reach it |
| **Titan** (documented) | *Exchange Fixture* keeps the programming; the advice is to save the show first [23] | unknown | the saved show |
| **CMDMX, Fixture Exchange** (measured) | A virtual dimmer becomes a real one: stays lit, as in Eos. From no dimmer to one: **dark**, as in grandMA3 and MagicQ | **No** | one undo step (PAT-37, not measured here) |
| **CMDMX, Update from library** (its tests) | Every cue is worked out again, so that it looks the same | *Added Dimmer to 3 cues and 1 palette* | one undo step, with two known limits |

**The last two rows are the same change made in two ways, and CMDMX treats them in opposite ways.**

## The question to the code
Lines on `origin/main` 0ddb0da7, under `subprojects/engine/cmdmx-core/src/`.

1. **A lamp without a dimmer passes the masters by.** `engine.rs:13232`: the scale starts at 1 and only a virtual Dimmer changes it. *On stage:* blackout is pressed and the UV or white lamps of an older show stay lit. *Measured.*
   Which lamps: of the 1779 fixtures in the QLC+ set 30 (38 modes) have only emitters; a show made with 0.14.0 or earlier holds them without a dimmer, unless it is updated. *Kerk* has none (`fixture-library.md`). How many other shows do: unknown.
   **Cost of the makers' way:** one condition at that line.
2. **The repair.** `engine/new_dimmer.rs` (648 lines, all for this one case), `add_dimmer` in `programmer.rs:201`, `rebase` in `cuelist.rs:407`, the calls at `engine.rs:1832` and `4041`. It has separate branches for: a cue that tracks or not, a Block cue, an effect running
   through one, a cell with a level of its own, a value through a palette, a value that is off, a shared palette with another mode, the programmer, Blind, an open palette edit, a playback that is up, a fade on its way, and undo and redo of each.
   **State kept in step by hand:** the old default of a white LED lives in the profile, in what the stage holds (`held`), in where each playback releases to (`from`) and in the fades of a running list. Four places that must move together at an update and back at an undo. That they can come apart is shown by
   FIX-240, FIX-245, FIX-246 and FIX-256, each a case where they did. *What can go:* all of it, with FIX-242 and FIX-251, which are still open.
3. **No lamp can be kept out.** `ignore_masters` occurs nowhere in the code. *On stage:* blackout takes the house light, the work light or the hazer with it.
4. **Exchange says nothing.** `patch_exchange`, `engine.rs:3577`: it names what it *drops*, not that a lamp now waits for an intensity no cue gives. *On stage:* after swapping a lamp some cues are dark, found at the rehearsal. None of the three programs says it either.

**What the 18 fix records on PAT-54 become.** FIX-234 (a lamp blackout cannot darken) stays solved, now also in older shows without an update. The other 17 (FIX-239 to 246, 248 to 256) are about keeping looks through the update: none of them can occur when nothing is written. So are all five records on effects that track
(FX-27), which the brief counted under area 3.

**What stays.** The rules by which the importer finds the channel that dims (LIB-47..50) are not touched. The makers write their own libraries; CMDMX reads other people's files and must find the dimmer. And 140 fixtures (163 modes) still have something no master reaches: most are strobes, lasers and fog machines. The warning stays for those. None of the three programs
was seen to give one.

### What an operator notices of the change
- Blackout and the grand master also darken the white, UV and amber lamps of older shows. Nothing has to be updated for it.
- On such a lamp in an older show `@ 50` and a mode 1 fader still do nothing, as in 0.14.0. To give it a real Dimmer: take its light out of the cues, update, record again. CMDMX asks that today of a lamp whose strobe becomes a Dimmer. Lamps patched in a new show have their Dimmer from the start.
- For such a lamp *Update from library* is refused whole, so another improvement in the same type waits with it.

## The decisions behind it
| Decision | Rested on | Now |
|---|---|---|
| 2026-10-17, colour starts at open white; the virtual dimmer scales emitters too (owner) | no other console; "a blackout must darken everything" | **confirmed**: Eos and grandMA3 do so (seen) |
| 2026-10-21, group masters; the masters reach the programmer (owner) | Titan | **confirmed** in all three (seen) for the grand master; group masters were not tried |
| 2026-10-25, a cell without a dimmer has a virtual one; the masters act on the lamp, not again on the cell (owner) | Titan and grandMA for selecting cells only | **confirmed**: Eos does act on both and dims twice (seen) |
| 2026-12-16, a named dimmer becomes the Dimmer; the warning (owner) | `named-dimmers.md` | stands; no comparison possible |
| 2026-12-28, a lamp with only emitters gets an intensity (owner) | nothing | **confirmed**: in Eos and grandMA3 a white LED lamp has one (seen; one white LED, not two whites or UV) |
| 2026-12-28, the update keeps every look (owner) | nothing | **put to the owner again**: no program does it, and the reason for it can go |
| 2026-12-23, haze is a level; the exemption belongs to it (owner) | Titan; `haze-machines.md` | the exemption is **wider than haze** in all three: put to the owner again |

## The 80/20 list
Weighed by how many people in the room see it in an ordinary show, and whether a rule goes or comes. The owner decides the lists.

**Before v1**
1. *The masters reach the light of every lamp, and the repair goes out.* The whole room sees a lamp that stays lit in a blackout. 670 lines fewer, two open fixes closed. Before the next release, while nobody depends on it.
2. *A lamp kept out of the masters* (PAT-55), taken out of the haze work and built alone. Every room with house lights or a hazer on the desk. One setting per lamp (HAZ-02 counts it as small, with a second message), in the same place in the code as 1, so the two fit one build.

**After v1**
3. *Exchange says which cues leave the lamp dark:* "Dimmer is in none of the 3 cues that hold this lamp". Only the operator sees it, and seldom. It adds a message, not a rule.
4. *An offer in that message to put the Dimmer at full in those cues.* Only when somebody asks for it: this is how the repair began.

**Left as it is, knowingly**
- Only a colour gives no light. Eos and grandMA3 do the same.
- The shutter does not move in a blackout. Nowhere does it.
- Lasers, strobes without an open position and fog machines pass the masters by, with the warning.
- Colours do not become HTP, as they are in MagicQ: two looks on one lamp would then mix their colours.
- On a bar without a dimmer, a cell at 50 % on a bar at 50 % gives a quarter, as in Eos; in grandMA3 the cell's own 50 %. They differ, so it is a choice, and ours has company. On a bar with a real dimmer all four send the same.

## What would prove this advice wrong
- **An older show in real use with many white or UV lamps, whose owner wants to dim them without recording again.** Then the refusal is a burden, and the simple half of the repair (the Dimmer at full in each cue that holds the lamp, and the defaults left alone) is worth a trial.
- **A lamp of which one part must stay lit in a blackout.** Then point 2 darkens something it should not. The exemption is the answer; if that is too coarse, this was wrong.
- **Light that differs with the masters at full.** By its making it cannot: the factor is then 1. The trial ran the existing tests and not random shows with these lamps and group masters, so the build should begin with that test.
- **Titan.** What its blackout does to a lamp without a virtual dimmer is not known.

## What was not found out
- *Two whites, or UV only, in the other programs:* their libraries were only asked for RGB and one white.
- *Eos:* the chase, the colour effect and a list without tracking (the switch was not found; *Setup* was not searched). *Exclude: GM* stands among the properties of a cue list (`7ii-cuelist-properties`) and was not tried, so Eos may keep out a list as well as a lamp.
- *grandMA3:* whether `Oops` reaches the patch; no capture was made.
- *MagicQ:* a lasting DBO (the setting could not be changed).
- Group masters in any of them, and everything about Titan that is marked *not found*.

**Corrections to what was written before the try-outs.** The brief wanted to tell "multiplied" from "the cell's own" by one reading; that only works on a bar without a dimmer, so one was added. The sheet took grandMA3's `LED - RGB` and `LED - White` to have no intensity; both have one. The documents left open whether MagicQ's
LTP colours stay lit; they do.

## Sources
Read 2027-01-01. Eos under `https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/` (v3.3.11), MagicQ under `https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/` (**1.9.9.x; the program tried is 1.9.8.3**),
grandMA3 under `https://help.malighting.com/grandMA3/2.5/HTML/`, Titan under `https://manual.avolites.com/docs/`. The numbers are kept from the first version of this file.

[1] [ETC support, extra parameters](https://support.etcconnect.com/ETC/Consoles/Eos_Family/Software_and_Programming/Extra_Parameters_in_the_Fixture_Editor_on_Eos_Family_Consoles) ·
[2] `08_Manual_Control/Multicell_Fixtures.htm` (a cell is a share) · [4] `06_Patch/Patch_Attributes.htm` (*GM Exempt*: grand master, blackout, Rem Dim, Go to Cue 0) · [7] `console_concepts.html` (HTP and LTP) ·
[8] `patching.html` (virtual dimmers, *Morph Head*) · [9] `advanced_cue_stacks.html` and [10] `cue_stack_settings.html` (*Ignore Masters*) · [12] `ft_insert_dmx.html` and [13] `patch_add_fixtures.html` (*Master*, *Master React*) ·
[16] `fixture-personalities/` · [17] `running-the-show/playback-controls` · [18] `06_Patch/Updating_Fixture_Profiles.htm` · [23] `patching/changing-the-patch`

Not read: the makers' user forums, and the MagicQ manual of 1.9.8.3 on the Mac mini.
