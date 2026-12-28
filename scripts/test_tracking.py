#!/usr/bin/env python3
"""Tests for the tracking tools (specs/modules/tracking.md, records.md). Run: scripts/test_tracking.py"""
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / f"scripts/{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(ROOT / "scripts"))  # the scripts import records.py from their own folder
    spec.loader.exec_module(module)
    return module


def load_dashboard():
    return load("dashboard")


def copy_repo(tmp):
    """A copy of the repo's tracking files and tools in tmp."""
    (tmp / "scripts").mkdir()
    for name in ("check-tracking.py", "risk-gate.py", "records.py"):
        shutil.copy(ROOT / "scripts" / name, tmp / "scripts")
    for name in ("BACKLOG.md", "DECISIONS.md", "IDEAS.md", "README.md", "STATE.md"):
        shutil.copy(ROOT / name, tmp)
    shutil.copytree(ROOT / "records", tmp / "records")
    shutil.copytree(ROOT / "tests/hardware", tmp / "tests/hardware", ignore=shutil.ignore_patterns("runs"))
    shutil.copytree(ROOT / "docs/research", tmp / "docs/research")


def check_in(folder, env=None):
    # GITHUB_EVENT_NAME: these tests run in CI too, where the copy is no pull request of its own (CHO-11).
    env = {**os.environ, "PR_TITLE": "", "PR_BODY": "", "GITHUB_EVENT_NAME": "", **(env or {})}
    done = subprocess.run([sys.executable, folder / "scripts/check-tracking.py"], capture_output=True, text=True, env=env)
    return done.stdout + done.stderr


def write(folder, files):
    """Write {path: text, or None to delete, or a function of the old text} under folder."""
    for name, text in files.items():
        path = folder / name
        if text is None:
            path.unlink()
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text(path.read_text()) if callable(text) else text)


def check_with(state_edit=lambda s: s, files=None, env=None, runs=None, prepare=None):
    """Run check-tracking.py on a copy of the repo's tracking files with STATE.md edited, `files` written (see
    write) and the run files of `runs` ({path under tests/: text}) added; `prepare(folder)` may do more to the
    copy. Return its output."""
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        write(tmp, {"STATE.md": state_edit, **(files or {}), **{f"tests/{k}": v for k, v in (runs or {}).items()}})
        if prepare:
            prepare(tmp)
        return check_in(tmp, env)


def task(id, status="todo", size="S", group="fixes", spec="RCD-01", text="Do it, and it is done.", rest=""):
    return f"# {id}\n\nStatus: {status}\nSize: {size}\nGroup: {group}\nSpec: {spec}\n\n{text}\n{rest}"


def field(name, value):
    """An edit for `write` that gives a record's field another value."""
    return lambda s: re.sub(rf"^{name}: .*$", lambda _: f"{name}: {value}", s, count=1, flags=re.M)


def open_tasks():
    return sorted(p.stem for p in (ROOT / "records/tasks").glob("*.md") if "\nStatus: todo\n" in p.read_text())


def rcd_09_repo_state_passes():
    assert "tracking ok" in check_with(lambda s: s)


def rcd_09_missing_section_fails():
    assert "sections" in check_with(lambda s: s.replace("## Good to know", "## Notes"))


def rcd_09_too_many_lines_fail():
    assert "lines" in check_with(lambda s: s + "- filler\n" * 80)


def rcd_09_long_line_fails():
    assert "characters" in check_with(lambda s: s + "x" * 121 + "\n")


def rcd_09_version_number_fails():
    assert "version" in check_with(lambda s: s + "- out as v9.9.9\n")


def rcd_09_old_section_fails():
    assert "sections" in check_with(lambda s: s + "\n## Owner to decide\n- x\n")


def rcd_09_a_finished_task_may_stand_in_state():
    out = check_with(lambda s: s.replace("## Next\n", "## Next\n- REC-10 is done\n").replace("## Now\n", "## Now\n- REC-10\n"))
    assert "tracking ok" in out, out


def next_of(text):
    return lambda s: re.sub(r"## Next\n.*?(?=## Good)", f"## Next\n{text}\n\n", s, flags=re.S)


def readme_status(text):
    return lambda s: re.sub(r"## Status\n.*?(?=^## )", f"## Status\n\n{text}\n\n", s, count=1, flags=re.S | re.M)


FINISHED = "done (2026-12-28, #1)"


