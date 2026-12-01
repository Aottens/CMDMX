# Module spec: output-protocols (OUT)

Owner: `cmdmx-protocols` (framing) and `cmdmx-daemon` (sockets, serial, scheduling). Status: **OUT-01..04, 11, 12, 14, 15 approved by owner 2026-10-16**; OUT-06/07/16..19 approved 2026-10-16; OUT-09/20..22 approved 2026-10-17; OUT-09/20 amended and OUT-23/24 added 2026-10-18 (owner, Eurolite MK2 on the Mac); OUT-24 amended 2026-10-21 (owner, VS4-05: own 30 ms timer); OUT-13 rewritten, OUT-23 amended and OUT-25..37 added and **approved by owner 2026-10-22** (P1-18, multi-universe output; the six questions as proposed); rest draft. References: Art-Net 4 specification (Artistic Licence), ANSI E1.31-2018 (sACN), ENTTEC DMX USB Pro API, Avolites Titan v19 manual *DMX Settings*.

OUT-38..41: approved by owner 2026-11-01 (IDEA-35 batch A, P1-25).

## Purpose
Deliver each universe's frame to one or more *nodes* (Titan's model: lines → nodes). Framing is pure and byte-exact tested; I/O lives in the daemon and must never block the tick.

## Model
- A **line** is a universe produced by the engine: the `universe` of the patch (PAT-01, 1-based). Lines are not stored as a list of their own; a line goes out when at least one node sends it (OUT-13).
- A **node** is a destination: `ArtNet { target: ipv4, port_address }` (broadcast or unicast is just the choice of target), `Sacn { universe, priority, multicast|unicast ip }`, `Serial { port, protocol: EnttecPro }`.
- A line may feed several nodes; a node belongs to one line.
- Node configuration is show data (OUT-13), so it is saved, undone (UNDO-04) and travels with the show; node *state* (Ok/Degraded/…) is live and never saved.

## Acceptance criteria

