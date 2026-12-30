# Module spec: autoreview (ARV)

Owner: `.github/workflows/review.yml` (the review), `scripts/risk-gate.py` (the decision), the PR steps of a build
session in `CLAUDE.md`. Tests: `scripts/test_risk_gate.py`.
Status: asked for by the owner 2026-11-13 (IDEA-57: "zoveel mogelijk handwerk automatiseren", then "ik wil het
gewoon zo gaan doen, ook voor dit project"). **ARV-01..17 approved by the owner 2026-11-13**, with the recommended
answer to every question under *Owner questions*. ARV-04, ARV-09, ARV-11..14 amended and ARV-18 added 2026-11-14 (owner: "bij oranje en
rood de problemen teruggeven aan het project, zodat het harnas ze bij een volgende stap meeneemt"), **approved by
the owner 2026-11-14**. ARV-01, ARV-03, ARV-05 and ARV-07 amended 2026-11-15 after eight PRs that were all red, some
for the wrong reasons (owner: "ja, alle vier"), **approved by the owner 2026-11-15**. ARV-03 and ARV-04 amended and ARV-19
added 2026-11-15 after #317, whose reviewers had not reported when the review returned (owner: "ja, bouwen"), **approved by the
owner 2026-11-15**. ARV-04, ARV-06, ARV-11, ARV-13 and ARV-18 amended 2026-12-27 after #640 and #646, which stayed amber
on a finding that was fixed (FIX-212): the rule that a fixed and recorded finding no longer weighs is the owner's choice of 2026-12-27, its limits
are the session's, text checked by the spec reader. ARV-14 amended 2026-12-29 (owner: "Goed idee", on new functions before small fixes).
ARV-20 added 2026-12-29 (owner: "klinkt goed, dan gaan we eerder naar de bron"), text checked by the spec reader.

The owner reviews and merges every PR (gate 2) but cannot catch a defect by reading a diff (DECISIONS 2026-10-24).
A reviewer on GitHub that did not write the code, and a fixed rule that decides from its findings and the paths,
take over the PRs where a mistake is cheap, and keep the owner for those where it is not. This follows the practice
of November 2026: an agent may stop a merge but never decide one; the decision is code with tests, not a model's
judgement; sensitive paths never merge by themselves; the decision is made again at every push; every decision
stays readable afterwards (sources in IDEA-57).

## Definitions
- **Finding:** one defect the review reports: file, line, severity (`blocker`, `major`, `minor`), verdict
  (`confirmed` when checked against the code, `plausible` when not) and one sentence.
- **Impact:** how much a defect in a changed file can cost, `low`, `medium` or `high` (ARV-05).
- **Lane:** what happens to the PR: `green` (merges by itself), `amber` (the harness fixes or records it first) or `red` (the
  owner decides).
- **Shadow:** the gate decides and says so, but nothing merges by itself.

## Review on GitHub
- **ARV-01** Every PR from a branch of this repo gets a review by Claude on GitHub when it opens, at every push and
  when it leaves draft; a draft gets none. `anthropics/claude-code-action`, pinned to a commit SHA, follows
  `.github/review-prompt.md`: the steps of the code-review plugin's command (claude-plugins-official 9780cf4, v1.0.1,
  Apache 2.0) with `--comment`, so findings are inline comments on the lines concerned. The copy drops the plugin's
  first step, an agent that stops the review for a PR that is "automated", "trivial" or already commented on by
  Claude: here every PR is written by Claude and reviewed at every push, and that stop left #305..#307 not reviewed
  (amended 2026-11-15). It authenticates with the owner's `CLAUDE_CODE_OAUTH_TOKEN` secret.
- **ARV-02** The review looks for correctness against `CLAUDE.md` (show-proof rules, architecture constraints) and
  the criteria the PR names, not for style, and gives every finding a severity and a verdict.
- **ARV-03** The review job writes its findings as `findings.json` (a list of finding objects) to the job's artifacts
  and a table of them to the job summary. Without the secret, or when the review fails, it writes no file and the
  summary says why; the gate then reads *not reviewed*. A review has failed too, whatever it returned, when fewer
  agents reported back to it than the prompt's steps name (two to prepare, four to review), or when any agent it
  launched had not reported by the time it returned: an empty list from a review that did not hear its reviewers
  must not read as a clean review (owner, 2026-11-13, found on #298). An agent reports when its result comes back to
  the review; one launched in the background reports only when its task completes. The prompt launches every agent
  in the foreground and returns only after all of them have reported (amended 2026-11-15: from #309 to #317, nine of
  the ten reviews still kept launched their reviewers in the background and returned before four of them had
  reported; #317's first round returned a placeholder finding, the others `[]`). The review's execution
  file is kept as the artifact `review-execution` for 7 days, so a review that stopped early can be read afterwards
  (amended 2026-11-15). A review gets 60 minutes; one that is cut off then is *not reviewed* (amended 2026-12-30, owner: "Akkoord").
- **ARV-04** A push that changes only `low` files keeps the earlier review: no new review runs, and the gate reads the
  last `findings.json` of the PR. So rewriting `STATE.md` or adding a record does not start another round. A push
  that changes a file a finding of the last review names, other than `STATE.md` and the `low` ones in `records/`, is reviewed again,
  whatever its impact, so a fixed finding does not stay on the PR. A finding in those files that the PR fixes is
  recorded as a `FIX-nn` task that is already `done`, so recording never starts a round. The same goes for a finding
  whose fix is only in `low` files that it does not name, so that no review looks again: it stops counting once it is recorded
  as fixed (ARV-06, amended 2026-12-27). The artifact keeps the commit that was reviewed (`reviewed.txt`) with the findings
  and the round, and a kept review passes it on unchanged. A review with a finding outside the diff (ARV-19) is never kept: the next push is reviewed again.

## The gate
- **ARV-05** `scripts/risk-gate.py` gives each changed file an impact from one table at the top of the script; the
  highest impact of any changed file counts:
  - `high`: `subprojects/engine/cmdmx-core/`, `cmdmx-protocols/`, `cmdmx-daemon/`, `Cargo.lock`,
    `subprojects/app/scripts/`, `.github/`, `scripts/risk-gate.py` and its test, `CLAUDE.md`, `tests/hardware/`
    (gate 3 is the owner's), `shows/`, any path the table does not name, and a file in `specs/` when the PR adds,
    removes or changes a criterion line (a line that starts `- **XYZ-nn**`): gate 1 is the owner's.
  - `medium`: `subprojects/app/Sources/`, `subprojects/engine/cmdmx-control/`, `subprojects/engine/profiles/`,
    `subprojects/engine/cmdmx-mcp/` (the assistant's server only sends IPC commands),
    `subprojects/visualiser/` (CMDMXVIZ only shows and never outputs DMX; its `Cargo.lock` stays `high`), `touchosc/`, the other files in `scripts/`, `DECISIONS.md`, `records/decisions/`, a subproject's `INTERFACE.md`, and a file in `specs/`
    whose criterion lines the PR leaves as they are (a status line, an owner decision).
  - `low`: `README.md`, `STATE.md`, `BACKLOG.md`, `IDEAS.md`, the rest of `records/` (RCD-13), a subproject's `STATE.md`, `subprojects/website/`,
    `docs/`, `tests/` other than `tests/hardware/` (manual runs, fixtures, scenarios).
  Amended 2026-11-15: `DECISIONS.md`, `INTERFACE.md` and `specs/` were always `high`, and every build updates them, so
  no PR of this project could be green. Amended 2026-12-11 (approved by owner 2026-12-12): `subprojects/visualiser/` was not named, so it was
  `high`, and every CMDMXVIZ PR went red, even a fix block without findings. Amended 2026-12-12 (approved by owner
  2026-12-12): `subprojects/engine/cmdmx-mcp/` was not named, so it was `high`, and every PR that touched only the
  assistant's MCP server went red (FIX-56 in #476).
- **ARV-06** The lane follows from the worst finding that is `confirmed` and the impact; a `plausible` finding counts
  one severity lower:

  | worst finding \ impact | low | medium | high |
  | --- | --- | --- | --- |
  | none | green | green | red |
  | minor | green | amber | red |
  | major | amber | amber | red |
  | blocker | red | red | red |

  Amended 2026-12-27 (owner; #640, #646): a finding that the PR has fixed and recorded as fixed after the review no longer counts
  for the worst finding, and the gate names it as the reason `fixed: <file:line>`. A **fixed record** of a finding is a file
  `records/tasks/FIX-nn.md` with one `Status:` line, which reads `done (…)` and not `not a defect`, that names the finding's
  `file:line` exactly as the review gave it. The finding counts as fixed only when all of this holds, and counts as before when
  one of them does not or cannot be told:
  - the reviewed commit is known and is an ancestor of the PR's head, and the files changed between the two would all have kept
    the review (ARV-04), so nothing a review should have read has changed since;
  - the PR adds or changes a fixed record of it that was not yet one at the reviewed commit, so a finding that a later review
    reports again counts again, whatever was recorded before;
  - there are at least as many of those records as findings of that review on the same `file:line`;
  - nothing else in `records/` or `STATE.md` that the PR adds or changes names that `file:line`, except an earlier fixed record:
    a task still open, `not a defect` or a question about it keeps the weight;
  - since the reviewed commit the PR also changed a file that is not a new fixed record of any finding: a record alone fixes
    nothing;
  - the finding is in a `.md` file: a defect in code is fixed by a change to code, and that gets a new review;
  - the finding is no `blocker`, `plausible` or not.

  This is the one place where the session's own word lifts an amber, which is why the limits are strict; it cannot tell a fix
  from a record that claims one. It takes away only the finding's weight in the table: every red reason of
  ARV-07 and ARV-19 stays, and a third review with findings stays red also when they are fixed.

- **ARV-07** The lane is red, whatever the table says, when: a required check fails; the PR is *not reviewed*; it
  changes more than 600 lines of code; the fix rounds are used up (ARV-11); or its title names a sub-release (a
  version `x.y.0` or the word). Not counted as code: tests (a path with a `tests` directory, a file `tests.rs` or
  `*_tests.rs`), `.md` files, `Cargo.lock` and `touchosc/` output. Amended 2026-11-15: tests and docs made every build
  of two or three tasks red (#307: 1300 lines, about 700 of them tests), and a body that merely mentioned the next
  sub-release made #304 red.
- **ARV-08** The gate is Python standard library only, with no model and no network: the same paths, line count,
  findings, checks and round always give the same lane. It prints the lane and one line per reason. Every rule above
  has a test in `scripts/test_risk_gate.py` that carries its id.
- **ARV-09** The gate runs as the check `risk-gate` after every review and after every push that keeps one (ARV-04).
  Green passes; amber fails (a fix or a record is due); red passes, turns auto-merge off on the PR and labels it `risk: owner`,
  so the owner merges as today. It keeps one comment on the PR up to date with the table, the PR's cell, the lane and
  the reasons, and sets one label of `risk: green`, `risk: amber`, `risk: owner`.
- **ARV-18** The gate names every finding of the last review whose `file:line` the PR's own changes to `records/`
  and `STATE.md` do not contain, as the reason `not recorded: <file:line>`. A green PR with such a finding is amber,
  so the harness records it (ARV-13) before it merges; on red the comment shows what is still to be recorded. A
  finding that counts as fixed (ARV-06) is recorded; one recorded as a task still open is recorded and keeps its weight in the
  table (amended 2026-12-27).
- **ARV-19** A finding with no place in the PR's diff, a line below 1 or a file the PR does not change, is no defect
  but a review that did not finish (on #317 it was `N/A:0`, "review incomplete, re-run the review"). The PR is *not
  reviewed* and red, with the reason `not reviewed: finding outside the diff (<file:line>), re-run the review`; such a
  finding is never `not recorded` (ARV-18) and is not recorded (ARV-13). The harness re-runs the review
  (`gh run rerun`) instead of recording it.

## Acting on the lane
- **ARV-10** Green: when the repository variable `AUTOMERGE` is `on`, auto-merge is switched on and GitHub merges once
  the required checks pass: every job of `ci.yml`, `tracking.yml` and `visualiser.yml` (the app build too; the last
  added by owner 2026-12-11, `visualiser.md` VIS-02) and `risk-gate`. The merge
  is made by an identity whose merge starts the workflows on `main`, not by the default `GITHUB_TOKEN`. With any
  other value of `AUTOMERGE`, and when it is not set, the gate runs in shadow and the comment says *would merge*.
- **ARV-11** Amber: the build session, with Auto-fix on, fixes the confirmed findings in the same PR, each fix with a
  test that carries the id of the criterion it broke, and pushes; review and gate run again. At most two fix rounds:
  a third review that still has findings makes the PR red. A fix that needs a criterion changed is not made; the PR
  goes red with that question for the owner. An amber whose only reasons are `not recorded` (ARV-18) is cleared by
  recording (ARV-13), not by a fix round; so is a finding whose fix is only in `low` files that start no review, by a
  `FIX-nn` task that is `done` (ARV-06, amended 2026-12-27). A finding that ARV-06 does not clear and that no push gets
  reviewed again, one that is no defect for instance, gets a new review by closing and reopening the PR; it counts as a round.
- **ARV-20** The same kind of defect twice goes to the source. *The same kind*: it breaks the same criterion as an earlier finding, by
  another combination of cases, in this PR or an earlier one. The session looks for it before it mends a finding: in the `FIX-nn` tasks
  that name the criterion and in the review comments of the merged and closed PRs that name it. Then it does not mend that case alone. It
  first writes a test that finds the whole kind and shows that it fails on the finding, and mends at the cause what the test finds. When no
  such test can be written, or the mending needs a rule for one case more, it stops and puts the design to the owner, as ARV-11 does
  with a fix that needs a criterion changed. The PR description names which of the two it was. This is for a finding that gets mended: one
  that may wait is recorded as ARV-13 and ARV-14 say, and the task names the earlier one. It holds in every lane and
  counts inside the two fix rounds of ARV-11. The session judges it; no script checks it.
- **ARV-12** Red: the session first records the findings the PR leaves (ARV-13), then says so in chat with the gate's
  reasons, and the owner reviews and merges as today. With a confirmed blocker the owner either has it fixed in the PR
  (review and gate run again) or merges it as it is, recorded.
- **ARV-13** Every finding of the PR's last review that the PR does not fix is recorded in that PR before it merges,
  whatever its lane, so nothing a review found is left only in a closed PR (ARV-04 keeps that push from starting a
  new round):
  - a defect as a task `records/tasks/FIX-nn.md` in the group `fixes`: the finding, its `file:line`, the
    criterion it breaks, the PR, and `plausible` when that is its verdict;
  - a finding whose fix needs a criterion changed (ARV-11) as a file in `records/owner/` with `Kind: decide`, with
    its `file:line` and the criterion;
  - a blocker too, marked `blocker`, so one the owner merges as it is stays known (ARV-12).

  A task still open whose finding a later review of the same PR no longer reports is removed again in that PR; a fixed record
  (ARV-06) stays.
- **ARV-14** A fix block: the harness may build open `FIX-nn` tasks without asking the owner, since they repair
  criteria that exist and need no spec. At most three rows per build, in its own session, branch and PR, through the
  same review and gate. It starts none while another fix block's PR is open. A `plausible` row is first checked
  against the code; one that is no defect is closed `done (<date>, not a defect)` without a change.
  Amended (owner, 2026-12-29): at once only for a defect that sends wrong light in a show or that the owner is
  troubled by; every other open row waits for the one fix block of a release.
- **ARV-15** *(withdrawn 2026-11-14, owner: releases go by milestone, REL-26)* An auto-merge pushes no tag. A release,
  patch or sub-release, goes out only on the owner's word (REL-26). *(Was: Claude pushes the patch tag within the hour
  after an auto-merged PR that changes the app or the engine.)*

## Calibration
- **ARV-16** `AUTOMERGE` stays off until five PRs have gone through the gate in shadow. A run file lists for each the
  lane, what the owner did, and whether a fix to that PR followed within a week. The owner turns `AUTOMERGE` on after
  reading it, or not.
- **ARV-17** The `## Tracking` section of every PR names its lane, so the owner sees what merged by itself next to
  what it records.

## Not now
- Claude's managed Code Review: Team and Enterprise plans only. The workflow of ARV-01 runs the same plugin's steps.
- A reviewer that approves: GitHub can let Copilot's approval count toward a merge; here the review never approves,
  the gate decides.
- PRs from forks get no secrets on a public repo, so they are *not reviewed* and red.
- The reviewer reads `CLAUDE.md` from the PR's own checkout. A PR that changes it is `high`, so it never merges by
  itself.

## Owner questions
Answered by the owner 2026-11-13: every recommendation accepted ("ja, alle vijf").
1. **Do medium PRs (app, control, profiles) with no findings merge by themselves?** Recommended: yes. Most PRs are
   there, and the core, protocols and daemon stay with the owner. Otherwise: only `low` PRs.
2. **How many fix rounds before the owner?** Recommended: two. Each round is a full review on the owner's plan.
3. **Size limit?** Recommended: 600 changed lines. Larger diffs are where a review misses most.
4. **A patch tag without asking after an auto-merge?** Recommended: yes (ARV-15). A sub-release stays the owner's.
   *Withdrawn 2026-11-14: no tag without the owner's word (REL-26).*
5. **Which token?** Recommended: the owner's subscription (`claude setup-token`), not an API key: no separate bill,
   but every review counts against the plan's usage.
