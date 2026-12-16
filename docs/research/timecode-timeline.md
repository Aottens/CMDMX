# Research: timecode shows and timelines in other products (2026-12-16, P2-20)

Input for IDEA-05 (`specs/modules/timeline.md`). Three research agents (RSC-04) read vendors' online manuals, release
notes and, to fill gaps, forums on 2026-12-16, every link below on that date. *Not documented* means the pages read are
silent; *not checked* means no page was reached; **forum** marks a user's word, not the maker's. Pages were read through
a summarising fetch, so fine detail may be missing. Questions for every product: what a timeline holds, its clocks, its
audio, recording live, editing, what a jump does, what loss of signal does, the operator's hand, several songs.

## Summary
- **Two models.** Either times on the cues of one cue list (Onyx, MagicQ's stacks, Eos's event lists), or an object of
  its own with tracks that fire other playbacks (Titan, grandMA3, QLC+). The second is what people edit by dragging.
- **References, not copies**, is the default wherever there is an object of its own (Titan, grandMA3, QLC+, Eos).
- **Playing the song itself with its waveform** is found in MagicQ and QLC+ only. Titan and grandMA3 users bring time
  from a DAW; Titan imports markers from Reaper. Lightkey has no timeline: its clips live on Ableton Live's.
- **Live recording** records console actions: Go, flash, fader moves (Titan, grandMA3, MagicQ); Eos and Onyx store the
  time of a Go. None documents recording palettes; Titan says it does not.
- **The state after a jump is the weak spot.** grandMA3 has a switch to assert earlier events, Onyx's Follow runs to the
  last cue for the time, Titan warns that starting halfway can look different. Nobody promises more.
- **Loss of signal** is one number: run on for so long, then stop or hold. grandMA3 *After Roll*, MagicQ *continue
  frames*, QLab 0–2 s, Pro Tools up to 120 frames. No maker's default was found. A jam-sync option (run on for ever)
  exists in DAWs.
- **Reverse and jumping code** is hardly documented anywhere.
- **Several songs**: one object per song, each with its own start time or offset; "an hour per song" is custom.

## The comparison set (RSC-03)

