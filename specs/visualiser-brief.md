# The visualiser: product brief (VIZ-01)

Status: **approved by owner 2026-12-11, every recommendation accepted** (VIZ-01, IDEA-41 as amended 2026-12-10). The
owner's answers are in section 13. A brief, not a spec: no numbered
criteria and no code. Once approved, its first milestone gets a module spec (`specs/modules/visualiser.md`) with
criteria `VIZ-nn`, as every module does.

## 1. In one paragraph
A 3D view of the rig that shows what the lamps would do: beams, colour, movement, light on the stage and the walls. It
is a program of its own, `cmdmx-viz`, that runs beside any console on Art-Net, sACN or an MVR file, and that runs fully
inside CMDMX by connecting to the daemon as the app does: then there is nothing to set up, because it takes the patch,
the places, the profiles, the zones and the media from the show. The CMDMX engine stays without 3D (IDEA-41): the
stage model lives in the visualiser, in an MVR file next to the show. An assistant builds the stage from a plot or a
description over MCP, the way it already programs the show (`assistant.md`).

## 2. The problem and the users
- **The church, at home.** The owner programs *Kerk* on Art-Net at home without lamps. The Plan (`plan.md`) shows
  colour and level from above, but not where a mover points, how wide a zoom is, or what the front wash does to the
  speaker's face. Today that is checked in the church, on a Sunday's spare hour.
- **Programming without lamps in general.** Every operator who preps a show on a laptop: build the looks, palettes
  and cue lists before the first rig day (`assistant.md` does the boring part; the visualiser checks it).
- **Larger shows later** (IDEA-69): a rig of hundreds of fixtures, a designer who delivers an MVR from Vectorworks or
  WYSIWYG, previz before the get-in, a client who wants to see the show first.
- **Not a user now:** a designer drawing plots and paperwork (Vectorworks, WYSIWYG do that), a video studio wanting
  photoreal renders (Depence, L8 do that).

## 3. What the market does (research, 2026-12-11)
Facts from the vendors' own pages unless marked; "not stated" means the official pages did not say.

| Product | Patch in | Live input | Looks | Platforms |
| --- | --- | --- | --- | --- |
| Capture (Capture Visualisation AB) | CITP patch and selection sync with Titan, MagicQ, Onyx, Vibe; MVR not on its official pages [1] | Art-Net, sACN, CITP, MA-Net2/3, Compulite VC, ENTTEC USB Pro; NDI and CITP/MSEX video; RTTrP, PSN [1][2] | PBR materials, HDR, offline 4K movie renders [2] | Windows, macOS [2] |
| Depence (Syncronorm) | MVR (reload into a project since R3.1), grandMA XML/CSV [3][4] | Art-Net, sACN, grandMA viz-key, up to 1024 universes; NDI, PSN, SMPTE [4][5] | Raytraced beams, gobos, prisms, shutters, haze and cloud, per-LED fixtures [3] | not stated |
| Vectorworks Vision | MVR with GDTF fixtures only (no loose GDTF), round trip to Vectorworks [6] | Art-Net, sACN, MA-Net [7] | Real-time haze, NDI textures, light heat maps [8] | not stated |
| WYSIWYG (CAST) | MVR 1.5 incl. rigging points [9] | not readable on the official page | LED strips and tubes, people, particles, cables [9][10] | Windows (inferred from the release notes) |
| grandMA3 3D viewer | MVR import/export, MVR-xchange, GDTF [11][12] | Art-Net 4, sACN, MA-Net [13] | Beams, haze, gobos, prism lines; OpenGL; stage objects are boxes and floors [14] | inside grandMA3 / onPC |
| L8 | MVR import and export; glTF, OBJ, FBX, 3DS, DXF [15] | Art-Net, sACN, MA-Net 2/3, HOG 4; up to 1024 universes [15] | Indirect light, NDI video in and out, particles, VR [15] | not stated |
| Unreal Engine DMX | GDTF fixture types; MVR import spawns fixtures at their transforms (geometry through Datasmith) [16][17] | Art-Net 4, sACN, no USB [18] | Whatever the fixture Blueprints draw; pixel mapping [18] | Unreal's |
| BlenderDMX (open source, GPLv3) | GDTF, MVR in and out, MVR-xchange [19] | sACN, Art-Net, OSC, PSN [19] | Blender's | Blender's |
| Realizzer | no official source found; a copy of an old manual says Windows only, 3000+ fixtures (unconfirmed) | | | |

