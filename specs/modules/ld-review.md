# Module spec: the LD review before a release (LDR)

Owner: the project skill `.claude/skills/ld/` (the persona, the scenarios and the orchestration), the release steps
(`release.md` REL-35), `scripts/check-tracking.py` (LDR-18). Tests: `scripts/test_tracking.py`.
Status: asked for by the owner 2026-12-21 (IDEA-92), after the first service on 0.13.0 showed gaps that criteria,
tests and reviews had all missed (FIX-141..143). **LDR-01..21 approved by the owner 2026-12-21, with the advice on
every owner question** ("Goedgekeurd, bouwen"; see *Owner decisions*).

Spec-driven tests check what we wrote down; reviews read the code against the same criteria. Neither sees the app the
way a newcomer does: the Composer that is only in the Window menu, the offline screen with no way back, the greyed item
that looks broken. A lighting designer who has never used CMDMX catches those in the first hour. So before every
release tag, an independent LD, a fresh agent that knows only what a user knows, gets a venue, a rig and a goal and
tries to reach it on the build about to be tagged. Where it gets stuck is the finding.

Why a module of its own and not criteria in `release.md`: `release.md` is about the product (the DMG, the bundle, the
engine's start and stop) and is owned by the release job; this is a harness procedure with its own skill, scenarios,
run file and check, like `autoreview.md` and `research.md`. `release.md` gets one criterion that puts the run in the
release steps (REL-35) and points here.

## Definitions
- **LD:** the lighting-designer persona, run as a fresh subagent with only the brief of LDR-01.
- **Orchestrator:** the session that runs the skill: it prepares the build and the show, writes the brief, starts the
  LD, keeps the run safe, and afterwards writes the run file and maps findings to code and criteria.
- **Candidate:** the build about to be tagged (LDR-09).
- **Scenario:** a file with a venue, a rig, a goal and what is ready when the LD starts (LDR-06).
- **Finding:** one place where the LD got stuck, could not find something, got a result it did not expect, or where the
  manual and the app disagree.

## Independence
- **LDR-01** **The brief.** Each scenario is run by a fresh LD subagent whose brief holds only: the persona (LDR-03),
  the scenario, the path of a copy of the manual, the means it may use (LDR-10) and the venue's rules (LDR-13) in user
  words. It names no file of the repo and holds nothing from specs, code, `BACKLOG.md`, `IDEAS.md`, `STATE.md`,
  `DECISIONS.md`, earlier run files or FIX rows, and no criterion id. The skill builds the brief from the persona text
  and the scenario file only.
- **LDR-02** **What the LD sees.** The LD sees what a user sees: the app, CMDMXVIZ, the assistant as a user would ask it,
  the Art-Net counter's output, and the manual of the candidate, copied out of the repo into the run folder
  (`subprojects/website/manual/src/` at the candidate's commit). Its brief tells it to read nothing else; its report
  lists every file it opened, and the run file names any that is not in the run folder as a breach.
- **LDR-03** **The persona.** One fixed persona, so runs can be compared: an experienced freelance LD who programs
  Avolites Titan daily and knows at least one other desk (grandMA, ChamSys or Eos), has never used CMDMX, and works as in
  a real session on an unknown desk: skims the getting-started chapter, then tries, and goes to the manual when stuck.
  It judges by what it expects from the desks it knows; where CMDMX does better, it says so too.
- **LDR-04** **A goal, not steps.** A scenario says what the venue needs at the end, in the words a production manager
  would use. It names no menu, window, shortcut or command, and a feature only when the venue asks for it in its own
  words ("the LED wall plays the colour fields"); where to find it is part of the test.
- **LDR-05** **Plain user language.** The LD reports what it wanted, what it tried, where it looked, what happened and
  what it expected, with the screenshot of the moment it got stuck. No code, file paths or ids: mapping a finding to
  code and criteria is the orchestrator's work afterwards (LDR-16).

## Scenarios
- **LDR-06** **Scenario files.** `.claude/skills/ld/scenarios/<name>.md`, one per scenario, each with: the venue (kind,
  size, who operates), the rig (fixture types by maker and model as on a rig plot, mode, DMX address, rough place), what
  is ready when the LD starts (an empty show with the output set, or a patched show), the goal, a time box (LDR-08) and
  what the orchestrator checks afterwards to judge the goal reached (Art-Net values, `show_state`, a scene snapshot).
  Written for any venue, never one named venue's show.
- **LDR-07** **The first set and how they are chosen.** At least four scenarios ship with the skill: a Sunday service
  (steady looks, band front light, a speaker spot, run by a volunteer later); a small theatre (a cue list with timed
  fades, a blackout, a follow-on); a band gig (chases, effects, zones in the Composer on an LED batten or wall); and
  busking from scratch (patch a new rig, groups, palettes, then busk on faders). A release run does at least two, chosen
  by the orchestrator unless the owner names them, and at least one of them was not in the previous LD run.
- **LDR-08** **Time box.** Each scenario has a budget the LD keeps (a number of minutes of work and of tool calls, set
  in the scenario). When it is spent the LD stops and reports; a goal not reached in the budget is a finding of its own.

## The build under test
- **LDR-09** **The candidate.** The release run tests the DMG the release job builds from the commit about to be
  tagged: `release.yml` on `workflow_dispatch` on `main` (REL-09), its artifact downloaded from this repo's own run,
  mounted, and its `CMDMX.app` used. A run that checks what is already installed (a trial, or before a patch of an
  installed release) uses `/Applications/CMDMX.app`. Never a debug or local build. The run file names the version, the
  build number (`CFBundleVersion`), the commit and where the build came from.
- **LDR-10** **The means.** The LD works with computer use on the app and CMDMXVIZ (`app_*` tools; full-screen control
  only where an `app_*` answer sends it there), with the assistant through an MCP registration made for the run only
  (`cmdmx-mcp` of the candidate, on the run's ports: `show_state`, `commands`, `command`, `scene_snapshot`), and with
  the output of `scripts/artnet-count.py`, which the orchestrator runs and hands it as a log file. The assistant can
  change the show only after the LD allows it in the app, as a user must.

## Safety (non-negotiable)
- **LDR-11** **Its own engine.** The orchestrator starts the candidate's own `cmdmx-daemon` by hand with
  `--show-dir /tmp/cmdmx-ld-<date>/Shows`, `--profiles-dir` beside it, `--qlcplus-dir` of the candidate's bundle,
  `--no-sacn --no-serial`, on an IPC port that is free and is not 7319 (the default, the owner's own engine) nor 7320
  (the dashboard). Before the LD starts, every show in that folder has its Art-Net line to 127.0.0.1 and no other output
  line on. The LD works in the show the run prepared; its brief says the house set up the show file and the output.
- **LDR-12** **Its own app.** The LD drives a copy of the candidate's app in the run folder, with its own bundle id and
  without the bundled daemon, signed again ad hoc and started with `--ipc-port <the run's port>`. So it starts no engine
  on the owner's shows folder, and it neither reads nor changes the owner's settings (console mode, a linked console
  Mac). CMDMXVIZ is that copy's helper; its scene port is checked free first.
- **LDR-13** **Never.** The real rig, the Eurolite or any other serial or USB DMX interface, sACN, the Demo show with an
  output that is not 127.0.0.1, the owner's shows (`~/Documents/CMDMX/Shows`) and `~/Library/Application Support/CMDMX`.
  The LD never types into a password field, and never into a macOS sign-in or Keychain prompt: it stops and reports
  it. These are in the brief as the venue's rules.
- **LDR-14** **Clean up.** After the run the orchestrator quits everything it started (the app copy, CMDMXVIZ, the
  daemon, the Art-Net counter), removes the run-only MCP registration and the run folder, and checks that nothing still
  listens on the run's ports and that the owner's settings (`defaults read` of the installed app's bundle id) are as
  before the run. The run file says so.

## Output
- **LDR-15** **The run file.** `tests/manual/runs/<date>-LD-<version>.md` with these sections: `## Build` (LDR-09),
  `## Scenarios` (each with its goal and *reached*, *partly* or *not reached*, and what the orchestrator's check saw),
  `## What the LD tried`, `## Where it got stuck`, `## What it could not find`, `## Manual and app disagree`,
  `## Safety` (LDR-02's breaches, LDR-14's checks) and `## Open points`, each point ending in `→ FIX-nn`. The LD's
  words are quoted as it reported them; a section with nothing in it says `- none`.
- **LDR-16** **FIX rows.** Every finding becomes a `FIX-nn` row under *Fixes from reviews* in `BACKLOG.md`, written
  as an owner report ("LD run (candidate <version>, <date>, scenario <name>): …"), then, by the orchestrator, where it
  is in the app, code and manual (`file:line`) and the criterion it touches, with a proposal, as FIX-141..143 do. A
  finding that an open FIX row already holds extends that row instead of a new one. The run never fixes what it finds.
- **LDR-17** **In a PR.** The run file and its FIX rows go in one PR, titled `tests: LD run on <version>`, with its
  `## Tracking` section, and are presented to the owner in chat in Dutch: one line per finding, in plain words.
- **LDR-18** **The check.** `scripts/check-tracking.py` fails a run file whose name holds `-LD-` and that lacks one of
  the sections of LDR-15. Tests `ldr_18_…` in `scripts/test_tracking.py`.

## Place in the release
- **LDR-19** **Just before the tag.** The run happens on the candidate, after `main`'s CI is green and before
  `git tag -a` (REL-35). The tag goes on the candidate's commit, or on a later `main` commit that differs from it only
  in tracking files (`BACKLOG.md`, `STATE.md`, run files), so the run's PR may merge first.
- **LDR-20** **The owner decides.** The run never blocks the tag by itself and has no CI gate: the owner reads the
  findings and says whether one needs a fix first or the tag goes out.
- **LDR-21** **Not gate 3.** Real lamps, the Eurolite, control surfaces and a second Mac stay in `tests/hardware/`
  with the owner. The LD run replaces none of it and ticks nothing there.

## Proposed change to `release.md`
Made by the build task (LDB-01) once this spec is approved. Under *Version*, after REL-26:

> - **REL-35** **An LD run before the tag** (IDEA-92, `ld-review.md`). Before a release tag, the `ld` skill runs an
>   independent lighting designer on the candidate DMG (LDR-09) with at least two scenarios; its findings are FIX rows
>   and the owner decides whether the tag waits for any of them (LDR-19, LDR-20). It does not replace gate 3.

## Tests
- LDR-18: `ldr_18_…` in `scripts/test_tracking.py` (a run file without a section fails, with all of them passes, a
  run file that is not an LD run is not checked for them).
- LDR-01..17, 19..21: rules for the skill and the session that runs it, with no test: the owner sees their result in
  the run file and its PR. The first trial run (LDB-02) shows them working once.

## Out of scope
Running the LD in CI (CI has no screen for computer use); real lamps or hardware (gate 3); CMDMXVIZ as a product of its
own, beyond what the LD sees of the stage; the brand and the website; an LD run per feature PR (only before a tag).

## Owner decisions (2026-12-21: every advice accepted)
1. **The LD is played by the main model** (Opus), not Sonnet: the value is in the judgement of a seasoned LD, and a
   release run is two agents, not dozens.
2. **Time box:** 45 minutes and 200 tool calls per scenario, set in the scenario file; busking from scratch may get more.
3. **Rotation:** at least one scenario of a release run was not in the previous LD run (LDR-07).
