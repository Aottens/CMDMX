# Module spec: tracking (TRK)

Owner: `scripts/check-tracking.py`, `scripts/dashboard.py`, the SessionStart hook in `.claude/settings.json`.
Status: asked for by the owner 2026-11-05 ("make sure this does not keep drifting", "a dashboard that keeps itself
up to date"); the owner approves these criteria by merging their PR. Tests: `scripts/test_tracking.py`.

The owner cannot see where the project stands when `STATE.md` drifts from the tasks (`records.md`), or when a checkout lags
behind `main`. So the handoff repeats as little as it can, CI compares what is left, and everything that shows the
state reads it from `main`.

## Handoff
- **TRK-01**, **TRK-02** and **TRK-03** (the sections of `STATE.md`, and what it must name) are replaced by RCD-03 and
  RCD-09 (`records.md`, 2026-12-27): every build had to rewrite the same lines, so builds conflicted.
- **TRK-09** Every task id is used once, over `records/tasks/` and `BACKLOG.md` (RCD-08). CI fails otherwise (VS8-10 had two
  rows; one hid the other's `todo`).
- **TRK-10** With `PR_TITLE` set, every task id in the title has a status that is not `todo` or `doing`, and `PR_BODY` has a
  `## Tracking` section; CI fails otherwise. A title that starts with `specs:` skips the id rule but not the
  `## Tracking` rule: a spec PR names criteria, and a criterion can share its id with a build task (#499 named LNK-03).
  Run it locally before `gh pr create` with the planned title and body (CLAUDE.md step 5). Approved by owner
  2026-12-13.
- **TRK-04** Every session start prints `STATE.md` as it is on `main`, whatever the checkout is on.

## Dashboard
- **TRK-05** `scripts/dashboard.py` shows `origin/main`, never the working tree. It fetches at least every 30 s and
  the open page follows without a reload or a restart.
- **TRK-06** It serves on 127.0.0.1 only, uses the Python standard library plus `git` and `gh`, and changes nothing.
- **TRK-07** The page shows what waits on the owner first, then Now and Next, progress per group, every
  task with search and filters by status and group, open PRs with their checks, recent merges, releases, the
  workflows on `main` and the version installed on this Mac.
- **TRK-08** A failing `git` or `gh` keeps the last good data on the page, says which source failed and how old its
  data is, and the dashboard keeps running.
