#!/usr/bin/env python3
"""The records (specs/modules/records.md): one file each, read together with the history. The other tools import this.

Usage:
  scripts/records.py [--ref <git ref>]           the overview: state, what waits for the owner, open tasks
  scripts/records.py show <id>                   one task or idea in full, from its file or the history
  scripts/records.py decisions [<word> ...]      date and title of every decision (that holds all the words)
  scripts/records.py new <prefix>                the next free number for FIX, IDEA, ... over every branch

Standard library and git only; changes nothing in the working tree.
"""
import argparse
import io
import re
import subprocess
import tarfile
from collections import namedtuple
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HISTORY = ("BACKLOG.md", "DECISIONS.md", "IDEAS.md", "STATE.md")
TASK = r"[A-Z][A-Z0-9]*-[0-9A-Za-z.]+"
CUT = 160


class Task(namedtuple("Task", "where text spec size status group owner built slug")):
    """`status` is the whole cell, `group` the group's title, `slug` its file ("" for a BACKLOG row)."""

    @property
    def state(self):
        return self.status.split(":")[0].split(" ")[0]


Idea = namedtuple("Idea", "where title status phase module text")
Decision = namedtuple("Decision", "date title text changes")
Owner = namedtuple("Owner", "title kind holds answer body")


def git(*args, check=True):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=check, timeout=60).stdout


def read(ref=None):
    """{path: text} of the records and the history, from the working tree or from a commit."""
    if ref is None:
        paths = [ROOT / name for name in HISTORY] + sorted(ROOT.glob("records/**/*.md"))
        return {p.relative_to(ROOT).as_posix(): p.read_text() for p in paths if p.is_file()}
    present = [p for p in git("ls-tree", "--name-only", ref).splitlines() if p == "records" or p in HISTORY]
    if not present:
        return {}
    tar = subprocess.run(["git", "archive", "--format=tar", ref, "--", *present], cwd=ROOT, capture_output=True,
                         check=True, timeout=60).stdout
    with tarfile.open(fileobj=io.BytesIO(tar)) as archive:
        return {m.name: archive.extractfile(m).read().decode() for m in archive if m.isfile() and m.name.endswith(".md")}


def folder(files, name):
    """(path, stem, text) of the files in records/<name>/."""
    start = f"records/{name}/"
    return [(path, path[len(start):-3], files[path]) for path in sorted(files) if path.startswith(start)]


def field(text, name):
    """The value of a `Name: value` line above the first `## `, or None."""
    m = re.search(rf"^{name}:[ \t]*(.*?)[ \t]*$", text.split("\n## ")[0], re.M)
    return m.group(1) if m else None


def body(text, *fields):
    """What stands above the first `## `, without the `# ` heading and the field lines."""
    lines = text.split("\n## ")[0].splitlines()
    return "\n".join(l for l in lines if not l.startswith("# ") and l.split(":")[0] not in fields).strip()


def heading(text):
    first = text.split("\n", 1)[0]
    return first[2:].strip() if first.startswith("# ") else ""


def sections(text):
    """The `## ` sections as {title: body}."""
    return {m[0]: m[1].strip() for m in re.findall(r"^## ([^\n]+)\n(.*?)(?=^## |\Z)", text, re.M | re.S)}


def task_text(text):
    return body(text, "Status", "Size", "Group", "Spec")


def group_title(text):
    return heading(text).split(" (")[0]


def backlog_rows(text):
    """(line number, cells, heading it sits under) of every BACKLOG table row."""
    section = ""
    for n, line in enumerate(text.splitlines(), 1):
        title = re.match(r"#{2,3} (.+)", line)
        if title:
            section = title.group(1).split(" (")[0]
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if line.startswith("| ") and cells[0] not in ("Id", "---") and len(cells) >= 3:
            yield n, cells, section


def tasks(files):
    """{id: Task}: the BACKLOG rows, then the task files."""
    found = {}
    for n, cells, section in backlog_rows(files.get("BACKLOG.md", "")):
        found[cells[0]] = Task(f"BACKLOG.md:{n}", cells[1], cells[2] if len(cells) >= 5 else "",
                               cells[-2] if len(cells) >= 4 else "", cells[-1], section, "", "", "")
    groups = {slug: group_title(text) for _, slug, text in folder(files, "groups")}
    for path, id, text in folder(files, "tasks"):
        slug, more = field(text, "Group") or "", sections(text)
        found[id] = Task(path, task_text(text), field(text, "Spec") or "", field(text, "Size") or "",
                         field(text, "Status") or "", groups.get(slug, slug), more.get("Owner", ""),
                         more.get("Built", ""), slug)
    return found


