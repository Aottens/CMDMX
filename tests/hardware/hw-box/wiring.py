#!/usr/bin/env python3
"""Wiring of the USB-MIDI box (HWB-01): one list of wires, from which the pictures and the wire tables of
`../hw-box.md` are made, so they cannot disagree. Stops when a pin differs from `box/src/main.rs`.

    tests/hardware/hw-box/wiring.py          write step-*.svg, all.svg and the tables in hw-box.md
    tests/hardware/hw-box/wiring.py --check  only compare them
"""
import re
import sys
from html import escape
from pathlib import Path

HERE = Path(__file__).resolve().parent
DOC = HERE.parent / "hw-box.md"
MAIN = HERE.parents[2] / "subprojects/hardware/firmware/box/src/main.rs"

# Pico pin -> GPIO. The Pico lies with its USB plug to the left: pins 1-20 in row c, 40-21 in row h, both from column 1.
GPIO = {4: 2, 5: 3, 6: 4, 7: 5, 9: 6, 10: 7, 12: 9, 14: 10, 15: 11, 16: 12, 17: 13, 19: 14, 20: 15, 21: 16, 26: 20,
        27: 21, 31: 26, 32: 27}
POWER = {33: "AGND", 36: "3V3(OUT)", 38: "GND", 40: "VBUS"}
# What each `p.PIN_n` of main.rs is for, in the order it is taken there.
ROLES = ["STBY", "PWMA", "PWMB", "wiper 1", "touch 1", "AIN1", "AIN2", "wiper 2", "touch 2", "BIN1", "BIN2",
         "key 1", "key 2", "key 3", "key 4", "encoder A", "encoder B", "LED data"]
# TB6612 board (Adafruit 2448), its + and - holes to the left: logic pins in row c, motor pins in row g.
TB_LOGIC = {27: "VCC", 28: "GND", 29: "PWMB", 30: "BIN2", 31: "BIN1", 32: "STBY", 33: "AIN1", 34: "AIN2", 35: "PWMA"}
TB_MOTOR = {28: "BO1", 29: "BO2", 30: "GND", 31: "GND", 32: "AO2", 33: "AO1"}
# SN74AHCT125N, notch to the left: pins 1-7 in row e from column 42, 14-8 in row f.
CHIP_LOW = {42: "1", 43: "2", 44: "3", 45: "4", 46: "5", 47: "6", 48: "7"}
CHIP_HIGH = {42: "14", 43: "13", 44: "12", 45: "11", 46: "10", 47: "9", 48: "8"}

RED, ORANGE, BLACK, PURPLE = "#d62828", "#f08c00", "#222222", "#8e24aa"
BLUE, GREEN, YELLOW, TEAL, PINK, BROWN = "#1e6fd9", "#2b8a3e", "#c9a100", "#0c8599", "#d6336c", "#8a5a2b"
MM, MF, HALF, STUB, SOLID = "male-male", "male-female", "soldered jumper", "solid 22 AWG", "solid 22 AWG, soldered"

