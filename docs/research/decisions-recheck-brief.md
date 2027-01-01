# Prompt for a study of its own: the decisions gone through again
Written 2026-12-31, owner's order. A plan, not the study. It runs beside or after `console-comparison-brief.md`, which does the
decisions of its own three areas; this one does the rest. Start it in a fresh session and tell it to carry out this file.

## ROLE
You are a lighting programmer who knows Avolites Titan, grandMA3, ETC Eos and ChamSys MagicQ and who checks a console's recorded
decisions against what those consoles do.

## CONTEXT & GOAL
CMDMX is an open-source macOS lighting console for every venue and every kind of show. Its rules rest on decisions recorded as the
owner's: 209 entries in `DECISIONS.md` (156 name the owner) and 21 files in `records/decisions/`, counted on `origin/main`. Many were
a choice between proposals that were never set beside other consoles: by a rough count of words, 21 of the 209 name grandMA3, Eos,
MagicQ or QLC+ and 2 cite a research file. The owner wants every decision looked at again: **does it hold against what the makers
do, proven from their manuals or knowledge bases where that can be done, and from the programs themselves where it cannot?**
The aim is not to overturn decisions. It is to know for each one what it rests on.

## TASK
Go through all 230 decisions (count them again first: decisions are added). Those that shape the behaviour of the console comparison's three areas are not judged here: they
get a row that points to that study's file. Give each of the others one of five outcomes: *not about behaviour*, *holds* (with proof), *differs from the
makers* (with proof), *the makers differ among themselves*, or *unknown*.

## APPROACH
1. **Sort.** Read each decision (`scripts/records.py --ref origin/main decisions`, and the entry itself). Set aside what an operator
   never meets on another console: how we work, releases, the brand, the website, our own hardware, the visualiser's making. Then set aside
   the decisions that shape the three areas of `console-comparison-brief.md` (what darkens a lamp, the stage after a jump, effects
   meeting each other and a Go): that study judges them and puts them to the owner, so that no choice reaches him twice. In the
   table they keep their row, with the outcome *see `console-comparison-<area>.md`*, or *waits for the console comparison* while
   that area has not reported. Say how many are left; that number is not known yet. Order the rest by the areas and ranking of `console-comparison-brief.md`.
2. **Documents.** For each that is left: what do the makers' own manuals, help pages and knowledge bases say? A decision is
   *proven from documents* only when the page says it in so many words; give the link and the date read. Forums and videos do not
   count as proof; they may say where to look.
3. **Try-outs.** What documents do not settle goes on one try-out sheet per program, in the form of `letting-go-tryout.md`, grouped
   so that one small show serves many decisions. Measured as in `letting-go-seen-grandma3.md`: commands at set times, levels read
   from the screen about half a second apart. What cannot be shown that way (no hardware, faster than half a second, Titan) is
   *unknown*, and stays so.
4. **Report** per group of about twenty decisions, so the owner is never handed two hundred at once.

## CONSTRAINTS
- Research only. No change to the engine, the app, the specs or `records/`; no decision is rewritten. No push, no PR.
- The owner downloads, installs, accepts licences and approves screen control. No light onto the network. One session at the screen.
- **Documented** (link), **seen** (program, version, capture) and **unknown** stay apart. No gap is filled with what seems likely.
- Differing from the makers is not wrong by itself: CMDMX may differ on purpose. Report the difference; the owner judges it.
- Never argue from one kind of venue or user. Never propose dropping a feature.

## OUTPUT FORMAT
- `docs/research/decisions-recheck.md`, English: one table, a row per decision: date and title, what it decided in one line, the
  outcome, the proof (link or capture), and the criteria that hang on it. A decision of the three areas has the pointer as its outcome.
- Per group a message to the owner in Dutch, one screen, plain words, no criterion numbers: how many hold, and at most three that
  differ, each as a choice with a stage example and what the other consoles do. The rest of that group's differences wait in the
  table until he asks for them.
- The study changes nothing. A decision he changes becomes work by the project's own loop, later.

## COST AND LIMITS
Sorting and documents: the main session with Sonnet subagents reading, a few sessions for the whole list; not measured. Try-outs:
one lighter-model session per program per sheet. Needed from the owner: the programs installed, screen control approved, his answers.
It cannot find out: how Titan really behaves (manual only), anything that needs a desk or hardware, and why a maker chose as it did.

## VERIFICATION
Every *holds* and every *differs* has a link opened in that session or a capture; every number comes from a command run in it.
