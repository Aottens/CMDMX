#!/usr/bin/env bash
# REL-08: check a release DMG (layout REL-06, versions REL-02, universal binaries REL-04,
# signature REL-05, the bundled daemon runs REL-10, Local Network text REL-18, the manual REL-29,
# CMDMXVIZ in Contents/Helpers REL-32..34, the app icons BRD-22, 27). Unmounts in every case.
# --notarised adds REL-21: stapled tickets, Gatekeeper accepts, hardened runtime, Developer ID.
# Usage: scripts/check-dmg.sh <dmg> <version> [--notarised]
set -euo pipefail
DMG="$1" VERSION="$2" NOTARISED="${3:-}"
[ -z "$NOTARISED" ] || [ "$NOTARISED" = --notarised ] || { echo "check-dmg: unknown option $NOTARISED" >&2; exit 1; }
fail() { echo "check-dmg: $*" >&2; exit 1; }
[ -f "$DMG" ] || fail "no file $DMG"
[ "$(basename "$DMG")" = "CMDMX-$VERSION.dmg" ] || fail "name is $(basename "$DMG")"
MNT=$(mktemp -d)
TMP=$(mktemp -d)
PIDS=()
trap 'for p in "${PIDS[@]:-}"; do [ -n "$p" ] && kill "$p" 2>/dev/null; done; hdiutil detach -quiet "$MNT" 2>/dev/null || true; rm -rf "$MNT" "$TMP"' EXIT
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$MNT" "$DMG"

[ "$(ls -A "$MNT" | grep -v '^\.' | sort | tr '\n' ' ')" = "Applications CMDMX.app " ] \
  || fail "DMG holds: $(ls -A "$MNT" | tr '\n' ' ')"
[ "$(readlink "$MNT/Applications")" = "/Applications" ] || fail "Applications is not a link to /Applications"
APP="$MNT/CMDMX.app"
PLIST="$APP/Contents/Info.plist"
short=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PLIST")
[ "$short" = "$VERSION" ] || fail "CFBundleShortVersionString is $short"
build=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$PLIST")
[ -n "$build" ] && [ "$build" != dev ] || fail "CFBundleVersion is '$build'"
/usr/libexec/PlistBuddy -c 'Print :NSLocalNetworkUsageDescription' "$PLIST" >/dev/null 2>&1 \
  || fail "Info.plist has no NSLocalNetworkUsageDescription (REL-18)"
VIZ="$APP/Contents/Helpers/CMDMXVIZ.app"
VIZ_BIN="$VIZ/Contents/MacOS/cmdmx-viz"
[ -x "$VIZ_BIN" ] || fail "no Contents/Helpers/CMDMXVIZ.app with cmdmx-viz (REL-32)"
VPLIST="$VIZ/Contents/Info.plist"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$VPLIST")" = nl.colourmotion.dmx.viz ] || fail "CMDMXVIZ's bundle id (REL-32)"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$VPLIST")" = "$short" ] || fail "CMDMXVIZ's version is not CMDMX's (REL-32)"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$VPLIST")" = "$build" ] || fail "CMDMXVIZ's build is not CMDMX's (REL-32)"
# BRD-22, 27: each bundle names its icon and carries it.
for pair in "$PLIST:BRD-22" "$VPLIST:BRD-27"; do
  p="${pair%:*}" id="${pair##*:}"
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$p" 2>/dev/null)" = AppIcon ] || fail "$p has no CFBundleIconFile AppIcon ($id)"
  [ "$(head -c 4 "$(dirname "$p")/Resources/AppIcon.icns" 2>/dev/null)" = icns ] || fail "no Resources/AppIcon.icns beside $p ($id)"
