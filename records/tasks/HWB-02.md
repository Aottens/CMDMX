# HWB-02

Status: todo
Size: L
Group: hardware
Spec: HW-10..18, 24, 30, 31, 37

Playback strip: KiCad PCB (two motorised Bourns PSM faders, touch sense, four RGB keys, a display per fader, RP2350, RS485) and strip firmware; checklist passed on one assembled strip. Needs HWB-01, and a spec step first that picks the display and how legends reach it (HW-24, IDEA-70). Before ordering: the box's fader has taper `B2`, which by its datasheet does nothing over about the first and last 10 % of its travel (`B1` about 5 %); step 6 of `tests/hardware/hw-box.md` measures it.
