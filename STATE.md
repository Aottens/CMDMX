# CMDMX — State
The handoff, one screen: what is true now and what is next. What waits for whom, the open tasks and the decisions are
files in `records/`. `scripts/records.py` shows them together, `scripts/dashboard.py` does so live (`records.md`).

## Now
- Phase 1: a well-working general DMX console. Three services, Christmas included, ran on it (owner).
- The church runs on CMDMX; Lightkey stays installed there. `AUTOMERGE` is on.
- **Nothing is built on the console now** (owner, 2027-01-01), fix blocks included, until the two studies below have
  reported: what they find may change what has to be made.
- That stop does not hold for phase 10, the open-hardware desk (IDEA-23): it goes on in its own PRs (owner);
  HWB-01's parts are on the desk.

## Next
1. The owner's order (2027-01-01). The one rule for looks is on `main`, timeline included (ENG-28..33). Then the
   sessions in the project are cleaned up. Then, on his word, two studies: CMDMX's functions set against grandMA3,
   Eos and MagicQ (`docs/research/console-comparison-brief.md`) and all decisions gone through again
   (`docs/research/decisions-recheck-brief.md`).
2. The effects release waits (owner) for FIX-316: his answer is still open (`records/owner/`), and the comparison
   looks at the same sentence of ENG-33 first. After the studies it also waits for a shape that takes over from a
   level (FIX-291), random shows for colour and movement and a run of hours (group `proven`); then a new candidate
   with its LD run (REL-35). Other fixes: one fix block per release (ARV-14).
   For the owner: Easy on his iPads (WRB-05).
3. Before 1.0 (owner): FIX-139; then the LD run (REL-35), his word; a defect in use: a new version (REL-26).
4. Program *Kerk* at home on Art-Net by asking the assistant, with the owner (`assistant.md`), on the service candidate.
5. Releases get themes (`DECISIONS.md`, 2026-12-26): effects, playing live (SPG-01), timeline (TLB-03).
6. Fixture extras wait on XTR-07's run.
7. The service candidate carries CMDMXVIZ as a preview (60 fps measured with the Demo rig) and a second Mac (IDEA-77).

## Good to know
- *Kerk* (owner, 2026-12-11): deck 10 × 5 × 0.6 m (height assumed), trusses on both edges 4.5 m up, room ~16 × 20 × 4.5.
- On the desk: Eurolite USB-DMX512 PRO MK2 (`--serial <path>`) with six dimmers (185–190) and an RGBL par (361–364);
  Stream Deck Original (15 keys); the BCF2000 over DIN MIDI (H4MIDI-WC; its USB out is dead on this Mac).
- Manual runs use `--show-dir /tmp/…`; never run the Demo show on the real rig (its fixtures on 9–150 light lamps).
- App PRs: `app-cpu.sh` (UI-70), `app-click.sh` (UI-110), live values on layers (UI-71). `cargo clean` after a task.
