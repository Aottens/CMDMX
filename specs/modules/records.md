# Module spec: records (RCD)

Owner: `records/`, `scripts/records.py`, `scripts/check-tracking.py`, `scripts/dashboard.py`. Tests: `scripts/test_tracking.py`,
`scripts/test_risk_gate.py`.
Status: asked for by the owner 2026-12-27 (IDEA-101): several PRs wait in the morning, he merges the first, and the
others conflict.

In the two weeks before 2026-12-27, 149 PRs merged and `main` conflicted with a branch 28 times. In 27 of the 28 no code
was involved, only records: `BACKLOG.md` 15 times, `STATE.md` 10, `IDEAS.md` 5, the engine's `STATE.md` 4, `README.md` 3 and
`DECISIONS.md` 3. Every build writes in the same few files, often on neighbouring lines. So each record gets a file of its
own, and what shows them together is made when someone looks and is never committed.

## The files
- **RCD-01** Each record is one file:
  - `records/tasks/<id>.md`, a task or a finding (`FIX-nn`);
  - `records/groups/<slug>.md`, what a batch of tasks is about, with its `Builds:` line;
  - `records/ideas/IDEA-nn.md`;
  - `records/decisions/<YYYY-MM-DD>-<slug>.md`;
  - `records/owner/<slug>.md`, something only the owner can decide or do that is no task's hardware run.

  Two builds that each finish a task, record a finding, a decision and an idea merge into `main` one after the other
  without a conflict. No overview of the records is committed.
- **RCD-02** A task file starts with `# <id>`, then the lines `Status:`, `Size:` (S, M, L or XL), `Group:` (a file in
  `records/groups/`) and `Spec:` (criteria ids, or `—`), then the task in one sentence with its verifiable result. The
  name, the heading and the fields must agree and be there; CI fails otherwise. The status words and what they mean stay
  as they were: `todo`, `doing`, `done (<date>, #<PR>)` or `done (<date>, not a defect)`, ``gate3: `<checklist>` `` and
  `blocked: <on what>`. CI looks at the first word, and whether the checklist of a `gate3` exists.
- **RCD-03** A task at `gate3` or `blocked` has a section `## Owner` that says what he must do, or what it waits for, in at
  most five lines. CI fails otherwise. A file in `records/owner/` starts with `# <title>`, then
  `Kind: decide` or `Kind: do`, then, when there is something to say, `Holds up: <release or build>` and `Answer: <what he
  said> (owner, <YYYY-MM-DD>)`; CI fails on another kind. The session he answers writes the `Answer:` line in its next PR,
  so no other session asks him again. The PR that acts on the answer deletes the file; when nothing has to change, the
  answer becomes a decision and the file goes in that same PR.
- **RCD-04** What a build made and how, which used to go on top of a subproject's `STATE.md`, goes under `## Built` in its
  task's file. *Current step* in the four subproject `STATE.md` files is closed; the other sections there stay, and change
  only when they are no longer true.
- **RCD-05** An idea file starts with `# IDEA-nn — <title>`, then the lines `Status:`, `Phase:` and `Module:`. No idea, in
  `records/ideas/` or in `IDEAS.md`, says that a task is `todo`, `doing`, at gate 3 or blocked; it names the tasks, and
  `records.py show IDEA-nn` adds how they stand. CI fails otherwise. So finishing a task never touches its idea.
- **RCD-06** A decision file holds what an entry of `DECISIONS.md` held: a title, the decision, the alternatives, the
  reasoning and the reversal trigger. A decision that changes an older one is a new file with a line
  `Changes: <YYYY-MM-DD> — <title of the old one>`; CI fails when there is no such decision.

## What was there
- **RCD-07** `BACKLOG.md` and `DECISIONS.md` are history: the finished tasks and the decisions up to 2026-12-27. They stay
  where they are, so every reference to them holds, and every tool reads them along. A PR that changes one of them fails;
  only the PR that brings in `records/` does not. A finished task that comes back (a revert, a defect in it) gets a new id
  that names the old one.
  Every task that was not finished moved to its own file. `IDEAS.md` keeps the ideas up to IDEA-100, which may be changed
  there; a new id in it fails.
- **RCD-08** An id is used once, over the files and the history together. CI fails otherwise.

## The handoff
- **RCD-09** `STATE.md` has exactly the sections Now, Next and Good to know, at most 40 lines of at most 120 characters, and
  no version number. *Next* names at least one task that is open. It may name a finished one: the overview marks it, and the
  build that finishes it leaves `STATE.md` alone unless nothing open is left there. README's `## Status` never shows
  finished work as next (the owner's wish of 2026-11-01): it names no task, but links what is next as groups
  (`records/groups/<slug>.md`), and every group it links has an open task, so only the build that ends a group rewrites
  it. Two builds can each pass and together finish the last open task, so these two rules only fail a PR that itself
  finishes a task; on another PR they are a warning. This replaces TRK-01..03. What waits for the owner and what is blocked is read from the task files and `records/owner/`.

## Seeing them together
- **RCD-10** `scripts/records.py` prints, for the working tree or with `--ref <git ref>` for a commit:
  - without a command: `STATE.md` with the finished tasks in *Next* marked, what waits for the owner, what is blocked,
    what he answered and is not built yet, and the open tasks per group, one line each, with the branch that already
    changes a task named behind it;
  - `show <id>`: one task or idea in full, from its file or from the history;
  - `decisions [<word> …]`: date and title of every decision, newest first; with words, those whose title or text holds
    all of them; under a decision that a later one changes, that later one;
  - `new <prefix>`: the next free number for that prefix (`new FIX`, `new IDEA`), over the working tree, the history and
    every local and remote branch, after a `git fetch`. Two sessions that ask in the same minutes can still get the same
    one; git then reports a conflict on that one file, and the later PR takes a new number.

  It uses the Python standard library and `git`, and changes nothing in the working tree.
- **RCD-11** The dashboard (TRK-05..08) shows the same from `origin/main`: the bars count a group's tasks from the files and
  the history together.
- **RCD-14** After every push to `main` a workflow puts the overview of RCD-10 in one issue with the label `overview`, so the
  owner can read on his phone what waits for him. It rewrites that issue and never makes a second one; it may write
  issues and nothing else.
- **RCD-15** A session that starts on a task sets it to `doing`, commits that and pushes its branch before it builds, so
  another session sees the branch behind the task in the overview and leaves it alone. The same PR sets it to `done`.
- **RCD-12** A session no longer reads `DECISIONS.md` whole before it starts, but runs `records.py --ref origin/main` and
  looks up the decisions on its subject with `records.py decisions <word>`.

## The review and the gate
- **RCD-13** For the risk gate `records/decisions/` has impact `medium`, as `DECISIONS.md` has, and the rest of `records/`
  `low`, as `BACKLOG.md` has. A finding counts as recorded (ARV-13, ARV-18) when an added line in `records/` or
  `STATE.md` names its `file:line`, and a push that changes only `low` files starts no new review round (ARV-04), also when
  a finding names one of the `low` files in `records/`. A push with a decision file in it is reviewed.

## The changeover
A branch from before `records/` that changes `BACKLOG.md`, `DECISIONS.md` or the old sections of `STATE.md` conflicts once or
fails CI. The session that owns it takes `main`'s version of those files and writes its own records in files.

## Not solved here
Two PRs that change the same code still conflict (once in those two weeks), and two that each pass can break something
together. That is for the merge train (IDEA-102).
