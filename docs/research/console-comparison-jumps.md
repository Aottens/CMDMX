# After a jump the stage is right: CMDMX set against grandMA3, Eos and MagicQ
Area 2 of `console-comparison-brief.md`. Finished 2027-01-02: documents, try-outs in the three programs, and CMDMX's own engine through the same sheet. Nothing in CMDMX was changed. The owner answered the same day, below.

Where what stands: the sheet `console-comparison-jumps-tryout.md`; the three reports checked and set beside each other `console-comparison-jumps-checks.md`; CMDMX measured, and the variants tried, `console-comparison-jumps-cmdmx.md`; the owner's version `console-comparison-jumps-nl.md`.

## The owner's answer (2027-01-02)
He asked why the promise is not loosened altogether: he does not want to be better than grandMA3, and to whom do we promise it? The first advice kept a number (at most 5 % in the middle of a fade); it was changed to what stands here, and he said yes to it:
every look on stage counts, TML-09's promise becomes one sentence, and the five open points about jumps are closed once the building stop is lifted. He lifted it the same day: `records/decisions/2027-01-02-the-stop-is-lifted-for-five-steps.md`, FIX-316.

## Recommendation
**Keep what a jump does, take one exception out, and promise only what people see: after a jump the right looks are on, and once the fades are done the intensity is right.**

1. **A jump in a cue list stays as it is.** The whole state of the target cue, in that cue's time, Back too. grandMA3 and MagicQ do the same as found; Eos brings the same state in a fixed time.
2. **A jump on a timeline stays as it is: at once the light of that moment.** None of the three does this. In grandMA3 and Eos a jump while running changes nothing until the next event, and MagicQ starts fades from 0. There the operator who moves the playhead back to
   the chorus looks at the wrong stage until something fires. CMDMX already has it, and no simpler making was found that is as good: playing everything again takes up to half a second in the largest show, and taking only each track's last event leaves wrong
   intensity standing in 3 % of the random shows.
3. **Take the exception out of ENG-33:** every look that is on stage counts when one look relieves another, whoever started it. In all three programs hand and timeline give the same light as each other; only CMDMX makes a difference, and no comparison was behind
   it. This is the cause of FIX-316, where a lamp that should stay dark comes up to 170 of 255.
4. **TML-09 promises one sentence:** *after a jump the right looks are on, and once the fades are done the intensity is right.* Nothing is promised about the light while a fade is under way, nor in how many milliseconds a jump is worked out. Nobody was ever promised
   the one DMX step: it stands in the criterion and was not in the choice put to the owner, and no other maker comes near it. It did bring 12 fix records. It is also what kept FIX-316 from being mended wholly, for looks let go in 0 s: that mending differs in the middle of
   a fade by 2 to 4 of 255 in about 1 in 100 random shows, 10 at most, and by nothing once settled.

Points 3 and 4 belong together. Point 3 alone mends looks that are let go over a time, and leaves the flash at 0 s.

**The making of the jump is not taken back to what grandMA3 does.** Not to be better: it is built and it works, and taking it out is work that leaves the operator in the wrong light after a jump. Only the refining stops. When a user is troubled by it, it is looked at again.

**The tests stay as a guard** and look at what somebody can see: intensity once the fades are done, and large outliers during a fade. The margin for those is the test's own, not a promise.

**What goes and what comes.** One exception goes, and one promise becomes a single sentence. In the clone the change took some 30 lines of engine code. Of the core's 2581 tests 2579 pass with it; the 2 that fail ask for one DMX step and get 2 or 3 in the middle of a fade. It was a trial, not a build: no review, and the daemon and the app were not run with it. No feature goes.

## The 80/20 list
Weighed by how many people in the room see it in an ordinary show, and whether a rule goes or comes. The owner decides the lists.

**Before v1**
1. *Every look on stage counts when one relieves another* (points 3 and 4, FIX-316). A lamp that should be dark lights up for seconds, and everybody sees it. The effects release already waits for it.

**After v1**
2. *A time of its own for a jump*, typed or set. Jumping to a cue of 20 s takes 20 s, as in grandMA3 and MagicQ; Eos takes 5. *A typed time on Go* already stands on the list for later (`specs/modules/cuelists.md`).

