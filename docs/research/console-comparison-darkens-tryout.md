# Try-out sheet: what darkens a lamp
Area 1 of `console-comparison-brief.md`. Written 2027-01-01 from the makers' documents. **grandMA3 and MagicQ were run that day**
(`console-comparison-seen-grandma3.md`, `console-comparison-seen-magicq.md`) and the sheet corrected after each; **Eos was run last** (`console-comparison-seen-eos.md`, which ends with what was wrong in its part of this sheet). What the
documents already say, with links, is in `console-comparison-darkens.md`; this sheet only fills *seen*.

One session per program, one after another: two sessions cannot work the screen at the same time. Order: **grandMA3** (done),
**MagicQ** (done), **Eos** (done). A session needs this file, the *Setup* of `letting-go-seen-<program>.md`, and
`docs/research/tryout-captures/README.md`; it needs nothing from the conversation that wrote this.

## 1. Rules for the session
- **The owner** starts the session and approves screen control for that one program. You do not download, install, make accounts,
  accept licences or sign in. If the program asks for any of those, stop and say so.
- You operate only the program of your session. The CMDMX app stays shut. You change nothing in `specs/`, `records/`,
  `subprojects/` or the earlier `letting-go-*` files and captures.
- **No light on the network.** Before the first try-out, read back the output settings (section 5) and write down what you found.
  If an output is on, or you cannot tell, stop and say so. **Read them again at the end**, with a capture, before you close the program or give the screen back.
- **Make a new show** and name it `darkens`. Do not open or overwrite the letting-go shows. The program may start with one of them loaded: write down
  its checksum (`shasum -a 256`) before you start the program, and compare it at the end. **Copy the show files that are there to `originals/` in your captures folder first**:
  MagicQ saved the show it loaded at launch again by itself (seen).
- Steps that change a type or a patch are done in a **copy** of the show, one per step (`darkens-6a`, `darkens-6c`, …), so `darkens-before` stays as it was.
- A box gets only what is in a capture. Otherwise write *cannot* with the reason, or *not seen*. Never what seems likely, and never what
  this sheet or a manual expects.
- Before every change of type: read which lamp the cursor or the selection is on, and look at the patch right after it. In MagicQ the change hit lamp 13 instead of 2, twice (seen).
- Before you write that a program does not have something, look through the buttons of the window in your own captures: the blocking cue of MagicQ was missed that way.
- Stuck after two tries: write down where, go on with the next try-out.
- Menus and commands below marked **(manual)** were read in the maker's pages; **(seen)** worked on this Mac in the letting-go
  try-outs; **(guess)** is neither: try it, and write down what it really was.

## 2. The rig
The same everywhere, at these numbers, patched from universe 1 address 1 upwards.

| No | Lamp | grandMA3 library | MagicQ library | Eos library |
|---|---|---|---|---|
| 1 | a plain dimmer | Generic Dimmer | Generic Dimmer | Generic Dimmer (the default type) |
| 2, 3 | RGB par, **no dimmer channel** (3 channels) | Generic `LED - RGB` | Generic `LEDRGB`, mode `HTP` | a generic RGB of 3 channels: search, write down its name |
| 4 | mover with separate dimmer and shutter | Martin `MAC Aura` | Martin `Aura`, mode `Standard` (14) | Martin MAC Aura, or write down another |
| 5 | bar: **one dimmer**, cells with colour only | the Ayrton Alienpix-RS used before (seen), or a plainer one | Generic `Led10bar`, mode `DSRGB` (32) | a type with **MC** in its mode and a master intensity |
| 6 | bar: **no dimmer at all**, cells with colour only | a pixel bar with RGB cells only: search | Generic `Led10bar`, mode `RGB` (30) | as 5, but without a master intensity channel |
| 7 | a plain dimmer, the house light | Generic Dimmer | Generic Dimmer | Generic Dimmer |
| 8 | lamp with **only a white emitter**, no dimmer | none found: Generic `LED - White` **has a dimmer channel** (seen) | Generic `LEDWhite`, mode `8bit` | search; not there: skip |

