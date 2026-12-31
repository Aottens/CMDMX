# Letting go from the light on stage: a trial model
Question (owner, 2026-12-30): is a simpler way of letting go clearly better than the one of PR 679 (LGT-02)? A model only; nothing in CMDMX changed.

**A second round (2026-12-31) tried another design, in which a look that goes stays in the merge, and comes to another advice: `../letting-go-simple.md`;
how it was run is at the end of this file. What follows is the first round, on gliding from the light on stage.**

**Answer: no, not clearly.** The letting go itself gets simpler and does not jump at all. But a lamp then only knows how bright it was, not whose
light it was, and that comes back as rules for everything that happens *during* a glide. Advice: keep PR 679, and use what is good here for FIX-302 and 303.

## The rule
At a Release, a playback group or a timed Clear each lamp, and each cell as master × cell, remembers its light, and
`out = held × left + live × (1 − left)`, `left` from 1 to 0 over the release time; `live` is the ordinary merge of what stays. It starts only where letting go
changes the light. Several let go in one tick are one moment; the highest priority sets the time.

## How it was tried
`src/model.rs` is the rule with a merge of its own; `src/main.rs` plays the same random shows on it and on the engine of commit 766dc64f; `src/points.rs` has the
examples below. The shows are those of `jumps` in `fx_dip.rs`, draw for draw: the engine jumps in 25 of the first 300 seeds with the hand, exactly the 16 + 9
its test allows. *Rich* adds fades in, dips that move, relative effects, looks let go together and faders pulled to 0.
Until the first letting go the two merges agree on all but 0.004 % of the lights, in the rich shows 0.2 %, nearly all with relative effects.

    CARGO_TARGET_DIR=<one of your own> ./run.sh 1500      # the table, about 15 s after the build
    <target>/release/release-from-output points           # the examples

## Numbers
Shows (of 3000 of each kind) with a jump of more than 20 of 255 in one tick on which nothing comes on; *late* = shows in which a look that is fully in, above
all else, does not show its level.

| Shows | engine of PR 679 | the bare rule | with *comes in over* |
|---|---|---|---|
| looks and dips | 16, worst 139 | **0**, late 160 | 0, late 0 |
| the same with the hand | 118, worst 255 | **0**, late 303 | 0, late 0 |
| rich | 65, worst 180 | 2, late 91 | 4, late 0 |
| rich with the hand | 153, worst 252 | 3, late 227 | 7, worst 131, late 0 |

- The jumps of the bare rule in the rich shows that were looked at are the merge's own as a look comes in, not a letting go. *Comes in over* adds a few.
- 6000 shows of the first kind gave 28 on the engine; FIX-303 says 35. The difference was not looked into.
- Lighter while nothing below gives light (over 2 of 255): engine 17, 131, 78, 225 shows, most of those looked at by a few steps; bare rule 1, 2, 8, 17.
- Order within a tick: no difference when handled as one moment; one after the other it differs in 20 of 107 shows, rich 507 of 1520. So the engine still has to
  gather what is let go within a tick, as PR 679 does.
- The test catches faults: gliding from the full level gives 2725 jumping shows of 3000, forgetting a running glide 1567.
- With Blind on for a while (`hand-blind`, 3000 shows): engine 330, bare rule 13. The three of those 13 that were looked at are cuts that were asked for (Blind
  off without a fade lets go of the hand) and that come over the few ticks an older glide had left: point 1 again.
- **A blind spot:** a tick on which something comes in is not counted, and faders that move part of the way are not in the random shows. 2 and 6 below are there.

## The hard points
In %. *Model* has *comes in over* and never shortens a running glide, unless it says otherwise.

1. **Two let go, different times.** A lamp has one glide, so one time. A look at 20 % goes out over 10 s; 5 s later you release the full look below it, 1 s.
   Engine: nearly dark after that 1 s (8 %). Model: 48 %, dark after 5 s. With *the last one sets the time* a full look that goes out over 10 s is cut to black when a
   10 % look with time 0 is released beside it (engine 90 %). One of the two is always wrong; only a memory per look solves it.
2. **Something comes in during a glide.** By the bare rule it is slow: a blackout look with fade 0 leaves 60 % and takes 3 s more. It needs *comes in over*: what
   comes in takes the lamp with its own fade, if of higher priority. Still wrong with that rule:
   - a dark High look whose fader you push up during the glide does nothing until the glide ends (2 s later still 40 %; engine 0 at once);
   - a new look at 30 % beside one that goes out at 60 % makes a flash up to 72 % (engine 60, then down to 30).
   Different, a matter of taste: a lower look fired at full during a slow High release is there at once; the engine lets it in as the High look opens.
3. **Let go while hidden:** nothing changes, in both.
4. **What stays moves.** It shows as far as the glide has opened, as in the engine. But after a dip is let go (4 s) and the look under it is cut by its
   fader, 38 % stays and fades out; engine 0. Light nobody asks for any more.
5. **Does not come back, no lighter on the way out:** both hold; with nothing left below, the light only goes down.
6. **The hand.** On a whole lamp fine: 0 % by hand is 0 at once. Under a *Very High* look that goes out the hand waits, as in the engine. On one cell of a bar with one Dimmer it is
   wrong: the bar goes out, you set a cell to 50 %, and it is black at once (engine 38 %). With an extra rule (`bar`) right, except where the look had that cell
   at 0 %: it stays dark (engine 75 %). So the exception for such cells (ENG-32) comes back by another door.
7. **Reasoned, not modelled.** *Swop:* has to silence glides too, and what is let go unseen under it leaves no glide, so it is gone when the Swop ends; the engine
   lets it run on. *A chase or list that ends by itself:* a Release like any, from the step it is in; a chase that stays shows its steps softly at first. *A jump
   on the timeline:* harder than now: the light held at each letting go includes looks and values by hand, which a jump may not count (ENG-33).
