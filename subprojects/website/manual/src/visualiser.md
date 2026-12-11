# The visualiser

CMDMXVIZ shows the rig in 3D while you program, at home or with the lamps still down: every patched fixture hangs
where the Plan puts it, and when you raise a fader its beam lights in its colour, with a pool of light where it lands.
It reads what the console sends and changes nothing in the show.

![CMDMXVIZ: Kerk's rig lit in L126 Mauve, cones down to the deck and the floor](images/visualiser.png)

## Starting it

CMDMXVIZ is a program of its own, `cmdmx-viz`. In this first version it does not come with the app and has no menu
item yet: you build it from the source and start it from Terminal while CMDMX runs.

```bash
cd subprojects/visualiser && cargo run --release -p cmdmx-viz
```

It finds the console on its own. A window titled CMDMXVIZ opens; drag it to a second screen or make it full screen as
any window. Before CMDMX runs it says **CMDMX is not running** and keeps trying once a second. When CMDMX quits, the
last picture stays, dimmed, until CMDMX is back; then it shows the show as it is.

The stage comes from three settings, since a show does not yet say how big its stage is:

| Option | What it sets | Default |
| --- | --- | --- |
| `--deck <width>x<depth>` | The deck in metres, its front edge where the Plan's front edge is, centred left to right. 1 to 100 each. | `8x6` |
| `--deck-height <m>` | How far the room floor lies below the deck. 0 to 5. | `0.6` |
| `--ipc-port <n>` | The console's port, when it runs on another than 7319. | `7319` |

For *Kerk*: `cargo run --release -p cmdmx-viz -- --deck 10x5`.

## What it shows

- **A body per fixture**, at its place in the Plan and its height (the place's z), turned as the Plan turns it: a mover
  as base, yoke and head, a wash as a can, a bar as long as its cells, a dimmer as a fresnel, anything else as a box.
  A parked fixture has none. Fixtures not yet placed stand in a row on the floor behind the stage, with their numbers.
- **Light**: the lens glows in the fixture's colour and level. A lit fixture draws a cone of light down to the deck or
  the floor, and a pool where it lands; overlapping cones add up. A bar lights per cell. A fixture without colour
  shows warm white. Master, grand master and blackout darken it as they darken the output.

## Looking around

| Do | To |
| --- | --- |
| Drag | Orbit around the stage |
| ⇧-drag, or two fingers on the trackpad | Move the view sideways |
| Scroll wheel, or pinch | Zoom in and out |
| **F** | Back to the front view: from the audience, at eye height, 12 m from the stage |
| **P** | Show or hide the frame rate in the corner |

## Not yet

This first version shows where the lamps hang and what colour and level they give. Not yet:

- **Movement and optics.** Every fixture points straight down: pan, tilt, zoom, focus, gobos and strobe come with the
  next version. So do a fixture's tilt and roll on its truss.
- **The stage.** Only a deck and the floor; no trusses, walls or set, and no stage file.
- **Haze.** The cones stand in for it.
- **Selecting** a fixture in 3D, and screens and media.
- **Standalone use** on Art-Net or sACN from another console.
