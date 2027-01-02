# Try-out sheet: effects meeting each other and meeting a Go
Area 3 of `console-comparison-brief.md`. Written 2027-01-02 from the makers' documents; run in grandMA3 (0 to 7 and 9) and in MagicQ (0 to 9) and corrected after each; Eos follows. What the documents say, with links, is in `console-comparison-effects.md`; this sheet only fills *seen*.

One session per program, one after another: two sessions cannot work the screen at the same time. A session needs this file, `console-comparison-effects.md`, the *Setup* of `letting-go-seen-<program>.md`, the *Setup* and *Sheet commands* of
`console-comparison-seen-<program>.md`, and `docs/research/tryout-captures/README.md`. It needs nothing from the conversation that wrote this.

## 1. Rules for the session
- **The owner** approves screen control for that one program. You do not download, install, make accounts, accept licences or sign in. If the program asks for any of those, stop and say so.
- You operate only the program of your session. The CMDMX app stays shut. You change nothing in `specs/`, `records/`, `subprojects/`, in the `letting-go-*` files, in this sheet, or in the texts of areas 1 and 2. No push, no PR.
- **The outputs may be on.** No light rig hangs on this Mac (owner, 2027-01-02), so there is no need to check whether anything is sent. Sending DMX and measuring on it is the better way where the program can: see section 3.
  Write down which output you used. Leave timecode settings as they are.
- **Show files.** Before you start the program: `shasum -a 256` of every show that is there, and copy them to `originals/` in your captures folder. MagicQ saves the show it loads at launch again by itself (seen). Make a **new** show named `effects`.
  Never save over an existing show. Compare the checksums at the end and name every file that differs.
- **Captures** go to `tryout-captures/<program>/effects/` in the main checkout. They are not committed. Leave everything that is already in `tryout-captures/` alone.
  **Name every capture or log by try-out, run and step** (`3a-run1`), not by the time it was taken.
- **Scripts:** start from the newest ones, `tryout-captures/<program>/jumps/tools/` (Eos also `jumps/extra/tools/`). Copy them to `effects/tools/` and change the paths there.
- A box gets only what is in a capture or a log. Otherwise write *cannot* with the reason, or *not seen*. Never what seems likely, and never what this sheet or a manual expects.
- Before you write that a program does not have something, look through the buttons of the window in your own captures and through the program's own help.
- Keep **shown** (what the program shows, in %) and **bytes** (0–255) apart, and say of every series which it is. One of the two is enough for a series; check once, in try-out 0, that they agree.
- Every timed step is run **twice**. If the two differ by more than the reading error, run it a third time and give all three.
- Stuck after two tries: write down where, go on with the next try-out.
- Commands marked **(seen)** worked on this Mac in an earlier try-out, **(manual)** were read in the maker's pages, **(guess)** is neither: try it, and write down what it really was.

Order of worth, if time runs short: 0, 1, 3, 4, 5, 2, 6, 7, 8, 9.

## 2. The rig and the waves
Universe 1.

| No | Lamp | Type |
|---|---|---|
| 1–4 | lamps **A, B, C, D**: plain dimmers | Generic Dimmer in all three (seen) |
| 5 | lamp **E**: a plain dimmer, for cues that say nothing about A–D | Generic Dimmer |
| 6 | free, or a **marker** lamp: a dimmer that the command script sets to another level at every command, so that the log itself holds the command times (seen in MagicQ: exact to one frame) | Generic Dimmer |
| 8 | **M**: a moving head, only for try-out 9 | Martin Mac Aura, standard mode (seen) |

Clock lamps are added per program (section 3).

**A wave** is a dimmer effect in the form of a **sine** that goes evenly from its low to its top and back **in 8 s**, spread evenly over A, B, C, D: A first, B 2 s later, C 4 s, D 6 s. `0–60` means lowest 0 %, top 60 %. The tops stay under 100 on purpose: then a sum can be told from the highest.

**Two kinds.** Most programs can make a wave in two ways. Write down which of the two you get when you make a dimmer wave the program's ordinary way; that one is the **main** kind and every try-out is done with it, unless section 8 names another for your program: then section 8 counts.
- **Absolute:** the wave itself says 0 to 60, whatever level lies below.
- **Relative:** the wave adds to and takes from a level, for instance 30 less to 30 more.

Try-outs 1, 2 and 4 a are done with the **other** kind as well, if the program has it.

