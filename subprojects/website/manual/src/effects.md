# Shapes and effects

An effect makes fixtures move by themselves: a dimmer chase over the pars, a circle on the
moving heads, a rainbow running across a row. In CMDMX you start from a result: select the
fixtures, tap a **look**, and it runs at once around what the fixtures are already doing. Three big
controls, **Speed**, **Size** and **Spread**, then shape it. Effects record into cues and palettes
like any other value.

## The Shapes workspace

Open it with **Shapes** on the rail, **F5** (or ⌘5), or the **Shapes & Effects** softkey in the
Main softkeys. It has four windows:

- **Looks**, the gallery you start effects from;
- **Effect**, the editor of the current effect;
- **Fixtures**, to select what the effect runs on;
- **Effects**, the effects in the programmer, with a tab for the effect palettes.

When the workspace opens, the encoders are the **effect wheels** (see below).

## Starting an effect: Looks

1. Select fixtures, for example the washes.
2. Tap a look in the **Looks** window.

The effect runs straight away on the selected fixtures, in the order you selected them. The looks
are grouped as Intensity, Position, Colour and Beam, each with a small drawing of its shape:

| Look | What it does |
| --- | --- |
| Dimmer chase | one fixture after the other at full, the rest dark |
| Dimmer wave | a soft wave of brightness across the fixtures |
| Breathe | all fixtures slowly up and down together |
| Sparkle | random fixtures flash |
| Comet | a flash that fades out, running across the fixtures |
| Circle, Eight | the beams draw a circle or a figure eight around their position (on the Demo rig the washes start pointing at the middle) |
| Fan sweep | the beams sweep out from the middle and back |
| Tilt wave | a wave of tilt across the fixtures |
| Rainbow | all fixtures run through the colours together |
| Rainbow wave | the rainbow runs across the fixtures |
| Colour chase, Colour fade | steps or fades between the current colour and its opposite |
| Zoom pulse | the zoom opens and closes |
| Candle | a soft, uneven flicker, as a candle or an oil lamp |
| Lightning | dark, with a quick double flash in about half the cycles |
| Strobe burst | six quick flashes, then a pause |
| Pulse chase | a short swell running across the fixtures, dark in between |
| Bounce | a quick rise and a round top, like a bouncing ball |
| Ballyhoo | a wide pan sweep there and back with three tilt swings on the way |
| Spiral | the beams spiral out from their position and back in |
| Star | the beams draw a five-pointed star |
| Random position | each fixture glides from one random point to the next |
| Fire | deep red to bright orange-yellow, flickering |
| Water | slow swells of cyan and blue, lighter on the crest |
| Two-colour bounce | fades from the current colour to its opposite and back |

A **dimmed** look does not fit the selection: none of the fixtures has the attribute it moves (a
circle needs Pan and Tilt). Tapping it does nothing but show a message.

The **Looks | Shapes** switch at the top shows the plain shapes instead (sine, triangle, ramps,
square, random, pulse, half sine, flicker, lightning and burst; circle, eight, square, triangle,
lines, ballyhoo, spiral, star and random position for position; rainbow, hue shift, colour mix,
fire and water). A wave started from there runs on the dimmer. A saw is the ramp up or down.
Shows that use the newer shapes or looks do not open in releases from before them.

Position and colour effects move *around* the current value: a circle on spots that a cue points
at the pulpit circles the pulpit. Dimmer waves and the colour looks set the value themselves.

**One effect per attribute:** a new effect on fixtures that already have one on the same
attribute replaces it for those fixtures.

## Shaping it: the Effect window

The Effect window edits the **current** effect: the one you started last, or the one you tapped in
the Effects window.

On top are three controls, each with a slider and a number field. Type a number and press Return, or
leave the field, to send it; Esc puts the old value back.

- **Speed**, with a **Tap** button to tap the tempo in. A movement reads as seconds a round, with the BPM beside it
  ("20 s a round · 3 BPM"), and a number you type is seconds. Every other shape reads as BPM, with the seconds of one
  cycle beside it, and you type BPM. For movement the slider goes from stopped at the far left, through four
  minutes a round, to 1 s at the right end; for the rest from 0 to 600 BPM. Slow speeds get most of its travel.
  Speed 0 reads *stopped*, and typing 0 stops either kind. A number the effect cannot run goes back to what it was.
