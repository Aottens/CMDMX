# Module spec: choices (CHO)

Owner: the spec step of `CLAUDE.md` (loop step 1), `.claude/skills/keuzekaart/`, `.claude/agents/spec-reader.md`,
`scripts/check-tracking.py` (CHO-10, CHO-11). Tests: `scripts/test_tracking.py`.
Status: asked for by the owner 2026-12-24 (IDEA-96). Choices by the
owner 2026-12-24: he answers choices instead of approving whole specs, a second Claude reads the text, and he judges the result
by what he sees. The text of these criteria has not been read by a spec reader yet (CHO-04): this build makes it.

Gate 1 asked the owner to approve whole specs: `specs/modules/` holds about 194 000 words and got some hundred spec
commits in two weeks. That is more than one person can check by reading, and it hides the few points where his word
counts. So the owner gets the choices only he can make, in plain words and on his phone; the text is checked by a reader
that did not write it; and what was built is shown, not described.

## Definitions
- **Choice:** a point where two sensible answers give an operator something else to see, hear or do.
- **Card:** the message that puts choices to the owner (CHO-05).
- **Spec reader:** the agent that reads a spec it did not write (CHO-03).

## When the owner gets a card
- **CHO-01** The spec session gives every added, removed or changed criterion a level, and the PR the highest of them:
  - *none*: an operator notices nothing. A defect fix that brings back what the criterion already meant, a
    clarification, a rule for tests, the harness or the code.
  - *card*: an operator notices it.
  - *card with a warning*: it can make light go out, jump or stay on during a show, it changes or rewrites show files,
    or it is hard to undo (a release, money, a licence, what may reach the network or the house).

  In doubt the higher level counts.
- **CHO-02** With level *none* no question goes to the owner. The session goes on after the spec reader, and the PR says
  why there was nothing to choose (CHO-10).

## The spec reader
- **CHO-03** Before a card goes out, and at every level, a fresh subagent `spec-reader` reads the changed criteria. It did
  not write them, gets no summary or defence from the writer, and changes nothing. It reports:
  - a contradiction with another criterion, in any module;
  - a difference from Titan that the spec does not name;
  - what can go wrong during a show;
  - a case that is missing: masters and blackout, release, undo, a second Mac, an older show file, a control surface;
  - a criterion no test can prove;
  - a choice the writer made for the owner without saying so.
- **CHO-04** The writer mends what the reader found. What needs a choice goes on the card. A finding the writer does not
  follow is named in the PR with the reason. One reader and one round per spec PR; more needs the owner's yes.

## The card
- **CHO-05** A card is Dutch, stands in chat and reads on a phone without opening a file. It has at most three questions.
  Each question gives a situation at the desk or on stage in one or two sentences, two or three answers that say what the
  operator then sees, and one answer marked as advice with its reason in one sentence. It names no criterion id, file,
  code word or test. A card with a warning says first, in one sentence, what can go wrong during a show.
- **CHO-06** Under *Zelf gekozen* the card lists, in at most five plain lines, what the session settled itself and an
  operator could notice, so the owner can object without reading the spec. More than three questions or five lines means
  that the spec is too large for one card and is split.
- **CHO-07** Only the owner's own answer in chat counts. No answer is no choice: the session does not take its own advice
  for one, and leaves that part unbuilt. An answer that fits none of the options is put in the spec as he meant it, and
  read back to him in one sentence.
- **CHO-08** The spec's status line then says `choices by the owner <date>, text checked by the spec reader`. A spec no
  longer says *approved by the owner* unless he said that he read it. Lines written before 2026-12-24 stay as they are.

## The result
- **CHO-09** The build that carries out a card shows the owner each situation of the card as it now works: one to three
  screenshots or a recording of at most a minute, from the app, from CMDMXVIZ, or as the output over time when the light
  is what changed. It goes to him in chat with the question it answers, before he is asked to merge. What only a lamp,
  a desk or the venue can show stays a line in `tests/hardware/` (gate 3), and the message says so.

## The check
- **CHO-10** A PR that adds, removes or changes a criterion line, and every PR whose title starts with `specs:`, has a
  `## Choices` section in its description. It holds either `none needed: <why>`, or one line per question:
  `- <question> → <answer> (owner, <YYYY-MM-DD>)`, at most three, and any number of lines `- settled: <what>` (CHO-06).
- **CHO-11** With `PR_TITLE` set, `scripts/check-tracking.py` fails when that section is missing, holds neither form,
  holds more than three questions, or holds a line that is neither answered nor `settled:`, however it is written; what
  follows a `---` line is a footer. A question still open so keeps the PR from merging. What counts as a criterion line, and as a change of one, is what the risk gate uses (ARV-05). In
  CI the PR is compared with the commit it merges into, elsewhere with the point where the branch left `origin/main`; in
  CI a comparison that cannot be made is an error, not a pass.

## What is already waiting
- **CHO-12** The files in `records/owner/` with `Kind: decide` reach the owner as cards too, at most three questions at a
  time, the ones that hold up a release or a build first, when he asks what waits for him. The answer goes in the file
  in the next PR (RCD-03), and a file with an answer is not asked again.

## Not checked by CI
CHO-01..09 and CHO-12 are rules for the session. The check sees that a line says *owner* with a date, not that he said
it; the owner sees the lines in the PR and can hold them against the chat. A spec reader can share a blind spot with the
writer, both being Claude. The hardware runs, the LD run (`ld-review.md`) and a rehearsal before a service stay.

## Owner question
1. **May a spec change of level *none* merge by itself?** Today a changed criterion is always red (ARV-05), so the owner
   still merges each one. Recommended: not yet; look again after twenty PRs with a `## Choices` section. Until he
   chooses, `autoreview.md` stays as it is.
