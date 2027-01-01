# Letting go: what was seen in Eos (LGT-02)

Only *seen*: every value below comes from a timed capture. Sheet: `letting-go-tryout.md`. Run on 2026-12-31.

## Setup

- ETC **Eos 3.3.11** (build 3.3.11.29, asked from the program), ETCnomad on macOS, Mac mini. **No ETC hardware or dongle**:
  mode **Offline** (chosen on the start screen; "Offline w/viz" asks for a dongle and was cancelled). New show.
- **Network as found:** MultiConsole on both interfaces, Sensor feedback and RDM off, sACN enabled, Art-Net off, Local DMX
  enabled. Offline, 0 bytes of UDP left either interface in a 10 s look. TCP 3032–3038 listened on the loopback **and on both
  interfaces**, UDP 5568 was open. No DMX device.
- **Changed:** Patch > Protocols, sACN "Enabled Protocol" Enabled to **Disabled**. Nothing else in the network settings.
- **Levels move** on screen during a fade in this mode.
- **Commands:** OSC 1.1 over TCP (SLIP framing) to 127.0.0.1:3037, `/eos/newcmd "<command>#"`, at scripted times, logged.
  It worked without being switched on.
- **Levels:** the level Eos reports over OSC for the selected channel (`/eos/out/active/wheel/1`, about every 0.1 s while it
  changes), logged on the same clock as the commands. The channel was selected again 0.06 s after each command. One channel
  per run. For 1a, 1b, 2a and 2b there are also screen crops of channels 1–10, with a clock in the picture: channel 6 rises
  5 %/s and channel 7 2 %/s (submasters 19 and 20), so a frame's time is channel 6 / 5 (first 20 s), about ±0.2 s. The other
  runs have **no screen frames**.
- **Rig:** 4 Generic Dimmers (channels 1–4, addresses 1–4), channels 6–7 as clocks. Channels 200–201 were patched by mistake;
  unpatching them **did not take effect: both are still patched** (checked in the second sitting). In the second sitting
  a bar was added on channel 10 (see 7).
- Show saved as `ShowArchive/Show File 2026-12-31 11-43-06.esf3d`, after the second sitting as
  `Show File 2026-12-31 12-52-29.esf3d` (default names, not `letting-go`).
- **Second sitting** (same day, Offline again, the saved show): the **second method** below and try-out 7. With sACN still
  disabled, the program sent about 400 bytes of UDP in 10 s out of the two network interfaces this time.

## Captures

Scripts, command times and logs: `docs/research/tryout-captures/eos/` (see the `README.md` there: the paths inside the scripts
still name the folder they ran in). The screen frames (`.jpg`) are not in git: `/Users/aernout/dev/CMDMX/tryout-captures/eos/` on
the owner's Mac mini, same folders. Until 2027-01-01 all of it lay in the worktree `letting-go-seen-grandma3-963cf5`.
Per run `<run>-commands.csv` (command times) and `<run>-osc.tsv` (everything Eos sent); `raw/` holds the screen frames where
made (file names are not in time order; the clock is in the picture). `invalid/` holds runs spoiled by my own clicks; not used.
`tools/` holds the scripts (`series.py <run> <channel>` prints the series below). The "Stop and Fade" runs are
`6a/6a-exit-stopfade` and `6a/6a-exit-stopfade-2`; they were not saved into the show.

## Looks and settings (read back from the Submasters tab)

Looks are submasters (`Record Only Sub n`): 1 Basis (1–4 at 40), 2 Vol (1–2 full), 3 Fel (1–2 full), 4 Zacht (1–2 at 20),
5 Donker (1–2 at 0), 6 Golf (effect 915 on 3–4, no level), 7 Vol+Golf (3–4 full + effect 915).

- All: Mode Additive, Master Proportional, HTP, background enabled, Up 0, Down 0, Dwell Man, priority **P4**.
  Subs 4 and 5: **P5**. Subs 6 and 7: Dwell **Hold** (Eos set this when an effect was recorded). "FX Off 0: On", Stomp Nothing.
