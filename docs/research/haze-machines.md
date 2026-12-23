# Hazers and smoke machines: field research
Read 2026-12-23 for IDEA-94 (`specs/modules/fixture-library.md` LIB-52..56). Three research subagents, one round. Own words. "Search only" = seen in a
search summary, the page itself was not read. "Opinion" = a forum user. No product was tested hands-on.

**In short.** No product has a rule for haze of its own: it follows the channel's type. As a dimmer the fader, the Grand Master and blackout reach it; as
any other value they do not. Eos, Onyx, MagicQ and Lightkey can exempt something from the masters, for lights and machines alike.

## Avolites Titan
- Only the attribute "Dimmer" is HTP. On an Antari F-5 haze behaved as a dimmer and the fan as LTP, so the fan ran on after a release; the advice was to
  patch both as dimmers, use fader mode 2, or release the fan's group. Opinion: https://forum.avolites.com/viewtopic.php?t=3879
- A killed playback leaves its LTP values; a release gives them back to the playback before it. Manual:
  https://manual.avolites.com/docs/cues/cue-playback
- An exemption from the Grand Master: not found. Haze in the manual: not found.
- Good: one clear rule. Bad: the fan stays behind.

## ChamSys MagicQ
- Grand Master and DBO act on HTP only. Manual: https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/playback.html
- A cue stack can ignore the masters; the manual is said to name smoke machines as a use (search only). How hazer heads are patched: not found.
- Good: the exemption sits on the playback that needs it. Bad: another playback with the same machine is not exempt.

## Obsidian Onyx
- A fixture can be excluded from the Grand Master in Patch, fader and Blackout alike; the example is house lights. Manual:
  https://support.obsidiancontrol.com/Content/Onyx_Manual/Patch/Advanced_Exclude_and_Rotate_Options.htm
- Advice of its library support: haze and fan on two faders of their own. https://forum.obsidiancontrol.com/t/hazer-help/6578
- Good: one switch per fixture, for any fixture. Fader at 0: not found.

## ETC Eos
- "GM Exempt" in patch keeps a channel's intensity out of the Grand Master, blackout and Rem Dim. Manual:
  https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/06_Patch/Patch_Attributes.htm
- An inhibitive submaster limits what others give. Users patch haze and fan as two dimmers, choose GM Exempt for each, and keep haze back with such
  a submaster in rehearsal. Opinion: https://community.etcconnect.com/control_consoles/eos-family-consoles/f/eos-family/35350/ (read for IDEA-94 on
  2026-12-22; it refused the page on 2026-12-23)
- Good: the exemption and the hold-back are both general tools. Bad: nothing tells you to patch it so.

## grandMA3
- Haze is a Control attribute, so a group master passes it by; users patch it as a dimmer, or hold it with a high-priority sequence at 0. Opinion:
  https://forum.malighting.com/forum/thread/8246-fog-inhibitor/ and /5776-hazer-in-grandma3/
- "Master React" (Grand, Group or None) per fixture type or in patch. Opinion:
  https://forum.malighting.com/forum/thread/68449-four-fixtures-not-reacting-to-grandmaster-master-react-in-patch-not-touched/
- The manual refused fetching; haze with a fader at 0: not found.

## Lightkey
- A Fog property and a Fog Machine type; fixtures can be kept out of the Master since 3.2. https://lightkeyapp.com/en/releasenotes
- Whether the Master or blackout reaches Fog: not checked (the guide was too large to open).

## QLC+
- No preset for haze; the fixture's file says whether it counts as intensity, and the Grand Master acts on intensity by default (search only:
  http://www.qlcplus.org/forum/viewtopic.php?t=10390). A user keeps the fan an intensity too, so that it stops with the machine:
  https://www.qlcplus.org/forum/viewtopic.php?t=15229
- Its set, counted for this file (1781 files, of 2026-12): 58 of type Smoke or Hazer. By name the haze channel is found in 56; the two others are the ADJ
  Fog Storm (only times) and the MagicFX Eco2Jet (a CO2 jet); by mode 75 of 79. Of the 56, 27 have it under Intensity or Shutter, 7 as a dimmer, 22 under
  Effect or Maintenance. So in CMDMX 49 come in as LTP. 20 have a fan or blower of their own.

## GDTF
- `Fog(n)`, `Haze(n)`, `Fan(n)` and `Blower(n)` have the feature Control. https://raw.githubusercontent.com/mvrdevelopment/spec/main/gdtf-spec.md

## The makers
- **Look Solutions Unique 2.1:** pump and fan apart; a thick haze is much pump and little fan. It cools down by itself while it has mains.
  https://rental-supplier.nl/wp-content/uploads/2024/11/bed_unique21_1e_AV-Supplier.pdf
- **Stairville Hz-200:** haze and fan, 0–100 % each; no rule that ties the fan to the haze.
  https://images.static-thomann.de/pics/atg/atgdata/document/manual/326263_c_326263_v7_en_online.pdf
- **MDG ATMe:** channel 1 the unit on or off, 2 the output from its minimum up, 3 haze on or off, so 0 on channel 2 is not off.
  https://www.castinfo.de/downloaditem/a/t/atme-quick-start-rev-ba.pdf
- Several Martin machines (from the QLC+ set) prime above byte 220, and a fan at 245 and up shuts the machine down.
- Antari HZ-500 and Hazebase: not found.
