# Programming with an assistant

The boring part of programming, before a service, can be done by asking. An assistant such as Claude, in
Claude Desktop or Claude Code on the same Mac, reads the show and sends the same commands the console does:
"make a group per fixture type", "a colour palette for every colour fixture", "a cue list *Evening* from this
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

Reading works whether or not you allow changes. Everything under **Make**, **Change** and **Run** needs the
switch. The examples are only examples: ask in your own words and in your own language.

It works through the programmer, as you do, so what it selects and sets lights the rig. Ask it to work in
[Blind](programming.md#blind) when the stage must not change. In Blind, a change to a cue that is live on a playback,
or to a palette on stage, would show at once, so CMDMX refuses it and changes nothing, as it asks you on the Mac. The
assistant gets that refusal with the cue's name and tells you; say whether the change may show, and it sends it again
with its confirm.

### Fixtures and patch

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every fixture with its number, name, type, mode, address and place on the plan, and which are parked. What one fixture can do, what it puts out now, and which playback or palette decides that. | "Why is fixture 201 blue?" |
| **Make** | Find a type in the library and patch a number of them. Import a GDTF or MVR file that is on this Mac. Make a simple profile from a list of channels. | "Patch eight LED Par 56 in 6-channel mode on universe 2, from number 201." |
| **Change** | Number, name, address, mode and type. Park and unpark, copy, swap addresses, remove. Invert, limits, offset and freeze. Places on the plan: by measurement, in a line, grid or circle, aligned or spread evenly. | "Put 201 to 208 in a line, one metre apart, 4 metres up." |
| **Run** | Locate, highlight, and the lamp on, lamp off and reset of a fixture that has them. | "Locate the two movers on the left." |

Fixtures on a universe the show did not use yet make CMDMX send that universe too, as when you patch them yourself.

### Groups

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every group, its name and its fixtures in order. | "Which fixtures are in no group?" |
| **Make** | A group of any fixtures, in the order you want. | "Make a group per fixture type, with the name of the type." |
| **Change** | Name, number, contents, copy and delete. | "Take 208 out of the group Wash." |

### Palettes

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every palette with its name, number, window and the kind of attributes it holds, and how often it is used. | "Which palettes does no cue use?" |
| **Make** | Colour palettes from a name, a LEE gel number or a white, and palettes for position, gobo, beam and effects. | "Make palettes for LEE 021, LEE 119 and a warm white, for every fixture that mixes colour." |
| **Change** | Contents, name, icon, number and place. Every cue that uses the palette follows. | "Make the palette Amber a little redder." |
| **Run** | Put a palette on a group, with a fade time. | "Fade the wash to Blue in four seconds." |

Positions depend on how your fixtures hang, so aim them yourself, or tell it step by step while you watch.

### Cue lists and cues

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every cue list with the number, name, times and link of each cue, and what one cue does with each fixture. | "What does cue 3 do with the front light?" |
| **Make** | A whole [cue list from a running order](#a-cue-list-from-a-running-order), a chase, or a cue at the end, in between or with a number of your own. | "Add a cue *Encore* between 6 and 7, like cue 3 but brighter." |
| **Change** | Fade and delay, in and out, 0 to 600 seconds. Its own times per kind of attribute, such as colour slower than intensity. Overlap and fixture order. How a cue starts: on Go, a time after the cue before it has finished, or a time after that cue started. Name, number, tracking, contents, copy, move and delete. | "Give every cue a fade of 3 seconds, and the last one 8." |
| **Run** | Go, Back, Stop, go to a cue, pick the next cue. | "Set cue 5 as the next one." |

### Playbacks

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | What is on every handle, its level, its options and whether it runs. | "Which handles on page 2 are free?" |
| **Make** | A single look on a handle. | "Put a look *Work light* on 2.8, the front at 60 %." |
| **Change** | Name, icon and halo. Times, release, priority, fader mode and the options of a list or chase. Copy, move and delete. The name of a page, and the times new cues start with. | "Move everything on page 3 to page 4." |
| **Run** | Faders, Flash, Swop, Latch and Release, the tempo of a chase, the page. | "Release everything on the other pages." |

### Effects

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | The gallery of looks, the effects that run in the programmer, and the effects in a cue. | "Which effects are in cue 4?" |
| **Make** | An effect from the gallery on a group, then recorded in a cue or a palette. | "Put a slow Breathe on the wash and record it in cue 4." |
| **Change** | Size, speed, spread, direction, order, colours and the other settings of the Effect window, for an effect in the programmer. Take an effect out of a cue. | "Half the speed, and from the middle out." |
| **Run** | Start, restart in step, stop, tap the tempo. | "Stop the effect on the movers." |

### Zones and media

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every zone with its place, size, fixtures and layers, and what a layer lacks. Every media entry with its name, tags, length, where it is used, and whether its file is missing or its source is live. Not the picture or the sound itself. | "Which media does no zone use?" |
| **Make** | A zone around the selected fixtures or with a size in metres, empty or from a template. Layers with a colour, a moving picture, a video or an NDI source. Import a picture or video that is on this Mac. | "Make a zone *Back wall* around the wash, with the colour wave template." |
| **Change** | Place, size and depth of a zone, its fixtures, the order and settings of its layers. Name, tags and file of a media entry; remove what nothing uses. | "Leave fixture 204 out of the zone you just made." |
| **Run** | The zone's Intensity and the opacity of its layers, set in the programmer and recorded in a cue as for a fixture. Tap the zone's name on the plan first: the assistant sees what you selected. | "Bring the zone I selected up to 70 % and record it in cue 4." |

It reads the settings of a zone, not what the zone looks like: check the result in the Composer yourself.

### Masters

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | The level of every master and of the Grand Master. | "Is a master holding the front light down?" |
| **Make** | A group, BPM, rate or size master on a handle. | "Put a group master for the front light on 1.8." |
| **Change** | Which group it masters, its options, its name. | "Let the master on 1.8 work on the group Wash." |
| **Run** | Their levels, the tempo, the Grand Master, blackout. | "Grand Master to 80 %." |

### Easy

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | The Easy view you have now: its sections and tiles, and whether there is a code. Never the code itself. | "Which looks are not in the Easy view yet?" |
| **Make** | A whole [Easy view](easy.md): sections, tiles, names, Solo and the highest level of a fader. | "Make an Easy view with the six looks of page 1, one at a time, and a Grand Master up to 80 %." |
| **Change** | Only by making the whole view again: the new one takes the place of the old one. The code stays, and Undo brings the old view back. | "Make the Easy view again, now with the cue list Evening as well." |
| **Run** | A tile or a level bar. | "Press Go on the list tile." |

### Timeline

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every timeline: its length, song, beat grid and markers, and the clips and cue events on each track. | "Read the timeline on 5.1 back to me." |
| **Make** | A timeline on a handle, with a song that is on this Mac, clips for faders and events for the cues of a list. | "Make a timeline *Opening* on 5.1. At 0:12 the wash comes up in 4 seconds, at 0:45 cue 2 of the list Evening." |
| **Change** | Length, song, beat grid, markers and what happens at the end. Move or remove clips and events, add or remove a track. | "Move everything after 1:30 two seconds later." |
| **Run** | Play, pause, stop, jump to a time, mute a track. | "Play it from 0:40." |

CMDMX has no Timeline window yet, so check its work by letting it read the timeline back and by playing it while you
watch the plan. It hears where a timeline stands only in the answer to what it just sent. The sound output is yours
to choose.

### The stage in CMDMXVIZ

| | You can ask for | For example |
| --- | --- | --- |
| **Read** | Every part with its size and place, and a picture of the scene from the front, the top, the side or as you see it. | "Show me the stage from the side." |
| **Make** | Rooms, decks, boxes, stairs, screens, LED walls, trusses and pipes by their size in metres, and a glTF model that is on this Mac. | "A deck of 8 by 6 metres, 60 cm high, with a truss above the front edge at 4.5 metres." |
| **Change** | Size, place, turn, colour and name; remove, undo and redo. | "Raise both trusses by half a metre." |
| **Run** | The view of the window. | "Look from the top." |

It needs CMDMXVIZ open: see [Building the stage](#building-the-stage).

### The show

It can list the shows in the folder, save a copy of this one (**Save copy**) and write the show report. "Save a copy called *Before rehearsal*" is a good first request.

### What it never does

These stay yours, also while the assistant is allowed. It hears "The assistant cannot do that: do it in CMDMX":

- make, open, rename, merge or delete a show, save it under another name, collect its media or export an MVR;
- change the outputs;
- anything over RDM;
- set up the phone remote, Easy on a tablet or a second Mac;
- lock or unlock the console, or set the Easy code;
- choose the sound output of a timeline.

It cannot allow itself to change the show either: only you can.

And some things it has no way to do:

- see the stage: it knows the values CMDMX sends and, with CMDMXVIZ open, a picture of the scene;
- start a cue at a time of day, or when it hears something;
- see which control surfaces are connected or which mapping each one uses. It can read and change what a button or
  fader does, but you have to name the device and the mapping as the [Control screen](controls.md#the-control-screen)
  shows them; doing it there yourself is easier.

### Undo and saving

Every change to the show is one Undo step, as from the app, so you can step back through what it did one change at a
time. A cue list takes many steps: save a copy first and you can always go back to that. Running the show, such as Go, a
fader or blackout, is not an Undo step, and neither is a profile it makes or deletes in the fixture library. Its work
reaches the disk as yours does, by the autosave.

The engine's log names each change it made ("assistant: group.record …"); **Console › Show engine log** shows it.

## A cue list from a running order

A running order becomes a cue list when each moment says what the light does. Write down, per moment:

| What | Why | If you leave it out |
| --- | --- | --- |
| **Name** | You read it in the cue list, up to 32 characters. | CMDMX names the cue after its groups and palettes. |
| **Groups** | Which lights take part. Use the names of your groups. | The assistant guesses. |
| **Level** | In %, per group. Say which groups go out, too. | The group stays as the cue before left it. |
| **Look or colour** | A palette, a colour or an effect, per group. | It stays as the cue before left it. |
| **Fade time** | In seconds; a fade out of its own if you want one. | The *New cue times* of Playback Options, 0 seconds in a new show. |
| **What starts the next cue** | Go, or by itself: a time after this cue has finished, or after it started. | Go. |

That a group stays as it was is [tracking](cuelists.md#tracking): you only write down what changes.

Make the groups first, or ask for them in the same request, and say which handle the list goes on. A complete request:

> Make a cue list *Autumn evening* on handle 4.1, with my groups Front, Wash and Back. Make the colour palettes Amber,
> Blue and Magenta for Wash if they are not there. Work in Blind. Every cue waits for Go unless I say otherwise.
>
> 1. Doors: Front 20 %, Wash 40 % in Amber, Back out. Fade 5 seconds.
> 2. Welcome: Front 80 %, Wash 30 %. Fade 3 seconds.
> 3. Song: Front 30 %, Wash 70 % in Blue, Back 50 %. Fade 2 seconds.
> 4. Song, part two: Wash to Magenta, the rest stays. Fade 8 seconds. Starts by itself, 1 second after cue 3 has
>    finished.
> 5. Speaker: Front 80 %, Wash 20 % in Blue, Back out. Fade 3 seconds.
> 6. Finale: Front 50 %, Wash 80 % in Amber, Back 80 %. Fade 5 seconds.
> 7. Dark: everything out. Fade 4 seconds.
>
> Clear the programmer when you are done, turn Blind off, and show me the list with its times.

Then go through it yourself, as you would with someone else's programming: raise the fader, press Go through every
cue, and look at the plan. If a cue does not light what the list says, look for values left in the programmer, since they
go before every cue list, and press **Clear** twice. Put one cue right by asking: "Cue 5: Front at 70 %, and fade in 4
seconds."

## Asking

Program on Art-Net with no rig connected, where nothing lights, and check the result on the plan.

- Say it as you would to a colleague: which fixtures, what they do, where it goes. Names of groups and palettes
  work better than numbers.
- Ask for one thing, look, then ask for the next.
- Let it check its own work: "Read cue 3 back and tell me what each group does."
- "Undo your last two changes."

## Building the stage

With CMDMXVIZ open (**Window › CMDMXVIZ**), the assistant can build the stage around the rig as well: it reads
the parts, adds, edits and removes a room, decks, trusses, screens and the rest by their sizes in metres, and asks
CMDMXVIZ for a picture of the scene to check what it built. The same switch allows it: with **Allow the assistant
to change the show** off, each change is refused with "The assistant may not change the stage: allow it in
CMDMX". Without CMDMXVIZ, it hears "CMDMXVIZ is not running: open it from CMDMX", and the show itself works as
before.
