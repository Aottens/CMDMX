# Two tests before 0.15.0: random shows for colour and movement, and a run of hours (PRV-01, PRV-02, owner)

**Decision:** 0.15.0 waits for LGT-01 to LGT-03 and then for two tests: random shows for colour and movement as there are for intensity, and a busy show that runs for hours. New functions (SPG-01) come after them.
**Alternatives:** release after LGT-03 and test later; new functions first.
**Reasoning:** the owner wants robust software that is usable in a service, and doubted the engine after 29 December. The random shows for intensity found defects nobody had thought of, and a defect that slowed the engine only after minutes was in no short test.
**Reversal trigger:** the church needs a mend from 0.15.0 before the tests are done.

Changes: 2026-12-29 — New functions before small fixes; one fix block per release (ARV-14, owner)
