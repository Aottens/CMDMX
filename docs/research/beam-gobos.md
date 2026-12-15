# Research: gobos in the beam, and beams cut by trusses (2026-12-15, VIZ-15)

Input for gobos in CMDMXVIZ (`specs/modules/visualiser.md`, V3k), rank 5 and the start of rank 6 of
`specs/visualiser-beams.md`.

**How it was done.** Three research agents on 2026-12-15: the consoles' visualisers, the stand-alone visualisers with
the fixture data, and the rendering techniques. Beside them a throwaway build of CMDMXVIZ with gobos in it, measured on
the owner's MacBook Air (M4), and a count over the QLC+ library we ship. Findings are in our own words. **(guess)**
marks an inference; **(snippet)** a claim seen only in a search result, because the page refused the agent.

**Not checked:** what any product shows when a gobo has no picture, a limit on how many lights cast shadows, and the
settings of Depence and L8 (nothing found). Four views at once and a filmed turning gobo in the trial.

## Summary
1. **It works on the Mac, in the air and on the floor.** Bevy's light textures, which `specs/visualiser-beams.md`
   doubted, do run on Metal: its comment says no, its code only checks limits, and the M4 passes them.
2. **It is cheap when the gobo is averaged along the ray.** Twelve movers, eight of them lit with a gobo: 180 frames per
   second against 236 without. The same at twice the sharpness is 93.
3. **The pictures are there for many fixtures.** The QLC+ library names a picture for 277 of its 455 fixtures with a
   gobo channel. The pictures are in the same repository under the same licence, and we do not fetch them yet.
4. **Profiles typed from a channel list have none.** They need a stand-in.
5. **Shadow maps are not the way for trusses.** With 200 lights they bring the bench rig from 106 to 4 frames per second.

## The products
| Product | Gobo in the beam and on surfaces | Where the picture comes from | Beams cut by scenery | Good | Bad |
|---|---|---|---|---|---|
| grandMA3 3D viewer [1][2] | A setting: off, on, or animated (shake and wheel spin too). The two simplest beam modes show none | Not found | A switch; needs *Cast Shadow* on the object and a shadow quality on the fixture | Gobo, its movement and shadows are separate costs | Three places to set before a shadow shows |
| Capture [3][4][5] | Both; a beam's *atmospheric detail* also sets how fine the gobo is in the air (snippet) | Its own library, a picture per gobo | A shadow resolution per fixture, *casts shadows* per object (snippet) | The floor stays sharp when the air gets cheaper | Moving gobos can look jittery (snippet); focus showed nothing without a gobo until 2024 |
| Avolites Titan Visualiser [6] | Capture's engine; the rest not verified | Capture's library | Not verified | The same look as Capture | Fixtures outside the library are made on request |
| ETC Eos Augment3d [7][8] | Shown (surfaces not verified) | Own pictures possible | Only at *High* and *Ultra*, which the consoles do not reach (snippet) | Takes custom pictures | Before 3.2 a gobo named "spin" spun: behaviour read from names |
| ChamSys MagicVis [9] | Not found | Not found | Shadows in the newer renderer; advice to keep models small | — | Nothing about gobos in the manual |
| Lightkey [10] | In the beam: up to three wheels, with index, rotation and shake, and prisms | Its own 800, or the user's | Not mentioned; no 3D scenery | The most complete wheels | Does not import GDTF |
| QLC+ 3D view [11] | Both (snippet) | The pictures of its library | Shadow resolution as a quality (snippet) | Its library is open | Users report missing beams |
| Obsidian Onyx | No 3D view of its own found | — | — | — | — |
| WYSIWYG [12] | Breakups in the beam (snippet) | Not found | Beams throw live shadows (snippet) | — | No settings found |
| Vectorworks Vision [13] | Both | Any square picture on the device | Not found | Own pictures are easy | Surfaces that are pure black show nothing |
| L8 [14] | — | — | A reviewer missed both gobo focus in the air and shadows from structures | — | — |
| Unreal DMX plugin [15][16] | A switch on the light | The fixture's data | No | — | Users report gobos that sit wrong or do not turn |

What they share: gobos and shadows are two switches, and shadows are the expensive one. The floor is kept sharp when the
air is made cheaper. No product is seen to draw focus from a fixture's real optics.

## The data
- **QLC+ library** (counted in the set we ship, commit 3d832ce): 1781 fixtures, 455 with a gobo channel, 277 that name
  pictures. They name 584 different pictures, all present in the repository's `resources/gobos/` (SVG and PNG, 5.3 MB
  for those 584, 10 MB for all). The repository is Apache-2.0 [17]. A forum post says its brand folders are there with
  the makers' permission (snippet).
- **GDTF** [18][19]: a wheel slot names a PNG in the archive's `wheels` folder. White lets light through, black does
  not, outside the picture is transparent; 256 × 256 is advised. Index is an angle, rotation a speed in degrees per
  second, shake a frequency with an amplitude. Focus and frost have no unit. From which side the picture is seen was not
  found. In practice pictures are often missing; ETC shows a white circle then [20].