def rcd_09_a_pr_that_finishes_a_task_leaves_something_next():
    finish = {f"records/tasks/{open_tasks()[0]}.md": field("Status", FINISHED)}
    for edit, said in (({"STATE.md": next_of("Nothing.")}, "STATE.md: ## Next names no open task"),
                       ({"STATE.md": next_of("- REC-10")}, "STATE.md: ## Next names no open task"),  # REC-10 is done
                       ({"README.md": readme_status("All done.")}, "README.md: ## Status links no group")):
        for merged, event in ((False, ""), (True, "pull_request")):
            env = {"GITHUB_EVENT_NAME": event}
            out = check_with(prepare=as_branch({**finish, **edit}, merged), env=env)
            assert said in out and "tracking ok" not in out, out
            out = check_with(prepare=as_branch(edit, merged), env=env)  # finishes nothing: only a warning
            assert said in out and "tracking ok" in out, out


def rcd_09_readme_links_only_groups_with_open_tasks():
    finish = {f"records/tasks/{open_tasks()[0]}.md": field("Status", FINISHED)}
    group = {"records/groups/old.md": "# Old\n\nBuilds: none.\n", "records/tasks/TST-1.md": task("TST-1", FINISHED, group="old")}
    out = check_with(prepare=as_branch({**finish, **group, "README.md": readme_status("Next: [old](records/groups/old.md).")}))
    assert "README.md" in out and "old" in out and "tracking ok" not in out, out
    out = check_with(prepare=as_branch({**finish, "README.md": readme_status("Next: [haze](records/groups/haze.md).")}))
    assert "tracking ok" in out, out


def rcd_09_readme_status_names_no_task():
    for id in ("REC-10", open_tasks()[0]):
        out = check_with(files={"README.md": readme_status(f"Next: [haze](records/groups/haze.md), {id}.")})
        assert "README.md: ## Status names" in out and id in out and "tracking ok" not in out, out


def rcd_02_a_good_task_passes():
    for status in ("todo", "doing", "done (2026-12-27, #645)", "done (2026-12-27, not a defect)"):
        out = check_with(files={"records/tasks/TST-1.md": task("TST-1", status, rest="\n## Built\nIt.\n")})
        assert "tracking ok" in out, out


def rcd_02_a_broken_task_fails():
    good = task("TST-1")
    for bad, said in (
        (good.replace("# TST-1", "# TST-2"), "heading"),
        (good.replace("Status: todo", "Status: review"), "status"),
        (good.replace("Status: todo\n", ""), "Status"),
        (good.replace("Size: S", "Size: XXL"), "Size"),
        (good.replace("Size: S\n", ""), "Size"),
        (good.replace("Group: fixes", "Group: not-there"), "Group"),
        (good.replace("Group: fixes\n", ""), "Group"),
        (good.replace("Spec: RCD-01\n", ""), "Spec"),
        (good.replace("Do it, and it is done.\n", ""), "sentence"),
    ):
        out = check_with(files={"records/tasks/TST-1.md": bad})
        assert "records/tasks/TST-1.md" in out and said in out, f"{said}: {out}"


def rcd_02_gate3_needs_an_existing_checklist():
    for status in ("gate3", "gate3: `tests/hardware/not-there.md`"):
        out = check_with(files={"records/tasks/TST-1.md": task("TST-1", status, rest="\n## Owner\nRun it.\n")})
        assert "records/tasks/TST-1.md" in out and "checklist" in out, out


def rcd_03_gate3_and_blocked_say_what_they_wait_for():
    for status in ("gate3: `tests/hardware/sleep.md`", "blocked: a node with RDM"):
        out = check_with(files={"records/tasks/TST-1.md": task("TST-1", status)})
        assert "records/tasks/TST-1.md" in out and "## Owner" in out, out
        out = check_with(files={"records/tasks/TST-1.md": task("TST-1", status, rest="\n## Owner\n" + "Line.\n" * 6)})
        assert "at most 5 lines" in out, out
        out = check_with(files={"records/tasks/TST-1.md": task("TST-1", status, rest="\n## Owner\nRun it.\n")})
        assert "tracking ok" in out, out


def rcd_03_owner_files_have_a_kind():
    assert "tracking ok" in check_with(files={"records/owner/x.md": "# Choose\n\nKind: decide\n\nA or B?\n"})
    answered = "# Choose\n\nKind: decide\nHolds up: 1.0\nAnswer: A (owner, 2026-12-28)\n\nA or B?\n"
    assert "tracking ok" in check_with(files={"records/owner/x.md": answered})
    assert "records/owner/x.md" in check_with(files={"records/owner/x.md": answered.replace(" (owner, 2026-12-28)", "")})
    for bad in ("# Choose\n\nA or B?\n", "# Choose\n\nKind: later\n\nA or B?\n", "Kind: decide\n\nA or B?\n", "# Choose\n\nKind: decide\n"):
        out = check_with(files={"records/owner/x.md": bad})
        assert "records/owner/x.md" in out, f"{bad!r}: {out}"


