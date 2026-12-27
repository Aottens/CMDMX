---
name: ld
description: Run an independent lighting designer (LD) on a CMDMX release candidate just before its tag, or on the installed release. A fresh agent with only a user's view (the manual, the app, Art-Net) gets a venue, a rig and a goal; where it gets stuck becomes a FIX row. Use when the owner says a release is about to be tagged, or asks for an "LD run", "LD-test", "onafhankelijke test" or "test als lichtontwerper". Spec: specs/modules/ld-review.md (LDR-01..21).
---

# The LD run (`specs/modules/ld-review.md`)

You are the **orchestrator**. You prepare a safe engine and app, hand a fresh LD agent a brief with nothing from the
repo, judge its goal afterwards, clean up, and turn what it reports into a run file and FIX rows. You never fix what it
finds (LDR-16), and the run never blocks a tag by itself (LDR-20).

Files beside this one: `persona.md` (the LD, fixed, LDR-03), `brief.md` (the brief's frame, LDR-01) and
`scenarios/*.md` (LDR-06). In a scenario file,
everything above the `---` line goes to the LD; `## Orchestrator only` below it never does.

## 1. Pick the build and the scenarios
- **Release run** (LDR-09): the candidate is the commit on `main` about to be tagged, CI green.
  `gh workflow run release.yml --ref main`, wait for the run, `gh run download <id>` into `$R/dmg/`, `hdiutil attach`
  it and use its `CMDMX.app` as `$C`. It reads version `0.0.0` and the run number; name the commit in the run file.
- **Check of what is installed** (a trial, a patch): `C=/Applications/CMDMX.app`; its tag is `v<CFBundleShortVersionString>`.
- Scenarios (LDR-07): at least two for a release run, the owner's choice or yours, at least one not in the previous
  `tests/manual/runs/*-LD-*.md`. One scenario at a time, each with its own run folder, engine and LD agent.

## 2. A safe engine (LDR-11, LDR-13)
Per scenario, with `R=/tmp/cmdmx-ld-<date>` (add `-<scenario>` for the second one) and a free port `P` (not 7319,
the owner's engine, nor 7320, the dashboard; check with `lsof -nP -i :$P`). Also check nothing listens on 7319 and
nothing sends Art-Net yet (`scripts/artnet-count.py 6` shows 0 frames).
```
rm -rf $R && mkdir -p $R/Shows $R/Profiles $R/home $R/manual
echo '{"last_show":"<Show>"}' > $R/Shows/state.json
defaults export nl.colourmotion.dmx - | shasum > $R/owner-defaults.before
HOME=$R/home $C/Contents/MacOS/cmdmx-daemon --show-dir $R/Shows --profiles-dir $R/Profiles \
  --qlcplus-dir $C/Contents/Resources/qlcplus/fixtures --ipc-port $P --no-sacn --no-serial --no-artnet > $R/daemon.log 2>&1 &
```
Run it in the background and keep its pid. With no show file yet it opens the Demo show, **without Art-Net**:
- `scripts/ipc-send.py --port $P '{"cmd":"show.new","name":"<Show>"}'`: an empty show; it takes the running output
  lines (Art-Net broadcast, sACN, serial `auto`).
- Read `$R/Shows/<Show>.cmdmx.json` `output.nodes` (autosave writes it within seconds), then
  `'{"cmd":"output.edit","id":<artnet id>,"target":"127.0.0.1"}' '{"cmd":"output.remove","ids":[<every other id>]}'`.
- Prepare the show as the scenario's *Setup* says (`patch.add` and friends over `ipc-send.py`, still `--no-artnet`).
- SIGTERM the daemon, `rm $R/Shows/Demo.cmdmx.json`, check the show file holds one node, Art-Net to `127.0.0.1`.
- Start it again with the same line **without** `--no-artnet`; its log says `art-net #1: … at 127.0.0.1`.
- `scripts/artnet-count.py > $R/artnet.log &` (the LD reads this log).

## 3. A safe app (LDR-12)
```
A=~/Applications/CMDMX-LD.app
rm -rf $A && ditto $C $A && rm $A/Contents/MacOS/cmdmx-daemon
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier nl.colourmotion.dmx.ld" $A/Contents/Info.plist
codesign --force -s - $A && codesign -v $A
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f $A
open -g $A --args --ipc-port $P
```
Without the daemon inside, the copy starts no engine on the owner's shows folder (REL-10), and its own bundle id
keeps the owner's settings (console mode, a linked console Mac) out of the run. `~/Applications`, not `/tmp`:
`request_access` does not find apps in hidden or temp folders. Then `request_access` for `nl.colourmotion.dmx.ld`
(the owner sees a dialog), an `app_screenshot` to see the show name and *Art-Net 1* in the status bar, and
`app_release` before the LD starts. CMDMXVIZ starts from the copy when the LD opens it; its scene port is 7321, so
check that is free first, and grant it the same way if a scenario needs it.

## 4. The brief and the LD (LDR-01..05, LDR-08, LDR-10)
- `git archive <commit or tag> subprojects/website/manual/src | tar -x -C $R/manual --strip-components=4`.
- The brief, and nothing else: `brief.md` beside this file, with `<<PERSONA>>` replaced by `persona.md`, the
  scenario placeholder by the scenario above its `---`, and `$R` by the run folder. Write it to `$R/brief.md` and check
  it names no repo path: `grep -c "Projects\|BACKLOG\|records/\|spec\|STATE" $R/brief.md` is 0.
- The house rules forbid the `cmdmx` MCP tools: this session's `cmdmx` server talks to port 7319, the owner's engine,
  never to the run's. A run-only registration (`claude mcp add -s local cmdmx-ld -- $C/Contents/MacOS/cmdmx-mcp
  --ipc-port $P`) only loads in a session started after it, so the assistant is not yet among an LD subagent's means
  (LDB-03).
- Start the LD with the Agent tool, `general-purpose`, the main model (owner, 2026-12-21: not Sonnet), the brief as its
  whole prompt. Wait for its report; do not drive the app yourself meanwhile.

## 5. Judge, then clean up (LDR-14)
- Check the goal as the scenario's *Check* says: the show file in `$R/Shows/`, `$R/artnet.log`, an `app_screenshot`.
  Note any file the LD's *Files I opened* lists outside `$R` (LDR-02).
- Quit the copy (`app_menu` CMDMX › Quit, or `pkill -f CMDMX-LD.app`), CMDMXVIZ if it ran, SIGTERM the daemon and the
  counter. `rm -rf $A $R` after the run file is written; `lsregister -u $A` first; `claude mcp remove cmdmx-ld` if made.
- Check, and write in `## Safety`: nothing listens on `$P` and 7321, no `CMDMX-LD` process, and
  `defaults export nl.colourmotion.dmx - | shasum` equals `$R/owner-defaults.before`.

## 6. The run file, FIX rows and the PR (LDR-15..17)
- `tests/manual/runs/<date>-LD-<version>.md` with `## Build`, `## Scenarios`, `## What the LD tried`,
  `## Where it got stuck`, `## What it could not find`, `## Manual and app disagree`, `## Safety`, `## Open points`
  (`check-tracking.py` fails without one, LDR-18). Quote the LD's words; `- none` where it reported nothing.
- Each finding: a task `records/tasks/FIX-nn.md` in the group `fixes` (`scripts/records.py new FIX`), written as an owner
  report — `LD run (<version>, <date>, scenario <name>): <what the LD hit, in its words>` — then, from your own reading
  of the app's code and the manual, `file:line`, the criterion it touches and a proposal, as FIX-141..143 do. A finding
  an open FIX row already holds extends that row. Each open point ends in `→ FIX-nn`.
- One PR `tests: LD run on <version>` with `## Tracking` (`scripts/check-tracking.py --summary origin/main`; check the
  body first with `PR_TITLE=… PR_BODY=…`). Push with the branch named.
- Tell the owner in chat, in Dutch: one plain line per finding, and ask whether any must be fixed before the tag (LDR-20).
  The tag itself follows the release steps (`release.md` REL-35, the `claude-cuts-releases` way), on the owner's word.
- This run is not gate 3 (LDR-21): it ticks nothing in `tests/hardware/`.