def ideas(files):
    """{IDEA-nn: Idea}: the IDEAS.md index and sections, then the idea files."""
    history = files.get("IDEAS.md", "")
    texts = {m[1]: m[0].strip() for m in re.findall(r"^(### (IDEA-\d+)\b.*?)(?=^##+ |\Z)", history, re.M | re.S)}
    found = {}
    for line in history.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if re.match(r"\| IDEA-\d+ \|", line):
            cells += [""] * (5 - len(cells))
            found[cells[0]] = Idea("IDEAS.md", *cells[1:5], texts.get(cells[0], ""))
    for path, id, text in folder(files, "ideas"):
        title = heading(text).partition(" — ")[2]
        found[id] = Idea(path, title, field(text, "Status") or "", field(text, "Phase") or "",
                         field(text, "Module") or "", text.strip())
    return found


def changes(text):
    """The decisions a decision changes, as `<date> — <title>`."""
    return re.findall(r"^Changes:[ \t]*(.*?)[ \t]*$", text, re.M)


def decisions(files):
    """Every Decision, newest first."""
    found = [Decision(name[:10], heading(text), text, changes(text)) for _, name, text in folder(files, "decisions")][::-1]
    for date, title, text in re.findall(r"^## (\d{4}-\d\d-\d\d) — ([^\n]*)\n(.*?)(?=^## |\Z)",
                                        files.get("DECISIONS.md", ""), re.M | re.S):
        found.append(Decision(date, title.strip(), text, changes(text)))
    return sorted(found, key=lambda d: d.date, reverse=True)


def owner(files):
    """{path: Owner} of records/owner/."""
    return {path: Owner(heading(text), field(text, "Kind"), field(text, "Holds up"), field(text, "Answer"),
                        body(text, "Kind", "Holds up", "Answer"))
            for path, _, text in folder(files, "owner")}


def named(text, known):
    """The ids of `known` named in text, in order. TASK also takes a file suffix (`P1-38.md`) and trailing
    punctuation, so a match drops `.<part>` from its end until it is an id; ids like UX-02.0 keep their dot."""
    found = []
    for i in re.findall(TASK, text):
        i = i.rstrip(".,")
        while i not in known and "." in i:
            i = i.rsplit(".", 1)[0]
        if i in known:
            found.append(i)
    return found


def cut(text):
    text = " ".join(text.split())
    return text if len(text) <= CUT else text[:CUT - 1].rstrip() + "…"


def task_line(id, task, extra=""):
    state = "" if task.state == "todo" else f", {task.state}"
    return f"- {id} ({task.size}{state}) {cut(task.text)}{extra}"


def state_of(files):
    """What the overview and the dashboard show besides the task list, as {title: Markdown}."""
    all_tasks, state = tasks(files), sections(files.get("STATE.md", ""))
    done = {i for i, t in all_tasks.items() if t.state == "done"}
    mark = lambda m: m[0] + (" (done)" if m[0] in done else "")
    waiting, decide, answered, blocked = [], [], [], []
    for id, task in all_tasks.items():
        said = " ".join(task.owner.split())
        if task.state == "gate3":
            waiting.append(f"- {id} — {said}")  # what he must do; what was built is not his question
        elif task.state == "blocked":
            blocked.append(task_line(id, task, f" — {task.status} — {said}"))
    for item in owner(files).values():
        holds = f" (holds up {item.holds})" if item.holds else ""
        if item.answer:
            answered.append(f"- **{item.title}** → {item.answer}{holds}")
        else:
            line = f"- **{item.title}**{holds} — {' '.join(item.body.split())}"
            (decide if item.kind == "decide" else waiting).append(line)
    return {
        "Next": re.sub(r"\b[A-Z][A-Z0-9]*-\d+[a-z]?\b(?!\.md| \(done\))", mark, expand(state.get("Next", ""))),
        "Waiting on the owner": "\n".join(waiting), "Owner to decide": "\n".join(decide),
        "Answered": "\n".join(answered), "Blocked": "\n".join(blocked),
        "Now": state.get("Now", ""), "Good to know": state.get("Good to know", ""),
    }


