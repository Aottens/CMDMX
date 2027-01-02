# Try-out sheet: after a jump the stage is right
Area 2 of `console-comparison-brief.md`. Written 2027-01-01 from the makers' documents; run in grandMA3, MagicQ and Eos on 2027-01-02 and corrected after each. What the documents say, with links, is in `console-comparison-jumps.md`; this sheet only fills *seen*.

One session per program, one after another: two sessions cannot work the screen at the same time. A session needs this file, `console-comparison-jumps.md`, the *Setup* of `letting-go-seen-<program>.md`, the *Setup* and *Sheet commands* of
`console-comparison-seen-<program>.md`, and `docs/research/tryout-captures/README.md`. It needs nothing from the conversation that wrote this.

## 1. Rules for the session
- **The owner** starts the session and approves screen control for that one program. You do not download, install, make accounts, accept licences or sign in. If the program asks for any of those, stop and say so.
- You operate only the program of your session. The CMDMX app stays shut. You change nothing in `specs/`, `records/`, `subprojects/`, in the `letting-go-*` files, or in the area 1 text of `console-comparison-seen-<program>.md`. No push, no PR.
- **No light or data on the network.** Before the first try-out read back the output settings (section 8), with a capture, and write down what you found. If an output is on, switch it off **before you patch**; if you cannot tell, stop and say so.
  Read them again after making a new show (Eos brings sACN back on, seen) and **again at the end**, with a capture. No timecode goes out either: leave every *timecode generation* or *send* setting off, and use internal time only.
- **Show files.** Before you start the program: `shasum -a 256` of every show that is there, and copy them to `originals/` in your captures folder. MagicQ saves the show it loads at launch again by itself (seen). Make a **new** show named `jumps`.
  Never save over an existing show. Compare the checksums at the end.
- **Captures** go to `tryout-captures/<program>/jumps/` in the main checkout. They are not committed. Leave everything that is already in `tryout-captures/` alone.
  **Name every capture or log by try-out, run and step** (`5b-run1-2.5s`), not by the time it was taken: the MagicQ captures could only be read beside that session's own transcript.
- **Scripts:** copy `docs/research/tryout-captures/<program>/tools/` to `jumps/tools/` in your captures folder and change the paths there. The originals are a record and stay as they are.
- A box gets only what is in a capture or a log. Otherwise write *cannot* with the reason, or *not seen*. Never what seems likely, and never what this sheet or a manual expects.
- Before you write that a program does not have something, look through the buttons of the window in your own captures and through the program's own help.
- Keep **shown** (what the program shows the operator) and **bytes** (0–255, what would go to the lamp) apart, and say of every series which it is.
- Every timed step is run **twice**. If the two differ by more than the reading error, run it a third time and give all three.
- Stuck after two tries: write down where, go on with the next try-out.
- Commands marked **(seen)** worked on this Mac in an earlier try-out, **(manual)** were read in the maker's pages, **(guess)** is neither: try it, and write down what it really was.

If time runs short, this is the order of worth: 0, 1, 2, 3, 5, 6, 7, 4.

## 2. The rig and the show
Universe 1, from address 1 upwards.

| No | Lamp | Type |
|---|---|---|
| 1–4 | lamps **A, B, C, D**: plain dimmers | Generic Dimmer in all three (seen) |
| 5 | lamp **E**: RGB with an intensity | grandMA3 Generic `LED - RGB` (virtual dimmer, seen); Eos Generic `LED RGB 8B` (virtual intensity, seen); MagicQ Generic `DimRGB` (dimmer channel, seen) |

Lamp E is there for colour, which has no "off": does it come along with a jump? Clock lamps are added per program (section 3).

**List L**, six cues, tracking on, no delays, no follow, on one playback with its fader at full. The fade times differ on purpose: they show *whose* time a jump takes.

| Cue | Record | Fade |
|---|---|---|
| 1 | A 100, E 100 blue | 3 s |
| 2 | B 80 | **20 s** |
| 3 | C 60, recorded **Cue Only** | 4 s |
| 4 | A 50, E red | **7 s** |
| 5 | D 100 | **10 s** |
| 6 | A 0, B 0 | 5 s |

In every cue record only what the table names. After recording cue 3, or when cue 4 is there, open cue 4 and write down **what it holds for lamp C**: the documents say that grandMA3 puts C's old value there. If the program has no Cue Only, record C at 0 in cue 4 by hand
and say so. Look for it first.

**Looks for the timeline**, each on a playback of its own, fader at full:

| Look | Holds | In | Release |
|---|---|---|---|
| P1 Wash | A 60, E 100 blue | 10 s | 10 s |
| P2 Spot | B 100 | 10 s | 10 s |
| P3 Back | C 80, E 100 red | 10 s | 10 s |
| P4 Hand | D 40; never on a timeline | 0 | 10 s |

**Looks for try-out 7**: N = A 100, normal priority, in 0. H1 = A **0**, high priority, in 0, release 5 s. H2 = A **0**, high priority, in 10 s, release 5 s. **H1 and H2 must be LTP** in every program (added after the Eos run): with HTP a 0 never holds against another look of the same priority, and the try-out then measures HTP. Eos makes submasters HTP, MagicQ needs *All chans controlled LTP*.

**Save the show as `jumps-before`** and read the settings back: tracking, priority, fade times, and everything in section 8 that says *write down*.

## 3. Measuring
Unlike area 1 this needs levels over time. Everything is counted from the jump: **t = 0 is the moment the jump command goes out**.

| Program | How | How precise |
|---|---|---|
| **grandMA3** | Commands from a Lua script at set times, logged to 0.01 s (`trial.lua`, seen). Levels from timed screen crops with the script's clock in the picture (seen) | A reading about every 0.5 s. In a 10 s fade that is ±5 %. A cut and a fade shorter than a second look the same |
| **Eos** | Commands over OSC to `127.0.0.1:3037`; Eos reports the level of the selected channel about every 0.1 s (`run.py`, `series.py`, seen) | ±0.1 s and 1 %. **One lamp per run**, so each step is run once per lamp asked for. Screen crops of all lamps: about ±0.2 s |
| **MagicQ** | No command from outside. A two-step cue stack fires macros at set times; a clock lamp on a playback of its own is started by the same macro (seen) | About ±0.2 s, 1–2 %. The time between two frames is whatever the captures give |

**grandMA3, try first:** `GetDMXUniverse(1)` in Lua **(manual)**. `GetDMXValue` gave nothing in the letting-go session, but in area 1 the DMX Sheet filled. If it returns values, log them every 0.05 s: bytes, and exact. If it returns nil, use the crops.

**MagicQ clock:** patch head 6 as the clock, on a playback that fades it from 0 to 100 in 20 s. Start it **with the jump**, in the same macro, so t is clock % / 5. For times after 20 s use a second clock of 50 s on head 7. On the timeline the stack's own timecode is in the
picture as well: put it there.

**Check the ruler before you use it.** First try-out of every session: D alone from 0 to 100 in 10 s, by a plain Go on an empty stage. Write 50 % and 100 %: at which t? In the letting-go session a 4 s fade in grandMA3 was done after about 2.3 s when another look was still going out (seen).
If this plain fade does not take 10 s ± 0.5, find out why before going on.

**What to read.** Give each series as `level@t`. Always the last reading before the jump, the first one after it, and the readings nearest to the times asked. A **step** is more than 10 % between two readings that are at most 0.6 s apart.

## 4. Jumps in a list
Before each: all playbacks off, programmer empty, then the list from its start.

### 0. Played in order: the reference
Go through cues 1 to 6 with Go, each time waiting until the fade is over. Write the steady values, *shown* and *bytes*.

| Cue | A | B | C | D | E intensity, colour |
|---|---|---|---|---|---|
| 1 … 6 | | | | | |

Everything below is compared with **this** table, not with what the cues seem to say.

### 1. From cue 1 straight to cue 5
Cue 1 steady, then the program's *Go to cue 5*. Read A, B, D and E at t = 0, 2, 5, 7, 10, 20 and when steady.
- **Is the end state that of cue 5 in try-out 0?** Above all: is B lit, which stands only in cue 2, and is E red, which stands only in cue 4?
- **Whose time?** The values tell it apart. At t = 5:

| | the target cue's 10 s | the time of the cue that stored it | a fixed 5 s | a cut |
|---|---|---|---|---|
| A (100 → 50, stored in cue 4, 7 s) | 75 | 64 | 50 | 50 |
| B (0 → 80, stored in cue 2, 20 s) | 40 | 20 | 80 | 80 |
| D (0 → 100, stored in cue 5, 10 s) | 50 | 50 | 100 | 100 |

Another time is possible (Eos: a fixed 5 s, seen): then give the time at which each lamp is done. Do it once more with the program's other way of timing a jump (section 8), if it has one.

