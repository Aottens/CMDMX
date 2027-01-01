# Prompt for a follow-up study: how CMDMX's functions work, set against grandMA3, Eos and MagicQ
Written 2026-12-31, owner's order. A plan, not the study. The owner's word (2026-12-31): the study compares **how functions work**; it is not a code review. Start it in a fresh session, on the owner's word (his order of 2027-01-01: PR 683 merged, the sessions cleaned up, then this), and tell the session to carry out this file.

**Start with these three areas, in this order** (why: *Ranking*):
1. **What darkens a lamp**: blackout, the masters, a lamp without a dimmer channel, a bar's cells.
2. **After a jump the stage is right**: Go to cue, Back, and a moved playhead on a timeline, against playing in order.
3. **Effects meeting each other and meeting a Go**: two effects on one lamp, an effect across a cue change.

**Two things the owner added on 2027-01-01.** Each area starts from an open question, *how did the makers mean this to work, and
which few rules do they need for it*, and only then goes to situations; our own hard cases come last, as a check. And an
**80/20 measure for v1**: not every fault can be mended before the first release, so each area ends by saying what can.

## ROLE
You are a lighting programmer who has run shows on Avolites Titan, grandMA3, ETC Eos and ChamSys MagicQ and who designs the engine of
a console. You judge a function by what an audience or operator sees and by how few rules it needs.

## CONTEXT & GOAL
CMDMX is an open-source macOS lighting console (Rust engine, thin Swift app) for every venue and every kind of show. The owner
stopped building on 2026-12-30 because one subject, letting go of light, needed a new rule with every fix. For that research
grandMA3 onPC 2.5.1.1, Eos (ETCnomad) and MagicQ PC stand on the Mac mini. He wants to use them more widely: **where else does
CMDMX need more rules than a console that has been on stages for years, and where does it behave unlike all of them?** The aim is a console that is more robust and simpler to make. Features stay: never propose dropping one as
the way out. Where something seems impossible to make without an exception, that is a question for the owner.

CMDMX "as it is" is `origin/main`. Letting go itself is out of scope here (FX-105..110, PBK-25, PBK-47, ENG-10, ENG-28..33, PR 679):
take that study's outcome as given and do not reopen it. Two things in it **may** be looked at, in area 2 only: the sentence of
ENG-33 *looks run by hand do not count in it*, behind which no comparison was found, and the promise of TML-09 that a jump leaves
the stage within one DMX step of playing. The rest of letting go stays closed.

### The areas, counted on `origin/main` (2026-12-31)
| Area (criteria prefix) | Criteria | Lives in (`subprojects/engine/`) | Tests | Fix records | of them letting go | open |
|---|---|---|---|---|---|---|
| Patch and fixture profiles (PAT, LIB) | 112 | `cmdmx-core/src/patch.rs`, `profile.rs`, `library/` | 511 | 39 | 0 | 11 |
| Programmer, Clear, Blind (PRG) | 116 | `programmer.rs`, `engine.rs` | 439 | 12 | 3 | 5 |
| Palettes (PAL) | 37 | `palette.rs` | 112 | 3 | 0 | 1 |
| Cue lists and tracking (CUE) | 81 | `cuelist.rs`, `engine.rs` | 340 | 18 | 1 | 7 |
| Playbacks and faders (PBK) | 54 | `playback.rs`, `engine.rs` | 178 | 25 | 11 | 10 |
| Merge, priorities, masters (ENG, GRM) | 56 | `engine/merge.rs`, `merge.rs`, `intensity.rs`, `engine.rs` | 127 | 12 | 10 | 6 |
| Effects (FX) | 112 | `effect.rs`, `engine.rs` | 477 | 46 | 13 | 14 |
| Timeline (TML) | 38 | `engine/timeline.rs`, `engine/timeline_run.rs` | 177 | 19 | 3 | 9 |
| Show save and load (SHW) | 54 | `show.rs`, `cmdmx-daemon/src/shows.rs` | 210 | 6 | 0 | 0 |
| Output, errors, restart (OUT) | 44 | `cmdmx-protocols/`, `cmdmx-daemon/src/output.rs`, `serial_out.rs`, `main.rs` | 122 | 1 | 0 | 1 |
| Undo (UNDO) | 21 | `undo.rs` | 36 | 7 | 0 | 2 |