What this says:
- **MVR + GDTF is the common language** (DIN SPEC 15801 and 15800; MVR 1.6 is the current version) [20]. MVR carries
  the scene, the fixtures with their patch and transforms, and the GDTF files in one zip. MVR-xchange keeps a console
  and a visualiser in step over the network (TCP with mDNS, or WebSocket) [21].
- **Art-Net and sACN are the live input of every product.** A console's own protocol (MA-Net, CITP) is extra.
- **Capture's edge is CITP patch and selection sync with Titan** [1]: click a fixture in 3D, it is selected on the
  desk. CMDMX gets the same by being both ends: the visualiser is a client of the daemon.
- **Haze and beams are the quality bar** (Depence, Vision, MA). Photoreal raytracing is not.
- **No product offers an assistant** that builds the stage. None is open source and native on the Mac apart from
  Blender's add-on, which needs Blender. That is the gap.
- **No Rust MVR library exists**; Rust GDTF crates are thin or unmaintained [22]. CMDMX already parses GDTF
  (`fixture-library.md` LIB-28..35) and must write the MVR reader itself.

## 4. What it must do
1. **Take the rig over without setup.** Inside CMDMX it shows every patched fixture at its plan place (PLN-01), as a
   body that fits its profile, the moment it opens. Standalone it does the same from an MVR file.
2. **Show the live output.** Intensity, colour (emitters mixed, ENG-20), pan and tilt, zoom, strobe, per-cell colour
   of bars and pixel fixtures; then gobos, prism, iris, frost.
3. **Beams in haze and light on surfaces**: a cone you can see, a pool on the floor, a face lit from the front.
4. **A stage model**: room, stage deck, truss, pipes, screens and LED walls, set pieces; built from simple parts by
   numbers, or imported (MVR, glTF).
5. **Select in 3D, select in CMDMX**, both ways, as Capture does with Titan.
6. **Screens and LED walls that play** the media library (`media.md`), NDI and a zone's composite (`zones.md`).
7. **An assistant builds the stage** from a plot or a description (section 7).
8. **Runs on the Mac now and on the Linux desk later** (IDEA-30).

## 5. What it will not do at first
- Draw plots, paperwork, cable plans or rigging loads (Vectorworks, WYSIWYG). Plots and a fixture schedule come after
  V4 (IDEA-72, owner 2026-12-11); cable plans and rigging loads stay out.
- Photoreal or raytraced rendering, offline movie renders, VR.
- Lasers, pyro, particles, people.
- Output DMX or act as a console. It only shows.
- CITP, MA-Net or other consoles' own protocols. Art-Net and sACN reach every console.
- MVR-xchange (later phase), Windows builds (may work through wgpu; nobody tests them).
- Its own fixture library: it uses CMDMX's library and GDTF files.

## 6. The coupling: CMDMX's background structure
### What it takes, and from where
| CMDMX holds | Where | The visualiser uses it for |
| --- | --- | --- |
| Patch: fixture, profile, mode, address, cells | snapshot `patch` (IPC), show file | which bodies, which channels |
| Profiles: attributes, emitters, wheel slots, pan/tilt/zoom ranges | library (LIB-16, LIB-30) | decoding DMX into beam state |
| The GDTF file a profile came from | user profiles folder (LIB-28..35) | the body's geometry, lens, gobo images |
| Place `{x, y, z, rot}`, `cell_pitch` | PLN-01, PLN-27 | where each body hangs and which way it turns |
| Output per fixture: intensity and colour | IPC-58 | the first milestone's live view, no decoding |
| The DMX of every line | IPC-59 `output.watch {view: "dmx"}` | pan, tilt, zoom, gobo… |
| Zones, their planes and volumes | `zones.md` ZON-21..23 | drawing a zone in space; a zone's picture on a screen |
| Media library entries and files | `media.md` | video and stills on screens and LED walls |
| Selection | programmer (PRG-01) | highlight in 3D; a click in 3D selects |

