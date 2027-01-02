# CMP-02

Status: todo
Size: S
Group: compared
Spec: FX-27, CUE-51

A level stored in a later cue of a tracking list ends an effect of an earlier cue that gives a level or a colour of its own on that lamp, without *Block*. A relative effect, a movement and a dip go on. Done: lamps set to 50 % over a running wave and
recorded as the next cue stand still at 50 % when the list is played back.
`docs/research/console-comparison-effects.md`, rule A in `docs/research/tryout-captures/cmdmx/effects/trial.patch`. Do not copy that rule as it is: it looks at *absolute* only and not at the attribute, so it would also end an absolute movement
(FX-05) when a later cue stores Pan or Tilt. The owner was told that movements go on, and an absolute one was not tried: give it a test. First `records/owner/waves-in-the-church-show.md`. No release between this and FIX-291.
