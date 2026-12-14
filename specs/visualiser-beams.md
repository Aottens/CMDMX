# How visualisers draw beams: research for V3h (IDEA-85)

Status: research, 2026-12-14. It is not a spec: no criteria. It feeds `specs/modules/visualiser.md` V3h. The owner
asked for it after stopping the haze build: "Je mag het gerust een stap groter trekken! … een onderzoekteam … die
checkt hoe de grote partijen het doen zoals WYSIWYG en Capture … Dan kunnen we evt. ook heroverwegen of Bevy de juiste
tool is!" Three researchers looked at the products, the techniques and the engine. Vendors do not publish their beam
algorithms, so what they draw comes from manuals and release notes; **(guess)** marks an inference.

## 1. What the products draw
| Product | Beam | Haze | In the beam | Glow and tone | Scale and quality |
|---|---|---|---|---|---|
| Capture (own engine, Metal on the Mac) | Sampled along the ray. 2024 reduced "slicing", so a march or slices **(guess)** [1] | Smoke boxes with density and variation; "dynamic" smoke since Polar 2.6; participating media in 2026 [2][3] | Gobos, prisms, focus and frost per facet [1]; beams cut by scenery ("Beam Shadow Resolution") [4] | HDR, ACES, bloom, iris-shaped flare [3][5] | Settings for beam atmospheric detail [4] |
| WYSIWYG (CAST, Windows) | Not published | Particle smoke; "Beam Interaction" caps how many beams light it [6] | Alpha beam shadows [7] | HDR with filmic or ACES tone maps; flares shaped by the gobo [6][7] | About 100 fixtures at minimum spec, 250 recommended [8] |
| Depence (Windows, RTX class) | "Physically based real-time raytraced beams", IES [9] | Haze and clouds | Gobos, prisms, shutters; shadows [9][10] | Glow in the lens glass; colour tone-mapped by intensity [9] | Shadow and projection resolution settings [10] |
| grandMA3 3D viewer (Vulkan, M1 and later) | Modes Off, Line, Standard, High, High Fancy; distance falloff Off, Linear or Correct [11] | Particle size, scale, layers, animation [11] | Gobos animated; beam shadows per object [11] | Not stated | A multi-LED fixture draws one beam per cell or one mean beam [11] |
| Vectorworks Vision (Apple silicon) | Not published | A moving 4D noise texture with turbulence; speed from DMX [12] | Shadows (quality setting) | Not stated | One performance-quality slider [13] |
| L8 (was Light Converse) | Not published | Haze changed live | Not stated | Bloom, glare, halation [14] | About 1100 moving lights at 30 fps (2013) [14] |
| Unreal DMX sample | A ray-marched material on a cone mesh; steps follow the zoom [15] | Engine fog | Passes through objects unless the engine's volumetric fog is used [16] | Engine | — |

## 2. What makes a beam convincing, in order
1. **HDR, tone mapping and exposure.** Everyone does it, and it is one full-screen pass. Without it overlaps clip and colours wash out.
2. **Light scattered in the haze, tied to physics.** Brightest on the axis and near the lens, fading with distance and
   density, and brighter looking towards the lens (forward scattering). Done as an integral on a cone or a short
   march.
3. **Glow at the lens**: bloom, glare and a light flare. Cheap.
4. **Haze that is not even**: noise that moves. Medium cost, sampled in the march.
5. **Gobos, prisms and frost seen in the air.** Medium cost; needs enough steps to avoid slices.
6. **Beams cut by trusses and set pieces.** A shadow map per fixture: the first thing tools drop at large counts.
7. **Bright pools and gobos on surfaces.** A spot light with a texture.
8. **Quality levels and less detail far away**, which is how tools reach hundreds of fixtures.

Today CMDMXVIZ has 7 without gobos, and a weak form of 2: shells added at one low brightness, with no forward
scattering, no HDR and no bloom.