def rcd_05_a_good_idea_passes_and_a_broken_one_fails():
    good = "# IDEA-900 — A thing\n\nStatus: triaged\nPhase: 2\nModule: UI\n\n**Owner's intent:** it.\n"
    assert "tracking ok" in check_with(files={"records/ideas/IDEA-900.md": good})
    for bad in (good.replace("IDEA-900", "IDEA-901"), good.replace("Status: triaged\n", ""), good.replace("Phase: 2\n", ""),
                good.replace("Module: UI\n", "")):
        out = check_with(files={"records/ideas/IDEA-900.md": bad})
        assert "records/ideas/IDEA-900.md" in out, f"{bad!r}: {out}"


def rcd_05_an_idea_does_not_say_that_a_task_is_open():
    for said in ("FXL-04 todo", "FXL-01..05, FXL-04 doing", "FXL-04 gate3", "FXL-04 at gate 3", "FXL-04 is blocked",
                 "FXL-01..04 todo", "FXL-01..03 done, FXL-04, 05 todo", "FXL-03 and FXL-04 todo"):
        idea = f"# IDEA-900 — A thing\n\nStatus: specified; {said}\nPhase: 2\nModule: UI\n\nIt.\n"
        out = check_with(files={"records/ideas/IDEA-900.md": idea})
        assert "records/ideas/IDEA-900.md" in out and "FXL-04" in out, f"{said}: {out}"
        out = check_with(files={"IDEAS.md": lambda s: s.replace("| triaged |", f"| {said} |", 1)})
        assert "IDEAS.md" in out and "FXL-04" in out, f"{said}: {out}"


def rcd_06_a_decision_needs_a_date_and_a_title():
    good = "# A thing (owner)\n\n**Decision:** it.\n"
    assert "tracking ok" in check_with(files={"records/decisions/2026-12-28-a-thing.md": good})
    old = "2026-12-24 — The owner answers choices instead of approving specs (CHO-01..12, IDEA-96)"
    assert "tracking ok" in check_with(files={"records/decisions/2026-12-28-a-thing.md": good + f"\nChanges: {old}\n"})
    for name, text in (("a-thing.md", good), ("2026-12-28-a-thing.md", "**Decision:** it.\n"),
                       ("2026-12-28-a-thing.md", good + "\nChanges: 2026-12-24 — No such thing\n")):
        out = check_with(files={f"records/decisions/{name}": text})
        assert f"records/decisions/{name}" in out, out


def as_branch(files, merged=False):
    """A `prepare` for check_with: origin/main holds the copy, the branch `files` on top; `merged` as in spec_change."""
    def prepare(folder):
        git_in(folder, "init", "-q", "-b", "main")
        git_in(folder, "add", ".")
        git_in(folder, "commit", "-qm", "base")
        git_in(folder, "update-ref", "refs/remotes/origin/main", "HEAD")
        git_in(folder, "checkout", "-qb", "work")
        write(folder, files)
        git_in(folder, "add", "-A")
        git_in(folder, "commit", "-qm", "work", "--allow-empty")
        if merged:
            git_in(folder, "checkout", "-q", "main")
            git_in(folder, "merge", "-q", "--no-ff", "-m", "merge", "work")
    return prepare


def rcd_07_history_is_closed():
    for merged, event in ((False, ""), (True, "pull_request")):
        for name in ("BACKLOG.md", "DECISIONS.md"):
            out = check_with(prepare=as_branch({name: lambda s: s + "\nOne more.\n"}, merged), env={"GITHUB_EVENT_NAME": event})
            assert f"{name} is history" in out, out
        out = check_with(prepare=as_branch({"records/tasks/TST-1.md": task("TST-1")}, merged), env={"GITHUB_EVENT_NAME": event})
        assert "tracking ok" in out, out


def rcd_07_the_pr_that_brings_records_in_may_close_the_history():
    def prepare(folder):
        shutil.move(folder / "records", folder / "later")
        as_branch({})(folder)
        shutil.move(folder / "later", folder / "records")
        write(folder, {"BACKLOG.md": lambda s: s + "\nClosed.\n"})
        git_in(folder, "add", "-A")
        git_in(folder, "commit", "-qm", "records")
    out = check_with(prepare=prepare)
    assert "tracking ok" in out, out