**Left as it is, knowingly**
- *The five open points about jumps*, FIX-130, 134, 169, 294 and 310: closed as known and good enough. What stays: 24 ms for a jump in a busy song, and in a few of thousands of random shows the colour or position of a lamp, a cell or a pixel map is wrong after a jump until the next look that sets it (a green of 83 in
  place of 25, FIX-310). To check when they are closed: that none of them leaves a wrong *intensity* once the fades are done, since that is still promised. For FIX-130's shortened replay, the shortest form tried left none in 2400 random shows; the other four were not looked at for it.
  TML-34's 10 ms for a jump goes with FIX-130.
- A look put on by hand that is also on the timeline goes where the timeline says at a jump, so it may go out. MagicQ leaves it on. Looks that are not on the timeline are never touched.
- Chases and effects start at their beginning after a jump. Area 3 looks at effects.
- Before the first event everything of the timeline is off.
- In a list a fade to the same value goes on in its own time when a jump comes.

## Our own hard cases against the makers' idea
| Case | Answer |
|---|---|
| **TML-09** (12 fix records, 5 open) | The makers promise less, and none reaches it. Their idea would spare most of these records and give up what is good about ours. The one sentence keeps the gain and lets the rest go |
| **ENG-33**, looks by hand do not count (FIX-316 open) | The makers do not make this difference. Without it the case no longer exists |
| **CUE-13**, the target cue's time | The same as grandMA3 and MagicQ as found. Nothing to change |
| **CUE-50**, tracking over a jump | The same in all four |

## What would prove this advice wrong
- A difference in the middle of a fade that somebody does see, for instance on a lamp that stands close to 0.
- A show where the full mending leaves other light standing after the fades. Searched in 6000 random shows, not found; pixel maps were not among them, and FIX-294 and 310 say that those already differ now and then.
- An operator who wants nothing to change at a jump until the next event. That is what grandMA3 and Eos do; nobody asked for it here.

## What was not found out
- What Titan does: documents only.
- Why MagicQ fires nothing at one jump (to 60), and why one of six Eos runs lit up at 0 s.
- What a look that is over leaves of its position and colour after a jump in the other three: not on the sheet.
- Jumps from outside timecode in CMDMX: not run.

---
# The documents
*What follows was written on 2027-01-01, before the try-outs, and is left as it was: where it says "unknown" the answer may now stand in the checks file.*

**Documented** = in the maker's own text, opened for this study (numbers in brackets: *Sources*). **Source** = read in QLC+'s code. **Promised** = a CMDMX criterion on `origin/main` 0ddb0da7, not measured.
**Seen** = on the program's screen; nothing here is *seen* unless it says so. **Unknown** = looked for on the pages named and not found. Titan is documents only, QLC+ source only.

## What the documents already show
1. **In a cue list everybody means the same.** grandMA3, Eos and MagicQ (in its tracking modes) all say that a jump brings the whole state of the target cue, tracked values included. So does CMDMX.
2. **They differ in the time it takes.** Eos uses a time of its own unless told otherwise, CMDMX the target cue's time. grandMA3's own texts contradict each other. MagicQ does not say.
3. **On a timeline nobody promises what CMDMX promises.** All of them describe the timeline as something that presses buttons. None says that the light after a jump equals the light of playing there; Titan warns that it can differ.
   grandMA3 and MagicQ have a setting for the earlier events. CMDMX promises equality within one DMX step, also in the middle of a fade.
4. **Who started a look matters only when it is let go.** grandMA3 can switch off what the timecode show started, and QLC+ keeps a function running as long as anybody wants it. A rule by which a look run by hand counts differently while
   another look comes in over it, as in ENG-33, was found nowhere.

Points 3 and 4 are about what is *written*. What the programs do is for the try-outs.