# (step, kind, from, to, colour, role checked against main.rs or None)
WIRES = [
    (2, MM, "i5", "T+5", ORANGE, None),
    (2, MM, "i3", "T-3", BLACK, None),
    (2, MM, "i1", "B+1", RED, None),
    (2, MM, "T-61", "B-61", BLACK, None),
    (3, STUB, "a42", "B-42", BLACK, None),
    (3, STUB, "a45", "B-45", BLACK, None),
    (3, STUB, "a46", "B-46", BLACK, None),
    (3, STUB, "a48", "B-48", BLACK, None),
    (3, STUB, "j43", "T-43", BLACK, None),
    (3, STUB, "j44", "T-44", BLACK, None),
    (3, STUB, "j46", "T-46", BLACK, None),
    (3, STUB, "j47", "T-47", BLACK, None),
    (3, MM, "h42", "B+41", RED, None),
    (3, MM, "i20", "b43", GREEN, "LED data"),
    (3, "330 Ω", "c44", "c50", BROWN, None),
    (3, "470 µF, stripe to −", "B+54", "B-54", BLUE, None),
    (3, HALF, "LED DIN", "a50", GREEN, None),
    (3, HALF, "LED 5VDC", "B+52", RED, None),
    (3, HALF, "LED GND", "B-52", BLACK, None),
    (4, HALF, "KEY1 a", "a4", BLUE, "key 1"),
    (4, HALF, "KEY1 b", "B-6", BLACK, None),
    (4, HALF, "KEY2 a", "a5", GREEN, "key 2"),
    (4, HALF, "KEY2 b", "B-9", BLACK, None),
    (4, HALF, "KEY3 a", "a6", YELLOW, "key 3"),
    (4, HALF, "KEY3 b", "B-13", BLACK, None),
    (4, HALF, "KEY4 a", "a7", PINK, "key 4"),
    (4, HALF, "KEY4 b", "B-17", BLACK, None),
    (5, HALF, "ENC -", "B-56", BLACK, None),
    (5, HALF, "ENC +", "B+58", RED, None),
    (5, HALF, "ENC A", "a53", BLUE, None),
    (5, HALF, "ENC B", "a59", TEAL, None),
    (5, "10 kΩ", "c53", "c57", BROWN, None),
    (5, "10 kΩ", "c59", "c63", BROWN, None),
    (5, "20 kΩ", "a57", "B-57", BROWN, None),
    (5, "20 kΩ", "a63", "B-63", BROWN, None),
    (5, MM, "b57", "b9", BLUE, "encoder A"),
    (5, MM, "b63", "b10", TEAL, "encoder B"),
    (6, MF, "F1 1", "i8", BLACK, None),
    (6, MF, "F1 2", "i10", GREEN, "wiper 1"),
    (6, MF, "F1 3", "T+12", ORANGE, None),
    (6, MF, "F2 1", "j8", BLACK, None),
    (6, MF, "F2 2", "i9", TEAL, "wiper 2"),
    (6, MF, "F2 3", "T+13", ORANGE, None),
    (7, "1 MΩ", "j15", "T+15", BROWN, None),
    (7, "1 MΩ", "j14", "T+14", BROWN, None),
    (7, MF, "F1 T", "i15", YELLOW, "touch 1"),
    (7, MF, "F2 T", "i14", PINK, "touch 2"),
    (8, MM, "T+24", "a27", ORANGE, None),
    (8, STUB, "a28", "B-28", BLACK, None),
    (8, MM, "a12", "a32", YELLOW, "STBY"),
    (8, MM, "a14", "a35", GREEN, "PWMA"),
    (8, MM, "a15", "a29", TEAL, "PWMB"),
    (8, MM, "a16", "a33", BLUE, "AIN1"),
    (8, MM, "a17", "a34", PINK, "AIN2"),
    (8, MM, "a19", "a31", BROWN, "BIN1"),
    (8, MM, "a20", "a30", "#7048e8", "BIN2"),
    (8, SOLID, "PSU -", "TB -", BLACK, None),
    (8, SOLID, "PSU +", "TB +", PURPLE, None),
    (8, MF, "F1 B", "i33", BLUE, None),
    (8, MF, "F1 A", "i32", TEAL, None),
    (8, MF, "F2 B", "i28", GREEN, None),
    (8, MF, "F2 A", "i29", PINK, None),
]
STEPS = {2: "the Pico alone", 3: "the LEDs", 4: "the keys", 5: "the encoder", 6: "the faders as plain pots",
         7: "touch", 8: "the motors"}
# Where a part first appears.
PART_STEP = {"PICO": 2, "CHIP": 3, "LED": 3, "KEY": 4, "ENC": 5, "F": 6, "TB": 8, "PSU": 8}