8. **An effect or dip let go** stands still and glides; today its wave runs on while it gets smaller. Let go at the top of its wave it is gone at once,
   also with 4 s. Calmer, but it changes a choice in FX-108.

The two open defects: **FIX-302** (a Very High look on its way out, below it a look with a relative effect let go) 80 → 54 in one tick on the engine, 83 → 83 here. **FIX-303** (bar,
cell, hand, Clear) 30 → 15 on the engine, 15 → 15 here.

## Three cases of the third review of PR 679
All three replayed (`points`, 10a to 10d). The model makes no jump in any, and none needed a rule beyond the ones counted below.

| Case | engine | model |
|---|---|---|
| Clear in Blind, Blind off while it runs | 100 → 25 in one tick | 100 throughout |
| a look let go during Blind, over a Clear that runs | 0 → 60 in one tick | 0 throughout |
| a second Clear, of the whole strip, while that of one cell runs | 80 → 16 in one tick | 20 → 20 |

- **Blind:** a glide belongs to the lamp on stage, not to the programmer. Blind copies the programmer, so there is nothing to copy or carry back. It does ask that
  a Clear in Blind lets go of nothing on stage, which is PRG-105 itself. PR 679 keeps a running Clear and its notes in the programmer; keeping
  them with the stage may take both faults away at the cause there too (reasoned, not tried).
- **Second Clear:** one light per lamp, so no older fade beside a newer note. Different before it: setting the whole strip to 40 % by hand takes the cell at once
  (91 → 20, with its dip), as ENG-10 says of a touch; the engine leaves the cell's older fade above it (90). With 20 % first and 100 % second the engine steps
  50 → 40 at the Clear, the model does not.
- Blind off **with** a fade is not in the model.

## How many rules
Two for the bare rule (where a glide starts; which look sets the time). Then: a running glide against a second one; what comes in takes the lamp; what was already
coming in, only if of higher priority; the hand from its own Clear; the cell of a bar. That is seven, and four cases above still need one: a fader pushed up, a new look
that is not the brightest, a cut of what stayed, a cell that was dark. That is where the trial stopped.

## What it says about PR 679
- Keep it, though the third review makes the balance less wide: remembering per look keeps giving faults in combinations. That it remembers per look and priority is what makes 1, 2, 4 and 6 come out right.
- Good here, for the design of FIX-302 and 303 and for Blind: take the light of a lamp or cell as **one** number after effects and master × cell, and do not divide it over looks
  or factors. That is where the engine's jumps are. Not shown: that it fits inside PR 679 with the looks still apart.

## Not modelled
Blind off with a fade, lists, Go, chases, Flash, Swop, playback groups with a fade out, the timeline, group masters, *Limit*, colour and position, a look fired again. The lights of a cell with
a Dimmer of its own are compared as master × cell, but glide apart.

## Second round: the simple design (`../letting-go-simple.md`)
`src/designs.rs` holds the simple design (`simple`), three faults built in on purpose (`Fault`), the count (`judge`) and the fader moves and Blind added to the
random shows; `src/seven.rs` plays the seven situations of the try-out sheet, and the owner's choice on looks let go together (8a, 8b), on the linked engine and
on the simple design. `points` got a row for it.

    CARGO_TARGET_DIR=<one of your own> ./designs.sh 1500    # eight kinds of shows, 3000 each; NO_BAR=1 leaves the one-dimmer bar's cells out, WHERE=1 prints examples
    <target>/release/release-from-output seven              # the seven situations
    <target>/release/release-from-output designs-one-rich-faders 3000   # every look on one priority, no effects
    <target>/release/release-from-output show <seed> <flags> <lamp> <from tick> <to tick>   # one show; flags d h r f B, lamp 0 to 6

The engine before LGT-01 (f6bf6654) and that of `main` (31151044) were measured by copying this folder beside a `git archive` of that commit and pointing
`cmdmx-core` in `Cargo.toml` at it; the engine's API this harness uses is the same in all three.

What the count holds, per kind of show, of 3000:
- *between*: a step over 20 of 255 in a tick in which no cut is asked, after the first letting go; *before* is the same before it, the merge's own.
- at a cut (a look in with fade 0 or an effect, a kill, a fader moved more than 8 % in a tick, a touch, Blind off without a fade): *elsewhere*, a step on a
  lamp that cut does not touch; *beyond up* and *down*, ending more than 20 beyond both where the lamp was and what the standing looks ask.
- *back*: the light climbs more than 20, or 50, while nothing that stands gives that lamp light.
- *late* and *stuck*: a look fully in and on top that does not show its level; light left when everything is gone.
- *hand late*: a tick after the hand takes a lamp, with no effect on it and nothing above the hand, the lamp is more than 20 from what is asked.

*Back* is where the simple design pays (shows of 3000, more than 50 of 255, the bar's cells left out): 165, 276, 110, 206, 73, 151, 221, 109 for the eight kinds
in the order of the report, against 0, 8, 4, 15, 5, 13, 75, 83 on the engine of PR 679; with the cells in, 334, 505, 292, 441, 231, 357, 416, 286 against 9, 65,
19, 74, 19, 66, 139, 147. With every look on one priority, no effects and the cells left out both give 2.

The three shows the simple design still steps in when its two switches follow (seeds 651 and 1351 with flags `dhr`, 1373 with `dr`): the first two are in the
engine's output too, at the tick a look comes in or the one before; in 1373 the relative effect of a look that goes gets a level from a look that
comes in. The trial's merge and the engine also differ there before that (engine 28, model 0), which was not looked into.
