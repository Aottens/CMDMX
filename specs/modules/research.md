# Module spec: research (RSC)

Owner: the spec step of `CLAUDE.md` (loop step 1), `docs/research/`, `scripts/check-tracking.py` (RSC-09).
Tests: `scripts/test_tracking.py`.
Status: asked for by the owner 2026-12-14 (IDEA-84: "beter goed gejat dan slecht bedacht"); the owner answered who
decides, the check and the comparison set the same day. The owner approves these criteria by merging their PR.

A spec written from our own head alone reinvents what other consoles solved years ago, or lands behind them. So a spec
session first judges whether it needs to look, and when it does, agents look before any criterion is written. Titan
stays the behavioural reference (`CLAUDE.md`); research widens the view, it does not replace that rule.

First example, by hand before these criteria: the Easy mode spec (IDEA-83, #526), `docs/research/easy-mode.md`.

## The judgement
- **RSC-01** Before it writes or extends criteria, the spec session decides whether field research is needed. It is
  needed when the spec gives the user new behaviour, or a new way of working, that other lighting products also have
  to solve. It is not needed for a defect fix, an internal or harness change, a change that only records what the
  owner already decided in detail, or a topic an existing research file already answers.

## The research
- **RSC-02** When research is needed, research subagents run in parallel, and their reports are in before the first
  criterion is written.
- **RSC-03** The fixed comparison set is Avolites Titan, grandMA3, ChamSys (MagicQ), ETC Eos, Obsidian Onyx, Lightkey
  and QLC+. A topic adds what else does it well (another product, a phone app, another field). A product of the set
  that does not have the feature is listed as not having it, not left out.
- **RSC-04** One spec costs at most three research subagents, on `model: sonnet`, in one round; the comparison set is
  split across them. More agents or a second round need the owner's yes.

## The findings
- **RSC-05** The findings are one file, `docs/research/<topic>.md`: for each product what it does, how it is built and
  used, what is good and what is bad about it, and links to the sources with the date read. What a source does not say,
  and what was not checked, is marked as such. A later spec on the same topic extends this file.
- **RSC-06** The spec links its research file and names, for each idea it borrows, the product it comes from.
- **RSC-07** Inspiration, not copying: behaviour and ideas may be borrowed; text, icons, graphics, code, sound, fixture
  data and other assets are not copied into the repo. Findings are written in our own words.

## The check
- **RSC-08** Every PR whose title starts with `specs:` has a `## Research` section in its description. It names the
  research file in backticks (`docs/research/<topic>.md`) or says `none needed: <why>`, with a reason. This holds for
  an idea intake too (`none needed: intake only, no criteria`).
- **RSC-09** With `PR_TITLE` starting with `specs:`, `scripts/check-tracking.py` fails when `PR_BODY` has no
  `## Research` section, or the section holds neither the path of an existing file under `docs/research/` nor
  `none needed:` followed by a reason.

## Proposed change to `CLAUDE.md`
Made by the build task (RSB-01) once this spec is approved. Loop step 1, *Spec first*, gets one sentence at its end:

> Before writing criteria, judge whether field research is needed (`specs/modules/research.md`); a `specs:` PR names
> its research file, or says why none was needed, under `## Research`.

## Not checked by CI
RSC-01..07 are rules for the spec session, with no test: the owner sees their result in the spec PR, in the
`## Research` section and the file it names.