- **Open Fixture Library**: 53 gobos, MIT, but many are drawn after manuals. QLC+'s set is larger and already ours.
- **Names.** CMDMX keeps a channel's ranges with their names, not QLC+'s code for what they do. Simple rules on the name
  (open, gobo, shake, turn) were held against QLC+'s own codes for 6213 ranges: 92 % agree. Half of the rest is
  "Rotating Gobo 1", a gobo on the turning wheel, which one more rule catches.
- **Speeds.** A Robe MegaPointe turns a gobo from one turn in 800 s to 141 a minute (snippet) [21]. Most charts say only
  slow to fast.

## The technique
- A view ray through a beam is a straight line in the gobo's picture. So the haze on that ray is lit by the average of
  the picture along that line. Sampling a few points gives noise or slices; averaging each piece gives smooth, sharp
  shafts. The graphics chip does that averaging itself (anisotropic filtering). No engine was found that writes it up
  this way; it came out of the maths and the trial.
- The floor takes the same picture through the spot light (`SpotLightTexture`), tied to the light's outer angle.

**The trial**, `docs/screenshots/visualiser-v3k-proposal.jpg`: today (left), with gobos (right), both from the real
shader; under them the twelve QLC+ pictures used and the floor from above. Frames per second with no limit, in a window
of 1440 × 900 at haze 50 %:

| Pieces along the ray × averaging | 12 movers | Bench rig, 200 movers, all with a gobo | Look |
|---|---|---|---|
| No gobo | 236 | 106 | — |
| 4 × 16 | 93 | 12 | Sharpest |
| **4 × 8** | **180** | **33** | **Nearly the same** |
| 2 × 8 | 205 | 44–52 | Soft, the shape still reads |
| 1 × 8 | 205 | 60–71 | Too soft, grain from the jitter |
| 4 × 4 | 204 | 44–50 | Fine patterns lost |

## Beams cut by trusses (for the spec after this one)
- **Shadow maps for every light** (Bevy's own), gobos off: 12 movers 162 instead of 236, the bench rig 4 instead of 106.
  They are drawn again for every light in every frame, and this covers the floor only, not the air.
- **By calculation:** a thin tube throws a flat sheet of shadow away from the lamp, so a view ray meets it in one short
  stretch, which can be left out exactly. It needs the few nearest tubes per beam and no extra drawing. Not tried yet.
- The floor then needs its own answer. That and the look need a trial before criteria.

## Sources (read 2026-12-15)
1. https://help.malighting.com/grandMA3/2.5/HTML/patch_render_quality.html
2. https://help.malighting.com/grandMA3/2.4/HTML/patch_3d_viewer.html
3. https://www.capture.se/cef-guide/gobos.html and https://www.capture.se/cef-guide/fixtures.html
4. https://www.capture.se/Support/Performance-Tuning (snippet)
5. https://www.softpedia.com/progChangelog/Capture-Polar-Changelog-243904.html
6. https://manual.avolites.com/docs/capture-visualiser
7. https://www.etcconnect.com/WebDocs/Controls/EosFamilyOnlineHelp/en/Content/20_Augment3d/01_Augment3d_Edit_Mode/Preferences/Graphics.htm (snippet)
8. https://support.etcconnect.com/ETC/Consoles/Augment3d/Gobo_Names_Affect_Augment3d_Visualization_Behaviour
9. https://docs.chamsys.co.uk/magicvis/1.9.9.x/magic-vis/magicvis.html
10. https://lightkeyapp.com/en/specs
11. https://www.mintlify.com/mcallegari/qlcplus/advanced/3d-view (snippet) and https://forum.qlcplus.org/viewtopic.php?p=67744
12. https://plsn.com/?p=229354 (snippet)
13. https://app-help.vectorworks.net/2023/eng/VW2023_Guide/LightingDesign2/Showing_gobo_projections.htm
14. https://alia.com.au/richard-neville-reviews-l8-v60/
15. https://dev.epicgames.com/documentation/en-us/unreal-engine/dmx-previs-sample-project-for-unreal-engine
16. https://forums.unrealengine.com/t/dmx-plugin-ue5-1-gobo-problem/878915
17. https://github.com/mcallegari/qlcplus (`resources/gobos`, `COPYING`)
18. https://raw.githubusercontent.com/mvrdevelopment/spec/main/gdtf-spec.md
19. https://gdtf-share.com/help/users/gdtf_howto/png_assets/index.html
20. https://support.etcconnect.com/ETC/Consoles/Eos_Family/Software_and_Programming/GDTF_Fixture_Import_Failed_or_Imported_Incorrectly
21. https://www.mikewoodconsulting.com/articles/RobeRobinMegaPointe.pdf (snippet)
22. Bevy 0.20.1: `bevy_pbr/src/decal/clustered.rs:570`, `light_probe/mod.rs:775`, `render/pbr_lighting.wesl:822`;
    wgpu-hal 30.0.2: `src/metal/adapter.rs:856`, `:1233`