done
for bin in CMDMX cmdmx-daemon cmdmx-mcp cmdmx-media Helpers/CMDMXVIZ.app/Contents/MacOS/cmdmx-viz; do
  [[ "$bin" == Helpers/* ]] && bin="../$bin"
  archs=$(lipo -archs "$APP/Contents/MacOS/$bin")
  [[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]] || fail "$bin is $archs, not universal"
done
codesign --verify --deep --strict "$APP" || fail "codesign --verify failed"
[ -n "$(find "$APP/Contents/Resources/qlcplus/fixtures" -name '*.qxf' -print -quit)" ] || fail "no QLC+ fixtures"
[ -n "$(find "$APP/Contents/Resources/qlcplus/gobos" \( -name '*.svg' -o -name '*.png' \) -print -quit 2>/dev/null)" ] || fail "no QLC+ gobo pictures (LIB-46)"
for f in LICENSE NOTICE COMMIT; do [ -f "$APP/Contents/Resources/qlcplus/$f" ] || fail "no qlcplus/$f"; done
M="$APP/Contents/Resources/manual/index.html"
[ -f "$M" ] || fail "no manual in the app (REL-29)"
grep -qF "CMDMX $VERSION" "$M" || fail "the manual does not name CMDMX $VERSION (REL-29)"

PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
HOME="$TMP" "$APP/Contents/MacOS/cmdmx-daemon" \
  --qlcplus-dir "$APP/Contents/Resources/qlcplus/fixtures" \
  --no-artnet --no-sacn --no-serial --ipc-port "$PORT" --show-dir "$TMP/Shows" --ticks 20 \
  >"$TMP/daemon.log" 2>&1 || { cat "$TMP/daemon.log" >&2; fail "bundled daemon failed"; }

# REL-34: the bundled CMDMXVIZ, headless beside the bundled daemon, prints a scene line within 10 s.
HOME="$TMP" "$APP/Contents/MacOS/cmdmx-daemon" \
  --qlcplus-dir "$APP/Contents/Resources/qlcplus/fixtures" \
  --no-artnet --no-sacn --no-serial --ipc-port "$PORT" --show-dir "$TMP/Shows" \
  >"$TMP/daemon2.log" 2>&1 &
PIDS+=($!)
"$VIZ_BIN" --headless --ipc-port "$PORT" >"$TMP/viz.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 1 50); do grep -q '^scene ' "$TMP/viz.log" && break; sleep 0.2; done
grep -q '^scene ' "$TMP/viz.log" || { cat "$TMP/viz.log" "$TMP/daemon2.log" >&2; fail "bundled CMDMXVIZ printed no scene line in 10 s (REL-34)"; }
for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
PIDS=()

if [ "$NOTARISED" = --notarised ]; then
  xcrun stapler validate "$DMG" >/dev/null || fail "no stapled ticket on the DMG (REL-21)"
  xcrun stapler validate "$APP" >/dev/null || fail "no stapled ticket on CMDMX.app (REL-21)"
  out=$(spctl --assess --type open --context context:primary-signature -v "$DMG" 2>&1) || fail "spctl rejects the DMG: $out"
  [[ "$out" == *accepted* && "$out" == *"source=Notarized Developer ID"* ]] || fail "spctl on the DMG: $out"
  out=$(spctl --assess --type execute -v "$APP" 2>&1) || fail "spctl rejects CMDMX.app: $out"
  [[ "$out" == *accepted* && "$out" == *"source=Notarized Developer ID"* ]] || fail "spctl on CMDMX.app: $out"
  out=$(spctl --assess --type execute -v "$VIZ" 2>&1) || fail "spctl rejects CMDMXVIZ.app: $out"
  [[ "$out" == *accepted* && "$out" == *"source=Notarized Developer ID"* ]] || fail "spctl on CMDMXVIZ.app: $out (REL-34)"
  for bin in CMDMX cmdmx-daemon cmdmx-mcp cmdmx-media ../Helpers/CMDMXVIZ.app/Contents/MacOS/cmdmx-viz; do
    info=$(codesign -dv "$APP/Contents/MacOS/$bin" 2>&1)
    [[ "$info" == *"flags="*runtime* ]] || fail "$bin has no hardened runtime (REL-18)"
    [[ "$info" == *"Authority=Developer ID Application"* ]] || fail "$bin is not signed with a Developer ID (REL-17)"
  done
fi
echo "check-dmg: $(basename "$DMG") ok${NOTARISED:+ (notarised)}"
