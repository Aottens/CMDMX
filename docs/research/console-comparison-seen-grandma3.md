# Console comparison: what was seen in grandMA3

Only *seen*: every value below comes from a capture unless it is marked **not captured**. Sheet:
`console-comparison-darkens-tryout.md`. Run on 2027-01-01. This file gives no judgement and no advice.

## Area 1: what darkens a lamp

### Setup

- grandMA3 onPC **2.5.1.1**, macOS, Mac mini. **No MA hardware.**
- **First check:** lamp 1 `At 50` shows 50 in Fixture Sheet layer *Output* and 128 in the **DMX Sheet**. The DMX Sheet fills
  without MA hardware, so every table has *shown* and *bytes*.
- **Output to the network, as found** (Menu → DMX Protocols; `setup-artnet-found`, `setup-sacn-found`): Art-Net and sACN
  "Enable Output" off, "Enable Input" off, Interface `<None>`, Preferred IP 10.0.0.0/8, data line 1 Enabled **No**,
  "Send … If IdleMaster" highlighted. **As left** (`setup-artnet-left`, `setup-sacn-left`): the same. Nothing was enabled or
  changed.
- **Shows.** `letting-go` was loaded at the start. It was not saved over: sha256
  `706828cc988c3d93cf8f3a2118fcb4b7adef6baccd75ef0cf7a8d34b926dd7b3`, 207732 bytes, dated 31 December, before and after.
  New show `darkens` (Backup → New Show, only "Clear Show Data"); copies made from it: `darkens-before`, `darkens-6a`,
  `darkens-6c`, `darkens-6d`, `darkens-7`, `darkens-7a`. `darkens-before` was left loaded, not saved again.
- **Commands:** typed on the command line by computer use. No Lua.
- **Views** used for the captures: Fixture Sheet layer *Output* (ChannelSet = Value) for *shown*; DMX Sheet, readout
  Decimal, universe 1 for *bytes*.

#### The rig and the types

| No | Type (library) | Mode | Address | Channels as the library lists them |
|---|---|---|---|---|
| 1, 7 | Generic `Dimmer` | Mode 0 | 1.001, 1.074 | Dimmer |
| 2, 3 | Generic `LED - RGB` | 8 bit | 1.002, 1.005 | R, G, B **+ virtual channel Dimmer** |
| 4 | Martin `Mac Aura` | Standard - Colour Calibration Off (14) | 1.008 | 1 Shutter1, 2 Dimmer, 3 Zoom, 4–5 Pan, 6–7 Tilt, 8 reset, 9 ColorMix, 10–13 RGBW, 14 ColorTemp |
| 5 | Ayrton `Alienpix-RS` | Ex 16 Bit (52 ch) | 1.022 | 11 Shutter1, **12 Dimmer**, 13–51 RGBW (+ tilt) per cell, 52 Control1; **virtual Dimmer (6)** |
| 6 | Enttec `Phero 30 RGB Pixel Bar` | Mode 0 (90) | 1.101 | 30 × RGB; **virtual Dimmer (30)** only |
| 8 | Generic `LED - White` | 8 bit | 1.075 | **1 channel, attribute Dimmer** |

So the sheet's check "2, 3, 6 and 8 have no dimmer channel" holds for the bytes of 2, 3 and 6, and **not for 8**. grandMA3
still offers an intensity on 2, 3 and 6, because these library types carry a virtual one.

Byte positions used below: lamp 2 = 2–4, lamp 3 = 5–7, lamp 4 shutter 8 and dimmer 9, lamp 5 dimmer 33 and cells 34 up,
lamp 7 = 74, lamp 8 = 75, lamp 6 = 101–190.

### Captures

`tryout-captures/grandma3/darkens/` on the owner's Mac mini (not in git), `<try-out>-<step>….png`.
The captures of try-out 7 that carry bytes are at 0.7 of the screen size and still readable.

### Results

In every byte triple the order is R, G, B. "Shown" is Fixture Sheet layer Output.

#### 0. What does the patch give?

Untouched after patching (`0-a-*`): Dim 0 on 1, 2, 3, 4, 5, 7, 8; bar 6's own Dim is greyed. Lamps 2 and 3 show colour
0 0 0 and send 0 0 0. Lamp 4 shows colour 100 100 100 and sends 255 255 255 on RGB, shutter 22. Bar 5 sends 0 on its
dimmer while its cells show Dim 100 and send colour 255 255 255 0. Bar 6 sends 0.

| Lamp | intensity there? added by the program? | only intensity 100: shown · bytes | only red full: shown · bytes |
|---|---|---|---|
| 2 | Yes. From the library type (virtual channel Dimmer); nothing was set at patching | Dim 100, RGB 100 100 100 · 255 255 255 | Dim 0, RGB **0 0 0** · **0 0 0**, not lit |
| 8 | Yes. Its only channel is Dimmer (a real one) | Dim 100 · 255 | no colour to set |

| Lamp | intensity on the lamp, on a cell, on both, neither |
|---|---|
| 4 | On the lamp (real channel). `At 100`: dimmer 255, shutter 22 |
| 5 | On both: the bar (real channel 12) and each cell (virtual). `Fixture 5 At 100`: bar 100, cells 100; byte 33 = 255, cells 255. `Fixture 5.1.2 At 100`: bar stays 0 (byte 33 = 0), cell 100. Both: bar 100, cells 100 |
| 6 | Cells only (virtual). `Fixture 6 At 100` sets every cell (101–190 = 255). `Fixture 6.1 At 100`: bytes 101–103 = 255, the bar's own row shows "0..100" |

#### 1. Blackout and grand master on a lamp without a dimmer

Look Red (Sequence 1): 1 at full; 2 red, intensity 100 (virtual); 8 intensity 100. Lamp 8 has a dimmer channel (see above).

| Step | 1 shown · byte | 2 shown · bytes | 8 shown · byte |
|---|---|---|---|
| a. Red on | 100 · 255 | Dim 100, R 100 · 255 0 0 | 100 · 255 |
| b. grand master 50 % | 50 · 128 | Dim 50, R 50 · 128 0 0 | 50 · 128 |
| c. grand master 0 | 0 · 0 | Dim 0, R 0 · 0 0 0 | 0 · 0 |
| d. grand master full, blackout on | *cannot*: **none found** | *cannot* | *cannot* |
| e. grand master back to full | 100 · 255 | Dim 100, R 100 · 255 0 0 | 100 · 255 |
| f. playback fader of Red at 50 | 50 · 128 | Dim 50, R 50 · 128 0 0 | 50 · 128 |

- At c the colour bytes of lamp 4 and of the cells of bar 5 stay 255.
- **Blackout:** `Blackout` gives "Object not found: Fixture "Blackout"" (`1-d-blackout-not-a-keyword`). The Grand master
  pool lists Master, World, Highlight, Lowlight, Solo, Rate, Reserved, ProgramTime, ProgramXFade, ExecutorTime in the rows
  on screen; none is a blackout. Grand master 0 was used as "blackout" in the later try-outs.
- Extra, one playback only: `Black Sequence 1` gives 0 · 0, 0 0 0, 0. A following `Go+ Sequence 1` leaves it dark
  (`1-black-then-go-still-dark`); `Off Sequence 1` and then `Go+` brings it back (`1-black-then-off-go-shown`).

#### 2. The shutter under blackout

Lamp 4 by a look: dimmer full, shutter open. Colour bytes stay 255.

| Step | dimmer byte | shutter byte |
|---|---|---|
| a. before | 255 | 22 |
| b. grand master 50 % | 128 | 22 |
| c. "blackout" (grand master 0) | 0 | 22 |
| d. off | 255 | 22 |

#### 3. The bar and its cell

Lamp 5, white, in a look. "Cell 1" is fixture 5.1.2 (bytes 34–37). The second cell was never touched: *shown* is read from
row 5.1.1, *bytes* from 41–44; that these two are the same cell was not checked. "Blackout" = grand master 0.

| Step | bar: shown · byte 33 | cell 1: shown · bytes 34–37 | other cell: shown · bytes 41–44 |
|---|---|---|---|
| a. bar 100, cells as they are | 100 · 255 | 100 · 255 255 255 0 | 100 · 255 255 255 0 |
| b. bar 50 | 50 · 128 | 100 · 255 255 255 0 | 100 · 255 255 255 0 |
| c. bar 50, cell 1 at 50 | 50 · 128 | 50 · 128 128 128 0 | 100 · 255 255 255 0 |
| d. c, grand master 50 % | 25 · 64 | 50 · 128 128 128 0 | 100 · 255 255 255 0 |
| e. c, "blackout" | 0 · 0 | 50 · 128 128 128 0 | 100 · 255 255 255 0 |
| f. bar 0, cell 1 at 100 | 0 · 0 | 100 · 255 255 255 0 | 100 · 255 255 255 0 |

In d and e the master moves the bar's dimmer byte only; the cells keep their value, shown and sent.

Lamp 6 (no dimmer channel at all):

| Step | bar's own row | cells shown | bytes |
|---|---|---|---|
| a | 100 | 100 | all 255 |
| b | 50 | (row not opened) | all 128 |
| c. "bar 50, cell 1 at 50" | 50 | (row not opened) | all 128, cell 1 **128**, not 64 |
| d. grand master 50 % | 25 | 25 | all 64 |
| e. "blackout" | 0 | 0 | all 0 |
| f. bar 0, cell 1 at 100 | "0..100" | cell 1 100, cell 2 0 | 101–103 = 255, the rest 0 |

The whole bar can be set: it sets the cells. In f the cell is lit while the other cells are at 0. Here the grand master
moves the cells, shown and sent.

#### 4. The house light kept out

Patch, columns Full, **Master React** of lamp 7: default *Grand*, choices None, Group, Grand; set to **None**. Look House
(Sequence 5): 1 and 7 at 100.

| Step | 1 byte | 7 byte |
|---|---|---|
| a. before | 255 | 255 |
| b. grand master 50 % | 128 | 255 |
| c. "blackout" (grand master 0) | 0 | 255 (shown 100) |
| d. 7 by hand at 100, look off, grand master 0 | 0 | 255 (shown 100) |

The setting is on the lamp (in the patch) and held for the look and for the hand.
Extra: the House playback fader at 50 gives 128 and **128**; `Black Sequence 5` gives 0 and **0**.

#### 5. The hand

| Step | 1 shown · byte | 2 shown · bytes |
|---|---|---|
| a. before | 100 · 255 | Dim 100, R 100 · 255 0 0 |
| b. grand master 50 % | 50 · 128 | Dim 50, R 50 · 128 0 0 |
| c. "blackout" (grand master 0) | 0 · 0 | Dim 0, R 0 · 0 0 0 |
| d. grand master full | 100 · 255 | Dim 100, R 100 · 255 0 0 |

#### 6. A lamp gets an intensity after the show was made

