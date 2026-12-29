# HWB-01

Status: gate3: `tests/hardware/hw-box.md`
Size: M
Group: hardware
Spec: HW-14, 16, 17, 18, 20, 22, 30, 32, 33, 61, 62, 70

USB-MIDI box: Rust firmware on a Pico 2 with two motorised Bourns PSM faders (touch sense, stall stop), four RGB keys and one optical encoder, enumerating as `CMDMX Desk` with the HW-20 wire map; learned on the Mac, it plays faders 1–2, `upper`/`lower` and wheel 1 with LED feedback; checklist `tests/hardware/hw-box.md`.

## Owner
The USB-MIDI box (`tests/hardware/hw-box.md`): order the wires under *Still to buy* (about €14) and say when they are in; the
printed box is already there. Then Claude walks you through it: 8 steps of building, each with its own test, and then the console.

## Built
2026-12-29: the checklist says step by step what goes where, what to measure and what Claude sees, with a picture per
step (`tests/hardware/hw-box/wiring.py` makes the pictures and the wire tables from one list and checks it against
`main.rs`), a MIDI tool for the steps before the console (`midi.swift`) and the printed box that holds it all, until now
only in Fusion (`cad/testbox/`). Mended after the datasheets: the motor's `B` goes to `AO1`/`BO1` and `A` to `AO2`/`BO2`
(it would have driven the wrong way), and the chip's unused inputs 4, 10 and 13 go to ground too. The firmware did not
change.