- **Fade times were not stored on the submasters.** On: `Sub n At Full Sneak <in>`. Release: `Sub n At 0 Sneak <release>`.
- Effect 915 "Ramp" (sawtooth): the live effect table showed Rate 100, Size 100, Grouping Spread, Entry and **Exit "Fade by
  Size"**; OSC reports entry and exit as "Immediate". A later sitting set the Exit **inside submaster 6** (Blind, Sub 6,
  Effect 915, Exit) to **"Stop and Fade"** for 6a. The list also offers Fade by Rate, Fade by Size and Rate, Stop and
  Hold, ExitTime and Cascade; those were not tried.

## Results

Levels in percent as `level@t` (seconds from the start of the run). Each series lists every change of the whole percent that
Eos reported, so every reading around a command is in it. It holds its last value afterwards.

**1a**, Basis on at 0.34, Vol on at 0.80, Vol released at 2.00 (10 s). Lamp 1:
0@0.1 40@0.5 100@1.0 98@2.2 97@2.3 96@2.5 94@2.6 92@2.8 90@3.0 89@3.1 88@3.2 87@3.4 86@3.5 85@3.6 84@3.7 83@3.8 82@3.9 81@4.0 80@4.1 79@4.2 78@4.3 77@4.4 75@4.5 73@4.7 72@4.8 71@5.0 70@5.1 68@5.2 67@5.3 66@5.4 65@5.5 64@5.6 62@5.8 60@6.0 58@6.2 57@6.3 56@6.5 55@6.6 54@6.7 52@6.8 50@7.0 49@7.1 48@7.2 47@7.3 46@7.5 45@7.6 43@7.7 41@7.9 40@8.0

After release at 0 / 5 / 10 s: 100 / 50 / 40. It reaches 40 6 s after the command (the rate of 100 to 0 in 10 s, stopping at
Basis). No jump.
- Frames of 1a-2 (time: lamps 1–2; lamps 3–4 are 40 in all): 0.4, 0.6: 40; 0.8, 1.0, 1.4, 1.6, 1.8: FL; 2.0: 98; 2.4: 95;
  2.6: 93, 92; 2.8: 91, 90; 3.0: 89, 88; 3.2: 87, 86; 3.4: 85; 3.6: 83; 3.8: 81; 4.0: 79.
- Frames of a first run, 1a-1 (Basis 1.00, Vol 1.51, released 4.01; no OSC levels): 0.2–0.8: all four blank; 1.0, 1.2: 40;
  1.4–3.8: FL; 4.0: 98; 4.2: 96; 4.4: 95, 94; 4.6: 92. Lamps 3–4 stay 40.
- **The release button on the fader (hold Off, press Load): not run.** Setup > Manual Timing could not be opened and the Faders
  window page was empty.

**Second method: submasters with their own times.** Instead of `Sneak`, the submasters got times (`Sub n Time <up> Time
Manual Time <down>`, read back over OSC): Basis (sub 1) Up 0 / Down 2, Vol (sub 2) 0 / 10, Zacht (sub 4) 2 / 10, Dwell
Manual. Each was held on with `/eos/sub/n/fire 1.0` and let go with `/eos/sub/n/fire 0.0`, the OSC form of pressing and
releasing the bump (the OSC page of the help names these; it does not say what the times do then). Fader moves were not
tried. Levels as above, over OSC; no screen frames. Files in `eos/timed/`.

- **1a, second method** (one run). Basis on 0.5, Vol on 1.0, Vol let go at 3.0. Lamp 1:
  0@0.1 40@0.7 100@1.1 99@3.1 95@3.5 90@4.0 85@4.5 81@4.9 75@5.5 70@6.1 65@6.5 61@7.0 55@7.5 50@8.1 45@8.5 40@9.0
  At 0 / 5 / 10 s after letting go: 100 / 50 / 40. The same as with `Sneak`.

**1b**, Basis, Zacht on at 0.80 (in 2 s), released at 5.01 (10 s). Lamp 1:
0@0.1 40@0.5 39@1.0 38@1.1 37@1.2 35@1.3 33@1.5 32@1.6 31@1.8 30@1.9 29@2.0 27@2.1 25@2.3 24@2.4 23@2.5 22@2.6 21@2.8 20@2.9 21@5.4 22@5.9 23@6.4 24@6.8 25@7.4 26@7.8 27@8.4 28@8.8 29@9.4 30@9.9 31@10.3 32@10.8 33@11.4 34@11.8 35@12.4 36@12.8 37@13.4 38@13.8 39@14.4 40@14.9

