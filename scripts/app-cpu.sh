#!/usr/bin/env bash
# UI-70: the app's CPU budget. Starts the release daemon (temp show folder, no Art-Net, sACN or serial: it may run
# beside a live app) and the release app in console mode, waits 12 s, then averages the app's %cpu over 20 s, for two
# loads: idle (budget 5 %) and --demo (budget 15 %). Exit 1 if either is over budget. Opens the app window for ~70 s
# and uses the owner's UserDefaults (no isolation).
# --easy (EZY-17): the app starts in Easy (`--easy`) on the daemon's demo show, whose Easy view has the Looks section with
# page 1's playbacks and the Master section (Grand Master, Blackout); idle and --demo both measure the Easy screen.
# Usage: scripts/app-cpu.sh [--no-build] [--views intensity|grid|dmx | --plan | --plan-window | --composer | --media | --easy | --effect]
# --views X starts the app with the Views screen open on tab X (`-screen views -viewsTab X`) and measures that.
# --plan places the Demo rig in a grid (`patch.arrange` over IPC) and starts the app on the Fixtures + Groups workspace
# with its Fixtures window on Plan (PLN-11), as launch arguments, so the owner's remembered switch stays as it is.
# --plan-window (PLN-31): the same rig, and the app opens its Plan window (`-planWindowOpen YES`).
# --composer (ZON-18): the same rig with a *Colour wave* zone over it (moving, at Intensity 0), and the app opens its
# Plan and Composer windows (`-planWindowOpen YES -composerWindowOpen YES`): the previews run at 10 a second.
# --media (MED-09): the Composer case with two stills of the manual imported into the temp media folder, and the app
# opens its Media window too (`-mediaWindowOpen YES`), nothing chosen in it.
# --effect (FX-98): Shapes open with a circle and a dimmer wave on 30 washes, in turns with the same rig under Reduce
# motion (`-reduceMotion YES`, the app's own switch: the Mac's setting is not touched): at most 15 %, and at most 2 points
# apart. Keep the app's window uncovered: a covered one draws no motion, and the figure would say nothing.
# APP_CPU_PORT=n runs the daemon and the app on IPC port n (default 7319), beside an app already on 7319.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
PORT=${APP_CPU_PORT:-7319}

BUILD=1; VIEWS=""; PLAN=0; PLANWIN=0; COMPOSER=0; MEDIA=0; EASY=0; EFFECT=0; TAG="app-cpu"; APPARGS=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --no-build) BUILD=0 ;;
    --views) VIEWS=${2:?--views needs intensity|grid|dmx}; shift ;;
    --plan) PLAN=1 ;;
    --plan-window) PLAN=1; PLANWIN=1 ;;
    --composer) PLAN=1; PLANWIN=1; COMPOSER=1 ;;
    --media) PLAN=1; PLANWIN=1; COMPOSER=1; MEDIA=1 ;;
    --easy) EASY=1 ;;
    --effect) EFFECT=1 ;;
    *) echo "usage: scripts/app-cpu.sh [--no-build] [--views intensity|grid|dmx | --plan | --plan-window | --composer | --media | --easy | --effect]" >&2; exit 2 ;;
  esac
  shift
done
if [[ -n $VIEWS ]]; then TAG="app-cpu (views $VIEWS)"; APPARGS=(-screen views -viewsTab "$VIEWS"); fi
if [[ $PLAN == 1 ]]; then TAG="app-cpu (plan)"; APPARGS=(-workspace 1 "-fixturesView.Fixtures + Groups" plan); fi
if [[ $PLANWIN == 1 ]]; then TAG="app-cpu (plan window)"; APPARGS=(-workspace 1 -planWindowOpen YES); fi
if [[ $COMPOSER == 1 ]]; then TAG="app-cpu (composer)"; APPARGS=(-workspace 1 -planWindowOpen YES -composerWindowOpen YES); fi
if [[ $MEDIA == 1 ]]; then TAG="app-cpu (media)"; APPARGS+=(-mediaWindowOpen YES); fi
if [[ $EASY == 1 ]]; then TAG="app-cpu (easy)"; APPARGS=(--easy); fi
if [[ $EFFECT == 1 ]]; then TAG="app-cpu (effect)"; APPARGS=(-workspace 4); fi

# The app remembers its extra windows (PLN-30); only the case that measures one may open it.
for w in "$PLANWIN planWindowOpen" "$COMPOSER composerWindowOpen" "$MEDIA mediaWindowOpen"; do
  if [[ ${w%% *} == 0 ]]; then APPARGS+=("-${w#* }" NO); fi
done

