# Research: beams cut by trusses (2026-12-15, VIZ-16)

Input for beams cut by trusses in CMDMXVIZ (`specs/modules/visualiser.md`, V3l), rank 6 of
`specs/visualiser-beams.md`. It goes on where `docs/research/beam-gobos.md` stopped: shadow maps cost too much.

**How it was done.** Three research agents on 2026-12-15: the consoles' visualisers, the stand-alone visualisers, and the
rendering techniques. Beside them a throwaway build of CMDMXVIZ with the shadows in it, measured on the owner's MacBook
Air (M4). Findings are in our own words. **(guess)** marks an inference; **(snippet)** a claim seen only in a search
result.

**Not checked:** Lightkey's guide, the full text of the technique sources (read as search results only), L8, BlenderDMX
and Realizzer (nothing found), and the Eos forum (it refused the agent).

## Summary
1. **It works, in the air and on the floor**, by calculation and without shadow maps: `docs/screenshots/visualiser-v3l-proposal.jpg`,
   left today, right with the shadows.
2. **Today's picture is wrong, not just plain.** A beam whose middle line meets a truss ends there in mid-air; one that
   just misses it goes on as if the truss were not there. So a moving head's beam blinks off and on as it sweeps past.
3. **It costs little.** Twelve movers behind a truss: 8 ms a frame instead of 6.4; 36 spots with gobos: 13 instead of 11.
   A stage without trusses looks the same to the pixel and costs nothing.
4. **The shadow is soft by itself.** A truss's tube (5 cm) is thinner than a mover's lens (12 cm), so near the tube the
   shadow is sharp and dark and further on it is wide and grey. A lamp's own truss dims its beam and never swallows it.
5. **Other tools sell shadows as switches**, because each is a picture drawn again per lamp. Ours does not need one.

## The products
| Product | In the air | On surfaces | How it is offered | With many lights | Good | Bad |
|---|---|---|---|---|---|---|
| Avolites Titan Visualiser [1] | Nothing found | Nothing found | No shadow setting on its page | *Rendering settings detail* to Low with many beams in view | One setting | Nothing said about shadows |
| grandMA3 3D viewer [2] | Beams throw shadows on objects; the haze is not mentioned | Yes | Three places: *Shadow* in the render quality, *Shadow Quality* of the fixture above "None", *Cast Shadow* on the object | Lower the render scale; no limit given | You choose what may cost | Three places before a shadow shows |
| ChamSys MagicVis [3] | Not said | Yes, in the newer renderer | Comes with that renderer, no switch of its own | Keep a model under about 1000 polygons | Nothing to set | All or nothing |
| ETC Eos Augment3d [4] | Nothing found | *High* hard and *Ultra* soft shadows; none at *Low* and *Medium* (snippet) | Part of one quality level | A console stops at *Medium* (snippet) | One level for everything | No shadow on the console itself |
| Obsidian Onyx | No view of its own; ships with Capture (snippet) | — | — | — | — | — |
| Lightkey [5] | Nothing found (its guide was not read) | Nothing found | — | — | — | — |
| QLC+ 3D view [6] | Nothing found | Nothing found | — | — | — | — |
| Capture [7][8] | Yes: *Beam Shadow Resolution*, for long throws and beams through scenery (snippet, its 2019 manual) | Yes | *Casts shadows* per object, on for a new one | The manual: switch it off on as many objects as you can; moving lights cost most | On by itself | A user has to prune a large show by hand |
| WYSIWYG [9] | Probably: *Alpha Beam Shadows* (guess) | Nothing found | A view setting | A cap on how many beams colour the smoke | — | Off by itself on some graphics cards (snippet) |
| Depence [10][11] | Yes (guess) | Yes | A resolution for shadows | A beam can be off per fixture | A larger source gives a softer shadow | Not said per object |
| Vectorworks Vision [12] | Nothing found | Yes | *Render shadows*, *Shadow Quality*, *Dynamic Shadows* for all, objects or none | Switch it off; an old limit of eight lights is gone [13] | Still and moving objects apart | — |
| Unreal DMX, Carbon [14] | No: the beam goes through objects (snippet) | Yes | All on or off, a resolution, per fixture | Per fixture overrides (snippet) | — | Beams pass through scenery |

