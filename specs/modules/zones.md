# Module spec: zones, a composed picture on the rig (ZON)

Owner: `cmdmx-core` (zones, layers, compositing, mapping), `cmdmx-daemon` (commands, snapshot, the media helper),
`cmdmx-media` (new: a Swift helper that decodes video and NDI) and `subprojects/app` (zones on the Plan, the Composer
window). Status: **ZON-01..20 approved by owner 2026-12-10 (P2-14, IDEA-63, every recommendation accepted).** **ZON-21..28 approved by owner 2026-12-10 (P2-16, IDEA-65, every recommendation accepted).** Builds on `plan.md`
(PLN-01, PLN-27), `effects.md` (FX-84, FX-86, FX-91), `patch.md`, `programmer.md`, `cuelists.md`, `engine-merge.md`
(ENG-13, ENG-16), `ipc.md`, `showfile.md` (SHW-04), `undo.md` (UNDO-01) and `ui.md` (UI-70, UI-71). Amends ADR-014 by
ADR-015.

Behavioural reference: Onyx DyLOS (Onyx manual, *DyLOS*: *What is DyLOS*, *Quickstart*, *Zones*, *Zone Composer*,
*Effects 1 and 2*, *Mapping*, *Opacity*). A zone is a rectangle drawn on the 2D plan over the fixtures it lights; it is
a multi-part fixture whose slots (Source, Effect 1, Effect 2, Mapping) are programmed, recorded and played like any
fixture's attributes; the Zone Composer shows each slot and the result live, even while the zone is not output; mapping
puts the canvas's colour, intensity and opacity on the fixtures, and transparent pixels let a cue's look show through;
the programmer always wins over a zone. DyLOS has fixed slots with fixture numbers to remember (X.0.4, X.1.2), its
generators are factory content only, its free mode allows two zones, and a look must be recorded, played and cleared from
the programmer before it shows. grandMA3 plays a bitmap (image, video, NDI) onto a canvas over the selection grid.
CMDMX takes DyLOS's model and aims to be easier: zones drawn or made from a selection, a stack of up to eight layers of
any kind instead of fixed slots, media dragged onto a layer, a live preview on the plan, starting templates, and NDI in
from the first build so the rig can follow a projector's picture.

## Purpose
Compose a picture and lay it over the rig. A zone is a canvas on the plan; it holds a stack of layers (a colour wave, a
ripple, text, an image, a video, a live NDI picture) mixed like a picture tool mixes them, and every fixture in the zone
takes the colour and level of the picture where it hangs. A zone is programmed, recorded into cues and played from
playbacks as a fixture is, so it fades, times, releases and stacks with the rest of the show. In the church, one zone
over the whole rig fed by the presentation's NDI output makes the lamps an ambilight of the screen.

## Definitions
- **Zone:** a rectangle on the plan, `rect {x, y, w, h, rot}` in metres (x, y its centre; `rot` in degrees clockwise as
  seen from above), with a name, a handle in the patch, its members, its layers and its output settings.
- **Member:** a placed fixture, or a cell of one (PLN-27), that the zone lights.
- **Canvas point:** a member's place in the zone's own frame, (*u*, *v*) each 0–1, *u* left to right as the audience
  sees it, *v* front to back.
- **Layer:** one picture in a zone's stack: its content, opacity, blend, transform, mask and timing.
- **Content:** what a layer draws: a generator, an image, a video file or an NDI source.
- **Media:** the show's images (FX-86) and video files; **NDI source:** a live picture on the network.
- **Composite:** the colour and alpha of the stack at a canvas point after every layer.
- **Media helper:** `cmdmx-media`, a process the daemon starts and watches, that decodes video files and NDI pictures
  into small frames.

## Zones on the plan
- **ZON-01** **A zone.** `zone.create {name, rect}` makes a zone; `zone.from_selection {name}` makes one whose rect is
  the box around the selected placed fixtures and cells plus 0.25 m on each side, turned 0°. `zone.set {zone, rect}`,
  `zone.rename`, `zone.order {zone, before}` and `zone.delete`. A show holds at most 32 zones; a 33rd is refused with a
  warning. A rect has w and h of at least 0.1 m. Each zone is patched with the next free handle and no DMX address
  (ZON-07); deleting a zone takes its values out of the programmer, cues and palettes as unpatching a fixture does
  (PAT). Every change is an undo step (UNDO-01). Tests `zon_01_…`.