### Avolites Titan (manual 19)
Sources: [Timelines](https://manual.avolites.com/docs/timelines),
[creating](https://manual.avolites.com/docs/timelines/creating-a-timeline),
[running and editing](https://manual.avolites.com/docs/timelines/running-and-editing-timelines),
[options](https://manual.avolites.com/docs/timelines/timeline-options),
[cue list to timecode](https://manual.avolites.com/docs/cue-lists/cue-list-timing#running-a-cue-list-to-timecode),
[user settings](https://manual.avolites.com/docs/system-settings/user-settings).
- **What:** a playback type of its own on a handle. Tracks with a row per playback hold triggers: set level, go to cue,
  flash, timed flash, swop, preload, marker, wait for go. Playbacks are linked by default, copied on request.
- **Clocks:** internal, MIDI, clock, SMPTE, chosen per timeline; a Link button lets it run free. Offset, start time and
  duration per timeline. Frame rates, pre-roll: not documented. **Audio:** no player found; markers imported from an
  audio editor.
- **Recording:** select a track, Record, then Play; repeat on the same timeline. Fader and button actions are recorded;
  palettes and masters are not. *Auto Simplify* (on) thins fader moves to a few points.
- **Editing:** time, level and fade by wheel on the selected triggers; snap to triggers, markers or the cursor; an
  overview bar; a table view of the same triggers.
- **Jump:** starting halfway can look different because earlier triggers did not run. **Loss:** not documented for
  timelines. **Hand:** the fader scales intensity and can go to 100 % by itself in range; kill out of range; release
  settings of its own.
- **Good:** one editing model with tracks and a table. **Bad:** no seek state, no song on screen.

### MA grandMA3 (help 2.4, 2.5)
Sources: [timecode](https://help.malighting.com/grandMA3/2.4/HTML/timecode.html),
[slots](https://help.malighting.com/grandMA3/2.4/HTML/timecode_slots.html),
[settings](https://help.malighting.com/grandMA3/2.4/HTML/timecode_settings.html),
[create](https://help.malighting.com/grandMA3/2.4/HTML/timecode_create.html),
[events](https://help.malighting.com/grandMA3/2.4/HTML/timecode_events.html),
[viewer](https://help.malighting.com/grandMA3/2.5/HTML/timecode_viewer.html).
- **What:** timecode shows in a pool; track groups, tracks, time ranges, events. A track targets one object (sequence,
  preset, sound, master). Fader moves are subtracks.
- **Clocks:** 16 slots, each fed by LTC, MIDI, Art-Net timecode or itself; a show picks a slot and has an offset. *Pre
  Roll*: how long a signal must be there before it counts. **Audio:** not documented on the pages read.
- **Recording:** Record while the show runs; a track's *Rec* can be off; Go is stored as Go+ or Goto; manual events only,
  or all. **Editing:** text, timeline or both; move, resize, copy; markers; cursor by encoder or typing.
- **Jump:** *Assert Previous Events* yes or no. **Loss:** *After Roll* runs on for a set time, *Auto Stop* stops;
  defaults, return and reverse not documented. **Hand:** per-track *Play* off; *Switch Off* chooses playbacks off or kept
  at the end. **Songs:** one show each, with its own offset; time outside its range is ignored.
- **Good:** the deepest model. **Bad:** much behaviour is a setting without a stated default.

### ChamSys MagicQ (manual 1.9.9)
Sources: [timeline](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/timeline.html),
[timecode](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/timecode.html),
[cue stacks](https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/cue_stacks.html).
- **What:** no separate object: a cue stack with times, up to ten *TC Tracks* of recorded buttons and faders, markers
  and one audio file; the Timeline window edits it.
- **Clocks:** LTC, MIDI, Art-Net, Winamp, a simulator, or internal at 100 frames/s; 24, 25, 30 and drop. It can send
  timecode. **Audio:** plays the file on the console, scrubs with the time, shows the waveform (cached in the show
  folder); WAV, OGG, FLAC, ALAC, MP3, AAC.
- **Recording:** *Record new TC Track* (flash, Go, faders); *Learn Timing* writes Go times into cues. **Editing:** drag
  on beats, cues and tracks; row lock; beat grid by BPM; loop points; import from CSV.
- **Jump:** not documented on the pages read. **Loss:** *continue frames* runs on, then freezes until the signal is
  back; default not documented. **Hand:** a normal playback; a cue can ignore timecode. **Songs:** a stack each.
- **Good:** song, waveform and tracks in one place. **Bad:** spread over three windows and the stack's options.

### ETC Eos
Source: [Show Control guide, rev. C, 2017](https://media.musson.com/mti/docs/e/o/eosfamily_showcontrol_userguide_revc.pdf).
Newer online help was not reachable.
- **What:** event lists of times, each firing a cue, submaster or macro. No tracks, no fader moves, no drawing.
- **Clocks:** SMPTE or MIDI at 24, 25 or 30, set by hand; internal and external can both be on. *Resync Frames* (1–30,
  default 2) must agree before the clock runs. **Audio:** none found.
- **Recording:** *Learn* makes an event at each cue, bump or macro. **Editing:** typed times, ranges shifted by a typed
  amount. **Jump, reverse:** not documented. **Loss:** events stop when external time stops. **Songs:** a list each.
- **Good:** the confirmation count, and colours for external, internal and no time.

### Obsidian Onyx
Sources: [timecode cuelist](https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Cues_and_Cuelists/Cuelist_Types/Timecode.htm),
[settings](https://support.obsidiancontrol.com/Content/Onyx_Manual/Menus/System_Settings/IO_Settings/Timecode_Settings.htm).
- **What:** a cue list type where each cue has a time or is manual. **Clocks:** internal, LTC, MIDI, Art-Net and others,
  one picked for the console, with an input level meter. **Audio:** not checked.
- **Recording:** *Learn Timing* stores the time of each main Go. **Editing:** typed times, add or subtract on a range.
- **Jump:** Follow advances to the last cue for the current time. **Loss:** not documented. **Hand:** Go runs ahead;
  when the time catches up, cues already run are not run again. **Songs:** a macro moves to the next list (**forum**,
  [thread](https://forum.obsidiancontrol.com/t/how-to-link-timecode-cuelists-automaticly/6643)).
- **Bad:** Follow has to be switched off and on now and then (**forum**,
  [thread](https://forum.obsidiancontrol.com/t/timecode-tc-follow-has-to-be-toggled-sometimes/8525)).

### Lightkey
Sources: [specs](https://lightkeyapp.com/en/specs), [release notes](https://lightkeyapp.com/en/releasenotes).
- **Does not have it:** no timeline, no timecode input, no audio player found. It has tap, MIDI clock, Ableton Link and
  OS2L for the beat. *Live Triggers* puts Lightkey cues as clips on Ableton Live's timeline (128 per page).
- **Good:** dragging a look onto the song is all there is to learn. **Bad:** it needs Ableton Live.

### QLC+ (4 and 5)
Sources: [Show Manager](https://docs.qlcplus.org/v4/show-manager); **forum**:
[external clocks](https://forum.qlcplus.org/viewtopic.php?p=58536),
[wishes for 5](https://forum.qlcplus.org/viewtopic.php?p=61960).
- **What:** a show with tracks holding chasers, effects, audio and video by reference. **Clocks:** internal only; ruler
  in time or BPM. External timecode has been asked for since 2019. **Audio:** plays files, waveform on request.
- **Recording:** none found. **Editing:** drag, snap to grid, lock, stretch, copy, mute and solo per track. Space pauses
  and leaves the lights on. **Jump, release at the end:** not documented. **Songs:** a show each.

## Strong in another field
- **QLab 5** ([timecode](https://qlab.app/docs/v5/networking/using-timecode/)): LTC on a chosen audio input channel or
  MTC; a freewheel time of 0–2 s; on stop, the started cues stop, pause or run on. No live marking.
- **SoundSwitch** ([hot keys](https://support.inmusicstore.com/en/support/solutions/articles/69000847406-soundswitch-hot-keys-track-pad-gestures)):
  a lighting script per track of a DJ set, snapped to the beat grid.
- **Logic Pro** ([sync settings](https://help.apple.com/logicpro/mac/10.1/en.lproj/lgcp7c04a41a.html)): runs on over
  dropouts or for ever (jam sync); a longer run-on makes it slower to stop. **Pro Tools**
  ([Sweetwater](https://www.sweetwater.com/sweetcare/articles/what-maximum-timecode-freewheel-allowed-by-pro-tools-connected/)):
  run on for at most 120 frames.
- **LG Lighting Smart 5**: `docs/research/smart5-console.md`.
- CuePoints, TimeCord, Lightjams, ENTTEC and LightFactory: no usable documentation found, not researched.

## Technical facts
Marked **(known)** where it is general knowledge without a source read.
- **LTC** ([overview](https://en.wikipedia.org/wiki/Linear_timecode)): 80 bits a frame, biphase mark, a sync word that
  also tells the direction, 24–30 frames a second, 960–2400 Hz. A frame is complete only at its last bit, so a reader is
  one frame late unless it adds one **(known)**. Drop frame skips numbers 00 and 01 each minute except every tenth
  **(known)**; 29.97 without the drop flag and 30 differ by 0.1 % only, so telling them apart takes a measurement.
- **Decoders:** [libltc](https://x42.github.io/libltc/) is C, LGPL-3.0. The Rust crate
  [timecode-tools](https://github.com/ShowBuildLaboratories/timecode-tools-rs) is MIT, two months old, three commits.
  `ltc` was last released in 2020. The format is small enough to decode ourselves.
- **Audio crates:** `cpal` (Apache-2.0), `coreaudio-rs` (MIT/Apache-2.0), `rodio` (MIT/Apache-2.0), `symphonia`
  (MPL-2.0). macOS plays WAV, AIFF, MP3, AAC, ALAC and FLAC without any of them **(known)**.
- **Microphone permission:** a hardened app needs the entitlement `com.apple.security.device.audio-input`
  ([Apple DTS](https://developer.apple.com/forums/thread/741303)) and `NSMicrophoneUsageDescription`. macOS judges the
  *responsible* process up the parent chain: a child of the app shares its grant, and loses it when its parent exits
  ([Apple DTS](https://developer.apple.com/forums/thread/805245)). Whether the helper needs the entitlement itself, and
  whether a refusal gives silence or an error: not documented. To be tried first in the build.
- **Audio engine:** a device change stops `AVAudioEngine` with a
  [notification](https://developer.apple.com/documentation/foundation/nsnotification/name-swift.struct/avaudioengineconfigurationchange);
  the position is gone by then, so it has to be kept apart
  ([list](https://lists.apple.com/archives/coreaudio-api/2019/Apr/msg00002.html)). The reported output latency is often 0
  on macOS (one Stack Overflow answer), so an offset set by ear is needed.
- **Sync tolerance:** ITU-R BT.1359 (television, from a search summary, not checked in the document) puts notice at
  about 45 ms with sound early and 125 ms with sound late. DMX at 40 Hz is 25 ms a frame. A sound card's clock drifts
  some 10–50 ppm against the computer's, up to 3 ms a minute **(known)**: the lights should follow the audio's own clock.

## What `timeline.md` takes from it
| Idea | From |
| --- | --- |
| A timeline is a playback on a handle; tracks point to playbacks; a table beside the drawing; thinned fader moves | Titan |
| Assert what came before after a jump, always, not as a switch | grandMA3, Onyx's Follow |
| Per-track mute; release or hold at the end; an own start time per song | grandMA3 |
| The song and its waveform in the console; record a pass with flash, Go and faders; a beat grid | MagicQ, QLC+, SoundSwitch |
| Run on briefly, then hold; a few good frames before the clock counts | grandMA3, MagicQ, QLab; Eos |
| Drag a look onto the song and see it as a block | Lightkey with Ableton, QLC+ |