For MagicQ patch three more, because how the colour is patched is the question there: **12** = `LEDRGB` mode `LTP`, **13** = `LEDRGB`
mode `VDIM`, **14** = `LEDWhite` mode `8bit LTP`. The MagicQ names come from the library index on this Mac (1.9.8.3), which lists no dimmer for
2, 3, 6, 8, 12, 13 and 14. Whether a colour channel is HTP or LTP it does not say: read that in the program, for every one of them. **Before you patch, check in the program that 2, 3, 6 and 8 have
no dimmer channel**, and write down the channels of each type.

Set `Auto VDIMs` in MagicQ as you find it and write down which it was (manual: Patch, soft button E); it should be **off** for 2, 3, 6, 8, 12 and 14.

## 3. Measuring
Everything here is a steady value: no clock, no frames. After each step wait **3 seconds**, then make **one** capture with all
asked values in it. File name: `<try-out>-<step>.png`, in `tryout-captures/<program>/darkens/` (untracked: do not commit the pictures).

Of every lamp write down **two** numbers, and never one for the other:
- **shown**: what the program shows the operator as the lamp's level and colour;
- **bytes**: what would go to the lamp, 0–255 per channel.

Why both: a bar at 50 % with a cell at 50 % is 25 % of light either way, but one console sends 128 on the dimmer and 128 on the
cell and another could send 64 on the cell. And a virtual dimmer exists only in the bytes.

| Program | shown | bytes |
|---|---|---|
| grandMA3 | Fixture Sheet, layer **Output** (seen) | **DMX Sheet**, readout Decimal: fills without MA hardware (seen) |
| MagicQ | Outputs, `VIEW HEADS` | Outputs, `VIEW CHANS`, then `VIEW DMX`, then `VIEW VALS` (manual). **Trap:** the heads and intensity views show values from *before* the virtual dimmer. Never take bytes from them. |
| Eos | Live | `[Data]` in Live shows DMX values (manual), and the Output column in Patch (manual: the live intensity only). Whether they fill in Offline is not known. |

**Always the same row for shown and bytes.** In grandMA3 the "other cell" was read from one row on the sheet and from another cell's addresses. Before try-out 3
set cell 1 and then cell 2 by itself, and write down which addresses move.

**First check, before anything else:** lamp 1 at 50 %. Do *shown* and *bytes* both say half (50 %, 127 or 128)? If the bytes stay empty,
say so at the top of your report and go on with *shown* only.

## 4. The try-outs
Before each: all playbacks off, programmer empty, grand master full, blackout off. "Look X" is a cue on a playback with its fader at
full, no fade times.

### 0. What does the patch give?
Right after patching, touch nothing. For 2, 3, 4, 5, 6 and 8 (MagicQ also 12 and 13): is there an intensity to set? Is it there because of
the type, or because the program added one? For the bars: does a cell have one, does the whole bar? Then, where there is one, select lamp 2 and give it **only** an intensity of
100 %, no colour: which colour comes out? Clear, then give it **only** red at full, no intensity: is it lit?

| | intensity there? added by the program? | only intensity: shown, bytes | only red: shown, bytes |
|---|---|---|---|
| 2 | | | |
| 8 | | | |
| 12, 13, 14 (MagicQ) | | | |

And for 4, 5, 6: intensity on the lamp, on the cell, on both, on neither.

"Red at full" means green and blue **at 0, set by you**: in grandMA3 touching red alone brought green and blue along at full (seen).
Write also the bytes of every lamp **at rest**, with nothing playing: a lamp without an intensity stood lit white in grandMA3 (seen).

### 1. Blackout and grand master on a lamp without a dimmer
Look **Red**: 1 at full; 2 red at full (with an intensity of 100 % if it has one); 8 white at full (the same); MagicQ also 12 and 13 as 2, and 14 as 8.