Zacht covers Basis (20). Released, it glides to 40 in 10 s. Frames reach only 0.6 s (40 on lamps 1–4).
- Second run with Zacht without an in time (on 0.80, released 4.01):
0@0.1 40@0.5 20@1.0 21@4.4 22@4.9 23@5.4 24@5.9 25@6.4 26@6.9 27@7.4 28@7.9 29@8.4 30@8.9 31@9.4 32@9.8 33@10.4 34@10.9 35@11.4 36@11.8 37@12.4 38@12.8 39@13.4 40@13.9

  Frames: 0.2: blank; 0.4, 0.6: 40; 0.8, 1.0: lamps 1–2 20, lamps 3–4 40.

**1c**, Zacht on at 0.60 (in 2 s), its fader pulled to 0 from 4.01 to 9.01 (`/eos/sub/4` in 100 steps).
- Master Proportional:
0@0.1 40@0.5 39@0.8 38@0.9 37@1.0 36@1.1 34@1.2 33@1.3 32@1.4 31@1.6 30@1.7 29@1.8 27@1.9 26@2.0 25@2.2 24@2.3 22@2.4 20@2.6 21@4.2 22@4.5 23@4.7 24@5.0 25@5.2 26@5.5 27@5.7 28@5.9 29@6.2 30@6.5 31@6.8 32@7.0 33@7.3 34@7.5 35@7.7 36@8.0 37@8.2 38@8.4 39@8.7 40@9.0
- Master set to Intensity Master (set back afterwards):
0@0.2 40@0.5 39@0.7 38@0.8 37@0.9 36@1.1 35@1.2 33@1.3 31@1.5 30@1.6 29@1.8 28@1.9 27@2.0 26@2.1 25@2.2 23@2.3 22@2.4 21@2.5 20@2.7 21@4.2 22@4.5 23@4.7 24@5.0 25@5.2 26@5.5 27@5.8 28@6.0 29@6.2 30@6.5 31@6.7 32@7.0 33@7.2 34@7.5 35@7.7 36@8.0 37@8.2 38@8.5 39@8.7 40@8.9

In both, halfway down about 30, at the bottom 40, no jump.

**2a**, Basis, Vol; Vol released at 1.50 (10 s), Basis released at 6.50 (2 s). Lamp 1, run 1:
0@0.1 40@0.5 100@0.7 98@1.7 96@1.9 95@2.1 94@2.2 93@2.3 92@2.4 90@2.5 88@2.7 87@2.9 86@3.0 85@3.1 84@3.2 83@3.3 82@3.4 81@3.5 79@3.6 78@3.8 77@3.9 76@4.0 74@4.1 73@4.3 72@4.4 71@4.5 70@4.6 68@4.7 66@4.9 65@5.1 64@5.2 63@5.3 62@5.4 60@5.5 59@5.6 58@5.8 57@5.9 56@6.0 55@6.1 53@6.2 51@6.4 49@6.6 48@6.7 47@6.8 46@7.0 45@7.1 43@7.2 41@7.4 40@7.6 38@7.7 36@7.9 34@8.1 33@8.3 32@8.4 31@8.5 30@8.6 28@8.7 27@8.8 26@9.0 25@9.1 24@9.2 23@9.3 21@9.4 19@9.6 18@9.7 17@9.9 16@10.0 15@10.1 14@10.2 13@10.3 11@10.4 9@10.6 8@10.8 7@10.9 6@11.0 4@11.1 3@11.2 2@11.4 1@11.5 0@11.6

