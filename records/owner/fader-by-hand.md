# A fader moved by hand over a look of lower priority

Kind: decide
Answer: the light glides with the fader between the look below and the look itself, up and down (owner, 2026-12-29)

A look of high priority stands over a look that is lit. A Release glides back (FIX-283), but its fader still dims the lamps to 0 and at 0
the look below is back at once; with no fade in, opening the fader a little drops them from the look below to almost 0.
Not chosen: keep that, or make it an option per look. It is not for 0.15.0 but goes with the theme playing live. Built as FIX-286.

What other desks do, from their manuals (read 2026-12-29); none describes a higher over a lower priority:
- grandMA3 has both, *Soft LTP* on (the master is a crossfader) or off (it dims, then jumps at Off), for sequences of one priority:
  https://help.malighting.com/grandMA3/2.2/HTML/cue_playback.html
- Eos has both, a proportional submaster (at 0 back to what was below) and an intensity master (dims towards 0):
  https://www.etcconnect.com/webdocs/Controls/IonOnlineHelp/en-us/Content/21_Submasters/Submaster_Properties.htm
- Hog 4 and Titan: the fader scales the intensity; what the look below does meanwhile is not said. MagicQ's manual could not be read.