def rcd_07_an_open_task_or_a_new_idea_does_not_go_in_history():
    out = check_with(files={"BACKLOG.md": lambda s: s + "| TST-1 | Do it | X | S | todo |\n"})
    assert "BACKLOG.md" in out and "TST-1" in out, out
    out = check_with(files={"IDEAS.md": lambda s: s.replace("| IDEA-100 |", "| IDEA-900 | A thing | new | 2 | UI |\n| IDEA-100 |")
                            + "\n### IDEA-900 — A thing\nIt.\n"})
    assert "IDEA-900" in out and "records/ideas/" in out, out


def rcd_08_trk_09_an_id_is_used_once():
    out = check_with(files={"records/tasks/REC-10.md": task("REC-10")})  # REC-10 is in the history
    assert "REC-10 is used" in out, out
    idea = "# IDEA-05 — Again\n\nStatus: new\nPhase: 2\nModule: UI\n\nIt.\n"
    out = check_with(files={"records/ideas/IDEA-05.md": idea})
    assert "IDEA-05 is used" in out, out


def rcd_01_two_builds_merge_without_a_conflict():
    first, second = open_tasks()[:2]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        as_branch({})(tmp)
        for n, done in ((1, first), (2, second)):
            git_in(tmp, "checkout", "-q", "-B", f"build-{n}", "origin/main")
            write(tmp, {
                f"records/tasks/{done}.md": lambda s: field("Status", f"done (2026-12-28, #{n})")(s) + "\n## Built\nIt.\n",
                f"records/tasks/FIX-90{n}.md": task(f"FIX-90{n}"),
                f"records/ideas/IDEA-90{n}.md": f"# IDEA-90{n} — A thing\n\nStatus: new\nPhase: 2\nModule: UI\n\nIt.\n",
                f"records/decisions/2026-12-28-thing-{n}.md": f"# Thing {n}\n\n**Decision:** it.\n",
                f"records/owner/thing-{n}.md": "# Choose\n\nKind: decide\n\nA or B?\n",
            })
            git_in(tmp, "add", "-A")
            git_in(tmp, "commit", "-qm", f"build {n}")
        git_in(tmp, "checkout", "-q", "main")
        for n in (1, 2):
            git_in(tmp, "merge", "-q", "--no-ff", "-m", f"merge {n}", f"build-{n}")  # raises on a conflict
        git_in(tmp, "update-ref", "refs/remotes/origin/main", "HEAD")
        out = check_in(tmp)
        assert "tracking ok" in out, out


def records(folder, *args):
    done = subprocess.run([sys.executable, folder / "scripts/records.py", *args], capture_output=True, text=True, cwd=folder)
    return done.stdout + done.stderr


def rcd_10_the_overview_shows_what_is_open():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        write(tmp, {
            "STATE.md": lambda s: s.replace("## Next\n", "## Next\n- REC-10, then TST-1\n"),
            "records/tasks/TST-1.md": task("TST-1", text="Make the thing."),
            "records/tasks/TST-2.md": task("TST-2", "gate3: `tests/hardware/sleep.md`", rest="\n## Owner\nPull the plug.\n"),
            "records/tasks/TST-3.md": task("TST-3", "blocked: a node", rest="\n## Owner\nBuy a node.\n"),
            "records/tasks/TST-4.md": task("TST-4", "done (2026-12-28, #1)", text="Old news."),
            "records/owner/x.md": "# Red or blue\n\nKind: decide\n\nWhich one?\n",
            "records/owner/z.md": "# Loud or soft\n\nKind: decide\nAnswer: soft (owner, 2026-12-28)\n\nHow loud?\n",
        })
        out = records(tmp)
        assert out.index("Loud or soft") > out.index("Answered") and "soft (owner" in out and "How loud?" not in out, out
        assert "REC-10 (done), then TST-1\n" in out, out
        for said in ("Make the thing.", "Pull the plug.", "Buy a node.", "Red or blue", "Which one?"):
            assert said in out, f"{said}: {out}"
        assert "Old news." not in out, out
        assert len(out.splitlines()) < 260, len(out.splitlines())


def rcd_10_finished_tasks_in_a_range_are_marked():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        write(tmp, {"STATE.md": next_of("- TST-01..03, see `tests/manual/runs/2026-12-28-TST-02.md`"), "records/tasks/TST-01.md": task("TST-01"),
                    "records/tasks/TST-02.md": task("TST-02", FINISHED), "records/tasks/TST-03.md": task("TST-03")})
        assert "TST-01, TST-02 (done), TST-03, see `tests/manual/runs/2026-12-28-TST-02.md`" in records(tmp), records(tmp)[:300]


