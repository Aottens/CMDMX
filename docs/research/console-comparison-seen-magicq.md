# Console comparison: what was seen in MagicQ

Only *seen*: every value below comes from a capture unless it is marked **not captured**. Sheet:
`console-comparison-darkens-tryout.md`. Run on 2027-01-01. This file gives no judgement and no advice.

## Area 1: what darkens a lamp

### Setup

- MagicQ PC **1.9.8.3**, Demo Mode, macOS, Mac mini. No ChamSys hardware, no lighting rig.
- **First check:** lamp 1 `@ 50` shows 50 % in Outputs `VIEW HEADS` and 127 in `VIEW DMX`. Bytes fill, so the tables have
  *shown* and *bytes*.
- **Output to the network, as found** (Setup, View DMX I/O; `setup-dmxio-found-*`): universes 1–64 all **Disabled**.
  Universe 1 out type "sACN Unicast" (sACN universe 1), the others Art-Net; in type Art-Net; test None; copy No;
  visualiser MagicVis. The same in `darkens` (`setup-dmxio-darkens-u01-16`). **As left:** universes 1–64 all **Disabled**,
  read again at 17:18 with `darkens-7b` loaded (`setup-dmxio-left-*`) and at 17:27 with `darkens-7d` loaded, just before
  closing (`setup-dmxio-close-*`). No output or network setting was changed. With MagicQ running the program held UDP ports 6454 and 6553.
- **Shows.** At launch MagicQ loaded `ThuDec311206242026.sbk` and **saved it again by itself** (no save command was given):
  - before: 73703 bytes, sha256 `05091977ed7b3ccfc240c56ff932f7773aad5597febd84c461eaa71f5d70d4fa`;
  - after: 73344 bytes, dated 1 January 15:55, sha256 `b9c009619c5109a2bf610972a9ed197c6d1e7f18b4f9f210ab1d39b9f7da81d6`.
  - Nothing was written back. A copy of the file as it was is in the captures folder under `originals/`.
  - `ThuDec311204192026.sbk` is unchanged (sha256 starts `d9f9fd0e`). `lastshow.shw` was also rewritten by the program.
- **New show** `darkens`. Copies made from it or from `darkens-before`: `darkens-before`, `-3`, `-3b`, `-6a`, `-6c`,
  `-6c-removed`, `-6d`, `-6l12`, `-7`, `-7b`, `-7c` (a copy of `-7b`) and `-7d` (a copy of `darkens-before`). The program
  also wrote `FriJan11556252027.sbk`.
- **Closing** (`QUIT`, "Stop show and quit to desktop?", YES): the only show file that changed was `darkens-7d.sbk`.
- **Program mode:** Live (Cue Stack). New cue stacks: Fade 3.00 s, Track `HLF` (it tracks), "Fader controls HTP chans"
  Yes, LTP No, "Ignore Masters (Int + Size)" No, priority Normal. Fades were set to 0 except on the effect stack of 7 iii.
- `Auto VDIMs`: **Off** as found, not changed. DBO function: **DBO momentary** as found, not changed. Grand master
  function: "Grand Master".
- **Views** used: Outputs `VIEW HEADS` for *shown*; Outputs `VIEW CHANS` + `VIEW DMX` + `VIEW VALS`, universe 1, for
  *bytes*.

#### The rig and the types

HTP or LTP as Patch `VIEW CHANS` gives it (`0-types-chans-*`).

| No | Type (library) | Mode | Address | Channels |
|---|---|---|---|---|
| 1, 7 | Generic `Dimmer` | | 001, 084 | Dimmer (HTP) |
| 2, 3 | Generic `LEDRGB` | HTP | 002–004, 005–007 | R, G, B (**HTP**); no dimmer |
| 4 | Martin `Aura` | Standard (14) | 008–021 | 008 Shutter (LTP), 009 Dimmer (HTP), 010 Zoom, 011–014 Pan/Tilt, 015 Control, 016 Col Macro, 017–020 RGBW, 021 CTC (LTP) |
| 5 | Generic `Led10bar` | DSRGB (32) | 022–053 | 022 Dimmer (HTP), 023 Strobe (LTP), cells from 024, 3 channels each (LTP) |
| 6 | Generic `Led10bar` | RGB (30) | 054–083 | cells from 054, 3 channels each (**LTP**); no dimmer |
| 8 | Generic `LEDWhite` | 8bit | 085 | White (**HTP**); no dimmer |
| 12 | Generic `LEDRGB` | LTP | 086–088 | R, G, B (**LTP**); no dimmer |
| 13 | Generic `LEDRGB` | VDIM | 089–091 | R, G, B (**LTP**), plus an unpatched head `13v` (VDIM) |
| 14 | Generic `LEDWhite` | 8bit LTP | 092 | White (**LTP**), default 000; no dimmer |

The channels of 2, 3, 6 and 8 hold no dimmer: the sheet's check holds.

### Captures

`tryout-captures/magicq/darkens/` on the owner's Mac mini (not in git), `.jpg`, named
`<try-out>-<step>…`. `originals/` holds the three show files that were there before the program was started.

### Results

Byte triples are in the order R, G, B. Bar cells: "cell 1" is `5.1` or `6.1` (three channels from the first cell address),
"cell 2" the next three.

#### 0. What does the patch give?

Bytes **at rest**, nothing playing (`0-rest-dmx`): 001 = 000; 002–007 = 000; lamp 4: shutter 255, dimmer 000, RGBW 255;
bar 5: dimmer 000, **cells 255**; bar 6: 000; 084–092 = 000. Shown at rest (`0-rest-heads`): lamps 2, 3, 6, 12 colour
0 %; 4 and 5 intensity 0 %, colours 100 %; 8 and 14 white 0 %; 13 intensity 0 %, colours 100 % (its bytes are 000).

| Lamp | intensity there? added by the program? | only `@ FULL`: shown · bytes | only red full: shown · bytes |
|---|---|---|---|
| 2 | **No** | RGB 100 100 100 · 255 255 255 (the command set the colour) | R 100 · 255 0 0, **lit** |
| 8 | No | white 100 · 255 | no colour to set |
| 12 | No | RGB 100 100 100 · 255 255 255 | R 100 · 255 0 0, **lit** |
| 13 | **Yes**, added by the VDIM mode (head `13v`) | intensity 100 · 255 255 255 | R 100 · **0 0 0**, not lit |
| 14 | No | white 100 · 255 | no colour to set |

- "Red full" means red 100 and green and blue set to 0.
- Lamp 2 `@ 50` answers "Levels set @50%", and still sends 255 255 255 (`0-lamp2-at50-*`).
- Outputs `VIEW INT` lists only lamps 13, 1, 4, 5 and 7 (`0-all-full-int`).

| Lamp | intensity on the lamp, on a cell, on both, neither |
|---|---|
| 4 | On the lamp (real channel). `@ FULL`: dimmer 255 |
| 5 | On the bar only (real channel 022). `5.1 @ FULL` and `5.1 @ 50` move the **bar's** dimmer (255, 127); the cells do not change. A colour on `5.1` moves the cell |
| 6 | Neither. `6 @ FULL` sets all cells' colour to 255. `6.1 @ 50` answers "Levels set @50%" and sends 054–056 = **255**, the rest 000 |

#### 1. Blackout and grand master on a lamp without a dimmer

Look Red (PB1): 1 full; 2 and 12 red; 8 white; 13 red with intensity full; 14 full. Blackout is the DBO button, held.

Bytes (`1-*-dmx`):

| Step | 1 | 2 (RGB HTP) | 8 (white HTP) | 12 (RGB LTP) | 13 (VDIM) | 14 (white LTP) |
|---|---|---|---|---|---|---|
| a. Red on | 255 | 255 0 0 | 255 | 255 0 0 | 255 0 0 | 255 |
| b. grand master about 50 % | 132 | 132 0 0 | 132 | **255 0 0** | 132 0 0 | **255** |
| c. grand master 0 | 0 | 0 0 0 | 0 | **255 0 0** | 0 0 0 | **255** |
| d. grand master full, DBO held | 0 | 0 0 0 | 0 | **255 0 0** | 0 0 0 | **255** |
| e. DBO released | 255 | 255 0 0 | 255 | 255 0 0 | 255 0 0 | 255 |
| f. playback fader of Red at 50 | 129 | 129 0 0 | 129 | **255 0 0** | 129 0 0 | **255** |

