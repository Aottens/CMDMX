# CLAUDE.md — how to work in this repo

CMDMX is a show-proof, open-source macOS lighting console modelled on Avolites Titan.
Before doing anything read `PROJECT.md` and `ARCHITECTURE.md`, run `scripts/records.py --ref origin/main` (what is next, what
waits for whom, the open tasks, which branch already has one), and look up the decisions on your subject with
`scripts/records.py --ref origin/main decisions <word> …`; do not read `DECISIONS.md` or `BACKLOG.md` whole. A checkout can lag:
the session start prints `STATE.md` from `main`, and that one counts.
Talk to the owner in **Dutch**; write code, comments, specs and commits in **English**.

## The loop: spec → test → code → review

0. **Claim it.** Set the task's file to `Status: doing`, commit and push the branch before you build, so other sessions
   leave it alone (RCD-15).
1. **Spec first.** Every feature has a spec in `specs/modules/<module>.md` with numbered
   acceptance criteria (`ENG-01`, `OUT-03`, …). No code for a criterion that has no number.
   If the spec is missing or unclear, write or extend it. The owner answers choices, he does not approve whole
   specs (gate 1, `specs/modules/choices.md`). Have the `spec-reader` agent read what you wrote, mend what it finds, then put at most
   three questions to him with the `keuzekaart` skill and stop until he has answered. Nothing an operator notices means
   no card. A PR that changes a criterion says so under `## Choices` (checked, CHO-11).
   **His rule holds as he said it.** Where the spec or the build meets a case his answer does not name, his rule applies to it without an exception. When
   that cannot be, stop and ask before building. Everything the session filled in itself stands in a short list in chat, in plain words, before
   the PR is opened, also when it changes no light; the PR's `settled:` lines alone are not enough (owner, 2027-01-02).
   Before writing criteria, judge whether field research is needed (`specs/modules/research.md`); a `specs:` PR names
   its research file, or says why none was needed, under `## Research`.
2. **Test second.** Each criterion gets a test carrying its id in the test name
   (`fn eng_01_htp_highest_wins()`), or a scenario file `tests/scenarios/<id>-*.json`.
   Write the failing test before the implementation.
3. **Code third, by a Sonnet subagent.** The main session writes spec and failing tests; a
   Sonnet subagent (`model: sonnet`) writes the smallest change that turns them green; the main
   session reviews the diff before it goes to the owner (owner preference, 2026-10-17). Run `cargo test` in
   `subprojects/engine` and `cargo clippy --all-targets -- -D warnings`.
   **Then show it.** A build that carries out a card shows the owner each situation of that card as it now works, with
   screenshots or a short recording in chat, before he is asked to merge (CHO-09).