### Three ways to run, one program
1. **Inside CMDMX.** The app bundle ships `cmdmx-viz` next to `cmdmx-daemon` and `cmdmx-mcp`. A menu item opens it;
   it connects to the daemon's WebSocket on `127.0.0.1:7319` without an `Origin`, says
   `hello {client: "visualiser"}`, takes the snapshot and follows the deltas, as the app does (IPC-01..05). No network
   node, no universe settings. It sends selection commands like any client. It opens the stage file that belongs to the
   open show (`<show>.mvr` next to the show file) and follows the show when another opens.
2. **Standalone with any console.** It listens to Art-Net and sACN, and reads the patch and the stage from an MVR file
   (or a CMDMX show file, read only). The same decoding as above, fed from the network.
3. **Standalone with CMDMX on another computer.** Art-Net or sACN from CMDMX plus an MVR exported from CMDMX. (A remote
   IPC connection needs IPC's LAN authentication first, IDEA-06; not before.)

The live DMX path is the same in all three: frames of 512 slots per universe, decoded with the profile into beam
state. Only the transport differs (IPC watch, Art-Net, sACN). That keeps one decoder, tested once.

### Architecture (proposal)
```
 CMDMX.app (Swift) ── menu "Visualiser" ──► starts cmdmx-viz
                                              │
 cmdmx-daemon ◄──── WebSocket IPC (client "visualiser") ────┤  patch, places, profiles, output, zones, selection
 any console ─────── Art-Net / sACN ────────────────────────┤  live DMX (standalone)
 Kerk.mvr (stage, fixtures, GDTF) ◄──── reads / writes ─────┤
 cmdmx-mcp ──────── WebSocket (scene commands) ─────────────┘  the assistant builds the stage
```
- **A separate process, a separate window.** Same reason as the daemon and the media helper: a GPU hang or crash of
  the visualiser never touches the output, and it can run on another machine.
- **Its own Cargo workspace**, `subprojects/visualiser/`, in this repository. It uses `cmdmx-core` (profile and show
  types, the GDTF importer) and `cmdmx-protocols` (Art-Net and sACN parsing) by path; the engine never depends on it.
  A workspace of its own keeps the renderer's build (gigabytes with Bevy) out of every engine `cargo test` and out of
  the disk-tight CI job: it gets its own job, run only when `subprojects/visualiser/` changes.
- **Two crates inside it.** `cmdmx-scene`, pure like the core: the stage model, MVR read and write, DMX + profile →
  beam state (pan and tilt angles, zoom angle, colour, intensity, gobo slot), deterministic and unit-tested.
  `cmdmx-viz`, the binary: window, renderer, the IPC client, Art-Net/sACN sockets, files. The show-proof rules of the
  engine apply to `cmdmx-scene`; the binary may not crash on a bad frame either, it holds the last one.
- **Where 3D state lives.** The engine holds what the console needs and nothing more: the patch and each fixture's
  place (it already does, for the Plan, zones and pixel effects). The visualiser holds everything else: the stage
  objects, imported meshes, materials, camera views, haze, and a fixture's model. It keeps them in an **MVR file next
  to the show** (`Kerk.mvr`), the standard file, so the same stage opens in Vision, MA or Depence. When CMDMX is
  connected, CMDMX's patch and places win over what the MVR says, and the visualiser writes them back into its MVR on
  save. One position model, not two.

## 7. Taking over the patch, MVR in and out
- **Inside CMDMX the patch is already there.** The visualiser makes a body for every patched fixture: from its GDTF
  geometry when the profile came from a GDTF file, otherwise a generic body chosen from the profile (Pan and Tilt → a
  moving head; cells → a bar; colour mixing → a par; Dimmer only → a fresnel), with its beam angle from
  `zoom_degrees` (LIB-16) or a default per kind. Unplaced fixtures are laid out on a row behind the stage and named, so
  nothing is missing; placing them is the Plan's job (or the assistant's).
