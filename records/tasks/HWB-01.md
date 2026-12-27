# HWB-01

Status: gate3: `tests/hardware/hw-box.md`
Size: M
Group: hardware
Spec: HW-14, 16, 17, 18, 20, 22, 30, 32, 33, 61, 62, 70

USB-MIDI box: Rust firmware on a Pico 2 with two motorised Bourns PSM faders (touch sense, stall stop), four RGB keys and one optical encoder, enumerating as `CMDMX Desk` with the HW-20 wire map; learned on the Mac, it plays faders 1–2, `upper`/`lower` and wheel 1 with LED feedback; checklist `tests/hardware/hw-box.md`.

## Owner
The USB-MIDI box (`tests/hardware/hw-box.md`): the parts are in; wire it as its Wiring section shows.