### Art-Net
- **OUT-01** `artnet::art_dmx(universe15: u16, sequence: u8, physical: u8, data: &[u8]) -> Vec<u8>` produces: ID `"Art-Net\0"`, OpCode `0x5000` little-endian, ProtVer `14` big-endian, Sequence, Physical, SubUni (low byte), Net (high byte), Length big-endian (even, 2..512), then the data. Golden bytes for a 512-channel frame on universe 0 are in the test.
- **OUT-02** Sequence increments 1..255 and wraps to 1 (0 means "disabled"); the daemon keeps one counter per node.
- **OUT-03** Continuous mode: the daemon sends one ArtDmx per tick (40 Hz) to every enabled Art-Net node, whether or not the frame changed. This is the only mode in phase 1 and matches Titan's default "Continuous Art-Net DMX". The change-only mode is OUT-14.
- **OUT-04** Each Art-Net node has one IPv4 target; the socket has `SO_BROADCAST` set, so a target can be the limited broadcast `255.255.255.255` (default — reaches the Mac's primary LAN and a monitor on the same Mac), a directed broadcast (`2.255.255.255`, `192.168.1.255`, …) or a unicast node IP. Destination port 6454. Packets leave from an ephemeral source port, so an Art-Net monitor on the same Mac can own port 6454. Per-interface broadcast enumeration and ArtPoll/ArtPollReply discovery are later (OUT-10, not in phase 1; OUT-10 will also need to bind 6454).

### sACN (E1.31)
- **OUT-05** `sacn::data_packet(cid: [u8;16], source_name: &str, priority: u8, sequence: u8, universe: u16, data: &[u8]) -> Vec<u8>` produces a valid E1.31 data packet: Root layer (preamble `0x0010`, postamble `0x0000`, ACN packet identifier `"ASC-E1.17\0\0\0"`, flags+length `0x7xxx`, vector `VECTOR_ROOT_E131_DATA = 0x00000004`, CID), Framing layer (vector `0x00000002`, 64-byte UTF-8 source name zero-padded, priority, sync address, sequence, options, universe), DMP layer (vector `0x02`, address type `0xA1`, first address 0, increment 1, property value count = 1 + data length, start code 0 + data). Golden bytes in the test.
- **OUT-06** The daemon sends one E1.31 data packet per tick (40 Hz, continuous like OUT-03) per enabled sACN node. Default destination is multicast `239.255.{hi}.{lo}:5568` for universe `hi<<8|lo`; a node may instead have one unicast IPv4 target (port 5568). Multicast loopback is on, so sACNView on the same Mac receives it; TTL and outgoing interface are the OS defaults (interface choice is later). Packets leave from an ephemeral source port. The sequence number is per node, starts at 0 and wraps 255 → 0.
- **OUT-07** Priority defaults to 100 and is configurable 0–200 per node (Titan uses this for backup consoles). The framing clamps above 200; configuration rejects values above 200 instead of clamping them.

### ENTTEC Pro over serial
- **OUT-08** `enttec::send_dmx_frame(data: &[u8]) -> Vec<u8>` produces `0x7E`, label `6`, length LSB, length MSB (length = 1 + data.len(), data padded to at least 24 channels), start code `0x00`, data, `0xE7`. Golden bytes in the test.
- **OUT-09** Detection: the daemon lists serial ports with their USB info and picks the ones whose USB product string passes `enttec::is_pro_product_string` and whose path starts with `/dev/cu.`. With several matches it takes the lowest path and logs the others. It logs `serial: ENTTEC Pro "<product>" at <path>`. A port without a matching product string is never used, so an interface is never treated as ENTTEC Open DMX. *(Amended 2026-10-18.)* The owner's Eurolite USB-DMX512 PRO MK2 reports VID/PID `0403:6001` with the FTDI default product string `FT232R USB UART`, which Open DMX clones share, and it does not answer the ENTTEC "get widget parameters" request (probed at 9600..3000000 baud), so it cannot be told apart from an Open DMX clone and is not detected: it is used through `--serial <path>` (OUT-22, OUT-23) until the show stores the chosen port (OUT-13).
- **OUT-20** The chosen port is opened raw at **250000** 8N1 without flow control, with a 100 ms write timeout. Each tick hands the node one label-6 frame (OUT-08) of line 1, written on the node's own thread (OUT-11) at the rate of OUT-24. *(Amended 2026-10-18, was 115200 and every tick.)* 250000 is the Eurolite MK2's rate (manufacturer protocol sheet; the MK2 has a microcontroller behind an FT232R UART and ignores frames at 115200 — verified on the owner's dimmer). A 518-byte frame takes 20.7 ms at 250000; at 115200 it took ~54 ms and the writes timed out. Interfaces with an FT245 FIFO (ENTTEC Pro) ignore the baud rate.
- **OUT-21** Hotplug: no interface at startup is not an error; it is logged once (`serial: no ENTTEC Pro interface found`) and the daemon keeps looking. While there is no port, or after a write/open error (`Degraded`, OUT-12), it rescans at most once per second, so unplugging and replugging resumes output without a daemon restart.
- **OUT-24** The serial node writes on its own timer, not on the tick: its thread keeps the latest frame handed over (OUT-11) and writes it every 30 ms (`MIN_WRITE_INTERVAL`, a calibration constant), counted from the start of the previous write, so about 33 Hz whatever the tick rate. Two writes are never less than 30 ms apart; the frame written is the latest one handed over, at most one tick old. Nothing is written before the first frame arrives; opening the port writes at once (OUT-21 rescans unchanged). A panic in a write is caught and the timer carries on (OUT-11). Testable with an injected clock: frames handed over every 25 ms give writes at 0, 30, 60, 90 ms …, each carrying the newest frame handed over by then. *(Added 2026-10-18 as "skip a frame handed over within 30 ms of the previous write", which gave every second tick = 20 Hz; amended 2026-10-21, VS4-05, because a dragged fade on the RGBL par at 361 showed visible steps at 20 Hz.)* The MK2 restarts its DMX frame when a new USB frame arrives: at 40 Hz an LED par at 361 flickered, even at full and from a clean C sender, while 10, 20, 25, 30 and 33 Hz and a single held frame were steady (the halogen dimmers at 185 hid it). Art-Net and sACN stay at 40 Hz on the tick.
- **OUT-23** When detection finds no interface but there are FTDI ports (USB VID `0x0403`) on `/dev/cu.*`, the once-logged OUT-21 line names each of them (lowest path first) instead of leaving the owner guessing: `serial: no ENTTEC Pro interface found; FTDI "<product>" at <path> not used (start with --serial <path> if it is a Eurolite USB-DMX512 PRO MK2)`, joined with `; ` for several ports. Those ports are still never opened (OUT-09).

### Scheduling and safety
- **OUT-11** Output I/O runs on its own thread(s); a slow or failing node never delays `engine.tick`. The tick hands each frame over through a bounded channel without blocking; when the output thread has not taken the previous frame yet, the new one is dropped (the next tick carries a fresh frame). A panic inside the output thread is caught, logged, and the thread carries on with the next frame.
- **OUT-12** On a send error (including failing to open the socket) the node is marked `Degraded`, the last frame is kept, the error is logged once per state change (`Ok → Degraded`, `Degraded → Ok`; a different error while degraded is not logged again), and sending retries every tick.
- **OUT-13** *(rewritten 2026-10-22, P1-18; was "16 lines, Art-Net disabled, sACN enabled")* The show file gains a top-level `output` key (schema 6, SHW-04), after `playbacks` and the keys that follow it: `{"next_node_id": n, "nodes": [...]}`. Each node has an engine-assigned `id` (never reused, saved like `next_id`, SHW-06), `line` (≥ 1), `enabled` and one of:
  - `{"kind": "artnet", "port_address": 0..32767, "target": "255.255.255.255"}`
  - `{"kind": "sacn", "universe": 1..63999, "priority": 0..200, "unicast": null | "<ipv4>"}` (`null` = multicast, OUT-06)
  - `{"kind": "serial", "port": "auto" | "/dev/cu.…"}` (ENTTEC Pro label 6, the only serial protocol; `auto` = detection, OUT-09)

  Nodes are saved sorted by `id`. SHW-08 is amended: `output` is the grouped key it foresaw; a serial port path is the one machine-specific value, and on a Mac without that port the node is `Degraded` "port not found" (OUT-31), never an error on load.

### Staying awake and late ticks (IDEA-35 A1; approved by owner 2026-11-01 (IDEA-35 batch A, P1-25))
What is known: macOS freezes every process during system sleep, so a sleeping Mac sends no frame.
Nothing in CMDMX prevents that. It went unseen at the desk because other programs hold the Mac awake
(`pmset -g` on 2026-11-01: `sleep 1, prevented by coreaudiod, sharingd, bluetoothd, powerd, Claude,
Lightkey`; Lightkey holds an assertion named "DMX Output"). A real sleep has not been tried: OUT-41's run
does that.
- **OUT-38** On macOS the daemon holds a `PreventUserIdleSystemSleep` assertion (IOKit
  `IOPMAssertionCreateWithName`) named `CMDMX DMX output` from before its first tick until it exits,
  whichever nodes are enabled. It lives in the daemon, not the app, because the daemon is what sends and
  it outlives an app crash (REL-14, VS1-08). macOS drops the assertion when the process dies, so `kill -9`
  leaves nothing behind. Test (macOS only, so run locally: Rust CI is on Linux): `pmset -g assertions`
  lists the name under the daemon's pid while it runs and not after it exits.
- **OUT-39** An assertion that cannot be created is one `warning` (IPC-06) and one log line. The daemon
  keeps ticking. Other platforms do nothing here (the Linux desk, IDEA-30, decides when it exists).
- **OUT-40** A late tick does not catch up. When the tick loop wakes more than one `TICK` after its
  deadline, the next deadline is now + `TICK` instead of the old deadline + `TICK`. Measured on
  2026-11-01: after a `SIGSTOP` of 3 s the daemon sent 145 sACN packets in the first 250 ms (10 is normal),
  every missed tick at once. Fade time is not touched: `now` stays the time since start, so a fade is where
  it should be on the first tick after the stall. Tests: a pure deadline function (`out_40_…`), and the
  `SIGSTOP` measurement on loopback in `tests/`, at most 20 packets per 250 ms after `SIGCONT`.
- **OUT-41** The assertion does not cover a closed lid without external display, Sleep from the Apple
  menu, the power button or an empty battery. After such a sleep, output returns on wake without any action:
  Art-Net and sACN sockets as OUT-12, the serial port as OUT-21. The fade clock is expected to stand still
  during sleep (Rust's `Instant` does not count it on macOS), so a fade continues where it stopped; the
  run confirms this or this criterion is amended. Gate 3: `tests/hardware/sleep.md` (created by SPF-03)
  puts the Mac to sleep during a running fade, and records what the Eurolite and the lamps do during
  sleep and on wake, and the gap in the Art-Net frames.

### Lines and nodes (P1-18)
- **OUT-25** Default nodes of line *n*: Art-Net `port_address` *n*−1 (net 0, subnet 0, universe *n*−1), target `255.255.255.255`, **enabled**; sACN universe *n*, multicast, priority 100, **enabled**. *(Q1: Titan ships Art-Net disabled; enabled keeps today's behaviour and the owner's Art-Net monitor at home.)* `show.new` and the Demo show get line 1's default nodes plus one serial node `port: "auto"` on line 1, enabled — the same three nodes the daemon sends today.
- **OUT-26** When a patch command (`patch.add`, `patch.move`, `patch.change_mode`) puts the first fixture on a universe that has no node, the same edit adds that line's default Art-Net and sACN nodes (one undo step with the patch change) and the engine warns once: `Universe 2 now goes out on Art-Net 0:0:1 and sACN 2`. A universe that already had fixtures never gets nodes added, so nodes the operator removed stay removed. A default node whose destination an enabled node already sends to (OUT-28) is not added, and the warning names only the nodes that were *(added 2026-10-22, VS6-01: e.g. `Universe 2 now goes out on sACN 2` when line 1's Art-Net node was set to 0:0:1)*. *(Q2: Titan has 16 lines that always send; this sends only what is patched.)*
- **OUT-27** Migration 5 → 6 adds `output` with the default nodes (OUT-25) for every universe the patch uses, line 1 always included, and one serial node `port: "auto"` on line 1, so *Kerk* sends exactly what it sends today on universe 1 and gains its other universes.
- **OUT-28** Node edits are checked and refused as a warning with nothing changed (IPC-06): `line` < 1; `port_address` > 32767; sACN `universe` outside 1..63999; `priority` > 200 (OUT-07); a target or unicast address that is not an IPv4 address; a second enabled node with the same destination — Art-Net with the same `port_address` and `target`, sACN with the same `universe` and the same `unicast` (multicast counts as one), serial with the same `port` (`auto` at most once) — e.g. `Art-Net 0:0:1 at 255.255.255.255 already sends universe 2`. On load (SHW-07) a node that breaks one of these is left out with one warning naming it. A number that does not fit its field (negative, or `priority` 300, `port_address`, `universe` or `line` 70000) gets the same text, never the decoder's: `sACN priority 300 is out of range (0 to 200)`; `line` above 65535 reads `universe 70000 is out of range (1 to 65535)`. On `output.add` the text is the IPC-06 error, on `output.edit` the warning *(added 2026-10-22, found in the VS6-03 owner run)*.
- **OUT-29** Every tick each enabled node gets its line's frame; a line without a frame in the engine (nothing patched on it) sends 512 zeros. When the node list changes (an `output.*` command, a patch edit of OUT-26, `show.open`, `show.new`, undo/redo) the daemon reconciles: a new or enabled node starts its thread, a removed or disabled node stops its thread, a node whose destination or port changed is restarted, and every other node keeps its thread, sequence counter (OUT-02, OUT-06) and open serial port. Reconciling never blocks the tick (OUT-11): starting and stopping threads and opening sockets or ports happen on the node threads.
- **OUT-30** Log lines name the node: `art-net #3: universe 2 → 0:0:1 at 255.255.255.255`, `sacn #4: universe 2 → sACN 2 multicast, priority 100`, `serial #5: universe 1 → auto`; printed when a node starts or changes. OUT-12's state-change lines carry the same `<kind> #<id>` prefix.
- **OUT-31** A serial node with `port: "auto"` behaves as OUT-09/21/23 (detection, hotplug, the FTDI hint); with a path it opens that device and, when it is missing, is `Degraded` with detail `port not found` and retried once per second (OUT-21), so plugging the interface in resumes output. Several serial nodes may exist, each with its own port (two interfaces for two universes); `auto` never picks a port another serial node names. *(Q5.)*
- **OUT-23** is amended: the hint reads `(choose it on the Output screen if it is a Eurolite USB-DMX512 PRO MK2)` instead of naming `--serial`.
- **OUT-32** Flags *(Q4)*: `--artnet-target`, `--sacn-unicast`, `--sacn-priority` and `--serial` are removed; given anyway, they exit 2 before any show is opened with `--serial is gone: output is set per show on the Output screen` (SHW-18 style). `--no-artnet`, `--no-sacn` and `--no-serial` stay as kill switches for this run: the matching nodes do not send, are reported as `Disabled` with detail `--no-serial`, and nothing is written to the show. `--help` lists them so.

### Output over IPC (P1-18)
- **OUT-33** IPC-20 is amended: the snapshot `outputs` holds one entry per node, sorted by `line` then `id`: the node's fields of OUT-13 plus `state` (`Ok`, `Degraded`, `Stopped`, `Disabled`) and an optional `detail` (`no interface`, `port not found`, `--no-sacn`, the last error). An `outputs` delta (the whole list) is sent when a node or a state changes, at most once per tick.
- **OUT-34** Commands (refusals are warnings, IPC-06): `output.add {line, kind, …fields}` (missing fields take the line's defaults, OUT-25; answers the new id in the delta), `output.edit {id, …fields}` (partial; `kind` cannot change), `output.remove {ids}`. All three are **edit** commands (UNDO-04, labelled "Add output", "Edit output", "Remove output"), so they are undoable and autosaved. *(Q6.)*
- **OUT-35** `output.ports` (neutral, UNDO-04) answers the asking client only with the serial ports on `/dev/cu.*`: `{"type":"ports","ports":[{"path":"/dev/cu.usbserial-A10KXYZ","product":"FT232R USB UART","vid":"0403","pid":"6001","enttec":false}]}`, sorted by path; `enttec` is OUT-09's product-string test. Listing ports opens none.

### In the app (P1-18)
- **OUT-36** UI-06 is amended: the status bar shows one dot per protocol (Art-Net, sACN, Serial) instead of one per node, with the protocol name and the number of enabled nodes (`sACN 4`); its colour is the worst state of those nodes (Stopped red > Degraded amber > Ok green); a protocol without an enabled node shows no dot. Hovering lists the nodes that are not Ok, with their detail.
- **OUT-37** The workspace rail gains an **Output** screen next to Patch. A table, one row per node sorted by universe then id: Universe, Protocol, Destination (Art-Net `net:subnet:universe` with the port-address in brackets and the target; sACN universe, `multicast` or the IP, and priority; serial port), an Enabled toggle and the state dot with its detail. Rows are edited in place; Add asks universe and protocol and fills the defaults (OUT-25); Remove asks a second click to confirm (as PAT-10). The serial port is a dropdown of `output.ports` (Refresh button) plus `auto`, and keeps showing a stored port that is not plugged in, marked "not connected". A universe that has fixtures but no enabled node gets a warning row above the table: `Universe 3: 12 fixtures, no output`. Refusals show in the message zone.

- **OUT-14** *(later, not in vertical slice 1)* Change-only mode (`continuous = false`): send only when the frame changed, plus a keep-alive at least every 800 ms. Needs per-node config in the show file.
- **OUT-15** *(vertical slice 1 only; superseded by OUT-13/25/32 when P1-18 is built)* Without a show file the daemon outputs line 1 to one Art-Net node, port-address 0, **enabled**, target `255.255.255.255`. `--artnet-target <ipv4>` sets the target; `--no-artnet` disables the node. An unparsable target is a startup error (exit code 2), not a silent fallback.
- **OUT-16** *(vertical slice 1 only; superseded by OUT-13/25/32 when P1-18 is built)* Without a show file the daemon outputs line 1 to one sACN node, universe 1, multicast, priority 100, **enabled** — alongside the Art-Net node of OUT-15. `--sacn-unicast <ipv4>` replaces multicast with that target, `--sacn-priority <0..200>` sets the priority, `--no-sacn` disables the node. An unparsable value is a startup error (exit code 2).
- **OUT-17** Source name is `CMDMX`. The CID is one fixed UUID compiled into the daemon (`c0105e00-d3a0-4c00-8000-000000000001`) until the show file stores a generated CID (SHW); a fixed CID keeps receivers seeing the same source across daemon restarts.
- **OUT-22** *(vertical slice 1 only; superseded by OUT-13/31/32 when P1-18 is built)* Serial output is **enabled** by default with detection (OUT-09). `--serial <path>` skips detection and uses that device; a path that does not exist (yet) is `Degraded` and retried like OUT-21, not a startup error. `--no-serial` disables the node.
- **OUT-18** *(later)* On a clean shutdown the daemon sends three packets with the Stream_Terminated option bit per sACN node. Needs signal handling in the daemon.
- **OUT-19** *(later)* E1.31 universe discovery packets (universe 64214) every 10 s.

### Names for nodes (IDEA-35 batch F, P1-40; approved by owner 2026-11-10)
- **OUT-42** **A node has a name** (F4). Each node gains `name`, 0 to 32 characters, empty by default. It is saved in the show
  (schema 14, SHW-04; an older show loads with every name empty), taken by `output.add` and `output.edit` (OUT-34), and carried in the
  snapshot and deltas (OUT-33). The Output screen (OUT-37) gets a Name column, edited in place. Where a node is named for a person, in
  the OUT-30 log lines, the status-bar detail and the warnings, a node with a name reads `Kerk Eurolite (serial #3)`, and one without
  stays `serial #3`. Tests `out_42_…`.

### Tests never send DMX (TST-01; IDEA-35 batch J, P1-43 question 1; approved by owner 2026-11-15)
Found in the FIL-01..03 run: daemon tests that start the Demo show with Art-Net on put Demo values on the owner's network,
where real lamps may listen (the Demo show's fixtures on 9–150 light real lamps, `STATE.md`).
- **OUT-43** Every test that starts `cmdmx-daemon` passes `--no-artnet --no-sacn --no-serial`. One test,
  `out_43_tests_send_no_dmx`, reads every file in `cmdmx-daemon/tests/` and fails when a daemon start there lacks one of the
  three flags, naming the file and line. Today `client_loss`, `lock`, `message_history`, `remote` and `surface` start the
  Demo with Art-Net on, `message_history` with serial on too, and `late_tick` with sACN on.
  *Loopback exception (owner, 2026-11-15, in the TST-01 build):* a test that must see real frames (IPC-44, IPC-50, OUT-40)
  or a real node change (IPC-52) starts the daemon first with all three flags, points the node at a destination no lamp
  can hear (127.0.0.1, or a serial port that does not exist; the Demo's serial `auto` node is disabled), ends that run
  with SIGTERM (REL-14 writes the show), and starts again with only that one kind on. That second start carries the
  comment `// OUT-43: loopback` inside its builder; the scan accepts it when it lacks exactly one flag and the same file
  also has a start with all three, so no frame ever leaves the Mac.

### RDM over Art-Net (IDEA-54, P1-45; approved by owner 2026-12-01)
Titan: "an RDM-enabled Art-Net node, the XLR connectors do not support RDM". Art-Net 4's ArtTodRequest, ArtTodData, ArtTodControl and
ArtRdm; ANSI E1.20 for the RDM messages. Packets are built and parsed in `cmdmx-protocols` (pure); the daemon sends and listens.
- **OUT-44** **Discover** (P1-45 question 7). `rdm.discover {node?}` sends ArtTodControl (flush) and ArtTodRequest for every universe of
  each enabled Art-Net node (or the one named), collects the UIDs of ArtTodData, and asks each device through ArtRdm GET
  DEVICE_INFO (model, footprint, personality, personality count, start address), MANUFACTURER_LABEL and DEVICE_MODEL_DESCRIPTION.
  The answer goes to the asker as `{"type":"rdm","devices":[{"uid":"4150:0000002A","node":1,"universe":1,"manufacturer":"…",
  "model":"…","address":17,"footprint":12,"personality":2,"personalities":3,"patched":201}]}` (`patched` the fixture at that
  address, else null), and again when a device changes. A device that does not answer within 2 s is listed with what is known.
  Not refused while locked; nothing to undo. Tests `out_44_…` against a simulated node on 127.0.0.1 (OUT-43: no real DMX).
- **OUT-45** **Set** (P1-45 question 7). `rdm.identify {uid, on}`, `rdm.address {uid, address}` and `rdm.personality {uid,
  personality}` send ArtRdm SET IDENTIFY_DEVICE, DMX_START_ADDRESS and DMX_PERSONALITY; the device's ACK updates the list, a NACK
  or no answer within 2 s is a warning naming the device. They change the fixture, not the show: no undo step; refused while locked.
  Moving a patched fixture's device does not move its patch; the list shows the two apart. Tests `out_45_…` on the simulated node.

## Hardware checklist
`tests/hardware/output.md` covers OUT-03/04/06/09/20..23 on the owner's network and Eurolite MK2. P1-18 adds lines for OUT-29/31: a fixture on universe 2 seen on Art-Net and sACN universe 2 in a monitor while universe 1 keeps going, a node disabled and enabled without the others dropping a frame, and the Eurolite chosen on the Output screen surviving a daemon restart.

## Tests (P1-18)
Core (pure, in `cmdmx-core::show` and the engine): OUT-13/27 round trip and migration golden files, OUT-25/26 defaults and auto lines (scenario steps with an `outputs` expectation), OUT-28 refusals, undo of `output.*` and of a patch add that added nodes. Daemon: OUT-29 reconcile with fake nodes (unchanged nodes keep their thread and sequence), OUT-32 flags in `tests/command_line.rs`, OUT-33..35 over IPC. App (OUT-36/37): a manual checklist, `swift build` is the gate.

## Owner decisions (P1-18, 2026-10-22: all six as proposed)
1. Art-Net per new universe on or off by default (Titan: off, sACN on)? Proposed: on (OUT-25).
2. Nodes added automatically when a universe gets its first fixture, or Titan's fixed 16 lines that always send? Proposed: automatic (OUT-26).
3. Serial port stored in the show (travels with the show, Titan) or per Mac in the daemon's state file? Proposed: in the show; a missing port is Degraded (OUT-13, OUT-31).
4. Remove the config flags and keep only the `--no-*` kill switches? Proposed: yes (OUT-32).
5. Several serial interfaces (one per universe) allowed? Proposed: yes, `auto` at most once (OUT-31).
6. Output edits undoable like patch edits? Proposed: yes (OUT-34).

## Build tasks (`BACKLOG.md`, sized after approval)
- **VS6-01** Core: `output` in the show (schema 6, migration 5 → 6), node model, defaults, auto lines on patch edits, checks, undo (OUT-13, 25..28).
- **VS6-02** Daemon: nodes from the show, one frame per line, reconcile on change, flags, `output.*` and `output.ports` over IPC, OUT-23 hint (OUT-23, 29..35); hardware checklist lines.
- **VS6-03** App: protocol dots in the status bar and the Output screen (OUT-36/37); manual run.
