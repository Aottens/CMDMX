#!/usr/bin/env python3
"""Check that the records, STATE.md and the run files are kept up to date (run by CI, also locally).

The records (specs/modules/records.md):
- RCD-02/03: a task file has its heading, Status, Size, Group, Spec and sentence; a gate3 names a checklist that
  exists; gate3 and blocked say under `## Owner`, in at most OWNER_MAX_LINES lines, what is waited for. An owner file
  has a title, `Kind: decide|do`, a text and, when answered, `(owner, <date>)`.
- RCD-05/06: an idea file has its heading, Status, Phase and Module; no idea says that a task is open. A decision file
  is dated, titled, and `Changes:` names a decision that exists. Every `### IDEA-nn` in IDEAS.md has a row and back.
- RCD-07: BACKLOG.md and DECISIONS.md are history: every row is done and, against the base commit, neither file
  changes (but for the PR that brings in records/). IDEAS.md takes no id above IDEAS_MAX.
- RCD-08/TRK-09: an id is used once, over the files and the history.
- RCD-09: STATE.md has exactly STATE_SECTIONS, at most STATE_MAX_LINES lines of STATUS_MAX_WIDTH characters and no
  version number. README.md's `## Status` has at most STATUS_MAX_LINES lines of STATUS_MAX_WIDTH characters, no version
  number and names no task. ## Next names an open task, and ## Status links groups that have one: these two fail a PR
  that finishes a task and are a `warning:` on any other.

- A run file from 2026-10-24 on has `## Open points`: `- none`, or one line per point ending in
  `→ <where it went>` (a task id, an IDEA id or an existing file in backticks).
- A run file with `-LD-` in its name has every section of LD_SECTIONS (LDR-18).
- With PR_TITLE set (TRK-10): every task id in the title is not `todo` or `doing` (the PR updates its status), unless
  the title starts with `specs:`, and PR_BODY has a `## Tracking` section.
- With a `specs:` PR_TITLE (RSC-09): PR_BODY has a `## Research` section holding the path of an existing
  docs/research/<topic>.md, or `none needed:` with a reason on the same line.
- With PR_TITLE set (CHO-11): a PR that changes a criterion line under specs/, and every `specs:` PR, has a
  `## Choices` section with `none needed: <why>` or at most MAX_CHOICES answered questions, none left open.

With --summary <base> it prints, in Markdown, what this branch changes against <base>: new and
moved tasks and ideas, new decisions, owner files added, answered or removed, and the open points of the run files it
touches. CI writes it to the job summary; paste it into the PR description under "## Tracking". It also warns (never
fails) when subprojects/app/Sources changes without subprojects/website/manual/ (WEB-33).

Usage: scripts/check-tracking.py [--summary origin/main]  (PR_TITLE="core: … (VS2-26)" to check a title)
"""
import importlib.util
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

import records
from records import TASK

ROOT = Path(__file__).resolve().parent.parent
STATUSES = ("todo", "doing", "done", "gate3", "blocked")
SIZES = ("S", "M", "L", "XL")
IDEAS_MAX = 100
OWNER_MAX_LINES = 5
RUNS_FROM = "2026-10-24"
STATUS_MAX_LINES = 8
STATUS_MAX_WIDTH = 120
STATE_MAX_LINES = 40
LD_SECTIONS = ["Build", "Scenarios", "What the LD tried", "Where it got stuck", "What it could not find",
               "Manual and app disagree", "Safety", "Open points"]
STATE_SECTIONS = ["Now", "Next", "Good to know"]
MAX_CHOICES = 3
errors, warnings = [], []


def open_points(text):
    """The `- ` lines under `## Open points`, or None when the section is missing."""
    m = re.search(r"^## Open points[^\n]*\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    return None if m is None else [l[2:].strip() for l in m.group(1).splitlines() if l.startswith("- ")]


def status_text(readme):
    """The text under README's `## Status`, or "" when the section is missing."""
    m = re.search(r"^## Status\n(.*?)(?=^## )", readme, re.M | re.S)
    return m.group(1) if m else ""


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True).stdout