Shown (`1-*-heads`):

| Step | 1 | 2 | 8 | 12 | 13 | 14 |
|---|---|---|---|---|---|---|
| a, e | 100 | R 100 | 100 | R 100 | int 100, R 100 | 100 |
| b | 52 | R 52 | 52 | R 100 | int 52, R 100 | 100 |
| c, d | 0 | R 0 | 0 | R 100 | int 0, R 100 | 100 |
| f | 51 | R 51 | 51 | R 100 | int 51, R 100 | 100 |

#### 2. The shutter under blackout

Lamp 4 by a look on PB2 (`4 @ FULL`).

| Step | shown | shutter byte 008 | dimmer byte 009 |
|---|---|---|---|
| a. before | int 100, Open | 255 | 255 |
| b. grand master about 50 % | int 51, Open | 255 | 129 |
| c. DBO held | **not captured** | 255 | 0 |
| d. DBO released | **not captured** | 255 | 255 |

#### 3. The bar and its cell

Done after try-out 6 (in `darkens-3` and `darkens-3b`, copies of `darkens-before`). Set by itself, colour on `5.1` moves
024–026 and on `5.2` moves 027–029 (`3-cell2-red50-*`).

Lamp 5, white, by looks (`3-a` … `3-f`):

| Step | bar: shown · byte 022 | cell 1: shown · bytes 024–026 | cell 2: shown · bytes 027–029 |
|---|---|---|---|
| a. bar 100, cells as they are | 100 · 255 | 100 · 255 255 255 | 100 · 255 255 255 |
| b. bar 50 | 50 · 127 | 100 · 255 255 255 | 100 · 255 255 255 |
| c. bar 50, cell 1 at 50 | 50 · 127 | 50 · 127 127 127 | 100 · 255 255 255 |
| d. c, grand master about 50 % | 26 · 067 | 50 · 127 127 127 | 100 · 255 255 255 |
| e. c, DBO held | 0 · 000 | 50 · 127 127 127 | 100 · 255 255 255 |
| f. bar 0, cell 1 at 100 | 0 · 000 | 100 · 255 255 255 | 100 · 255 255 255 |

In d, e and f the masters and the bar's level move byte 022 only; the cells keep their value, shown and sent.

Lamp 6 (no dimmer at all):

| Step | how | cell 1: shown · bytes 054–056 | other cells: shown · bytes 057–083 |
|---|---|---|---|
| a | look `6 @ FULL` | 100 · 255 255 255 | 100 · all 255 |
| b | look `6 @ 50` | 100 · 255 255 255 | 100 · all 255 |
| c | look `6 @ 50`, then `6.1` colour 50 | 50 · 127 127 127 | 100 · all 255 |
| d | c, grand master about 56 % (lamp 1 at full read 142) | 50 · 127 127 127 | 100 · all 255 |
| e | c, DBO held | 50 · 127 127 127 | 100 · all 255 |
| f | by hand, `6 @ 0` | programmer 100 · 255 255 255 | programmer 100 · all 255 |

- **Can the whole bar be set there?** Not by level: `6 @ 50` and `6 @ 0` answer "Levels set" and leave every cell at 100 %.
- **`6 @ 0` from an empty programmer lit the whole bar**: 054–083 = 255 (`3-6f-at0-hand-dmx`, `3-6-at0-prog`).
- **f:** the bar has no 0 of its own, so "bar at 0, cell 1 at 100" could not be set apart; all cells stay lit.
- In d and e neither master touches bar 6. e was checked a second time by hand with lamp 1 beside it: lamp 1 went
  255 → 000 → 255 while 054–056 stayed 127 (`3-6c-hand-witness-dmx`, `3-6e-hand-*`).

#### 4. The house light kept out

Cue stack option *Ignore Masters (Int + Size)* = Yes on PB3 (lamp 7 full); lamp 1 full on PB4. No option on the lamp was
found.

| Step | 1 byte | 7 byte |
|---|---|---|
| a. before | 255 | 255 |
| b. grand master about 50 % | 129 | 255 |
| c. DBO held | 0 | 255 |
| d. 7 by hand at full, PB3 off; before DBO (grand master about 97 %) | 248 | 248 |
| d. the same, DBO held | 0 | **0** |

The exemption is a thing of the playback: by hand lamp 7 follows the masters.

#### 5. The hand

`1 @ FULL`; lamp 2 red by the colour encoders.

| Step | 1 byte | 2 bytes |
|---|---|---|
| a. before | 255 | 255 0 0 |
| b. grand master about 50 % | 129 | 129 0 0 |
| c. DBO held | 0 | 0 0 0 |
| d. DBO released, grand master full | 255 | 255 0 0 |

#### 6. A lamp gets an intensity after the show was made

Done as the sheet writes it: lamps 2 and 3 have no intensity. List L on PB5 (cue 1: 2, 3, 12 red; cue 2: lamp 1 at 50;
cue 3: 2, 3, 12 green, red and blue 0), tracking on; chase C on PB6 as a two-cue stack stepped by GO (red, blue); look P
on PB7 with colour palette C11 (R 100, G 50, B 0) on 2, 3, 12. Saved as `darkens-before`. Lowering a playback without
releasing it leaves lamp 12 (LTP) lit while 2 and 3 go to 000.

**6a. Lamp 2 → Generic `DimRGB`** (`darkens-6a`), by `MORPH HEAD`. It asks **"Morph head(s) into Generic_DimRGB.hed"**
(YES / NO / CANCEL, NO highlighted). Then: **"Morphed Heads - some did not fit and were unpatched"**; lamp 2 was
unpatched and its name became `DimRGB`; it was given address 101 (101 Dimmer HTP; 102–104 R, G, B, now **LTP**). Nothing
was said about cues or palettes. At rest it then sends dimmer 0, colour 255 255 255.

| | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|
| 2 before (R G B) | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 127 0 |
| 2 after (R G B, dimmer) | 255 0 0, **0** | 255 0 0, **0** | 0 255 0, **0** | 255 0 0, **0** | 0 0 255, **0** | 255 127 0, **0** |
| 3 after | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 127 0 |

Shown after the change was **not captured**.

- **Cue 1 of L** holds for lamp 2 red 100, green 0, blue 0 and **no intensity** (`6a-cue1-contents`).
- **The palette** holds for lamp 2 100, 50, 0 and no intensity (`6a-palette-contents`).
- **L cue 1 straight to cue 3:** lamp 2 0 255 0, dimmer 0; lamp 3 0 255 0.
- **DBO at L1:** lamp 2 unchanged (dimmer 0, colour 255 0 0); lamp 3 0 0 0; lamp 12 255 0 0.
- **The palette by hand**, editors closed: before the change the programmer shows `C11` for R, G, B, no intensity column,
  bytes 255 127 0. After it: `C11` for R, G, B, the intensity column empty, bytes dimmer **0**, colour 255 127 0.

**6b. Taking it back.** `UNDO` in the patch window answers "Undone Prog"; the patch did not change
(`6b-after-undo-patch`). The head was morphed back (Generic `RGB`, mode `HTP (3)`, address 002). The six (`6b-*`): lamps
2 and 3 send the same as before.

**6c. A virtual dimmer, without changing type** (`darkens-6c`, `SHIFT` + `ADD VDIM` on lamp 2). It asks "Add vdim for
head(s)"; a new unpatched head `2v` (Generic Dimmer, `VDIM`) appears; lamp 2 keeps its type and address.

| Lamp 2 bytes | rest | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|---|
| with the VDIM | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 |
| after `REMOVE VDIM` (`2v` gone) | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 0 |
| after saving as `darkens-6c-removed` and loading it | 0 0 0 | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 127 0 |

Lamp 3 sends the same as before in all of them. After `REMOVE VDIM` lamp 2 also stayed at 0 0 0 with red by hand and with
`2 @ FULL` (`6c-removed-hand-red-*`, `6c-removed-2full-*`), until the show was saved and loaded again.

