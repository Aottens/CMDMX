# DIP-01

Status: done (2026-12-27, #649)
Size: M
Group: effect-window
Spec: FX-105..109, SHW-54

Core and show: a playback's dimmer effect with `Multiply` dips the merged level by the rules on priority, several dips, the fader, Swop, release, Go and Move In Dark, and an older show keeps its light; tests `fx_105_…` to `fx_109_…`, `shw_54_…`, scenarios `FX-105-*.json` and `FX-108-*.json`. Needs P1-49.

## Built
A playback's entry with *Multiply*, absolute, on HTP attributes only is a dip (`Entry::htp_only`, `is_dip`, `Role::Dip` in `engine.rs`): it
gives no level of its own but a factor, `dip_factor` (the lowest one wins), over what is merged at its priority and lower. `with_effect` splits
the merge by `Parts`. A released dip goes on in `CueFx.falling` (`DipFall`), its clocks running, until its light is back; its playback is off
by then. `settle_swop` makes a Swop on a playback that only dips a Flash. Schema 35 turns the older *Multiply* of a playback into *Over*
(`keep_dimmer_light`). A Release lets every level that the playback's own dimmer effect drives fall from where it stands on stage, not only
a dipped one. Limits: a virtual cell Dimmer is dipped whole; after a timeline jump no dip is still on its way out. `fx_112_golden.txt` holds
bytes of the engine before this build: never make it anew.
