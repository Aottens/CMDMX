# Module spec: ipc (IPC)

Owner: `cmdmx-daemon` (server) and `subprojects/app` (client). Status: IPC-70 (Unfold) **approved by owner 2026-12-03 (P1-46, every recommendation accepted)**, its `unfold.page` approved by owner 2026-12-04 (UNF-03); **IPC-01..09 approved by owner 2026-10-17 (VS1-05); IPC-10..17 approved by owner 2026-10-17 (VS2-07); IPC-14 amended and IPC-18..19 approved by owner 2026-10-17 (VS2-14); IPC-35..39 approved by owner 2026-10-23 (P1-14); IPC-41 approved by owner 2026-10-25 (P1-06); IPC-42 approved by owner 2026-10-25 (P1-13); IPC-43 approved by owner 2026-10-25 (P1-20); IPC-44 and the IPC-08 amendment approved by owner 2026-10-25 (VS1-08); IPC-45 approved by owner 2026-10-27 (P1-12); IPC-14 amended 2026-10-28 (VS2-47); IPC-47 approved by owner 2026-10-28 (P1-23); IPC-14 amended 2026-10-29 (FXB-08)**; **IPC-48 (selection orders, P2-02) approved by owner 2026-10-29**; IPC-63..66 approved by owner 2026-11-15 (IDEA-35 batch J, P1-43). References: ADR-002 (engine as separate process), DECISIONS 2026-10-17 (WebSocket), RFC 6455.

## Purpose
The app (and later remotes, IDEA-06) sees engine state and sends commands over one versioned JSON contract. The daemon owns all state; a client only renders what the daemon reports. No client can ever slow down or stop the tick.

## Definitions
- **Client:** any WebSocket connection to the daemon (the app now; browser/iPad remotes later).
- **Snapshot:** full state a client needs to render, sent once on connect.
- **Delta:** one changed piece of state, sent to every client.

