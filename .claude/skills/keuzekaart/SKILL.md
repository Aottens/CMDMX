---
name: keuzekaart
description: Put the choices of a spec to the owner as a short Dutch card he can answer on his phone, instead of asking him to read or approve the spec. Use after writing or changing criteria an operator notices, when a review finding needs a criterion changed, and when the owner asks what waits for him ("wat ligt er voor mij", "wat moet ik kiezen", "keuzekaart"). Spec: specs/modules/choices.md (CHO-01..12).
---

# The keuzekaart (`specs/modules/choices.md`)

The owner answers choices; he does not approve specs. He knows shows, desks and volunteers; he does not know our ids, files or types. The card
asks him only what he alone can say.

## 1. Which level? (CHO-01)
| Level | When | What to do |
|---|---|---|
| none | an operator notices nothing | no card; `none needed: <why>` in the PR |
| card | an operator notices it | a card |
| card with a warning | light can go out, jump or stay on in a show; show files change; hard to undo | a card that opens with the risk |

In doubt, the higher one.

## 2. Let it be read first (CHO-03, CHO-04)
Start the `spec-reader` agent with the criterion ids and files, and nothing else. Mend what it finds. A hidden choice it
names goes on the card, or under *Zelf gekozen* when an operator would hardly care. A finding you do not follow is named
in the PR description with your reason, in the text above `## Choices`. One reader and one round per spec PR; ask the
owner before a second.

## 3. Write the card (CHO-05, CHO-06)
In Dutch, in chat:

```
**<Onderwerp in gewone woorden>**
Let op: <wat er tijdens een show mis kan gaan>          ← only with a warning

**1. <Situatie op het podium of achter de tafel, en de vraag.>**
A. <Wat je dan ziet> (advies: <waarom, in één zin>)
B. <Wat je dan ziet>

**Zelf gekozen** (zeg het als je het anders wilt)
- <gewone regel>
```

- At most three questions, two or three answers each, at most five lines under *Zelf gekozen*. More: split the spec.
- A situation has something happening in it: "je schuift aanbidding omhoog", not "bij activatie van een playback".
- An answer says what he sees or hears, not how it works.
- Say what the advised answer costs, when it costs something.
- Use a tool for tappable questions when the session has one; the situation stands in the question itself.
- Never: an id, a file, a type, an English term he does not use at the desk.

### Example (the change of FIX-176)
> **Looks die elkaar aflossen**
>
> **1. Welkom, aanbidding en preek zitten in één groep. Je schuift aanbidding omhoog. Wat doet welkom?**
> A. Rustig uitfaden in de fadetijd die je hebt ingesteld (advies: een harde knip valt op tijdens een dienst)
> B. Meteen uit
>
> **Zelf gekozen** (zeg het als je het anders wilt)
> - Staat de fader zo ingesteld dat hij zelf het licht regelt, dan gaat welkom meteen uit.
> - Welkom doet het pas weer als je zijn fader eerst helemaal omlaag haalt.

## 4. Wait, then write it down (CHO-07, CHO-08, CHO-10)
Stop until he answers. No answer is no choice: never take the advice for one. An answer that fits none of the options
goes into the spec as he meant it, and you read it back to him in one sentence. Then:
- the spec follows the answer; its status line says `choices by the owner <date>, text checked by the spec reader`;
- the PR gets

  ```
  ## Choices
  - <question> → <answer> (owner, <YYYY-MM-DD>)
  - settled: <what the session chose itself>
  ```

  or `none needed: <why>`. `check-tracking.py` fails on an open question (CHO-11).

## 5. Show the result (CHO-09)
When the build is done and before you ask him to merge, send each situation of the card as it now works: one to three
screenshots or a recording of at most a minute, with one line that repeats the question and his answer. When the light is
what changed, show CMDMXVIZ or the level over time. Use `--show-dir /tmp/…`, never his own shows, and never the Demo show
on the real rig. Say what only his lamps or his desk can prove, and which checklist holds it.

## What waits for him (CHO-12)
When he asks what is waiting: run `scripts/records.py --ref origin/main`, take from *To decide* the three that hold up a
release or a build most, look up in the spec and the code what each one means, and put them on a card as above. Write his
answer in the file (`Answer: … (owner, <date>)`, `records/owner/`) in the next PR, so nobody asks him again; the PR that acts
on it deletes the file (RCD-03).
