# RDM checklist — patching by RDM on a real Art-Net node (XTR-07: UI-97, OUT-44, OUT-45, PAT-51)

Gate 3: only the owner ticks these. Copy to `tests/hardware/runs/<date>-XTR-07.md` for a run.

The engine and the RDM tab were checked against a simulated node (`tests/manual/runs/2026-12-02-XTR-06.md`,
`tests/manual/runs/2026-12-02-XTR-07.md`). This run checks them on real gear. It waits for an RDM-enabled Art-Net node,
a purchase of its own (P1-45 question 7): the Eurolite USB-DMX512 PRO cannot carry RDM.

Setup at home (never the real rig):
- An RDM-enabled Art-Net node on the network, its DMX port on universe 1 (note make, model and firmware: ______), and at
  least one RDM fixture on its XLR (note make and model: ______). If you have a second RDM fixture, put it on the same line.
- The node's IP set on the Output screen (an Art-Net output on line 1). Note its IP: ______
- Lightkey quit (it sends Art-Net itself).
- The bundled app from `scripts/bundle-app.sh`, engine with `--show-dir /tmp/…`, so the real shows stay untouched. An empty
  show, or one without fixtures on the fixtures' addresses.

## Discover (OUT-44)
- [ ] Patch › **RDM** › **Discover**: within a few seconds a row per RDM fixture, with its UID, node, universe 1, the maker
      and model the fixture reports, its address and its mode as "n of m · c ch"
- [ ] Unplug the XLR of one fixture, **Discover**: its row is gone; plug it back, **Discover**: it is back
- [ ] While Discover runs, a running fade or a fader on another fixture does not stutter

## Set (OUT-45)
- [ ] **Identify** on a row: the fixture flashes or shows its identify pattern, the button lights; again: it stops
- [ ] Type another start address in the Address cell and press Return: the fixture's own display (or menu) shows it, and
      the row keeps it after **Discover**
- [ ] Pick another mode in the Mode cell: the fixture's display shows it, the row's channel count follows
- [ ] An address of 513: refused with a message, the fixture keeps its address
- [ ] Lock the console: Identify, Address and Mode are refused with "Console is locked"; Discover still works. Unlock

## Patch by RDM (PAT-51)
- [ ] A fixture whose type is in the library: select its row, **Patch selected**: it lands in the Fixtures tab at its own
      universe and address, in the mode with its channel count; its row says its number under *Patched as*
- [ ] Faders or the programmer move the fixture as its profile says
- [ ] A fixture the library does not know: **Patch selected** is refused naming it. Pick a type and mode in the Add panel
      above, **Patch selected as …**: it is patched as that type
- [ ] **Patch all** with every fixture already patched: refused as an overlap, nothing changes
- [ ] Undo after a Patch: the fixtures are gone again; **Discover** shows them unpatched

## What was seen
Node and fixtures, whether each step held, and anything the node did differently from the simulated one (the port it
answers from, missing labels, slow answers): ______

Result: pass / fail. Open points go into the run file with `→` the backlog row they make.
