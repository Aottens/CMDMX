# Module spec: assistant (AST)

Owner: `cmdmx-mcp` (a new binary in the engine workspace: the MCP server), `cmdmx-daemon` (the assistant guard) and
`subprojects/app` (the switch and banner). Status: **AST-01..09 approved by owner 2026-12-09 (P2-12, IDEA-17, every
recommendation accepted).** Builds on `ipc.md` (IPC-01, 02, 04, 06, 41, 50), `undo.md` (UNDO-01) and `showfile.md`
(SHW-09, 11).
References: the Model Context Protocol (modelcontextprotocol.io, stdio transport, tools and resources); IDEA-17 and
IDEA-28 (`IDEAS.md`), `docs/research/local-llm-assistant.md`.

## Purpose
Program a show by asking. An assistant such as Claude, in Claude Desktop or Claude Code on the same Mac, reads the show
and drives the same engine the operator does: "make groups by fixture type", "colour palettes for every colour
fixture", "a cue list *Kerst* from this running order, with these looks". The boring work happens before the service,
at home on Art-Net, and the operator checks the result on the plan and the tiles. The assistant has no lighting logic
of its own and no back door: every change is an IPC command the app could send, with the same refusals, warnings and
undo. It can only change the show while the operator allows it.

## Definitions
- **MCP server:** `cmdmx-mcp`, a program the MCP client starts and talks to over stdin and stdout (JSON-RPC, MCP's
  stdio transport). It is a client of the daemon's WebSocket (IPC-01), as the app is.
- **Assistant client:** a WebSocket client that said `hello {client: "assistant"}` (AST-04). The MCP server always
  does; the app never does.
- **Allowed:** the daemon's `assistant.allowed`, off when the daemon starts, set by the operator in the app.

## Acceptance criteria

### The MCP server
- **AST-01** **A server of its own.** `cmdmx-mcp` is a binary in the engine workspace (Rust), shipped in the app
  bundle next to the daemon (`scripts/bundle-app.sh`). Started by an MCP client with `cmdmx-mcp [--ipc-port <n>]`, it
  speaks MCP over stdio and connects to the daemon on `127.0.0.1:7319` (or the given port) without an `Origin` header
  (IPC-02). If the daemon is not running, every tool answers "CMDMX is not running: open the app first" and the server
  keeps trying to connect, once a second. It holds no show data of its own beyond the last snapshot and its deltas,
  and has no lighting logic: it never computes a value the engine owns. Tests `ast_01_…` (a scripted MCP session
  against a test daemon: initialize, the tool list, a call without a daemon).