## Command shapes
The arguments of commands whose criteria describe them in prose. `cmdmx-mcp` builds the assistant's list (AST-03) from
this file and the specs it names (`control-surfaces.md` too): the first `name {args}` it finds counts. A new command
without one fails `ast_03_…`. `?` marks an optional field. No behaviour is specified here.
- `grand_master.set {level}`: the Grand Master, 0 to 1 (IPC-04).
- `undo`: one step back in the show's edits (UNDO-01).
- `redo`: puts back the edit undone last (UNDO-01).
- `show.list`: the shows in the folder (SHW-15).
- `show.report`: writes the show report as a file (IPC-45).
- `palette.move {number | numbers, to: {window, handle}, layout?: "retain"|"bunch", swap?}`: palettes to other handles (PAL-27, IPC-61).
- `playback.move {id | ids, to: {page, slot}, layout?: "retain"|"bunch", swap?}`: playbacks to other handles (PBK-36, IPC-61).
- `playback.release {id? | scope?: "all"|"page"|"other_pages", page?}`: releases one playback, without `id` the connected list; with `scope` all of them or by `page` (PBK-22, PBK-52).
- `playback.options {id, priority?: "Low"|"Normal"|"High"|"Programmer"|"VeryHigh", fader_mode?: 0|1|2, kill_point?: "FadeOutComplete"|"FaderAtZero", release_mask?: [groups]|null, release_time?: seconds|null, paging?: "Unlocked"|"Locked"|"TransparentLock", group?: 1..99|null, kind?: "Cues"|"Chase", shape_size?: "Fader"|"Fixed"|"HtpFader", shape_speed?: "Fixed"|"Fader"|"Fader200", shape_speed_source?: "Entry"|"Free"|{"Bpm":n}|{"Rate":n}, shape_size_source?: "Entry"|{"Size":n}, shape_behaviour?: "Overlay"|"Ltp", mask_shapes?: [groups], list?: {tracking?, fader?: "KillWithOff"|"KillAtZero", fire_first_cue?, loop?: "StopOnFinal"|"Loop", move_in_dark?: "Off"|"Early"|"Late", mid_delay?, mid_fade?}, chase?: {bpm?, crossfade?, direction?: "Forward"|"Backward"|"Bounce"|"Random", loop?: "StopOnFinal"|"Loop"|"Release", speed_source?: "Free"|{"Bpm":n}|{"Rate":n}}, master?: {number?, bpm?, multiplier?, fader?: "None"|"Bpm"|"Multiplier", fader_max?, rate_scale?, size_scale?, mode?: "Scale"|"Htp"|"Limit"|"TakeOver", scale?, enabled?}}`: how a playback behaves; `list`, `chase` and `master` only on that kind (PBK-36, CUE-41).
- `playback.times {id, delay?, fade_in?, fade_out?: seconds|null, delay_out?: seconds|null, overlap?}`: the times of a single look; `null` is As In (PBK-36, IPC-55).
- `cue.move {id, cues: [numbers], to: number|"end", target?: playback id}`: a block of cues to another place or list (CUE-69).
- `image.rename {id, name}`: an image's name (FX-86).
- `image.remove {id}`: refused while an effect uses it (FX-86).
- `zone.rename {zone, name}`: a zone's name (ZON-01).
- `zone.delete {zone}`: takes the zone away (ZON-01).
- `zone.include {zone, fixtures: [ids]}`: takes back fixtures left out of the zone (ZON-02).
- `zone.layer_remove {zone, layer}`: takes a layer out of a zone (ZON-04).
- `zone.layer_move {zone, layer, to}`: another place in the zone's stack of layers (ZON-04).
- `media.import {path | paths, timeline?: id}`: copies videos and sounds on this Mac into the media; with `timeline` the first sound becomes its song (ZON-12, TML-15).
- `media.rename {media, name}`: a media entry's name (ZON-12).
- `timeline.create {page?, slot?, name?}`: an empty timeline of 3 minutes on that handle (`page` and `slot` together) or the first free one; its times are in ms (TML-35).
- `timeline.set {id, length?, song?: id of a sound in the media|null, grid?: {bpm, first_beat}|null, at_end?: "Hold"|"Release"|"Loop"}`: a timeline's length, song, beat grid and what it does at its end (TML-35).
- `timeline.put {id, items: [{playback, id?, start, points: [[ms, level], …]} | {playback, id?, time, cue?}]}`: fader clips (points from the clip's start, level 0 to 1) and cue events; no `cue` is off, an `id` replaces that item (TML-35).
- `timeline.move {id, items: [ids], by: ms}`: clips and events earlier or later (TML-35).
- `timeline.remove {id, items: [ids]}`: takes clips and events away (TML-35).
- `timeline.track {id, playback, on}`: adds a playback's track, or takes it away with all on it (TML-35).
- `timeline.markers {id, markers: [{time, name}]}`: the whole list of markers (TML-35).
- `timeline.play {id}`: plays from where it stands and releases a timeline that was running (TML-06, 11).
- `timeline.pause {id}`: holds the position; what is on stage stays (TML-06).
- `timeline.stop {id}`: pauses; on a paused timeline back to the start, the lights as they are. `playback.release` ends it (TML-06).
- `timeline.seek {id, to: ms}`: jumps to a time (TML-35).
- `timeline.mute {id, playback, on}`: keeps one track from playing (TML-35).
- `control.deck {device, brightness?: 0..100, page?}`: a deck's brightness or the page it shows (CTL-67).
- `control.binding {mapping, input, action?, …options}`: adds or edits what one input of a surface does (CTL-40).
- `control.mapping_delete {name}`: deletes a user mapping, not a shipped profile (CTL-40).

## Acceptance criteria

### Transport
- **IPC-01** The daemon listens for WebSocket connections on `127.0.0.1:7319` (loopback only); `--ipc-port <n>` changes the port. Several clients may be connected at once.
- **IPC-02** A WebSocket handshake that carries an `Origin` header is refused. Browsers always send one, so a web page on the Mac cannot drive the lights; the native app sends none. Browser remotes come with authentication later (IDEA-06).

### Messages (JSON text frames, every message has `"v"`: 0 until IPC-42, 1 since; the examples below keep the `0` they were written with)
- **IPC-03** On connect the client first receives a snapshot:
  `{"v":0,"type":"snapshot","faders_per_page":8,"grand_master":1.0,"playbacks":[{"id":1,"level":0.0,"active":false}]}`. `playbacks` lists every playback in the engine, sorted by id; `active` means the playback is in the merge.
- **IPC-04** Commands from a client:
  `{"v":0,"cmd":"fader.set","playback":1,"level":0.5}` and `{"v":0,"cmd":"grand_master.set","level":0.8}`. Levels are clamped to 0.0..1.0. A command takes effect in the frame of the next tick.
- **IPC-05** Deltas to every client, at most one per changed item per tick, only when the value changed:
  `{"v":0,"type":"playback","id":1,"level":0.5,"active":true}`, `{"v":0,"type":"grand_master","level":0.8}`. A change made by one client therefore reaches all clients, including the sender (its optimistic local value is replaced by the engine's).
- **IPC-06** Errors: invalid JSON, an unknown `cmd`, missing fields, or `"v"` other than 0 → `{"v":0,"type":"error","message":"…"}` to that client only; the connection stays open. An engine refusal (e.g. unknown playback) → `{"v":0,"type":"warning","message":"…"}` to every client (engine warnings are shared state).

- **IPC-41** Versioning (P1-06). `v` is one integer for the whole contract. It goes up only on a
  change an older peer would misread: a key removed or renamed, a value's type, unit or meaning
  changed, a command that changes shape. A new message type, command or key does not raise it
  (the app ignores types and keys it does not know; the daemon answers an unknown `cmd` with an
  `error`, IPC-06). A daemon speaks exactly one version and the app speaks exactly one; there is
  no negotiation. When they differ:
  - The app checks `v` of the snapshot (it always arrives first, IPC-03, so the app notices in
    both directions). On another version it closes the connection, renders nothing from it and
    sends nothing, and shows in place of the offline banner (UI-06): "Engine speaks protocol
    v<n>, this app speaks v<m>: install the app and engine from the same release." It then
    retries as when offline (IPC-08), so a restarted engine of the right version is picked up.
  - The daemon answers a command with another `v` with an `error` to that client only, naming
    both versions ("protocol v<n> not supported, this engine speaks v<m>"); the connection
    stays open (IPC-06). This is the backstop for other clients (remotes, scripts).
  - Either way the tick, DMX output, the show and every other client carry on untouched.

### Isolation (show-proof)
- **IPC-07** Each client runs on its own thread. The tick never waits on a client: commands reach the tick through a non-blocking channel drained at the start of each tick; messages to a client go through a bounded queue of 64 places, where all messages of one tick's changes take one place together (owner, 2026-12-22, #607). A client whose queue is full is disconnected (it resyncs from a fresh snapshot when it reconnects). A panic in a client thread is caught and closes only that client.
- **IPC-44** Losing a client changes nothing but that connection (VS1-08, ADR-002; approved by owner 2026-10-25).
  When a client disappears without a close handshake (the app killed with `kill -9`, its TCP
  connection reset or closed mid-message), every enabled node keeps sending one frame per tick
  (OUT-03/06) with the same values: no frame is skipped (the Art-Net sequence runs on without a
  gap), and fader levels, running cues and programmer values hold. The daemon logs at most one
  line for it. A client that connects afterwards gets a snapshot (IPC-03) that shows that live
  state: playback levels and states, each cue list's current cue, and the programmer. Tested on
  the real binary with an Art-Net node to `127.0.0.1`; the app side is IPC-08 and the manual run.

### App behaviour (verified by `swift build` + `tests/manual/app-ipc.md`; no Swift test target)
- **IPC-08** The app connects to `ws://127.0.0.1:7319` on launch. While not connected it shows the "engine offline" banner and retries every second; on (re)connect it rebuilds its state from the snapshot.
  *(Amended 2026-10-25, VS1-08, approved by owner:)* `--ipc-port <n>` on the app's command line
  (`open CMDMX.app --args --ipc-port 7400`) points it at another port, as the daemon's
  IPC-01, so a test daemon runs beside the real one; default 7319. A value that is not a port
  number is ignored with a line on stderr (the app uses 7319).
- **IPC-09** Moving an on-screen fader sends `fader.set` (slot n → playback n for now; paging is VS1-06) and the grand master sends `grand_master.set`; the displayed levels follow the deltas. To make this testable the daemon's demo show has one dimmer per fader (playback n → channel n of universe 1), and the breathing demo on playback 1 only runs with `--demo` (so it does not fight the app's fader).

### Programmer (VS2-07; behaviour in `programmer.md`)
- **IPC-10** The snapshot gains three keys: `"fixtures":[{"id":101,"profile":"wash"}]` (every patched
  fixture, sorted by id), `"groups":[{"id":2,"fixtures":[101,102,103,104]}]` (sorted by id, members
  in group order) and `"programmer":{…}` (IPC-11).
- **IPC-11** The programmer state object:
  `{"selection":[203,201],"targets":[203],"active_group":"P","attribute_groups":[{"group":"I","available":true,"has_values":false},…],"wheels":[{"attribute":"Pan","value":0.5,"touched":true,"sixteen_bit":true}],"in_programmer":[201,203],"colour_model":"Hsi"}`.
  `attribute_groups` has eight entries in I P C G B E S FX order: `available` = some target has an
  attribute in that group, `has_values` = some target has a programmer value in it. `wheels` is
  the wheel layout (PRG-17) with, per attribute, the value of the first target that has it
  (programmer value if touched, else the current output, PRG-20), whether that value is
  touched, and whether that attribute is 16-bit in its profile (has a fine channel). `in_programmer` lists fixtures with programmer values, sorted. `colour_model` (`Hsi`/`Rgb`/`Cmy`, PRG-30) says which wheels Colour shows as (added with VS2-06; Hue and Saturation values are 0.0–1.0, Hue as a fraction of 360°).
- **IPC-12** Deltas: `{"v":0,"type":"programmer",…IPC-11 fields}` to every client after a tick in
  which any of those fields changed, and `{"v":0,"type":"groups","groups":[…]}` after a tick in
  which a group was recorded. At most one of each per tick.
- **IPC-13** Commands, each mapped 1:1 onto the engine (refusals are warnings, IPC-06):
  `programmer.select {"fixture":201}` (PRG-01) · `programmer.select_group {"group":3}` (PRG-02) ·
  `programmer.step {"direction":1}` / `-1` (Fix ±1, PRG-04/05) · `programmer.pattern {"stages":2}`
  (PRG-05) · `programmer.all` (PRG-06) · `programmer.clear` (PRG-29; options IPC-32) ·
  `programmer.deselect` (PLN-34) ·
  `programmer.attribute_group {"group":"P"}` (PRG-18) ·
  `programmer.wheel {"attribute":"Pan","steps":-3,"resolution":"Fine"}` (PRG-19..21; integer
  steps, `resolution` Normal/Fine/Coarse, default Normal) ·
  `programmer.command {"tokens":["201","Thro","205","Enter"]}` (PRG-08..11) ·
  `group.record {"group":3}` (PRG-07) · `group.delete`, `group.copy`, `group.move`, `group.legend`
  (PRG-93). Missing or ill-typed fields → `error` to the sender.
- **IPC-14** Demo show: after the eight demo dimmers (fixtures 1–8 on channels 1–8, IPC-09 unchanged)
  the daemon patches the church rig on universe 1, each fixture right after the previous one:
  washes 101–104 (Dimmer, Pan 16-bit, Tilt, Zoom, R, G, B, White; 9 channels from 9), RGBW pars
  201–208 (Dimmer, R, G, B, White; 5 channels from 45), RGB+Lime pars 211–216 (R, G, B, Lime,
  virtual dimmer; 4 channels from 85), RGB pars 221–226 (Showtec LED Par 56 "6 Channel": R, G, B,
  Mode, Speed, Strobe, virtual dimmer; from 109) and front spots 301–306 as one-channel dimmers
  (145–150); and records groups 1 All church fixtures, 2 Washes, 3 Pars (201–208, 211–216,
  221–226), 4 Front spots. White and Lime are emitters (LIB-17).
  *Amended 2026-10-28 (VS2-47):* every Demo profile is patched under its own
  `<manufacturer>/<model>` key (`Demo/Dimmer` for 1–8 and 301–306, `Demo/Wash`, `Demo/RGBW Par`,
  `Demo/RGB+Lime Par`, `Showtec/LED Par 56 6 Channel`), the key `profile.save` installs under
  (IPC-38), so Patch › Edit profile… opens a Demo fixture's type (IPC-37) and its Save changes
  every fixture of that type. A Demo show saved before this keeps its old short keys.
  *Amended 2026-10-29 (FXB-08):* the `Demo/Wash` Pan and Tilt default to 0.5 (LIB-03), so the
  washes start pointing at the centre and a `Circle` or `Eight` after Clear runs around it
  (FX-05) instead of around (0, 0). A Demo show saved before this embeds the old profile
  (SHW-05) and keeps defaults 0; Patch › Edit profile… sets them.

- **IPC-18** `programmer.colour_model {"model":"Rgb"}` (`Hsi`, `Rgb`, `Cmy`) sets the colour model
  (PRG-30); the change reaches every client as a `programmer` delta (IPC-12). Another model name
  or a missing field → `error` to the sender.

- **IPC-46** Colour temperature and auto-mix (IDEA-32, PRG-63..66, ENG-20..23; approved
  by owner 2026-10-28). `programmer.colour_model` (IPC-18) also takes `Kelvin`. The `colour` object
  (IPC-22) gains `"kelvin"`: the PRG-64 reading in K (rounded to 10) or `null` for black. A Kelvin
  `wheels` entry carries that value as its 0.0–1.0 wheel value (PRG-64). `programmer.ct_step
  {"step":"cto_half"}` (`cto_full`, `cto_half`, `cto_quarter`, `cto_eighth` and the same for
  `ctb_`) applies PRG-66 to the targets; another step name or no targets with Colour → `warning`.
  An emitter's `wheels` entry gains `"auto":true` when at least one target with that emitter
  auto-mixes it (ENG-21); absent otherwise. The profile JSON carries `automix` and `output` as
  LIB-36/38 (IPC-37, 38 unchanged). For the profile editor (LIB-39), `profile.emitter
  {"name":"Warm White","cie":[0.4366,0.4042]}` (`cie` optional, two numbers) answers the asking
  client only, without the tick: `{"v":0,"type":"profile.emitter","name":"Warm White","cie":[…]|null,
  "default_cie":[…]|null,"status":"auto"|"no_colour"|"outside_gamut"}` — `default_cie` is LIB-37's
  default for the name, `status` whether an emitter at `cie` can auto-mix (ENG-20). So the
  defaults and the gamut check stay in the engine (amended 2026-10-28, VS2-46).
- **IPC-47** Gel numbers (IDEA-02, PRG-67..70; approved by owner 2026-10-28).
  `programmer.gel {"range":"Lee","number":201}` applies PRG-68 to the targets, with its warnings;
  another range, or a number that is not a non-negative integer → `error` to the sender. The
  `colour` object (IPC-22) gains `"gel":{"range":"Lee","number":201,"name":"Full C.T. Blue"}`, the
  PRG-69 reading, or `null`. `library.gels {"range":"Lee"}` answers the asking client only,
  without the tick: `{"v":0,"type":"library.gels","range":"Lee","gels":[{"number":201,
  "name":"Full C.T. Blue","r":…,"g":…,"b":…}]}`, sorted by number, `r g b` the gel's colour as
  sRGB 0.0–1.0 for drawing (as IPC-22), so the app computes no colour. The command line takes the
  token `Lee` (PRG-68).

### App programmer workspace (verified by `swift build` + `tests/manual/app-programmer.md`)
- **IPC-15** The palette placeholder above the faders becomes two windows. Fixtures: one button per
  fixture (number and profile); selected = blue with its selection-order number, target = bold
  outline, in programmer = red top strip. Groups: one button per group (number and fixture
  count); a tap sends `programmer.select_group`; a Record button arms, and the next group tap
  (empty or used) sends `group.record`. Every state shown comes from IPC-10..12.
- **IPC-16** An attribute bar between the windows and the faders: eight tabs I P C G B E S FX
  (active, available, has values; unavailable tabs disabled) sending
  `programmer.attribute_group`; one wheel per `wheels` entry with name and value in %, red when
  touched, with one decimal on a `sixteen_bit` wheel once a Fine step was sent on it (owner,
  VS2-07 run); dragging it vertically (1 step per 4 pt) or scrolling (1 step per tick) sends
  `programmer.wheel`, with Option = Fine and Shift = Coarse; buttons Fix −1, Fix +1, Odd/Even
  (pattern 2), All and Clear (Clear red while the selection or programmer is non-empty).
- **IPC-17** A command line in the attribute bar: one text field; Return sends its words plus
  `"Enter"` as `programmer.command` and empties the field. Next to it a message line shows the
  latest `warning`, `error` or `notice` (IPC-49) until the next command is sent. While the field has focus, keys
  never trigger anything else.
- **IPC-19** On the C tab the attribute bar shows three buttons HSI, RGB and CMY (and Kelvin, UI-31), the one in
  `colour_model` highlighted; a click sends `programmer.colour_model`. The Hue wheel shows its
  value in degrees (`value × 360`, no decimals); every other wheel stays in %.

### Patch (VS2-12)
The patch messages (snapshot `fixtures` entries, `fixtures` delta, `patch.*` commands) and the
Patch screen are specified in `patch.md` PAT-09 and PAT-10; IPC-10's `fixtures` entries grow to
the PAT-09 shape.

- **IPC-40** Range forms (P1-15, PAT-19..24; approved by owner 2026-10-24): `patch.move`, `patch.renumber`,
  `patch.name` and `patch.change_mode` take either `id` (one fixture, as today) or `ids` (a range);
  both or neither → `error` (IPC-06). `{"v":0,"cmd":"patch.move","ids":[3,4,5],"universe":2,"address":101}`,
  `{"v":0,"cmd":"patch.renumber","ids":[3,4,5],"number":1301}`,
  `{"v":0,"cmd":"patch.name","ids":[3,4,5],"name":"Par 1"}`,
  `{"v":0,"cmd":"patch.change_mode","ids":[3,4,5],"mode":"7 Channel"}`. `patch.remove {ids}` is
  unchanged. Class edit, one undo step each (UNDO-04); a refusal is one `warning` and no
  `fixtures` delta; an accepted command sends one `fixtures` delta (PAT-09).

- **IPC-42** Cells (P1-13, PRG-46..55; approved by owner 2026-10-25). A selection item on the wire is
  an integer for a whole fixture (`901`, as today) or a string `"<fixture>.<cell>"` for a cell
  (`"901.2"`). `selection`, `sub_selection` and group contents (IPC-11/12) are lists of items;
  `contents` entries' `fixture`, `cue.view` fixtures and `located` keys may be `"901.2"` (the
  sub-selection is the `targets` key of IPC-11); each `fixtures` entry gains `cells` (count,
  0 for none), and `in_programmer` entries become items. `programmer.select {"fixture":901,"cell":2}`
  selects a cell (`cell` optional). A list that holds a string is a type change an older app would
  misread, so `v` goes up to 1 with this criterion (IPC-41).
  Amendment (VS2-34, approved by owner 2026-10-26): a `fixtures` entry with cells also carries `cell_attributes`,
  attribute name to group over all its cells (the virtual cell Dimmer, Colour, the cells' own
  attributes), as `attributes` does for the fixture (IPC-21); absent for a fixture without cells.
  A new key, so `v` stays 1 (IPC-41).
  Amendment (VS2-37, approved by owner 2026-10-26): `cue.remove`'s `fixture` takes an
  item, `201` or `"901.2"` (CUE-54); a string that is not an item (`"901.0"`, `"x"`) → `error` to the
  sender. An integer still means the whole fixture, so `v` stays 1 (IPC-41).