| Step | 1 | 2 | 8 | 12 | 13 | 14 |
|---|---|---|---|---|---|---|
| a. Red on | | | | | | |
| b. grand master 50 % | | | | | | |
| c. grand master 0 | | | | | | |
| d. grand master full, blackout on | | | | | | |
| e. blackout off: is all as in a? | | | | | | |
| f. playback fader of Red at 50 % | | | | | | |

### 2. The shutter under blackout
Lamp 4 by a look: dimmer full, shutter open. Write the bytes of the **dimmer and the shutter** apart: a. before, b. grand master 50 %, c. blackout on, d. off.

### 3. The bar and its cell
Lamp 5, white, in a look.

| Step | bar: shown, bytes | cell 1: shown, bytes | cell 2: shown, bytes |
|---|---|---|---|
| a. bar 100 %, cells as they are | | | |
| b. bar 50 % | | | |
| c. bar 50 %, cell 1 at 50 % | | | |
| d. c with grand master 50 % | | | |
| e. c with blackout on | | | |
| f. bar at 0, cell 1 at 100 % | | | |

Then the same a–f with lamp **6**. Can the whole bar be set at all there, or only its cells? In f: does a cell light while its bar is at 0?

### 4. The house light kept out
Make lamp 7 exempt from the masters, in the program's own way (section 5), and look **House**: 1 and 7 at 100 %.
Bytes of 1 and 7: a. before, b. grand master 50 %, c. blackout on. Then d: 7 set **by hand** to 100 % instead of by the look, blackout on. Is the exemption a thing of the lamp or of the playback?

### 5. The hand
No playback. By hand: 1 at 100 %, 2 red at full (with intensity). a. before, b. grand master 50 %, c. blackout on, d. off.

### 6. A lamp gets an intensity after the show was made
The one that matters most. Lamps 2 and 3 are the same; **only 2 is changed, 3 is the check**. If the program gives an RGB lamp an
intensity from the start (try-out 0), this cannot arise for it: write that down, do 6 with lamp 8 if that one has none. Has every lamp one, then
take the intensity out of the **show's own copy** of the type, if the program can, and say at the top of 6 that the type was changed (so done in grandMA3). Can it not: skip to 7.

**MagicQ:** by the manual lamps 2 and 3 have none, so here 6 can be done as written. After 6a to 6d do **6a once more with lamp 12** (colour as LTP), recorded
beforehand in the same L, C and P: its row before and after.

Record, always on 2 **and** 3, with no intensity (there is none to record):
- **List L**, tracking on: cue 1 red full · cue 2 only lamp 1 at 50 % (says nothing of 2 and 3) · cue 3 green full, red 0.
- **Chase C**, two steps: red full · blue full, stepped by hand.
- **Look P**: a colour palette (preset) *Amber* = red 100, green 50, applied to 2 and 3.

Write the bytes of 2 and 3 for L1, L2, L3, C1, C2, P. They must be the same for both; if not, mend the show first. **Save the show** as `darkens-before`.

**6a.** Change lamp 2 to a type **with a dimmer channel** (grandMA3 `LED - RGBI` or `LED - IRGB`; MagicQ `RGBDim` or `DimRGB`; Eos a generic with intensity
and RGB), by the program's own way. What does the program say or ask? Play everything again:

| | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|
| 2 before | | | | | | |
| 2 after | | | | | | |
| 3 after (must not change) | | | | | | |

Then open cue 1 of L and the palette: do they now hold an intensity for lamp 2, and at what level? And L from cue 1 straight to cue 3. And blackout on at L1.
**The palette by hand:** close every editor, clear the programmer, select lamp 2, apply *Amber*; write the colour and the intensity in the programmer, and the bytes. Before the change and after
it. (In grandMA3 this was read only with the preset open for editing, so it settles nothing.)

**6b.** Take the change back with the program's undo. Is there one for this? **One capture of the patch right after the undo**, also when nothing happened. Play the six again: as before? If there is no undo: change the type back the same way and play the six.