# ---- geometry -------------------------------------------------------------------------------------------------------
P = 18  # pixels per 2.54 mm
X0, W, H = 96, 1240, 1010
ROW = {r: 412 + i * P for i, r in enumerate("jihgf")} | {r: 412 + (i + 7) * P for i, r in enumerate("edcba")}
RAIL = {"T-": 352, "T+": 370, "B+": 666, "B-": 684}
OFF = {}
for f, x in (("F1", 120), ("F2", 730)):
    for i, n in enumerate(("3'", "2'", "1'", "T", "1", "2", "3")):
        OFF[f"{f} {n}"] = (x + 28 + i * 26, 206)
    OFF[f"{f} B"], OFF[f"{f} A"] = (x + 238, 206), (x + 264, 206)
for k, x in enumerate((106, 206, 306, 406), 1):
    OFF[f"KEY{k} a"], OFF[f"KEY{k} b"] = (x + 24, 800), (x + 56, 800)
for i, n in enumerate(("GND ", "5VDC", "DIN", "GND")):
    OFF[f"LED {n}"] = (816 + i * 28, 800)
for i, n in enumerate(("-", "A", "1", "2", "+", "B")):
    OFF[f"ENC {n}"] = (1010 + i * 30, 800)
OFF["PSU +"], OFF["PSU -"] = (508, 130), (568, 130)


def col(c):
    return X0 + (c - 1) * P


def tb(mm_x, mm_y):
    """A point of the Adafruit board file (mm) in the picture."""
    return col(26 + (24.77 - mm_y) / 2.54), ROW["c"] - (mm_x - 2.54) / 2.54 * P


OFF["TB +"], OFF["TB -"] = tb(7.73, 22.86), tb(11.22, 22.86)


def split(hole):
    m = re.fullmatch(r"([a-j]|[TB][+-])(\d+)", hole)
    return (m[1], int(m[2])) if m else None


def xy(end):
    s = split(end)
    if not s:
        return OFF[end]
    return col(s[1]), RAIL.get(s[0]) or ROW[s[0]]


def node(end):
    """What a hole or terminal is connected to, in words."""
    s = split(end)
    if not s:
        part, pin = end.split()
        return {"F1": "fader 1", "F2": "fader 2", "ENC": "encoder", "LED": "LED stick", "PSU": "bench supply",
                "TB": "driver board, big hole"}.get(part, "key " + part[-1]) + (
                    "" if part.startswith("KEY") else f" `{pin}`")
    row, c = s
    if row in RAIL:
        return {"T+": "top **+** rail (3.3 V)", "T-": "top **−** rail (GND)", "B+": "bottom **+** rail (5 V)",
                "B-": "bottom **−** rail (GND)"}[row]
    top = row in "fghij"
    if c <= 20:
        pin = 41 - c if top else c
        return f"Pico pin {pin}, " + (f"GP{GPIO[pin]}" if pin in GPIO else POWER[pin])
    if 27 <= c <= 35:
        return "driver `" + (TB_MOTOR if top else TB_LOGIC)[c] + "`"
    if 42 <= c <= 48:
        return "chip pin " + (CHIP_HIGH if top else CHIP_LOW)[c]
    return {50: "LED data", 53: "encoder `A`", 57: "divided A", 59: "encoder `B`", 63: "divided B"}[c]


def check():
    pins = [int(n) for n in re.findall(r"\bp\.PIN_(\d+)", re.sub(r"//.*", "", MAIN.read_text()))]
    assert len(pins) == len(ROLES), "main.rs takes other pins than this drawing knows"
    code = dict(zip(ROLES, pins))
    drawn = {}
    for _, _, a, b, _, role in WIRES:
        if role:
            row, c = next(s for s in (split(a), split(b)) if s and s[1] <= 20 and s[0] in ROW)
            drawn[role] = GPIO[41 - c if row in "fghij" else c]
    assert drawn == code, f"pins differ from main.rs: {set(drawn.items()) ^ set(code.items())}"
    holes = [e for w in WIRES for e in w[2:4]]
    assert len(holes) == len(set(holes)), "two wires in one hole"
    for w in WIRES:  # the driver and the drawing name the same signal
        for e in w[2:4]:
            s = split(e)
            if w[5] in TB_LOGIC.values() and s[1] > 20:
                assert TB_LOGIC[s[1]] == w[5], w


