#!/usr/bin/env bash
# FIX-161: what one selection costs the app. Starts the release daemon (temp show folder, no Art-Net, sACN or serial)
# and the release app in console mode, then selects a group 40 times over IPC, 0.3 s apart, and prints the main thread's
# CPU time per selection, less what the app uses at rest. UI-70's average over 20 s does not see such a burst.
# The app opens its window for about 35 s and uses the owner's UserDefaults (no isolation).
# Usage: scripts/app-click.sh [--no-build] [--show file.cmdmx.json] [--workspace n]
# --show X runs on a copy of X without its outputs; without it the daemon's demo show. --workspace: 0..4, default 1
# (Fixtures + Groups). APP_CPU_PORT=n is the IPC port (default 7455).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
PORT=${APP_CPU_PORT:-7455}
BUILD=1; SHOW=""; WORKSPACE=1
while [[ $# -gt 0 ]]; do
  case $1 in
    --no-build) BUILD=0 ;;
    --show) SHOW=${2:?--show needs a file}; shift ;;
    --workspace) WORKSPACE=${2:?--workspace needs 0..4}; shift ;;
    *) echo "usage: scripts/app-click.sh [--no-build] [--show file.cmdmx.json] [--workspace n]" >&2; exit 2 ;;
  esac
  shift
done
if [[ $BUILD == 1 ]]; then
  (cd subprojects/engine && cargo build --release -p cmdmx-daemon --quiet)
  (cd subprojects/app && . scripts/local-sdk.sh && swift build -c release --quiet)
fi
if lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "app-click: something already listens on 127.0.0.1:$PORT" >&2; exit 1
fi

TMP=$(mktemp -d)
DP=""; AP=""
cleanup() { kill $DP $AP 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "$TMP"; }
trap cleanup EXIT
send() { python3 "$ROOT/scripts/ipc-send.py" --port "$PORT" "$@" >&2; }
# The main thread's user + system time in ms: the first thread `ps -M` lists.
main_ms() { ps -M -p "$AP" | awk 'NR==2 {for (i=1; i<=NF; i++) if ($i ~ /^[0-9]+:[0-9.]+$/) {split($i, a, ":"); s += a[1]*60 + a[2]}} END {printf "%d", s*1000}'; }

DEMO=(--demo)
if [[ -n $SHOW ]]; then DEMO=(); fi
"$ROOT/subprojects/engine/target/release/cmdmx-daemon" --show-dir "$TMP" --no-artnet --no-sacn --no-serial --ipc-port "$PORT" ${DEMO[@]+"${DEMO[@]}"} >"$TMP/daemon.log" 2>&1 & DP=$!
sleep 2
if [[ -n $SHOW ]]; then
  python3 - "$SHOW" "$(find "$TMP" -type d -name Shows | head -1)" "$TMP" <<'PY'
import json, os, sys
show = json.load(open(sys.argv[1]))
show["output"]["nodes"] = []
json.dump(show, open(os.path.join(sys.argv[2] or sys.argv[3], "click.cmdmx.json"), "w"))
PY
  send '{"cmd":"show.open","name":"click"}'
fi
"$ROOT/subprojects/app/.build/release/CMDMX" --ipc-port "$PORT" -consoleMode YES -workspace "$WORKSPACE" >"$TMP/app.log" 2>&1 & AP=$!
# Wait until the launch work is over: under 40 ms of main thread in a second.
sleep 5
A=$(main_ms)
for _ in $(seq 15); do sleep 1; B=$(main_ms); if ((B - A < 40)); then break; fi; A=$B; done
N=40
CMDS=()
for ((i = 0; i < N; i++)); do CMDS+=("{\"cmd\":\"programmer.select_group\",\"group\":$((i % 4 + 1))}"); done
# At rest for 5 s, scaled to the 12.5 s the selections take.
A=$(main_ms); sleep 5; B=$(main_ms)
send --every 0.3 "${CMDS[@]}"
C=$(main_ms)
kill -0 $AP 2>/dev/null || { echo "app-click: the app died" >&2; exit 1; }
awk -v rest=$((B - A)) -v busy=$((C - B)) -v n=$N -v w="$WORKSPACE" \
  'BEGIN {printf "app-click (workspace %s): %.1f ms of main thread per selection\n", w, (busy - rest * 2.5) / n}'