**6d. The change while L cue 1 is on stage** (`darkens-6d`). Before: 2, 3, 12 send 255 0 0. The morph was **not refused**:
the same question and the same message, lamp 2 unpatched while PB5 was still active. With the patch still open, after
lamp 2 was given address 101: 101 = 000, 102 = 255, 103 and 104 = 000. After leaving the patch the same: lamp 2 **dark**
(dimmer 0), 002–004 = 000, lamps 3 and 12 still 255 0 0. Bytes while lamp 2 was unpatched were **not captured**.

**6a once more with lamp 12** (`darkens-6l12`; `LEDRGB` LTP → `DimRGB`, address 105):

| | L1 | L2 | L3 | C1 | C2 | P |
|---|---|---|---|---|---|---|
| 12 before (R G B) | 255 0 0 | 255 0 0 | 0 255 0 | 255 0 0 | 0 0 255 | 255 127 0 |
| 12 after (R G B, dimmer) | 255 0 0, **0** | 255 0 0, **0** | 0 255 0, **0** | 255 0 0, **0** | 0 0 255, **0** | 255 127 0, **0** |
| 2 and 3 after | as before | as before | as before | as before | as before | as before |

#### 7. The hard cases

Added to a copy of `darkens-before` (kept as `darkens-7b`), played, then lamp 2 morphed to `DimRGB` at 101 and played
again. "2 after" is R G B, dimmer.

- **i.** PB8: cue 1: 2 and 3 red; cue 2: red, green, blue of 2 and 3 recorded at 0.
- **ii.** List L with the `Track` field of all three cues emptied.
- **iii.** **Not in L cue 1** but on its own stack (PB9, fade 3 s): cue 1: 2, 3, 12 red with the library colour effect
  `redblue`, speed 8.00 s; cue 2: lamp 1 at 50. Played first with cue 2 not blocked (second table below), then with cue 2
  blocked by the button `BLOCK CUE` in the CUE window (further below).

| | 2 before | 2 after | 3 before | 3 after |
|---|---|---|---|---|
| **i.** cue 1 (red) | 255 0 0 | 255 0 0, 0 | 255 0 0 | 255 0 0 |
| **i.** cue 2 (colour at 0) | 0 0 0 | 0 0 0, 0 | 0 0 0 | 0 0 0 |
| **ii.** cue 1 | 255 0 0 | 255 0 0, 0 | 255 0 0 | 255 0 0 |
| **ii.** cue 2 (says nothing of 2, 3) | 0 0 0 | **255 255 255**, 0 | 0 0 0 | 0 0 0 |

With tracking off, cue 2 is dark for lamp 2 before (colour 0) and after (dimmer 0, colour at its default white). Lamp 12
is 0 0 0 in cue 2, before and after. Cue 3 of ii was not played.

**iii, cue 2 not blocked.** Red byte at three moments per cue, about 2 to 3 s apart (**not timed**). Lamps: 2 / 3 / 12.

| | moment 1 | moment 2 | moment 3 |
|---|---|---|---|
| before, cue 1 | 176 / 004 / 176 | 254 / 000 / 000 | 254 / 254 / 000 |
| before, cue 2 | 000 / 254 / 000 | 000 / 254 / 254 | 000 / 254 / 254 |
| after, cue 1 (lamp 2 dimmer 0) | 255 / 004 / 174 | 254 / 000 / 000 | 254 / 254 / 000 |
| after, cue 2 (lamp 2 dimmer 0) | 000 / 254 / 000 | 000 / 254 / 254 | 000 / 000 / 254 |

The effect runs on in cue 2, before and after; lamp 2 gets it with dimmer 0. **Only the red bytes moved**: the blue bytes
were 000 in every capture.

**iii, cue 2 blocked** (`darkens-7c`, `7iiib-*`). `BLOCK CUE` **asks nothing**; the message line says **"Cue Blocked"**.

| Cue 2 of the effect stack | `VIEW LEVELS` | `VIEW FX` |
|---|---|---|
| before | lamp 1 dimmer 50 % | "No FX in the Cue - levels only." |
| after | lamp 1 dimmer 50 %; lamps 2, 3, 12 Cyan 100 %, Magenta 0 %, Yellow 0 %, **no dimmer value** | `redblue`, 3 heads, speed 8.00 s, size 100 %, spread 100 %, spd type Run, direction Fwd |

Red byte at three moments per cue (**not timed**), lamps 2 / 3 / 12. "After" is after the morph of lamp 2 to `DimRGB` at
101, made with the blocked cue already saved.

| | moment 1 | moment 2 | moment 3 |
|---|---|---|---|
| before, cue 1 | 000 / 000 / 254 | 254 / 000 / 000 | 254 / 254 / 000 |
| before, cue 2 (blocked) | 254 / 000 / 000 | 000 / 254 / 254 | 000 / 000 / 254 |
| after, cue 1 (lamp 2 dimmer 0) | 254 / 000 / 000 | 254 / 254 / 000 | 000 / 254 / 000 |
| after, cue 2 (blocked; lamp 2 dimmer 0) | 254 / 000 / 254 | 254 / 000 / 000 | 000 / 254 / 254 |

- The effect runs in the blocked cue 2, before and after. Green and blue bytes were 000. Lamp 1 was 127 in cue 2.
- After the morph the blocked cue holds **no intensity** for lamp 2 (`7iiib-morphed-cue2-levels`); byte 101 was 000 in all
  six captures.

**The same on list L, no effect** (`darkens-7d`, tracking on, `7iiic-*`). Cue 2 before `BLOCK CUE`: lamp 1 dimmer 50 %, no
FX. After: lamp 1 dimmer 50 %; lamps 2, 3, 12 Cyan 100 %, Magenta 0 %, Yellow 0 %, **no dimmer value**. Lamp 2 was then
morphed to `DimRGB` at 101; cue 2 holds the same, with no intensity for lamp 2.

| After the morph | 1 | lamp 2: dimmer 101 | lamp 2: R G B 102–104 | 3 | 12 |
|---|---|---|---|---|---|
| cue 1 | 000 | 000 | 255 000 000 | 255 000 000 | 255 000 000 |
| cue 2 (blocked), two captures | 127 | **000** | 255 000 000 | 255 000 000 | 255 000 000 |

Twice during this run a morph hit lamp 13 instead of lamp 2 (the patch cursor was on another row). Both times the show
was loaded again without saving; no value above comes from those attempts.

### Also noticed

- A lamp without an intensity (2, 3, 6, 8, 12, 14) sends 000 at rest; bar 5's cells stand at 255 behind a dimmer at 0, and
  lamp 4's colours at 255 behind its dimmer.
- `@` with a level on a colour lamp without a dimmer does not give a level: the message names the level and the colour goes
  to, or stays at, 100 %.
- The grand master and DBO moved the intensity channels, the HTP colour and white channels (2, 3, 8) and, through its
  VDIM, lamp 13. They did not move the LTP colour or white channels of lamps 6, 12 and 14, or the cells of bar 5.
- A morph to `DimRGB` renames the lamp and turns its colour channels from HTP into LTP (lamp 2).
- The heads view headed the colour columns `Cyan / Mag / Yel` in some captures and `Red / Green / Blue` in others.
- The cue stack column `Block FX` is "Set Block FX from other playbacks" (`7iii-blockfx-dialog`), not a blocking cue; that
  is the button `BLOCK CUE` at the top right of the CUE window.

### Settings changed, and put back

| What | Where | Put back? |
|---|---|---|
| *Ignore Masters (Int + Size)* = Yes on PB3 | show `darkens` and its copies | No: it is part of try-out 4 |
| Fades set to 0 | cue stacks in `darkens` and its copies | No |
| `Track` emptied on the three cues of list L | `darkens-7` copies | No |
| Lamp 2 type and address | `darkens-6a`, `-6d`, `-7b` and `-7c` (not saved after the morph), `-7d` (saved) | Put back in `darkens-6a` only |
| Cue 2 blocked | `darkens-7c` (effect stack), `darkens-7d` (list L) | No |
| Lamp 12 type and address | `darkens-6l12` | No |
| VDIM on lamp 2 | `darkens-6c` | Removed in `darkens-6c-removed` |

No program setting, network setting or output setting was changed. Grand master was left at full, DBO off, playbacks
released, programmer empty. MagicQ was closed at the end of the run.

### What could not be done

