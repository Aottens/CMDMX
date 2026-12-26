# CMDMX — State
The handoff, one screen: what is true now, what is next, what waits for whom. What was built is in `BACKLOG.md`, what
works in `README.md`; live in `scripts/dashboard.py`. `scripts/check-tracking.py` checks it in CI (`tracking.md`).

## Now
- Phase 1: a well-working general DMX console. Three services, Christmas included, ran on it (owner).
- The church runs on CMDMX; Lightkey stays installed there. Builds resumed (owner, 2026-12-21); `AUTOMERGE` is on.
- Phase 10, the open-hardware desk (IDEA-23), runs beside phase 1 in its own PRs; HWB-01's parts are on the desk.

## Next
1. The service candidate (REL-26), with Easy on a tablet in it (IDEA-06; the owner's iPads: WRB-05 below).
2. Before 1.0 (owner): the Effect window (FIX-192, then FXL-01..05) and effects that dip (DIP-01..03); FIX-139 and 140.
   Then an LD run on its candidate (REL-35) and 1.0 on the owner's word; a patch: REL-26 below.
3. Program *Kerk* at home on Art-Net by asking the assistant, with the owner (`assistant.md`), on the service candidate.
4. The timeline (`timeline.md`): TLB-03, FIX-153, FIX-130; no release waits. A surface on its own page: SPG-01.
5. Fixture extras wait on XTR-07's run below; the lamps blackout passes by on LIB-08 and LIB-47 (*Owner to decide*).
6. The service candidate carries CMDMXVIZ as a preview (60 fps measured with the Demo rig) and a second Mac (IDEA-77).

## Waiting on the owner
Runs only the owner can do (gate 3):
- VS4-07 the rest of the DMG's run on the church Mac (`tests/hardware/release.md`): it is installed, the lines of the
  first service are ticked. VS8-01 rides along: the shows move to `~/Documents/CMDMX/Shows` there (BRD-08).
- FIL-03 on the Eurolite: Open keeps this Mac's output (`tests/hardware/church.md`); not reported in the first service.
- SPF-03 a real sleep during a running fade on the Eurolite and Art-Net (`tests/hardware/sleep.md`).
- VS8-08 the notarised install (`tests/hardware/release.md`): needs the Apple Developer account first.
- XTR-07 patching by RDM (`tests/hardware/rdm.md`): buy an RDM-enabled Art-Net node first (the Eurolite has no RDM).
- MCU-01 the BCF2000 over DIN MIDI through the H4MIDI-WC (`tests/hardware/bcf2000.md`, *Behind a MIDI interface*):
  power-cycle it with faders up; remove its entry from `state.json`, enable it again, then power-cycle it.
- WRB-05 Easy on a tablet on the old iPad mini and a current one (`tests/hardware/easy-tablet.md`), at home, any show.
- LNK-05 the owner's Mac on the church Mac's console, Art-Net only, *Kerk* (`tests/hardware/two-macs.md`).
- HWB-01 the USB-MIDI box (`tests/hardware/hw-box.md`): the parts are in; wire it as its Wiring section shows.
- HWB-10 the screen flap (`tests/hardware/flap.md`): print it (`cad/klep/README.md`); the rest needs the screen.

Programming and small checks:
- In the next DMG, tick *App icons* in `tests/hardware/release.md` (CMDMX and CMDMXVIZ in the Dock).
- Program the service in *Kerk* at home on Art-Net as `tests/hardware/church.md` asks (steady looks, *Front band*,
  *Front spreker*), by asking the assistant, and say which fresnels are band and speaker.
- With a Stream Deck or the BCF2000 on the desk, tick *Programming from a surface* and *Lock from a surface* in
  `tests/hardware/streamdeck.md`, and its new Unfold line under *On-screen deck* (a ⌥-drop while unfolded).
- Tick the open lines of `tests/manual/selection-orders.md`, Stap 2 and 10 of `tests/manual/plan.md` (⌘-drop,
  ⌥-pan, accessibility), *By hand* in `tests/manual/zones-3d.md` and, with a second screen, Stap 6 of
  `tests/manual/plan-window.md`; the next *Import GDTF* run in `tests/manual/app-patch.md` also checks the sheet fixes.
- In CMDMXVIZ, Stap 90, 93, 94, 96, 97, 99 (keys, Import) and 127 (**P**, Demo at full) of `tests/manual/visualiser.md`.
- HWB-11 the top plate (`tests/hardware/top-plate.md`), the 1.5 mm engraving plate: on the first strip, now, which
  backing is stiff enough? The key steps wait for Laserlokaal's recut (acrylic's key windows): which MX hole clips?

## Blocked
- Nothing.

## Owner to decide
- FIX-78: Undo on Mac 1 of Mac 2's step asks "done before this app opened?" (`EngineClient.swift:1987`, UI-79): fix how?
- VIS-88: truss 4 m above the deck's top or the spot (`tools.rs:287`)?
- VIS-97: *Pattern*, *Rot Wheel*, "Cycle gobos" as gobos too (`gobo.rs:12`)? VIS-16: mix a spot's two colour wheels?
- LIB-08: 41 lamps with only white or UV LEDs stay lit under blackout (`qlcplus.rs:388`): a virtual dimmer? Advice: yes.
- LIB-47: a dimmer per side (MARQ Gesture Beam Wash 102, 7 channels) stays lit: let blackout reach both? Advice: yes.
- LIB-31: is a GDTF part with only a dimmer, or with hue, also a cell? The MAC 401 and StrobeX lose theirs (LIB-45).
- ZNB-06: may the notarised build give `cmdmx-media` `disable-library-validation` (REL-17: none) so it loads NDI?
- AST-02: the assistant cannot read zones, media or the Easy view, yet may change them: let it read them? Advice: yes.
- CTL-16: a Flash held on a surface that is unplugged stays on until that button is used again: let go? Advice: yes.
- REL-26 names no patch series for the release installed now (`specs/modules/release.md:48`, #327): name one or none.
- Buy the HWB-10 screen (Waveshare 15.6" HDMI, €170–240)? Apple Developer Program: when, and as whom (VS8-08)?
- Port 7320: dashboard, phone remote (TRB-03). IDEA-88: hosting, mail, brand phase 7. Phases: IDEA-10, 29, 30, 47, 49.
- ARV-05: may a spec change no operator notices merge by itself (`choices.md`)? Advice: not yet, after twenty PRs.
- Contributor agreement (`BACKLOG.md`, open questions): CLA with assignment, or DCO plus a grant? Before outside code.

## Good to know
- *Kerk* (owner, 2026-12-11): deck 10 × 5 × 0.6 m (height assumed), trusses on both edges 4.5 m up, room ~16 × 20 × 4.5.
- On the desk: Eurolite USB-DMX512 PRO MK2 (`--serial <path>`) with six dimmers (185–190) and an RGBL par (361–364);
  Stream Deck Original (15 keys); the BCF2000 over DIN MIDI (H4MIDI-WC; its USB out is dead on this Mac).
- Manual runs use `--show-dir /tmp/…`; never run the Demo show on the real rig (its fixtures on 9–150 light lamps).
- App PRs: `app-cpu.sh` (UI-70), `app-click.sh` (UI-110), live values on layers (UI-71). `cargo clean` after a task.
