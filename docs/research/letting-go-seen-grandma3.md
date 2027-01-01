# Letting go: what was seen in grandMA3 (LGT-02)

Only *seen*: every value below comes from a timed capture. Sheet: `letting-go-tryout.md`. Run on 2026-12-31.

## Setup

- grandMA3 onPC **2.5.1.1** (menu "Software Version"), macOS, Mac mini M2 Pro. **No MA hardware**: one station, standalone IdleMaster.
- **Output to the network:** Art-Net and sACN both "Enable Output" off, "Enable Input" off, interface none, data line not enabled.
  "Send … If IdleMaster" and the Invite and Web Remote buttons were highlighted as found. Nothing was enabled or changed.
- **Without hardware:** `Fixture 1 At 100` shows 100 in Fixture Sheet layer Output, and a 10 s cue fade moves the numbers.
- **Commands:** `Cmd()` from a Lua script started on the command line, at scripted times, logged to CSV; the script clock (`t`) is
  shown on screen. **Levels:** computer-use screen crops of the Output layer, clock included in each crop. `GetDMXValue` returns nil
  here and shell `screencapture` is not permitted. The grandMA3 Terminal app was not used.
- **Rig:** 4 Generic Dimmers (1–4 at 1.001–1.004). Bar: Ayrton Alienpix-RS "Ex 16 Bit (52 ch)" from the installed library, fixture 10.
- Show saved as `letting-go`.

## Captures

Scripts, command times and logs: `docs/research/tryout-captures/grandma3/` (see the `README.md` there: the paths inside the scripts
still name the folder they ran in). The screen frames (`.jpg`) are not in git: `/Users/aernout/dev/CMDMX/tryout-captures/grandma3/` on
the owner's Mac mini, same folders. Until 2027-01-01 all of it lay in the worktree `letting-go-seen-grandma3-963cf5`.
Per run `<try-out>/<run>/raw/` holds **every frame** as captured (the evidence; the clock is in the picture) and
`<try-out>/<run>-commands.csv` the command times. Where made, `<try-out>/<run>/t<clock>.jpg` and `<run>-levels.csv` are an OCR
reading of part of the frames (`?` = not read). Third run of 5c: `5c/5c/raw/`. `invalid/` holds runs spoiled by my own script
errors and one cut short; not used.

## Sequence settings (read back from the show)

| Seq (executor 201–208) | Priority | In | OffCue | Auto Stop | Soft LTP | Off when Overridden | Auto Start |
|---|---|---|---|---|---|---|---|
| 1 Basis | LTP | 0 | 2 s | Yes | Yes | Yes | Yes |
| 2 Vol | LTP | 0 | 10 s | Yes | Yes | Yes | Yes |
| 3 Fel | LTP | 4 s | 10 s | Yes | Yes | Yes | Yes |
| 4 Zacht | **High** (set) | 2 s | 10 s | Yes | Yes | Yes | Yes |
| 5 Donker | **High** (set) | 0 | 10 s | Yes | Yes | Yes | Yes |
| 6 Golf, 7 Vol+Golf, 8 Bar | LTP | 0 | 10 s | Yes | Yes | Yes | Yes |

Golf: step 1 `At 0`, step 2 `At 100` on lamps 3–4. Vol+Golf: step 1 `At 100` + `At Relative 0`, step 2 `At 100` +
`At Relative -100` (not "the same with 100 in step 1": the level is in both steps and the wave is relative).

## Results

Levels in percent as `value@t` (seconds, script clock). "Release" is `Off Sequence n` unless said otherwise.

**1a** (`1a/`), Basis + Vol, Vol released at 14.0. Lamps 1–2: 98@14.23, 88@16.02, 70@18.93, 56@21.25, 40@24.21, then 40.
Lamps 3–4 stay 40. No jump.
- Variant, both sequences priority HTP: 99@14.10, 78@16.18, 58@18.28, 47@19.30, 40@20.29, then 40. No jump.

**1b** (`1b/`), Basis + Zacht (lamps 1–2 show 20), Zacht released at 14.0: 21@14.22, 25@16.53, 30@18.89, 34@21.18, 38@22.89,
40@24.03. A glide from 20 to 40 over 10 s; no jump, no waiting.

**1c** (`1c/`), `FaderMaster Sequence 4 At 0 Fade 5` at 14.0:
- Soft LTP **off**: 19@14.18, 14@15.39, 10@16.57, 5@17.72, 1@18.93, then **jumps to 40** (40@19.54).
- Soft LTP **on** (default): 22@14.50, 26@15.47, 30@16.41, 35@17.85, 39@18.84, 40@19.35. No jump.

**2a** (`2a/`, two runs), Vol released at 14.0, Basis released at 19.0. Lamp 1 (run 1; run 2 within 1):
92@15.40, 81@17.18, 70@18.93 (5 s), 58@20.07, 40@20.68, 27@21.26 (7 s), 15@22.43, 4@23.63, 0@24.22 (10 s).
Lamps 3–4: 40 until 19.0, 19@20.07, 0 at 21.26.

**2b** (`2b/`, two runs), Zacht released at 14.0, Basis at 19.0. Lamp 1: 20@13.70, 23@15.58, 27@17.49, 30@18.75 (5 s),
**31@19.40** (highest), 27@20.06, 13@20.64, 5@21.28 (7 s), 3@22.54, 1@23.83, 0@24.47. Run 2 the same within 1.

**3** (`3a/`, `3b/`, `3c/`, two runs each), only Vol on, released at 14.0, the other look started at 17.0:
- **3a Fel** (4 s in). `Go+ Sequence 3` sent at 17.04 (run 2: 17.05). Run 1: 70@16.98, 78@17.55, 87@18.13, 95@18.70, 100@19.30.
  Run 2: 71@16.89, 74@17.33, 81@17.75, 87@18.20, 94@18.62, 100@19.02. No jump down.
  **100 is reached about 2.3 s (run 2: 2.0 s) after the command, while Fel's In is 4 s.** The cue's `CueInFade` and `CueFade`
  both read back as 4.00 from the running show (`tools/settings.log`).