**Looks**, each on a playback of its own, fader at full, in 0 s, release 0 s, normal priority:

| Look | Holds |
|---|---|
| W60 | A–D wave 0–60 |
| W30 | A–D wave 0–30, the same 8 s |
| W30H | as W30, **high priority** |
| L20, L80 | A–D plain at 20; plain at 80 |
| L50 | A–D plain at 50 |
| R30 | only if the program has the other kind: the same wave as relative, 30 less to 30 more (60 points from low to top), **without a level of its own** |
| R10 | the same, 10 less to 10 more |

**Cue lists**, tracking on as the program sets it, no delays, no follow, each on a playback of its own with its fader at full:

| List | Cue 1 | Cue 2 | Cue 3 |
|---|---|---|---|
| **S** (size) | wave 0–80, fade **10 s** | the same wave at **half size**, fade 10 s | only E at 50, fade 5 s |
| **V** (to a level) | wave **30–70**, fade 0 | A–D plain at **50**, fade 10 s | – |
| **V0** | wave 0–80, fade 0 | A–D plain at 0, fade 10 s | – |
| **T** (tempo) | wave 0–80, 8 s, fade 0 | wave 0–80 in **4 s**, fade 10 s | – |
| **G** (Go on the way) | A–D plain at 30, fade 0 | wave 0–80, fade 10 s | A–D plain at 30, fade 10 s |

For S cue 2: change nothing but the program's own *Size* to half, and write down between what the lamps then go (0–40, 20–60, 40–80?). In every cue record only what the table names. After recording, read back what each cue holds, effect and level apart.

**Save the show as `effects-before`** before try-out 1, and read the settings of section 8 back from it.

## 3. Measuring
t = 0 is the moment of the command the try-out is about.

| Program | How (from area 2) | How precise |
|---|---|---|
| **grandMA3** | Commands from a Lua script at set times; the program stores a picture of its own screen about every 0.11 s, a reader takes the digits (`trial.lua`, `read.swift`, seen) | ±0.1 s, exact bytes |
| **Eos** | Commands over OSC to `127.0.0.1:3037`; four connections, each with its own user number, report a lamp each about every 0.1 s (`run4.py`, seen) | ±0.1 s, 1 % |
| **MagicQ** | No command from outside. A two-step cue stack fires macros at set times; a clock lamp on a playback of its own is started by the same macro (seen) | about ±0.2 s, 1–2 %. Take as many frames as the captures allow |

**First choice, in every program: read what it sends.** Switch on Art-Net or sACN for universe 1, to this Mac itself (`127.0.0.1`) if the program lets you choose, and log it with `tryout-captures/shared-effects/rx.py` (`python3 -I rx.py out.csv --chan 1,2,3,4 --seconds 30`; seen working with MagicQ: Art-Net, unicast to `127.0.0.1`, a frame about every 30 ms).
It gives exact bytes at every packet, with the wall clock in each row to lay beside the command log. Check it in try-out 0 against what the program shows. If a program will not send (a licence, a demo limit), use the way in the table; do not accept a licence for it.
For `wave.py` rename the columns to `t,A,B,C,D` and work in bytes.

**Four lamps give the whole wave at every moment.** With a sine spread evenly over four lamps, the average of the four is the **centre** of the wave, and the differences A–C and B–D give its **size** and its **beat**. So you need not wait for a top. `tryout-captures/shared-effects/wave.py` does
the sum: give it a csv `t,A,B,C,D` and `--period 8`; it prints centre, half (half the swing), low, top, phase and *shift*. **A steady shift means that the beat is kept.** Column *rest* must be near 0; if it is not, the wave is no clean sine (cut off, or the highest of two), and the levels themselves count.
Copy the script to your own folder; do not change the original.

**Give of every run:** the command log, the csv of the four lamps, and in the report a table with the readings nearest to the times asked: A, B, C, D, centre, low, top, shift.

## 4. Two effects, or an effect and a level
### 0. The ruler
- **a.** W60 alone, for 20 s. Write down: lowest, top, seconds per cycle (must be 8 ± 0.3), is it a sine (*rest* near 0), does A lead, where in its wave does A start, and does it **start** with the command. If the cycle or the shape is wrong, mend that first and say what it took. Then R30 over L50: 20 to 80?
- **b.** L50 alone: shown against bytes.
- **c.** Switch W60 off, wait 3 s, and on again. Does it start at its beginning, or where a clock that ran on would be?