- *DBO toggle*: the setting could not be changed; DBO stayed **momentary** and the button was held down for each capture.
- 7 iii inside L cue 1: done on a stack of its own instead.
- 3 f on bar 6: the bar has no level of its own to set to 0.
- *Shown* for 2 c and d, and after the changes of type in try-outs 6 and 7: not captured.
- The period of the effect, and bytes while a lamp was unpatched in 6d.

### Sheet commands: what was wrong, what worked

**Wrong or different:**

- `DBO toggle` (Setup, Playback, *DBO Function*): could not be set.
- `UNDO` did not reach the patch change.
- `@ FULL` or `@ 50` on a lamp without a dimmer is not an intensity: it sets colour to 100 %.
- `5.1 @ level` sets the bar's master dimmer, not cell 1; a cell is set by its colour.
- `REC` opens `REC OPTIONS` with *Rec Remove* highlighted; with it on, the playback button removes instead of recording.
- Loading and closing the program is not neutral for the show that is loaded at launch: it was saved again by itself.

**Worked:**

- Setup, View DMX I/O to read that every universe is Disabled.
- `VIEW CHANS`, `VIEW DMX`, `VIEW VALS` for bytes.
- `MORPH HEAD` (with its question), `SHIFT` + `ADD VDIM`, *Ignore Masters (Int + Size)* under View Options, Advanced.
- `6.1` and `5.1` as cell numbers; `GOTO CUE` for cue 1 straight to cue 3.
- `BLOCK CUE` in the CUE window (Cue Stack, `VIEW CUE`).

## Area 2: after a jump the stage is right

Sheet: `console-comparison-jumps-tryout.md`. Run on 2027-01-02, about 02:55–04:50. Only *seen*; no judgement, no
advice. "Shown" is Outputs `VIEW HEADS`, "bytes" is `VIEW CHANS` + `VIEW DMX`. A reading is `level@seconds` after the
jump, from a clock lamp (head 6, 0–100 in 20 s; head 7, 0–100 in 50 s), about ±0.2 s and 1–2 %. Where a number is
given for an "empty" reading the playback strip in the same capture says the same.

### Setup

- MagicQ PC **1.9.8.3**, Demo Mode, Mac mini, no ChamSys hardware, no lamps.
- **Outputs as found** (Setup, View DMX I/O, before patching): universes 1–64 all **Disabled**, 65 up "None"; universe 1
  out type sACN Unicast, the others Art-Net; visualiser MagicVis. The same after making the new show. **As left:**
  universes 1–64 all **Disabled** (read at 04:48 with `jumps` loaded). No output or network setting was changed. With
  MagicQ running the program held UDP ports 6454 and 6553.
- **MIDI / Timecode, as found and as left:** internal timecode "Normal (100/second)", frame type EBU 25, continue
  frames 050, jump detect frames 010, decode **None**, generation **None**, backward jumps Normal, activate/release
  Normal, offset 0, MIDI in and out None.
- **Shows.** Checksums of the 33 files in the show folder were taken and the files copied to `originals/` before the
  program was started. At launch MagicQ loaded `darkens-7d.sbk` and **wrote it again by itself** (100309 → 98358
  bytes). Nothing was written back; the copy is in `originals/`. After closing, the other changed files are
  `lastshow.shw`, `status.dat` and `laststatus.dat`. New: `jumps.shw`/`.sbk`, `jumps-before.shw`/`.sbk` and
  `SatJan20257122027.sbk` (written by the program). No other file at the top level or in `heads/` changed.
- `jumps-before` was saved at about 04:33, before try-out 7. It was **not** saved before try-out 1 as the sheet asks,
  and the settings were not read back from the saved file.
- **Patch:** 1–4 Generic `Dimmer` 001–004 (A–D), 5 Generic `DimRGB` 005–008 (E), clock heads 6 and 7 and a marker head
  8, dimmers 009–011.
- **New cue stack as found:** Fade 3.00 s, Track `HLF`, Wait Follow, Halt Yes, "Fader controls HTP chans" Yes, LTP No,
  priority Normal, "All chans controlled LTP" No, "Stomp other playbacks" Yes, "Move when dark" No, Release time
  0.00 s, "Release resets to first step" Yes, "Halt at last step" Yes (read on a one-cue stack), External timecode No.
- **Recalculate state on jumps, as found:** **Yes** on the stack of list L (six cues), **No** on the stack of
  timeline T (one empty cue and a TC Track).
- **Cue Only** exists: the cue list column `Cue only`, set to Yes on cue 3. Cue 4 then holds **A 50 and E red only**,
  nothing for C.
- **Ruler check** passed: D 0→100 in a 10 s cue read 50 @5.0 and 100 @10.2; a second run 19 @1.8, 41 @4.0, 73 @7.2,
  93 @9.2.

### 0. Played in order (twice; shown and bytes agree)

| Cue | A | B | C | D | E intensity, colour | bytes 001–008 |
|---|---|---|---|---|---|---|
| 1 | 100 | 0 | 0 | 0 | 100 blue | 255 0 0 0 255 0 0 255 |
| 2 | 100 | 80 | 0 | 0 | 100 blue | 255 205 0 0 255 0 0 255 |
| 3 | 100 | 80 | 60 | 0 | 100 blue | 255 205 154 0 255 0 0 255 |
| 4 | 50 | 80 | 0 | 0 | 100 red | 127 205 0 0 255 255 0 0 |
| 5 | 50 | 80 | 0 | 100 | 100 red | 127 205 0 255 255 255 0 0 |
| 6 | 0 | 0 | 0 | 100 | 100 red | 0 0 0 255 255 255 0 0 |

### 1. From cue 1 straight to cue 5 (macro `G`)

| Recalculate | Run | readings | steady | bytes, steady |
|---|---|---|---|---|
| Yes | 1 | 1.6: A 93 B 12 D 16, E mixing · 4.2: A 79 B 33 D 42 · 5.8: A 71 B 46 D 58 · 8.4: A 58 B 67 D 85 | A 50, B 80, C 0, D 100, E red | 127 205 0 255 255 255 0 0 |
| Yes | 2 | 1.4: A 93 B 11 D 14 · 9.4: A 53 B 75 D 94 | the same | the same |
| No | 1 | only D moves, 0→100 in 10 s | **A 100, B 0**, C 0, D 100, **E blue** | 255 0 0 255 255 0 0 255 |
| No | 2 | the same | the same | the same |

- With Yes, B (stored in cue 2, 20 s), E red (cue 4, 7 s) and D move together and are done at about 10 s.
- The button `GOTO CUE` (Yes, once): 0.4: A 99 B 1 D 2 · 3: A 86 B 22 D 27 · 5.6: A 73 B 43 D 54. The same 10 s as the
  macro.

### 2. From cue 3 straight to cue 5 (play 1, 2, 3; then `G`)

C is 60 before the jump.

| Recalculate | Runs | C | steady | bytes, steady |
|---|---|---|---|---|
| Yes | 2 | 55 @1.0 · 38–39 @3.6 · 24–29 @5.4–6.2 · 7–13 @8–8.8 · 0 | A 50, B 80, C 0, D 100, E red | 127 205 0 255 255 255 0 0 |
| No | 2 | 55, 36, 18, 0 | **the same as with Yes** | not captured |

With No, A still went from 100 to 50 and C to 0 here, while in try-out 1 with No A stayed at 100. The setting was read
back as No in this series. Why the two differ was not examined.

### 3. Back

Back was done with the playback's Pause button. The manual also names a macro (`S<pb>`, "Stop (go back) on playback");
it was not tried.

**a.** Play 1–5, then Back once. A, B and E do not change.

| Recalculate | Run | D | the playback shows | bytes, steady |
|---|---|---|---|---|
| Yes | 1 | 85 @1.2 · 54 @3.4 · 24 @5.6 · 0 | 4.00 | 127 205 0 0 255 255 0 0 |
| Yes | 2 | 79 @1.8 · 47 @4 · 18 @6 · 0 | 4.00 | the same |
| No | 2 | **stays 100** (at least 19 s) | "4.00/5.00" | 127 205 0 255 255 255 0 0 |

With Yes, D takes about 7 s, cue 4's time.

**b.** Play 1–6, then `G` to cue 2.