Run 2:
0@0.1 40@0.5 100@0.7 99@1.6 98@1.7 96@1.9 94@2.1 93@2.2 92@2.4 90@2.5 88@2.7 86@2.9 85@3.1 83@3.2 81@3.4 79@3.6 78@3.7 77@3.9 76@4.0 74@4.1 73@4.2 72@4.4 71@4.5 69@4.6 68@4.7 67@4.8 66@5.0 64@5.1 62@5.3 61@5.4 60@5.6 59@5.7 58@5.8 56@5.9 55@6.0 54@6.1 53@6.2 52@6.4 51@6.5 49@6.7 48@6.7 47@6.9 46@7.0 44@7.1 42@7.3 41@7.4 40@7.5 39@7.7 38@7.8 37@7.9 36@8.0 34@8.1 33@8.2 32@8.3 31@8.5 30@8.6 29@8.7 27@8.8 25@9.0 24@9.2 22@9.3 20@9.5 18@9.7 17@9.8 16@10.0 14@10.1 13@10.2 12@10.3 11@10.4 10@10.6 9@10.7 7@10.8 5@11.0 3@11.2 2@11.3 1@11.5 0@11.6

About 50 / 30 / 0 at 5 / 7 / 10 s after Vol's release: one ramp from 100 to 0; releasing Basis changes nothing on lamp 1.
Lamps 3–4 during the release of Basis: not captured.
- Frames run 1: 0.2: blank; 0.4: 40; 0.6–1.4: FL; 1.6: 99, 98; 1.8: 96, 95. Run 2: 0.2: blank; 0.4: 40; 0.6–1.2: FL;
  1.4: 99; lamps 3–4 40.

**2b**, Basis, Zacht (in 2 s); Zacht released at 3.50 (10 s), Basis released at 8.50 (2 s). Lamp 1, run 1:
0@0.1 40@0.5 39@0.8 38@0.9 36@1.0 34@1.3 33@1.4 32@1.5 30@1.6 28@1.8 27@1.9 26@2.1 25@2.2 24@2.3 23@2.4 22@2.5 21@2.6 20@2.7 21@3.9 22@4.3 23@4.9 24@5.3 25@5.8 26@6.3 27@6.9 28@7.3 29@7.8 30@8.3 31@8.9 32@9.3 33@9.9 34@10.3 35@10.9 36@11.3 37@11.9 38@12.3 39@12.9 40@13.3 0@13.6

Run 2:
0@0.1 40@0.5 39@0.7 37@0.9 36@1.0 35@1.1 34@1.2 33@1.4 32@1.5 31@1.6 29@1.7 28@1.8 27@1.9 26@2.1 25@2.2 24@2.3 22@2.4 20@2.6 21@3.9 22@4.4 23@4.9 24@5.4 25@5.8 26@6.4 27@7.0 28@7.3 29@7.9 30@8.3 31@9.0 32@9.3 33@9.9 34@10.3 35@10.9 36@11.3 37@11.9 38@12.4 39@12.9 40@13.3 0@13.7

Run 3:
0@0.1 40@0.5 39@0.8 38@0.8 37@1.0 36@1.1 35@1.2 33@1.3 31@1.5 30@1.7 28@1.8 26@2.0 24@2.2 23@2.3 22@2.5 20@2.6 21@3.8 22@4.3 23@4.8 24@5.3 25@5.9 26@6.3 27@6.8 28@7.3 29@7.9 30@8.4 31@8.9 32@9.4 33@9.9 34@10.4 35@10.8 36@11.4 37@11.9 38@12.3 39@12.9 40@13.3 0@13.7

**Lamp 1 goes on rising to 40 after Basis is gone, then drops from 40 to 0** when Zacht's release ends (13.6–13.7).
- Frames: 0.2: blank; 0.4: 40 (all runs); 6.4, 6.6: lamps 1–2 26, lamps 3–4 40; and in run 3 at 9.2: lamps 1–2 31, lamps 3–4 25; at 11.6: lamps 1–2 36, lamps 3–4 blank.

**2a, second method** (two runs). Vol let go at 3.0, Basis at 8.0. Lamp 1, both runs the same to 0.2 s:
0@0.1 40@0.7 100@1.1 98@3.2 90@4.0 81@5.0 75@5.5 70@6.0 65@6.5 60@7.0 55@7.5 50@8.0 45@8.6 40@9.0 35@9.5 30@10.0 25@10.6
20@11.0 15@11.6 10@12.0 5@12.6 0@13.0
At 5 / 7 / 10 s after Vol's release: 50 / 30 / 0, one ramp. The same as with `Sneak`.

