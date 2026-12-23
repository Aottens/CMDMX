#!/usr/bin/env python3
"""Send IPC commands to a running cmdmx-daemon (stdlib only, no `websockets` package).

Usage: scripts/ipc-send.py [--port 7319] [--every seconds] '{"cmd":"patch.arrange","ids":[201,202],"shape":"line","spacing":1}' ...
Each argument is one command; `v` is filled in. Prints every `warning`/`error` the daemon sends back within 0.5 s.
`--every` waits that long after each command. Used by `app-cpu.sh --plan` (UI-70), `app-click.sh` and by manual runs.
"""
import base64, json, os, socket, struct, sys, time

port = 7319
args = sys.argv[1:]
if args[:1] == ["--port"]:
    port, args = int(args[1]), args[2:]
every = 0.0
if args[:1] == ["--every"]:
    every, args = float(args[1]), args[2:]

s = socket.create_connection(("127.0.0.1", port), timeout=5)
key = base64.b64encode(os.urandom(16)).decode()
s.sendall(f"GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
          f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
head = b""
while b"\r\n\r\n" not in head:
    head += s.recv(1)
status = head.split(b"\r\n")[0].decode()
if " 101 " not in status:
    sys.exit("ipc-send: no WebSocket upgrade: " + status)


def send(text):
    data, mask = text.encode(), os.urandom(4)
    n = len(data)
    hdr = bytes([0x81]) + (bytes([0x80 | n]) if n < 126 else bytes([0x80 | 126]) + struct.pack(">H", n)
                           if n < 65536 else bytes([0x80 | 127]) + struct.pack(">Q", n))
    s.sendall(hdr + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))


def recv_exact(n):
    out = b""
    while len(out) < n:
        chunk = s.recv(n - len(out))
        if not chunk:
            raise ConnectionError("closed")
        out += chunk
    return out


def frames(until):
    while time.time() < until:
        s.settimeout(max(0.01, until - time.time()))
        try:
            b0, b1 = recv_exact(2)
        except (socket.timeout, ConnectionError):
            return
        n = b1 & 0x7F
        if n == 126:
            n = struct.unpack(">H", recv_exact(2))[0]
        elif n == 127:
            n = struct.unpack(">Q", recv_exact(8))[0]
        payload = recv_exact(n)
        if b0 & 0x0F == 1:
            yield payload.decode(errors="replace")


for a in args:
    cmd = json.loads(a)
    cmd.setdefault("v", 1)
    send(json.dumps(cmd))
    time.sleep(every)
for text in frames(time.time() + 0.5):
    msg = json.loads(text)
    if msg.get("type") in ("warning", "error"):
        print(f"{msg['type']}: {msg.get('message', msg)}")
s.close()