- **AST-02** **Reading the show.** The tool `show_state {section}` answers from the snapshot and deltas, as JSON, for
  one section at a time so a large show fits: `overview` (the show's name and schema, counts, pages, masters, the
  locked and allowed flags), `patch` (fixtures with id, number, name, profile, mode, address, place and cells, parked),
  `fixture {number}` (one fixture's attributes, colour system, emitters, wheel slots and cells from its profile),
  `groups`, `palettes`, `cuelists` (with every cue's number, name, timing and what it holds), `playbacks`, `effects`
  (the looks and the programmer's entries), `programmer` and `output` (the frame values of a range of fixtures, so the
  assistant can check what it built). Reading is always allowed. Tests `ast_02_…`.
  Amended (P1-48, approved by owner 2026-12-23): `overview` also gives `surfaces`, each device and OSC client with its name, state
  and page (IPC-79), so the assistant can hold the right one with `control.page`. Test `ast_02_surfaces_…`.
  Amended (FIX-258; the owner's choice, 2026-12-29): three more sections, so the assistant can read what it may already change:
  `zones` (the snapshot's `zones`, IPC-72), `media` (its `media`, IPC-73: the list and each entry's data, never a picture or a
  sound itself) and `easy` (its `easy`, IPC-77: the sections and tiles and whether there is a code, never the code). The tool's
  description names them. Tests `ast_02_zones_…`, `ast_02_media_…`, `ast_02_easy_…`.
- **AST-03** **Changing the show.** The tool `command {cmd, args}` sends one IPC command (IPC-04) and answers with
  what the daemon said: `ok`, or the `error` or `warning` text (IPC-06), and the sections the command changed. The
  tool `commands` lists every command an assistant may send, each with its arguments and one line on what it does,
  generated at build time from `ipc.md` so it never drifts from the contract; `undo` and `redo` are commands like any
  other (`undo.md`). There is no tool per command: one tool and one list keep the server as small as the contract.
  Tests `ast_03_…` (a command passed and its answer, an unknown command, the list holding `group.record` and not
  `show.open`).

### The guard (daemon)
- **AST-04** **Assistant clients.** A client may send `hello {client: "assistant"}` first; the daemon marks it and
  counts it in engine state `assistant {allowed, connected}` (`connected` the number of assistant clients), with a
  delta to every client. A client that does not say hello is an app client, as now. New keys and a new command only,
  `v` stays (IPC-41). Tests `ast_04_…`.
- **AST-05** **Only while allowed.** `assistant.allow {on}` sets `allowed`; it is refused from an assistant client
  ("Only the operator can allow the assistant") and is not saved: the daemon starts with it off. While `allowed` is
  off, every command from an assistant client that changes something is refused with the `warning` "The assistant may
  not change the show: allow it in CMDMX" and nothing changes, by the same split as the lock (IPC-50: information
  still answers). While the console is locked the lock refuses first. Tests `ast_05_…`.
- **AST-06** **Never the show file, the output or the lock.** Even while allowed, an assistant client's commands of
  these families are refused ("The assistant cannot do that: do it in CMDMX"): every `show.*` command but `show.list`,
  `show.report` and `show.save_copy` (so no new, open, save as, merge, rename or delete: the operator's show stays the
  open one), every `output.*` command but `output.ports`, every `rdm.*` command (they change the fixtures on the rig,
  not the show, OUT-45), every `remote.*`, every `link.*` (`link.md` LNK-05, amended 2026-12-13, approved by owner (P2-17)) every `lock.*` command, `easy.code` (`easy.md` EZY-04, P2-18) and `timecode.set` (`timeline.md` TML-35, P2-20). Refusal goes by family, so a command added later
  to one of them is refused too. Its work reaches the disk by the autosave (SHW-11) and, when asked, a
  `show.save_copy`. Tests `ast_06_…` (each family, and `show.save_copy` allowed).
- **AST-07** **Its work is one person's work.** Every change it makes is an undo step as from the app (UNDO-01), so
  the operator can step back through what it did; the daemon's log names each change made by an assistant client once
  ("assistant: group.record 12 'Front pars'"). Commands from an assistant client go through the same queue as the
  app's (IPC-04), so they never hold up the tick: a client flooding 1000 commands in one second leaves every tick on
  time (test with a scripted client). Tests `ast_07_…`.

### The app, the manual and a run
- **AST-08** **The switch and the banner.** Settings gets **Assistant**: the line to put in Claude Desktop's or Claude
  Code's MCP settings (the path of `cmdmx-mcp` in the bundle), with a Copy button, and the switch **Allow the
  assistant to change the show** (`assistant.allow`). While allowed and an assistant is connected, a banner across the
  top of every workspace says "Assistant may change the show" with an **Off** button; while connected and not allowed,
  a small *Assistant connected* mark. No lighting logic in the app. Manual: a page *Programming with an assistant*
  (setup for Claude Desktop and Claude Code, what it can and cannot do, the guard, undo, a few example requests in
  Dutch and English). Tests: `swift build`, `scripts/app-cpu.sh`.
- **AST-09** **A run with Claude.** `tests/manual/assistant.md` on Art-Net with a copy of *Kerk* (`--show-dir /tmp/…`,
  never the Demo show), Claude Code as the MCP client, Claude listening to the frames: with the switch off a request
  is refused and nothing changes; switched on, Claude builds groups by fixture type, colour palettes for every colour
  fixture, and a cue list from a short running order with fades; the operator checks them on the plan and steps one
  back with Undo; the show is saved; switched off mid-way, the next change is refused. Tests: the run file.

### The stage (VIZ-04; approved by owner 2026-12-11)
- **AST-10** **The stage tools.** Besides the daemon, `cmdmx-mcp` connects to CMDMXVIZ's scene server on
  `127.0.0.1:7321` (`--scene-port <n>`; `visualiser.md` VIS-32) as `hello {client: "assistant"}`. It retries once a
  second, as with the daemon. Four tools:
  - `scene_state`: the stage's parts as JSON.
  - `scene_command {cmd, args}`: one scene command, answered as AST-03 answers.
  - `scene_commands`: every scene command with its arguments and one line on what it does, generated at build time
    from `visualiser.md` as AST-03's list is from `ipc.md`.
  - `scene_snapshot {view}`: the picture of VIS-34, given to the MCP client as an image.

  While CMDMXVIZ is not running, these four answer "CMDMXVIZ is not running: open it from CMDMX" and the show tools
  work as before. The guard is the daemon's (VIS-33): `cmdmx-mcp` adds no rule of its own. Tests `ast_10_…` (a
  scripted session against a test daemon and a scripted scene server: the tool list, a command, the image, CMDMXVIZ
  absent).

## Out of scope (later)
- A local model in a chat window in the app (IDEA-28): it can later be a second client of the same guard and the same
  command list, after its spike.
- Storing palettes and groups without lighting the rig (a blind store): at home on Art-Net nothing lights; at the
  church the guard keeps the assistant out unless the operator allows it.
- Previewing a batch of changes and applying them as one undo step.
- An assistant on another computer (the listener stays loopback, IPC-01), and authentication beyond the switch.
- Importing another console's show file.

## Owner decisions (P2-12, approved 2026-12-09: "Akkoord, alles")
All eight questions as recommended: MCP first, the local model of IDEA-28 after its spike; its own binary in the app
bundle; one `command` tool, a generated list and `show_state`; the operator allows it with a switch that is off at
every start, with a banner and an Off button; never the show file, the output, RDM, the remote or the lock, a copy may
be saved; no blind store and no batch preview for now; one build, MCP-01 + MCP-02 + MCP-03; and the service candidate
becomes 0.12.0, cut from main after this build, installed on the church Mac instead of 0.11.0 (`release.md` REL-26,
REL-04).

## Questions for the owner (P2-12)
Each has a recommendation.
1. **MCP first**, for Claude in Claude Desktop or Claude Code on the same Mac; the local model of IDEA-28 later, after
   its spike. *Recommended: this.*
2. **Its own small binary** in the app bundle, a client of the daemon's WebSocket, not code inside the daemon.
   *Recommended: this.*
3. **One `command` tool and a generated list** of the IPC commands, plus `show_state` for reading, instead of a tool
   per command. *Recommended: this.*
4. **The operator allows it** with a switch in the app, off whenever the daemon starts, with a banner and an Off
   button while it is on. *Recommended: this.*
5. **Never the show file or the output**: no open, new, save as, merge, rename or delete, no output, RDM or remote
   settings, no lock; saving a copy is allowed. *Recommended: this.*
6. **No blind store and no batch preview** now: you program at home on Art-Net, where nothing lights, and Undo steps
   back. *Recommended: leave out for now.*
7. **Builds**: MCP-01 + MCP-02 + MCP-03 in one build (the guard in the daemon, the MCP server, the app, the manual
   and the run; the MCP server is the one M), so the assistant can be used as soon as it merges. *Recommended: this.*
8. **The release for Christmas.** A show programmed with this build is saved as schema 26 or later, which 0.11.0
   cannot open. To serve Christmas from a show the assistant built, the service candidate becomes a new release cut
   from main after this build (REL-26 amended), and that release goes on the church Mac (VS4-07) instead of 0.11.0,
   which is not installed there yet. *Recommended: yes, a new service candidate after this build.*
