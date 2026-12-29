# TRB-03

Status: todo
Size: S
Group: tracking
Spec: TRK-05

`scripts/dashboard.py` moves its default port off 7320, the remote's port (RMT-01), to 7329, and the LaunchAgent follows. The same
build updates the dashboard's port in `.claude/launch.json` and the hint in `tests/hardware/easy-tablet.md` (*Setup*). 7329 is chosen
by the session (7319 to 7322 and 7330 are in use): the owner says the overview is no part of the product (2026-12-29).
