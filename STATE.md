# CMDMX — State
The handoff, one screen: what is true now and what is next. What waits for whom, the open tasks and the decisions are
files in `records/`. `scripts/records.py` shows them together, `scripts/dashboard.py` does so live (`records.md`).

## Now
- Phase 1: a well-working general DMX console. Three services, Christmas included, ran on it (owner).
- The church runs on CMDMX; Lightkey stays installed there. Builds resumed (owner, 2026-12-21); `AUTOMERGE` is on.
- Phase 10, the open-hardware desk (IDEA-23), runs beside phase 1 in its own PRs; HWB-01's parts are on the desk.

## Next
1. The one rule for looks is built, timeline included (ENG-28..33). The effects release still waits (owner) for a shape
   that takes over from a level (FIX-291), random shows for colour and movement and a run of hours (group `proven`);
   then a new candidate with its LD run (REL-35). Other fixes: one fix block per release (ARV-14).
   For the owner: Easy on his iPads (WRB-05).
2. Before 1.0 (owner): FIX-139; then the LD run (REL-35), his word; a defect in use: a new version (REL-26).
3. Program *Kerk* at home on Art-Net by asking the assistant, with the owner (`assistant.md`), on the service candidate.
4. Releases get themes (`DECISIONS.md`, 2026-12-26): effects, playing live (SPG-01), timeline (TLB-03).
5. Fixture extras wait on XTR-07's run.
6. The service candidate carries CMDMXVIZ as a preview (60 fps measured with the Demo rig) and a second Mac (IDEA-77).

## Good to know
- *Kerk* (owner, 2026-12-11): deck 10 × 5 × 0.6 m (height assumed), trusses on both edges 4.5 m up, room ~16 × 20 × 4.5.
- On the desk: Eurolite USB-DMX512 PRO MK2 (`--serial <path>`) with six dimmers (185–190) and an RGBL par (361–364);
  Stream Deck Original (15 keys); the BCF2000 over DIN MIDI (H4MIDI-WC; its USB out is dead on this Mac).
- Manual runs use `--show-dir /tmp/…`; never run the Demo show on the real rig (its fixtures on 9–150 light lamps).
- App PRs: `app-cpu.sh` (UI-70), `app-click.sh` (UI-110), live values on layers (UI-71). `cargo clean` after a task.
