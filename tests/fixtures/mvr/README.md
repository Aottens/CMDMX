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
