# USB-MIDI box checklist — CMDMX Desk on a Pico 2 (HWB-01, HW-14, 16, 17, 18, 20, 22, 30, 32, 61)

Gate 3: only the owner ticks these. Copy to `tests/hardware/runs/<date>-HWB-01.md` for a run.
Firmware: `subprojects/hardware/firmware/` (`box/`), wire map
[`wire-map.md`](../../subprojects/hardware/firmware/wire-map.md). The box needs no software
change: it is learned on the Mac (CTL-25).

**How it goes.** Building is 8 steps, each tested before the next; then the console joins (from *Learn on the Mac*).
Claude flashes, watches the MIDI, sends to the box and says what it sees, with the count in every message ("Stap 3/8").
The owner does what needs hands: placing wires, measuring, pressing, turning. Nothing is plugged in before the owner
says the wires are in.

## Parts
On the desk since 2026-11-25 (DigiKey order of 2026-11-08; the switches from Amazon.nl, DECISIONS 2026-11-08):
- [ ] 2 × **Bourns PSM01-082A-103B2** motorised fader, 100 mm, 10 kΩ, 10 V motor, touch track
- [ ] 1 × **Bourns EM14A0D-C24-L064N** optical encoder, 64 PPR, no detent, 1/4" shaft
- [ ] 1 × **Raspberry Pi Pico 2 H** (SC1632, headers fitted)
- [ ] 1 × **Adafruit 2448** TB6612FNG motor driver board, with a loose strip of header pins
- [ ] 1 × **Adafruit 1426** NeoPixel Stick, 8 RGB LEDs; the firmware lights the first four
- [ ] 1 × **SN74AHCT125N** level shifter, DIP-14
- [ ] 1 × **470 µF / 16 V** electrolytic capacitor
- [ ] **CHERRY MX Experience Box**, 10 different switches; no key caps in it

In the drawer (owner, 2026-12-29): a breadboard with 830 holes, male-male jumpers, thin flexible wire, the resistors
(2 × 1 MΩ, 2 × 10 kΩ, 2 × 20 kΩ, 1 × 330 Ω), a micro-USB **data** cable, soldering iron and solder, heat shrink, a
multimeter and leads for the bench supply.
- [ ] Count them: **29 male-male jumpers** (16 whole, 11 that lose one pin, 2 to cut in half). Those 11 must be 20 cm:
      from key 1 or the LED stick to its hole is 10 to 15 cm
- [ ] Countersunk screws (flat on top, as the lever passes over them): **4 × M3 × 10** for the plate and
      **4 × M3 × 5** for the faders. Not in the drawer: any hardware shop has them

### Still to buy
One order at Kiwi Electronics (kiwi-electronics.com, a Dutch shop, so no import), seen on 2026-12-29, incl. VAT:

