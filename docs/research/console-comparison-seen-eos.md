# Console comparison: what was seen in Eos

Only *seen*: every value below comes from a capture unless it is marked **not captured**. Sheet:
`console-comparison-darkens-tryout.md`. Run on 2027-01-01. This file gives no judgement and no advice.

## Area 1: what darkens a lamp

### Setup

- ETC **Eos 3.3.11**, ETCnomad on macOS, Mac mini, mode **Offline**. No ETC hardware or dongle, no lighting rig. No
  dongle, licence, account, download or update was asked for.
- **First check:** lamp 1 at 50 % shows 50 and sends byte 128 (`0-lamp1-50-lamp2-int-*`). Bytes fill in Offline, so the
  tables have *shown* and *bytes*.
- **Reading bytes:** `[About]` held and `[Live]`; the Live table is then headed "Display DMX". In that view a lamp's
  virtual intensity shows `+` and no number.
- **Output to the network, as found** (Patch, Protocols):
  - The show loaded at launch: sACN Disabled, Art-Net Disabled (ArtPoll Enabled), Local DMX Enabled
    (**not captured**).
  - The new show, before patching: sACN had come back **Enabled** (`setup-new-show-sacn-found`), Local DMX Enabled,
    ArtPoll Enabled, Art-Net Disabled.
  - Set before patching: sACN, Local DMX and ArtPoll **Disabled** (`setup-sacn-disabled`, `setup-localdmx-disabled`,
    `setup-artnet-disabled`). "Default Protocol" was left as it was (sACN and Local DMX: Enabled).
- **As left**, read just before closing (`end-sacn-disabled`, `end-artnet-disabled`, `end-localdmx-disabled`): sACN,
  Art-Net, ArtPoll and Local DMX all **Disabled**.
- At launch `lsof` showed UDP 5568 and other UDP sockets open on the network interfaces, and TCP 3032–3038 and 3099
  listening (**not captured**). Traffic on the interfaces was not measured in this run. Commands went as OSC to
  127.0.0.1:3037, which worked without being switched on.
- **Shows.** The two shows in `ShowArchive/` were copied to `originals/` before the program was started. Their checksums
  are the same after the run as before it: `Show File 2026-12-31 11-43-06.esf3d`
  `acdb8ce46b3d1db59760a57fd5c6f13cf8b23a8d55296cdb2b0a900e107a0c4c`, `Show File 2026-12-31 12-52-29.esf3d`
  `9e067d83f66b0d15ecc8e1157261ba2517804128d35e4ec1f513be5095514ad5`.
- **New show** `darkens`. Each save makes a new dated file: `darkens 2027-01-01 18-51-55`, `18-58-32`, `19-15-15`,
  `19-24-17`, `19-32-32`. Copies in the captures folder: `darkens-before-gmexempt`, `darkens-before` (19:24, before
  try-out 6a), `darkens-before-7`. Closing asked "Do you really want to quit?"; nothing was saved at that point.
- **Views:** Live Table for *shown*, the same with "Display DMX" for *bytes*, Blind for what a cue or palette holds.

#### The rig and the types

Universe 1. *Preserve Native* Disabled.

| No | Type (library) | Address | Channels |
|---|---|---|---|
| 1, 7 | `Dimmer` (Generic) | 001, 131 | Intens |
| 2, 3 | Generic `LED RGB 8B` | 002–004, 005–007 | R, G, B; **virtual** (no address): Hue, Saturation, Brightness, Intens |
| 4 | Martin `Mac Aura Standard` (14) | 008–021 | 008 Shutter Strobe, 009 Intens, Zoom, Pan, Tilt, Lamp Control, Color Mix, R, G, B, W, Color Temp; Strobe Mode virtual |
| 5 | Chauvet `4Bar Flex Q 19ch MC` (4 cells) | 022–024 bar, cells 025–040 | 022 Macros, 023 **Intens (real)**, 024 Shutter Strobe; cells R, G, B, Amber and a virtual Intens |
| 6 | Enttec `Phero 30 RGB Pixel Bar MC` (30 cells) | 041–130 | bar Intens **virtual**; cells R, G, B and a virtual Intens |
| 8 | Generic `LED White 8B` | 132 | one channel, named **Intens** |

The parameter lists are in `0-library-*`.

### Captures

`tryout-captures/eos/darkens/` on the owner's Mac mini (not in git), `.jpg`, named
`<try-out>-<step>…`. `originals/` holds the two shows that were there before; `tools/` and `log/` hold the OSC scripts
and what Eos sent back.

### Results

Byte triples are in the order R, G, B. "dim" is the byte of a real intensity channel.

#### 0. What does the patch give?

**At rest**, nothing playing (`0-rest-*`, `0-rest-7-8-*`): 001 = 0; 002–007 = 0; lamp 4: dim 0, **RGBW 255**, shutter
22, zoom 255, pan and tilt 32768; bar 5: bar Intens 0, **cells 255**; bar 6: 0; 131, 132 = 0. Shown: lamps 2, 3, 4 colour
100, intensity empty; bar cells intensity `FL`, colour 100, on both bars, also where the byte is 0.

| Lamp | intensity there? added by the program? | only intensity 100: shown · bytes | only red full: shown · bytes |
|---|---|---|---|
| 2 | **Yes**, virtual, in the library type | FL, RGB 100 100 100 · 255 255 255 | R 100 G 0 B 0, intensity empty · **0 0 0**, not lit |
| 8 | **Yes**, its one channel is Intens | FL · 255 | no colour to set |

"Red full" means red 100 and green and blue set to 0.

| Lamp | intensity on the lamp, on a cell, both | only intensity 100 (bytes) | only red full (bytes) |
|---|---|---|---|
| 4 | on the lamp (real) | dim 255 | 255 0 0, W 0, **dim 0** |
| 5 | both (bar real, cells virtual) | bar 255, cells 255 | cells 255 0 0 0, **bar 0** |
| 6 | both (all virtual) | cells 255 | cells **0 0 0** |

#### 1. Blackout and grand master on a lamp without a dimmer channel

Cue 1/1 on fader 1 (`CL 1`): 1, 2 and 8 full, 2 red. Grand master on fader 2. Lamps 12–14 are MagicQ's.

| Step | 1 | 2 (R G B) | 8 | lamp 5 cells (not in the cue) | lamp 4 colour (not in the cue) |
|---|---|---|---|---|---|
| a. Red on | 255 | 255 0 0 | 255 | 255 | 255 |
| b. grand master 50 % | 128 | 128 0 0 | 128 | **128** | 255 |
| c. grand master 0 | 0 | 0 0 0 | 0 | **0** | 255 |
| d. grand master full, blackout on | 0 | 0 0 0 | 0 | **0** | 255 |
| e. blackout off | 255 | 255 0 0 | 255 | 255 | 255 |
| f. playback fader at 50 %, fader's Master `Prop` (default) | **255** | **255 0 0** | **255** | 255 | 255 |
| f. the same, fader's Master set to `Int` | 128 | 128 0 0 | 128 | **255** | 255 |

Shown (`1-*-shown`): a FL, b 50, c and d 0, for lamps 1, 2, 8 and the cells of lamp 5; the colour stays red 100
throughout. In b to d the screen's top bar says "Grandmaster 50%", "Grandmaster 0%" or "BLACKOUT".

With Master `Prop` the fader at 50 % changed nothing on this one-cue list (`1-f-fader1-settings-prop`: Prop, LTP, P4). The
setting was put back to `Prop`.

#### 2. The shutter under blackout

Lamp 4 by cue 2/1 (intensity full).

| Step | shown | dimmer byte 009 | shutter byte 008 |
|---|---|---|---|
| a. before | FL, Open | 255 | 22 |
| b. grand master 50 % | 50, Open | 128 | 22 |
| c. blackout on | 0, Open | 0 | 22 |
| d. blackout off | FL, Open (`2-d-shown`) | 255 | 22 |

#### 3. The bar and its cell

Set by itself, cell 1 and then cell 2 move only their own addresses, on both bars (`3-cell1-dmx`, `3-cell2-dmx`). White,
**by hand** (programmer), not by a look. "Bar" is the bar's own intensity.

Lamp 5:

| Step | bar: shown · byte 023 | cell 1: shown · bytes 025–028 | other cells: shown · bytes |
|---|---|---|---|
| a. bar 100 | FL · 255 | FL · 255 | FL · 255 |
| b. bar 50 | 50 · 128 | FL · 255 | FL · 255 |
| c. bar 50, cell 1 at 50 | 50 · 128 | 50 · 128 | FL · 255 |
| d. c, grand master 50 % | 25 · 64 | 25 · 64 | 50 · 128 |
| e. c, blackout on | 0 · 0 | 0 · 0 | 0 · 0 |
| f. bar 0, cell 1 at 100 (blackout off) | 0 · 0 | FL · **255** | FL · **255** |

Lamp 6:

| Step | bar: shown (no byte) | cell 1: shown · bytes 041–043 | other cells: shown · bytes |
|---|---|---|---|
| a. bar 100 | FL | FL · 255 | FL · 255 |
| b. bar 50 | 50 | FL · 128 | FL · 128 |
| c. bar 50, cell 1 at 50 | 50 | 50 · 64 | FL · 128 |
| d. c, grand master 50 % | 25 | 25 · 16 | 50 · 32 |
| e. c, blackout on | 0 | 0 · 0 | 0 · 0 |
| f. bar 0, cell 1 at 100 | 0 | FL · **0** | FL · **0** |

- The whole bar can be set by level on both.
- One more step, all full and only the grand master at 50 % (`3-g-gm50-only-dmx`): lamp 5 bar 128 **and** cells 128;
  lamp 6 cells 64.
