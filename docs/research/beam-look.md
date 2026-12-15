# Research: beams that stay beams, and blue that reads (2026-12-15, VIZ-14)

Input for FIX-85 and FIX-86, the beam look in CMDMXVIZ (`specs/modules/visualiser.md`, V3j). It goes on from
`specs/visualiser-beams.md`, which compares how the products draw a beam.

**The owner's findings (2026-12-14, run of VZB-32 and FIX-87).** Warm washes are "a bit too much wash": where beams
stack they turn into haze instead of reading brighter. A deep blue beam is too dark next to white. White beams convince.

**How it was done.** Two research agents on 2026-12-15, one on the products' settings and what their users say, one on
rendering and colour science. Beside them an offline model of CMDMXVIZ's own shader, with the same cone, falloff and
tone-mapping table, to see which change does what. Findings are in our own words. **(guess)** marks an inference.

**Not checked:** Obsidian Onyx, Lightkey, WYSIWYG, Depence and L8 (no readable manual page on this topic). ETC Eos and
QLC+ are from search results only, because their pages refused the agent.

**Corrected in the build (2026-12-15):** CMDMX sends its colours as linear light, not as screen colours. Point 1 of the
summary is right that beam and pool differ, but the pool and the lens were the wrong ones; all three now take the
colour as sent (VIS-92), and the picture of the proposal shows warm light too orange.

## Summary
1. **Our beam has the wrong colour.** The pool and the lens turn the fixture's colour from screen colour (sRGB) into
   light; the beam does not (`cmdmx-viz/src/rig.rs:868` against `:854` and `:879`). A warm beam is therefore beige above
   an orange pool. That pale beige is a large part of what reads as "haze".
2. **Our washes are too bright in the air.** The light along a beam fades with the width to the power 1.5, where
   physics says 2, and it starts equally bright on every lens. A large lens therefore sends out more light than a small
   one.
   With one amount of light per fixture and the real fade, the movers stand out of the wash.
3. **Blue needs a lift.** Measured as light, that deep blue is 1/18 of white. People see saturated light as brighter
   than that (the Helmholtz–Kohlrausch effect). Published models give a factor of 2 to 3 for blue.
4. **Uneven haze** gives a flat wash some depth. It does not pull overlapping beams apart by itself.

## The products
| Product | Beam brightness in the air | Haze and picture settings | Good | Bad |
|---|---|---|---|---|
| grandMA3 3D viewer [1][2] | A **Beam** fader for all beams. **Luminous Spread** (80 % at first): at 100 % every fixture has its real intensity, at 0 % all are equal. Fade with distance: none, linear or correct | Particle quality, size, scale, layers, speed. **Native Colors**: stronger colour against overlaps that can be told apart | The only one found that uses real output, and lets you soften it | With real output a weak fixture goes dark next to a strong one |
| Capture [3][4][5] | No setting found | Smoke density, variation, edge and speed. Automatic exposure, exposure, hue clamp, white balance, bloom | Exposure sits with the view | Users say haze washes the beams out, and lowering it dims the beams too. Blue looks pale; the advice is hue clamp or white balance |
| Avolites Titan Visualiser [6] | None found | Capture's: smoke density, variation, speed, exposure, bloom | The same settings from the console | As Capture |
| Vectorworks Vision [7] | Haze intensity (0 % is no beams) | Haze texture strength, scale, turbulence, contrast, speed. Exposure, brightness, contrast | The most complete set | No fixture output found |
| ChamSys MagicVis [8] | A camera fixture sets room and beam brightness | No haze setting found | DMX can drive it | The current manual was not read |
| ETC Eos Augment3d [9] | Low, medium or high for all beams (search result) | Haze movement on or off | Simple | Users ask for a brightness per fixture |
| QLC+ 3D view [10] | Every fixture counts as equally strong (search result) | One smoke amount | Simple | A strobe blacks out the rest of the picture, a user reports |

## What the theory says
- **A beam from the side.** The light at a point is the fixture's output over the beam's area there, so it falls with
  the width squared. The line of sight through the beam grows with the width. What you see falls with the width: a wash is
  dimmer than a spot in proportion to its width, not to its area. (Our own derivation from the single-scattering
  integral in [11] and [12]; no source states it for stage beams.)
- **Overlap.** Adding beams is right: thin haze hardly shadows. TonyMcMapface adds no contrast of its own [13], so the
  contrast has to be in the light. A contrast curve before the tone mapping changed little in our model.
- **Automatic exposure** would lift a wash-heavy scene to grey. A fixed exposure keeps the dark between beams dark
  (guess).
- **Uneven haze.** Games march it through a 3D noise with a jitter per pixel [14]. No source says it separates beams.
- **Blue.** Nayatani's model (1997) gives a gain from a colour's hue and saturation [15]. Simpler and close: how much
  less light a colour has than white at the same peak, to a small power. At 0.35 the deep blue gets 2.3, a pure red 1.7,
  a pure green 1.1 and white 1.

## What the model showed
`docs/screenshots/visualiser-v3j-proposal.jpg`: an offline model at CMDMXVIZ's 4 steps, not the app. Columns: warm
washes at haze 50 %, white and deep blue movers at 100 %, warm washes with white movers, and with blue movers. The
model lifts the beams only; its pools are today's in every row. Rows:
- **top, today.** It looks like the run's pictures: beige washes, dull blue, movers sunk in the wash;
- **middle, colour, output and blue lift.** Warm stays warm, blue reads as blue, and movers stand out of the wash;
- **bottom, the same with uneven haze.** The wash gets some depth; the fans hardly change.

A row of wide washes side by side still joins into one glow near the floor, in the middle row too. Real washes do that
as well. A stronger unevenness (0.6) looked like stains.

## Sources (read 2026-12-15)
1. https://help.malighting.com/grandMA3/2.5/HTML/patch_3d_viewer.html
2. https://help.malighting.com/grandMA3/2.5/HTML/patch_render_quality.html
3. https://www.capture.se/Manual/en-UK/2022/DesignTab.html
4. https://capture.se/Support/Forum/aft/3776
5. https://www.capture.se/Support/Forum/aft/10168
6. https://manual.avolites.com/docs/capture-visualiser/setting-up-the-rig
7. https://app-help.vectorworks.net/2021/Vision/2021_Vision/Vision/Setting_document_preferences.htm
8. https://manualsdir.com/manuals/760818/chamsys-magicq-user-manual.html?page=299
9. https://community.etcconnect.com/control_consoles/eos-family-consoles/i/feature-requests/augment3d-be-able-to-change-beam-brightness-of-fixtures-in-patch-or-fixture-profiles
   (search result)
10. https://forum.qlcplus.org/viewtopic.php?p=75939 (search result)
11. https://www.ea.com/news/physically-based-unified-volumetric-rendering-in-frostbite
12. https://developer.download.nvidia.com/gameworks/events/GDC2016/Fast%20Flexible%20Physically-Based%20Volumetric%20Light%20Scattering%20-%20Notes.pdf
13. https://github.com/h3r2tic/tony-mc-mapface
14. https://www.advances.realtimerendering.com/s2014/wronski/bwronski_volumetric_fog_siggraph2014.pdf
15. https://colour.readthedocs.io/en/latest/_modules/colour/appearance/hke.html