**2b, second method** (two runs). Basis on 0.5, Zacht on 1.0, Zacht let go at 5.0, Basis at 10.0. Lamp 1:
- Run 1: 40@0.6 30@2.1 20@3.0 21@5.4 25@7.4 28@8.8 30@9.8 31@10.4 34@11.9 36@12.8 39@14.3 40@14.8 **0@15.1**
- Run 2: 40@0.6 30@2.1 20@3.1 21@5.3 25@7.4 28@8.8 30@9.8 31@10.4 34@11.9 36@12.8 39@14.4 40@14.9 **0@15.2**

**The same as with `Sneak`:** lamp 1 goes on rising after Basis is let go, reaches 40 and drops to 0 at once when Zacht's
10 s are over.

**3**, only Vol; on 0.34, released at 1.50, the other look at 4.50. Lamp 1, two runs each.
- **3a Fel** (in 4 s):
0@0.3 100@0.4 99@1.6 98@1.7 97@1.8 96@1.9 95@2.0 94@2.2 93@2.3 92@2.4 91@2.5 90@2.6 88@2.7 87@2.8 86@2.9 84@3.1 82@3.3 80@3.5 79@3.6 78@3.7 77@3.9 76@4.0 74@4.1 73@4.2 72@4.3 71@4.4 70@4.7 71@4.7 72@4.9 73@5.0 74@5.1 75@5.2 76@5.4 78@5.6 79@5.8 80@5.9 81@6.0 82@6.2 83@6.3 84@6.5 86@6.6 87@6.9 88@7.0 89@7.1 90@7.2 91@7.3 92@7.5 93@7.6 94@7.7 95@7.8 96@8.1 97@8.2 98@8.3 99@8.4 100@8.6

  run 2:
0@0.3 100@0.5 99@1.7 98@1.8 96@1.9 94@2.1 92@2.3 91@2.5 90@2.6 89@2.7 88@2.8 86@2.9 85@3.0 84@3.2 83@3.3 82@3.4 81@3.5 79@3.6 78@3.7 77@3.8 76@4.0 75@4.1 74@4.2 72@4.3 70@4.5 71@4.6 72@4.8 73@4.9 74@5.1 75@5.2 76@5.3 78@5.5 79@5.6 80@5.8 81@5.9 82@6.2 83@6.3 84@6.4 85@6.5 86@6.6 87@6.8 88@6.9 89@7.0 90@7.1 91@7.4 92@7.5 93@7.6 94@7.7 95@7.8 96@7.9 97@8.2 98@8.3 99@8.4 100@8.5

  Lowest 70; 100 about 4.1 s after the command. No jump.
- **3b Zacht** (in 2 s):
0@0.1 100@0.5 99@1.6 98@1.7 97@1.9 96@2.0 95@2.1 94@2.2 93@2.3 91@2.4 90@2.6 89@2.7 88@2.8 87@2.9 86@3.0 84@3.1 83@3.2 82@3.4 81@3.5 80@3.6 78@3.7 76@3.9 74@4.2 73@4.3 71@4.4 69@4.6 66@4.7 64@4.8 61@4.9 57@5.1 54@5.2 52@5.3 48@5.4 46@5.5 43@5.7 39@5.8 38@5.9 36@6.0 32@6.1 29@6.2 25@6.3 23@6.4 20@6.5

  run 2:
0@0.3 100@0.5 98@1.7 97@1.8 96@1.9 94@2.1 92@2.3 91@2.4 90@2.5 89@2.6 87@2.8 85@3.0 84@3.1 83@3.3 82@3.4 80@3.5 78@3.7 76@4.0 75@4.1 74@4.2 72@4.3 71@4.4 68@4.6 65@4.7 64@4.8 60@4.9 56@5.1 53@5.2 51@5.3 48@5.4 46@5.5 42@5.7 39@5.8 37@5.9 33@6.0 30@6.1 26@6.3 24@6.4 21@6.5 20@6.6

  20 about 2.0 s after the command; it falls from the command on.
- **3c Donker** (0 s):
0@0.1 100@0.5 99@1.7 97@1.8 95@2.0 94@2.1 93@2.2 92@2.3 91@2.4 90@2.6 88@2.7 86@2.9 85@3.0 84@3.1 82@3.3 80@3.5 79@3.6 78@3.7 77@3.8 76@4.0 75@4.1 73@4.2 72@4.3 71@4.4 0@4.6

  run 2:
