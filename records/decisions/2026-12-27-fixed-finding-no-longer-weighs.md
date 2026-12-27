# A finding that is fixed and recorded as done no longer weighs in the risk gate (FIX-212, ARV-06, owner)

**Decision:** a finding of a kept review that the PR has fixed, and has recorded after that review as a `FIX-nn` task that is `done`,
no longer counts for the lane. An open task keeps weighing, and an unrecorded finding stays `not recorded`. The limits were set by the
session, on the strict side: only findings in `.md` files, no blockers, nothing changed that a review should have read, and one record
per finding.
**Alternatives:** a new review after every fix, which starts a round for each record; letting a finding in code clear as well, where a
record and any other small change would take a real defect past the gate; leaving it amber, so that the owner merges by hand.
**Reasoning:** #640 and #646 stayed amber on a finding that was fixed, because a push of only `low` files keeps the old review.
**Reversal trigger:** a PR that merged by itself with a finding recorded as fixed that was not.