def base_commit():
    """The commit this branch is compared with, or "" (only a pull_request run must have one)."""
    in_ci = os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
    # In CI, HEAD is the merge commit GitHub made and its first parent is main as it was then; origin/main may
    # have moved on since. Elsewhere it is where the branch left main.
    base = git("rev-parse", "--verify", "-q", "HEAD^1").strip() if in_ci else git("merge-base", "origin/main", "HEAD").strip()
    if in_ci and not base:
        errors.append("cannot compare with main: HEAD has no first parent (fetch-depth: 2 in tracking.yml)")
    return base


files = records.read()
tasks, ideas, decisions = records.tasks(files), records.ideas(files), records.decisions(files)
status = {id: task.state for id, task in tasks.items()}
base = base_commit()
old_files = records.read(base) if base else {}
old_tasks = records.tasks(old_files)
had_records = any(path.startswith("records/") for path in old_files)

if had_records:  # RCD-07
    for name in ("BACKLOG.md", "DECISIONS.md"):
        if files.get(name) != old_files.get(name):
            errors.append(f"{name} is history and is not changed any more; write a file in records/")

rows = list(records.backlog_rows(files.get("BACKLOG.md", "")))
for n, cells, _ in rows:
    if status[cells[0]] != "done" and tasks[cells[0]].where.startswith("BACKLOG.md"):
        errors.append(f"BACKLOG.md:{n}: {cells[0]} is not done; an open task is a file in records/tasks/")

# RCD-08, TRK-09
used = [cells[0] for _, cells, _ in rows] + [id for _, id, _ in records.folder(files, "tasks")]
used += [id for id, idea in records.ideas({"IDEAS.md": files.get("IDEAS.md", "")}).items()]
used += [id for _, id, _ in records.folder(files, "ideas")]
for id, count in Counter(used).items():
    if count > 1:
        errors.append(f"{id} is used by {count} records; one would hide the other (`scripts/records.py new <prefix>`)")

for path, id, text in records.folder(files, "tasks"):  # RCD-02, RCD-03
    cell, state = tasks[id].status, status[id]
    if text.split("\n", 1)[0].strip() != f"# {id}":
        errors.append(f"{path}: the heading must be `# {id}`, as the file is named")
    for name in ("Status", "Size", "Group", "Spec"):
        if not records.field(text, name):
            errors.append(f"{path}: needs a `{name}:` line")
    if cell and state not in STATUSES:
        errors.append(f"{path}: status must start with one of {', '.join(STATUSES)}: {cell[:60]}")
    if tasks[id].size and tasks[id].size not in SIZES:
        errors.append(f"{path}: Size must be one of {', '.join(SIZES)}")
    if tasks[id].slug and f"records/groups/{tasks[id].slug}.md" not in files:
        errors.append(f"{path}: Group `{tasks[id].slug}` has no file in records/groups/")
    if not tasks[id].text:
        errors.append(f"{path}: needs the task in one sentence below its fields")
    if state == "gate3":
        checklist = re.match(r"gate3: `([^`]+)`", cell)
        if not checklist or not (ROOT / checklist.group(1)).exists():
            errors.append(f"{path}: gate3 needs an existing checklist: gate3: `tests/…`")
    if state in ("gate3", "blocked"):
        said = [line for line in tasks[id].owner.splitlines() if line.strip()]
        if not said:
            errors.append(f"{path}: {state} needs a `## Owner` section: what he must do, or what it waits for")
        if len(said) > OWNER_MAX_LINES:
            errors.append(f"{path}: ## Owner has {len(said)} lines, at most {OWNER_MAX_LINES} lines")