if [[ $BUILD == 1 ]]; then
  (cd subprojects/engine && cargo build --release -p cmdmx-daemon --quiet)
  (cd subprojects/app && . scripts/local-sdk.sh && swift build -c release --quiet)
fi

if lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "app-cpu: something already listens on 127.0.0.1:$PORT; stop it first (the app would talk to the wrong engine)" >&2
  exit 1
fi

TMP=$(mktemp -d)
DP=""; AP=""
cleanup() {
  kill $DP $AP 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "$TMP"
  # PLN-30: the Plan window remembers it was open; a later run of another case must not open it.
  if [[ $PLANWIN == 1 ]]; then defaults delete CMDMX planWindowOpen 2>/dev/null || true; fi
  if [[ $COMPOSER == 1 ]]; then defaults delete CMDMX composerWindowOpen 2>/dev/null || true; fi
  if [[ $MEDIA == 1 ]]; then defaults delete CMDMX mediaWindowOpen 2>/dev/null || true; fi
}
trap cleanup EXIT

measure() { # label budget [daemon args]
  local label=$1 budget=$2; shift 2
  "$ROOT/subprojects/engine/target/release/cmdmx-daemon" --show-dir "$TMP/$label" --no-artnet --no-sacn --no-serial --ipc-port "$PORT" "$@" >"$TMP/daemon-$label.log" 2>&1 & DP=$!
  sleep 2
  if [[ $PLAN == 1 ]]; then
    python3 "$ROOT/scripts/ipc-send.py" --port "$PORT" '{"cmd":"patch.arrange","ids":[1,2,3,4,5,6,7,8,101,102,103,104,201,202,203,204,205,206,207,208,211,212,213,214,215,216,221,222,223,224,225,226,301,302,303,304,305,306],"shape":"grid","columns":8,"spacing_x":1,"spacing_y":1.5}' >&2
  fi
  if [[ $COMPOSER == 1 ]]; then
    python3 "$ROOT/scripts/ipc-send.py" --port "$PORT" '{"cmd":"zone.create","name":"Wave","template":"ColourWave"}' >&2
  fi
  if [[ $MEDIA == 1 ]]; then
    local imgs=("$ROOT"/subprojects/website/manual/src/images/*.png)
    python3 "$ROOT/scripts/ipc-send.py" --port "$PORT" "{\"cmd\":\"media.import\",\"paths\":[\"${imgs[0]}\",\"${imgs[1]}\"]}" >&2
    sleep 1
  fi
  if [[ $EFFECT == 1 ]]; then
    local washes=('{"cmd":"patch.add","profile":"Demo/Wash","mode":"default","count":26,"universe":2,"address":1,"number":105}')
    for n in $(seq 101 104) $(seq 307 332); do washes+=("{\"cmd\":\"programmer.select\",\"fixture\":$n}"); done
    python3 "$ROOT/scripts/ipc-send.py" --port "$PORT" --every 0.02 "${washes[@]}" \
      '{"cmd":"effect.apply","look":"Dimmer wave"}' '{"cmd":"effect.apply","look":"Circle"}' \
      '{"cmd":"effect.set","param":"spread","value":360}' >&2
  fi
  "$ROOT/subprojects/app/.build/release/CMDMX" --ipc-port "$PORT" -consoleMode YES ${APPARGS[@]+"${APPARGS[@]}"} >"$TMP/app-$label.log" 2>&1 & AP=$!
  sleep 12
  kill -0 $AP 2>/dev/null || { echo "app-cpu: app died during $label" >&2; exit 1; }
  local avg
  avg=$(for _ in $(seq 20); do ps -o %cpu= -p $AP; sleep 1; done | awk '{s+=$1} END {printf "%.1f", s/NR}')
  echo "${VIEWS:+views $VIEWS }$label: app $avg % (budget $budget %)" >&2
  kill $DP $AP 2>/dev/null || true; wait 2>/dev/null || true; DP=""; AP=""
  RESULT=$avg
}

if [[ $EFFECT == 1 ]]; then
  measure effect 15; MOVES=$RESULT
  APPARGS+=(-reduceMotion YES)
  measure still 15; STILL=$RESULT
  echo "$TAG: moving $MOVES %, with Reduce motion $STILL %"
  awk -v m="$MOVES" -v s="$STILL" 'BEGIN {exit !(m <= 15 && m - s <= 2)}'
  exit
fi
measure idle 5; IDLE=$RESULT
measure demo 15 --demo; DEMO=$RESULT
echo "$TAG: idle $IDLE %, demo $DEMO %"
awk -v i="$IDLE" -v d="$DEMO" 'BEGIN {exit !(i <= 5 && d <= 15)}'