- **IPC-43** Fan (P1-20, PRG-56..62; approved by owner 2026-10-25). `programmer.fan {}` toggles Fan
  (off → on with the last curve, on → off); `programmer.fan {"curve":"Wings"}` (`Line`, `Mirror`,
  `Wings`, `Arrow`) turns it on with that curve; `programmer.fan {"curve":null}` turns it off. An
  unknown curve → `error` to the sender. The `programmer` snapshot and delta (IPC-11/12) gain
  `"fan":null|"Line"|…` and `"fan_curve":"Line"`. `programmer.wheel` is unchanged: the engine fans.
  New optional fields an older app ignores: `v` stays (IPC-41).
### Library browsing and the profile editor (P1-14; behaviour in `fixture-library.md` LIB-19..27, approved 2026-10-23)
- **IPC-35** `library.manufacturers {"query":"phantom"}` (`query` optional) → to the asking client
  only `{"v":0,"type":"library.manufacturers","query":"phantom","items":[{"name":"Showtec","models":3}]}`
  (LIB-20). Answered in the client thread like `library.search` (class neutral, UNDO-04); while
  the library is loading, the LIB-14 error.
- **IPC-36** `library.models {"manufacturer":"Showtec","query":"phantom"}` (both optional, at
  least one) → to the asking client only `{"v":0,"type":"library.models","manufacturer":"Showtec",
  "query":"phantom","items":[{"manufacturer":"Showtec","model":"Phantom 25 LED Spot","modes":[{"name":"11 Channel","channels":11}],"source":"user"}],"truncated":false}`
  (LIB-19, LIB-21). Neither field → error (IPC-06). The reply echoes `manufacturer` and `query`
  so the app drops answers to an older query (LIB-22). Neutral, client thread.