0@0.1 100@0.4 98@1.7 97@1.8 96@1.9 94@2.2 93@2.3 91@2.4 90@2.5 89@2.6 88@2.8 87@2.9 86@3.0 85@3.1 83@3.2 81@3.4 80@3.5 79@3.6 78@3.8 77@3.9 76@4.0 75@4.1 73@4.2 71@4.4 0@4.6

**4**, only Vol, released at 1.50, `1 At 10` at 4.51, `Chan 1 Sneak Time 0` (hand value away without time) at 8.00. Lamp 1:
0@0.2 100@0.5 99@1.6 98@1.7 97@1.8 96@2.0 94@2.1 93@2.2 92@2.3 91@2.5 90@2.6 88@2.7 87@2.8 86@2.9 85@3.0 83@3.2 81@3.4 79@3.6 78@3.7 77@3.8 76@4.0 74@4.1 72@4.3 71@4.4 10@4.5 35@8.1 33@8.2 31@8.4 30@8.6 29@8.7 27@8.8 26@8.9 25@9.0 24@9.2 23@9.3 22@9.4 21@9.5 19@9.6 18@9.7 16@9.8 14@10.1 12@10.3 11@10.4 10@10.5 9@10.7 7@10.8 6@10.9 5@11.0 4@11.1 3@11.2 2@11.4 1@11.5 0@11.6

Lamp 2, same commands (a second run):
0@0.3 100@0.5 99@1.6 98@1.7 97@1.8 96@1.9 95@2.1 94@2.2 92@2.3 91@2.4 90@2.5 89@2.7 88@2.8 87@2.9 86@3.0 84@3.1 82@3.3 80@3.6 79@3.7 77@3.8 75@4.0 74@4.2 73@4.3 72@4.4 71@4.5 69@4.7 68@4.7 67@4.8 66@5.0 64@5.1 62@5.3 61@5.4 60@5.6 59@5.7 58@5.8 57@5.9 55@6.0 54@6.1 53@6.3 52@6.4 51@6.5 50@6.6 49@6.7 47@6.8 45@7.0 44@7.1 43@7.3 42@7.4 41@7.5 40@7.6 38@7.7 37@7.8 36@7.9 34@8.2 33@8.2 32@8.4 30@8.5 29@8.7 28@8.8 26@8.9 25@9.1 24@9.2 22@9.3 20@9.5 19@9.7 18@9.8 17@9.9 15@10.0 13@10.2 12@10.3 11@10.5 10@10.6 9@10.7 8@10.8 6@10.9 5@11.0 4@11.2 2@11.3 0@11.5

The hand value takes lamp 1 to **10 at once**; taken away, lamp 1 shows the **rest of the fade** (35 at 8.1), as lamp 2.

**5a**, Basis; `1 At Full` at 1.50, `2 At 0` at 2.01 (**lamp 2 shows 0** with Basis on), both released at 4.00 with
`Chan 1 Thru 2 Sneak Time 10`. Lamp 1:
0@0.1 40@0.5 100@1.6 99@4.2 98@4.4 97@4.5 96@4.7 95@5.0 94@5.1 93@5.2 92@5.3 91@5.5 90@5.6 89@5.9 88@6.0 87@6.2 86@6.3 85@6.6 84@6.7 83@6.9 82@7.0 81@7.1 80@7.4 79@7.6 78@7.7 77@7.9 76@8.0 75@8.1 74@8.4 73@8.5 72@8.7 71@8.8 70@9.1 69@9.2 68@9.4 67@9.5 66@9.6 65@9.9 64@10.0 63@10.2 62@10.4 61@10.5 60@10.6 59@10.8 58@11.0 57@11.3 56@11.4 55@11.5 54@11.6 53@11.9 52@12.0 51@12.2 50@12.3 49@12.5 48@12.7 47@12.8 46@13.1 45@13.2 44@13.3 43@13.5 42@13.7 41@13.9 40@14.0

