#!/usr/bin/env python3
"""CMDMXVIZ's bench rig (VIS-84): 200 movers, all lit, half of them moving. Stdlib only.

Usage:
  scripts/viz-bench.py make <dir>         writes <dir>/Bench.cmdmx.json: 200 Demo/Wash movers (9 ch) on
                                          lines 11-14, placed 20 x 10, 1.2 m apart, 6 m up
  scripts/viz-bench.py send [seconds]     Art-Net to 127.0.0.1:6454 only: every mover at full, open white,
                                          half zoom; the even-numbered ones in a circle on pan and tilt
Then: subprojects/visualiser/target/release/cmdmx-viz --show <dir>/Bench.cmdmx.json --artnet --deck 26x14
"""
import json, math, os, socket, struct, sys, time

# Lines 11-14, away from line 1 where a console on this Mac may already send.
COUNT, ROW, SPACING, HEIGHT, FOOT, PER_UNI, FIRST = 200, 20, 1.2, 6.0, 9, 56, 11
WASH = {  # the daemon's built-in Demo/Wash profile
    "manufacturer": "Demo", "model": "Wash", "source": "demo",
    "modes": [{"name": "default", "footprint": FOOT, "attributes": [
        {"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1, "default": 0.0},
        {"name": "Pan", "group": "P", "kind": "Ltp", "channel": 2, "fine_channel": 3, "default": 0.0},
        {"name": "Tilt", "group": "P", "kind": "Ltp", "channel": 4, "default": 0.0},
        {"name": "Zoom", "group": "B", "kind": "Ltp", "channel": 5, "default": 0.0},
        {"name": "White", "group": "C", "kind": "Ltp", "channel": 9, "default": 0.0, "emitter": True}],
        "colour": {"system": "RGB", "components": [{"channel": 6}, {"channel": 7}, {"channel": 8}]}}]}


def at(i):
    """Line (1-based) and address of mover i."""
    return FIRST + i // PER_UNI, 1 + (i % PER_UNI) * FOOT


def make(folder):
    fixtures = []
    for i in range(COUNT):
        uni, addr = at(i)
        x = (i % ROW - (ROW - 1) / 2) * SPACING
        y = (i // ROW - (COUNT // ROW - 1) / 2) * SPACING
        fixtures.append({"id": i + 1, "number": 1001 + i, "name": "", "profile": "wash", "mode": None,
                         "universe": uni, "address": addr,
                         "place": {"x": round(x, 2), "y": round(y, 2), "z": HEIGHT, "rot": 0.0}})
    meta = {"name": "Bench", "created": "2026-12-14T00:00:00Z", "modified": "2026-12-14T00:00:00Z",
            "app_version": "0.1.0"}
    settings = {"faders_per_page": 8, "handles_per_page": 40, "ltp_trigger_level": 0.02,
                "wheel_step_normal": 0.003921569, "wheel_step_fine": 1.5259022e-05, "wheel_step_coarse": 0.04,
                "colour_model": "Hsi"}
    show = {"schema_version": 1, "meta": meta, "settings": settings, "profiles": {"wash": WASH},
            "patch": {"next_id": COUNT + 1, "fixtures": fixtures}, "groups": [], "playbacks": []}
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "Bench.cmdmx.json"), "w") as f:
        json.dump(show, f)


def frames(t):
    unis = {at(i)[0]: bytearray(512) for i in range(COUNT)}
    for i in range(COUNT):
        uni, a = at(i)
        pan, tilt = 0.5, 0.5
        if i % 2 == 0:
            ph = t * 0.8 + i * 0.3
            pan += 0.05 * math.sin(ph)
            tilt += 0.12 * math.cos(ph)
        p = int(pan * 65535)
        unis[uni][a - 1:a + 8] = bytes([255, p >> 8, p & 255, int(tilt * 255), 128, 255, 255, 255, 255])
    return unis


def send(secs):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    t0, seq = time.time(), 1
    while time.time() - t0 < secs:
        for uni, data in frames(time.time() - t0).items():
            pkt = b"Art-Net\0" + struct.pack("<H", 0x5000) + struct.pack(">H", 14)
            pkt += bytes([seq, 0]) + struct.pack("<H", uni - 1) + struct.pack(">H", 512) + bytes(data)
            s.sendto(pkt, ("127.0.0.1", 6454))
        seq = seq % 255 + 1
        time.sleep(1 / 40)


if __name__ == "__main__":
    if sys.argv[1:2] == ["make"] and len(sys.argv) == 3:
        make(sys.argv[2])
    elif sys.argv[1:2] == ["send"]:
        send(float(sys.argv[2]) if len(sys.argv) > 2 else 3600)
    else:
        sys.exit(__doc__)
