# IDEA-102 — A merge train: pull requests go in one by one, each tested on the newest main

Status: proposed to the owner 2026-12-27, after IDEA-101
Phase: harness, open
Module: ARV

**Owner's intent:** to find his work merged in the morning instead of merging it himself.

**Proposal:** on the owner's Mac mini: take the next pull request, bring in `main`, run every test, merge when green; on a conflict in code
let Claude solve it and send it through review and tests again; what does not work out stays behind and the rest goes on.
A red one waits for his answer on the card and his yes to what he is shown (CHO-09), and then goes in by itself.

**Why:** GitHub does not require a pull request to be tested on the newest `main`, so two that each pass can break something together.
GitHub's own merge queue is only for repositories of an organisation, and does not solve conflicts.

**Open questions:** may a red pull request go in after his answer without his merge (ARV-12)? The mini is not set up yet.