Lamp 2 (a second run):
0@0.1 40@0.5 0@2.1 1@4.3 2@4.4 3@4.7 4@5.0 5@5.2 6@5.4 7@5.8 8@5.9 9@6.3 10@6.5 11@6.8 12@6.9 13@7.2 14@7.4 15@7.8 16@8.0 17@8.2 18@8.4 19@8.8 20@8.9 21@9.2 22@9.4 23@9.8 24@10.0 25@10.2 26@10.5 27@10.7 28@10.9 29@11.2 30@11.5 31@11.7 32@12.0 33@12.2 34@12.4 35@12.7 36@13.0 37@13.2 38@13.5 39@13.7 40@14.0

At 0 / 5 / 10 s: lamp 1 100 / about 70 / 40, lamp 2 0 / about 20 / 40.

**5b, 5c:** not for Eos (the sheet).

**6a**, Basis, Golf on at 0.60, released at 10.01 (10 s). Lamp 3:
0@0.2 40@0.5 15@0.8 17@0.8 19@1.1 21@1.3 22@1.4 24@1.5 26@1.8 27@1.9 28@2.0 29@2.1 31@2.3 33@2.5 34@2.6 36@2.7 38@3.0 40@3.2 41@3.3 42@3.4 43@3.5 44@3.6 46@3.8 47@3.9 48@4.0 49@4.1 50@4.2 51@4.3 52@4.5 53@4.6 55@4.7 56@4.8 57@4.9 58@5.1 60@5.2 62@5.4 63@5.5 64@5.7 16@5.8 17@5.9 18@6.0 19@6.1 20@6.2 21@6.3 22@6.4 24@6.6 25@6.7 26@6.8 27@6.9 28@7.0 29@7.1 30@7.3 31@7.4 33@7.5 34@7.6 35@7.7 36@7.8 38@8.0 39@8.1 40@8.2 41@8.3 42@8.4 43@8.5 44@8.6 45@8.8 47@8.9 49@9.1 50@9.2 51@9.4 52@9.5 53@9.6 54@9.7 56@9.8 57@9.9 59@10.1 60@10.3 61@10.5 62@10.6 32@10.7 18@10.8 19@10.9 20@11.0 22@11.1 23@11.2 24@11.3 25@11.5 26@11.6 27@11.7 28@11.8 29@11.9 30@12.0 32@12.2 34@12.4 35@12.6 36@12.7 37@12.8 38@12.9 39@13.0 40@13.1 41@13.4 42@13.5 43@13.7 44@13.8 45@14.0 46@14.1 47@14.5 48@14.7 49@15.0 50@15.2 45@15.7 30@15.8 31@15.9 32@16.1 33@16.4 34@16.5 35@16.7 36@16.8 37@17.1 38@17.3 39@17.7 40@18.0 41@18.7 40@19.8

With Basis the wave runs about 15–64, a cycle about 5 s. After the release **the wave goes on while it shrinks**; ends at 40.
Effect exit: Fade by Size.

**6a with effect exit "Stop and Fade"** (two runs, same commands; release with `Sneak` 10 s). Lamp 3:
- Run 1, released at 10.00: ··· 54@9.7 55@9.8 56@9.9 57@10.0 58@10.2 57@10.2 56@10.8 55@11.5 54@12.0 53@12.6 52@13.0
  51@13.6 50@14.1 49@14.8 48@15.3 47@15.9 46@16.4 45@17.0 44@17.5 43@18.1 42@18.7 41@19.3 40@19.8.
- Run 2, released at 12.51: ··· 27@11.9 28@12.0 30@12.1 32@12.4 33@12.5 34@12.9 35@14.5 36@15.8 37@17.4 38@18.8 39@20.4
  40@21.8.

With this exit **the wave stands still at the level it had at the release, and that level glides to 40** (down in run 1,
up in run 2) in about 10 s.