- **3b Zacht** (2 s in). `Go+ Sequence 4` sent at 17.0. Run 1: 70@17.16, 70@17.71, 49@18.23, 27@18.78, **20@19.31**, stays 20.
  Run 2: 70@16.90, 70@17.36, 67@17.82, 51@18.24, 33@18.66, **20@19.11**, stays 20. So the lamp stays near 70 for about 0.8 s
  after the command before it falls.
- **3c Donker** (0 s): 0 in the first frame after the command (17.36; run 2 17.29). Run 1 and 2 the same.

**4** (`4/`), only Vol, released at 14.0, `Fixture 1 At 10` at 17.0, `ClearAll` at 21.0:
- Lamp 1 shows **10 at once** (17.39) and stays 10; lamp 2 goes on falling (66@17.39, 52@18.85, 32@20.78).
- After ClearAll lamp 1 shows the **rest of the fade**, equal to lamp 2: 27@21.24, 23@21.72, 18@22.22. The end was not captured.

**5a** (`5a/`), Basis; `Fixture 1 At 100`, `Fixture 2 At 0` by hand: lamp 2 shows **0** (not 40). Program Time 10 s, clear at 18.0.
Lamps 1 / 2:
- `ClearAll`: 99/1@18.15, 90/7@19.65, 72/18@22.62, 68/21@23.35 (5 s), 55/30@25.57, 41/39@27.81, 40/40@28.49 (10 s).
- `Off Fixture 1 Thru 2`: 99/1@18.21, 90/7@19.66, 73/18@22.53, 64/24@24.01, 47/35@26.87, 40/40@30.42. Same course.

**5b** (`5b/`), Basis, `Blind On`, lamp 1 by hand 100, `ClearAll` with 10 s, `Blind Off`: all four lamps **40 in every frame**.

**5c** (`5c-run1/`, `5c-run2/`, `5c/`), hand 100, `ClearAll` with 10 s at 18.0, `Blind On` at 21.0: lamp 1 89@19.83,
82@20.96, **40@21.09** (a jump, at the moment Blind comes on), stays 40, also after `Blind Off` at 30.

**6a** (`6a-before-release/`, `6a/`), Basis + Golf. Lamp 3 swings between about 0 and 100 (frames 3 and 97), period about 2 s.
Released at 17.0: **the wave goes on while it shrinks** toward 40: 99@17.22, 5@18.19, 55@19.63, 35@19.87, 30@22.03, 21@22.20,
39@26.44. Ends on 40.

**6b** (`6b/`), Basis + Vol+Golf, released at 19.2 with lamp 3 at its low point (0@19.24): 20@19.41, 53@19.71, 83@20.07,
**91@20.14** (much brighter than at release), 66@20.50, 32@20.87: the wave goes on. 45@28.04, 40 afterwards.
- A first run released at the high point (99@18.19, `6b-released-high/`) also went on waving: 40@18.79, 78@20.07, 20@23.23, ends 40.

**7a** (`7a/`), `Fixture 10 At 100`, cells at 100, cell 1 (`10.1.2`) at 20: the bar reads **100** ("Open"), cell 1 reads **20**
(its R, G, B columns in Output read 20 too), the other cells 100. So a cell has its own brightness. The installed profile file
has one dimmer channel, on the bar's base; the cells' dimmers have no channel.

**7b** (`7b/`), bar look released at 14.0. Bar / cell 1: 98/22@14.23, 87/31@15.37, 76/39@16.44, 64/49@17.58, 53/58@18.73 (5 s),
41/67@19.89, 30/76@21.01, 19/85@22.15, 7/94@23.28, 0/100@24.93 (10 s). **Cell 1 rises while the bar fades.** Cells 2–5 read
100 the whole time, so they did not go 100 → 50 → 0.

**7c** (`7c/`), same, `Fixture 10.1.3 At 50` (cell 2) at 17.0. Bar / cell 1 / cell 2: 68/45/**50**@17.21, 57/54/50@18.32,
36/71/50@20.47, 14/89/50@22.60, 0/100/50@24.77 (fade over: cell 2 keeps 50). The other cells 100. `ClearAll` at 28: cell 2 100.

## Also noticed

- Raising Zacht's fader from 0 back to 100 (`FaderMaster Sequence 4 At 100`) started the sequence again.
- Clear with time: `Master 2.8 At 100` set Program Time to 10.00 s and it took effect; the Prog Time button already had its green
  marker, so it was not tapped. The master was set back to 0 after each run.
- `Menu "Patch"` on the command line opens **Live Patch**, which has no "Insert New Fixture"; the Patch button in the menu has it.

## Sheet commands: what was wrong, what worked

- Section 4 reads as if a cell is `Fixture 10.1`. With this bar `10.1` is the yoke group; cell 1 is `10.1.2`, cell 2 `10.1.3`.
  `10.1.1` is a separate static beam.
- `Fixture 10. At 100` was not tried. Used: `Fixture 10 At 100`, then `Fixture 10.1.n At 100` per cell
  (`Fixture 10.1.1 Thru 10.1.6 At 100` gave "Object not found").
- Times and priority were set by command instead of in the Sequence Sheet and worked:
  `Set Sequence n Cue 1 Property "CueFade" t`, `Set Sequence n Cue "OffCue" Property "CueInFade"/"CueFade" t`,
  `Set Sequence n Property "Priority" "High"`.
- No other sheet command failed. Every try-out could be run.
