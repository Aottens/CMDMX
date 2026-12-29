# What the intensity does when one look takes over from another

For ENG-28..33 (FIX-270, 283, 286). The owner (2026-12-29): "voornamelijk ook hoe er wordt verwacht dat dit in lichttafels normaal gesproken
werkt". Read 2026-12-29 by three research agents, one round. **No manual describes a look of higher priority fading over a lower one
from start to end**; what is inferred or not found is marked. Certainty needs a test in the makers' own PC software (not done).

| | Who wins | Coming in | Letting go | Fader by hand |
|---|---|---|---|---|
| Avolites Titan | HTP; *Cross Fade HTP* lets a cue override others, by priority | *Fader Mode 3* fades all channels to the new cue; start not found | always fades, default 2 s; to the look below: not found. A forum user saw a jump | scales HTP; over a lit lower cue: not found |
| grandMA3 | priority, then latest; HTP optional | start not found | off time; target not found | *Soft LTP* on: crossfades old and new, both ways; off: dims, then jumps |
| ChamSys MagicQ | HTP, or *All chans controlled LTP* | fades between playbacks when fade times are set, else snaps | over the release time; shared channels depend on the others | *Soft LTP*: crossfades |
| ETC Eos | priority 1 to 10, then latest | start not found | back to the cue list or submaster behind it | *Proportional* sub at 0: back to what was; *Intensity Master*: scales |
| Hog 4 | priority, then latest | time to change "from their initial value" (what is on stage: inferred) | over the release time, to another playback or the default | not found |
| Obsidian Onyx | latest by default, priority 1 to 100 | not found | with *Stay alive* the list underneath takes over again | not found |
| Lightkey | priority, then latest; no HTP among cues | own fade-in; start not found | own fade-out | sets how far a cue acts (blend with what is below: inferred) |
| QLC+ | HTP, no priority | from the channel's level at that moment (source code) | to 0 under HTP | scales, HTP |

## How it is built
- QLC+ keeps a fade per channel per function and merges them each tick. It has fixed a dip to black between scenes (the old one left before
  the new one came) and levels that stayed on. So merging loose fades gives trouble there as well.

## What we take
- One look owns a lamp, by priority, and a fade goes from the light there is (all of them, as far as they say).
- The fader as a crossfader: grandMA3 and MagicQ *Soft LTP*, Eos *Proportional*. The owner's choice.
- Back to the look below over the release time: Eos, Hog 4, Onyx.
- Ours alone: one rule for all three, so an overlap needs no rule of its own.

## Good and bad
- Good: grandMA3, MagicQ and Eos say plainly what a fader does. Bad: it is an option per playback there, easy to have wrong in a show; no
  maker says what a second change during a fade does.

## Sources (2026-12-29)
Titan: https://manual.avolites.com/docs/cues/playback-options , https://manual.avolites.com/docs/cues/cue-playback ,
https://manual.avolites.com/docs/cues/cue-timing , forum https://forum.avolites.com/viewtopic.php?t=7426 .
grandMA3: https://help.malighting.com/grandMA3/2.2/HTML/cue_playback.html , `cue_sequence_settings.html` there.
MagicQ: https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/advanced_cue_stacks.html , `cue_stack_settings.html` there.
Eos: Cue List Properties and Releasing Content on https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/ ,
https://www.etcconnect.com/webdocs/Controls/IonOnlineHelp/en-us/Content/21_Submasters/Submaster_Properties.htm .
Hog 4: `sect-releasing.htm`, `sect-ltp.htm`, `sect-w_w_fade_timings.htm` on https://www.etcconnect.com/webdocs/Controls/HOG/HTML/en/ .
Onyx: https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Cues_and_Cuelists/Cuelist_Options/Cuelist_Options.htm .
Lightkey: the user guide, pages 181, 187, 205, 227 (https://lightkeyapp.com). QLC+: `genericfader.cpp`, `scene.cpp`, `universe.cpp` in
https://github.com/mcallegari/qlcplus/tree/master/engine/src , forum https://forum.qlcplus.org/viewtopic.php?p=31449 .
Not read: Titan V11 release notes (PDF without text), the makers' PC software.