- **Size**, 0 to 100 %: how big the effect is. For a dimmer chase it is how far the dimmer goes; for a circle, how
  wide the circle is.
- **Spread**, 0 to 1440°: how the effect is spread over the fixtures. 0° means all together; 360° is one wave over
  all fixtures (a chase); 720° two waves.

While the effect follows a BPM master, the Speed field and slider are grey, show the master's tempo and say "follows
BPM 1". **Tap** then taps the master. On a Rate master the effect keeps its own speed, so you can still change it.

Slow movement is easy to set with a BPM master. Record a BPM master, set its *Fader* to **Bpm** and its *Fader
maximum* to for example 3 on its Master tab, and choose it under *Follows*. The whole fader then runs from standing
still to a round in 20 s.

Under the three controls the **Follows** line says what the effect takes from masters, for example "Follows: BPM 1,
Drums, 96 BPM · Size 2, 50 %", or "Follows: own tempo · own size". Tap it for a list in place of the rest of the
window, and tap it again to close:

- **Tempo**: **own tempo**, **BPM 1** to **BPM 8** (follow a BPM master) or **Rate 1** to **Rate 4** (its own speed
  times a rate master).
- **Size**: **own size** or **Size 1** to **Size 4**: the effect follows a size master, so pulling the master down
  shrinks it (see [Size masters](#size-masters)).
- **Beats**: one cycle lasts ¼ to 16 beats, or follows the spread or the steps (see [Spreads](#spreads)).

Masters that exist come first, with their name and value. The others are greyed but can be chosen; until you make
one with that number the effect keeps its own tempo or size.

Below the line, from top to bottom:

- **Shape**: a row of small drawings of the shapes of the same kind; tap one to change the effect's
  shape and keep everything else (a dimmer wave becomes a flicker, a circle a star).
- **Size →** and **Speed →**: the size and the speed at the last fixture, the first being 100 % (see
  [Spreads](#spreads)).
- **0°, 90°, 180°, 360°** set the spread at once, and **Every n** makes every n-th fixture move together
  ("1 in 3").

Under those chips a **strip** shows one cycle of the shape with a dot for every fixture where it sits
in the cycle, so you see what spread, wings and groups do before you look up at the rig.

**More** folds out the rest:

- **Direction**: → forward, ← backward, ↔ there and back.
- **Phase**: shifts the whole effect in its cycle.
- **Wings**: splits the fixtures in mirrored parts, so a chase runs in from both ends.
- **Flip**: turns the wings, groups and blocks around, so a chase on wings runs from the middle
  out instead of in.
- **Groups** and **Blocks**: every n-th fixture together, or n neighbours as one.
- **Order**: **Reverse**, **Shuffle** or **Sort** the fixtures of the running effect without
  restarting it. A shuffled dimmer chase is a random chase, and it replays in the same order from
  a cue.
- **Mode**: **Rel** moves around the current value, **Abs** sets the value itself; with Abs,
  **Top** is the highest value.
- **Width** (square, pulse and burst): how long each fixture is on, or how much of the cycle the
  pulse or the burst takes.
- **Crossfade** and the **colour list** (colour mix only): the colours it steps through, and how
  much it fades between them. Add the current colour, move colours left or right, or remove them.
- **Cycles**: **∞** (the default, the field empty) runs the effect on and on; a number from 0.1 to 1000 runs it that many
  cycles and then leaves the fixtures at their base. With a spread, each fixture starts its cycles in turn, so a
  dimmer wave with 1 cycle rolls once through the rig. A part cycle stops mid-shape: 0.5 on a pan sweep swings
  out and back once. **Restart** runs a finished one-shot again.

Only the controls the shape uses are shown. A hue shift on a white base shows nothing, and the
window says so under the Follows line. So does a colour or position effect on fixtures at intensity 0
("Intensity is 0: this effect shows nothing"): give them some intensity, for example `@100`.

## The effect wheels

When the Shapes workspace opens, the encoders on the screen, on the BCF2000 and in TouchOSC act
on the current effect. Tap an attribute tab (I, P, C …) to get that group's wheels, for example the
Dimmer under I; the **FX** tab, a look or a row in the Effects window brings the effect wheels back:

| Page | Wheels |
| --- | --- |
| 1 | Size, Speed, Spread, Phase |
| 2 | Width (Crossfade for a colour mix), Top, Beats, Wings |
| 3 | Size →, Speed → |

The wheels follow the current effect: a wheel the effect does not use is left out and the next one moves up. Width
shows only on a square, pulse or burst, Crossfade only on a colour mix, and Top only in absolute mode, so a relative
circle goes straight from Phase to Beats. A pixel effect has wheels of its own (see *Pixel effects*).

The wheel shows the value in its own unit: % for size, degrees for spread and phase. The Speed wheel reads as the
Effect window does: "20 s" with "3 BPM" under it for a movement, BPM for the rest, *stopped* at 0. While the effect
follows a BPM master it shows the master's tempo and "follows BPM 1", and turning it does nothing.

The Speed wheel steps about 3 % of the tempo, and never less than 0.1 BPM: small steps on a slow movement, larger ones
on a fast chase. It goes from 0 (stopped) to 600 BPM.

## The Effects window and the softkeys

The **Effects** window lists every effect in the programmer: its look, the attribute group colour,
how many fixtures and its tempo. An effect with a number of cycles shows it (`1×`), and its row dims once it has
run them all; it stays in the programmer until you clear or stop it. The list runs top first: the effect on top is the
one that acts, or the top layer (see *Layers* below), and a layer that adds is marked **+**. Tap a row to make it the
current effect; swipe a row sideways (or right-click it, **Remove**) to take that one effect out. The **Palettes** tab
shows the effect palettes (see below); tap one to run it on the selected fixtures.

In the Shapes workspace the softkeys are:

- **Stop FX**: stops the effects on the selected fixtures.
- **Restart**: starts all programmer effects from the beginning of their cycle at once, so they run
  in step.
- **Tap**: taps the tempo of the current effect. On a BPM master it taps the master.
- **Record**: as in the Main softkeys.

While a step effect records they are **Add step**, **Update step** and **Finish** instead; while a step effect runs,
**Update step** joins them (see *Step effects* below).

**Clear** empties the programmer, effects included. A timed Clear (type the time, then Clear:
`3` Clear) shrinks the effects to nothing over that time instead of
stopping with a jump. **Undo** takes back every effect change.

## Effects in cues

Recording a cue stores the effects in the programmer together with the values (only for the
recorded fixtures and the attribute groups in the mask). When the cue runs, the effect starts with
it. On a cue list, a timed Go from a circle to another circle carries on smoothly with the new
size and speed; from one effect to another, or to no effect, it crossfades. The playback fader
scales the effect: pulling it down makes a circle smaller and a chase dimmer. A dimmer chase takes the place of its
own playback's intensity only: it mixes with the other playbacks as any intensity does (the highest wins, a higher
priority or the programmer first), so a list at fader 0 with a chase in it leaves the other playbacks' lights alone.
An effect with a number of cycles
counts from the moment its cue fires, so a *Lightning* with 1 cycle in a cue flashes once each time you Go to that
cue; a later cue that carries the same effect on goes on counting and does not run it a second time.

The playback option *Shape size* (Playback Options, Handle tab) changes this. *Fader* is the
default. *Fixed* keeps every shape at the size it was recorded with, whatever the fader does.
*Dimmer shapes on fader* lets only the shapes on intensity follow the fader; the others stay fixed.
The playback still ends its shapes when the fader is down and the playback is released.

Next to *Shape size* three more options set how the playback's shapes run:

- **Speed source**: *Entry* (the default: each shape keeps its own tempo source), *Free* (each shape its own BPM,
  whatever master it follows), or a **BPM master** or **Rate master** that every shape of the playback follows
  while it runs. Put the service list on *Rate 1* and one fader slows every shape in it.
- **Size source**: *Entry* (each shape its own) or a **Size master** that every shape of the playback follows.
- **Speed on fader**: *Off* (the default), *Up to recorded speed* (the fader sets the speed: half way is half
  speed, full is the recorded speed) or *Up to twice* (half way is the recorded speed, full twice it). A fader
  move never makes the shapes jump; at 0 the playback is released as before. The steps of a chase are not
  affected, only its shapes.

The shapes keep their own sources; set the option back to *Entry* and they use them again.

While you hold the Swop of another playback, the shapes of the playbacks you do not hold stop and
their attributes show their base. The playback setting *Swop stops* (Playback Options) chooses
*All shapes* (the default, as Titan) or *Dimmer shapes*, which stops only the shapes on intensity.
The programmer's shapes never stop. When you let go the shapes carry on where their clocks are.

*Mask shapes* (Playback Options, Handle tab) lets a cue hold still while an earlier playback runs a
circle on the same fixtures. Switch on the groups (I P C G B E S) the playback holds still: while it
is active, the shapes of playbacks fired before it, at its priority or lower, stop on those groups
of the fixtures its current cue holds values or shapes for. Its own shapes, the programmer's and
those of a playback fired later keep running. Fire the other playback again and it runs again.

## Layers

Normally a new effect on the same fixtures and attributes takes the place of the old one: tap **Circle**, then
**Eight**, and the eight runs. An effect can also be a **layer** that adds on top of what runs below it. Switch on
**Add layer** in the Looks window and tap a look: it runs on top of the effects already there, from the programmer or
from a playback. The switch stays on while the Shapes workspace is open and turns off when you leave it. The Effect
editor's **More** has *Stack*: **Replace** (the default) or **Add** switches the current effect between the two.

How layers combine, from the top down: every adding effect counts, down to the first one that replaces, which counts
too and ends the stack; below that nothing acts. The value is built from the bottom up: a position or colour layer adds
its movement to the one below it, so a **Tilt wave** added on a cue's **Circle** makes the circle bob up and down, and
a **Hue shift** added on a **Rainbow** turns the rainbow's colours. A layer in absolute mode gives its own value. A
show without layers runs exactly as before.

### Blend

An adding layer in absolute mode gives its own value, so two colour layers hide each other: a cyan layer and a magenta
layer half a cycle apart show only the magenta one. The Effect editor's **More** has a **Blend** row next to *Stack*
that says how the layer meets what lies below it (the base, for the lowest one):

- **Over** (the default): the layer gives its own value, as above.
- **Add**: the layer's value is added to the one below. The cyan and magenta layers run cyan, through a light blue
  where both are half up, to magenta, and never go dark.
- **Max**: the higher of the two, per colour component.
- **Multiply**: the value below is scaled by the layer. A **Dimmer wave** set to Multiply over a cue's levels dims
  them by the wave and never lifts them above the cue; at size 0 the cue stays as it is.

The chips show for absolute effects on one value or a colour. A relative effect already adds, and a position path has
no sensible sum, so they have no Blend row. A playback's own dimmer shape takes the place of its level as before; its
blend counts only when it is a layer in the programmer.

Layers go into cues and palettes with their setting and their blend. On a Go, the effects of the old and new cue pair by shape (the
first circle with the first circle), so a circle carries on and a layer that only one cue holds fades in or out. With
tracking, a later cue's adding effect runs on top of a tracked effect, and its replacing one hides it.

Dimmer shapes of several playbacks each act on their own playback's level and mix as intensities do: a **Dimmer
chase** on one playback and a **Sparkle** on another over the same pars show the higher of the two on each par.

**Shape behaviour** (Playback Options, Handle tab, next to *Mask shapes*) is Titan's: **Overlay** (the default) keeps
the playback's shapes running whatever later sets their attributes; **LTP** lets a later change of the same or higher
priority stop them there. Set a list with a circle to LTP and set Pan in the programmer: the fixture stands at that
Pan while its Tilt still circles. The next Go on the list runs the circle again, around the programmer's Pan.

## Step effects

A step effect plays looks you build yourself, one after the other: red, green, blue on the pars, or four places on
stage for the moving heads. Each step holds values or palettes; the effect runs through them like a chase, but as an
effect, so spread, speed, size, layers, cues and effect palettes work on it as on any shape.

1. Select the fixtures and set the first look in the programmer (a colour, a position palette, a level).
2. Tap **Step effect** in the Looks window. It starts recording: the Effects window marks it **REC** and the softkeys
   become **Add step**, **Update step** and **Finish**. While it records it does not run, so you see what you set.
3. Set the next look and press **Add step**. Repeat, up to 32 steps.
4. Press **Finish**: the effect runs. It needs at least two steps.

A step takes the attributes of the active attribute group (all of them when none is chosen). Where the selected
fixtures hold different values on an attribute, the step keeps the first fixture's and says so: use a palette for one
value per fixture, as a position palette that points each head at its own place. A step built from a palette follows
the palette when you change it. An attribute a step does not hold keeps the value of the step before, so a step can
change only the colour.

The Effect editor shows the steps as a strip: a swatch for a colour, a short value, or the palette's name. Tap a step
to select it, then set its:

- **Time**, 1 to 16: how long the step lasts compared with the others. Times 1, 1, 2 give the third step half the cycle.
- **Fade**, 0 to 100 %: how much of its time it moves towards the next step. 0 % snaps, 100 % is always moving.
- **Ease**: **Linear**, **Smooth**, **In** (slow start) or **Out** (slow end).

Drag a step sideways (or use ◂ and ▸ on the selected one) to move it, a vertical swipe or *Remove* in its menu removes it, and **Update step** replaces it
with what the programmer holds now. All of this works while the effect runs and is undone step by step.

**Size** works as for any shape: at 100 % the steps play as recorded, less mixes in the fixture's own value. Set
*Mode* to **Rel** in **More** to play the steps around the fixture's base instead: four positions recorded on stage then
become a figure around wherever a cue points the heads. Colour steps always play as recorded.

## Spreads

Normally every fixture runs an effect at the same size and speed, and only the phase differs between them. A
**spread** lets the size and the speed run from the first fixture to the last: a dimmer wave that is big at the ends of
the truss and small in the middle, or a row of spots circling faster and faster towards the end.

- **Size →** (below the Follows line, 0 to 200 %): the size at the last fixture compared with the first. 25 % makes the
  last fixture's wave a quarter of the first one's; the fixtures in between go step by step from one to the other.
- **Speed →** (below the Follows line, 25 to 400 %): the same for the speed. At 200 % the last fixture runs twice as
  fast as the first. Fixtures at different speeds drift apart by design; **Restart** or a new cue lines them up again.

Both follow the fixture order the spread uses, so **Wings**, **Groups**, **Blocks** and **Flip** shape them as they
shape the phase: 8 pars with wings 2 and Size → 25 % run full at both ends and a quarter in the middle, with Flip the
other way round. The spread strip draws each fixture's dot at its own size.

Two more **Beats** chips, in the Follows list, match the cycle to the effect:

- **Spread**: the wave moves one fixture per beat, whatever the selection. 8 pars at spread 360° take 8 beats; with
  wings 2, 4 beats. Change the selection to 4 pars and the cycle follows. At spread 0 it runs as 1 beat and says so.
- **Steps** (step effects only): a cycle lasts as many beats as the steps' times add up to, so each step of time 1 takes
  one beat.

The effect wheels have Size → and Speed → on their third page.

**Phase** is Titan's *Offset*: put two dimmer waves on the same pars, the second added as a layer at Phase 180°, and
they never peak together. A layer you add in the programmer (see [Layers](#layers)) starts on the clock of the effect
under it when both have the same beats, so the offset holds without a Restart. Give them the same speed from the
start: a layer that first runs at another speed drifts away from the one under it.

## Size masters

A size master shrinks or grows every shape that follows it with one fader. Press **Record**, then **Size Master**: the
master goes on the first empty handle of the page, numbered Size 1 to 4. Its strip shows the size it gives now, for
example `SIZE 1 · 50%`, and 100 % (200 % at *Size scale* 200 %) while you hold its Flash. A shape follows it when you
choose it under *Follows* in the Effect window (busked or recorded into a cue or palette), or all shapes of a playback
through that playback's *Size source*.

At full the shapes have the size they were recorded with, at half half of it, at 0 they stand still at their base.
**Size scale** on its Master tab (100 % or 200 %) lets full go to twice the size. **Flash** on the master lifts it
to full while you hold it. A new size master starts at the level that changes nothing, and the show saves its
level, so opening a show never shrinks the rig's shapes. A shape that follows a size master that does not exist
keeps its own size until you make one with that number. A playback's *Shape size* still applies after the master:
a cue at half on its fader with the master at half runs its circle at a quarter.

## Pixel effects

Every other shape runs through the fixtures in their order. A **pixel effect** runs over the rig by where it hangs: it
draws a picture over the plan and gives each fixture the colour or level of the picture at its place. A rainbow that
wipes across the stage, ripples from the middle, a radar sweep, text that scrolls over a wall of LED bars, or an image
you import. It needs the fixtures placed on the plan (see the Plan view); a fixture with cells, such as an LED bar,
takes part as its cells, each at its own place.

Start one from the **Pixel** group in the Looks window: *Rainbow wipe*, *Ripple*, *Radar*, *Plasma* and *Split*. They
are offered once two or more of the selected fixtures have a place. A fixture without a place stays at its base, and
the Effect window says how many: "3 fixtures have no place on the plan".

The Effect window of a pixel effect shows:

- **Source**: the picture. *Linear* (bands across the stage), *Radial* (rings from the centre), *Sweep* (turning around
  the centre), *Noise* (a smooth drifting pattern: plasma, water, fire with the right colours), *Text* (type it; letters,
  digits and common signs in a 5×7 font, scrolling across) and *Image* (pick one of the show's images, or **Import…** a
  PNG or JPEG of at most 4 MB; it is stored in the show at most 256 × 256 pixels).
- **Output**: *Colour*, *Dimmer* or *Both*. Colour sets each fixture's colour, Dimmer its level by the picture's
  brightness. Fixtures without colour mixing get Dimmer by default.
- **Speed**, **Size** and **Angle** on top, as for any shape, with Angle in place of Spread. One cycle moves the picture
  by one band, one turn, one text or one image.
- **Angle** turns the picture (0–360°). **Zoom** scales it (10–1000 %) and **Repeat** (1–16) puts the bands, rings or
  image that many times over the rig.
- The colours the picture runs through, as for a colour mix.
- A small canvas with a dot for each fixture or cell where it lies in the picture. Drag on it to move the **centre** that
  rings and sweeps turn around and that zoom scales from.

On the effect wheels a pixel effect shows **Size, Speed, Angle, Zoom** on the first page and **Repeat, Crossfade**,
**Top** (only with a Dimmer or Both output) and **Beats** on the next; it has no spread, phase or wings. Angle turns
endlessly in steps of 15°: past 345° it goes on at 0°. Zoom moves in steps of 10 %, Repeat by one, Crossfade by 5 %.
A pixel effect can be a layer with a blend too: a *Ripple* set to **Add** over a blue wash lays its rings over the
blue instead of hiding it.

The picture always fills the box around the placed fixtures, so the same effect palette fits a row of four pars or a
grid of bars: record a pixel effect into a palette and apply it to fixtures placed anywhere else. The Plan view shows
the effect live, each cell of a bar in its own colour.

The cells of a bar lie in a line through the bar's place, 10 cm apart by default. The Patch table's **Pitch** column
(right of **Rot**) shows the distance in metres, empty for a fixture without cells; select the bar and type the real
distance in **Pitch** in the Selected panel. **Rot** turns the line.

## Effect palettes

Recording a palette while an effect runs in its attribute groups stores the effect too, without
the fixtures. Applying the palette later runs the effect on whatever is selected. "Circle around
the pulpit" is a position palette with a circle in it. A palette with only an effect shows the
look's drawing in the pool. A cue that uses an effect palette follows it: change the palette and
every cue that uses it changes.