- **ZON-02** **Members.** A zone's members are the placed fixtures and cells whose place lies inside its rect, minus
  its `exclude` list (`zone.exclude {zone, fixtures}`, `zone.include`); a fixture with cells takes part as its cells.
  A fixture moved into the rect joins and one moved out leaves, from the next tick. A fixture inside two zones belongs
  to the one first in the zone order (`zone.order`), as DyLOS's zone priority does. Members and their canvas points
  are computed when a zone, a place or the order changes, never per tick (FX-13). A zone without members still
  composes (its preview shows) and outputs nothing. Tests `zon_02_…`.
- **ZON-03** **Canvas points.** A member's (*u*, *v*) is its place turned by −`rot` around the rect's centre, then
  scaled so the rect's left front corner is (0, 0) and its right back corner (1, 1). Unlike FX-82 the canvas does not
  follow the members: a zone over the whole stage keeps its picture when a fixture is parked. Tests `zon_03_…`.

## Layers and content
- **ZON-04** **The stack.** A zone has 0 to 8 layers, bottom first (`zone.layer_add {zone, content, at?}`,
  `zone.layer_remove`, `zone.layer_move`). Each layer has `opacity` (0–100 %, default 100 %), `blend` (`Over`, `Add`,
  `Max`, `Multiply`, `Screen`; default `Over`), a transform (`offset` *u*, *v* each −1 to 1, `scale` 10–1000 %,
  `rotation` 0–360°, around the canvas centre), `tint` (a colour multiplied in, default white), `brightness` (−100 to
  100 %) and `contrast` (0–200 %), `speed` (−400 to 400 %, default 100 %, scaling the content's own rate) and a `mask`
  (ZON-06). `zone.layer_set {zone, layer, param, value}` sets one value. Tests `zon_04_…`.
- **ZON-05** **Compositing.** At each canvas point the layers are drawn bottom to top in linear target RGB (PBK-15)
  with alpha: a layer's colour *c* and alpha *a* (its content's alpha times its opacity and mask) act on the colour
  below *v* as: `Over` *v* + *a*(*c* − *v*); `Add` *v* + *a*·*c*; `Max` *v* + *a*(max(*v*, *c*) − *v*); `Multiply`
  *v* + *a*(*v*·*c* − *v*); `Screen` *v* + *a*(1 − (1 − *v*)(1 − *c*) − *v*); the alphas combine as *A* + *a*(1 − *A*).
  The bottom is transparent black. Each component is clamped to 0–1 after each layer. Tests `zon_05_…`.
- **ZON-06** **Masks.** `mask` is `None`, `Below` (this layer shows only where the layer below it is bright: alpha times
  the brightness of the composite below), `Shape` (a rectangle or ellipse with `softness` 0–100 %, in the layer's
  transform) or `Image` (an image of the show, its brightness as alpha), each with `invert`. Tests `zon_06_…`.
- **ZON-07** **Content.** A layer's `content` is one of:
  - `Solid`: one colour or a colour palette reference (a gel palette stays a reference, PAL).
  - The generators of FX-84 with their parameters: `Linear`, `Radial`, `Sweep`, `Noise`, `Text`, `Image`; their clock is
    the layer's, at the zone's BPM (`zone.set {bpm}`, default 30, or a speed master) times the layer's `speed`.
  - `Video`: a video file of the media library (ZON-12) with `mode` `Loop` (default), `Once`, `Bounce` or `Hold`
    (the first frame); `Once` ends on its last frame.
  - `Ndi`: an NDI source by name (ZON-14); while it sends nothing the layer is transparent and the zone says so once.
  A generator's and an image's alpha is 1; a video's and NDI picture's alpha is 1 unless the frame carries alpha.
  Content changes through `zone.layer_set {param: "content"}`. The same inputs give the same composite (FX-12); time
  enters as a parameter. Tests `zon_07_…`.

