#!/usr/bin/env python3
"""Count Art-Net DMX frames on UDP 6454: one line per 5 s with the frame count, the largest gap and DMX 1-8.

Usage: scripts/artnet-count.py [seconds]   (default: until Ctrl-C). Stdlib only; runs beside a CMDMX engine on the
same Mac (SO_REUSEPORT). Used by manual runs (`tests/manual/two-macs.md`, `tests/hardware/two-macs.md`): at 40 Hz a
healthy line reads about 200 frames and a largest gap well under 100 ms.
"""
import socket, sys, time

end = time.time() + float(sys.argv[1]) if len(sys.argv) > 1 else None
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
s.bind(("0.0.0.0", 6454))
s.settimeout(1)
last, t0, n, gap, dmx, worst = None, time.time(), 0, 0.0, [], 0.0
while end is None or time.time() < end:
    try:
        d = s.recv(1024)
    except socket.timeout:
        d = b""
    now = time.time()
    if d[:10] == b"Art-Net\0\x00\x50":
        if last:
            gap = max(gap, now - last)
        last, n, dmx = now, n + 1, list(d[18:26])
    if now - t0 >= 5:
        worst = max(worst, gap)
        print(time.strftime("%H:%M:%S"), f"frames/5s={n} largest gap={gap * 1000:.0f} ms dmx1-8={dmx}", flush=True)
        t0, n, gap = now, 0, 0.0
print(f"largest gap over the run: {max(worst, gap) * 1000:.0f} ms")
