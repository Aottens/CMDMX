# IDEA-101 — One file per task, idea, decision and question, so builds beside each other do not conflict

Status: built (RCB-01); spec `records.md` RCD-01..15
Phase: harness, now (owner, 2026-12-27)
Module: RCD, TRK, ARV

**Owner's intent:** in the morning several pull requests are ready; he merges the first and the others have conflicts. He does not
review code and accepts a pull request that is there, so he asks how this is solved.

**What was measured:** 149 merges in two weeks, 28 conflicts, 27 of them only in `BACKLOG.md`, `STATE.md` and the like.

**What it touches now:** the records, their checks, the dashboard and the working rules. CMVERSE has the same pattern (10 of 11).
