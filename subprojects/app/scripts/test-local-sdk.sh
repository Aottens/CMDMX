#!/usr/bin/env bash
# FIX-228 (REL-03): local-sdk.sh picks an SDK the Command Line Tools can build the app with, and leaves Xcode alone.
# Usage: scripts/test-local-sdk.sh   (no macOS needed; CI runs it in the engine job)
set -uo pipefail
cd "$(dirname "$0")"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
fail=0
# name, expected SDKROOT, developer folder, SDKROOT already set (empty = unset)
is() {
  local got
  got=$(unset SDKROOT; [ -z "${4:-}" ] || export SDKROOT="$4"; DEVELOPER_DIR="$3"; export DEVELOPER_DIR
    set -euo pipefail; . ./local-sdk.sh 2>/dev/null; echo "${SDKROOT:-}") || got="<error>"
  [ "$got" = "$2" ] || { echo "FAIL: $1: expected '$2', got '$got'"; fail=1; }
}
PLUGINS=usr/lib/swift/host/plugins
mkdir -p "$TMP"/clt/SDKs/MacOSX{,26,26.5,26.10,27,27.3}.sdk "$TMP"/fixed/SDKs/MacOSX{26.5,27.4}.sdk "$TMP/fixed/$PLUGINS" \
  "$TMP"/only27/SDKs/MacOSX27.3.sdk "$TMP"/xcode/Platforms/MacOSX.platform
touch "$TMP/fixed/$PLUGINS/libSwiftUIMacros.dylib"
is "the newest SDK before 27" "$TMP/clt/SDKs/MacOSX26.10.sdk" "$TMP/clt"
is "tools that have the plugin keep their own SDK" "" "$TMP/fixed"
is "Xcode keeps its own SDK" "" "$TMP/xcode"
is "no older SDK: nothing set, and the script goes on" "" "$TMP/only27"
is "an SDKROOT of the user's own stays" "/own.sdk" "$TMP/clt" /own.sdk
[ $fail = 0 ] && echo "local sdk: ok"
exit $fail