def rcd_09_next_with_an_open_task_inside_a_range_passes():
    # Not TST-01: that one is in the history.
    tst = {f"records/tasks/TST-{n}.md": task(f"TST-{n}", s) for n, s in ((91, FINISHED), (92, "todo"))}
    finish = {f"records/tasks/{open_tasks()[0]}.md": field("Status", FINISHED)}
    out = check_with(prepare=as_branch({**finish, **tst, "STATE.md": next_of("- TST-91..92")}))
    assert "tracking ok" in out and "names no open task" not in out, out


def rcd_10_the_overview_of_a_commit():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        as_branch({"records/tasks/TST-1.md": task("TST-1", text="Only on the branch.")})(tmp)
        assert "Only on the branch." in records(tmp)
        assert "Only on the branch." not in records(tmp, "--ref", "origin/main")


def rcd_10_the_overview_names_the_branch_that_has_a_task():
    first, second = open_tasks()[:2]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        as_branch({f"records/tasks/{first}.md": field("Status", "doing")})(tmp)
        git_in(tmp, "update-ref", "refs/remotes/origin/claude/busy", "work")
        git_in(tmp, "checkout", "-q", "main")
        git_in(tmp, "branch", "-qD", "work")
        lines = records(tmp, "--ref", "origin/main").splitlines()
        line = lambda id: next(l for l in lines if re.match(rf"- {id}\b", l))
        assert "claude/busy" in line(first) and "claude/busy" not in line(second), line(first)


def rcd_10_show_finds_files_and_history():
    assert "Reduce motion" in records(ROOT, "show", "FXL-04")
    assert "done (2026-12-26, #644)" in records(ROOT, "show", "FXL-03")  # history
    out = records(ROOT, "show", "IDEA-99")  # IDEAS.md, with how its tasks stand
    assert "FXL-03: done (" in out and "Owner's" in out, out
    assert "no record" in records(ROOT, "show", "NOPE-1")


def rcd_10_decisions_are_listed_newest_first():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        write(tmp, {"records/decisions/2099-01-01-zebra.md": "# A zebra on stage\n\n**Decision:** zebrastripes.\n"})
        lines = records(tmp, "decisions").splitlines()
        assert lines[0].startswith("2099-01-01") and "A zebra on stage" in lines[0], lines[0]
        lines = [line for line in lines if not line.startswith("  changed by ")]
        assert len(lines) > 200 and lines[1:] == sorted(lines[1:], key=lambda l: l[:10], reverse=True), len(lines)
        assert records(tmp, "decisions", "zebrastripes", "ZEBRA").splitlines() == lines[:1]
        assert "GPL-3.0" in records(tmp, "decisions", "licence", "NDI")
        write(tmp, {"records/decisions/2099-01-02-horse.md": "# A horse after all\n\n**Decision:** no.\n\nChanges: 2099-01-01 — A zebra on stage\n"})
        out = records(tmp, "decisions", "zebrastripes").splitlines()
        assert len(out) == 2 and "A zebra on stage" in out[0] and "A horse after all" in out[1], out


def rcd_10_new_gives_a_number_no_branch_uses():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copy_repo(tmp)
        as_branch({"records/tasks/FIX-950.md": task("FIX-950")})(tmp)
        git_in(tmp, "checkout", "-q", "-b", "other", "origin/main")
        assert records(tmp, "new", "FIX").strip() == "FIX-951"
        git_in(tmp, "update-ref", "refs/remotes/origin/elsewhere", "work")
        git_in(tmp, "branch", "-qD", "work")
        assert records(tmp, "new", "FIX").strip() == "FIX-951"
        assert records(tmp, "new", "ZZZ").strip() == "ZZZ-01"
        assert records(tmp, "new", "RCB").strip() != "RCB-01"
        write(tmp, {"records/tasks/FIX-960.md": task("FIX-960")})  # not committed yet
        assert records(tmp, "new", "FIX").strip() == "FIX-961"


def rcd_14_the_workflow_writes_one_issue_and_nothing_else():
    text = (ROOT / ".github/workflows/overview.yml").read_text()
    assert re.search(r"^permissions:\n  contents: read\n  issues: write\n(?! )", text, re.M), text
    assert "branches: [main]" in text and "pull_request" not in text
    # A closed one is found and opened again, not made twice.
    assert "--state all" in text and "gh issue reopen" in text
    assert "scripts/records.py" in text and "gh issue edit" in text and "gh issue create" in text and "--label overview" in text