### 2. From cue 3 straight to cue 5: the skipped zero
Play 1, 2, 3; then to 5. Lamp C is at 60 and goes out only in cue 4, which is skipped. Read C at t = 0, 2, 5, 7, 10 and when steady; the others when steady.
At t = 5 C is 30 with the target's 10 s, 17 with cue 4's 7 s, 0 with 5 s or a cut, and 60 if it stays.

### 3. Back
- **a.** Play 1 to 5, steady; then the program's **Back** once. Read D at t = 0, 1, 2, 5, 7, 10 and everything when steady. D stands in no cue before 5: does it go out? At t = 5 D is 50 in cue 5's 10 s, 29 in cue 4's 7 s, 0 with a short time of its own.
- **b.** Play 1 to 6, steady; then *Go to cue 2*. Read A, B and D as in 1. Steady: is it cue 2 of try-out 0, D out and E blue again?

### 4. The jump in the middle of a fade
Cue 1 steady. **Go** to cue 2 in its own 20 s; **4 s later** *Go to cue 5*. B is then at 16. (Not *Go to cue 2* in Eos: that takes 5 s, and B is then at 64, seen.) Read B at t = 0, 2, 5, 10, 16, 20 from the jump.

| B | t = 5 | t = 10 | t = 16 |
|---|---|---|---|
| its own fade runs on | 36 | 56 | 80 |
| from 16 in the target's 10 s | 48 | 80 | 80 |
| from 16 in a new 20 s | 32 | 48 | 67 |
| from 0 again in 10 s (a step down first) | 40 | 80 | 80 |
| its own fade runs on underneath, and the target fades in over it in 10 s (seen in grandMA3) | 58 | 80 | 80 |

Is there a step at the jump? Eos can tell 36 from 32; in the other two let t = 16 decide. Read t = 2 and 5 closely: 58 or 48 at t = 5 tells the last row from the second.

## 5. Jumps on a timeline
**Timeline T**, 80 s, internal time, in the program's own form, with the looks P1 to P3 started and stopped **as the program records a hand doing it**:

| Time | Event |
|---|---|
| 10 s | P1 on |
| 20 s | P2 on |
| 30 s | P1 off (release) |
| 40 s | P3 on |

**Timeline T-L**, 80 s, if the program can put a cue list on time: list L, cue 1 at 5 s, cue 2 at 15 s, cue 4 at 40 s, cue 5 at 50 s.

First read back and write down every setting that bears on a jump or on the end (section 8), **as found in a new timeline**. Run everything as found; then once more with the setting that treats earlier events the other way.

### 5.0 Played: the reference
Play T from 0 without a jump. Read A, B, C and E at 25, 27.5, 30, 35, 37.5, 40, 45, 47.5, 50 and 60 s. The same for T-L: A, B, D, E at 10, 45, 47.5, 50, 55, 57.5, 60 and 70 s.

### 5.1 The jumps
Each time start at 0, let it run to 5 s, and then jump while it runs. Read at t = 0 (the first reading after), 2.5, 5 and 10 s after the jump, beside what playing gave at that position.

| Jump on T | What it asks |
|---|---|
| a. 5 → 60 | past everything: are P2 and P3 on, and is A out? At once or in a fade? Does A flash by? |
| b. 5 → 25 | into P2's fade in. Playing gives B about 50 and going up. Here B is 50, or 0 and going up, or 100, or stays 0 |
| c. 5 → 35 | into P1's release. Playing gives A about 30 and going down. Here A is 30, or 0, or 60 |
| d. 60 → 5 | back before the first event: is everything out? At once, in the release time, or does it stay? |
| e. 60 → 25 | back between events: does P3 go off, and is E blue again? Read on past 40 as well, where P3's event comes a second time: in Eos it then went **out** (seen) |
| f. as b, with the timeline **paused** | does the stage follow the playhead at all, or only when it plays on? |
| k. 60 → 25, **paused** (added after the grandMA3 run) | the same, backward |
| l. stopped, playhead on 25, then **start** (added after the grandMA3 run) | does a start in the middle bring what came before? |
| m. 5 → 45 (added after the MagicQ run) | only where a. gives nothing and b. does not: is it the distance, or that 60 lies after the last event? |

For c. look at P1's playback as well as at lamp A: on and let go in the same moment leaves A at 0 too, and that is not the same as *not fired*.

On T-L: **g.** 10 → 55 (into cue 5's fade) · **h.** 10 → 45 (into cue 4's fade) · **i.** 55 → 10 · **j.** 55 → 2 (before the first cue).

Give each jump one of these words as well, by the readings: *nothing* (until the next event), *right looks, fades from the start*, *right looks at once*, *as playing*, or *other*, with what.