## The open question: what is a timeline, and what is promised after a jump?
| | What a timeline is | Who owns the looks | After a jump in a list | After a jump on the timeline |
|---|---|---|---|---|
| **grandMA3** | An object with tracks; each track has a target (sequence, preset, master …) and events. An event carries an action, such as Go+, Goto or Flash [5][6] | The show remembers what it started: *Switch Off* chooses *Playbacks Off*, for those the timecode show started, or *Keep Playbacks* [4] | *Goto* asserts the tracked values too [1] | With *Assert Previous Events* on, the earlier events are asserted, going back from the playhead [4][7], and a sequence with no earlier event is switched off [8]. The default, and the state of a fade, are **unknown** |
| **Eos** | A list of events with a time. An event runs a cue, switches or bumps a submaster, or runs a macro [12] | Nothing about it on the pages read: **unknown** | *Go To Cue* plays the whole cue: what changes in it and what tracks into it [9] | The clock can be set to any time [13]; what happens to the events passed over: **unknown**. Apart from it, *Go To Cue {Timecode}* goes to the nearest cue that would be playing at that time [9] |
| **MagicQ** | Two things. The cue stack itself, its cues given a time; and up to ten *TC Tracks* beside it, which hold presses of buttons and moves of faders and are stored as keyboard macros [15] | The tracks start and are released with the stack [15]. Whether a playback they switched on goes with them: **unknown** | With *Recalculate State on Jumps*, a cue looks the same whichever cue came before it, as if the stack had been played from its first cue with GO [16]. On by default in the tracking modes, off in the others | Forward, with that option on, it executes every cue between the current and the new one, their macros, media and sound included; off: only the new cue [15]. Backward, and the TC Tracks: **unknown** |
| **Titan** | A playback with tracks of triggers that set a level, go to a cue, flash or swop other playbacks [19] | Release settings of its own for what it kills [20] | What is on stage after it: **unknown** | No promise: started partway, the LTP attributes may be in another state because earlier triggers did not fire, so the look may differ; the release settings are offered as a help [18] |
| **QLC+** | A *Show* with functions on tracks (source) | Shared: stopping the show takes away only its own claim, so a function also started elsewhere runs on (source, `function.cpp:1187`). A button on the virtual console does clear all claims | A cue list has no tracking: each step is a function of its own (source, `chaserrunner.cpp`) | What is over at that time is skipped; what should be running is started with the time passed (`showrunner.cpp:95`, `:285`). A chaser uses that to find its step; a scene does not, and fades in from the start (`scene.cpp:857`) |
| **CMDMX** | A playback with tracks that fire looks, go to cues and move faders, as a hand would (TML-01, 07) | It holds what it fired until a hand touches it (TML-10); looks run by hand do not count when looks change over on it (ENG-33) | The target cue's state (CUE-13, CUE-50) | The same frames as playing from 0, within 1 DMX step, for memories and tracking lists; chases and effects start at their beginning (TML-09) |

**The few rules each needs, as far as written.**
- *grandMA3*: an event is an action on a playback; a switch says whether the earlier ones are asserted after a jump; a switch says whether the playbacks go off at the end.
- *MagicQ*: a list with times is still a list, so the rule of the list covers it. What is beside the list is a recorded series of button presses.
- *Eos*: an event fires something. A jump in the cues is *Go To Cue*.
- *Titan*: a trigger fires something, and the manual says what goes wrong.
- *CMDMX*: work out the state at the position from every event before it.

grandMA3's *Assert* and MagicQ's *Recalculate* are CMDMX's idea in the makers' words. The difference is in what they promise with it: the right state, where CMDMX also promises the right moment of each fade.

## Per situation
The list of the brief: A, B, C and D are lamps, tracking is on.

| Situation | CMDMX (promised) | grandMA3 | Eos | MagicQ | Titan |
|---|---|---|---|---|---|
| **1. Cue 1 to cue 5: are A and B lit?** | Yes (CUE-50) | Yes [1] | Yes [9] | Yes with *Recalculate*; without it only the cues that were executed count [16] | Lists track by default [21]; what a jump gives: unknown |
| **2. In which time?** | The target cue's own, for tracked values too (CUE-13, 18) | **The texts contradict each other**, see below | The *Go To Cue* time of *Setup*; `[Time] [Enter]` or the setting *Cue* uses the cue's [9][11] | Unknown. The macro takes a fade time as an option [15]; the FWD and BKWD buttons do not fade [17] | The list's programmed times with *Prev/Next*, a cut with *Snap* on, a typed time if given [21] |
| **3. Back from 5 to 4** | Cue 4's state in cue 4's times, without delay (CUE-11) | *Go-*: by default the time of the target cue [3]; whether the state is whole is not said for *Go-* | A *Back* time of its own, 1 s by default [11]; the cue should look as it did before the Go, unless another list took the lamp [10] | With *Recalculate* the whole state, also going back with Pause [15]; time unknown | *Stop* on a paused list goes back in the fade times; *Snap Back* cuts [21] |
| **4. Lamp C was only in cue 3; jump from 3 to 5** | C fades out in cue 5's fade-out time (CUE-13, 51) | Cue Only writes C's old value into cue 4 [22]; so the jump has to bring a tracked 0, which 1 says it does. Time as in 2 | The same making: the change does not track into the next cue [23] | Per cue *Track* H, L, F. For a jump: as 1 | The cue can be *Cue Only*: later cues get the earlier values back [21]; for a jump unknown |
| **5. The jump 4 s into cue 2's fade** | B has the same end value, so its fade runs on in cue 2's time (CUE-13) | Unknown | For a *Go*: a lamp without a new instruction runs on in its remaining time [14]. *Go To Cue* replays tracked values [9], so that may differ: unknown | Unknown | Unknown |
| **6. Playhead past three events, and back before the first** | As playing; before the first event everything is off (TML-09) | With *Assert Previous Events*: asserted; before the first event off [7][8]. Without it: unknown | Unknown | As a list, above; the tracks unknown | May look different [18] |

