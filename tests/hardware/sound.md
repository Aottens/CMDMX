# Sound checklist: the song of a timeline on a real output (TML-16..18)

Gate 3: only the owner ticks these, as they need ears and hands. Copy to `tests/hardware/runs/<date>-sound.md` for a run.
It waits for TLB-03: until then the output and the offset can only be set by a command, not in a window.

Setup: a USB sound interface with headphones or speakers, the engine with `--show-dir /tmp/…`, a lamp (or CMDMXVIZ) and a
timeline with a song you know, with a hard flash on a clear beat. Volume low first.

## What you hear
- [ ] The Media window (*All*) shows the song with a note, its length and *Used by*
- [ ] The song plays without clicks or gaps for its whole length; Play, pause and a jump come at once and without a click
- [ ] The flash falls on the beat, also at the end of the song
- [ ] On a Bluetooth speaker: the light is ahead by about ______ ms; with the offset at minus that value they are together

## A USB interface that goes (TML-18)
- [ ] With the interface chosen as the output, pull it out while the song plays: the sound stops, **nothing** comes from the
      Mac's own speakers, the light goes on without a step, one message names the interface
- [ ] Put it back: the song is there again within a few seconds, at the place where the light is
- [ ] With *System default* chosen and the interface as the Mac's output: pull it out: the song goes on at the output macOS
      picks, the light goes on
- [ ] Change the interface's sample rate in *Audio MIDI Setup* while it plays: the song comes back by itself

## Open points
- none