## 6. Does it matter who started a look?
On T, P4 never on it.
- **a.** P4 and P2 on **by hand**, steady; then play T from 0. At 20 s its event starts P2, which is already on: does anything change on B? In Eos the event let P2 go (seen).
- **b.** As a, but at 15 s jump back to 5. Are P4 and P2 still on? Then jump to 60 and back to 5: is P2, which the timeline has now also started, still on? And P4?
- **c.** Play from 0. At 25 s release P2 **by hand**. Play on to 45: does B stay out? Then jump to 47: is P2 on again?
- **d.** P4 on by hand, play to 60, then **stop** the timeline, and after that switch it **off** (two steps if the program has two). What goes out, in which time, and what stays?

## 7. Our own hard cases, last
**FIX-316.** Lamp A. N on, H1 on, steady: A must read 0 (N is covered). If it does not, the priority is not set right: mend that first. Then let H1 go alone once: A must come back to 100. If it does not, the program has switched N off when H1 covered it (grandMA3 does, with *OffWhenOverridden*): write that down, and run the table with that setting off. Let H2 come in alone as well, over N: A must go to 0. And at the end of every run, with H2 fully in, A must be at 0: if it is not, H2 did not relieve H1, and the run is no answer (Eos, seen). Then H1 is let go and H2 comes in **at the same moment**. Both want A at 0. Does the lamp light up in between, and how far? Read every frame for 12 s and give
the **highest value and when**.

| | H1 is let go | H2 comes in | H1 release 5 s: highest A | H1 release 0: highest A |
|---|---|---|---|---|
| a. both by hand | by hand | by hand | | |
| b. a clip relieves a hand | by hand, at the moment of the event | by a timeline | | |
| c. one timeline relieves another | by switching timeline X off | by starting timeline Y, H2 at 0 s | | |
| d. both on one timeline | by its event | by its event | | |

**Before c.** check that switching X off lets H1 go at all. In MagicQ, and in grandMA3 as found, it does not, and A then stays at 0 because H1 is still on: write that down, and do not count it as an answer to c. **With b.** give the time between H1 letting go and H2 starting, from the log: a timeline that starts a little later than the command leaves a gap, and then the gap is what you measure.

Is there any difference between a, b, c and d? That is the question; the height itself is only a measure of it. For b one script sends both commands.

**Not here:** effects, chases and the cells of a bar. They are area 3, or were area 1.

### Also noticed
Anything else, and every place where this sheet was wrong.

## 8. How, per program
### grandMA3 onPC 2.5.1.1
- **Outputs:** Menu → DMX Protocols: Art-Net and sACN *Enable Output* off, interface none (seen).
- **Cues and looks:** `Store Sequence`, `Go+ Sequence n`, `Goto Sequence n Cue m`, `Off Sequence n`, `ClearAll`; times with `Set Sequence n Cue m Property "CueFade" t` and for the release `Set Sequence n Cue "OffCue" Property "CueFade" t` (seen). Cue Only: `Store … /CueOnly` (manual).
- **Back:** `Go- Sequence n` (manual).
- **Write down:** Menu → Preferences and Timings → Timings, *Playback Timings* for Goto, Go-, >>> and <<< (manual: a new setting, default *CueTiming* for the first two). The cue's *Assert* column as found. This decides try-out 1, where the maker's texts contradict each other. Then run try-out 1 again with *Assert* of cue 5
  at *X-Assert*, and if *Playback Timings* can be set otherwise, with that.
- **Timeline:** `Store Timecode n`, `Go Timecode n`, `Top Timecode n`; the playhead with `Set Timecode n Property "Cursor" t` (seen; **not** `"Time"`, which moves every event to t), or by dragging the cursor on screen. Events: record by hand with *Record*, or add a track group, a track with its target, and events (manual).
  Write down which action each event got: *Go+* or *Goto*, and for the end *Off*.
- **Settings to write down:** *Assert Previous Events*, *Switch Off*, *Record Go*, *Playback and Record*, *Ignore Follow*. Run 5 with *Assert Previous Events* as found and the other way; 6d with *Switch Off* both ways.
- Priority High: `Set Sequence n Property "Priority" "High"` (seen).

