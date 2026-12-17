#!/usr/bin/env python3
"""A fake `cmdmx-media --sound` for the daemon's TML-16..18 tests (`src/sound.rs` has the protocol).

It plays nothing; it says what a helper that plays would say. The last argument before `--sound` is
`sound` with options, `;` between them:
  rate=1.02    the sound card runs this much faster than the machine's clock
  start=0.03   seconds from a `play` to the first sound (default 0.02)
  len=12.5     the length of every file
  die=1.0      exits this long after its first `play`
  hang=1.0     from this long after its first `play` it reads and prints nothing more
  freeze=1.0   from this long after its first `play` the place it reports stands still
  out=0.5:1.5  from 0.5 s to 1.5 s after its start the output is gone
  nofile       no file can be played
  junk         prints broken lines between the good ones
  once=<path>  the faults above only in the first process: it makes this file, the next finds it
  log=<path>   appends every line it reads, with `got` (its clock) and `pid`
"""
import json
import os
import select
import sys
import time

CLOCK = getattr(time, "CLOCK_UPTIME_RAW", time.CLOCK_MONOTONIC)
OUTPUTS = [{"uid": "built-in", "name": "Built-in"}, {"uid": "usb", "name": "USB Interface"}]


def now():
    return time.clock_gettime_ns(CLOCK)


def main():
    args = sys.argv[1:]
    mode = next((a for a in args if a.startswith("sound")), "sound")
    opt = {}
    for part in mode.split(";")[1:]:
        key, _, value = part.partition("=")
        opt[key] = value
    faulty = True
    if "once" in opt:
        faulty = not os.path.exists(opt["once"])
        open(opt["once"], "w").close()
    rate, length = float(opt.get("rate", 1)), float(opt.get("len", 12.5))
    begun, first = now(), None
    seq, state, why = 0, "idle", None
    start = base = 0  # when the sound begins, and where in the file
    buf, last, told, still = b"", 0, None, None

    def say(v):
        sys.stdout.write(json.dumps(v) + "\n")
        sys.stdout.flush()

    say({"outputs": OUTPUTS})
    while True:
        r, _, _ = select.select([sys.stdin], [], [], 0.005)
        t = now()
        since = (t - first) / 1e9 if first else -1.0
        if faulty and "die" in opt and since >= float(opt["die"]):
            sys.exit(3)
        if faulty and "hang" in opt and since >= float(opt["hang"]):
            time.sleep(60)
            return
        if r:
            chunk = os.read(sys.stdin.fileno(), 65536)
            if not chunk:
                return
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                m = json.loads(line)
                if "log" in opt:
                    with open(opt["log"], "a") as f:
                        f.write(json.dumps({**m, "got": t, "pid": os.getpid()}) + "\n")
                if m["op"] == "play":
                    first = first or t
                    seq, pos, at = m["seq"], m["position"], m["at"]
                    start = max(t + int(float(opt.get("start", 0.02)) * 1e9), at - int(min(pos, 0) * 1e9))
                    base = pos + (start - at) / 1e9
                    if pos < 0.05 and base < 0.5:
                        base = 0.0
                    state = "starting"
                elif m["op"] == "stop":
                    seq, state = m["seq"], "idle"
        if faulty and "out" in opt:
            a, b = (float(x) for x in opt["out"].split(":"))
            if a <= (t - begun) / 1e9 < b:
                state, why = "no_output", "the device is gone"
            elif state == "no_output":
                state, why = "idle", None
        position = base + (t - start) / 1e9 * rate
        if state in ("starting", "playing"):
            if faulty and "nofile" in opt:
                state, why = "no_file", "not a sound"
            elif position >= length:
                state = "ended"
            elif t >= start:
                state = "playing"
        if t - last >= 100_000_000 or (seq, state) != told:
            last, told = t, (seq, state)
            report = {"seq": seq, "state": state}
            if state == "playing":
                if faulty and "freeze" in opt and since >= float(opt["freeze"]):
                    still = still or (position, t)
                report.update(zip(("position", "at"), still or (position, t)))
            if why and state in ("no_file", "no_output"):
                report["why"] = why
            if "junk" in opt:
                sys.stdout.write('not json\n[1]\n{"seq":"x","state":7}\n{"seq":%d,"state":"playing",'
                                 '"position":NaN,"at":-1}\n' % seq)
            say(report)


if __name__ == "__main__":
    main()