### 1. Two waves
First W60, 8 s later the second. Read from 2 s before to 16 s after.

| | first | second | starts |
|---|---|---|---|
| a | W60 | W30 | 8 s later: both at the same point of their wave |
| b | W60 | W30 | **12 s later: opposite** |
| c | W30 | W60 | 8 s later |
| d | W60 | W30H | 8 s later |
| e | R30 over L50 | R10 | 8 s later, if the program has relative |
| f | R30 over L50 | W30 | 8 s later, if it has both |

What the tops say, when each wave starts at its own beginning:

| | newest wins | highest wins | sum |
|---|---|---|---|
| a | 0–30 | 0–60 | 0–90 |
| b | 0–30 | 20–60, with a bend where they cross | 30–60 |
| c | 0–60 | 0–60 | 0–90 |
| e | 40–60 | – | 10–90 |

After each: **release the second**. Does the first come back at once, and at the beat it would have had (shift as before)?
**First see whether the covered playback was switched off** by the program itself (in grandMA3 it was, by default). If so, write that down and run the release again with the setting for it off.

### 2. A wave and a level
W60 runs. At t = 0 the other playback gives the same lamps a plain level. Read 2 s before to 12 s after.

| | then | the wave goes on untouched | highest wins | the level stands still | the wave moves on top of the level |
|---|---|---|---|---|---|
| a | L20 | 0–60 | 20–60, flat at the bottom | 20 | 20–80, or 0–50 |
| b | L80 | 0–60 | 80 | 80 | up to 100, cut off |

- **c.** The other way round: L20 first, W60 after it. **d.** The same with R30 in place of W60 (over L50, then L20).
- **e.** a and b once more with the setting that decides this (section 8), if there is one.
- After each: release the level. Does the wave come back, at once, in its old beat?

## 5. A Go
Before each: all playbacks off, programmer empty. Let cue 1 run until its fade is over and **give the Go 2 s after A was at its lowest** (a quarter of a wave), so that a restart shows as a shift of 0.25. Without a way to aim: give it at a set time and read the phase.

### 3. The same effect, half the size (list S)
- **a.** Cue 1 from an empty stage, in 10 s. Does the wave come in over the 10 s, or is it there at once? Read centre, low, top at 0.3, 2, 5, 8, 10.
- **b.** Go to cue 2, fade 10 s. Read at 0, 0.3, 2, 4, 5, 6, 8, 10 and 14 s. **Gliding:** the top goes evenly from 80 to its new value, half way at 5 s. **At once:** the new size in the first reading.
  If it is at once, keep a picture that shows the fade time of cue 2, and check in d or in another list that fades do run.
  **The beat:** is the shift the same before, during and after?
  If the shift changes, compare the end with a wave that starts anew at this Go: then the program does not keep the beat but crosses over to a new wave. In c, pick the moment at which an old and a new wave would be **opposite**: then the swing goes through nothing half way if it is a crossover.
- **c.** As b, but Go at another point of the wave: half a wave away from where a new wave starts.
- **d.** Then Go to cue 3, which says nothing about A–D. Does the wave go on, with the same size and beat? Read 16 s.

### 4. From an effect to a level
- **a.** List V. The centre is 50 before and after, so the average of the four lamps should stay at 50. Read at 0, 0.3, 2, 4, 5, 6, 8, 10 and 16. **Does the wave go on while it shrinks, stand still and glide, stop at once, or go on for ever around 50? Does the average dip or rise on the way, and how far?** The dip is the question.
- **b.** List V0: wave 0–80 to a plain 0. Is A–D dark at 10 s?
- **c.** If the wave does **not** end by itself in a or b: that is the answer, write it down. Then end it in the program's own way (section 8) in cue 2, and run a and b again.

### 5. From an effect to another effect (list T)
Go from 8 s to 4 s per cycle, fade 10 s. Read as fast as you can for 14 s, all four lamps. Does the beat go from slow to fast by degrees, at once, or do both run for a while (the swing gets smaller and larger by turns)? Is there a step at the Go? After it: seconds per cycle and size.

### 6. The Go comes while the effect is still coming in (list G)
Cue 1 steady, Go to cue 2 (wave in over 10 s), **3 s later** Go to cue 3. Write the half swing at the second Go, and its **highest value after it**. Does the wave grow on first, or only get smaller? When is it gone?

