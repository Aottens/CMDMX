# Letting go: what was seen in MagicQ (LGT-02)

Only *seen*: every value below comes from a timed screen capture. Sheet: `letting-go-tryout.md`. Run on 2026-12-31.

## Setup

- ChamSys **MagicQ PC 1.9.8.3** on macOS, Mac mini (the sheet's links are to the 1.9.9.x manual). **No ChamSys hardware**;
  the program calls itself **Demo Mode** in its window title. New show, "Live (Cue Stack)".
- **Output as found** (Setup > View DMX I/O): universes 1–16 and on all **Disabled**, out type Art-Net, in Art-Net, test
  None, visualiser MagicVis, unicast "Broadcast". Network tab: IP 2.9.200.139, mask 255.0.0.0, gateway 0.0.0.0, Art-Net and
  sACN type "Normal". Listening: UDP 6454 and 6553 on all interfaces, no TCP.
- **UDP with everything disabled:** the program still sent small amounts from port 6454 (about 300 bytes in 10 s as found,
  40–60 bytes in 8–10 s later on). No DMX universe was enabled then.
- **Changed, universe 1 only:** unicast 127.0.0.1; Art-Net enabled for about two minutes, then disabled; out type set to
  sACN and enabled for a moment, then **disabled**. It is left Disabled, type sACN, unicast 127.0.0.1. Nothing else changed
  in the network settings.
- **Loopback output could not be used:**
  - Art-Net unicast to 127.0.0.1: a listener on the loopback got only every other sequence number. Without a listener only
    about half of what MagicQ sent came back to its own socket. So it could not be shown that everything stayed on the
    loopback.
  - sACN unicast to 127.0.0.1: a listener on 127.0.0.1:5568 got 0 packets.
- **Remote control:** the Ports tab shows "Remote trigger type [Locked]: None"; no OSC or remote protocol setting was seen
  on the Ports or Network tabs. Nothing was sent to the program to test it.
- **Levels move** on screen during a fade (Outputs window).
- **Commands:** a two-step cue stack on playback 10. Step 1 runs a cue macro (for example `A8R2`: start the clock on
  playback 8, release playback 2), step 2 follows after a set wait and runs the second macro. The macro letters were read in
  the program's own help in the macro keyboard (`A<pb>` activate, `R<pb>` release, `R0` release this one), not in the web
  manual. Actions by hand (try-outs 1c, 4, 5, 7c) were clicks through the screen.
- **Levels:** screen crops of the Outputs window (method b). Head 6 is a clock (playback 8, 0 to 100 % in 20 s), started by
  the same macro as the command, so **t = clock % / 5**, about ±0.2 s. Head 7 at 10 % shows that step 1 is running and goes
  off when step 2 fires.
- **Show:** generic dimmers heads 1–4 (lamps), 6 (clock), 7 (marker) at 1-001 to 1-007; for try-out 7 head 8, "Generic
  LED 10x1 Bar", mode DRGB (40 channels, 10 elements), from the installed library. Saved as
  `~/Documents/MagicQ/show/ThuDec311206242026.sbk` (default name).

## Captures

The scripts: `docs/research/tryout-captures/magicq/` (see the `README.md` there: the paths inside the scripts
still name the folder they ran in). The screen frames (`.jpg`) are not in git: `/Users/aernout/dev/CMDMX/tryout-captures/magicq/` on
the owner's Mac mini, same folders. Until 2027-01-01 all of it lay in the worktree `letting-go-seen-grandma3-963cf5`.
One folder per try-out and run (`2a/run1`, …) with frames `frame-NN-<ms>.jpg`; `<ms>` is when the batch of
frames was saved, not when each frame was taken, so use the clock in the picture. `setup/` holds the settings pictures,
`tools/` the scripts. `2b/run3` is used only for the values around 10 s; `3a/run1-early` is not used.

## Looks and settings

One cue per playback, faders full, "Fader activates stack" and "Fader releases stack" **No**, started with GO.

| Playback | Look | Cue fade in | Release time | Priority |
|---|---|---|---|---|
| 1 | Basis, 1–4 at 40 | 0 | 2 s | default |
| 2 | Vol, 1–2 full | 0 | 10 s | default |
| 3 | Fel, 1–2 full | 4 s | 10 s | default |
| 4 | Zacht, 1–2 at 20 | 2 s | 10 s | High (All chans controlled LTP: see 1b) |
| 5 | Donker, 1–2 at 0 | 0 | 10 s | High |
| 6 | Golf, dimmer effect "dim ramp" (FX Intensity folder) on 3–4, no level | 0 | 10 s | default |
| 7 | Vol+Golf, 3–4 full + the same effect | 0 | 10 s | default |

Way of letting go: **the release from a cue macro** (`R<pb>`), which uses the playback's release time, unless a try-out
says otherwise.

## Results

Values as `level@t` in percent, t from the clock. Times with "≈" are read between frames.

**1a.** Vol released (10 s), Basis stays. Lamp 1:
98@0.2 96@0.4 95@0.6 92–94@0.8 43@5.8 40@≈16. Lamps 3–4 stay 40.
It follows the line 100 → 0 in 10 s and stops at Basis (40). No frame exactly at 10 s.

**1b.** Basis on, Zacht on.
- **Without "All chans controlled LTP":** lamp 1 = 40. Zacht's 20 is not visible.
- **With it on Yes:** lamps 1–2 = 20. Zacht released (10 s): 20@0.2–0.4 25@2.6 31@5.8 36@8.4 40@11.2. It glides up to Basis.
All later try-outs with Zacht have "All chans controlled LTP" on Yes.

**1c.** Zacht's fader pulled down by hand (not timed). Lamp 1 at fader position:
100 → 20; 81 → 16; 62 → 12; 43 → 8; 23 → 4; 6 → 1; 0 → **0**. Lamps 3–4 stay 40. With the fader at 0 the playback stays
active and lamp 1 stays at 0; it does not return to 40. Only run with LTP Yes.

**2a.** Vol released (10 s), 5 s later Basis released (2 s). Lamp 1 / lamp 3:
- Run 1: 70/40@3.0 69/40 67/40@3.2 66/40 65/40@3.4 44/26@5.6 42/23@5.8 0/0@10.6.
- Run 2: 99/40@0.2 81/40@2.0 67/40@3.2 40/18@6.0 15/0@8.4 0/0@12.4.

Basis' lamps 3–4 are out by about t = 7–8. Lamp 1 does not stop at Basis' 40: it goes on down and is 0 by t ≤ 10.6.

**2b.** Zacht released (10 s), 5 s later Basis released (2 s). Start: lamps 1–2 = 20, 3–4 = 40. Lamp 1:
- Run 1: 20@0.2 23@1.8 24@2.4 25@2.6 27@3.8–4.0 32@6.2 (lamp 3: 15) 37@8.8 (lamps 3–4: 0) 0@13.8–14.0.
- Run 2: 33@6.6 (lamp 3: 5) 33–34@7.0 34–35@7.2–7.4 (lamp 3: 0) 0@≤13.6.
- Run 3, around 10 s: 36@8.4 37@8.8 38@9.0 38@9.4 39@9.6–9.8 40@10.0 **0@10.0–10.2**.

Lamp 1 keeps rising from 20 to 40 after Basis is gone, and then drops from 40 to 0 at once when Zacht's release ends.

**3a.** Only Vol, released; 3 s later Fel started (4 s in). Lamp 1, both runs: from 100 down to about 60 at t = 4, lowest
**51 at t = 5.0**, then 55, 57, 61, 63, 67, 69 and 100 at t ≈ 7.2.

**3b.** Same, with Zacht (2 s in). Lamp 1, both runs: 71@≈2.8 67 64 60@3.2 58 54 52 48 45 42@4.0 39@4.2 37 35 31 29
24@≈4.6 23 **20@5.0**, and stays 20 (seen to t = 10.6). Two seconds after starting Zacht it is at 20; no dip below 20.

**3c.** Same, with Donker (0 in). Lamp 1 is **not** out at once; Vol's fade goes on. Both runs: 75 → 62 (t = 2.4–3.8),
31–32@6.8, 9@9.0.

**4.** Only Vol, released by the script; lamp 1 to 10 % by hand (typed, so about 4 s after the release, not 3), then CLR
without a time. Setup > View Settings > Prog: "Programmer overrides HTP: All Playbacks" (as found).
Lamp 1: 77@2.4, 60@4.0 while typing, **10 at once** on ENTER (lamp 2 goes on down: 56, 55, 53, 40@6.0). CLR at about
t = 6: lamp 1 jumps back into the running fade, 35 (the same as lamp 2)@6.6, 34, 33; all 0 at t ≈ 10.4.

**5a.** Basis on; lamp 1 to 100 and lamp 2 to 0 by hand. Lamp 2 shows **0**, not 40. Then `10 CLR`:
lamp 1 / lamp 2: 99/1@0.4 98/1@0.8 75/16@4.6 74/17@4.8 51/32@8.4 50/33@8.6 44/33@8.8 40/40@11.0.
An even glide to the look below, 10 s.

**5b.** Basis on, Blind on, lamp 1 to 100: the stage (Outputs) stays 40. `10 CLR` in Blind: stays 40 all the time (the
program reports the programmer cleared). Blind off: 40.

**5c.** Basis on, lamp 1 to 100, `10 CLR`, Blind on at about 3 s, off after more than 10 s. Lamp 1:
99@0.4 85@3.0 81@3.6 80@3.6 67@5.8 40@≥12. After Blind off: 40, nothing else happens. The fade went on under Blind.

**6a.** Basis on, Golf on, then Golf released (10 s). Lamps 1–2 stay 40.
- Before the release (frames without clock): lamp 3 between 45 and 88 in the frames, lamp 4 between 0 and 34. They move
  opposite each other. The frames do not cover a whole period.
- After, lamp 3 / lamp 4: 55/24@0.2 42/36@0.4 30/49@0.8 21/58@1.0 · 46/33@3.2 55/24@3.6 61/19@3.8 67/12@4.0 60/20@4.4 ·
  24/55@6.6 31/49@7.0 37/44@7.4 40/40@7.8 · 40/40@10.0.
- The effect went on moving while the swing got smaller; it was not frozen and not gone at once. **Both end at 40.**

**6b.** Basis on, Vol+Golf on, then released (10 s). Before the release lamps 3 and 4 swing between 50 and 100, opposite
each other. Lamp 3 / lamp 4.
- **Released while lamp 3 was low** (runs 3 and 4, release at t ≈ 5.0):
  - Run 3: 56/100@4.6 53/100@4.8 · 62/100@5.0 71/100@5.4 78/100@5.6 88/93@6.0 94/82@6.2 100/71@6.4 100/60@6.6
    100/51@7.0 100/41@7.2 100/43@7.4 98/49@7.6 87/55@7.8 75/61@8.2 66/65@8.4.
  - Run 4: 60/100@4.6 50/100@4.8 · 57/100@5.0 73/100@5.4 81/100@5.8 88/93@6.0 94/82@6.2 · 48/31@12.4 47/32@12.6
    45/34@12.8 · 40/40@≥20.
  - **Lamp 3 became brighter after the release than it was at that moment** (from about 55 to 100 at t = 6.4–7.4 in
    run 3). The effect went on moving and was still moving 7.5 s after the release (run 4). It ends at 40.
- Released while lamp 3 was at 100 (runs 1 and 2):
  - Before (run 1): lamp 3 = 100, lamp 4 between 53 and 77.
  - Run 1 after: 100/96@0.2 90/100@0.4 71/100@0.8 · 81/62@2.8 87/47@3.2 94/31@3.8 · 24/57@5.8 20/59@6.2 26/53@6.6 ·
    40/40@9.8. (t here is counted from the release.)
  - Run 2: at release 100/95; after: 84/100 77/100 73/100 65/100 (first second) · 40/39@9.2.
  - Lamp 4 became brighter after the release than it was at that moment (77 → 100 in run 1). Both end at 40.

**7a.** A cell has its own dimmer. In this mode each cell has Dimmer, Red, Green, Blue; there is **no one dimmer for the
whole bar**. All cells full white and cell 1 at 20 %: the window shows cell 1 = 20, cells 2 and 3 = 100. Cells 4–10 are
outside the pictured columns.

**7b.** Bar (playback 5) released (10 s). Cell 1 / cell 2 (cell 3 the same as cell 2):
20/100@0 19/99@0.0–0.2 19/98@0.2 11/59@4.0 11/58@4.2 3/16@8.4 3/15@8.4 0/0@10.6.

**7c.** Release, cell 2 set to 50 by hand at about 3 s (typed). Cell 1 / cell 2 / cell 3:
19/99/99@0.2 19/96/96@0.4 14/73/73@2.8 → on ENTER **13/50/67@3.2** 13/50/65@3.4 13/50/65@3.6 → at the end 0/**50**/0.
Cell 2 is at 50 at once and stays; the others fade on to 0.

## Fade times

No fade was seen to end early or late against its set time, as far as the frames allow (about ±0.2 s).

## Also noticed

- A playback whose fader is pulled to 0 stays active (1c).
- A default cue had a fade of 3 s; every cue fade above was set by hand.
- Selected heads move to the top of the Outputs window, so rows change place between try-outs; read the No column.

## What was built differently from the sheet

- Clock on head 6 and marker on head 7; the script stack (playback 10) and a reset stack (playback 9, releases all).
- Zacht with "All chans controlled LTP" Yes from 1b on.
- 6b runs 3 and 4: step 1 of the script stack runs `A1A7A8`, step 2 follows after 5 s with `R7R0`; t is counted from
  step 1, so the release is at t = 5.0. Head 7 read 0 % in these two runs; its blue highlight went off between t = 4.8 and
  5.0. Their frames are `6b/run4-ordered/` (run 3) and `6b/run5-ordered/` (run 4), numbered in the order taken.
- For try-out 7 the bar look was recorded on playback 5, after removing Donker's stack (3c was done by then).

## Not run

- 1c without "All chans controlled LTP".
- Anything over Art-Net, sACN or remote control.