What they share: a switch per object or per fixture, and advice to turn it off in a large show. They need that because each
shadow is a picture drawn again for every moving light. No product is found that says how it treats a truss, and no user
was found who writes about one, or about a lamp that its own truss shades.

## The technique
- **The usual way is a shadow map:** a picture of the scene from the lamp, drawn again for every lamp that moves, then
  looked up at every step of the beam [15]. It handles any shape. With 200 lights it took the bench rig from 106 to 4
  frames per second (`docs/research/beam-gobos.md`).
- **Shapes instead of pictures.** Games give a figure a soft shadow without a map by describing it as a few capsules and
  working the shadow out per pixel [16]; the same exists for a ball, with the lamp's size in it [17]. Work on shafts of
  light through fog sorts the shadow's edges per view ray instead of stepping along it [18].
- **Newer engines** light with many shadowed lamps by sampling a few per pixel and cleaning up the grain [19]. That needs
  hardware and a renderer we do not have.
- **Ours joins two of these.** A truss is a few dozen thin straight tubes, so each tube is a shape with a short formula.
  No source was found that describes the whole of it: tubes picked per beam, worked out along the ray in the air, and the
  same formula on the floor.

## The trial
A throwaway build of CMDMXVIZ (release), its pictures and times from the real renderer, drawn off the screen.

**How it works.**
- The processor picks, for each beam, the tubes that meet its cone, strongest shadow first, and puts them in one list on
  the graphics chip. A truss is its four long tubes and its diagonals, as it is drawn; a pipe is one tube.
- For a point behind a tube, the shadow is the share of the lens the tube hides. Its width and its soft edge follow
  from two distances.
- **In the air** that share changes evenly along a view ray, so the shaded stretch and its darkness come out of one sum.
  There are no steps, so no grain. Against a brute-force count over 14 cases the stretch was at most 4 mm off.
- **On the stage** the same sum is taken at each point of the floor and the parts, and that lamp's light is lowered by it.
  The light's number travels in a field of Bevy's spot light that has no use without shadow maps
  (`shadow_depth_bias`), and the stage's material is Bevy's own with this added (`ExtendedMaterial`). Nothing in Bevy
  is changed.
- The way guessed beforehand, shadows drawn into the light's gobo picture, was not built: it would blacken the truss
  itself, and the picture would have to be drawn again for every turn of a gobo.

**The look, and what could break:**
| Case | What it does |
|---|---|
| A beam sweeping past a truss, frame by frame | Smooth over the whole picture (one ray can still jump, see below). The change per frame rises and falls evenly (at most 0.9 of 255); today one frame jumps by 10 |
| A beam along a truss | Right: two long lines and the diagonals on the floor |
| A truss close to the lens | A soft dimming, no hard bar |
| A lamp aimed up through its own truss | Dimmed, never gone; a tube that reaches the middle of the lens is left out |
| 54 tubes in one beam | Right on the floor, all of them counted |
| A gobo and a truss | Both, on top of each other |
| The ends of the diagonals | Had hard teeth at first; they need the same soft edge as the sides |
| A fixture's body behind a truss | Not shaded in the trial, nor are imported models |

**How many tubes in the air.** With 4, 8 and 16 per beam the pictures are nearly the same; 16 adds a few fine rays just
under the truss. On the floor all of them count, up to 64, for the diagonals make the picture there.

**Tubes must fade at that limit** (calculated after the trial, when the review of the spec asked). A tube that simply
drops out when a stronger one comes in makes the light along a single view ray jump, which the mean over the picture
hides. A head swept past one and two trusses, 0.1° a step, beams of 8, 16 and 25°; the largest change in a step, of full
light:

| | All tubes | 8 tubes (*Full*) | 4 tubes (*Fast*) |
|---|---|---|---|
| The trial's pick: the strongest, in or out | 0.02 | 0.08 | 0.26 |
| Strength from 0 at the beam's rim, and full shade only at twice the strongest tube left out | 0.03 | 0.05 | 0.05 |

The first row is for the beams of 16 and 25° only; the second row's largest are the beam of 8°, where all tubes
together give 0.03 as well. With this, a beam through two trusses has fainter rays in *Fast*. The times below are of the
trial's pick; the fade is one more multiplication per tube and was not timed.