- **IPC-37** `patch.profile {"profile":"Showtec/Phantom 25 LED Spot"}` → the show's own copy of
  that profile, to the asking client only: `{"v":0,"type":"patch.profile","profile_key":"Showtec/Phantom 25 LED Spot","profile":{…}}`.
  Answered by the tick like `cue.view` (IPC-24: put on that client's queue without waiting);
  a key the show does not carry → error to the asking client. Neutral.
- **IPC-38** `profile.save {"profile":{…}}` (LIB-25): class edit, one undo step labelled "Edit
  profile <model>". The tick checks and installs it in the show (a refusal is a `warning`,
  IPC-06, and nothing is written); the user profile file is then written off the tick, like the
  autosave, and the asking client gets `{"v":0,"type":"library.saved","manufacturer","model","fixtures":4}`
  (`fixtures`: patched fixtures now using it; 0 when the show does not carry it). The library
  index takes the new entry, so a later `library.*` shows it as `"source":"user"`.
  `library.save_profile` (LIB-14) stays: it writes the file only.
- **IPC-39** `programmer.set {"attribute":"Pan","value":0.5}` sets that attribute to an absolute
  level (0.0–1.0) on every selected fixture that has it, as a touched programmer value (like a
  wheel move, PRG-19); class edit, coalesced with other `programmer.set` of the same attribute
  like a wheel (UNDO-05). A value outside 0.0–1.0, or an attribute none of the selected fixtures
  has, is a `warning`. `Colour` is refused here (`programmer.colour` sets it).
- **IPC-45** `library.import_gdtf {"path":"/Users/…/Robe@Robin Esprite@….gdtf"}` (LIB-34; approved
  by owner 2026-10-27, P1-12): the daemon reads and imports the file off the tick and answers the asking
  client only `{"v":1,"type":"library.imported","manufacturer","model","modes":[{"name","channels"}],"replaced":false,"report":{"channels":[…],"warnings":[…]}}`
  (report as LIB-14). A missing or unreadable file, one over 100 MB, or a failed import (LIB-33)
  → error (IPC-06), nothing saved. Class neutral (it changes the library, not the show; UNDO-04).
  A new message type, so `v` stays 1 (IPC-41).

### Show file (SHW-b)
The show messages (snapshot `show`, `show` delta, `show.list/new/open/save_as/save_copy/rename/delete/report`) are specified in
`showfile.md` SHW-15, with `show.new {keep: "patch"|"looks"}` (SHW-19, SHW-20), `show.save_copy {name}` (SHW-21:
written by the saver thread, no switch, no snapshot), `show.open {name, output: "keep"}` (SHW-24) and `show.rename
{name, to}`, `show.delete {name}` and the `dir` of `show.list` (SHW-22: checked on the client thread, done on the tick;
the open show is renamed by the saver thread, after any write it still has for the old name; every client gets the new
`show.list` when a file has moved). SHW-23: the saver thread checks the open show's file (size and modified time) before
each autosave and keeps a file changed outside aside; a `show.open` of the open show's own name is read on the client
thread only when its file changed outside, and reaches the tick with the name that keeps the running show. SHW-25:
`show.report` (no fields) is rendered on the tick from the show as it is now and written on a thread of its own to
`<shows folder>/Reports/<name> <yyyy-mm-dd hhmm>.html`; the asking client alone gets `{"type": "show.report", "path":
"<absolute path>"}`, a failed write is the `warning` "Cannot write the report: …" (IPC-06). Class neutral; the lock does
not refuse it (IPC-50), as it changes nothing. SHW-49: `show.export_mvr {path}` is built the same way and answers `{"type": "show.export_mvr", "path"}` to the asking client; a failed write is the `warning` "Cannot write the MVR: …". A new message type, so `v` stays 1 (IPC-41). Wire details (SHW-b, within the approved criterion): `show.list` is
answered by the client thread like `library.*`, with the media folder as `media_dir` (MED-09); `modified` is the file's modification time as
ISO-8601 UTC; names are checked (SHW-09) and an Open is read from disk in the client thread, so
the tick never waits on a show file; a switch (new, open, save as) reaches the tick as one event,
which flushes the current show (SHW-11), installs the new one and sends every client a snapshot.
Merge from another show (SHW-27..31, wire details within the approved criteria): `show.merge.read {name}` and
`show.merge {name, map, groups, palettes, playbacks, dry_run}` read the other show's file on the client thread (an
autosave `.tmp` beside it is neither read nor touched; nothing is written) and reach the tick as one event with the
show in memory. `map` keys are the other show's fixture numbers as strings, values the open show's number or `null`;
it holds only the changed lines, the rest is the proposal. `groups` and `palettes` are numbers, `playbacks` home
handles `{page, slot}`; each defaults to empty and a request with nothing in it is refused. `show.merge.contents` and
`show.merge.plan` go to the asking client only; `from` and `to` in `placed` are a number (`"7"`) or a handle
(`"1.2"`); a palette or group linked to an identical one is not in `placed`; `left_out.fixtures` are the other
show's numbers of unmapped fixtures something taken referred to, and `values` counts the values, group items and
effect members left out. A real merge is an edit (one undo step "Merge from <name>"), so the deltas and the autosave
follow as for any edit, and every client gets the `notice` of SHW-31. The lock refuses `show.merge`, a dry run
included, on the client thread like the other show requests; `show.merge.read` passes. A merged group master arrives at
the level where it changes nothing (GRM-05). A speed master whose number the open show already uses does not fit
(SHW-29). New message types and commands, so `v` stays 1 (IPC-41).
MVR import (PAT-53): `patch.import_mvr.read {path}` reads the file on the client thread (at most 500 MB; an error names
the file) and answers the asking client only with `patch.import_mvr.plan {fixtures, profiles, stage}`; it changes nothing
and passes the lock. `patch.import_mvr {path, offset?: {x, y, z}, skip?: [uuid]}` is a patch edit (one undo step
"Import MVR", a `notice`; the lock refuses it, IPC-50); a refusal is a `warning` naming the first clash. The new profiles
and the stage copy are written off the tick after the patch. Both refuse a network client ("Do this on <Mac 1>").

### Pages (VS1-06)
The `page` object in the snapshot, the `page` delta and `page.set` are specified in
`playbacks.md` PBK-03 (approved by the owner 2026-10-18).

### Main screen (UX-02)
IPC-20..23 (output health, programmer contents, the first target's colour, absolute hue and
saturation for the colour picker) are specified in `ui.md`, approved by the owner 2026-10-17.

## Out of scope (this version)
Remote access over the LAN with a password (IDEA-06); a daemon or app that speaks more than one version (IPC-41); command acknowledgements (the result of a command is its delta, or a `warning`/`error`); binary encoding. Everything listed here before is now in: pages, playbacks, palettes, cue lists, group masters, Locate/Highlight/Off/Rem Dim/Clear, undo, output nodes, patch, library, show file, the main screen and its colour picker and keypad each have their own section in this file.

### Playbacks (VS2-22; behaviour in `playbacks.md`)
The playback messages are specified in `playbacks.md` as PBK-35 (snapshot `playbacks` entries
with handle, legend, icons, halo, `state`, Flash/Latch, options and times; the small `playback`
delta for live changes and the whole-list `playbacks` delta for stored ones; `pages`, `dbo`,
`playback_settings` with their deltas) and PBK-36 (the `playback.*`, `page.legend`, `dbo.set`
and `settings.playback` commands). IPC-03's `active` is replaced by `state`.

### Palettes (VS2-19; behaviour in `palettes.md`)
The palette messages are specified in `palettes.md` as PAL-25 (snapshot `palettes` and the
`palettes` delta), PAL-26 (programmer state: `palettes {in_use, relevant}` by palette id, a
`palette` id or `null` per wheel, a `palettes` map per contents entry) and PAL-27 (the
`palette.*` and `settings.palette` commands). Commands name palettes by number; state names
them by id, and the snapshot entries carry both.

### Cue lists, chases and speed masters (VS3-05; behaviour in `cuelists.md`)
The cue-list messages are specified in `cuelists.md` as CUE-40 (snapshot `playbacks` entries with
`kind`, `cues`, `list`, `chase`, `master` and live `cue`; `bpm` in the small `playback` delta;
`connected` in the snapshot with its delta; the CUE-38 settings in `playback_settings`), CUE-41
(the `cuelist.*`, `playback.button/tap/bpm`, `cue.*`, `master.record` commands and the new
`playback.record`, `playback.options` and `settings.playback` fields) and CUE-54 (`cue.view`,
`cue.remove`). Wire details (VS3-05, within the approved criteria; IPC-24..27 approved by owner 2026-10-21):
- **IPC-24** `cue.view` is answered by the tick, because the cue state lives in the engine: the
  client thread hands the request to the tick together with its own outgoing queue, and the tick
  puts the answer on that queue only, without waiting (IPC-07: a full queue drops the answer;
  the client asks again after the next `playbacks` delta). A refused view (unknown playback or
  cue) is a `warning` to every client, as other refusals (IPC-06). Each value is
  `{"value":…,"from":3.0}` with `value` a level 0.0–1.0 or sRGB `{"r","g","b"}` as in `contents`
  (IPC-21), plus `"palette":<id>` when it is a palette reference (as PAL-26).
