# Records

One file per task, idea, decision and question, so that builds which run beside each other never write the same lines
(`specs/modules/records.md`). To read them together: `scripts/records.py`, `scripts/dashboard.py`, or the issue with the label
`overview` on GitHub. What was finished or decided before 2026-12-27 is in `BACKLOG.md` and `DECISIONS.md`, ideas up to IDEA-100
in `IDEAS.md`.

`tasks/<id>.md`, one sentence with a verifiable result; `S` is at most 2 hours, `M` half a day, `L` a day, `XL` is split:

    # FIX-207

    Status: todo
    Size: S
    Group: fixes
    Spec: ENG-01

    What is wrong or missing, and what holds when it is done (`file:line`, review of #640).

    ## Owner
    Only at `gate3` or `blocked`: what he must do, or what it waits for, in at most five lines.

    ## Built
    When it is done: what was made and how, for whoever works on it next.

`Status:` is `todo`, `doing`, `done (<date>, #<PR>)`, `done (<date>, not a defect)`, ``gate3: `<checklist>` `` (merged, only the owner's
hardware run is left) or `blocked: <on what>`.

`groups/<slug>.md`, what a batch is about: a title, its spec and who approved it, and the `Builds:` line.

`ideas/IDEA-nn.md`; it names its tasks, never that one is open:

    # IDEA-101 — <title>

    Status: triaged
    Phase: 2
    Module: UI

    **Owner's intent:** …

`decisions/<YYYY-MM-DD>-<slug>.md`; the line `Changes:` only when it changes an older one:

    # <title> (<ids>, owner)

    **Decision:** …
    **Alternatives:** …
    **Reasoning:** …
    **Reversal trigger:** …

    Changes: 2026-11-15 — <title of the older one>

`owner/<slug>.md`, something only the owner can decide or do; `Holds up:` and `Answer:` only when there is something to say:

    # <the question in a few words>

    Kind: decide
    Holds up: 1.0
    Answer: yes (owner, 2026-12-28)

    …
