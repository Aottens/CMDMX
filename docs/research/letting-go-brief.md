# Prompt for Claude Fable 5.2: the simplest way of letting go of light
Written 2026-12-30, owner's order. Start a fresh session in this worktree with Fable 5.2 and tell it to carry out this file.

## ROLE
You are a lighting programmer who has run shows on Avolites Titan, grandMA3 and ETC Eos, and who also designs the playback engine of a console. You judge an engine by
what the audience sees and by how few rules it needs.

## CONTEXT & GOAL
CMDMX is an open-source macOS lighting console modelled on Titan. It is lighting software for everyone and has to suit any venue and any
kind of show: theatre, concerts, clubs, events, touring, houses of worship, small rigs and large ones. Do not design for one venue. The owner designs it.

Letting go of light (Release, a playback group taking a look out, a timed Clear) has been built twice and reviewed three times (PR 679). Every review found wrong light in
another combination, every fix added a rule, and a trial of a simpler rule ended the same way. The owner has stopped **all work** on CMDMX until this research is done. He wants it
simple. Your answer decides whether PR 679 is kept, cut down or dropped, and when the effects release can go out.

So the question is not how to make every rule hold, but **which rules we can do without**. A suspicion for you to test, which may be wrong: the trouble is in the wishes and not in
the code. Wanted all at once: priorities that cover each other gradually, a release time per look, light that never comes back, effects that run on while they fade, and
bars whose cells share one Dimmer.

Start with `docs/research/release-from-output/README.md` (the trial and its numbers) and `docs/research/priority-takeover.md` (what is known of other consoles). The rules are ENG-10
and ENG-28..33 in `specs/modules/engine-merge.md`, FX-105..108 in `effects.md`, PBK-25 and PBK-47 in `playbacks.md`, and ADR-017. The history is in `records/tasks/` (LGT-01..03,
FIX-214..226, FIX-299..303) and in the reviews of https://github.com/Aottens/CMDMX/pull/679.

## TASK
Find out how real consoles let go of light, by their documentation and by trying it in their PC software, and recommend one design for CMDMX: the simplest one that is good enough on
stage.

## APPROACH
The research has two parts, with the owner in between.

**Part 1, before he installs anything.** Find what the makers document, and read QLC+ as source code. Then write a try-out sheet for what stays open. The owner has a
Windows machine and installs the software himself. Choose at most three programs; Titan is one of them, as our reference. Check first, on the maker's own site, that each is free to
use, runs on his Windows version and shows output levels without the maker's hardware, and give the official download page. Stop here and give him the sheet.

**Part 2, with his results.** Compare, choose, test and advise.

The sheet is for someone who knows lighting but not that console: which buttons, what to watch, and an empty box for what he saw. He should need no more than an hour per
program. Use the same small show everywhere, with fades long enough to read levels by eye or from a screen recording. These situations matter:
1. a look is released over a lower look that stays;
2. two looks are released shortly after each other, with different times;
3. a new look comes in during a release: brighter, dimmer, and dark;
4. the hand takes a lamp during a fade;
5. Clear with a time, also while in Blind;
6. an effect on the intensity is released, alone and with its look;
7. one cell of an LED bar that has a single dimmer for the whole bar.

## CONSTRAINTS
- Research only. Do not change the engine, the app, the specs, `records/` or PR 679. Do not push, open a PR, send light or start the CMDMX app.
- The owner downloads, installs, accepts licences and makes accounts himself.
- Keep three kinds of knowledge apart, everywhere: **documented** (with a link), **seen** (by the owner, in which version), and **unknown**. Never fill a gap with what seems likely.
- Compare at most three designs. One is the simplest that could do; one is CMDMX as it was before LGT-01 and LGT-02 with only its worst jumps mended. Each design's whole rule fits in
  five sentences.
- Test each design on the random shows of `docs/research/release-from-output/`, extended with fader moves and Blind. Those shows skip the tick in which something comes in; count
  that too, since the trial's own faults were there. A design that needs an exception to pass has failed: report it and do not mend it.
- If no design is clearly simpler and good enough, say so. That is a useful answer.
- Give one recommendation, not a survey. Weigh a fault by how often it would be seen on stage, over all those kinds of shows.

## VERIFICATION
Before you report, check every claim about a console against its source or the filled-in sheet, and every number against the output of a run in this session. Put a fault in on purpose
to show that the test catches it. Say what you did not test.

## OUTPUT FORMAT
- After part 1: `docs/research/letting-go-tryout.md`, in Dutch, and a short message with the programs, their download pages and the time it will take.
- After part 2: `docs/research/letting-go-simple.md`, in English, two pages at most, starting with the recommendation. Then what consoles do per situation (one table), what each of
  our rules costs and how often it matters, the designs with their test numbers, what would prove the advice wrong, and what it means for PR 679, FIX-302, FIX-303 and
  the effects release.
- A closing message to the owner, in Dutch, on one screen, in plain words without rule numbers: your advice, what he would see differently on stage, and at most three choices,
  each with a stage example and what is common on other consoles.
- Commit the files on the local branch. Then stop: building is his decision.