4. **Review.** One branch and one PR per build (see *Builds* below) on `github.com/Aottens/CMDMX`. Claude reviews it
   on GitHub and the risk gate gives it a lane (`specs/modules/autoreview.md`): a green PR merges by itself once the
   required checks pass, when the repository variable `AUTOMERGE` is `on` (the owner's switch); otherwise, and for
   amber after its fix rounds and for red, the owner reviews and merges (gate 2; DECISIONS 2026-11-16). See *Fixes
   from reviews* below. Hardware-touching tasks ship with
   a checklist in `tests/hardware/` that only the owner can tick (gate 3).
5. **Close the loop** in the same PR, in files of your own (*Records* below): the task's file gets its status and, under
   `## Built`, what you made and how. A subproject's `STATE.md`, root `STATE.md` and `README.md` change only when a line in
   them is no longer true. The README stays one screen, at most 100 lines: a new feature goes in the manual, not in
   the README, and *What works today* keeps its about eight one-line bullets, where a line changes only when it is no
   longer true; `## Status` is rewritten, never appended to: where phase 1 stands and what
   is next, at most 8 lines of at most 120 characters, no version numbers (it links the latest release),
   and what is next as links to groups with open tasks, never task ids, so only the build that ends a group
   rewrites it (checked, RCD-09). Update the description whenever the project's direction
   has moved. A decision made along the way goes in `records/decisions/` (and an ADR if it is
   structural). **Merged = done:** the PR sets its own task to `done (date, #PR)`, or
   `gate3: <checklist path>` when only the owner's hardware run is left; never `review`/`merged`.
   Open points found in a run go under `## Open points` in the run file, each ending in `→` its
   task, IDEA or checklist, made in that PR. Root `STATE.md` is the handoff (now, next, good to know), not a log:
   rewrite it, never append, and name no version (RCD-09). `scripts/check-tracking.py` checks this in CI. The owner sees the state live with
   `scripts/dashboard.py`.
   A PR that changes user-visible behaviour updates the manual section it touches
   (`subprojects/website/manual/src/`) in the same PR (WEB-33); `check-tracking.py` warns when
   `subprojects/app/Sources` changes without the manual.
   **Every PR description has a `## Tracking` section** with the output of
   `scripts/check-tracking.py --summary origin/main` (new tasks, status moves, ideas, open points),
   so the owner sees in plain lines what the PR records without reading the tables. Before `gh pr create`, run it
   with the planned title and body, as CI does: `PR_TITLE="…" PR_BODY="$(cat body.md)" scripts/check-tracking.py`.
   Every task id in a title counts as done; a `specs:` title is exempt (TRK-10).
   An app PR that touches `EngineClient` or a view that watches it also carries the line of
   `scripts/app-cpu.sh` (UI-70: at most 5 % idle, 15 % with `--demo`).
6. **Clean up after the merge.** GitHub deletes the merged branch; delete the local ones too, in
   the owner's checkout on `main`:
   `git fetch --prune && git branch -vv | awk '/: gone]/{print $1}' | xargs git branch -D`.
   Worktrees of archived sessions go via the app (Settings › Storage, or `clean_up_worktrees`).

Use the project-management conventions from the `project-manage` skill when available
(session start: `scripts/records.py`; session end: the task's file, and `STATE.md` when the focus moved). Use the
`project-orchestrator` agent in `.claude/agents/` for pre-flight and post-flight checks.

## Records: one file each

Tasks, ideas, decisions and what waits for the owner are files in `records/` (`specs/modules/records.md`), so builds that run
beside each other do not write the same lines. `records/README.md` has the formats. Never commit an overview, and never
add to `BACKLOG.md` or `DECISIONS.md`: they are history (checked).
- `scripts/records.py new FIX` (or `IDEA`, or a task prefix) gives a free number; take it just before you commit. When another
  PR took it after all, git conflicts on that one file: give yours a new number.
- `scripts/records.py show <id>` prints one task or idea, from its file or from the history.
- A question for the owner is a file in `records/owner/` with `Kind: decide`. When he answers, write `Answer: … (owner, <date>)`
  in it in your next PR; the PR that acts on it deletes the file.
- Main moved while your PR was open and it conflicts? In `records/` keep both sides; a real choice between two texts
  is the task's own session's to make, never a guess.

## Builds: what goes together

A build is one session, one branch and one PR. It holds one task or a few that belong together. Builds are
written by lighter models, so the aim is a faster flow without a build outgrowing what one brief can carry.
When a batch gets its build tasks, the main session proposes the builds in the group's file (`records/groups/`), in a
`Builds:` line, and the `spec-reader` checks them with the spec. Look critically: a task standing alone needs a
reason too.

- **Together** when the tasks are one behaviour across layers, one needs the other, or they change the same code.
- **Apart** when one may have to be reverted alone, when they share nothing, or when it holds a gate 3 run
  that would keep the rest from being done.
- **Size:** at most three tasks and at most one of them M. An L or XL is a build of its own.
- **Context:** each task gets its own Sonnet subagent with its own brief: criteria ids, failing tests, the
  files to read and what the task before it left. If a brief cannot stay that short, split the build.
- **Quality:** one commit per task, so a task can be reverted alone. The main session runs the tests and reviews
  each task's diff before the next subagent starts.
- **Stop:** when a task turns out larger than its size or a review finds a real defect in the approach, ship what
  is done and move the rest to the next build, with the `Builds:` line changed in that PR.

## Fixes from reviews

What the session does with the risk gate's lane once its PR is open (`specs/modules/autoreview.md`):
- **Green** merges by itself when `AUTOMERGE` is `on` (ARV-10); with it off, say in chat that it would have, and the
  owner merges. Never turn `AUTOMERGE` on or change repo settings yourself.
- **Amber** (ARV-11): fix the confirmed findings in the same PR, each fix with a test carrying the id of the criterion
  it broke, and push; review and gate run again. At most two fix rounds; a third review with findings is red. A fix
  that needs a criterion changed is not made: the PR goes red with that question for the owner. An amber whose only
  reasons are `not recorded` is cleared by recording, not by a fix.
- **The same kind of defect twice: go to the source** (ARV-20). Before you mend a finding, look whether an earlier review, also of another
  PR, found the same criterion broken by another combination of cases. If so, do not mend that case alone: first write the test that finds
  the whole kind (random shows against a model, for light) and mend at the cause what it finds. Can no such test be written, or
  does the mending need a rule for one case more, then stop and put the design to the owner. The PR says which of the two it was. A
  finding that may wait is still recorded, not mended.
- **Red** (ARV-12): record the findings first, then tell the owner in chat with the gate's reasons; the owner merges.
- **Not reviewed** because a finding lies outside the diff (ARV-19): re-run the review (`gh run rerun <id>`), never
  record it.
- **Record** (ARV-13) every finding the PR does not fix, whatever its lane, before it merges: a task
  `records/tasks/FIX-nn.md` in the group `fixes` with the finding, its `file:line`, the criterion, the PR, and `plausible` or
  `blocker` when it is one; a finding whose fix needs a criterion changed goes in `records/owner/`.
  A finding the PR fixes in `low` files only, without a new review, is a `FIX-nn` task that is `done`, set after the review and
  naming its `file:line`; in a `.md` file it then no longer weighs (ARV-06). Never write `done` for one that is not fixed.
- **Fix block** (ARV-14): the harness may build open `FIX-nn` tasks without asking the owner, at most three per build,
  in its own session, branch and PR, through the same review and gate; none while another fix block's PR is open. At once
  only what sends wrong light in a show or troubles the owner; the rest waits for the one fix block of a release. A
  `plausible` task is checked against the code first; one that is no defect closes `done (<date>, not a defect)`.

## Ideas intake

The owner drops ideas in chat. Record each one in `records/ideas/` (id, intent, proposed phase,
module, what it touches now, open questions; up to IDEA-100 they are in `IDEAS.md`) and ask the owner to confirm the phase. No
criteria or code for an idea until its phase is planned. Phase 1 is `specs/PRD.md`; new ideas
default to a later phase. If an idea forces a decision earlier, add only that decision in
`records/decisions/` and say so.

## Show-proof rules (non-negotiable in engine code)

- No `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!` or indexing that can panic in
  `cmdmx-core`, `cmdmx-protocols`, `cmdmx-control` or the daemon's runtime paths.
  `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]`
  is set at crate level; tests may `#[allow]` locally.
- Errors are values (`Result`), surfaced to the UI as warnings; the engine never stops ticking.
- On any error in an output path: hold the last good frame, keep ticking, log once.
- The core is deterministic: time comes in as a parameter, never from `Instant::now()` inside core.
- No allocation in the per-tick hot path once vertical slice 1 is stable (profile before optimising).
- Panics at thread boundaries are caught (`catch_unwind`) and reported; the daemon keeps output alive.
- Autosave the show every few seconds to a temp file, then atomic rename.

## Architecture constraints

- UI contains no lighting logic. If you are writing HTP/LTP, fade, palette or patch logic in Swift, stop.
- The daemon is the only crate with I/O. Core, protocols and control are pure and unit-testable.
- Attribute group (I P C G B E S FX) is a property of the attribute in the fixture profile.
- Palettes are references; cues store palette ids.
- `faders_per_page` is configuration (default 8). Never hard-code 8 or 10.
- Titan is the behavioural reference. When in doubt about how something should feel, check the
  Titan manual (https://manual.avolites.com/docs/) and the analysis doc linked in `PROJECT.md`,
  then write the behaviour down as a numbered criterion before implementing it.

## Toolchain notes

- Rust: stable, edition 2021. `cargo test`, `cargo clippy`, `cargo fmt --check` must pass.
- Swift: the app builds with Xcode Command Line Tools only (`xcode-select --install`), via
  `swift build` in `subprojects/app`. Do not introduce an `.xcodeproj`. `scripts/bundle-app.sh`
  builds it and wraps the binary into a `.app`. The Command Line Tools 27 need the macOS 26 SDK for it: the scripts
  take it by themselves, before a bare `swift build` run `. scripts/local-sdk.sh` (FIX-228).
- **No Swift unit tests for now.** Neither XCTest nor Swift Testing is available with the
  Command Line Tools alone (verified 2026-10-16 on the owner's Mac). The app is a thin client;
  all behaviour tests live in the Rust engine. `swift build` is the app's gate. If Swift tests
  become necessary, install a swift.org toolchain (ships XCTest + Testing, ~1.5 GB, no
  Xcode.app) and add a test target with `import Testing`.
- Hardware on the owner's desk: Behringer BCF2000 (Mackie Control mode).
- Hardware at the church (the venue; on the owner's desk since 2026-10-18 for testing): Eurolite
  USB-DMX512 PRO Interface MK2 (ENTTEC Pro label-6 frames at **250000 baud** over FTDI FT232R serial,
  Apple VCP driver, no admin rights needed). It reports the FTDI default product string
  "FT232R USB UART" (VID/PID 0403:6001) and does not answer ENTTEC requests, so it cannot be told
  from an Open DMX clone: never auto-detect it, use `--serial <path>` (OUT-09/23); never treat
  any interface as Open DMX.

## Commit style

`<area>: <imperative summary>` — e.g. `core: implement HTP merge (ENG-01..03)`.
Reference criterion ids in the body. One commit per task, one build per PR.