**6b**, Basis, Vol+Golf on at 0.60, released at 10.80 with lamp 3 low in its wave (76). Lamp 3:
0@0.1 40@0.5 76@0.7 77@0.9 78@1.0 79@1.1 80@1.3 81@1.4 82@1.5 84@1.6 85@1.7 86@1.9 87@2.0 89@2.1 90@2.2 91@2.3 92@2.4 93@2.6 94@2.7 96@2.8 97@2.9 98@3.0 99@3.1 100@3.3 75@5.7 77@5.8 78@6.0 79@6.1 81@6.3 82@6.4 83@6.5 84@6.6 85@6.7 86@6.8 87@7.0 89@7.1 91@7.3 92@7.4 93@7.5 94@7.7 96@7.8 98@8.0 100@8.2 78@10.7 76@10.8 77@11.1 78@12.0 77@12.2 76@13.0 75@13.4 74@13.8 73@14.1 72@14.3 71@14.5 70@14.7 69@14.9 68@15.1 67@15.2 66@15.3 65@15.6 50@15.7 38@15.8 37@16.0 36@16.4 35@16.6 34@16.8 35@17.0 36@17.1 37@17.4 38@17.6 39@17.8 40@18.1 41@18.5 42@19.1 41@20.0 40@20.6

It goes up to 78 (12.0) after the release, and the wave goes on (drop at 15.7) while shrinking; ends at 40.
(A run without release, `6b-dry`: range 75–100.)

**7a, 7b, 7c.** Not run in the first sitting (no fixture with cells could be chosen). In the second sitting:

**Fixture:** Chauvet **4Bar Flex Q, mode "19ch MC" (4 cells)** from the installed library (type list, Manfctr, Chauvet), on
channel 10, address 101: master 101–103, cells `10.1`–`10.4` four addresses each (104–119: red, amber, green, blue).
Straight after patching, with nothing set, the patch screen showed output 0 at the master's first address and 255 at each
cell's.

**7a.** **A cell has its own brightness**, and the bar has one of its own too: `10` and each `10.n` have an Intens. A cell
with nothing set shows FL. Set: bar **FL**, cell 1 **20**, cells 2–4 FL. Read in the Live table.

The bar look is submaster 8 (Up 0, Down 10, Dwell Manual), let go by the bump (`/eos/sub/8/fire 0.0`). `Record Only` stored
the cells but not the bar's own intensity; that was added to the submaster in Blind.

**7b.** On at 0.5, let go at 3.0. Three runs, one for each number read over OSC (cell 1, cell 2, the bar); a few screen
frames with the channel 6 clock, in `eos/7/`. Level@t:
- Cell 1: 20@0.7 19@3.3 15@5.3 12@6.8 10@7.9 8@8.9 5@10.4 2@11.8 0@12.9, then **100@13.1**.
- Cell 2: 100@0.3 90@4.1 79@5.1 70@6.0 61@7.0 49@8.1 39@9.1 29@10.1 19@11.1 10@12.1 1@12.9, then **100@13.1**.
- Bar: 100@0.6 90@4.1 81@5.0 70@6.0 60@7.1 50@8.0 40@9.0 29@10.1 20@11.0 10@12.1 0@13.1.

At 0 / 5 / 10 s after letting go: cell 1 20 / about 10 / 0, cell 2 and the bar 100 / about 50 / 0. When the 10 s are over,
the cells show FL again (their value with nothing set) and the bar shows nothing (0).

**7c.** Same, and 3 s after letting go `10.2 At 50` (two runs). Cell 2 goes to **50 at once** (6.1) and stays. The bar and
cells 1, 3 and 4 go on fading (at t ≈ 7.5: bar 54, cell 1 10, cells 3 and 4 54). At the end: cell 2 **50**, the bar 0,
cells 1, 3 and 4 show FL.

## Fade times

No release or in time was seen to differ visibly from the time given: 10 s releases ended 9.8–10.1 s after the command (in 1a
at 6 s, where it meets Basis), in 2 s took 2.0–2.1 s, in 4 s about 4.1 s, the 5 s fader move 5 s.

## Also noticed

- `Sneak` with a channel selected works on that channel only; naming the channels did both.
- Recording an effect on a submaster set its Dwell to Hold by itself; so did setting Master to Intensity Master.

## Sheet commands: what was wrong, what worked

- Sneak with a time worked for every release and for taking a hand value away; `Sneak Time 0` is "without time".
- "Which ready-made intensity effect works": **915 Ramp** works.
- Used instead of the sheet: times in the command rather than in Manual Timing (the release button was not run), and OSC
  rather than the keys.
- Not run: the release button variant of 1a. Submasters with times were only let go by the
  bump over OSC, not by hand or fader.
