# MVR test file (PAT-53, `specs/modules/patch.md`)

`GeneralSceneDescription.xml` is written for this project (no licence question), laid out as Vectorworks writes an
MVR 1.6. The tests zip it in memory with the GDTF test folders it names (`../gdtf/rgbw-par` as
`Colourmotion Test@Test RGBW Par.gdtf`, `../gdtf/spot` as `Colourmotion Test@Test Spot 300.gdtf`) into an `.mvr`.

| Fixture | What it covers |
|---|---|
| Front 1 | `u.a` address `1.1`, `FixtureID` 101, identity matrix (PLN-33's rest) at (-2, -1, 4.5) m. |
| Front 2 | Absolute address 517 (universe 2, address 5), a turned matrix: rot 90, tilt 45, roll 0 at (0, -3, 4.5) m. |
| Spot 1 | An empty `FixtureID`: the next free number. |
| Spot 2 | In the layer *Unplaced* (SHW-49): stays unplaced; its `FixtureID` 101 is taken by Front 1. |

## CMDMXVIZ's run plot (VIS-47, `specs/modules/visualiser.md`)

`make-viz-plot.py <out.mvr>` writes the visualiser run's test MVR, also written for this project and laid out as
Vectorworks writes one: a deck, two trusses and a tower as glTF objects (`SceneObject`, `Truss`, `Support`), a speaker
in 3DS only (CMDMXVIZ skips it, VIS-44), four RGBW pars (6ch, 9.1, 9.7, 9.13, 9.19) on the front truss tilted 30° toward
the back, and two movers (`../gdtf/viz-mover` with a glTF head box, 9.31 and 9.41) on the back truss. The glTF boxes are
written by the script.