- **IPC-25** `playback.tap` and `playback.button` are stamped with the time the client thread
  received them, on the tick's clock (seconds since the daemon started), and carry that time to
  the engine (CUE-33: a tap is never rounded to the tick).
- **IPC-26** `master.record {page, slot, kind, number?}`: without `number` the master gets the
  lowest free number of its kind (refused when there is none, as a copy, CUE-37), so the app
  never chooses numbers itself.
- **IPC-27** `playback.record` `mode` takes `Replace`, `Merge`, `Update` (PBK-36), `Append` and
  `Insert` (CUE-03, 05); `cue` is a number (CUE-04, not together with `Append`/`Insert`) and
  `update_mode` one of `Forwards`, `CueOnly`, `Backwards`, `Both` (CUE-52). `playback.options`
  takes `shape_size` (`Fader`, `Fixed` or `HtpFader`, FX-46), `mask_shapes` (an array of
  attribute groups, FX-48) and `kind` (`Cues`/`Chase`), and
  `list`, `chase` and `master` as objects whose fields are each optional: a missing field keeps
  its stored value, and the merged whole is checked as CUE-29/35 say before anything changes.
- **IPC-28** Entry shape (VS3-05): `list` and `chase` are always present, `master` is `null` except on
  masters; the live part gains `cue` (`null` except on lists) and `bpm` (the effective BPM of a
  chase or BPM master, else `null`), so CUE-40's `effective_bpm` is this live `bpm`, and
  `multiplier` (a BPM master's effective multiplier: the fader's zone with fader `Multiplier`,
  else the stored one; `null` on anything else; VS3-08); the stored
  part gains `buttons` (the two functions `handle_buttons` gives this handle now, e.g.
  `["Go","Flash"]`, CUE-25), so the app labels strips without knowing the setting's rules. The
  `connected` delta is `{"v":0,"type":"connected","id":1}` (`id` `null` when none).

### Group masters (VS3-07; behaviour in `group-masters.md`)
The group-master messages are specified in `group-masters.md` as GRM-15. Wire details (VS3-07,
within GRM-15; IPC-29 approved by the owner 2026-10-22):
- **IPC-29** A group master's `master.level` is its saved level (GRM-13). On an enabled master it
  follows the fader, and that alone is not a stored change: a fader move sends the small
  `playback` delta (live `level`) only, never the whole-list `playbacks` delta; `master.level` is
  current in the snapshot and in every whole-list delta sent for another reason. On a disabled
  master it is the locked level and does not move with the fader. The app draws the live `level` (the fader) and shows
  `master.level` as "LOCKED 50%" while `enabled` is false (amended by the owner 2026-10-22, VS3-07 run). `master.record` with `kind: "Group"`
  needs `group` and refuses a `number`; `playback.options` `master` refuses `mode`, `scale` and
  `enabled` on a speed master and the speed-master fields (`number`, `bpm`, …) on a group master,
  so a group master's `group` and `level` never change by `playback.options`.


### Locate, Highlight, Off, Rem Dim and Clear (VS2-05, approved by owner 2026-10-22)
- **IPC-32** Commands (refusals are warnings, IPC-06; a field of the wrong type → `error`):
  `programmer.locate {"groups"?:["P"]}` (PRG-23, 38; no `groups` = all) ·
  `programmer.highlight {"on":true}` (PRG-26, 39) ·
  `programmer.off {"groups":["C"]}` or `{"attribute":"Hue"}` (PRG-27, 40; neither = the active
  group, both → `error`) · `programmer.rem_dim` (PRG-28, 41) ·
  `programmer.clear {"groups"?:["C"],"time"?:3.0}` (no field = PRG-29 by `clear_precedence`;
  `groups` = the masked Clear; `time` = ENG-10, emptying the programmer and leaving the
  selection; both together = a masked timed Clear) ·
  `settings.programmer {"clear_precedence"?, "clear_ltp"?, "lowlight_level"?, "channel_levels"?}` (PRG-42, PRG-103, all or
  nothing). The command line ends a selection with `Locate` (PRG-10).
- **IPC-33** The programmer view (IPC-11) gains `located` (fixture id → sorted attribute names)
  and `highlight` (bool); the snapshot gains `programmer_settings {clear_precedence, clear_ltp,
  lowlight_level, channel_levels}` with a `programmer_settings` delta when one changes (as `palette_settings`).
- **IPC-34** Command classes (UNDO-04, PRG-44): `programmer.highlight` is live; the other IPC-32
  commands are edits, labelled "Locate", "Off <group>" / "Off <attribute>", "Rem Dim", "Clear",
  "Settings".
### Undo (VS5-02; behaviour in `undo.md`)
IPC-30 (`undo` / `redo` commands) and IPC-31 (`undo` snapshot field and delta) are specified in
`undo.md`. Every command's class (edit / live / reset / neutral, UNDO-04) is one table in
`cmdmx-daemon` (`class` in `main.rs`).
### Output nodes (P1-18; behaviour in `output-protocols.md`, approved 2026-10-22)
OUT-33 (IPC-20 amended: one `outputs` entry per node with its config and state), OUT-34
(`output.add/edit/remove`, edits) and OUT-35 (`output.ports`, neutral) are specified in
`output-protocols.md`.

### Effects (FXB-04; behaviour in `effects.md`)
FX-32 (`effect_catalogue` in the snapshot), FX-33 (programmer `effects`, `effect_wheels` and the effect wheels in `wheels`), FX-34 (the `effect.*` commands and their classes) and FX-35 (control actions) are specified in `effects.md`.

### Selection orders (P2-02; behaviour in `programmer.md` PRG-71..84; approved by owner 2026-10-29)
- **IPC-48** Commands: `programmer.order {"op":"Reverse"}` (`Reverse`, `Shuffle`, `Sort`, `Revert`;
  PRG-71, 72) · `programmer.grid {"wings":2,"groups":0,"blocks":1,"flip":false}` (every field
  optional, left-out fields take their defaults, `{}` = grid off; PRG-73) ·
  `programmer.grid {"shortcut":"OneIn","n":3}` (`OddEven`, `OneIn` *n*, `NIn` *n* `m`, `Blocks` *n*,
  `Divide` *n*, `OutsideIn`, `InsideOut`, `Off`; PRG-75) · `cue.order {"list":1,"cue":2,"order":{…}}`
  (PRG-81) · `effect.set {"param":"order","value":"Shuffle"}` and `{"param":"flip","value":true}`
  (FX-45, FX-06). `programmer.pattern {"stages":n}` stays and means `{"groups":n}` (PRG-05). An
  unknown op or shortcut, or an ill-typed field, → `error` to the sender; a refusal (out of range,
  too few items) → `warning`. The `programmer` snapshot and delta (IPC-11/12) gain `grid`, `stage`,
  `positions` and `position_count` (PRG-82); a cue in `cue.view` gains `order`. The control layer's
  action catalogue (CTL-05) gains `order <reverse|shuffle|sort|revert>` and `grid <odd_even|one_in <n>|
  n_in <n> <m>|blocks <n>|divide <n>|outside_in|inside_out|off>` (buttons, feedback lit while that grid is on),
  as CTL-59 did for Fan. New keys and messages only: `v` stays 1 (IPC-41).
- **IPC-49** A notice (GRP-04, PRG-96; amends IPC-17, UI-19; approved by owner 2026-11-01): `{"v":1,"type":"notice","message":"Group 5
  Pars outside in"}` to every client, like a `warning` (IPC-06), because the selection it names is
  shared. The app puts it on the same message line as a `warning` (its colour per UI-99, P1-47; cleared by the next
  command) and has no text of its own for a group select any more, so a tap, a typed line and a
  control surface read the same. A notice is no command acknowledgement: it says that something
  changed (PRG-96, IPC-52, SHW-13, SHW-31, CTL-78). A new message type an older app ignores: `v` stays 1 (IPC-41).