- In f, lamp 5's cells send 255 while its bar channel is 0; lamp 6 sends 0.

#### 4. The house light kept out

Lamp 7: Patch, Attributes, **GM Exempt** = Enabled (`4-patch-gmexempt`). It is a setting of the lamp. Cue 3/1 on fader 3:
1 and 7 full.

| Step | 1 byte | 7 byte |
|---|---|---|
| a. before | 255 | 255 |
| b. grand master 50 % | 128 | 255 |
| c. blackout on | 0 | 255 |
| d. look released (`Stop/Back`), 7 set by hand at full, blackout on | **not captured** | **255** |

The exemption holds by playback and by hand.

#### 5. The hand

`1 At Full`; lamp 2 red with intensity full.

| Step | 1 byte | 2 bytes |
|---|---|---|
| a. before | 255 | 255 0 0 |
| b. grand master 50 % | 128 | 128 0 0 |
| c. blackout on | 0 | 0 0 0 |
| d. off | 255 | 255 0 0 |

#### 6. A lamp gets an intensity after the show was made

**Every colour lamp had an intensity from the start** (try-out 0), and lamp 8 has a real one.

**Could the intensity be taken out of the show's own copy of the type?** In the fixture editor (`6-editor-*`), **no type
with colour and without an intensity could be made**:

- `LED RGB 8B` has parameters Red, Green, Blue (addresses 1–3) and virtual Hue, Saturation, Brightness, Intens.
- On a copy: `Intens` deleted and `Save Fixture`: the list still has `Intens`. `Hue` deleted: `Hue` is back at once, at
  the end of the list.
- On a new, empty type (it starts with a real `Intens`): that parameter replaced by `Red`, and Eos adds a virtual
  `Intens`.
- The "new fixture" wizard has an intensity checkbox; no type was made through it.
- The two try-out types were deleted again.

So try-out 6 was done as the sheet's Eos line says: **colour only** in the cues. The list is list 5 on fader 4: 5/1 lamps
2 and 3 red (colour only) · 5/2 lamp 1 at 50 · 5/3 2 and 3 green full, red 0 · 5/4 colour palette 1 *Amber* (R 100, G
50) on 2 and 3 · 5/5 2 and 3 at full and red (added, a cue with an intensity). **No chase was made.**

What the cues hold before the change (Blind, `6-blind-cue*-before`): in 5/1 lamps 2 and 3 have **intensity 0**, red 100;
5/2 to 5/4 do not store a new intensity; 5/4 refers to `CP 1`; 5/5 holds FL.

**6a. Lamp 2 → Generic `LED IRGB 8B` (4 channels: Intens, R, G, B).** Done while **cue 5/5 was on stage** (so this also
answers 6d; 5/1 was dark, so the lit cue was used). Patch, Type, search. **Nothing was asked and nothing was said about
cues or palettes.** Lamp 2 lost its address (four channels would overlap lamp 3) and was given 201–204
(`6a-patch-type-changed-noaddress`, `6a-patch-open-cue5`).

- With the patch still open, after the new address: lamp 2's Output column read 255.
- After leaving the patch: lamp 2 intensity 255, red 255: **it stays lit**. Lamp 3 unchanged.

Bytes; "by hand" is `CP 1` applied in the programmer with no intensity.

| | 5/1 | 5/2 | 5/3 | 5/4 (palette) | 5/5 | by hand |
|---|---|---|---|---|---|---|
| 2 before (R G B) | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 255 0 0 | 0 0 0 |
| 2 after (R G B, dim) | 255 0 0, **0** | 255 0 0, **0** | 0 255 0, **0** | 255 128 0, **0** | 255 0 0, 255 | 255 128 0, **0** |
| 3 after (R G B) | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 255 0 0 | 0 0 0 |

Before the change the cues with colour only are dark because the virtual intensity is 0 and the colour bytes are scaled by
it. After it, lamp 2 has a dimmer byte at 0 and its colour bytes show the colour; lamp 3 still sends 0.

- **Cue 5/1 after the change** (Blind, `6a-blind-cue1-after`): lamp 2 intensity 0, red 100. No new level appeared.
- **The palette after the change** (`7iii-palette1-after`, read in try-out 7 after the same change): lamps 2 and 3 hold R
  100, G 50, B 0 and **no intensity**.
- **Cue 5/1 straight to 5/3** (`Go To Cue`): lamp 2 0 255 0, dim 0; lamp 3 0 0 0 (the values in the table).
- **Blackout at 5/1** was **not done**; the lamp sends dim 0 there already.
- **The palette by hand:** shown before and after: intensity 0, colour `CP 1`.

**6b. Taking it back.** There is an undo. `[Undo]` in Patch opens the Command History; with the entry `Chan 2 Type Generic
LED IRGB 8B` chosen it asks **"Multiple Commands will be undone, Continue?"** (`6b-undo-*`). It undid that command and the
three after it (the address and two Live commands). Lamp 2 was back as `LED RGB 8B` at 002–004
(`6b-patch-after-undo`). The six replayed (`6b-*-dmx-undone`): lamps 2 and 3 send the same as before.

**6c. A virtual dimmer without changing type:** not applicable; every colour lamp already has one.

**6d.** See 6a.

#### 7. The hard cases

Done after 6b, on list 5, with the same change of lamp 2 made a second time (not saved).

**i. Colour at 0 on purpose after a cue with red.** Cue 5/6: 2 and 3 at full, colour 0 0 0; played from 5/5.

| | lamp 2 dim | lamp 2 R G B | lamp 3 R G B |
|---|---|---|---|
| before | (virtual) | 0 0 0 | 0 0 0 |
| after | 255 | 0 0 0 | 0 0 0 |

It stays dark. Lamp 1 read 0 in this cue.

**ii. Tracking off: not done.** No tracking switch for one cue list was found. Looked in: Blind with a cue list selected,
softkeys *Partition*, *Timecode/AutoBlk Clean*, *Solo Mode*, *Execute*, *Properties*, and the panel *Properties* opens
(`7ii-cuelist-properties`: Master, HTP, Assert, Priority and the like). **Not looked in:** Setup.

**iii. Effect and blocking cue.** **The effect was not made** (it needs an effect built in the effect editor; `Effect
901` answered "Effect Not Running"). `Block` and `Assert` were tried on list 5 without an effect.

| | asks | cue before | cue after |
|---|---|---|---|
| `Cue 5 / 2 Block` | **nothing** | lamps 2, 3: tracked (`-`), colour R 100 | flag **B**; lamps 2, 3: **intensity 0**, R 100 G 0 B 0 stored in the cue |
| `Cue 5 / 3 Assert` | **nothing** | flag `D`; lamps 2, 3: intensity tracked, G 100 | flags **A** and `D`; values the same |

After the change of lamp 2 the blocked cue 5/2 holds for lamp 2 **intensity 0**, red 100
(`7iii-cue2-blocked-blind-after`), and played it sends dim 0, colour 255 0 0; lamp 3 sends 0 0 0
(`7iii-cue2-blocked-dmx-after`). Bytes of cue 5/2 before the change are the ones in 6a: 0 0 0.

### Also noticed

- A lamp at rest is not at 0 everywhere: lamp 4's colour bytes and lamp 5's cell bytes stand at 255 behind a dimmer at 0.
  Lamps 2, 3 and 6, whose intensity is only virtual, send 0.