for path, item in records.owner(files).items():  # RCD-03
    if not item.title:
        errors.append(f"{path}: must start with `# <title>`")
    if item.kind not in ("decide", "do"):
        errors.append(f"{path}: needs `Kind: decide` or `Kind: do`")
    if item.answer is not None and not re.fullmatch(r".*\w.* \(owner, \d{4}-\d\d-\d\d\)", item.answer):
        errors.append(f"{path}: Answer must be `Answer: <what he said> (owner, <YYYY-MM-DD>)`")
    if not item.body:
        errors.append(f"{path}: needs a text that says what he must decide or do")

for path, id, text in records.folder(files, "ideas"):  # RCD-05
    if not records.heading(text).startswith(f"{id} — "):
        errors.append(f"{path}: the heading must be `# {id} — <title>`, as the file is named")
    for name in ("Status", "Phase", "Module"):
        if not records.field(text, name):
            errors.append(f"{path}: needs a `{name}:` line")

history = files.get("IDEAS.md", "")
# Also the short forms `FXL-01..04 todo` (expand) and `FXL-04, 05 todo`.
said_open = rf"({TASK})(?: #\d+)?(?:(?:,| and) \d+)*`?,? (?:(?:is|at|still) )*(?:todo|doing|gate ?3|blocked)\b"
for path, text in [("IDEAS.md", history)] + [(path, text) for path, _, text in records.folder(files, "ideas")]:
    for id in dict.fromkeys(re.findall(said_open, records.expand(text))):
        if id in status:
            errors.append(f"{path}: says how {id} stands; name the task only, the overview adds its status (RCD-05)")

indexed = set(re.findall(r"^\| (IDEA-\d+) \|", history, re.M))
headed = set(re.findall(r"^### (IDEA-\d+)\b", history, re.M))
for idea in sorted(headed - indexed):
    errors.append(f"IDEAS.md: {idea} has a section but no row in the index table")
for idea in sorted(indexed - headed):
    errors.append(f"IDEAS.md: {idea} has an index row but no section")
for idea in sorted(i for i in indexed | headed if int(i[5:]) > IDEAS_MAX):
    errors.append(f"IDEAS.md: {idea} is new; a new idea is a file in records/ideas/")

known = {f"{d.date} — {d.title}" for d in decisions}
for path, name, text in records.folder(files, "decisions"):  # RCD-06
    if not re.match(r"\d{4}-\d\d-\d\d-", name) or not records.heading(text):
        errors.append(f"{path}: a decision is `<YYYY-MM-DD>-<slug>.md` and starts with `# <title>`")
    for old in records.changes(text):
        if old not in known:
            errors.append(f"{path}: Changes names no decision: {old[:60]}")

for run in sorted(ROOT.glob("tests/*/runs/*.md")):
    if run.name[:10] < RUNS_FROM:
        continue
    where = run.relative_to(ROOT)
    text = run.read_text()
    if "-LD-" in run.name:
        for section in LD_SECTIONS:
            if not re.search(rf"^## {re.escape(section)}[ \t]*$", text, re.M):
                errors.append(f"{where}: an LD run needs a `## {section}` section (LDR-18)")
    points = open_points(text)
    if points is None:
        errors.append(f"{where}: needs a `## Open points` section (`- none` when there are none)")
        continue
    for point in points:
        if point == "none":
            continue
        target = re.search(r"→ *(`([^`]+)`|\S+)\s*$", point)
        ok = target and (target.group(2) and (ROOT / target.group(2)).exists() or target.group(1) in status or target.group(1) in ideas)
        if not ok:
            errors.append(f"{where}: open point needs `→ <BACKLOG id | IDEA id | `existing file`>`: {point[:60]}")


readme = (ROOT / "README.md").read_text()
status_lines = [line for line in status_text(readme).splitlines() if line.strip()]
if len(status_lines) > STATUS_MAX_LINES:
    errors.append(f"README.md: ## Status has {len(status_lines)} lines, at most {STATUS_MAX_LINES}; rewrite it; a feature belongs in the manual, not in the README")
for line in status_lines:
    if len(line) > STATUS_MAX_WIDTH:
        errors.append(f"README.md: ## Status line is {len(line)} characters, at most {STATUS_MAX_WIDTH}: {line[:40]}…")
