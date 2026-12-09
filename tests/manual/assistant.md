# Programming with an assistant (AST-08, AST-09) — template

The Assistant screen, the banner and a run with Claude Code as the MCP client, checked by hand because there is no
Swift test target (CLAUDE.md). Copy to `tests/manual/runs/<date>-MCP-03.md` and tick it there. Claude drives every step,
is the MCP client itself and listens to Art-Net; each step message shows done/total.

Setup: a copy of *Kerk* in a fresh shows folder, so the real show stays untouched; Art-Net to 127.0.0.1 only; never the
Demo show.
- `/tmp/cmdmx-ast/Shows/` holds a copy of `Kerk.cmdmx.json` and `state.json` `{"last_show":"Kerk"}`; the Art-Net node
  of the copy is set to 127.0.0.1 with the daemon first started `--no-artnet`, then restarted with Art-Net on.
- A release daemon from this branch with `--show-dir /tmp/cmdmx-ast/Shows --ipc-port 7358 --no-sacn --no-serial`.
- App: `scripts/bundle-app.sh release`, copied to `~/Applications/CMDMX-mcp03.app` with its own bundle id and no daemon
  inside, started with `--ipc-port 7358 -consoleMode NO`.
- The release `cmdmx-mcp` registered with Claude Code for the run only:
  `claude mcp add cmdmx-run -- <engine>/target/release/cmdmx-mcp --ipc-port 7358`, removed after the run.
- Art-Net listener on 127.0.0.1:6454; the run file names the channels it reads.

## The screen and the guard (AST-08, AST-05)
- [ ] Stap 1: **Assistant** in the rail: the Claude Code line and the Claude Desktop entry name the bundle's
      `cmdmx-mcp`; **Copy** puts each on the clipboard. The switch is off. With Claude connected, the *Assistant
      connected* mark shows and no banner.
- [ ] Stap 2: switch off, ask Claude for a group of all fixtures: the change is refused with "The assistant may not
      change the show: allow it in CMDMX" (in Claude's answer and the message strip); the groups and the Art-Net frame
      are unchanged.

## Building (AST-09)
- [ ] Stap 3: switch on: the banner "Assistant may change the show" with **Off** across the top of every workspace.
      Ask for a group per fixture type: the groups appear in the Groups window with the type names.
- [ ] Stap 4: ask for colour palettes (red, amber, warm white, blue) for every colour fixture: they appear in the
      Colour window; one applied on the tiles shows its colour on Art-Net.
- [ ] Stap 5: ask for a cue list from a short running order (three looks) with fades: the cue list appears with its
      cues and times; Go on it fades on Art-Net in about the asked time.
- [ ] Stap 6: on the plan and the tiles the looks match what was asked; **Undo** in the app steps back the last
      change only. The engine log names each change once ("assistant: …").
- [ ] Stap 7: Claude cannot open another show, change an output or lock: "The assistant cannot do that: do it in
      CMDMX"; it saves a copy with `show.save_copy`, and the copy is in the folder.
- [ ] Stap 8: **Off** in the banner mid-way: the banner goes, the next change is refused, the show stays as it was.

## After
- [ ] `swift build` clean, no new warnings; `scripts/app-cpu.sh` (and `--demo`) within UI-70.