def rcd_11_the_dashboard_counts_files_and_history_together():
    dashboard = load_dashboard()
    tasks = dashboard.tasks_of({
        "BACKLOG.md": "## Phase\n### Batch (IDEA-1)\n| Id | Task | Spec | Size | Status |\n|---|---|---|---|---|\n"
                      "| A-1 | Do it | X-1 | S | done (2026-11-05, #1) |\n",
        "records/groups/batch.md": "# Batch (IDEA-1)\n\nBuilds: A-2 alone.\n",
        "records/tasks/A-2.md": task("A-2", "gate3: `t.md`", "M", "batch", "X-2", "Run it."),
    })
    assert [(t["id"], t["status"], t["size"], t["spec"], t["section"]) for t in tasks] == [
        ("A-1", "done", "S", "X-1", "Batch"), ("A-2", "gate3", "M", "X-2", "Batch")], tasks


def rcd_11_the_dashboard_shows_what_waits_for_the_owner():
    state = load_dashboard().state_of({
        "STATE.md": "# S\n## Now\n- a\n## Next\n1. b\n## Good to know\n- c\n", "BACKLOG.md": "",
        "records/groups/fixes.md": "# Fixes\n",
        "records/tasks/A-1.md": task("A-1", "gate3: `t.md`", rest="\n## Owner\nPull the plug.\n"),
        "records/tasks/A-2.md": task("A-2", "blocked: a node", rest="\n## Owner\nBuy a node.\n"),
        "records/owner/x.md": "# Red or blue\n\nKind: decide\n\nWhich one?\n",
        "records/owner/y.md": "# Icons\n\nKind: do\n\nTick them.\n",
    })
    assert state["Now"] == "- a" and state["Next"] == "1. b" and state["Good to know"] == "- c", state
    assert "A-1" in state["Waiting on the owner"] and "Pull the plug." in state["Waiting on the owner"], state
    assert "Tick them." in state["Waiting on the owner"] and "A-2" not in state["Waiting on the owner"], state
    assert "A-2" in state["Blocked"] and "Buy a node." in state["Blocked"], state
    assert "Which one?" in state["Owner to decide"] and "Tick them." not in state["Owner to decide"], state
    json.dumps(state)  # the page reads it as JSON


def trk_07_state_splits_into_sections():
    assert load_dashboard().parse_sections("# T\nintro\n## Now\n- a\n## Next\n1. b\n") == {"Now": "- a", "Next": "1. b"}


def trk_08_failing_source_keeps_last_good_data():
    dashboard = load_dashboard()
    snapshot = {"sources": {}}
    dashboard.update(snapshot, "prs", lambda: ["good"], now=100)

    def fails():
        raise OSError("offline")

    dashboard.update(snapshot, "prs", fails, now=200)
    assert snapshot["prs"] == ["good"]
    assert snapshot["sources"]["prs"] == {"at": 100, "error": "offline"}


NO_RESEARCH = "## Research\nnone needed: intake only, no criteria\n\n"
NO_CHOICES = "## Choices\nnone needed: nothing an operator notices\n\n"


def a_todo_task():
    return open_tasks()[0]


def trk_10_todo_task_in_title_fails():
    task = a_todo_task()
    out = check_with(lambda s: s, env={"PR_TITLE": f"core: build it ({task})", "PR_BODY": "## Tracking"})
    assert f"{task} is in the PR title" in out, out


def trk_10_rcd_15_a_task_left_at_doing_in_the_title_fails():
    task = a_todo_task()
    out = check_with(files={f"records/tasks/{task}.md": field("Status", "doing")},
                     env={"PR_TITLE": f"core: build it ({task})", "PR_BODY": "## Tracking"})
    assert f"{task} is in the PR title" in out, out


def trk_10_specs_title_skips_task_ids():
    task = a_todo_task()
    out = check_with(lambda s: s, env={"PR_TITLE": f"specs: amend {task}", "PR_BODY": NO_RESEARCH + NO_CHOICES + "## Tracking"})
    assert "tracking ok" in out, out


def trk_10_specs_title_still_needs_tracking_section():
    out = check_with(lambda s: s, env={"PR_TITLE": "specs: amend", "PR_BODY": NO_RESEARCH + NO_CHOICES})
    assert "## Tracking" in out, out


def specs_pr(body, title="specs: a new thing"):
    """The check's output for a PR with this title whose description is body and then ## Tracking."""
    return check_with(lambda s: s, env={"PR_TITLE": title, "PR_BODY": body + "\n" + NO_CHOICES + "## Tracking\n- none\n"})


def rsc_09_specs_pr_without_research_section_fails():
    for body in ("Text.\n", "### Research\n`docs/research/easy-mode.md`\n", "see `docs/research/easy-mode.md`, none needed: x\n"):
        out = specs_pr(body)
        # The message says what to add.
        assert "## Research" in out and "docs/research/" in out and "none needed: <why>" in out, out


