# Try-out captures: the scripts and the measured values

What stands behind `letting-go-seen-grandma3.md`, `letting-go-seen-eos.md` and `letting-go-seen-magicq.md` (2026-12-31), kept
here so that a later study can measure the same way. Committed on 2027-01-01, on the owner's word, from a copy of the folder the
try-out session worked in.

## What is here, and what is not
- **`<program>/tools/`**: the scripts, as they ran, with one exception (`magicq/tools/seq.py`, below). Nobody had read them but the session that wrote them; they were read
  once, whole, before this commit. They send only to the program on this machine: Lua run inside grandMA3, OSC to Eos on
  `127.0.0.1:3037`. The MagicQ scripts only receive; two of them listen on every interface (below).
- **`<program>/<try-out>/`**: the measured values. `<run>-commands.csv` is when each command went out; for grandMA3
  `<run>-levels.csv` is the **raw** OCR reading of the frames (see the warning below); for Eos `<run>-osc.tsv` is everything Eos sent back. The logs in `tools/`
  are what the set-up and probe scripts wrote.
- **Not here: the 1713 screen frames** (31 MB of `.jpg`). They are outside git, in `/Users/aernout/dev/CMDMX/tryout-captures/` on
  the owner's Mac mini, with the same folders as here. Where a report names a frame or a `raw/` folder, it is there. For MagicQ
  the frames are the only record of the levels, so that program has no levels here: only its scripts and what they heard on the loopback.
- Also left out: `grandma3/tools/ocr` (the compiled `ocr.swift`; build it with `swiftc -O ocr.swift -o ocr`), the empty `marker`
  files the copy scripts compare times against (`touch tools/marker`), and a stale process-id file.

## The grandMA3 `levels.csv` files are raw OCR
A `?` is a cell that was not read, but a row without `?` can be misread too, in its level or in its clock (the frame's name then
carries the same wrong clock). Examples: `3b/3b-1-levels.csv` has `13.23,49,49` before the release at 14.04, where the report has
49 at 18.23; `3a/3a-1-levels.csv` has `18.98,?,70`, where the report has 70 at 16.98. The values in the report were checked
against the frames; these files were not. Where the two differ, the report counts, and the frame decides.

## Before running a script again
**The paths inside the scripts still point at the folder they ran in**
(`/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/…`, and a folder of that session's
tool results for the frames). That worktree is gone once its session is archived. Copy the tools to a working folder outside the
repository, change those paths there, and leave the files here as they are: they are the record of what ran.
**One script differs from how it ran:** `magicq/tools/seq.py` listened on the two addresses the Mac mini had on its network that
day. They were taken out on the owner's word (2027-01-01) and replaced by `<address of interface 1>` and `<address of interface 2>`;
put the machine's own addresses there to run it.

## The method, in short
- **grandMA3** (`grandma3/tools/`): `gen.py`, `gen2.py`, `gen3.py` write one Lua file per try-out; each calls `T()` in `trial.lua`,
  which issues the commands at set times, shows a clock in a progress bar and logs the times. `build.lua`, `wave.lua` and `bar.lua`
  made the show; `dump.lua` read its settings back; the `probe*.lua` files found out what the program lets a script read (no DMX
  values without MA hardware). Frames are screen crops with the clock in the picture; `collect.py` runs `ocr` over them.
- **Eos** (`eos/tools/`): `osc.py` is the connection; `run.py` resets, starts two clock submasters, sends the commands at set
  times and logs everything Eos sends; `go.sh` starts it; `series.py <run> <channel>` prints a channel's level over time.
  The others are small probes.
- **MagicQ** (`magicq/tools/`): no command from outside was found, so the commands were cue macros inside the program and the
  scripts only listen: `artlisten.py` and `sacn.py` on the loopback; `count.py` and `seq.py` on all interfaces (`0.0.0.0`, and
  `seq.py` on the machine's two own addresses), receiving only, so run again they can also pick up Art-Net from other machines.
  `save.py` files the frames.

## CMDMX itself, for the console comparison (added 2027-01-01)
`cmdmx/darkens/` belongs to `console-comparison-darkens.md`. `measure.rs.txt` puts the try-out sheet through CMDMX's engine, without the app and without
a network: copy it to `cmdmx-core/tests/` of a throwaway copy of the repository and run it there; its `count` part needs `vendor/qlcplus`. `results.txt` is what it printed. `trial.patch`
is the simpler variant that report speaks of, as tried in such a copy; `engine/new_dimmer.rs` is deleted with it. It is evidence, not a build.

`cmdmx/jumps/` and `cmdmx/effects/` (added 2027-01-02) are the same for `console-comparison-jumps.md` and `console-comparison-effects.md`: the sheet as a test file (`*_sheet.rs.txt`) and the rules that were tried
(`experiment.patch`, `trial.patch`), against `0ddb0da7`. `effects/core-tests.txt` holds the tests of the core that fail with them: there the second rule is wrong where looks overlap. The captures of the other programs for these areas are on the owner's Mac only, in
`tryout-captures/<program>/darkens`, `jumps` and `effects`.