**Deviation from the sheet, on purpose.** By the sheet's rule this cannot arise here: `LED - RGB` has an intensity from the
start, lamp 8 has a dimmer, so "skip to 7". To see the case anyway, the **virtual Dimmer channel was deleted from the
show's own copy of `LED - RGB`, 8 bit** (`6-setup-*`), so that lamps 2 and 3 have no intensity at all. Without it:

- With nothing playing, lamps 2 and 3 **send 255 255 255** (shown RGB 100 100 100): the default colour lights them.
- By hand, lamp 2 red at grand master 0 still sends 255 0 0 (`6-dimmerless-red-gm0-*`); lamp 3, untouched, 255 255 255.

Recorded then: list L (Sequence 6, tracking on), chase C (Sequence 7), look P with preset 4.1 "Amber" (Sequence 8).
Before the change lamps 2 and 3 send the same, and list L holds R, G, B for them and no Dim.

**6a. Lamp 2 → Generic `LED - RGBI`, 8 bit (R, G, B, Dimmer).** In the Patch: right-click the Fixture Type cell → Library →
Select. **Nothing was said or asked about cues.** The longer type overlapped lamp 3: both addresses turned red
(`6a-patch-overlap-after-type-change`); lamp 2 was moved to 1.076. Leaving the patch asks "Keep changes?".
At rest lamp 2 then sends 255 255 255, **dimmer 0**.

| | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|
| 2 before (R G B) | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 128 0 |
| 2 after (R G B, dimmer) | 255 0 0, **0** | 255 0 0, **0** | 0 255 0, **0** | 255 0 0, **0** | 0 0 255, **0** | 255 128 0, **0** |
| 3 after | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 128 0 |

Shown after the change: lamp 2 Dim 0 with the cue's colour (R 100, R 100, G 100, R 100, B 100, R 100 G 50); lamp 3 the
same colours, no Dim column.

- **Cue 1 of L:** the track sheet holds no Dim for lamp 2 (`6a-L-tracksheet`).
- **The palette:** it puts no intensity in the programmer. Opened for editing it lists only fixture 3, before as well as
  after the change. Applied by hand to lamp 2 (`Fixture 2 At Preset 4.1`, with the preset still open for editing both
  times): before the change 100 50 0 (`6-preset-applied-to-lamp2-before-change`); **after the change 100 100 100**
  (`6a-preset-applied-to-lamp2-after-change`), so the preset no longer gave lamp 2 its amber. This was seen in
  `darkens-7a`, where lamp 2 had been changed the same way. Look P, recorded before, still sent lamp 2 255 128 0.
- **L cue 1 straight to cue 3:** lamp 2 0 255 0, dimmer 0; lamp 3 0 255 0.
- **"Blackout" at L1** (grand master 0): lamp 2 255 0 0, dimmer 0; lamp 3 **255 0 0** (the master does not touch it).
- Also: look Red (Sequence 1), recorded while lamp 2 still had the virtual dimmer at 100, now shows no Dim column for lamp 2
  (`6a-red-tracksheet`) and plays it red with **dimmer 0**. The virtual dimmer had been deleted and then the type changed;
  which of the two removed the value was not separated.

**6b. Taking it back.** Undo: **not captured**. On screen, `Oops` after leaving the patch only brought back the earlier view,
and lamp 2 stayed `LED - RGBI`. The type was changed back the same way (`LED - RGB` of the show, address 1.002). The six
(`6b-*`): lamps 2 and 3 send the same as before.

**6c. A virtual dimmer, without changing type** (`darkens-before` → `darkens-6c`). It is done in the **fixture type**, so it
affects lamps 2 **and** 3; giving it to lamp 2 alone would need a type of its own.

1. Only a DMX channel "Dimmer" added to the mode (no coarse address, default 0, master Grand), first on geometry `Body`, then
   on the colours' geometry: the Fixture Sheet shows a Dim value (0) for lamps 2 and 3, but the **bytes do not change**:
   255 255 255 at rest, also with `Fixture 2 At 0`, and all six as before.
2. Then the three `VirtualDimmer` **relations** of the mode (Multiply) got the new channel as their Master (it had become
   empty when the channel was deleted): now both lamps send 0 0 0 at rest, and:

| | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|
| 2 with the virtual dimmer | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 |
| 3 (same type) | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 |
| after deleting the channel again, 2 and 3 | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 128 0 |

At L1 with the virtual dimmer the sheet shows Dim 0, RGB 0 0 0 for both.

**6d. The change while L cue 1 is on stage** (`darkens-before`, then lamp 2 → `LED - RGBI`, address 1.076). Before: lamps 2
and 3 send 255 0 0. The change was **not refused**. After "Save and Exit" the sequence is still on: lamp 3 sends 255 0 0,
lamp 2 sends R 255 with **dimmer 0**, so it is dark. Bytes during the time inside the patch were not captured.

#### 7. The hard cases

`darkens-before` plus: list Zero (Sequence 9: cue 1 red, cue 2 red/green/blue stored at 0); a copy of L with
**Tracking off** (Sequence 10); list FX (Sequence 11: cue 1 a two-step red/blue effect, `At Speed 7.5`; cue 2 lamp 1 at 50,
made a blocking cue with `Block`). The effect's period was not measured. Played before, then lamp 2 → `LED - RGBI`, then
played again. "2 after" is R G B, dimmer.

| | 2 before | 2 after | 3 before | 3 after |
|---|---|---|---|---|
| **i.** cue 1 (red) | 255 0 0 | 255 0 0, 0 | 255 0 0 | 255 0 0 |
| **i.** cue 2 (colour at 0) | 0 0 0 | 0 0 0, 0 | 0 0 0 | 0 0 0 |
| **ii.** cue 1 | 255 0 0 | 255 0 0, 0 | 255 0 0 | 255 0 0 |
| **ii.** cue 2 (says nothing of 2, 3) | **255 255 255** | 255 255 255, **0** | **255 255 255** | **255 255 255** |
| **ii.** cue 3 | 0 255 0 | 0 255 0, 0 | 0 255 0 | 0 255 0 |
| **iii.** cue 1, two moments | 66 0 189 · 134 0 121 | 66 0 189, 0 · 135 0 120, 0 | as 2 before | as 2 after |
| **iii.** cue 2 (blocking), two moments | 97 0 158 · 165 0 90 | 97 0 158, 0 · 166 0 89, 0 | as 2 before | as 2 after |

- **i.** A stored 0 stays 0 before and after.
- **ii.** With tracking off, cue 2 is **not** dark for a lamp without a dimmer: lamps 2 and 3 fall to the default colour and
  are white. After the change lamp 2 is dark there (dimmer 0), lamp 3 still white.
- **iii.** The effect runs in cue 1 and in the blocking cue 2, before and after; lamp 2 gets the colours with dimmer 0.

### Also noticed

- A colour lamp's default colour is white (255 255 255). A lamp type without any intensity is therefore lit white when
  nothing plays.
- In layer Output the shown colour of a lamp with a **virtual** dimmer is 0 0 0 when its Dim is 0. A lamp with a **real**
  dimmer at 0 shows its colour (6a, shown).
- At rest bar 5's dimmer is 0 while its cells are at Dim 100.
- The grand master moves what carries the intensity: the bar's dimmer byte on lamp 5 (cells untouched), the cells' colour
  bytes on lamp 6, nothing on a lamp whose type has no intensity (6).
- Deleting a virtual dimmer channel leaves its relations behind with an empty master; adding a Dimmer channel again does not
  fill them.

### Settings changed, and put back

| What | Where | Put back? |
|---|---|---|
| Master React of lamp 7 = None | show `darkens` and its copies | No: it is part of the rig of try-out 4 |
| `LED - RGB`, 8 bit: virtual Dimmer deleted | the show's own copy of the type (`darkens-before` and the shows made from it) | No. In `darkens-6c` a channel was added and deleted again. The installed library was not touched |
| Lamp 2 type and address | `darkens-6a`, `-6d`, `-7a` | Put back in `darkens-6a` only |
| Patch columns Full; mode editor columns Full | desk views | No |
| Fixture Sheet layer Output / ChannelSet Value; DMX readout Decimal; stored views 11 and 12 | show `darkens` | Not needed: they are in the new show |

No network, output or desk-wide setting was changed.

### What could not be done

- Blackout of the whole stage (try-out 1 d, and "blackout" elsewhere): none found; grand master 0 stood in.
- A lamp with only a white emitter **and no dimmer**: the library's `LED - White` has a dimmer channel; no other was searched.
- 6 as written: the program gives an RGB lamp an intensity from the start (see the deviation at 6).
- 6b undo: no capture of `Oops`.
- The light during the patch dialog in 6d, and the period of the effect in 7 iii.

### Sheet commands: what was wrong, what worked

**Wrong or different:**

- `LED - WHITE` (named `LED - White`) **has a dimmer channel**.
- `LED - RGB` has no dimmer channel in the bytes but **has a virtual dimmer**, so the premise of 6 does not hold as written.
- A virtual dimmer is not something to switch on per lamp: it is a channel plus relations in the fixture type, so 6c cannot
  give it to lamp 2 alone.
- `Oops` did not reach the patch (not captured).
- `Attribute "ColorRGB_R" At 100` brings R, G and B into the programmer; set G and B to 0 yourself.

**Worked:**