def rsc_09_existing_research_file_passes():
    for body in (
        "## Research\n`docs/research/easy-mode.md`: Titan and Onyx, read 2026-12-14.\n",
        "## Research\r\n\r\n`docs/research/easy-mode.md`\r\n",  # edited on github.com
        "## Research\nNew: `docs/research/not-there.md`, next to `docs/research/easy-mode.md`.\n",
    ):
        out = specs_pr(body)
        assert "tracking ok" in out, out


def rsc_09_missing_research_file_fails():
    for path in ("docs/research/not-there.md", "docs/research/", "docs/research/../../README.md", "specs/modules/research.md"):
        out = specs_pr(f"## Research\n`{path}`\n")
        assert "## Research" in out, f"{path}: {out}"


def rsc_09_none_needed_with_a_reason_passes():
    out = specs_pr("## Research\nnone needed: a defect fix\n")
    assert "tracking ok" in out, out


def rsc_09_none_needed_without_a_reason_fails():
    # The footer below an empty reason is not a reason, nor is the placeholder copied from the message.
    for said in ("none needed", "none needed:", "none needed: \r\n\r\nGenerated with Claude", "`none needed:`", "none needed: <why>"):
        out = specs_pr(f"## Research\n{said}\n")
        assert "## Research" in out, f"{said!r}: {out}"


def rsc_09_only_the_research_section_counts():
    out = specs_pr("## Research\nLater.\n\n## Summary\n`docs/research/easy-mode.md`, none needed: x\n")
    assert "## Research" in out, out


def rsc_09_other_titles_need_no_research_section():
    out = specs_pr("Text.\n", title="core: build it")
    assert "tracking ok" in out, out


SPEC = "# Spec\n\n- **TST-01** The light fades\n  in 2 s.\n- **TST-02** Go starts it.\n"
ANSWERED = "- What does the old look do? → it fades out (owner, 2026-12-24)\n"


def git_in(folder, *args):
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args], cwd=folder,
                   check=True, capture_output=True)


def spec_change(new, merged=False):
    """A `prepare` for check_with: origin/main holds SPEC and the branch `new`. With `merged`, HEAD is the merge
    commit that GitHub checks out for a pull request."""
    def prepare(folder):
        spec = folder / "specs/modules/test.md"
        spec.parent.mkdir(parents=True)
        spec.write_text(SPEC)
        git_in(folder, "init", "-q", "-b", "main")
        git_in(folder, "add", ".")
        git_in(folder, "commit", "-qm", "base")
        git_in(folder, "update-ref", "refs/remotes/origin/main", "HEAD")
        git_in(folder, "checkout", "-qb", "work")
        if new is None:
            spec.unlink()
        else:
            spec.write_text(new)
        git_in(folder, "add", ".")
        git_in(folder, "commit", "-qm", "work", "--allow-empty")
        if merged:
            git_in(folder, "checkout", "-q", "main")
            git_in(folder, "merge", "-q", "--no-ff", "-m", "merge", "work")
    return prepare


def choices_pr(choices, title="specs: a new thing", prepare=None, event=""):
    body = f"{NO_RESEARCH}{choices}\n## Tracking\n- none\n"
    return check_with(lambda s: s, env={"PR_TITLE": title, "PR_BODY": body, "GITHUB_EVENT_NAME": event}, prepare=prepare)


def cho_11_specs_pr_without_choices_section_fails():
    for choices in ("", "### Choices\nnone needed: x\n", "none needed: x\n"):
        out = choices_pr(choices)
        # The message says what to add.
        assert "## Choices" in out and "none needed: <why>" in out and "(owner, <YYYY-MM-DD>)" in out, out


def cho_11_answered_questions_and_settled_lines_pass():
    for choices in (ANSWERED, ANSWERED * 3, ANSWERED + "- settled: the button stays grey\n" * 5,
                    ANSWERED + "- settled: `Go` stays grey\n- settled: **Go** stays\n",
                    ANSWERED.replace("\n", "\r\n"),  # edited on github.com
                    ANSWERED + "\n---\nGenerated with Claude\n", ANSWERED + "\n🤖 Generated with Claude\n"):
        out = choices_pr("## Choices\n" + choices)
        assert "tracking ok" in out, out


def cho_11_none_needed_wants_a_reason():
    assert "tracking ok" in choices_pr("## Choices\nnone needed: a defect fix\n")
    for said in ("none needed", "none needed:", "none needed: <why>"):
        out = choices_pr(f"## Choices\n{said}\n")
        assert "## Choices" in out, f"{said!r}: {out}"