**The times.** One frame in milliseconds, 2880 × 1800, the next one waiting for the graphics chip (so a little high, as
in `tests/manual/runs/2026-12-15-VZB-40-42.md`), haze 50 %, heads sweeping, M4 on battery, no other session compiling.
*Today* is the same build with the shadows off. Lamps, cameras and gobos (still here) differ from that run's, so compare
within the table.

| | *Full* today | 8 tubes | 16 tubes | *Fast* today | 4 tubes |
|---|---|---|---|---|---|
| Fan, 12 movers, one view | 6.4 | 8.0 | 8.7 | 5.9 | 7.0 |
| Fan, four views | 17 | 21 | 24 | 16 | 18 |
| Fan with gobos, one view | 7.7 | 9.1 | 9.9 | 6.8 | 8.2 |
| Fan with gobos, four views | 21 | 23 | 25 | 18 | 21 |
| 36 spots, one view | 8.2 | 11 | 12 | 7.1 | 8.7 |
| 36 spots, four views | 22 | 29 | 33 | 19 | 23 |
| 36 spots with gobos, one view | 11 | 13 | 14 | 8.5 | 11 |
| 36 spots with gobos, four views | 29 | 33 | 37 | 24 | 29 |
| 200 movers, 136 beams through a truss, one view | 24 | 37 | 46 | 18 | 27 |
| 200 movers, four views | 47 | 67 | 75 | 37 | 50 |
| 200 movers with gobos, one view | 36 | 47 | 53 | 24 | 34 |
| 200 movers with gobos, four views | 65 | 83 | 91 | 48 | 63 |
| Fan, the camera close under the truss | 9.7 | 17 | 22 | 7.4 | 13 |

- **No trusses:** 24.5 ms with the shadows built in and 24.3 without, for 200 movers; the pictures are equal.
- **The worst case is the camera close by,** where twelve beams fill the window: 17 ms is just about 60 frames a second.
- **Picking the tubes** took 0.05 ms for the fan and 1.8 ms for the 200 movers.

**Not tried:** other graphics chips, imported trusses, and shadows of decks, boxes and walls.

## Sources (read 2026-12-15)
1. https://manual.avolites.com/docs/capture-visualiser/setting-up-the-rig
2. https://help.malighting.com/grandMA3/2.5/HTML/patch_render_quality.html and `patch_3d_viewer.html` beside it
3. https://docs.chamsys.co.uk/magicvis/1.9.9.x/magic-vis/magicvis.html
4. https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/20_Augment3d/01_Augment3d_Edit_Mode/Preferences/Graphics.htm (snippet; the page is gone)
5. https://lightkeyapp.com/en/releasenotes (not read)
6. https://www.mintlify.com/mcallegari/qlcplus/advanced/3d-view (snippet)
7. https://www.capture.se/Manual/en-UK/2025/object-properties.html
8. https://capture.se/Manual/en-UK/2024/PerformanceTuning.html ; *Beam Shadow Resolution*: the 2019 manual, https://www.capture.se/Portals/0/Downloads/Reference%20Manual%202019%20A.pdf (snippet)
9. https://cast-soft.com/wp-content/uploads/2026/03/WYSIWYG-2026-Release-Notes.pdf and the 2024 notes (snippet)
10. https://www.syncronorm.com/depence-r41
11. https://www.syncronorm.com/depence-release-22
12. https://app-help.vectorworks.net/2022/Vision/2022_Vision/Vision/Setting_Vision_preferences.htm
13. https://www.vectorworks.net/newsroom/realistic-entertainment-renderings-with-shaded-render-improvements
14. https://support.carbonforunreal.com/knowledgebase/carbon-settings-panel and https://forums.unrealengine.com/t/dmx-moving-head-light-fixture-shining-trough-objects/1692078 (snippets)
15. https://www.cse.chalmers.se/~uffe/volumetricshadows.pdf (snippet)
16. https://dev.epicgames.com/documentation/en-us/unreal-engine/capsule-shadows-overview-in-unreal-engine (snippet)
17. https://iquilezles.org/articles/sphereshadow (snippet)
18. https://groups.csail.mit.edu/graphics/volumeshadows/ (snippet)
19. https://dev.epicgames.com/documentation/unreal-engine/megalights-in-unreal-engine (snippet)