# ---- drawing --------------------------------------------------------------------------------------------------------
def text(x, y, s, size=11, fill="#222", anchor="middle", weight="normal"):
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" '
            f'font-weight="{weight}">{escape(s)}</text>')


def rect(x, y, w, h, fill, stroke="#444", r=4):
    return f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{r}" fill="{fill}" stroke="{stroke}"/>'


def dot(x, y, r=3.2, fill="#c8a200"):
    return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{fill}"/>'


def board():
    o = [rect(X0 - 22, 334, 62 * P + 44, 368, "#fbfaf5", "#999", 8)]
    for k, y in RAIL.items():
        c = "#d62828" if "+" in k else "#1e6fd9"
        ly = y - 9 if k in ("T-", "B+") else y + 9
        o.append(f'<line x1="{X0 - 10}" x2="{col(63) + 10}" y1="{ly}" y2="{ly}" stroke="{c}" stroke-width="1.5"/>')
        what = {"T+": "+ 3.3 V", "T-": "− GND", "B+": "+ 5 V", "B-": "− GND"}[k]
        o.append(text(X0 - 26, y + 4, what, 12, c, "end", "bold"))
        o.append(text(col(63) + 28, y + 4, what, 12, c, "start", "bold"))
    for y in list(RAIL.values()) + list(ROW.values()):
        o += [dot(col(c), y, 2, "#c4c0b4") for c in range(1, 64)]
    for r, y in ROW.items():
        o += [text(X0 - 14, y + 4, r, 10, "#777"), text(col(63) + 14, y + 4, r, 10, "#777")]
    for c in [1, *range(5, 64, 5)]:
        o += [text(col(c), ROW["j"] - 9, str(c), 9, "#777"), text(col(c), ROW["a"] + 15, str(c), 9, "#777")]
    return o