## Playing a zone
- **ZON-08** **A zone is a fixture.** A zone's handle selects it in the programmer like any fixture (`Zone 1` on the
  keypad, its key in the Fixtures window and on the plan). Its attributes, in the profile *Zone* the daemon makes for
  it: `Intensity` (I group: the zone's master, 0–100 %), and per layer *n* (`L1` … `L8`, existing layers only) the
  attributes `Ln Opacity` (I), `Ln Content` (G: a content index from the zone's content list, ZON-09), `Ln Offset U`,
  `Ln Offset V`, `Ln Scale`, `Ln Rotation` (P), `Ln Tint` (C), `Ln Speed` (FX) and `Ln Brightness` (B). Values are set
  by the keypad, wheels and the Composer, recorded into cues and palettes, faded on a Go, released, tracked and held by
  masters as any fixture's (HTP on `Intensity` and `Ln Opacity`, LTP on the rest). A zone has no DMX output of its own.
  Tests `zon_08_…`.
- **ZON-09** **Content in cues.** Each layer keeps a content list (up to 64 entries, `zone.content_add {zone, layer,
  content}`); `Ln Content` picks an entry. On a Go that changes `Ln Content`, the layer crossfades from the old content
  to the new over the cue's fade time for that attribute (both drawn, the new one's alpha rising), so a cue can fade a
  video into a colour wave; with no fade time it changes at once. Tests `zon_09_…`.
- **ZON-10** **Mapping onto the fixtures.** A zone's `output` is `Colour`, `Dimmer` or `Both` (default: `Colour` when
  every member has a colour, else `Both`). With *e*, *A* the composite at a member's point and *m* the zone's
  `Intensity`: `Colour` sets the member's colour to lerp(*below*, *e*, *m*·*A*); `Dimmer` sets its dimmer to
  lerp(*below*, *l*·`top`, *m*·*A*), *l* the brightness of *e* (its highest component) and `top` 0–100 % (default
  100 %); `Both` does both. A member without colour takes `Dimmer` alone. Under `Dimmer` or `Both` a fixture that takes part as its cells has its own Dimmer, which
  the cells' light passes, opened to full by the highest *m*·*A* of its cells (lerp(*below*, 1, …)); the cells keep *l*·`top` (FIX-35). `gamma` (0.5–3, default 1) shapes *l* and
  each colour component before mapping. The member's colour then goes through the fixture's own colour handling (its
  profile, ENG-21), so a lamp with a white emitter makes the picture's white with it, at the emitter's own colour
  temperature; a zone has no white setting (owner decision 10). *below* is the member's value from the playbacks and
  effects (ENG); values in the programmer for that member's attribute win over
  the zone, as DyLOS's programmer does. Then ENG-16's clamp. A zone at 0 % or with nothing opaque leaves its members
  as the playbacks have them. Tests `zon_10_…`.
- **ZON-11** **Safety and the tick.** Per tick the core samples only the members' canvas points (no full raster),
  allocates nothing (ENG-13), and reads each video or NDI layer's newest frame by bilinear sampling. Eight layers over
  2000 points stay within a tick's budget (benchmark, `#[ignore]`). A malformed zone in a show is refused at load for
  that zone only, with a warning (FX-28). Every older scenario gives its old bytes. Tests `zon_11_…`.

## Media and NDI
- **ZON-12** **The media library.** `media.import {path}` copies a video file (MOV, MP4, M4V; H.264, HEVC or ProRes; at
  most 2 GB) into `~/Documents/CMDMX/Media` and adds `{id, name, file, sha256, width, height, duration, fps}` to the
  show; images stay in the show as FX-86 says. `media.rename`, `media.remove` (refused while a layer's content list uses
  it, naming the first). A show whose file is missing loads; its layers show transparent and the zone warns once, naming
  the file; `media.relink {media, path}` points it at a file again, checked by its hash. Tests `zon_12_…`.
- **ZON-13** **The media helper.** The daemon starts `cmdmx-media` (Swift, AVFoundation, in the app bundle) when the
  show first has a `Video` or `Ndi` layer, and stops it when none is left. The daemon asks it for a stream per layer
  (file or NDI source, the frame size the zone needs: at most 256 px on the long side) and reads frames from a shared
  memory ring, newest first, at most 30 per second. The daemon is the only one to talk to it; the core gets frames as
  input with the tick's time. If the helper stops, hangs (no frame for 2 s while one is due) or sends a malformed frame,
  the daemon holds each layer's last good frame, keeps ticking, logs once, and restarts it after 1, 2, 4 … 30 s.
  A video's position follows the layer's clock, so a restart picks up where the show is. Tests `zon_13_…` (daemon side
  with a fake helper) and `tests/manual/zones.md`.