| Recalculate | Run | readings | steady | bytes, steady |
|---|---|---|---|---|
| Yes | 1 | 0.8: A 4 B 4 D 96 · 6.2: A 31 B 25 D 69 | A 100, B 80, C 0, D 0, E blue (cue 2 of try-out 0) | 255 205 0 0 255 0 0 255 |
| Yes | 2 | as run 1 | the same | the same |
| No | 2 | only B moves: 10 @2.5 · 31 @7.5 → 80 | **A 0**, B 80, **D 100, E red** | 0 205 0 255 255 255 0 0 |

With Yes, everything takes about 20 s, cue 2's time.

### 4. The jump in the middle of a fade (Recalculate Yes)

Cue 1, Go to cue 2, 4 s later `G` to cue 5. B:

| Run | at the jump | readings | end |
|---|---|---|---|
| 1 | 16 | 31 @2.4 · 44 @4.4 · 71 @8.6 | 80 @13.8 |
| 2 | 16 | 29 @2.2 · 49 @5.2 · 76 @9.4 | 80 @15.6 |

No step was read at the jump. D, A and E were done in 10 s.

### 5. Timelines

**T:** a cue stack with one empty cue and a **TC Track**, internal timecode. `RECORD TRACK` recorded two of the four
presses: Go on P1 (12.27) and Go on P2 (21.99). The release of P1 and the Go on P3 were not in the track (in that
recording `REL` + `S` also made a separate key macro). The two steps were inserted by hand and all four times set:
10.00 Go P1 · 20.00 Go P2 · 30.00 Release P1 · 40.00 Go P3. Looks: in 10 s, release 10 s (P4 in 0).

**T-L:** list L, cues 1, 2, 4 and 5 with Halt `Tc` at 5, 15, 40 and 50 s; cues 3 and 6 Follow. Internal timecode.

#### 5.0 Played (two runs)

**T** (Recalculate No):

| | 25 | 27.5 | 30 | 35 | 37.5 | 40 | 45 | 47.5 | 50 and on |
|---|---|---|---|---|---|---|---|---|---|
| run 1 | B 53 | B 75 | — | A 25 @35.5 | — | A 0, E 1 | C 34 @44 | — | A 0 B 100 C 80 E 100 red |
| run 2 | A 60 B 47 @24.5 | B 72 @27 | B 98 @29.5 | A 32 @34.5, E 53 | A 16 | A 1 | C 39 @44.5, E 49 | C 59, E 74 | C 80 @49.5, E 99 |

Run 1 also read A 60, B 33 @23, A 51, B 100, E 85 @31.5, A 38 @33.5 and C 17 @42.

**T-L** (Recalculate Yes), two runs: ~9: A 100, B 0, D 0, E blue · ~19: A 100, B 18 · ~42: A 82–84, B 80, D 0, E
mixing · 45: A 64, B 80 · 47: A 50, B 80, E red · ~50: D 1 · ~54: D 40–44 · ~56.5: D 65–69 · ~59: D 91–94 · ~70: A 50,
B 80, C 0, D 100, E red.

#### 5.1 The jumps

A jump was made by typing the time and pressing soft button X (`Int TC Start/Stop/Set`), while the timecode ran,
unless said otherwise.

**On T.** a–d were run at least twice with Recalculate No and at least twice with Yes, with the same result; e, f, k
with No only, twice; l once.

| Jump | readings after | word |
|---|---|---|
| a. 5 → 60 | nothing starts, all lamps stay dark, no playback goes active | *nothing* |
| b. 5 → 25 | the Go on P1 and on P2 both fire at the jump, each fading from 0 in its 10 s: A 1 @0.5, 11 @2, 24 @4; B 2, 18, 40, 91 @~9, 100; E blue rising. P1 is released 5 s after the jump (timecode 30) | *right looks, fades from the start* |
| c. 5 → 35 | A stays 0 (never seen above 0); B fades in 2, 18, 40, 91 in 10 s; C and E red start 5 s later, at timecode 40 | *other*: P2 from the start, P1 not at all |
| d. 60 → 5 | nothing changes (B 100, C 80, D 0, E red) until timecode 10; then P1's Go runs again (A 0→60 in 10 s) and at 30 it is released | *nothing* |
| e. 60 → 25 | nothing changes for more than 40 s | *nothing* |
| f. as b, paused | P1 and P2 fire and fade in their own times while the timecode stands at 25.00 (A 1, 11, 24, 55; B 2, 18, 40, 92), steady A 60, B 100, E blue; the release at 30 waits until the timecode runs again | *right looks, fades from the start* |
| k. 60 → 25, paused | nothing | *nothing* |
| l. stopped, 25 typed + X, then Go | the status line says "Changed timecode" but the timecode stays 00/00/00.00 ("PB Inactive"); on Go it starts at 0 | the position was not kept |

The track's events between the old and the new position were fired in b, c and f whether Recalculate was Yes or No.

**On T-L, Recalculate Yes** (each twice). From about timecode 9–10 for g and h (stage: A 100, E blue).

| Jump | readings after | word |
|---|---|---|
| g. 10 → 55 | all of cue 5's state fades in from where the stage stood, in cue 5's 10 s: run 1 ~2: A 93 B 12 D 15 · 4: A 82 B 29 D 37 · 9: A 56 B 70 D 88 · steady A 50, B 80, D 100, E red. Run 2 A 91 B 15 D 18, later A 80 B 32 D 40 | *other*: right looks, in the target cue's 10 s |
| h. 10 → 45 | cue 4's state in 7 s: A 89 B 18 @2 · A 74 B 41 @4 · A 50 B 80 @9. D stays 0 until timecode 50, then fades (41 @~9, 100) | *right looks*, in cue 4's 7 s |
| i. 55 → 10, from the state after a jump (A 50, B 80, D 100, E red) | to cue 1's state in 3 s: A 75 @1.5 → 100; D 49 → 0; E red → blue; **B 80 → 0 at once** (0 in the first reading). At timecode 15 cue 2 runs again | *other* |
| i. from a **played** stage (timecode about 60), once | A 76, D 49 @1.5, **B 0 at once** | *other* |
| j. 55 → 2 | nothing changes until timecode 5; then cue 1 (A 100, B 0, D 0, E blue). Bytes then 255 0 0 0 255 0 0 255 | *nothing* |

**On T-L, Recalculate No** on list L (each twice).

| Jump | readings after | word |
|---|---|---|
| g. 10 → 55 | only D moves (15 @1.5, 35 @3.5, 88 @9); A stays 100, B 0, E blue | *other*: only cue 5's own values |
| h. 10 → 45 | A 89 @1.5, 74, 50 @9 and E red (cue 4, 7 s); B stays 0; D 0 until timecode 50 | *other*: only cue 4's own values |
| i. 55 → 10, from the state after a jump | D 100 → 51 → 0 in 3 s; A stays 100; B rises at timecode 15 | *other* |
| i. from a **played** stage (A 50, B 80, D 100), three times | A 76, **B 39–40**, D 49 @1.5, then A 100, B 0, D 0: **B fades out in the 3 s** | *other* |
| j. 55 → 2 | nothing until timecode 5, then cue 1 | *nothing* |

After a jump with No, playing on reached A 50, B 80, D 100.

**Other ways to jump.**

- Macro `I55` in cue 1 of list L (it runs at timecode 5), Yes, twice: the timecode goes to 55 and cue 5's state fades
  in from dark in about 10 s. A typed jump from the same dark stage was not run beside it. The macro was removed after.
- `C1I55` in a cue on **another** playback did not move the timecode of list L.
- Encoder X in the Timeline editor: **cannot**. The encoder wheels did not respond in this PC version; scrolling on the
  `PB TC` label moves one hundredth of a second per step, so no large jump could be made. A click on that label stops or
  starts the timecode.

### 6. Who started a look (T, Recalculate No)

| | seen (each twice) |
|---|---|
| a. P4 and P2 on by hand, then play T from 0 | at 20 s the event on P2 changes nothing on B (stays 100); D stays 40; A rises to 60 from P1 |
| b. as a, at 15 s back to 5; then to 60 and back to 5 | P4 (D 40) and P2 (B 100) stay on both times; P1, P2 and P4 all still active, A 60, B 100, D 40. Nothing is released |
| c. from 0, release P2 by hand at 25, on to 45, jump to 47 | P2 was released while its event fade was running (B 46 → 32 @3 → 0); B stays out up to 45; after the jump P2 does **not** come on again; P3 goes on |
| d. P4 by hand, play to 60 (A 0, B 100, C 80, D 40, E red), stop the timecode, then release T | stopping changes nothing; releasing T's playback releases only T: **nothing goes out**. P3, P4 and P2 stay active with their levels |

