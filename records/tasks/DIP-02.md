# DIP-02

Status: done (2026-12-27, #649)
Size: S
Group: effect-window
Spec: FX-110, 111

Core and daemon: `light` in `effect.set` and the entries, `dips` and `holds_dip` on a playback, the dip in `explain`, the `dark` flag of a dip; tests `fx_110_…`, `fx_111_…`. Needs DIP-01.

## Built
`EffectSet::Light` sets mode and blend as one undo step; `EffectView.light` is null for an entry that cannot dip. `Engine::dips` is live and stays
true while a released dip fades out, `holds_dip` looks at the stored cues. `Modifier::Dip` names the deepest dip that took light away, out of
the merge through one `Cell`. For a dip `dark` counts a chase of another playback as light, whatever its phase.