### Eos 3.3.11, Offline
- **Outputs:** Patch, Protocols: sACN, Art-Net, ArtPoll and Local DMX Disabled (seen). A new show brings sACN back on: switch it off before you patch.
- **Commands:** `/eos/newcmd "<command>#"` (seen). `Go_To_Cue 5#` with underscores (seen in the form `Go_To_Cue 5 / 1#`; spaces gave a syntax error). Back: `/eos/key/stop` on a list that is not fading (seen).
- **Write down:** Setup → User → Manual Timing, *Go to Cue Time* and *Back Time* (manual). As found: 5 s and 1 s (seen).
- **Try-out 1, other way:** `Go_To_Cue 5 Time#` uses the times in cue 5 (manual).
- **Cue Only:** the key `[Q Only/Track]` (seen); `Cue_Only` over OSC failed (seen). Write down whether the show tracks: Setup → System.
- **Looks:** submasters with a time of their own, `Sub n Time <up> Time Manual Time <down>`; on with `/eos/sub/n/fire 1.0`, off with `0.0` (seen). Priority of H1 and H2: P5, the others P4 (seen). Set H1 and H2 to **LTP** in the submaster list (manual); as made they are HTP (seen).
- **Timeline:** an event list, *Show Control*, `[Tab] [11]`: type MTC or SMPTE, **Internal on, External off**, first time 0, last time 80 s, 25 or 30 frames; events with `<Event> [1] [Cue] [1]`, `[Time]` (manual). The internal clock starts at once when it is switched on, so switch it on last, and use *Silent Mode* while you build.
  The jump is `Event 1 / Time 2500#` for 25 s (seen). An event can switch a submaster on and off, but *On* lets go a submaster that is already on (seen, with *Dwell* at *Manual*; try *Hold* too). `Event 1 / Internal Enable#` starts the clock where it stands, `Internal Disable#` freezes it; there is no separate stop (seen). **Save again after building the lists.** If a list cannot be made in Offline, say so.
- **Extra, on T-L:** `[Go to Cue] {Timecode} <t>` for 55 s and 45 s. It is a way of its own to go to the cue that would be playing: does it give the same as setting the clock? First tie list L to T-L, `[Cue] [1] [/] {Execute} {Timecode} [2]` (manual): otherwise Eos looks in the first event list and answers *Timecode Event Not Found* (seen).

### MagicQ PC 1.9.8.3
- **Outputs:** Setup, View DMX I/O: every universe Disabled (seen). Setup, MIDI/Timecode: decode and generation None.
- **Program mode:** Live (Cue Stack), with *Track* `HLF` (seen). Default fade 3 s: set every fade yourself.
- **Macros** (manual; read the letters in the program's help too): `A<pb>` activate, `R<pb>` release, `G<pb>/<cue>` go to a cue, `S<pb>` stop, `I<time>` set internal timecode of the stack. Whether `G` without a fade time uses the cue's time is what try-out 1 finds out. If `G` and the button `GOTO CUE` (seen) could differ, compare them once.
- **Back:** the Pause button steps back in the stack (manual). Is there a macro for it? If not, click it, and take the time from a clock lamp started by hand just before.
- **Write down:** Cue Stack options, *Recalculate State on Jumps* as found. Run 1, 2, 3 and 5g–j with it on Yes and on No. It is a setting per stack, and a new stack does not always start the same (seen: Yes on list L, No on the one-cue stack of T). With No, a jump **from cue 3** gave the whole of cue 5, a jump from cue 1 only cue 5's own values (seen). The manual says that leaving a *Cue Only* cue goes back to the tracked state, which would explain it; a jump 2 → 5 with No would settle it.
- **Zero:** intensities are HTP, so looks with a 0 only count with *All chans controlled LTP* Yes and a high priority (seen). H1 and H2 need both.
- **T-L:** the cues' *Halt* field on *Tc*, internal time (manual). Jump by typing a time and pressing soft button X, by turning encoder X in the Timeline editor (did not respond on the PC, seen), or by `I`. Do a jump once with each: are they the same?
- **T:** a cue stack with one empty cue and a *TC Track*: `RECORD TRACK` while you press the playbacks, then mend the times to those of the sheet (manual). Write down what the track recorded: only the Go presses came in by themselves, the release and the last Go had to be put in by hand (seen). Releasing the timeline's playback does not release what it started (seen).

## 9. What comes back
A section *Area 2: after a jump the stage is right* in `docs/research/console-comparison-seen-<program>.md`, **below area 1, which stays as it is**: version, output settings as found and as left, the settings written down, the ruler check, the filled tables with their series and which run they are from, settings
that were changed and put back, the folder of the captures, what could not be done and why, and where this sheet was wrong. No judgement and no advice. Commit it on the session's own branch, push nothing, then stop.
