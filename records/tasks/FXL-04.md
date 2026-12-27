# FXL-04

Status: done (2026-12-27, #646)
Size: S
Group: effect-window
Spec: FX-97, 98

App: the drawing moves on layers, with *Reduce motion* and a pixel effect's live colours, and `app-cpu.sh --effect` stays in budget. Needs FXL-03.

## Built
`EffectDots` (`EffectDrawing.swift`) lays the dots over the still Canvas as layers. The box layer's local time is θ in rounds, so a
speed change only retimes the box and the dots' keyframes are built again only for another shape, size or spread. Nothing runs when
hidden (`onShow`), covered (`occlusionState`), stopped, recording, finished or with Reduce motion (`-reduceMotion YES` for
`app-cpu.sh --effect`). A pixel effect's dots follow their `OutputCell`s. An `output` delta sets all its lamps in one `CATransaction`
(`LiveOutput.set`), where each lamp used to commit alone. `--effect` reads 14.4 % of its 15 %, so there is little room.