| What | For | Price | Stock |
| --- | --- | --- | --- |
| [Silicone jumpers male-female, 20 cm, 24 AWG, 40 pieces](https://www.kiwi-electronics.com/en/silicone-jumperwires-40-pack-m-f-20cm-10752) | 12 wires: per fader `1 2 3 T` and the motor `A B` | €4.22 | 40 |
| [Solid wire 22 AWG, 10 m, red](https://www.kiwi-electronics.com/en/solid-core-wire-spool-10m-22awg-red-3991) | the 10 V plus (about 25 cm) | €2.77 | 129 |
| [Solid wire 22 AWG, 10 m, black](https://www.kiwi-electronics.com/en/solid-core-wire-spool-10m-22awg-black-3993) | the 10 V minus, and 9 short bridges to the − rails | €2.77 | 118 |

Together €9.76, and shipping from €4.22: about **€14**. The same at TinyTronics is about €7, but its jumpers do not
say how thick they are, and these carry the motor. Bourns itself puts 26 AWG on this motor; 24 and 22 AWG are thicker,
so they carry the 1 A (and the 2 A of step 8) with room to spare.

Not needed to wire or test, only for a fair comparison of the switches: ten blank MX key caps. No Dutch shop with a
small bag was found; [keycapsss.com](https://keycapsss.com/DSA-Blank-PBT-1U-Keycaps-for-MX-Switches/KC10097-WH)
(Germany, no import) has them at €0.80 each, stock over 10, shipping not shown.

## The box: already printed, with a place for everything
![The box with its parts](../../subprojects/hardware/cad/testbox/testbox.png)

The owner printed it in November and the switches fit (2026-11-14). Under the top plate: two faders, four keys, the
encoder and the LED stick. In the open tray beside it: the breadboard, with the Pico's plug to the back. Files, only for
a second one: `testbox-base.stl` and `testbox-panel.stl` in
[`cad/testbox/`](../../subprojects/hardware/cad/testbox/), and the STEP.

**In the box, the left of the breadboard pictures is the back**, and their top is the outer side, away from the faders.

### The keys: wires on their pins
| Way | Holds when pressed | Swap a switch | Soldering | Price |
| --- | --- | --- | --- | --- |
| **Wires on the switch's own pins, in the box's plate** | yes: the plate holds the switch, the wires carry nothing | lift it out of the plate, move two wires | 2 joints per switch, easy | €0 |
| Kailh hot-swap socket with wires | only as well as the glue: a socket is made to be soldered to a board, and pushing a switch in pushes the socket off | 1 second | 2 small joints per socket | about €10, 10–12 days |
| Board with a socket per key (Adafruit 4978) | yes, when the board is held up from below | 1 second | headers on every board | €22, 10–12 days |
| Board per key (SparkFun BOB-13773) | yes | no: the switch is soldered in | switch and headers | €27, 5–7 days |

Prices and times: Opencircuit, 2026-12-29.

**Chosen: the first.** It costs nothing and has the fewest parts that can come loose. Feeling a switch needs no wire, so
the three candidates and a fourth go in with wires, and the others are felt one by one in the hole of key 4.

## Dangers
- **10 V goes into the driver board's `+` hole and nowhere else.** On the Pico, a rail or a fader pin it destroys the
  Pico, and maybe the Mac's USB port. That is why it never touches the breadboard.
- **One ground.** The supply's minus, the Pico's GND and both − rails are one. Without it the driver does nothing
  sensible.
- **3.3 V on the top + rail, 5 V on the bottom + rail.** Fader pin `3` on 5 V destroys the Pico's analogue inputs.
- **The stripe on the 470 µF capacitor goes to −.** The other way round it gets hot and can burst.
- **The encoder's `A` and `B` are 5 V.** They reach the Pico only through 10 kΩ, with 20 kΩ to −.
- **Change wires only with everything off**: first the 10 V, then the USB cable. On: first USB, then the 10 V.

## The whole picture
![Everything](hw-box/all.svg)

The pictures and the wire tables below come from one list in `hw-box/wiring.py`, which stops when a pin differs from
`box/src/main.rs`. Change a wire there, never here.
- A hole is a letter and a number, as printed on the breadboard. In one column `a`–`e` are connected, and so are
  `f`–`j`.
- The names printed on the driver board and the parts count: if one sits in another place than in the picture, follow
  the name and tell Claude.
- A meter's points do not fit in the holes: put a loose jumper in the hole and measure on its other end.
- The long rails: any hole of the right rail will do. Go by the coloured line, not by whether it lies inside or outside.
- *Soldered jumper*: a male-male jumper with one pin cut off; that end is soldered to the part, the other pin goes in
  the breadboard.
- The colours are a help; another colour works as well.

## Step 1/8: solder, and fill the box
No power anywhere. Heat shrink over every joint that can touch another. The top plate is off, upside down on something
soft. Every wire goes through the nearest of the three notches to the breadboard's side.
- [ ] The breadboard fits in the tray (165 × 55 mm) with column 1 at the back, and the Pico's USB plug comes out there
- [ ] **Keys**: click MX2A Honey, MX Illuma Brown, MX2A Silent Red and one more in the plate. Seen from the front, key 1
      and 2 are at the back, 3 and 4 before them; 1 and 3 belong to fader 1. Which is where: ______________________
      Then a soldered jumper on each of the two metal pins. No plus or minus
- [ ] **LED stick**: a soldered jumper on `DIN`, `5VDC` and one `GND`, on the flat pads on the back, at the end that says
      **DIN** (not DOUT). There are no holes for wires. It hangs on the two printed pegs, LEDs in the slot and the
      `DIN` end at the back, so that the first four LEDs sit beside the keys; a drop of glue on the pegs
- [ ] **Encoder**: the pins are 1.27 mm apart and marked `- A 1 2 + B` on the back. Thin wire on `-`, `A`, `+` and
      `B`, 10 cm long, and half a jumper at its other end. At most 3 seconds and 370 °C per pin (datasheet). `1 2` stay
      empty: this type has no push switch. Then through the plate, nut on top
- [ ] **Driver board**: snap **9** header pins off and solder them in the row `Vcc` … `PWMA`. **Leave the hole `VM`
      empty**, so that no 10 V reaches the breadboard. On the other side 6 pins: `MOT.B`, `GND`, `GND`, `MOT.A`
- [ ] **Driver board, 10 V**: 25 cm red solid wire in the big hole `+` and black in the big hole `−`, beside `Vmotor`.
      Bare the far ends 1 cm and keep them apart
- [ ] **Faders**: try a male-female wire on pin `1`. It should slide on and stay when you pull gently. The connector is
      2.5 mm, the jumpers 2.54 mm, and the datasheet does not give the pin's thickness, so this is the test.
      Does not fit: stop, the counterpart is a `CH325` housing (Bourns' name for it)
- [ ] **Faders, room for the plugs**: with the box in front of you, the connectors point to the left. Hold fader 1 in its place with a wire on: between
      its connector and the box's left wall is 11 mm, and the plug with its bend must fit in that. Fader 2 has 20 mm.
      Too tight: stop and tell Claude; a window in that wall solves it
- [ ] **Faders in the plate**: motor to the front, 2 × M3 × 5 each. Slide the lever from end to end: it touches neither
      the slot nor a screw, and nothing rubs inside
- [ ] Per fader a male-female wire on `1 2 3 T` and on `B` and `A`, with a strip of tape at the loose end that says which
      (`F1 1`, `F2 B`). Tape the loose ends together per fader until their step
- [ ] Meter on beep: no beep between neighbouring pins of the encoder, the LED pads and the driver board
- [ ] Plate on the box, no wire pinched, and it lies flat. On paper the motors' two metal tabs end only 0.2 mm above the
      floor: if it rocks or stays up, tell Claude. Its screws wait until step 8

## Step 2/8: the Pico alone
![Step 2](hw-box/step-2.svg)

The Pico sits across the middle with its USB plug to the left: pin 1 in `c1`, pin 40 in `h1`.

<!-- wires 2 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 1 | male-male | hole **i5**, Pico pin 36, 3V3(OUT) | top **+** rail (3.3 V), near column 5 |
| 2 | male-male | hole **i3**, Pico pin 38, GND | top **−** rail (GND), near column 3 |
| 3 | male-male | hole **i1**, Pico pin 40, VBUS | bottom **+** rail (5 V), near column 1 |
| 4 | male-male | top **−** rail (GND), near column 61 | bottom **−** rail (GND), near column 61 |
<!-- end -->

- [ ] **Measure first** (no USB, beep): each rail beeps from its left end to its right end. If not, the rail is cut in
      the middle: bridge it with a short solid wire. No beep between any + and −, nor between the two + rails
- [ ] Claude: `cargo test` in `subprojects/hardware/firmware` passes. Once: `brew install picotool`
- [ ] Owner: hold **BOOTSEL** on the Pico while plugging it into the Mac. Claude: `picotool info -d` for the chip's
      revision (A2 or later: ______, see step 7), then `cargo flash`; the Pico restarts by itself
- [ ] Meter on DC volts, black on a − rail: top + rail **3.2–3.4 V** (______), bottom + rail **4.7–5.3 V** (______)
- [ ] Claude: the Mac shows **CMDMX Desk** with one in and one out port, no driver asked for (HW-20); in Audio MIDI
      Setup (Window › Show MIDI Studio) too. Name as listed: ________

*It does not work?* No drive or device at all: the cable only charges, take another. 5 V but no 3.3 V: pull the USB
cable at once, something shorts the top + rail. Flashed but no device: flash again with BOOTSEL held.

From here Claude watches with `swift tests/hardware/hw-box/midi.swift watch 60`, with CMDMX closed. Until step 6 the
open fader inputs send random fader values; Claude leaves those out.

## Step 3/8: the LEDs
![Step 3](hw-box/step-3.svg)

The chip sits across the middle at columns 42–48 with its notch to the left. Every input it does not use goes to −.

<!-- wires 3 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 5 | solid 22 AWG | hole **a42**, chip pin 1 | bottom **−** rail (GND), near column 42 |
| 6 | solid 22 AWG | hole **a45**, chip pin 4 | bottom **−** rail (GND), near column 45 |
| 7 | solid 22 AWG | hole **a46**, chip pin 5 | bottom **−** rail (GND), near column 46 |
| 8 | solid 22 AWG | hole **a48**, chip pin 7 | bottom **−** rail (GND), near column 48 |
| 9 | solid 22 AWG | hole **j43**, chip pin 13 | top **−** rail (GND), near column 43 |
| 10 | solid 22 AWG | hole **j44**, chip pin 12 | top **−** rail (GND), near column 44 |
| 11 | solid 22 AWG | hole **j46**, chip pin 10 | top **−** rail (GND), near column 46 |
| 12 | solid 22 AWG | hole **j47**, chip pin 9 | top **−** rail (GND), near column 47 |
| 13 | male-male | hole **h42**, chip pin 14 | bottom **+** rail (5 V), near column 41 |
| 14 | male-male | hole **i20**, Pico pin 21, GP16 | hole **b43**, chip pin 2 |
| 15 | 330 Ω | hole **c44**, chip pin 3 | hole **c50**, LED data |
| 16 | 470 µF, stripe to − | bottom **+** rail (5 V), near column 54 | bottom **−** rail (GND), near column 54 |
| 17 | soldered jumper | LED stick `DIN` | hole **a50**, LED data |
| 18 | soldered jumper | LED stick `5VDC` | bottom **+** rail (5 V), near column 52 |
| 19 | soldered jumper | LED stick `GND` | bottom **−** rail (GND), near column 52 |
<!-- end -->

- [ ] **Measure first** (no USB): no lasting beep between the bottom + and − rail (a short beep while the capacitor
      fills is fine). Look once more: stripe to −
- [ ] USB in: the first four LEDs are **dim red**, the other four dark (HW-32)
- [ ] Claude sends `led 1 8`, `led 2 48`, `led 3 80`, `led 4 120`: the LEDs turn **red, green, blue, white** in that
      order. The first message also ends the dim red of the others

*It does not work?* Nothing lights: 5 V between chip pin 14 and 7? Wires on the `DIN` end? The first one flickers or
shows wrong colours: wire 14 or 15 is loose, or chip pin 1 is not on −. Something gets warm: USB out, check the stripe
and the notch.

## Step 4/8: the keys
![Step 4](hw-box/step-4.svg)

<!-- wires 4 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 20 | soldered jumper | key 1 | hole **a4**, Pico pin 4, GP2 |
| 21 | soldered jumper | key 1 | bottom **−** rail (GND), near column 6 |
| 22 | soldered jumper | key 2 | hole **a5**, Pico pin 5, GP3 |
| 23 | soldered jumper | key 2 | bottom **−** rail (GND), near column 9 |
| 24 | soldered jumper | key 3 | hole **a6**, Pico pin 6, GP4 |
| 25 | soldered jumper | key 3 | bottom **−** rail (GND), near column 13 |
| 26 | soldered jumper | key 4 | hole **a7**, Pico pin 7, GP5 |
| 27 | soldered jumper | key 4 | bottom **−** rail (GND), near column 17 |
<!-- end -->

- [ ] **Measure first** (no USB, beep), red on the hole of each key, black on −: silent, beeps while pressed
- [ ] USB in, press each key three times. Claude sees key 1 (note 0), 2 (note 1), 3 (note 10), 4 (note 11), once
      pressed and once released each time

*It does not work?* Always pressed: the two wires touch. Never: a bad joint; repeat the beep test on the switch's own
pins. Two keys swapped: swap their wires in row `a`.

## Step 5/8: the encoder
![Step 5](hw-box/step-5.svg)

<!-- wires 5 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 28 | soldered jumper | encoder `-` | bottom **−** rail (GND), near column 56 |
| 29 | soldered jumper | encoder `+` | bottom **+** rail (5 V), near column 58 |
| 30 | soldered jumper | encoder `A` | hole **a53**, encoder `A` |
| 31 | soldered jumper | encoder `B` | hole **a59**, encoder `B` |
| 32 | 10 kΩ | hole **c53**, encoder `A` | hole **c57**, divided A |
| 33 | 10 kΩ | hole **c59**, encoder `B` | hole **c63**, divided B |
| 34 | 20 kΩ | hole **a57**, divided A | bottom **−** rail (GND), near column 57 |
| 35 | 20 kΩ | hole **a63**, divided B | bottom **−** rail (GND), near column 63 |
| 36 | male-male | hole **b57**, divided A | hole **b9**, Pico pin 9, GP6 |
| 37 | male-male | hole **b63**, divided B | hole **b10**, Pico pin 10, GP7 |
<!-- end -->

- [ ] Place everything **except the two long wires to the Pico** (`b57`–`b9` and `b63`–`b10`)
- [ ] **Measure first** (no USB): no beep between bottom + and −. USB in, DC volts, black on −, red on `b57`. Turn
      slowly: it jumps between **under 0.8 V** (______) and **2.5–3.5 V** (______). The same on `b63`
- [ ] Good: USB out, place the two long wires, USB in. Turn right and left, no faster than two turns a second (the
      encoder is rated for 120 a minute). Claude sees `encoder right` and `encoder left`

*It does not work?* High is over 3.6 V: a 20 kΩ is not on −; do not connect it to the Pico. High is under 2.5 V: the
output is too weak for the divider; put 1 kΩ from `A` (`b53`) to the bottom + rail, and one from `B` (`b59`), and
measure again. The datasheet does not say how strong it is, and Bourns asked for these 1 kΩ on parts made until week
44 of 2022 (PCN SC2132, SC2218). Left and right swapped: swap the wires in `b9` and `b10`.

## Step 6/8: the faders as plain pots
![Step 6](hw-box/step-6.svg)

The loose ends of `1`, `2` and `3`. The motor wires and `T` stay taped up.
- [ ] Before the wires go in, ohms between fader pins `1` and `3`: 8–12 kΩ. Between `1` and `2`: at one end near 0 Ω.
      **That end is the bottom** and belongs at the front, near the motor. The datasheet does not say which end it is. At
      the back: swap `1` and `3` here, swap `B` and `A` in step 8, and tell Claude

<!-- wires 6 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 38 | male-female | fader 1 `1` | hole **i8**, Pico pin 33, AGND |
| 39 | male-female | fader 1 `2` | hole **i10**, Pico pin 31, GP26 |
| 40 | male-female | fader 1 `3` | top **+** rail (3.3 V), near column 12 |
| 41 | male-female | fader 2 `1` | hole **j8**, Pico pin 33, AGND |
| 42 | male-female | fader 2 `2` | hole **i9**, Pico pin 32, GP27 |
| 43 | male-female | fader 2 `3` | top **+** rail (3.3 V), near column 13 |
<!-- end -->

- [ ] **Measure first** (no USB): no beep between the top + rail and −, none between the two + rails. USB in, DC
      volts: the hole in column 10 (fader 1) and 9 (fader 2) goes from 0 V at the bottom to 3.3 V at the top, **never
      higher**
- [ ] Claude sees fader 1 and then fader 2 go from 0.0 % to 100.0 % without jumps, and nothing while they stand still
- [ ] A strip at both ends does nothing: the datasheet's curve for `B2` starts at about 10 % of the travel and ends at
      about 90 %. Measured: ____ mm at the bottom, ____ mm at the top. This decides which fader HWB-02 orders

*It does not work?* 100 % at the bottom: swap pins `1` and `3`. Stuck at one value: pin `2`. Restless while standing
still: pin `1` or `3` is loose.

## Step 7/8: touch
![Step 7](hw-box/step-7.svg)

<!-- wires 7 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 44 | 1 MΩ | hole **j15**, Pico pin 26, GP20 | top **+** rail (3.3 V), near column 15 |
| 45 | 1 MΩ | hole **j14**, Pico pin 27, GP21 | top **+** rail (3.3 V), near column 14 |
| 46 | male-female | fader 1 `T` | hole **i15**, Pico pin 26, GP20 |
| 47 | male-female | fader 2 `T` | hole **i14**, Pico pin 27, GP21 |
<!-- end -->

- [ ] **Measure first** (no USB, beep): the metal lever beeps with the solder dot of Pico pin 26
      (fader 1) and pin 27 (fader 2), and with neither + nor −
- [ ] USB in **with your hands off the levers**: the box learns *not touched* when it starts
- [ ] Lever in the lower half. Claude sends `touch 1 100 30`: it keeps asking for 100 %, and the box keeps silent
      about a fader it believes its motor is moving. Move the lever with a **finger**: values come in. Push it with a
      **wooden or plastic stick**: silence. Then fader 2
- [ ] Value used: `TOUCH_THRESHOLD` ____

*It does not work?* Silent with a finger too: it does not feel you; check `T` and the 1 MΩ, then Claude lowers
`TOUCH_THRESHOLD`. Values with the stick too: it thinks it is always touched; USB out and in with your hands off, then
Claude raises it (20, 100, 300, 1000) and flashes again. A chip of revision A2 leaks a little current into this pin
(RP2350-E9) and needs another value than a later one, so write the revision of step 2 down.

## Step 8/8: the motors
![Step 8](hw-box/step-8.svg)

The driver board sits across the middle, its big `+` and `−` holes to the left: `Vcc` in `c27`, `PWMA` in `c35`, the
motor pins in `g28`–`g33`. The board only says `MOT.A` and `MOT.B`: the outermost pin of each pair is `AO1` and `BO1`, the
one beside GND is `AO2` and `BO2`.

<!-- wires 8 -->
| Nr | What | From | To |
| --- | --- | --- | --- |
| 48 | male-male | top **+** rail (3.3 V), near column 24 | hole **a27**, driver `VCC` |
| 49 | solid 22 AWG | hole **a28**, driver `GND` | bottom **−** rail (GND), near column 28 |
| 50 | male-male | hole **a12**, Pico pin 12, GP9 | hole **a32**, driver `STBY` |
| 51 | male-male | hole **a14**, Pico pin 14, GP10 | hole **a35**, driver `PWMA` |
| 52 | male-male | hole **a15**, Pico pin 15, GP11 | hole **a29**, driver `PWMB` |
| 53 | male-male | hole **a16**, Pico pin 16, GP12 | hole **a33**, driver `AIN1` |
| 54 | male-male | hole **a17**, Pico pin 17, GP13 | hole **a34**, driver `AIN2` |
| 55 | male-male | hole **a19**, Pico pin 19, GP14 | hole **a31**, driver `BIN1` |
| 56 | male-male | hole **a20**, Pico pin 20, GP15 | hole **a30**, driver `BIN2` |
| 57 | solid 22 AWG, soldered | bench supply `-` | driver board, big hole `-` |
| 58 | solid 22 AWG, soldered | bench supply `+` | driver board, big hole `+` |
| 59 | male-female | fader 1 `B` | hole **i33**, driver `AO1` |
| 60 | male-female | fader 1 `A` | hole **i32**, driver `AO2` |
| 61 | male-female | fader 2 `B` | hole **i28**, driver `BO1` |
| 62 | male-female | fader 2 `A` | hole **i29**, driver `BO2` |
<!-- end -->

**A. The driver without motors.** Place everything except the four motor wires.
- [ ] **Measure first**, everything off (beep): the red 10 V wire beeps with **nothing**: not with −, not with the top
      or bottom + rail, not with any pin in `a27`–`a35`. The black one beeps with −
- [ ] The supply on its own: **10.0 V**, current limit **0.2 A**, output off. Its minus on the black wire, its plus on
      the red one. USB in, then the output on: 10.0 V stays, almost no current. Top + rail still 3.3 V, bottom one
      still 5 V

**B. Fader 1.** Output off, USB out. Place its `B` and `A`, lever in the middle. Limit **1 A**. USB in, output on.
- [ ] Nothing moves until the console sends a position (HW-18)
- [ ] Claude sends `fader 1 75`: the lever drives **up** to about three quarters and stops. Then 25 and 50

**C. Fader 2.** The same with `fader 2`.
- [ ] Fader 2 drives up, stops and comes back
- [ ] Both at once: one motor may ask 0.8 A when it starts, so set the limit to **2 A** for two (or leave it at 1 A and
      accept that they start slower)
- [ ] Everything off, then 4 × M3 × 10 in the plate

*It does not work?* It drives the wrong way into the end: the box gives up after 1 s; output off, swap that fader's
`B` and `A`. Nothing moves and no current flows: wire 48 or 50, or the motor wires. The current stays at the limit:
output off at once, something shorts. It hums or shakes around its place: Claude changes `MOTOR_MIN_DUTY` and
`MOTOR_KP`.
- [ ] Built: 10 V reaches only the driver's `+`, and the supply's minus is tied to the Pico's GND

## Learn on the Mac (CTL-25, HW-61)
Console running with a show in `--show-dir /tmp/…` (a few playbacks on page 1, a fixture with
an attribute on wheel 1, e.g. a dimmer). Output visible on Art-Net (Claude listens) or in the app.
- [ ] The Control screen lists `CMDMX Desk` `Disabled`; enable it (empty mapping, CTL-24)
- [ ] Learn `fader 1`: click fader 1 on the main screen, move hardware fader 1: `Learned: CMDMX
      Desk CC 0 ch 1 → fader 1`, guessed as `cc14` (CTL-26)
- [ ] Learn `fader 2` the same way: CC 1, `cc14`
- [ ] Learn `upper 1`, `upper 2`, `lower 1`, `lower 2` on keys 1–4: notes 0, 1, 10, 11
- [ ] Learn `wheel 1` (Control screen: a binding with action `wheel 1`, then its Learn): turn the
      encoder a little right and then left; learned as CC 64, encoding `twos_complement`
- [ ] Once a key is learned the dim red pattern is gone; unlit keys are off (HW-32)

## Faders (HW-14, 18)
- [ ] Fader 1 moves playback 1 smoothly from 0 % to 100 %; the bottom reads exactly 0 % and the
      top exactly 100 %
- [ ] Fader 2 moves playback 2
- [ ] A fader left alone sends nothing: the Control screen's last input stays still for 30 s with
      both faders at mid travel (no flicker in the value)
- [ ] Set fader 1 at about 50 %, unplug the box, move the playback on screen to 20 %, plug the box
      back: playback 1 follows the fader's real position (~50 %) or waits for pickup; it never
      jumps to 0 % first (HW-18)

## Motors and touch (HW-16, 17, 18)
Bench supply at 10 V, current limit 2 A (step 8). The calibration knobs are constants at the top of
`box/src/main.rs` (`MOTOR_*`, `TOUCH_THRESHOLD`).
- [ ] Power-up: neither motor moves until the console sends a position (HW-18)
- [ ] Move playback 1 on screen to 75 %: hardware fader 1 drives there and stops, without hunting
      or buzzing; same for fader 2. Values used: `MOTOR_KP` ____ `MOTOR_MIN_DUTY` ____
- [ ] No echo: after the motor stops, the Control screen's last input does not show fader 1 sending
      (HW-14)
- [ ] Recall a cue or page with other fader levels: both faders follow
- [ ] Touch: hold the lever while the screen moves playback 1: the motor stays off, nothing fights
      the hand; let go: the fader stays where it was left, then follows the next change (HW-16).
      Value used: `TOUCH_THRESHOLD` ____
- [ ] Stall: hold the lever by its edge with a glove or a non-conductive tool while the screen moves
      it: the motor gives up within about 1 s and stays off until the next target (HW-17)
- [ ] Quit the daemon: the faders stay where they are (HW-32)

## Keys and LED feedback (HW-20)
- [ ] Key 1 does what playback 1's upper button does (Flash: held while pressed) and its LED is
      white while playback 1 is on; key 3 does `lower 1` (Swop or the lower function)
- [ ] Keys 2 and 4 do the same for playback 2
- [ ] A LED colour from the palette: set `on_value` of `upper 1` to 8 in the bindings table: its LED
      lights **red** when on; 80 gives **blue** (wire-map.md)
- [ ] A fast tap gives exactly one press and one release (no double Flash)
- [ ] Feel, side by side in the box: MX2A Honey, MX Illuma Brown and MX2A Silent Red. Then lift key 4 out with two thin
      screwdrivers, let it hang on its wires, and click the other six in its hole one by one.
      Switch chosen for the desk: ________

## Wheel 1 (HW-22)
- [ ] With the fixture selected, turning right raises wheel 1's attribute, left lowers it (if the
      direction is wrong, swap A and B)
- [ ] A slow turn changes the value step by step; a quick turn (at most two a second) moves it far without skipping back
- [ ] One full turn of the knob gives about ______ steps (64 PPR encoder: about 64). Too
      sensitive or too coarse: change `ENCODER_DIVIDER` in `box/src/main.rs`; value used: ______

## Show-proof (HW-30, 32)
- [ ] Quit the daemon with the box plugged in: the keys keep their last state or go dim red; start
      it again: the LEDs follow the engine within 2 s (CTL-16, 21)
- [ ] Unplug the box: the daemon shows it `Missing`, output keeps running; plug it back: `Ok`
      within 2 s, keys dim red until the first feedback, then the engine's state (HW-32)
- [ ] Mac to sleep and awake: the box comes back by itself
- [ ] Watchdog (HW-30): the box ran for 30 minutes of normal use without a hang or a reset (a reset
      shows as `Missing` and back in the Control screen)

## Open points
- none
