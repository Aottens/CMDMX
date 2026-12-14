# Research: tools, navigation and placing in a 3D stage view (2026-12-14, VIZ-13)

Input for IDEA-86, placing parts in CMDMXVIZ (`specs/modules/visualiser.md`, V3i).

**The owner's question (2026-12-14).** The sidebar where you add things feels vague, because one click suddenly places
something. The owner expected navigation tools first (zoom, pan and so on), then a button to place, after which you
place things.

**How it was done.** Two research agents read vendors' online manuals and help pages, quick-start guides, the HIG and
NN/g on 2026-12-14:
- one on lighting visualisers;
- one on 3D editors and UX research.

All findings are in our own words. *Unknown* means no source said it.

**Not checked from the fixed set (RSC-03):**
- ETC Eos (Augment3d);
- Obsidian Onyx (no built-in 3D view known);
- QLC+ (its 3D view).

A later spec on this topic adds them.

## Summary
- **Placing is armed, not instant.** Nearly every product makes the user say *where* before a part appears. There are
  two ways to do it:
  - drag from a library onto the stage (Capture, Depence, Lightkey);
  - pick a tool or item, then click in the view (WYSIWYG, Vectorworks Spotlight, Vision, SketchUp, Blender's Add tool).

  Only the consoles' own visualisers add at a default spot and then position by numbers (grandMA3, MagicQ, Titan). That
  is what CMDMXVIZ does today, and it is what the owner finds vague.
- **Navigation stays on the mouse and modifiers, with tools as a second route.**
  - Pro previz tools (Capture, Depence, MagicQ) navigate without modes.
  - grandMA3 (touch first), Vision, Fusion and Blender also show orbit, pan and zoom as tools or buttons, for those who
    look for them.
  - A held key gives a tool only while it is held: Space pans in Vision, Vectorworks, Lightkey, Figma and Photoshop.
- **A mode must be visible.** NN/g's rule is at least two cues at once, for example a lit tool and a changed pointer.
  - grandMA3 names the mode in the title bar.
  - WYSIWYG lights the mode's button orange and prompts the next step in a status line.
  - Lightkey shows a grid while editing.
- **Placing snaps and says so.** Examples:
  - truss end to end (WYSIWYG, L8);
  - a fixture onto a truss (WYSIWYG, Vectorworks, Depence);
  - onto the surface under the pointer (Blender, Unreal);
  - to the outlines of other objects (Capture).

  SketchUp names the snap in words ("On Face").
- **Leaving.** Esc cancels everywhere. WYSIWYG keeps placing until Esc or right-click › Finish. Figma by default goes
  back to the select tool after one placement. Rhino repeats the last command on Return.

## Lighting visualisers

| Product | Placing | Navigation | Modes and cues |
|---|---|---|---|
| Capture | Drag from the Library tab into a design view; a move snaps to other objects' outlines, ⌘ turns snapping off. A ghost while placing: unknown | Middle mouse or ⌥-drag; a navigator cube with rotate, pan and zoom; no toolbar of tools. Trackpad: unknown | Design views have Live, Plot, Focus and Measure modes; Esc leaves Measure. No separate edit mode |
| WYSIWYG | Pick in the Library Browser, then click in the view to place. Truss snaps to the end of the last piece, and a fixture clicks onto a pipe or truss. It keeps placing until Esc or right-click › Finish | The mouse drives the camera in the shaded view; Tab gives a selection mode | CAD, Design, Presentation and Live as buttons, the active one orange. A status-bar prompt names the next step |
| grandMA3 3D | X, Y, Z typed in the patch, or set on encoders in Setup; purple ghosts preview an arrangement. Drag placing: not documented | Tool buttons on the left: Select, Camera Move, Orbit, Zoom, Pivot, Fit; the wheel zooms toward the pointer | Setup on or off; the mode is named in the window's title bar |
| Vectorworks Spotlight | Click a tool, click to place, click again for length and rotation (straight truss); a lighting device on a truss takes its orientation | A Flyover tool; a held mouse button flies, then returns to the previous tool | Tool based |
| Vision | "Click in the Scene window to insert"; a Move tool drags | Flyover, Zoom, Pan and Fit tools; the wheel zooms without a tool; Space or the middle button pans while held | Tool based |
| Depence | Drag and drop into the 3D world; a drop on a spline offers to align along it. A Hang tool fills selected trusses with fixtures. Move (E) has arrows and plane handles; ⇧ snaps to 10 cm | ⌥-drag or middle drag orbits around the picked point, right drag moves, the wheel zooms to the focus point | Construction apart from Show (by the help's sections) |
| Lightkey | 2D only: drag a shape from the sidebar into the preview, or Layout › Insert | Pinch or ⌥-scroll zooms; in edit mode Space-drag pans | Edit in the toolbar and Done to leave (⌘J); a grid shows while editing |
| L8 | A symbols library to select and place; scaffold parts join at defined points | A compass widget | Setup Room, Setup DMX, Paper, Plot and Map modes; a mouse tool panel |
| MagicQ / MagicVis | Insert, then a type, then position by encoders, soft buttons or a spreadsheet. No click placing found | Drag orbits, ⇧-drag pans, the wheel moves; Perspective, Top, Side and Front views | No edit mode; the transform mode is shown on a soft button |
| Avolites Titan (Capture visualiser) | **+** adds an object, then position and angle are set by numbers or sliders; fixtures come from the patch | On-screen pads move, raise and orbit the camera | The context button cycles the wheels' mode |

**Good for us:**
- WYSIWYG's armed placing with a prompt line;
- snapping onto a truss (WYSIWYG, Depence, Vectorworks);
- Vision's held Space to pan;
- grandMA3's named mode;
- Lightkey's visible edit state.

**Bad:**
- the consoles' add-then-type-numbers flow, which is slow and is the vagueness the owner felt;
- WYSIWYG staying in placing until told otherwise, which leaves extra parts behind by accident;
- Capture with no visible tool at all, which is hard to find for a newcomer.

**Sources (read 2026-12-14):**
- Capture: [Design views](https://www.capture.se/Manual/en-UK/2025/DesignViews.html), [Library tab](https://www.capture.se/Manual/en-UK/2025/LibraryTab.html)
- WYSIWYG: [2024 Quick Start Guide](https://cast-soft.com/wp-content/uploads/2024/09/WYSIWYG-2024-Quick-Start-Guide.pdf)
- grandMA3: [3D viewer](https://help.malighting.com/grandMA3/2.3/HTML/patch_3d_viewer.html), [3D setup](https://help.malighting.com/grandMA3/2.3/HTML/qsg_3d_setup.html)
- Vectorworks: [Straight truss](https://app-help.vectorworks.net/2026/eng/VW2026_Guide/LightingDesign1/Inserting_a_straight_truss.htm), [Flyover](https://app-help.vectorworks.net/2025/eng/VW2025_Guide/Views/Flyover.htm)
- Vision: [Scene objects](https://app-help.vectorworks.net/2022/Vision/2022_Vision/Vision/Modifying_scene_objects_and_fixtures.htm), [The view](https://app-help.vectorworks.net/2025/Vision/Vision_help/Vision/Adjusting_the_view.htm)
- Depence: [Adding](https://help.depence.com/depence-construction/depence-add-fixtures-and-objects.md), [Hang tool](https://help.depence.com/depence-construction/depence-add-fixtures-and-objects/depence-fixture-hang-tool.md), [Move](https://help.depence.com/depence-construction/depence-editor-tools/depence-move-objects.md), [Camera](https://help.depence.com/depence-program-overview/depence-camera-and-navigation)
- Lightkey: [User Guide](https://lightkeyapp.com/media/pages/help/manual/0def2c007d-1796106988/Lightkey%20User%20Guide.pdf)
- L8: [Symbols](https://l8.ltd/manual/symbols_library.html), [Compass](https://l8.ltd/manual/world_navigation___compass.html), [Mouse tool](https://l8.ltd/manual/mouse_tool__setup_room_.html)
- MagicVis: [MagicVis](https://docs.chamsys.co.uk/magicvis/1.9.9.x/magic-vis/magicvis.html)
- Titan: [Setting up the rig](https://manual.avolites.com/docs/capture-visualiser/setting-up-the-rig)

## 3D editors and UX research
- **Modes are fine when they are signalled.** The risks are forgetting which mode is on, and not finding the feature.
  The remedies are clear names and two or more cues at once ([NN/g, modes](https://www.nngroup.com/articles/modes/)).
- **Held modes cannot be forgotten, but are hard to find.** Show them in tooltips or a hint
  ([NN/g, spring-loaded modes](https://www.nngroup.com/articles/spring-loaded-modes/),
  [Raskin](https://www.raskincenter.org/rchi/core-principles)).
- **A visible tool plus a held key.** Figma: H keeps the hand, a held Space lends it
  ([Figma](https://help.figma.com/hc/en-us/articles/360041064174)). Photoshop: a held tool key lends the tool, a tap
  keeps it ([Adobe](https://helpx.adobe.com/photoshop/desktop/get-started/set-up-toolbars-panels/spring-loaded-shortcuts.html)).
- **3D editors show navigation and keep the gestures.**
  - Fusion has a navigation bar beside its mouse presets
    ([Autodesk](https://help.autodesk.com/cloudhelp/ENU/Fusion-GetStarted/files/GS-NAVIGATION-BAR.htm)).
  - Blender has orbit, zoom and pan buttons in the corner
    ([Blender](https://www.blender.org/manual/en/editors/3dview/display/gizmo.html)).
  - SketchUp: O orbits, H pans, Space selects ([SketchUp](https://help.sketchup.com/en/default-keyboard-shortcuts)).
  - Unity: F frames the selection
    ([Unity](https://docs.unity.com/en-us/engine/6000.0/manual/unity-editor/editor-windows-views-reference/using-the-scene-view/scene-view-navigation)).
- **Placing on the surface under the pointer.**
  - SketchUp: pick a component, then click to place it
    ([SketchUp](https://help.sketchup.com/en/sketchup/inserting-components)).
  - Blender's Add tool lands on the surface under the mouse, or on the cursor plane where there is none
    ([Blender](https://docs.blender.org/manual/en/4.2/editors/3dview/toolbar/add_cube.html)).
  - Keynote: click a shape to add it, or drag it in ([Apple](https://support.apple.com/guide/keynote/tanbbe3614e0/mac)).
- **Pitfalls others hit.**
  - A ghost that hides its own snap point ([SketchUp forum](https://forums.sketchup.com/t/inferences-snaps/271374)).
  - A part grabbed far from the pointer
    ([SketchUp forum](https://forums.sketchup.com/t/component-drags-in-not-on-cursor-position/91395)).
  - A drop placed relative to the camera instead of on a surface
    ([Unity issue](https://issuetracker.unity3d.com/issues/prefabs-are-instantiated-in-the-wrong-position-when-dragging-and-dropping-from-project-window-to-hierarchy)).
  - Space pressing a focused button instead of panning
    ([SketchUp](https://help.sketchup.com/de/troubleshooting/space-bar-opens-model-info-dialog-box)).
- **macOS.**
  - Pinch keeps its system meaning.
  - Standard pointers carry meaning: open and closed hand for panning, a crosshair for precise placing, "not allowed"
    for a drop that cannot land.
  - Undo names its action ("Undo Add Deck").

  Sources: [HIG, pointing devices](https://developer.apple.com/design/human-interface-guidelines/pointing-devices),
  [HIG, undo](https://developer.apple.com/design/human-interface-guidelines/undo-and-redo).
- **Icons alone are ambiguous.** A label that shows only on hover makes a tool cost more to use
  ([NN/g, icons](https://www.nngroup.com/articles/icon-usability/)).

**Not verified:** how Reality Composer and Freeform place by drag (Apple's guides do not say).
