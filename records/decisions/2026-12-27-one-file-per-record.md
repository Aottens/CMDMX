# One file per record; no overview is committed (RCD-01..15, IDEA-101, owner)

**Decision:** every open task and every later task, idea, decision and question for the owner is a file of its own in `records/`. The
overviews are made when someone looks: `scripts/records.py`, the dashboard, and one issue on GitHub that he can read on his phone.
`BACKLOG.md` and `DECISIONS.md` are closed as history, `STATE.md` keeps now, next and good to know.
**Alternatives:** git's `union` merge for the tables, which keeps both versions of a changed row; an overview that every PR
regenerates, which conflicts again; only a merge train, which would solve the same 27 conflicts by hand each time; moving the
finished tasks and old decisions too, which changes a thousand entries and every reference to them for nothing.
**Reasoning:** 27 of the 28 conflicts in two weeks were in records, not in code.
**Reversal trigger:** conflicts in `records/` as often as before, or records that nobody finds.