### 7. Our own hard case (FIX-316)

N = A 100, normal priority, in 0. H1 = A 0, "All chans controlled LTP" Yes, priority High, in 0. H2 the same with fade
10 s, release 5 s.

**Before it:** N and H1 on: A 0. H1 released alone: A comes back to 100 over 5 s (51 @2.5), N still active.

How each case was made (every case twice for each release time):

- **a.** One cue with macro `R<H1>A<H2>` and the clock: release and start in one macro.
- **b.** H2 started by a timeline: the script releases H1 and starts timeline Y, whose cue at 0 starts H2.
- **c.** Timeline X (its cue at 0 starts H1) is released by the script and timeline Y is started, H2 at 0 s. **Releasing
  X's playback does not release H1**: H1 stayed active, so H1 was never let go in this case.
- **d.** One timeline: at 0 s it starts H1, at 5 s its cue releases H1 and starts H2 (one macro).

| | highest A, H1 release 5 s | highest A, H1 release 0 |
|---|---|---|
| a. both in one macro | 0 | 0 |
| b. one macro releases H1 and starts the timeline that starts H2 | **6**, about 0.5–2 s after; 4 at ~3.5, 1 at ~9.5 | **100** at once, then 99 → 88 (~1.5 s) → 67 (~3.5 s) → 0 (~12 s) |
| c. timeline Y relieves timeline X | 0 (H1 stays on) | 0 (H1 stays on) |
| d. both on one timeline | 0 | 0 |

The readings are back-to-back screen crops, roughly 0.1–0.3 s apart near the moment, not every frame; a shorter rise
than that would not have been seen.

### Also noticed

- The Timeline window's sheet view of list L shows C 60 at cues 4–6, although cue 3 is Cue only and the output showed
  C 0 at cue 4.
- `REC` opens `REC OPTIONS` with options that can stay highlighted; some of the earlier recordings may have been made
  with one on. The levels of list L were checked by playing it (try-out 0).

### Settings changed

| What | Where | Put back? |
|---|---|---|
| Cue only = Yes on cue 3 | list L | no, part of the rig |
| Halt `Tc` with times on cues 1, 2, 4, 5 | list L | no, part of T-L |
| Recalculate state on jumps Yes → No | list L | yes, Yes |
| Recalculate state on jumps No → Yes | T | yes, No |
| A macro `I55` in cue 1 | list L | removed |
| "All chans controlled LTP" Yes, priority High, fade and release times | H1, H2 (own stacks) | no |
| H1 release time 5 s → 0 | H1 | no, `jumps` is saved with 0 |

No program, network, output or timecode setting was changed. MagicQ was closed at the end.

### Captures

`tryout-captures/magicq/jumps/` on the owner's Mac mini (not in git): `originals/`,
`checksums-jumps-after.txt` and `screens/<try-out>/`. The files are named by the time the capture was taken, not by
step; `tools/` is the copy of the earlier scripts and was not used.

### What could not be done

- A jump with encoder X in the Timeline editor (above).
- "Every frame" in try-out 7, and exact times under about 0.3 s: readings are screen crops.
- Bytes for the No series of try-outs 2 and for most timeline jumps.
- The Back macro and a typed jump beside the `I55` macro from the same state.
- Reading the settings back from the saved `jumps-before`.

### Where the sheet was wrong or different

- *Recalculate state on jumps* was not the same on every new stack: Yes on list L, No on the stack for T.
- `RECORD TRACK` recorded only the two Go presses of the four actions.
- Releasing a timeline's playback does not release what its track or macros started (6d and 7c), so "switching
  timeline X off" does not let H1 go.
- A jump on T does not depend on *Recalculate state on jumps*; the sheet expects the setting to matter there.
- The sheet's `A<pb>`, `R<pb>`, `G<pb>/<cue>` and `I<time>` worked. Several macros in one string (`R7A9A4`) ran at
  once.

## Area 3: effects

Sheet: `console-comparison-effects-tryout.md`. Run on 2027-01-02. Only *seen*: every value is from a DMX log or a
capture. All values are **bytes** (0–255) unless "shown" is written. No judgement and no advice.

### Setup

- MagicQ PC **1.9.8.3**, Demo Mode, macOS, Mac mini. Only MagicQ was operated. No ChamSys hardware, no lighting rig.
  The CMDMX app was not opened. No licence, download or sign-in was asked for. macOS asked once about the local network;
  the run went on after that window was gone.
- **New show** `effects`; `effects-before` saved before try-out 1. Program mode Live (Cue Stack), Track `HLF`.
- **Rig, universe 1:** lamps A–D are Generic Dimmers 1–4 (1-001…004), E is head 5. Head 6 (1-006) is a **marker** dimmer
  for the command times, head 7 is unused. M is **head 8** (not head 6 as in the sheet), Martin Mac Aura Standard (14) at
  1-008: dimmer on 009, Pan on 011 (coarse) and 012 (fine).
- **Output measured:** Art-Net, unicast to `127.0.0.1`, universe 1, logged with a copy of `shared-effects/rx.py` (bound to
  `127.0.0.1`). The type as found, sACN, did not reach the logger. A frame is about 30 ms.
- **Shown against bytes:** a level keyed as 50 % arrived as 127; 20 % as 50.
- **Commands:** a cue stack on PB10 per page ("script"), each cue with a Wait, a marker level on head 6 (10, 20, 30, 40,
  0 % = bytes 25, 50, 76, 101, 0) and macros `T<pb>` (on), `U<pb>` (release), `A<pb>/<level>` (on at a fader level),
  `R0`. "Fader controls HTP chans" No on those stacks. In the logs a wave starts or stops in the same frame as its
  marker.
- **Playbacks.** Page 1: W60, W30, W30H (priority High), L20, L80, L50, R30, R10. Page 2: lists S, V, V0, T, G; the two
  half waves of try-out 8. Page 3: P0, M1, M2, M2F, P1. Cue fade 0 s for the looks; the lists as in the sheet.
- **The waves.** ADD FX, dimmer, sine. **FX Speed is a quarter of the cycle:** 2.00 s gave 8 s, 1.00 s gave 4 s, 0.75 s
  gave 3 s. W looks: level 0 with add mode **Plus** (W60 size 60, W30 size 30). R looks: add mode **Normal**, no level
  (R30 size 60, R10 size 20). ADD FX by itself gives **Normal**; Plus was chosen by hand, as section 8 of the sheet says.
- **What the cues of the lists held,** read back (`screens/cue-readback-*`): S c1 A–D level 0→80 % + FX Plus size 80,
  speed 2.00; c2 the FX only (size 40); c3 head 5 at 50 % only. V c1 30→70 % (level + FX size 40); c2 A–D 50 %, no FX.
  V0 c1 0→80 %; c2 0 %, no FX. T c1 0→80 % speed 2.00; c2 FX only, speed 1.00, size 80. G c1 30 %; c2 level 0 + FX 0→80 %;
  c3 30 %, no FX. The cues of page 3 were not read back; their DMX is below.

### Settings as read

| Where | Setting | As found |
|---|---|---|
| Setup, Playback | Intensity (HTP) FX can add,subtract | Yes |
| | Stomp playbacks | No |
| | Go reasserts channels / Fader off zero reasserts | All inc tracked / No |
| Setup, Prog | Programmer overrides FX | No |
| | Programmer overrides HTP / Programmer tracking | All Playbacks / Yes |
| | Programmer Speed Master | Ignore |
| Cue stack | Zero old FX | No |
| | Block FX from other playbacks | No |
| | Fader controls FX size / FX speed | No / No |
| | Fader controls HTP chans / LTP chans | Yes / No |
| | Priority | Normal |
| | Stomp other playbacks | Yes |
| | Sync next playback to this one | No |
| Playbacks, ID masters | SP1 (Default) | status empty, 0.0 BPM |

