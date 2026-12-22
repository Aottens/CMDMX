# Module spec: timeline and timecode (TML)

Owner: `cmdmx-core` (the timeline, its state at any position), `cmdmx-protocols` (decoding LTC), `cmdmx-daemon` (clocks,
the sound helper, IPC), `cmdmx-media` (playing a file, waveforms, taking in LTC sound) and `subprojects/app` (the Timeline
window). Status: **TML-01..38 approved by owner 2026-12-16 (P2-20, IDEA-05, every
recommendation accepted).**
Builds on `playbacks.md` (PBK-15..22, 47), `cuelists.md` (CUE-10..27, 50), `palettes.md`, `media.md` (MED-01..09),
`undo.md`, `showfile.md`, `ipc.md`, `link.md`, `easy.md` and `release.md` (REL-11, 17, 18). Structure: ADR-016.
Field research: `docs/research/timecode-timeline.md` (2026-12-16). Each borrowed idea is named as *Borrowed:*.

## Purpose
Build a light show on a song. The operator drops a song on a timeline, sees its waveform, and puts looks, cues and
presets on it by dragging, or presses Record and plays the console while the music runs. From then on Go plays the song
and its light together. The same timeline can follow the time of another machine instead: LTC, the sound signal that
Ableton, a DAW or a playback rack sends. Nothing on it is a copy: change the look, and it changes on the timeline too.

Titan reference: Titan's timelines (manual 19) are playbacks on handles whose tracks fire other playbacks. CMDMX keeps
that, adds the song itself, and defines what Titan leaves open: what is on stage after a jump, and when LTC is lost.

## Definitions
- **Timeline:** a playback of kind `Timeline` on a handle, with a **length**, **tracks**, **markers**, an optional
  **song** (an audio entry of the media library), a **beat grid** and a **timecode start**. One per song or per act.
- **Position:** seconds from the start of the timeline. Nothing else decides what the timeline does.
- **Playback track:** points to one memory, chase or cue list. A memory or chase gets **clips**; a list gets **cue
  events**.
- **Clip:** a block with a start and **points** (time, level), straight lines between them: what the playback's fader
  does. Dropped from the pool it is: full at its start, out at its end.
