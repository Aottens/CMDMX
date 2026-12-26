# How others let an effect darken what another playback lights

For IDEA-100. The owner (2026-12-26): a look runs at full on fader 1 and an effect on another fader that only adds does
not show on it, "dus je moet ook negatief kunnen". Read 2026-12-26 by three research agents, one round. *Forum*, *blog*
and *snippet* (a search result, page not opened) mark weaker sources; what no source said is marked.

## Ours, 0.14.0
Tried on the engine 2026-12-26 with a throwaway scenario (since removed): a look at 100 % on fader 1, a `Sine` on Dimmer
of size 100 % at full on fader 2, over one lamp the look lights and one it does not.

| Effect on fader 2 | The lit lamp runs | The dark lamp runs |
|---|---|---|
| `Absolute` (the default for a dimmer effect) | 100 to 100 %: nothing shows | 0 to 100 % |
| `Absolute`, blend *Multiply* | the same: the blend has no effect there (FX-91) | 0 to 100 % |
| `Relative` | 100 down to 50 %: half the wave is cut off | 0 to 50 %: it lights up |

So a relative effect does darken a full look today, by at most half its size, but it also lights lamps that should stay
dark. That is easily too weak to notice: a relative wave of size 60 % runs from 55 to 100 % with a flat top over a look at
85 % (run as well). In the programmer *Multiply* does dim a running look; recorded on a fader the same effect no longer does.

## The others
| Product | How | The fader | Several at once | Letting go |
|---|---|---|---|---|
| Titan (S1, S2, S3) | relative shapes work around the base value; a subtract-only shape needs an edited shapes file (*forum*, 2010, S4); or *Cross Fade HTP*, where a playback's levels take over from other HTP sources | *Shape Size: Fader* runs the size from 0 | shapes on one fixture combine | release time and mask on a kill; for a dip not stated |
| MagicQ (S5, S6, S7) | an add mode per effect: Normal, Plus, Minus (never above the base), Abs; another playback's intensity only with the setting *Intensity (HTP) FX Can Add,Subtract* (the page gives No as its default) | *Fader controls FX size*: nothing at 0 % | one effect per channel, the last touched | release time per stack; for the dip not stated |
| grandMA3 (S8, S9) | a relative layer beside the absolute one; a negative relative dimmer lowers what is there (*forum*) | not stated | not stated | not checked |
| Eos (S10) | a relative effect on an effect submaster, the wave moved below the axis; dark channels stay dark | the size, from 0 | not stated | fades by size over an exit time, or stops at once |
| Onyx (S11, S12) | sine-under modes swing down only; an *Override* list crossfades from no control to full with its fader; inhibitive submasters scale down (no effect) | Override: nothing at 0 % | lowest inhibitive wins; latest Override wins | *Fade Out first*; length not stated |
| QLC+ (S13) | HTP only; blend modes *Mask* and *Subtract* between matrices (*forum*, order matters); a dimmer channel of a scene: not established | function intensity | not checked | function fades ignored by the slider |
| Lightkey (S14) | the cue of higher priority takes the property over (*snippet*); a dip over another cue not confirmed | how strongly the cue counts (*snippet*) | latest wins a tie (*snippet*) | not established |
| Hog 4 (S15) | last takes precedence by default, so an effect can go under a look (inferred) | not checked | not checked | release time per master |

ChamSys QuickQ and an Avolites forum thread (`t=4562`) name the same limit over a channel at 100 % (*snippets*, not opened).

## Good, and borrowed
- **Per effect, not per desk.** MagicQ's *Minus* is a property of the effect; its global switch is the trap, so we have none.
- **0 % is nothing, up is deeper.** Titan, MagicQ and Eos size the effect with the fader.
- **Dark stays dark.** Eos: an effect submaster does nothing on a channel that is out.
- **Lowest wins** among things that hold light down: Onyx's inhibitive submasters.
- **It fades by size when it goes.** Eos's exit.

## Not borrowed
- Taking over by priority or last action (Hog, Onyx, Titan's *Cross Fade HTP*): the light then depends on what was touched last.
- MagicQ's one effect per channel: a newer effect silently ends the dip.

## Sources
Read 2026-12-26.
- S1 https://manual.avolites.com/docs/effects/shape-generator/
- S2 https://manual.avolites.com/docs/cues/playback-options/
- S3 https://www.avolites.com/Portals/0/downloads/releasenotes/titansuite/TitanReleaseNotesV11.0.pdf
- S4 https://forum.avolites.com/viewtopic.php?t=1408 (forum)
- S5 https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/FX_engine.html, `settings.html`, `cue_stack_settings.html` beside it
- S6 https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/advanced_cue_stacks.html
- S7 https://kettnercreative.com/lighting/subtractive-dim-intensity-chase-fx-chamsys-magicq-tutorial/ (blog)
- S8 https://help.malighting.com/grandMA3/2.2/HTML/phaser.html
- S9 https://forum.malighting.com/forum/thread/69803-dimmers-on-phaser/ (forum)
- S10 https://www.etcconnect.com/uploadedFiles/Main_Site/Documents/Public/Video_Tutorial/EosFamily_ET_Effects_INT_Wrkbk_v3.0.1A.pdf
- S11 https://support.obsidiancontrol.com/Content/Onyx_Manual/Programming/FX/FX_Controls.htm
- S12 https://support.obsidiancontrol.com/Content/Onyx_Manual/Playback/Cues_and_Cuelists/Cuelist_Types/Override.htm and `Inhibitive.htm`
- S13 https://docs.qlcplus.org/v4/basics/glossary-and-concepts and https://www.qlcplus.org/forum/viewtopic.php?p=76468 (forum)
- S14 https://lightkeyapp.com/media/pages/help/manual/0def2c007d-1797414920/Lightkey%20User%20Guide.pdf (snippet; too large to open)
- S15 https://www.etcconnect.com/webdocs/Controls/HOG/HTML/en/sect-htp_ltp.htm