QLC+ stands beside this table: without tracking, situations 1, 3 and 4 have no meaning there.

**The time of a grandMA3 *Goto*, in three texts of the same maker.**
- The *Goto* page (2.5): a jump uses the time of the cue in which a value was first stored [2].
- *Play Back Cues* (on the 2.5 site, marked 2.4): that depends on the target cue's *Assert* setting. *None* and *Assert* use the time of the cue that stored the value, *X-Assert* that of the *Goto* cue [1].
- The release notes of 2.2: there is a *Playback Timing* for *Goto* and *Go-*, by default *CueTiming*: the target cue's time counts and that of other cues is ignored [3].
The last is CMDMX's rule, the first two are not. Only the program can settle it.

**What was changed in the questions.** Situation 4 asked what happens to a lamp that is "no longer held". In a tracking list a value is held until something changes it, so this arises only where a cue is kept from tracking. In
grandMA3 that is a stored value in the cue *after* it, which the jump skips. That makes it a sharper question: does the jump bring back a value that stands in a cue it never played? It is put so on the sheet.

## Our own hard cases, a first reading
Whether the makers' idea covers them is answered after the runs. What can be said now:

| Case | What the makers write about it |
|---|---|
| **TML-09**, the same light as playing within 1 DMX step. 12 fix records, 5 of them open | No such promise in any text read. The nearest is MagicQ's *Recalculate*, which is about a cue and says nothing of a fade under way. QLC+'s code starts the fade anew |
| **ENG-33**, looks run by hand do not count. 4 fix records, FIX-316 open | No maker makes this distinction while looks change over. An event is described as the same action a hand does. Whether the light then also is the same is for the try-outs |
| **CUE-13**, a jump takes the target cue's times. 5 fix records, 3 open | Contested: Eos has a time of its own; grandMA3 contradicts itself. That a running fade to the same value goes on is documented in Eos, for a *Go* [14] |
| **CUE-50**, tracking. 2 fix records, both of the repair from area 1 | No difference found in the idea |

Three of the open CUE-13 records (FIX-291, 293, 313) are not about jumps: two are about effects and belong to area 3, one is about the cells of a bar.

**How this was counted:** every `FIX-nn` from 01 to 320 through `scripts/records.py --ref origin/main show`, by its `Spec:` line. The brief counted 11 and 4 for TML-09 and CUE-13 on 2026-12-31, up to FIX-310. For CUE-13 the difference is FIX-313, which is newer; for TML-09
this count gives 12 up to FIX-310 as well, and why the brief has one less was not traced.

## The decisions behind it, as far as read
| Decision | Rested on |
|---|---|
| 2026-12-16, after a jump the light is right at once (owner, P2-20 choice 2) | `timecode-timeline.md`: manuals read through a summary. The card said that several consoles do nothing until the next event; that file says so of none of them in as many words |
| One DMX step, and the same fade position | In the criterion, not in the choice put to the owner. No comparison found |
| 2026-12-17, a jump stays within 10 ms (owner) | Our own measurements |
| 2026-10-21, lists track; a jump takes the target cue's times (owner, P1-08) | "Titan practice"; for the time of a jump no page is named |
| ENG-33, looks run by hand do not count | No comparison (said so in the brief) |

