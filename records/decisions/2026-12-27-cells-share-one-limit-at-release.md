# Cells without a Dimmer channel are held at their light, not at a factor (FIX-220)

**Decision:** while the master Dimmer of such a cell falls, the falls together may give the cell no more light than they gave at the Release, and
less as that goes down. What stays on the cell or the master is merged live and never limited. So FX-108 holds for these cells too.
**Alternatives:** a fixed factor per cell, as in #650 (three regressions); a limit per fall (light goes at once where one look lets the cell go
sooner than another); leaving it as it was, short of FX-108.
**Reasoning:** the reversal trigger of the older decision is met. In 1500 random shows without dips or effects the cells differ from the engine
before only where that one got lighter on the way out.
**Reversal trigger:** a cell that jumps, stands still or goes dark at a Release beside something that stays.

Changes: 2026-12-27 — Cells without a Dimmer channel are not held at a Release (FIX-218, owner)