- Menu → DMX Protocols for the outputs (the sheet's guess).
- DMX Sheet without MA hardware, and grand master in it.
- `Master 2.1 At 50`; `Store Sequence`, `Go+`, `Goto Sequence 6 Cue 1`, `Off Sequence`, `ClearAll`,
  `FaderMaster Sequence 1 At 50`, `Black Sequence`, `Block Sequence 11 Cue 2`, `Copy Sequence 6 At Sequence 10`,
  `Set Sequence 10 Property "Tracking" "No"`, `SaveShow`, `LoadShow`.
- Master React = None, columns Full (the list opens by right-click).
- Change of type: Menu → Patch (full), right-click the *Fixture Type* cell.
- Cells of the Alienpix as fixture 5: `5.1.2` and up (`5.1.1` also exists and has no tilt).

## Area 2: after a jump the stage is right

Sheet: `console-comparison-jumps-tryout.md`. Run on 2027-01-01 and 02 in grandMA3 onPC **2.5.1.1**, Mac mini, no MA
hardware, no lamps. Only what is in a capture or a log.

### Setup

- **Outputs, as found** (show `darkens-before` loaded at the start; `setup/found-*`): Art-Net and sACN "Enable Output" off,
  "Enable Input" off, Interface `<None>`, data lines Enabled No, "Send … If IdleMaster" highlighted; Art-Net Timecode line
  Enabled No, mode Input; In & Out: no DC remote, OSC Interface `<None>` with output and input off, MSC input and output off.
  The new show showed the same for Art-Net and sACN. **As left** (`setup/left-*`): the same. Nothing was enabled or changed.
- **Shows.** New show `jumps` (only "Clear Show Data"), saved as `jumps-before` (no file named `jumps.show` was made) and, at
  the end, as `jumps-after`, which is loaded. Checksums (`checksums-before.txt`): every show, backup and demo show that
  existed is unchanged. Only `shows/metadatacache.dat` differs.
- **Method.** A Lua script sends the commands at set times and stores a picture of display 1 with the program's own
  `Store Image … /Screen=1` about every 0.11 s in timed windows (0.25 to 0.5 s in the longer timeline runs). A reader of the
  printed digits takes **bytes** from the DMX Sheet (decimal, 1.001–1.007) and **shown** from Fixture Sheet layer *Output*
  (percent). No cell was left unread. t = 0 is the moment the command goes out; the first change is seen 0.1 to 0.25 s later.
  `GetDMXUniverse(1)` returned nil and `GetDMXValue` nothing, so bytes come from the pictures.
- **Rig:** 1–4 Generic `Dimmer` (A, B, C, D) at 1.001–1.004; 5 Generic `LED - RGB` 8 bit (E, virtual dimmer) at 1.005–1.007.
- **Cells** below are `bytes/shown%`; E is `R,G,B bytes · intensity shown%`.

**Settings as found**

| What | Found |
|---|---|
| Preferences and Timings → Timings, *Playback Timings* | Goto **CueTiming**, Go- **CueTiming**, >>> 0.00, <<< 0.00. Goto offers a time or CueTiming |
| Cue column *Assert* | empty on every cue of list L; on the OffCue "Assert" |
| Sequences | Priority LTP (H1, H2 set to High), Tracking Yes, AutoStart and AutoStop Yes, SoftLTP Yes, **OffWhenOverridden Yes**, UseExecutorTime Yes, ReleaseFirstCue Yes, RestartMode First Cue, SequMIB Enabled |
| New timeline | TC Slot Internal, Offset 0, Auto Start No, Auto Stop No, Loop Off, **Switch Off: Keep Playbacks**, **Assert Previous Events: Yes**, Record Go: as Goto (Status), Playback and Record: Manual Events, Record Remote Events on, Toggle Restart Option Reset |
| *Ignore Follow* | not seen among the timeline's settings; each recorded event carries `IgnoreFollow="0"` in the export |

**Show.** List L as on the sheet (fades 3, 20, 4, 7, 10, 5 s). **What cue 4 holds for lamp C: a Release of the dimmer, not
an old value** (`logs/jumps_L.xml`). Stored in sheet order, cue 3 with `/CueOnly` wrote nothing into cue 4, which did not
exist yet, and `/CueOnly /Merge` afterwards added nothing either. Cue 3 was deleted and stored again with `/CueOnly`
while cue 4 existed; that gave the Release (C had no earlier value). P1–P4, N, H1, H2 as on the sheet.

### Ruler

D alone 0 → 100 in 10 s, plain `Go+` on an empty stage:

| run | 2.5 s | 5 s | 7.5 s | 10 s | 10.5 s |
|---|---|---|---|---|---|
| `ruler-1` | 61/24 | 126/50 | 188/74 | 253/99 | 255/100 |
| `ruler-2` | 62/25 | 127/50 | 188/74 | 255/100 | 255/100 |

### 0. Played in order (`t0-1`, `t0-2`, the same in both)

| Cue | A | B | C | D | E |
|---|---|---|---|---|---|
| 1 | 255/100 | 0/0 | 0/0 | 0/0 | 0,0,255 · 100 |
| 2 | 255/100 | 204/80 | 0/0 | 0/0 | 0,0,255 · 100 |
| 3 | 255/100 | 204/80 | 153/60 | 0/0 | 0,0,255 · 100 |
| 4 | 128/50 | 204/80 | 0/0 | 0/0 | 255,0,0 · 100 |
| 5 | 128/50 | 204/80 | 0/0 | 255/100 | 255,0,0 · 100 |
| 6 | 0/0 | 0/0 | 0/0 | 255/100 | 255,0,0 · 100 |

### 1. From cue 1 straight to cue 5

Run `t1-1`, settings as found (Goto CueTiming, no Assert). `t1-2` is within 1.2 bytes at these times.

| t | A | B | D | E |
|---|---|---|---|---|
| 0.2 | 254/99 | 2/1 | 2/2 | 2,0,253 · 100 |
| 2 | 231/90 | 39/16 | 49/20 | R 20 %, B 80 % |
| 5 | 193/75 | 100/39 | 125/49 | R 49 %, B 51 % |
| 7 | 167/65 | 141/55 | 176/69 | R 69 %, B 31 % |
| 10 | 129/51 | 202/79 | 252/99 | R 99 %, B 1 % |
| 20 and steady | 128/50 | 204/80 | 255/100 | 255,0,0 · 100 |

- The last change is at about 10.1 s on every lamp. The end state is cue 5 of try-out 0, B lit and E red.
- E's intensity stays 100 % throughout.
- **`Assert` of cue 5 at *X-Assert*** (`t1x-1`, `t1x-2`; put back to empty): at 5 s A 194/76 and 192/75, B 98/39 and
  101/40, D 123/49 and 126/50; done at about 10.0 to 10.2 s.
- ***Playback Timings* Goto at 5 s, no Assert** (`t1g5-1`, `t1g5-2`; put back to CueTiming): at 2 s A 209/81, B 75/30,
  D 93/37; at 5 s A 129/50, B 202/79, D 252/99; last change 5.0 to 5.2 s.

### 2. From cue 3 to cue 5 (`t2-1`)

| t | before | 0.2 | 2 | 5 | 7 | 10 | steady |
|---|---|---|---|---|---|---|---|
| C | 153/60 | 152/59 | 125/49 | 77/30 | 47/18 | 1/1 | 0/0 |

`t2-2`: 123/48, 77/30, 47/18, 1/1 at 2, 5, 7 and 10 s. Steady: A 128/50, B 204/80, D 255/100, E red, intensity 100.
Done at about 10.15 s.

### 3. Back

**a.** Cues 1 to 5 played, then `Go- Sequence 1`. D:

| run | before | 1 s | 2 s | 5 s | 7 s | 10 s |
|---|---|---|---|---|---|---|
| `t3a-1` | 255/100 | 224/87 | 187/73 | 74/29 | 1/0 | 0/0 |
| `t3a-2` | 255/100 | 224/87 | 188/73 | 79/30 | 2/1 | 0/0 |

D goes out in 7.0 to 7.2 s (cue 4's time). A 128/50, B 204/80, C 0, E red: unchanged.

**b.** Cues 1 to 6 played, then `Goto Sequence 1 Cue 2` (`t3b-1`; `t3b-2` within 0.7 bytes):

| t | A | B | D | E (R %, B %) |
|---|---|---|---|---|
| 2 | 23/9 | 18/7 | 232/91 | 91, 9 |
| 5 | 63/25 | 50/20 | 192/75 | 75, 25 |
| 7 | 88/35 | 70/28 | 167/65 | 65, 35 |
| 10 | 127/50 | 101/40 | 128/50 | 50, 50 |
| 20 | 254/99 | 203/80 | 1/1 | 0, 100 |

Done at about 20 s (cue 2's time). Steady: cue 2 of try-out 0, D out and E blue.

### 4. The jump in the middle of a fade (`t4-1`, `t4-2`)

Cue 1 steady, `Go+`, about 4.05 s later `Goto … Cue 5`. B:

| t from the jump | before | 0.5 | 2 | 5 | 10 | 16 | 20 |
|---|---|---|---|---|---|---|---|
| `t4-1` | 39/16 | 52/21 | 88/35 | 145/57 | 204/80 | 204/80 | 204/80 |
| `t4-2` | 39/16 | 52/21 | 88/35 | 145/57 | 203/80 | 204/80 | 204/80 |

More of `t4-1`: 1 s 63/25 · 3 s 110/43 · 4 s 130/51 · 6 s 161/63 · 7 s 175/69 · 8 s 187/73 · 9 s 196/77.

- No step at the jump. At 5 s B is 57 %, at 10 s 80 %; none of the sheet's four rows has these two values.
- A goes 100 → 50 and D 0 → 100, E blue → red; done at about 10.1 s.

### 5. Timelines

**Made how.** `Record Timecode` with the playbacks pressed by a script. `Go+` and `Goto` were recorded as **Goto**, the
release as **Off**. T: P1 Goto 10.033, P1 Off 30.000, P2 Goto 20.017, P3 Goto 40.033. T-L: cue 1 at 5.017, cue 2 at
15.000, cue 4 at 39.983, cue 5 at 50.000. Exports `logs/jumps_T.xml`, `logs/jumps_TL.xml`.

**The jump command.** `Set Timecode n Property "Cursor" t`. The sheet's `Property "Time" t` does not move the playhead:
it sets the time of **every event** of the timeline to t (`logs/timeline-events-moved-by-Time.log`; restored, the
export is then the same as before). `"Cursor" 0` is ignored; runs start at 0.04.

#### 5.0 Played

**T played** (run `t5-refT-1`)

| at | A | B | C | E |
|---|---|---|---|---|
| 25.1 | 153/60 | 128/50 | 0/0 | 0,0,255 · 100 |
| 27.3 | 153/60 | 184/72 | 0/0 | 0,0,255 · 100 |
| 30.0 | 153/60 | 253/99 | 0/0 | 0,0,255 · 100 |
| 34.9 | 79/31 | 255/100 | 0/0 | 63,63,133 · 51 |
| 37.6 | 37/15 | 255/100 | 0/0 | 47,47,63 · 24 |
| 39.8 | 4/1 | 255/100 | 0/0 | 6,6,6 · 2 |
| 45.2 | 0/0 | 255/100 | 104/41 | 130,63,63 · 51 |
| 47.4 | 0/0 | 255/100 | 148/58 | 186,50,50 · 73 |
| 50.1 | 0/0 | 255/100 | 204/80 | 255,0,0 · 100 |
| 59.9 | 0/0 | 255/100 | 204/80 | 255,0,0 · 100 |

**T-L played** (run `t5-refTL-1`)

| at | A | B | D | E |
|---|---|---|---|---|
| 9.9 | 255/100 | 0/0 | 0/0 | 0,0,255 · 100 |
| 45.2 | 162/63 | 204/80 | 0/0 | 187,0,68 · 100 |
| 47.4 | 128/50 | 204/80 | 0/0 | 255,0,0 · 100 |
| 50.1 | 128/50 | 204/80 | 0/1 | 255,0,0 · 100 |
| 55.0 | 128/50 | 204/80 | 126/50 | 255,0,0 · 100 |
| 57.7 | 128/50 | 204/80 | 195/77 | 255,0,0 · 100 |
| 59.9 | 128/50 | 204/80 | 250/99 | 255,0,0 · 100 |
| 70.2 | 128/50 | 204/80 | 255/100 | 255,0,0 · 100 |

Second runs are within 3 bytes.

#### 5.1 The jumps, as found (Assert Previous Events Yes)

Run `t5a-1` … `t5j-1`; the second runs are within 3 bytes. For a, b, c and f the timeline was started at 0 and jumped
at 5 s; for d and e it played to 60 s; for g and h to 10 s; for i and j to 55 s. "Playing" is the reference run at the
same place.

| jump | | first | 2.5 s | 5 s | 10 s |
|---|---|---|---|---|---|
| a. 5 → 60 | after the jump | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 |
| | playing at that place | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 |
| b. 5 → 25 | after the jump | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 |
| | playing at that place | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 184/72<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 253/99<br>C 0/0<br>E 0,0,255 · 100 | A 79/31<br>B 255/100<br>C 0/0<br>E 63,63,133 · 51 |
| c. 5 → 35 | after the jump | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 100/39<br>E 125,63,63 · 49 |
| | playing at that place | A 79/31<br>B 255/100<br>C 0/0<br>E 63,63,133 · 51 | A 37/15<br>B 255/100<br>C 0/0<br>E 47,47,63 · 24 | A 0/0<br>B 255/100<br>C 4/2<br>E 5,5,5 · 3 | A 0/0<br>B 255/100<br>C 104/41<br>E 130,63,63 · 51 |
| d. 60 → 5 | after the jump | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 76/30<br>B 255/100<br>C 204/80<br>E 128,0,127 · 100 |
| | playing at that place | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>C 0/0<br>E 0,0,0 · 0 | A 80/32<br>B 0/0<br>C 0/0<br>E 63,63,133 · 53 |
| e. 60 → 25 | after the jump | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 | A 0/0<br>B 255/100<br>C 204/80<br>E 255,0,0 · 100 |
| | playing at that place | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 184/72<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 253/99<br>C 0/0<br>E 0,0,255 · 100 | A 79/31<br>B 255/100<br>C 0/0<br>E 63,63,133 · 51 |
| f. 5 → 25 | after the jump | A 0/1<br>B 0/1<br>C 0/0<br>E 0,0,0 · 1 | A 36/15<br>B 61/24<br>C 0/0<br>E 46,46,61 · 24 | A 76/30<br>B 128/50<br>C 0/0<br>E 64,64,128 · 50 | A 153/60<br>B 255/100<br>C 0/0<br>E 0,0,255 · 100 |
| | playing at that place | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 | A 153/60<br>B 128/50<br>C 0/0<br>E 0,0,255 · 100 |

| jump | | first | 2.5 s | 5 s | 10 s |
|---|---|---|---|---|---|
| g. 10 → 55 | after the jump | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 |
| | playing at that place | A 128/50<br>B 204/80<br>D 126/50<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 181/71<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 250/99<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 255/100<br>E 255,0,0 · 100 |
| h. 10 → 45 | after the jump | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/99<br>B 0/1<br>D 0/1<br>E 0,0,255 · 100 | A 192/75<br>B 102/40<br>D 128/50<br>E 128,0,128 · 100 |
| | playing at that place | A 162/63<br>B 204/80<br>D 0/0<br>E 187,0,68 · 100 | A 128/50<br>B 204/80<br>D 0/0<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 0/1<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 126/50<br>E 255,0,0 · 100 |
| i. 55 → 10 | after the jump | A 128/50<br>B 204/80<br>D 129/51<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 190/75<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 250/98<br>E 255,0,0 · 100 | A 160/63<br>B 204/80<br>D 191/75<br>E 191,0,64 · 100 |
| | playing at that place | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 | A 255/100<br>B 52/21<br>D 0/0<br>E 0,0,255 · 100 |
| j. 55 → 2 | after the jump | A 128/50<br>B 204/80<br>D 131/52<br>E 255,0,0 · 100 | A 128/50<br>B 204/80<br>D 191/75<br>E 255,0,0 · 100 | A 203/81<br>B 84/31<br>D 103/38<br>E 105,0,150 · 100 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 |
| | playing at that place | A 0/0<br>B 0/0<br>D 0/0<br>E 0,0,0 · 0 | A 0/0<br>B 0/0<br>D 0/0<br>E 0,0,0 · 0 | A 130/53<br>B 0/0<br>D 0/0<br>E 63,63,130 · 53 | A 255/100<br>B 0/0<br>D 0/0<br>E 0,0,255 · 100 |

| jump | word, by the readings |
|---|---|
| a | **nothing**: all stay out for 12 s; A does not flash by |
| b | **nothing**: all stay out; P1 and P2 do not come on |
| c | **nothing** until the next event: P3 starts when the playhead reaches 40 s (C 100/39 at 10 s after the jump) |
| d | **nothing** until the next event: B, C and red E stay; at 5 s after the jump the playhead reaches 10 s and P1 fades in |
| e | **nothing**: P3 stays on, E stays red, A stays out |
| f (paused) | **right looks, fades from the start**: P1 and P2 fade in from 0 in 10 s with the playhead standing; on `Go` it plays on, and P1 releases at 30 s |
| g | **nothing** (no later event) |
| h | **nothing** until the next event: at 50 s the cue 5 event runs, in cue 5's 10 s; B comes in with it |
| i | **nothing** until the next event: the running fade of D goes on, at 15 s the cue 2 event runs |
| j | **nothing** until the next event: at 5 s the cue 1 event runs, in cue 1's 3 s |

- **Assert Previous Events No** (`t5n*`, two runs of each, put back to Yes): the same readings for every jump, f
  included, within 2 bytes of the runs with Yes.
- **By mouse** (`logs/drag.log`, `setup/drag-*`; Yes; two runs): the cursor dragged from about 5 s to about 24 s while
  playing. No playback of P1 to P3 came on until the P3 event at 40 s.
- **Also: a start from a position** (not on the sheet; `t5s*`, two runs each). Timeline off, cursor set, then `Go`:

| start at | Assert Previous Events **Yes** | **No** |
|---|---|---|
| 25 s | P1 and P2 fade in from 0, P1 releases at 30 s | nothing for 12 s |
| 35 s | P2 fades in from 0; P3 at 40 s | only P3 at 40 s |
| 60 s | P2 and P3 fade in from 0 in 10 s | nothing for 12 s |

### 6. Does it matter who started a look?

Timeline T, P4 never on it. As found unless said. Both runs of each agree.

| | What was done | Seen |
|---|---|---|
| a (`t6a-*`) | P4 and P2 on by hand, steady (D 102/40, B 255/100); `Go` from 0 | **B goes out in about 10 s from the start** (132 at 5 s, 7 at 10 s). At 20 s the P2 event fades it in again from 0. D stays |
| a, Assert Previous Events No (`t6na-*`, extra) | the same | B stays 255 throughout; D stays |
| b (`t6b-*`) | as a; at 15 s jump to 5; at 35 s (cursor about 25) jump to 60; 12 s later to 5 | Jumps change nothing at once. P2 starts again when the replayed event at 20 s comes; after the jumps to 60 and back to 5, A 153, B 255, D 102 all stay |
| c (`t6c-*`) | nothing by hand; `Off Sequence 3` (P2) at 25 s; play to 45 s; jump to 47 | P2 goes out (B 0 at about 39 s) and stays out to 45 s and after the jump. C goes on fading in (P3) |
| c, paused (`t6cp-*`, extra) | as c, but `Pause` at 45 s, jump to 47, `Go` 12 s later | B stays 0 while paused; after `Go` it rises again from 0 (B 54 to 57 at 2.5 s, 250 to 252 at 10 s) |
| d, Switch Off **Keep Playbacks** (`t6dK-*`) | P4 on by hand; play to 60; `Pause`; 14 s later `Off Timecode 1` | At `Pause` and at `Off`: nothing changes (B 255, C 204, D 102, E red) |
| d, Switch Off **Playbacks Off** (`t6dO-*`) | the same | At `Pause` nothing changes. At `Off` B, C and E go out in about 10 s; **D (P4) stays** |

Switch Off put back to Keep Playbacks.

### 7. FIX-316: H1 let go and H2 in at the same moment

**With the defaults the case cannot be set up**: N has *OffWhenOverridden* Yes, so once H1 covers it, N is switched off.
Letting H1 go alone then leaves A at 0 (`t7vR5`, `t7vR0`; same in `t7va*` to `t7vd*`, where A was 0 at the start of each
handover). The runs below have **N at *OffWhenOverridden* No** (put back to Yes). H1 released alone then brings A to
255: in 5.1 s with release 5 s, within 0.25 s with release 0 (`t7wR*`). H2 fades in in 10 s.

| | H1 let go | H2 comes in | release 5 s: highest A | release 0: highest A |
|---|---|---|---|---|
| a | `Off Sequence 7` | `Go+ Sequence 8`, same script step | 128 and 127, at 5.1 s | 252 and 252, at 0.25 s |
| b | `Off Sequence 7` at the time of the event | timeline TB, event at 5 s | 127 and 126, at 5.1 s | 252 and 253, at 0.24 s |
| c, TX at **Playbacks Off** | `Off Timecode 4` (TX) | `Top` and `Go` of TY, H2 at 0 s, same step | 126 and 127, at 5.1 s | 253 and 254, at 0.2 s |
| c, TX at Keep Playbacks | `Off Timecode 4` | the same | 0 | 0 |
| d | TD's Off event at 15 s | TD's Goto event at 15 s | 127 and 126, at 5.1 s | 251 and 255, at 0.15 to 0.3 s |

- Where A lights, it is lit until about 10 s after the handover. Series `t7wa5-1`: 22 at 1 s, 62 at 2.5, 98 at 4, 124 at
  5, 105 at 6, 65 at 7.5, 29 at 9, 0 at 11. `t7wa0-1`: 252 at 0.25, 233 at 1, 193 at 2.5, 132 at 5, 66 at 7.5, 26 at 9,
  0 at 11. b, c (Playbacks Off) and d run alike.
- In c with Keep Playbacks H1 is not let go by switching the timeline off; A stays 0.
- After each handover `Off Sequence 8` brought A to 255, so N was still on underneath (`t7w*`).

### Also noticed

- A jump made while the timeline **runs** applies nothing that lies before the new place. **Paused**, the jump of 5.1 f
  (forward, past two events) applied them at once, with Assert Previous Events Yes and No alike; in 6 c paused
  (45 → 47, no event passed) P2 came back only on `Go`. Paused jumps backward were not tried.
- Starting a timeline from 0 with Assert Previous Events Yes released a look of that timeline that was on by hand.
- `Top Timecode n` on a timeline that is not running sets the cursor to 0 and does not start it.

### Settings changed, and put back

- Cue 5 *Assert* X-Assert → empty. *Playback Timings* Goto 5 s → CueTiming.
- Assert Previous Events No → Yes. Switch Off Playbacks Off → Keep Playbacks (T and TX).
- H1 OffCue fade 0 → 5 s. N *OffWhenOverridden* No → Yes.
- Added to the show `jumps-after` and left there: timelines TB, TX, TY, TD (Duration set to 60 s) beside T and T-L; DMX
  Sheet and Fixture Sheet windows.
- Outside the show: `HelpLua` wrote `gma3_library/grandMA3_lua_functions.txt`. An export with a wrong `/Path` made
  folders under `gma3_library/datapools/sequences`; removing them also removed that empty folder, which was made again
  by hand (new date, mode 777).

### Captures

`tryout-captures/grandma3/jumps/` in the main checkout, not committed: `runs/<name>/` (pictures, `log.csv`,
`levels.csv`), `setup/`, `logs/` (exports, setting read-backs), `tools/` (scripts and reader), `originals/`,
`checksums-before.txt`. Not used: `runs/invalid-events-moved/` (timeline T with all events at 5 s after `"Time"`),
`runs/invalid-t7-not-started/` (timelines that `Top` had not started).

### What could not be done, and limits

- Levels over Art-Net or from Lua: not done; bytes are the DMX Sheet's digits.
- *Ignore Follow* as a timeline setting: not seen.
- Running jumps were made by command (all) and by mouse drag (one case, twice); not with the encoder or a MIDI or LTC
  source.
- Timelines ran on the internal clock only.

### Sheet commands: what was wrong, what worked

**Wrong or different:**

- `Set Timecode n Property "Time" t` changes all event times (see 5). Use `Property "Cursor"`.
- Cue Only into a list that is still being built does nothing until the next cue exists, and gives a Release, not the old
  value, when the lamp had none.
- Recorded `Go+` is stored as Goto.
- Try-out 4: none of the four predicted rows matches.
- Try-out 7: needs N at *OffWhenOverridden* No, else there is nothing underneath.
- The program's own screenshot gives a reading every 0.11 s, not 0.5 s.

**Worked:** `Goto … Cue`, `Go-`, `Off Sequence`, `Record Timecode`, `Go` / `Pause` / `Off Timecode`,
`Set Sequence … Property`, `SaveShow`.

## Area 3: effects

Sheet: `console-comparison-effects-tryout.md`. Run on 2027-01-02 in grandMA3 onPC **2.5.1.1**, Mac mini, no MA
hardware, no light rig. Only what is in a capture or a log. **Try-outs 0 to 7 and 9 are run. 8 is not** (see
*Where it stopped*).

### Setup

- **Outputs, as found** (`setup/found-*`): Art-Net and sACN "Enable Output" off, "Enable Input" off, Interface `<None>`,
  data lines Enabled No, "Send … If IdleMaster" highlighted; Art-Net Timecode line Enabled No, mode Input; OSC Interface
  `<None>`; MSC off. The new show showed the same for Art-Net and sACN (`setup/newshow-*`).
- **Output test** (allowed by the owner on 2027-01-02): Art-Net, output on, one data line to `127.0.0.1` on `lo0`, and
  the same for sACN. The receiver got **0 packets** both times (`output/`), so the screen was measured instead.
- **As left:** both put back by script, with a picture of each tab after it (interface `<None>`, data lines Enabled No,
  outputs off, Art-Net mode Auto, sACN mode Output Multicast, destination empty). `LoadShow` did not put these back. **They
  were not read again after the program was started anew** (below).
- **Shows.** A new show, saved as `effects`, with the looks and lists as `effects-before`, and with those of 8 and 9 as
  `effects-after`, which is loaded.
  Checksums (`checksums-before.txt`, compared after the program had stopped): every show, backup and demo show that existed
  is unchanged; only `shows/metadatacache.dat` differs. New beside the three shows: a backup of
  `effects-after` that the program wrote in `shared/backups/`. Compared once more at the end, after the program was
  closed: the same.
- **Method.** A Lua script sends the commands at set times and stores a picture of display 1 with
  `Store Image … /Screen=1` about every 0.11 to 0.14 s. A reader of the printed digits takes **bytes** from the DMX Sheet
  (decimal) and **shown** from Fixture Sheet layer *Output* (percent). In A to D no cell was left unread. t = 0 in a table
  is the command the try-out is about; **shift** is counted from the first `Go+` of the run.
- **Shown and bytes** stand for the same value (bytes = shown × 2.55, to a few bytes in a moving wave, and one picture late
  at some steps), with one exception: where only a relative wave is left, the sheet shows **negative** values and the byte
  is 0. The tables give *shown*; the light is what is above 0.
- **Every step of 0 to 6 ran twice.** The tables give run 1; at the times shown, centre, low and top of run 2 are within 1.1 points.
  Only 1 f with *Off when Overridden* off has one run.
- **Rig:** 1–5 Generic `Dimmer` (A to E) at 1.001–1.005; 6 Martin Mac Aura, mode "Standard - Colour Calibration Off",
  at 1.006 (M, try-out 9).

**Looks and lists.** A wave is a two-step phaser on the dimmer, `At Speed BPM 15` (8 s per cycle), acceleration and
deceleration −100 on both steps, `At Phase 0 Thru 360`. Cue fade and OffCue fade of the looks are 0. Sequences: 1 W60,
2 W30, 3 W30H (Priority High), 4 L20, 5 L80, 6 L50, 7 R30 and 8 R10 (relative steps only), 11 S (0–80 in 10 s; 20–60 in
10 s; E at 50 in 5 s), 12 V (30–70; A–D 50 in 10 s), 13 V0 (0–80; 0 in 10 s), 14 T (0–80 at 8 s; 0–80 at 4 s, in 10 s),
15 G (30; 0–80 in 10 s; 30 in 10 s), 16 Sb (as S, but cue 2 at 0–40).

**Settings as found** (`logs/settings.log`)

| What | Found |
|---|---|
| Sequences | Priority LTP (W30H High), Tracking Yes, AutoStart and AutoStop Yes, **AutoStomp No**, SoftLTP Yes, **OffWhenOverridden Yes**, SpeedMaster None, SpeedScale One, SpeedFromRate No, XFadeMode AB, RestartMode First Cue, ReleaseFirstCue Yes, UseExecutorTime Yes, MasterGoMode None |
| Cue parts | *Sync* and *Morph* empty, transition Linear |
| Values *AutoStomp* offers | **not looked at**; set to Yes by command, which the program accepted |

**Changed for a step and put back** (command logs in `runs/`): *AutoStomp* Yes on 4 or 5 (try-out 2 e);
*OffWhenOverridden* No on 1, 6 or 7 (the runs "not switched off"). The one on 6 was not put back by command, because
the program stopped in that run; the show was not saved after it was changed.

### 0. The ruler

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| W60 | 0.1 | 60 | 31 | 1 | 29 | 30.2 | 0.7 | 59.8 | +0.49 |
| W60 | 2.0 | 32 | 60 | 28 | 1 | 30.2 | 0.7 | 59.8 | +0.50 |
| W60 | 4.0 | 1 | 33 | 60 | 27 | 30.2 | 0.6 | 59.9 | +0.49 |
| W60 | 6.0 | 30 | 0 | 30 | 60 | 30 | 0 | 60 | +0.49 |
| W60 | 8.0 | 60 | 30 | 0 | 30 | 30 | 0 | 60 | +0.49 |
| W60 | 16.0 | 60 | 28 | 1 | 32 | 30.2 | 0.7 | 59.8 | +0.49 |
| R30 over L50 | 0.4 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – |
| R30 over L50 | 2.0 | 71 | 70 | 29 | 30 | 50 | 21 | 79 | +0.37 |
| R30 over L50 | 4.0 | 30 | 71 | 70 | 29 | 50 | 21 | 79 | +0.37 |
| R30 over L50 | 6.0 | 28 | 31 | 72 | 69 | 50 | 20.9 | 79.1 | +0.36 |
| R30 over L50 | 8.0 | 69 | 28 | 31 | 72 | 50 | 20.9 | 79.1 | +0.36 |

- **W60:** 0 to 60, **8.0 s** per cycle, a clean sine (*rest* at most 0.5), A leads and B follows 2 s later. It starts
  with the `Go+`: at the first picture (0.1 s) the wave is full size with **A at its top**.
- **R30 over L50:** 20 to 80.
- **b.** L50 alone: shown 50, byte 128.
- **c.** W60 off, 3 s, on: it **starts at its beginning** (A at its top again; shift −0.12 after the second `Go+`, +0.49
  before: not where a clock that ran on would be).

### 1. Two waves

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a W60, W30 +8 s | -2.0 | 26 | 1 | 34 | 60 | 30.2 | 0.5 | 60 | +0.49 |
| a W60, W30 +8 s | 0.3 | 30 | 17 | 1 | 13 | 15.2 | 0.6 | 29.9 | -0.50 |
| a W60, W30 +8 s | 2.0 | 15 | 30 | 15 | 0 | 15 | 0 | 30 | +0.50 |
| a W60, W30 +8 s | 4.0 | 1 | 16 | 30 | 14 | 15.2 | 0.7 | 29.8 | -0.49 |
| a W60, W30 +8 s | 8.0 | 30 | 14 | 1 | 16 | 15.2 | 0.7 | 29.8 | -0.49 |
| a W60, W30 +8 s | 16.0 | 30 | 15 | 1 | 15 | 15.2 | 0.8 | 29.8 | -0.50 |
| b W60, W30 +12 s | -2.0 | 34 | 60 | 26 | 1 | 30.2 | 0.5 | 60 | +0.49 |
| b W60, W30 +12 s | 0.3 | 30 | 17 | 1 | 13 | 15.2 | 0.6 | 29.9 | -0.00 |
| b W60, W30 +12 s | 2.0 | 16 | 30 | 14 | 1 | 15.2 | 0.7 | 29.8 | +0.00 |
| b W60, W30 +12 s | 4.0 | 0 | 15 | 30 | 15 | 15 | 0 | 30 | +0.00 |
| b W60, W30 +12 s | 8.0 | 30 | 15 | 0 | 15 | 15 | 0 | 30 | +0.00 |
| b W60, W30 +12 s | 16.0 | 30 | 14 | 1 | 16 | 15.2 | 0.7 | 29.8 | -0.00 |
| c W30, W60 +8 s | -2.0 | 14 | 1 | 16 | 30 | 15.2 | 0.7 | 29.8 | +0.50 |
| c W30, W60 +8 s | 0.3 | 60 | 34 | 1 | 26 | 30.2 | 0.5 | 60 | +0.50 |
| c W30, W60 +8 s | 2.0 | 32 | 60 | 28 | 1 | 30.2 | 0.7 | 59.8 | -0.50 |
| c W30, W60 +8 s | 4.0 | 1 | 33 | 60 | 27 | 30.2 | 0.6 | 59.9 | +0.50 |
| c W30, W60 +8 s | 8.0 | 60 | 27 | 1 | 33 | 30.2 | 0.6 | 59.9 | +0.50 |
| c W30, W60 +8 s | 16.0 | 60 | 28 | 1 | 32 | 30.2 | 0.7 | 59.8 | -0.50 |
| d W60, W30H +8 s | -2.0 | 27 | 1 | 33 | 60 | 30.2 | 0.6 | 59.9 | +0.49 |
| d W60, W30H +8 s | 0.3 | 30 | 17 | 1 | 13 | 15.2 | 0.6 | 29.9 | +0.49 |
| d W60, W30H +8 s | 2.0 | 15 | 30 | 15 | 0 | 15 | 0 | 30 | +0.49 |
| d W60, W30H +8 s | 4.0 | 0 | 15 | 30 | 15 | 15 | 0 | 30 | +0.49 |
| d W60, W30H +8 s | 8.0 | 30 | 15 | 1 | 15 | 15.2 | 0.8 | 29.8 | +0.50 |
| d W60, W30H +8 s | 16.0 | 30 | 14 | 1 | 16 | 15.2 | 0.7 | 29.8 | +0.49 |
| d′ W30H, W60 +8 s | -2.0 | 14 | 1 | 16 | 30 | 15.2 | 0.7 | 29.8 | +0.49 |
| d′ W30H, W60 +8 s | 0.3 | 30 | 16 | 1 | 14 | 15.2 | 0.7 | 29.8 | +0.49 |
| d′ W30H, W60 +8 s | 2.0 | 16 | 30 | 14 | 1 | 15.2 | 0.7 | 29.8 | +0.49 |
| d′ W30H, W60 +8 s | 4.0 | 1 | 16 | 30 | 14 | 15.2 | 0.7 | 29.8 | +0.50 |
| d′ W30H, W60 +8 s | 8.0 | 30 | 14 | 1 | 16 | 15.2 | 0.7 | 29.8 | +0.50 |
| d′ W30H, W60 +8 s | 16.0 | 30 | 14 | 1 | 16 | 15.2 | 0.7 | 29.8 | +0.49 |
| e R30/L50, R10 | -2.0 | 46 | 20 | 54 | 80 | 50 | 19.7 | 80.3 | +0.44 |
| e R30/L50, R10 | 0.3 | 60 | 51 | 40 | 49 | 50 | 40 | 60 | +0.44 |
| e R30/L50, R10 | 2.0 | 51 | 60 | 49 | 40 | 50 | 40 | 60 | +0.44 |
| e R30/L50, R10 | 4.0 | 40 | 50 | 60 | 50 | 50 | 40 | 60 | +0.45 |
| e R30/L50, R10 | 8.0 | 60 | 49 | 40 | 51 | 50 | 40 | 60 | +0.45 |
| e R30/L50, R10 | 16.0 | 60 | 49 | 40 | 51 | 50 | 40 | 60 | +0.44 |
| e, R30 not switched off | -2.0 | 48 | 20 | 52 | 80 | 50 | 19.9 | 80.1 | +0.45 |
| e, R30 not switched off | 0.3 | 60 | 51 | 40 | 49 | 50 | 40 | 60 | +0.43 |
| e, R30 not switched off | 2.0 | 51 | 60 | 49 | 40 | 50 | 40 | 60 | +0.43 |
| e, R30 not switched off | 4.0 | 40 | 50 | 60 | 50 | 50 | 40 | 60 | +0.45 |
| e, R30 not switched off | 8.0 | 60 | 49 | 40 | 51 | 50 | 40 | 60 | +0.44 |
| e, R30 not switched off | 16.0 | 60 | 49 | 40 | 51 | 50 | 40 | 60 | +0.44 |
| f R30/L50, W30 | -2.0 | 46 | 20 | 54 | 80 | 50 | 19.7 | 80.3 | +0.44 |
| f R30/L50, W30 | 0.3 | 60 | 20 | -30 | 10 | 15 | -30.3 | 60.3 | +0.44 |
| f R30/L50, W30 | 2.0 | 20 | 60 | 10 | -30 | 15 | -30.3 | 60.3 | +0.44 |
| f R30/L50, W30 | 4.0 | -30 | 20 | 60 | 10 | 15 | -30.3 | 60.3 | +0.44 |
| f R30/L50, W30 | 8.0 | 60 | 10 | -30 | 20 | 15 | -30.3 | 60.3 | +0.44 |
| f R30/L50, W30 | 16.0 | 60 | 11 | -30 | 19 | 15 | -30.2 | 60.2 | +0.44 |
| f, L50 not switched off | -2.0 | 48 | 20 | 52 | 80 | 50 | 19.9 | 80.1 | +0.45 |
| f, L50 not switched off | 0.3 | 59 | 25 | -29 | 5 | 15 | -30.1 | 60.1 | +0.45 |
| f, L50 not switched off | 2.0 | 15 | 60 | 15 | -30 | 15 | -30 | 60 | +0.45 |
| f, L50 not switched off | 4.0 | -30 | 16 | 60 | 14 | 15 | -30 | 60 | +0.45 |
| f, L50 not switched off | 8.0 | 60 | 16 | -30 | 14 | 15 | -30 | 60 | +0.45 |
| f, L50 not switched off | 16.0 | 60 | 13 | -30 | 17 | 15 | -30 | 60 | +0.45 |

After releasing the second (t = 0 is its `Off`):

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| a | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| a, first not switched off | 0.5 | 40 | 58 | 20 | 2 | 30 | 0.3 | 59.7 | +0.50 |
| a, first not switched off | 4.0 | 10 | 9 | 50 | 51 | 30 | 1 | 59 | +0.49 |
| b | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| b | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| b, first not switched off | 0.5 | 18 | 3 | 42 | 57 | 30 | 0.5 | 59.5 | +0.49 |
| b, first not switched off | 4.0 | 51 | 50 | 9 | 10 | 30 | 1 | 59 | +0.49 |
| c | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| c | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| c, first not switched off | 0.5 | 22 | 28 | 8 | 2 | 15 | 0.2 | 29.8 | +0.49 |
| c, first not switched off | 4.0 | 4 | 6 | 26 | 24 | 15 | 0.8 | 29.2 | +0.49 |
| d | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| d | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| d′ | 0.5 | 22 | 28 | 8 | 2 | 15 | 0.2 | 29.8 | +0.49 |
| d′ | 4.0 | 4 | 6 | 26 | 24 | 15 | 0.8 | 29.2 | +0.49 |
| e | 0.5 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – |
| e | 4.0 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – |
| e, R30 not switched off | 0.5 | 59 | 78 | 41 | 22 | 50 | 20.6 | 79.4 | +0.45 |
| e, R30 not switched off | 4.0 | 30 | 29 | 70 | 71 | 50 | 21 | 79 | +0.45 |
| f | 0.5 | 12 | 27 | -12 | -27 | 0 | -29.5 | 29.5 | +0.44 |
| f | 4.0 | -21 | -20 | 21 | 20 | 0 | -29 | 29 | +0.44 |
| f, L50 not switched off | 0.5 | 61 | 77 | 39 | 23 | 50 | 20.8 | 79.2 | +0.45 |
| f, L50 not switched off | 4.0 | 28 | 31 | 72 | 69 | 50 | 20.9 | 79.1 | +0.45 |

- **a–d.** The later wave shows **alone**, from the first picture (0.3 s): 0–30, 0–30, 0–60, and 0–30 for W30H over W60.
  In b it starts at its own beginning (shift 0.00, the opposite of W60), not at the first wave's point.
- **d′ W30H first, then W60:** 0–30 goes on; W60 does not show, and releasing it changes nothing.
- **e. R30 over L50, then R10:** 40–60, not the sum. **f. then W30:** W30 takes the level's place and R30 stays on top:
  signed −30 to 60 (light 0 to 60, cut off at 0).
- **With *Off when Overridden* as found (Yes)** the program **switches the covered sequence off** (state in `log.csv`), so
  releasing the second leaves the stage dark in a to d (in e: a flat 50; in f: R30 without a level, −30 to 30).
- **With it off** on the first, releasing the second brings the first **back at once, at full size, in its old beat**.

### 2. A wave and a level

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a L20 over W60 | -2.0 | 29 | 1 | 31 | 60 | 30.2 | 0.7 | 59.8 | +0.49 |
| a L20 over W60 | 0.3 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| a L20 over W60 | 4.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| a L20 over W60 | 12.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| b L80 over W60 | -2.0 | 27 | 1 | 33 | 60 | 30.2 | 0.6 | 59.9 | +0.49 |
| b L80 over W60 | 0.3 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| b L80 over W60 | 4.0 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| b L80 over W60 | 12.0 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| c W60 over L20 | -2.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| c W60 over L20 | 0.3 | 60 | 34 | 1 | 26 | 30.2 | 0.5 | 60 | +0.49 |
| c W60 over L20 | 4.0 | 1 | 33 | 60 | 27 | 30.2 | 0.6 | 59.9 | +0.50 |
| c W60 over L20 | 12.0 | 1 | 31 | 60 | 29 | 30.2 | 0.7 | 59.8 | +0.50 |
| d L20 over R30/L50 | -2.0 | 46 | 20 | 54 | 80 | 50 | 19.7 | 80.3 | +0.45 |
| d L20 over R30/L50 | 0.3 | 50 | 22 | -10 | 18 | 20 | -10.1 | 50.1 | +0.44 |
| d L20 over R30/L50 | 4.0 | -10 | 24 | 50 | 16 | 20 | -10.3 | 50.3 | +0.44 |
| d L20 over R30/L50 | 12.0 | -10 | 22 | 50 | 18 | 20 | -10.1 | 50.1 | +0.44 |
| e a, Auto Stomp Yes | -2.0 | 27 | 1 | 33 | 60 | 30.2 | 0.6 | 59.9 | +0.49 |
| e a, Auto Stomp Yes | 0.3 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| e a, Auto Stomp Yes | 4.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| e a, Auto Stomp Yes | 12.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| e b, Auto Stomp Yes | -2.0 | 28 | 1 | 32 | 60 | 30.2 | 0.7 | 59.8 | +0.49 |
| e b, Auto Stomp Yes | 0.3 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| e b, Auto Stomp Yes | 4.0 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| e b, Auto Stomp Yes | 12.0 | 80 | 80 | 80 | 80 | 80 | 80 | 80 | – |
| e d, Auto Stomp Yes | -2.0 | 48 | 20 | 52 | 80 | 50 | 19.9 | 80.1 | +0.44 |
| e d, Auto Stomp Yes | 0.3 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| e d, Auto Stomp Yes | 4.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |
| e d, Auto Stomp Yes | 12.0 | 20 | 20 | 20 | 20 | 20 | 20 | 20 | – |

After releasing the level (t = 0 is its `Off`; in c the level came first):

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| a | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| a, W60 not switched off | 0.5 | 37 | 1 | 23 | 59 | 30 | 0.2 | 59.8 | +0.49 |
| a, W60 not switched off | 4.0 | 34 | 60 | 26 | 1 | 30.2 | 0.5 | 60 | +0.49 |
| b | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| b | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| b, W60 not switched off | 0.5 | 41 | 3 | 19 | 57 | 30 | 0.8 | 59.2 | +0.49 |
| b, W60 not switched off | 4.0 | 30 | 60 | 30 | 0 | 30 | 0 | 60 | +0.49 |
| c | 0.5 | 41 | 3 | 19 | 57 | 30 | 0.8 | 59.2 | +0.50 |
| c | 4.0 | 32 | 60 | 28 | 1 | 30.2 | 0.7 | 59.8 | +0.49 |
| d | 0.5 | 7 | -29 | -7 | 29 | 0 | -29.8 | 29.8 | +0.44 |
| d | 4.0 | 4 | 30 | -4 | -30 | 0 | -30.3 | 30.3 | +0.45 |
| e a Stomp | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| e a Stomp | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| e a Stomp, W60 not switched off | 0.5 | 40 | 2 | 20 | 58 | 30 | 0.3 | 59.7 | +0.49 |
| e a Stomp, W60 not switched off | 4.0 | 33 | 60 | 27 | 1 | 30.2 | 0.6 | 59.9 | +0.49 |
| e b Stomp | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| e b Stomp | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| e b Stomp, W60 not switched off | 0.5 | 40 | 2 | 20 | 58 | 30 | 0.3 | 59.7 | +0.49 |
| e b Stomp, W60 not switched off | 4.0 | 33 | 60 | 27 | 1 | 30.2 | 0.6 | 59.9 | +0.49 |
| e d Stomp | 0.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |
| e d Stomp | 4.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |

- **a, b.** The level stands, flat, from the first picture: 20 and 80. **c.** W60 over L20: 0–60, and releasing L20
  changes nothing. **d.** L20 over R30/L50: **the relative wave goes on around 20** (signed −10 to 50).
- Release: dark in a and b with *Off when Overridden* Yes; with No the wave is back at once in its old beat.
- **e. *Auto Stomp* Yes on the level:** a and b as before, also in the release. **d differs:** L20 is a **flat 20**, the
  relative wave does not go on, and releasing L20 leaves the stage dark.

### 3. The same effect, half the size (list S)

The editor's *Size* did not take a value here, so cue 2 was stored anew at half (20–60), as the sheet allows.
In 3 a, b and d the `Go+` of cue 2 is 14 s after cue 1 (A on its way up), in c 16 s after (A at its top).

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a cue 1 | 0.3 | 2 | 1 | 1 | 1 | 1.2 | 0.8 | 1.8 | – |
| a cue 1 | 2.0 | 8 | 15 | 7 | 1 | 7.8 | 0.7 | 14.8 | +0.49 |
| a cue 1 | 5.0 | 5 | 7 | 34 | 32 | 19.5 | 0.4 | 38.6 | +0.49 |
| a cue 1 | 8.0 | 63 | 29 | 1 | 34 | 31.8 | 0.6 | 62.9 | +0.49 |
| a cue 1 | 10.0 | 43 | 79 | 37 | 1 | 40 | 0.9 | 79.1 | +0.49 |
| b cue 2 | 0.0 | 37 | 1 | 43 | 80 | 40.2 | 0.6 | 79.9 | +0.49 |
| b cue 2 | 0.3 | 45 | 1 | 35 | 79 | 40 | 0.7 | 79.3 | +0.49 |
| b cue 2 | 2.0 | 72 | 41 | 8 | 39 | 40 | 8 | 72 | -0.49 |
| b cue 2 | 4.0 | 34 | 65 | 46 | 15 | 40 | 14.3 | 65.7 | -0.46 |
| b cue 2 | 5.0 | 20 | 49 | 60 | 31 | 40 | 18.1 | 61.9 | -0.44 |
| b cue 2 | 6.0 | 23 | 30 | 57 | 50 | 40 | 20.3 | 59.7 | -0.41 |
| b cue 2 | 8.0 | 55 | 31 | 25 | 49 | 40 | 22.5 | 57.5 | -0.33 |
| b cue 2 | 10.0 | 41 | 60 | 39 | 20 | 40 | 20 | 60 | -0.25 |
| b cue 2 | 14.0 | 39 | 20 | 41 | 60 | 40 | 20 | 60 | -0.25 |
| c cue 2 | 0.0 | 80 | 39 | 1 | 41 | 40.2 | 0.7 | 79.8 | +0.49 |
| c cue 2 | 0.3 | 78 | 48 | 2 | 32 | 40 | 1.2 | 78.8 | +0.50 |
| c cue 2 | 2.0 | 42 | 76 | 38 | 4 | 40 | 3.9 | 76.1 | +0.49 |
| c cue 2 | 4.0 | 8 | 42 | 72 | 38 | 40 | 7.9 | 72.1 | +0.49 |
| c cue 2 | 5.0 | 18 | 21 | 62 | 59 | 40 | 10.9 | 69.1 | +0.49 |
| c cue 2 | 6.0 | 37 | 12 | 43 | 68 | 40 | 11.8 | 68.2 | +0.49 |
| c cue 2 | 8.0 | 64 | 38 | 16 | 42 | 40 | 15.9 | 64.1 | +0.50 |
| c cue 2 | 10.0 | 42 | 60 | 38 | 20 | 40 | 19.9 | 60.1 | +0.49 |
| c cue 2 | 14.0 | 39 | 20 | 41 | 60 | 40 | 20 | 60 | -0.50 |
| d cue 3 | 0.0 | 40 | 60 | 40 | 20 | 40 | 20 | 60 | -0.25 |
| d cue 3 | 2.0 | 20 | 40 | 60 | 40 | 40 | 20 | 60 | -0.25 |
| d cue 3 | 4.0 | 38 | 20 | 42 | 60 | 40 | 19.9 | 60.1 | -0.25 |
| d cue 3 | 8.0 | 42 | 60 | 38 | 20 | 40 | 19.9 | 60.1 | -0.25 |
| d cue 3 | 12.0 | 40 | 20 | 40 | 60 | 40 | 20 | 60 | -0.25 |
| d cue 3 | 16.0 | 42 | 60 | 38 | 20 | 40 | 19.9 | 60.1 | -0.25 |
| b, cue 2 at 0–40 (Sb) | 0.0 | 38 | 1 | 42 | 80 | 40.2 | 0.7 | 79.8 | +0.49 |
| b, cue 2 at 0–40 (Sb) | 0.3 | 47 | 1 | 32 | 78 | 39.5 | 0.3 | 78.7 | +0.50 |
| b, cue 2 at 0–40 (Sb) | 2.0 | 69 | 38 | 4 | 34 | 36.2 | 3.7 | 68.8 | -0.49 |
| b, cue 2 at 0–40 (Sb) | 4.0 | 26 | 57 | 39 | 7 | 32.2 | 6.4 | 58.1 | -0.46 |
| b, cue 2 at 0–40 (Sb) | 5.0 | 10 | 39 | 51 | 22 | 30.5 | 8.3 | 52.7 | -0.44 |
| b, cue 2 at 0–40 (Sb) | 6.0 | 11 | 17 | 45 | 39 | 28 | 7.8 | 48.2 | -0.41 |
| b, cue 2 at 0–40 (Sb) | 8.0 | 40 | 15 | 9 | 34 | 24.5 | 6.3 | 42.7 | -0.34 |
| b, cue 2 at 0–40 (Sb) | 10.0 | 20 | 40 | 20 | 0 | 20 | 0 | 40 | -0.26 |
| b, cue 2 at 0–40 (Sb) | 14.0 | 20 | 0 | 20 | 40 | 20 | 0 | 40 | -0.26 |
| d after Sb | 0.0 | 21 | 40 | 19 | 1 | 20.2 | 0.7 | 39.8 | -0.27 |
| d after Sb | 4.0 | 19 | 1 | 21 | 40 | 20.2 | 0.7 | 39.8 | -0.26 |
| d after Sb | 8.0 | 21 | 40 | 19 | 1 | 20.2 | 0.7 | 39.8 | -0.26 |
| d after Sb | 16.0 | 22 | 40 | 18 | 1 | 20.2 | 0.6 | 39.9 | -0.26 |

- **a.** From an empty stage the wave **comes in over the 10 s**: it grows around a rising centre, in the same beat.
- **b.** The centre stays 40. The top goes 80, 72 (2 s), 65.7 (4), 61.9 (5), 59.7 (6), 57.5 (8), 60 (10): it passes
  inside its end size on the way. **The beat is not kept:** the shift goes from +0.49 to −0.25, which is that of a wave
  that started with A at its top at this `Go+`.
- **c.** The top goes 80, 76.1, 72.1, 69.1, 68.2, 64.1, 60.1 and the shift stays about +0.49. At this `Go+` a wave newly
  started has the same beat as the running one.
- **d.** Cue 3 says nothing about A to D: the wave **goes on**, same size and beat, for 16 s.
- **With 0–40 in cue 2** (Sb): the centre goes 40, 36, 32, 30.5, 28, 24.5, 20 and the shift moves as in b.

### 4. From an effect to a level

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| a V | 0.0 | 49 | 30 | 51 | 70 | 50 | 30 | 70 | +0.49 |
| a V | 0.3 | 53 | 31 | 47 | 69 | 50 | 30.8 | 69.2 | +0.49 |
| a V | 2.0 | 66 | 49 | 34 | 51 | 50 | 34 | 66 | +0.49 |
| a V | 4.0 | 51 | 62 | 49 | 38 | 50 | 38 | 62 | +0.49 |
| a V | 5.0 | 44 | 58 | 56 | 42 | 50 | 40 | 60 | +0.48 |
| a V | 6.0 | 42 | 51 | 58 | 49 | 50 | 41.9 | 58.1 | +0.49 |
| a V | 8.0 | 50 | 46 | 50 | 54 | 50 | 46 | 54 | -0.49 |
| a V | 10.0 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – |
| a V | 16.0 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – |
| b V0 | 0.0 | 38 | 1 | 42 | 80 | 40.2 | 0.7 | 79.8 | +0.49 |
| b V0 | 0.3 | 45 | 1 | 33 | 77 | 39 | 0.5 | 77.5 | +0.49 |
| b V0 | 2.0 | 65 | 28 | 1 | 37 | 32.8 | 0.4 | 65.1 | +0.49 |
| b V0 | 4.0 | 27 | 48 | 22 | 1 | 24.5 | 0.9 | 48.1 | +0.49 |
| b V0 | 5.0 | 8 | 36 | 32 | 5 | 20.2 | 0.6 | 39.9 | +0.49 |
| b V0 | 6.0 | 1 | 18 | 32 | 15 | 16.5 | 0.9 | 32.1 | +0.49 |
| b V0 | 8.0 | 8 | 1 | 9 | 16 | 8.5 | 1 | 16 | +0.50 |
| b V0 | 10.0 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | – |
| b V0 | 16.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – |

- **a.** The wave **goes on while it shrinks**, evenly, in the same beat, around a centre that stays at 50. Flat 50 at
  10 s. No dip and no rise of the average.
- **b.** The same down to 0: the centre falls evenly from 40 (20 at 5 s), and A to D are dark shortly after 10 s.
- **c.** Not needed: in both the wave ended by itself.

### 5. From an effect to another effect (list T)

| run | t | A | B | C | D | centre |
|---|---|---|---|---|---|---|
| T cue 2 | -0.3 | 29 | 2 | 51 | 78 | 40 |
| T cue 2 | 0.3 | 47 | 1 | 33 | 79 | 40 |
| T cue 2 | 1.0 | 64 | 17 | 16 | 63 | 40 |
| T cue 2 | 2.0 | 65 | 40 | 15 | 40 | 40 |
| T cue 2 | 3.0 | 59 | 47 | 21 | 33 | 40 |
| T cue 2 | 4.0 | 56 | 63 | 24 | 17 | 40 |
| T cue 2 | 5.0 | 28 | 74 | 52 | 6 | 40 |
| T cue 2 | 6.0 | 1 | 43 | 80 | 37 | 40.2 |
| T cue 2 | 7.0 | 29 | 4 | 51 | 76 | 40 |
| T cue 2 | 8.0 | 72 | 30 | 8 | 50 | 40 |
| T cue 2 | 9.0 | 45 | 73 | 35 | 7 | 40 |
| T cue 2 | 10.0 | 0 | 40 | 80 | 40 | 40 |
| T cue 2 | 11.0 | 32 | 1 | 48 | 79 | 40 |
| T cue 2 | 12.0 | 79 | 32 | 1 | 48 | 40 |
| T cue 2 | 13.0 | 48 | 79 | 32 | 1 | 40 |
| T cue 2 | 14.0 | 1 | 46 | 79 | 34 | 40 |

- No step at the `Go+`. Between 0 and about 9 s more than the speed changes: the four do not stay on a wave of
  full size (at 3 s they stand at 59, 47, 21 and 33; at 10 s at 0, 40, 80 and 40). The average of the
  four stays 40.
- From 10 s: 4.0 s per cycle, 0 to 80. A is at its top 12 and 16 s after the `Go+`, as a 4 s wave started at that `Go+`
  would be.

### 6. The Go comes while the effect is still coming in (list G)

t = 0 is the third `Go+`, 3 s after the second.

| run | t | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|---|
| G cue 3 | -0.2 | 27 | 42 | 38 | 24 | 32.8 | 22.2 | 43.3 | -0.01 |
| G cue 3 | 0.5 | 22 | 39 | 45 | 28 | 33.5 | 20.8 | 46.2 | -0.01 |
| G cue 3 | 1.0 | 20 | 35 | 47 | 32 | 33.5 | 19.9 | 47.1 | -0.01 |
| G cue 3 | 2.0 | 22 | 24 | 46 | 44 | 34 | 18.4 | 49.6 | -0.01 |
| G cue 3 | 3.0 | 33 | 18 | 35 | 51 | 34.2 | 17.7 | 50.8 | -0.02 |
| G cue 3 | 4.0 | 45 | 22 | 23 | 46 | 34 | 17.7 | 50.3 | -0.01 |
| G cue 3 | 5.0 | 50 | 34 | 18 | 34 | 34 | 18 | 50 | -0.01 |
| G cue 3 | 6.0 | 45 | 42 | 22 | 25 | 33.5 | 19.2 | 47.8 | -0.02 |
| G cue 3 | 8.0 | 27 | 38 | 37 | 26 | 32 | 24.2 | 39.8 | -0.02 |
| G cue 3 | 10.0 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | – |
| G cue 3 | 13.0 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | – |

- Half swing at the third `Go+`: about **10.5**. After it the wave **grows on first**, to about **16.5** at 3 s, and then
  shrinks; flat 30 at 10 s.

### 7. The playback's fader at 50 %

`FaderMaster Sequence n At 50`, then 0, then 100, on a running wave (8 s apart). t = 0 is the fader command.
Runs `7a` (W60, sequence 1) and `7b` (R30 over L50, the fader of R30's sequence only); pictures every 0.44 s.

| run | fader | t | A | B | C | D | low | top |
|---|---|---|---|---|---|---|---|---|
| 7a W60 | 100 → 50 | -1.0 | 51 | 9 | 9 | 51 | 0.3 | 59.7 |
| 7a W60 | 50 | 0.8 | 27 | 23 | 3 | 7 | 0.6 | 29.4 |
| 7a W60 | 50 | 3.9 | 1 | 16 | 30 | 14 | 0.7 | 29.8 |
| 7a W60 | 0 | 0.8 | 0 | 0 | 0 | 0 | 0 | 0 |
| 7a W60 | 100 | 0.8 | 56 | 44 | 4 | 16 | 0.5 | 59.5 |
| 7a W60 | 100 | 3.9 | 1 | 34 | 60 | 26 | 0.5 | 60 |
| 7b R30/L50 | 100 → 50 | -1.0 | 69 | 28 | 31 | 72 | 20.9 | 79.1 |
| 7b R30/L50 | 50 | 0.8 | 62 | 58 | 38 | 42 | 35.6 | 64.4 |
| 7b R30/L50 | 50 | 6.1 | 50 | 35 | 50 | 65 | 35 | 65 |
| 7b R30/L50 | 0 | 0.8 | 50 | 50 | 50 | 50 | 50 | 50 |
| 7b R30/L50 | 100 | 0.7 | 76 | 64 | 24 | 36 | 20.5 | 79.5 |

- **W60 at 50: both half**, level and size (0–30), in the same beat, from the first picture (0.8 s).
- **R30 at 50: half the size** (35–65); L50 under it stays at 50.
- **At 0** everything of that playback is gone and its sequence is **off** (state in `log.csv`): dark in 7a, a flat 50
  in 7b. Back at 100 it is on again, full size, same shift. The 100 came a whole number of cycles (24 s) after the
  start, so **whether it starts anew or a clock ran on is not shown**.
- The program's setting for it (what else a fader can work on) was **not looked at**.

### 9. Movement: two effects on Pan (lamp M)

Pan takes degrees here (−270 to 270). P0: Dimmer full, Pan 0 (middle). M1: relative −40 / 40, 8 s (80° end to end,
15 % of the range). M2: relative ∓13.3, 3 s. M2F: M2 with cue fade 10. P1: Pan 135 (a quarter of the range from the
middle). Values below are the **bytes** of Pan (coarse and fine) as % of the range; in this fixture type the sheet's
**shown** value is 100 minus that (seen on pictures; the reader has no shapes for all Pan digits).
Lowest and highest per stretch, t = 0 is the `Go+` of the second look. Runs 1 and 2 agree within 0.4 in every cell
but one (9d, 8–11 s: 27.7 against 25.6 as lowest).

| run | before | 0–2 s | 2–5 s | 5–8 s | 8–11 s | 11–15 s | after it is off |
|---|---|---|---|---|---|---|---|
| a M2 on | 42.7–57.3 | 47.9–52.4 | 47.6–52.2 | 47.5–52.3 | 47.6–52.4 | 47.6–52.4 | 50.0 |
| b M2F on (10 s) | 42.7–57.3 | 42.9–48.4 | 50.2–55.1 | 48.2–52.8 | 47.3–52.4 | 47.7–52.5 | 50.0 |
| c M2F, fader 50 | 42.7–57.3 | 42.9–48.4 | 50.2–55.1 | 48.2–52.7 | 47.4–52.4 | 47.6–52.5 | 50.0 |
| d P1 on | 42.7–57.3 | 31.2–32.3 | 17.8–29.8 | 17.7–29.4 | 27.7–32.3 | 17.7–27.0 | 42.6–57.4 |

- **M1 alone:** 42.7 to 57.3, 8.0 s per wave, starting at its low end with the `Go+`.
- **a.** **Only M2** (±2.4, 3 s), from the first picture: a step from 42.7 to 47.9 within 0.3 s. M2 off: Pan stands at
  50; M1 was switched off.
- **b.** M1 **gives way over the 10 s**, no step; from about 9 s only M2's size is left. M2F off: Pan stands at 50.
- **c.** The same series as b. The fader command was accepted for sequence 24, which sat on no executor; the fader's
  value was not read back, so **whether it stood at 50 is not shown**.
- **d.** The movement **goes on around the new place** (17.7 to 32.3), same size and beat; a step at the `Go+` of P1
  (54.5 to 31.2). P1 off: it goes on around 50 again.
- These runs had *Off when Overridden* as found (Yes). The runs with it off on M1 were **not run**.

### Where it stopped

- **First stop, about 11:19.** grandMA3's process ended in the second run of "1 f, not switched off". macOS's memory
  report of 11:18 (`JetsamEvent-2027-01-02-111807.ips`) gives `app_gma3` as the largest process, about 211 GB of pages.
  The runs had stored about 15,800 screen pictures from inside the program; **that this is the cause is a guess**.
- Opened again, the program asked to accept its "Software Agreement and Release Notes"; the owner answered it.
- With a picture every 0.44 s the memory of `app_gma3` was 1.5 GB before try-out 7, 3.3 GB after it (308 pictures)
  and 7.1 GB after try-out 9 (650 pictures). It was then quit (not saved; `effects-after` had been saved before
  try-out 9) to stay under 10 GB.
- **Second stop, 11:53.** Opened again, it **asks to accept the agreement again**. It was left unanswered.
- **Not run:** try-out **8**, the values of *Auto Stomp*, the fader's other settings (7), 9 with *Off when
  Overridden* off. The looks for 8 are stored in `effects-after` (31 W60AC, 32 W60BD) and its script is ready
  (`tools/batch-8.lua`).

### Where the sheet was wrong or short

- The editor's *Size* (encoder and "Change Size") would not take a value here, and `At Size 50` changed nothing.
- onPC without MA hardware sent no Art-Net and no sACN with output switched on, so nothing can be measured on what is sent.
- Acceleration −100 typed on step 1 before step 2 exists does not stay; apply it again once both steps are there.
- `At Phase 0 Thru 360` does put A to D a quarter apart.
- *Off when Overridden* is Yes by default and decides what comes back after a release; the sheet names it, but every step
  with a release needs both settings.
- *Auto Stomp* is No by default.
- A script that stores screen pictures inside onPC makes its memory grow (here about 6 MB a picture in the measured
  batches); and onPC asks for its agreement again at every start.
- "Pan a sine of about 40° (or 15 % of the range)" are not the same on this lamp (540°): 80° was used.

Captures: `tryout-captures/grandma3/effects/` (`setup/`, `runs/`, `logs/`, `output/`, `tools/`, `originals/`).