status_blob = "\n".join(status_lines)
if re.search(r"\bv?\d+\.\d+\.\d+\b", status_blob):
    errors.append("README.md: ## Status names a version number; link the latest release instead, a version there is stale once a tag is pushed")
for task in dict.fromkeys(records.named(status_blob, status)):
    errors.append(f"README.md: ## Status names {task}; link what is next as a group (records/groups/<slug>.md)")

# RCD-09: two builds can together finish the last open task, so these only fail the PR that finishes one.
finishes = any(state == "done" and id in old_tasks and old_tasks[id].state != "done" for id, state in status.items())
late = errors if finishes else warnings
groups = re.findall(r"records/groups/([\w.-]+)\.md", status_blob)
if not groups:
    late.append("README.md: ## Status links no group; link what is next (records/groups/<slug>.md)")
for slug in dict.fromkeys(groups):
    if f"records/groups/{slug}.md" not in files:
        errors.append(f"README.md: ## Status links records/groups/{slug}.md, which does not exist")
    elif not any(t.slug == slug and t.state != "done" for t in tasks.values()):
        late.append(f"README.md: ## Status links the group {slug}, which has no open task; rewrite the status")

state = files.get("STATE.md", "")
if re.findall(r"^## (.+)$", state, re.M) != STATE_SECTIONS:
    errors.append(f"STATE.md: its sections must be exactly: {', '.join(STATE_SECTIONS)}")
if len(state.splitlines()) > STATE_MAX_LINES:
    errors.append(f"STATE.md: {len(state.splitlines())} lines, at most {STATE_MAX_LINES}; it is the handoff, not a log")
for n, line in enumerate(state.splitlines(), 1):
    if len(line) > STATUS_MAX_WIDTH:
        errors.append(f"STATE.md:{n}: {len(line)} characters, at most {STATUS_MAX_WIDTH}")
if re.search(r"\bv?\d+\.\d+\.\d+\b", state):
    errors.append("STATE.md: names a version number; a version there is stale once a tag is pushed")
if not any(status[t] != "done" for t in records.named(records.expand(records.sections(state).get("Next", "")), status)):
    late.append("STATE.md: ## Next names no open task; say what is next")

if os.environ.get("PR_TITLE") and "## Tracking" not in os.environ.get("PR_BODY", ""):
    errors.append("PR description: add a `## Tracking` section with `scripts/check-tracking.py --summary origin/main`")

title = os.environ.get("PR_TITLE", "")
for task in [] if title.startswith("specs:") else re.findall(TASK, title):  # TRK-10
    if status.get(task) in ("todo", "doing"):
        errors.append(f"{tasks[task].where}: {task} is in the PR title but still {status[task]}; set it to done (date, #PR)")

def pr_section(name):
    """The text under `## <name>` in PR_BODY, or "" when the section is missing."""
    m = re.search(rf"^## {name}[ \t]*\r?\n(.*?)(?=^## |\Z)", os.environ.get("PR_BODY", ""), re.M | re.S)
    return m.group(1) if m else ""


if title.startswith("specs:"):  # RSC-09
    research = pr_section("Research")
    if not (re.search(r"none needed:[^\n<]*\w", research)
            or any((ROOT / f).is_file() for f in re.findall(r"docs/research/[\w.-]+\.md", research))):
        errors.append("PR description: a `specs:` PR needs a `## Research` section with an existing `docs/research/<topic>.md` or `none needed: <why>`")


def changed_criteria():
    """The files under specs/ whose criteria this branch changes, by the risk gate's own rule (ARV-05)."""
    if not base:
        return []
    spec = importlib.util.spec_from_file_location("risk_gate", ROOT / "scripts/risk-gate.py")
    gate = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gate)
    now = lambda f: (ROOT / f).read_text() if (ROOT / f).is_file() else ""
    # --no-renames: a moved spec counts as its criteria leaving one file and arriving in another.
    files = git("diff", "--no-renames", "--name-only", base, "--", "specs").splitlines()
    return [f for f in files if f.endswith(".md") and gate.changes_criteria(git("show", f"{base}:{f}"), now(f))]