A "Speed master" choice per stack, which the manual names under Advanced, was not seen in the Advanced tab of this
version. The settings were read in the running show; `effects-before` was not loaded again to read them.

### Results

Every timed step was run twice; the two runs agree within 3 bytes, so run 1 is given. **low, top** are the lowest and
highest byte of A–D in a stretch. **shift** is in cycles of the wave: `v = centre + half × sin(2π(t/period + shift))`, t
from the first command of the run. A steady shift is a kept beat.

#### 0. The ruler

| Step | Log | Seen |
|---|---|---|
| a W60 alone | `0ac-w60-offon` | low 0, top 152 (centre 76.3); 8.00 s; clean sine (largest rest 0.8); A first, B, C, D each 2 s later; starts in the frame of the command; A starts in the middle, rising |
| a R30 over L50 | `0b-l50-r30` | 51 to 203, centre 127 |
| b L50 alone | `0b-l50-r30` | 127 |
| c W60 off, 3 s, on | `0ac-w60-offon` | starts again at its beginning (shift 0.135; a new start gives 0.131, a clock that ran on 0.00) |

#### 1. Two waves

| | first, then | while both are on | second released | Log |
|---|---|---|---|---|
| a | W60, W30 8 s later | 0–76, shift 0.01 (W30 alone, from its own start) | 0–152 at once, shift 0.00 (old beat) | `1a-w60-w30-8s` |
| b | W60, W30 12 s later | 0–76, shift 0.50 (W30 alone, opposite) | 0–152 at once, shift 0.00 | `1b-w60-w30-12s` |
| c | W30, W60 8 s later | 0–152, shift 0.01 (W60 alone) | 0–76 at once, shift 0.00 | `1c-w30-w60` |
| d | W60, W30H 8 s later | 0–76 (W30H) | 0–152, shift 0.00 | `1d-w60-w30h` |
| d, other order | W30H, W60 8 s later | **stays 0–76**, shift 0.00: W30H holds | 0–76 unchanged | `1d2-w30h-w60` |
| e | R30 over L50, R10 8 s later | 101–153, centre 127 (R10 alone) | 51–203, old beat | `1e-r30-r10` |
| f | R30 over L50, W30 8 s later | 127–203 (W30 on top of the 127) | 51–203, old beat | `1f-r30-w30` |

In no case was a bend, a sum of the two or a highest of the two seen. The covered playback was not switched off by the
program.

#### 2. A wave and a level

| | then | while both are on | level released | Log |
|---|---|---|---|---|
| a | W60, then L20 | 50–202: the wave on top of the level | 0–152, old beat | `2a-w60-l20` |
| b | W60, then L80 | 206–255, cut off at 255 | 0–152, old beat | `2b-w60-l80` |
| c | L20, then W60 | 50–202 (A–D 50 before) | 50 | `2c-l20-w60` |
| d | R30 over L50, then L20 | 51–203, unchanged | 51–203 | `2d-r30-l50-l20` |
| d, extra | R30 over L50, then L80 | 129–255, cut off | 51–203 | `2d2-r30-l50-l80` |
| e | a with **Block FX from other playbacks** Yes on L20's stack | A–D stand still at **50** | 0–152, old beat | `2e-a-blockfx` |
| e | b with Block FX Yes on L80's stack | A–D stand still at **205** | 0–152, old beat | `2e-b-blockfx` |

#### 3. The same effect, half the size (list S)

**a.** Go to cue 1 from an empty stage, fade 10 s (`3b-list-s`). The wave comes in over the 10 s, its bottom at 0:

| t (s) | A | B | C | D | centre | low | top |
|---|---|---|---|---|---|---|---|
| 0.3 | 3 | 0 | 2 | 5 | 2.5 | 0 | 5 |
| 2 | 40 | 20 | 0 | 20 | 20 | 0 | 40 |
| 5 | 14 | 86 | 86 | 15 | 50 | 0 | 101 |
| 8 | 82 | 0 | 80 | 161 | 81 | 0 | 161 |
| 10 | 201 | 100 | 0 | 102 | 101 | 0 | 201 |

**b, c.** Go to cue 2, fade 10 s. **At once:** in one frame the size halves. b: Go 2 s after A was at its lowest
(`3b-list-s`); c: half a wave later (`3c-list-s-half`). Cue 2 goes between **0 and 102** (0–40 %).

| t after Go (s) | b: A B C D | b: centre, low, top, shift | c: A B C D | c: centre, low, top, shift |
|---|---|---|---|---|
| −0.1 | 94 1 110 203 | 102, 1, 203, 0.00 | 113 202 91 1 | 102, 1, 203, 0.00 |
| 0.1 | 53 0 49 102 | 51, 0, 102, 0.00 | 51 102 51 0 | 51, 0, 102, 0.00 |
| 0.3 | 62 1 39 100 | 51, 0, 101, 0.00 | 41 101 61 1 | 51, 0, 102, 0.00 |
| 2 | 102 51 0 51 | 51, 0, 102, 0.00 | 0 53 102 49 | 51, 0, 102, 0.00 |
| 4 | 52 102 50 0 | 51, 0, 102, 0.00 | 49 0 53 102 | 51, 0, 102, 0.00 |
| 5 | 15 87 87 15 | 51, 0, 102, 0.00 | 86 14 16 88 | 51, 0, 102, 0.00 |
| 6 | 0 51 102 51 | 51, 0, 102, 0.00 | 102 49 0 53 | 51, 0, 102, 0.00 |
| 8 | 51 0 51 102 | 51, 0, 102, 0.00 | 53 102 49 0 | 51, 0, 102, 0.00 |
| 10 | 102 50 0 52 | 51, 0, 102, 0.00 | 0 53 102 49 | 51, 0, 102, 0.00 |
| 14 | 0 51 102 51 | 51, 0, 102, 0.00 | 102 49 0 53 | 51, 0, 102, 0.00 |

The beat is the same before and after.

**d.** Go to cue 3 (only E). A–D go on with the same size and beat (centre 51, 0–102, shift 0.00, read to 16 s); E rose
from 0 to 127 over the 5 s.

#### 4. From an effect to a level

**a. List V** (`4a-list-v`), Go to cue 2 (plain 50 %), fade 10 s. **The wave does not end:** its size stays, and its
centre rises evenly from 127 (50 %) to 178 (70 %), where it stays.

| t after Go (s) | A | B | C | D | centre | low | top | shift |
|---|---|---|---|---|---|---|---|---|
| 0.3 | 140 | 79 | 118 | 178 | 129 | 78 | 180 | 0.00 |
| 2 | 188 | 137 | 87 | 138 | 138 | 87 | 188 | 0.00 |
| 4 | 149 | 198 | 147 | 97 | 148 | 97 | 198 | 0.00 |
| 5 | 117 | 189 | 189 | 117 | 153 | 102 | 204 | 0.00 |
| 6 | 107 | 159 | 209 | 157 | 158 | 107 | 209 | 0.00 |
| 8 | 168 | 117 | 169 | 219 | 168 | 117 | 219 | 0.00 |
| 10 | 229 | 177 | 127 | 180 | 178 | 127 | 229 | 0.00 |
| 16 | 177 | 127 | 180 | 229 | 178 | 127 | 229 | 0.00 |

**b. List V0** (`4b-list-v0`), Go to a plain 0. **Not dark at 10 s:** the wave goes on unchanged, 0–203, shift 0.00, read
to 16 s.

**c. Ended the program's way:** the F out of cue 2's Track (`HLF` → `HL`), then a and b again.

| t after Go (s) | V: A B C D | V: centre, low, top | V0: A B C D | V0: centre, low, top |
|---|---|---|---|---|
| 0.3 | 138 79 117 176 | 128, 78, 177 | 118 2 80 195 | 99, 0, 197 |
| 2 | 168 127 86 128 | 127, 86, 168 | 162 79 0 84 | 81, 0, 162 |
| 4 | 128 158 127 97 | 128, 97, 158 | 64 122 58 0 | 61, 0, 122 |
| 5 | 109 145 145 109 | 127, 102, 153 | 16 87 85 14 | 51, 0, 101 |
| 6 | 107 128 148 127 | 128, 107, 148 | 0 42 81 39 | 41, 0, 81 |
| 8 | 127 117 127 137 | 127, 117, 137 | 19 0 20 40 | 20, 0, 40 |
| 10, 16 | 127 127 127 127 | 127, 127, 127 | 0 0 0 0 | 0, 0, 0 |