- **Cue event:** at a time, *go to this cue* of the list, or *off*.
- **Preset track:** points to one group and holds **preset clips**: a palette or an intensity, from a start, with a fade.
- **Driven playback:** a playback the timeline has fired and still holds.
- **Clock:** what gives the position: **internal** (CMDMX plays; with a song, the song's own sound is the clock) or
  **LTC**.
- **Jump:** a move of the position that is not simply time passing (TML-09).

## Acceptance criteria

### The timeline in the show (engine)
- **TML-01** **A playback like any other.** `Timeline` is a playback kind (amends CUE-01). It lives on a handle, pages, locks,
  copies, moves and deletes, and has a legend, icon, halo, priority, release time and group as every playback. It cannot be switched
  to or from another kind. Copy copies its tracks with the same references. Record, Append and Unfold on its handle are
  refused ("2.3 holds a timeline"). *Borrowed:* Titan. Tests `tml_01_…`.
- **TML-02** **What it holds.** `timeline: {length, song?, tracks, markers, grid?, timecode_start?, at_end}`: length 1 s
  to 6 h (a song sets it to its own length when none was typed), at most 64 tracks, 5000 clips and events and 500
  markers `{time, name}`; `grid {bpm, first_beat}`. Times are kept in ms. A playback has at most one track in a timeline
  and a group one preset track. Masters and timelines cannot be on a track. Each refusal is one `warning` and changes
  nothing. Tests `tml_02_…`.
- **TML-03** **References that follow.** A track names its playback or group by id, an event its cue, a clip its palette.
  An edited look, cue or palette plays as it now is. Deleting a playback or group takes its track along, deleting a cue
  its events, deleting a palette its preset clips, all in the same undo step; a renumbered cue keeps its events. The
  confirm of such a delete counts them (IPC-54: "and 12 places on 2 timelines"). Tests `tml_03_…`.
- **TML-04** **The next schema** (SHW-52, SHW-04 migration). An older show loads without timelines; an older release
  refuses the new schema with SHW-04's message. A broken track, event or reference is left out with one warning naming
  the timeline (SHW-07). Timelines are not offered in *Merge from another show* (SHW-27) yet. Tests `shw_52_…`, `tml_04_…`.

### Playing (engine)
- **TML-05** **The core gets the time.** Each tick the daemon gives the core a reading `{position, running}` or none
  (internal clock without a song: the core counts the tick's own time). The core runs the events with a time in
  (previous position, position]; a start from the beginning, a loop's new round and a jump count the events at the
  position itself too, so a look at 0 s comes on with the first tick. A reading up to 100 ms behind the position makes it wait, so no event runs twice. The
  same show and the same readings give the same frames (ENG-11). Tests `tml_05_…`, scenarios `TML-05-*.json`.
- **TML-06** **Transport.** Play, pause, stop and seek, live and never an undo step:
  - **Play** runs from the position. With the timeline's fader at 0 it goes to full first. Play at the end starts over.
  - **Pause** holds the position; what is on stage stays. Fades already under way finish, chases and effects run on.
  - **Stop** is pause, and on a paused timeline back to the start, lights as they are.
  - **Release** (PBK-22) ends it: driven playbacks and its preset tracks release, each with its own release time, the
    song fades out over the timeline's release time, and the position is 0.
  - **Seek** to a time or marker: a jump (TML-09), also while paused, so the stage shows what the playhead is on. On a
    timeline that is off it only sets where Play starts.
  Tests `tml_06_…`.
- **TML-07** **What a track does.** A clip's start fires its playback, also when its fader was up or it was released
  before (PBK-22's wait does not hold), its points move the fader, and its end is the fader at 0, so the playback's
  own fader mode, fade times and kill point count as by hand (PBK-15..19). A cue event is *Go to cue* (CUE-18) with that cue's own times,
  the list's fader at full; links run on from there (CUE-20). *Off* is Release of that list. Preset tracks work as the
  cues of one tracking list: at a clip's start the group takes the palette, or the intensity, over the clip's fade
  (CUE-13); the later start wins for the attributes both hold, and a clip with an end lets go of what it still holds. They merge at the
  timeline's own priority. Tests `tml_07_…`, scenarios.
- **TML-08** **The timeline's fader is the master** of what it plays: the level of every driven playback, and the
  intensity of its preset tracks, is times this fader. At 0 the light is out and the timeline runs on. Raising it never
  starts a song: only Play does. Tests `tml_08_…`.
- **TML-09** **After a jump the stage is right.** A jump is a seek, a reading more than 250 ms ahead of the expected
  position, or more than 100 ms back. In the same tick each track that is not muted is put where playing up to there would have left it:
  in the order of their last event at or before the position, each track gets that event without its delay or fade, and then
  - a clip has its level at the position; a list stands in its cue, or in the cue its links reached since, each cue
    counted at its longest delay and fade; a clip that is over leaves its position, colour and beam values behind;
  - a fade that would still be running goes on from where it would be; a track with nothing at or before the position is off.
  So for memories and tracking lists a jump to T gives the frames that playing from 0 to T gives, within 1 DMX step.
  Chases and effects start at their beginning. Nothing between the old and new position flashes by. *Borrowed:*
  grandMA3 *Assert Previous Events*, here always on. Tests `tml_09_…`, scenarios (into a clip, onto its first moment, into a fade, past an
  *off*, back to 0, past a linked cue).
- **TML-10** **A hand on a playback wins.** When anyone moves, flashes, runs or releases a driven playback (app, surface,
  OSC, Easy), the timeline lets go of it until the next clip or cue event on that track, or a jump. A **muted** track does
  nothing until it is unmuted; muting leaves what is on stage. A waiting link (CUE-20) whose moment passes while its track
  is muted lapses (owner, 2026-12-22). The programmer stays above all as ever (ENG-04). *Borrowed:*
  grandMA3's *Play* per track. Tests `tml_10_…`.
- **TML-11** **One at a time.** One timeline runs at a time, with one position and one song. Play on another one releases
  the first; a playback both use goes over without going dark. Other playbacks, lists and chases run beside it. Tests
  `tml_11_…`.
- **TML-12** **At the end** (`at_end`): `Hold` (default) keeps the last state on stage until Release or the next
  timeline; `Release` releases; `Loop` starts again (internal clock only, with LTC as `Hold`). Tests `tml_12_…`.
- **TML-13** **The Go block works it.** A timeline can be the connected list (amends CUE-26): by a tap on its
  legend or by Play with `auto_connect` on. When there is no connected list the engine picks a cue list or chase as
  before, never a timeline, so Space after opening a show never starts music. Go, Space and a surface's `go`
  are Play; Stop is TML-06's; Back is the marker before the position (more than 1 s back), else the start; Go on a
  running timeline does nothing, so a double press is harmless. Its handle buttons are
  Play (upper) and Stop (lower); it has no Flash or Swop. The Go block shows the name, the position and the length. Tests `tml_13_…`.
- **TML-14** **Editing while it runs.** An edit counts from the next tick: the tracks it changed go to the state of
  TML-09 at the position, the others carry on. Undo likewise (UNDO-10). Deleting the running timeline releases it first.
  Tests `tml_14_…`.

### The song (daemon and helper)
- **TML-15** **Sound files are media.** The library gets a kind `Audio` (amends MED-01): WAV, AIFF, MP3, M4A and FLAC,
  up to 500 MB, copied into the media folder, with length, rename, replace, *Used by*, *Missing* and *Collect media* as
  the others. Dropping a file on a timeline imports it and sets the song. From Mac 2 import waits for Mac 1 (LNK-12).
  Tests `tml_15_…`, `med_01_…`.
- **TML-16** **A helper of its own plays it.** The daemon starts a second `cmdmx-media` as `--sound` when a timeline with
  a song first needs it, apart from the one for video (ZON-13), so a broken video never stops the music. It plays with macOS's own
  audio engine and reports its position with the machine's clock 10 times a second. The daemon's reading is that
  position carried forward, so the lights follow the sound card's clock and never drift from the song. Seek, play and
  pause reach the sound within 100 ms. Tests `tml_16_…` with a fake helper.
- **TML-17** **The lights never wait for the sound.** Without a helper, device or file, or when one fails while playing,
  the position runs on without a step on the internal clock, the lights go on, and one `warning` says what is silent.
  A helper that exits, or reports nothing for 1 s, starts again as ZON-13 says and joins at the position of that moment.
  No tick waits for it. Tests `tml_17_…`: helper killed, hung, no file; 40 frames a second throughout.
- **TML-18** **Which output, and its delay.** This Mac keeps (in `state.json`, SHW-09, never in the show) the sound
  output (*System default* or a named device) and an offset of −500 to +500 ms between light and sound, for a slow PA or
  Bluetooth. When a named device goes, the song is silent with a warning and comes back with the device; it never jumps
  to the laptop's speakers by itself. The position keeps counting. Tests `tml_18_…`.
- **TML-19** **The waveform.** `timeline.waveform {media}` answers the asker with 100 peaks a second (fewer above
  20 minutes: at most 120,000), made once per file
  by the helper on a worker and kept in this Mac's cache folder, so Mac 2 sees it too. Tests `tml_19_…`.

### Recording live (engine)
- **TML-20** **Record.** Record arms a timeline; it records while it runs, on either clock. What the operator does on
  other playbacks lands on their tracks, which are made as needed: Go, Back and Go to cue as *go to that cue*; Release
  as *off*; a fader or Flash as a clip. Cues that links start by themselves are not written down, as the link will do
  it again. Not recorded, with one notice the first time: the programmer, palettes, masters, Grand Master, blackout and
  Swop. *Borrowed:* Titan, MagicQ. Tests `tml_20_…`.
- **TML-21** **A fader ride stays editable.** Points are thinned when the fader stops or the clip ends: a straight line
  within 2 % replaces what lies between. Playing it back gives the ridden levels within 2 %. *Borrowed:* Titan's *Auto
  Simplify*. Tests `tml_21_…`.
- **TML-22** **Pass after pass.** While recording, what is on the timeline plays along. A track you touch is yours from
  that moment until recording stops: its old events in that stretch go; untouched tracks stay. So one pass does the
  cues, the next the faders. One pass is one undo step ("Record Opening"). It reaches the show as it is played, so the
  autosave (SHW-11) has it after a crash. Recording ends with Record, Stop, Release, a jump or the end. Tests `tml_22_…`.

### LTC (protocols, daemon and helper)
- **TML-23** **Reading LTC.** A pure decoder in `cmdmx-protocols` takes sound samples at any rate from 44.1 to 192 kHz and gives
  time, frame rate, direction and the moment each frame began. Rates: 23.976, 24, 25, 29.97 (drop and non-drop) and 30.
  *Auto* finds 24, 25 and 30 by where the frame number starts over (until the first second has passed, by speed) and
  29.97 drop by its flag. 23.976 and 29.97 non-drop look the same as 24 and 30 running 0.1 % slow, so those two are set
  by hand; *Auto* reads them as 24 and 30, which is a quarter of a second off after four minutes. It reads levels from −40 to 0 dBFS, either polarity, and speeds from half to double.
  Noise, speech or music give no frame. No input can make it panic. No new dependency. Tests `tml_23_…` against a
  generated signal at every rate, with noise, varispeed, reversed, cut off and random samples.
- **TML-24** **The input.** This Mac keeps the LTC input: device, channel, rate (*Auto*), run-on time and **Follow**.
  The sound helper takes in that one channel only while Follow is on or the settings are open, and passes samples on to the
  daemon; nothing is stored or sent elsewhere. Level, the incoming time, rate and state (*no signal*, *locked*, *running
  on*, *holding*, *reverse*) are live state. A missing device is one warning and it is taken up again when it returns.
  Tests `tml_24_…` with a fake helper.
- **TML-25** **Follow.** With Follow on, the timeline whose stretch (`timecode_start` and its length) holds the incoming
  time plays at that place; when two do, the one that starts last. So with an hour per song the right song comes by
  itself. Outside every stretch the running one ends as TML-12. The position is the LTC frame's start plus the time since
  (so not one frame late), plus TML-18's offset. Its song is not played: the sender has the music. Play, pause and seek
  are refused ("Following LTC: turn Follow off to run it here"); Follow off leaves the timeline paused where it was, and Release
  turns Follow off too. A manual hand works as TML-10. Tests `tml_25_…`.
- **TML-26** **Lost, back, jumping, backwards.**
  - The clock counts after 3 frames in a row that fit.
  - Without frames it runs on for the **run-on time** (0–10 s, default 1 s) at the last speed, then holds: position
    still, light as it is, one warning ("LTC lost at 01:02:03:04, holding"). A stop at the sender looks the same.
  - Back within the run-on time it just carries on; back later it jumps to the new time (TML-09), with a notice.
  - One odd frame is ignored; 2 in a row that fit each other elsewhere are a jump.
  - Reversed or standing code holds the position until it runs forwards again.
  *Borrowed:* grandMA3 *After Roll*, QLab, Eos *Resync Frames*. Tests `tml_26_…`, one per line.
- **TML-27** **After a restart.** Nothing starts by itself on the internal clock: a restarted engine never begins
  playing music. Follow is kept, so with LTC running the light is back at the right place once the engine is up. Tests
  `tml_27_…`.

### The Timeline window (app)
- **TML-28** **One window.** *Timeline* (the side column's softkey in place of the greyed *Timecode*, the Window menu and
  ⇧⌘T) opens a window, and *New timeline* in it makes one on the next free handle. From top to bottom:
  - the timelines in handle order as a strip, transport buttons (to start, Play/Pause, Stop, Record, Release), the position as
    mm:ss.t or as LTC, and the clock: *Internal* or *LTC* with its state in words and colour;
  - a ruler in time or beats, the markers, the waveform;
  - the tracks, each with its name, mute and the clips; cue events as flags with number and legend;
  - below, a zoomed-out bar of the whole song.
  A panel on the right holds what can be dropped: Looks, Cue lists, Palettes, with a find field. Colours are those of the
  objects (PBK-33); state colours as UI-03. The window reopens where it was, per Mac (LNK-08).
- **TML-29** **Dropping.** A look dropped on an empty place makes a track and a clip of 4 beats, or 4 s without a grid; a
  cue makes a cue event; a whole list its cues 4 s apart; a palette on a preset track a clip; a palette on an empty
  place makes a preset track for the selected group, else asks which. A sound file sets the song. Every drop is one undo
  step.
- **TML-30** **Editing by hand.** Click, ⇧-click and a box select; drag moves, an edge changes the start or end, points
  can be added, dragged and removed; copy, paste at the playhead, duplicate and delete. Drags snap to beats, markers,
  the playhead and other clips; ⌥ lets go of the snap. Arrow keys nudge 10 ms, with ⇧ a beat or 1 s. *Set beats*: type a
  BPM or tap along. **M** drops a marker while the song plays. Pinch or ⌘-scroll zooms. The app sends what was done; the
  engine decides what it means.
- **TML-31** **The table.** A switch turns the tracks into a table: time, track, what, level, length, with every value
  typed. It is the same data, sorted by time, the exact way to edit and the one that works with the keyboard and
  VoiceOver. *Borrowed:* Titan, grandMA3.
- **TML-32** **For everyone.** Every clip, flag and button has a spoken name ("Blue wash, 1 minute 12, 8 seconds"), no
  state is shown by colour alone, and everything a drag does can be done in the table. With Reduce Motion the view turns
  a page at a time instead of scrolling. Space stays Go in this window too, so no key changes its meaning with the
  window in front; with a timeline picked in the window, that timeline is the connected one (CUE-26).
- **TML-33** **Sound and timecode settings.** Settings gets *Sound & timecode*: the output with a test tone, the offset,
  the LTC input with channel, rate, run-on time, Follow, a level meter and the time coming in. Without permission it
  says so with a button to System Settings. On Mac 2 it shows and sets Mac 1's devices, and says so.
- **TML-34** **The CPU stays low.** The playhead, time and meter are drawn outside SwiftUI (UI-71) from a position sent
  at most 10 times a second. `scripts/app-cpu.sh --timeline`: a 5-minute song with 20 tracks and 500 clips plays within
  15 %, and idle within 5 %, with the window open (UI-70). The sound helper uses at most 5 %. In the engine a tick with
  a timeline at TML-02's limits costs at most 2 ms more, and a jump there at most 10 ms, in a release build.

### On the wire, and the rest of the console
- **TML-35** **On the wire** (IPC-78). A timeline's playback entry carries `timeline`; `timeline.create`, `.set` (length,
  song, start, grid, end), `.track`, `.put`, `.remove`, `.move` and `.markers` are edits and undo steps, a drag one step
  (UNDO-05); `.play`, `.pause`, `.stop`, `.seek`, `.mute` and `.record` are live; `timecode.set` is neutral and kept per
  Mac. Deltas: `timeline_position` (id, position, running, recording, clock) at most 10 a second, and `timecode` (devices,
  settings, level, state). The lock refuses them all as IPC-50 says; a running timeline goes on. The assistant may build a
  timeline but `timecode.set` is refused, as `output.*` (amends AST-06). `v` stays 1. Tests `ipc_78_…`.
- **TML-36** **A second Mac and Easy.** On Mac 2 everything works as on Mac 1; the sound comes out of Mac 1, and the
  window says so. A `list` tile (EZY-07) may hold a timeline: Go plays, Back goes to the start, and it shows the name and
  "1:23 of 3:45". In a volunteer's Easy nothing else of it can be reached. Tests `tml_36_…`.
- **TML-37** **Permission and signing** (amends REL-17, REL-18). macOS counts LTC as the microphone. The app's
  `Info.plist` gets `NSMicrophoneUsageDescription` = "CMDMX listens to LTC timecode on the sound input you choose."; the
  app, and the helper if it turns out to need it, are signed with one entitlement, `com.apple.security.device.audio-input`,
  and `check-dmg.sh` checks both. macOS asks when an LTC input is first switched on, never at launch or for playing a song.
  Refused: the state is *no permission*, nothing else suffers. The build starts by trying this on a signed app: who is
  asked, what a refusal gives, and whether input survives an app that crashed (the engine then has no parent, REL-11).
  Without the answer "it does", the app shows "Restart CMDMX to receive LTC".
- **TML-38** **The manual and the runs.** A page *Timeline* after *Cue lists*: a song in ten steps, recording with Go,
  presets, what happens after a jump, LTC from a DAW with an hour per song, the permission, what to check before a show.
  The introduction's "not yet" goes. `tests/manual/timeline.md` on Art-Net, Claude driving, with a click track of our own
  so light and sound can be compared; `tests/hardware/ltc.md` (gate 3): LTC from Ableton or a DAW through a cable into a
  sound interface, pulled out and put back, two songs an hour apart, and 30 minutes without drift by ear and eye.

## Out of scope (later)
MIDI timecode and Art-Net timecode in; sending LTC; following a beat (Ableton Link or MIDI clock, IDEA-16); finding the
beat in a song by itself; importing markers from a DAW (CSV); a playlist that runs songs one after another; wait-for-go
on a timeline; recording palettes and the programmer; masters on a track; loops within a song; chase steps and effects
in phase after a jump; several timelines at once; sound with more than a stereo pair; video on the timeline (a zone's
Intensity can be on a preset track, its position in the film does not follow).

## Owner decisions (P2-20, 2026-12-16: "Akkoord, alle", every recommendation accepted)
1. **Your hand wins** (TML-10): you touch something the timeline plays, and it lets go until its next block or cue.
   *Recommended.* Not chosen: the timeline always wins, or it lets go until you give it back (safe, but easily forgotten).
2. **After a jump the light is right at once** (TML-09), without a fade, also while you drag through a paused song.
   *Recommended.* Not chosen: nothing until the next event, as several consoles do.
3. **At the end the last look stays** (TML-12) until you release or start the next song; per timeline it can release or
   loop. *Recommended.*
4. **LTC gone: run on for 1 second, then hold** (TML-26), adjustable from 0 to 10. *Recommended*: long enough for a bad
   cable, short enough that no cue follows when the band stops.
5. **LTC picks the song** (TML-25): each timeline has a start time, and the incoming time chooses. *Recommended.* Not
   chosen: the operator picks the timeline by hand.
6. **Recording replaces what you touch** (TML-22): a track you touch is yours until you stop, the others stay.
   *Recommended.* Not chosen: adding to what was there, which doubles cues on a second try.
7. **No sound is better than the wrong speaker** (TML-18): when the interface drops out, the song is silent and the
   lights run on. *Recommended.* Not chosen: switching to the Mac's speakers.
8. **One timeline at a time** (TML-11). *Recommended*: one song plays at a time, and everything else of the console runs
   beside it. Several at once can come later.
9. **The microphone permission** (TML-37): needed for LTC, asked only when you switch it on; the released app gets its first
   entitlement for it. *Recommended*: macOS has no other way.
10. **The order:** first a complete timeline on our own player (TLB-01..06), then LTC (TLB-07..09). *Recommended*: a show
    can be made at home without hardware, and LTC then only adds a clock. LTC can go ahead of recording and presets if
    you need it sooner.

## Builds (P2-20)
- **TLB-01** alone (L): core, show and daemon: the kind, tracks of looks and lists, the internal clock, transport, jumps,
  hands, the end, the Go block, the schema and the wire.
- **TLB-02** alone (L): sound files, the sound helper, the song as the clock, loss, output and offset, the waveform.
- **TLB-03** alone (L): the app: the Timeline window with dropping, editing, the table and the sound part of the settings.
- **TLB-04** alone (M): recording live, across the layers.
- **TLB-05 + TLB-06** (M and S): preset tracks across the layers, then Easy, the manual and the run on the finished
  timeline.
- **TLB-07 + TLB-08 + TLB-09** (S, M and S): the LTC decoder; the permission, input, Follow and loss; the settings, the
  manual and the gate 3 checklist. Needs TLB-03.