Grand master and blackout sit under *Merge*; Blind under *Programmer*; tracking under *Cue lists*. Timecode from outside is not built.

**How this was counted.** Criteria: distinct ids of the prefix that open a bullet in `specs/modules/*.md`. Tests: `fn <prefix>_<n>…` in
the engine workspace (3758 `#[test]` in all). Fix records: all 299 `FIX-nn` that exist (`scripts/records.py --ref origin/main show`,
`FIX-01` to `FIX-310`; below ten the id has two digits) whose `Spec:` line names the prefix, so a fix naming two areas counts in both; *letting go* = its `Spec:` names one of the ids
above; *open* = `Status: todo`. Fix records only exist since reviews were recorded (the oldest is FIX-01, done 2026-11-15), so older
trouble is not in these numbers. FIX-01 to FIX-09 were missed in the first count (ids asked without the zero) and added on 2027-01-01:
they change only the Undo row, by one (FIX-04, UNDO-21); the other eight name no area of this table. No count of "special cases in the code" could be made by a command that means something (words like
*except* in comments gave 17 for `engine.rs` and 0 for most files): that count is made per area, after the comparison (*The question to the code*).

**Where the trouble clusters.** By single criterion: PAT-54 18 fix records, of which 1 is a lamp that blackout cannot darken (FIX-234) and 17 are what came after it: *Update from
library* gives a lamp in an existing show its virtual Dimmer, and that, or its Undo, changed recorded looks; TML-09 (after a jump the
stage is right) 11, FX-108 11 and PBK-47 8 (letting go), FX-26 (an effect across a Go) 9, PBK-17 (fader mode 2) 5, FX-27 (effects track) 5, all five of them from that same update, not from a Go,
FX-63, CUE-13, LIB-47 and UNDO-10 4 each. By code: `cmdmx-core/src/engine.rs` is 17,790 lines with 592 functions; the `Engine` struct
has 69 fields; the file cites 402 distinct criterion ids (PRG 76, FX 66, CUE 52, PAT 39, PBK 34, PAL 25, ENG 21) and 216 of the
2693 commits on `origin/main` touch it (next: `cmdmx-daemon/src/ipc.rs` 200, `main.rs` 185, `playback.rs` 49).

### Ranking
Three things per area: what is seen when it goes wrong, how many rules our making needs, and whether the programs can show it.
What can be shown rests on the grandMA3 try-outs (`letting-go-seen-grandma3.md`): commands issued by a script at set times, levels
read from timed screen crops about 0.5 s apart, so a fade is followed to half a second and a few percent and a steady level exactly;
single ticks cannot be seen. That is **seen** for grandMA3 2.5.1.1. The letting-go
try-outs have since run in the other two as well (2026-12-31), and both can be measured, each in its own way:
**Eos 3.3.11** (`letting-go-seen-eos.md`), Offline without ETC hardware: levels move during a fade; commands go in over OSC on
127.0.0.1 and Eos reports the level of the selected channel about every 0.1 s, one channel per run; screen crops of more channels
to about ±0.2 s. **MagicQ PC 1.9.8.3** (`letting-go-seen-magicq.md`), Demo mode without ChamSys hardware: levels move in the
Outputs window; no remote control was found, so commands are macros in a two-step cue stack and a clock on a playback gives the
time, about ±0.2 s; output to 127.0.0.1 could not be used. Read both files' *Setup* before writing a sheet: they say what was
changed in each program's network settings and what still left the machine.

