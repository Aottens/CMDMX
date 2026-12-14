# Easy mode checklist (EZY-19) — template

The hand check of Easy mode on the finished feature: the editor (EZY-11, EZY-14), the Easy screen (EZY-09, 10, 12, 13,
15) and what a tap does (EZY-06..08). By hand because there is no Swift test target (CLAUDE.md). Copy to
`tests/manual/runs/<date>-<build>.md` and tick it there. Claude drives every step; each step message shows done/total
("Stap 3/14"). Output goes to Art-Net on 127.0.0.1 only: never run the Demo show on a real rig.

Setup, with a temp shows folder so the owner's shows stay untouched:
- `rm -rf /tmp/cmdmx-easy && mkdir -p /tmp/cmdmx-easy/Shows`.
- Daemon: `subprojects/engine/target/release/cmdmx-daemon --show-dir /tmp/cmdmx-easy/Shows --ipc-port <port>
  --no-sacn --no-serial`, with its Art-Net line set to 127.0.0.1 (`output.edit`) before any output is read.
- The Demo show, its Easy view removed (`easy.set {"sections":[]}`), one playback on page 1 made a three-cue list
  (`cue.copy`), one look with fader mode 1 and fade in and out 3 s.
- App: a release bundle (`scripts/bundle-app.sh`) with its own bundle id, so its preferences (`easyChoice`,
  `easyAlwaysStart`, `consoleMode`) are apart from the owner's; no daemon inside; started with `--ipc-port <port>`.
- Frames are read with an Art-Net listener on 127.0.0.1, or over IPC (`output.watch`) when another program holds UDP
  6454.

## No view
- [ ] Stap 1: the show has no Easy view: no chooser at launch, no **Easy** in the status bar, no **Easy Mode** in the
      Console menu; **Easy** in the rail and **Console › Edit Easy View…** open the editor, with *No code* and Try Easy
      greyed.

## Building (EZY-14)
- [ ] Stap 2: **Add section**, renamed "Looks", **Solo** on; **Add page 1**: a tile for every playback on page 1, in
      slot order, the cue list as a list tile. The status bar now has **Easy**.
- [ ] Stap 3: a second section "Service"; the list tile dragged into it; a look tile dragged to the front of "Looks";
      one look's legend set to "Warm"; ⌘Z takes the legend back, ⇧⌘Z puts it back.
- [ ] Stap 4: a third section "Master": **Grand Master** with max 80 and **Blackout**; a tile's kind changed from look
      to fader and back; a tile deleted.
- [ ] Stap 5: a code with a letter, or nine digits, cannot be set; **Set code** 4711: *Code set*. Another client
      (in place of Mac 2) changes a legend with `easy.set`: the editor shows it at once.

## Starting (EZY-10, EZY-11)
- [ ] Stap 6: relaunch with *always start in Easy* off: the chooser asks Easy or Regular; Easy opens the Easy screen
      full screen, the sections as built.

## Running (EZY-06..09, 12)
- [ ] Stap 7: Warm on: green, its channels at full; another look of "Looks": it comes on and Warm goes out (solo);
      Warm with fader mode 1 fades out over 3 s on the wire.
- [ ] Stap 8: **Go** on the list tile at fader 0 runs Q1 (not Q2) and raises the fader; Go: Q2; Back: Q1.
- [ ] Stap 9: the Grand Master bar dragged to the top stops at 80 %; Blackout amber and the output dark; again: back.
- [ ] Stap 10: Space, ⌘L, ⌘E, ⌘1, ⌃⌘F and Esc do nothing; ⌘Q: "Leave Easy to quit.", the app stays.

## Leaving (EZY-13)
- [ ] Stap 11: Leave Easy, 1234, Enter: "Wrong code", the prompt stays; 4711: Regular as it was, output unchanged.

## Always in Easy, and Try Easy (EZY-11, EZY-14)
- [ ] Stap 12: in the editor *On this Mac, always start in Easy* on; quit (from Regular) and launch: Easy at once, no
      chooser. Leave Easy with the master code `68340`.
- [ ] Stap 13: **Try Easy** opens the Easy screen; Leave Easy back to the editor. The box off again: the next launch
      asks.

## Mac 2 (optional, EZY-15)
- [ ] Stap 14: with `tests/hardware/two-macs.md`'s setup, Mac 2 edits the view in its editor while Mac 1 runs Easy:
      the tiles change live on Mac 1. Without a second Mac, another client's `easy.set` stands in (Stap 5).

## No view again
- [ ] Stap 15: **Clear code**, then every section deleted: no Easy button, no menu item, and the next launch asks
      nothing.