- **MVR import into CMDMX** (a CMDMX feature, in the engine): read an MVR, import each GDTF it carries (LIB-28..35),
  patch each fixture at its address with its name and fixture id, and give it its place from the MVR's transform
  (millimetres → metres, its axes → the plan's). This is how a designer's Vectorworks plot becomes a CMDMX show in one
  step. Daemon reads the file, core parses it, one undo step, a report of what did not fit.
- **MVR export from CMDMX**: patch, places and the GDTF files. A profile that did not come from GDTF (QLC+, a channel
  list) gets a small generated GDTF, so other visualisers open it.
- **The visualiser reads and writes MVR** for its stage (section 6) and for standalone use. MVR-xchange later.

## 8. Building the stage with an assistant
- **The same pattern as `assistant.md`.** The visualiser speaks a small scene contract over its own WebSocket
  (loopback, no `Origin`, the IPC conventions): a snapshot of the scene, deltas, and commands such as
  `scene.add {kind: Room|Deck|Truss|Pipe|Screen|LedWall|Box|Stairs|Mesh, …}`, `scene.edit`, `scene.remove`,
  `camera.view`. `cmdmx-mcp` learns to connect to it next to the daemon, with tools `scene_state`, `scene_command`
  and `scene_commands`, so one MCP entry in Claude's settings drives both the show and the stage. The guard is the
  same: changes only while the operator allows it (AST-05), every change an undo step.
- **Parts by numbers, not meshes.** An assistant is reliable with "a deck 6 × 4 m at 0.6 m, two straight trusses of
  8 m at 4.5 m, 2 m and 5 m upstage, a screen 4 × 2.25 m centred at the back". It is not with generating meshes. The
  parts are parametric; a real venue model comes in as glTF (SketchUp and Blender export it).
- **From a plot.** The owner drops a PDF or a photo of a plot into Claude; Claude reads it, asks what it cannot read
  (heights are rarely on a plan), builds the room and truss with scene commands, and places the fixtures with
  `patch.place_each` (PLN-03) on the daemon. A tool `scene_snapshot {view}` returns a picture of the current view, so
  the assistant can compare what it built with the plot and fix it.
- **From a description**, the same tools: "de kerkzaal is 18 bij 12 meter, het podium 6 bij 4 op 60 cm…".
- **And for the show**: with the stage there, "aim the four movers at the speaker's spot" becomes possible later
  (IDEA-68 needs the geometry this brings).

## 9. Rendering and platform
| Option | For | Against |
| --- | --- | --- |
| **Rust + Bevy** (on wgpu: Metal on the Mac, Vulkan on Linux) | Same language and crates as the engine; volumetric fog with spot lights since Bevy 0.15 [23][24]; glTF loading, PBR, picking built in; MIT/Apache | Young: a breaking release every few months; no editor (none needed: the scene is data) |
| Godot 4 | Mature renderer, volumetric fog with every light type in Forward+, Metal driver on Apple Silicon [25]; MIT | A second language and runtime; the Rust crates only through a binding |
| Swift + Metal / RealityKit | Native, fits the app | macOS only: blocks the Linux desk (IDEA-30) |
| Unreal Engine + DMX plugin | GDTF, MVR, Art-Net, sACN out of the box [16][18] | Huge, C++, Epic's licence, not something an open-source console can ship |
| Web view (three.js) | Runs anywhere, also on a tablet | Fog and many beams are slow in a browser; JavaScript as a third language; IPC refuses browser origins (IPC-02) |
| Plain wgpu, own renderer | Full control, smallest binary | Everything Bevy gives must be written |

**Recommendation: Rust + Bevy, pinned to one version**, with all lighting knowledge in `cmdmx-scene` so that a change
of renderer touches only the binary. Beams start as cones with an additive haze shader (cheap, the look of MA's
viewer); Bevy's volumetric fog per spot light is switched on as far as the frame rate allows. The first milestone
measures it on the owner's Mac (target: 60 fps with the church's ~30 fixtures). If Bevy cannot hold that, Godot is the
fallback, decided then and not before.

**Linux desk (IDEA-30):** Bevy runs on Vulkan there, so the visualiser is the first part of the CMDMX family that
already runs on Linux. Inside the desk's future cross-platform UI it can stay a second window on the second screen.
An embedded view inside the SwiftUI app (rendering into a Metal layer the app hosts) is possible with wgpu, but not
needed for any milestone: a window of its own goes on the second screen as the Plan window does.