| # | Area | Seen when wrong | Our rules | Can be shown |
|---|---|---|---|---|
| 1 | What darkens a lamp | blackout is pressed and lamps stay lit; a lamp's profile is updated and recorded looks change | PAT-54: 1 on blackout itself, 17 on the update after it | steady levels: yes |
| 2 | After a jump | rehearsal jumps to a cue, the stage differs from the run | TML-09 11, CUE-13 4 | steady levels and long fades: yes |
| 3 | Effects meeting | a wave jumps, doubles or stops at a Go | FX: 33 fix records outside letting go | only with slow effects (period 8 s or more) |
| 4 | Fader modes and kill (PBK-17, PBK-19) | a colour snaps as a fader closes | 14 outside letting go | yes, but the letting-go study changes this code first |
| 5 | Programmer against playbacks, Blind | the hand does not win, or Blind leaks | 9 outside letting go, 116 criteria | steady levels: yes |
| 6 | Patch edits and profile import (LIB-47 and others) | a lamp answers on the wrong channel | 39, mostly import | **documents only** (profile formats differ per maker) |
| 7 | Show file, restart, errors | the show is gone, or the stage goes dark | 7 | **documents only**, and *Show-proof, apart*; killing a program to see what comes back needs the owner's word |
| 8 | Undo, palettes | an undo changes the stage | 7 and 3 | **documents only** for undo; palettes: steady levels |

The first three are first because they hold the largest clusters that are not letting go, each is seen by a whole room, and each
can be read from a screen. **Area 1's place rests less on its cluster than it seems** (found in review, 2027-01-01): 17 of its 18
records are about one repair, giving a lamp an intensity in a show that already had cues. It stays first because a blackout that
leaves lamps lit is seen by everyone and is read exactly from a screen, and because that repair is itself a question for the
comparison (situation 7); whether it stays first is the owner's to say. 4 waits for the letting-go outcome, since 11 of its 25 fix records are that study's. 5 has many criteria
but few fixes. 6 to 8 cannot be measured this way; they get a reading of the manuals, no try-out.

## TASK
Per area, in the order above: answer the open question from what the makers document, try what stays open in the three programs,
set CMDMX beside it, check our own hard cases against the makers' idea, ask the code one question, and give the owner one
recommendation with the 80/20 list. The strongest signal is where the three programs agree and CMDMX
differs, **also where the owner decided it so** (*Decisions are looked at again*). Where they differ among themselves it is a choice for the owner, not a fault of ours. Finish an area before starting the next; stop after the third and report.

## APPROACH
**The open question comes first.** The areas were ranked by our own fix records and part of the situations below come from our
own faults. Starting there shows how others solve our problem, not whether they have it. So per area, before any situation: what
is this function on each console, what does the maker promise about it, and which few rules carry it? Write that down per console
in a few lines, each *documented*, *seen* or *unknown*. Then the situations. **Last, our hard cases as a check:** if we took the
makers' idea over, would it also cover the criteria with the most fix records in this area, and which of them would no longer
exist? A situation below may be dropped or changed when the open question shows it asks the wrong thing; say so.

Per area four steps: **documents** (re-open every link below; they were read on 2026-12-31 through a tool that summarises, so no
wording here may be quoted without checking), **try-out sheet** in the form of `letting-go-tryout.md`, **try-outs** by a lighter
model under the main session, with the scripts of the letting-go try-outs (`docs/research/tryout-captures/<program>/tools/`, brought into the project by PR 685;
read its `README.md` first: the paths inside the scripts must be changed in a working copy), and **the question to the code**, last and only where it is needed.
Before the first try-out in each program: check again that nothing goes to the network, as those files did. If a program cannot
show a situation, it is "documents only" for that situation.

### Area 1: what darkens a lamp
Open question: what is "dark" on each console? Is intensity something every lamp has, or a channel some lamps lack; and is
blackout one rule on that intensity, or a list of what it reaches? And when a lamp's profile changes in a show that has cues
(an intensity added, a mode changed): what do the recorded cues hold afterwards? Check at the end: PAT-54, both halves.
CMDMX promises: the grand master scales intensity after the merge (ENG-06); a lamp with only colour emitters gets a virtual Dimmer
from its profile, and one without says so (PAT-54, LIB-08, LIB-47..50); a cell follows its lamp (PRG-51).
Situations, same small rig everywhere (a dimmer, an RGB par without dimmer channel, a mover with dimmer and shutter, a bar with
one dimmer and colour cells):
1. The RGB par at full red; blackout. Then the grand master at 50 %.
2. The same par straight after patching: is there an intensity to set, without asking for one?
3. The mover open at full; blackout: does only the dimmer move, or the shutter too?
4. The bar at 50 %, one cell at 50 %: what does that cell send?
5. One lamp exempt from the masters (house light); blackout.
6. A lamp held by the hand, not by a playback; blackout and grand master.
7. The RGB par recorded at full red in two cues and a chase; then its profile is changed to one with an intensity (each console's
   own way: update, replace or morph the fixture). What do the cues play now, and what does undoing the change give back?
   For this situation nothing was looked up yet: **unknown** for every console.

