# MCU-01

Status: gate3: `tests/hardware/bcf2000.md`
Size: M
Group: calm-messages
Spec: CTL-77, CTL-78

Control and daemon: the Mackie host connection query decoded, full feedback on it, the Mackie Control profile for a device with nothing else; `ctl_77_…`, `ctl_78_…`; the manual on reaching slots 9 and up; `tests/hardware/bcf2000.md` lines for the owner's BCF2000 over DIN MIDI.

## Owner
The BCF2000 over DIN MIDI through the H4MIDI-WC (`tests/hardware/bcf2000.md`, *Behind a MIDI interface*):
power-cycle it with faders up; remove its entry from `state.json`, enable it again, then power-cycle it.
