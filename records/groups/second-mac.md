# Operating from a second Mac (IDEA-77; spec P2-17)

The owner wants 0.13.0, the release after the service candidate 0.12.0, to let the app on a second Mac operate the
engine on the first, live both ways; the output stays on Mac 1 (owner, 2026-12-13). Spec `link.md` LNK-01..18,
approved by the owner 2026-12-13, every recommendation accepted.
Builds: LNK-01 + LNK-02 (the daemon: listener, login, limits and Bonjour, one behaviour; LNK-01 is the one M);
LNK-03 + LNK-04 + LNK-05 (the app: connecting and staying connected, Settings › Network and what waits for Mac 1, the
manual and the run; LNK-03 is the one M). The second build needs the first's wire.