Documented: **Eos** adds Intensity to a colour-only fixture by itself ([ETC support](https://support.etcconnect.com/ETC/Consoles/Eos_Family/Software_and_Programming/Extra_Parameters_in_the_Fixture_Editor_on_Eos_Family_Consoles)),
cells are a share of the master ([Multicell](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/08_Manual_Control/Multicell_Fixtures.htm)),
and *GM Exempt* is a patch attribute ([Patch Attributes](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/06_Patch/Patch_Attributes.htm)).
**MagicQ** makes a virtual dimmer on request or with *Auto VDIMs* ([patching](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/patching.html));
masters and DBO do not touch LTP channels, and a setting says whether the grand master reaches the programmer
([playback](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/playback.html), [settings](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/settings.html)).
**grandMA3** sets per channel and per fixture whether a master reaches it ([DMX channels](https://help.malighting.com/grandMA3/2.5/HTML/ft_insert_dmx.html),
[patch](https://help.malighting.com/grandMA3/2.5/HTML/patch_add_fixtures.html)); a virtual dimmer: not found. Seen (2.5.1.1): a cell
has a brightness of its own without a channel. **Titan** has *VDim* in the personality ([personalities](https://manual.avolites.com/docs/fixture-personalities/));
whether by itself, and what Blackout reaches: not found. QLC+: not looked up.
A try-out must show: steady values after each step, one reading each. Situation 4 tells "multiplied" (25) from "the cell's own" (50).
All of it can be read exactly. Not readable in grandMA3: the bytes sent, only the sheet.

### Area 2: after a jump the stage is right
Open question: what **is** a timeline on each console? Does it press the same buttons as a hand, so that it makes no difference
who started a look, or does it own the looks it plays, as in CMDMX? And what do they promise after a jump, in a list and on a
timeline: exactly the light of playing, or only that the right looks are on? What a timeline is, and whether a jump gives exactly the light of playing, is **unknown**, not looked up; what was
found about jumps is under *Documented* below.
Check at the end: TML-09, and FIX-316 (`records/tasks/FIX-316.md`): a clip that relieves a look of
another timeline, or one run by hand, lets a lower look through; mending it fully broke TML-09's one DMX step in a trial there.
CMDMX promises: a jump fades everything to the target cue's tracked state in that cue's times (CUE-13, CUE-50); on a timeline a
jump leaves the stage as playing would have, within 1 DMX step, for memories and tracking lists; chases and effects start at their
beginning (TML-09).
Situations, one list of six cues with 10 s fades, tracking on (cue 1 lamp A, cue 2 lamp B, cue 3 lamp C only in that cue, cue 5 lamp D):
1. From cue 1 straight to cue 5: are A and B lit?
2. The same jump: in which time does the stage change (the cue's 10 s, a time of its own, a cut)?
3. Back from cue 5 to cue 4: which time, and is cue 4's whole state back?
4. From cue 3 to cue 5: lamp C is no longer held. Does it fade, in which time, or stay?
5. The jump of 1, given 4 s into cue 2's fade: does B go on from where it is?
6. A timeline with three events, the playhead dragged past all three, and back before the first.

Documented: **grandMA3** Goto asserts tracked values, with a choice of whose timing ([playback](https://help.malighting.com/grandMA3/2.5/HTML/cue_playback.html));
timecode has *Assert Previous Events* ([settings](https://help.malighting.com/grandMA3/2.5/HTML/timecode_settings.html), default not stated).
**Eos** plays the whole cue, tracked values included, in a *Go To Cue* time of its own ([Go To Cue](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/[Go_To_Cue].htm));
Back has its own time ([Stop/Back](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/13_Cue_Playback/01_Playback_Fader_Controls/Stop_Back.htm)).
**MagicQ** has the stack option *Recalculate State on Jumps*, on by default in tracking modes
([stack settings](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/cue_stack_settings.html), [cue stacks](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/cue_stacks.html)).
**Titan**: what a jump outputs is not found; a timeline started midway may differ in LTP
([timelines](https://manual.avolites.com/docs/timelines/running-and-editing-timelines/)). Situations 4 and 5: not found for any of them.
QLC+: not looked up.
A try-out must show: the steady state after each jump (1, 3, 6) and, with 10 s fades, the course: 10 s, 5 s, 1 s and a cut differ
by more than two readings. Situation 5: a step of more than 10 % between two readings is a jump, less is a fade going on.

### Area 3: effects meeting each other and meeting a Go
Open question: what is an effect on each console: a value like any other that the usual merge handles, or a layer of its own
on top of levels with rules of its own? And does an effect belong to the cue, or does it run until something stops it?
Check at the end: FX-26, FX-27, FX-63.
CMDMX promises: one effect acts per attribute unless stacked *Add* (ENG-15, FX-62); dimmer shapes of several playbacks (FX-63); an
effect across a Go keeps its clock when it is the same and crossfades when it is not (FX-26, FX-65); effects track (FX-27).
Situations, a dimmer wave of 8 s per cycle on four lamps:
1. Two playbacks each with a wave of another size on the same lamps: the newest, the highest, or the sum?
2. A wave runs; another playback gives the same lamps a plain level.
3. Cue A holds the wave; Go to cue B with the same wave at half size, 10 s fade: does it shrink over 10 s, and does it keep its beat?
4. Cue B holds no effect, but a level.
5. Cue B holds another effect (4 s per cycle).
6. Cue C after it says nothing about the lamps: does the wave go on?
7. The playback's fader at 50 %: half the size, half the level, or both?

Documented: **MagicQ**: one FX per channel, the last touched playback wins, with options; FX and levels are separate
([advanced stacks](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/advanced_cue_stacks.html)); *Zero old FX*, *Track FX*, *Fader Controls FX Size*
([stack settings](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/cue_stack_settings.html)). **Eos**: intensity effects of several sources run together
([HTP](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/14_Effects/Multiple_Intensity_HTP.htm)); a running effect does not
restart on Go; a stored *Stop Effect* ends it ([stopping](https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/14_Effects/Stopping_Effects.htm)).
**grandMA3**: *Auto Stomp* lets a value from another playback stop a phaser ([sequence settings](https://help.malighting.com/grandMA3/2.5/HTML/cue_sequence_settings.html));
two phasers on one attribute: not found. **Titan**: *Shape Behaviour* Overlay or LTP, *Shape Size on Fader*
([playback options](https://manual.avolites.com/docs/cues/playback-options)); shape against shape: not spelled out. Situations 3 and 5: not found for any. QLC+: not looked up.
A try-out must show: with 8 s per cycle there are 16 readings a cycle, so the top and bottom of the wave are read to a few percent
and its beat to half a second. "Sum" against "newest" shows in the tops (1); "shrinks over 10 s" against "at once" in the tops of
the next cycle (3). Not to be told apart: a cut from a fade shorter than a second.

### The question to the code
No general review. Per area, after the comparison, read `origin/main` (`cmdmx-core/src/`, starting where the area's table row
points) to answer one question for each place where CMDMX behaves unlike the programs, or needs more rules than they document:
**what would it cost to make it their way, and which of our rules could then go?** To answer it, name per place:
- the criteria and the branches in the code that exist for one case only (one fixture kind, one mode, one order of events, one
  fix), counted: this is the count the table above lacks;
- state that must be kept in step by hand: two fields that must agree and that more than one function writes;
- the decision behind it, if there is one (`scripts/records.py decisions <word>`), and what it rested on (next section).

It does not review style, naming or file size, proposes no rewrite, and changes nothing. **A finding** is: `file:line` on
`origin/main`; the criterion; what an operator would see, as a stage situation; and for the comparison *documented* (link), *seen*
(program, version, capture) or *unknown*. At most ten per area, the ones seen by most people first.

### Decisions are looked at again
The owner's word (2026-12-31): many rules are recorded as his decision, but he chose between proposals that were not set beside
what other consoles do; his answer was often "look at how our competitors do it", and that was taken as an answer instead of as
an order to look. Counted by words on `origin/main`, a rough measure: of the 209 entries in `DECISIONS.md` 156 name the owner, 21
name grandMA3, Eos, MagicQ or QLC+, and 2 cite a file in `docs/research/`; of the 21 files in `records/decisions/` none names one.
So a decision is **not** exempt. Per area, for every decision that shapes the behaviour compared: say what it rested on
(*documented*, *seen* or *nothing*), and where the programs do otherwise put it to the owner again as a choice, now with what they
do. His decision stands until he changes it. The decisions outside the three areas are `decisions-recheck-brief.md`.

### Show-proof, apart
Whether the engine never stops (no panic, the last frame held on an error, autosave) is not learned from other consoles, so it is
**not part of this study**. It is a small job of its own, to be ordered separately. Its starting points, counted on `origin/main`:
the seven clippy denials are set once in the workspace `Cargo.toml` and all five crates inherit them; 19 `allow(clippy::…)` of
those lints stand outside the `tests/` directories; the daemon has 33 lines that start a thread and 23 that name `catch_unwind`;
the three pure crates read no clock; 6 test files count allocations.

## CONSTRAINTS
- Research only. No change to the engine, the app, the specs, `records/` or any open PR. No push, no PR. The CMDMX app stays shut.
- The owner downloads, installs, accepts licences, makes accounts and approves screen control per program. No light onto the network.
- Three kinds of knowledge stay apart everywhere: **documented** (link), **seen** (program, version), **unknown**. No gap is filled
  with what seems likely. Titan is documents only (it needs an AvoKey); QLC+ is source only.
- Never argue from one kind of venue or user. Never propose dropping a feature.
- One screen at a time: no try-out while another session operates the programs.

## OUTPUT FORMAT
- Per area `docs/research/console-comparison-<area>.md`, English, complete and without a page limit (nothing is left out to make it shorter): the recommendation first, one table of what the
  consoles do per situation, what it would cost us and which rules could go, and what would prove the advice wrong. Results of try-outs in
  `console-comparison-seen-<program>.md`, in the form of `letting-go-seen-grandma3.md`.
- **The 80/20 list**, at the end of each area file and in the message: three short lists. *Before v1*: what gives the most on
  stage for the least making. *After v1*: what can wait. *Left as it is, knowingly*. Two things weighed per item: how many people
  in the room would see it in an ordinary show, and whether a rule can go instead of one being added. The owner decides the lists.
- Per area a message to the owner in Dutch, one screen, plain words, no criterion numbers: the advice and at most three choices,
  each with a stage example and what is common on other consoles.
- The study builds nothing. After the owner's answer a later session turns it into work by the project's own loop: an answered
  choice becomes a changed criterion, then tests, then a build; a finding he lets wait becomes a task in the group `fixes`.
- Commit on the local branch, then stop.

## COST AND LIMITS
Per area about five sessions: one for documents and the sheet (main session; the reading by Sonnet subagents, as for this brief),
one try-out session per program (a lighter model under the main session, as for grandMA3; how long that took was not measured
here), one for the question to the code and the advice (the main model: it is judgement). From the owner: screen control
approved per program, and his answers. **What the study cannot find out:** anything faster than half a second; the bytes grandMA3
would send; how Titan really behaves; behaviour that needs a desk (motor faders, real timecode); why a maker chose as it did; and
in MagicQ anything that needs a command from outside the program.

## VERIFICATION
Before reporting: every claim about a console is checked against its page or a capture, every number against a command run in that
session. Where a finding says two fields can come apart, show that they can, or call it unproven.

## PROPOSAL: HOW WE WORK FROM HERE (for the owner, not part of the study)
Not carried out by this study and changed nowhere yet: it would change `specs/modules/choices.md`, `research.md` and `CLAUDE.md`,
which is the owner's to order when building resumes.
- No question to the owner without a comparison first.
- Every proposal on a card says which console does it so, and whether that is documented or seen.
- Where all consoles compared do the same, CMDMX follows and the owner is told, not asked.
- The owner gets a question only where they differ among themselves, or where we want to differ on purpose.
- What manuals do not settle is tried in the programs before the question is put, not after.