**6c.** Load `darkens-before`. Give lamp 2 a **virtual** dimmer instead, without changing its type (MagicQ `SHIFT` + `ADD VDIM`; grandMA3: only if try-out 0 showed
how). The same table, then take it away again, the same table.

**6d.** Load `darkens-before`. Start L, so that cue 1 is **on stage**, and then do 6a. What does lamp 2 do at that moment: keep its light, go dark, or is
the change refused while it plays? One capture **while the patch is still open** after the change, if the bytes can be seen then, and one after leaving it.

### 7. Our own hard cases, last
Only if 6 could be done. In `darkens-before` add, then repeat 6a and compare 2 before and after with 3:
- **i.** A cue that holds the colour at **0** on purpose, after a cue with red: does it stay dark?
- **ii.** List L with tracking **off**: is cue 2 dark for lamp 2 before and after?
- **iii.** A colour effect, red to blue, 8 s, in L cue 1, and a cue after it that blocks (or the program's nearest): does the effect still run where it ran?

### Also noticed
Anything else, and every place where this sheet was wrong.

## 5. How, per program
### grandMA3 onPC 2.5.1.1
Done. What worked and what did not stands in `console-comparison-seen-grandma3.md`, *Sheet commands*. Still open there: the undo of a change of type, and the palette by hand.

### MagicQ PC 1.9.8.3
Done. What worked and what did not stands in `console-comparison-seen-magicq.md`, *Sheet commands*. Still open there: *shown* after the changes of type, and the effect inside L cue 1.

### Eos 3.3.11, Offline
- **Outputs:** Patch, Protocols: sACN Disabled, Art-Net off (seen: sACN had to be switched off). A new show may bring it back: check again after making it.
- **Shows:** `~/Documents/ETC/Eos/ShowArchive/`: two letting-go shows of 2026-12-31 with default names (seen). Save the new show under its own name at once.
- **Level or colour without an intensity:** write down what `[2] [At] [5][0]` does to a lamp that has none. In MagicQ it set the colour to full (seen).
- **Commands:** OSC to `127.0.0.1:3037` with `/eos/newcmd "<command>#"` (seen; `eos/tools/osc.py`). `[2] [At] [Full]`, and `[Record] [Cue] [n]`, `[Go To Cue] [n]` (guess as OSC text).
- **Grand master and blackout:** set a fader to *Grandmaster* in Fader Config, `[Tab] [3][6]`; its third button can be the blackout, and both buttons
  must be pressed together (manual). Move the fader on screen. The Faders page was empty in the letting-go session: set a fader first. OSC `/eos/key/blackout` (guess).
- **Kept out:** Patch, `[7] {Attributes} {GM Exempt}` (manual).
- **Cells:** `[5] [At] [5][0]`, `[5] [.] [1] [At] [5][0]` (manual).
- **Change a type (6a):** Patch, `[2] {Type}`, the new type (manual). *Preserve Native* is off by default; write down what it was. Updating a profile from the
  library is `{Fixtures}`, `{Update Profile}` and shows first what will change (manual); there is nothing to update here.
- **Blocking (7 iii):** `[Block]` on a cue, and next to it `[Assert]` (guess): write down what each asks, and what the cue holds before and after it. Does it then hold an intensity for lamp 2 after the change of type?
- **Undo:** `[Undo]`, or Command History `[Tab] [3][0]` (manual).
- **For 6, if every RGB lamp has an intensity:** record colour **only** in the cue and see whether the lamp is lit when the cue plays. That is the nearest Eos comes to our case.

## 6. What comes back
`docs/research/console-comparison-seen-<program>.md` in the form of `letting-go-seen-grandma3.md`: version, output settings as found and as left, the types used with
their channels, the filled tables, settings that were changed and put back, the folder of the captures, what could not be done and why, and where this sheet was wrong. One
program per file; area 2 and 3 are added to the same file later. Commit it on this branch, push nothing, then stop.
