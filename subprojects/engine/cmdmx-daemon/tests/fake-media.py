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


def main():
    args = sys.argv[1:]
    if "--probe" in args:
        probe(args)
    mode = "ok"
    if "--fake" in args:
        mode = args[args.index("--fake") + 1]
    limit = None
    if ":" in mode and not mode.startswith("probe"):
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
                    streams[msg["stream"]] = [m, 0, 0.0]
                elif msg["op"] == "close":
                    streams.pop(msg["stream"], None)
        if mode == "hang_after" and written >= limit:
            continue
        for s in streams.values():
            m, slot, _ = s
            (magic,) = struct.unpack_from("<I", m, 0)
            if magic != MAGIC:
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