## 3. Techniques
| Technique | Look | Gobos, prisms, shadows | Cost | Fit |
|---|---|---|---|---|
| (a) A cone per beam, with the scattering integral solved per pixel (Sun et al. 2005 [17], NVIDIA GDC 2016 [18]) | Hot core, soft edge, forward scattering | None (a prism as extra cones) | Lowest: pixels covered | Far and small beams |
| (b) The same cone, with a short jittered march inside it (8–24 steps) [19] | Best: what Capture-style beams look like | Gobo sampled each step; shadow map optional | Pixels × steps; half resolution and (a) for far beams keep it down | **Near and large beams** |
| (c) A froxel grid (Frostbite [20], Unreal, Godot) | Thin beams blur; moving beams smear | Gobos lost | Flat in beam count | Ambient haze only |
| Bevy's own `VolumetricFog` | Soft, no phase function, no gobos (it reads no light texture) | Shadow map optional | Full screen × 64 steps × every light: too slow at 100+ | No |
| (d) Epipolar sampling, (e) post-process god rays [21] | One sun, or only when the source is on screen | No | Per light | No |

Tone mapping: avoid `AcesFitted` (CMDMXVIZ's today): it shifts deep blue to purple and red to orange. AgX and
TonyMcMapface keep the hue on the way to white; both need Bevy's `tonemapping_luts`. Colour stays saturated when the
beam body sits below white and only the lens and core go past it [22].

## 4. The engine
Stay on Bevy. The research found no engine that gives a better beam without failing elsewhere:
- **Unreal and Unity** fail the licence for an open-source app. Unreal's Mac volumetrics also have open bugs.
- **Godot 4** is a froxel grid, with the same blur and smear, and an experimental Metal driver. It would also need a
  rewrite of the binary behind a 0.x Rust binding.
- **three.js** gains nothing.

The look that works (b with a) is one shader on a cone, which Bevy runs as a custom `Material` with no engine work.
Bloom, HDR, AgX and TonyMcMapface are features we left off (`bevy_post_process`, `tonemapping_luts`). If the shader
falls short on look, the cause is the technique, and another engine would not change that. If it falls short on cost,
the same shader at half resolution is the next step.

Checked in Bevy 0.20.1's source:
- A spot light lights volumetric fog without a shadow map (`bevy_pbr-0.20.1/src/volumetric_fog/volumetric_fog.wesl`).
- The fog reads no light texture.
- `SpotLightTexture` (gobos on surfaces) is a clustered decal that may be off on Metal
  (`bevy_pbr-0.20.1/src/decal/clustered.rs`, issue #17553). It has to be checked before gobos are specified.

## Sources
1. https://www.capture.se/Products/News-in-2024
2. https://www.capture.se/Blog/Post/1188/Capture-Polar-2-6-released
3. https://www.capture.se/Products/News-in-2026
4. Capture 2019 manual, software overview (search excerpt; the page is gone): https://capture.se/Manual/2019/software-overview.html
5. https://www.capture.se/Products/Capture/Visualisation
6. https://cast-soft.com/wp-content/uploads/2026/03/WYSIWYG-2026-Release-Notes.pdf
7. https://cast-soft.com/wp-content/uploads/2024/09/WYSIWYG-2024-Release-Notes.pdf
8. https://cast-soft.com/?p=4370
9. https://www.syncronorm.com/products/depence2/visualization/lighting/
10. https://www.syncronorm.com/depence-release-22
11. https://help.malighting.com/grandMA3/2.5/HTML/patch_render_quality.html
12. https://app-help.vectorworks.net/2021/Vision/2021_Vision/Vision/Setting_document_preferences.htm
13. https://app-help.vectorworks.net/2022/Vision/2022_Vision/Vision/Setting_Vision_preferences.htm
14. https://alia.com.au/richard-neville-reviews-l8-v60/
15. https://dev.epicgames.com/documentation/en-us/unreal-engine/dmx-previs-sample-project-for-unreal-engine
16. https://forums.unrealengine.com/t/dmx-moving-head-light-fixture-shining-trough-objects/1692078
17. https://cave.cs.columbia.edu/old/publications/pdfs/Sun_TOG05.pdf
18. https://developer.download.nvidia.com/gameworks/events/GDC2016/Fast%20Flexible%20Physically-Based%20Volumetric%20Light%20Scattering%20-%20Notes.pdf
19. https://github.com/SlightlyMad/VolumetricLights
20. https://www.ea.com/frostbite/news/physically-based-unified-volumetric-rendering-in-frostbite
21. https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-13-volumetric-light-scattering-post-process
22. https://github.com/sobotka/AgX and https://github.com/h3r2tic/tony-mc-mapface
