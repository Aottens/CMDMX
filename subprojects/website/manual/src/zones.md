# Zones

A **zone** lays a moving picture over the rig. It is a rectangle on the plan with a stack of up to eight **layers**: a
colour wave, a ripple, text, an image, a video, a plain colour, mixed the way a picture program mixes layers. Every
fixture inside the rectangle takes the colour and level of the picture where it hangs. A zone works like a fixture: you
select it, set it in the programmer, record it into cues and palettes, and fade it on a Go. Up to 32 zones fit in a
show.

Zones need the fixtures placed on the plan (see [Rig plan](programming.md#rig-plan)). A fixture with cells,
such as an LED bar, takes part as its cells, each at its own place.

## Making a zone

On the plan (the Fixtures window's Plan or the Plan window), press **Edit**, then, in the title row's **⋯** menu:

- **Draw Zone**, and drag a rectangle over the fixtures (a blue **Zone** in the title row shows it is on; press it to
  stop). The zone is called *Zone 1*, *Zone 2*, …; it snaps to the plan
  grid (hold ⌘ for no snap).
- Or select fixtures and choose **Zone from Selection**: the zone fits around them with a quarter metre to spare.

In Edit every zone has handles: drag a **corner** to resize it, its **frame** or **name** to move it, and the round
**turn handle** above it to turn it (hold ⇧ for steps of 15°). Each drag is one step for ⌘Z. A fixture you move into a
zone joins it at once; one you move out leaves. Where two zones overlap, the one higher in the Composer's list wins.

This draws the zone flat on the stage, as seen from above. To let a picture run up and down, or to take only the truss or
only the floor, see [Zones in 3D](#zones-in-3d).

Each zone shows as a thin frame with its name. While it is lit (its Intensity above 0) the frame fills faintly with its
picture. Tap the name to select the zone.

## The Composer

The Composer with its zones is CMDMX's pixel mapper. Press **Composer** on the rail, or **Composer** in the Plan's title
row, next to Fit (in its **⋯** menu when the row is too narrow, so the title stays whole), or ⌥⌘Z, or choose
Window › Composer, to open the Composer window. It reopens where you left it.

- **Left:** the zones, each with its live picture. **New zone** makes an empty zone or one from a template (below).
- **Middle:** the chosen zone's layers as cards, the bottom layer on the left. Each card shows its own picture, its
  **opacity**, its **blend** and an **eye** that hides it. Under the cards are the chosen layer's controls: its content
  list, offset, scale, rotation, tint, brightness, contrast, speed and mask, and for a video its play mode.
- **Right:** the browser: the generators and the [media library](media.md)'s stills, videos and sources. Drag one onto
  a card to add it to that layer's content list and show it; drag it between two cards to make a new layer there.
  **Import…** adds stills and videos (MOV, MP4 or M4V; H.264, HEVC or ProRes; at most 2 GB); a tile's context menu
  has Import…, Remove and Show in Media.

The pictures run even while a zone is at Intensity 0, so you can build a look before anything lights.

A number you type in **BPM**, **Top**, **Gamma** or **Depth** is sent with Return, or with Tab as you go to the next field;
Esc keeps the old one. A number the zone cannot take goes back after half a second.

Everything you change in the Composer goes into the **programmer**, as when you set a fixture: the zone shows the
programmer's mark, Record puts it into a cue, and Clear takes it away again. Blend, contrast and the mask belong to the
layer itself and are kept with the show.

### Blends

| Blend | What it does |
| --- | --- |
| Over | covers what is below, by its opacity |
| Add | adds its light to what is below |
| Max | keeps the brighter of the two, per colour |
| Multiply | darkens: only what both have shows |
| Screen | brightens, softer than Add |

### Masks

A mask cuts a layer: **Below** shows it only where the layers below it are bright, **Rectangle** and **Ellipse** with a
soft edge, and **Image** uses an image of the show's brightness. Each can be inverted.

## Zones in 3D

A zone on the top view does not look at height: a moving head on the floor and a par hanging above it take the same part
of the picture. With the fixtures' heights set, a zone can stand upright, take only a layer of the rig, or fill the whole
space.

**Set the heights first.** In **Edit**, select the fixtures and press the softkey **Height**: type one height in metres
for all of them, or a first and a last height for an even line in selection order. Or drag them in the plan's **Front** or
**Side** view (see [Rig plan](programming.md#rig-plan)), or type Z in the patch table.

### Planes

A zone stands on a plane. Draw it in the plan view it should stand in: **Draw Zone** and **Zone from Selection** make a
zone for the view you are in. Or choose **Plane** in the Composer's header:

| Plane | Where the picture lies |
| --- | --- |
| Top | flat over the stage, the top of the picture at the back |
| Front | upright across the stage, as the audience sees it: the top of the picture at the top of the rig |
| Side | upright from front to back, seen from stage left (the audience's right) |
| Tilted | the top plane turned by its *Tilt* (the back edge up) and then its *Pan*; its outline shows in every view |
| Volume | a box of space (below) |

A zone shows on the plan in the view of its own plane. Changing the plane keeps the size you gave it, so check it in
its new view and drag it over the rig. Size a tilted zone while it is on *Top*, then choose *Tilted*.

On an upright plane a layer's *Rotation* sets which way a wave runs: a **Linear** layer at 270° runs up, at 90° down.

### Depth

A flat zone takes every fixture in its rectangle, however far in front of or behind it. **Depth** limits that: **near**
and **far** in metres from the zone, upwards for Top, towards the back for Front; leave one empty for no limit. A Top zone
with near 3 takes only what hangs 3 m or more up: the truss. With far 1 it takes only what stands on the floor. So the
floor and the truss can each have their own zone over the same part of the stage. A zone that holds only fixtures with
colour sends colour alone while **Output** is on *Auto*: choose *Both* to open the moving heads' dimmers too.

### Volumes

A **Volume** is a box in which every fixture has its own place in all three directions. Choose Volume as the plane and
the zone gets a box around the heights of the placed fixtures. It shows in all three plan views: on Top you move,
resize and turn it, in Front and Side you set its height.

Three generators are made for it, in the Composer's browser while the zone is a volume:

- **Plane3**: colour bands that slide through the space. It starts rising from the floor to the truss; *Pan* and *Tilt*
  turn the direction.
- **Sphere**: shells growing out from a centre you set with *Across*, *Deep* and *Up*.
- **Noise3**: slow clouds through the space.

*Repeat* sets how many bands or shells fit, *Zoom* how large they are or how coarse the clouds. Any other content (a video, text, a wave) draws on
the **Slice** you choose (Top, Front or Side) and runs unchanged through the third direction.

## Templates

**New zone** in the Composer offers, besides an empty zone:

| Template | What it makes |
| --- | --- |
| Colour wave | a wave through your first two colour palettes, 10 BPM |
| Ripple from the centre | rings running out from the middle |
| Text | the zone's name scrolling over a colour |
| Video | a video layer; with no video in the show yet, it asks for a file first |
| Ambilight | one NDI layer over the whole zone showing the first NDI source found (see [NDI](#ndi)) |

A zone from a template covers every placed fixture, or the selection if one is placed. It starts at **Intensity 0** in
the programmer: nothing lights until you raise it, for example with `Zone 1 @ 100 Enter`.

## Playing zones in cues

A zone's values are attributes like a fixture's: **Intensity** (its master), and for each layer *n* **Ln Opacity**,
**Ln Content**, **Ln Offset U** and **V**, **Ln Scale**, **Ln Rotation**, **Ln Tint**, **Ln Speed** and **Ln
Brightness**. They record, track, fade and release as any fixture's; masters and the Grand Master act on Intensity.

**Ln Content** picks an entry of the layer's content list. A cue that changes it crossfades from the old picture to
the new over the cue's fade time, so a cue can fade a colour wave into a video.

A fixture's own programmer values always win over a zone: set a par to red while a zone plays and it stays red until
you clear it. Where the picture is transparent, or the zone is at 0, the fixtures show what the cues give them.

## Video

A video layer plays a file of the show's media library in a loop (or once, back and forth, or held on its first frame),
at the layer's speed. A clip filmed on a phone plays the way up it was filmed. The top of the picture lies at the back
of the zone, the bottom at the front, as the audience sees it.

The decoding runs in a separate helper; if it stops, the fixtures hold the last frame and the video comes back by
itself. A show whose video file is missing still opens; the zone says which file it misses.

## NDI

An NDI layer shows a live picture from the network: a presentation computer, a video mixer or a camera that sends NDI.
CMDMX takes it in at NDI's lowest bandwidth, picture only, so it costs the network little.

CMDMX does not include NDI itself. Install the free **NDI Tools** (or the NDI runtime) from
ndi.video on the Mac that runs CMDMX. Without it the browser's NDI section says "Install the NDI
runtime to use NDI sources", and everything else works as before. The first time CMDMX looks for sources, macOS asks
whether it may find devices on your local network: allow it (or later in System Settings › Privacy & Security › Local
Network), or no source shows.

The browser's **NDI** section lists the sources it finds and refreshes every two seconds while the Composer is open.
Drag a source onto a card as any other content. A sender that holds a still picture keeps it on the rig. When a
source goes away (its sender closes or leaves the network), its layer turns transparent, so the cues' look shows
through, and the zone says which source went silent; once it sends again the picture comes back.

### The ambilight in four steps

Make the rig follow the picture on the screen, as a television's ambilight does:

1. On the presentation computer, send its screen over NDI (for example with NDI Tools' *Screen Capture*, or the
   presentation program's own NDI output).
2. In CMDMX, open the Composer and choose **New zone › Ambilight**. The zone covers the rig (or the selected
   fixtures) and shows the first NDI source found; drag another source onto its card to change it. With none sending
   it asks for the source's name, and the picture comes once that source sends.
3. Raise it: `Zone 1 @ 100 Enter`, or record it into a cue.
4. Turn the layer's **scale** and **offset** until the part of the picture you want lies over the rig; the colours
   follow the screen within a few hundredths of a second.

NDI® is a registered trademark of Vizrt NDI AB. See ndi.video.