## 6. Fader, clock and movement
### 7. The playback's fader at 50 %
W60 with its fader at 50; then R30 (on its own fader at 50) over L50 (at full). Half the size, half the level, both, or nothing? Then to 0: is everything still, and what is left? Once more with the program's setting for it, if there is one.

### 8. Do two playbacks keep time?
Give A and C the wave on one playback and B and D on another (W60 split in two), started 3 s apart. Are they then 3 s out of step, or on one clock? Write down whether the program has a switch for it and how it stood.

### 9. Movement: two effects on Pan (lamp M only)
| Look | Holds |
|---|---|
| P0 | M's Dimmer full, Pan at the middle |
| M1 | a Pan sine, 8 s, about 40° (or 15 % of the range) from end to end, relative |
| M2 | a Pan sine, **3 s**, about a third of that, relative, in 0 |
| M2F | as M2, in **10 s** |
| P1 | Pan plain, a quarter of the range from the middle |

P0 and M1 on, steady. Write down Pan as shown.
- **a.** M2 on. Only M2's small fast one, or both together?
- **b.** M2F on. Does M1 stop at the first moment, or give way over the 10 s? Is there a step?
- **c.** M2F up with its fader at 50. Does M1 move half, fully, or not?
- **d.** M1 alone; then P1. Does the movement stop, or go on around the new place?

A series of Pan against time for each; one lamp, so give lowest and highest per wave and the seconds between them.

## 7. What is not here
- **Letting go of an effect** (release, clear): measured in the letting-go study, closed. In all three the wave went on while it shrank (seen); in Eos it can also stand still.
- Chases, effects on a bar's cells, pixel maps, effects after a jump.

### Also noticed
Anything else, and every place where this sheet was wrong.

## 8. How, per program
### grandMA3 onPC 2.5.1.1
- **Outputs:** Menu → DMX Protocols; Art-Net and sACN *Enable Output* were off and the interface none (seen). They may go on.
- **A wave** is a *phaser*: two steps. Absolute: `Fixture 1 Thru 4`, `At 0`, `Next Step`, `At 60` (manual). **The speed counts per step: 8 s per cycle is `At Speed BPM 15`**, not 7.5 (reckoned from the manual; in the letting-go run two steps at the default 60 gave about 2 s, seen). Sine: acceleration and deceleration −100 on both steps, or the sine button of the Phaser Editor (manual);
  typing `At Acceleration -100` is a guess. Spread: `At Phase 0 Thru 360` would give D the same phase as A: check that A–D stand a **quarter** apart, else `At Phase 0 Thru 270` (guess).
- **Relative:** `Attribute "Dimmer" At Relative -30`, `Next Step`, `At Relative 30` (seen in the form `At Relative -100`).
- **Half size in S cue 2:** the editor's *Size*, or store the steps anew at half.
- **Write down:** sequence settings *Auto Stomp* (and the values it offers: the pages name On, and elsewhere Prio), *Off when Overridden*, *Soft LTP*, *Speed Master*, *Priority*; per cue part *Sync*, *Morph*. Run 2 e with *Auto Stomp* the other way. If W60 is switched **Off** when another sequence covers it (*Off when Overridden*, seen in area 2), say so, and run that step again with the setting off.
- **Ending it in V, if needed:** `Stomp` in cue 2, or a relative 0 (manual).
- **Fader:** `FaderMaster Sequence n At 50` (seen). No fader for size was found in the manual; *Speed* and *Rate* exist.
- **Seen in the run of 2027-01-02:** onPC without MA hardware sends no Art-Net and no sACN with the output on, so measure the screen. `At Phase 0 Thru 360` does set A to D a quarter apart. Type the acceleration again once both steps exist. The editor's *Size* took no value: store cue 2 anew.
  *Auto Stomp* is No and *Off when Overridden* Yes as found. **Storing some 15,800 screen pictures in one sitting ended the program** (macOS gave it 211 GB at that moment; that the pictures did it is likely, not proven): for 7 to 9 a picture every 0.3 to 0.5 s is enough.