if title:  # CHO-11
    changed = changed_criteria()
    choices = pr_section("Choices")
    if changed or title.startswith("specs:"):
        # Every line counts, however it is written, up to a footer: an open question must not hide as `* ` or as text.
        body = re.split(r"^(?:---|🤖)", choices, maxsplit=1, flags=re.M)[0]
        lines = [l.strip() for l in body.splitlines() if l.strip()]
        answered = [l for l in lines if re.fullmatch(r"- .*\w.* → .*\w.* \(owner, \d{4}-\d\d-\d\d\)", l)]
        for line in lines:
            if line not in answered and not re.match(r"- settled:[^<]*\w|none needed:", line):
                errors.append(f"PR description: ## Choices has a line that is not answered by the owner: {line[:60]}")
        if len(answered) > MAX_CHOICES:
            errors.append(f"PR description: ## Choices has {len(answered)} questions, at most {MAX_CHOICES}; split the spec (CHO-06)")
        if not answered and not re.search(r"^none needed:[^\n<]*\w", choices, re.M):
            why = f"changes criteria in {', '.join(changed)}" if changed else "is a `specs:` PR"
            errors.append(f"PR description: this PR {why}, so it needs a `## Choices` section with `none needed: <why>` "
                          "or `- <question> → <answer> (owner, <YYYY-MM-DD>)`")


def summary(base):
    out = [f"### Tracking changes against `{base}`", ""]
    before = records.read(base)
    old = records.tasks(before)
    for id, task in tasks.items():
        if id not in old:
            out.append(f"- **New task {id}** ({task.status}): {task.text[:140]}")
        elif old[id].status != task.status:
            out.append(f"- **{id}** {old[id].status[:60]} → **{task.status[:100]}** — {task.text[:80]}")
    old_ideas = records.ideas(before)
    for id, idea in ideas.items():
        if id not in old_ideas:
            out.append(f"- **New idea {id}** ({idea.status}): {idea.title}")
        elif old_ideas[id].status != idea.status:
            out.append(f"- **{id}** {old_ideas[id].status} → **{idea.status}** — {idea.title}")
    old_decisions = {(d.date, d.title) for d in records.decisions(before)}
    out += [f"- **New decision** {d.date}: {d.title}" for d in decisions if (d.date, d.title) not in old_decisions]
    if any(path.startswith("records/") for path in before):  # else every owner file is the migration's
        was, now = records.owner(before), records.owner(files)
        for path, item in now.items():
            if path not in was:
                out.append(f"- **For the owner** ({item.kind}): {item.title}")
            if item.answer and (path not in was or was[path].answer != item.answer):
                out.append(f"- **Answered** {item.title}: {item.answer}")
        out += [f"- **Removed for the owner:** {was[path].title}" for path in was if path not in now]
    for name in git("diff", "--name-only", base, "--", "tests/manual/runs", "tests/hardware/runs").split():
        points = open_points((ROOT / name).read_text()) if (ROOT / name).exists() else None
        out.append(f"- Run `{name}`, open points: " + ("none" if not points or points == ["none"] else ""))
        out.extend(f"  - {p}" for p in points or [] if p != "none")
    changed = git("diff", "--name-only", base).split()
    if any(f.startswith("subprojects/app/Sources") for f in changed) and not any(
            f.startswith("subprojects/website/manual/") for f in changed):
        out.append("- **Warning (WEB-33):** changes subprojects/app/Sources but not the manual (subprojects/website/manual/)")
    if len(out) == 2:
        out.append("No record or run-file changes.")
    return "\n".join(out)


if "--summary" in sys.argv:
    print(summary(sys.argv[sys.argv.index("--summary") + 1]))
    print()
for warning in warnings:
    print(f"warning: {warning}")
print("\n".join(errors) or "tracking ok")
sys.exit(1 if errors else 0)