def cho_11_open_question_fails():
    for line in ("- What does the old look do? → open", "- What does the old look do?", "- It fades → yes (Claude, 2026-12-24)",
                 "- It fades → yes (owner)", "- settled:", "- settled: <what>", "* Open one?", "  - Open one?", "2. Open one?", "Open one?",
                 "* It fades → yes (owner, 2026-12-24)"):
        for before in (ANSWERED, "none needed: x\n"):
            out = choices_pr(f"## Choices\n{before}{line}\n")
            assert "not answered by the owner" in out, f"{line!r}: {out}"


def cho_11_only_settled_lines_is_no_answer():
    out = choices_pr("## Choices\n- settled: the button stays grey\n")
    assert "## Choices" in out, out


def cho_11_more_than_three_questions_fail():
    out = choices_pr("## Choices\n" + ANSWERED * 4)
    assert "at most 3" in out, out


def cho_11_a_changed_criterion_needs_choices_whatever_the_title():
    for new in (SPEC.replace("2 s", "3 s"), SPEC + "- **TST-03** New.\n", SPEC.replace("- **TST-02** Go starts it.\n", ""), None):
        for merged, event in ((False, ""), (True, "pull_request")):
            out = choices_pr("", title="core: build it", prepare=spec_change(new, merged), event=event)
            assert "specs/modules/test.md" in out and "## Choices" in out, out
            out = choices_pr("## Choices\n" + ANSWERED, title="core: build it", prepare=spec_change(new, merged), event=event)
            assert "tracking ok" in out, out


def cho_11_other_prs_need_no_choices():
    for new in (SPEC, SPEC.replace("# Spec", "# Spec\nStatus: built.")):
        for merged, event in ((False, ""), (True, "pull_request")):
            out = choices_pr("", title="core: build it", prepare=spec_change(new, merged), event=event)
            assert "tracking ok" in out, out


def cho_11_work_on_main_is_not_this_branch():
    def prepare(folder):
        spec_change(SPEC)(folder)
        git_in(folder, "checkout", "-q", "main")
        (folder / "specs/modules/test.md").write_text(SPEC.replace("2 s", "9 s"))
        git_in(folder, "commit", "-qam", "someone else")
        git_in(folder, "update-ref", "refs/remotes/origin/main", "HEAD")
        git_in(folder, "checkout", "-q", "work")
    out = choices_pr("", title="core: build it", prepare=prepare)
    assert "tracking ok" in out, out


def cho_11_ci_without_a_base_fails():
    out = choices_pr("", title="core: build it", event="pull_request")
    assert "cannot compare" in out, out


LD_SECTIONS = ["Build", "Scenarios", "What the LD tried", "Where it got stuck", "What it could not find",
               "Manual and app disagree", "Safety", "Open points"]


def ld_run(sections=LD_SECTIONS, name="manual/runs/2026-12-21-LD-0.13.0.md"):
    return {name: "# LD run\n\n" + "".join(f"## {s}\n- none\n\n" for s in sections)}


def ldr_18_ld_run_with_all_sections_passes():
    assert "tracking ok" in check_with(lambda s: s, runs=ld_run())


def ldr_18_ld_run_without_a_section_fails():
    out = check_with(lambda s: s, runs=ld_run([s for s in LD_SECTIONS if s != "Safety"]))
    assert "2026-12-21-LD-0.13.0.md" in out and "## Safety" in out, out


def ldr_18_every_missing_section_is_named():
    out = check_with(lambda s: s, runs=ld_run(["Build", "Open points"]))
    for section in LD_SECTIONS[1:-1]:
        assert f"## {section}" in out, (section, out)


def ldr_18_other_run_files_need_no_ld_sections():
    assert "tracking ok" in check_with(lambda s: s, runs=ld_run(["Open points"], "manual/runs/2026-12-21-FIX-99.md"))


def trk_ui_70_app_cpu_daemon_sends_no_dmx():
    # UI-70 (#422 review): the measuring daemon may run beside a live app, so it sends nothing to any lamp.
    lines = [l for l in (ROOT / "scripts/app-cpu.sh").read_text().splitlines() if "cmdmx-daemon\"" in l]
    assert lines, "no daemon line in app-cpu.sh"
    for flag in ("--no-artnet", "--no-sacn", "--no-serial"):
        assert all(flag in l for l in lines), f"daemon line lacks {flag}"


if __name__ == "__main__":
    tests = [(n, f) for n, f in list(globals().items()) if n.startswith(("trk_", "rsc_", "ldr_", "cho_", "rcd_"))]
    failed = 0
    for name, test in tests:
        try:
            test()
        except AssertionError as error:
            failed += 1
            print(f"FAILED {name} {error}")
    print(f"{len(tests) - failed}/{len(tests)} passed")
    sys.exit(1 if failed else 0)
