# Programming with an assistant

The boring part of programming, before a service, can be done by asking. An assistant such as Claude, in
Claude Desktop or Claude Code on the same Mac, reads the show and sends the same commands the console does:
"make a group per fixture type", "a colour palette for every colour fixture", "a cue list *Kerst* from this
running order". You check the result on the plan and the tiles, and step back with **Undo** what you do not
want.

The assistant has no lighting logic of its own and no back door. Every change it makes is a command the app
could send, with the same refusals, warnings and undo, and it can only change the show while you allow it.

## Setting it up

CMDMX ships a small program for this, `cmdmx-mcp`, inside the app (`CMDMX.app/Contents/MacOS/cmdmx-mcp`). The
assistant starts it and talks to it; it talks to the engine as the app does. Click **Assistant** in the rail
to see the lines below with the right path for this Mac, each with a **Copy** button.

**Claude Code:** in Terminal, run the line from the Assistant screen once:

```text
claude mcp add cmdmx -- /Applications/CMDMX.app/Contents/MacOS/cmdmx-mcp
```

**Claude Desktop:** Settings › Developer › Edit Config opens `claude_desktop_config.json`. Put the entry from the
Assistant screen under `mcpServers` and restart Claude Desktop:

```json
{ "mcpServers": { "cmdmx": { "command": "/Applications/CMDMX.app/Contents/MacOS/cmdmx-mcp" } } }
```

Keep CMDMX open while you work: without it, the assistant hears "CMDMX is not running: open the app first",
and it connects by itself once the app runs.

## Allowing it to change the show

On the Assistant screen, **Allow the assistant to change the show** is off whenever CMDMX starts. While it is
off the assistant may read everything but changes nothing: each change is refused with "The assistant may not
change the show: allow it in CMDMX", and you see that line in the message strip too. The assistant cannot
switch it on itself.

While it is on and an assistant is connected, a banner across the top of every workspace says **Assistant may
change the show**, with an **Off** button. While an assistant is connected but not allowed, a small *Assistant
connected* mark shows in the same place. The lock (see *Running a show*) refuses the assistant first, as it
refuses everyone.

## What it can and cannot do

It can read the patch, the groups, palettes, cue lists, playbacks, effects, the programmer and what each fixture
outputs. Allowed, it can do what you do from the programmer and the windows: select fixtures, set values, record
groups, palettes, cues and cue lists, set times and legends, patch fixtures, run cue lists. It can save a copy
of the show (**Save copy**), never over the show itself.

It can never open, start, rename, merge or delete a show, change the outputs, touch fixtures over RDM, set up
the phone remote or lock the console: it hears "The assistant cannot do that: do it in CMDMX". Its work reaches
the disk as yours does, by the autosave.

Every change it makes is one Undo step, as from the app, so you can step back through what it did one change at
a time. The engine's log names each change it made ("assistant: group.record …"); **Console › Show engine log**
shows it.

## Asking

Program at home on Art-Net, where nothing lights, and check the result on the plan. A few requests that work
well:

- "Maak voor elk type armatuur een groep, met de naam van het type."
- "Make a colour palette for red, amber, warm white and blue, for every fixture that can mix colour."
- "Maak een cuelijst *Kerst* op playback 1 met deze volgorde: inloop (warm, 50 %), lezing (front spreker vol),
  lied (blauw met front band), preek (front spreker), zegen (warm vol). Vijf seconden fade."
- "Which fixtures are parked, and which have no place on the plan?"
- "Undo your last two changes."

Read through the cues it made before the service, as you would for someone else's programming.

## Building the stage

With CMDMXVIZ open (**Window › CMDMXVIZ**), the assistant can build the stage around the rig as well: it reads
the parts, adds, edits and removes a room, decks, trusses, screens and the rest by their sizes in metres, and asks
CMDMXVIZ for a picture of the scene to check what it built. The same switch allows it: with **Allow the assistant
to change the show** off, each change is refused with "The assistant may not change the stage: allow it in
CMDMX". Without CMDMXVIZ, it hears "CMDMXVIZ is not running: open it from CMDMX", and the show itself works as
before.