### Show-proof (IDEA-35 batch A; approved by owner 2026-11-01 (IDEA-35 batch A, P1-25))
New keys and messages only: `v` stays 1 (IPC-41).
- **IPC-50** Lock (UI-38; Titan: "all functions are disabled except the DMX outputs and currently running
  playbacks"). `lock.set {"on":true,"code":"1234"}` locks, `lock.set {"on":false,"code":"1234"}` unlocks
  with the same code or the fixed master code `68340` (printed in the manual, as Titan's, so a forgotten
  code never ends a show). The snapshot gains `locked` (bool), with a `locked` delta to every client. While
  locked:
  - every command that changes something is refused with the `warning` "Console is locked" and nothing
    changes; requests that only ask for information (`output.ports`, the library) still answer;
  - a wrong code is a `warning` "Wrong code";
  - MIDI, OSC and Stream Deck input is dropped without a warning; feedback keeps running. After the unlock a
    fader without motor picks up as CTL-13, a motor fader follows the engine's level (CTL-13, CTL-20/21);
  - the tick, running playbacks, fades, chases, effects, output and autosave go on untouched.
  `lock.set` with `on:true` while locked is refused like any other change (the first code stays); `on:false`
  while unlocked changes nothing and says nothing. The refusal covers the requests a client thread answers
  itself: `show.new/open/save_as/save_copy/rename/delete`, `library.save_profile`, `library.save_channel_list`,
  `library.import_gdtf`. A dropped surface input leaves device state alone: ports and decks come and go,
  a touch note still holds a motor and its release sends the motor back to the level, an OSC sender is
  still heard for feedback, a Stream Deck's key state still follows. At the unlock every surface gets its
  whole feedback state again.
  The lock is live state: it is not saved, and a restarted engine is unlocked. Tests `ipc_50_…` (refused
  command, surface event dropped, a fade finishing while locked, wrong code, master code).
- **IPC-51** Message history (UI-39). The daemon keeps the last 200 of its `warning` and `notice`
  messages in memory as `{"at":"<ISO UTC>","level":"warning","message":"…"}`; older ones drop off, and it is
  not saved (`daemon.log` keeps warnings). The snapshot gains `messages`, oldest first, so a restarted or
  crashed app gets the history back. `warning` and `notice` messages gain `at`. Tests `ipc_51_…` (the cap, and
  a new client's snapshot holds what an earlier client saw).
- **IPC-52** A change of an enabled node's state (OUT-12, OUT-21) is a message too, because today it only
  turns a dot amber: to `Degraded` or `Stopped` a `warning` `serial #3 universe 1: Degraded: <detail>`,
  back to `Ok` a `notice` `serial #3 universe 1: Ok again`. One message per change, none at startup for a
  node that starts Ok. Test `ipc_52_…`.

### Lock and what is held (IDEA-35 batch A2; approved by owner 2026-11-02 (IDEA-35 batch A2, P1-26))
- **IPC-53** (amends IPC-50) Locking changes nothing on stage, and letting go still lets go. Today a Flash, Swop or
  held DBO stays on through the lock and after the unlock, because its release is dropped or refused (run
  `tests/manual/runs/2026-11-02-A2-checks.md`). What is held when the lock comes stays held, and while locked its
  release passes, once, without a warning:
  - from a surface (MIDI, OSC, Stream Deck): the release of an input whose press went through before the lock,
    on a Flash, a Swop or a momentary DBO, also a fader acting as a button going back below 0.5 (CTL-07);
  - from a client: `playback.flash` or `playback.swop` with `on:false`, and `playback.button` with `on:false`
    on a button doing Flash or Swop, for a playback that held it when the lock came.
  Everything else stays as IPC-50 says: a press is dropped or refused, a release of a press that was dropped does
  nothing, a latched Flash stays, a DBO toggled on stays on (`dbo.set` is refused), and a toggle
  binding's release stays dropped. An input still down at the unlock is released as usual when it comes up. Tests
  `ipc_53_…` (each surface, a client, a fader as a button, a press under the lock, a latch, the unlock).

- **IPC-54** What a delete touches (UI-47, IDEA-35 batch H, P1-27). `usage {"palette":12}` or `usage {"fixtures":[101,102]}` answers the sender only, as `cue.view` does. It only asks: no edit, no undo step,
  no message in the history, and it answers while locked (IPC-50).
  - Palette: `{"type":"usage","palette":12,"cues":3,"playbacks":2}`: the cues with a value or an effect entry that refers to it, and the playbacks they are on. An unknown number → `warning` as `palette.delete` gives.
  - Fixtures: `{"type":"usage","fixtures":[101,102],"groups":2,"cues":14,"playbacks":3,"palettes":5,"empty_groups":1,"empty_cues":2}`, for the set as a whole. An item counts for its fixture, so a cell does too; a cue or palette counts through
    values or effect members. `empty_groups` and `empty_cues` are those with something in them now and nothing after removing the set. An unknown fixture counts for nothing. A missing or ill-typed field → `error` to the sender.
  Counted in `cmdmx-core`, the app counts nothing. Tests `ipc_54_…` (a palette used by a value and by an effect, an unused palette, a set that empties a group only together, a cell, a request while locked).

- **IPC-55** As In on the wire (CUE-56, 57; approved by owner 2026-11-04, IDEA-35 batch B, P1-29). `cue.times`, `playback.times` and `settings.playback`: `fade_out` or `delay_out` `null` sets As In, absent changes nothing. Snapshot cue entries and `times`: `fade_out` stays the number in force, `delay_out` is new and the same, and `fade_out_as_in` and `delay_out_as_in` say which are As In; `playback_settings` the same (CUE-57). So an older reader misreads nothing and `v` stays (IPC-41), and the app computes no time. Test `ipc_55_…`.
- **IPC-56** `cue.times` takes `cues: [2, 3, 3.5]` in place of `cue` (UI-51): every field goes to every named cue as one undo step, and one unknown cue or bad value refuses it all (CUE-49). Test `ipc_56_…`.
- **IPC-57** New commands, class edit and refused while locked unless asking (UNDO-04, IPC-50): `playback.include` (PBK-48), `update` (PBK-49), `cue.remove_effect` (CUE-59), `cue.off` (CUE-61), `master.group` (GRM-21); `group.record` gains `mode` (PRG-97) and `playback.record` gains `kind` (CUE-62). `update.targets` asks, as IPC-54: `{"type":"update.targets","playbacks":[{"id":1,"cue":3.0}],"palettes":[12]}`. New keys and commands, `v` stays (IPC-41). Test `ipc_57_…`.

### Seeing what the rig does (IDEA-35 batch C, P1-33; approved by owner 2026-11-05)
Behaviour in `engine-merge.md` ENG-25, `group-masters.md` GRM-22..23 and `ui.md` UI-56..62.
- **IPC-58** **Output per fixture** (C3, IDEA-10; the feed IDEA-10 asked for). The snapshot gains `output: [{"id":201,"i":0.6,"rgb":[1.0,0.5,0.0],"source":"Dienst · Q4","tracked":false,"effect":false}]`, one entry per patched fixture: `i` the intensity that leaves (masters, GM and DBO in; without a Dimmer the highest of its HTP attributes of group I, LIB-48, approved by owner 2026-12-16 (#561); of a split channel, LIB-49, what its byte gives as it would be before the fixture's output behaviour (PAT-45), read as VIS-16 reads it, so a strobe or an opened shutter is 1; 0 for a fixture without intensity), `rgb` the colour it shows (ENG-20 for emitters, `null` without colour attributes), `source` a short label of what gives the intensity (ENG-25's base, else the master that holds it down: "Master Zaal 0 %"; `null` when dark by default), `tracked` and `effect` as ENG-25. Deltas `{"type":"output","fixtures":[…]}` carry only changed entries, at most 25 per second (IDEA-44; 20 on the daemon's 40 Hz tick), to every client. Cells (LIB-07) are entries `"id":"201.3"`. The tick only hands over its frame and a copy of what changed; the labels are made by the daemon outside the tick, and a slow client never delays a tick (IPC-07). Test `ipc_58_…` (a change sent once, nothing sent while nothing changes, a master at 0 gives its label, the rate cap).
- **IPC-59** **Watching a view** (C1, C2). `output.watch {"view":"grid"}`, `{"view":"dmx","line":2}` or `{"view":null}` sets what this client watches, one at a time, and ends with its connection. While watched, the daemon sends that client only, at most 25 per second and only when something changed: `{"type":"output_grid","fixtures":[{"id":201,"values":{"Dimmer":{"v":0.6,"palette":null,"source":"Dienst · Q4","tracked":false}}}]}` (changed fixtures only, the first one whole; a cell is a row of its own, `"id":"201.3"`, after its fixture) or `{"type":"output_dmx","line":2,"channels":[…512 integers…]}` (the line's last frame as sent, OUT-13). An unknown line → `warning`. Class live: no undo step, no history, answered while locked (IPC-50). Test `ipc_59_…` (watch, change, unwatch, two clients watching different lines, a disconnect ends it).
- **IPC-60** **Why and where** (J8, L5). `why {"fixture":201}` answers the sender only, as `usage` does (IPC-54): `{"type":"why","fixture":201,"attributes":[{"name":"Dimmer","value":0.0,"base":{"source":"Dienst","playback":1,"cue":4,"value":1.0,"tracked":false,"palette":null},"others":[{"source":"1.2","value":0.4}],"modifiers":[{"kind":"master","playback":8,"legend":"Zaal","mode":"Scale","level":0.0}]}]}`, from ENG-25; `source` is the playback's legend (else its handle, "1.2"), "Programmer", "Held", or `null` when dark by default; `playback` and `cue` are `null` when no playback gives it. `usage` with `"detail":true` and one fixture gives the lists behind its counts in place of the counts: `"cues":[{"playback":1,"cue":4,"legend":"Preek"}]`, `"palettes":[{"id":12,"legend":"Warm"}]`, `"groups":[{"id":3,"legend":"Fresnels"}]`. Both only ask: no undo step, no history, answered while locked. An unknown fixture → `warning`. Tests `ipc_60_…`.
  FX-110: a modifier `{"kind":"dip","playback":2,"legend":"Puls","factor":0.5}` names the deepest dip that took light away; the
  snapshot's `playbacks` entries carry `dips` (live, in the `playback` delta) and `holds_dip` (stored).

### Working on many at once (IDEA-35 batch D, P1-36; approved by owner 2026-11-07)
Behaviour in `playbacks.md` PBK-50..52, `palettes.md` PAL-34, `programmer.md` PRG-98, `cuelists.md` CUE-63, `showfile.md` SHW-19.
- **IPC-61** **List forms** (D1..D3). `playback.copy/move/delete` take `ids`, `palette.copy/move/delete` take `numbers`, `group.copy/move/delete` take `groups`, `cue.delete` takes `cues`, each in place of the single key: both, neither or an empty list → `error` (IPC-06). Copy and move take `layout` (`"retain"` or `"bunch"`, default `"retain"`) and move takes `swap` (bool, default false); an unknown layout → `error`. `playback.release` takes `scope` (`"all"`, `"page"`, `"other_pages"`), with `page` for the last two; `scope` with `id` → `error`. `show.new` takes `keep: "patch"` (and `"looks"`, SHW-20). Classes as the single forms: edit and refused while locked for copy, move and delete (IPC-50), the class of `playback.release` for a release, reset for `show.new`. New keys only, `v` stays (IPC-41). Test `ipc_61_…`: each form parsed, the errors above. CUE-69: `cue.copy` and the new `cue.move` take `cues` (a non-empty list; `cue` is the CUE-08 one-cue copy) with `to` (a cue number or `"end"`) and an optional `target` (a cue list or chase, default the same list): the cues in number order become `to`, `to`+1, …, `end` after the target's last cue; one undo step ("Copy 3 cues", "Move 3 cues"), refused as a whole when a cue is in the way.

### Patch and profiles (IDEA-35 batch E, P1-39; approved by owner 2026-11-08)
Behaviour in `patch.md` PAT-37..47 and `fixture-library.md` LIB-41, 42.
- **IPC-62** Commands, refusals as warnings (IPC-06), each taking `ids` as IPC-40 does and every one refused while locked (IPC-50):
  `patch.exchange {ids, profile, mode, universe?, address?}` (the daemon fetches a library profile outside the tick, as for
  `patch.add`), `patch.copy {ids, number?}`, `patch.swap_addresses {ids, with}`, `patch.update_profile {profile}` (fetched the same way),
  `patch.behaviour {ids, attribute, invert?, low?, high?, offset?}`, `patch.behaviour_reset {ids}`, `patch.swap_pan_tilt {ids, swapped}`, `patch.ignore_masters {ids, on}` (PAT-55),
  and `auto_groups` on `patch.add`. `library.delete_profile` (reply `library.deleted {manufacturer, model}`) and `library.duplicate_profile` reply to the asking client only. Tests `ipc_62_…`.

### Input paths (IDEA-35 batch J, P1-43; approved by owner 2026-11-15)
Checks: `tests/manual/runs/2026-11-15-J-checks.md`. Questions in `ui.md`, *Owner decisions (P1-43)*.
- **IPC-63** **A typed value** (PRG-104, UI-82). `programmer.type {"attribute":"Gobo 1","value":3}`: class edit, coalesced with
  nothing, refused while locked (IPC-50); a refusal is PRG-104's `warning`. The selection and the `wheels` delta follow as after a
  wheel move. Tests `ipc_63_…`.
- **IPC-64** **Surface keys reach the app** (J4, J5; CTL-72; P1-43 question 4). An app client sends `surface.follow {"on":true}`
  after its snapshot; the phone and other clients never do. While at least one following client is connected:
  - a surface's `keypad <token>` is not added to the daemon's keypad line but sent to every following client as
    `{"type":"surface","device":"BCF2000","keypad":"4"}`, and a programming key (CTL-72) as `{"type":"surface","device":…,
    "key":"record"}`; the app handles them as its own keypad and function buttons (UI-84). The daemon's line is emptied when the
    first client follows;
  - the app sends `surface.armed {"function":"record"}` while Record or a function is armed (UI-42), naming it, and
    `{"function":null}` when it ends. While any following client has one armed, a surface's `upper`, `lower`, `group` and `palette` press is not done but sent as
    `{"type":"surface","device":…,"tap":{"page":1,"slot":3}}`, `{"…","group":5}` or `{"…","palette":12}`, and its release
    is dropped, since nothing started; faders, Go, Back, GM and DBO stay live. A client that disconnects stops following and
    stops being armed.
  With no following client a surface works as now (CTL-05), and a programming key is refused with the warning
  "Record on BCF2000 needs the CMDMX app". `surface` events are not in the message history; while locked they are dropped as any
  surface event is (IPC-50). Tests `ipc_64_…` with two clients, one following.
- **IPC-65** **A saved lock code** (CTL-73, UI-85; P1-43 question 5). `lock.save_code {"code":"1234"}` saves the code in this
  Mac's `state.json` (SHW-09), not in the show; `{"code":null}` forgets it. The snapshot gains `lock_code_saved` (bool, never the
  code), with a delta to every client. Refused while locked. `lock.set {"on":true}` without `code` locks with the saved code and
  is refused when there is none ("Save a lock code first: Lock, then Save as this console's code"). Unlocking stays as IPC-50:
  the code, or the master code. Tests `ipc_65_…`.
- **IPC-66** **Controls in `usage`** (J6, CTL-74; amends IPC-54; P1-43 question 7). `usage` gains the forms `{"group":5}` and
  `{"playback":4}`, and every answer for a palette, group or playback gains `controls`: one entry per binding of any mapping on
  this Mac whose action names that object by number, `[{"mapping":"BCF2000","control":"note 32","action":"group 5"}]`, a deck
  key with its `deck_page` and key. A playback counts for every action that names it by id (`playback <id> level`, `go playback
  <id>`) and for one with a `page.slot` that holds it (`fader`, `upper`, `lower`, `go 2.1`); a slot without a page follows the
  page shown and never counts. The daemon adds `controls`, the core
  counts the rest. Tests `ipc_66_…`.

### Blind and Edit (IDEA-35 B7, P1-31; approved by owner 2026-11-17)
- **IPC-67** **Blind and Edit over the wire** (PRG-105..109, PAL-36, PAL-37). Actions, class edit, refused while locked (IPC-50):
  `programmer.blind {"on":true}` and `{"on":false,"fade":2.0,"clear":false}` (`fade` and `clear` optional); `palette.edit
  {"number":3}`, `palette.edit_save {"confirm":false}` and `palette.edit_cancel`. Every edit-class command gains an optional `confirm`:
  one that would change a live cue or an on-stage palette (PRG-108; `playback.record`, `update`, `cue.record`, `cue.times`,
  `cue.legend`, `cue.delete` and the others alike); a refusal for want of it is a reply with
  `on_stage` (the sentence PRG-108 gives), not a warning, so the app can ask. The snapshot gains `blind` (bool) and `editing`
  (`{"number":3,"legend":"Rood"}` or null), each with a delta to every client when it changes. Tests `ipc_67_…`: the deltas, the
  `on_stage` reply, the refusals while locked and while editing.

### Where a tracked value comes from (IDEA-45, P1-44; approved by owner 2026-12-01)
- **IPC-68** **The label names the cue that stored it** (ENG-26; amends IPC-58, IPC-59, IPC-60; question 1). A tracked value's
  `source` label in `output` (IPC-58) and `output_grid` (IPC-59) names the cue that stored it, "Dienst · Q1" after GO to Q2, with
  `tracked` true as before; a hard value keeps the current cue, "Dienst · Q2". `why` (IPC-60) gains `"from"` in `base`: the
  cue that stored a tracked value, else equal to `cue` (`null` when `cue` is). The labels are still made outside the tick. Tests
  `ipc_68_…`: GO from Q1 to Q2 gives "· Q1" with `tracked`, Q3 with a hard value gives "· Q3", `why` carries `cue` 2 and
  `from` 1, the delta is sent once.

### Fixture extras (IDEA-50..54, P1-45; approved by owner 2026-12-01)
- **IPC-69** **Wire** (PAT-48..51, PRG-110, LIB-43, OUT-44, OUT-45). Snapshot `fixtures` entries' `behaviour` (PAT-47) gains `curve`
  and `frozen` (the held value) where not default, and `macros`, the macros its mode has (`["lamp_on","reset"]`), left out
  when none, so the app offers Macros (UI-96) without reading profiles; the profile entries' slots gain `macro` and `hold`.
  Classes: `patch.freeze` and `programmer.flip` edit (one undo step each, refused while locked); `patch.macro` live; `patch.rdm`
  edit; `rdm.discover` an ask; `rdm.identify`, `rdm.address`, `rdm.personality` live, refused while locked.
  The modifiers `Frozen` and `Macro` reach `why` (IPC-60) as `{"kind":"frozen","value":0.6}` and
  `{"kind":"macro","macro":"lamp_on","until":12.5}`. Tests `ipc_69_…`.
- **IPC-70** **Unfold on the wire** (CUE-70..74, P1-46, approved by owner 2026-12-03). `unfold.set {"id":1}` and `{"id":null}`: class live, as
  `page.set`. The snapshot's `page` object (PBK-03) gains `"unfold":{"playback":1,"page":3,"cue_page":1,"cue_pages":2}`, `null`
  when nothing is unfolded; `page` is the playback page shown before Unfold (PBK-02), which Unfold leaves as it is
  (`page` approved by owner 2026-12-04 (UNF-03)); while unfolded its `number` and `count` are the cue page and cue pages, and each slot is
  `{"slot":1,"playback":1,"cue":2.5,"level":0.0,"active":false}` for a cue, `{"slot":8,"playback":1,"cue":null}` for the
  append slot and `{"slot":9,"playback":null}` after it. The `page` delta follows every change of these, a level included.
  `fader.set` and `playback.button` take an optional `cue`: with it they act on that unfolded cue (CUE-72), refused when the
  list is not unfolded or holds no such cue. `playback.record` takes `before` with `mode: "Insert"` (CUE-74). Tests
  `ipc_70_…`, `ipc_70_unfold_reports_playback_page`.

### The rig plan (IDEA-25, P2-03; approved by owner 2026-12-06)
- **IPC-71** **The plan on the wire** (`plan.md` PLN-06). A patched fixture carries `place {x, y, z, rot}` in the snapshot
  and patch deltas, left out when unplaced; the show settings carry `plan_grid`. Commands: `patch.place`, `patch.place_each`,
  `patch.unplace`, `patch.arrange`, `patch.align`, `patch.distribute` (PLN-03..05) and
  `settings.plan {plan_grid}`. Each fixture also carries `kind` (PLN-19, P2-04, approved by owner 2026-12-06). Tests `ipc_71_…`. With PLN-33 `place` may carry `tilt` and `roll`, and with PAT-52 each fixture carries `uuid` (VIZ-02, approved by owner 2026-12-11).

### Zones (IDEA-63, P2-14; approved by owner 2026-12-10)
- **IPC-72** **Zones on the wire** (`zones.md` ZON-15). The snapshot and deltas carry `zones`, `media` and `ndi`;
  `zone.*`, `media.*` and `ndi.sources` are new, and `zone.preview` subscribes to a zone's previews (class live, answered
  while locked, as `output.watch`; its message `zone_preview` as ZON-15 gives it). Tests `ipc_72_…`.
- **IPC-73** **The media library on the wire** (`media.md` MED-08; P2-15, approved by owner 2026-12-10). Tests `ipc_73_…`.
- **IPC-74** **Zones in 3D on the wire** (`zones.md` ZON-25; P2-16, approved by owner 2026-12-10). Tests `ipc_74_…`.

### The visualiser (VIZ-03; approved by owner 2026-12-11)
- **IPC-75** **Every line in one watch** (amends IPC-59; for `visualiser.md` VIS-21). `output.watch {"view":"dmx","lines":"all"}`
  watches the DMX of every line the engine produces (OUT-13), including a line that starts going out later, until the
  client watches something else or disconnects. The daemon sends that client one `output_dmx` message per line that
  changed (IPC-59's shape), at most 25 per second per line, and every line once when the watch starts. `"line":n` keeps
  its IPC-59 meaning. Class live, answered while locked, as IPC-59. Tests `ipc_75_…` (two lines, one changes and only
  it is sent; a universe patched while watched; unwatch; the rate cap).
- **IPC-76** **A profile's GDTF file** (for `visualiser.md` VIS-46; VIZ-06, approved by owner 2026-12-12).
  `library.gdtf {"profile": "<manufacturer>/<model>"}` answers the asking client only:
  `{"type": "library.gdtf", "profile", "path": "<absolute path>" | null}`. The path is the file LIB-44 kept, only when
  it matches the show's copy of that profile (LIB-44; amended 2026-12-12, FIX-59); `null` when there is none, when the
  show carries no profile with that key, or when it does not match. It is answered on the client thread like
  `library.*`, and class neutral, so it is answered while locked (IPC-50). Tests `ipc_76_…` (a match, no file, a
  profile not in the show, a mismatch after a re-import).

### Easy mode (P2-18, IDEA-83)
- **IPC-77** **The Easy view on the wire.** `easy` in the snapshot and its delta, `easy.set`, `easy.code`, `easy.leave`,
  `easy.tap` and `easy.level`, as `easy.md` EZY-02, EZY-04 and EZY-06..08 say. Tests `ezy_04_…`.
  Wire details (EZB-01, EZB-02, within the approved criterion): the snapshot key and the delta
  `{"v":1,"type":"easy","easy":{"sections":[…],"has_code":false}}` are always sent, `sections` as stored (an empty list
  when there is no view). `easy.tap {section, tile, button?: "go"|"back"}` and `easy.level {section, tile, level}`
  count sections and tiles from 0; a tile that does not exist, or an action its kind does not take (a level on a look,
  a tap on a level bar, a list tile without a button), is a `warning`. `easy.leave` answers the asker only; "Wrong
  code" is a `warning`. A malformed `easy.set` body (not a list of sections) is an `error` (IPC-06).

### Timelines and timecode (P2-20, IDEA-05; approved by owner 2026-12-16)
- **IPC-78** **Timelines on the wire.** The `timeline.*` commands, `timecode.set`, `timeline` in a playback's entry and the
  `timeline_position` and `timecode` deltas, as `timeline.md` TML-19, TML-24 and TML-35 say. Tests `ipc_78_…`.

### A surface on its own page (P1-48, IDEA-95; approved by owner 2026-12-23)
- **IPC-79** **Surface pages on the wire** (CTL-79..87). `control.page {device | client, page: 1..10|null}`: the page a surface stays on,
  `null` follows the screen; `client` is an OSC client's IP. Class neutral and refused while locked, as the other `control.*`
  commands (CTL-29, IPC-50); an unknown device, an address that is no IPv4 and a page outside 1–10 are a `warning`. Each entry of
  the snapshot's `control.devices` and `control.osc.clients` gains `page` (`null` or 1–10); a held client that is not heard
  now is listed too, with `last_heard: null`. The snapshot gains `held_pages`, one entry per page on which an enabled surface is
  held, in page order: `[{"number":4,"surfaces":["BCF2000"],"slots":[{"slot":1,"playback":31},{"slot":2,"playback":null}]}]`, the
  slots as PBK-03 gives them for the page on show; `[]` when none. A `held_pages` delta follows every change of it, levels come
  with the playbacks as now. New keys, `v` stays (IPC-41). Tests `ipc_79_…`.

## Owner decision (P1-26, 2026-11-02: the recommendation accepted)
1. **IPC-53, a Flash or Swop held when the lock comes:** it stays, and letting go ends it. The stage does not change by
   locking, and nothing can stick. Not chosen: the lock ends every hold (the stage jumps at the moment of locking), or
   the hold lasts until the unlock and beyond (what happened before). IPC-50's Titan line keeps "currently running
   playbacks" going and says nothing about a held button.