- The grand master and blackout move real and virtual intensities, also of lamps that are in no cue (lamp 5's cells). They
  did not move colour bytes that stand behind a real dimmer channel (lamp 4). Lamp 5 has both kinds, and both moved
  (`3-g`).
- A playback fader left at its default `Master: Prop` did not dim a one-cue list (try-out 1 f).
- After a playback was released, lamp 2's colour stayed (shown red, bytes 0).
- The Patch table's *Output* column shows 255 for a bar cell that stands at 255 behind a bar at 0.

### Settings changed, and put back

| What | Where | Put back? |
|---|---|---|
| sACN, Local DMX, ArtPoll to Disabled | Patch, Protocols, in `darkens` | No: left off |
| Grand master on fader 2; cue lists on faders 1, 3 and 4 | Fader Config, in `darkens` | No |
| Fader 1 Master `Prop` → `Int` | try-out 1 f | Yes, `Prop` |
| *GM Exempt* on lamp 7 | Patch, Attributes | Yes, Disabled |
| Lamp 2 type and address | 6a and 7 | After 6 by undo; after 7 not saved (the last saved show has `LED RGB 8B` at 002) |
| Cue 5/2 blocked, cue 5/3 asserted | `darkens 19-32-32` | No |
| Two try-out fixture types | fixture editor, in `darkens` | Deleted |

Grand master was left at full, blackout off. Eos and its start window were closed at the end of the run. The two old
shows were not saved over.

### What could not be done

- 6 as written: no colour lamp without an intensity exists, and none could be made in the fixture editor.
- The chase (C1, C2) and blackout at cue 1 after the change.
- 7 ii (tracking off): the switch was not found.
- 7 iii: the colour effect; `Block` and `Assert` were tried without it.
- Try-out 3 was done by hand, not in a look.
- *Shown* after `Block` as played, and bytes while lamp 2 had no address.

### Sheet commands: what was wrong, what worked

**Wrong or different:**

- Lamps 2 and 3 "no dimmer channel": the type has none on the wire, but it has a virtual `Intens` that scales the colour.
- Lamp 6 "as 5 but without a master intensity channel": the bar type used has a virtual master.
- Bytes: read with `[About]` and `[Live]`; the sheet's `[Data]` was not tried.
- A new show brings sACN back enabled.
- `Go To Cue 5 / 1#` sent as OSC text with spaces is a syntax error; `Go_To_Cue 5 / 1#` works.
- `[2] [At] [5][0]` on a lamp without an intensity: there is no such lamp. Lamp 2 `At Full` with nothing else gives white.

**Worked:**

- `/eos/newcmd` over OSC for `At`, `Record`, `Block`, `Assert`, `Sneak`, `Color_Palette`.
- Grand master and blackout on a fader (Fader Config), moved and pressed on screen.
- Patch, Attributes, *GM Exempt*.
- Patch, *Type* with *Search* for a change of type; `Chan 2 At 201` for its address.
- `[Undo]` in Patch.

## Area 2: after a jump the stage is right

Sheet: `console-comparison-jumps-tryout.md`. Run on 2027-01-02. As above: only *seen*, no judgement and no advice.
Levels over time are **shown** values: what Eos reported over OSC for the selected channel (`[Intens]` in %, and R/G/B
for lamp E). **Bytes** were read from captures at steady states only. Lamp E is written as intensity/R/G/B.

### Setup

- ETC **Eos 3.3.11** Build 29, fixture library 3.3.11.2, macOS, mode **Offline**. No dongle, licence, account, download or
  update was asked for.
- **Output to the network, as found** (Patch, Protocols; `setup-*`):
  - The show loaded at launch (`darkens`): sACN, Art-Net, ArtPoll and Local DMX all Disabled.
  - The new show, before patching: sACN **Enabled**, Local DMX **Enabled**, ArtPoll **Enabled**, Art-Net Disabled.
    All set to Disabled before patching. "Default Protocol" left as it was (sACN and Local DMX Enabled, Art-Net Disabled).
- **As left**, read before closing (`setup-end-artnet-artpoll`, and the sACN and Local DMX pages in the same sitting):
  sACN, Art-Net, ArtPoll and Local DMX all **Disabled**.
- At launch `lsof` showed UDP 5568 and other UDP sockets open on the network interfaces and TCP 3032–3038 listening.
  Traffic on the interfaces was not measured. No timecode input or output was switched on; event lists ran on the
  internal clock only, External Off. Show Control as found and left: SMPTE Rx Enabled, Resync Frames 2, MSC Rx and Tx
  Disabled, MIDI TC Rx Enabled, **MIDI Raw Send Enabled**, Network List Rx Enabled, OSC RX/TX Disabled (OSC over TCP 3037
  worked all the same), UDP String RX and TX Disabled.
- **Shows.** The seven shows in `ShowArchive/` were copied to `originals/` before the run. Their checksums are the same
  afterwards (`log/checksums-before.txt`, `log/checksums-after.txt`). One file is new:
  `jumps 2027-01-02 06-05-56.esf3d`, the first save. `jumps-before.esf3d` in the captures folder is a **file copy** of
  that save; it was not reopened, and the settings below were read from Setup. Nothing was saved after that save, so the
  event lists and the fader mapping are in no file. Eos was quit without saving.
- **Rig:** as section 2 of the sheet; A–D `Generic Dimmer` at 1–4, E `LED RGB 8B` at 5–7 (virtual intensity). Subs 1–7
  (P1, P2, P3, P4, N, H1, H2) on fader page 1, faders 2–8. P1–P4 P4; H1, H2 P5; all Additive, Proportional, HTP,
  Dwell Manual, **Background Enabled** at the sub's own priority. Times: P1–P3 up 10 down 10, P4 0/10, N 0/0, H1 0/5,
  H2 10/5.

#### Settings written down, as found

| Where | Setting |
|---|---|
| Manual Timing | Manual times 0; Sneak 5, **Go To Cue Time 5**, **Back Time 1**, Assert 5, Off 5, Release 5, Timing Disable 0 |
| Cue Settings | Auto-Mark Disabled, Mark Time Disabled, Preheat Disabled, cue defaults 5/5/5/5/5 |
| Record Defaults | **Tracking Mode**, Record Confirm Enabled, Delete Confirm Enabled, Auto Playback Enabled, Update Make Absolute |
| A new event list | Type SMPTE, Source 1, Internal Off, External Off, First 00:00:00:00, Last 23:59:59, 30 fps |

No setting was found in the list or in Setup that treats events before the playhead otherwise. The list's softkeys:
Type/First Time, Internal/Last Time, External/Silent Mode, Event/Insert, Action/Frame Rate, Source/Learn Events. So
section 5 was run one way only.

Cue Only exists and was used for cue 3 (typed on the keyboard; `Cue_Only` over OSC failed). Cue 4 **holds C at 0**.

#### How the runs were driven

- Commands as OSC to `127.0.0.1:3037`. Try-outs 1–3: one lamp per run. The timeline runs and try-out 6: four lamps in
  one run, read by four OSC connections each with its own user number; the four-lamp reading of lamp A matched a
  single-lamp reference run.
- Events were built by hand with the *On* / *Off* softkeys, not learned.
- Event list control: *Internal Enable* starts the clock from where it stands; *Internal Disable* freezes it. No separate
  pause and stop were found. The jump is `Event <list> / Time <t>`.

### Ruler check

D alone 0 → 100 in 10 s. Run 1: 25 at about 2.5, 50 at 5.0, 100 at 10.0. Run 2: 49 at 5.0, 99 at 10.0, 100 at 10.1.

### 0. Played in order

| Cue | A | B | C | D | E |
|---|---|---|---|---|---|
| 1 | FL / 255 | – | – | – | FL blue 100 / + blue 255 |
| 2 | FL / 255 | 80 / 204 | – | – | blue |
| 3 | FL / 255 | 80 / 204 | 60 / 153 | – | blue |
| 4 | 50 / 128 | 80 / 204 | 0 / 0 | – | FL red 100 / + red 255 |
| 5 | 50 / 128 | 80 / 204 | "-" / 0 | FL / 255 | red |
| 6 | 0 / 0 | 0 / 0 | "-" / 0 | FL / 255 | red |

*shown / bytes*; "–" is an empty box. In the bytes view E's virtual intensity shows `+`.

### 1. Cue 1 → cue 5

t = 0 is the command. Two runs each; where they differ by more than 1, both are given.

`Go_To_Cue 5` (cue line: "1/5 5.0"):

| t | 0.1 | 2 | 5 | 7 | 10 |
|---|---|---|---|---|---|
| A | 99 | 80 | 51, run 2: 50 | 50 | 50 |
| B | 0 | 30, 31 | 79 | 80 | 80 |
| D | 2 | 39 | 99 | 100 | 100 |
| E | 100/0–2/0/98–100 | 100/39/0/61 | 100/99/0/1 | 100/100/0/0 | 100/100/0/0 |

All four were done 5.0–5.1 s after the command. No step.

`Go_To_Cue 5 Time` (cue line: "1/5 10.0"):

| t | 0.1 | 2 | 5 | 7 | 10 |
|---|---|---|---|---|---|
| A | 99–100 | 90 | 76, 75 | 66, 65 | 50 |
| B | 1 | 16 | 39, 40 | 56, 55 | 79, 80 |
| D | 0–1 | 19, 20 | 49, 50 | 70 | 100 |
| E | 100/0–1/0/99–100 | 100/20/0/80 | 100/49/0/51 | 100/69–70/0/30–31 | 100/100/0/0 |

All four were done 10.0–10.1 s after the command. No step.

Steady, both forms (`1-steady-after-goto5-*`): A 50 / 128, B 80 / 204, C "-" / 0, D FL / 255, E red. That is cue 5 of
try-out 0: B is lit and E is red.

### 2. Cue 3 → cue 5

C: 60 at 0, 37 at 2, 1 at 5, 0 at 5.1 and after; linear, both runs. Steady (`2-steady-after-goto5-*`) equals cue 5 of
try-out 0.

### 3. Back

**a.** One Back (`/eos/key/stop`) from cue 5 went to cue 4 (cue line "1/4 1.0"). D: 95 (run 2: 100) at 0.1, 2 (7) at 1,
0 at 2 and after; done 1.0–1.1 s. Steady (`3a-*`): A 50 / 128, B 80 / 204, C 0 / 0, D –, E red: cue 4 of try-out 0.

**b.** From cue 6, `Go_To_Cue 2`, both runs:

| t | 0.1 | 2 | 5 | 7 |
|---|---|---|---|---|
| A | 0–2 | 38, 39 | 100, 99 | 100 |
| B | 1 | 31 | 79 | 80 |
| D | 99–100 | 60, 62 | 2, 0 | 0 |
| E | 100/100/0/0 | 100/61/0/39 | 100/1/0/99 | 100/0/0/100 |

Done 5.0–5.1 s. Steady (`3b-*`): A FL / 255, B 80 / 204, C –, D –, E blue: cue 2 of try-out 0.

### 4. The jump in the middle of a fade

Lamp B; t = 0 is the jump to cue 5, 4 s after the first command. The sheet says *Go to cue 2*; the sheet's "B is then at
16" needs cue 2's own 20 s, which a Go takes. Both were run, twice each.

| First command | at the jump | 0.5 | 1 | 2 | 5 | 10 | 16 |
|---|---|---|---|---|---|---|---|
| Go (cue 2 in its 20 s) | 15–17 | 21 | 28, 29 | 41, 42 | 79, 80 | 80 | 80 |
| `Go_To_Cue 2` (in the 5 s Go To Cue Time) | 61–65 | 65, 66 | 67 | 70 | 80 | 80 | 80 |

No step in either. Both reached 80 about 5 s after the jump, starting from the level of that moment.

### 5. Jumps on a timeline

List 1 is T, list 2 is T-L, both with Last Time 80 s.

#### 5.0 Played

T (times on the list's clock; two runs within 2 %):

| t | 25 | 27.5 | 30 | 35 | 37.5 | 40 | 45 | 47.5 | 50 | 60 |
|---|---|---|---|---|---|---|---|---|---|---|
| A | 60 | 60 | 60 | 30 | 16 | 0 | 0 | 0 | 0 | 0 |
| B | 50 | 75 | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 100 |
| C | 0 | 0 | 0 | 0 | 0 | 0 | 40 | 60 | 80 | 80 |
| E | 100/0/0/100 | 100/0/0/100 | 100/0/0/100 | 50/50/50/100 | 25/75/75/100 | 0/100/100/100 | 50/100/50/50 | 75/100/25/25 | 100/100/0/0 | 100/100/0/0 |

T-L:

| t | 10 | 45 | 47.5 | 50 | 55 | 57.5 | 60 | 70 |
|---|---|---|---|---|---|---|---|---|
| A | 100 | 65 | 50 | 50 | 50 | 50 | 50 | 50 |
| B | 0 | 80 | 80 | 80 | 80 | 80 | 80 | 80 |
| D | 0 | 0 | 0 | 0 | 50 | 75 | 100 | 100 |
| E | 100/0/0/100 | 100/70/0/30 | 100/100/0/0 | 100/100/0/0 | 100/100/0/0 | 100/100/0/0 | 100/100/0/0 | 100/100/0/0 |

#### 5.1 The jumps on T

Each twice, the two runs the same. A, B, C, E read at 0.3, 2.5, 5 and 10 s after the jump, with the subs' own levels.

| Jump | After the jump | Word |
|---|---|---|
| a. 5 → 60 | A, B, C 0, E intensity 0, no sub on, through 10 s | nothing (T has no event after 40) |
| b. 5 → 25 | the same; no sub on. The event at 30 (P1 *Off*) found nothing on | nothing |
| c. 5 → 35 | nothing until 40; then P3 starts (C 40 and E 50/100/50/50 at 10 s after the jump). P1, P2 never on | nothing until the next event |
| d. 60 → 5 | P2 and P3 stay on, nothing goes out (B 100, C 80, E red). At 10 on the clock P1 *On* fires: A 30 at 10 s after the jump, 60 at 15 s | nothing at the jump |
| e. 60 → 25 | B 100, C 80, E 100/100/0/0, subs P2 and P3 at 100 through 15 s. The events at 30 and 40 change nothing | nothing |
| f. 5 → 25, paused | nothing through 10 s; after *Enable* nothing through 9.5 s more (passes 30) | nothing |
| k. 60 → 25, paused | nothing changes, paused or after *Enable* (9.5 s) | nothing |
| l. stopped, playhead at 25, then start | nothing before or after the start, through 10 s | nothing |
| m. 5 → 45 | not run: its condition (a gives nothing and b does not) was not met | – |

Steady after the jump (bytes): a, b, f and l had the same all-off levels, captured once after a (`5-steady-T-a-*`: A–D –,
E no intensity, bytes 0). After c: C 80 / 204, E FL red / + red 255 (`5-steady-T-c-*`). After e: B FL / 255,
C 80 / 204, E red (`5-steady-T-P2-P3-after-back-jump-*`); k showed the same levels in the logs. After d there is no
steady capture: the later events keep acting (`5-T-d-about23s-…` is mid-fade).

#### 5.1 The jumps on T-L

Two runs each, the same within 2 %.

| t after the jump | 0.3 | 2.5 | 5 | 10 | 20 |
|---|---|---|---|---|---|
| **g.** 10 → 55: A / B / D | 100/0/0 | 100/0/0 | 100/0/0 | 100/0/0 | 100/0/0 |
| E | blue | blue | blue | blue | blue |
| **h.** 10 → 45: A / B / D | 100/0/0 | 100/0/0 | 100/0/0 | 75/39–40/50 | 50/80/100 |
| E | blue | blue | blue | 100/49/0/51 | red |
| **i.** 55 → 10 (D at 48–49 in cue 5's fade): A / B / D | 50/80/53 | 50/80/75 | 50/80/100 | 62–63/80/75 | 87–88/80/25 |
| E | red | red | red | 100/75/0/25 | 100/25/0/75 |
| **j.** 55 → 2: A / B / D | 50/80/53–54 | 50/80/74–75 | 82–83/27–29/27 | 100/0/0 | 100/28/0 |
| E | red | red | 100/34/0/66 | blue | blue |

| Jump | Events that fired after it | Word |
|---|---|---|
| g | none (none left after 55) | nothing |
| h | cue 5 at 50: then cue 5's whole tracked look (B 80 too) in cue 5's 10 s | nothing until the next event |
| i | cue 2 at 15, in its 20 s; cue 5's fade ran on until then | nothing at the jump |
| j | cue 1 at 5, in 3 s; cue 2 at 15. Cue 5's fade ran on until the first | nothing at the jump |

Captures after the jumps, *shown / bytes*: g (`5-steady-TL-g-*`) A FL / 255, E blue, as cue 1. h (`5-steady-TL-h-*`)
A 50 / 128, B 80 / 204, C "-" / 0, D FL / 255, E red, as cue 5. i: bytes A 255, B 204, E blue as cue 2
(`5-TL-i-about26s-after-jump-dmx`; the shown capture 3 s earlier is mid-fade). j: both captures are mid-fade
(`5-TL-j-…midfade-*`).

#### Extra: `Go_To_Cue Timecode`

**Cannot.** With list 2 enabled and disabled, for 55, 50 and 5 s, Eos answered
"Go To Cue Timecode 00:00:55:00 Error : Timecode Event Not Found" (likewise for the others). The forms
`Go_To_Cue Timecode 2 / 5500` and `… Event 2 / 5500` gave Syntax Error; `Go_To_Cue 1 / Timecode 5500` gave "Cue Does Not
Exist".

### 6. Does it matter who started a look?

Each twice, the same. "Clock" is the run's clock; in a, b and d the list started at 11 s on it.

| | Seen |
|---|---|
| a | P4 and P2 on by hand. At 20 on the list P2's *On* event fires and **P2 goes out** in its 10 s (B 95 at 0.5 s, 50 at 5 s, 0 after 10 s) |
| b, jump to 60 and back | P4 and P2 on by hand, at 15 jump to 5, then to 60, then to 5. P2 stays (B 100), P4 stays (D 40). P1, on since 10, goes **out** when its *On* fires again at 10 |
| b, jump to 5 and play on | at 15 jump to 5 and let it run: P1 goes out at the second 10, P2 goes out at the second 20. P4 stays. After one more jump to 5 (from 60), the third 10 brings P1 on again |
| c | P2 released by hand at 25: B stays 0 through 45. Jump to 47: P2 stays out |
| d | P4 on by hand, played to 60, then *Internal Disable*: nothing goes out (P2, P3, P4 stay at 100) for 15 s. No second "off" step that releases what the list started was found |

### 7. FIX-316

Checks first: with N on, H1 takes A to 0; H1 let go alone gives A back to 100 in 5 s (`check-alone-rel5`). H2 alone
takes A from 100 to 0, linear in 10 s (`check-H2-alone`).

Then, each twice, reading lamp A until 13–15 s after the handover:

| | H1 release 5 s: highest A, when | H1 release 0: highest A, when |
|---|---|---|
| a. both by hand | **100**, about 5 s after H1 was let go | **100**, 0.1 s after |
| b. a clip relieves a hand | **100**, about 5 s | **100**, 0.1–0.2 s |
| c. one timeline relieves another | **cannot** | **cannot** |
| d. both on one timeline | **100**, about 5 s | **100**, 0.1 s |

- With release 5, A rose in a straight line from 0 to 100 while H1 went out, and then **stayed at 100** although H2's
  fader reached 100 % at 10 s. With release 0, A went to 100 at once and stayed.
- One run (`a-rel5-run2`) differs after the rise: A read 100 at 10.04, 0 at 10.16 and 100 again at 14.10. Unexplained.
- `a-rel5-run5` was repeated with captures (`7-steady-a-rel5-run5-*`, about 25 s in): A **FL / 255**; the fader log of
  that run has H2 (fader 8) at 1.0 and H1 at 0.0. The other runs have OSC readings only.
- **b, the gap:** there was none. The list started H2 24–25 ms **before** H1 was let go (the event reports of the two
  subs). In d the two events were 2–3 ms apart, in a the same millisecond.
- **c:** switching the list off does not let H1 go: with H1 started by list 5, *Internal Disable* left sub 6 at 100 %,
  both runs (`c-Xoff-check-*`). So there is nothing to time.

### Settings changed during the run, and put back

- H1 (sub 6) down time 5 → 0 for the release-0 runs, then back to 5.
- **Background** of subs 6 and 7: set to Disabled once to free lamp A (below), then set back to Enabled, P5 (read in
  the submaster list, `setup-end-submasters`). The three captures `7-stuck-cue5-…` and `7-stuck-patch-output-bytes`,
  the try-out 4 runs and the `c-Xoff-check` runs fall in that time.

### Also noticed

- **Lamp A stayed at 0 with nothing on.** It arose once, after `check-H2-alone`: N and H2 on; then N released (0 s),
  then H2 (5 s). From then on A read 0 with all subs at 0 %, with N fired again (Blind shows sub 5 holding channel 1 at
  FL), in cue 1 (which has A at FL) and in cue 5 (A 50), after `Go_To_Cue Out`, after `Chan 1 Assert`, and after
  `Chan 1 Full` followed by `Sneak` (100, then 0 again). The Patch page showed output byte 0. Captures `7-stuck-*`. It was
  cleared after Background was Disabled on subs 6 and 7 and H2 and H1 were each switched on and off with N on. The same
  release order after the table runs did not do this. What decides it was not established. The runs `a-rel5-run3` and
  `-run4` and `diag-N-alone` were made in that state and are not in the table.
- An event's *On* on a sub that is already on lets it go (6a, 6b, 5.1 d).
- A jump on an event list changes nothing on the stage by itself: on T and on T-L, only events passed after the jump
  act.

### Captures

`tryout-captures/eos/jumps/` on the owner's Mac mini (not in git): captures by try-out, run and
step; folders `1`–`7` hold the OSC logs and command times per run; `tools/` the scripts (`tools/tab.py` prints most of
the series above); `log/` the checksums; `originals/` the seven shows.

### What could not be done, and where the sheet did not fit

- `Go_To_Cue Timecode` (extra on T-L), 7c, and the "other way" of the setting for earlier events: see above.
- 5.1 m: not run (condition not met).
- Bytes: at steady states only, and for try-out 7 for one run only.
- 4: *Go to cue 2* in Eos takes the Go To Cue Time, so B is at about 64 after 4 s, not 16; the Go variant was added.
- 5 and 6: Eos has no separate pause and stop for an event list, so f, k and l start from the same state.
- 6a: the sheet assumes an event starts a look; in Eos *On* on a running sub releases it.

## Area 3: effects

Sheet: `console-comparison-effects-tryout.md`. Run on 2027-01-02. No judgement and no advice. Levels are *shown* values in
percent unless a line says otherwise.

### Setup and measuring

- ETC **Eos 3.3.11**, ETCnomad on macOS, Mac mini, **Offline**. No ETC hardware, no lighting rig. No dongle, licence,
  account or download was asked for.
- **No DMX was sent.** With sACN on, and for one probe with Art-Net on, no packet was received on this Mac
  (`log/probe-*.out`: 0 packets). The Patch table's *Output* column does compute bytes. So nothing here was read from the
  wire.
- **Measured over OSC** (127.0.0.1:3037): four connections, users 2 to 5, each with one of lamps A to D selected, report
  `/eos/out/active/wheel/*`; commands as user 1. About ±0.1 s, one decimal. Tables are rounded to whole points.
- **Shows.** The 8 shows in `ShowArchive/` were copied to `originals/` first; their checksums are the same after the run
  (`log/checksums-before.txt`, `checksums-after.txt`). New: `effects 2027-01-02 14-14-00`, `effects-before 14-38-32`,
  `effects-after 16-21-04` (copies of the last two in the captures folder). Nothing was saved over. Cue lists 22 to 28
  (below) were made after the last save and are **not saved**; Blind captures show them.
- **Rig.** Lamps 1 to 6 Generic Dimmer at 001 to 006 (A to D = 1 to 4, E = 5). Lamp M: Martin Mac Aura standard,
  channel 8, address 101.
- **Commands.** Looks are submasters, on and off with `/eos/sub/n/fire`. Lists 1 to 16 are cue lists on faders, run with
  the fader's Go over OSC (list 1 on the master, with the Go key). Lists 22 to 28 were on no fader; their cues were fired
  with `/eos/cue/<list>/<cue>/fire`. Lists were made empty between runs with `Go_To_Cue … Out Time 0`.

#### What was built

- **Effects.** *Absolute* 1 (0↔60), 2 (0↔30), 3 (30↔70), 4 (0↔80), 5 (0↔80, 4 s); two actions, 8 s unless said.
  *Linear* (sine, relative) 11 (scale 30), 13 (15), 14 (10), 15 (20), 16 (40), 17 (40, 4 s). Pan: 21 (Linear, 8 s, scale
  20), 22 (Linear, 3 s, scale 7).
- **Submasters.** W60, W30, W30H (P5) = 1, 2, 3 (linear, each with a level: 30, 15, 15) and 11, 12, 13 (absolute); L20,
  L80, L50 = 4, 5, 6; R30, R10 = 7, 8 (linear, no level); 21 and 22: W60 split over A+C and B+D; 31 to 34: M1, M2, M2F, P1.
- **Lists** (times read back, `cues-psd-*`, `cues-*`, `*-mark`): up and down are the same in every cue unless said.

| List | cue 1 | cue 2 | cue 3 |
|---|---|---|---|
| 1 = S | 40 + eff 16, 10 s | the same at Size 50, 10 s | only E at 50, 5 s |
| 2 = V (12 absolute: eff 3) | 50 + eff 15, 0 s | 50, 10 s, **effect stop** | |
| 3 = V0 (13: eff 4) | 40 + eff 16, 0 s | 0, 10 s, **effect stop** | |
| 4 = T (14: eff 4, then 5) | 40 + eff 16, 0 s | 40 + eff 17, 10 s | |
| 5 = G | 30, 0 s | 40 + eff 16, 10 s | 30, 10 s, **effect stop** |
| 6 = V extra (16: eff 3) | 50 + eff 15, 0 s | 50, up 4 s, down 0 s, **effect stop** | |
| 22, 23 = V, V0 without stop | as 2, 3 | 50 / 0, 10 s, no stop | |
| 24, 25 = the same, absolute | eff 3 / eff 4 | 50 / 0, 10 s, no stop | |
| 26 = G without stop | 30, 0 s | 40 + eff 16, 10 s | 30, 10 s, no stop |
| 27, 28 = V extra without stop | as 6, 16 | 50, up 4, down 0, no stop | |

**The effect stop.** Lists 2, 3, 5, 6, 12, 13 and 16 were recorded from Live (`Record Only Cue`). In each cue that gives
only a level after an effect, Blind shows the word **stop** under the channel. It had not been asked for
(`mark-list*-cue2`, `cues-list5-cue3-mark`). Lists 22 to 28 were typed in Blind and hold no such mark; their FX column
still names the effect (`nostop-list*`). The sheet's V, V0 and G were therefore run **both ways**. T, S and the submasters
L20, L80, L50 hold no stop.

#### Settings read

| Where | Setting |
|---|---|
| Effects | *Entry* and *Exit*: `Immediate` in the effect list, `Immediate, Fade by Size` in the panel; their *Time*: `Cue/Sub`; *Duration* Infinite; *Grouping* Spread; *Trail* Even; *Attributes* Forward |
| Effects | *Repeat on Go*, *Continuous run*: **not seen** in the effect list, the effect panel, the running-effect table or their softkeys (the help was not searched) |
| Submasters | Additive, Master `Proportional`, **HTP**, P4 (3 and 13: P5), Bkgrd enabled, Up 0, Dwell Manual, Down 0, Stomp Nothing, Unmark 0 Off, *FX off 0* On |
| Cue lists 1 and 5 | Master `Proportional`, **LTP**, P4, Assert Off, Stomp Nothing (the other lists were not read) |
| Setup, Record Defaults | Tracking; *Auto Playback* was **Enabled** |

### 0. The ruler

Runs `0a-*`, `0c-*`, twice each, alike.

| | Linear (W60 = level 30 + scale 30) | Absolute (0↔60) |
|---|---|---|
| lowest, top, centre | 0, 60, 30 | 0, 60, 30 |
| shape | sine | **straight lines** (triangle) |
| seconds per cycle | 8.0 | 8.0 |
| order | A, then B 2 s later, C, D | the same once all four are in |
| start | at the command: A at the middle going up, B at the lowest, D at the top | the lamps join one by one: B at once (already near 30), C from 0, D after about 2 s, A stays at 0 for about 4 s; all on the wave from about 6 s |
| off at 10 s, on at 13 s | starts again at its beginning | starts again at its beginning |

R30 over L50: 20 to 80. L50 alone: shown 50, Patch *Output* 128 (`0b-L50-patch-bytes`).

### 1. Two waves

Submasters, the second fired 8 s (b: 12 s) after the first, released after 18 s. Lowest–highest of all four lamps and
(average). *Before*: −7.5 to −0.5 s; *both*: 1 to 17.5 s; *released*: 19 to 27.5 s after the second's start. Runs
`1<letter>-<lin|abs>-<htp|ltp>-run1/2`; the two runs agree within 1 point. *Beat kept*: after the release the first wave
has the same shift as before.

| | first, second | kind | submasters | before | both | released | beat kept |
|---|---|---|---|---|---|---|---|
| a | W60, W30 | lin | HTP | 0–60 (30) | 15–45 (30) | 0–60 (30) | yes |
| a | | lin | LTP | 0–60 (30) | 0–30 (15) | 0–60 (30) | yes |
| a | | abs | HTP | 0–60 | 0–60 (30) | 0–60 (30) | yes |
| a | | abs | LTP | 0–60 | 0–30 (14) | 0–60 (30) | yes |
| b | W60, W30 (12 s) | lin | HTP | 0–60 (30) | 15–45 (30) | 0–60 (30) | yes |
| b | | lin | LTP | 0–60 (30) | 0–30 (15) | 0–60 (30) | yes |
| b | | abs | HTP | 0–60 (30) | 13–60 (35) | 0–60 (30) | yes |
| b | | abs | LTP | 0–60 (30) | 0–30 (14) | 0–60 (30) | yes |
| c | W30, W60 | lin | HTP and LTP | 0–30 (15) | 0–60 (30) | 0–30 (15) | yes |
| c | | abs | HTP and LTP | 0–30 | 0–60 (29) | 0–30 (15) | yes |
| d | W60, W30H (P5) | lin | HTP and LTP | 0–60 (30) | 0–30 (15) | 0–60 (30) | yes |
| d | | abs | HTP and LTP | 0–60 | 0–30 (14) | 0–60 (30) | yes |
| e | R30 over L50, R10 | lin | HTP | 20–80 (50) | 40–60 (50) | 20–80 (50) | yes |
| e | | lin | LTP | **0–30 (10)** | 0–10 (3) | 20–80 (50) | – |
| f | R30 over L50, W30 | lin | HTP | 20–80 (50) | 35–65 (50) | 20–80 (50) | yes |
| f | | lin | LTP | **0–30 (10)** | 0–30 (15) | 20–80 (50) | – |
| f | R30 over L50, W30 abs | mixed | HTP | 20–80 (50) | **0–100** (50) | 20–80 (50) | yes |
| f | | mixed | LTP | **0–30 (10)** | 0–30 (14) | 20–80 (50) | – |

- In the LTP runs of e and f, R30 (no level) and L50 were fired at the same moment, and before the second wave came the
  lamps already showed 0–30: the level was gone. Extra run `1e2-lin-ltp` (R30 fired 1 s after L50): the lamps showed 50,
  then 0–30 when R30 came; both: 0–10; after R10's release: 0–30, the level stays gone.
- f, absolute on a linear wave under HTP: flat stretches at both ends, on R30's beat.
- No playback was switched off by the program: each first wave came back at once when the second was released.

### 2. A wave and a level

The second playback at 0 s, released at 14 s. Columns: −7 to −0.3 s, 1 to 13.5 s, 14.5 to 21.5 s. Runs
`2<letter>-…-run1/2`.

| | what | wave | submasters | before | both on | after the release | beat kept |
|---|---|---|---|---|---|---|---|
| a | W60, then L20 | lin | HTP | 0–60 (30) | 0–60 (30), unchanged | 0–60 | yes |
| a | | lin | LTP | 0–60 (30) | **flat 20** | 0–60 | yes |
| a | | abs | HTP | 0–60 (29) | 20–60 (33), flat bottom | 0–60 | yes |
| a | | abs | LTP | 0–60 (29) | **flat 20** | 0–60 | yes |
| b | W60, then L80 | lin | HTP | 0–60 (30) | **50–100 (78)**, the wave on top of 80, cut at 100 | 0–60 | yes |
| b | | lin | LTP | 0–60 (30) | **flat 80** | 0–60 | yes |
| b | | abs | HTP and LTP | 0–60 (29) | flat 80 | 0–60 | yes |
| c | L20, then W60 | lin | HTP | flat 20 | 0–60 (30) | 0–60 | yes |
| c | | lin | LTP | flat 20 | 0–60 (30) | 0–60 | yes |
| c | | abs | HTP | flat 20 | 20–60 (33) | 0–60 | yes |
| c | | abs | LTP | flat 20 | 0–60 (28) | 0–60 | yes |
| d | R30 over L50, then L20 | lin | HTP | 20–80 (50) | 20–80 (50), unchanged | 20–80 | yes |
| d | | lin | LTP | 0–30 (9), see 1 e | flat 20 | 20–80 | – |

- e: the setting that decides is the submaster's HTP or LTP; both are in the table.

### 3. The same effect, half the size (list S)

Linear over a level. Runs `3b-S`, `3c-S`, twice; table values from run 1, last column the largest difference with run 2
in any lamp. *shift* = phase minus time: steady means the beat is kept. In 3b the Go came 18 s after cue 1's, in 3c 20 s.

**a. Cue 1 from an empty stage (t from its Go).** Level and size both come in over the 10 s.

`3b-S`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1 | 0 | 1 | 1 | 1 | -0 | 1 | +0.47 | 0 |
| 2 | 15 | 7 | 0 | 9 | 8 | 0 | 15 | +0.48 | 0 |
| 5 | 8 | 35 | 30 | 4 | 19 | 0 | 39 | +0.47 | 1 |
| 8 | 28 | 0 | 36 | 63 | 32 | 0 | 63 | +0.48 | 2 |
| 10 | 79 | 34 | 0 | 45 | 40 | -0 | 79 | +0.48 | 2 |

**b. Go to cue 2 (Size 50), 10 s.** It **glides**: the top goes evenly from 80 to 60 and the low from 0 to 20; the shift
does not change.

`3b-S`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 79 | 33 | 1 | 47 | 40 | 0 | 80 | +0.47 | 3 |
| 0.3 | 79 | 45 | 1 | 35 | 40 | 0 | 80 | +0.48 | 0 |
| 2 | 44 | 76 | 36 | 4 | 40 | 4 | 76 | +0.48 | 0 |
| 4 | 8 | 44 | 72 | 36 | 40 | 8 | 72 | +0.48 | 0 |
| 5 | 16 | 21 | 64 | 59 | 40 | 10 | 70 | +0.48 | 0 |
| 6 | 36 | 12 | 44 | 68 | 40 | 12 | 68 | +0.48 | 0 |
| 8 | 64 | 37 | 16 | 43 | 40 | 16 | 64 | +0.48 | 2 |
| 10 | 44 | 60 | 36 | 20 | 40 | 20 | 60 | +0.47 | 1 |
| 14 | 38 | 20 | 42 | 60 | 40 | 20 | 60 | +0.48 | 1 |

**c. The same Go half a wave after the point where a new wave starts** (b: a quarter after it). The same glide, the
shift unchanged.

`3c-S`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 44 | 80 | 34 | 0 | 39 | -1 | 79 | -0.27 | 2 |
| 0.3 | 37 | 80 | 43 | 0 | 40 | 0 | 80 | -0.27 | 1 |
| 2 | 4 | 46 | 76 | 34 | 40 | 4 | 76 | -0.28 | 2 |
| 4 | 36 | 8 | 44 | 72 | 40 | 8 | 72 | -0.27 | 1 |
| 5 | 59 | 16 | 21 | 64 | 40 | 10 | 70 | -0.27 | 2 |
| 6 | 68 | 36 | 12 | 44 | 40 | 12 | 68 | -0.27 | 1 |
| 8 | 44 | 64 | 37 | 16 | 40 | 16 | 65 | -0.27 | 1 |
| 10 | 20 | 44 | 60 | 38 | 41 | 20 | 61 | -0.27 | 2 |
| 14 | 60 | 38 | 20 | 42 | 40 | 20 | 60 | -0.27 | 0 |

**d. Go to cue 3, which says nothing about A–D** (t from that Go): the wave goes on, same size, same beat.

`3b-S`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 52 | 24 | 28 | 56 | 40 | 20 | 60 | +0.47 | 0 |
| 4 | 29 | 56 | 52 | 24 | 40 | 20 | 60 | +0.47 | 2 |
| 8 | 52 | 24 | 28 | 56 | 40 | 20 | 60 | +0.48 | 1 |
| 12 | 28 | 56 | 53 | 25 | 40 | 20 | 60 | +0.48 | 0 |
| 16 | 52 | 23 | 28 | 56 | 40 | 20 | 60 | +0.48 | 0 |

### 4. From an effect to a level

**a and b, the level cue without a stop** (lists 22 to 25, runs `*-nostop`). **The wave does not end**, relative or
absolute.

V, linear (cue 2 gives the level the wave already has): unchanged.

`4a-V-lin-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 70 | 47 | 30 | 54 | 50 | 30 | 70 | +0.47 | 1 |
| 0.3 | 70 | 52 | 30 | 48 | 50 | 30 | 70 | +0.48 | 0 |
| 2 | 53 | 70 | 47 | 30 | 50 | 30 | 70 | +0.48 | 0 |
| 4 | 30 | 52 | 70 | 47 | 50 | 30 | 70 | +0.48 | 1 |
| 6 | 48 | 30 | 52 | 70 | 50 | 30 | 70 | +0.48 | 0 |
| 10 | 52 | 70 | 48 | 30 | 50 | 30 | 70 | +0.48 | 1 |
| 16 | 70 | 47 | 30 | 53 | 50 | 30 | 70 | +0.47 | 2 |

V0, linear: the level goes evenly from 40 to 0 in 10 s, the wave keeps its size of ±40 and its beat, cut off at 0. From
10 s the lamps run 0–40 and stay so; **not dark at 10 s**. (The readings fit "level falling, wave ±40, cut at 0" to
0.8 points on average, 3 at worst; centre, low and top in the table are a sine fit and wrong where *rest* is named.)

`4b-V0-lin-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 80 | 34 | 0 | 46 | 40 | -0 | 80 | +0.48 | 2 |
| 0.3 | 79 | 42 | 0 | 36 | 39 | -0 | 79 | +0.47 | 0 |
| 2 | 38 | 72 | 26 | 0 | 34 | -2 | 71 | +0.47 (rest -4) | 1 |
| 4 | 0 | 30 | 64 | 18 | 28 | -4 | 61 | +0.47 (rest +8) | 1 |
| 6 | 12 | 0 | 20 | 56 | 22 | -6 | 50 | +0.48 (rest -12) | 4 |
| 8 | 48 | 2 | 0 | 14 | 16 | -9 | 41 | +0.46 (rest +16) | 1 |
| 10 | 4 | 40 | 0 | 0 | 11 | -9 | 31 | +0.48 (rest -18) | 4 |
| 13 | 0 | 0 | 32 | 24 | 14 | -6 | 34 | +0.48 (rest +4) | 0 |
| 16 | 39 | 0 | 0 | 8 | 12 | -8 | 32 | +0.47 (rest +16) | 3 |

V, absolute (30↔70, cue 2 at 50): unchanged.

`4a-V-abs-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 49 | 31 | 51 | 69 | 50 | 30 | 70 | +0.24 | 0 |
| 0.3 | 52 | 32 | 48 | 68 | 50 | 30 | 70 | +0.23 | 0 |
| 2 | 68 | 48 | 32 | 52 | 50 | 30 | 70 | +0.23 | 1 |
| 4 | 51 | 69 | 49 | 31 | 50 | 30 | 70 | +0.24 | 0 |
| 6 | 31 | 51 | 69 | 49 | 50 | 30 | 70 | +0.24 | 0 |
| 10 | 69 | 49 | 31 | 51 | 50 | 30 | 70 | +0.24 | 0 |
| 16 | 49 | 31 | 51 | 69 | 50 | 30 | 70 | +0.24 | 0 |

V0, absolute (0↔80, cue 2 at 0): unchanged, **0–80 for as long as it was read**.

`4b-V0-abs-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 38 | 2 | 42 | 78 | 40 | 0 | 80 | +0.24 | 1 |
| 0.3 | 42 | 2 | 38 | 78 | 40 | 0 | 80 | +0.23 | 1 |
| 2 | 78 | 38 | 2 | 42 | 40 | 0 | 80 | +0.23 | 1 |
| 4 | 42 | 78 | 38 | 2 | 40 | 0 | 80 | +0.23 | 0 |
| 6 | 2 | 42 | 78 | 38 | 40 | 0 | 80 | +0.23 | 1 |
| 10 | 79 | 39 | 1 | 41 | 40 | 0 | 80 | +0.24 | 1 |
| 16 | 37 | 3 | 43 | 77 | 40 | -0 | 80 | +0.23 | 1 |

**c. Ended in the program's own way: cue 2 with the effect stop** (lists 2, 3, 12, 13).

V, linear: the wave goes on, keeps its beat and shrinks evenly to nothing at 10 s. The average stays 50: **no dip**.

`4a-V-lin`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 70 | 48 | 30 | 53 | 50 | 30 | 70 | +0.48 | 1 |
| 0.3 | 69 | 53 | 31 | 47 | 50 | 31 | 69 | +0.48 | 1 |
| 2 | 52 | 66 | 48 | 34 | 50 | 34 | 66 | +0.48 | 2 |
| 4 | 38 | 52 | 62 | 48 | 50 | 38 | 62 | +0.48 | 0 |
| 5 | 42 | 44 | 58 | 56 | 50 | 40 | 60 | +0.48 | 0 |
| 6 | 49 | 42 | 51 | 58 | 50 | 42 | 58 | +0.47 | 0 |
| 8 | 54 | 50 | 46 | 50 | 50 | 46 | 54 | +0.48 | 0 |
| 10 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – | 0 |
| 16 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – | 0 |

V0, linear: centre 40 to 0 evenly, size shrinking with it; dark at 10 s (0–1).

`4b-V0-lin`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 80 | 34 | 0 | 46 | 40 | 0 | 80 | +0.47 | 0 |
| 0.3 | 78 | 44 | 0 | 34 | 39 | -0 | 78 | +0.48 | 0 |
| 2 | 38 | 64 | 27 | 0 | 32 | -0 | 65 | +0.47 | 0 |
| 4 | 0 | 28 | 48 | 21 | 24 | -0 | 49 | +0.48 | 1 |
| 5 | 4 | 9 | 37 | 32 | 20 | 0 | 41 | +0.47 | 1 |
| 6 | 14 | 0 | 19 | 32 | 16 | -0 | 33 | +0.48 | 1 |
| 8 | 16 | 7 | 0 | 9 | 8 | 0 | 16 | +0.48 | 0 |
| 10 | 0 | 1 | 0 | 0 | 0 | 0 | 1 | – | 0 |
| 16 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – | 0 |

V, absolute (cue 1 holds the effect only, no level; cue 2 brings 50): the average **dips** from 50 to about 38 at 4 to
6 s and comes back to 50 at 10 s; the wave shrinks on its beat.

`4a-V-abs`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 50 | 30 | 51 | 69 | 50 | 30 | 70 | +0.24 | 0 |
| 0.3 | 51 | 32 | 46 | 66 | 49 | 29 | 68 | +0.25 | 1 |
| 2 | 58 | 41 | 27 | 43 | 42 | 26 | 59 | +0.24 | 0 |
| 4 | 38 | 50 | 38 | 26 | 38 | 26 | 50 | +0.24 | 0 |
| 5 | 33 | 44 | 42 | 31 | 38 | 27 | 48 | +0.24 | 1 |
| 6 | 30 | 38 | 46 | 38 | 38 | 30 | 46 | +0.25 | 0 |
| 8 | 42 | 38 | 42 | 46 | 42 | 38 | 46 | +0.24 | 1 |
| 10 | 50 | 50 | 49 | 50 | 50 | 49 | 50 | – | 0 |
| 16 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – | 0 |

V0, absolute: centre 40 to 0 evenly; dark at 10 s.

`4b-V0-abs`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 38 | 1 | 42 | 78 | 40 | -1 | 80 | +0.24 | 2 |
| 0.3 | 44 | 5 | 34 | 73 | 39 | -0 | 78 | +0.25 | 0 |
| 2 | 64 | 31 | 1 | 33 | 32 | 0 | 65 | +0.24 | 2 |
| 4 | 25 | 48 | 24 | 1 | 24 | -0 | 49 | +0.24 | 0 |
| 5 | 11 | 31 | 30 | 10 | 20 | 0 | 40 | +0.24 | 0 |
| 6 | 1 | 17 | 32 | 16 | 16 | 0 | 33 | +0.24 | 0 |
| 8 | 8 | 0 | 8 | 16 | 8 | 0 | 17 | +0.24 | 1 |
| 10 | 1 | 1 | 0 | 1 | 1 | -0 | 1 | +0.23 | 0 |
| 16 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | – | 0 |

**Extra: cue 2 with up 4 s and down 0 s.**

Without a stop (lists 27, 28): nothing changes, neither linear nor absolute.

`4x-V-lin-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 70 | 48 | 30 | 52 | 50 | 30 | 70 | +0.49 | 2 |
| 0.3 | 70 | 53 | 30 | 47 | 50 | 30 | 70 | +0.49 | 1 |
| 1 | 66 | 62 | 34 | 38 | 50 | 30 | 70 | +0.47 | 0 |
| 2 | 53 | 70 | 47 | 30 | 50 | 30 | 70 | +0.48 | 0 |
| 4 | 30 | 53 | 70 | 47 | 50 | 30 | 70 | +0.48 | 1 |
| 6 | 47 | 30 | 53 | 70 | 50 | 30 | 70 | +0.48 | 1 |

`4x-V-abs-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 50 | 30 | 50 | 70 | 50 | 30 | 70 | +0.24 | 1 |
| 0.3 | 52 | 32 | 48 | 68 | 50 | 30 | 70 | +0.24 | 1 |
| 1 | 59 | 39 | 41 | 61 | 50 | 30 | 70 | +0.24 | 1 |
| 2 | 69 | 49 | 31 | 51 | 50 | 30 | 70 | +0.23 | 1 |
| 4 | 51 | 69 | 49 | 31 | 50 | 29 | 71 | +0.23 | 1 |
| 6 | 31 | 51 | 69 | 49 | 50 | 30 | 70 | +0.24 | 1 |

With the stop (lists 6, 16): linear: the wave shrinks to nothing in 4 s, average 50 throughout, **no dip, not dark**.

`4x-V-lin-up4down0`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 70 | 46 | 30 | 54 | 50 | 30 | 70 | +0.47 | 1 |
| 0.3 | 69 | 52 | 31 | 48 | 50 | 31 | 69 | +0.48 | 0 |
| 1 | 62 | 59 | 38 | 41 | 50 | 35 | 65 | +0.48 | 1 |
| 2 | 52 | 60 | 49 | 40 | 50 | 40 | 60 | +0.48 | 0 |
| 4 | 49 | 50 | 50 | 50 | 50 | 49 | 50 | – | 0 |
| 6 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – | 0 |

Absolute: the average dips to about 37 at 2 s and is 50 again from about 4 s; lowest lamp about 26; not dark.

`4x-V-abs-up4down0`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 50 | 31 | 50 | 70 | 50 | 31 | 70 | +0.25 | 1 |
| 0.3 | 50 | 31 | 46 | 65 | 48 | 29 | 67 | +0.24 | 0 |
| 1 | 48 | 33 | 33 | 48 | 41 | 26 | 56 | +0.25 | 1 |
| 2 | 48 | 37 | 28 | 38 | 37 | 27 | 48 | +0.24 | 0 |
| 4 | 48 | 49 | 48 | 47 | 48 | 47 | 49 | +0.24 | 2 |
| 6 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | – | 0 |

### 5. From an effect to another effect (list T)

Cue 2 holds the faster effect and no stop. **No step at the Go.** For the 10 s both waves run: the swing gets smaller and
larger; after it the cycle is 4 s and the size 0–80. For the linear runs a straight cross-fade of the old wave (running
on) and the new one fits the readings to 1.3 points on average, 4.7 at worst. *shift* is against 8 s, so after the fade
it climbs by half a cycle per 4 s.

`5-T-lin`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| -1 | 15 | 71 | 65 | 9 | 40 | 0 | 80 | -0.02 | 1 |
| 0.3 | 0 | 39 | 80 | 41 | 40 | 0 | 80 | -0.03 | 5 |
| 1 | 17 | 16 | 63 | 64 | 40 | 6 | 74 | +0.00 | 3 |
| 2 | 38 | 15 | 42 | 65 | 40 | 15 | 65 | -0.01 | 1 |
| 3 | 46 | 20 | 34 | 60 | 40 | 19 | 61 | -0.08 | 0 |
| 4 | 61 | 22 | 19 | 58 | 40 | 12 | 68 | -0.11 | 0 |
| 5 | 75 | 46 | 5 | 34 | 40 | 4 | 76 | -0.10 | 3 |
| 6 | 45 | 80 | 35 | 0 | 40 | 0 | 80 | -0.02 | 3 |
| 7 | 6 | 56 | 74 | 24 | 40 | 2 | 78 | +0.06 | 1 |
| 8 | 22 | 12 | 58 | 68 | 40 | 6 | 74 | +0.16 | 1 |
| 9 | 72 | 31 | 8 | 49 | 40 | 7 | 73 | +0.33 | 2 |
| 10 | 50 | 78 | 30 | 2 | 40 | 1 | 79 | +0.46 | 2 |
| 11 | 1 | 49 | 79 | 31 | 40 | -0 | 80 | -0.41 | 6 |
| 12 | 32 | 1 | 48 | 79 | 40 | 0 | 80 | -0.28 | 2 |
| 13 | 80 | 34 | 0 | 46 | 40 | 0 | 80 | -0.15 | 7 |
| 14 | 49 | 79 | 31 | 1 | 40 | 0 | 80 | -0.04 | 3 |

`5-T-abs`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| -1 | 19 | 21 | 61 | 59 | 40 | 0 | 80 | +0.24 | 2 |
| 0.3 | 43 | 5 | 35 | 74 | 39 | 1 | 78 | +0.24 | 0 |
| 1 | 52 | 22 | 24 | 57 | 39 | 7 | 71 | +0.24 (rest -2) | 2 |
| 2 | 63 | 40 | 16 | 41 | 40 | 16 | 64 | +0.24 | 1 |
| 3 | 55 | 42 | 26 | 38 | 40 | 23 | 57 | +0.16 | 0 |
| 4 | 55 | 62 | 25 | 19 | 40 | 4 | 77 | +0.15 | 2 |
| 5 | 31 | 69 | 47 | 11 | 40 | 2 | 77 | +0.18 | 2 |
| 6 | 3 | 43 | 77 | 37 | 40 | 0 | 80 | +0.23 | 0 |
| 7 | 32 | 8 | 48 | 72 | 40 | 0 | 80 | +0.32 | 2 |
| 8 | 67 | 28 | 13 | 52 | 40 | 1 | 79 | +0.42 | 0 |
| 9 | 46 | 70 | 34 | 10 | 40 | 5 | 75 | -0.41 | 1 |
| 10 | 4 | 43 | 76 | 37 | 40 | 1 | 79 | -0.27 | 1 |
| 11 | 35 | 5 | 45 | 75 | 40 | 0 | 80 | -0.16 | 1 |
| 12 | 73 | 33 | 7 | 47 | 40 | 0 | 80 | -0.04 | 1 |
| 13 | 46 | 74 | 34 | 6 | 40 | -0 | 80 | +0.09 | 1 |
| 14 | 5 | 45 | 75 | 35 | 40 | 0 | 80 | +0.22 | 2 |

### 6. The Go comes while the effect is still coming in (list G)

t from the second Go, 3 s after the first.

**Cue 3 without a stop** (list 26): the wave **goes on coming in** over its own 10 s, as if cue 3 had not spoken of it:
half swing about 12 at the second Go, 20 at 2 s, 32 at 5 s, full (±40) from 7 s; it stays, cut off at 0 (0–70).

`6-G-nostop`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| -3 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | – | 0 |
| -2 | 33 | 28 | 29 | 34 | 31 | 28 | 34 | -0.41 | 1 |
| 0 | 42 | 39 | 24 | 25 | 33 | 21 | 44 | -0.40 | 1 |
| 0.1 | 42 | 41 | 24 | 24 | 33 | 21 | 45 | -0.39 | 1 |
| 1 | 35 | 48 | 30 | 18 | 33 | 17 | 48 | -0.40 | 1 |
| 2 | 21 | 48 | 44 | 17 | 32 | 13 | 52 | -0.40 | 0 |
| 3 | 8 | 35 | 56 | 30 | 32 | 8 | 56 | -0.39 | 0 |
| 4 | 10 | 15 | 54 | 48 | 32 | 4 | 59 | -0.40 | 2 |
| 5 | 28 | 0 | 35 | 63 | 32 | -0 | 63 | -0.39 | 0 |
| 7 | 70 | 26 | 0 | 36 | 33 | -2 | 69 | -0.40 (rest +4) | 0 |
| 10 | 6 | 62 | 54 | 0 | 31 | -9 | 70 | -0.40 | 0 |
| 13 | 25 | 0 | 35 | 70 | 32 | -3 | 68 | -0.40 (rest -5) | 1 |

**Cue 3 with the stop** (list 5): half swing 12 at the second Go, **it only gets smaller** (highest after it: 45, at
+0.1 s), and it is gone at 3 s. The level glides to 30 over the 10 s.

`6-G`

| t (s) | A | B | C | D | centre | low | top | shift | run 2 apart |
|---|---|---|---|---|---|---|---|---|---|
| -3 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | – | 0 |
| -2 | 33 | 28 | 29 | 34 | 31 | 27 | 34 | -0.40 | 0 |
| -1 | 39 | 31 | 25 | 33 | 32 | 25 | 39 | -0.40 | 1 |
| 0 | 42 | 40 | 24 | 26 | 33 | 21 | 45 | -0.40 | 1 |
| 0.5 | 39 | 42 | 27 | 24 | 33 | 22 | 44 | -0.41 | 1 |
| 1 | 34 | 41 | 32 | 24 | 33 | 24 | 41 | -0.39 | 1 |
| 2 | 30 | 36 | 35 | 29 | 32 | 28 | 37 | -0.39 | 1 |
| 2.5 | 30 | 34 | 34 | 31 | 32 | 30 | 35 | -0.40 | 0 |
| 3 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | – | 0 |
| 4 | 32 | 32 | 32 | 32 | 32 | 32 | 32 | – | 0 |
| 7 | 31 | 31 | 31 | 31 | 31 | 31 | 31 | – | 0 |
| 10 | 30 | 30 | 30 | 30 | 30 | 30 | 30 | – | 0 |

### 7. The playback's fader at 50 %

Submaster level set over OSC: 50 % at 0 s, full at 10 s, 50 % at 20 s, 0 at 30 s. Runs `7a-W60-*`, `7b-R30overL50-*`,
twice.

| Look | submaster Master | fader 50 | full | fader 0 |
|---|---|---|---|---|
| W60 | `Proportional` (as made) | **0–45**: level 15, effect size still ±30, cut off at 0 (average 18) | 0–60 | dark |
| W60 | `Intensity Master` | **0–30**: level and size both halved | 0–60 | dark |
| R30 (fader) over L50 | `Proportional` | **20–80**, size not scaled | 20–80 | flat 50 |
| R30 (fader) over L50 | `Intensity Master` | **35–65**, size halved | 20–80 | flat 50 |

The beat was the same before and after each fader move.

### 8. Do two playbacks keep time?

Sub 21 (A, C), 3 s later sub 22 (B, D), runs `8-split-run1/2`. Each starts at its own beginning: A at its top at −1 s, B
at +2 s, then every 8 s. **They are 3 s out of step**, not on one clock. Within each submaster its two lamps are half a
cycle apart. A switch for it was **not seen** in the effect or submaster settings.

### 9. Movement: two effects on Pan (lamp M)

Pan in degrees as shown, read over OSC. P0 + M1 = sub 31: Pan −20 to +20 around 0, 8.0 s. Runs `9a` to `9d`, twice,
alike. t from the second playback.

| | then | Pan while both are on | at the start | after its release |
|---|---|---|---|---|
| a | M2 (3 s, ±7, in 0 s) | **M2 only**: −7 to +7, 3.0 s | M1 gone at once (from 20 to about 2 in 0.1 s) | M1 back at once, on the beat it would have had |
| b | M2F (the same, in 10 s) | M1 **gives way over the 10 s** while M2 comes in: turning points −7 at 3.5 s, +4 at 7 s, −4 at 8.5 s, +7 / −7 from 10 s | no step | M1 back at once, on its beat |
| c | M2F with its fader at 50 | **M2 in full**: −7 to +7; M1 does not move at all | at once (no fade on a fader move) | at 0: M1 back at once |
| d | P1 (Pan 135, no effect) | **stands still at 135** | at once | M1 back at once, on its beat |

### Also noticed

- A cue that gives a plain level does not end an effect by itself, relative or absolute. Recording such a cue from Live
  put an effect stop in it.
- Setting a submaster to `Intensity Master` changed its Dwell to Hold.
- The values of an absolute wave are straight lines from one action to the next.

### Where the sheet was wrong or did not fit

- *First choice: read what it sends*: Eos Offline sends nothing; the OSC way was used.
- *Give the Go 2 s after A was at its lowest*: a new linear wave in Eos starts at its middle going up, which is just that
  point, so a restart would not show there. The Go was given 2 s (3 b) and 4 s (3 c) after it.
- *A plain level should end an absolute effect and not a relative one*: it ended neither.
- A cue list is LTP and a submaster HTP as made; `/eos/sub/n/fire` works as written. A fader needs
  `/eos/fader/1/config/10` before its Go. `Sneak` does not stop an effect. Typed scale `7` was read as 70; `07` gives 7.

### Settings changed, and put back

| What | Put back? |
|---|---|
| Record Defaults *Auto Playback* to Disabled (the first recording came out wrong with it on; recorded anew) | No: left off in the new shows |
| Art-Net enabled for one probe | Yes, Disabled |
| Submasters HTP to LTP for tries 1 and 2 | Yes, HTP |
| Submasters 1 and 7 to `Intensity Master` for try 7 | Yes, `Proportional`, Dwell Manual |

Timecode was not touched. Eos and its start window were closed at the end.

### What was not done

- Reading DMX (none sent).
- *Repeat on Go* and *Continuous run* not found; HTP/LTP of the cue lists read for lists 1 and 5 only.
- Lists 22 to 28 ran on no fader, and are not in a saved show.

### Captures

`tryout-captures/eos/effects/` in the main checkout (not in git): `runs/<run>.csv` (t, A–D or Pan),
`-commands.csv`, `-osc.tsv`; `log/`, `tools/`, `originals/` and `.jpg` captures. Files named `invalid-*` are from the
first, wrong recordings and count for nothing.
