#!/usr/bin/env python3
"""A fake `cmdmx-media` for the daemon's ZON-12/13 tests (`src/media.rs`).

It speaks the helper's protocol (see `src/media.rs`): `--probe <path>` prints the file's facts, or
it reads JSON lines on stdin (`open`, `close`) and writes 2 x 2 frames into each stream's ring.
The first argument after `--fake` sets how it behaves:
  ok             frames at 30 per second, red, the same picture again at least every 0.5 s
  die_after:N    exits after N frames in all
  hang_after:N   stops writing after N frames in all, but stays alive and reads stdin
  malformed      its first frame says it is 999 pixels wide
  probe:<codec>  for --probe: the codec it reports (default h264)
  sound:<codec>:<seconds>  for --probe-sound: what it reports (default lpcm, 12.5)
  …;slow=<s>     for --probe-sound: it takes this long
  wave=<path>;<per second>:<base64>  for --waveform: what it reports (default 100:AAECAw==), after
                 a line added to the file <path>
  ndi:<a;b>      for --ndi-find: the NDI sources it finds, `;` between names; `ndi:none` is no
                 NDI runtime (it prints `available` false once and exits)
An NDI stream (ZON-14, `source.kind` "ndi") whose name has SILENT sends nothing: ring status 2 and
a 1 x 1 transparent frame every 0.5 s; one whose name has NORUNTIME cannot be had: status 1, no
frames. Any other NDI source sends red frames as a file does.
"""
import json
import mmap
import os
import select
import struct
import sys
import time

MAGIC = 0x47524D43  # "CMRG"
HEADER = 64
SLOT_HEADER = 32
SLOTS = 3
SLOT_BYTES = 256 * 256 * 4


def probe(args):
    codec = "h264"
    for a in args:
        if a.startswith("probe:"):
            codec = a.split(":", 1)[1]
    path = args[-1]
    if not os.path.isfile(path):
        print(f"cannot open {path}", file=sys.stderr)
        sys.exit(1)
    # ZON-15: the thumbnail is a base64 PNG; the fake's is a fixed string the test can find.
    print(json.dumps({"width": 1280, "height": 720, "duration": 4.0, "fps": 25.0, "codec": codec,
                      "thumbnail": "iVBORw0KGgo="}))
    sys.exit(0)


def probe_sound(args):
    """TML-15: the length in seconds and the codec of a sound file."""
    codec, seconds = "lpcm", "12.5"
    for a in args:
        if a.startswith("sound:"):
            _, codec, seconds = a.split(":", 2)
        if ";slow=" in a:
            time.sleep(float(a.split(";slow=")[1].split(";")[0]))
    if not os.path.isfile(args[-1]):
        print(f"cannot open {args[-1]}", file=sys.stderr)
        sys.exit(1)
    print(json.dumps({"duration": json.loads(seconds), "codec": codec}))
    sys.exit(0)


def waveform(args):
    """TML-19: the peaks of a sound file."""
    facts = "100:AAECAw=="
    for a in args:
        if a.startswith("wave="):
            log, facts = a[len("wave="):].split(";", 1)
            with open(log, "a") as f:
                f.write("read\n")
    if not os.path.isfile(args[-1]):
        print(f"cannot open {args[-1]}", file=sys.stderr)
        sys.exit(1)
    per_second, peaks = facts.split(":", 1)
    print(json.dumps({"per_second": float(per_second), "peaks": peaks}))
    sys.exit(0)


def ndi_find(mode):
    if mode == "ndi:none":
        print(json.dumps({"available": False, "sources": []}), flush=True)
        sys.exit(0)
    names = mode.split(":", 1)[1].split(";") if mode.startswith("ndi:") else []
    while True:
        print(json.dumps({"available": True, "sources": names}), flush=True)
        time.sleep(0.2)


def main():
    args = sys.argv[1:]
    if "--sound" in args:
        script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fake-sound.py")
        os.execv(sys.executable, [sys.executable, script] + args)
    if "--probe" in args:
        probe(args)
    if "--probe-sound" in args:
        probe_sound(args)
    if "--waveform" in args:
        waveform(args)
    if "--ndi-find" in args:
        ndi_find(args[args.index("--fake") + 1] if "--fake" in args else "")
    mode = "ok"
    if "--fake" in args:
        mode = args[args.index("--fake") + 1]
    limit = None
    if ":" in mode and not mode.startswith(("probe", "ndi", "sound")):
        mode, n = mode.split(":", 1)
        limit = int(n)
    streams = {}  # id -> [mmap, next slot, last write]
    seq = 0
    written = 0
    buf = b""
    while True:
        r, _, _ = select.select([sys.stdin], [], [], 1 / 30)
        if r:
            chunk = os.read(sys.stdin.fileno(), 65536)
            if not chunk:
                return
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                msg = json.loads(line)
                if msg["op"] == "open":
                    f = open(msg["ring"], "r+b")
                    m = mmap.mmap(f.fileno(), 0)
                    name = msg["source"].get("name", "") if msg["source"].get("kind") == "ndi" else ""
                    streams[msg["stream"]] = [m, 0, 0.0, name]
                elif msg["op"] == "close":
                    streams.pop(msg["stream"], None)
        if mode == "hang_after" and written >= limit:
            continue
        for s in streams.values():
            m, slot, last, name = s
            (magic,) = struct.unpack_from("<I", m, 0)
            if magic != MAGIC:
                continue
            if "NORUNTIME" in name:
                struct.pack_into("<I", m, 24, 1)
                continue
            if "SILENT" in name:
                now = time.monotonic()
                if now - last < 0.5:
                    continue
                s[2] = now
                struct.pack_into("<I", m, 24, 2)
                seq += 1
                off = HEADER + slot * (SLOT_HEADER + SLOT_BYTES)
                struct.pack_into("<Q", m, off, 0)
                struct.pack_into("<IIdI", m, off + 8, 1, 1, 0.0, 4)
                m[off + SLOT_HEADER:off + SLOT_HEADER + 4] = bytes([0, 0, 0, 0])
                struct.pack_into("<Q", m, off, seq)
                s[1] = (slot + 1) % SLOTS
                continue
            (want,) = struct.unpack_from("<d", m, 16)
            seq += 1
            off = HEADER + slot * (SLOT_HEADER + SLOT_BYTES)
            width = 999 if mode == "malformed" else 2
            struct.pack_into("<Q", m, off, 0)
            struct.pack_into("<IIdI", m, off + 8, width, 2, want, 16)
            m[off + SLOT_HEADER:off + SLOT_HEADER + 16] = bytes([255, 0, 0, 255] * 4)
            struct.pack_into("<Q", m, off, seq)
            s[1] = (slot + 1) % SLOTS
            written += 1
        if mode == "die_after" and written >= limit:
            sys.exit(3)


if __name__ == "__main__":
    main()