def part(name, step):
    o = []
    if name == "PICO":
        o.append(rect(col(1) - 14, ROW["h"] - 9, 19 * P + 28, 7 * P + 18, "#2f7d4f", "#1c5233"))
        o.append(rect(col(1) - 24, (ROW["f"] + ROW["e"]) / 2 - 14, 30, 28, "#c9ccd1"))
        o.append(text(col(1) - 9, (ROW["f"] + ROW["e"]) / 2 + 4, "USB", 9))
        o.append(text(col(11), (ROW["f"] + ROW["e"]) / 2 + 5, "Raspberry Pi Pico 2 H", 14, "#fff", weight="bold"))
        for c in range(1, 21):
            for y, pin, dy in ((ROW["h"], 41 - c, 17), (ROW["c"], c, -9)):
                lab = f"GP{GPIO[pin]}" if pin in GPIO else {"3V3(OUT)": "3V3"}.get(POWER.get(pin), POWER.get(pin, ""))
                o.append(dot(col(c), y))
                o.append(text(col(c), y + dy, str(pin), 8, "#cfe8d8"))
                if lab:
                    low = 9 if c % 2 else 0
                    o.append(text(col(c), y + (27 + low if dy > 0 else -19 - low), lab, 8, "#fff", weight="bold"))
    elif name == "CHIP":
        o.append(rect(col(42) - 9, ROW["f"] - 5, 6 * P + 18, 3 * P + 10, "#333"))
        o.append(f'<circle cx="{col(42) - 6}" cy="{(ROW["f"] + ROW["e"]) / 2}" r="6" fill="#fbfaf5"/>')
        o.append(text(col(45), (ROW["f"] + ROW["e"]) / 2 + 4, "74AHCT125", 11, "#fff", weight="bold"))
        for c in CHIP_LOW:
            o += [dot(col(c), ROW["e"]), dot(col(c), ROW["f"]), text(col(c), ROW["e"] - 6, CHIP_LOW[c], 8, "#ddd"),
                  text(col(c), ROW["f"] + 13, CHIP_HIGH[c], 8, "#ddd")]
    elif name == "TB":
        x, y = tb(19.05, 26.67)[0], tb(19.05, 26.67)[1]
        o.append(rect(x, y, 26.67 / 2.54 * P, 19.05 / 2.54 * P, "#22577a", "#12324a"))
        o.append(text(col(32), (ROW["f"] + ROW["e"]) / 2 + 4, "TB6612 (2448)", 12, "#fff", weight="bold"))
        for c, n in TB_LOGIC.items():
            o += [dot(col(c), ROW["c"]), text(col(c), ROW["c"] - (9 if c % 2 else 18), n, 7, "#fff")]
        for c, n in TB_MOTOR.items():
            o += [dot(col(c), ROW["g"]), text(col(c), ROW["g"] + 14, n, 7, "#fff")]
        o.append(f'<circle cx="{col(26)}" cy="{ROW["c"]}" r="4" fill="none" stroke="#ff8787" stroke-width="2"/>')
        o.append(text(col(26) + 2, ROW["c"] + 15, "VM", 7, "#ff8787", weight="bold"))
        for n in "+-":
            px, py = OFF["TB " + n]
            o += [f'<circle cx="{px}" cy="{py}" r="6" fill="#e9c46a"/>', text(px + 12, py + 4, "+" if n == "+" else "−",
                                                                              12, "#fff", weight="bold")]
    elif name in ("F1", "F2"):
        x = 120 if name == "F1" else 730
        o.append(rect(x, 60, 330, 92, "#d9dce1"))
        o.append(f'<line x1="{x + 30}" x2="{x + 300}" y1="92" y2="92" stroke="#666" stroke-width="5"/>')
        o.append(rect(x + 150, 74, 24, 36, "#8b929c"))
        o.append(text(x + 165, 136, f"Fader {name[1]}: look at the pins", 13, weight="bold"))
        o += [rect(x + 14, 170, 184, 48, "#fff"), rect(x + 222, 170, 58, 48, "#fff")]
        for k in ("3'", "2'", "1'", "T", "1", "2", "3", "B", "A"):
            px, py = OFF[f"{name} {k}"]
            unused = "'" in k
            o += [dot(px, py - 10, 4, "#ccc" if unused else "#c8a200"),
                  text(px, py - 20, k, 12, "#bbb" if unused else "#222", weight="bold")]
        o.append(text(x + 251, 164, "motor", 10, "#555"))
    elif name == "KEY":
        o.append(rect(96, 800, 400, 116, "#e9e6df"))
        for k, lab in enumerate(("upper 1", "upper 2", "lower 1", "lower 2"), 1):
            x = OFF[f"KEY{k} a"][0] - 24
            o += [rect(x + 6, 822, 68, 62, "#3b3f45"), rect(x + 32, 846, 16, 16, "#7a4b2a"),
                  text(x + 40, 838, f"key {k}", 11, "#fff", weight="bold"), text(x + 40, 902, lab, 11)]
            o += [dot(OFF[f"KEY{k} {n}"][0], 810, 4) for n in "ab"]
    elif name == "LED":
        o.append(rect(790, 800, 180, 88, "#1f2328"))
        for n in ("GND ", "5VDC", "DIN", "GND"):
            px = OFF[f"LED {n}"][0]
            o += [dot(px, 810, 5), text(px, 828, n.strip(), 9, "#fff")]
        o += [rect(806 + i * 19, 838, 13, 13, "#ff6b6b" if i < 4 else "#555", "#999", 2) for i in range(8)]
        o.append(text(880, 874, "NeoPixel stick (back, DIN end)", 11, "#fff"))
    elif name == "ENC":
        o.append(rect(992, 800, 186, 88, "#d9dce1"))
        for n in ("-", "A", "1", "2", "+", "B"):
            px = OFF[f"ENC {n}"][0]
            o += [dot(px, 810, 4, "#bbb" if n in "12" else "#c8a200"),
                  text(px, 830, "−" if n == "-" else n, 13, "#bbb" if n in "12" else "#222", weight="bold")]
        o.append(text(1085, 872, "Encoder EM14 (back)", 12, weight="bold"))
    elif name == "PSU":
        o.append(rect(478, 44, 120, 92, "#5f3dc4"))
        o += [text(538, 74, "Bench supply", 13, "#fff", weight="bold"), text(538, 94, "10.0 V, 1 A", 13, "#fff"),
              text(508, 122, "+", 16, "#fff", weight="bold"), text(568, 122, "−", 16, "#fff", weight="bold")]
    return o