## What the try-outs must settle
1. Whose time a jump takes in grandMA3 and MagicQ, and what Eos does as installed.
2. Whether a fade that is under way goes on, starts anew or jumps when the target holds the same value.
3. Whether a value from a cue that was skipped comes back (situation 4), and whether a lamp that no earlier cue names goes out on the way back.
4. What each timeline does with the events it passes over: nothing, the right looks with their fades from the start, the right looks at once, or the exact light of playing.
5. What going back before the first event switches off.
6. Whether a look started by hand is treated as one started by the timeline: at a jump, at the end, and when another look relieves it (FIX-316).

## Sources
Opened 2027-01-01 as the makers' own pages, not through a summary. grandMA3 under `https://help.malighting.com/grandMA3/2.5/HTML/`; the same pages are installed on the Mac mini with 2.5.1. Eos under
`https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/` (v3.3.11, the version tried). MagicQ under `https://docs.chamsys.co.uk/magicq/1.9.8.x/manual/`, **the line of the program on the Mac mini (1.9.8.3)**; the 1.9.9.x pages the brief
links say the same on these points. Titan under `https://manual.avolites.com/docs/` (19.0). QLC+ at `3fef050`, `https://github.com/mcallegari/qlcplus/tree/3fef050/engine/src`.

[1] [cue_playback](https://help.malighting.com/grandMA3/2.5/HTML/cue_playback.html) ·
[2] [keyword_goto](https://help.malighting.com/grandMA3/2.5/HTML/keyword_goto.html) ·
[3] [release notes 2.2](https://help.malighting.com/grandMA3/2.5/HTML/key_rn_v2_2.html), and [cue_timing](https://help.malighting.com/grandMA3/2.5/HTML/cue_timing.html) for the setting ·
[4] [timecode_settings](https://help.malighting.com/grandMA3/2.5/HTML/timecode_settings.html) ·
[5] [timecode_tracks](https://help.malighting.com/grandMA3/2.5/HTML/timecode_tracks.html) ·
[6] [timecode_events](https://help.malighting.com/grandMA3/2.5/HTML/timecode_events.html) ·
[7] [release notes 1.4](https://help.malighting.com/grandMA3/2.5/HTML/key_rn_v1_4.html) ·
[8] [release notes 1.6](https://help.malighting.com/grandMA3/2.5/HTML/key_rn_v1_6.html) ·
[22] [Cue Only](https://help.malighting.com/grandMA3/2.5/HTML/cue_tracking_cue-only.html)

[9] [Go To Cue](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/%5BGo_To_Cue%5D.htm) ·
[10] [Stop/Back](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/01_Playback_Fader_Controls/Stop_Back.htm) ·
[11] [Manual Timing](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/07_Setup/02_User_Settings/Manual_Timing.htm) (*Go to Cue Time* and *Back Time*; the 1 s is stated for Back, a default for *Go to Cue* is not stated apart) ·
[12] [Show Control](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/22_Show_Control/01_Show_Control_%5BTab_11%5D/SHOW_CONTROL_%5BTAB_11%5D.htm) ·
[13] [Timing and Clocks](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/22_Show_Control/02_Timecode/Timing_Clocks.htm) ·
[14] [Go](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/01_Playback_Fader_Controls/Go.htm) ·
[23] [Cue Only / Track](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/12_Cues_and_Cue_Lists/Cue_Only_Track.htm)

[15] [cue_stacks](https://docs.chamsys.co.uk/magicq/1.9.8.x/manual/cue_stacks.html) (tracking, macros, *Timecode Cue Stacks*, *Cue Stack Timecode Tracks*) ·
[16] [cue_stack_settings](https://docs.chamsys.co.uk/magicq/1.9.8.x/manual/cue_stack_settings.html) ·
[17] [playback](https://docs.chamsys.co.uk/magicq/1.9.8.x/manual/playback.html)

[18] [running and editing timelines](https://manual.avolites.com/docs/timelines/running-and-editing-timelines/) ·
[19] [timelines](https://manual.avolites.com/docs/timelines/) ·
[20] [timeline options](https://manual.avolites.com/docs/timelines/timeline-options/) ·
[21] [cue list playback](https://manual.avolites.com/docs/cue-lists/cue-list-playback/)

Not read: the makers' forums and videos.
