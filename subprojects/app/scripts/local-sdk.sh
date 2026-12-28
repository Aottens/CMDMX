# FIX-228 (REL-03): source before `swift build`. The Command Line Tools 27 lack the SwiftUIMacros plugin the macOS 27
# SDK needs, so build with the newest SDK before 27. Xcode, and an SDKROOT that is already set, are left alone.
local_sdk() {
  [ -z "${SDKROOT:-}" ] || return 0
  local dev sdk v major minor best= best_major=0 best_minor=0
  dev="${DEVELOPER_DIR:-$(xcode-select -p 2>/dev/null || true)}"
  [ -n "$dev" ] && [ -d "$dev/SDKs" ] || return 0
  [ ! -e "$dev/usr/lib/swift/host/plugins/libSwiftUIMacros.dylib" ] || return 0
  for sdk in "$dev"/SDKs/MacOSX[0-9]*.sdk; do
    [ -d "$sdk" ] || continue
    v="${sdk##*/MacOSX}"; v="${v%.sdk}"
    major="${v%%.*}" minor=0
    case "$v" in *.*) minor="${v#*.}" ;; esac
    [ "$major" -lt 27 ] || continue
    if [ "$major" -gt "$best_major" ] || { [ "$major" -eq "$best_major" ] && [ "$minor" -ge "$best_minor" ]; }; then
      best="$sdk" best_major="$major" best_minor="$minor"
    fi
  done
  if [ -n "$best" ]; then
    export SDKROOT="$best"
  else
    echo "local-sdk: the app needs Xcode or the macOS 26 SDK (none in $dev/SDKs)" >&2
  fi
}
local_sdk