## 10. What this means for CMDMX now
Small, early changes that save a migration later. Each is its own task, proposed, not decided:
1. **Orientation in the place.** `place` has `rot` only. A fixture hung upside down or a bar on its side needs
   `tilt` and `roll` (degrees, default 0, left out of the file at 0). Movers aimed from 3D (IDEA-68) need it too. One
   schema step, done before shows are full of places.
2. **A stable fixture uuid.** MVR names fixtures by uuid; CMDMX by number, which changes on renumbering. A generated
   `uuid` per patched fixture, saved, given to old shows on load, keeps the stage, the MVR and the show linked.
3. **Keep the GDTF file.** The importer turns a GDTF into a profile; the visualiser needs the original for geometry,
   lens and gobo images. Today LIB-34 saves only the profile it made. The library should keep the `.gdtf` next to that
   profile and name it in the profile's `source`, so imports made from now on are not lost.
4. **Nothing in the IPC now.** IPC-58 is enough for the first milestone. The second needs `output.watch` to take
   several lines at once (or a `dmx_all` view), and `hello {client: "visualiser"}`: both come with that milestone.

## 11. Phases and the first milestone
A track of its own beside phase 1, as the hardware is ("phase number is not order"). Each step is a build or two.

| Step | What | Needs from CMDMX |
| --- | --- | --- |
| **V1 — the rig in 3D** (first milestone) | `subprojects/visualiser/` with `cmdmx-scene` and `cmdmx-viz`; connects to the daemon; a generic body per patched fixture at its place; a floor and a deck from two numbers; each fixture's live intensity and colour from IPC-58 as a cone and an emissive lens, cells per cell; an orbit camera; its own CI job | nothing |
| V2 — movement and optics | DMX decoding with the profile: pan, tilt, zoom, strobe, focus; IPC watch of all lines; Art-Net and sACN input for standalone use; orientation | tasks 1 and 4 of section 10 |
| V3 — the stage and the assistant | parametric parts, glTF import, the scene contract, `cmdmx-mcp` scene tools, `scene_snapshot`, the stage saved as MVR | — |
| V4 — MVR both ways | MVR import into CMDMX (patch + places), MVR export with generated GDTF, the visualiser standalone from MVR, GDTF bodies | tasks 2 and 3 |
| V5 — looks | gobos and prisms from GDTF wheel images, haze controls, shadows, screens and LED walls with media, NDI and zones, select in 3D | — |
| V6 — later | MVR-xchange, the Linux desk, an embedded view, more consoles' protocols if asked | — |

**Why V1 is small enough for one build:** it needs no engine change at all (IPC-58 already gives intensity and colour
per fixture and per cell, PLN-01 the places), it decodes no DMX, and its proof is visible: open *Kerk*, open the
visualiser, raise a fader, the cone in 3D lights in the right colour at the right place. Movers point straight down
until V2. Its tasks: the workspace and CI job (S), `cmdmx-scene`'s body choice and IPC snapshot reading with tests
(M), the window and drawing (M).

## 12. Open questions for the owner
Each with a recommendation.
1. **Same repository or a repository of its own?** Recommend: the same repository, `subprojects/visualiser/`, its own
   Cargo workspace and CI job. It shares crates and the harness; a split is easy later, a merge is not.
2. **Bevy as the renderer?** Recommend: yes, pinned, with Godot as the fallback if V1 cannot reach 60 fps with the
   church rig on your Mac.
3. **A window of its own, or inside the app's window?** Recommend: its own window, opened from CMDMX's menu; fits a
   second screen; an embedded view only if you miss it.
4. **The stage in an MVR file next to the show** (`Kerk.mvr`), not in the show file? Recommend: yes. The engine stays
   without 3D, and the file opens in other visualisers.
5. **Orientation (`tilt`, `roll`) and a fixture uuid in CMDMX now**, as two small tasks before V2? Recommend: yes,
   soon; both are cheap now and a migration later.
6. **Which phase label?** Recommend: a track of its own beside phase 1, as phase 10 is (IDEA-41's phase 4 becomes
   that track). V1 can start as soon as you approve this brief, in parallel with the first service.
