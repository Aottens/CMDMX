# DIP-03

Status: done (2026-12-27, #649)
Size: S
Group: effect-window
Spec: FX-110..112

App: *Adds light / Dips light* in the drawing, the **DIPS** mark on strips, in Active playbacks and in Easy; the manual's *Effects that dip*; `tests/manual/fx-dip.md` on Art-Net. Needs DIP-02, FXL-03.

## Built
The switch and the wave cut out of a full field are in `EffectDrawing.swift`; **DIPS** in `PlaybackArea.swift`, `PlaybackViews.swift` and
`EasyScreen.swift`. The app now takes a playback's live message whole (`EngineClient.storeLive`), so a new field cannot get lost in it.
`Engine::fires_only_dips` judges the cue an Easy tap would fire. The wheels have no *Top* for a dip. Run:
`tests/manual/runs/2026-12-27-DIP-01-03.md`.