def curve(n, p0, p1, p2, p3, t=0.5):
    """A Bezier curve and the point on it for its number."""
    q = [(1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t ** 3 * d
         for a, b, c, d in zip(p0, p1, p2, p3)]
    return "M{:.1f},{:.1f} C{:.1f},{:.1f} {:.1f},{:.1f} {:.1f},{:.1f}".format(*p0, *p1, *p2, *p3), q


def path(n, a, b, kind):
    (x1, y1), (x2, y2) = xy(a), xy(b)
    sa, sb = split(a), split(b)
    if a == "i20":  # round the driver board
        return curve(n, (x1, y1), (col(25), y1 - 46), (col(43), y1 - 60), (x2, y2), 0.45)
    if kind == MM and sa and sb and sa[0] in "ab" and sb[0] in "ab":  # along the board: an arc below it
        d = 26 + 7 * (n % 8) + (50 if abs(x1 - x2) > 600 else 0)
        return curve(n, (x1, y1), (x1, y1 + d), (x2, y2 + d), (x2, y2), 0.22 + 0.08 * (n % 8))
    if not sa and sb or kind == SOLID:
        k = (y2 - y1) * 0.5
        return curve(n, (x1, y1), (x1, y1 + k), (x2, y2 - k), (x2, y2), (0.2, 0.3, 0.4)[n % 3])
    if abs(y1 - y2) > 150 and kind == MM:  # across the board
        s = {"i1": -16, "T-61": 26, "h42": -26, "T+24": -50}[a]
        return curve(n, (x1, y1), (x1 + s, y1 + 60), (x2 + s, y2 - 60), (x2, y2))
    return f"M{x1:.1f},{y1:.1f} L{x2:.1f},{y2:.1f}", ((x1 + x2) / 2, (y1 + y2) / 2)


def draw(step, everything=False):
    title = "USB-MIDI box: everything" if everything else f"Step {step}/8: {STEPS[step]}"
    y0 = 0 if step >= 6 else 270  # no faders yet: leave their place out
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 {y0} {W} {H - y0}" '
         'font-family="Helvetica, Arial, sans-serif">',
         f'<rect y="{y0}" width="{W}" height="{H - y0}" fill="#ffffff"/>',
         text(24, y0 + 30, title, 20, anchor="start", weight="bold")]
    if not everything:
        o.append(text(W - 24, y0 + 30, "Colour: this step. Grey: already there. The numbers are in the table.", 13, "#555", "end"))
    o += board()
    for name in ("PICO", "CHIP", "TB", "F1", "F2", "KEY", "LED", "ENC", "PSU"):
        if PART_STEP.get(name, PART_STEP["F"]) <= step:
            o += part(name, step)
    tags = []
    for n, (s, kind, a, b, colour, _) in enumerate(WIRES, 1):
        if s > step:
            continue
        new = everything or s == step
        d, (tx, ty) = path(n, a, b, kind)
        c, op = (colour, 0.95) if new else ("#a9adb3", 0.55)
        o.append(f'<path d="{d}" fill="none" stroke="{c}" stroke-opacity="{op}" stroke-width="{5 if kind == SOLID else 3}"'
                 ' stroke-linecap="round"/>')
        for e in (a, b):
            o.append(dot(*xy(e), 4, c))
        if "Ω" in kind or "µF" in kind:
            (x1, y1), (x2, y2) = xy(a), xy(b)
            mx, my = (x1 + x2) / 2, (y1 + y2) / 2
            w, h = (34, 12) if y1 == y2 else (12, 18)
            if "µF" in kind:
                o.append(f'<circle cx="{mx}" cy="{my}" r="16" fill="{"#2b3a67" if new else "#a9adb3"}"/>')
                o += [text(mx, my + 1, "470", 9, "#fff", weight="bold"), text(mx, my + 12, "− − −", 9, "#fff")]
                tx, ty = mx + 27, my
            else:
                o.append(rect(mx - w / 2, my - h / 2, w, h, "#e8cfa0" if new else "#d5d7da", c, 3))
                if new:
                    o.append(text(mx + (0 if y1 == y2 else 28 if b == "T+15" else -28 if b == "T+14" else -12), my + (20 if y1 == y2 else 4), kind, 9,
                                  anchor="middle" if y1 == y2 else "start" if b == "T+15" else "end", weight="bold"))
                tx, ty = (mx, my) if y1 == y2 else (mx + (-16 if b == "T+14" else 16), my)
        if new:
            tags += [f'<circle cx="{tx:.1f}" cy="{ty:.1f}" r="9" fill="#fff" stroke="{c}" stroke-width="2"/>',
                     text(tx, ty + 3.6, str(n), 10, weight="bold")]
    o += tags
    notes = []
    if step >= 6:
        notes.append(("Fader pin 3 goes to the TOP + rail (3.3 V), never to the bottom one (5 V).", "#d62828"))
    if step >= 8:
        notes.append(("10 V (purple) goes only into the driver's + hole. No pin in column 26; nothing else touches it.",
                      "#8e24aa"))
    if 3 <= step:
        notes.append(("470 µF: the stripe on the can goes to the − rail.", "#1e6fd9"))
    if step >= 5:
        notes.append(("Encoder A and B are 5 V: they reach the Pico only through 10 kΩ, with 20 kΩ to −.", "#0c8599"))
    for i, (t, c) in enumerate(notes):
        o.append(text(W / 2, 938 + i * 20, "⚠ " + t, 14, c, weight="bold"))
    return "\n".join(o + ["</svg>", ""])