- **ZON-14** **NDI.** The helper loads the NDI runtime at run time from where NDI's installer puts it; CMDMX ships no
  NDI library. Without it the NDI picker says "Install the NDI runtime to use NDI sources" with a link to ndi.video, and
  everything else works. `ndi.sources` lists the sources found on the network (refreshed every 2 s while the picker is
  open). A layer receives its source in NDI's lowest bandwidth, video only, as small as ZON-13 asks. An NDI picture
  reaches DMX within 100 ms of arriving at 30 fps (measured in the home run). The NDI picker, the About window and the
  manual's NDI section carry "NDI® is a registered trademark of Vizrt NDI AB" and a link to ndi.video. Tests `zon_14_…`
  (daemon side) and `tests/manual/zones.md`.
  *How (ZNB-05):* the helper looks for `libndi.dylib` in `$NDI_RUNTIME_DIR_V6`, `$NDI_RUNTIME_DIR_V5`, `/usr/local/lib`
  and `/Library/NDI SDK for Apple/lib/macOS`, then in the apps of NDI Tools (`/Applications/NDI *.app/Contents/
  Frameworks`, `libndi.dylib` or `libndi_advanced.dylib`: NDI Tools on the Mac installs no shared runtime), and loads
  it with `dlopen`. `open` takes `source {"kind":"ndi","name":…}`;
  the helper receives it at the lowest bandwidth in RGBA, audio dropped, and writes each new frame fitted into
  `max_side`, and republishes the last one every 0.5 s while the receiver is connected (a sender with a still picture
  sends it once). With no connection to the source for 1 s, or no picture 1 s after opening, the ring's `status` is 2
  (silent) and the helper writes a 1 × 1 transparent frame every 0.5 s, so a hang stays a hang; a frame clears it. `status` 1 on an NDI stream is a source
  that cannot be had (no runtime). Either way the core's `ndi_set_silent` makes the layer transparent and warns once,
  and the zone's `status` says `NDI source silent: <name>`; the helper is not restarted for it.
  `cmdmx-media --ndi-find` prints `{"available":…,"sources":[…]}` once a second (`available` false: no runtime, printed
  once, then it exits). The daemon runs it while a client sent `ndi.sources` in the last 10 s (the picker sends it every
  2 s while open) and keeps the last list as live state, which the snapshot and an `ndi` delta carry.
  *Ambilight* is `template: "Ambilight"` with an optional `ndi` source name; without one it takes the first source of
  that list, and with none it is refused, "No NDI source found". A video's `preferredTransform` turns its frames
  upright (a phone's portrait clip plays portrait).

## On the wire and in the show
- **ZON-15** **Zones on the wire** (IPC-72). The snapshot and deltas carry `zones` (id, name, handle, rect, order,
  members as `[fixture, cell?, u, v]`, `exclude`, `bpm`, output settings, layers with every parameter and content list,
  and `status`: warnings such as a missing file or a silent NDI source), `media` (the library with a 64 × 64 thumbnail
  per video) and `ndi` (`available`, `sources`). `zone.preview {zone, on}` subscribes the caller to a 64 × 64 preview of
  each layer and the composite of that zone, at most 10 per second, drawn by the daemon from the same core as the
  output (the app draws no picture of its own, ARCHITECTURE); unsubscribed, none is made. The commands of ZON-01, 02, 04,
  09, 12 and 14 are new (UNDO-04's table: all but `zone.preview` and `ndi.sources` are undo steps). Tests `ipc_72_…`.
  *How (ZNB-03):* `zone.preview {zone, on}` is per client and per zone (a client may watch several zones; the
  connection's end ends them); an unknown zone is a warning. While on, the daemon sends that client, between ticks and
  only when a picture or a value changed, `{"type":"zone_preview","zone":2,"size":64,"intensity":0.0,"composite":"…",
  "layers":[{"image":"…","opacity":1.0,"content":0,"offset":[0,0],"scale":1.0,"rotation":0.0,
  "tint":{"r":1,"g":1,"b":1},"speed":1.0,"brightness":0.0}]}`: each `image` (and `composite`) the base64 of 64 × 64
  8-bit RGBA, rows top first (the top row is the back of the canvas, *v* = 1), pixel (*x*, *y*) sampled at
  *u* = (*x* + ½)/64, *v* = 1 − (*y* + ½)/64, colour and alpha × 255 rounded; the values are the zone fixture's of the
  last tick, decoded as ZON-04 gives them (`content` the entry drawn, the one faded into past half way). A layer's
  `image` is the layer alone over transparent black at full opacity, its mask applied (`Below` as if under white); the
  composite is ZON-05's. A video's `thumbnail` (base64 PNG of its first frame fitted into 64 × 64, made by the helper's
  probe at import) is saved with the media entry; an entry without one shows none. Tests `zon_15_…`.
- **ZON-16** **Schema 27** (SHW-43). The show gains `zones` and `media`; an older show loads with none, and an older
  release refuses a show of schema 27 with SHW-04's message. Tests `shw_43_…`.

## In the app
- **ZON-17** **Zones on the Plan.** The Plan view and window (PLN-10, PLN-28) draw each zone as a thin frame with its
  name and, while it outputs, a faint fill of its composite. In Edit, **Zone** on the Plan's softkeys draws a new zone
  with a drag; a zone's frame has handles to move, resize and turn it; **Zone from selection** makes one around the
  selection. Tapping a zone's name selects the zone fixture. Tests: the hand check.
- **ZON-18** **The Composer window.** **Composer** (on the Plan's title row and ⌥⌘Z; ⇧⌘Z is redo, UNDO-18, DECISIONS 2026-12-10) opens a window: the zones down the
  left, each with its composite preview; the chosen zone's layers across, bottom left to top right, each a card with its
  live preview, opacity, blend and an eye to hide it; under them the chosen layer's controls (content, transform, tint,
  brightness, contrast, speed, mask, mode) and its content list. Media, generators and NDI sources sit in a browser on
  the right; dragging one onto a layer card adds it to the layer's content list and picks it, dragging it between cards
  adds a layer there. The previews run whether or not the zone outputs (its Intensity may be 0), as DyLOS's Composer
  does. Changes go through the programmer (ZON-08) and show the usual programmer marks. The window reopens where it was,
  per Mac, as PLN-30. Within UI-70's budget with the Composer open (`scripts/app-cpu.sh --composer`). Tests: the hand
  check.
- **ZON-19** **Templates.** **New zone** in the Composer offers, besides an empty zone: *Ambilight* (one `Ndi` layer
  over the whole canvas, `Colour` output, the first NDI source found), *Colour wave* (a `Linear` layer through two
  colour palettes, 10 BPM), *Ripple from the centre* (`Radial`), *Text* (`Text` over a `Solid`) and *Video* (an empty
  `Video` layer that asks for a file). A template sets the layers and leaves the zone at Intensity 0 in the programmer,
  so nothing lights until the operator raises it. Tests `zon_19_…` (daemon side).
  *How (ZNB-03):* `zone.create` and `zone.from_selection` take `template` (`ColourWave`, `Ripple`, `Text`, `Video`;
  none is an empty zone) and, for `Video`, `media` (default: the library's first video; refused with an empty library,
  "Import a video first", and the Composer then asks for a file and makes the zone once it is in). `zone.create` without
  `rect` takes the box around every placed fixture plus 0.25 m on each side, or 4 × 3 m around (0, 0) when none is
  placed. The colours of *Colour wave* and *Ripple* are the global colours of the first two colour palettes by number,
  else LEE 105 *Orange* and LEE 119 *Dark Blue*; *Text* is a `Solid` of the first of those with a `Text` layer (white
  on black, blend `Max`) showing the zone's name. A zone, its template and its Intensity 0 are one undo step.
- **ZON-20** **Manual and run.** The manual gains *Zones* (on the *Shapes and effects* page or its own): what a zone is,
  drawing one, the Composer, recording into cues, video and NDI with the trademark line, and the ambilight in four steps.
  `tests/manual/zones.md` on Art-Net (Claude listens): a zone from a selection, two layers blended, a cue fading a
  colour wave into a video, a fixture with a programmer value winning over the zone, the helper killed during a video
  (the last frame holds and it comes back), and an ambilight from an NDI test pattern sender with the latency measured.

## Questions for the owner (P2-14)
1. **A zone is a fixture** with a handle and attributes, programmed and recorded like any fixture (ZON-08).
   *Recommended*: it is how DyLOS does it and what you asked for ("a playback"): cues fade it, playbacks hold it,
   masters and release work, nothing new to learn. Not chosen: a media playback of its own beside cues.
2. **The order of who wins** on a member: playbacks and effects, then the zone by its Intensity and alpha, then the
   programmer (ZON-10). *Recommended*, as DyLOS: a transparent part of the picture shows the cue's look, and touching a
   fixture in the programmer always works.
3. **Up to eight layers of any kind** per zone and up to 32 zones (ZON-01, 04). *Recommended*: more than DyLOS's fixed
   four slots and five zones; the limits keep the tick budget known.
4. **Content in cues crossfades** from the old picture to the new over the cue's fade (ZON-09). *Recommended*: a cue
   that changes a video into a colour wave fades instead of cutting.
5. **Video files live in `~/Documents/CMDMX/Media`**, not inside the show file, found again by their hash (ZON-12).
   *Recommended*: a show of several GB does not autosave every few seconds. Moving a show with its media to another Mac
   comes with a later *Save with media* (one folder), noted under IDEA-63.
6. **A media helper process in Swift** decodes video and NDI (ZON-13). *Recommended*: AVFoundation decodes H.264, HEVC
   and ProRes in hardware with no new dependency; a crash in a decoder cannot stop the daemon's output; the daemon stays
   the only one with show I/O. Not chosen: decoding in the Rust daemon through FFmpeg (a large C dependency in the
   process that drives DMX).
7. **The NDI runtime is installed by the user**, not shipped (ZON-14). *Recommended*: as DistroAV (OBS) does; no NDI
   library in the DMG, so NDI's licence terms (royalty-free, but its EULA ships only with the SDK and its fit with this
   project's licence, IDEA-21, is not yet read) do not touch the release. Everything but NDI works without it.
8. **Pixel effects stay** (FX-82..90): a quick moving look on a selection, from the Looks window. Zones are the composed
   picture over the rig. ADR-015 records this and amends ADR-014. *Recommended.*
9. **The service candidate is cut before zones land.** Zones change the show schema to 27, and a show saved on a newer
   build does not open on an older release. *Recommended*: the app on this Mac stays on today's build while *Kerk* is
   programmed; the candidate is tagged on the last main commit before ZNB-01 merges, whenever you say the word; zones
   builds go on meanwhile.

## Builds (P2-14)
- **ZNB-01** alone (L): core, show and daemon: zones, members, canvas points, layers with generator, image and solid
  content, compositing, masks, mapping and its place in the merge, schema 27, the zone commands and snapshot
  (ZON-01..07, 10, 11, 15 without previews, 16).
- **ZNB-02** alone (M): the zone as a fixture: its profile and handle, the programmer, cues, palettes, fades, release
  and the content crossfade (ZON-08, 09). Needs ZNB-01.
- **ZNB-03** alone (L): the app: zones on the Plan, the Composer window with previews, templates; the manual's zones
  page without video (ZON-15 previews, 17..19, 20 in part). Needs ZNB-02.
- **ZNB-04** alone (L): `cmdmx-media` with video files, the media library and the daemon's helper watch
  (ZON-07 `Video`, 12, 13). Needs ZNB-01; can run beside ZNB-03 (different files).
- **ZNB-05** alone (M): NDI in the helper, the NDI picker, the *Ambilight* template, the manual's video and NDI part and
  the home run `tests/manual/zones.md` (ZON-14, 19 *Ambilight*, 20). Needs ZNB-03 and ZNB-04.

## Owner decisions (P2-14, 2026-12-10: every recommendation accepted; 10 added the same day)
1. A zone is a fixture with a handle and attributes, programmed and recorded like any fixture (ZON-08).
2. Playbacks and effects first, then the zone by its Intensity and alpha, then the programmer (ZON-10).
3. Up to eight layers of any kind per zone, up to 32 zones (ZON-01, 04).
4. A change of content in a cue crossfades over the cue's fade (ZON-09).
5. Video files live in `~/Documents/CMDMX/Media`, found by hash; *Save with media* comes later (IDEA-63).
6. A Swift media helper decodes video and NDI (ZON-13).
7. The NDI runtime is the user's install; CMDMX ships no NDI library (ZON-14).
8. Pixel effects stay beside zones; ADR-015 amends ADR-014.
9. ~~The service candidate is tagged on the last main commit before ZNB-01 merges.~~ Amended by the owner 2026-12-10:
   zones never wait on the candidate; ZNB-01 merges when it is ready, and the candidate is cut from main (with
   schema 27) whenever the owner says the word.
10. **`white` leaves ZON-10** (owner, 2026-12-10: "Eigenschap van de lamp klinkt goed, hoe het resultaat het mooist
    wordt!"). The colour temperature of a white emitter is a property of the lamp, from its profile's colour handling,
    not a zone setting; a member's colour goes through the fixture's own conversion, so a lamp with a white emitter
    uses it for the picture's white.

## Zones in 3D (IDEA-65, P2-16; approved by owner 2026-12-10)
A zone above is a rectangle on the top view: height plays no part, so a mover on the stage floor and a par above it in
the truss take the same pixel. DyLOS places a zone's canvas in 3D space (*Placing the Canvas in 3D Space*: rotation,
position and size per axis); Madrix maps volumes with generators that live in 3D. CMDMX takes both in two steps: a
canvas that stands in space, then volumes. Every fixture's height is `place.z` (PLN-01), already in the show.
- **ZON-21** **A canvas that stands in space.** A zone gains `plane`: `Top` (default, as ZON-01..03), `Front` (the
  canvas stands across the stage facing the audience: width along x, height along z), `Side` (width along y, front to
  back as seen from stage left, height along z) or `Tilted {pan, tilt}` (the `Top` plane turned by `tilt` about x, then
  by `pan` about z, degrees). The rect becomes `{x, y, z, w, h, rot}`: its centre in metres and its size in the plane,
  `rot` turning it within the plane; a `Top` zone's z is the height its depth range (ZON-22) is measured from. A
  member's canvas point is its place projected straight onto the plane (along the plane's normal) in the rect's frame;
  on `Front`, `Side` and `Tilted` the picture stands upright: *u* left to right as seen from in front of the plane, *v*
  from the bottom (0) to the top (1), so an image's top row lights the top of the rig. `Top` keeps ZON-03. Tests
  `zon_21_…`.
- **ZON-22** **Depth range.** A zone gains `depth {near, far}`, metres along the plane's normal from the plane (for
  `Top` upwards, for `Front` towards the back), each optional; a member lies in the zone only when its projection falls
  in the rect and its distance in the range. A `Top` zone with `depth {near: 3}` takes only what hangs 3 m or more above
  the zone's z (the truss), one with `depth {far: 1}` only what stands on the floor. ZON-02's order decides between
  zones as before. Tests `zon_22_…`.
- **ZON-23** **Volumes.** A zone with `plane: Volume` has `box {x, y, z, w, d, h, rot}` and gives each member a point
  (*u*, *v*, *w*) in 0–1 (*w* bottom to top). A 2D content draws on `slice` (`Top`, `Front` or `Side`, default `Front`)
  and runs unchanged through the third axis. Three contents live in 3D: `Plane3` (the bands of `Linear` across a
  direction given by `pan` and `tilt`, sliding one repeat per cycle: a wash rising from the floor to the truss),
  `Sphere` (the bands of `Radial` as shells out from `centre` (*u*, *v*, *w*)), and `Noise3` (value noise in 3D, as
  FX-84's `Noise`). Layers, blends, opacity, tint and timing are as ZON-04..05; a mask acts in the slice. The same
  inputs give the same composite (FX-12). Tests `zon_23_…`.
- **ZON-24** **The tick.** Members' points in 2D or 3D are computed when a zone, a place or the order changes (FX-13);
  per tick the core samples only those points and allocates nothing (ENG-13). Eight layers of `Noise3` over 2000
  points stay within a tick's budget (benchmark, `#[ignore]`). Tests `zon_24_…`.
- **ZON-25** **On the wire and in the show** (IPC-74, SHW-45). Zones carry `plane`, `depth`, `box`, `slice`; members
  carry `[fixture, cell?, u, v, w?]`; `zone.set` takes them; the catalogue lists the 3D contents. Schema 29: an older
  show loads with every zone on `Top` and no depth range, and plays as before; an older release refuses a show of
  schema 29 with SHW-04's message. If ZDB-01 merges before MLB-01, it takes schema 28 and MLB-01 29; the ids stay.
  Tests `ipc_74_…`, `shw_45_…`.
- **ZON-26** **The Plan in three views.** The Plan view and window (PLN-10, PLN-28) gain a switch **Top · Front ·
  Side**: Front draws every placed fixture at (x, z) as the audience sees the rig, Side at (y, z); symbols, colours,
  selection, box select and Edit work in each view as on Top, and a drag in Front or Side changes x and z or y and z.
  A zone shows in the views where it stands (a `Top` zone on Top, a `Front` zone on Front; a volume on all three as its
  box) and is drawn with **Zone** in the view it should stand in. **Arrange › Height** sets z on the selection (one
  value, or a line from a first to a last height). Tests: the hand check; the engine's part `zon_26_…`, `ipc_74_…`.
  *How (ZDB-03):* `patch.arrange` takes `shape: "height"` with `first` and an optional `last`: the placed fixtures of
  the selection, in selection order, get `first`, or even steps from `first` to `last`; unplaced ones are skipped.
  `zone.create` and `zone.from_selection` take an optional `plane` (default `Top`), so a zone drawn or made in a view
  is one undo step; **Zone from Selection** boxes the fixtures as the view shows them. A fixture's other coordinate
  stays in a drag; one placed from the strip in Front or Side takes 0 for it, and so does a zone drawn there. A volume
  is moved, resized and turned on Top; in Front and Side its frame is the box's extent, its corners change the height
  (and the width while the box stands square), and it has no turn handle. A `Tilted` canvas has no view of its own: the
  engine sends its four `corners` (x, y, z), every view draws the outline they make, and a drag moves it; its size is
  set on `Top`, its tilt in the Composer. Each view opens fitted.
- **ZON-27** **In the Composer.** A zone's header gains **Plane** (Top, Front, Side, Tilted with two wheels, Volume),
  **Depth** (near and far, empty for none) and, for a volume, **Slice**; the browser's generators gain *Plane3*,
  *Sphere* and *Noise3* when the zone is a volume. The canvas preview of a `Front` zone stands upright. Tests: the hand
  check; the engine's part `zon_27_…`.
  *How (ZDB-03):* choosing Volume on a zone without a box gives it one: the rect's own sides, and for the other axis
  the placed fixtures' extent plus 0.25 m on each side (2 m around the rect with none placed); a box it had comes back.
  Loading a volume without a box is still refused. A change between flat planes keeps the rect's numbers. A volume shows
  no Depth (ZON-22 plays no part in it). A 3D content's own controls are *Pan* and *Tilt* (`Plane3`), *Centre*
  (`Sphere`), *Repeat* and *Zoom*; the browser's `Plane3` starts at tilt 90, so it rises.
- **ZON-28** **Manual and run.** The manual's *Zones* gains *Zones in 3D*: planes, the depth range, volumes, the Plan's
  views and setting heights. `tests/manual/zones-3d.md` on Art-Net (Claude listens), on a copy of *Kerk* with the
  movers at z 0 on the stage and the truss fixtures at their real heights: a `Front` zone with a `Linear` wipe at 270°
  runs from the movers up to the truss and at 90° down, as angles turn clockwise (FX-83) (amended 2026-12-16, owner);
  a `Top` zone with `depth {near: 3}` lights only the truss; a volume with a `Sphere` grows from the middle of the
  stage; a `Plane3` rises from floor to truss.

## Questions for the owner (P2-16)
1. **A canvas on a plane** (Top, Front, Side, Tilted) before free 3D placement (ZON-21). *Recommended*: four choices
   cover the stage; Tilted covers the rest; nothing to aim in 3D by hand.
2. **A depth range** to take only the truss or only the floor (ZON-22). *Recommended*: the movers on the stage and the
   pars in the truss can each get their own zone, or share one Front zone.
3. **The Plan gets Front and Side views** (ZON-26), where height zones are drawn and heights are set by dragging.
   *Recommended*: setting z by number for 39 fixtures is slow and a Front zone cannot be drawn on the top view.
4. **Volumes in a second build** (ZON-23). *Recommended*: planes give the church look first; volumes follow at once.
5. **The heights of *Kerk*:** give the truss heights (the front truss and the back truss, floor to the bar) and the
   stage height of the movers; the assistant sets them before ZDB-03's run. *Recommended.*
6. **Movers aimed from a picture** (pan and tilt from a zone) stay out: a different idea, captured only on your word.

## Builds (P2-16)
- **ZDB-01** alone (M): core, show and daemon: planes, projection, depth range, schema 28, `zone.set` and the snapshot
  (ZON-21, 22, 24 for planes, 25). Can run beside MLB-01.
- **ZDB-02** alone (M): volumes, slices and the 3D contents `Plane3`, `Sphere`, `Noise3`, the benchmark (ZON-23, 24).
  Needs ZDB-01.
- **ZDB-03** alone (L): the app: the Plan's Front and Side views, Arrange › Height, drawing zones in a view, the
  Composer's plane, depth, volume and 3D contents; the manual and the run on *Kerk*'s copy (ZON-26..28). Needs ZDB-02. With **FIX-33**
  (the Plan's title row is too cramped) in its own commit: the view switch lands in the same row.

## Owner decisions (P2-16, 2026-12-10: every recommendation accepted)
1. A zone's canvas stands on a plane (Top, Front, Side, Tilted) before free 3D placement (ZON-21).
2. A depth range takes only the truss or only the floor (ZON-22).
3. The Plan gets Front and Side views (ZON-26).
4. Volumes come in a second build, ZDB-02 (ZON-23).
5. The owner gives *Kerk*'s truss and stage heights; the assistant sets them before ZDB-03's run.
6. Movers aimed from a picture stay out; captured only on the owner's word.
