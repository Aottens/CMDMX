# RCB-01

Status: done (2026-12-27, #645)
Size: L
Group: records
Spec: RCD-01..15

Every open task, every later idea and decision and everything that waits for the owner is a file of its own in `records/`, `scripts/records.py` and the dashboard show them together, the overview stands in one issue, and two builds that each finish a task and add records merge one after the other without a conflict (`rcd_01_two_builds_merge_without_a_conflict`).

## Built
`scripts/records.py` holds the only parser of the records; `check-tracking.py` and `dashboard.py` import it, the risk gate does not,
because automerge runs that file alone. The 82 open rows of `BACKLOG.md` moved word for word, the runs under *Waiting on the owner*
went to `## Owner` of their gate 3 tasks, the small checks and the questions to `records/owner/`. `BACKLOG.md` and `DECISIONS.md` are
closed and CI fails a PR that changes them. The spec reader read RCD before it was built; ten findings, all worked in.
