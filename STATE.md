# CMDMX — State

The handoff, one screen: what is true now, what is next, what waits for whom. No history: what was built is in
`BACKLOG.md`, what works in `README.md`. See it live with `scripts/dashboard.py`. `scripts/check-tracking.py`
fails CI when this file drifts from `BACKLOG.md` (`specs/modules/tracking.md`).

## Now
- Phase 1: a well-working general DMX console. Its finish line is a real Sunday service on CMDMX (VS4-03).
- The church keeps running on Lightkey until Christmas, then on CMDMX (owner, 2026-11-06).
- IDEA-35 batches D, E, F, G, I (behaviour that differs from Titan) and J are complete; schema 15 holds batch I's keys.
- Phase 10, the open-hardware desk (IDEA-23), runs beside phase 1 in its own PRs; HWB-01's parts are on the desk.

## Next
1. Easy on a tablet (IDEA-06, `remote.md`): the engine serves it; WRB-03..05 next; then the service candidate (REL-26).
2. The first service on it (VS4-07, VS4-03 below), a volunteer perhaps in Easy (IDEA-83); 1.0 if it goes well.
3. Program *Kerk* at home on Art-Net by asking the assistant, with the owner (`assistant.md`), on the service candidate.
4. Zones (IDEA-63, IDEA-65) play video, NDI and the media library, stand in space and fill volumes, set in the app.
5. Fixture extras wait on XTR-07's run below; a deck key's ⌥-drop while unfolded waits on the Stream Deck lines below.
6. The service candidate also carries CMDMXVIZ as a preview (next FIX-114) and a second Mac (IDEA-77; LNK-05 below).
7. Auto-review (IDEA-57): `AUTOMERGE` is on, so a green PR merges itself; amber and red stay the owner's.

## Waiting on the owner
Runs only the owner can do (gate 3):
- VS4-03 the first service on CMDMX, Lightkey as fallback: pick a Sunday. It needs VS4-07 first and the programming
  below (`tests/hardware/church.md`); the same run checks FIL-03 on the Eurolite (Open keeps this Mac's output).
- VS4-07 the service candidate's DMG, once cut, on the church Mac, not in a service week (`tests/hardware/release.md`).
  VS8-01 rides along: the shows move from the old folder to `~/Documents/CMDMX/Shows` there (BRD-08).
- SPF-03 a real sleep during a running fade on the Eurolite and Art-Net (`tests/hardware/sleep.md`).
- VS8-08 the notarised install (`tests/hardware/release.md`): needs the Apple Developer account first.
- XTR-07 patching by RDM (`tests/hardware/rdm.md`): buy an RDM-enabled Art-Net node first (the Eurolite has no RDM).
- MCU-01 the BCF2000 over DIN MIDI through the H4MIDI-WC (`tests/hardware/bcf2000.md`, *Behind a MIDI interface*):
  power-cycle it with faders up; remove its entry from `state.json`, enable it again, then power-cycle it.
- LNK-05 the owner's Mac on the church Mac's console, Art-Net only, *Kerk* (`tests/hardware/two-macs.md`).
- HWB-01 the USB-MIDI box (`tests/hardware/hw-box.md`): the parts are in; wire it as its Wiring section shows.
- HWB-10 the screen flap (`tests/hardware/flap.md`): print it (`cad/klep/README.md`); the rest needs the screen.

Programming and small checks:
- Program the service in *Kerk* at home on Art-Net as `tests/hardware/church.md` asks (steady looks, *Front band*,
  *Front spreker*), by asking the assistant, and say which fresnels are band and speaker.
- With a Stream Deck or the BCF2000 on the desk, tick *Programming from a surface* and *Lock from a surface* in
  `tests/hardware/streamdeck.md`, and its new Unfold line under *On-screen deck* (a ⌥-drop while unfolded).
- Tick the open lines of `tests/manual/selection-orders.md`, Stap 2 and 10 of `tests/manual/plan.md` (⌘-drop,
  ⌥-pan, accessibility), *By hand* in `tests/manual/zones-3d.md` and, with a second screen, Stap 6 of
  `tests/manual/plan-window.md`; the next *Import GDTF* run in `tests/manual/app-patch.md` also checks the sheet fixes.
- In CMDMXVIZ, Stap 90, 93, 94, 96, 97 and 99 (keys, Import) of `tests/manual/visualiser.md`.
- HWB-11 the top plate (`tests/hardware/top-plate.md`), the 1.5 mm engraving plate: on the first strip, now, which
  backing is stiff enough? The key steps wait for Laserlokaal's recut (acrylic's key windows): which MX hole clips?

## Blocked
- Nothing.

## Owner to decide
- FIX-78: Undo on Mac 1 of Mac 2's step asks "done before this app opened?" (`EngineClient.swift:1987`, UI-79): fix how?
- VIS-88: a truss hangs 4 m above the deck's top, or above the spot (`cmdmx-scene/src/tools.rs:287`, #542, plausible)?
- VIS-97: *Pattern*, *Rot Wheel*, "Cycle gobos" as gobos too (`gobo.rs:12`)? VIS-16: mix a spot's two colour wheels?
- FIX-112: blackout and masters pass 193 QLC+ lamps by: approve LIB-47..51? Four questions in `fixture-library.md`.
- LIB-31: is a GDTF part with only a dimmer, or with hue, also a cell? The MAC 401 and StrobeX lose theirs (LIB-45).
- ZNB-06: may the notarised build give `cmdmx-media` `disable-library-validation` (REL-17: none) so it loads NDI?
- REL-26 names no patch series for the release installed now (`specs/modules/release.md:48`, #327): name one or none.
- Buy the HWB-10 flap screen: Waveshare 15.6" HDMI LCD (H), €170–240, Eckstein or Welectron (EU stock).
- Apple Developer Program: when, and as Colourmotion or as an individual; unlocks VS8-08 and VS8-10.
- The dashboard's port: it shares 7320 with the phone remote's default (TRB-03). The website's domain name. Find the
  Colourmotion logo (VS8-02). Phases of IDEA-10, 29, 30, 47, 49. Licence (`BACKLOG.md`, open questions; IDEA-21).

## Good to know
- *Kerk* (owner, 2026-12-11): deck 10 × 5 × 0.6 m (height assumed), trusses on both edges 4.5 m up, room ~16 × 20 × 4.5.
- On the desk: Eurolite USB-DMX512 PRO MK2 (`--serial <path>`) with six dimmers (185–190) and an RGBL par (361–364);
  Stream Deck Original (15 keys); the BCF2000 over DIN MIDI (H4MIDI-WC; its USB out is dead on this Mac).
- Manual runs use `--show-dir /tmp/…`; never run the Demo show on the real rig (its fixtures on 9–150 light lamps).
- App PRs: `scripts/app-cpu.sh` (UI-70), live values on layers (UI-71). CI's Rust is newer; `cargo clean` after a task.
