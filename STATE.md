# CMDMX — State
The handoff, one screen: what is true now and what is next. What waits for whom, the open tasks and the decisions are
files in `records/`. `scripts/records.py` shows them together, `scripts/dashboard.py` does so live (`records.md`).

## Now
- Phase 1: a well-working general DMX console. Three services, Christmas included, ran on it (owner).
- The church runs on CMDMX; Lightkey stays installed there. `AUTOMERGE` is on.
- CMDMX was set beside grandMA3, Eos and MagicQ on three areas (`docs/research/console-comparison-*.md`, the short
  versions end in `-nl`). The owner answered all three.
- **The building stop is lifted for five steps only** (owner, 2027-01-02); new functions and other fixes wait until
  the effects release is out. Phase 10, the open-hardware desk (IDEA-23), goes on in its own PRs; its parts are there.

## Next
1. The five steps, one after the other, each its own build (`records/groups/compared.md`): what darkens a lamp (CMP-01),
   looks that relieve each other on a timeline (FIX-316), a level ends a wave (CMP-02), a Go in one fade (FIX-291), and
   the group `proven`. Before CMP-02 a look at the show on the church Mac.
2. Then a new candidate with its LD run (REL-35), and the effects release. No release between CMP-02 and FIX-291, and
   none with the repair in it that CMP-01 takes out. For the owner: Easy on his iPads (WRB-05).
   The recheck of all decisions (`docs/research/decisions-recheck-brief.md`) may run beside it, on his word.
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
