#!/usr/bin/env python3
"""Tests for the tracking tools (specs/modules/tracking.md). Run: scripts/test_tracking.py"""
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load_dashboard():
    spec = importlib.util.spec_from_file_location("dashboard", ROOT / "scripts/dashboard.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def check_with(state_edit, backlog_edit=lambda b: b, env=None, runs=None, prepare=None):
    """Run check-tracking.py on a copy of the repo's tracking files with STATE.md edited and the run files of
    `runs` ({path under tests/: text}) added; `prepare(folder)` may do more to the copy. Return its output."""
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp / "scripts").mkdir()
        for name in ("check-tracking.py", "risk-gate.py"):
            shutil.copy(ROOT / "scripts" / name, tmp / "scripts")
        for name in ("BACKLOG.md", "IDEAS.md", "README.md"):
            shutil.copy(ROOT / name, tmp)
        shutil.copytree(ROOT / "tests/hardware", tmp / "tests/hardware", ignore=shutil.ignore_patterns("runs"))
        shutil.copytree(ROOT / "docs/research", tmp / "docs/research")
        (tmp / "BACKLOG.md").write_text(backlog_edit((ROOT / "BACKLOG.md").read_text()))
        (tmp / "STATE.md").write_text(state_edit((ROOT / "STATE.md").read_text()))
        for name, text in (runs or {}).items():
            (tmp / "tests" / name).parent.mkdir(parents=True, exist_ok=True)
            (tmp / "tests" / name).write_text(text)
        if prepare:
            prepare(tmp)
        # GITHUB_EVENT_NAME: these tests run in CI too, where the copy is no pull request of its own (CHO-11).
        env = {**os.environ, "PR_TITLE": "", "PR_BODY": "", "GITHUB_EVENT_NAME": "", **(env or {})}
        done = subprocess.run(
            [sys.executable, tmp / "scripts/check-tracking.py"], capture_output=True, text=True, env=env
        )
        return done.stdout


def trk_01_repo_state_passes():
    assert "tracking ok" in check_with(lambda s: s)


def trk_01_missing_section_fails():
    assert "sections" in check_with(lambda s: s.replace("## Good to know", "## Notes"))


def trk_01_too_many_lines_fail():
    assert "lines" in check_with(lambda s: s + "- filler\n" * 80)


def trk_01_long_line_fails():
    assert "characters" in check_with(lambda s: s + "x" * 121 + "\n")


def trk_01_version_number_fails():
    assert "version" in check_with(lambda s: s + "- out as v9.9.9\n")


def trk_02_done_task_fails():
    assert "VS8-09" in check_with(lambda s: s + "- VS8-09 is done\n")


def trk_02_done_task_in_path_fails():
    assert "VS8-09" in check_with(lambda s: s + "- see `tests/manual/runs/2026-11-16-VS8-09.md`\n")


def trk_02_next_without_open_task_fails():
    edit = lambda s: re.sub(r"## Next\n.*?(?=## Waiting)", "## Next\nNothing.\n\n", s, flags=re.S)
    assert "## Next names no open" in check_with(edit)


def trk_03_gate3_missing_from_waiting_fails():
    row = "| TST-98 | Run it | X | S | gate3: `tests/hardware/sleep.md` |\n"
    assert "TST-98" in check_with(lambda s: s, lambda b: b + row)


def trk_03_blocked_missing_fails():
    row = "| TST-99 | Waits | X | S | blocked: waits for someone |\n"
    assert "TST-99 is blocked in BACKLOG but not under ## Blocked" in check_with(lambda s: s, lambda b: b + row)


def trk_03_open_task_under_blocked_fails():
    assert "REC-10" in check_with(lambda s: s.replace("## Blocked\n", "## Blocked\n- REC-10 waits\n"))


def trk_09_duplicate_id_fails():
    row = "| REC-10 | Again | X | S | done |\n"
    assert "REC-10 is used by 2 rows" in check_with(lambda s: s, lambda b: b + row)


def trk_07_backlog_rows_carry_their_section():
    tasks = load_dashboard().parse_backlog(
        "## Phase\n### Batch\n| Id | Task | Spec | Size | Status |\n|---|---|---|---|---|\n"
        "| A-1 | Do it | X-1 | S | done (2026-11-05, #1) |\n| A-2 | Run it | X-2 | M | gate3: `t.md` |\n")
    assert [(t["id"], t["status"], t["section"]) for t in tasks] == [("A-1", "done", "Batch"), ("A-2", "gate3", "Batch")]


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
    return next(r[0] for r in re.findall(r"^\| ([A-Z][A-Z0-9]*-\d+) \|.*\| (todo)[^|]*\|$", (ROOT / "BACKLOG.md").read_text(), re.M))


def trk_10_todo_task_in_title_fails():
    task = a_todo_task()
    out = check_with(lambda s: s, env={"PR_TITLE": f"core: build it ({task})", "PR_BODY": "## Tracking"})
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
    tests = [(n, f) for n, f in list(globals().items()) if n.startswith(("trk_", "rsc_", "ldr_", "cho_"))]
    failed = 0
    for name, test in tests:
        try:
            test()
        except AssertionError as error:
            failed += 1
            print(f"FAILED {name} {error}")
    print(f"{len(tests) - failed}/{len(tests)} passed")
    sys.exit(1 if failed else 0)