7. **A name?** Recommend: `cmdmx-viz` as the working name; a product name when it is worth showing.
8. **Which Macs must run it?** Recommend: your home Mac is the target; the church Mac only if it keeps up (it is not
   needed during a service). Say which Mac the church has, so V1 measures there too.

## 13. Owner decisions (2026-12-11)
All eight recommendations of section 12 accepted, with these answers:
- **The name is CMDMXVIZ**, styled the same way as CMDMX (`brand.md`: the same word mark, colours and type, "by
  Colourmotion"). `cmdmx-viz` stays the name of the binary and the crate, as `cmdmx-daemon` is beside CMDMX.
- **The church Mac is a Mac mini with the same chip as the owner's MacBook Air.** V1 measures its frame rate on the
  MacBook Air; that result stands for the church Mac too.

## Sources
1. Capture, *Connectivity*: https://www.capture.se/Support/Connectivity
2. Capture, *Visualisation*: https://www.capture.se/Products/Capture/Visualisation
3. Syncronorm, Depence lighting: https://syncronorm.com/products/depence2/visualization/lighting
4. TPi, *Depence R3.1*: https://www.tpimagazine.com/elevate-your-designs-with-depence-r3-1/
5. Syncronorm, Depence overview and system integration: https://www.syncronorm.com/products/depence2/visualization/overview,
   https://www.syncronorm.com/products/depence2/show-control/system-integration
6. Vectorworks Vision help, *Data exchange for previsualization*: https://app-help.vectorworks.net/2024/Vision/2024_Vision/Vision/Data_exchange_for_previsualization.htm
7. Vectorworks, *Pre-programming and rendering your show's lighting*: https://www.vectorworks.net/newsroom/picture-this-preprogramming-rendering-your-shows-lighting
8. Vectorworks Vision 2020 help: https://app-help.vectorworks.net/2020/Vision/2020_Vision/Vision/Vision.htm
9. CAST, *WYSIWYG 2025*: https://cast-soft.com/WYSIWYG-2025/
10. CAST, WYSIWYG 2025 release notes: https://cast-soft.com/wp-content/uploads/2025/04/WYSIWYG-2025-Release-Notes.pdf
11. MA Lighting, grandMA3 *MVR*: https://help2.malighting.com/Page/grandMA3/patch_mvr/en/1.2
12. MA Lighting, grandMA3 *Import GDTF*: https://help2.malighting.com/Page/grandMA3/ft_import_gdtf/en/1.0
13. MA Lighting, grandMA3 *DMX over Ethernet*: https://help2.malighting.com/Page/grandMA3/dmx_ethernet/en/1.2
14. MA Lighting, grandMA3 *3D Viewer*: https://help.malighting.com/grandMA3/2.4/HTML/patch_3d_viewer.html
15. L8: https://l8.ltd/m/
16. Epic, *DMX MVR import and export*: https://dev.epicgames.com/documentation/unreal-engine/dmx-mvr-import-and-export-in-unreal-engine
17. Epic, *DMX quick start*: https://dev.epicgames.com/documentation/unreal-engine/dmx-quick-start-in-unreal-engine
18. Epic, *DMX overview*: https://dev.epicgames.com/documentation/unreal-engine/dmx-overview
19. BlenderDMX: https://extensions.blender.org/add-ons/open-stage-blender-dmx
20. MVR and GDTF specifications: https://github.com/mvrdevelopment/spec, https://gdtf-share.com/help/developers/mvr_1_6/
21. MVR-xchange: https://gdtf-share.com/help/developers/mvr_1_6/xchange/
22. Rust GDTF crates: https://lib.rs/crates/gdtf, https://github.com/Firionus/opengdtf
23. Bevy 0.15 release notes (fog volumes, spot lights in volumetric fog): https://bevyengine.org/news/bevy-0-15
24. Bevy example *Volumetric fog*: https://bevyengine.org/examples/3d-rendering/volumetric-fog/
25. Godot docs, *Volumetric fog and fog volumes*: https://docs.godotengine.org/en/stable/tutorials/3d/volumetric_fog.html
