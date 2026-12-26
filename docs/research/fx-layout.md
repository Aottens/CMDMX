# How others lay out their effects editor

For IDEA-99. The owner (2026-12-26, after three services): "ik vind de layout van de FX engine niet intuitief". Read
2026-12-26 by research agents, partly through summaries of long pages; what was not read is marked.

## Ours, 0.14.0
Read in `subprojects/app/Sources/CMDMX/ShapesWindows.swift` (`EffectWindow`) and `docs/screenshots/fix150-shapes-breathe.jpg`.
- The Effect window is one column that scrolls. In that screenshot only the shapes and Size are in view: Speed and Spread, which the
  manual calls the big controls, are below the edge, while Functions and Keypad take about a third of the width.
- Before *More* a dimmer wave shows 41 chips of the same size: 11 shapes, 5 size sources, 13 speed sources, 8 beats and 4
  spreads. Choosing which master to follow, done rarely, takes more room than the speed itself.
- The drawing of the effect (one cycle with a dot per fixture) comes last, under Spread, and a circle has no drawing of its path there.
- The same values stand a second time on nine encoders, in another order.
- Nothing in the window says where the effect goes when it is done (IDEA-98).

## The others
| Product | Up front | Behind it | Drawing | Speed as | Ready effects |
|---|---|---|---|---|---|
| Titan (S1) | three wheels: speed, size, spread | softkeys: beats, cycles, direction, order | none described; the rig, or Capture | a value over the wheel, unit not stated | a list of shapes, searched by typing |
| Titan key frames (S2) | a timeline of the frames | left pane: speed, direction, spread; a frame's own settings when it is selected | the timeline | beats per cycle | made from palettes or cues |
| grandMA3 (S3) | a grid and lanes, 13 tools on the left | the right column changes with the tool; encoders below | the path with a dot per fixture, and a phase grid | BPM, Hz or seconds, as chosen | four forms; else drawn by hand |
| MagicQ (S4, partly read) | encoders: speed, size, width, crossfade | *Simple* and *Advanced* view | a waveform in its FX Editor | not stated | category (intensity, position, colour, beam), then the effect |
| Onyx (S5, S6) | per attribute: swing, speed, mode | timing, groups, a second page for pan and tilt | icons of the waveforms only | per cent, with BPM beside it | macros: select, press, it runs in unison |
| Eos (S7) | a list of effects; categorised buttons for the chosen one | rate and size on other tabs | present, not read | time per cycle | none described there |
| Hog 4 (S8) | an effects directory | a spreadsheet of functions | icons only | cycles a minute | predefined palettes |
| QLC+ (S9) | two tabs: fixtures and speed, then movement | (none) | the path with a moving dot per fixture | duration of one round | a menu of patterns |
| Lightkey | not read: the guide was too large to fetch or refused | | | | over 70 templates, by its website (S10) |

## Good, and worth borrowing
- **Few controls first.** Titan's three wheels; MagicQ's simple view with an advanced one behind it.
- **See it move.** QLC+ and grandMA3 draw the path with a dot per fixture; that explains spread better than degrees do.
- **Only what fits the choice.** grandMA3's right column changes with the tool; Titan shows a frame's settings on selection.
- **Time for movement.** QLC+ asks how long one round takes; grandMA3 lets the user choose BPM, Hz or seconds, and its
  own circle recipe says movement wants far less than the default 60 BPM.
- **Spread in fixtures.** Titan gives a number of fixtures beside degrees; Onyx has a button that spreads over the selection.
- **Start from a result.** Onyx's macros and Hog's directory, as our Looks do already. Keep that.

## Not worth borrowing
- Onyx's and Hog's way per attribute: a circle becomes two waves with an offset the user must know.
- grandMA3's drawing by hand for a plain circle: seven steps before it is stored.

## Direction proposed to the owner (2026-12-26, no criteria yet)
1. The drawing on top, large and moving: the path for position, the wave for the rest, a dot per fixture.
2. Under it only Speed, Size and Spread, always in view without scrolling. For movement, speed as seconds a round, with BPM beside it.
3. One line *Follows: own tempo* that opens the masters, in place of the rows of chips.
4. Tabs for the rest: *Spread* (wings, groups, order), *Shape* (form, width, colours or steps), *Advanced*.
5. At the bottom, where it goes: a playback, a cue or a palette (IDEA-98).

## Sources
Read 2026-12-26.
- S1 https://manual.avolites.com/docs/effects/shape-generator
- S2 https://manual.avolites.com/docs/effects/key-frame-shapes
- S3 https://help.malighting.com/grandMA3/2.3/HTML/phaser_editor.html, `phaser_create_circle.html` and `phaser.html` beside it
- S4 https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/FX_engine.html and `FX_editor.html` (summaries; the end of the first not read)
- S5 https://support.obsidiancontrol.com/Content/Onyx_Manual/Programming/FX/FX_Controls.htm
- S6 https://support.obsidiancontrol.com/Content/Onyx_Manual/Programming/FX/FX_Macros.htm
- S7 https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/14_Effects/01_Effects_Editor/About_the_Effects_Editor.htm
- S8 https://www.etcconnect.com/webdocs/Controls/HOG/HTML/en/sect-table_effects.htm
- S9 https://docs.qlcplus.org/v4/function-manager/efx-editor
- S10 https://lightkeyapp.com/ (its website only)
