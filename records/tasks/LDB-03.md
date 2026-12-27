# LDB-03

Status: todo
Size: S
Group: ld-review
Spec: LDR-01, LDR-10

The LD runs as a fresh session started in the run folder, not as a subagent of the repo session, with a run-only `cmdmx-ld` MCP registration on the run's port: so the assistant is among its means (LDR-10) and no project instructions reach it (LDR-01); found in the trial run (`tests/manual/runs/2026-12-21-LD-0.13.0.md`).