The wave goes on while it shrinks, in its old beat. In V the average stays at 127 the whole way: no dip, no rise.
Logs `4c-list-v-fxout`, `4c-list-v0-fxout`.

#### 5. From an effect to another effect (list T)

Go from 8 s to 4 s per cycle, fade 10 s (`5-list-t`; `5-list-t-go9` with the Go one second later).

| t after Go (s) | A | B | C | D | low–top | shift (against 8 s) |
|---|---|---|---|---|---|---|
| −0.1 | 91 | 1 | 113 | 202 | 1–203 | 0.00 |
| 0.1 | 115 | 1 | 89 | 202 | 0–203 | 0.01 |
| 0.5 | 173 | 30 | 30 | 173 | 0–203 | 0.06 |
| 1 | 203 | 99 | 0 | 105 | 0–203 | 0.12 |
| 2 | 103 | 203 | 101 | 0 | 0–203 | 0.25 |
| 4 | 99 | 0 | 105 | 203 | 0–203 | 0.50 |
| 8 | 101 | 0 | 103 | 203 | 0–203 | 0.00 |

The speed changes **at once** at the Go: the cycle read over the first 0.6 s after it is 3.9 s (4.2 and 4.0 in
`5-list-t-go9`). The fade time does not act on it. No step in any lamp (largest change in one frame 5, as on the running
wave); the wave goes on from where it was; size unchanged.

#### 6. The Go comes while the effect is still coming in (list G)

Cue 1 A–D 30 %, Go to cue 2 (wave 0–80 %, fade 10 s), **2.97 s later** Go to cue 3 (plain 30 %, fade 10 s)
(`6-list-g`). **half** is reckoned from A–C and B–D; once the tops are cut off at 255 it reads low.

| t after Go to cue 2 (s) | A | B | C | D | half | low–top (reckoned) |
|---|---|---|---|---|---|---|
| 1 | 85 | 71 | 71 | 85 | 10 | 68–88 |
| 2 | 101 | 81 | 61 | 80 | 20 | 61–101 |
| 2.9 (the Go) | 105 | 102 | 61 | 64 | 29 | 54–112 |
| 4 | 96 | 136 | 96 | 56 | 40 | 56–136 |
| 6 | 60 | 121 | 181 | 121 | 61 | 60–181 |
| 8 | 147 | 65 | 145 | 226 | 81 | 65–226 |
| 10 | 255 | 170 | 70 | 172 | 93 | 74–259 |
| 13 | 107 | 250 | 249 | 106 | 101 | 77–279 |
| 20 | 178 | 255 | 179 | 77 | 89 | 83–261 |

Half swing at the second Go: about 30. **The wave goes on growing** on its own 10 s after it, to its full size, and does
not go away (read to 20 s): from then on 77 (30 %) up to 255, cut off. Cue 3 holds no FX and the FX tracks into it.
Cue 3 was not run with the F out of its Track.

#### 7. The playback's fader at 50 %

The fader was set by macro (`A<pb>/50`, then `A<pb>/0`).

| | fader full | at 50 % | at 0 | Log |
|---|---|---|---|---|
| W60, Fader controls FX size **No** | 0–152 | 0–76 | all 0, still | `7a-w60-fader` |
| R30 over L50, No | 51–203 | 88–165 (centre stays 127) | 127, still | `7b-r30-fader` |
| W60, Fader controls FX size **Yes** | 0–153 | 0–34 | all 0, still | `7c-w60-fader-fxsize` |
| R30 over L50, Yes | 50–203 | 110–144 (centre stays 127) | 127, still | `7d-r30-fader-fxsize` |

#### 8. Do two playbacks keep time?

A and C on one playback, B and D on another, each a wave 0–60 % spread over its two lamps, started 3 s apart
(`8-two-waves`). **Each starts at its own beginning:** shift A 0.00, C 0.50, B 0.63, D 0.13 (one clock would give
B 0.75, D 0.25). They stay so for the 18 s both were on. No switch for one effect clock was found. "Sync next playback
to this one" was No; its help text speaks of stepping to the same cue ids, and it was not tried. An earlier log,
`8-two-waves-with-stray-go`, had a leftover command in its script and is not used.

#### 9. Movement: two effects on Pan

Pan as coarse + fine/256. Shown in the programmer: P0 `0`, P1 `133` (135 keyed). M1: Pan sine, Speed 2.00, size 15.
M2: Speed 0.75, size 5. M2F: M2 in a cue with fade 10 s. Both Normal.

| | low–top | cycle |
|---|---|---|
| P0 alone | 128 | – |
| M1 | 108.7–147.2 | 8.0 s |
| M2 | 121.6–134.4 | 3.0 s |

- **a.** M2 on over M1: **only M2's**, from the first frame, with a step of up to 25.6 at that moment (`9ab-move`). M2
  released: M1 again in its old beat.
- **b.** M2F on: **M1 gives way over the 10 s.** The log matches M1's swing shrinking evenly to nothing while M2's grows
  evenly from nothing (largest difference 0.1). No step. Pan low–high per second after the Go: 109–115, 115–127,
  127–135, 135–141, 137–141, 125–137, 124–126, 127–129, 121–127, 121–131, then M2 alone.
- **c.** M2F on with its fader at 50 % (`9cd-move`, "Fader controls FX size" No): the same as at full. M1 gives way
  fully over the 10 s and M2's swing is its full 121.6–134.4. Not run with "Fader controls FX size" Yes.
- **d.** M1 alone, then P1: **the movement goes on around the new place**, 171.7–210.2 (centre 191.0), same size and
  beat; the place changes in one frame.

### Also noticed

- On one channel only one FX was seen to act, for intensity as for Pan: the one switched on last, except that W30H
  (priority High) kept its place against a W60 switched on later.
- A plain level and an FX add up (2 a, b), where the level comes from another playback.
- An FX tracks into later cues of its stack, also into a cue that gives the same lamps a plain level (4 a, 4 b, 6).

### Settings changed, and put back

| Setting | Found | During | Left |
|---|---|---|---|
| Universe 1 status | Disabled | Enabled | Disabled |
| Universe 1 out type | sACN Unicast | Art-Net, unicast `127.0.0.1` | sACN Unicast |
| MagicQ IP address / mask (Setup, Network) | 2.9.200.139 / 255.0.0.0 | an address of this Mac on its network / 255.255.255.0 | **not put back**: the list offers only the Mac's own network addresses |
| Block FX from other playbacks, L20 and L80 (own show) | No | Yes | No |
| Fader controls FX size, W60 and R30 (own show) | No | Yes | No |
| Track of cue 2 in V and V0 (own show) | HLF | HL | HL |

**Show files** (checksums and copies taken before the start). Changed: `jumps.sbk`, `lastshow.shw`, `laststatus.dat`,
`status.dat`, all written by the program by itself. New: `effects.shw` (saved once more at the end), `effects-before.shw`,
`effects.sbk`, `SatJan21202332027.sbk`. Every other file in the list, the head files included, is unchanged. MagicQ was
closed with QUIT.

### Captures

`tryout-captures/magicq/effects/` in the main checkout (not in git): `logs/` (csv per try-out), `screens/`, `originals/`,
`checksums-before.txt`, `checksums-heads-before.txt`, `tools/` (`rx.py`; `fit.py`, `read.py`, `model.py` and `pan.py`
read the numbers above from the logs).

### What could not be done

- The MagicQ IP address as found could not be chosen again.
- Try-out 4 a was not done with the other kind (Normal), and the add mode **Abs** was not run at all. The other kind was
  used in 1 e, 1 f and 2 d.
- Not run: 6 with the F out of cue 3's Track; 9 c with "Fader controls FX size" Yes; 8 with "Sync next playback" Yes.

### Where the sheet was wrong

- Section 2 says the main kind is the one the program makes in its ordinary way; in MagicQ that is Normal. Section 8
  says W60 is level 0 with Plus 60. Section 8 was followed.
- M could not be head 6 here, as head 6 was the marker lamp.
- The FX Speed number is a quarter of the cycle, not the cycle.
- "Sine" for Pan is `pansine` under ADD FX, Position.
