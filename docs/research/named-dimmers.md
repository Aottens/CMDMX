# Intensity channels and combined dimmer/strobe channels: field research
Read 2026-12-16; for the CMDMX spec author (named dimmers / grand master scope). About 24 fetches and
searches.
Own words. "Not said" = the source I read is silent; "not checked" = I never reached it. No product was tested hands-on.

## Avolites Titan
- Does: the forum (Avolites staff) says only the attribute whose ID is "Dimmer" is HTP and drives dimmer shapes. A
  second
  "Master Dimmer" attribute is LTP. Glossary: HTP is "nearly always Intensity", LTP the rest.
- Built: one attribute per channel in the personality; shutter is its own attribute with ranges (Closed 0-7, Open 8-15,
  Strobe % 16-131, random strobe 240-247 in a library personality).
- Good: a single, clear HTP rule. Bad: a master dimmer on a second channel silently turns LTP.
- Not said: grand master / submaster scope; how Personality Builder models dimmer+strobe on one channel. Not checked:
  the Personality Builder guide itself, only the public personality library.
- Links: https://forum.avolites.com/viewtopic.php?p=20153 , https://manual.avolites.com/docs/glossary

## grandMA3
- Does: grand master "adjusts dimmer values" (help page, snippet only); a grouping fixture's dimmer is inherited by
  children.
- Built: fixture type -> DMX mode -> DMX channel -> logical attribute; channel sets are named values (dimmers often have
  Open/Closed = 100/0 %). The tooling follows GDTF (below).
- Not said: whether the grand master touches a Shutter attribute, how ModeMaster is edited, how a Dimmer+Strobe channel
  reacts to masters. Page for grand master returned 404. Not checked: fixture type editor pages, executor master rules.
- Links: https://help2.malighting.com/Page/grandMA3/ws_ui_grand_master/en/1.0 ,
  https://help.malighting.com/grandMA3/2.0/HTML/ft_insert_dmx.html

## ChamSys MagicQ
- Does: attributes grouped in Intensity, Position, Colour, Beam. Docs fetch was redirected away; nothing read on
  masters.
- Built (user advice, 2012 forum, from memory): for a closed/dimmer/strobe/open channel, cap the shutter channel's max
  value in the patch view (e.g. 134) so the intensity fader never enters the strobe range.
- Bad: that is a workaround, not a model; the forum poster was unsure of the current version.
- Not said / not checked: the Head Editor "split" dimmer/shutter feature, grand master and playback fader on such a
  channel.
- Links: https://www.blue-room.org.uk/topic/54292-another-magicq-question/ ,
  https://docs.chamsys.co.uk/mq-stadium-console-qs/controlling-heads/controlling_heads.html

## ETC Eos
- Does: Eos manual (via search snippets) has four parameter categories (Intensity, Focus, Color, Beam); HTP applies
  only to
  intensity. Intensity "masters" RGB emitters even on LED fixtures without a dimmer channel. Sub master mode:
  Proportional
  (all parameters) or Intensity only.
- Built: not read for Eos. The one FAQ I read is about the older Congo: combined dimmer+strobe is awkward; advice is to
  type values, avoid the level wheel, and name the shared parameter Strobe with a text range table.
- Good: explicit submaster mode switch. Bad (Congo): no model for the shared channel.
- Not said / not checked: Eos fixture editor range tables for a shared channel, grand master and blackout on it.
- Links: https://support.etcconnect.com/ETC/FAQ/Working_with_Fixtures_that_Share_Multiple_Parameters_on_One_DMX_Channel ,
  https://support.etcconnect.com/ETC/Consoles/Eos_Family/Software_and_Programming/Color_Fades_or_non-intensity_parameters_shift_when_fading_submaster

## Obsidian Onyx
- Does: manual notes some fixtures carry strobe on the control channel; "range lock" keeps the encoder inside strobe.
  Forum: a fixture strobing at Intensity 100 % is blamed on the wrong DMX mode, or a shutter recorded into a submaster.
- Built: fixture library editor with slots (shutter among them); detail not read.
- Not said: which parameter the grand master scales, how Dimmer+Strobe on one channel is modelled. Not checked: editor
  page.
- Links: https://support.obsidiancontrol.com/Content/Onyx_Manual/Patch/Fixture_Library_Editor.htm ,
  https://support.obsidiancontrol.com/Content/Onyx_Manual/Programming/Manipulating_Fixtures/Fixture_Parameter_Window/Attribute_Options.htm

## Lightkey
- Does: has a built-in fixture editor; specs list shutter/strobe modes as separate controls.
- Not said / not checked: nothing found on how capability ranges, intensity or the grand master relate. The help page
  /en/help/fx-profiles returned 404; the user guide PDF was not opened. Treat Lightkey as unknown.
- Link: https://lightkeyapp.com/en/specs

## QLC+
- Facts (source, universe.cpp): each channel gets a mask; Intensity group => HTP + Intensity bit, any other group =>
  LTP.
  The grand master in "Intensity" mode scales only channels with the Intensity bit; in "All channels" mode everything.
  Value mode Limit caps at the master value; the other path scales by a fraction (rounded). Order: pre-GM value,
  grand master, modifiers, passthrough. A forced HTP/LTP can be given per channel without changing the group.
- Docs: Intensity type = dimmer / master dimmer; Shutter type = shutter, strobe, iris (LTP). Default GM affects
  Intensity
  and primary colour channels. Capability ranges per channel; a preset is for single-function channels.
- Bad: a combined channel is either Intensity (GM scales it, so strobe range gets crossed and flickers) or Shutter (GM
  ignores it). The forum has no clean fix: virtual intensity copy via loopback or channel modifier, untested.
- Links: https://github.com/mcallegari/qlcplus/blob/master/engine/src/universe.cpp ,
  https://www.qlcplus.org/docs/html_en_EN/fixturedefinitioneditor.html , https://forum.qlcplus.org/viewtopic.php?p=66059

## GDTF (DIN SPEC 15800) and Open Fixture Library
- GDTF: a DMX channel holds one or more logical channels; they are mutually exclusive in time (spec text read). A
  logical
  channel has one attribute and any number of channel functions over DMX ranges. Master = None/Grand/Group says whether
  its functions follow a grand or group master. ModeMaster/ModeFrom/ModeTo make a function depend on another channel's
  range.
- GDTF Share how-to for Dimmer 0-139 + strobe 140-255 on one channel: two logical channels, one with a NoFeature
  function
  over the other's range. Dimmer and Strobe stay separate attributes.
- Not said: how a console must treat the Master flag at run time. Not checked: Annex attribute list.
- OFL: the search found no evidence either way on Intensity plus ShutterStrobe capabilities in one channel. Not checked
  the schema. QLC+ docs show one channel with several ranges.
- Links: https://github.com/mvrdevelopment/spec/blob/main/gdtf-spec.md ,
  https://gdtf-share.com/help/users/gdtf_howto/handle_split_channels/index.html

## What to borrow
- QLC+: keep an explicit per-channel "is intensity" flag (HTP, scaled by masters), set by the profile, not guessed by
  name.
- GDTF: model the shared channel as two attributes (Dimmer, Strobe) on one DMX channel with disjoint ranges; the other
  range is "no function". Do not invent a virtual channel.
- QLC+ forum (warning): if the intensity range is scaled by the grand master, the output must stay inside the dimmer
  range (e.g. 8-134), never cross into strobe; scale within the range, not across the raw byte.
- Titan: one clear HTP rule; avoid a second "master dimmer" attribute becoming LTP by accident.
- Eos: a master mode switch (proportional vs intensity only) is a cheap, explicit option for submasters.