### MagicQ PC 1.9.8.3
- **Outputs:** Setup, View DMX I/O; every universe was Disabled (seen). They may go on. Program mode Live (Cue Stack), with *Track* `HLF` (seen). Default fade 3 s: set every fade yourself.
- **A wave** is an *FX*: select the heads, ADD FX, category Intensity, a **sine** form; or `1 > 4 @ 0 THRU 60` (manual; needs Setup, View Settings, Keypad, *Auto enter on intensity set* No: if that is not as found, use ADD FX and leave it). Programmer: speed encoder X, size wheel D, spread. **What the speed number means is not written: measure the cycle** and set it to 8 s.
- **The kind** is the *add mode* of the FX: Normal (around the level), Plus, Minus, **Abs** (manual). Write down which one you got. W60 is then level 0 with Plus 60, or Abs; R30 is Normal without a level.
- **Write down:** Setup, *Intensity (HTP) FX Can Add, Subtract* (its own page gives two defaults); *Programmer Overrides FX*; of the stacks *Zero old FX*, *Block FX from other playbacks* (also called *Ignore FX*), *Fader controls FX size*, *Fader controls FX speed*, *Fader controls HTP chans*, *Speed master* and whether speed master 1 is enabled. Run 2 e with *Block FX* on the level's stack, and 7 with *Fader controls FX size* the other way.
- **Ending it in V:** the *F* out of cue 2's *Track*, or *Track out FX* in the cue (manual).
- **Two FX:** the manual says that only one FX acts on a channel, that of the playback touched last. Is it so for intensity as well, and for W30H first and W60 later?

- **Seen in the run of 2027-01-02:** sends Art-Net (unicast, `127.0.0.1`); sACN as found did not reach the logger. The FX speed number is a **quarter** of the cycle: 2.00 s gives 8 s. ADD FX gives *Normal*; Plus was chosen by hand for the W looks. Only one FX acts on a channel, for intensity too.
  *Block FX from other playbacks* makes the level stand still. Not run: *Abs*, 6 with the *F* out of cue 3's *Track*, 8 with *Sync next playback*.

### Eos 3.3.11, Offline

*After the Eos run (2027-01-02), what the text below did not know:*
- *Offline sends no DMX at all, not even to this Mac; the levels were read over OSC.*
- *A Linear wave needs a level under it and starts in the middle, going up. An Absolute one has straight lines.*
- *A plain level in a later cue ends neither kind. Recorded from Live over a running effect, Eos puts a **stop** in the cue by itself; typed in Blind it does not. Do 4 and 6 both ways.*
- *As made, submasters are on HTP and cue lists on LTP.*

- **Outputs:** Patch, Protocols; sACN, Art-Net, ArtPoll and Local DMX were Disabled (seen), and a new show brings sACN back on (seen). That may stay so.
- **Commands:** `/eos/newcmd "<command>#"` (seen). Looks are submasters with times of their own, `Sub n Time <up> Time Manual Time <down>`; on with `/eos/sub/n/fire 1.0`, off with `0.0` (seen). Lists are cue lists on faders; `Go_To_Cue` takes 5 s of its own, so **use the Go key** of the fader.
- **A wave:** the effect list, `[Effect] [Effect]`; a new effect. *Absolute:* type Absolute, two actions, 0 and 60, 4 s each, *Trail* Even, *Grouping* Spread; whether its way from one to the other is a straight line or a sine is not written: read it. *Relative:* type Linear, parameter Intensity, a sine curve, cycle time 8, scale so that it swings 60 points (manual).
  If the shape is a straight line, use it and say so: the average stays right, *rest* does not.
- **The main kind** in Eos is not clear from the manual: do all of 1 to 7 with Linear over a level, and 1, 2, 4 and 5 with Absolute too.
- **Write down**, per effect: *Entry*, *Exit*, their times, *Repeat on Go*, *Continuous run*; per submaster mode, HTP or LTP, priority, *FX off 0*; per cue list HTP or LTP.
- **1 and 2 as made** (submasters HTP, all P4), **then once more with the submasters on LTP**. W30H at P5.
- **Half size in S cue 2:** the *Size* column of Effect Status at 50, then record the cue (manual).
- **Ending it in V:** `Stop Effect` on the channels in cue 2 (manual). A plain level should end an absolute effect and not a relative one (manual): is that so?
- Save again after building; each save makes a file of its own (seen).

## 9. What comes back
A section *Area 3: effects* in `docs/research/console-comparison-seen-<program>.md`, **below what is there, which stays as it is**: version, the output used for measuring, the settings written down, the ruler, the filled tables with their series and which run they are from, settings that were changed and put back,
the folder of the captures, what could not be done and why, and where this sheet was wrong. No judgement and no advice. Commit it on the session's own branch, push nothing, then stop.