def branch_marks():
    """{task id: [branches not merged into origin/main that change its file]}."""
    current = git("rev-parse", "--abbrev-ref", "HEAD", check=False).strip()
    refs = git("for-each-ref", "--no-merged", "origin/main", "--format=%(refname)", "refs/heads", "refs/remotes",
               check=False).split()
    marks = {}
    for ref in refs:
        name = re.sub(r"^refs/(heads|remotes/origin|remotes)/", "", ref)
        if name in ("main", "HEAD", current):
            continue
        for path in git("diff", "--name-only", f"origin/main...{ref}", "--", "records/tasks", check=False).split():
            branches = marks.setdefault(Path(path).stem, [])
            if name not in branches:
                branches.append(name)
    return marks


def overview(files):
    state, marks, groups = state_of(files), branch_marks(), {}
    for id, task in tasks(files).items():
        if task.state in ("todo", "doing"):
            on = f" — on {', '.join(marks[id])}" if id in marks else ""
            groups.setdefault(task.group, []).append(task_line(id, task, on))
    open_tasks = "\n\n".join(f"### {title}\n" + "\n".join(lines) for title, lines in groups.items())
    parts = [("Next", state["Next"]), ("Waiting for the owner", state["Waiting on the owner"]),
             ("To decide", state["Owner to decide"]), ("Answered, not built yet", state["Answered"]),
             ("Blocked", state["Blocked"]), ("Open tasks", open_tasks), ("Now", state["Now"]),
             ("Good to know", state["Good to know"])]
    return "\n\n".join(f"## {title}\n{text}" for title, text in parts if text)


def expand(text):
    """`FXL-01..05` written out, so each id in the range is named."""
    def ids(m):
        return ", ".join(f"{m[1]}-{n:0{len(m[2])}d}" for n in range(int(m[2]), int(m[3]) + 1))
    return re.sub(r"\b([A-Z][A-Z0-9]*)-(\d+)\.\.(\d+)", ids, text)


def show(files, id):
    all_tasks, idea = tasks(files), ideas(files).get(id)
    task = all_tasks.get(id)
    if task:
        if task.where in files:
            return files[task.where].strip()
        return (f"# {id}\n\nStatus: {task.status}\nSize: {task.size}\nGroup: {task.group}\nSpec: {task.spec}\n"
                f"In: {task.where}\n\n{task.text}")
    if not idea:
        return f"no record {id}"
    out = idea.text
    if idea.where == "IDEAS.md":
        out = (f"# {id} — {idea.title}\n\nStatus: {idea.status}\nPhase: {idea.phase}\nModule: {idea.module}\n\n"
               f"{idea.text}")
    stand = [f"- {i}: {all_tasks[i].status}" for i in dict.fromkeys(named(expand(idea.status + " " + idea.text), all_tasks))]
    return out + ("\n\nIts tasks:\n" + "\n".join(stand) if stand else "")


def decision_list(files, words):
    found = decisions(files)
    out = []
    for d in found:
        if all(w.lower() in f"{d.title}\n{d.text}".lower() for w in words):
            out.append(f"{d.date}  {d.title}")
            out += [f"  changed by {later.date}  {later.title}" for later in found
                    if f"{d.date} — {d.title}" in later.changes]
    return "\n".join(out)


def next_id(prefix):
    """The next number for prefix over the working tree, the history and every local and remote branch."""
    git("fetch", "-q", "origin", check=False)
    pattern = rf"^(\| |##?#? ){re.escape(prefix)}-[0-9]+"
    refs = git("for-each-ref", "--format=%(refname)", "refs/heads", "refs/remotes").split()
    paths = ["--", "BACKLOG.md", "IDEAS.md", "records"]
    found = ""
    for where in (["--untracked"], refs):  # the working tree, then all refs in one call
        if where:
            run = subprocess.run(["git", "grep", "-h", "-o", "-E", "-e", pattern, *where, *paths], cwd=ROOT,
                                 capture_output=True, text=True)
            if run.returncode > 1:  # 1 is no match
                raise subprocess.CalledProcessError(run.returncode, run.args, run.stdout, run.stderr)
            found += run.stdout
    numbers = [int(n) for n in re.findall(r"-(\d+)$", found, re.M)]
    return f"{prefix}-{max(numbers, default=0) + 1:02d}"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", nargs="?", choices=["show", "decisions", "new"])
    ap.add_argument("words", nargs="*")
    ap.add_argument("--ref")
    args = ap.parse_args()
    if args.command in ("show", "new") and len(args.words) != 1:
        ap.error(f"{args.command} takes one argument")
    if args.command == "new":
        print(next_id(args.words[0]))
    elif args.command == "show":
        print(show(read(args.ref), args.words[0]))
    elif args.command == "decisions":
        print(decision_list(read(args.ref), args.words))
    else:
        print(overview(read(args.ref)))


if __name__ == "__main__":
    main()