def table(step):
    rows = ["| Nr | What | From | To |", "| --- | --- | --- | --- |"]
    for n, (s, kind, a, b, _, _) in enumerate(WIRES, 1):
        if s != step:
            continue
        ends = [(f"hole **{e[0]}{e[1:]}**, " if split(e) and split(e)[0] in ROW else "") + node(e)
                + (f", near column {split(e)[1]}" if split(e) and split(e)[0] in RAIL else "") for e in (a, b)]
        rows.append(f"| {n} | {kind} | {ends[0]} | {ends[1]} |")
    return "\n".join(rows)


def main():
    check()
    out = {HERE / f"step-{s}.svg": draw(s) for s in STEPS} | {HERE / "all.svg": draw(8, True)}
    doc = DOC.read_text()
    for s in STEPS:
        doc, hits = re.subn(rf"(<!-- wires {s} -->\n).*?(<!-- end -->)", lambda m: m[1] + table(s) + "\n" + m[2], doc,
                            flags=re.S)
        assert hits == 1, f"hw-box.md has no place for the table of step {s}"
    out[DOC] = doc
    if "--check" in sys.argv:
        old = [p.name for p, t in out.items() if not p.exists() or p.read_text() != t]
        sys.exit(f"out of date: {', '.join(old)}" if old else 0)
    for p, t in out.items():
        p.write_text(t)
    kinds = [w[1] for w in WIRES]
    print({k: kinds.count(k) for k in dict.fromkeys(kinds)})


if __name__ == "__main__":
    main()
