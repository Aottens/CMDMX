# The visualiser

CMDMXVIZ shows the rig in 3D while you program, at home or with the lamps still down: every patched fixture hangs
where the Plan puts it, and when you raise a fader its beam lights in its colour, with a pool of light where it lands.
Movers turn, zooms widen and strobes flash, because CMDMXVIZ reads the DMX each lamp gets and decodes it with the
fixture's profile. It changes nothing in the show.

![CMDMXVIZ: Kerk's rig lit in L126 Mauve, cones down to the deck and the floor](images/visualiser.png)

## Starting it

CMDMXVIZ is a program of its own, `cmdmx-viz`. For now it does not come with the app and has no menu item: you build
it from the source and start it from Terminal while CMDMX runs.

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

## On Art-Net or sACN, without CMDMX running

CMDMXVIZ can also show what another console sends, or what CMDMX sends on the network, without talking to CMDMX. It
then needs a CMDMX show file for the patch, the places and the profiles:

```bash
cargo run --release -p cmdmx-viz -- --show ~/Documents/CMDMX/Shows/Kerk.cmdmx.json --artnet --sacn --deck 10x5
```

| Option | What it does |
| --- | --- |
| `--show <file>` | The show file to take the fixtures from. It is only read, and read again when it changes on disk, so a save in CMDMX shows at once. |
| `--artnet` | Listens for Art-Net on port 6454. Art-Net universe (port-address) 0 is line 1, 1 is line 2, as CMDMX sends them. |
| `--sacn` | Listens for sACN on port 5568 and joins the multicast group of every line the show patches. sACN universe 1 is line 1. When two consoles send the same universe, the higher priority wins. |

`--artnet` and `--sacn` may go together; the newest frame of a line wins. Without `--show` they are refused. Both
share their port with CMDMX, so they work on the same Mac while CMDMX sends: point its Art-Net output at 127.0.0.1,
or leave it on broadcast. Frames sent to 127.0.0.1 reach one CMDMXVIZ only: for two on one Mac, use broadcast or sACN
multicast. When a line stops sending, its lamps keep their last state and the top of the window says
so, for example **line 2: no data for 5 s**.

## What it shows

- **A body per fixture**, at its place in the Plan and its height (the place's z), turned as the Plan turns it: a mover
  as base, yoke and head, a wash as a can, a bar as long as its cells, a dimmer as a fresnel, anything else as a box.
  A parked fixture has none. Fixtures not yet placed stand in a row on the floor behind the stage, with their numbers.
- **Light**: the lens glows in the fixture's colour and level. A lit fixture draws a cone of light to the deck or the
  floor, and a pool where it lands; overlapping cones add up. A bar lights per cell. A fixture without colour shows
  warm white. Master, grand master and blackout darken it as they darken the output. The light is what the lamp gets,
  so output curves, inverts and limits on a fixture show too.
- **Movement**: a mover's yoke turns with pan and its head with tilt, and its beam goes where the head points. With pan
  and tilt at half their range the head points along its rest beam: straight down for a hung fixture.
- **Hanging**: a fixture hangs as its place's rotation, tilt and roll say, so a par tilted 45° on the front truss
  aims at the stage.
- **Zoom and strobe**: the beam widens and narrows with Zoom over the profile's zoom range; a strobe flashes, from
  1 to 20 flashes a second over its range; a closed shutter is dark. A profile that calls its strobe channel Shutter
  (the Phantom 25, the beamZ Fuze) flashes the same. Values show as they arrive, without smoothing.

## Looking around

| Do | To |
| --- | --- |
| Drag | Orbit around the stage |
| ⇧-drag, or two fingers on the trackpad | Move the view sideways |
| Scroll wheel, or pinch | Zoom in and out |
| **F** | Back to the front view: from the audience, at eye height, 12 m from the stage |
| **P** | Show or hide the frame rate in the corner |

## Not yet

CMDMXVIZ shows where the lamps hang and point, their colour, level, zoom and strobe. Not yet:

- **Focus, gobos, prisms, iris and frost.** A pool has a soft edge whatever the lamp is set to.
- **Each type's own pan and tilt.** Every fixture turns the same way round; a lamp that pans the other way shows
  mirrored until fixture types bring their own (GDTF).
- **A menu item.** CMDMXVIZ is started from Terminal; the app does not start it yet.
- **The stage.** Only a deck and the floor; no trusses, walls or set, and no stage file.
- **Haze.** The cones stand in for it.
- **Selecting** a fixture in 3D, and screens and media.
